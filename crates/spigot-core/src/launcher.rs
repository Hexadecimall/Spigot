use crate::bottle::BottleInfo;
use crate::config::SpigotConfig;
use crate::diagnose::run_monitored;
use crate::icon_extract::extract_exe_icon;
use crate::runtime::RuntimeInfo;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredApp {
    pub name: String,
    pub exe: PathBuf,
    pub bottle: String,
    pub kind: String,
    pub steam_appid: Option<String>,
    pub icon_image: Option<PathBuf>,
    pub header_image: Option<PathBuf>,
    pub hero_image: Option<PathBuf>,
    pub logo_image: Option<PathBuf>,
}

impl DiscoveredApp {
    pub fn process_key(&self) -> String {
        format!("{} ({})", self.name, self.bottle)
    }
}

pub fn discover_apps(bottle: &BottleInfo) -> Vec<DiscoveredApp> {
    let mut apps = Vec::new();
    let drive_c = bottle.path.join("drive_c");

    // 1. Steam games from appmanifest_*.acf
    let steamapps = drive_c.join("Program Files (x86)/Steam/steamapps");
    if steamapps.is_dir() {
        if let Ok(entries) = fs::read_dir(&steamapps) {
            for entry in entries.flatten() {
                let path = entry.path();
                let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if fname.starts_with("appmanifest_") && fname.ends_with(".acf") {
                    if let Some(app) = parse_steam_manifest(&path, &steamapps, &bottle.name) {
                        apps.push(app);
                    }
                }
            }
        }
    }

    // 2. Well-known & user-installed apps
    let steam_exe = drive_c.join("Program Files (x86)/Steam/steam.exe");
    if steam_exe.is_file() {
        let icon_image = extract_exe_icon(&steam_exe);
        apps.push(DiscoveredApp {
            name: "Steam".to_string(),
            exe: steam_exe,
            bottle: bottle.name.clone(),
            kind: "app".to_string(),
            steam_appid: None,
            icon_image,
            header_image: None,
            hero_image: None,
            logo_image: None,
        });
    }

    // Scan users/*/AppData/Local/Programs/*/*.exe
    if let Ok(users) = fs::read_dir(drive_c.join("users")) {
        for user in users.flatten() {
            let programs = user.path().join("AppData/Local/Programs");
            if let Ok(dirs) = fs::read_dir(programs) {
                for dir in dirs.flatten() {
                    if dir.path().is_dir() {
                        if let Some(exe) = pick_main_exe(&dir.path()) {
                            let name = dir
                                .file_name()
                                .to_str()
                                .unwrap_or("App")
                                .to_string();
                            let icon_image = extract_exe_icon(&exe);
                            apps.push(DiscoveredApp {
                                name,
                                exe,
                                bottle: bottle.name.clone(),
                                kind: "app".to_string(),
                                steam_appid: None,
                                icon_image,
                                header_image: None,
                                hero_image: None,
                                logo_image: None,
                            });
                        }
                    }
                }
            }
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

fn parse_steam_manifest(manifest: &Path, steamapps: &Path, bottle: &str) -> Option<DiscoveredApp> {
    let raw = fs::read_to_string(manifest).ok()?;
    let appid = extract_acf_value(&raw, "appid")?;
    let name = extract_acf_value(&raw, "name")?;
    let installdir = extract_acf_value(&raw, "installdir")?;
    if name.eq_ignore_ascii_case("Steamworks Common Redistributables") {
        return None;
    }
    let game_dir = steamapps.join("common").join(&installdir);
    let exe = pick_main_exe(&game_dir)?;
    let cache_dir = steamapps
        .parent()
        .map(|s| s.join("appcache/librarycache").join(&appid));
    let find_art = |names: &[&str]| -> Option<PathBuf> {
        let dir = cache_dir.as_ref()?;
        names
            .iter()
            .map(|n| dir.join(n))
            .find(|p| p.is_file())
    };
    let header_image = find_art(&["library_header.jpg", "header.jpg"]);
    let hero_image = find_art(&["library_hero.jpg"]);
    let logo_image = find_art(&["logo.png"]);
    let icon_image = extract_exe_icon(&exe);

    Some(DiscoveredApp {
        name,
        exe,
        bottle: bottle.to_string(),
        kind: "steam-game".to_string(),
        steam_appid: Some(appid),
        icon_image,
        header_image,
        hero_image,
        logo_image,
    })
}

fn extract_acf_value(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(&needle) {
            let rest = rest.trim();
            if let Some(inner) = rest.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
                return Some(inner.to_string());
            }
        }
    }
    None
}

fn pick_main_exe(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut exes: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("exe"))
                    .unwrap_or(false)
        })
        .filter(|p| {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            !name.contains("unins") && !name.contains("crash") && !name.contains("setup")
        })
        .collect();
    exes.sort_by_key(|p| std::cmp::Reverse(fs::metadata(p).map(|m| m.len()).unwrap_or(0)));
    exes.into_iter().next()
}

pub fn build_launch_command(
    cfg: &SpigotConfig,
    rt: &RuntimeInfo,
    bottle: &BottleInfo,
    target: &str,
    extra_args: &[String],
) -> Result<(Command, String)> {
    let exe_path = resolve_target_exe(bottle, target)?;
    let steam = bottle.path.join("drive_c/Program Files (x86)/Steam/steam.exe");
    if cfg.ui.steam_use_uri && exe_path != steam && steam.is_file()
        && let Some(id) = discover_apps(bottle).into_iter()
            .find(|app| app.exe == exe_path).and_then(|app| app.steam_appid)
    {
        let mut args = vec![format!("steam://rungameid/{id}")];
        args.extend_from_slice(extra_args);
        return build_launch_command(cfg, rt, bottle, &steam.to_string_lossy(), &args);
    }
    let stem = exe_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mut args: Vec<String> = Vec::new();
    if let Some(preset) = cfg.presets.get(&stem) {
        for flag in preset {
            let key = flag.split('=').next().unwrap_or(flag);
            let already = extra_args
                .iter()
                .any(|a| a.split('=').next().unwrap_or(a) == key);
            if !already {
                args.push(flag.clone());
            }
        }
    }
    args.extend_from_slice(extra_args);

    let mut cmd = Command::new(&rt.wine_bin);
    cmd.env("WINEPREFIX", &bottle.path);
    match cfg.ui.winedebug.as_str() {
        "quiet" => {
            cmd.env("WINEDEBUG", "-all");
        }
        "verbose" => {
            cmd.env("WINEDEBUG", "+err,+warn,+loaddll");
        }
        _ => {}
    }
    if cfg.ui.metal_hud {
        cmd.env("MTL_HUD_ENABLED", "1");
    }
    if cfg.ui.dxvk_hud {
        cmd.env("DXVK_HUD", "fps");
    }
    if stem == "bsmanager" {
        cmd.env_remove("ELECTRON_RUN_AS_NODE");
    }
    if let Some(parent) = exe_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty() && p.is_dir())
    {
        cmd.current_dir(parent);
    }
    cmd.arg(&exe_path).args(&args);
    Ok((cmd, exe_path.display().to_string()))
}

pub fn launch_app(
    cfg: &SpigotConfig,
    rt: &RuntimeInfo,
    bottle: &BottleInfo,
    target: &str,
    extra_args: &[String],
) -> Result<()> {
    let (cmd, label) = build_launch_command(cfg, rt, bottle, target, extra_args)?;
    run_monitored(cmd, &label)
}

fn resolve_target_exe(bottle: &BottleInfo, target: &str) -> Result<PathBuf> {
    let direct = PathBuf::from(target);
    if direct.is_file() {
        return Ok(std::path::absolute(direct)?);
    }
    let apps = discover_apps(bottle);
    let q = target.to_ascii_lowercase();
    let q_no_exe = q.strip_suffix(".exe").unwrap_or(&q);

    // Exact match on app name, exe stem, or Steam appid
    if let Some(app) = apps.iter().find(|a| {
        a.name.eq_ignore_ascii_case(target)
            || a.steam_appid.as_deref() == Some(target)
            || a.exe
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case(q_no_exe))
                .unwrap_or(false)
    }) {
        return Ok(app.exe.clone());
    }

    // Substring match
    let matches: Vec<&DiscoveredApp> = apps
        .iter()
        .filter(|a| a.name.to_ascii_lowercase().contains(q_no_exe))
        .collect();
    if matches.len() == 1 {
        return Ok(matches[0].exe.clone());
    }
    if matches.len() > 1 {
        let names: Vec<&str> = matches.iter().map(|m| m.name.as_str()).collect();
        bail!("Multiple apps match '{target}': {}", names.join(", "));
    }

    // Fall back to passing raw target (e.g. winecfg, notepad, cmd)
    Ok(PathBuf::from(target))
}
