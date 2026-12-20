use super::forms::{button as action_button, Action};
use crate::components::{
    badge, danger_button, icon, interactive_card, page_title, primary_button, secondary_button,
    section_title, settings_card,
};
use crate::theme::Theme;
use crate::views::SpigotApp;
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, CursorStyle, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, div, img, linear_color_stop,
    linear_gradient, px, rgb, rgba,
};
use spigot_core::bottle::reveal_in_file_manager;
use spigot_core::launcher::DiscoveredApp;

fn render_app_card(
    app_state: &SpigotApp,
    idx: usize,
    app: &DiscoveredApp,
    id_prefix: &'static str,
    cx: &mut Context<SpigotApp>,
) -> impl IntoElement {
    let t = app_state.theme();
    let name = app.name.clone();
    let name_pin = app.name.clone();
    let app_for_launch = app.clone();
    let kind = app.kind.clone();
    let bottle = app.bottle.clone();
    let pinned = app_state.is_pinned(&app.name);
    let running = app_state.runner.is_running(&app.process_key());

    let banner: gpui::AnyElement = if let Some(ref header) = app.header_image {
        div()
            .w_full()
            .h(px(126.0))
            .overflow_hidden()
            .child(img(header.clone()).w_full().h_full().object_fit(ObjectFit::Cover))
            .into_any_element()
    } else if let Some(ref ic) = app.icon_image {
        div()
            .w_full()
            .h(px(126.0))
            .bg(linear_gradient(
                135.0,
                linear_color_stop(rgb(0x0d2130), 0.0),
                linear_color_stop(rgb(0x163144), 1.0),
            ))
            .border_b_1()
            .border_color(t.border_subtle())
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(ic.clone())
                    .w(px(68.0))
                    .h(px(68.0))
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element()
    } else {
        let (c1, c2, svg_path) = if name.eq_ignore_ascii_case("steam") {
            (rgb(0x0f273c), rgb(0x1b3f5e), "icons/steam.svg")
        } else {
            (rgb(0x13283a), rgb(0x21354a), "icons/sparkles.svg")
        };
        div()
            .w_full()
            .h(px(126.0))
            .bg(linear_gradient(
                135.0,
                linear_color_stop(c1, 0.0),
                linear_color_stop(c2, 1.0),
            ))
            .border_b_1()
            .border_color(t.border_subtle())
            .flex()
            .items_center()
            .justify_center()
            .child(icon(svg_path, 38.0, t.accent.color()))
            .into_any_element()
    };

    interactive_card((id_prefix, idx), t)
        .w(px(274.0))
        .overflow_hidden()
        .flex()
        .flex_col()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.selected_app = Some(idx);
            this.page_epoch = this.page_epoch.wrapping_add(1);
            cx.notify();
        }))
        .child(
            div()
                .relative()
                .child(banner)
                .child(
                    div()
                        .id(SharedString::from(format!("{id_prefix}-pin-{idx}")))
                        .absolute()
                        .top(px(8.0))
                        .right(px(8.0))
                        .p(px(6.0))
                        .rounded(px(6.0))
                        .bg(if pinned { t.accent.color() } else { t.bg_modal() })
                        .cursor(CursorStyle::PointingHand)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_pin(&name_pin);
                            cx.notify();
                        }))
                        .child(icon(
                            "icons/pin.svg",
                            13.0,
                            if pinned { t.accent.on_accent() } else { Theme::text_secondary() },
                        )),
                ),
        )
        .child(
            div()
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Theme::text_primary())
                                .child(name),
                        )
                        .child(badge(kind, t.accent.color(), t.accent.soft())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(Theme::text_muted())
                                .child(format!("Bottle: {bottle}")),
                        )
                        .child(
                            primary_button(
                                SharedString::from(format!("{id_prefix}-play-{idx}")),
                                Some(if running {
                                    "icons/stop-solid.svg"
                                } else {
                                    "icons/play-solid.svg"
                                }),
                                if running { "Stop" } else { "Play" },
                                t,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if this.runner.is_running(&app_for_launch.process_key()) {
                                    this.runner.stop(&app_for_launch.process_key());
                                } else {
                                    this.launch_discovered_app(&app_for_launch);
                                }
                                cx.notify();
                            })),
                        ),
                ),
        )
}

pub fn render(app_state: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app_state.theme();

    // Steam-style detail page when an app is selected
    if let Some(idx) = app_state.selected_app {
        if let Some(app) = app_state.apps.get(idx) {
            let name = app.name.clone();
            let name_pin = app.name.clone();
            let app_launch = app.clone();
            let kind = app.kind.clone();
            let bottle = app.bottle.clone();
            let exe = app.exe.display().to_string();
            let folder = app
                .exe
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| app.exe.clone());
            let appid = app.steam_appid.clone();
            let pinned = app_state.is_pinned(&app.name);
            let running = app_state.runner.is_running(&app.process_key());

            let hero_banner: gpui::AnyElement = if let Some(ref hero) = app.hero_image {
                div()
                    .relative()
                    .w_full()
                    .h(px(260.0))
                    .overflow_hidden()
                    .child(img(hero.clone()).w_full().h_full().object_fit(ObjectFit::Cover))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(rgba(0x00000018), 0.0),
                                linear_color_stop(rgba(0x0c1b25f2), 1.0),
                            )),
                    )
                    .when_some(app.logo_image.clone(), |el, logo| {
                        // Constrain both width and height so stacked multi-line game logos never clip.
                        el.child(
                            div()
                                .absolute()
                                .bottom(px(20.0))
                                .left(px(28.0))
                                .w(px(360.0))
                                .h(px(140.0))
                                .flex()
                                .items_end()
                                .child(
                                    img(logo)
                                        .w_full()
                                        .h_full()
                                        .object_fit(ObjectFit::Contain),
                                ),
                        )
                    })
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .h(px(156.0))
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(rgb(0x0d2130), 0.0),
                        linear_color_stop(rgb(0x183448), 1.0),
                    ))
                    .px(px(24.0))
                    .pb(px(18.0))
                    .flex()
                    .items_end()
                    .gap(px(16.0))
                    .when_some(app.icon_image.clone(), |el, ic| {
                        el.child(img(ic).w(px(64.0)).h(px(64.0)).object_fit(ObjectFit::Contain))
                    })
                    .child(
                        div()
                            .text_size(px(28.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child(name.clone()),
                    )
                    .into_any_element()
            };

            let play_btn: gpui::AnyElement = if running {
                danger_button("detail-stop-btn", Some("icons/stop-solid.svg"), "Stop")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.runner.stop(&app_launch.process_key());
                        cx.notify();
                    }))
                    .into_any_element()
            } else {
                primary_button("detail-play-btn", Some("icons/play-solid.svg"), "Play", t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.launch_discovered_app(&app_launch);
                        cx.notify();
                    }))
                    .into_any_element()
            };

            return div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div().flex().child(
                        secondary_button(
                            "back-to-apps",
                            Some("icons/arrow-left.svg"),
                            "Back to Apps & Games",
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.selected_app = None;
                            this.page_epoch = this.page_epoch.wrapping_add(1);
                            cx.notify();
                        })),
                    ),
                )
                .child(
                    settings_card(t)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(hero_banner)
                        .child(
                            div()
                                .p(px(24.0))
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
                                                .flex_col()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_size(px(22.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(Theme::text_primary())
                                                        .child(name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .gap(px(8.0))
                                                        .child(badge(
                                                            kind,
                                                            t.accent.color(),
                                                            t.accent.soft(),
                                                        ))
                                                        .child(badge(
                                                            format!("Bottle: {bottle}"),
                                                            Theme::text_secondary(),
                                                            t.bg_control(),
                                                        ))
                                                        .when_some(appid, |el, id| {
                                                            el.child(badge(
                                                                format!("Steam #{id}"),
                                                                Theme::text_secondary(),
                                                                t.bg_control(),
                                                            ))
                                                        }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(play_btn)
                                                .child(
                                                    secondary_button(
                                                        "detail-pin-btn",
                                                        Some("icons/pin.svg"),
                                                        if pinned { "Pinned" } else { "Pin" },
                                                        t,
                                                    )
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.toggle_pin(&name_pin);
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    secondary_button(
                                                        "detail-reveal-btn",
                                                        Some("icons/folder.svg"),
                                                        "Open Folder",
                                                        t,
                                                    )
                                                    .on_click(cx.listener(move |_, _, _, _| {
                                                        let _ = reveal_in_file_manager(&folder);
                                                    })),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .pt(px(12.0))
                                        .border_t_1()
                                        .border_color(t.border_subtle())
                                        .font_family(Theme::MONO_FONT)
                                        .text_size(px(11.5))
                                        .text_color(Theme::text_muted())
                                        .child(exe),
                                ),
                        ),
                );
        }
    }

    let is_list = app_state.cfg.ui.apps_layout.eq_ignore_ascii_case("list");

    let mut pinned_el = if is_list {
        div().flex().flex_col().gap(px(6.0))
    } else {
        div().flex().flex_wrap().gap(px(14.0))
    };
    let mut has_pinned = false;

    let mut container = if is_list {
        div().flex().flex_col().gap(px(6.0))
    } else {
        div().flex().flex_wrap().gap(px(14.0))
    };

    for (idx, app) in app_state.apps.iter().enumerate() {
        let is_pinned = app_state.is_pinned(&app.name);
        if !is_list {
            if is_pinned {
                has_pinned = true;
                pinned_el = pinned_el.child(render_app_card(app_state, idx, app, "pin-app", cx));
            }
            container = container.child(render_app_card(app_state, idx, app, "lib-app", cx));
        } else {
            let make_row = |prefix: &'static str, cx: &mut Context<SpigotApp>| {
                let name = app.name.clone();
                let app_launch = app.clone();
                let kind = app.kind.clone();
                let exe = app.exe.display().to_string();
                let running = app_state.runner.is_running(&app.process_key());
                interactive_card((prefix, idx), t)
                    .w_full()
                    .min_h(px(64.0))
                    .px(px(18.0))
                    .py(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_app = Some(idx);
                        this.page_epoch = this.page_epoch.wrapping_add(1);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .child(if let Some(ref ic) = app.icon_image {
                                img(ic.clone())
                                    .w(px(30.0))
                                    .h(px(30.0))
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element()
                            } else {
                                icon("icons/play.svg", 18.0, t.accent.color()).into_any_element()
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(Theme::text_primary())
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .font_family(Theme::MONO_FONT)
                                            .text_size(px(11.0))
                                            .text_color(Theme::text_muted())
                                            .child(exe),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(badge(kind, t.accent.color(), t.accent.soft()))
                            .child(
                                primary_button(
                                    SharedString::from(format!("{prefix}-play-{idx}")),
                                    Some(if running {
                                        "icons/stop-solid.svg"
                                    } else {
                                        "icons/play-solid.svg"
                                    }),
                                    if running { "Stop" } else { "Play" },
                                    t,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if this.runner.is_running(&app_launch.process_key()) {
                                        this.runner.stop(&app_launch.process_key());
                                    } else {
                                        this.launch_discovered_app(&app_launch);
                                    }
                                    cx.notify();
                                })),
                            )
                            .child(icon("icons/chevron-right.svg", 14.0, Theme::text_muted())),
                    )
            };

            if is_pinned {
                has_pinned = true;
                pinned_el = pinned_el.child(make_row("pin-row", cx));
            }
            container = container.child(make_row("app-row", cx));
        }
    }

    let mut root = div()
        .w_full()
        .flex()
        .flex_col()
        .child(div().flex().items_center().justify_between()
            .child(page_title("Apps & Games"))
            .child(action_button("run-custom","Run…",Action::Run,t,cx)));

    if has_pinned {
        root = root
            .child(section_title("Pinned"))
            .child(pinned_el)
            .child(section_title("All Apps & Games"));
    } else {
        root = root.child(div().h(px(18.0)));
    }

    root.child(container)
}
