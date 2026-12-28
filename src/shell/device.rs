//! Reactive `DeviceForm` shell dispatcher mounting:
//! - Global desktop/tablet/mobile keyboard shortcuts (`mod+k`, `mod+n`, `mod+1..4`,
//!   `mod+enter`, `mod+s`, `mod+,`, `escape`)
//!   - On Desktop, `mod+,` and `mod+4` open the dedicated `760×560pt` macOS Preferences window
//!     (`store.open_desktop_settings()`), and `Escape` closes it cleanly!
//! - Reactive accent preset switching (`Grass` default vs optional `Neutral`) via `nsh_core::set_tokens`
//! - Mobile/HarmonyOS immersive status-bar contrast tracking (`dark()`)
//! - Adaptive `Desktop`, `Pad` (Landscape/Portrait/Foldable), or `Phone` shell
//! - Global adaptive modal host (`pages::modals::active_modal_overlay`)
//! - Global `Cmd/Ctrl+K` Command Palette (`command_palette_dialog`)
//! - Global compact `ToastStack` overlay bound directly to `store.toasts`

use easytier_gui_core::{Language, ThemeMode};
use nsh_base::{
    Anchor, CommandItem, ToastStackState, ToastTransitionStatus, toast, toast_stack,
};
use nsh_core::{element::desktop::title_bar as title_bar_insets, keymap::When, prelude::*};

use crate::{
    pages,
    shell::{desktop, pad, phone},
    state::{AppStore, ModalKind, NavTab, PeersSubTab, ToastKind as StoreToastKind},
    ui::{
        icons::{Icon, icon_reactive},
        motion,
        overlays::command_palette_dialog,
        theme::{self, DeviceForm, Elevated, Elevation, Tone},
    },
};

/// Root reactive shell adapting seamlessly across Desktop, Pad/Foldable, and Phone viewports.
pub fn device_shell(store: AppStore) -> View {
    let form = computed(theme::detect_device_form);

    register_global_shortcuts(store, form);
    sync_accent_tokens(store);

    view()
        .test_id("easytier-root")
        .flex_1()
        .w_full()
        .h_full()
        .bg(move || {
            if form.get().is_phone() {
                theme::mobile_background()
            } else {
                theme::bg()
            }
        })
        .text_color(theme::fg)
        // Mobile / HarmonyOS status bar foreground contrast tracking.
        .child(when(
            move || !os().is_desktop(),
            move || {
                nsh_core::element::screen()
                    .header_visible(false)
                    .status_bar(move || {
                        let style = if dark() {
                            StatusBarStyle::Light
                        } else {
                            StatusBarStyle::Dark
                        };
                        StatusBarSetting::default()
                            .foreground(style)
                            .animated(!reduce_motion())
                    })
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(0.0))
                    .h(px(0.0))
                    .opacity(0.0)
                    .pointer_events(PointerEvents::None)
            },
        ))
        // Primary adaptive device shell (`Desktop` / `Pad` / `Phone`).
        .child(
            view()
                .flex_1()
                .w_full()
                .min_h(px(0.0))
                .child(dynamic(move || {
                    let current = form.get();
                    untracked(move || match current {
                        DeviceForm::Desktop => {
                            desktop::desktop_shell(store).key("device-shell-desktop")
                        }
                        DeviceForm::Pad { landscape } => {
                            pad::pad_shell(store, landscape).key(if landscape {
                                "device-shell-pad-landscape"
                            } else {
                                "device-shell-pad-portrait"
                            })
                        }
                        DeviceForm::Phone => phone::phone_shell(store).key("device-shell-phone"),
                    })
                })),
        )
        // Global adaptive modal / sheet / confirmation overlay host.
        .child(dynamic(move || {
            let current = form.get();
            untracked(move || pages::modals::active_modal_overlay(store, current))
        }))
        // Global Cmd/Ctrl+K Command Palette (`520pt` top-third).
        .child(global_command_palette(store, form))
        // Global adaptive Tips overlay (Top-Center on Phone; Top-Right on Desktop/Pad).
        // Whenever any `dialog()` or `sheet()` (`Kind::Modal`) or Preferences window is open,
        // that modal/window hosts `store_toast_overlay` directly inside its `Kind::Modal` root
        // so tips always render crisply ABOVE the dark scrim and modal surface.
        .child(when(
            move || {
                store.active_modal.get() == ModalKind::None
                    && !store.command_open.get()
                    && !store.desktop_settings_open.get()
            },
            move || store_toast_overlay(store),
        ))
}

fn sync_accent_tokens(store: AppStore) {
    let initialized = stored(false);
    effect(move || {
        // v3 default: `accent_citrus == true` means NSH Grass-Green (`design/theme.json`).
        let grass = store.accent_citrus.get();
        let first = initialized.with(|flag| {
            let was = *flag;
            *flag = true;
            !was
        });
        if first && grass {
            return;
        }
        let tokens = if grass {
            theme::grass_tokens()
        } else {
            theme::neutral_tokens()
        };
        set_tokens(tokens);
    });
}

fn open_settings_for_form(store: AppStore, form: Memo<DeviceForm>) {
    if form.get_untracked().is_desktop() {
        store.open_desktop_settings();
    } else {
        store.navigate_tab(NavTab::Settings);
    }
}

fn register_global_shortcuts(store: AppStore, form: Memo<DeviceForm>) {
    let always = KeyOptions {
        when: When::Always,
        ..KeyOptions::default()
    };
    let not_editing = KeyOptions {
        when: When::NotEditing,
        ..KeyOptions::default()
    };

    on_key_with("mod+k", always, move |_| {
        store.toggle_command_palette();
    });
    on_key_with("mod+n", always, move |_| {
        store.open_new_import_modal();
    });
    on_key_with("mod+1", always, move |_| {
        store.navigate_tab(NavTab::Networks);
    });
    on_key_with("mod+2", always, move |_| {
        store.navigate_tab(NavTab::Peers);
    });
    on_key_with("mod+3", always, move |_| {
        store.navigate_tab(NavTab::Diagnostics);
    });
    on_key_with("mod+4", always, move |_| {
        open_settings_for_form(store, form);
    });
    on_key_with("mod+,", always, move |_| {
        open_settings_for_form(store, form);
    });
    on_key_with("mod+enter", always, move |_| {
        if let Some(id) = store.selected_id.get_untracked() {
            store.toggle_network(id);
        }
    });
    on_key_with("mod+s", always, move |_| {
        if store.editor_open.get_untracked() {
            store.request_save_editor();
        }
    });
    on_key_with("escape", not_editing, move |_| {
        if store.desktop_settings_open.get_untracked()
            && store.active_modal.get_untracked() == ModalKind::None
            && !store.command_open.get_untracked()
        {
            store.close_desktop_settings();
        } else if store.inspector_peer_id.get_untracked().is_some()
            && store.active_modal.get_untracked() == ModalKind::None
            && !store.command_open.get_untracked()
        {
            store.inspector_peer_id.set(None);
        } else {
            let _ = store.handle_back_press();
        }
    });
}

fn global_command_palette(store: AppStore, form: Memo<DeviceForm>) -> impl IntoElement {
    let items = computed(move || {
        let lang = store.language();
        let is_zh = lang == Language::ZhCn;
        let profiles = store.profiles.get();
        let states = store.runtime_states.get();
        let selected_id = store.selected_id.get();

        let grp_networks = if is_zh { "网络配置" } else { "Networks" };
        let grp_actions = if is_zh { "快捷操作" } else { "Quick Actions" };
        let grp_nav = if is_zh { "页面导航" } else { "Navigation" };
        let grp_prefs = if is_zh { "偏好设置" } else { "Preferences" };

        let mut list = Vec::with_capacity(profiles.len() + 14);

        for p in &profiles {
            let st = states.get(&p.instance_id);
            let running = st.is_some_and(|s| s.is_connected());
            let status_tag = if running {
                if is_zh { "已连接" } else { "Connected" }
            } else if is_zh {
                "已断开"
            } else {
                "Disconnected"
            };
            list.push(
                CommandItem::new(
                    format!("profile:{}", p.instance_id),
                    format!("{} · {}", p.label(), status_tag),
                )
                .group(grp_networks)
                .keywords([p.network_name.clone(), p.instance_name.clone()])
                .checked(selected_id == Some(p.instance_id)),
            );
        }

        if let Some(sel) = selected_id {
            let running = states.get(&sel).is_some_and(|s| s.is_connected());
            list.push(
                CommandItem::new(
                    "action:toggle",
                    if running {
                        if is_zh {
                            "断开当前网络"
                        } else {
                            "Disconnect Selected Network"
                        }
                    } else if is_zh {
                        "连接当前网络"
                    } else {
                        "Connect Selected Network"
                    },
                )
                .group(grp_actions)
                .shortcut("mod+enter")
                .keywords(["connect", "disconnect", "toggle", "启停"]),
            );
            list.push(
                CommandItem::new("action:edit", store.t("action.edit_config"))
                    .group(grp_actions)
                    .keywords(["edit", "toml", "config", "配置"]),
            );
            list.push(
                CommandItem::new("action:share", store.t("action.share_qr"))
                    .group(grp_actions)
                    .keywords(["share", "qr", "uri", "分享", "二维码"]),
            );
        }

        list.push(
            CommandItem::new("action:new", store.t("action.new_import"))
                .group(grp_actions)
                .shortcut("mod+n")
                .keywords(["new", "import", "create", "新建", "导入"]),
        );

        list.push(
            CommandItem::new("nav:networks", store.t("nav.networks"))
                .group(grp_nav)
                .shortcut("mod+1")
                .keywords(["home", "overview", "网络"]),
        );
        list.push(
            CommandItem::new("nav:peers", store.t("nav.peers"))
                .group(grp_nav)
                .shortcut("mod+2")
                .keywords(["peers", "routes", "wireguard", "节点", "路由"]),
        );
        list.push(
            CommandItem::new("nav:portal", store.t("peers.tab.portal"))
                .group(grp_nav)
                .keywords(["wireguard", "vpn", "portal", "入口"]),
        );
        list.push(
            CommandItem::new("nav:diagnostics", store.t("nav.diagnostics"))
                .group(grp_nav)
                .shortcut("mod+3")
                .keywords(["logs", "events", "stun", "probe", "诊断", "日志"]),
        );
        list.push(
            CommandItem::new("nav:logs", store.t("diag.tab.logs"))
                .group(grp_nav)
                .keywords(["logs", "export", "日志"]),
        );
        list.push(
            CommandItem::new("nav:settings", store.t("nav.settings"))
                .group(grp_nav)
                .shortcut("mod+,")
                .keywords(["settings", "theme", "language", "设置"]),
        );

        let privacy_on = store.settings.get().privacy_vault;
        list.push(
            CommandItem::new(
                "pref:privacy",
                if is_zh {
                    if privacy_on {
                        "关闭隐私隐藏模式"
                    } else {
                        "开启隐私隐藏模式"
                    }
                } else if privacy_on {
                    "Disable Privacy Vault"
                } else {
                    "Enable Privacy Vault"
                },
            )
            .group(grp_prefs)
            .checked(privacy_on)
            .keywords(["privacy", "mask", "vault", "隐私"]),
        );

        list.push(
            CommandItem::new(
                "pref:theme",
                if is_zh {
                    "切换外观主题（浅色 / 深色 / 跟随系统）"
                } else {
                    "Cycle Appearance Theme (System / Light / Dark)"
                },
            )
            .group(grp_prefs)
            .keywords(["theme", "dark", "light", "外观", "深色", "浅色"]),
        );

        if store.supports_app_updates() {
            list.push(
                CommandItem::new("action:check_updates", store.t("update.check"))
                    .group(grp_prefs)
                    .keywords(["update", "upgrade", "version", "检查更新", "更新", "版本"]),
            );
        }

        if store.driver_kind.get().is_simulated() {
            list.push(
                CommandItem::new(
                    "action:diag_export",
                    store.t("action.export_diag"),
                )
                .group(grp_actions)
                .keywords(["bundle", "export", "诊断包"]),
            );
        }

        list
    });

    command_palette_dialog(
        move || store.command_open.get(),
        move || items.get(),
        move || SharedString::from(store.t("titlebar.search_placeholder")),
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "没有匹配的命令或网络"
            } else {
                "No matching commands or networks"
            })
        },
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "↑↓ 导航 · Enter 执行 · Esc 关闭"
            } else {
                "↑↓ Navigate · Enter Run · Esc Close"
            })
        },
        move |cmd_id: SharedString| {
            store.command_open.set(false);
            let id_str = cmd_id.as_str();
            if let Some(raw_uuid) = id_str.strip_prefix("profile:") {
                if let Ok(uuid) = uuid::Uuid::parse_str(raw_uuid) {
                    store.select_profile(uuid);
                    store.navigate_tab(NavTab::Networks);
                }
                return;
            }
            match id_str {
                "action:toggle" => {
                    if let Some(sel) = store.selected_id.get_untracked() {
                        store.toggle_network(sel);
                    }
                }
                "action:edit" => {
                    if let Some(sel) = store.selected_id.get_untracked() {
                        store.open_editor(sel, form.get_untracked().is_phone());
                    }
                }
                "action:share" => {
                    if let Some(sel) = store.selected_id.get_untracked() {
                        store.open_share_modal(sel);
                    }
                }
                "action:new" => store.open_new_import_modal(),
                "action:diag_export" => {
                    let bundle = store.build_sanitized_diagnostic_bundle();
                    store.copy_text(
                        bundle,
                        "diag-export",
                        store.t_untracked("toast.diag_exported"),
                    );
                }
                "nav:networks" => store.navigate_tab(NavTab::Networks),
                "nav:peers" => {
                    store.peers_sub_tab.set(PeersSubTab::Peers);
                    store.navigate_tab(NavTab::Peers);
                }
                "nav:portal" => {
                    store.peers_sub_tab.set(PeersSubTab::VpnPortal);
                    store.navigate_tab(NavTab::Peers);
                }
                "nav:diagnostics" => store.navigate_tab(NavTab::Diagnostics),
                "nav:logs" => {
                    let f = form.get_untracked();
                    store.open_logs_settings(f.is_desktop(), f.is_phone());
                }
                "nav:settings" => open_settings_for_form(store, form),
                "pref:privacy" => {
                    store.update_settings(|s| s.privacy_vault = !s.privacy_vault);
                }
                "pref:theme" => {
                    store.update_settings(|s| {
                        s.theme = match s.theme {
                            ThemeMode::System => ThemeMode::Light,
                            ThemeMode::Light => ThemeMode::Dark,
                            ThemeMode::Dark => ThemeMode::System,
                        };
                    });
                }
                "action:check_updates" => {
                    store.check_app_update(true);
                }
                _ => {}
            }
        },
        move || store.command_open.set(false),
    )
}

/// Adaptive non-blocking Tips overlay (`z_index(10_000)`):
/// Computes the top inset (`pt`) for the floating Tips/Toast overlay across all form factors.
///
/// - **Phone (`DeviceForm::Phone`)**: Anchors snugly right below the status-bar safe area
///   (`safe_top + 8pt`) across root tabs, pushed sub-pages, and open Bottom Sheets so tips never
///   drift halfway down the screen on phones with tall status bars / notches / punch-holes. Only
///   the Phone Config Editor root header (which has both left `取消` and right `保存` buttons)
///   clears below its compact header (`safe_top + 46pt`).
/// - **Pad (`DeviceForm::Pad`)**: Anchors cleanly in the Top-Right safe zone (`top_inset + 12pt`)
///   instead of floating 108pt+ down into tablet content.
/// - **Desktop (`DeviceForm::Desktop`)**: Clears the 44pt window header / caption controls
///   (`>= 52pt` inside modals/Preferences, `>= 108pt` on the main workspace to clear the Hero
///   top-right MasterSwitch).
pub(crate) fn toast_top_clearance(
    form: DeviceForm,
    safe_top: f32,
    titlebar_top: f32,
    in_modal_or_prefs: bool,
    on_phone_editor_root: bool,
) -> f32 {
    if form.is_phone() {
        if !in_modal_or_prefs && on_phone_editor_root {
            safe_top + 46.0
        } else {
            safe_top + 8.0
        }
    } else if form.is_desktop() {
        if in_modal_or_prefs {
            // Clear both macOS 38pt bar and Windows/Linux/2-in-1 top-right caption controls
            titlebar_top.max(44.0) + 8.0
        } else {
            // Sit cleanly below 44pt header/caption controls & Hero top-right MasterSwitch
            (titlebar_top.max(44.0) + 64.0).max(108.0)
        }
    } else {
        // Pad / Foldable Tablet: sit crisply near the Top-Right safe area
        safe_top.max(titlebar_top) + 12.0
    }
}

/// Computes the Tip card width (`pt`): on pushed Phone sub-pages (where a left `‹` Back button
/// sits at `x: 6..40`), keeps the centered pill narrow enough (`window_w - 104pt`, clamped to
/// `210..280pt`) so Back remains 100% uncovered and tappable even while a tip is displayed.
pub(crate) fn toast_width_pt(
    is_phone: bool,
    window_w: f32,
    in_modal_or_prefs: bool,
    phone_has_back_btn: bool,
) -> f32 {
    if is_phone {
        if !in_modal_or_prefs && phone_has_back_btn {
            (window_w - 104.0).clamp(210.0, 280.0)
        } else {
            (window_w - 32.0).clamp(220.0, 340.0)
        }
    } else {
        (window_w - 32.0).clamp(220.0, 320.0)
    }
}

/// Global adaptive Tips/Toast overlay (`顶部 tips` — Top-Center on Phone; Top-Right on Desktop/Pad):
/// - **Phone (`DeviceForm::Phone`)**: Top-Center (`Anchor::TopCenter`), `safe_area().top + 8pt`,
///   leaving pushed-page `‹` Back uncovered while keeping tips crisp and high near the status bar.
/// - **Pad (`DeviceForm::Pad`)**: Top-Right (`Anchor::TopRight`), `safe_area().top + 12pt`.
/// - **Desktop (`DeviceForm::Desktop`)**: Top-Right (`Anchor::TopRight`), clear of window chrome
///   and centered dialogs/command palette, and also mounted inside open `dialog()` /
///   `settings_window` layers so validation & action tips always appear crisply ABOVE dark scrims.
pub fn store_toast_overlay(store: AppStore) -> impl IntoElement {
    let stack_state = ToastStackState::new();
    let form = computed(theme::detect_device_form);
    let has_toasts = computed(move || !store.toasts.with(|v| v.is_empty()));

    dynamic(move || {
        if !has_toasts.get() {
            return view().into_element();
        }
        let is_phone = form.get().is_phone();
        let placement = if is_phone {
            Anchor::TopCenter
        } else {
            Anchor::TopRight
        };

        let host = overlay()
            .test_id("toast-overlay")
            .z_index(10_000)
            .inset_0()
            .pointer_events(PointerEvents::BoxNone)
            .px_4()
            .pt(move || {
                let f = theme::detect_device_form();
                let in_modal_or_prefs = store.active_modal.get() != ModalKind::None
                    || store.command_open.get()
                    || store.desktop_settings_open.get();
                let on_phone_editor_root = store.phone_stack.with(|s| {
                    matches!(
                        s.last(),
                        Some(crate::state::PhoneRoute::Editor {
                            page: crate::state::PhoneEditorPage::Root,
                            ..
                        })
                    )
                });
                px(toast_top_clearance(
                    f,
                    safe_area().top.0,
                    title_bar_insets().top.0,
                    in_modal_or_prefs,
                    on_phone_editor_root,
                ))
            })
            .justify_start();

        let host = if is_phone {
            host.items_center()
        } else {
            host.items_end()
        };

        let start_cls = if is_phone {
            "opacity-0 -translate-y-2"
        } else {
            "opacity-0 -translate-y-1.5 translate-x-2"
        };

        host.child(
            toast_stack()
                .test_id("top-tip-stack")
                .placement(placement)
                .state(stack_state)
                .on_cancel(move || {
                    if let Some(last) = store.toasts.with_untracked(|v| v.last().map(|t| t.id)) {
                        store.dismiss_toast(last);
                    }
                })
                .w(move || {
                    let in_modal_or_prefs = store.active_modal.get() != ModalKind::None
                        || store.command_open.get()
                        || store.desktop_settings_open.get();
                    let phone_has_back_btn = store.phone_stack.with(|s| {
                        s.len() > 1
                            && !matches!(
                                s.last(),
                                Some(crate::state::PhoneRoute::Editor {
                                    page: crate::state::PhoneEditorPage::Root,
                                    ..
                                })
                            )
                    });
                    px(toast_width_pt(
                        is_phone,
                        window().width.0,
                        in_modal_or_prefs,
                        phone_has_back_btn,
                    ))
                })
                .child(each(
                    store.toasts,
                    |item| item.id,
                    move |item, _| {
                        let glyph = move || match item.with(|t| t.kind) {
                            StoreToastKind::Success => Icon::Check,
                            StoreToastKind::Warn => Icon::AlertTriangle,
                            StoreToastKind::Error => Icon::AlertCircle,
                            StoreToastKind::Info => Icon::Info,
                        };
                        let tone_fg = move || {
                            let tone = match item.with(|t| t.kind) {
                                StoreToastKind::Success => Tone::Connected,
                                StoreToastKind::Warn => Tone::Warn,
                                StoreToastKind::Error => Tone::Error,
                                StoreToastKind::Info => Tone::Info,
                            };
                            theme::tone_colors(tone).0
                        };
                        toast()
                            .transition_status(ToastTransitionStatus::Present)
                            .accessibility_label(move || {
                                Some(SharedString::from(item.with(|t| t.message.clone())))
                            })
                            .on_dismiss_request(move || {
                                let id = item.with_untracked(|t| t.id);
                                store.dismiss_toast(id);
                            })
                            .w_full()
                            .rounded(px(12.0))
                            .border_curve(BorderCurve::Continuous)
                            .bg(theme::popover)
                            .border_1()
                            .border_color(theme::border)
                            .surface_elevation(Elevation::Toast)
                            .transition_all()
                            .duration(move || motion::transition_ms(150.0))
                            .starting_class(start_cls)
                            .ending_class("opacity-0 -translate-y-1 scale-95")
                            .child(
                                view()
                                    .test_id("top-tip-item")
                                    .w_full()
                                    .min_h(px(38.0))
                                    .px_3p5()
                                    .py_2()
                                    .flex_row()
                                    .items_center()
                                    .gap_2p5()
                                    .on_press(move || {
                                        let id = item.with_untracked(|t| t.id);
                                        store.dismiss_toast(id);
                                    })
                                    .child(icon_reactive(glyph, 15.0, tone_fg))
                                    .child(
                                        text(move || item.with(|t| t.message.clone()))
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .number_of_lines(2)
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::popover_fg),
                                    ),
                            )
                    },
                )),
        )
        .into_element()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_top_clearance_keeps_mobile_and_pad_high_while_clearing_desktop_chrome() {
        // Real Mate 60 Pro / iPhone safe area (48pt): Phone stays snugly at safe_top + 8pt (56pt)
        assert_eq!(toast_top_clearance(DeviceForm::Phone, 48.0, 0.0, false, false), 56.0);
        assert_eq!(toast_top_clearance(DeviceForm::Phone, 48.0, 0.0, true, false), 56.0);
        assert_eq!(toast_top_clearance(DeviceForm::Phone, 0.0, 0.0, false, false), 8.0);
        assert_eq!(toast_top_clearance(DeviceForm::Phone, 48.0, 0.0, false, true), 94.0);

        // Centered pill on 360pt/390pt pushed Phone pages keeps left `‹` Back (`x: 6..40`) uncovered
        assert_eq!(toast_width_pt(true, 360.0, false, true), 256.0);
        assert_eq!(toast_width_pt(true, 390.0, false, true), 280.0);
        assert_eq!(toast_width_pt(true, 390.0, true, true), 340.0);

        // Tablet / Foldable Pad: crisp Top-Right safe clearance instead of >=108pt
        assert_eq!(
            toast_top_clearance(DeviceForm::Pad { landscape: false }, 28.0, 0.0, false, false),
            40.0
        );
        assert_eq!(
            toast_top_clearance(DeviceForm::Pad { landscape: true }, 0.0, 0.0, false, false),
            12.0
        );

        // Desktop: clears 44pt header/caption controls & Hero top-right MasterSwitch
        assert_eq!(toast_top_clearance(DeviceForm::Desktop, 0.0, 38.0, true, false), 52.0);
        assert_eq!(toast_top_clearance(DeviceForm::Desktop, 0.0, 38.0, false, false), 108.0);
    }
}
