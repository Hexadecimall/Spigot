use anyhow::{Result, bail};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use spigot_core::bottle::{
    apply_bottle_settings, create_bottle, discover_bottles, resolve_bottle, run_bottle_tool,
    run_winetricks, set_dll_override, toggle_dxvk,
};
use spigot_core::config::SpigotConfig;
use spigot_core::diagnose::{diagnose_file, diagnose_text, format_diagnosis_colored};
use spigot_core::launcher::{discover_apps, launch_app};
use spigot_core::runtime::{
    RuntimeKind, check_winecx_latest, discover_runtimes, install_catalog_runtime, register_runtime,
    remove_runtime, resolve_runtime, runtime_catalog, set_default_runtime, uninstall_runtime,
};
use std::io::IsTerminal;
use std::path::PathBuf;

mod management;
use management::*;

struct Paint(bool);

impl Paint {
    fn stdout() -> Self {
        Self(std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal())
    }
    fn stderr() -> Self {
        Self(std::env::var_os("NO_COLOR").is_none() && std::io::stderr().is_terminal())
    }
    fn wrap(&self, code: &str, s: &str) -> String {
        if self.0 {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
    fn bold(&self, s: &str) -> String { self.wrap("1", s) }
    fn dim(&self, s: &str) -> String { self.wrap("2", s) }
    fn cyan(&self, s: &str) -> String { self.wrap("36", s) }
    fn bold_cyan(&self, s: &str) -> String { self.wrap("1;36", s) }
    fn green(&self, s: &str) -> String { self.wrap("32", s) }
    fn yellow(&self, s: &str) -> String { self.wrap("33", s) }
    fn red(&self, s: &str) -> String { self.wrap("1;31", s) }
}

#[derive(Parser)]
#[command(name = "spigot", version, disable_help_subcommand = true)]
struct Cli {
    /// Emit structured JSON output (for scripts and native UI integration)
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage compatibility layers (WineCX, Wine, Proton, GPTK, Barrel's Wine, SpigotW)
    Runtime {
        #[command(subcommand)]
        action: RuntimeAction,
    },
    /// Manage Wine bottles / prefixes (DXVK, Retina, DPI, dark mode, overrides, tools)
    Bottle {
        #[command(subcommand)]
        action: BottleAction,
    },
    /// Read or change shared preferences
    Settings { #[command(subcommand)] action: SettingsAction },
    /// Browse saved crashes or show a numbered report
    Logs { index: Option<usize>, #[arg(long)] reveal: bool },
    /// List tasks managed by the open desktop app
    Running,
    /// Stop one desktop task by its exact display name
    Stop { name: String },
    /// Read or clear the desktop console
    Console { #[arg(long)] errors: bool, #[arg(long)] clear: bool },
    /// List discovered Windows apps and Steam games
    Apps {
        #[command(subcommand)]
        action: Option<AppAction>,
        #[arg(long)]
        pinned: bool,
        #[arg(long)]
        search: Option<String>,
        /// Filter to a specific bottle
        #[arg(short, long, global = true)]
        bottle: Option<String>,
    },
    /// Launch a Windows app, Steam game, or executable
    Run {
        /// App name, Steam AppID, or path to .exe
        target: String,
        /// Bottle name or path (defaults to active bottle)
        #[arg(short, long)]
        bottle: Option<String>,
        /// Runtime ID or kind override (e.g. winecx-4.9.0, spigotw, barrel)
        #[arg(short, long)]
        runtime: Option<String>,
        /// Extra arguments passed to the Windows executable
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Manage per-app launch flag presets (e.g. steam, bsmanager)
    Preset {
        #[command(subcommand)]
        action: PresetAction,
    },
    /// Check runtimes, bottles, DXVK, display settings, and apps
    Doctor,
    /// Diagnose a log file or error message in plain English
    Diagnose {
        /// Path to a log file, or raw error text
        input: String,
    },
    /// Launch the Spigot desktop GUI
    Gui,
}

#[derive(Subcommand)]
enum RuntimeAction {
    /// Open the runtime directory
    Reveal { id: String },
    /// List all discovered and registered runtimes
    List,
    /// Set the default runtime
    Use { id: String },
    /// Register a custom Wine / SpigotW / Barrel / GPTK runtime path
    Add {
        id: String,
        path: PathBuf,
        /// Runtime kind: spigotw, winecx, wine, proton, gptk, barrel, crossover, custom
        #[arg(long, default_value = "custom")]
        kind: String,
    },
    /// Unregister a custom runtime
    Remove { id: String },
    /// Download and install a real runtime into ~/.spigot/runtimes (winecx, wine-staging, wine-devel, ge-proton)
    Install {
        /// Runtime channel (omit to list available channels)
        channel: Option<String>,
    },
    /// Uninstall a Spigot-managed runtime from disk (or unregister a custom runtime)
    Uninstall { id: String },
    /// Check latest upstream WineCX release
    CheckUpdates,
}

#[derive(Subcommand)]
enum BottleAction {
    /// Clone a bottle using copy-on-write where supported
    Clone { name: String, new_name: String },
    /// Permanently delete a managed bottle (requires --yes)
    Delete { name: String, #[arg(long)] yes: bool },
    /// Restart a bottle using wineboot
    Restart { name: String },
    /// Stop all Wine processes for this bottle
    Kill { name: String },
    /// Open drive C in the file manager
    Reveal { name: String },
    /// List global and per-application DLL overrides
    Overrides { name: String },
    /// Remove a DLL override
    RemoveOverride { name: String, dll: String, #[arg(long)] app: Option<String> },

    /// List all discovered and managed bottles
    List,
    /// Show detailed settings for a bottle
    Info { name: Option<String> },
    /// Create a new Spigot-managed bottle
    Create {
        name: String,
        #[arg(long, value_enum, default_value="clean")]
        template: Template,
        #[arg(short, long)]
        runtime: Option<String>,
    },
    /// Configure bottle display, theme, or runtime binding
    Set {
        name: String,
        #[arg(long)]
        retina: Option<Toggle>,
        #[arg(long)]
        dpi: Option<u32>,
        #[arg(long)]
        dark: Option<Toggle>,
        #[arg(long)]
        runtime: Option<String>,
    },
    /// Enable or disable global 64-bit DXVK (d3d11) in a bottle
    Dxvk {
        name: String,
        state: Toggle,
    },
    /// Set a global or per-app Wine DLL override
    Override {
        name: String,
        dll: String,
        /// Override mode, e.g. native,builtin | builtin | native | disabled
        mode: String,
        /// Apply only to a specific executable (e.g. cursorblade_1.0.exe)
        #[arg(long)]
        app: Option<String>,
    },
    /// Run a Wine built-in tool (winecfg, regedit, cmd, explorer, wineboot)
    Tool {
        name: String,
        tool: String,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Run upstream Winetricks on demand without permanent installation
    Winetricks {
        name: String,
        #[arg(required = true)]
        verbs: Vec<String>,
    },
}

#[derive(Subcommand)]
enum PresetAction {
    /// List configured launch presets
    List,
    /// Set default launch flags for an app (e.g. steam -cef-force-gpu)
    Set {
        app: String,
        #[arg(required = true, allow_hyphen_values = true)]
        flags: Vec<String>,
    },
    /// Remove launch flags for an app
    Remove { app: String },
}

#[derive(Copy, Clone, ValueEnum)]
enum Toggle {
    On,
    Off,
}

impl Toggle {
    fn as_bool(self) -> bool {
        matches!(self, Self::On)
    }
}

fn print_tree_help() {
    let p = Paint::stdout();
    let cmd = Cli::command();
    let version = cmd.get_version().unwrap_or("0.1.0");
    println!("{} {}", p.bold_cyan("spigot"), p.dim(&format!("v{version}")));
    println!();

    let subs: Vec<&clap::Command> = cmd
        .get_subcommands()
        .filter(|s| !s.is_hide_set() && s.get_name() != "help")
        .collect();

    for (i, sub) in subs.iter().enumerate() {
        let is_last = i + 1 == subs.len();
        print_cmd_node(&p, sub, "", is_last);
    }

    println!();
    println!(
        "{} {} {}",
        p.dim("Run"),
        p.cyan("spigot <command> [subcommand] --help"),
        p.dim("for full details on any command.")
    );
}

fn format_args_summary(p: &Paint, cmd: &clap::Command) -> String {
    let mut parts: Vec<String> = Vec::new();
    for arg in cmd.get_arguments() {
        let id = arg.get_id().as_str();
        if id == "help" || id == "version" || arg.is_global_set() {
            continue;
        }
        if arg.is_positional() {
            let name = arg
                .get_value_names()
                .and_then(|v| v.first())
                .map(|s| s.as_str().to_ascii_lowercase())
                .unwrap_or_else(|| id.to_string());
            if arg.is_required_set() {
                parts.push(p.yellow(&format!("<{name}>")));
            } else {
                parts.push(p.dim(&format!("[{name}]")));
            }
        } else if let Some(long) = arg.get_long() {
            parts.push(p.cyan(&format!("[--{long}]")));
        }
    }
    parts.join(" ")
}

fn print_cmd_node(p: &Paint, cmd: &clap::Command, prefix: &str, is_last: bool) {
    let branch = p.dim(if is_last { "└─" } else { "├─" });
    let name = p.bold(cmd.get_name());
    let args = format_args_summary(p, cmd);
    let about = cmd.get_about().map(|a| a.to_string()).unwrap_or_default();

    if args.is_empty() {
        println!("{}{branch} {name}  {}", p.dim(prefix), p.dim(&about));
    } else {
        println!("{}{branch} {name} {args}  {}", p.dim(prefix), p.dim(&about));
    }

    let children: Vec<&clap::Command> = cmd
        .get_subcommands()
        .filter(|s| !s.is_hide_set() && s.get_name() != "help")
        .collect();
    let child_prefix = format!("{prefix}{}", if is_last { "   " } else { "│  " });
    for (i, child) in children.iter().enumerate() {
        print_cmd_node(p, child, &child_prefix, i + 1 == children.len());
    }
}

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    if raw_args.len() == 1
        || (raw_args.len() == 2 && matches!(raw_args[1].as_str(), "-h" | "--help" | "help"))
    {
        print_tree_help();
        return;
    }

    let cli = Cli::parse();
    let json = cli.json;
    if let Err(err) = run(cli) {
        let full = format!("{err:#}");
        let diag = diagnose_text(&full);
        if json {
            let payload = serde_json::json!({
                "error": full,
                "diagnosis": diag,
            });
            eprintln!("{}", serde_json::to_string_pretty(&payload).unwrap_or(full));
        } else {
            let pe = Paint::stderr();
            let headline = full.lines().next().unwrap_or(&full);
            eprintln!("{} {headline}", pe.red("Error:"));
            eprint!("{}", format_diagnosis_colored(&diag, pe.0));
        }
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    let mut cfg = SpigotConfig::load()?;

    match cli.command {
        Commands::Running => desktop("running", cli.json)?,
        Commands::Stop { name } => desktop(&format!("stop {name}"), cli.json)?,
        Commands::Console { errors, clear } => desktop(if clear { "clear" } else if errors { "errors" } else { "console" },cli.json)?,
        Commands::Settings { action } => preferences(&mut cfg, action, cli.json)?,
        Commands::Logs { index, reveal } => logs(index, reveal, cli.json)?,
        Commands::Runtime { action } => match action {
            RuntimeAction::Reveal { id } => {
                let rt = resolve_runtime(&cfg, Some(&id))?;
                reveal_in_file_manager(if rt.root.is_file() { rt.root.parent().unwrap() } else { &rt.root })?;
            }
            RuntimeAction::List => {
                let runtimes = discover_runtimes(&cfg)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&runtimes)?);
                } else if runtimes.is_empty() {
                    println!("No runtimes found. Add one with `spigot runtime add <id> <path>`.");
                } else {
                    for rt in runtimes {
                        let mark = if rt.is_default { "*" } else { " " };
                        let ver = rt.version.as_deref().unwrap_or("unknown");
                        println!(
                            "{mark} {:<18} [{:<9}] {:<24} {}",
                            rt.id,
                            rt.kind.as_str(),
                            ver,
                            rt.wine_bin.display()
                        );
                    }
                }
            }
            RuntimeAction::Use { id } => {
                let rt = set_default_runtime(&mut cfg, &id)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&rt)?);
                } else {
                    println!("Default runtime set to {} ({})", rt.id, rt.wine_bin.display());
                }
            }
            RuntimeAction::Add { id, path, kind } => {
                let kind = RuntimeKind::parse(&kind);
                register_runtime(&mut cfg, id.clone(), kind, path.clone())?;
                println!("Registered runtime '{id}' ({}) at {}", kind.as_str(), path.display());
            }
            RuntimeAction::Remove { id } => {
                if remove_runtime(&mut cfg, &id)? {
                    println!("Removed registered runtime '{id}'.");
                } else {
                    println!("No registered runtime named '{id}' found in config.");
                }
            }
            RuntimeAction::Install { channel } => {
                if let Some(ch) = channel {
                    let rt = install_catalog_runtime(&ch, |msg| eprintln!("{msg}"))?;
                    if cli.json {
                        println!("{}", serde_json::to_string_pretty(&rt)?);
                    } else {
                        println!(
                            "Installed {} ({}) at {}",
                            rt.id,
                            rt.version.as_deref().unwrap_or("ready"),
                            rt.root.display()
                        );
                    }
                } else {
                    let cat = runtime_catalog();
                    if cli.json {
                        println!("{}", serde_json::to_string_pretty(&cat)?);
                    } else {
                        for entry in cat {
                            println!(
                                "{:<14} [{:<5}] {:<26} {}",
                                entry.channel, entry.platform, entry.name, entry.description
                            );
                        }
                    }
                }
            }
            RuntimeAction::Uninstall { id } => {
                let rt = resolve_runtime(&cfg, Some(&id))?;
                if !rt.id.eq_ignore_ascii_case(&id) {
                    bail!("Use the exact runtime ID '{}' to uninstall it.", rt.id);
                }
                uninstall_runtime(&mut cfg, &rt)?;
                let action = if rt.source == "registered" { "Unregistered" } else { "Uninstalled" };
                println!("{action} runtime '{}'.", rt.id);
            }
            RuntimeAction::CheckUpdates => {
                let (tag, url, digest) = check_winecx_latest()?;
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "channel": "winecx",
                            "latest_tag": tag,
                            "url": url,
                            "digest": digest,
                        }))?
                    );
                } else {
                    println!("Latest WineCX release: {tag}");
                    println!("Archive: {url}");
                    if let Some(d) = digest {
                        println!("Digest:  {d}");
                    }
                }
            }
        },

        Commands::Bottle { action } => match action {
            BottleAction::Clone { name, new_name } => {
                let b = resolve_bottle(&cfg, Some(&name))?;
                let copy = clone_bottle(&mut cfg, &b, &new_name)?;
                output(cli.json, serde_json::to_value(&copy)?, format!("Cloned {} to {}", b.name, copy.path.display()));
            }
            BottleAction::Delete { name, yes } => {
                let b = resolve_bottle(&cfg, Some(&name))?;
                if b.path.parent() != Some(spigot_core::config::bottles_dir()?.as_path()) || b.path.is_symlink() || b.name != name {
                    bail!("Use the exact name of a Spigot-managed bottle.");
                }
                if !yes { bail!("This permanently deletes {}. Repeat with --yes to confirm.", b.path.display()); }
                delete_bottle(&mut cfg, &b)?;
                output(cli.json, serde_json::json!({"deleted": name}), format!("Deleted {name}"));
            }
            BottleAction::Reveal { name } => reveal_in_file_manager(&resolve_bottle(&cfg,Some(&name))?.path.join("drive_c"))?,
            BottleAction::Kill { name } => {
                let b = resolve_bottle(&cfg,Some(&name))?;
                kill_bottle_processes(&resolve_runtime(&cfg,b.runtime.as_deref())?,&b)?;
            }
            BottleAction::Restart { name } => {
                let b = resolve_bottle(&cfg,Some(&name))?;
                run_bottle_tool(&resolve_runtime(&cfg,b.runtime.as_deref())?,&b,"wineboot",&["-r".into()])?;
            }
            BottleAction::Overrides { name } => {
                let rows = list_dll_overrides(&resolve_bottle(&cfg,Some(&name))?);
                if cli.json { println!("{}",serde_json::to_string_pretty(&rows)?); }
                else { for row in rows { println!("{}  {} = {}",row.app.as_deref().unwrap_or("global"),row.dll,row.mode); } }
            }
            BottleAction::RemoveOverride { name,dll,app } => {
                let b = resolve_bottle(&cfg,Some(&name))?;
                remove_dll_override(&resolve_runtime(&cfg,b.runtime.as_deref())?,&b,&dll,app.as_deref())?;
            }
            BottleAction::List => {
                let bottles = discover_bottles(&cfg)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&bottles)?);
                } else if bottles.is_empty() {
                    println!("No bottles found. Create one with `spigot bottle create <name>`.");
                } else {
                    for b in bottles {
                        let mark = if b.is_default { "*" } else { " " };
                        let dxvk = if b.dxvk_enabled { "DXVK:on" } else { "DXVK:off" };
                        let retina = if b.retina { "Retina:on" } else { "Retina:off" };
                        let dark = if b.dark_mode { "Dark:on" } else { "Dark:off" };
                        println!(
                            "{mark} {:<14} {:<9} {:<10} DPI:{:<3} {:<8} {}",
                            b.name,
                            dxvk,
                            retina,
                            b.dpi,
                            dark,
                            b.path.display()
                        );
                    }
                }
            }
            BottleAction::Info { name } => {
                let b = resolve_bottle(&cfg, name.as_deref())?;
                if cli.json {
                    let mut info=serde_json::to_value(&b)?;
                    info["size_estimate"]=format_dir_size_quick(&b.path).into();
                    println!("{}",serde_json::to_string_pretty(&info)?);
                } else {
                    println!("Bottle:  {}", b.name);
                    println!("Size:    ~{}", format_dir_size_quick(&b.path));
                    println!("Path:    {}", b.path.display());
                    println!("Runtime: {}", b.runtime.as_deref().unwrap_or("(default)"));
                    println!(
                        "DXVK:    {}{}",
                        if b.dxvk_enabled { "enabled" } else { "disabled" },
                        b.dxvk_version
                            .as_deref()
                            .map(|v| format!(" ({v})"))
                            .unwrap_or_default()
                    );
                    println!("Retina:  {}", if b.retina { "on" } else { "off" });
                    println!("DPI:     {}", b.dpi);
                    println!("Dark:    {}", if b.dark_mode { "on" } else { "off" });
                }
            }
            BottleAction::Create { name, runtime, template } => {
                let rt = resolve_runtime(&cfg, runtime.as_deref())?;
                let b = create_bottle(&mut cfg, &name, &rt)?;
                if !matches!(template, Template::Clean) {
                    let gaming = matches!(template, Template::Gaming);
                    apply_bottle_settings(&rt,&b,Some(cfg!(target_os="macos")),Some(if gaming {216} else {192}),Some(true))?;
                    if gaming { if let Err(e)=toggle_dxvk(&rt,&b,true) { eprintln!("Created the bottle without DXVK: {e}"); } }
                }
                println!("Created bottle '{}' at {} using {}", b.name, b.path.display(), rt.id);
            }
            BottleAction::Set {
                name,
                retina,
                dpi,
                dark,
                runtime,
            } => {
                let b = resolve_bottle(&cfg, Some(&name))?;
                if let Some(ref rt_id) = runtime {
                    let rt = resolve_runtime(&cfg, Some(rt_id))?;
                    if let Some(entry) = cfg
                        .bottles
                        .iter_mut()
                        .find(|x| x.name.eq_ignore_ascii_case(&b.name) || x.path == b.path)
                    {
                        entry.runtime = Some(rt.id.clone());
                    } else {
                        cfg.bottles.push(spigot_core::config::RegisteredBottle {
                            name: b.name.clone(),
                            path: b.path.clone(),
                            runtime: Some(rt.id.clone()),
                        });
                    }
                    cfg.save()?;
                    println!("Bound bottle '{}' to runtime '{}'.", b.name, rt.id);
                }
                if retina.is_some() || dpi.is_some() || dark.is_some() {
                    let rt = resolve_runtime(&cfg, runtime.as_deref().or(b.runtime.as_deref()))?;
                    apply_bottle_settings(
                        &rt,
                        &b,
                        retina.map(Toggle::as_bool),
                        dpi,
                        dark.map(Toggle::as_bool),
                    )?;
                    println!("Updated settings for bottle '{}'.", b.name);
                }
                if retina.is_none() && dpi.is_none() && dark.is_none() && runtime.is_none() {
                    bail!("Pass at least one setting: --retina, --dpi, --dark, or --runtime.");
                }
            }
            BottleAction::Dxvk { name, state } => {
                let b = resolve_bottle(&cfg, Some(&name))?;
                let rt = resolve_runtime(&cfg, b.runtime.as_deref())?;
                toggle_dxvk(&rt, &b, state.as_bool())?;
                println!(
                    "DXVK {} globally for bottle '{}'.",
                    if state.as_bool() { "enabled" } else { "disabled" },
                    b.name
                );
            }
            BottleAction::Override {
                name,
                dll,
                mode,
                app,
            } => {
                let b = resolve_bottle(&cfg, Some(&name))?;
                let rt = resolve_runtime(&cfg, b.runtime.as_deref())?;
                set_dll_override(&rt, &b, &dll, &mode, app.as_deref())?;
                match app {
                    Some(exe) => println!("Set override {dll}={mode} for {exe} in '{}'.", b.name),
                    None => println!("Set global override {dll}={mode} in '{}'.", b.name),
                }
            }
            BottleAction::Tool { name, tool, args } => {
                let b = resolve_bottle(&cfg, Some(&name))?;
                let rt = resolve_runtime(&cfg, b.runtime.as_deref())?;
                run_bottle_tool(&rt, &b, &tool, &args)?;
            }
            BottleAction::Winetricks { name, verbs } => {
                let b = resolve_bottle(&cfg, Some(&name))?;
                let rt = resolve_runtime(&cfg, b.runtime.as_deref())?;
                run_winetricks(&rt, &b, &verbs)?;
            }
        },

        Commands::Apps { bottle, action, search, pinned } => {
            let bottles = match bottle {
                Some(ref name) => vec![resolve_bottle(&cfg, Some(name))?],
                None => discover_bottles(&cfg)?,
            };
            let mut all = Vec::new();
            for b in &bottles {
                all.extend(discover_apps(b));
            }
            if let Some(action) = action { return app_action(&mut cfg, action, &all, cli.json); }
            all.retain(|a| (!pinned || cfg.ui.pinned_apps.iter().any(|n|n.eq_ignore_ascii_case(&a.name)))
                && search.as_ref().is_none_or(|q|a.name.to_lowercase().contains(&q.to_lowercase())));
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&all)?);
            } else if all.is_empty() {
                println!("No apps or Steam games discovered.");
            } else {
                for app in all {
                    let id_str = app
                        .steam_appid
                        .as_deref()
                        .map(|id| format!(" (Steam:{id})"))
                        .unwrap_or_default();
                    println!(
                        "{:<24} [{:<10}] bottle:{:<8}{}  {}",
                        app.name,
                        app.kind,
                        app.bottle,
                        id_str,
                        app.exe.display()
                    );
                }
            }
        }

        Commands::Run {
            target,
            bottle,
            runtime,
            args,
        } => {
            let b = resolve_bottle(&cfg, bottle.as_deref())?;
            let rt = resolve_runtime(&cfg, runtime.as_deref().or(b.runtime.as_deref()))?;
            launch_app(&cfg, &rt, &b, &target, &args)?;
        }

        Commands::Preset { action } => match action {
            PresetAction::List => {
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&cfg.presets)?);
                } else {
                    for (app, flags) in &cfg.presets {
                        println!("{:<14} {}", app, flags.join(" "));
                    }
                }
            }
            PresetAction::Set { app, flags } => {
                let key = app.to_ascii_lowercase().trim_end_matches(".exe").to_string();
                cfg.presets.insert(key.clone(), flags.clone());
                cfg.save()?;
                println!("Saved preset for '{key}': {}", flags.join(" "));
            }
            PresetAction::Remove { app } => {
                let key = app.to_ascii_lowercase().trim_end_matches(".exe").to_string();
                if cfg.presets.remove(&key).is_some() {
                    cfg.save()?;
                    println!("Removed preset for '{key}'.");
                } else {
                    println!("No preset found for '{key}'.");
                }
            }
        },

        Commands::Doctor => {
            let runtimes = discover_runtimes(&cfg)?;
            let bottles = discover_bottles(&cfg)?;
            let mut apps = Vec::new();
            for b in &bottles {
                apps.extend(discover_apps(b));
            }
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "runtimes": runtimes,
                        "bottles": bottles,
                        "apps": apps,
                        "presets": cfg.presets,
                    }))?
                );
            } else {
                let p = Paint::stdout();
                println!("{}", p.bold_cyan("Spigot Doctor"));
                println!("{}", p.dim("============="));
                if let Ok(root) = spigot_core::config::spigot_dir() {
                    println!("{} {}", p.bold("Home:"), p.dim(&root.display().to_string()));
                    println!();
                }
                println!("{}", p.bold(&format!("Runtimes ({}):", runtimes.len())));
                for rt in &runtimes {
                    let mark = if rt.is_default { p.green("*") } else { " ".into() };
                    println!(
                        "  {mark} {} {} — {}",
                        p.bold(&rt.id),
                        p.cyan(&format!("[{}]", rt.kind.as_str())),
                        p.dim(rt.version.as_deref().unwrap_or("unknown"))
                    );
                }
                println!("\n{}", p.bold(&format!("Bottles ({}):", bottles.len())));
                for b in &bottles {
                    let mark = if b.is_default { p.green("*") } else { " ".into() };
                    let dxvk = if b.dxvk_enabled { p.green("on") } else { p.yellow("off") };
                    let retina = if b.retina { p.green("on") } else { p.dim("off") };
                    let dark = if b.dark_mode { p.green("on") } else { p.dim("off") };
                    println!(
                        "  {mark} {} — DXVK:{dxvk} Retina:{retina} DPI:{} Dark:{dark} {}",
                        p.bold(&b.name),
                        p.cyan(&b.dpi.to_string()),
                        p.dim(&format!("({})", b.path.display()))
                    );
                }
                println!("\n{}", p.bold(&format!("Discovered Apps & Games ({}):", apps.len())));
                for app in &apps {
                    println!(
                        "  - {} {} {}",
                        p.bold(&app.name),
                        p.cyan(&format!("[{}]", app.kind)),
                        p.dim(&format!("({})", app.bottle))
                    );
                }
            }
        }

        Commands::Diagnose { input } => {
            let path = PathBuf::from(&input);
            let diag = if path.is_file() {
                diagnose_file(&path)?
            } else {
                diagnose_text(&input)
            };
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&diag)?);
            } else {
                let p = Paint::stdout();
                print!("{}", format_diagnosis_colored(&diag, p.0).trim_start());
            }
        }

        Commands::Gui => {
            let ui_bin = std::env::current_exe()
                .ok()
                .and_then(|p| std::fs::canonicalize(p).ok())
                .and_then(|p| p.parent().map(|d| d.join("spigot-ui")))
                .filter(|p| p.is_file())
                .unwrap_or_else(|| PathBuf::from("spigot-ui"));
            std::process::Command::new(&ui_bin)
                .spawn()
                .map_err(|e| anyhow::anyhow!("Failed to launch {}: {e}", ui_bin.display()))?;
        }
    }

    Ok(())
}
