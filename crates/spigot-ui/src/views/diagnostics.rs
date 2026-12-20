use super::forms::{button as action_button, Action};
use crate::components::{
    badge, icon, page_title, primary_button, secondary_button, section_title, settings_card,
    settings_row,
};
use crate::theme::Theme;
use crate::views::{NavSection, SettingsTab, SpigotApp};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, CursorStyle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use spigot_core::bottle::{reveal_in_file_manager, toggle_dxvk};
use spigot_core::config::logs_dir;

pub fn render(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app.theme();

    let mut health = div().flex().flex_col().gap(px(4.0));

    // Runtime check
    if let Some(rt) = app.active_runtime() {
        health = health.child(settings_row(
            t,
            "icons/check.svg",
            format!("Active Runtime: {}", rt.id),
            format!(
                "{} · {}",
                rt.version.as_deref().unwrap_or("unknown"),
                rt.wine_bin.display()
            ),
            badge("Ready", Theme::status_ok(), Theme::status_ok_bg()),
        ));
    } else {
        health = health.child(settings_row(
            t,
            "icons/alert.svg",
            "No Wine Runtime Found",
            "Add or install a compatibility layer in Runtimes before launching apps.",
            primary_button("diag-go-rt", None, "Open Runtimes", t).on_click(cx.listener(
                |this, _, _, cx| {
                    this.section = NavSection::Runtimes;
                    cx.notify();
                },
            )),
        ));
    }

    // Proactive bottle checks
    if let Some(b) = app.active_bottle().cloned() {
        if b.retina && b.dpi <= 96 {
            health = health.child(settings_row(
                t,
                "icons/alert.svg",
                format!("Bottle '{}': Retina Mode is on at 96 DPI", b.name),
                "Windows UI will look tiny. Raise DPI to 192–216 in Bottle Settings.",
                primary_button("diag-fix-dpi", None, "Open Settings", t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.section = NavSection::Settings;
                        this.settings_tab = SettingsTab::Bottle;
                        cx.notify();
                    },
                )),
            ));
        }
        if cfg!(target_os = "macos") && !b.dxvk_enabled {
            let b_fix = b.clone();
            health = health.child(settings_row(
                t,
                "icons/alert.svg",
                format!("Bottle '{}': DXVK is disabled", b.name),
                "Many Direct3D 11 games render a black screen on WineD3D/OpenGL on macOS.",
                primary_button("diag-enable-dxvk", None, "Enable DXVK", t).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.update_bottle(&b_fix, |rt| toggle_dxvk(rt, &b_fix, true));
                            cx.notify();
                    },
                )),
            ));
        } else {
            health = health.child(settings_row(
                t,
                "icons/check.svg",
                format!("Bottle '{}' Health", b.name),
                format!(
                    "DXVK {}, Retina {}, {} DPI, Dark Mode {}",
                    if b.dxvk_enabled { "on" } else { "off" },
                    if b.retina { "on" } else { "off" },
                    b.dpi,
                    if b.dark_mode { "on" } else { "off" },
                ),
                badge("Healthy", Theme::status_ok(), Theme::status_ok_bg()),
            ));
        }
    }

    let mut root = div()
        .w_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .mb(px(16.0))
                .child(page_title("Diagnostics"))
                .child(action_button("custom-diag","Diagnose…",Action::Diagnose,t,cx))
                .child(secondary_button("doctor-full",None,"Run Doctor",t).on_click(cx.listener(|this,_,_,cx|{
                    this.run_action("Doctor",&["doctor"]);cx.notify();
                })))
                .child(
                    secondary_button("diag-open-logs", Some("icons/folder.svg"), "Open Logs Folder", t)
                        .on_click(cx.listener(|_, _, _, _| {
                            if let Ok(dir) = logs_dir() {
                                let _ = reveal_in_file_manager(&dir);
                            }
                        })),
                ),
        )
        .child(section_title("System Health"))
        .child(health)
        .child(section_title("Crash History & Diagnosis"));

    if app.crash_logs.is_empty() {
        root = root.child(
            settings_card(t)
                .p(px(20.0))
                .text_size(px(13.0))
                .text_color(Theme::text_muted())
                .child("No crashes recorded in ~/.spigot/logs/. Any app crash will automatically appear here with a plain-English diagnosis and one-click fixes."),
        );
    } else {
        let mut picker = div().flex().flex_wrap().gap(px(6.0)).mb(px(10.0));
        for (idx, entry) in app.crash_logs.iter().enumerate() {
            let selected = idx == app.selected_crash;
            picker = picker.child(
                div()
                    .id(("crash-log-tab", idx))
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .font_family(Theme::MONO_FONT)
                    .text_size(px(11.5))
                    .bg(if selected { t.accent.color() } else { t.bg_card() })
                    .border_1()
                    .border_color(if selected { t.accent.color() } else { t.border_card() })
                    .text_color(if selected {
                        t.accent.on_accent()
                    } else {
                        Theme::text_secondary()
                    })
                    .cursor(CursorStyle::PointingHand)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_crash = idx;
                        cx.notify();
                    }))
                    .child(entry.filename.clone()),
            );
        }

        root = root.child(picker);

        if let Some(entry) = app.crash_logs.get(app.selected_crash) {
            let diag = &entry.diagnosis;
            let b_opt = app.active_bottle().cloned();

            let mut fix_bar = div().flex().flex_wrap().gap(px(8.0)).pt(px(8.0));
            if diag.category == "graphics" || diag.category == "crash" {
                if let Some(b_dxvk) = b_opt.clone() {
                    let target_on = !b_dxvk.dxvk_enabled;
                    fix_bar = fix_bar.child(
                        primary_button(
                            "diag-oneclick-dxvk",
                            Some("icons/gpu.svg"),
                            if target_on { "Enable DXVK" } else { "Disable DXVK" },
                            t,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.update_bottle(&b_dxvk, |rt| toggle_dxvk(rt, &b_dxvk, target_on));
                            cx.notify();
                        })),
                    );
                }
            }
            if let Some(b_restart) = b_opt {
                fix_bar = fix_bar.child(
                    secondary_button(
                        "diag-oneclick-restart",
                        Some("icons/refresh.svg"),
                        "Restart Bottle",
                        t,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.launch_wine_tool(&b_restart, "wineboot", &["-r"]);
                        cx.notify();
                    })),
                );
            }

            root = root.child(
                settings_card(t)
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(icon("icons/alert.svg", 16.0, Theme::status_err()))
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Theme::status_err())
                                    .child("Diagnosis"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(14.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(Theme::text_primary())
                            .child(diag.simple.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(Theme::text_secondary())
                            .child(format!("Details: {}", diag.technical)),
                    )
                    .when_some(diag.matched_line.clone(), |el, line| {
                        el.child(
                            div()
                                .font_family(Theme::MONO_FONT)
                                .text_size(px(11.5))
                                .text_color(Theme::text_muted())
                                .child(format!("Log: {line}")),
                        )
                    })
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(Theme::status_ok())
                            .child(format!("Fix: {}", diag.suggested_fix)),
                    )
                    .child(fix_bar),
            );
        }
    }

    root
}
