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
use nsh_core::{keymap::When, prelude::*};

use crate::{
    pages,
    shell::{desktop, pad, phone},
    state::{
        AppStore, DiagnosticsSubTab, ModalKind, NavTab, PeersSubTab, ToastKind as StoreToastKind,
    },
    ui::{
        icons::{Icon, icon},
        motion,
        overlays::command_palette_dialog,
        theme::{self, DeviceForm, Elevated, Elevation, Tone, radius},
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
        // Global compact non-blocking ToastStack overlay.
        .child(store_toast_overlay(store))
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
                    store.diag_sub_tab.set(DiagnosticsSubTab::Logs);
                    store.navigate_tab(NavTab::Diagnostics);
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
                _ => {}
            }
        },
        move || store.command_open.set(false),
    )
}

fn store_toast_overlay(store: AppStore) -> impl IntoElement {
    let stack_state = ToastStackState::new();
    let placement = move || {
        if theme::detect_device_form().is_phone() {
            Anchor::BottomCenter
        } else {
            Anchor::BottomRight
        }
    };

    overlay()
        .test_id("toast-overlay")
        .inset_0()
        .pointer_events(PointerEvents::BoxNone)
        .p_4()
        .pb(move || {
            let extra = if theme::detect_device_form().is_phone() {
                68.0
            } else {
                16.0
            };
            px(safe_area().bottom.0 + extra)
        })
        .items_end()
        .justify_end()
        .child(
            toast_stack()
                .placement(placement)
                .state(stack_state)
                .on_cancel(move || {
                    if let Some(last) = store.toasts.with_untracked(|v| v.last().map(|t| t.id)) {
                        store.dismiss_toast(last);
                    }
                })
                .w(move || px((window().width.0 - 32.0).clamp(220.0, 320.0)))
                .child(each(
                    store.toasts,
                    |item| item.id,
                    move |item, _| {
                        let kind = item.with_untracked(|t| t.kind);
                        let (glyph, tone) = match kind {
                            StoreToastKind::Success => (Icon::Check, Tone::Connected),
                            StoreToastKind::Warn => (Icon::AlertTriangle, Tone::Warn),
                            StoreToastKind::Error => (Icon::AlertCircle, Tone::Error),
                            StoreToastKind::Info => (Icon::Info, Tone::Info),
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
                            .min_h(px(34.0))
                            .px_3()
                            .py_2()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .rounded(px(radius::INSET))
                            .bg(theme::popover)
                            .border_1()
                            .border_color(theme::border)
                            .surface_elevation(Elevation::Toast)
                            .transition_all()
                            .duration(move || motion::transition_ms(150.0))
                            .starting_class("opacity-0 translate-y-2")
                            .ending_class("opacity-0 scale-95")
                            .child(icon(glyph, 14.0, move || theme::tone_colors(tone).0))
                            .child(
                                text(move || item.with(|t| t.message.clone()))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .number_of_lines(2)
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::popover_fg),
                            )
                    },
                )),
        )
}
