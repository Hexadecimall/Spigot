use super::*;
use crate::components::{primary_button, secondary_button};
use anyhow::{Context as _, Result, bail};
use gpui::{
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Run,
    Tool,
    Tricks,
    Bind,
    Override,
    Preset,
    Diagnose,
    Register,
    Create,
    Clone,
}
use Action::*;

impl Action {
    fn fields(self) -> (&'static str, &'static [&'static str], &'static str) {
        match self {
            Run => (
                "Run an application",
                &[
                    "App name, Steam ID or executable path",
                    "Bottle",
                    "Runtime ID or kind (optional)",
                    "Arguments (optional)",
                ],
                "Run",
            ),
            Tool => (
                "Wine tool",
                &["Tool", "Bottle", "Arguments (optional)"],
                "Run",
            ),
            Tricks => (
                "Winetricks",
                &["Verbs separated by spaces", "Bottle"],
                "Run",
            ),
            Bind => (
                "Bottle settings",
                &["Bottle", "Runtime ID or kind", "DPI"],
                "Apply",
            ),
            Override => (
                "DLL override",
                &[
                    "DLL",
                    "Load order (native,builtin or builtin)",
                    "Executable (optional)",
                    "Bottle",
                ],
                "Save",
            ),
            Preset => (
                "Launch preset",
                &[
                    "Executable name",
                    "Arguments (quote values containing spaces)",
                ],
                "Save",
            ),
            Diagnose => (
                "Diagnose a problem",
                &["Paste an error message or a log file path"],
                "Diagnose",
            ),
            Register => (
                "Register a runtime",
                &[
                    "Runtime ID",
                    "Folder or Wine executable",
                    "Kind (winecx, wine, proton, gptk, barrel, custom)",
                ],
                "Register",
            ),
            Create => (
                "Create a bottle",
                &[
                    "Name",
                    "Runtime ID or kind (optional)",
                    "Template (clean, gaming, apps)",
                ],
                "Create",
            ),
            Clone => ("Clone a bottle", &["Source bottle", "New name"], "Clone"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Form {
    action: Action,
    values: Vec<String>,
    active: usize,
    select_all: bool,
    error: String,
}
impl SpigotApp {
    pub fn run_action(&mut self, label: &str, args: &[&str]) {
        let Ok(path) = std::env::current_exe().map(|p| p.with_file_name("spigot")) else {
            self.report_error("Cannot locate spigot");
            return;
        };
        if !path.is_file() {
            self.report_error("Install spigot alongside spigot-ui to use this action.");
            return;
        }
        let mut cmd = Command::new(path);
        cmd.args(args);
        self.console_open = true;
        self.runner.spawn_action(label.to_owned(), cmd);
    }

    pub fn open_form(&mut self, action: Action) {
        let b = self.active_bottle();
        let name = b.map(|b| b.name.as_str()).unwrap_or("");
        let rt = b
            .and_then(|b| b.runtime.as_deref())
            .or_else(|| self.active_runtime().map(|r| r.id.as_str()))
            .unwrap_or("");
        let dpi = b.map(|b| b.dpi.to_string()).unwrap_or_default();
        let defaults = match action {
            Run => vec!["", name, "", ""],
            Tool => vec!["winecfg", name, ""],
            Tricks => vec!["list-installed", name],
            Bind => vec![name, rt, &dpi],
            Override => vec!["", "native,builtin", "", name],
            Preset => vec!["", ""],
            Diagnose => vec![""],
            Register => vec!["", "", "custom"],
            Create => vec!["", "", "clean"],
            Clone => vec![name, ""],
        };
        self.modal = ModalState::Form(Form {
            action,
            values: defaults.into_iter().map(str::to_owned).collect(),
            active: 0,
            select_all: true,
            error: String::new(),
        });
    }

    pub fn edit_preset(&mut self, name: &str, flags: &[String]) {
        self.open_form(Preset);
        if let ModalState::Form(f) = &mut self.modal {
            f.values = vec![
                name.into(),
                shlex::try_join(flags.iter().map(String::as_str)).unwrap_or_default(),
            ];
            f.active = 1;
        }
    }

    fn submit_form(&mut self) -> Result<()> {
        let ModalState::Form(f) = self.modal.clone() else {
            return Ok(());
        };
        let (title, labels, _) = f.action.fields();
        let v: Vec<_> = f.values.iter().map(|s| s.trim()).collect();
        for (value, label) in v.iter().zip(labels) {
            if value.is_empty() && !label.contains("optional") {
                bail!("Enter a value for {label}")
            }
        }
        let args =
            |text: &str| shlex::split(text).context("Check the quotation marks in your arguments.");
        let mut command = match f.action {
            Run => {
                let b = spigot_core::bottle::resolve_bottle(&self.cfg, Some(v[1]))?;
                let rt = select_runtime(
                    &self.runtimes,
                    if v[2].is_empty() {
                        b.runtime.as_deref()
                    } else {
                        Some(v[2])
                    },
                )?;
                let (cmd, path) = build_launch_command(&self.cfg, rt, &b, v[0], &args(v[3])?)?;
                let key = self
                    .apps
                    .iter()
                    .find(|a| a.bottle == b.name && a.exe == Path::new(&path))
                    .map(DiscoveredApp::process_key)
                    .unwrap_or_else(|| format!("{} ({})", v[0], b.name));
                self.runner.spawn(key, cmd);
                return Ok(());
            }
            Tool => {
                let b = spigot_core::bottle::resolve_bottle(&self.cfg, Some(v[1]))?;
                let args = args(v[2])?;
                self.launch_wine_tool(
                    &b,
                    v[0],
                    &args.iter().map(String::as_str).collect::<Vec<_>>(),
                );
                return Ok(());
            }
            Bind => {
                if v[2].parse::<u32>().is_err() {
                    bail!("DPI must be an integer")
                }
                vec!["bottle", "set", v[0], "--runtime", v[1], "--dpi", v[2]]
            }
            Preset => vec!["preset", "set", v[0]],
            Tricks => vec!["bottle", "winetricks", v[1]],
            Override => vec!["bottle", "override", v[3], v[0], v[1]],
            Register => vec!["runtime", "add", v[0], v[1], "--kind", v[2]],
            Create => vec!["bottle", "create", v[0], "--template", v[2]],
            Clone => vec!["bottle", "clone", v[0], v[1]],
            Diagnose => {
                let diag = if Path::new(v[0]).is_file() {
                    spigot_core::diagnose::diagnose_file(Path::new(v[0]))?
                } else {
                    spigot_core::diagnose::diagnose_text(v[0])
                };
                self.runner
                    .push_line(spigot_core::diagnose::format_diagnosis(&diag));
                self.console_open = true;
                return Ok(());
            }
        };
        let extra = match f.action {
            Preset => args(v[1])?,
            Tricks => args(v[0])?,
            Override if !v[2].is_empty() => vec!["--app".into(), v[2].into()],
            Create if !v[1].is_empty() => vec!["--runtime".into(), v[1].into()],
            _ => vec![],
        };
        command.extend(extra.iter().map(String::as_str));
        if self.runner.is_running(title) {
            bail!("This operation is already running")
        }
        self.run_action(title, &command);
        Ok(())
    }

    fn submit(&mut self) {
        match self.submit_form() {
            Ok(()) => self.modal = ModalState::None,
            Err(e) => {
                if let ModalState::Form(f) = &mut self.modal {
                    f.error = e.to_string()
                }
            }
        }
    }

    pub fn form_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let ModalState::Form(f) = &mut self.modal else {
            return;
        };
        let k = &event.keystroke;
        let value = &mut f.values[f.active];
        if k.key == "escape" {
            self.modal = ModalState::None
        } else if k.key == "enter" {
            self.submit()
        } else if k.key == "tab" {
            f.active = (f.active
                + if k.modifiers.shift {
                    f.values.len() - 1
                } else {
                    1
                })
                % f.values.len();
            f.select_all = true;
        } else if (k.modifiers.platform || k.modifiers.control) && k.key == "a" {
            f.select_all = true
        } else {
            let text = if k.modifiers.platform || k.modifiers.control {
                if k.key != "v" {
                    return;
                }
                cx.read_from_clipboard()
                    .and_then(|c| c.text())
                    .unwrap_or_default()
            } else {
                match k.key.as_str() {
                    "backspace" => String::new(),
                    "space" => " ".into(),
                    _ => {
                        let t = k.key_char.as_deref().unwrap_or(&k.key);
                        if t.chars().count() != 1 {
                            return;
                        }
                        t.to_owned()
                    }
                }
            };
            if f.select_all {
                value.clear()
            } else if k.key == "backspace" {
                value.pop();
            }
            value.push_str(&text);
            f.select_all = false;
            f.error.clear();
        }
        cx.stop_propagation();
        cx.notify();
    }
}

pub fn button(
    id: &'static str,
    label: &'static str,
    action: Action,
    t: Theme,
    cx: &mut Context<SpigotApp>,
) -> impl IntoElement {
    secondary_button(id, None, label, t).on_click(cx.listener(move |this, _, _, cx| {
        this.open_form(action);
        cx.notify();
    }))
}

pub fn render(f: &Form, t: Theme, cx: &mut Context<SpigotApp>) -> gpui::AnyElement {
    let (title, labels, submit) = f.action.fields();
    let mut body = div()
        .w(px(520.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .bg(t.bg_modal())
        .rounded(px(12.))
        .p(px(22.))
        .border_1()
        .border_color(t.border_card_hover())
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(18.))
                .child(title),
        );
    for (idx, label) in labels.iter().enumerate() {
        let active = f.active == idx;
        let value = f.values[idx].replace(['\r', '\n'], " ");
        let shown = if active && !f.select_all {
            format!("{value}│")
        } else {
            value
        };
        body = body
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(Theme::text_secondary())
                    .child(*label),
            )
            .child(
                div()
                    .id(("form-field", idx))
                    .rounded(px(6.))
                    .p(px(9.))
                    .h(px(38.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .bg(if active && f.select_all && !shown.is_empty() {
                        t.accent.soft()
                    } else {
                        t.bg_input()
                    })
                    .border_1()
                    .border_color(if active {
                        t.accent.color()
                    } else {
                        t.border_card()
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let ModalState::Form(f) = &mut this.modal {
                            f.active = idx;
                            f.select_all = false;
                            cx.notify()
                        }
                    }))
                    .child(shown),
            );
    }
    if !f.error.is_empty() {
        body = body.child(div().text_size(px(13.)).child(f.error.clone()))
    }
    body.child(
        div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .mt(px(6.))
            .child(
                secondary_button("form-cancel", None, "Cancel", t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.modal = ModalState::None;
                        cx.notify()
                    },
                )),
            )
            .child(
                primary_button("form-ok", None, submit, t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.submit();
                        cx.notify()
                    },
                )),
            ),
    )
    .into_any_element()
}
