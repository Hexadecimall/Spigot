use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpigotConfig {
    pub default_runtime: Option<String>,
    pub default_bottle: Option<String>,
    #[serde(default)]
    pub runtimes: Vec<RegisteredRuntime>,
    #[serde(default)]
    pub bottles: Vec<RegisteredBottle>,
    #[serde(default = "default_presets")]
    pub presets: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub ui: UiPreferences,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiPreferences {
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_layout")]
    pub apps_layout: String,
    #[serde(default = "default_true")]
    pub background_while_running: bool,
    #[serde(default = "default_true")]
    pub remember_window: bool,
    #[serde(default)]
    pub show_other_os_settings: bool,
    #[serde(default)]
    pub steam_use_uri: bool,
    #[serde(default)]
    pub group_runtimes: bool,
    #[serde(default = "default_winedebug")]
    pub winedebug: String,
    #[serde(default)]
    pub metal_hud: bool,
    #[serde(default)]
    pub dxvk_hud: bool,
    #[serde(default = "default_transparency")]
    pub transparency: String,
    #[serde(default)]
    pub pinned_apps: Vec<String>,
}

fn default_accent() -> String {
    "Fluent Cyan".to_string()
}
fn default_layout() -> String {
    "grid".to_string()
}
fn default_winedebug() -> String {
    "normal".to_string()
}
fn default_transparency() -> String {
    "balanced".to_string()
}
fn default_true() -> bool {
    true
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            accent: default_accent(),
            apps_layout: default_layout(),
            background_while_running: true,
            remember_window: true,
            show_other_os_settings: false,
            steam_use_uri: false,
            group_runtimes: false,
            winedebug: default_winedebug(),
            metal_hud: false,
            dxvk_hud: false,
            transparency: default_transparency(),
            pinned_apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisteredRuntime {
    pub id: String,
    pub kind: String,
    pub path: PathBuf,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisteredBottle {
    pub name: String,
    pub path: PathBuf,
    pub runtime: Option<String>,
}

fn default_presets() -> BTreeMap<String, Vec<String>> {
    let mut map = BTreeMap::new();
    map.insert("steam".to_string(), vec!["-cef-force-gpu".to_string()]);
    map.insert(
        "bsmanager".to_string(),
        vec![
            "--use-angle=d3d11".to_string(),
            "--ignore-gpu-blocklist".to_string(),
            "--disable-direct-composition".to_string(),
        ],
    );
    map
}

impl Default for SpigotConfig {
    fn default() -> Self {
        Self {
            default_runtime: None,
            default_bottle: None,
            runtimes: Vec::new(),
            bottles: Vec::new(),
            presets: default_presets(),
            ui: UiPreferences::default(),
        }
    }
}

pub fn home_dir() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME environment variable is not set")
}

pub fn spigot_dir() -> Result<PathBuf> {
    Ok(home_dir()?.join(".spigot"))
}

pub fn config_path() -> Result<PathBuf> {
    Ok(spigot_dir()?.join("config.toml"))
}

pub fn runtimes_dir() -> Result<PathBuf> {
    Ok(spigot_dir()?.join("runtimes"))
}

pub fn bottles_dir() -> Result<PathBuf> {
    Ok(spigot_dir()?.join("bottles"))
}

pub fn dxvk_cache_dir() -> Result<PathBuf> {
    Ok(spigot_dir()?.join("dxvk"))
}

pub fn logs_dir() -> Result<PathBuf> {
    Ok(spigot_dir()?.join("logs"))
}

pub fn cache_dir() -> Result<PathBuf> {
    Ok(spigot_dir()?.join("cache"))
}

pub fn ensure_layout() -> Result<PathBuf> {
    let root = spigot_dir()?;
    for sub in ["runtimes", "bottles", "dxvk", "logs", "cache"] {
        fs::create_dir_all(root.join(sub))?;
    }
    Ok(root)
}

impl SpigotConfig {
    pub fn load() -> Result<Self> {
        ensure_layout()?;
        let path = config_path()?;
        if !path.exists() {
            let cfg = Self::default();
            cfg.save()?;
            return Ok(cfg);
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read config {}", path.display()))?;
        let cfg: Self = toml::from_str(&raw)
            .with_context(|| format!("Failed to parse config {}", path.display()))?;
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        let path = config_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let raw = toml::to_string_pretty(self)?;
        let mut file = tempfile::NamedTempFile::new_in(path.parent().context("Missing config directory")?)?;
        std::io::Write::write_all(&mut file, raw.as_bytes())?;
        file.persist(&path)
            .with_context(|| format!("Failed to write config {}", path.display()))?;
        Ok(())
    }

    pub fn bottle_runtime_override(&self, bottle_name: &str, bottle_path: &Path) -> Option<String> {
        self.bottles
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(bottle_name) || b.path == bottle_path)
            .and_then(|b| b.runtime.clone())
    }
}
