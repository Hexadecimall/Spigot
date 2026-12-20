use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnosis {
    pub category: String,
    pub matched_line: Option<String>,
    pub simple: String,
    pub technical: String,
    pub suggested_fix: String,
}

pub fn diagnose_text(log: &str) -> Diagnosis {
    let lower = log.to_ascii_lowercase();
    let lines: Vec<&str> = log
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    let find_line = |needles: &[&str]| -> Option<String> {
        lines
            .iter()
            .rev()
            .find(|l| {
                let ll = l.to_ascii_lowercase();
                needles.iter().any(|n| ll.contains(n))
            })
            .map(|s| (*s).to_string())
    };

    // 1. Missing DLL
    if lower.contains("import_dll")
        || lower.contains("status_dll_not_found")
        || (lower.contains(".dll") && lower.contains("not found"))
    {
        let matched = find_line(&["import_dll", "status_dll_not_found", ".dll"]);
        return Diagnosis {
            category: "missing-dll".into(),
            matched_line: matched,
            simple: "This app needs a Windows library file that isn't installed in this bottle yet.".into(),
            technical: "A required Windows DLL is missing or could not be loaded by Wine.".into(),
            suggested_fix: "Install the missing component with `spigot bottle winetricks <bottle> <package>` or configure an override via `spigot bottle override`.".into(),
        };
    }

    // 2. Graphics / DXVK / Vulkan / MoltenVK / WineD3D / OpenGL
    let graphics_err_line = lines.iter().rev().find(|l| {
        let ll = l.to_ascii_lowercase();
        let has_gfx = ["wined3d", "moltenvk", "dxvk", "vkcreate", "vulkan", "d3d11", "dxgi"]
            .iter()
            .any(|g| ll.contains(g));
        let has_err = ["err:", "error", "fail", "unable", "unsupported", "device lost", "cannot"]
            .iter()
            .any(|e| ll.contains(e));
        has_gfx && has_err
    });
    if let Some(matched) = graphics_err_line {
        return Diagnosis {
            category: "graphics".into(),
            matched_line: Some((*matched).to_string()),
            simple: "The graphics translator couldn't draw the app's window with the current backend.".into(),
            technical: "The Direct3D/Vulkan graphics layer hit an error while creating a device or rendering.".into(),
            suggested_fix: "Toggle DXVK with `spigot bottle dxvk <bottle> on` (or `off`), or inspect settings with `spigot bottle info`.".into(),
        };
    }

    // 3. Bad CPU type / Rosetta / Architecture mismatch
    if lower.contains("bad cpu type")
        || lower.contains("rosetta")
        || lower.contains("wrong architecture")
        || lower.contains("exec format error")
    {
        let matched = find_line(&["bad cpu type", "rosetta", "wrong architecture", "exec format"]);
        return Diagnosis {
            category: "architecture".into(),
            matched_line: matched,
            simple: "This binary was built for a different CPU architecture and could not be executed.".into(),
            technical: "The OS could not execute the binary due to a CPU architecture mismatch (e.g. missing Rosetta 2 on macOS or 32-bit/64-bit mismatch on Linux).".into(),
            suggested_fix: "Check your runtime architecture (`spigot runtime list`) or install the platform translation layer (e.g. Rosetta 2 on macOS or WoW64/multilib on Linux).".into(),
        };
    }

    // 4. Permission denied
    if lower.contains("permission denied")
        || lower.contains("operation not permitted")
        || lower.contains("eacces")
    {
        let matched = find_line(&["permission denied", "operation not permitted", "eacces"]);
        return Diagnosis {
            category: "permissions".into(),
            matched_line: matched,
            simple: "The OS blocked access to a file or folder that Spigot tried to open or run.".into(),
            technical: "The OS returned a permission error accessing a file, folder, or executable.".into(),
            suggested_fix: "Check executable permissions (`chmod +x`) and folder access rights for the target path.".into(),
        };
    }

    // 5. Missing runtime or bottle
    if lower.contains("no wine runtimes found")
        || (lower.contains("runtime '") && lower.contains("not found"))
    {
        let matched = find_line(&["runtime"]);
        return Diagnosis {
            category: "missing-runtime".into(),
            matched_line: matched,
            simple: "Spigot couldn't find the Wine engine you asked for.".into(),
            technical: "The requested Wine compatibility layer is not installed or registered in Spigot.".into(),
            suggested_fix: "Run `spigot runtime list` or register one with `spigot runtime add <id> <path> --kind <kind>`.".into(),
        };
    }
    if lower.contains("no wine bottles found")
        || (lower.contains("bottle '") && lower.contains("not found"))
    {
        let matched = find_line(&["bottle"]);
        return Diagnosis {
            category: "missing-bottle".into(),
            matched_line: matched,
            simple: "That bottle doesn't exist yet or isn't registered with Spigot.".into(),
            technical: "The requested Wine prefix could not be resolved.".into(),
            suggested_fix: "Run `spigot bottle list` or create one with `spigot bottle create <name>`.".into(),
        };
    }

    // 6. File / executable not found
    if lower.contains("no such file or directory")
        || lower.contains("could not find")
        || lower.contains("cannot find")
        || lower.contains("file not found")
        || lower.contains("enoent")
    {
        let matched = find_line(&[
            "no such file",
            "could not find",
            "cannot find",
            "file not found",
            "enoent",
        ]);
        return Diagnosis {
            category: "not-found".into(),
            matched_line: matched,
            simple: "The file or app you tried to open isn't at that location.".into(),
            technical: "A target file, executable, or directory was not found on disk.".into(),
            suggested_fix: "Verify the path or run `spigot apps` to list installed apps and games.".into(),
        };
    }

    // 7. Network / download error
    if lower.contains("could not resolve host")
        || lower.contains("curl")
        || lower.contains("timed out")
        || lower.contains("connection refused")
        || lower.contains("404")
    {
        let matched = find_line(&["resolve host", "curl", "timed out", "connection refused", "404"]);
        return Diagnosis {
            category: "network".into(),
            matched_line: matched,
            simple: "Spigot couldn't reach the server to download or check for files.".into(),
            technical: "A network request failed while fetching remote metadata or archives.".into(),
            suggested_fix: "Check your internet connection and retry the command.".into(),
        };
    }

    // 8. Wineserver / prefix state issue
    if lower.contains("wineserver")
        || lower.contains("not owned by you")
        || lower.contains("wineprefix")
    {
        let matched = find_line(&["wineserver", "not owned", "wineprefix"]);
        return Diagnosis {
            category: "wineserver".into(),
            matched_line: matched,
            simple: "Wine's background process is stuck or out of sync with this bottle.".into(),
            technical: "The wineserver process or prefix lock encountered a state conflict.".into(),
            suggested_fix: "Restart the bottle with `spigot bottle tool <bottle> wineboot -- -r`.".into(),
        };
    }

    // 9. Access violation / crash
    if lower.contains("page fault")
        || lower.contains("unhandled exception")
        || lower.contains("segmentation fault")
        || lower.contains("0xc0000005")
    {
        let matched = find_line(&[
            "page fault",
            "unhandled exception",
            "segmentation fault",
            "0xc0000005",
        ]);
        return Diagnosis {
            category: "crash".into(),
            matched_line: matched,
            simple: "The Windows app crashed while running—usually due to a graphics backend or runtime mismatch.".into(),
            technical: "The Windows process terminated with a memory access violation inside Wine.".into(),
            suggested_fix: "Try toggling DXVK (`spigot bottle dxvk <bottle> on|off`) or testing another runtime with `--runtime`.".into(),
        };
    }

    // Generic fallback
    let last_err = find_line(&["error", "err:", "fail", "fatal", "panic"])
        .or_else(|| lines.last().map(|s| (*s).to_string()));
    Diagnosis {
        category: "unknown".into(),
        matched_line: last_err,
        simple: "The command stopped unexpectedly—check the log clue below for the exact reason.".into(),
        technical: "The command exited with an unrecognized error.".into(),
        suggested_fix: "Run `spigot doctor` to check your setup, or inspect the full log with `spigot diagnose <log-file>`.".into(),
    }
}

pub fn diagnose_file(path: &Path) -> anyhow::Result<Diagnosis> {
    let raw = fs::read_to_string(path)?;
    Ok(diagnose_text(&raw))
}

pub fn format_diagnosis_colored(diag: &Diagnosis, color: bool) -> String {
    let (r, b, dim, red, yellow, cyan, green) = if color {
        ("\x1b[0m", "\x1b[1m", "\x1b[2m", "\x1b[31m", "\x1b[33m", "\x1b[36m", "\x1b[32m")
    } else {
        ("", "", "", "", "", "", "")
    };
    let mut out = String::new();
    out.push_str(&format!("\n{b}{red}Diagnosis{r}\n"));
    out.push_str(&format!("{dim}----------------{r}\n"));
    out.push_str(&format!("{b}{}{r}\n", diag.simple));
    out.push_str(&format!("{cyan}Details:{r} {}\n", diag.technical));
    if let Some(ref line) = diag.matched_line {
        out.push_str(&format!("{yellow}Log:{r}     {dim}{line}{r}\n"));
    }
    out.push_str(&format!("{green}Fix:{r}     {}\n", diag.suggested_fix));
    out
}

pub fn format_diagnosis(diag: &Diagnosis) -> String {
    format_diagnosis_colored(diag, false)
}

/// Detect fatal Wine/app crash lines even if the wrapper process exits 0.
pub fn log_indicates_crash(log: &str) -> bool {
    let lower = log.to_ascii_lowercase();
    [
        "unhandled exception",
        "page fault on",
        "err:seh:",
        "status_dll_not_found",
        "err:module:import_dll",
        "segmentation fault",
        "bad cpu type",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashLogEntry {
    pub filename: String,
    pub path: std::path::PathBuf,
    pub diagnosis: Diagnosis,
}

pub fn save_crash_log(label: &str, log: &str) {
    if log.is_empty() {
        return;
    }
    let Ok(dir) = crate::config::logs_dir() else {
        return;
    };
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("last-crash.log"), log);

    let safe_label: String = label
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("app")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(32)
        .collect();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = fs::write(dir.join(format!("crash-{ts}-{safe_label}.log")), log);

    // Keep the most recent 20 timestamped crash logs
    if let Ok(entries) = fs::read_dir(&dir) {
        let mut crashes: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("crash-") && n.ends_with(".log"))
                    .unwrap_or(false)
            })
            .collect();
        crashes.sort();
        if crashes.len() > 20 {
            for old in &crashes[..crashes.len() - 20] {
                let _ = fs::remove_file(old);
            }
        }
    }
}

pub fn list_crash_logs() -> Vec<CrashLogEntry> {
    let Ok(dir) = crate::config::logs_dir() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut paths: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e == "log")
                    .unwrap_or(false)
        })
        .collect();
    paths.sort();
    paths.reverse();

    paths
        .into_iter()
        .take(20)
        .filter_map(|p| {
            let diag = diagnose_file(&p).ok()?;
            let filename = p.file_name()?.to_str()?.to_string();
            Some(CrashLogEntry {
                filename,
                path: p,
                diagnosis: diag,
            })
        })
        .collect()
}

/// Run a command while streaming stdout/stderr live and keeping the last 300 lines
/// so any crash or non-zero exit is diagnosed immediately.
pub fn run_monitored(mut cmd: Command, label: &str) -> Result<()> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to launch {label}"))?;

    let ring: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::with_capacity(300)));

    let out_handle = child.stdout.take().map(|stdout| {
        let ring = Arc::clone(&ring);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                println!("{line}");
                if let Ok(mut buf) = ring.lock() {
                    if buf.len() == 300 {
                        buf.pop_front();
                    }
                    buf.push_back(line);
                }
            }
        })
    });

    let err_handle = child.stderr.take().map(|stderr| {
        let ring = Arc::clone(&ring);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                eprintln!("{line}");
                if let Ok(mut buf) = ring.lock() {
                    if buf.len() == 300 {
                        buf.pop_front();
                    }
                    buf.push_back(line);
                }
            }
        })
    });

    let status = child.wait()?;
    if let Some(h) = out_handle {
        let _ = h.join();
    }
    if let Some(h) = err_handle {
        let _ = h.join();
    }

    let log = ring
        .lock()
        .map(|b| b.iter().cloned().collect::<Vec<_>>().join("\n"))
        .unwrap_or_default();

    if !status.success() || log_indicates_crash(&log) {
        save_crash_log(label, &log);
        if !status.success() {
            if log.is_empty() {
                bail!("{label} exited with status {status}");
            }
            bail!("{label} exited with status {status}\n{log}");
        }
        bail!("{label} crashed during execution\n{log}");
    }
    Ok(())
}
