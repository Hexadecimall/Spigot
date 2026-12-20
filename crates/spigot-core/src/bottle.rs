use crate::config::{RegisteredBottle, SpigotConfig, bottles_dir, dxvk_cache_dir, home_dir};
use crate::diagnose::run_monitored;
use crate::runtime::RuntimeInfo;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BottleInfo {
    pub name: String,
    pub path: PathBuf,
    pub runtime: Option<String>,
    pub retina: bool,
    pub dpi: u32,
    pub dark_mode: bool,
    pub dxvk_enabled: bool,
    pub dxvk_version: Option<String>,
    pub is_default: bool,
}

pub fn discover_bottles(cfg: &SpigotConfig) -> Result<Vec<BottleInfo>> {
    let mut bottles = Vec::new();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();

    let mut add = |name: String, path: PathBuf| {
        if !path.join("drive_c").is_dir() {
            return;
        }
        let canon = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !seen.insert(canon) {
            return;
        }
        let runtime = cfg.bottle_runtime_override(&name, &path);
        let mut info = inspect_bottle(&name, &path, runtime);
        if cfg
            .default_bottle
            .as_deref()
            .map(|d| d.eq_ignore_ascii_case(&name))
            .unwrap_or(false)
        {
            info.is_default = true;
        }
        bottles.push(info);
    };

    // 1. Registered bottles
    for b in &cfg.bottles {
        add(b.name.clone(), b.path.clone());
    }

    // 2. Spigot-managed bottles (~/.local/share/spigot/bottles/*)
    if let Ok(dir) = bottles_dir() {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let name = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("bottle")
                        .to_string();
                    add(name, p);
                }
            }
        }
    }

    // 3. Standard prefixes (~/.winecx, ~/.wine)
    if let Ok(home) = home_dir() {
        add("winecx".to_string(), home.join(".winecx"));
        add("wine".to_string(), home.join(".wine"));
    }

    if !bottles.iter().any(|b| b.is_default) {
        if let Some(first) = bottles.first_mut() {
            first.is_default = true;
        }
    }

    Ok(bottles)
}

pub fn resolve_bottle(cfg: &SpigotConfig, requested: Option<&str>) -> Result<BottleInfo> {
    let bottles = discover_bottles(cfg)?;
    if bottles.is_empty() {
        bail!("No Wine bottles found. Create one with `spigot bottle create <name>`.");
    }
    if let Some(req) = requested {
        let req_path = PathBuf::from(req);
        if let Some(b) = bottles
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(req) || b.path == req_path)
        {
            return Ok(b.clone());
        }
        if req_path.join("drive_c").is_dir() {
            let name = req_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("custom")
                .to_string();
            return Ok(inspect_bottle(&name, &req_path, None));
        }
        bail!("Bottle '{req}' not found. Run `spigot bottle list` to see available bottles.");
    }
    if let Some(b) = bottles.iter().find(|b| b.is_default) {
        return Ok(b.clone());
    }
    Ok(bottles[0].clone())
}

pub fn inspect_bottle(name: &str, path: &Path, runtime: Option<String>) -> BottleInfo {
    let reg = fs::read_to_string(path.join("user.reg")).unwrap_or_default();
    let retina = read_reg_value(&reg, r"Software\\Wine\\Mac Driver", "RetinaMode")
        .map(|v| v.eq_ignore_ascii_case("Y") || v == "1")
        .unwrap_or(false);
    let dpi = read_reg_dword(&reg, r"Control Panel\\Desktop", "LogPixels").unwrap_or(96);
    let dark_mode = read_reg_dword(
        &reg,
        r"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "AppsUseLightTheme",
    )
    .map(|v| v == 0)
    .unwrap_or(false);

    let d3d11_override = read_reg_value(&reg, r"Software\\Wine\\DllOverrides", "d3d11");
    let d3d11_path = path.join("drive_c/windows/system32/d3d11.dll");
    let (is_dxvk_dll, dxvk_version) = detect_dxvk_dll(&d3d11_path);
    let dxvk_enabled = is_dxvk_dll
        && d3d11_override
            .as_deref()
            .map(|v| v.starts_with("native"))
            .unwrap_or(false);

    BottleInfo {
        name: name.to_string(),
        path: path.to_path_buf(),
        runtime,
        retina,
        dpi,
        dark_mode,
        dxvk_enabled,
        dxvk_version,
        is_default: false,
    }
}

fn read_reg_section<'a>(reg: &'a str, section: &str) -> Option<&'a str> {
    let needle = format!("[{section}]");
    let start = reg.find(&needle)?;
    let rest = &reg[start + needle.len()..];
    let end = rest.find("\n[").unwrap_or(rest.len());
    Some(&rest[..end])
}

fn read_reg_value(reg: &str, section: &str, key: &str) -> Option<String> {
    let body = read_reg_section(reg, section)?;
    let prefix = format!("\"{key}\"=");
    for line in body.lines() {
        if let Some(val) = line.trim().strip_prefix(&prefix) {
            return Some(val.trim_matches('"').to_string());
        }
    }
    None
}

fn read_reg_dword(reg: &str, section: &str, key: &str) -> Option<u32> {
    let raw = read_reg_value(reg, section, key)?;
    let hex = raw.strip_prefix("dword:")?;
    u32::from_str_radix(hex, 16).ok()
}

pub fn detect_dxvk_dll(path: &Path) -> (bool, Option<String>) {
    let Ok(bytes) = fs::read(path) else {
        return (false, None);
    };
    let mut is_dxvk = false;
    let mut version: Option<String> = None;

    for chunk in bytes.split(|&b| b < 0x20 || b > 0x7e) {
        if chunk.len() < 4 {
            continue;
        }
        let Ok(s) = std::str::from_utf8(chunk) else {
            continue;
        };
        if !is_dxvk && (s.contains("DXVK") || s.contains("DxvkDevice") || s.contains("DxvkAdapter")) {
            is_dxvk = true;
        }
        if version.is_none()
            && (s.starts_with("v1.") || s.starts_with("v2."))
            && s.as_bytes().get(3).map(|b| b.is_ascii_digit()).unwrap_or(false)
            && s.len() <= 64
        {
            version = Some(s.trim().to_string());
        }
    }

    if !is_dxvk {
        return (false, None);
    }
    (true, version.or_else(|| Some("DXVK".to_string())))
}

pub fn run_reg_add(rt: &RuntimeInfo, prefix: &Path, key: &str, value: &str, kind: &str, data: &str) -> Result<()> {
    let status = Command::new(&rt.wine_bin)
        .env("WINEPREFIX", prefix)
        .args(["reg", "add", key, "/v", value, "/t", kind, "/d", data, "/f"])
        .status()
        .with_context(|| format!("Failed to execute {}", rt.wine_bin.display()))?;
    if !status.success() {
        bail!("wine reg add failed for {key}\\{value}");
    }
    Ok(())
}

pub fn run_reg_delete(rt: &RuntimeInfo, prefix: &Path, key: &str, value: &str) -> Result<()> {
    let status = Command::new(&rt.wine_bin)
        .env("WINEPREFIX", prefix)
        .args(["reg", "delete", key, "/v", value, "/f"])
        .status()?;
    if !status.success() {
        bail!("wine reg delete failed for {key}\\{value}");
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() || name != name.trim() || name.starts_with('.') || name.contains(['/', '\\']) {
        bail!("Choose a single, non-hidden bottle name without path separators");
    }
    Ok(())
}

fn new_bottle_path(cfg: &SpigotConfig, name: &str) -> Result<PathBuf> {
    validate_name(name)?;
    let path = bottles_dir()?.join(name);
    if path.try_exists()? || cfg.bottles.iter().any(|b| b.name.eq_ignore_ascii_case(name))
        || discover_bottles(cfg)?.iter().any(|b| b.name.eq_ignore_ascii_case(name))
    {
        bail!("Bottle '{name}' already exists");
    }
    Ok(path)
}

pub fn create_bottle(cfg: &mut SpigotConfig, name: &str, rt: &RuntimeInfo) -> Result<BottleInfo> {
    let path = new_bottle_path(cfg, name)?;
    fs::create_dir(&path)?;
    let status = Command::new(&rt.wine_bin)
        .env("WINEPREFIX", &path)
        .args(["wineboot", "--init"])
        .status()
        .context("Failed to initialize bottle with wineboot --init")?;
    if !status.success() || !path.join("drive_c").is_dir() {
        bail!("wineboot --init failed in {}", path.display());
    }
    cfg.bottles.retain(|b| !b.name.eq_ignore_ascii_case(name));
    cfg.bottles.push(RegisteredBottle {
        name: name.to_string(),
        path: path.clone(),
        runtime: Some(rt.id.clone()),
    });
    cfg.save()?;
    Ok(inspect_bottle(name, &path, Some(rt.id.clone())))
}

pub fn apply_bottle_settings(
    rt: &RuntimeInfo,
    bottle: &BottleInfo,
    retina: Option<bool>,
    dpi: Option<u32>,
    dark: Option<bool>,
) -> Result<()> {
    if let Some(on) = retina {
        run_reg_add(
            rt,
            &bottle.path,
            r"HKCU\Software\Wine\Mac Driver",
            "RetinaMode",
            "REG_SZ",
            if on { "Y" } else { "N" },
        )?;
    }
    if let Some(val) = dpi {
        let s = val.to_string();
        run_reg_add(rt, &bottle.path, r"HKCU\Control Panel\Desktop", "LogPixels", "REG_DWORD", &s)?;
        run_reg_add(
            rt,
            &bottle.path,
            r"HKLM\System\CurrentControlSet\Hardware Profiles\Current\Software\Fonts",
            "LogPixels",
            "REG_DWORD",
            &s,
        )?;
    }
    if let Some(on) = dark {
        let v = if on { "0" } else { "1" };
        run_reg_add(
            rt,
            &bottle.path,
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "AppsUseLightTheme",
            "REG_DWORD",
            v,
        )?;
        run_reg_add(
            rt,
            &bottle.path,
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "SystemUsesLightTheme",
            "REG_DWORD",
            v,
        )?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DllOverride {
    pub dll: String,
    pub mode: String,
    pub app: Option<String>,
}

pub fn list_dll_overrides(bottle: &BottleInfo) -> Vec<DllOverride> {
    let reg = fs::read_to_string(bottle.path.join("user.reg")).unwrap_or_default();
    let mut out = Vec::new();
    let mut current_app: Option<Option<String>> = None;

    for line in reg.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if let Some(end) = trimmed.find(']') {
                let sec = &trimmed[1..end];
                if sec.eq_ignore_ascii_case(r"Software\\Wine\\DllOverrides") {
                    current_app = Some(None);
                } else if sec.starts_with(r"Software\\Wine\\AppDefaults\\")
                    && sec.ends_with(r"\\DllOverrides")
                {
                    let inner = &sec[r"Software\\Wine\\AppDefaults\\".len()
                        ..sec.len() - r"\\DllOverrides".len()];
                    current_app = Some(Some(inner.to_string()));
                } else {
                    current_app = None;
                }
            }
            continue;
        }
        if let Some(ref scope) = current_app {
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.starts_with('"') && k.ends_with('"') {
                    let dll = k.trim_matches('"').to_string();
                    let mode = v.trim_matches('"').to_string();
                    out.push(DllOverride {
                        dll,
                        mode,
                        app: scope.clone(),
                    });
                }
            }
        }
    }
    out
}

pub fn remove_dll_override(
    rt: &RuntimeInfo,
    bottle: &BottleInfo,
    dll: &str,
    app: Option<&str>,
) -> Result<()> {
    let key = match app {
        Some(exe) => format!(r"HKCU\Software\Wine\AppDefaults\{exe}\DllOverrides"),
        None => r"HKCU\Software\Wine\DllOverrides".to_string(),
    };
    run_reg_delete(rt, &bottle.path, &key, dll)
}

pub fn clone_bottle(cfg: &mut SpigotConfig, src: &BottleInfo, new_name: &str) -> Result<BottleInfo> {
    let dst = new_bottle_path(cfg, new_name)?;
    let staging = tempfile::tempdir_in(bottles_dir()?)?;
    let copy = staging.path().join("prefix");
    let status = if cfg!(target_os = "macos") {
        Command::new("cp").args(["-cR"]).arg(&src.path).arg(&copy).status()
    } else {
        Command::new("cp")
            .args(["--reflink=auto", "-r"])
            .arg(&src.path)
            .arg(&copy)
            .status()
    }
    .context("Failed to clone bottle directory")?;
    if !status.success() {
        bail!("Cloning bottle failed with status {status}");
    }
    fs::rename(copy, &dst)?;
    cfg.bottles.push(RegisteredBottle {
        name: new_name.to_string(),
        path: dst.clone(),
        runtime: src.runtime.clone(),
    });
    cfg.save()?;
    Ok(inspect_bottle(new_name, &dst, src.runtime.clone()))
}

pub fn delete_bottle(cfg: &mut SpigotConfig, bottle: &BottleInfo) -> Result<()> {
    if bottle.path.try_exists()? {
        if !bottle.path.join("drive_c").is_dir() || !bottle.path.join("system.reg").is_file() {
            bail!("Refusing to delete an unrecognized prefix at {}", bottle.path.display());
        }
        fs::remove_dir_all(&bottle.path)
            .with_context(|| format!("Failed to remove {}", bottle.path.display()))?;
    }
    cfg.bottles
        .retain(|b| !b.name.eq_ignore_ascii_case(&bottle.name) && b.path != bottle.path);
    if cfg
        .default_bottle
        .as_deref()
        .map(|d| d.eq_ignore_ascii_case(&bottle.name))
        .unwrap_or(false)
    {
        cfg.default_bottle = None;
    }
    cfg.save()
}

pub fn kill_bottle_processes(rt: &RuntimeInfo, bottle: &BottleInfo) -> Result<()> {
    let wineserver = rt
        .wine_bin
        .parent()
        .map(|d| d.join("wineserver"))
        .filter(|p| p.is_file());
    let mut cmd = if let Some(ws) = wineserver {
        let mut cmd = Command::new(ws);
        cmd.arg("-k");
        cmd
    } else {
        let mut cmd = Command::new(&rt.wine_bin);
        cmd.args(["wineboot", "-k"]);
        cmd
    };
    if !cmd.env("WINEPREFIX", &bottle.path).status()?.success() {
        bail!("Failed to stop processes for '{}'", bottle.name);
    }
    Ok(())
}

pub fn reveal_in_file_manager(path: &Path) -> Result<()> {
    let cmd = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(cmd)
        .arg(path)
        .spawn()
        .with_context(|| format!("Failed to open {}", path.display()))?;
    Ok(())
}

pub fn set_dll_override(
    rt: &RuntimeInfo,
    bottle: &BottleInfo,
    dll: &str,
    mode: &str,
    app: Option<&str>,
) -> Result<()> {
    let key = match app {
        Some(exe) => format!(r"HKCU\Software\Wine\AppDefaults\{exe}\DllOverrides"),
        None => r"HKCU\Software\Wine\DllOverrides".to_string(),
    };
    run_reg_add(rt, &bottle.path, &key, dll, "REG_SZ", mode)
}

// Replace the directory entry, never the runtime DLL a prefix symlink points to.
fn replace_dll(source: &Path, target: &Path) -> Result<()> {
    let tmp = tempfile::NamedTempFile::new_in(target.parent().context("Missing DLL directory")?)?;
    fs::copy(source, tmp.path())?;
    tmp.persist(target)?;
    Ok(())
}

pub fn toggle_dxvk(rt: &RuntimeInfo, bottle: &BottleInfo, enable: bool) -> Result<()> {
    let target = bottle.path.join("drive_c/windows/system32/d3d11.dll");
    let cache_dir = dxvk_cache_dir()?;
    fs::create_dir_all(&cache_dir)?;
    let cached_dxvk = cache_dir.join("d3d11-x64.dll");

    // If current system32/d3d11.dll is DXVK, cache it so toggling off never loses it.
    if detect_dxvk_dll(&target).0 && !cached_dxvk.exists() {
        replace_dll(&target, &cached_dxvk)?;
    }

    if enable {
        let source = find_dxvk_source(&bottle.path, &cached_dxvk).context(
            "No cached 64-bit DXVK d3d11.dll found. Place a DXVK d3d11.dll in ~/.spigot/dxvk/d3d11-x64.dll",
        )?;
        if source != target {
            replace_dll(&source, &target)?;
        }
        if source != cached_dxvk && !cached_dxvk.exists() {
            replace_dll(&source, &cached_dxvk)?;
        }
        set_dll_override(rt, bottle, "d3d11", "native,builtin", None)?;
    } else {
        // Restore builtin d3d11.dll from the runtime
        let builtin = rt.wine_bin.parent().and_then(Path::parent).into_iter()
            .chain(std::iter::once(rt.root.as_path()))
            .flat_map(|root| ["lib", "lib64"].map(|dir| root.join(dir).join("wine/x86_64-windows/d3d11.dll")))
            .find(|path| path.is_file())
            .context("Could not find the runtime's builtin d3d11.dll")?;
        replace_dll(&builtin, &target)?;
        run_reg_delete(rt, &bottle.path, r"HKCU\Software\Wine\DllOverrides", "d3d11")?;
    }
    Ok(())
}

fn find_dxvk_source(prefix: &Path, cached: &Path) -> Option<PathBuf> {
    if cached.is_file() && detect_dxvk_dll(cached).0 {
        return Some(cached.to_path_buf());
    }
    let candidates = [
        prefix.join("drive_c/windows/system32/d3d11.dll"),
        prefix.join("drive_c/Program Files (x86)/Steam/d3d11.dll"),
        prefix.join("drive_c/Program Files (x86)/Steam/bin/cef/cef.win64/d3d11.dll"),
    ];
    candidates.into_iter().find(|p| p.is_file() && detect_dxvk_dll(p).0)
}

pub fn run_bottle_tool(rt: &RuntimeInfo, bottle: &BottleInfo, tool: &str, args: &[String]) -> Result<()> {
    let mut cmd = Command::new(&rt.wine_bin);
    cmd.env("WINEPREFIX", &bottle.path).arg(tool).args(args);
    run_monitored(cmd, tool)
}

/// Run upstream Winetricks on demand from ~/.spigot/cache without permanent installation.
pub fn run_winetricks(rt: &RuntimeInfo, bottle: &BottleInfo, verbs: &[String]) -> Result<()> {
    let stage = tempfile::tempdir_in(crate::config::cache_dir()?)?;
    let tmp = stage.path().join("winetricks");
    let dl = Command::new("curl")
        .args([
            "-fsSL",
            "https://raw.githubusercontent.com/Winetricks/winetricks/20260125/src/winetricks",
            "-o",
        ])
        .arg(&tmp)
        .status()
        .context("Failed to download winetricks script")?;
    if !dl.success() {
        bail!("Failed to download winetricks script");
    }
    crate::runtime::verify_sha256_file(&tmp, "431f82fc74000e6c864409f1d8fb495d696c03928808e3e8acffc45179312a7b")?;
    let bin_dir = rt.wine_bin.parent().unwrap_or_else(|| Path::new("/usr/local/bin"));
    let path_env = format!(
        "{}:{}",
        bin_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut cmd = Command::new("sh");
    cmd.arg(&tmp)
        .args(verbs)
        .env("PATH", path_env)
        .env("WINE", &rt.wine_bin)
        .env("WINEPREFIX", &bottle.path);
    run_monitored(cmd, "winetricks")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottle_names_stay_in_managed_directory() {
        for bad in ["", ".", "..", "/tmp", "../test", "a/b", ".hidden", " "] {
            assert!(validate_name(bad).is_err());
        }
        assert!(validate_name("Game 2").is_ok());
    }

    #[test]
    fn replacing_a_dll_preserves_the_runtime() {
        let dir = tempfile::tempdir().unwrap();
        let builtin = dir.path().join("builtin");
        let native = dir.path().join("native");
        let target = dir.path().join("d3d11.dll");
        fs::write(&builtin, "original").unwrap();
        fs::write(&native, "replacement").unwrap();
        std::os::unix::fs::symlink(&builtin, &target).unwrap();
        replace_dll(&native, &target).unwrap();
        assert_eq!(fs::read_to_string(target).unwrap(), "replacement");
        assert_eq!(fs::read_to_string(builtin).unwrap(), "original");
    }
}

pub fn format_dir_size_quick(path: &Path) -> String {
    let mut total: u64 = 0;
    let mut stack = vec![path.to_path_buf()];
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > 25_000 {
                break;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_file() {
                total += meta.len();
            } else if meta.is_dir() && !meta.file_type().is_symlink() {
                stack.push(entry.path());
            }
        }
    }
    let gb = total as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{gb:.2} GB")
    } else {
        let mb = total as f64 / (1024.0 * 1024.0);
        format!("{mb:.0} MB")
    }
}
