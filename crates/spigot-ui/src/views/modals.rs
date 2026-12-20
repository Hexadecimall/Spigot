use crate::components::{
    badge, choice_chip, danger_button, ease_out_cubic, ease_out_quint, icon, primary_button,
    secondary_button,
};
use crate::theme::Theme;
use crate::views::{AddRuntimeTab, ModalState, SpigotApp};
use gpui::{
    Animation, AnimationExt as _, Context, CursorStyle, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px,
};
use spigot_core::bottle::{apply_bottle_settings, create_bottle, delete_bottle, toggle_dxvk};
use spigot_core::runtime::{
    RuntimeKind, find_wine_binary, register_runtime, runtime_catalog, uninstall_runtime,
};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

pub fn render(app: &SpigotApp, cx: &mut Context<SpigotApp>) -> Option<gpui::AnyElement> {
    let t = app.theme();

    let content: gpui::AnyElement = match &app.modal {
        ModalState::Form(f)=>super::forms::render(f,t,cx),
        ModalState::None => return None,

        ModalState::ConfirmDeleteBottle { name } => {
            let name_c = name.clone();
            div()
                .w(px(440.0))
                .bg(t.bg_modal())
                .border_1()
                .border_color(t.border_card_hover())
                .rounded(px(12.0))
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Theme::text_primary())
                        .child(format!("Delete bottle '{name}'?")),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(Theme::text_secondary())
                        .child("This permanently removes the bottle directory and all Windows apps installed inside it."),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(
                            secondary_button("modal-cancel", None, "Cancel", t).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.modal = ModalState::None;
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            danger_button("modal-confirm-del", Some("icons/trash.svg"), "Delete")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(b) = this
                                        .bottles
                                        .iter()
                                        .find(|x| x.name == name_c)
                                        .cloned()
                                    {
                                        if let Err(err) = delete_bottle(&mut this.cfg, &b) { this.report_error(err); }
                                        this.reload();
                                    }
                                    this.modal = ModalState::None;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        }

        ModalState::ConfirmRemoveRuntime { id, managed } => {
            let id_c = id.clone();
            let is_managed = *managed;
            let verb = if is_managed { "Uninstall" } else { "Remove" };
            let desc = if is_managed {
                "This permanently deletes this Spigot-managed runtime from ~/.spigot/runtimes/."
            } else {
                "Unregisters this runtime from ~/.spigot/config.toml (files on disk are kept)."
            };
            div()
                .w(px(440.0))
                .bg(t.bg_modal())
                .border_1()
                .border_color(t.border_card_hover())
                .rounded(px(12.0))
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Theme::text_primary())
                        .child(format!("{verb} runtime '{id}'?")),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(Theme::text_secondary())
                        .child(desc),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(
                            secondary_button("modal-cancel-rt", None, "Cancel", t).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.modal = ModalState::None;
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            danger_button("modal-confirm-rt", Some("icons/trash.svg"), verb)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(rt) = this
                                        .runtimes
                                        .iter()
                                        .find(|r| r.id == id_c)
                                        .cloned()
                                    {
                                        if let Err(err) = uninstall_runtime(&mut this.cfg, &rt) { this.report_error(err); }
                                    }
                                    this.reload();
                                    this.modal = ModalState::None;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        }

        ModalState::NewBottle { template, counter } => {
            let tpl = template.clone();
            let num = *counter;
            let proposed = app.next_bottle_name(&tpl, num);

            div()
                .w(px(480.0))
                .bg(t.bg_modal())
                .border_1()
                .border_color(t.border_card_hover())
                .rounded(px(12.0))
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Theme::text_primary())
                        .child("Create New Bottle"),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(Theme::text_secondary())
                        .child(format!("New prefix will be created at ~/.spigot/bottles/{proposed}")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            choice_chip("tpl-gaming", "Gaming (DXVK + Dark + 216 DPI)", tpl == "gaming", t)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.modal = ModalState::NewBottle {
                                        template: "gaming".into(),
                                        counter: num,
                                    };
                                    cx.notify();
                                })),
                        )
                        .child(
                            choice_chip("tpl-app", "Application", tpl == "apps", t).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.modal = ModalState::NewBottle {
                                        template: "apps".into(),
                                        counter: num,
                                    };
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            choice_chip("tpl-clean", "Minimal", tpl == "clean", t).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.modal = ModalState::NewBottle {
                                        template: "clean".into(),
                                        counter: num,
                                    };
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(8.0))
                        .child(
                            secondary_button("nb-cancel", None, "Cancel", t).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.modal = ModalState::None;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            primary_button("nb-create", Some("icons/plus.svg"), "Create Bottle", t)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(rt) = this.runtimes.iter().find(|r| r.is_default).cloned() {
                                        match create_bottle(&mut this.cfg, &proposed, &rt) {
                                            Ok(b) => {
                                                if tpl == "gaming" || tpl == "apps" {
                                                    let dpi = if tpl == "gaming" { 216 } else { 192 };
                                                    if let Err(err) = apply_bottle_settings(
                                                        &rt, &b, Some(cfg!(target_os = "macos")),
                                                        Some(dpi), Some(true),
                                                    ) {
                                                        this.report_error(err);
                                                    }
                                                    if tpl == "gaming" {
                                                        if let Err(err) = toggle_dxvk(&rt, &b, true) {
                                                            this.report_error(err);
                                                        }
                                                    }
                                                }
                                                this.runner.push_line(format!(
                                                    "[spigot] Created bottle '{proposed}'"
                                                ));
                                                this.reload();
                                            }
                                            Err(e) => {
                                                this.runner.push_line(format!(
                                                    "[spigot] Create bottle error: {e}"
                                                ));
                                                this.console_open = true;
                                            }
                                        }
                                    } else {
                                        this.report_error("Add a runtime before creating a bottle.");
                                    }
                                    this.modal = ModalState::None;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        }

        ModalState::Winetricks { bottle_name } => {
            let b_name = bottle_name.clone();
            let verbs = [
                ("vcrun2022", "Visual C++ 2015–2022 Redistributable"),
                ("corefonts", "Standard MS Core Fonts (Arial, Times, Courier)"),
                ("d3dcompiler_47", "Direct3D HLSL Shader Compiler 47"),
                ("dotnet48", ".NET Framework 4.8 Runtime"),
                ("dxvk", "DXVK Vulkan Direct3D Translation"),
                ("list-installed", "List currently installed Winetricks components"),
            ];

            let mut list = div().flex().flex_col().gap(px(6.0));
            for (idx, (verb, desc)) in verbs.into_iter().enumerate() {
                let bn = b_name.clone();
                list = list.child(
                    div()
                        .id(("wt-verb", idx))
                        .px(px(14.0))
                        .py(px(10.0))
                        .rounded(px(8.0))
                        .bg(t.bg_card())
                        .border_1()
                        .border_color(t.border_card())
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.bg(t.bg_card_hover()).border_color(t.border_card_hover()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(b) = this
                                .bottles
                                .iter()
                                .find(|x| x.name == bn)
                                .cloned()
                            {
                                this.launch_winetricks_verb(&b, verb);
                            }
                            this.modal = ModalState::None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .font_family(Theme::MONO_FONT)
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.accent.color())
                                        .child(verb),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(Theme::text_muted())
                                        .child(desc),
                                ),
                        )
                        .child(badge("Run", Theme::text_primary(), t.bg_control())),
                );
            }

            div()
                .w(px(540.0))
                .bg(t.bg_modal())
                .border_1()
                .border_color(t.border_card_hover())
                .rounded(px(12.0))
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(17.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Theme::text_primary())
                                .child(format!("Winetricks · {bottle_name}")),
                        )
                        .child(
                            secondary_button("wt-close", Some("icons/close.svg"), "Close", t)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = ModalState::None;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(Theme::text_muted())
                        .child("Runs upstream Winetricks on demand with live output in the console drawer."),
                )
                .child(list)
                .into_any_element()
        }

        // Two-tab Add Runtime modal: Install from real GitHub catalog OR Register Local Folder (Zed-style picker)
        ModalState::AddRuntime { tab, dir, kind } => {
            let current_tab = *tab;
            let current = dir.clone();
            let current_kind = *kind;

            let dir_tab1 = current.clone();
            let dir_tab2 = current.clone();
            let tab_bar = div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            choice_chip(
                                "add-rt-tab-install",
                                "Install Runtime",
                                current_tab == AddRuntimeTab::Install,
                                t,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.modal = ModalState::AddRuntime {
                                    tab: AddRuntimeTab::Install,
                                    dir: dir_tab1.clone(),
                                    kind: current_kind,
                                };
                                cx.notify();
                            })),
                        )
                        .child(
                            choice_chip(
                                "add-rt-tab-local",
                                "Local Folder",
                                current_tab == AddRuntimeTab::Local,
                                t,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.modal = ModalState::AddRuntime {
                                    tab: AddRuntimeTab::Local,
                                    dir: dir_tab2.clone(),
                                    kind: current_kind,
                                };
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    secondary_button("add-rt-close", Some("icons/close.svg"), "Close", t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.modal = ModalState::None;
                            cx.notify();
                        })),
                );

            if current_tab == AddRuntimeTab::Install {
                let host_os = if cfg!(target_os = "macos") { "macos" } else { "linux" };

                let catalog = runtime_catalog();

                let mut list = div().flex().flex_col().gap(px(8.0));
                for (idx, item) in catalog
                    .into_iter()
                    .filter(|e| e.platform == host_os)
                    .enumerate()
                {
                    let ch = item.channel.clone();
                    list = list.child(
                        div()
                            .px(px(16.0))
                            .py(px(14.0))
                            .rounded(px(8.0))
                            .bg(t.bg_card())
                            .border_1()
                            .border_color(t.border_card())
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(14.0))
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
                                                    .text_size(px(14.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(Theme::text_primary())
                                                    .child(item.name),
                                            )
                                            .child(badge(
                                                item.kind.as_str(),
                                                t.accent.color(),
                                                t.accent.soft(),
                                            ))
                                            .child(badge(
                                                item.platform,
                                                Theme::text_muted(),
                                                t.bg_input(),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(Theme::text_secondary())
                                            .child(item.description),
                                    )
                                    .child(
                                        div()
                                            .font_family(Theme::MONO_FONT)
                                            .text_size(px(11.0))
                                            .text_color(Theme::text_muted())
                                            .child(format!("github.com/{}", item.repo)),
                                    ),
                            )
                            .child(
                                if app.runner.installing() {
                                    badge("Install in progress", Theme::text_muted(), t.bg_input()).into_any_element()
                                } else {
                                primary_button(
                                    ("install-cat-rt", idx),
                                    Some("icons/download.svg"),
                                    "Install",
                                    t,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.install_runtime_async(ch.clone());
                                    this.modal = ModalState::None;
                                    cx.notify();
                                })).into_any_element()
                                },
                            ),
                    );
                }

                div()
                    .w(px(620.0))
                    .bg(t.bg_modal())
                    .border_1()
                    .border_color(t.border_card_hover())
                    .rounded(px(12.0))
                    .p(px(22.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child("Add Runtime"),
                    )
                    .child(tab_bar)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(Theme::text_muted())
                            .child("Downloads, verifies, and installs directly into ~/.spigot/runtimes/."),
                    )
                    .child(list)
                    .into_any_element()
            } else {
                let detected_bin = find_wine_binary(&current);
                let parent = current.parent().map(|p| p.to_path_buf());

                let mut entries: Vec<PathBuf> = fs::read_dir(&current)
                    .ok()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect();
                entries.sort();

                let mut dir_list = div()
                    .id("zed-picker-scroll")
                    .h(px(220.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(3.0));

                if let Some(up) = parent {
                    dir_list = dir_list.child(
                        div()
                            .id("picker-up")
                            .flex_shrink_0()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(12.5))
                            .font_family(Theme::MONO_FONT)
                            .text_color(Theme::text_secondary())
                            .cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(t.bg_nav_hover()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.modal = ModalState::AddRuntime {
                                    tab: AddRuntimeTab::Local,
                                    dir: up.clone(),
                                    kind: current_kind,
                                };
                                cx.notify();
                            }))
                            .child(icon("icons/arrow-left.svg", 13.0, Theme::text_muted()))
                            .child(".."),
                    );
                }

                for (idx, child_dir) in entries.into_iter().enumerate() {
                    let fname = child_dir
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                    let has_wine = find_wine_binary(&child_dir).is_some();
                    dir_list = dir_list.child(
                        div()
                            .id(("picker-dir", idx))
                            .flex_shrink_0()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(t.bg_nav_hover()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.modal = ModalState::AddRuntime {
                                    tab: AddRuntimeTab::Local,
                                    dir: child_dir.clone(),
                                    kind: current_kind,
                                };
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icon(
                                        "icons/folder.svg",
                                        14.0,
                                        if has_wine { t.accent.color() } else { Theme::text_muted() },
                                    ))
                                    .child(
                                        div()
                                            .font_family(Theme::MONO_FONT)
                                            .text_size(px(12.5))
                                            .text_color(if has_wine {
                                                Theme::text_primary()
                                            } else {
                                                Theme::text_secondary()
                                            })
                                            .child(fname),
                                    ),
                            )
                            .children(has_wine.then(|| {
                                badge("Wine detected", Theme::status_ok(), Theme::status_ok_bg())
                            })),
                    );
                }

                let kinds = [
                    RuntimeKind::WineCx,
                    RuntimeKind::Wine,
                    RuntimeKind::Proton,
                    RuntimeKind::WineGptk,
                    RuntimeKind::Barrel,
                    RuntimeKind::CrossOver,
                    RuntimeKind::Custom,
                ];
                let mut kind_row = div().flex().flex_wrap().gap(px(6.0));
                for k in kinds {
                    let d_keep = current.clone();
                    kind_row = kind_row.child(
                        choice_chip(
                            SharedString::from(format!("rt-k-{}", k.as_str())),
                            k.as_str(),
                            k == current_kind,
                            t,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.modal = ModalState::AddRuntime {
                                tab: AddRuntimeTab::Local,
                                dir: d_keep.clone(),
                                kind: k,
                            };
                            cx.notify();
                        })),
                    );
                }

                let reg_path = current.clone();
                let reg_id = current
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("custom-wine")
                    .to_string();

                div()
                    .w(px(620.0))
                    .bg(t.bg_modal())
                    .border_1()
                    .border_color(t.border_card_hover())
                    .rounded(px(12.0))
                    .p(px(22.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child("Add Runtime"),
                    )
                    .child(tab_bar)
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(6.0))
                            .bg(t.bg_input())
                            .border_1()
                            .border_color(if detected_bin.is_some() {
                                Theme::status_ok()
                            } else {
                                t.border_control()
                            })
                            .font_family(Theme::MONO_FONT)
                            .text_size(px(12.0))
                            .text_color(Theme::text_primary())
                            .child(current.display().to_string()),
                    )
                    .child(dir_list)
                    .child(kind_row)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(if detected_bin.is_some() {
                                        Theme::status_ok()
                                    } else {
                                        Theme::text_muted()
                                    })
                                    .child(if detected_bin.is_some() {
                                        format!("Ready to register '{reg_id}'")
                                    } else {
                                        "Navigate to a directory containing bin/wine or bin/wine64"
                                            .into()
                                    }),
                            )
                            .child(
                                div().flex().gap(px(8.0)).children(detected_bin.is_some().then(
                                    || {
                                        primary_button(
                                            "add-rt-confirm",
                                            Some("icons/plus.svg"),
                                            "Register Runtime",
                                            t,
                                        )
                                        .on_click(cx.listener(
                                            move |this, _, _, cx| {
                                                if let Err(err) = register_runtime(
                                                    &mut this.cfg,
                                                    reg_id.clone(),
                                                    current_kind,
                                                    reg_path.clone(),
                                                ) { this.report_error(err); }
                                                this.reload();
                                                this.modal = ModalState::None;
                                                cx.notify();
                                            },
                                        ))
                                    },
                                )),
                            ),
                    )
                    .into_any_element()
            }
        }
    };

    let modal_key: &'static str = match &app.modal {
        ModalState::None => return None,
        ModalState::Form(_)=>"action-form",
        ModalState::ConfirmDeleteBottle { .. } => "confirm-del-bottle",
        ModalState::ConfirmRemoveRuntime { .. } => "confirm-rem-runtime",
        ModalState::NewBottle { .. } => "new-bottle",
        ModalState::Winetricks { .. } => "winetricks",
        ModalState::AddRuntime { .. } => "add-runtime",
    };

    Some(
        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .bg(t.bg_modal_backdrop())
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.modal = ModalState::None;
                cx.notify();
            }))
            .child(
                div()
                    .id("modal-card-stop")
                    .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                    .child(content)
                    .with_animation(
                        SharedString::from(format!("modal-enter-{modal_key}")),
                        Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint),
                        |el, delta| el.opacity(delta).mt(px((1.0 - delta) * 20.0)),
                    ),
            )
            .with_animation(
                SharedString::from(format!("modal-bg-{modal_key}")),
                Animation::new(Duration::from_millis(140)).with_easing(ease_out_cubic),
                |el, delta| el.opacity(delta),
            )
            .into_any_element(),
    )
}
