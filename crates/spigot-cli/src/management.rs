use super::*;
use anyhow::Context;
use serde_json::{Value, json};
pub use spigot_core::bottle::{
    clone_bottle, delete_bottle, format_dir_size_quick, kill_bottle_processes, list_dll_overrides,
    remove_dll_override, reveal_in_file_manager,
};
use spigot_core::{config, diagnose::list_crash_logs, launcher::DiscoveredApp};
use std::io::{Read, Write};

#[derive(Clone, ValueEnum)]
pub enum Template {
    Clean,
    Gaming,
    Apps,
}

#[derive(Subcommand)]
pub enum SettingsAction {
    /// List all shared preferences
    List,
    /// Read a preference
    Get { key: String },
    /// Set a preference by name (use on/off for switches)
    Set { key: String, value: String },
}

#[derive(Subcommand)]
pub enum AppAction {
    /// Pin an app by name or Steam ID
    Pin { name: String },
    /// Remove a pin by name
    Unpin { name: String },
    /// Open the application's folder
    Reveal { name: String },
    /// Show executable and artwork paths
    Info { name: String },
}

pub fn output(json: bool, value: Value, plain: String) {
    if json {
        println!("{value:#}")
    } else {
        println!("{plain}")
    }
}

fn set_preference(prefs: &mut config::UiPreferences, key: &str, raw: &str) -> Result<()> {
    let mut data = serde_json::to_value(&*prefs)?;
    let field = data
        .get_mut(key)
        .context("Unknown preference. See spigot settings list")?;
    *field = if field.is_boolean() {
        match raw.to_ascii_lowercase().as_str() {
            "on" | "true" | "1" => true.into(),
            "off" | "false" | "0" => false.into(),
            _ => bail!("Expected on or off"),
        }
    } else {
        let allowed: &[&str] = match key {
            "accent" => &[
                "Fluent Cyan",
                "Cobalt",
                "Emerald",
                "Amber",
                "Rose",
                "Violet",
            ],
            "transparency" => &["subtle", "balanced", "frosted"],
            "apps_layout" => &["grid", "list"],
            "winedebug" => &["normal", "quiet", "verbose"],
            _ => bail!("Use spigot apps pin or unpin to change pinned apps"),
        };
        let Some(choice) = allowed.iter().find(|v| v.eq_ignore_ascii_case(raw)) else {
            bail!("Choose one of {}", allowed.join(", "))
        };
        json!(choice)
    };
    *prefs = serde_json::from_value(data)?;
    Ok(())
}

pub fn preferences(cfg: &mut SpigotConfig, action: SettingsAction, json: bool) -> Result<()> {
    let key = match action {
        SettingsAction::List => None,
        SettingsAction::Get { key } => Some(key.replace('-', "_")),
        SettingsAction::Set { key, value } => {
            let key = key.replace('-', "_");
            set_preference(&mut cfg.ui, &key, &value)?;
            cfg.save()?;
            Some(key)
        }
    };
    let data = serde_json::to_value(&cfg.ui)?;
    if let Some(key) = key {
        let v = data
            .get(&key)
            .context("Unknown preference. See spigot settings list")?;
        output(
            json,
            v.clone(),
            v.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| v.to_string()),
        );
    } else if json {
        println!("{data:#}")
    } else {
        for (k, v) in data.as_object().unwrap() {
            println!("{k:<27} {v}");
        }
    }
    Ok(())
}

pub fn app_action(
    cfg: &mut SpigotConfig,
    action: AppAction,
    apps: &[DiscoveredApp],
    json: bool,
) -> Result<()> {
    let name = match &action {
        AppAction::Pin { name }
        | AppAction::Unpin { name }
        | AppAction::Reveal { name }
        | AppAction::Info { name } => name,
    };
    let mut matches = apps
        .iter()
        .filter(|a| a.name.eq_ignore_ascii_case(name) || a.steam_appid.as_ref() == Some(name));
    let found = matches.next();
    if matches.next().is_some()
        && matches!(action, AppAction::Reveal { .. } | AppAction::Info { .. })
    {
        bail!("Specify --bottle to select an installation")
    }
    let pins = &mut cfg.ui.pinned_apps;
    let canonical = found.map(|a| &a.name).unwrap_or(name);
    match action {
        AppAction::Unpin { .. } => pins.retain(|n| !n.eq_ignore_ascii_case(canonical)),
        _ => {
            let app = found.context("No matching app. See spigot apps")?;
            match action {
                AppAction::Reveal { .. } => {
                    return reveal_in_file_manager(app.exe.parent().context("Missing parent")?);
                }
                AppAction::Info { .. } => {
                    println!("{}", serde_json::to_string_pretty(app)?);
                    return Ok(());
                }
                _ => {
                    if !pins.iter().any(|n| n.eq_ignore_ascii_case(canonical)) {
                        pins.push(canonical.clone());
                    }
                }
            }
        }
    }
    cfg.save()?;
    output(
        json,
        json!(cfg.ui.pinned_apps),
        format!("Pinned: {}", cfg.ui.pinned_apps.join(", ")),
    );
    Ok(())
}

pub fn logs(index: Option<usize>, reveal: bool, json: bool) -> Result<()> {
    if reveal {
        return reveal_in_file_manager(&config::logs_dir()?);
    }
    let logs = list_crash_logs();
    if let Some(i) = index {
        let log = i
            .checked_sub(1)
            .and_then(|i| logs.get(i))
            .context("Unknown log number. See spigot logs")?;
        let raw = std::fs::read_to_string(&log.path)?;
        output(
            json,
            json!({"report":log,"text":raw}),
            format!(
                "{}\n{}",
                format_diagnosis_colored(&log.diagnosis, Paint::stdout().0),
                raw
            ),
        );
    } else if json {
        println!("{}", serde_json::to_string_pretty(&logs)?)
    } else {
        for (i, log) in logs.iter().enumerate() {
            println!("{}  {}  {}", i + 1, log.filename, log.diagnosis.category)
        }
        if logs.is_empty() {
            println!("No recorded crashes.")
        }
    }
    Ok(())
}

pub fn desktop(request: &str, json: bool) -> Result<()> {
    let mut stream =
        std::os::unix::net::UnixStream::connect(config::spigot_dir()?.join("session/control"))
            .context("Start spigot gui to access its session")?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(3)))?;
    stream.write_all(request.as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw)?;
    let lines: Vec<String> = serde_json::from_str(&raw)?;
    if lines.is_empty() && request.starts_with("stop ") {
        bail!("No such task. See spigot running")
    }
    output(json, json!(lines), lines.join("\n"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_validate_before_writing() {
        let mut p = config::UiPreferences::default();
        set_preference(&mut p, "steam_use_uri", "on").unwrap();
        assert!(p.steam_use_uri);
        assert!(set_preference(&mut p, "steam_use_uri", "sometimes").is_err());
        assert!(set_preference(&mut p, "accent", "unknown").is_err());
        assert!(set_preference(&mut p, "pinned_apps", "[]").is_err());
        assert!(p.steam_use_uri);
    }
    #[test]
    fn command_tree() {
        Cli::command().debug_assert();
    }
}
