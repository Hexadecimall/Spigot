use crate::config::{RegisteredRuntime, SpigotConfig, home_dir, runtimes_dir};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeKind {
    SpigotW,
    WineCx,
    Wine,
    Proton,
    WineGptk,
    Barrel,
    CrossOver,
    Custom,
}

impl RuntimeKind {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "spigotw" | "spigot-w" => Self::SpigotW,
            "winecx" | "wine-cx" => Self::WineCx,
            "wine" | "upstream" => Self::Wine,
            "proton" | "ge-proton" => Self::Proton,
            "gptk" | "winegptk" | "wine-gptk" | "whisky" => Self::WineGptk,
            "barrel" | "barrels-wine" => Self::Barrel,
            "crossover" => Self::CrossOver,
            _ => Self::Custom,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SpigotW => "spigotw",
            Self::WineCx => "winecx",
            Self::Wine => "wine",
            Self::Proton => "proton",
            Self::WineGptk => "wine-gptk",
            Self::Barrel => "barrel",
            Self::CrossOver => "crossover",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeInfo {
    pub id: String,
    pub kind: RuntimeKind,
    pub root: PathBuf,
    pub wine_bin: PathBuf,
    pub version: Option<String>,
    pub source: String,
    pub is_default: bool,
}

pub fn find_wine_binary(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    let candidates = [
        path.join("bin/wine64"),
        path.join("bin/wine"),
        path.join("files/bin/wine64"),
        path.join("files/bin/wine"),
        path.join("dist/bin/wine64"),
        path.join("dist/bin/wine"),
        path.join("Contents/SharedSupport/CrossOver/bin/wine"),
        path.join("Contents/Resources/wine/bin/wine64"),
        path.join("Contents/Resources/wine/bin/wine"),
        path.join("Libraries/Wine/bin/wine64"),
        path.join("Libraries/Wine/bin/wine"),
    ];
    if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
        return Some(found);
    }
    // Also inspect one level deep (e.g. extracted *.app or single top-level tarball dir)
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let sub = entry.path();
            if sub.is_dir() {
                for rel in [
                    "bin/wine64",
                    "bin/wine",
                    "files/bin/wine64",
                    "files/bin/wine",
                    "Contents/Resources/wine/bin/wine64",
                    "Contents/Resources/wine/bin/wine",
                ] {
                    let p = sub.join(rel);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

pub fn probe_version(wine_bin: &Path) -> Option<String> {
    let out = Command::new(wine_bin).arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

pub fn discover_runtimes(cfg: &SpigotConfig) -> Result<Vec<RuntimeInfo>> {
    let mut found: Vec<RuntimeInfo> = Vec::new();
    let mut seen_bins: BTreeSet<PathBuf> = BTreeSet::new();

    let mut push_candidate = |id: String, kind: RuntimeKind, root: PathBuf, source: &str| {
        let Some(bin) = find_wine_binary(&root) else {
            return;
        };
        let canonical = fs::canonicalize(&bin).unwrap_or_else(|_| bin.clone());
        if found.iter().any(|r| r.id.eq_ignore_ascii_case(&id)) || !seen_bins.insert(canonical) {
            return;
        }
        let version = probe_version(&bin);
        found.push(RuntimeInfo {
            id,
            kind,
            root,
            wine_bin: bin,
            version,
            source: source.to_string(),
            is_default: false,
        });
    };

    // 1. User-registered runtimes from config.toml
    for reg in &cfg.runtimes {
        push_candidate(
            reg.id.clone(),
            RuntimeKind::parse(&reg.kind),
            reg.path.clone(),
            "registered",
        );
    }

    // 2. Spigot-managed runtimes (~/.spigot/runtimes/*) and system SpigotW
    if let Ok(dir) = runtimes_dir() {
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && !p.file_name().unwrap_or_default().as_encoded_bytes().starts_with(b"."))
                .collect();
            dirs.sort();
            dirs.reverse();
            for path in dirs {
                let id = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("runtime")
                    .to_string();
                let lower = id.to_ascii_lowercase();
                let kind = if lower.starts_with("spigotw") {
                    RuntimeKind::SpigotW
                } else if lower.starts_with("winecx") {
                    RuntimeKind::WineCx
                } else if lower.contains("proton") {
                    RuntimeKind::Proton
                } else if lower.contains("gptk") {
                    RuntimeKind::WineGptk
                } else if lower.contains("barrel") {
                    RuntimeKind::Barrel
                } else {
                    RuntimeKind::Wine
                };
                push_candidate(id, kind, path, "spigot");
            }
        }
    }
    scan_prefixed_dir(
        Path::new("/usr/local/lib"),
        "spigotw-",
        RuntimeKind::SpigotW,
        "system",
        &mut push_candidate,
    );

    // 3. WineCX (/usr/local/lib/winecx-current and /usr/local/lib/winecx-*)
    let winecx_current = PathBuf::from("/usr/local/lib/winecx-current");
    if winecx_current.exists() {
        let resolved = fs::canonicalize(&winecx_current).unwrap_or_else(|_| winecx_current.clone());
        let id = resolved
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("winecx-current")
            .to_string();
        push_candidate(id, RuntimeKind::WineCx, resolved, "discovered");
    }
    scan_prefixed_dir(
        Path::new("/usr/local/lib"),
        "winecx-",
        RuntimeKind::WineCx,
        "discovered",
        &mut push_candidate,
    );

    // 4. Barrel's Wine
    if let Ok(home) = home_dir() {
        let barrel_paths = [
            home.join("Library/Application Support/Barrel/Wine"),
            home.join("Library/Application Support/Barrel/Libraries/Wine"),
            PathBuf::from("/Applications/Barrel.app"),
        ];
        for p in barrel_paths {
            if p.exists() {
                push_candidate("barrel-wine".to_string(), RuntimeKind::Barrel, p, "discovered");
            }
        }

        // 5. Whisky / GPTK
        let gptk_paths = [
            home.join("Library/Application Support/com.isaacmarovitz.Whisky/Libraries/Wine"),
            PathBuf::from("/opt/homebrew/opt/game-porting-toolkit"),
            PathBuf::from("/usr/local/opt/game-porting-toolkit"),
        ];
        for (idx, p) in gptk_paths.into_iter().enumerate() {
            if p.exists() {
                let id = if idx == 0 {
                    "whisky-gptk".to_string()
                } else {
                    "wine-gptk".to_string()
                };
                push_candidate(id, RuntimeKind::WineGptk, p, "discovered");
            }
        }
    }

    // 6. CrossOver
    let crossover = PathBuf::from("/Applications/CrossOver.app");
    if crossover.exists() {
        push_candidate(
            "crossover".to_string(),
            RuntimeKind::CrossOver,
            crossover,
            "discovered",
        );
    }

    // 7. Upstream Wine (Linux system / macOS Homebrew / Wine*.app)
    for p in [
        PathBuf::from("/usr/bin/wine64"),
        PathBuf::from("/usr/bin/wine"),
        PathBuf::from("/opt/homebrew/bin/wine64"),
        PathBuf::from("/opt/homebrew/bin/wine"),
        PathBuf::from("/Applications/Wine Stable.app"),
        PathBuf::from("/Applications/Wine Devel.app"),
        PathBuf::from("/Applications/Wine Staging.app"),
    ] {
        if p.exists() {
            let id = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("wine")
                .to_ascii_lowercase()
                .replace(' ', "-");
            push_candidate(id, RuntimeKind::Wine, p, "discovered");
        }
    }

    // 8. Linux Proton / GE-Proton / Lutris / Bottles runners
    if let Ok(home) = home_dir() {
        for dir in [
            home.join(".steam/root/compatibilitytools.d"),
            home.join(".local/share/Steam/compatibilitytools.d"),
            home.join(".local/share/Steam/steamapps/common"),
        ] {
            scan_prefixed_dir(&dir, "Proton", RuntimeKind::Proton, "discovered", &mut push_candidate);
            scan_prefixed_dir(&dir, "GE-Proton", RuntimeKind::Proton, "discovered", &mut push_candidate);
        }
        for dir in [
            home.join(".local/share/lutris/runners/wine"),
            home.join(".local/share/bottles/runners"),
        ] {
            scan_prefixed_dir(&dir, "", RuntimeKind::Wine, "discovered", &mut push_candidate);
        }
    }

    mark_default(&mut found, cfg.default_runtime.as_deref());
    Ok(found)
}

fn mark_default(found: &mut [RuntimeInfo], default_id: Option<&str>) {
    let index = default_id.and_then(|id| found.iter().position(|r| r.id.eq_ignore_ascii_case(id))).unwrap_or(0);
    if let Some(rt) = found.get_mut(index) {
        rt.is_default = true;
    }
}

fn scan_prefixed_dir<F>(
    dir: &Path,
    prefix: &str,
    kind: RuntimeKind,
    source: &str,
    push: &mut F,
) where
    F: FnMut(String, RuntimeKind, PathBuf, &str),
{
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with(prefix) && n != format!("{prefix}current"))
                    .unwrap_or(false)
        })
        .collect();
    dirs.sort();
    dirs.reverse();
    for path in dirs {
        let id = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("runtime")
            .to_string();
        push(id, kind, path, source);
    }
}

pub fn resolve_runtime(cfg: &SpigotConfig, requested: Option<&str>) -> Result<RuntimeInfo> {
    let runtimes = discover_runtimes(cfg)?;
    Ok(select_runtime(&runtimes, requested)?.clone())
}

pub fn select_runtime<'a>(runtimes: &'a [RuntimeInfo], requested: Option<&str>) -> Result<&'a RuntimeInfo> {
    if runtimes.is_empty() {
        bail!("No Wine runtimes found. Install one or register one with `spigot runtime add`.");
    }
    if let Some(req) = requested {
        if let Some(rt) = runtimes
            .iter()
            .find(|r| r.id.eq_ignore_ascii_case(req))
            .or_else(|| runtimes.iter().find(|r| r.kind.as_str().eq_ignore_ascii_case(req)))
        {
            return Ok(rt);
        }
        bail!("Runtime '{req}' not found. Run `spigot runtime list` to see available runtimes.");
    }
    if let Some(rt) = runtimes.iter().find(|r| r.is_default) {
        return Ok(rt);
    }
    Ok(&runtimes[0])
}

pub fn register_runtime(cfg: &mut SpigotConfig, id: String, kind: RuntimeKind, path: PathBuf) -> Result<()> {
    let path = std::path::absolute(&path).context("Cannot resolve runtime path")?;
    if id.trim().is_empty() || cfg.runtimes.iter().any(|r| r.id.eq_ignore_ascii_case(&id)) {
        bail!("Choose a unique, nonempty runtime ID");
    }
    let Some(bin) = find_wine_binary(&path) else {
        bail!(
            "Could not find a wine/wine64 binary under {}",
            path.display()
        );
    };
    let version = Some(probe_version(&bin).context("The selected Wine executable failed its --version check")?);
    let canonical = fs::canonicalize(&bin)?;
    for rt in discover_runtimes(cfg)? {
        if rt.id.eq_ignore_ascii_case(&id) || fs::canonicalize(&rt.wine_bin).ok().as_ref() == Some(&canonical) {
            bail!("Runtime already available as '{}'.", rt.id);
        }
    }
    cfg.runtimes.push(RegisteredRuntime {
        id,
        kind: kind.as_str().to_string(),
        path,
        version,
    });
    cfg.save()
}

pub fn remove_runtime(cfg: &mut SpigotConfig, id: &str) -> Result<bool> {
    if !cfg.runtimes.iter().any(|r| r.id.eq_ignore_ascii_case(id)) {
        return Ok(false);
    }
    check_runtime_usage(cfg, id)?;
    let before = cfg.runtimes.len();
    cfg.runtimes.retain(|r| !r.id.eq_ignore_ascii_case(id));
    if cfg
        .default_runtime
        .as_deref()
        .map(|d| d.eq_ignore_ascii_case(id))
        .unwrap_or(false)
    {
        cfg.default_runtime = None;
    }
    cfg.save()?;
    Ok(cfg.runtimes.len() != before)
}

pub fn set_default_runtime(cfg: &mut SpigotConfig, id: &str) -> Result<RuntimeInfo> {
    let rt = resolve_runtime(cfg, Some(id))?;
    cfg.default_runtime = Some(rt.id.clone());
    cfg.save()?;
    Ok(RuntimeInfo { is_default: true, ..rt })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub channel: String,
    pub name: String,
    pub kind: RuntimeKind,
    pub platform: String,
    pub repo: String,
    pub description: String,
}

pub fn runtime_catalog() -> Vec<CatalogEntry> {
    vec![
        CatalogEntry {
            channel: "winecx".into(),
            name: "WineCX (GPTK / MoltenVK)".into(),
            kind: RuntimeKind::WineCx,
            platform: "macos".into(),
            repo: "dappermint/winecx-gptk".into(),
            description: "CrossOver-based Wine runtime for macOS with MoltenVK and gaming patches.".into(),
        },
        CatalogEntry {
            channel: "wine-staging".into(),
            name: "Wine Staging (macOS)".into(),
            kind: RuntimeKind::Wine,
            platform: "macos".into(),
            repo: "Gcenx/macOS_Wine_builds".into(),
            description: "Official Gcenx macOS Wine Staging build with experimental patches.".into(),
        },
        CatalogEntry {
            channel: "wine-devel".into(),
            name: "Wine Devel (macOS)".into(),
            kind: RuntimeKind::Wine,
            platform: "macos".into(),
            repo: "Gcenx/macOS_Wine_builds".into(),
            description: "Latest bi-weekly upstream Wine development build for macOS.".into(),
        },
        CatalogEntry {
            channel: "ge-proton".into(),
            name: "GE-Proton (Linux)".into(),
            kind: RuntimeKind::Proton,
            platform: "linux".into(),
            repo: "GloriousEggroll/proton-ge-custom".into(),
            description: "Community Proton build for Linux with media codecs, DXVK, and game fixes.".into(),
        },
    ]
}

fn fetch_github_json(url: &str) -> Result<serde_json::Value> {
    let out = Command::new("curl")
        .args(["-fsSL", "--retry", "2", "-H", "Accept: application/vnd.github+json", url])
        .output()
        .context("Failed to execute curl")?;
    if !out.status.success() {
        bail!(
            "GitHub API request failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

pub(crate) fn verify_sha256_file(path: &Path, expected_hex: &str) -> Result<()> {
    let out = if cfg!(target_os = "macos") {
        Command::new("shasum").args(["-a", "256"]).arg(path).output()
    } else {
        Command::new("sha256sum").arg(path).output()
    }
    .context("Failed to run SHA-256 verification tool")?;
    if !out.status.success() {
        bail!("SHA-256 verification command failed");
    }
    let actual = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let expected = expected_hex
        .strip_prefix("sha256:")
        .unwrap_or(expected_hex)
        .to_ascii_lowercase();
    if actual != expected {
        bail!("Archive checksum mismatch (expected {expected}, got {actual})");
    }
    Ok(())
}

/// Download, verify, and install a real runtime from GitHub Releases into `~/.spigot/runtimes/`.
pub fn install_catalog_runtime<F>(channel: &str, mut log: F) -> Result<RuntimeInfo>
where
    F: FnMut(&str),
{
    let rt_root = runtimes_dir()?;
    fs::create_dir_all(&rt_root)?;
    let channel = if channel.eq_ignore_ascii_case("proton") { "ge-proton" } else { channel };
    let entry = runtime_catalog().into_iter()
        .find(|e| e.channel.eq_ignore_ascii_case(channel))
        .with_context(|| format!("Unknown runtime channel '{channel}'"))?;
    if entry.platform != std::env::consts::OS {
        bail!("{} requires {}.", entry.name, entry.platform);
    }

    let (install_id, kind, asset_url, digest, archive_ext, winecx_subpath) = match channel
        .to_ascii_lowercase()
        .as_str()
    {
        "winecx" => {
            log("Checking latest WineCX release (dappermint/winecx-gptk)…");
            let (tag, url, digest) = check_winecx_latest()?;
            let ver = tag.strip_prefix("runtime-v").unwrap_or(&tag);
            (format!("winecx-{ver}"), RuntimeKind::WineCx, url, digest, "tar.gz", true)
        }
        "wine-staging" | "wine-devel" => {
            let flavour = channel.to_ascii_lowercase();
            log(&format!("Checking latest Gcenx macOS {flavour} release…"));
            let rels = fetch_github_json(
                "https://api.github.com/repos/Gcenx/macOS_Wine_builds/releases?per_page=5",
            )?;
            let arr = rels.as_array().context("Unexpected GitHub releases response")?;
            let mut picked = None;
            for r in arr {
                let tag = r["tag_name"].as_str().unwrap_or("latest");
                if let Some(assets) = r["assets"].as_array() {
                    if let Some(a) = assets.iter().find(|a| {
                        a["name"]
                            .as_str()
                            .map(|n| n.starts_with(&flavour) && n.ends_with(".tar.xz"))
                            .unwrap_or(false)
                    }) {
                        let url = a["browser_download_url"].as_str().unwrap_or("").to_string();
                        let digest = a["digest"].as_str().map(|s| s.to_string());
                        picked = Some((format!("{flavour}-{tag}"), url, digest));
                        break;
                    }
                }
            }
            let (id, url, digest) = picked.with_context(|| {
                format!("Could not find a {flavour} macOS .tar.xz asset in recent releases")
            })?;
            (id, RuntimeKind::Wine, url, digest, "tar.xz", false)
        }
        "ge-proton" | "proton" => {
            log("Checking latest GE-Proton release (GloriousEggroll/proton-ge-custom)…");
            let rel = fetch_github_json(
                "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest",
            )?;
            let tag = rel["tag_name"]
                .as_str()
                .context("Missing tag_name for GE-Proton")?
                .to_string();
            let arch_suffix = format!("-{}.tar.gz", std::env::consts::ARCH);
            let asset = rel["assets"]
                .as_array()
                .and_then(|arr| {
                    arr.iter().find(|a| {
                        a["name"]
                            .as_str()
                            .map(|n| n.ends_with(&arch_suffix) || (std::env::consts::ARCH == "x86_64" && n == format!("{tag}.tar.gz")))
                            .unwrap_or(false)
                    })
                })
                .context("GE-Proton release is missing .tar.gz archive")?;
            let url = asset["browser_download_url"]
                .as_str()
                .context("Missing download URL")?
                .to_string();
            let digest = asset["digest"].as_str().map(|s| s.to_string());
            (tag, RuntimeKind::Proton, url, digest, "tar.gz", false)
        }
        other => bail!(
            "Unknown runtime channel '{other}'. Available channels: winecx, wine-staging, wine-devel, ge-proton."
        ),
    };

    if install_id.starts_with('.') || install_id.is_empty()
        || !install_id.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b))
    {
        bail!("Invalid runtime release ID: {install_id}");
    }
    let _lock = lock_runtimes(&rt_root)?;
    let target_dir = rt_root.join(&install_id);
    let cfg = SpigotConfig::load()?;
    if let Some(rt) = discover_runtimes(&cfg)?.into_iter().find(|rt| rt.id.eq_ignore_ascii_case(&install_id)) {
        if rt.kind != kind || rt.version.is_none() {
            bail!("Runtime ID '{install_id}' is already in use. Check its path and version.");
        }
        log(&format!("Runtime '{install_id}' is already available at {}.", rt.root.display()));
        return Ok(rt);
    }
    if target_dir.try_exists()? {
        bail!("{} already exists but has no usable Wine executable.", target_dir.display());
    }
    let expected = digest.filter(|d| d.strip_prefix("sha256:").is_some_and(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())))
        .context("Release has no valid SHA-256 checksum")?;
    let stage = tempfile::Builder::new().prefix(".install-").tempdir_in(&rt_root)?;
    let stage = stage.path();
    let archive_path = stage.join(format!("runtime.{archive_ext}"));

    log(&format!("Downloading {install_id}…"));
    let dl = Command::new("curl")
        .args(["-fsSL", "--retry", "2", "--connect-timeout", "20", "--speed-limit", "1024", "--speed-time", "90", "-o"])
        .arg(&archive_path)
        .arg(&asset_url)
        .status()
        .context("Failed to run curl download")?;
    if !dl.success() {
        bail!("Download failed for {install_id}");
    }

    log("Verifying SHA-256 checksum…");
    verify_sha256_file(&archive_path, &expected)?;

    log(&format!("Extracting {install_id} into ~/.spigot/runtimes/…"));
    let extract_dir = stage.join("extracted");
    fs::create_dir_all(&extract_dir)?;
    let mut tar = Command::new("tar");
    if archive_ext == "tar.xz" {
        tar.arg("-xJf");
    } else {
        tar.arg("-xzf");
    }
    tar.arg(&archive_path).arg("-C").arg(&extract_dir);
    if winecx_subpath {
        tar.arg("Libraries/Wine");
    }
    let st = tar.status().context("Failed to execute tar")?;
    if !st.success() {
        bail!("Failed to extract archive for {install_id}");
    }

    let source_dir = if winecx_subpath {
        extract_dir.join("Libraries/Wine")
    } else {
        // If archive extracted a single top-level directory, unwrap it neatly
        let kids: Vec<PathBuf> = fs::read_dir(&extract_dir)?
            .flatten()
            .map(|e| e.path())
            .collect();
        if kids.len() == 1 && kids[0].is_dir() && !kids[0].to_string_lossy().ends_with(".app") {
            kids[0].clone()
        } else {
            extract_dir.clone()
        }
    };

    let staged_bin = find_wine_binary(&source_dir).context("Archive contains no Wine executable")?;
    if !staged_bin.canonicalize()?.starts_with(source_dir.canonicalize()?) {
        bail!("Wine executable points outside the extracted runtime");
    }
    let bin = target_dir.join(staged_bin.strip_prefix(&source_dir)?);
    let version = Some(probe_version(&staged_bin).context("Downloaded Wine failed its --version check")?);
    fs::rename(&source_dir, &target_dir).context("Could not publish the verified runtime")?;
    log(&format!(
        "Installed '{install_id}' ({}) successfully.",
        version.as_deref().unwrap_or("ready")
    ));

    Ok(RuntimeInfo {
        id: install_id,
        kind,
        root: target_dir,
        wine_bin: bin,
        version,
        source: "spigot".into(),
        is_default: false,
    })
}

fn lock_runtimes(root: &Path) -> Result<fs::File> {
    let file = fs::File::options().create(true).append(true).open(root.join(".runtime.lock"))?;
    file.try_lock().context("Another runtime operation is in progress")?;
    Ok(file)
}

fn check_runtime_usage(cfg: &SpigotConfig, id: &str) -> Result<()> {
    if let Some(b) = cfg.bottles.iter().find(|b| b.runtime.as_deref().is_some_and(|r| r.eq_ignore_ascii_case(id))) {
        bail!("Bottle '{}' uses {id}. Select another runtime for it first.", b.name);
    }
    Ok(())
}

pub fn uninstall_runtime(cfg: &mut SpigotConfig, rt: &RuntimeInfo) -> Result<()> {
    let root = runtimes_dir()?;
    let _lock = lock_runtimes(&root)?;
    check_runtime_usage(cfg, &rt.id)?;
    if rt.source == "registered" {
        if !remove_runtime(cfg, &rt.id)? {
            bail!("Runtime registration no longer exists");
        }
        return Ok(());
    }
    if rt.source != "spigot" || rt.root.parent() != Some(root.as_path())
        || rt.root.file_name() != Some(rt.id.as_ref()) || rt.root.is_symlink()
    {
        bail!("'{}' is externally managed. Spigot cannot uninstall it.", rt.id);
    }
    let quarantine = tempfile::Builder::new().prefix(".uninstall-").tempdir_in(&root)?;
    let removed = quarantine.path().join("runtime");
    fs::rename(&rt.root, &removed)?;
    if cfg.default_runtime.as_deref().is_some_and(|d| d.eq_ignore_ascii_case(&rt.id)) {
        let old = cfg.default_runtime.take();
        if let Err(error) = cfg.save() {
            cfg.default_runtime = old;
            let backup = quarantine.keep();
            fs::rename(backup.join("runtime"), &rt.root)?;
            return Err(error);
        }
    }
    quarantine.close().context("Failed to remove runtime files")?;
    Ok(())
}

/// Check latest WineCX release metadata from GitHub (dappermint/winecx-gptk).
pub fn check_winecx_latest() -> Result<(String, String, Option<String>)> {
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--retry",
            "2",
            "https://api.github.com/repos/dappermint/winecx-gptk/releases/latest",
        ])
        .output()
        .context("Failed to run curl to check WineCX releases")?;
    if !out.status.success() {
        bail!(
            "GitHub release check failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let tag = v["tag_name"]
        .as_str()
        .context("Missing tag_name in release JSON")?
        .to_string();
    let asset = v["assets"]
        .as_array()
        .and_then(|arr| arr.iter().find(|a| a["name"].as_str() == Some("Libraries.tar.gz")))
        .context("Release is missing Libraries.tar.gz asset")?;
    let url = asset["browser_download_url"]
        .as_str()
        .context("Missing browser_download_url")?
        .to_string();
    let digest = asset["digest"].as_str().map(|s| s.to_string());
    Ok((tag, url, digest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_id_beats_kind_and_missing_binding_is_an_error() {
        let first = RuntimeInfo {
            id: "wine-devel".into(),
            kind: RuntimeKind::Wine,
            root: PathBuf::new(),
            wine_bin: PathBuf::new(),
            version: None,
            source: "test".into(),
            is_default: true,
        };
        let second = RuntimeInfo {
            id: "wine".into(),
            is_default: false,
            ..first.clone()
        };
        let all = [first, second];
        assert_eq!(select_runtime(&all, Some("Wine")).unwrap().id, "wine");
        assert_eq!(select_runtime(&all, None).unwrap().id, "wine-devel");
        assert!(select_runtime(&all, Some("missing")).is_err());
    }
}
