use super::forms::{button as action_button, Action};
use crate::components::{
    badge, danger_button, icon, page_title, primary_button, secondary_button, settings_card,
};
use crate::theme::Theme;
use crate::views::{ModalState, NavSection, SettingsTab, SpigotApp};
use gpui::{
    Context, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px,
};
use spigot_core::bottle::{clone_bottle, kill_bottle_processes, reveal_in_file_manager};

pub fn render(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app.theme();

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .mb(px(20.0))
        .child(page_title("Bottles"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    action_button("custom-create","Custom…",Action::Create,t,cx))
                .child(action_button("custom-clone","Clone…",Action::Clone,t,cx))
                .child(action_button("custom-tool","Tool…",Action::Tool,t,cx))
                .child(action_button("custom-tricks","Verbs…",Action::Tricks,t,cx))
                .child(primary_button("new-bottle-btn", Some("icons/plus.svg"), "New Bottle", t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.modal = ModalState::NewBottle {
                                template: "gaming".into(),
                                counter: this.bottles.len() + 1,
                            };
                            cx.notify();
                        })),
                ),
        );

    let mut list = div().flex().flex_col().gap(px(12.0));

    if app.bottles.is_empty() {
        list = list.child(
            settings_card(t)
                .p(px(22.0))
                .text_size(px(13.5))
                .text_color(Theme::text_muted())
                .child("No bottles found. Click New Bottle to initialize a clean prefix in ~/.spigot/bottles/."),
        );
    }

    for (idx, b) in app.bottles.iter().enumerate() {
        let b_name = b.name.clone();
        let b_path = b.path.display().to_string();
        let drive_c = b.path.join("drive_c");
        let size_str = app
            .bottle_sizes
            .get(idx)
            .cloned()
            .unwrap_or_else(|| "—".into());
        let app_count = app
            .apps
            .iter()
            .filter(|a| a.bottle.eq_ignore_ascii_case(&b.name))
            .count();
        let rt_label = b
            .runtime
            .clone()
            .or_else(|| app.runtimes.iter().find(|r| r.is_default).map(|r| r.id.clone()))
            .unwrap_or_else(|| "default".into());

        let b_cfg = b.clone();
        let b_reg = b.clone();
        let b_cmd = b.clone();
        let b_restart = b.clone();
        let b_kill = b.clone();
        let b_clone = b.clone();
        let name_tricks = b.name.clone();
        let name_del = b.name.clone();

        list = list.child(
            settings_card(t)
                .p(px(20.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.0))
                                .child(icon("icons/bottle.svg", 24.0, t.accent.color()))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_size(px(16.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(Theme::text_primary())
                                                        .child(b_name.clone()),
                                                )
                                                .child(badge(
                                                    size_str,
                                                    t.accent.color(),
                                                    t.accent.soft(),
                                                ))
                                                .child(badge(
                                                    format!("{app_count} apps"),
                                                    Theme::text_secondary(),
                                                    t.bg_control(),
                                                ))
                                                .child(badge(
                                                    if b.dxvk_enabled {
                                                        "DXVK On"
                                                    } else {
                                                        "DXVK Off"
                                                    },
                                                    if b.dxvk_enabled {
                                                        Theme::status_ok()
                                                    } else {
                                                        Theme::status_warn()
                                                    },
                                                    if b.dxvk_enabled {
                                                        Theme::status_ok_bg()
                                                    } else {
                                                        Theme::status_warn_bg()
                                                    },
                                                ))
                                                .child(badge(
                                                    format!("{} DPI", b.dpi),
                                                    Theme::text_secondary(),
                                                    t.bg_control(),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .font_family(Theme::MONO_FONT)
                                                .text_size(px(11.5))
                                                .text_color(Theme::text_muted())
                                                .child(format!("{b_path}  ·  runtime: {rt_label}")),
                                        ),
                                ),
                        )
                        .child(
                            secondary_button(
                                ("bottle-settings-jump", idx),
                                Some("icons/settings.svg"),
                                "Settings",
                                t,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_bottle = idx;
                                this.refresh_overrides();
                                this.settings_tab = SettingsTab::Bottle;
                                this.navigate(NavSection::Settings);
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    div()
                        .pt(px(12.0))
                        .border_t_1()
                        .border_color(t.border_subtle())
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.0))
                                .child(
                                    secondary_button(
                                        ("bottle-open-c", idx),
                                        Some("icons/folder.svg"),
                                        "Open C:",
                                        t,
                                    )
                                    .on_click(cx.listener(move |_, _, _, _| {
                                        let _ = reveal_in_file_manager(&drive_c);
                                    })),
                                )
                                .child(
                                    secondary_button(
                                        ("bottle-winecfg", idx),
                                        Some("icons/sliders.svg"),
                                        "winecfg",
                                        t,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.launch_wine_tool(&b_cfg, "winecfg", &[]);
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    secondary_button(
                                        ("bottle-regedit", idx),
                                        Some("icons/wrench.svg"),
                                        "regedit",
                                        t,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.launch_wine_tool(&b_reg, "regedit", &[]);
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    secondary_button(
                                        ("bottle-cmd", idx),
                                        Some("icons/terminal.svg"),
                                        "cmd",
                                        t,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.launch_wine_tool(&b_cmd, "cmd", &[]);
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    secondary_button(
                                        ("bottle-winetricks", idx),
                                        Some("icons/sparkles.svg"),
                                        "Winetricks",
                                        t,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = ModalState::Winetricks {
                                            bottle_name: name_tricks.clone(),
                                        };
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    secondary_button(
                                        ("bottle-clone", idx),
                                        Some("icons/copy.svg"),
                                        "Clone",
                                        t,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let new_name =
                                            this.next_bottle_name(&format!("{}-copy", b_clone.name), this.bottles.len() + 1);
                                        match clone_bottle(&mut this.cfg, &b_clone, &new_name) {
                                            Ok(_) => {
                                                this.runner.push_line(format!(
                                                    "[spigot] Cloned bottle '{}' → '{new_name}' (copy-on-write)",
                                                    b_clone.name
                                                ));
                                                this.reload();
                                            }
                                            Err(e) => {
                                                this.runner
                                                    .push_line(format!("[spigot] Clone failed: {e}"));
                                                this.console_open = true;
                                            }
                                        }
                                        cx.notify();
                                    })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(
                                    secondary_button(
                                        ("bottle-restart", idx),
                                        Some("icons/refresh.svg"),
                                        "Restart",
                                        t,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.launch_wine_tool(&b_restart, "wineboot", &["-r"]);
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    secondary_button(
                                        ("bottle-kill", idx),
                                        Some("icons/power.svg"),
                                        "Kill",
                                        t,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(rt) = this.runtime_for(&b_kill) {
                                            if let Err(err) = kill_bottle_processes(&rt, &b_kill) {
                                                this.report_error(err);
                                                cx.notify();
                                                return;
                                            }
                                            this.runner.push_line(format!(
                                                "[spigot] Stopped all processes in '{}'",
                                                b_kill.name
                                            ));
                                        }
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    danger_button(
                                        ("bottle-del", idx),
                                        Some("icons/trash.svg"),
                                        "Delete",
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = ModalState::ConfirmDeleteBottle {
                                            name: name_del.clone(),
                                        };
                                        cx.notify();
                                    })),
                                ),
                        ),
                ),
        );
    }

    div().w_full().flex().flex_col().child(header).child(list)
}
