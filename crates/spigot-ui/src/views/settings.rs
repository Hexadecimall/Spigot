use super::forms::{button as action_button, Action};
use crate::components::{
    choice_chip, danger_button, fluent_toggle, page_title, secondary_button, section_title,
    settings_card, settings_row,
};
use crate::theme::{AccentPreset, Theme, TransparencyLevel};
use crate::views::{SettingsTab, SpigotApp};
use gpui::{
    Context, CursorStyle, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use spigot_core::bottle::{
    apply_bottle_settings, remove_dll_override, reveal_in_file_manager, set_dll_override,
    toggle_dxvk,
};
use spigot_core::config::spigot_dir;

pub fn render(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app.theme();

    let tab_btn = |id: &'static str, label: &'static str, target: SettingsTab, cx: &mut Context<SpigotApp>| {
        let active = app.settings_tab == target;
        div()
            .id(id)
            .px(px(14.0))
            .py(px(7.0))
            .rounded(px(6.0))
            .bg(if active { t.accent.color() } else { t.bg_card() })
            .border_1()
            .border_color(if active { t.accent.color() } else { t.border_card() })
            .text_size(px(12.5))
            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
            .text_color(if active {
                t.accent.on_accent()
            } else {
                Theme::text_secondary()
            })
            .cursor(CursorStyle::PointingHand)
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.settings_tab != target {
                    this.settings_tab = target;
                    this.page_epoch = this.page_epoch.wrapping_add(1);
                }
                cx.notify();
            }))
            .child(label)
    };

    let tabs = div()
        .flex()
        .flex_wrap()
        .gap(px(8.0))
        .mt(px(14.0))
        .mb(px(8.0))
        .child(tab_btn("stab-general", "General", SettingsTab::General, cx))
        .child(tab_btn("stab-bottle", "Bottle Settings", SettingsTab::Bottle, cx))
        .child(tab_btn(
            "stab-overrides",
            "Overrides & Presets",
            SettingsTab::Overrides,
            cx,
        ))
        .child(tab_btn("stab-about", "About & Storage", SettingsTab::About, cx));

    let body: gpui::AnyElement = match app.settings_tab {
        SettingsTab::General => render_general(app, cx).into_any_element(),
        SettingsTab::Bottle => render_bottle_settings(app, cx).into_any_element(),
        SettingsTab::Overrides => render_overrides(app, cx).into_any_element(),
        SettingsTab::About => render_about(app, cx).into_any_element(),
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(page_title("Settings"))
        .child(tabs)
        .child(body)
}

fn render_general(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app.theme();

    let mut swatches = div().flex().gap(px(8.0));
    for preset in AccentPreset::ALL {
        let selected = preset == t.accent;
        swatches = swatches.child(
            div()
                .id(SharedString::from(format!("accent-{}", preset.name())))
                .w(px(24.0))
                .h(px(24.0))
                .rounded(px(999.0))
                .bg(preset.color())
                .border_2()
                .border_color(if selected {
                    Theme::text_primary()
                } else {
                    t.border_subtle()
                })
                .cursor(CursorStyle::PointingHand)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.cfg.ui.accent = preset.name().to_string();
                    this.save_config();
                    cx.notify();
                })),
        );
    }

    let transp_chips = div()
        .flex()
        .gap(px(6.0))
        .child(
            choice_chip(
                "tr-subtle",
                "Subtle",
                t.transparency == TransparencyLevel::Subtle,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.cfg.ui.transparency = TransparencyLevel::Subtle.as_str().into();
                this.save_config();
                crate::platform_blur::apply_window_blur(TransparencyLevel::Subtle.blur_radius());
                cx.notify();
            })),
        )
        .child(
            choice_chip(
                "tr-balanced",
                "Balanced",
                t.transparency == TransparencyLevel::Balanced,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.cfg.ui.transparency = TransparencyLevel::Balanced.as_str().into();
                this.save_config();
                crate::platform_blur::apply_window_blur(TransparencyLevel::Balanced.blur_radius());
                cx.notify();
            })),
        )
        .child(
            choice_chip(
                "tr-frosted",
                "Frosted",
                t.transparency == TransparencyLevel::Frosted,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.cfg.ui.transparency = TransparencyLevel::Frosted.as_str().into();
                this.save_config();
                crate::platform_blur::apply_window_blur(TransparencyLevel::Frosted.blur_radius());
                cx.notify();
            })),
        );

    let is_list = app.cfg.ui.apps_layout.eq_ignore_ascii_case("list");
    let layout_chips = div()
        .flex()
        .gap(px(6.0))
        .child(choice_chip("ly-grid", "Grid", !is_list, t).on_click(cx.listener(
            |this, _, _, cx| {
                this.cfg.ui.apps_layout = "grid".into();
                this.save_config();
                cx.notify();
            },
        )))
        .child(choice_chip("ly-list", "List", is_list, t).on_click(cx.listener(
            |this, _, _, cx| {
                this.cfg.ui.apps_layout = "list".into();
                this.save_config();
                cx.notify();
            },
        )));

    let dbg = app.cfg.ui.winedebug.as_str();
    let winedebug_chips = div()
        .flex()
        .gap(px(6.0))
        .child(choice_chip("dbg-quiet", "Quiet", dbg == "quiet", t).on_click(cx.listener(
            |this, _, _, cx| {
                this.cfg.ui.winedebug = "quiet".into();
                this.save_config();
                cx.notify();
            },
        )))
        .child(choice_chip("dbg-normal", "Normal", dbg == "normal", t).on_click(cx.listener(
            |this, _, _, cx| {
                this.cfg.ui.winedebug = "normal".into();
                this.save_config();
                cx.notify();
            },
        )))
        .child(choice_chip("dbg-verbose", "Verbose", dbg == "verbose", t).on_click(cx.listener(
            |this, _, _, cx| {
                this.cfg.ui.winedebug = "verbose".into();
                this.save_config();
                cx.notify();
            },
        )));

    let appearance = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(settings_row(
            t,
            "icons/palette.svg",
            "Accent & Mica tint",
            format!("Current: {} (tints controls and glass backdrop)", t.accent.name()),
            swatches,
        ))
        .child(settings_row(
            t,
            "icons/sparkles.svg",
            "Window translucency",
            format!("Current: {} frosted glass over desktop blur", t.transparency.label()),
            transp_chips,
        ))
        .child(settings_row(
            t,
            "icons/grid.svg",
            "Apps & Games library layout",
            "Choose between cover-art Grid cards or compact List rows.",
            layout_chips,
        ))
        .child(settings_row(
            t,
            "icons/monitor.svg",
            "Remember window size & position",
            "Restore your last window geometry on next launch.",
            fluent_toggle("set-remember", app.cfg.ui.remember_window, t).on_click(cx.listener(
                |this, _, _, cx| {
                    this.cfg.ui.remember_window = !this.cfg.ui.remember_window;
                    this.save_config();
                    cx.notify();
                },
            )),
        ));

    let mut launcher_group = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(settings_row(
            t,
            "icons/power.svg",
            "Background while apps are running",
            "Keep Spigot alive in the background when closed until launched apps exit.",
            fluent_toggle("set-bg-run", app.cfg.ui.background_while_running, t).on_click(
                cx.listener(|this, _, _, cx| {
                    this.cfg.ui.background_while_running = !this.cfg.ui.background_while_running;
                    this.save_config();
                    cx.notify();
                }),
            ),
        ))
        .child(settings_row(
            t,
            "icons/steam.svg",
            "Launch Steam games via steam:// URI",
            "Off launches the executable directly; On routes launches through Steam.",
            fluent_toggle("set-steam-uri", app.cfg.ui.steam_use_uri, t).on_click(cx.listener(
                |this, _, _, cx| {
                    this.cfg.ui.steam_use_uri = !this.cfg.ui.steam_use_uri;
                    this.save_config();
                    cx.notify();
                },
            )),
        ))
        .child(settings_row(
            t,
            "icons/terminal.svg",
            "WINEDEBUG verbosity",
            "Controls Wine logging detail in the Live Console and crash logs.",
            winedebug_chips,
        ))
        .child(settings_row(
            t,
            "icons/gpu.svg",
            "DXVK Performance HUD",
            "Display FPS and GPU overlay (DXVK_HUD=fps) for launched DXVK apps.",
            fluent_toggle("set-dxvk-hud", app.cfg.ui.dxvk_hud, t).on_click(cx.listener(
                |this, _, _, cx| {
                    this.cfg.ui.dxvk_hud = !this.cfg.ui.dxvk_hud;
                    this.save_config();
                    cx.notify();
                },
            )),
        ));

    if cfg!(target_os = "macos") || app.cfg.ui.show_other_os_settings {
        launcher_group = launcher_group.child(settings_row(
            t,
            "icons/diagnostics.svg",
            "Metal Performance HUD (macOS)",
            "Enable Apple's native Metal FPS/frame-time HUD (MTL_HUD_ENABLED=1).",
            fluent_toggle("set-mtl-hud", app.cfg.ui.metal_hud, t).on_click(cx.listener(
                |this, _, _, cx| {
                    this.cfg.ui.metal_hud = !this.cfg.ui.metal_hud;
                    this.save_config();
                    cx.notify();
                },
            )),
        ));
    }

    let platform = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(settings_row(
            t,
            "icons/layers.svg",
            "Group runtimes by kind",
            "Group installed layers into sections (WineCX, Wine, Proton, GPTK, Barrel).",
            fluent_toggle("set-group-rt", app.cfg.ui.group_runtimes, t).on_click(cx.listener(
                |this, _, _, cx| {
                    this.cfg.ui.group_runtimes = !this.cfg.ui.group_runtimes;
                    this.save_config();
                    cx.notify();
                },
            )),
        ))
        .child(settings_row(
            t,
            "icons/sliders.svg",
            "Show other-OS settings",
            "Show macOS-only options on Linux and Linux-only options on macOS.",
            fluent_toggle("set-other-os", app.cfg.ui.show_other_os_settings, t).on_click(
                cx.listener(|this, _, _, cx| {
                    this.cfg.ui.show_other_os_settings = !this.cfg.ui.show_other_os_settings;
                    this.save_config();
                    cx.notify();
                }),
            ),
        ));

    div()
        .flex()
        .flex_col()
        .child(section_title("Appearance & Window"))
        .child(appearance)
        .child(section_title("Launcher & Performance"))
        .child(launcher_group)
        .child(section_title("Platform & Organization"))
        .child(platform)
}

fn render_bottle_settings(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app.theme();

    let Some(bottle) = app.active_bottle().cloned() else {
        return div().child(
            settings_card(t)
                .p(px(20.0))
                .text_color(Theme::text_muted())
                .child("No bottles available to configure."),
        );
    };

    let mut selector = div().flex().flex_wrap().gap(px(6.0)).mt(px(12.0));
    for (idx, b) in app.bottles.iter().enumerate() {
        selector = selector.child(
            choice_chip(("set-b-sel", idx), b.name.clone(), idx == app.selected_bottle, t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_bottle = idx;
                    this.refresh_overrides();
                    cx.notify();
                })),
        );
    }

    let b_dxvk = bottle.clone();
    let b_ret = bottle.clone();
    let b_dpi_down = bottle.clone();
    let b_dpi_up = bottle.clone();
    let b_dark = bottle.clone();
    let dpi_now = bottle.dpi;

    let mut gfx = div().flex().flex_col().gap(px(4.0)).child(settings_row(
        t,
        "icons/gpu.svg",
        "DXVK (Direct3D 11 → Vulkan/Metal)",
        bottle
            .dxvk_version
            .clone()
            .unwrap_or_else(|| "Translate D3D11 globally across this bottle.".into()),
        fluent_toggle("set-b-dxvk", bottle.dxvk_enabled, t).on_click(cx.listener(
            move |this, _, _, cx| {
                this.update_bottle(&b_dxvk, |rt| toggle_dxvk(rt, &b_dxvk, !b_dxvk.dxvk_enabled));
                cx.notify();
            },
        )),
    ));

    if cfg!(target_os = "macos") || app.cfg.ui.show_other_os_settings {
        gfx = gfx.child(settings_row(
            t,
            "icons/monitor.svg",
            "Retina Mode (macOS)",
            "Render Windows apps at native HiDPI pixel density for crisp text.",
            fluent_toggle("set-b-retina", bottle.retina, t).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.update_bottle(&b_ret, |rt| apply_bottle_settings(rt, &b_ret, Some(!b_ret.retina), None, None));
                    cx.notify();
                },
            )),
        ));
    }

    let display = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(settings_row(
            t,
            "icons/sliders.svg",
            "Display Scaling (DPI)",
            "Adjust Windows UI scale in steps of 24 DPI (recommended: 216 with Retina on).",
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    secondary_button("set-dpi-minus", None, "−", t).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.update_bottle(&b_dpi_down, |rt| apply_bottle_settings(rt, &b_dpi_down, None, Some(dpi_now.saturating_sub(24).max(96)), None));
                            cx.notify();
                        },
                    )),
                )
                .child(
                    div()
                        .w(px(68.0))
                        .font_family(Theme::MONO_FONT)
                        .flex()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(Theme::text_primary())
                        .child(format!("{dpi_now} DPI")),
                )
                .child(
                    secondary_button("set-dpi-plus", None, "+", t).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.update_bottle(&b_dpi_up, |rt| apply_bottle_settings(rt, &b_dpi_up, None, Some(dpi_now.saturating_add(24).min(384)), None));
                            cx.notify();
                        },
                    )),
                ),
        ))
        .child(settings_row(
            t,
            "icons/moon.svg",
            "Dark Mode Default",
            "Request Windows dark theme for apps and system dialogs in this bottle.",
            fluent_toggle("set-b-dark", bottle.dark_mode, t).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.update_bottle(&b_dark, |rt| apply_bottle_settings(rt, &b_dark, None, None, Some(!b_dark.dark_mode)));
                    cx.notify();
                },
            )),
        ));

    div()
        .flex()
        .flex_col()
        .child(selector)
        .child(div().mt(px(10.)).child(action_button("custom-binding","Runtime and DPI…",Action::Bind,t,cx)))
        .child(section_title(format!("Graphics & Translation ({})", bottle.name)))
        .child(gfx)
        .child(section_title(format!("Display & Appearance ({})", bottle.name)))
        .child(display)
}

fn render_overrides(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app.theme();
    let bottle = app.active_bottle().cloned();

    let mut ov_list = div().flex().flex_col().gap(px(4.0));
    if app.bottle_overrides.is_empty() {
        ov_list = ov_list.child(
            settings_card(t)
                .p(px(16.0))
                .text_size(px(12.5))
                .text_color(Theme::text_muted())
                .child("No DLL overrides configured in this bottle."),
        );
    } else {
        for (idx, ov) in app.bottle_overrides.iter().enumerate() {
            let scope = ov.app.clone().unwrap_or_else(|| "Global".into());
            let dll = ov.dll.clone();
            let app_opt = ov.app.clone();
            let b_del = bottle.clone();
            ov_list = ov_list.child(settings_row(
                t,
                "icons/wrench.svg",
                format!("{}  =  {}", ov.dll, ov.mode),
                format!("Scope: {scope}"),
                danger_button(("del-ov", idx), Some("icons/trash.svg"), "Remove").on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(b) = &b_del {
                            this.update_bottle(b, |rt| remove_dll_override(rt, b, &dll, app_opt.as_deref()));
                            cx.notify();
                        }
                    }),
                ),
            ));
        }
    }

    // Quick add common overrides
    let quick_ov = |id: &'static str, dll: &'static str, mode: &'static str, cx: &mut Context<SpigotApp>| {
        let b_add = bottle.clone();
        secondary_button(id, Some("icons/plus.svg"), format!("{dll}={mode}"), t).on_click(
            cx.listener(move |this, _, _, cx| {
                if let Some(b) = &b_add {
                    this.update_bottle(b, |rt| set_dll_override(rt, b, dll, mode, None));
                    cx.notify();
                }
            }),
        )
    };

    let quick_row = div()
        .flex()
        .flex_wrap()
        .gap(px(8.0))
        .mt(px(8.0))
        .child(quick_ov("add-ov-d3d11", "d3d11", "native,builtin", cx))
        .child(quick_ov("add-ov-dxgi", "dxgi", "native,builtin", cx))
        .child(quick_ov("add-ov-vcrun", "vcruntime140", "native,builtin", cx));

    let mut presets_list = div().flex().flex_col().gap(px(4.0));
    for (idx,(app_name, flags)) in app.cfg.presets.iter().enumerate() {
        let edit=app_name.clone();
        let args=flags.clone();
        let remove=edit.clone();
        presets_list = presets_list.child(settings_row(
            t,
            "icons/terminal.svg",
            app_name.clone(),
            flags.join(" "),
            div().flex().gap(px(8.))
                .child(secondary_button(("edit-preset",idx),None,"Edit",t).on_click(cx.listener(move|this,_,_,cx|{
                    this.edit_preset(&edit,&args);cx.notify();
                })))
                .child(danger_button(("remove-preset",idx),None,"Remove").on_click(cx.listener(move|this,_,_,cx|{
                    this.run_action("Remove preset",&["preset","remove",&remove]);cx.notify();
                }))),
        ));
    }

    div()
        .flex()
        .flex_col()
        .child(section_title("DLL Overrides"))
        .child(ov_list)
        .child(quick_row.child(action_button("custom-override","Custom…",Action::Override,t,cx)))
        .child(section_title("App Launch Flag Presets"))
        .child(presets_list)
        .child(div().mt(px(8.)).child(action_button("custom-preset","Add preset…",Action::Preset,t,cx)))
}

fn render_about(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> impl IntoElement {
    let t = app.theme();
    let home_str = spigot_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "~/.spigot".into());

    div()
        .flex()
        .flex_col()
        .child(section_title("Spigot"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(settings_row(
                    t,
                    "icons/sparkles.svg",
                    "Spigot v0.1.0",
                    "Compatibility-layer manager and launcher for Linux and macOS (synced with `spigot` CLI).",
                    secondary_button("about-check-upd", Some("icons/download.svg"), "Check Updates", t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.check_updates_async();
                            cx.notify();
                        })),
                ))
                .child(settings_row(
                    t,
                    "icons/folder.svg",
                    "Spigot Data Directory",
                    home_str,
                    secondary_button("about-open-home", Some("icons/folder.svg"), "Open ~/.spigot", t)
                        .on_click(cx.listener(|_, _, _, _| {
                            if let Ok(p) = spigot_dir() {
                                let _ = reveal_in_file_manager(&p);
                            }
                        })),
                )),
        )
        .child(
            div().mt(px(10.0)).children(app.runner.update_status().map(|s| {
                settings_card(t)
                    .p(px(14.0))
                    .text_size(px(12.5))
                    .text_color(t.accent.color())
                    .child(s)
            })),
        )
}
