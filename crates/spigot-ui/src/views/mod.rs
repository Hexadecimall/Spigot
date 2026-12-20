pub mod forms;
use spigot_core::bottle::format_dir_size_quick;
pub mod apps;
pub mod bottles;
pub mod diagnostics;
pub mod modals;
pub mod runtimes;
pub mod settings;

use crate::runner::{CrashEvent, ProcessManager};
use crate::theme::{AccentPreset, Theme, TransparencyLevel};
use gpui::{Context, actions};
use spigot_core::bottle::{BottleInfo, DllOverride, discover_bottles, list_dll_overrides};
use spigot_core::config::{SpigotConfig, home_dir};
use spigot_core::diagnose::{CrashLogEntry, list_crash_logs};
use spigot_core::launcher::{DiscoveredApp, build_launch_command, discover_apps};
use spigot_core::runtime::{
    RuntimeInfo, RuntimeKind, select_runtime, check_winecx_latest, discover_runtimes, install_catalog_runtime,
};
use std::path::{Path, PathBuf};
use std::process::Command;

actions!(
    spigot,
    [
        TogglePalette,
        ToggleConsole,
        ToggleSidebar,
        RefreshData,
        NavApps,
        NavBottles,
        NavRuntimes,
        NavDiagnostics,
        NavSettings,
        CloseOverlay,
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Apps,
    Bottles,
    Runtimes,
    Diagnostics,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Bottle,
    Overrides,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleFilter {
    All,
    Errors,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddRuntimeTab {
    Install,
    Local,
}

#[derive(Debug, Clone)]
pub enum ModalState {
    Form(forms::Form),
    None,
    ConfirmDeleteBottle { name: String },
    ConfirmRemoveRuntime { id: String, managed: bool },
    NewBottle { template: String, counter: usize },
    Winetricks { bottle_name: String },
    AddRuntime { tab: AddRuntimeTab, dir: PathBuf, kind: RuntimeKind },
}

pub struct SpigotApp {
    pub section: NavSection,
    pub settings_tab: SettingsTab,
    pub sidebar_collapsed: bool,
    pub sidebar_epoch: u64,
    pub page_epoch: u64,
    pub console_open: bool,
    pub console_epoch: u64,
    pub console_filter: ConsoleFilter,
    pub focus: gpui::FocusHandle,
    pub query: String,
    pub palette_open: bool,
    pub modal: ModalState,

    pub selected_app: Option<usize>,
    pub selected_bottle: usize,
    pub selected_crash: usize,

    pub cfg: SpigotConfig,
    pub runtimes: Vec<RuntimeInfo>,
    pub bottles: Vec<BottleInfo>,
    pub bottle_sizes: Vec<String>,
    pub bottle_overrides: Vec<DllOverride>,
    pub apps: Vec<DiscoveredApp>,
    pub crash_logs: Vec<CrashLogEntry>,
    pub active_crash_toast: Option<CrashEvent>,

    pub runner: ProcessManager,
}

impl SpigotApp {
    pub fn new(focus: gpui::FocusHandle) -> Self {
        let mut app = Self {
            section: NavSection::Apps,
            settings_tab: SettingsTab::General,
            sidebar_collapsed: false,
            sidebar_epoch: 0,
            page_epoch: 0,
            console_open: false,
            console_epoch: 0,
            console_filter: ConsoleFilter::All,
            focus,
            query: String::new(),
            palette_open: false,
            modal: ModalState::None,
            selected_app: None,
            selected_bottle: 0,
            selected_crash: 0,
            cfg: SpigotConfig::default(),
            runtimes: Vec::new(),
            bottles: Vec::new(),
            bottle_sizes: Vec::new(),
            bottle_overrides: Vec::new(),
            apps: Vec::new(),
            crash_logs: Vec::new(),
            active_crash_toast: None,
            runner: ProcessManager::new(),
        };
        if let Err(err)=app.runner.serve(){app.runner.push_line(format!("Desktop session unavailable: {err}"));}
        app.reload();
        app
    }

    pub fn navigate(&mut self, section: NavSection) {
        if self.section != section || self.selected_app.is_some() {
            self.section = section;
            self.selected_app = None;
            self.page_epoch = self.page_epoch.wrapping_add(1);
        }
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        self.sidebar_epoch = self.sidebar_epoch.wrapping_add(1);
    }

    pub fn toggle_console(&mut self) {
        self.console_open = !self.console_open;
        if self.console_open {
            self.console_epoch = self.console_epoch.wrapping_add(1);
        }
    }

    pub fn theme(&self) -> Theme {
        Theme::new(
            AccentPreset::from_name(&self.cfg.ui.accent),
            TransparencyLevel::from_str(&self.cfg.ui.transparency),
        )
    }

    pub fn report_error(&mut self, error: impl std::fmt::Display) {
        self.runner.push_line(format!("[spigot] Error: {error:#}"));
        self.console_open = true;
    }

    pub fn save_config(&mut self) {
        let result = SpigotConfig::load().and_then(|mut latest| {
            latest.ui = self.cfg.ui.clone();
            latest.save()?;
            self.cfg = latest;
            Ok(())
        });
        if let Err(error) = result {
            self.report_error(error);
            self.reload();
        }
    }

    pub fn reload(&mut self) {
        let selected = self.active_bottle().map(|b| b.path.clone());
        let selected_exe = self.selected_app.and_then(|i| self.apps.get(i)).map(|a| a.exe.clone());
        self.cfg = match SpigotConfig::load() {
            Ok(cfg) => cfg,
            Err(error) => {
                self.report_error(error);
                return;
            }
        };
        self.runtimes = discover_runtimes(&self.cfg).unwrap_or_default();
        self.bottles = discover_bottles(&self.cfg).unwrap_or_default();
        self.bottle_sizes = self
            .bottles
            .iter()
            .map(|b| format_dir_size_quick(&b.path))
            .collect();
        self.apps.clear();
        for b in &self.bottles {
            self.apps.extend(discover_apps(b));
        }
        self.selected_bottle = self.bottles.iter().position(|b| Some(&b.path) == selected.as_ref())
            .or_else(|| self.bottles.iter().position(|b| b.is_default)).unwrap_or(0);
        self.selected_app = selected_exe.and_then(|exe| self.apps.iter().position(|a| a.exe == exe));
        self.refresh_overrides();
        self.crash_logs = list_crash_logs();
        if self.selected_crash >= self.crash_logs.len() {
            self.selected_crash = 0;
        }
    }

    pub fn refresh_overrides(&mut self) {
        self.bottle_overrides = self
            .active_bottle()
            .map(list_dll_overrides)
            .unwrap_or_default();
    }

    pub fn active_runtime(&self) -> Option<&RuntimeInfo> {
        let binding = self.active_bottle().and_then(|b| b.runtime.as_deref());
        select_runtime(&self.runtimes, binding).ok()
    }

    fn runtime_for(&mut self, bottle: &BottleInfo) -> Option<RuntimeInfo> {
        match select_runtime(&self.runtimes, bottle.runtime.as_deref()) {
            Ok(rt) => Some(rt.clone()),
            Err(error) => {
                self.report_error(error);
                None
            }
        }
    }

    fn update_bottle(&mut self, bottle: &BottleInfo, change: impl FnOnce(&RuntimeInfo) -> anyhow::Result<()>) {
        let Some(rt) = self.runtime_for(bottle) else { return };
        if let Err(err) = change(&rt) {
            self.report_error(err);
        }
        self.reload();
    }

    fn next_bottle_name(&self, base: &str, start: usize) -> String {
        for num in start.. {
            let name = format!("{base}-{num}");
            if !self.bottles.iter().any(|b| b.name.eq_ignore_ascii_case(&name))
                && !self.cfg.bottles.iter().any(|b| b.name.eq_ignore_ascii_case(&name))
                && !spigot_core::config::bottles_dir().is_ok_and(|dir| dir.join(&name).exists())
            {
                return name;
            }
        }
        unreachable!()
    }

    pub fn active_bottle(&self) -> Option<&BottleInfo> {
        self.bottles
            .get(self.selected_bottle)
            .or_else(|| self.bottles.iter().find(|b| b.is_default))
            .or_else(|| self.bottles.first())
    }

    pub fn is_pinned(&self, name: &str) -> bool {
        self.cfg
            .ui
            .pinned_apps
            .iter()
            .any(|p| p.eq_ignore_ascii_case(name))
    }

    pub fn toggle_pin(&mut self, name: &str) {
        if self.is_pinned(name) {
            self.cfg
                .ui
                .pinned_apps
                .retain(|p| !p.eq_ignore_ascii_case(name));
        } else {
            self.cfg.ui.pinned_apps.push(name.to_string());
        }
        self.save_config();
    }

    pub fn launch_discovered_app(&mut self, app: &DiscoveredApp) {
        let Some(bottle) = self
            .bottles
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(&app.bottle))
            .cloned()
        else {
            self.runner.push_line("No active bottle available.");
            self.console_open = true;
            return;
        };

        let Some(rt) = self.runtime_for(&bottle) else { return };
        let target = app.exe.display().to_string();
        match build_launch_command(&self.cfg, &rt, &bottle, &target, &[]) {
            Ok((cmd, _)) => self.runner.spawn(app.process_key(), cmd),
            Err(e) => {
                self.runner.push_line(format!("Launch error: {e}"));
                self.console_open = true;
            }
        }
    }

    pub fn launch_wine_tool(&mut self, bottle: &BottleInfo, tool: &str, args: &[&str]) {
        let Some(rt) = self.runtime_for(bottle) else {
            return;
        };
        let mut cmd = Command::new(&rt.wine_bin);
        cmd.env("WINEPREFIX", &bottle.path).arg(tool).args(args);
        self.runner.spawn(format!("{tool} ({})", bottle.name), cmd);
    }

    pub fn launch_winetricks_verb(&mut self, bottle: &BottleInfo, verb: &str) {
        self.run_action("Winetricks", &["bottle", "winetricks", &bottle.name, verb]);
    }

    pub fn check_updates_async(&mut self) {
        self.runner.set_update_status("Checking upstream releases…");
        let runner = self.runner.clone();
        std::thread::spawn(move || match check_winecx_latest() {
            Ok((tag, _url, _digest)) => {
                runner.set_update_status(format!(
                    "Spigot v{} · Latest WineCX: {tag}", env!("CARGO_PKG_VERSION")
                ));
                runner.push_line(format!("[updates] Latest WineCX release: {tag}"));
            }
            Err(e) => {
                runner.set_update_status(format!("Update check failed: {e}"));
                runner.push_line(format!("[updates] Error: {e}"));
            }
        });
    }

    pub fn install_runtime_async(&mut self, channel: String) {
        if !self.runner.begin_install(&channel) {
            self.console_open = true;
            return;
        }
        self.runner
            .push_line(format!("[spigot] Starting runtime install: {channel}"));
        self.console_open = true;
        self.console_epoch = self.console_epoch.wrapping_add(1);
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let r_log = runner.clone();
            match install_catalog_runtime(&channel, move |msg| {
                r_log.set_install_status(Some(msg.to_string()));
                r_log.push_line(format!("[runtime] {msg}"));
            }) {
                Ok(rt) => {
                    runner.finish_install(format!(
                        "{} ({}) available at {}",
                        rt.id,
                        rt.version.as_deref().unwrap_or("ready"), rt.root.display()
                    ));
                    runner.request_reload();
                }
                Err(e) => {
                    runner.finish_install(format!("Install failed: {e:#}"));
                    runner.push_line(format!("[runtime] Error: {e}"));
                }
            }
        });
    }

    pub fn poll_background(&mut self, cx: &mut Context<Self>) {
        if self.runner.take_reload() {
            self.reload();
            cx.notify();
        }
        if let Some(crash) = self.runner.take_crash() {
            self.active_crash_toast = Some(crash);
            self.crash_logs = list_crash_logs();
            self.selected_crash = 0;
            cx.notify();
        }
    }

    pub fn open_add_runtime_modal(&mut self) {
        let start = if Path::new("/usr/local/lib").is_dir() {
            PathBuf::from("/usr/local/lib")
        } else {
            home_dir().unwrap_or_else(|_| PathBuf::from("/"))
        };
        self.modal = ModalState::AddRuntime {
            tab: AddRuntimeTab::Install,
            dir: start,
            kind: RuntimeKind::Custom,
        };
    }
}
