use spigot_core::diagnose::{Diagnosis, diagnose_text, log_indicates_crash, save_crash_log};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::sync::mpsc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct CrashEvent {
    pub app_name: String,
    pub diagnosis: Diagnosis,
}

#[derive(Default)]
struct SharedState {
    lines: VecDeque<String>,
    running: HashMap<String, mpsc::Sender<()>>,
    installing: bool,
    dirty: bool,
    last_crash: Option<CrashEvent>,
    update_status: Option<String>,
    install_status: Option<String>,
    needs_reload: bool,
}

#[derive(Clone)]
pub struct ProcessManager {
    state: Arc<Mutex<SharedState>>,
}

impl ProcessManager {
    pub fn new() -> Self {
        let mut s = SharedState::default();
        s.lines.push_back(
            "Spigot console ready. Launch any app or Wine tool to stream live output.".into(),
        );
        Self {
            state: Arc::new(Mutex::new(s)),
        }
    }

    pub fn take_dirty(&self) -> bool {
        let mut state = self.state.lock().unwrap();
        std::mem::take(&mut state.dirty)
    }

    pub fn push_line(&self, line: impl Into<String>) {
        if let Ok(mut s) = self.state.lock() {
            if s.lines.len() >= 300 {
                s.lines.pop_front();
            }
            s.lines.push_back(line.into());
            s.dirty = true;
        }
    }

    pub fn lines(&self) -> Vec<String> {
        self.state
            .lock()
            .map(|s| s.lines.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear_lines(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.lines.clear();
            s.dirty = true;
        }
    }

    pub fn running_count(&self) -> usize {
        self.state.lock().map(|s| s.running.len()).unwrap_or(0)
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.state
            .lock()
            .map(|s| s.running.contains_key(name))
            .unwrap_or(false)
    }

    pub fn take_crash(&self) -> Option<CrashEvent> {
        self.state.lock().ok().and_then(|mut s| s.last_crash.take())
    }

    pub fn update_status(&self) -> Option<String> {
        self.state.lock().ok().and_then(|s| s.update_status.clone())
    }

    pub fn set_update_status(&self, msg: impl Into<String>) {
        if let Ok(mut s) = self.state.lock() {
            s.update_status = Some(msg.into());
            s.dirty = true;
        }
    }

    pub fn begin_install(&self, channel: &str) -> bool {
        let mut s = self.state.lock().unwrap();
        if s.installing {
            return false;
        }
        s.installing = true;
        s.install_status = Some(format!("Installing {channel}…"));
        s.dirty = true;
        true
    }

    pub fn installing(&self) -> bool {
        self.state.lock().unwrap().installing
    }

    pub fn finish_install(&self, message: String) {
        let mut s = self.state.lock().unwrap();
        s.install_status = Some(message);
        s.installing = false;
        s.dirty = true;
    }

    pub fn install_status(&self) -> Option<String> {
        self.state.lock().ok().and_then(|s| s.install_status.clone())
    }

    pub fn set_install_status(&self, msg: Option<String>) {
        if let Ok(mut s) = self.state.lock() {
            s.install_status = msg;
            s.dirty = true;
        }
    }

    pub fn request_reload(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.needs_reload = true;
        }
    }

    pub fn take_reload(&self) -> bool {
        if let Ok(mut s) = self.state.lock() {
            let v = s.needs_reload;
            s.needs_reload = false;
            v
        } else {
            false
        }
    }

    pub fn stop(&self, name: &str) {
        let s = self.state.lock().unwrap();
        if let Some(stop) = s.running.get(name) {
            let _ = stop.send(());
        }
    }

    pub fn spawn(&self, name:String, cmd:Command){ self.start(name,cmd,false); }
    pub fn spawn_action(&self, name:String, cmd:Command){ self.start(name,cmd,true); }
    fn start(&self, app_name: String, mut cmd: Command, action:bool) {
        let (stop, requests) = mpsc::channel();
        {
            let mut s = self.state.lock().unwrap();
            if s.running.contains_key(&app_name) {
                return;
            }
            s.running.insert(app_name.clone(), stop);
            s.dirty = true;
        }
        self.push_line(format!("[spigot] Launching {app_name}…"));
        let shared = Arc::clone(&self.state);
        thread::spawn(move || {
            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(err) => {
                    let msg = format!("Failed to launch {app_name}: {err}");
                    if let Ok(mut s) = shared.lock() {
                        s.running.remove(&app_name);
                        s.dirty = true;
                        s.lines.push_back(msg.clone());
                        s.last_crash = Some(CrashEvent {
                            app_name: app_name.clone(),
                            diagnosis: diagnose_text(&msg),
                        });
                    }
                    return;
                }
            };

            let local_tail: Arc<Mutex<VecDeque<String>>> =
                Arc::new(Mutex::new(VecDeque::with_capacity(200)));

            let read_stream = |stream: Box<dyn std::io::Read + Send>| {
                let manager = ProcessManager { state: shared.clone() };
                let tail = local_tail.clone();
                thread::spawn(move || {
                    for bytes in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
                        let line = String::from_utf8_lossy(&bytes).trim_end_matches('\r').to_string();
                        {
                            let mut t = tail.lock().unwrap();
                            if t.len() >= 200 {
                                t.pop_front();
                            }
                            t.push_back(line.clone());
                        }
                        manager.push_line(line);
                    }
                })
            };
            let out = read_stream(Box::new(child.stdout.take().unwrap()));
            let err = read_stream(Box::new(child.stderr.take().unwrap()));
            let mut stopped = false;
            let status = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Err(e) => break Err(e),
                    Ok(None) => {}
                }
                if requests.recv_timeout(Duration::from_millis(100)).is_ok() {
                    stopped = Command::new("kill").arg("-TERM").arg(child.id().to_string())
                        .status().is_ok_and(|status| status.success());
                    if stopped {
                        break child.wait();
                    }
                }
            };
            {
                let mut s = shared.lock().unwrap();
                s.running.remove(&app_name);
                s.dirty = true;
            }
            // A launcher may exit while its children still hold the output pipes.
            for _ in 0..10 {
                if out.is_finished() && err.is_finished() { break; }
                thread::sleep(Duration::from_millis(10));
            }
            for reader in [out, err] {
                if reader.is_finished() {
                    let _ = reader.join();
                }
            }
            let log = local_tail
                .lock()
                .map(|t| t.iter().cloned().collect::<Vec<_>>().join("\n"))
                .unwrap_or_default();

            let crashed = !action && !stopped && match &status {
                Ok(st) => !st.success() || log_indicates_crash(&log),
                Err(_) => true,
            };

            if let Ok(mut s) = shared.lock() {
                s.dirty = true;
                match status {
                    Ok(st) => {
                        s.lines
                            .push_back(format!("[spigot] {app_name} exited ({st})"));
                    }
                    Err(e) => {
                        s.lines
                            .push_back(format!("[spigot] {app_name} wait error: {e}"));
                    }
                }
                if action {s.needs_reload=true;}
                if crashed {
                    let diag_input = if log.is_empty() {
                        format!("{app_name} exited unexpectedly")
                    } else {
                        save_crash_log(&app_name, &log);
                        log
                    };
                    s.last_crash = Some(CrashEvent {
                        app_name: app_name.clone(),
                        diagnosis: diagnose_text(&diag_input),
                    });
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_guard_resets_after_failure() {
        let runner = ProcessManager::new();
        assert!(runner.begin_install("one"));
        assert!(!runner.begin_install("two"));
        runner.finish_install("failed".into());
        assert!(runner.begin_install("two"));
    }

    #[test]
    fn intentional_stop_is_not_a_crash() {
        let runner = ProcessManager::new();
        let mut command = Command::new("sleep");
        command.arg("10");
        runner.spawn("test".into(), command);
        assert!(runner.is_running("test"));
        runner.stop("test");
        for _ in 0..100 {
            if !runner.is_running("test") {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(!runner.is_running("test"));
        assert!(runner.take_crash().is_none());
    }
}

impl ProcessManager {
    pub fn serve(&self) -> anyhow::Result<()> {
        use std::os::unix::{fs::{DirBuilderExt,MetadataExt},net::UnixListener};
        use std::{fs,io::{Read,Write}};
        let dir=spigot_core::config::spigot_dir()?.join("session");
        fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
        let meta=dir.symlink_metadata()?;
        if !meta.is_dir() || meta.mode() & 0o077 != 0 || meta.uid()!=fs::metadata(spigot_core::config::home_dir()?)?.uid(){
            anyhow::bail!("Session directory must be private and owned by the current user");
        }
        let lock=fs::File::options().create(true).append(true).open(dir.join("lock"))?;
        lock.try_lock()?;
        let path=dir.join("control");
        if path.exists(){fs::remove_file(&path)?;}
        let listener=UnixListener::bind(path)?;
        let runner=self.clone();
        thread::spawn(move||{
            let _lock=lock;
            for mut conn in listener.incoming().flatten(){
                let timeout=Some(Duration::from_secs(2));
                if conn.set_read_timeout(timeout).is_err() || conn.set_write_timeout(timeout).is_err(){continue}
                let mut msg=String::new();
                if (&mut conn).take(4097).read_to_string(&mut msg).is_err() || msg.len()>4096{continue}
                let lines=match msg.as_str(){
                    "console"=>runner.lines(),
                    "errors"=>runner.lines().into_iter().filter(|l|{
                        let text=l.to_lowercase();
                        ["err:","error","fail","crash","exception"].iter().any(|s|text.contains(s))
                    }).collect(),
                    "clear"=>{runner.clear_lines();vec!["Console cleared".to_string()]},
                    "running"=>runner.state.lock().unwrap().running.keys().cloned().collect(),
                    _=>if let Some(name)=msg.strip_prefix("stop ").filter(|n|runner.is_running(n)){
                        runner.stop(name);vec![format!("Stop requested for {name}")]
                    }else{Vec::new()}
                };
                let _=conn.write_all(serde_json::to_string(&lines).unwrap().as_bytes());
            }
        });
        Ok(())
    }
}
