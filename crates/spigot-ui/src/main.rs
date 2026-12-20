mod components;
mod icons;
mod platform_blur;
mod runner;
mod theme;
mod views;

use components::{
    choice_chip, ease_out_cubic, ease_out_quint, icon, nav_item, primary_button, secondary_button,
    status_divider, status_segment,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    Animation, AnimationExt as _, App, AppContext, Application, Bounds, Context, CursorStyle,
    FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, div, point, px, size, transparent_black,
};
use icons::SpigotAssets;
use std::time::Duration;
use theme::Theme;
use views::{
    CloseOverlay, ConsoleFilter, ModalState, NavApps, NavBottles, NavDiagnostics, NavRuntimes,
    NavSection, NavSettings, RefreshData, SpigotApp, ToggleConsole, TogglePalette, ToggleSidebar,
};

impl SpigotApp {
    fn render_titlebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let left_pad = if cfg!(target_os = "macos") { 78.0 } else { 14.0 };

        div()
            .h(px(40.0))
            .w_full()
            .pl(px(left_pad))
            .pr(px(16.0))
            .bg(t.bg_chrome())
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id("toggle-sidebar-btn")
                            .p(px(6.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(t.bg_nav_hover()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sidebar();
                                cx.notify();
                            }))
                            .child(icon("icons/menu.svg", 15.0, Theme::text_secondary())),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child("Spigot"),
                    ),
            )
            .child(
                div()
                    .font_family(Theme::MONO_FONT)
                    .text_size(px(11.0))
                    .text_color(Theme::text_muted())
                    .child("v0.1.0"),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let collapsed = self.sidebar_collapsed;
        let epoch = self.sidebar_epoch;

        let mut nav_top = div().flex().flex_col().gap(px(3.0));

        if collapsed {
            nav_top = nav_top.child(
                div()
                    .id("sidebar-search-collapsed")
                    .mb(px(8.0))
                    .w_full()
                    .h(px(36.0))
                    .rounded(px(6.0))
                    .bg(t.bg_input())
                    .border_1()
                    .border_color(t.border_control())
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(t.bg_nav_hover()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.query.clear();
                        this.palette_open = true;
                        cx.notify();
                    }))
                    .child(icon("icons/search.svg", 15.0, Theme::text_secondary())),
            );
        } else {
            nav_top = nav_top.child(
                div()
                    .id("sidebar-search-btn")
                    .mb(px(10.0))
                    .h(px(34.0))
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .bg(t.bg_input())
                    .border_1()
                    .border_color(t.border_control())
                    .border_b_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.5))
                    .text_color(Theme::text_muted())
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(t.bg_nav_hover()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.query.clear();
                        this.palette_open = true;
                        cx.notify();
                    }))
                    .child("Search  ⌘K")
                    .child(icon("icons/search.svg", 14.0, Theme::text_muted())),
            );
        }

        nav_top = nav_top
            .child(
                nav_item(
                    "nav-apps",
                    "icons/play.svg",
                    "Apps & Games",
                    Some(self.apps.len()),
                    self.section == NavSection::Apps,
                    collapsed,
                    t,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(NavSection::Apps);
                    cx.notify();
                })),
            )
            .child(div().my(px(6.0)).h(px(1.0)).w_full().bg(t.border_subtle()))
            .child(
                nav_item(
                    "nav-bottles",
                    "icons/bottle.svg",
                    "Bottles",
                    Some(self.bottles.len()),
                    self.section == NavSection::Bottles,
                    collapsed,
                    t,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(NavSection::Bottles);
                    cx.notify();
                })),
            )
            .child(
                nav_item(
                    "nav-runtimes",
                    "icons/layers.svg",
                    "Runtimes",
                    Some(self.runtimes.len()),
                    self.section == NavSection::Runtimes,
                    collapsed,
                    t,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(NavSection::Runtimes);
                    cx.notify();
                })),
            )
            .child(
                nav_item(
                    "nav-diagnostics",
                    "icons/diagnostics.svg",
                    "Diagnostics",
                    if self.crash_logs.is_empty() {
                        None
                    } else {
                        Some(self.crash_logs.len())
                    },
                    self.section == NavSection::Diagnostics,
                    collapsed,
                    t,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(NavSection::Diagnostics);
                    cx.notify();
                })),
            );

        let panel = div()
            .h_full()
            .bg(t.bg_chrome())
            .px(px(10.0))
            .py(px(8.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_between()
            .child(nav_top)
            .child(
                div()
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(t.border_subtle())
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        nav_item(
                            "nav-settings",
                            "icons/settings.svg",
                            "Settings",
                            None,
                            self.section == NavSection::Settings,
                            collapsed,
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(NavSection::Settings);
                            cx.notify();
                        })),
                    )
                    .child(
                        nav_item(
                            "nav-refresh",
                            "icons/refresh.svg",
                            "Refresh",
                            None,
                            false,
                            collapsed,
                            t,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reload();
                            cx.notify();
                        })),
                    ),
            );

        if epoch == 0 {
            panel.w(px(if collapsed { 72.0 } else { 256.0 })).into_any_element()
        } else {
            let (from_w, to_w) = if collapsed { (256.0, 72.0) } else { (72.0, 256.0) };
            panel
                .with_animation(
                    SharedString::from(format!("sidebar-w-{epoch}")),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint),
                    move |el, delta| el.w(px(from_w + (to_w - from_w) * delta)),
                )
                .into_any_element()
        }
    }

    fn render_console_drawer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let all_lines = self.runner.lines();
        let filtered: Vec<String> = all_lines
            .into_iter()
            .filter(|l| match self.console_filter {
                ConsoleFilter::All => true,
                ConsoleFilter::Errors => {
                    let ll = l.to_ascii_lowercase();
                    ll.contains("err:") || ll.contains("error") || ll.contains("fail")
                }
            })
            .collect();

        let mut lines_el = div()
            .id("console-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(3.0));

        for line in filtered.iter().rev().take(60).rev() {
            let ll = line.to_ascii_lowercase();
            let color = if ll.contains("err:") || ll.contains("error") || ll.contains("fail") {
                Theme::status_err()
            } else if line.starts_with("[spigot]") {
                t.accent.color()
            } else {
                Theme::text_secondary()
            };
            lines_el = lines_el.child(
                div()
                    .font_family(Theme::MONO_FONT)
                    .text_size(px(11.5))
                    .text_color(color)
                    .child(line.clone()),
            );
        }

        let epoch = self.console_epoch;
        div()
            .w_full()
            .overflow_hidden()
            .bg(t.bg_statusbar())
            .border_t_1()
            .border_color(t.border_card())
            .px(px(18.0))
            .py(px(10.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon("icons/terminal.svg", 14.0, t.accent.color()))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Theme::text_primary())
                                    .child("Live Console"),
                            )
                            .child(
                                choice_chip(
                                    "cf-all",
                                    "All",
                                    self.console_filter == ConsoleFilter::All,
                                    t,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.console_filter = ConsoleFilter::All;
                                    cx.notify();
                                })),
                            )
                            .child(
                                choice_chip(
                                    "cf-err",
                                    "Errors",
                                    self.console_filter == ConsoleFilter::Errors,
                                    t,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.console_filter = ConsoleFilter::Errors;
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                secondary_button("console-clear", None, "Clear", t).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.runner.clear_lines();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .id("close-console-btn")
                                    .p(px(5.0))
                                    .rounded(px(5.0))
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(move |s| s.bg(t.bg_nav_hover()))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.console_open = false;
                                        cx.notify();
                                    }))
                                    .child(icon("icons/close.svg", 13.0, Theme::text_muted())),
                            ),
                    ),
            )
            .child(lines_el)
            .with_animation(
                SharedString::from(format!("console-open-{epoch}")),
                Animation::new(Duration::from_millis(190)).with_easing(ease_out_quint),
                |el, delta| el.h(px(delta * 190.0)).opacity(delta),
            )
    }

    fn render_statusbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let rt = self
            .active_runtime()
            .map(|r| r.id.clone())
            .unwrap_or_else(|| "no runtime".into());
        let bottle = self
            .active_bottle()
            .map(|b| b.name.clone())
            .unwrap_or_else(|| "no bottle".into());
        let dxvk_on = self.active_bottle().map(|b| b.dxvk_enabled).unwrap_or(false);
        let running = self.runner.running_count();

        div()
            .h(px(32.0))
            .w_full()
            .px(px(12.0))
            .bg(t.bg_statusbar())
            .border_t_1()
            .border_color(t.border_subtle())
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(status_segment(
                        Some(t.accent.color()),
                        Some("icons/layers.svg"),
                        rt,
                        Theme::text_primary(),
                    ))
                    .child(status_divider(t))
                    .child(status_segment(
                        None,
                        Some("icons/bottle.svg"),
                        bottle,
                        Theme::text_secondary(),
                    ))
                    .child(status_divider(t))
                    .child(status_segment(
                        Some(if dxvk_on { Theme::status_ok() } else { Theme::status_warn() }),
                        None,
                        if dxvk_on { "DXVK" } else { "WineD3D" },
                        if dxvk_on { Theme::status_ok() } else { Theme::status_warn() },
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(status_segment(
                        Some(if running > 0 { Theme::status_ok() } else { Theme::text_muted() }),
                        None,
                        if running == 0 {
                            "Idle".to_string()
                        } else {
                            format!("{running} running")
                        },
                        if running > 0 { Theme::text_primary() } else { Theme::text_muted() },
                    ))
                    .child(status_divider(t))
                    .child(
                        div()
                            .id("statusbar-console-btn")
                            .px(px(9.0))
                            .h(px(24.0))
                            .rounded(px(4.0))
                            .bg(if self.console_open { t.accent.soft() } else { gpui::rgba(0x00000000) })
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .font_family(Theme::MONO_FONT)
                            .text_size(px(11.5))
                            .text_color(if self.console_open {
                                t.accent.color()
                            } else {
                                Theme::text_secondary()
                            })
                            .cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(t.bg_nav_hover()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_console();
                                cx.notify();
                            }))
                            .child(icon(
                                "icons/terminal.svg",
                                12.5,
                                if self.console_open {
                                    t.accent.color()
                                } else {
                                    Theme::text_secondary()
                                },
                            ))
                            .child("Console  ⌘J"),
                    ),
            )
    }

    fn render_crash_toast(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let crash = self.active_crash_toast.as_ref()?;
        let t = self.theme();
        let title = format!("{} crashed", crash.app_name);
        let summary = crash.diagnosis.simple.clone();
        let fix = crash.diagnosis.suggested_fix.clone();

        Some(
            div()
                .absolute()
                .top(px(52.0))
                .w(px(420.0))
                .bg(t.bg_modal())
                .border_1()
                .border_color(Theme::status_err())
                .rounded(px(10.0))
                .p(px(16.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(icon("icons/alert.svg", 16.0, Theme::status_err()))
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Theme::status_err())
                                        .child(title),
                                ),
                        )
                        .child(
                            div()
                                .id("dismiss-crash-toast")
                                .p(px(4.0))
                                .rounded(px(4.0))
                                .cursor(CursorStyle::PointingHand)
                                .hover(move |s| s.bg(t.bg_nav_hover()))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.active_crash_toast = None;
                                    cx.notify();
                                }))
                                .child(icon("icons/close.svg", 13.0, Theme::text_muted())),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(Theme::text_primary())
                        .child(summary),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(Theme::status_ok())
                        .child(format!("Fix: {fix}")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .pt(px(4.0))
                        .child(
                            primary_button(
                                "toast-open-diag",
                                Some("icons/diagnostics.svg"),
                                "Open Diagnosis",
                                t,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate(NavSection::Diagnostics);
                                this.active_crash_toast = None;
                                cx.notify();
                            })),
                        )
                        .child(
                            secondary_button(
                                "toast-open-console",
                                Some("icons/terminal.svg"),
                                "Console",
                                t,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.console_open {
                                    this.toggle_console();
                                }
                                this.active_crash_toast = None;
                                cx.notify();
                            })),
                        ),
                )
                .with_animation(
                    "crash-toast-slide",
                    Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint),
                    |el, delta| el.opacity(delta).right(px(20.0 - (1.0 - delta) * 36.0)),
                )
                .into_any_element(),
        )
    }

    fn palette_pages() -> [(&'static str, &'static str, NavSection); 5] {
        [
            ("icons/play.svg", "Apps & Games", NavSection::Apps),
            ("icons/bottle.svg", "Bottles", NavSection::Bottles),
            ("icons/layers.svg", "Runtimes", NavSection::Runtimes),
            ("icons/diagnostics.svg", "Diagnostics", NavSection::Diagnostics),
            ("icons/settings.svg", "Settings", NavSection::Settings),
        ]
    }

    fn render_palette(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let query = self.query.trim().to_lowercase();
        let nav_items = Self::palette_pages();

        let mut list = div().id("search-results").max_h(px(350.0)).overflow_y_scroll()
            .flex().flex_col().gap(px(3.0));
        let mut has_results = false;
        for (idx, (ic, label, target)) in nav_items.into_iter().enumerate() {
            if !label.to_lowercase().contains(&query) {
                continue;
            }
            has_results = true;
            list = list.child(
                div()
                    .id(("palette-nav", idx)).flex_shrink_0()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .text_size(px(13.5))
                    .text_color(Theme::text_primary())
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(t.bg_nav_hover()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.navigate(target);
                        this.palette_open = false;
                        cx.notify();
                    }))
                    .child(icon(ic, 15.0, t.accent.color()))
                    .child(label),
            );
        }

        if !self.apps.is_empty() {
            for (idx, app) in self.apps.iter().enumerate() {
                let label = format!("Launch {}", app.name);
                if !label.to_lowercase().contains(&query) {
                    continue;
                }
                has_results = true;
                let app_launch = app.clone();
                list = list.child(
                    div()
                        .id(("palette-app", idx)).flex_shrink_0()
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .text_size(px(13.0))
                        .text_color(Theme::text_secondary())
                        .cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.bg(t.bg_nav_hover()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.launch_discovered_app(&app_launch);
                            this.palette_open = false;
                            cx.notify();
                        }))
                        .child(icon("icons/play-solid.svg", 12.0, Theme::status_ok()))
                        .child(label),
                );
            }
        }

        if !has_results {
            list = list.child(div().p(px(12.0)).text_color(Theme::text_muted()).child("No results"));
        }

        div()
            .id("palette-backdrop")
            .absolute()
            .inset_0()
            .bg(t.bg_modal_backdrop())
            .flex()
            .items_start()
            .justify_center()
            .pt(px(84.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.palette_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("palette-card")
                    .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                    .w(px(520.0))
                    .bg(t.bg_modal())
                    .border_1()
                    .border_color(t.border_card_hover())
                    .rounded(px(10.0))
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(6.0))
                            .bg(t.bg_input())
                            .border_1()
                            .border_color(t.accent.color())
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .text_color(Theme::text_muted())
                            .child(icon("icons/search.svg", 14.0, Theme::text_muted()))
                            .overflow_hidden()
                            .child(if self.query.is_empty() {
                                "Search pages and apps…".to_string()
                            } else {
                                self.query.clone()
                            }),
                    )
                    .child(list)
                    .with_animation(
                        "palette-card-in",
                        Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint),
                        |el, delta| el.opacity(delta).mt(px((1.0 - delta) * -14.0)),
                    ),
            )
            .with_animation(
                "palette-bg-in",
                Animation::new(Duration::from_millis(130)).with_easing(ease_out_cubic),
                |el, delta| el.opacity(delta),
            )
    }
}

impl Render for SpigotApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.poll_background(cx);
        let t = self.theme();
        let page_epoch = self.page_epoch;

        let body: gpui::AnyElement = match self.section {
            NavSection::Apps => views::apps::render(self, cx).into_any_element(),
            NavSection::Bottles => views::bottles::render(self, cx).into_any_element(),
            NavSection::Runtimes => views::runtimes::render(self, cx).into_any_element(),
            NavSection::Diagnostics => views::diagnostics::render(self, cx).into_any_element(),
            NavSection::Settings => views::settings::render(self, cx).into_any_element(),
        };

        let animated_body = div()
            .w_full()
            .child(body)
            .with_animation(
                SharedString::from(format!("page-enter-{page_epoch}")),
                Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint),
                |el, delta| el.opacity(delta).mt(px((1.0 - delta) * 14.0)),
            );

        let mut shell = div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if matches!(this.modal, ModalState::Form(_)) {
                    this.form_key(event,cx);
                    return;
                }
                if !this.palette_open {
                    return;
                }
                let key = &event.keystroke;
                if key.modifiers.platform || key.modifiers.control || key.modifiers.alt {
                    return;
                }
                match key.key.as_str() {
                    "backspace" => { this.query.pop(); }
                    "enter" => {
                        let query = this.query.trim().to_lowercase();
                        if let Some((_, _, target)) = Self::palette_pages().into_iter()
                            .find(|(_, label, _)| label.to_lowercase().contains(&query))
                        {
                            this.navigate(target);
                        } else if let Some(app) = this.apps.iter()
                            .find(|a| format!("Launch {}", a.name).to_lowercase().contains(&query)).cloned()
                        {
                            this.launch_discovered_app(&app);
                        } else {
                            return;
                        }
                        this.palette_open = false;
                    }
                    "space" => this.query.push(' '),
                    _ => {
                        let text = key.key_char.as_deref().unwrap_or(&key.key);
                        if text.chars().count() != 1 || text.chars().any(char::is_control) {
                            return;
                        }
                        this.query.push_str(text);
                    }
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .relative()
            .size_full()
            .bg(transparent_black())
            .text_color(Theme::text_primary())
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, _: &TogglePalette, _, cx| {
                this.query.clear();
                if matches!(this.modal,ModalState::None){ this.palette_open = !this.palette_open; }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleConsole, _, cx| {
                this.toggle_console();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.toggle_sidebar();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &RefreshData, _, cx| {
                this.reload();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NavApps, _, cx| {
                this.navigate(NavSection::Apps);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NavBottles, _, cx| {
                this.navigate(NavSection::Bottles);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NavRuntimes, _, cx| {
                this.navigate(NavSection::Runtimes);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NavDiagnostics, _, cx| {
                this.navigate(NavSection::Diagnostics);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NavSettings, _, cx| {
                this.navigate(NavSection::Settings);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CloseOverlay, _, cx| {
                this.palette_open = false;
                this.modal = ModalState::None;
                this.active_crash_toast = None;
                cx.notify();
            }))
            .child(self.render_titlebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .w(px(10.0))
                                    .h(px(10.0))
                                    .child(icon("icons/corner-tl.svg", 10.0, t.bg_chrome())),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .bg(t.bg_canvas())
                                    .rounded_tl(px(10.0))
                                    .border_t_1()
                                    .border_l_1()
                                    .border_color(t.border_subtle())
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id(("main-scroll", page_epoch))
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .px(px(34.0))
                                            .py(px(26.0))
                                            .child(animated_body),
                                    )
                                    .when(self.console_open, |el| {
                                        el.child(self.render_console_drawer(cx))
                                    }),
                            ),
                    ),
            )
            .child(self.render_statusbar(cx));

        if let Some(toast) = self.render_crash_toast(cx) {
            shell = shell.child(toast);
        }
        if self.palette_open {
            shell = shell.child(self.render_palette(cx));
        }
        if let Some(modal) = views::modals::render(self, cx) {
            shell = shell.child(modal);
        }

        shell
    }
}

fn main() {
    Application::new().with_assets(SpigotAssets).run(|cx: &mut App| {
        cx.bind_keys([
            gpui::KeyBinding::new("cmd-k", TogglePalette, None),
            gpui::KeyBinding::new("ctrl-k", TogglePalette, None),
            gpui::KeyBinding::new("cmd-j", ToggleConsole, None),
            gpui::KeyBinding::new("ctrl-j", ToggleConsole, None),
            gpui::KeyBinding::new("cmd-b", ToggleSidebar, None),
            gpui::KeyBinding::new("ctrl-b", ToggleSidebar, None),
            gpui::KeyBinding::new("cmd-r", RefreshData, None),
            gpui::KeyBinding::new("ctrl-r", RefreshData, None),
            gpui::KeyBinding::new("cmd-1", NavApps, None),
            gpui::KeyBinding::new("ctrl-1", NavApps, None),
            gpui::KeyBinding::new("cmd-2", NavBottles, None),
            gpui::KeyBinding::new("ctrl-2", NavBottles, None),
            gpui::KeyBinding::new("cmd-3", NavRuntimes, None),
            gpui::KeyBinding::new("ctrl-3", NavRuntimes, None),
            gpui::KeyBinding::new("cmd-4", NavDiagnostics, None),
            gpui::KeyBinding::new("ctrl-4", NavDiagnostics, None),
            gpui::KeyBinding::new("cmd-5", NavSettings, None),
            gpui::KeyBinding::new("ctrl-5", NavSettings, None),
            gpui::KeyBinding::new("cmd-,", NavSettings, None),
            gpui::KeyBinding::new("escape", CloseOverlay, None),
        ]);

        let margin = px(108.0);
        let bounds = if let Some(display) = cx.primary_display() {
            let db = display.bounds();
            let w = (db.size.width - margin * 2.0).max(px(960.0));
            let h = (db.size.height - margin * 2.0).max(px(640.0));
            Bounds::centered(Some(display.id()), size(w, h), cx)
        } else {
            Bounds::centered(None, size(px(1200.0), px(780.0)), cx)
        };

        let titlebar = if cfg!(target_os = "macos") {
            Some(TitlebarOptions {
                title: Some("Spigot".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(14.0), px(13.0))),
            })
        } else {
            None
        };

        let window_bg = if cfg!(target_os = "macos") {
            WindowBackgroundAppearance::Transparent
        } else {
            WindowBackgroundAppearance::Blurred
        };

        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar,
                    window_background: window_bg,
                    ..Default::default()
                },
                |window, cx| {
                    cx.new(|cx| {
                        let focus = cx.focus_handle();
                        window.focus(&focus);
                        let app = SpigotApp::new(focus);
                        platform_blur::apply_window_blur(app.theme().transparency.blur_radius());
                        cx.spawn(async move |weak, cx| loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(400))
                                .await;
                            let ok = weak
                                .update(cx, |this: &mut SpigotApp, cx| {
                                    this.poll_background(cx);
                                    if this.runner.take_dirty() {
                                        cx.notify();
                                    }
                                })
                                .is_ok();
                            if !ok {
                                break;
                            }
                        })
                        .detach();
                        app
                    })
                },
            )
            .expect("Failed to open Spigot window");

        let _ = window;
        let initial_blur = spigot_core::config::SpigotConfig::load()
            .ok()
            .map(|c| theme::TransparencyLevel::from_str(&c.ui.transparency).blur_radius())
            .unwrap_or(40);
        platform_blur::apply_window_blur(initial_blur);
        cx.activate(true);
    });
}
