use super::forms::{button as action_button, Action};
use crate::components::{
    badge, danger_button, icon, page_title, primary_button, secondary_button, section_title,
    settings_card,
};
use crate::theme::Theme;
use crate::views::{ModalState, SpigotApp};
use gpui::{
    Context, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px,
};
use spigot_core::bottle::reveal_in_file_manager;
use spigot_core::runtime::{RuntimeInfo, set_default_runtime};
use std::collections::BTreeMap;

fn render_runtime_card(
    app: &SpigotApp,
    idx: usize,
    rt: &RuntimeInfo,
    cx: &mut Context<SpigotApp>,
) -> impl IntoElement {
    let t = app.theme();
    let id = rt.id.clone();
    let id_default = rt.id.clone();
    let id_remove = rt.id.clone();
    let kind = rt.kind.as_str().to_string();
    let ver = rt.version.clone().unwrap_or_else(|| "unknown".into());
    let path_str = rt.wine_bin.display().to_string();
    let root_dir = rt.root.clone();
    let is_default = rt.is_default;
    let is_registered = rt.source == "registered";
    let is_managed = rt.source == "spigot";

    let used_by: Vec<String> = app
        .bottles
        .iter()
        .filter(|b| {
            b.runtime
                .as_deref()
                .map(|r| r.eq_ignore_ascii_case(&rt.id))
                .unwrap_or(is_default)
        })
        .map(|b| b.name.clone())
        .collect();

    let mut caps = div()
        .flex()
        .flex_wrap()
        .gap(px(6.0))
        .child(badge(kind, t.accent.color(), t.accent.soft()));
    if rt.version.is_none() {
        caps = caps.child(badge("Version check failed", Theme::text_primary(), t.bg_control()));
    }

    let mut actions_row = div().flex().flex_wrap().items_center().gap(px(8.0));
    if is_default {
        actions_row = actions_row.child(badge("Active Default", Theme::status_ok(), Theme::status_ok_bg()));
    } else {
        actions_row = actions_row.child(
            primary_button(("rt-use", idx), Some("icons/check.svg"), "Set Default", t).on_click(
                cx.listener(move |this, _, _, cx| {
                    if let Err(err) = set_default_runtime(&mut this.cfg, &id_default) { this.report_error(err); }
                    this.reload();
                    cx.notify();
                }),
            ),
        );
    }

    actions_row = actions_row.child(
        secondary_button(("rt-open", idx), Some("icons/folder.svg"), "Reveal", t).on_click(
            cx.listener(move |_, _, _, _| {
                let _ = reveal_in_file_manager(&root_dir);
            }),
        ),
    );

    if is_registered || is_managed {
        let label = if is_managed { "Uninstall" } else { "Remove" };
        actions_row = actions_row.child(
            danger_button(("rt-remove", idx), Some("icons/trash.svg"), label).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.modal = ModalState::ConfirmRemoveRuntime {
                        id: id_remove.clone(),
                        managed: is_managed,
                    };
                    cx.notify();
                }),
            ),
        );
    }

    settings_card(t)
        .p(px(20.0))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.0))
                .child(icon("icons/layers.svg", 22.0, t.accent.color()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_size(px(15.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Theme::text_primary())
                                        .child(id),
                                )
                                .child(
                                    div()
                                        .font_family(Theme::MONO_FONT)
                                        .text_size(px(12.0))
                                        .text_color(Theme::text_muted())
                                        .child(ver),
                                )
                                .child(badge(rt.source.clone(), Theme::text_muted(), t.bg_input())),
                        )
                        .child(caps)
                        .child(
                            div()
                                .font_family(Theme::MONO_FONT)
                                .text_size(px(11.0))
                                .text_color(Theme::text_muted())
                                .child(if used_by.is_empty() {
                                    path_str
                                } else {
                                    format!("{path_str}  ·  used by: {}", used_by.join(", "))
                                }),
                        ),
                ),
        )
        .child(actions_row)
}

pub fn render(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app.theme();

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .mb(px(18.0))
        .child(page_title("Runtimes"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(action_button("custom-register","Register path…",Action::Register,t,cx))
                .child(
                    secondary_button(
                        "rt-check-updates",
                        Some("icons/download.svg"),
                        "Check Updates",
                        t,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.check_updates_async();
                        cx.notify();
                    })),
                )
                .child(
                    primary_button("rt-add-btn", Some("icons/plus.svg"), "Add Runtime", t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_add_runtime_modal();
                            cx.notify();
                        })),
                ),
        );

    let mut root = div().w_full().flex().flex_col().child(header);

    if let Some(status) = app.runner.install_status() {
        root = root.child(
            settings_card(t)
                .mb(px(14.0))
                .px(px(16.0))
                .py(px(12.0))
                .border_color(t.accent.color())
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(icon("icons/download.svg", 16.0, t.accent.color()))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(Theme::text_primary())
                        .child(status),
                ),
        );
    }

    if let Some(status) = app.runner.update_status() {
        root = root.child(
            settings_card(t)
                .mb(px(14.0))
                .px(px(16.0))
                .py(px(12.0))
                .border_color(t.accent.border_tint())
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(icon("icons/sparkles.svg", 16.0, t.accent.color()))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(Theme::text_primary())
                        .child(status),
                ),
        );
    }

    if app.cfg.ui.group_runtimes {
        let mut grouped: BTreeMap<String, Vec<(usize, &RuntimeInfo)>> = BTreeMap::new();
        for (idx, rt) in app.runtimes.iter().enumerate() {
            grouped
                .entry(rt.kind.as_str().to_string())
                .or_default()
                .push((idx, rt));
        }
        for (kind, items) in grouped {
            let mut stack = div().flex().flex_col().gap(px(8.0));
            for (idx, rt) in items {
                stack = stack.child(render_runtime_card(app, idx, rt, cx));
            }
            root = root.child(section_title(kind.to_uppercase())).child(stack);
        }
    } else {
        let mut stack = div().flex().flex_col().gap(px(8.0));
        for (idx, rt) in app.runtimes.iter().enumerate() {
            stack = stack.child(render_runtime_card(app, idx, rt, cx));
        }
        root = root
            .child(section_title("Installed Compatibility Layers"))
            .child(stack);
    }

    root
}
