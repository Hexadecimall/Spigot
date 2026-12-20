use crate::theme::Theme;
use gpui::{
    Animation, AnimationExt as _, AnyElement, CursorStyle, Div, ElementId, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Rgba, SharedString, Stateful, Styled, Svg,
    div, px, svg,
};
use std::time::Duration;

/// Smooth Windows 11 Fluent ease-out quint curve.
pub fn ease_out_quint(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(5)
}

/// Smooth ease-out cubic curve for snappy micro-interactions.
pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

pub fn icon(path: &'static str, size_px: f32, color: Rgba) -> Svg {
    svg().path(path).size(px(size_px)).text_color(color)
}

/// Translucent dark-cyan WinUI 3 SettingsCard container.
pub fn settings_card(t: Theme) -> Div {
    div()
        .w_full()
        .bg(t.bg_card())
        .border_1()
        .border_color(t.border_card())
        .rounded(px(Theme::RADIUS_CARD))
}

/// Interactive WinUI 3 card with accent-tinted hover border lift.
pub fn interactive_card(id: impl Into<ElementId>, t: Theme) -> Stateful<Div> {
    div()
        .id(id)
        .bg(t.bg_card())
        .border_1()
        .border_color(t.border_card())
        .rounded(px(Theme::RADIUS_CARD))
        .cursor(CursorStyle::PointingHand)
        .hover(move |s| s.bg(t.bg_card_hover()).border_color(t.border_card_hover()))
}

/// WinUI 3 SettingsCard row: SVG icon + title/description left, control right.
pub fn settings_row(
    t: Theme,
    icon_path: &'static str,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    settings_card(t)
        .min_h(px(66.0))
        .px(px(20.0))
        .py(px(14.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.0))
                .child(icon(icon_path, 18.0, t.accent.color()))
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
                                .child(title.into()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(Theme::text_muted())
                                .child(description.into()),
                        ),
                ),
        )
        .child(control)
}

/// Authentic Windows 11 ToggleSwitch with leading "On" / "Off" label and smooth thumb glide.
pub fn fluent_toggle(id: &'static str, on: bool, t: Theme) -> Stateful<Div> {
    let thumb_color = if on { t.accent.on_accent() } else { Theme::text_secondary() };
    let anim_id = SharedString::from(format!("{id}-thumb-{}", if on { "on" } else { "off" }));

    let thumb = div()
        .w(px(12.0))
        .h(px(12.0))
        .rounded(px(6.0))
        .bg(thumb_color)
        .with_animation(
            anim_id,
            Animation::new(Duration::from_millis(150)).with_easing(ease_out_cubic),
            move |el, delta| {
                let offset = if on { delta * 20.0 } else { (1.0 - delta) * 20.0 };
                el.ml(px(offset))
            },
        );

    let pill = div()
        .w(px(40.0))
        .h(px(20.0))
        .rounded(px(10.0))
        .px(px(3.0))
        .flex()
        .items_center();

    let pill = if on {
        pill.bg(t.accent.color()).child(thumb)
    } else {
        pill.bg(t.bg_input())
            .border_1()
            .border_color(Theme::text_muted())
            .child(thumb)
    };

    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.0))
        .cursor(CursorStyle::PointingHand)
        .child(
            div()
                .text_size(px(13.0))
                .text_color(if on { Theme::text_primary() } else { Theme::text_secondary() })
                .child(if on { "On" } else { "Off" }),
        )
        .child(pill)
}

/// WinUI 3 AccentButton.
pub fn primary_button(
    id: impl Into<ElementId>,
    icon_path: Option<&'static str>,
    label: impl Into<SharedString>,
    t: Theme,
) -> Stateful<Div> {
    let mut btn = div()
        .id(id)
        .px(px(14.0))
        .py(px(7.0))
        .rounded(px(Theme::RADIUS_CONTROL))
        .bg(t.accent.color())
        .text_color(t.accent.on_accent())
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .gap(px(7.0))
        .cursor(CursorStyle::PointingHand)
        .hover(move |s| s.bg(t.accent.hover()));

    if let Some(p) = icon_path {
        btn = btn.child(icon(p, 14.0, t.accent.on_accent()));
    }
    btn.child(label.into())
}

/// WinUI 3 standard translucent Button.
pub fn secondary_button(
    id: impl Into<ElementId>,
    icon_path: Option<&'static str>,
    label: impl Into<SharedString>,
    t: Theme,
) -> Stateful<Div> {
    let mut btn = div()
        .id(id)
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(Theme::RADIUS_CONTROL))
        .bg(t.bg_control())
        .border_1()
        .border_color(t.border_control())
        .text_color(Theme::text_primary())
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .gap(px(7.0))
        .cursor(CursorStyle::PointingHand)
        .hover(move |s| s.bg(t.bg_control_hover()));

    if let Some(p) = icon_path {
        btn = btn.child(icon(p, 13.5, Theme::text_secondary()));
    }
    btn.child(label.into())
}

/// Danger Fluent button (for Delete / Stop).
pub fn danger_button(
    id: impl Into<ElementId>,
    icon_path: Option<&'static str>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let mut btn = div()
        .id(id)
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(Theme::RADIUS_CONTROL))
        .bg(Theme::status_err_bg())
        .border_1()
        .border_color(Theme::status_err())
        .text_color(Theme::status_err())
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .gap(px(7.0))
        .cursor(CursorStyle::PointingHand);

    if let Some(p) = icon_path {
        btn = btn.child(icon(p, 13.5, Theme::status_err()));
    }
    btn.child(label.into())
}

/// Compact pill badge.
pub fn badge(label: impl Into<SharedString>, fg: Rgba, bg: Rgba) -> Div {
    div()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(999.0))
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}

/// Segmented option pill (for WinUI 3 choice groups in Settings).
pub fn choice_chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    t: Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(12.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .bg(if active { t.accent.color() } else { t.bg_control() })
        .border_1()
        .border_color(if active { t.accent.color() } else { t.border_control() })
        .text_size(px(12.0))
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(if active { t.accent.on_accent() } else { Theme::text_secondary() })
        .cursor(CursorStyle::PointingHand)
        .child(label.into())
}

/// WinUI 3 NavigationViewItem with real SVG icon & 3px rounded left accent indicator.
pub fn nav_item(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    label: impl Into<SharedString>,
    count: Option<usize>,
    active: bool,
    collapsed: bool,
    t: Theme,
) -> Stateful<Div> {
    let glyph = icon(
        icon_path,
        16.0,
        if active { t.accent.color() } else { Theme::text_secondary() },
    );

    if collapsed {
        let mut tile = div()
            .id(id)
            .relative()
            .w_full()
            .h(px(38.0))
            .rounded(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand);

        tile = if active {
            tile.bg(t.bg_nav_active())
        } else {
            tile.hover(move |s| s.bg(t.bg_nav_hover()))
        };

        if active {
            tile = tile.child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .w(px(3.0))
                    .rounded(px(2.0))
                    .bg(t.accent.color())
                    .with_animation(
                        SharedString::from(format!("pill-col-{icon_path}")),
                        Animation::new(Duration::from_millis(190)).with_easing(ease_out_quint),
                        |el, delta| el.h(px(4.0 + delta * 12.0)),
                    ),
            );
        }

        return tile.child(glyph);
    }

    let mut row = div()
        .id(id)
        .h(px(36.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_between()
        .cursor(CursorStyle::PointingHand);

    row = if active {
        row.bg(t.bg_nav_active())
    } else {
        row.hover(move |s| s.bg(t.bg_nav_hover()))
    };

    let indicator: AnyElement = if active {
        div()
            .w(px(3.0))
            .rounded(px(2.0))
            .bg(t.accent.color())
            .with_animation(
                SharedString::from(format!("pill-exp-{icon_path}")),
                Animation::new(Duration::from_millis(190)).with_easing(ease_out_quint),
                |el, delta| el.h(px(4.0 + delta * 12.0)),
            )
            .into_any_element()
    } else {
        div().w(px(3.0)).h(px(16.0)).into_any_element()
    };

    let left = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(indicator)
        .child(glyph)
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(if active { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(if active { Theme::text_primary() } else { Theme::text_secondary() })
                .child(label.into()),
        );

    row = row.child(left);
    if let Some(n) = count {
        row = row.child(
            div()
                .text_size(px(11.5))
                .text_color(Theme::text_muted())
                .child(n.to_string()),
        );
    }
    row
}

pub fn section_title(title: impl Into<SharedString>) -> Div {
    div()
        .mt(px(18.0))
        .mb(px(8.0))
        .text_size(px(13.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Theme::text_primary())
        .child(title.into())
}

pub fn page_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(28.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Theme::text_primary())
        .child(title.into())
}

/// Sleek flat Omarchy × Windows 11 PowerToys bottom status bar segment (no bulky bordered pill boxes).
pub fn status_segment(
    dot_color: Option<Rgba>,
    icon_path: Option<&'static str>,
    text: impl Into<SharedString>,
    color: Rgba,
) -> Div {
    let mut seg = div()
        .px(px(8.0))
        .h(px(24.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .font_family(Theme::MONO_FONT)
        .text_size(px(11.5));

    if let Some(dc) = dot_color {
        seg = seg.child(div().w(px(6.0)).h(px(6.0)).rounded(px(3.0)).bg(dc));
    }
    if let Some(p) = icon_path {
        seg = seg.child(icon(p, 12.5, color));
    }
    seg.child(div().text_color(color).child(text.into()))
}

pub fn status_divider(t: Theme) -> Div {
    div().w(px(1.0)).h(px(13.0)).bg(t.border_subtle())
}
