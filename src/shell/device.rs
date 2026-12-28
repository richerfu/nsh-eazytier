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
use nsh_base::{Anchor, CommandItem, ToastStackState, ToastTransitionStatus, toast_stack};
use nsh_core::{element::desktop::title_bar as title_bar_insets, keymap::When, prelude::*};

use crate::{
    pages,
    shell::{desktop, pad, phone},
    state::{AppStore, ModalKind, NavTab, PeersSubTab, ToastKind as StoreToastKind},
    ui::{
        overlays::{command_palette_dialog, render_top_tip_card, top_tip_motion},
        theme::{self, DeviceForm, Tone},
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
        // Global adaptive Tips overlay (Top-Center on Phone & Pad; Top-Right on Desktop).
        // Whenever any `dialog()`, `sheet()` (`Kind::Modal` including Peer Inspector sheets),
        // Command Palette, or Preferences window is open, that topmost layer hosts
        // `store_toast_overlay` directly so tips always render crisply ABOVE dark scrims.
        .child(when(
            move || {
                let current_form = form.get();
                let inspector_sheet_open = match current_form {
                    DeviceForm::Desktop => {
                        store.inspector_peer_id.get().is_some()
                            && !store.editor_open.get()
                            && matches!(store.active_tab.get(), NavTab::Peers | NavTab::Networks)
                    }
                    DeviceForm::Pad { .. } => store.inspector_peer_id.get().is_some(),
                    DeviceForm::Phone => false,
                };
                store.active_modal.get() == ModalKind::None
                    && !store.command_open.get()
                    && !store.desktop_settings_open.get()
                    && !inspector_sheet_open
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

/// Whether Top Tips anchor at Top-Center (`Phone` & `Pad`) vs Top-Right (`Desktop`).
pub(crate) const fn toast_uses_top_center(form: DeviceForm) -> bool {
    !form.is_desktop()
}

/// Computes the top inset (`pt`) for the floating Tips/Toast overlay across all form factors.
///
/// - **Phone (`DeviceForm::Phone`)**: Anchors snugly right below the status-bar safe area
///   (`safe_top + 8pt`) across root tabs, pushed sub-pages, and open Bottom Sheets so tips never
///   drift halfway down the screen on phones with tall status bars / notches / punch-holes. Only
///   the Phone Config Editor root header (which has both left `取消` and right `保存` buttons)
///   clears cleanly below its `50pt` bar (`safe_top + 54pt`).
/// - **Pad (`DeviceForm::Pad`)**: Anchors cleanly at Top-Center in the safe top zone
///   (`top_inset + 10pt`) so it sits high near the top without ever overlapping the left page
///   title or right Search / `+ 新建` actions.
/// - **Desktop (`DeviceForm::Desktop`)**: Anchors at Top-Right right below the `44pt` window
///   header / caption controls (`titlebar_top.max(44) + 10 = 54pt`) across Editor, Peers,
///   Diagnostics, Preferences, Command Palette, and Modals; only clears lower (`108pt`) on the
///   main Networks workspace when a Hero top-right `MasterSwitch` is visible.
pub(crate) fn toast_top_clearance(
    form: DeviceForm,
    safe_top: f32,
    titlebar_top: f32,
    in_modal_or_prefs: bool,
    on_phone_editor_root: bool,
    on_desktop_networks_hero: bool,
) -> f32 {
    if form.is_phone() {
        if !in_modal_or_prefs && on_phone_editor_root {
            safe_top + 54.0
        } else {
            safe_top + 8.0
        }
    } else if form.is_desktop() {
        if !in_modal_or_prefs && on_desktop_networks_hero {
            // Clear the 44pt header + Hero card's top-right MasterSwitch on Networks tab
            (titlebar_top.max(44.0) + 64.0).max(108.0)
        } else {
            // Sit crisply right below 44pt header / caption controls / Editor `保存` bar
            titlebar_top.max(44.0) + 10.0
        }
    } else {
        // Pad / Foldable Tablet: crisp Top-Center clearance near the top safe area
        safe_top.max(titlebar_top) + 10.0
    }
}

/// Computes the maximum capsule width (`pt`) for the floating Tips stack. Individual tip pills
/// hug their text content cleanly up to this cap rather than stretching short messages.
pub(crate) fn toast_max_width_pt(
    form: DeviceForm,
    window_w: f32,
    in_modal_or_prefs: bool,
    phone_has_back_btn: bool,
) -> f32 {
    if form.is_phone() {
        if !in_modal_or_prefs && phone_has_back_btn {
            (window_w - 104.0).clamp(210.0, 288.0)
        } else {
            (window_w - 32.0).clamp(220.0, 348.0)
        }
    } else if form.is_desktop() {
        (window_w - 32.0).clamp(240.0, 368.0)
    } else {
        // Pad / Foldable Top-Center: keep generous margins from left title & right toolbar buttons
        (window_w - 160.0).clamp(240.0, 380.0)
    }
}

/// Global adaptive Tips/Toast overlay (`顶部 tips`):
/// - **Phone & Pad**: Top-Center (`Anchor::TopCenter`) floating frosted capsule with swipe-UP
///   dismissal, adaptive content-hugging width, and pass-through hit testing outside the pill so
///   header controls (`‹` Back, Pad `+ 新建`) remain 100% clickable.
/// - **Desktop**: Top-Right (`Anchor::TopRight`) floating frosted capsule with swipe-RIGHT & `×`
///   dismissal, hover-to-pause countdown, and crisp semantic icon badges.
pub fn store_toast_overlay(store: AppStore) -> impl IntoElement {
    let stack_state = ToastStackState::new();
    effect(move || {
        store.toast_paused.set(stack_state.is_expanded());
    });
    cleanup(move || {
        store.toast_paused.set(false);
    });

    let form = computed(theme::detect_device_form);
    let has_toasts = computed(move || !store.toasts.with(|v| v.is_empty()));

    dynamic(move || {
        if !has_toasts.get() {
            return view().into_element();
        }
        let current_form = form.get();
        let top_center = toast_uses_top_center(current_form);
        let is_desktop = current_form.is_desktop();
        let placement = if top_center {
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
                let on_desktop_networks_hero = f.is_desktop()
                    && !store.editor_open.get()
                    && store.active_tab.get() == NavTab::Networks
                    && store.inspector_peer_id.get().is_none()
                    && !store.profiles.with(|p| p.is_empty());
                px(toast_top_clearance(
                    f,
                    safe_area().top.0,
                    title_bar_insets().top.0,
                    in_modal_or_prefs,
                    on_phone_editor_root,
                    on_desktop_networks_hero,
                ))
            })
            .justify_start();

        let host = if top_center {
            host.items_center()
        } else {
            host.items_end()
        };

        host.child(
            toast_stack()
                .test_id("top-tip-stack")
                .placement(placement)
                .motion(top_tip_motion())
                .state(stack_state)
                .pointer_events(PointerEvents::BoxNone)
                .on_cancel(move || {
                    if let Some(last) = store.toasts.with_untracked(|v| {
                        v.iter()
                            .rev()
                            .find(|t| t.status != ToastTransitionStatus::Ending)
                            .map(|t| t.id)
                    }) {
                        store.dismiss_toast(last);
                    }
                })
                .w(move || {
                    let f = theme::detect_device_form();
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
                    px(toast_max_width_pt(
                        f,
                        window().width.0,
                        in_modal_or_prefs,
                        phone_has_back_btn,
                    ))
                })
                .child(each(
                    store.toasts,
                    |item| item.id,
                    move |item, _| {
                        render_top_tip_card(
                            top_center,
                            is_desktop,
                            move || match item.with(|t| t.kind) {
                                StoreToastKind::Success => Tone::Connected,
                                StoreToastKind::Warn => Tone::Warn,
                                StoreToastKind::Error => Tone::Error,
                                StoreToastKind::Info => Tone::Info,
                            },
                            move || SharedString::from(item.with(|t| t.message.clone())),
                            move || item.with(|t| t.status),
                            move || {
                                let id = item.with_untracked(|t| t.id);
                                store.dismiss_toast(id);
                            },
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
    fn toast_top_clearance_and_max_width_calibrate_all_form_factors() {
        // Phone (`safe_top = 48pt` Mate 60 Pro / iPhone): snug at `safe_top + 8pt`, Editor root clears `50pt` bar
        assert!(toast_uses_top_center(DeviceForm::Phone));
        assert_eq!(
            toast_top_clearance(DeviceForm::Phone, 48.0, 0.0, false, false, false),
            56.0
        );
        assert_eq!(
            toast_top_clearance(DeviceForm::Phone, 48.0, 0.0, true, false, false),
            56.0
        );
        assert_eq!(
            toast_top_clearance(DeviceForm::Phone, 0.0, 0.0, false, false, false),
            8.0
        );
        assert_eq!(
            toast_top_clearance(DeviceForm::Phone, 48.0, 0.0, false, true, false),
            102.0
        );

        // Centered capsule cap on 360pt/390pt pushed Phone pages keeps left `‹` Back (`x: 6..40`) uncovered
        assert_eq!(toast_max_width_pt(DeviceForm::Phone, 360.0, false, true), 256.0);
        assert_eq!(toast_max_width_pt(DeviceForm::Phone, 390.0, false, true), 286.0);
        assert_eq!(toast_max_width_pt(DeviceForm::Phone, 390.0, true, true), 348.0);

        // Tablet / Foldable Pad: Top-Center near safe top, never collides with left title or right `+ 新建`
        assert!(toast_uses_top_center(DeviceForm::Pad { landscape: false }));
        assert_eq!(
            toast_top_clearance(
                DeviceForm::Pad { landscape: false },
                28.0,
                0.0,
                false,
                false,
                false
            ),
            38.0
        );
        assert_eq!(
            toast_top_clearance(
                DeviceForm::Pad { landscape: true },
                0.0,
                0.0,
                false,
                false,
                false
            ),
            10.0
        );
        assert_eq!(
            toast_max_width_pt(DeviceForm::Pad { landscape: false }, 768.0, false, false),
            380.0
        );

        // Desktop: Top-Right at 54pt right below 44pt bar (Editor/Modals/Peers/Diagnostics/Prefs),
        // and 108pt only on main Networks workspace to clear Hero top-right MasterSwitch.
        assert!(!toast_uses_top_center(DeviceForm::Desktop));
        assert_eq!(
            toast_top_clearance(DeviceForm::Desktop, 0.0, 38.0, true, false, false),
            54.0
        );
        assert_eq!(
            toast_top_clearance(DeviceForm::Desktop, 0.0, 38.0, false, false, false),
            54.0
        );
        assert_eq!(
            toast_top_clearance(DeviceForm::Desktop, 0.0, 38.0, false, false, true),
            108.0
        );
        assert_eq!(
            toast_max_width_pt(DeviceForm::Desktop, 1360.0, false, false),
            368.0
        );
    }
}
