//! Screen 1 — Networks & Overview (`networks_page`) + Phone Pushed Connection Details
//! (`connection_detail_page`).
//!
//! v3 C-Side NSH Blueprint (Flicker-Free Fine-Grained Reactive Architecture):
//! - Unified NSH Grass-Green `master_switch` (`44×24` Desktop / `48×28` Pad / `52×30` Phone)
//!   with soft top-right radial `hero_aura` when connected; emerald `status_connected` strictly
//!   for status dots & P2P telemetry.
//! - Persistent Hero Card, `MasterSwitch`, `⋯` `anchored_menu`, `throughput_chart`, and keyed
//!   `each(...)` profile/peer lists across Desktop, Pad, and Phone: 1-second telemetry ticks update
//!   ONLY leaf text & chart series in-place with ZERO card remounts, ZERO scroll resets, and ZERO
//!   popover dismissals.

use easytier_gui_core::{
    ConnectionState, DhcpMode, HealthState, Language, NatType, NetworkConfig, RouteKind,
    RunningInstanceInfo, is_vpn_coexistence_mode, parse_socks5_host_port,
};
use nsh_base::button;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::state::{
    AppStore, EditorTab, ModalKind, NavTab, NewImportTab, PeersSubTab, PhoneEditorPage, PhoneRoute,
};
use crate::ui::{
    ButtonKind, ButtonSize, DeviceForm, Elevation, Icon, MenuAction, Tone, alert_banner,
    anchored_menu, app_button, app_button_icon, app_button_loading, card, circular_aura_emblem,
    empty_state_v3, fold_crease_bounds, font_size, format_bytes, format_rate_bps, format_uptime,
    hairline, hero_card_with_aura, icon, icon_button, icon_reactive, inset_disclosure_row,
    inset_group, kv_row, loading_spinner, mask_ip, master_switch, meta_chip, mobile_card,
    mobile_hero_card_with_aura, mobile_pill_cta, mono_font, radio_profile_row, radius,
    section_head, status_dot, status_pill, theme, throughput_chart,
};
use crate::ui::theme::Elevated;

/// Main Networks & Overview view adapting cleanly across Desktop, Tablet/Foldable, and Phone.
///
/// Tracks ONLY the boolean `is_empty` transition (`0 <-> >=1` profiles) + `untracked(...)` so
/// 1s telemetry ticks, profile selection, pinning, renaming, and editing NEVER remount the page!
pub fn networks_page(store: AppStore, form: DeviceForm) -> View {
    let sniffed_empty = signal(false);
    let is_empty = computed(move || store.profiles.with(|v| v.is_empty()));

    view().flex_1().w_full().min_h(px(0.0)).child(dynamic(move || {
        let empty = is_empty.get();
        untracked(move || {
            if empty {
                if !sniffed_empty.get_untracked() {
                    sniffed_empty.set(true);
                    store.sniff_clipboard_for_empty_state();
                }
                return render_first_launch_empty(store, form).into_element();
            }
            if sniffed_empty.get_untracked() {
                sniffed_empty.set(false);
            }
            match form {
                DeviceForm::Phone => render_phone_home(store).into_element(),
                DeviceForm::Pad { .. } => render_pad_overview(store).into_element(),
                DeviceForm::Desktop => render_desktop_overview(store).into_element(),
            }
        })
    }))
}

/// Phone `NavStack` pushed full-screen Connection Details page (hides bottom `TabBar`).
/// Hosts the live throughput wave chart on Phone with persistent cards and leaf-only 1Hz updates.
pub fn connection_detail_page(store: AppStore) -> View {
    let selected_id = computed(move || store.selected_id.get());

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .bg(theme::mobile_bg)
        .child(
            scroll().flex_1().w_full().child(
                view()
                    .w_full()
                    .p_4()
                    .gap_4()
                    .pb(move || px(safe_area().bottom.0 + 24.0))
                    .child(dynamic(move || {
                        let maybe_id = selected_id.get();
                        untracked(move || match maybe_id {
                            None => {
                                render_first_launch_empty(store, DeviceForm::Phone).into_element()
                            }
                            Some(id) => render_phone_connection_details_body(store, id),
                        })
                    })),
            ),
        )
}

fn render_phone_connection_details_body(store: AppStore, id: Uuid) -> AnyElement {
    let is_connected = computed(move || store.connection_state(id).is_connected());

    let top_section = when(
        move || is_connected.get(),
        move || {
            view()
                .test_id("phone-conn-detail-chart")
                .w_full()
                .gap_1p5()
                .child(section_head(
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "实时吞吐"
                        } else {
                            "Live Throughput"
                        })
                    },
                    None,
                ))
                .child(
                    mobile_card()
                        .p_4()
                        .gap_3()
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    text(move || {
                                        let rx = store
                                            .running_info(id)
                                            .map(|i| i.rx_bps)
                                            .unwrap_or(0);
                                        format!("↓ {}", format_rate_bps(rx))
                                    })
                                    .font_family(mono_font)
                                    .tabular_nums()
                                    .text_size(px(font_size::BODY))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::traffic_rx),
                                )
                                .child(
                                    text(move || {
                                        let tx = store
                                            .running_info(id)
                                            .map(|i| i.tx_bps)
                                            .unwrap_or(0);
                                        format!("↑ {}", format_rate_bps(tx))
                                    })
                                    .font_family(mono_font)
                                    .tabular_nums()
                                    .text_size(px(font_size::BODY))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::traffic_tx),
                                ),
                        )
                        .child(throughput_chart(
                            move || {
                                store
                                    .traffic_history
                                    .with(|m| m.get(&id).map(|b| b.samples()).unwrap_or_default())
                            },
                            116.0,
                            true,
                        )),
                )
        },
    )
    .otherwise(move || render_preflight_readiness_section(store, id, true));

    let identity_rows = vec![
        detail_kv_row_reactive(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "状态"
                } else {
                    "Status"
                })
            },
            move || SharedString::from(store.connection_state(id).label(store.language())),
            false,
        )
        .into_element(),
        detail_kv_row_reactive(
            SharedString::from("Virtual IPv4"),
            move || SharedString::from(resolve_display_ipv4(store, id)),
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            SharedString::from("Virtual IPv6"),
            move || SharedString::from(resolve_display_ipv6(store, id)),
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "主机名"
                } else {
                    "Hostname"
                })
            },
            move || {
                let host = store
                    .running_info(id)
                    .map(|i| i.node_info.hostname)
                    .or_else(|| with_profile(store, id, |p| p.hostname.clone()).flatten())
                    .unwrap_or_else(|| "local-node".to_string());
                SharedString::from(host)
            },
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "核心版本"
                } else {
                    "Core Version"
                })
            },
            move || SharedString::from(resolve_core_version(store, id)),
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            SharedString::from("TUN / MTU"),
            move || {
                let s = store
                    .running_info(id)
                    .map(|i| format!("{} · MTU {}", i.node_info.dev_name, i.node_info.mtu))
                    .unwrap_or_else(|| {
                        with_profile(store, id, |p| {
                            let dev = if p.flags.dev_name.is_empty() {
                                "auto"
                            } else {
                                p.flags.dev_name.as_str()
                            };
                            format!("{dev} · MTU {}", p.flags.mtu)
                        })
                        .unwrap_or_else(|| "auto · MTU 1380".to_string())
                    });
                SharedString::from(s)
            },
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "流量加密"
                } else {
                    "Encryption"
                })
            },
            move || {
                let is_zh = store.language() == Language::ZhCn;
                let s = with_profile(store, id, |p| {
                    let cipher = if p.flags.enable_encryption {
                        p.flags.encryption_algorithm.display_name().to_string()
                    } else if is_zh {
                        "未加密".to_string()
                    } else {
                        "Disabled".to_string()
                    };
                    let compress = p.flags.data_compress_algo.as_toml_str().to_uppercase();
                    format!("{cipher} · {compress}")
                })
                .unwrap_or_else(|| "AES-128-GCM · NONE".to_string());
                SharedString::from(s)
            },
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "安全握手"
                } else {
                    "Secure Mode"
                })
            },
            move || {
                let is_zh = store.language() == Language::ZhCn;
                let enabled = with_profile(store, id, |p| p.secure_mode.enabled).unwrap_or(false);
                SharedString::from(if enabled {
                    if is_zh {
                        "已启用 (Noise)"
                    } else {
                        "Enabled (Noise)"
                    }
                } else if is_zh {
                    "关闭"
                } else {
                    "Off"
                })
            },
            false,
        )
        .into_element(),
    ];

    let nat_rows = vec![
        detail_kv_row_reactive(
            SharedString::from("UDP NAT"),
            move || {
                SharedString::from(
                    store
                        .running_info(id)
                        .map(|i| i.node_info.udp_nat.display_name().to_string())
                        .unwrap_or_else(|| "—".to_string()),
                )
            },
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            SharedString::from("TCP NAT"),
            move || {
                SharedString::from(
                    store
                        .running_info(id)
                        .map(|i| i.node_info.tcp_nat.display_name().to_string())
                        .unwrap_or_else(|| "—".to_string()),
                )
            },
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "STUN 公网地址"
                } else {
                    "STUN Public IP"
                })
            },
            move || {
                let masked = store.is_privacy_masked();
                SharedString::from(
                    store
                        .running_info(id)
                        .and_then(|i| i.node_info.public_ips.first().cloned())
                        .map(|ip| mask_ip(&ip, masked))
                        .unwrap_or_else(|| "—".to_string()),
                )
            },
            true,
        )
        .into_element(),
        detail_kv_row_reactive(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "监听器"
                } else {
                    "Listeners"
                })
            },
            move || {
                let listeners_str = store
                    .running_info(id)
                    .map(|i| i.node_info.listeners)
                    .or_else(|| with_profile(store, id, |p| p.listeners.clone()).flatten())
                    .unwrap_or_default()
                    .join(", ");
                SharedString::from(if listeners_str.is_empty() {
                    "—".to_string()
                } else {
                    listeners_str
                })
            },
            true,
        )
        .into_element(),
    ];

    let jump_rows = vec![
        inset_disclosure_row(
            Some(Icon::Peers),
            move || SharedString::from(store.t("hero.online_peers")),
            move || {
                let count = remote_peer_count(store, id);
                SharedString::from(format!("{count}"))
            },
            move || {
                store.peers_sub_tab.set(PeersSubTab::Peers);
                store.navigate_tab(NavTab::Peers);
            },
        )
        .into_element(),
        inset_disclosure_row(
            Some(Icon::Route),
            move || SharedString::from(store.t("hero.subnet_routes")),
            move || {
                let count = store
                    .running_info(id)
                    .map(|i| i.subnet_routes.len())
                    .unwrap_or(0);
                SharedString::from(format!("{count}"))
            },
            move || {
                store.peers_sub_tab.set(PeersSubTab::Routes);
                store.navigate_tab(NavTab::Peers);
            },
        )
        .into_element(),
        inset_disclosure_row(
            Some(Icon::Key),
            move || SharedString::from(store.t("action.vpn_portal")),
            move || {
                let is_zh = store.language() == Language::ZhCn;
                let s = store
                    .running_info(id)
                    .and_then(|i| i.vpn_portal)
                    .map(|vp| {
                        format!(
                            "{} / {}",
                            vp.clients
                                .iter()
                                .filter(|c| {
                                    c.state == easytier_gui_core::VpnPortalClientState::Online
                                })
                                .count(),
                            vp.clients.len()
                        )
                    })
                    .unwrap_or_else(|| {
                        with_profile(store, id, |p| {
                            if p.vpn_portal.enabled {
                                format!("0 / {}", p.vpn_portal.clients.len())
                            } else if is_zh {
                                "未启用".into()
                            } else {
                                "Off".into()
                            }
                        })
                        .unwrap_or_else(|| "—".into())
                    });
                SharedString::from(s)
            },
            move || {
                store.peers_sub_tab.set(PeersSubTab::VpnPortal);
                store.navigate_tab(NavTab::Peers);
            },
        )
        .into_element(),
    ];

    let is_zh_init = store.language() == Language::ZhCn;

    view()
        .w_full()
        .gap_4()
        .child(top_section)
        .child(when(
            move || is_connected.get(),
            move || render_active_peers_section(store, id, 4, true),
        ))
        .child(inset_group(
            Some(SharedString::from(if is_zh_init {
                "隧道与加密"
            } else {
                "Tunnel & Encryption"
            })),
            None,
            identity_rows,
        ))
        .child(when(
            move || {
                with_profile(store, id, |p| !p.flags.enable_tun || p.socks5_proxy.is_some())
                    .unwrap_or(false)
            },
            move || render_coexistence_details_card(store, id, true),
        ))
        .child(inset_group(
            Some(SharedString::from(if is_zh_init {
                "NAT 穿透与监听"
            } else {
                "NAT & Listeners"
            })),
            None,
            nat_rows,
        ))
        .child(inset_group(
            Some(SharedString::from(if is_zh_init {
                "运行视图"
            } else {
                "Runtime Views"
            })),
            None,
            jump_rows,
        ))
        .into_element()
}

fn detail_kv_row_reactive(
    label: impl IntoReactive<SharedString>,
    value: impl IntoReactive<SharedString>,
    mono: bool,
) -> View {
    view().w_full().px_4().py_1().child(kv_row(label, value, mono))
}

// ============================================================================
// Scenario A — First Launch (`0` Configured Networks) Across All 3 Devices
// ============================================================================

fn render_first_launch_empty(store: AppStore, form: DeviceForm) -> View {
    match form {
        DeviceForm::Desktop => render_desktop_first_launch(store),
        DeviceForm::Pad { .. } => render_pad_first_launch(store),
        DeviceForm::Phone => render_phone_first_launch(store),
    }
}

fn build_quick_start_rows(store: AppStore, is_phone: bool) -> Vec<AnyElement> {
    let row_min_h = if is_phone { 56.0 } else { 52.0 };
    let items: [(
        Icon,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        NewImportTab,
    ); 3] = [
        (
            Icon::Copy,
            "导入已有配置",
            "Import Existing Config",
            "粘贴 easytier:// 分享链接、TOML 文件或启动命令",
            "Paste easytier:// URI, .toml file, or CLI command",
            NewImportTab::ClipboardOrFile,
        ),
        (
            Icon::Key,
            "使用临时凭证接入",
            "Join with Temporary Credential",
            "通过 Noise 安全凭证快速加入受管虚拟网络",
            "Join a managed network via Noise temporary credential",
            NewImportTab::TempCredential,
        ),
        (
            Icon::Server,
            "连接配置服务器 (Web)",
            "Connect Config Server (Web)",
            "接入自建 easytier-web 集中同步与下发网络配置",
            "Sync profiles remotely from a self-hosted easytier-web server",
            NewImportTab::ConfigServer,
        ),
    ];

    items
        .into_iter()
        .map(
            |(glyph, zh_title, en_title, zh_desc, en_desc, target_tab)| {
                button()
                    .on_press(move || store.open_new_import_tab(target_tab))
                    .w_full()
                    .min_h(px(row_min_h))
                    .px_4()
                    .py_2p5()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .hover(|s| s.bg(theme::hover_wash))
                    .active(|s| s.bg(theme::press_wash))
                    .focus_visible(theme::focus_ring)
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(
                                view()
                                    .size(px(if is_phone { 36.0 } else { 32.0 }))
                                    .rounded_full()
                                    .bg(theme::primary_tint)
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .child(icon(
                                        glyph,
                                        if is_phone { 17.0 } else { 16.0 },
                                        theme::accent_ink,
                                    )),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap_0p5()
                                    .child(
                                        text(move || {
                                            if store.language() == Language::ZhCn {
                                                zh_title
                                            } else {
                                                en_title
                                            }
                                        })
                                        .number_of_lines(1)
                                        .text_size(px(font_size::BODY))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::fg),
                                    )
                                    .child(
                                        text(move || {
                                            if store.language() == Language::ZhCn {
                                                zh_desc
                                            } else {
                                                en_desc
                                            }
                                        })
                                        .number_of_lines(1)
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::muted_fg),
                                    ),
                            ),
                    )
                    .child(icon(Icon::ChevronRight, 14.0, theme::text_faint))
                    .into_element()
            },
        )
        .collect()
}

fn render_clipboard_detected_banner_slot(store: AppStore) -> AnyElement {
    let detected_memo = computed(move || (store.clipboard_detected.get(), store.language()));
    dynamic(move || {
        let (maybe_raw, _lang) = detected_memo.get();
        untracked(move || {
            let Some(raw) = maybe_raw else {
                return view().into_element();
            };
            let summary = store
                .parse_import_text(&raw)
                .map(|p| p.summary)
                .unwrap_or_else(|_| store.t("empty.clipboard.detected").to_string());
            let msg = format!("{} · {}", store.t("empty.clipboard.detected"), summary);
            view()
                .test_id("clipboard-detected-banner")
                .w_full()
                .child(alert_banner(
                    Tone::Connected,
                    SharedString::from(msg),
                    Some(
                        app_button(
                            ButtonKind::Primary,
                            ButtonSize::Xs,
                            move || SharedString::from(store.t("action.import_now")),
                            move || store.import_detected_clipboard(),
                        )
                        .into_element(),
                    ),
                ))
                .into_element()
        })
    })
    .into_element()
}

/// Desktop Calm `480pt` Onboarding Canvas: `56pt` circular aura emblem, ONLY 2 buttons
/// (`新建网络` Grass-Green + `导入配置` quiet raised), and 1 clean 3-row `快速开始` group.
fn render_desktop_first_launch(store: AppStore) -> View {
    let quick_rows = build_quick_start_rows(store, false);
    let inner = view()
        .w_full()
        .max_w(px(480.0))
        .items_center()
        .gap_6()
        .child(
            view()
                .w_full()
                .items_center()
                .gap_2p5()
                .child(circular_aura_emblem(Icon::Network, 56.0))
                .child(
                    text(move || store.t("empty.networks.title"))
                        .role(AccessibilityRole::Header)
                        .text_size(px(21.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg),
                )
                .child(
                    text(move || store.t("empty.networks.desc"))
                        .text_size(px(13.5))
                        .text_color(theme::muted_fg),
                )
                .child(
                    view()
                        .mt_2p5()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_2p5()
                        .child(app_button_icon(
                            ButtonKind::Primary,
                            ButtonSize::Lg,
                            Icon::Plus,
                            move || SharedString::from(store.t("empty.networks.cta_desktop")),
                            move || store.open_new_import_tab(NewImportTab::Blank),
                        ))
                        .child(app_button_icon(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            Icon::Upload,
                            move || SharedString::from(store.t("action.import")),
                            move || store.open_new_import_tab(NewImportTab::ClipboardOrFile),
                        )),
                ),
        )
        .child(render_clipboard_detected_banner_slot(store))
        .child(inset_group(
            Some(SharedString::from(store.t_untracked("empty.quickstart.header"))),
            None,
            quick_rows,
        ));

    view()
        .test_id("first-launch-empty")
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .child(
            scroll().flex_1().w_full().child(
                view()
                    .w_full()
                    .min_h(px(520.0))
                    .p_6()
                    .items_center()
                    .justify_center()
                    .child(inner),
            ),
        )
}

/// Pad / Foldable Crease-Safe Balanced 2-Half Onboarding (`fold_crease_bounds()`).
fn render_pad_first_launch(store: AppStore) -> View {
    let crease_gap = move || {
        fold_crease_bounds()
            .map(|b| b.size.width.0.max(24.0))
            .unwrap_or(24.0)
    };
    let quick_rows = build_quick_start_rows(store, false);
    let right_col = view()
        .flex_1()
        .min_w(px(0.0))
        .gap_3()
        .child(render_clipboard_detected_banner_slot(store))
        .child(inset_group(
            Some(SharedString::from(store.t_untracked("empty.quickstart.header"))),
            None,
            quick_rows,
        ));

    view()
        .test_id("first-launch-empty")
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .child(
            scroll().flex_1().w_full().child(
                view()
                    .w_full()
                    .min_h(px(520.0))
                    .p_6()
                    .flex_row()
                    .items_center()
                    .gap(move || px(crease_gap()))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .items_center()
                            .gap_3()
                            .child(circular_aura_emblem(Icon::Network, 56.0))
                            .child(
                                text(move || store.t("empty.networks.title"))
                                    .role(AccessibilityRole::Header)
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::fg),
                            )
                            .child(
                                text(move || store.t("empty.networks.desc"))
                                    .text_size(px(13.5))
                                    .text_color(theme::muted_fg),
                            )
                            .child(
                                view()
                                    .mt_2()
                                    .flex_row()
                                    .items_center()
                                    .justify_center()
                                    .gap_2p5()
                                    .child(app_button_icon(
                                        ButtonKind::Primary,
                                        ButtonSize::Lg,
                                        Icon::Plus,
                                        move || {
                                            SharedString::from(store.t("empty.networks.cta_desktop"))
                                        },
                                        move || store.open_new_import_tab(NewImportTab::Blank),
                                    ))
                                    .child(app_button_icon(
                                        ButtonKind::Default,
                                        ButtonSize::Md,
                                        Icon::Upload,
                                        move || SharedString::from(store.t("action.import")),
                                        move || {
                                            store.open_new_import_tab(
                                                NewImportTab::ClipboardOrFile,
                                            )
                                        },
                                    )),
                            ),
                    )
                    .child(right_col),
            ),
        )
}

/// Phone Native C-Side Onboarding: `mobile_background`, `68pt` circular Grass-Green aura emblem,
/// tactile `48pt` full-pill Grass-Green CTA, and borderless `20pt` `快速开始` 3 rows.
fn render_phone_first_launch(store: AppStore) -> View {
    let quick_rows = build_quick_start_rows(store, true);
    let stack = view()
        .w_full()
        .px_4()
        .pt_5()
        .pb(px(24.0))
        .gap_5()
        .child(
            view()
                .w_full()
                .items_center()
                .gap_2p5()
                .child(circular_aura_emblem(Icon::Network, 68.0))
                .child(
                    text(move || store.t("empty.networks.title"))
                        .role(AccessibilityRole::Header)
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg),
                )
                .child(
                    text(move || store.t("empty.networks.desc"))
                        .number_of_lines(2)
                        .text_size(px(13.5))
                        .text_color(theme::muted_fg),
                )
                .child(
                    view().w_full().mt_2().child(mobile_pill_cta(
                        Some(Icon::Plus),
                        move || SharedString::from(store.t("empty.networks.cta_phone")),
                        move || store.open_new_import_tab(NewImportTab::Blank),
                    )),
                ),
        )
        .child(render_clipboard_detected_banner_slot(store))
        .child(inset_group(
            Some(SharedString::from(store.t_untracked("empty.quickstart.header"))),
            None,
            quick_rows,
        ));

    view()
        .test_id("first-launch-empty")
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .bg(theme::mobile_bg)
        .child(scroll().flex_1().w_full().child(stack))
}

// ============================================================================
// 1. Desktop Overview — Airy C-Side Grass-Green Hero + SectionHead Outside Active Peers
// ============================================================================

fn render_desktop_overview(store: AppStore) -> View {
    let selected_id = computed(move || store.selected_id.get());

    view().flex_1().w_full().min_h(px(0.0)).child(
        scroll().flex_1().w_full().child(
            view()
                .w_full()
                .px_6()
                .py_5()
                .gap_5()
                .child(dynamic(move || {
                    let maybe_id = selected_id.get();
                    untracked(move || {
                        let Some(id) = maybe_id else {
                            return render_desktop_first_launch(store).into_element();
                        };
                        let is_idle = computed(move || {
                            matches!(store.connection_state(id), ConnectionState::Disconnected)
                        });
                        view()
                            .w_full()
                            .gap_5()
                            .child(render_desktop_connection_card(store, id, 104.0, false))
                            .child(
                                when(
                                    move || is_idle.get(),
                                    move || render_preflight_readiness_section(store, id, false),
                                )
                                .otherwise(move || render_active_peers_section(store, id, 5, false)),
                            )
                            .into_element()
                    })
                })),
        ),
    )
}

// ============================================================================
// 2. Tablet / Foldable Overview — Crease-Safe 2-Pane Split (Unified Grass-Green)
// ============================================================================

fn render_pad_overview(store: AppStore) -> View {
    let crease_gap = move || {
        fold_crease_bounds()
            .map(|b| b.size.width.0.max(16.0))
            .unwrap_or(16.0)
    };
    let selected_id = computed(move || store.selected_id.get());

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .p_5()
        .flex_row()
        .gap(move || px(crease_gap()))
        .child(
            // Left Pane: Clean profile list + New button (Zero 4-KPI cards!)
            scroll()
                .w(px(280.0))
                .flex_shrink_0()
                .child(render_pad_profile_pane(store)),
        )
        .child(
            // Right Pane: Persistent C-Side Connection Card + Pre-Flight (Idle) or 3-row Active Peers
            scroll().flex_1().min_w(px(0.0)).child(dynamic(move || {
                let maybe_id = selected_id.get();
                untracked(move || {
                    let Some(id) = maybe_id else {
                        return render_pad_first_launch(store).into_element();
                    };
                    let is_idle = computed(move || {
                        matches!(store.connection_state(id), ConnectionState::Disconnected)
                    });
                    view()
                        .w_full()
                        .gap_4()
                        .child(render_desktop_connection_card(store, id, 92.0, true))
                        .child(
                            when(
                                move || is_idle.get(),
                                move || render_preflight_readiness_section(store, id, false),
                            )
                            .otherwise(move || render_active_peers_section(store, id, 3, false)),
                        )
                        .into_element()
                })
            })),
        )
}

fn render_pad_profile_pane(store: AppStore) -> View {
    let single_tun = store.platform_caps().is_single_tunnel();

    let header = section_head(
        move || {
            let count = store.profiles.with(|v| v.len());
            SharedString::from(format!("{} ({count})", store.t("hero.my_networks")))
        },
        Some(
            app_button_icon(
                ButtonKind::Default,
                ButtonSize::Sm,
                Icon::Plus,
                move || SharedString::from(store.t("action.new")),
                move || store.open_new_import_tab(NewImportTab::Blank),
            )
            .into_element(),
        ),
    );

    let list_card = card().overflow_hidden().child(each(
        move || store.sorted_profiles(),
        |p| p.instance_id,
        move |p_sig, idx_sig| {
            let id = p_sig.with_untracked(|p| p.instance_id);
            let is_sel = computed(move || store.selected_id.get() == Some(id));
            let conn_st = computed(move || store.connection_state(id));

            let row_el: AnyElement = if single_tun {
                let badge = move || {
                    let is_zh = store.language() == Language::ZhCn;
                    p_sig.with(|p| {
                        if p.pinned {
                            Some(SharedString::from(if is_zh { "置顶" } else { "Pinned" }))
                        } else if p.permission.is_read_only() {
                            Some(SharedString::from("RO"))
                        } else {
                            None
                        }
                    })
                };
                radio_profile_row(
                    move || SharedString::from(p_sig.with(|p| p.label().to_string())),
                    move || {
                        let masked = store.is_privacy_masked();
                        let is_zh = store.language() == Language::ZhCn;
                        let info = store.running_info(id);
                        SharedString::from(p_sig.with(|p| {
                            build_profile_subtitle(p, info.as_ref(), masked, is_zh)
                        }))
                    },
                    move || state_tone(&conn_st.get()),
                    move || is_sel.get(),
                    badge,
                    move || store.select_or_switch_single_tunnel(id),
                )
                .into_element()
            } else {
                view()
                    .w_full()
                    .min_h(px(52.0))
                    .px_3()
                    .py_2()
                    .bg(move || {
                        if is_sel.get() {
                            theme::hover_wash()
                        } else {
                            theme::transparent()
                        }
                    })
                    .hover(|s| s.bg(theme::hover_wash))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .on_press(move || store.select_profile(id))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(status_dot(move || state_tone(&conn_st.get()), 8.0))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap_0p5()
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                text(move || {
                                                    p_sig.with(|p| p.label().to_string())
                                                })
                                                .number_of_lines(1)
                                                .text_size(px(font_size::BODY))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::fg),
                                            )
                                            .child(when(
                                                move || p_sig.with(|p| p.pinned),
                                                move || icon(Icon::Pin, 12.0, theme::accent_ink),
                                            )),
                                    )
                                    .child(
                                        text(move || {
                                            let masked = store.is_privacy_masked();
                                            let is_zh = store.language() == Language::ZhCn;
                                            let info = store.running_info(id);
                                            p_sig.with(|p| {
                                                build_profile_subtitle(
                                                    p,
                                                    info.as_ref(),
                                                    masked,
                                                    is_zh,
                                                )
                                            })
                                        })
                                        .number_of_lines(1)
                                        .font_family(mono_font)
                                        .tabular_nums()
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::muted_fg),
                                    ),
                            ),
                    )
                    .child(
                        button()
                            .disabled(move || {
                                matches!(conn_st.get(), ConnectionState::Disconnecting)
                            })
                            .busy(move || conn_st.get().is_busy())
                            .accessibility_label(move || {
                                let st = conn_st.get();
                                Some(SharedString::from(if st.is_connected() {
                                    "Disconnect"
                                } else if matches!(
                                    st,
                                    ConnectionState::Authorizing | ConnectionState::Connecting
                                ) {
                                    "Cancel connecting"
                                } else {
                                    "Connect"
                                }))
                            })
                            .hit_slop(EdgeInsets {
                                top: px(6.0),
                                bottom: px(6.0),
                                left: px(6.0),
                                right: px(6.0),
                            })
                            .on_press(move || store.toggle_network(id))
                            .size(px(32.0))
                            .rounded(px(radius::CONTROL))
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .hover(|s| s.bg(theme::hover_wash))
                            .active(|s| s.bg(theme::press_wash))
                            .focus_visible(theme::focus_ring)
                            .disabled_style(|s| s.opacity(0.45))
                            .child(
                                when(
                                    move || conn_st.get().is_busy(),
                                    move || loading_spinner(14.0, theme::accent_ink),
                                )
                                .otherwise(move || {
                                    icon_reactive(
                                        move || {
                                            if conn_st.get().is_connected() {
                                                Icon::Square
                                            } else {
                                                Icon::Play
                                            }
                                        },
                                        14.0,
                                        move || {
                                            if conn_st.get().is_connected() {
                                                theme::status_connected()
                                            } else {
                                                theme::muted_fg()
                                            }
                                        },
                                    )
                                }),
                            ),
                    )
                    .into_element()
            };

            view()
                .w_full()
                .child(when(
                    move || idx_sig.get() > 0,
                    move || view().w_full().pl_4().child(hairline()),
                ))
                .child(row_el)
        },
    ));

    let mut out = view().w_full().gap_2().child(header).child(list_card);
    if single_tun {
        out = out.child(
            text(move || {
                if platform_name().eq_ignore_ascii_case("harmonyos") {
                    store.t("notice.ohos_single_tun").to_string()
                } else if store.language() == Language::ZhCn {
                    "当前系统每次仅允许激活一个 VPN 隧道；启动新网络将自动切换。".to_string()
                } else {
                    "This platform allows one active system VPN tunnel at a time; starting another switches automatically."
                        .to_string()
                }
            })
            .px_1()
            .text_size(px(font_size::CAPTION))
            .text_color(theme::muted_fg),
        );
    }
    out
}

// ============================================================================
// Shared C-Side Connection Hero (Desktop & Pad — Persistent Card & Popover!)
// ============================================================================

fn render_desktop_connection_card(
    store: AppStore,
    id: Uuid,
    chart_height: f32,
    compact_pad: bool,
) -> View {
    let conn_state = computed(move || store.connection_state(id));
    let is_connected = computed(move || conn_state.get().is_connected());
    let is_idle = computed(move || matches!(conn_state.get(), ConnectionState::Disconnected));
    let is_busy = computed(move || conn_state.get().is_busy());
    let switch_visual_on = computed(move || {
        matches!(
            conn_state.get(),
            ConnectionState::Authorizing
                | ConnectionState::Connecting
                | ConnectionState::Connected { .. }
        )
    });
    let switch_locked =
        computed(move || matches!(conn_state.get(), ConnectionState::Disconnecting));

    // Contextual banner only re-renders when `ConnectionState` or `Language` changes —
    // 100% untouched during normal 1Hz telemetry ticks, and reserved strictly for actionable
    // Error / dead-heartbeat Stale recovery (transient tips surface via Top Tips).
    let banner_memo = computed(move || {
        let st = conn_state.get();
        let is_zh = store.language() == Language::ZhCn;
        (st, is_zh)
    });
    let banner_slot = dynamic(move || {
        let (st, is_zh) = banner_memo.get();
        untracked(move || match build_contextual_banner(store, id, &st, is_zh) {
            Some(b) => view().px_5().pt_3().child(b).into_element(),
            None => view().into_element(),
        })
    });

    // `⋯` anchored_menu only rebuilds if `(pinned, read_only, language)` flips — NEVER on 1Hz ticks!
    let menu_meta = computed(move || {
        let (pinned, ro) = with_profile(store, id, |p| (p.pinned, p.permission.is_read_only()))
            .unwrap_or((false, false));
        (pinned, ro, store.language())
    });
    let more_menu = dynamic(move || {
        let (pinned, ro, _lang) = menu_meta.get();
        untracked(move || {
            let actions = build_hero_menu_actions_by_id(store, id, pinned, ro, false);
            anchored_menu(
                icon_button(
                    Icon::MoreHorizontal,
                    ButtonKind::Ghost,
                    true,
                    SharedString::from("More network actions"),
                    || {},
                ),
                actions,
            )
            .into_element()
        })
    });

    let mut header_right = view()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_shrink_0()
        .child(master_switch(
            move || switch_visual_on.get(),
            move || is_busy.get(),
            move || switch_locked.get(),
            move || SharedString::from(format!("Toggle {}", profile_label_for(store, id))),
            move |_| store.toggle_network(id),
        ));
    if !compact_pad {
        header_right = header_right.child(app_button(
            ButtonKind::Default,
            ButtonSize::Sm,
            move || SharedString::from(store.t("action.edit")),
            move || store.open_editor(id, false),
        ));
    }
    header_right = header_right.child(more_menu);

    let title_row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            text(move || profile_label_for(store, id))
                .number_of_lines(1)
                .text_size(px(18.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg),
        )
        .child(when(
            move || with_profile(store, id, |p| p.pinned).unwrap_or(false),
            move || icon(Icon::Pin, 13.5, theme::accent_ink),
        ))
        .child(when(
            move || {
                with_profile(store, id, |p| p.permission.is_read_only()).unwrap_or(false)
            },
            move || meta_chip(SharedString::from("RO"), true),
        ))
        .child(when(
            move || store.driver_kind.get().is_simulated(),
            move || {
                meta_chip(
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "预览"
                        } else {
                            "Preview"
                        })
                    },
                    false,
                )
            },
        ));

    let hero_header = view()
        .w_full()
        .px_5()
        .pt_4()
        .pb_3()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .child(title_row)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(status_dot(move || state_tone(&conn_state.get()), 7.0))
                        .child(
                            text(move || {
                                let st = conn_state.get();
                                let lang = store.language();
                                if let Some(inf) = store.running_info(id) {
                                    format!("{} · {}", st.label(lang), format_uptime(inf.uptime_secs))
                                } else if matches!(st, ConnectionState::Disconnected) {
                                    format!("{} · {}", st.label(lang), store.t("idle.summary.title"))
                                } else {
                                    st.label(lang)
                                }
                            })
                            .number_of_lines(1)
                            .font_family(mono_font)
                            .tabular_nums()
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                        ),
                ),
        )
        .child(header_right);

    let body_section = when(
        move || is_idle.get(),
        move || {
            let ready_memo = computed(move || {
                let masked = store.is_privacy_masked();
                let is_zh = store.language() == Language::ZhCn;
                with_profile(store, id, |p| build_ready_summary_items(p, masked, is_zh))
                    .unwrap_or_default()
            });
            view()
                .w_full()
                .child(view().px_5().child(hairline()))
                .child(dynamic(move || {
                    let ready_items = ready_memo.get();
                    untracked(move || {
                        let mut ready_row = view()
                            .test_id("idle-ready-summary")
                            .w_full()
                            .px_5()
                            .py_3()
                            .flex_row()
                            .items_center()
                            .flex_wrap()
                            .gap_6();
                        for (lbl, val, mono) in ready_items {
                            let mut v_txt = text(val)
                                .number_of_lines(1)
                                .text_size(px(font_size::BODY))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::fg);
                            if mono {
                                v_txt = v_txt.font_family(mono_font).tabular_nums();
                            }
                            ready_row = ready_row.child(
                                view()
                                    .gap_0p5()
                                    .child(
                                        text(lbl)
                                            .text_size(px(font_size::MICRO))
                                            .text_color(theme::muted_fg),
                                    )
                                    .child(v_txt),
                            );
                        }
                        ready_row.into_element()
                    })
                }))
                .child(
                    view().px_5().pb_3().child(
                        text(move || store.t("idle.summary.hint"))
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                    ),
                )
        },
    )
    .otherwise(move || {
        let ip_pill = button()
            .on_press(move || {
                if let Some(ip) = resolve_raw_ipv4_untracked(store, id) {
                    store.copy_text(ip, "copy-ip", store.t_untracked("toast.copied"));
                }
            })
            .px_3()
            .py_1p5()
            .rounded_full()
            .bg(theme::surface_inset)
            .border_1()
            .border_color(theme::surface_line)
            .flex_row()
            .items_center()
            .gap_2()
            .hover(|s| s.bg(theme::hover_wash))
            .active(|s| s.bg(theme::press_wash))
            .child(
                text(move || resolve_display_ipv4(store, id))
                    .font_family(mono_font)
                    .tabular_nums()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::fg),
            )
            .child(icon(Icon::Copy, 12.5, theme::muted_fg));

        let inline_telemetry = view()
            .w_full()
            .px_5()
            .pb_2p5()
            .flex_row()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap_3()
            .child(ip_pill)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .flex_wrap()
                    .gap_4()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(
                                text(move || {
                                    let rx = store
                                        .running_info(id)
                                        .map(|i| i.rx_bps)
                                        .unwrap_or(0);
                                    format!("↓ {}", format_rate_bps(rx))
                                })
                                .font_family(mono_font)
                                .tabular_nums()
                                .text_size(px(font_size::CONTROL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::traffic_rx),
                            )
                            .child(
                                text(move || {
                                    let tx = store
                                        .running_info(id)
                                        .map(|i| i.tx_bps)
                                        .unwrap_or(0);
                                    format!("↑ {}", format_rate_bps(tx))
                                })
                                .font_family(mono_font)
                                .tabular_nums()
                                .text_size(px(font_size::CONTROL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::traffic_tx),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                button()
                                    .on_press(move || {
                                        store.peers_sub_tab.set(PeersSubTab::Peers);
                                        store.navigate_tab(NavTab::Peers);
                                    })
                                    .px_2()
                                    .py_1()
                                    .rounded(px(radius::CONTROL))
                                    .hover(|s| s.bg(theme::hover_wash))
                                    .child(
                                        text(move || {
                                            let n = remote_peer_count(store, id);
                                            if store.language() == Language::ZhCn {
                                                format!("{n} 节点 ›")
                                            } else {
                                                format!("{n} peers ›")
                                            }
                                        })
                                        .font_family(mono_font)
                                        .tabular_nums()
                                        .text_size(px(font_size::CAPTION))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::accent_ink),
                                    ),
                            )
                            .child(
                                button()
                                    .on_press(move || {
                                        store.peers_sub_tab.set(PeersSubTab::Routes);
                                        store.navigate_tab(NavTab::Peers);
                                    })
                                    .px_2()
                                    .py_1()
                                    .rounded(px(radius::CONTROL))
                                    .hover(|s| s.bg(theme::hover_wash))
                                    .child(
                                        text(move || {
                                            let n = store
                                                .running_info(id)
                                                .map(|i| i.subnet_routes.len())
                                                .unwrap_or(0);
                                            if store.language() == Language::ZhCn {
                                                format!("{n} 路由 ›")
                                            } else {
                                                format!("{n} routes ›")
                                            }
                                        })
                                        .font_family(mono_font)
                                        .tabular_nums()
                                        .text_size(px(font_size::CAPTION))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::accent_ink),
                                    ),
                            ),
                    ),
            );

        view()
            .w_full()
            .child(inline_telemetry)
            .child(
                view().w_full().px_5().py_2().child(throughput_chart(
                    move || {
                        store
                            .traffic_history
                            .with(|m| m.get(&id).map(|b| b.samples()).unwrap_or_default())
                    },
                    chart_height,
                    true,
                )),
            )
    });

    let details_toggle = button()
        .on_press(move || store.hero_details_expanded.update(|v| *v = !*v))
        .w_full()
        .px_5()
        .py_2p5()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .hover(|s| s.bg(theme::hover_wash))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    text(move || store.t("hero.connection_details"))
                        .text_size(px(font_size::CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::fg),
                )
                .child(icon_reactive(
                    move || {
                        if store.hero_details_expanded.get() {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        }
                    },
                    13.0,
                    theme::muted_fg,
                )),
        )
        .child(
            text(move || {
                if let Some(i) = store.running_info(id) {
                    format!(
                        "{} · {} · {} · {}",
                        i.node_info.udp_nat.display_name(),
                        i.node_info.encryption_label,
                        i.node_info.compression_label,
                        i.node_info.dev_name
                    )
                } else {
                    with_profile(store, id, |p| {
                        format!(
                            "{} · {} · MTU {}",
                            p.flags.encryption_algorithm.display_name(),
                            p.flags.data_compress_algo.as_toml_str().to_uppercase(),
                            p.flags.mtu
                        )
                    })
                    .unwrap_or_default()
                }
            })
            .number_of_lines(1)
            .font_family(mono_font)
            .text_size(px(font_size::MICRO))
            .text_color(theme::text_faint),
        );

    let details_drawer = when(
        move || store.hero_details_expanded.get(),
        move || {
            view()
                .w_full()
                .child(hairline())
                .child(
                    view()
                        .w_full()
                        .px_5()
                        .py_3()
                        .flex_row()
                        .gap_6()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(kv_row(
                                    SharedString::from("Virtual IPv6"),
                                    move || SharedString::from(resolve_display_ipv6(store, id)),
                                    true,
                                ))
                                .child(kv_row(
                                    SharedString::from("UDP NAT"),
                                    move || {
                                        SharedString::from(
                                            store
                                                .running_info(id)
                                                .map(|i| {
                                                    i.node_info.udp_nat.display_name().to_string()
                                                })
                                                .unwrap_or_else(|| "—".into()),
                                        )
                                    },
                                    true,
                                ))
                                .child(kv_row(
                                    SharedString::from("TCP NAT"),
                                    move || {
                                        SharedString::from(
                                            store
                                                .running_info(id)
                                                .map(|i| {
                                                    i.node_info.tcp_nat.display_name().to_string()
                                                })
                                                .unwrap_or_else(|| "—".into()),
                                        )
                                    },
                                    true,
                                ))
                                .child(kv_row(
                                    SharedString::from("STUN Public"),
                                    move || {
                                        let masked = store.is_privacy_masked();
                                        SharedString::from(
                                            store
                                                .running_info(id)
                                                .and_then(|i| {
                                                    i.node_info.public_ips.first().cloned()
                                                })
                                                .map(|s| mask_ip(&s, masked))
                                                .unwrap_or_else(|| "—".into()),
                                        )
                                    },
                                    true,
                                )),
                        )
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(kv_row(
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "加密算法"
                                        } else {
                                            "Cipher"
                                        })
                                    },
                                    move || {
                                        SharedString::from(
                                            with_profile(store, id, |p| {
                                                p.flags.encryption_algorithm.display_name()
                                            })
                                            .unwrap_or("AES-128-GCM"),
                                        )
                                    },
                                    true,
                                ))
                                .child(kv_row(
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "数据压缩"
                                        } else {
                                            "Compression"
                                        })
                                    },
                                    move || {
                                        SharedString::from(
                                            with_profile(store, id, |p| {
                                                p.flags
                                                    .data_compress_algo
                                                    .as_toml_str()
                                                    .to_uppercase()
                                            })
                                            .unwrap_or_else(|| "NONE".into()),
                                        )
                                    },
                                    true,
                                ))
                                .child(kv_row(
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "安全握手"
                                        } else {
                                            "Handshake"
                                        })
                                    },
                                    move || {
                                        let is_zh = store.language() == Language::ZhCn;
                                        let noise = with_profile(store, id, |p| p.secure_mode.enabled)
                                            .unwrap_or(false);
                                        SharedString::from(if noise {
                                            if is_zh { "已启用 (Noise)" } else { "Noise Enabled" }
                                        } else if is_zh {
                                            "标准"
                                        } else {
                                            "Standard"
                                        })
                                    },
                                    false,
                                ))
                                .child(kv_row(
                                    SharedString::from("TUN / MTU"),
                                    move || {
                                        SharedString::from(
                                            store
                                                .running_info(id)
                                                .map(|i| {
                                                    format!(
                                                        "{} (MTU {})",
                                                        i.node_info.dev_name, i.node_info.mtu
                                                    )
                                                })
                                                .unwrap_or_else(|| {
                                                    let mtu = with_profile(store, id, |p| p.flags.mtu)
                                                        .unwrap_or(1380);
                                                    format!("MTU {mtu}")
                                                }),
                                        )
                                    },
                                    true,
                                ))
                                .child(kv_row(
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "核心版本"
                                        } else {
                                            "Core Version"
                                        })
                                    },
                                    move || SharedString::from(resolve_core_version(store, id)),
                                    true,
                                ))
                                .child(when(
                                    move || {
                                        with_profile(store, id, |p| {
                                            !p.flags.enable_tun || p.socks5_proxy.is_some()
                                        })
                                        .unwrap_or(false)
                                    },
                                    move || render_coexistence_details_card(store, id, false),
                                )),
                        ),
                )
        },
    );

    hero_card_with_aura(move || is_connected.get())
        .child(banner_slot)
        .child(hero_header)
        .child(body_section)
        .child(hairline())
        .child(details_toggle)
        .child(details_drawer)
}

/// Scenario B — Calm Pre-Flight Readiness Card rendered below Hero when Disconnected.
fn render_preflight_readiness_section(store: AppStore, id: Uuid, is_phone: bool) -> View {
    let results_memo = computed(move || store.preflight_results.get());

    let test_btn = app_button_loading(
        ButtonKind::Default,
        ButtonSize::Md,
        Some(Icon::Activity),
        store.preflight_running,
        move || SharedString::from(store.t("idle.preflight.test")),
        move || SharedString::from(store.t("idle.preflight.testing")),
        move || store.run_preflight_test(),
    );

    let edit_btn = app_button_icon(
        ButtonKind::Default,
        ButtonSize::Md,
        Icon::Edit,
        move || SharedString::from(store.t("action.edit_config")),
        move || store.open_editor(id, is_phone),
    );

    let header_row = if is_phone {
        view()
            .w_full()
            .gap_3()
            .child(
                view()
                    .w_full()
                    .gap_1()
                    .child(
                        text(move || store.t("idle.preflight.title"))
                            .text_size(px(font_size::BODY))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::fg),
                    )
                    .child(
                        text(move || store.t("idle.preflight.desc"))
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .child(test_btn.flex_1())
                    .child(edit_btn.flex_1()),
            )
    } else {
        view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap_3()
            .child(
                view()
                    .flex_1()
                    .min_w(px(180.0))
                    .gap_1()
                    .child(
                        text(move || store.t("idle.preflight.title"))
                            .text_size(px(font_size::BODY))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::fg),
                    )
                    .child(
                        text(move || store.t("idle.preflight.desc"))
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                    ),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(test_btn)
                    .child(edit_btn),
            )
    };

    let results_slot = dynamic(move || {
        let results = results_memo.get();
        untracked(move || {
            if results.is_empty() {
                return view().into_element();
            }
            let mut results_col = view().w_full().gap_2().child(hairline());
            for item in results {
                let tone = if item.ok {
                    Tone::Connected
                } else {
                    Tone::Error
                };
                let right_text = if let Some(ms) = item.latency_ms {
                    format!("{ms} ms")
                } else {
                    item.detail.clone()
                };
                results_col = results_col.child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(status_dot(tone, 7.0))
                                .child(
                                    text(item.uri)
                                        .number_of_lines(1)
                                        .font_family(mono_font)
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::fg),
                                ),
                        )
                        .child(
                            text(right_text)
                                .font_family(mono_font)
                                .tabular_nums()
                                .text_size(px(font_size::CAPTION))
                                .text_color(move || theme::tone_colors(tone).0),
                        ),
                );
            }
            results_col.into_element()
        })
    });

    let body = if is_phone {
        mobile_card()
            .p_4()
            .gap_3()
            .child(header_row)
            .child(results_slot)
    } else {
        card()
            .p_5()
            .gap_3p5()
            .child(header_row)
            .child(results_slot)
    };

    view()
        .test_id("preflight-readiness-card")
        .w_full()
        .gap_1p5()
        .child(section_head(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "连接预检"
                } else {
                    "Pre-Flight Check"
                })
            },
            None,
        ))
        .child(body)
}

/// Active Peers preview with `section_head` cleanly rendered OUTSIDE the whisper-soft card.
///
/// Keyed by peer identity (`(peer_id, hostname, virtual_ipv4, route_kind)`) via `computed` so
/// 1s RTT/throughput updates mutate ONLY each row's latency text leaf without rebuilding the card!
fn render_active_peers_section(
    store: AppStore,
    id: Uuid,
    max_rows: usize,
    is_phone: bool,
) -> View {
    let header = section_head(
        move || {
            let count = remote_peer_count(store, id);
            SharedString::from(format!("{} ({count})", store.t("hero.active_peers")))
        },
        Some(
            app_button(
                ButtonKind::Ghost,
                ButtonSize::Xs,
                move || SharedString::from(format!("{} →", store.t("action.view_all"))),
                move || {
                    store.peers_sub_tab.set(PeersSubTab::Peers);
                    store.navigate_tab(NavTab::Peers);
                },
            )
            .into_element(),
        ),
    );

    // Structural peer row identity excludes fluctuating `rx_bytes`/`tx_bytes`/`path_latency_ms`
    // so 1s telemetry ticks never remount peer row buttons!
    let peer_identities = computed(move || -> Vec<(u32, String, Option<String>, RouteKind)> {
        store
            .running_info(id)
            .map(|i| {
                i.peers
                    .into_iter()
                    .filter(|p| p.route_kind != RouteKind::Local)
                    .take(max_rows)
                    .map(|p| (p.peer_id, p.hostname, p.virtual_ipv4, p.route_kind))
                    .collect()
            })
            .unwrap_or_default()
    });

    let body_slot = dynamic(move || {
        let rows = peer_identities.get();
        untracked(move || {
            if rows.is_empty() {
                let empty = empty_state_v3(
                    Icon::Peers,
                    move || SharedString::from(store.t("empty.peers.none")),
                    move || SharedString::from(store.t("empty.peers.none_desc")),
                    Some(
                        app_button_icon(
                            ButtonKind::Primary,
                            ButtonSize::Sm,
                            Icon::QrCode,
                            move || SharedString::from(store.t("action.share")),
                            move || store.open_share_modal(id),
                        )
                        .into_element(),
                    ),
                    Some(
                        app_button(
                            ButtonKind::Default,
                            ButtonSize::Sm,
                            move || SharedString::from(store.t("action.edit_bootstrap_peers")),
                            move || {
                                store.open_editor_on_tab(
                                    id,
                                    EditorTab::Basic,
                                    PhoneEditorPage::Peers,
                                    is_phone,
                                )
                            },
                        )
                        .into_element(),
                    ),
                    false,
                );
                return if is_phone {
                    mobile_card().child(empty).into_element()
                } else {
                    card().child(empty).into_element()
                };
            }

            if is_phone {
                let mut list_card = mobile_card();
                for (idx, (peer_id, hostname, raw_ip, route_kind)) in rows.into_iter().enumerate() {
                    if idx > 0 {
                        list_card = list_card.child(view().pl_4().child(hairline()));
                    }
                    let raw_ip_for_text = raw_ip.clone();
                    list_card = list_card.child(
                        button()
                            .on_press(move || {
                                store.push_phone_route(PhoneRoute::PeerDetail {
                                    instance_id: id,
                                    peer_id,
                                });
                            })
                            .w_full()
                            .min_h(px(54.0))
                            .px_4()
                            .py_2()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .hover(|s| s.bg(theme::hover_wash))
                            .active(|s| s.bg(theme::press_wash))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex_row()
                                    .items_center()
                                    .gap_2p5()
                                    .child(status_dot(
                                        move || {
                                            route_badge_meta(
                                                route_kind,
                                                store.language() == Language::ZhCn,
                                            )
                                            .1
                                        },
                                        8.0,
                                    ))
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .gap_0p5()
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(
                                                        text(hostname)
                                                            .number_of_lines(1)
                                                            .text_size(px(font_size::BODY))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme::fg),
                                                    )
                                                    .child(status_pill(
                                                        move || {
                                                            route_badge_meta(
                                                                route_kind,
                                                                store.language() == Language::ZhCn,
                                                            )
                                                            .1
                                                        },
                                                        move || {
                                                            SharedString::from(
                                                                route_badge_meta(
                                                                    route_kind,
                                                                    store.language()
                                                                        == Language::ZhCn,
                                                                )
                                                                .0,
                                                            )
                                                        },
                                                        false,
                                                    )),
                                            )
                                            .child(
                                                text(move || {
                                                    let masked = store.is_privacy_masked();
                                                    raw_ip_for_text
                                                        .as_deref()
                                                        .map(|ip| mask_ip(ip, masked))
                                                        .unwrap_or_else(|| "—".into())
                                                })
                                                .number_of_lines(1)
                                                .font_family(mono_font)
                                                .tabular_nums()
                                                .text_size(px(font_size::CAPTION))
                                                .text_color(theme::muted_fg),
                                            ),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .flex_shrink_0()
                                    .child(
                                        text(move || {
                                            let lat = store
                                                .running_info(id)
                                                .and_then(|i| {
                                                    i.peers
                                                        .iter()
                                                        .find(|p| p.peer_id == peer_id)
                                                        .map(|p| p.path_latency_ms)
                                                })
                                                .unwrap_or(0.0);
                                            format!("{lat:.1} ms")
                                        })
                                        .font_family(mono_font)
                                        .tabular_nums()
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::muted_fg),
                                    )
                                    .child(icon(Icon::ChevronRight, 14.0, theme::text_faint)),
                            ),
                    );
                }
                return list_card.into_element();
            }

            let mut list_card = card().overflow_hidden();
            for (idx, (peer_id, hostname, raw_ip, route_kind)) in rows.into_iter().enumerate() {
                if idx > 0 {
                    list_card = list_card.child(view().pl_4().child(hairline()));
                }
                let raw_ip_for_text = raw_ip.clone();
                list_card = list_card.child(
                    button()
                        .on_press(move || {
                            store.inspector_peer_id.set(Some(peer_id));
                            store.peers_sub_tab.set(PeersSubTab::Peers);
                            store.navigate_tab(NavTab::Peers);
                        })
                        .w_full()
                        .h(px(40.0))
                        .px_4()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .hover(|s| s.bg(theme::hover_wash))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_row()
                                .items_center()
                                .gap_2p5()
                                .child(status_dot(
                                    move || {
                                        route_badge_meta(
                                            route_kind,
                                            store.language() == Language::ZhCn,
                                        )
                                        .1
                                    },
                                    7.0,
                                ))
                                .child(
                                    text(hostname)
                                        .number_of_lines(1)
                                        .text_size(px(font_size::CONTROL))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::fg),
                                ),
                        )
                        .child(
                            text(move || {
                                let masked = store.is_privacy_masked();
                                raw_ip_for_text
                                    .as_deref()
                                    .map(|ip| mask_ip(ip, masked))
                                    .unwrap_or_else(|| "—".into())
                            })
                            .w(px(124.0))
                            .number_of_lines(1)
                            .font_family(mono_font)
                            .tabular_nums()
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                        )
                        .child(status_pill(
                            move || {
                                route_badge_meta(route_kind, store.language() == Language::ZhCn).1
                            },
                            move || {
                                SharedString::from(
                                    route_badge_meta(
                                        route_kind,
                                        store.language() == Language::ZhCn,
                                    )
                                    .0,
                                )
                            },
                            false,
                        ))
                        .child(
                            text(move || {
                                let lat = store
                                    .running_info(id)
                                    .and_then(|i| {
                                        i.peers
                                            .iter()
                                            .find(|p| p.peer_id == peer_id)
                                            .map(|p| p.path_latency_ms)
                                    })
                                    .unwrap_or(0.0);
                                format!("{lat:.1} ms")
                            })
                            .w(px(64.0))
                            .font_family(mono_font)
                            .tabular_nums()
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::fg),
                        ),
                );
            }
            list_card.into_element()
        })
    });

    view().w_full().gap_1p5().child(header).child(body_slot)
}

// ============================================================================
// 3. Phone Home — 100% Borderless `20pt` Persistent Hero + Keyed `我的网络` Rows
// ============================================================================

fn render_phone_home(store: AppStore) -> View {
    let selected_id = computed(move || store.selected_id.get());

    let hero_slot = dynamic(move || {
        let maybe_id = selected_id.get();
        untracked(move || match maybe_id {
            None => render_phone_first_launch(store).into_element(),
            Some(id) => render_phone_hero_card(store, id).into_element(),
        })
    });

    let my_networks_section = view()
        .w_full()
        .gap_1p5()
        .child(section_head(
            move || SharedString::from(store.t("hero.my_networks")),
            Some(
                app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Sm,
                    Icon::Plus,
                    move || SharedString::from(store.t("action.new")),
                    move || store.open_new_import_modal(),
                )
                .test_id("phone-header-new-btn")
                .accessibility_label(move || {
                    Some(SharedString::from(store.t("action.new_import")))
                })
                .into_element(),
            ),
        ))
        .child(
            mobile_card()
                .surface_elevation(Elevation::Flat)
                .child(each(
                    move || store.sorted_profiles(),
                    |p| p.instance_id,
                    move |p_sig, idx_sig| {
                        let pid = p_sig.with_untracked(|p| p.instance_id);
                        let is_sel = computed(move || store.selected_id.get() == Some(pid));
                        let conn_st = computed(move || store.connection_state(pid));
                        let badge = move || {
                            let is_zh = store.language() == Language::ZhCn;
                            p_sig.with(|p| {
                                if p.pinned {
                                    Some(SharedString::from(if is_zh {
                                        "置顶"
                                    } else {
                                        "Pinned"
                                    }))
                                } else if p.permission.is_read_only() {
                                    Some(SharedString::from("RO"))
                                } else {
                                    None
                                }
                            })
                        };

                        view()
                            .w_full()
                            .child(when(
                                move || idx_sig.get() > 0,
                                move || view().w_full().pl_4().child(hairline()),
                            ))
                            .child(radio_profile_row(
                                move || SharedString::from(p_sig.with(|p| p.label().to_string())),
                                move || {
                                    let masked = store.is_privacy_masked();
                                    let is_zh = store.language() == Language::ZhCn;
                                    let pinfo = store.running_info(pid);
                                    SharedString::from(p_sig.with(|p| {
                                        build_profile_subtitle(p, pinfo.as_ref(), masked, is_zh)
                                    }))
                                },
                                move || state_tone(&conn_st.get()),
                                move || is_sel.get(),
                                badge,
                                move || store.select_or_switch_single_tunnel(pid),
                            ))
                    },
                )),
        );

    let bottom_memo = computed(move || {
        let sel = selected_id.get();
        let connected = sel
            .map(|id| store.connection_state(id).is_connected())
            .unwrap_or(false);
        (sel, connected, store.language())
    });
    let contextual_bottom_slot = dynamic(move || {
        let (maybe_id, connected, lang) = bottom_memo.get();
        let is_zh = lang == Language::ZhCn;
        untracked(move || match maybe_id {
            None => view().into_element(),
            Some(id) if connected => {
                render_phone_home_live_peers_section(store, id).into_element()
            }
            Some(id) => render_phone_home_quick_actions_section(store, id, is_zh).into_element(),
        })
    });

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .bg(theme::mobile_bg)
        .child(
            scroll().flex_1().w_full().child(
                view()
                    .w_full()
                    .px_4()
                    .pt_2()
                    .pb(px(24.0))
                    .gap_5()
                    .child(hero_slot)
                    .child(my_networks_section)
                    .child(contextual_bottom_slot),
            ),
        )
}

fn render_phone_home_live_peers_section(store: AppStore, id: Uuid) -> View {
    let header = section_head(
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "在线节点"
            } else {
                "Online Peers"
            })
        },
        Some(
            app_button(
                ButtonKind::Ghost,
                ButtonSize::Xs,
                move || {
                    let count = remote_peer_count(store, id);
                    SharedString::from(if store.language() == Language::ZhCn {
                        format!("全部 ({count}) ›")
                    } else {
                        format!("All ({count}) ›")
                    })
                },
                move || {
                    store.peers_sub_tab.set(PeersSubTab::Peers);
                    store.navigate_tab(NavTab::Peers);
                },
            )
            .test_id("phone-home-peers-all-btn")
            .into_element(),
        ),
    );

    let peer_identities = computed(move || -> Vec<(u32, String, Option<String>, RouteKind)> {
        store
            .running_info(id)
            .map(|i| {
                i.peers
                    .into_iter()
                    .filter(|p| p.route_kind != RouteKind::Local)
                    .take(4)
                    .map(|p| (p.peer_id, p.hostname, p.virtual_ipv4, p.route_kind))
                    .collect()
            })
            .unwrap_or_default()
    });

    let body_slot = dynamic(move || {
        let rows = peer_identities.get();
        untracked(move || {
            if rows.is_empty() {
                return mobile_card()
                    .px_4()
                    .py_4()
                    .gap_3()
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_start()
                            .gap_3()
                            .child(
                                view()
                                    .size(px(36.0))
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(10.0))
                                    .border_curve(BorderCurve::Continuous)
                                    .bg(theme::primary_tint)
                                    .child(icon(Icon::Peers, 18.0, theme::accent_ink)),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap_0p5()
                                    .child(
                                        text(move || {
                                            if store.language() == Language::ZhCn {
                                                "等待其他设备加入同一网络".to_string()
                                            } else {
                                                "Waiting for Other Devices".to_string()
                                            }
                                        })
                                        .text_size(px(font_size::BODY))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::fg),
                                    )
                                    .child(
                                        text(move || {
                                            if store.language() == Language::ZhCn {
                                                "在其他设备导入此网络链接或填写相同网络名与密钥即可自动发现".to_string()
                                            } else {
                                                "Import this network link or enter the same network name & secret on another device".to_string()
                                            }
                                        })
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::muted_fg),
                                    ),
                            ),
                    )
                    .child(
                        view()
                            .w_full()
                            .pl(px(48.0))
                            .items_start()
                            .child(
                                app_button_icon(
                                    ButtonKind::Default,
                                    ButtonSize::Sm,
                                    Icon::QrCode,
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "分享二维码 / 链接"
                                        } else {
                                            "Share QR / Link"
                                        })
                                    },
                                    move || store.open_share_modal(id),
                                )
                                .test_id("phone-home-empty-peers-share-btn"),
                            ),
                    )
                    .into_element();
            }

            let mut list_card = mobile_card();
            for (idx, (peer_id, hostname, raw_ip, route_kind)) in rows.into_iter().enumerate() {
                if idx > 0 {
                    list_card = list_card.child(view().pl_4().child(hairline()));
                }
                let raw_ip_for_text = raw_ip.clone();
                list_card = list_card.child(
                    button()
                        .on_press(move || {
                            store.push_phone_route(PhoneRoute::PeerDetail {
                                instance_id: id,
                                peer_id,
                            });
                        })
                        .w_full()
                        .min_h(px(54.0))
                        .px_4()
                        .py_2()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .hover(|s| s.bg(theme::hover_wash))
                        .active(|s| s.bg(theme::press_wash))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_row()
                                .items_center()
                                .gap_2p5()
                                .child(status_dot(
                                    move || {
                                        route_badge_meta(
                                            route_kind,
                                            store.language() == Language::ZhCn,
                                        )
                                        .1
                                    },
                                    8.0,
                                ))
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .gap_0p5()
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    text(hostname)
                                                        .number_of_lines(1)
                                                        .text_size(px(font_size::BODY))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme::fg),
                                                )
                                                .child(status_pill(
                                                    move || {
                                                        route_badge_meta(
                                                            route_kind,
                                                            store.language() == Language::ZhCn,
                                                        )
                                                        .1
                                                    },
                                                    move || {
                                                        SharedString::from(
                                                            route_badge_meta(
                                                                route_kind,
                                                                store.language() == Language::ZhCn,
                                                            )
                                                            .0,
                                                        )
                                                    },
                                                    false,
                                                )),
                                        )
                                        .child(
                                            text(move || {
                                                let masked = store.is_privacy_masked();
                                                raw_ip_for_text
                                                    .as_deref()
                                                    .map(|ip| mask_ip(ip, masked))
                                                    .unwrap_or_else(|| "—".into())
                                            })
                                            .number_of_lines(1)
                                            .font_family(mono_font)
                                            .tabular_nums()
                                            .text_size(px(font_size::CAPTION))
                                            .text_color(theme::muted_fg),
                                        ),
                                ),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .flex_shrink_0()
                                .child(
                                    text(move || {
                                        let lat = store
                                            .running_info(id)
                                            .and_then(|i| {
                                                i.peers
                                                    .iter()
                                                    .find(|p| p.peer_id == peer_id)
                                                    .map(|p| p.path_latency_ms)
                                            })
                                            .unwrap_or(0.0);
                                        format!("{lat:.1} ms")
                                    })
                                    .font_family(mono_font)
                                    .tabular_nums()
                                    .text_size(px(font_size::CAPTION))
                                    .text_color(theme::muted_fg),
                                )
                                .child(icon(Icon::ChevronRight, 14.0, theme::text_faint)),
                        ),
                );
            }
            list_card.into_element()
        })
    });

    view()
        .test_id("phone-home-live-peers")
        .w_full()
        .gap_1p5()
        .child(header)
        .child(body_slot)
}

fn render_phone_home_quick_actions_section(store: AppStore, id: Uuid, is_zh: bool) -> View {
    let row_item = |tid: &'static str,
                    glyph: Icon,
                    badge_tone: Tone,
                    title: &'static str,
                    subtitle: &'static str,
                    on_press: Box<dyn Fn() + 'static>|
     -> View {
        let badge = view()
            .size(px(32.0))
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .border_curve(BorderCurve::Continuous)
            .bg(move || match badge_tone {
                Tone::Connected => theme::primary_tint(),
                other => theme::tone_colors(other).1,
            })
            .child(icon(glyph, 16.0, move || match badge_tone {
                Tone::Connected => theme::accent_ink(),
                other => theme::tone_colors(other).0,
            }));

        view().w_full().child(
            button()
                .test_id(tid)
                .on_press(on_press)
                .w_full()
                .min_h(px(56.0))
                .px_4()
                .py_2p5()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .hover(|s| s.bg(theme::hover_wash))
                .active(|s| s.bg(theme::press_wash))
                .focus_visible(theme::focus_ring)
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(badge)
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap_0p5()
                                .child(
                                    text(title)
                                        .number_of_lines(1)
                                        .text_size(px(font_size::BODY))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::fg),
                                )
                                .child(
                                    text(subtitle)
                                        .number_of_lines(1)
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::muted_fg),
                                ),
                        ),
                )
                .child(icon(Icon::ChevronRight, 14.0, theme::text_faint)),
        )
    };

    let card = mobile_card()
        .child(row_item(
            "phone-quick-share",
            Icon::QrCode,
            Tone::Connected,
            if is_zh {
                "分享组网配置"
            } else {
                "Share Network Config"
            },
            if is_zh {
                "生成二维码或 easytier:// 链接供多设备导入"
            } else {
                "Generate QR code or easytier:// link for other devices"
            },
            Box::new(move || store.open_share_modal(id)),
        ))
        .child(view().w_full().pl(px(60.0)).child(hairline()))
        .child(row_item(
            "phone-quick-edit",
            Icon::Sliders,
            Tone::Info,
            if is_zh {
                "编辑网络配置"
            } else {
                "Edit Network Config"
            },
            if is_zh {
                "初始节点、子网路由、端口转发与传输参数"
            } else {
                "Bootstrap peers, subnet routes, port forwards & flags"
            },
            Box::new(move || store.open_editor(id, true)),
        ))
        .child(view().w_full().pl(px(60.0)).child(hairline()))
        .child(row_item(
            "phone-quick-diag",
            Icon::Activity,
            Tone::Relay,
            if is_zh {
                "网络连通性检测"
            } else {
                "Connectivity Diagnostics"
            },
            if is_zh {
                "STUN 公网 NAT 检测与节点延迟探测"
            } else {
                "STUN public NAT check & node latency probe"
            },
            Box::new(move || store.navigate_tab(NavTab::Diagnostics)),
        ));

    view()
        .test_id("phone-home-quick-actions")
        .w_full()
        .gap_1p5()
        .child(section_head(
            if is_zh { "快捷操作" } else { "Quick Actions" },
            None,
        ))
        .child(card)
}

fn render_phone_hero_card(store: AppStore, id: Uuid) -> View {
    let conn_state = computed(move || store.connection_state(id));
    let is_connected = computed(move || conn_state.get().is_connected());
    let is_idle = computed(move || matches!(conn_state.get(), ConnectionState::Disconnected));
    let is_busy = computed(move || conn_state.get().is_busy());
    let switch_visual_on = computed(move || {
        matches!(
            conn_state.get(),
            ConnectionState::Authorizing
                | ConnectionState::Connecting
                | ConnectionState::Connected { .. }
        )
    });
    let switch_locked =
        computed(move || matches!(conn_state.get(), ConnectionState::Disconnecting));

    let banner_memo = computed(move || {
        let st = conn_state.get();
        let is_zh = store.language() == Language::ZhCn;
        (st, is_zh)
    });
    let banner_slot = dynamic(move || {
        let (st, is_zh) = banner_memo.get();
        untracked(move || match build_contextual_banner(store, id, &st, is_zh) {
            Some(b) => view().px_4().pt_3p5().child(b).into_element(),
            None => view().into_element(),
        })
    });

    let top_right = view()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .child(master_switch(
            move || switch_visual_on.get(),
            move || is_busy.get(),
            move || switch_locked.get(),
            move || SharedString::from(format!("Toggle {}", profile_label_for(store, id))),
            move |_| store.toggle_network(id),
        ));

    let header_row = view()
        .w_full()
        .px_4()
        .pt_4()
        .pb_3()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .child(
                    text(move || profile_label_for(store, id))
                        .number_of_lines(1)
                        .text_size(px(18.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::fg),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(status_dot(move || state_tone(&conn_state.get()), 7.0))
                        .child(
                            text(move || {
                                let st = conn_state.get();
                                let lang = store.language();
                                if let Some(inf) = store.running_info(id) {
                                    format!(
                                        "{} · {}",
                                        st.label(lang),
                                        format_uptime(inf.uptime_secs)
                                    )
                                } else if matches!(st, ConnectionState::Disconnected) {
                                    format!("{} · {}", st.label(lang), store.t("idle.summary.title"))
                                } else {
                                    st.label(lang)
                                }
                            })
                            .number_of_lines(1)
                            .font_family(mono_font)
                            .tabular_nums()
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                        ),
                ),
        )
        .child(top_right);

    let body_section = when(
        move || is_idle.get(),
        move || {
            let ready_memo = computed(move || {
                let masked = store.is_privacy_masked();
                let is_zh = store.language() == Language::ZhCn;
                with_profile(store, id, |p| build_ready_summary_items(p, masked, is_zh))
                    .unwrap_or_default()
            });
            dynamic(move || {
                let ready = ready_memo.get();
                untracked(move || {
                    let mut grid = view().w_full().px_4().pb_3p5().gap_2();
                    for pair in ready.chunks(2) {
                        let mut row = view().w_full().flex_row().gap_2();
                        for (lbl, val, mono) in pair {
                            let mut v_txt = text(val.clone())
                                .number_of_lines(1)
                                .text_size(px(font_size::CONTROL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::fg);
                            if *mono {
                                v_txt = v_txt.font_family(mono_font).tabular_nums();
                            }
                            row = row.child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .px_3()
                                    .py_2()
                                    .rounded(px(radius::INSET))
                                    .bg(theme::surface_inset)
                                    .gap_0p5()
                                    .child(
                                        text(lbl.clone())
                                            .number_of_lines(1)
                                            .text_size(px(font_size::MICRO))
                                            .text_color(theme::muted_fg),
                                    )
                                    .child(v_txt),
                            );
                        }
                        grid = grid.child(row);
                    }
                    grid.into_element()
                })
            })
        },
    )
    .otherwise(move || {
        let ip_pill = button()
            .on_press(move || {
                if let Some(ip) = resolve_raw_ipv4_untracked(store, id) {
                    store.copy_text(ip, "copy-ip", store.t_untracked("toast.copied"));
                }
            })
            .px_2p5()
            .py_1()
            .rounded_full()
            .bg(theme::surface_inset)
            .flex_row()
            .items_center()
            .gap_1p5()
            .active(|s| s.bg(theme::press_wash))
            .child(
                text(move || resolve_display_ipv4(store, id))
                    .font_family(mono_font)
                    .tabular_nums()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::fg),
            )
            .child(icon(Icon::Copy, 12.5, theme::muted_fg));

        let cap_chips_memo = computed(move || -> Vec<String> {
            let is_zh = store.language() == Language::ZhCn;
            let inf = store.running_info(id);
            let prof_caps = with_profile(store, id, |p| {
                (
                    p.flags.enable_tun,
                    p.flags.mtu,
                    p.flags.enable_encryption,
                    p.flags.encryption_algorithm.display_name().to_string(),
                    p.socks5_proxy.clone(),
                )
            });

            let mut chips = Vec::with_capacity(3);
            if let Some((enable_tun, cfg_mtu, enable_enc, enc_name, socks5)) = prof_caps {
                if !enable_tun {
                    if let Some((_, port)) = socks5.as_deref().and_then(parse_socks5_host_port) {
                        chips.push(if is_zh {
                            format!("共存 · SOCKS5 :{port}")
                        } else {
                            format!("Coexist · :{port}")
                        });
                    } else {
                        chips.push(if is_zh {
                            "无网卡模式".to_string()
                        } else {
                            "No-TUN".to_string()
                        });
                    }
                } else {
                    let live_mtu = inf.as_ref().map(|i| i.node_info.mtu).unwrap_or(0);
                    let mtu = if live_mtu > 0 { live_mtu } else { cfg_mtu };
                    if mtu > 0 {
                        chips.push(format!("TUN · MTU {mtu}"));
                    } else {
                        chips.push("TUN".to_string());
                    }
                }

                let live_enc = inf
                    .as_ref()
                    .map(|i| i.node_info.encryption_label.trim().to_string())
                    .filter(|s| !s.is_empty());
                if let Some(lbl) = live_enc {
                    chips.push(lbl);
                } else if enable_enc {
                    chips.push(enc_name);
                } else {
                    chips.push(if is_zh {
                        "未加密".to_string()
                    } else {
                        "Plain".to_string()
                    });
                }
            }

            if let Some(nat) = inf
                .as_ref()
                .map(|i| i.node_info.udp_nat)
                .filter(|n| *n != NatType::Unknown)
            {
                chips.push(nat.display_name().to_string());
            }
            chips
        });

        let chips_slot = dynamic(move || {
            let chips = cap_chips_memo.get();
            untracked(move || {
                let mut row = view().flex_row().flex_wrap().items_center().gap_1p5();
                for c in chips {
                    row = row.child(meta_chip(SharedString::from(c), true));
                }
                row.into_element()
            })
        });

        let rate_tiles = view()
            .w_full()
            .flex_row()
            .gap_2p5()
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .px_3()
                    .py_2()
                    .rounded(px(radius::CARD))
                    .bg(theme::surface_inset)
                    .gap_0p5()
                    .child(
                        text(move || store.t("hero.download"))
                            .text_size(px(font_size::MICRO))
                            .text_color(theme::muted_fg),
                    )
                    .child(
                        text(move || {
                            let rx = store.running_info(id).map(|i| i.rx_bps).unwrap_or(0);
                            format!("↓ {}", format_rate_bps(rx))
                        })
                        .number_of_lines(1)
                        .font_family(mono_font)
                        .tabular_nums()
                        .text_size(px(font_size::BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::traffic_rx),
                    )
                    .child(
                        text(move || {
                            let total_rx = store
                                .running_info(id)
                                .map(|i| i.peers.iter().map(|p| p.rx_bytes).sum::<u64>())
                                .unwrap_or(0);
                            if store.language() == Language::ZhCn {
                                format!("累计 ↓ {}", format_bytes(total_rx))
                            } else {
                                format!("Total ↓ {}", format_bytes(total_rx))
                            }
                        })
                        .number_of_lines(1)
                        .font_family(mono_font)
                        .tabular_nums()
                        .text_size(px(font_size::MICRO))
                        .text_color(theme::muted_fg),
                    ),
            )
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .px_3()
                    .py_2()
                    .rounded(px(radius::CARD))
                    .bg(theme::surface_inset)
                    .gap_0p5()
                    .child(
                        text(move || store.t("hero.upload"))
                            .text_size(px(font_size::MICRO))
                            .text_color(theme::muted_fg),
                    )
                    .child(
                        text(move || {
                            let tx = store.running_info(id).map(|i| i.tx_bps).unwrap_or(0);
                            format!("↑ {}", format_rate_bps(tx))
                        })
                        .number_of_lines(1)
                        .font_family(mono_font)
                        .tabular_nums()
                        .text_size(px(font_size::BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::traffic_tx),
                    )
                    .child(
                        text(move || {
                            let total_tx = store
                                .running_info(id)
                                .map(|i| i.peers.iter().map(|p| p.tx_bytes).sum::<u64>())
                                .unwrap_or(0);
                            if store.language() == Language::ZhCn {
                                format!("累计 ↑ {}", format_bytes(total_tx))
                            } else {
                                format!("Total ↑ {}", format_bytes(total_tx))
                            }
                        })
                        .number_of_lines(1)
                        .font_family(mono_font)
                        .tabular_nums()
                        .text_size(px(font_size::MICRO))
                        .text_color(theme::muted_fg),
                    ),
            );

        let sparkline_tile = view()
            .test_id("phone-hero-sparkline")
            .w_full()
            .px_2p5()
            .py_1p5()
            .rounded(px(radius::CARD))
            .bg(theme::surface_inset)
            .child(throughput_chart(
                move || {
                    store
                        .traffic_history
                        .with(|m| m.get(&id).map(|b| b.samples()).unwrap_or_default())
                },
                72.0,
                false,
            ));

        view()
            .w_full()
            .px_4()
            .pb_3p5()
            .gap_2p5()
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .child(ip_pill)
                    .child(chips_slot),
            )
            .child(rate_tiles)
            .child(sparkline_tile)
            .into_element()
    });

    let footer_row = view()
        .w_full()
        .min_h(px(46.0))
        .px_4()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            button()
                .on_press(move || {
                    store.push_phone_route(PhoneRoute::ConnectionDetails(id));
                })
                .flex_1()
                .min_w(px(0.0))
                .h(px(42.0))
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    text(move || {
                        let is_zh = store.language() == Language::ZhCn;
                        if is_idle.get() {
                            if is_zh {
                                "配置详情与节点预检".to_string()
                            } else {
                                "Config Details & Pre-Flight".to_string()
                            }
                        } else {
                            let peer_count = remote_peer_count(store, id);
                            let route_count = store
                                .running_info(id)
                                .map(|i| i.subnet_routes.len())
                                .unwrap_or(0);
                            if is_zh {
                                format!(
                                    "{} · {} 节点 · {} 路由",
                                    store.t("hero.connection_details"),
                                    peer_count,
                                    route_count
                                )
                            } else {
                                format!(
                                    "{} · {} Peers · {} Routes",
                                    store.t("hero.connection_details"),
                                    peer_count,
                                    route_count
                                )
                            }
                        }
                    })
                    .number_of_lines(1)
                    .text_size(px(font_size::CONTROL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::muted_fg),
                )
                .child(icon(Icon::ChevronRight, 14.0, theme::text_faint)),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .flex_shrink_0()
                .child(
                    icon_button(
                        Icon::QrCode,
                        ButtonKind::Ghost,
                        true,
                        SharedString::from("Share config"),
                        move || store.open_share_modal(id),
                    )
                    .test_id("phone-hero-share-btn"),
                )
                .child(
                    icon_button(
                        Icon::Sliders,
                        ButtonKind::Ghost,
                        true,
                        SharedString::from("Edit config"),
                        move || store.open_editor(id, true),
                    )
                    .test_id("phone-hero-edit-btn"),
                )
                .child(
                    icon_button(
                        Icon::MoreHorizontal,
                        ButtonKind::Ghost,
                        true,
                        SharedString::from("More actions"),
                        move || {
                            store.open_modal(ModalKind::PhoneNetActions { instance_id: id });
                        },
                    )
                    .test_id("phone-hero-more-btn"),
                ),
        );

    mobile_hero_card_with_aura(move || is_connected.get())
        .child(banner_slot)
        .child(header_row)
        .child(body_section)
        .child(view().px_4().child(hairline()))
        .child(footer_row)
}

// ============================================================================
// Helpers
// ============================================================================

fn with_profile<R>(store: AppStore, id: Uuid, f: impl FnOnce(&NetworkConfig) -> R) -> Option<R> {
    store
        .profiles
        .with(|list| list.iter().find(|p| p.instance_id == id).map(f))
}

fn profile_label_for(store: AppStore, id: Uuid) -> String {
    with_profile(store, id, |p| p.label().to_string()).unwrap_or_default()
}

fn remote_peer_count(store: AppStore, id: Uuid) -> usize {
    store
        .running_info(id)
        .map(|i| {
            i.peers
                .iter()
                .filter(|p| p.route_kind != RouteKind::Local)
                .count()
        })
        .unwrap_or(0)
}

fn resolve_raw_ipv4_untracked(store: AppStore, id: Uuid) -> Option<String> {
    store
        .runtime_infos
        .with_untracked(|m| m.get(&id).and_then(|i| i.node_info.virtual_ipv4.clone()))
        .or_else(|| {
            store.profiles.with_untracked(|list| {
                list.iter()
                    .find(|p| p.instance_id == id)
                    .and_then(|p| p.ipv4.clone())
            })
        })
}

fn resolve_display_ipv4(store: AppStore, id: Uuid) -> String {
    let masked = store.is_privacy_masked();
    store
        .running_info(id)
        .and_then(|i| i.node_info.virtual_ipv4)
        .or_else(|| with_profile(store, id, |p| p.ipv4.clone()).flatten())
        .map(|ip| mask_ip(&ip, masked))
        .unwrap_or_else(|| store.t("hero.dhcp_auto").to_string())
}

fn resolve_display_ipv6(store: AppStore, id: Uuid) -> String {
    let masked = store.is_privacy_masked();
    store
        .running_info(id)
        .and_then(|i| i.node_info.virtual_ipv6)
        .or_else(|| with_profile(store, id, |p| p.ipv6.clone()).flatten())
        .map(|ip| mask_ip(&ip, masked))
        .unwrap_or_else(|| "—".to_string())
}

fn resolve_core_version(store: AppStore, id: Uuid) -> String {
    store
        .running_info(id)
        .map(|i| i.node_info.version)
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| format!("v{}", easytier_gui_core::EASYTIER_COMPAT_VERSION))
}

fn build_ready_summary_items(
    profile: &NetworkConfig,
    masked: bool,
    is_zh: bool,
) -> Vec<(String, String, bool)> {
    let ip_val = if matches!(profile.dhcp, DhcpMode::Enabled) && profile.ipv4.is_none() {
        if is_zh { "自动 DHCP".into() } else { "Auto DHCP".into() }
    } else {
        profile
            .ipv4
            .as_deref()
            .map(|ip| mask_ip(ip, masked))
            .unwrap_or_else(|| if is_zh { "自动 DHCP".into() } else { "Auto DHCP".into() })
    };

    let peers_val = if profile.peers.is_empty() {
        if is_zh { "独立等待".into() } else { "Standalone".into() }
    } else if is_zh {
        format!("{} 个节点", profile.peers.len())
    } else {
        format!("{} peers", profile.peers.len())
    };

    let crypto_val = if profile.flags.enable_encryption {
        format!(
            "{} · {}",
            profile.flags.encryption_algorithm.display_name(),
            profile.flags.data_compress_algo.as_toml_str().to_uppercase()
        )
    } else if is_zh {
        "未加密".into()
    } else {
        "Unencrypted".into()
    };

    let route_val = if !profile.proxy_networks.is_empty() && profile.flags.latency_first {
        if is_zh {
            format!("延迟优先 · {} 子网", profile.proxy_networks.len())
        } else {
            format!("Latency-First · {} subnets", profile.proxy_networks.len())
        }
    } else if !profile.proxy_networks.is_empty() {
        if is_zh {
            format!("子网代理 {} 条", profile.proxy_networks.len())
        } else {
            format!("{} subnet proxies", profile.proxy_networks.len())
        }
    } else if profile.flags.latency_first {
        if is_zh { "延迟优先".into() } else { "Latency-First".into() }
    } else if profile.flags.enable_exit_node {
        if is_zh { "出口节点".into() } else { "Exit Node".into() }
    } else if is_zh {
        "标准路由".into()
    } else {
        "Standard".into()
    };

    vec![
        (
            if is_zh { "虚拟 IP".into() } else { "Virtual IP".into() },
            ip_val,
            true,
        ),
        (
            if is_zh { "初始节点".into() } else { "Bootstrap".into() },
            peers_val,
            false,
        ),
        (
            if is_zh { "加密与压缩".into() } else { "Encryption".into() },
            crypto_val,
            true,
        ),
        (
            if is_zh { "路由策略".into() } else { "Routing".into() },
            route_val,
            false,
        ),
    ]
}

fn build_hero_menu_actions_by_id(
    store: AppStore,
    id: Uuid,
    pinned: bool,
    is_ro: bool,
    is_phone: bool,
) -> Vec<MenuAction> {
    let pin_label = if pinned {
        store.t_untracked("action.unpin")
    } else {
        store.t_untracked("action.pin")
    };
    vec![
        MenuAction::new(store.t_untracked("action.edit_config"), move || {
            store.open_editor(id, is_phone);
        })
        .icon(Icon::Edit),
        MenuAction::new(store.t_untracked("action.rename"), move || {
            store.open_modal(ModalKind::RenameProfile { id });
        })
        .icon(Icon::Edit)
        .disabled(is_ro),
        MenuAction::new(pin_label, move || {
            store.toggle_pin_profile(id);
        })
        .icon(Icon::Pin),
        MenuAction::new(store.t_untracked("action.share_qr"), move || {
            store.open_share_modal(id);
        })
        .icon(Icon::QrCode),
        MenuAction::new(store.t_untracked("action.vpn_portal"), move || {
            store.peers_sub_tab.set(PeersSubTab::VpnPortal);
            store.navigate_tab(NavTab::Peers);
        })
        .icon(Icon::Key),
        MenuAction::new(store.t_untracked("action.duplicate"), move || {
            store.duplicate_profile(id);
        })
        .icon(Icon::Copy),
        MenuAction::new(store.t_untracked("action.delete"), move || {
            store.open_modal(ModalKind::DeleteConfirm { instance_id: id });
        })
        .icon(Icon::Trash)
        .destructive(true)
        .disabled(is_ro)
        .separator_before(),
    ]
}

pub(crate) fn build_hero_menu_actions(
    store: AppStore,
    profile: &NetworkConfig,
    is_phone: bool,
) -> Vec<MenuAction> {
    build_hero_menu_actions_by_id(
        store,
        profile.instance_id,
        profile.pinned,
        profile.permission.is_read_only(),
        is_phone,
    )
}

fn build_contextual_banner(
    store: AppStore,
    id: Uuid,
    st: &ConnectionState,
    is_zh: bool,
) -> Option<View> {
    match st {
        ConnectionState::Error(err) => {
            let msg = if is_zh {
                err.message_zh.clone()
            } else {
                err.message_en.clone()
            };
            Some(alert_banner(
                Tone::Error,
                SharedString::from(msg),
                Some(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(app_button(
                            ButtonKind::Default,
                            ButtonSize::Xs,
                            SharedString::from(store.t_untracked("action.retry")),
                            move || store.connect_network(id),
                        ))
                        .child(app_button(
                            ButtonKind::Ghost,
                            ButtonSize::Xs,
                            SharedString::from(store.t_untracked("action.view_logs")),
                            move || store.jump_to_error_logs(Some(id)),
                        ))
                        .into_element(),
                ),
            ))
        }
        ConnectionState::Connected {
            health: HealthState::Stale { silent_secs },
        } => Some(alert_banner(
            Tone::Warn,
            SharedString::from(if is_zh {
                format!("状态心跳已超过 {silent_secs} 秒未更新，建议软重连恢复。")
            } else {
                format!("Telemetry heartbeat stale for {silent_secs}s — soft reconnect recommended.")
            }),
            Some(
                app_button(
                    ButtonKind::Default,
                    ButtonSize::Xs,
                    SharedString::from(store.t_untracked("action.soft_reconnect")),
                    move || store.soft_reconnect(id),
                )
                .into_element(),
            ),
        )),
        _ => None,
    }
}

pub(crate) fn state_tone(state: &ConnectionState) -> Tone {
    match state {
        ConnectionState::Connected {
            health: HealthState::Healthy,
        } => Tone::Connected,
        ConnectionState::Connected { .. } => Tone::Relay,
        ConnectionState::Authorizing
        | ConnectionState::Connecting
        | ConnectionState::Disconnecting => Tone::Info,
        ConnectionState::Error(_) => Tone::Error,
        ConnectionState::Disconnected => Tone::Neutral,
    }
}

pub(crate) fn route_badge_meta(kind: RouteKind, is_zh: bool) -> (String, Tone) {
    match kind {
        RouteKind::Local => (
            if is_zh { "本机".into() } else { "Local".into() },
            Tone::Neutral,
        ),
        RouteKind::P2p => ("P2P".into(), Tone::Connected),
        RouteKind::Relay { hops } => (
            if is_zh {
                format!("中继({hops})")
            } else {
                format!("Relay({hops})")
            },
            Tone::Relay,
        ),
        RouteKind::Server => ("Server".into(), Tone::Info),
        RouteKind::Overlay { .. } => ("Overlay".into(), Tone::Info),
    }
}

fn build_profile_subtitle(
    profile: &NetworkConfig,
    info: Option<&RunningInstanceInfo>,
    masked: bool,
    is_zh: bool,
) -> String {
    let ip_part = info
        .and_then(|i| i.node_info.virtual_ipv4.as_deref())
        .or(profile.ipv4.as_deref())
        .map(|s| mask_ip(s, masked))
        .unwrap_or_else(|| "DHCP".to_string());
    if let Some(inf) = info {
        let count = inf
            .peers
            .iter()
            .filter(|p| p.route_kind != RouteKind::Local)
            .count();
        if is_zh {
            format!("{ip_part} · {count} 节点")
        } else {
            format!("{ip_part} · {count} peers")
        }
    } else if profile.permission.is_read_only() {
        if is_zh {
            format!("{ip_part} · 只读配置")
        } else {
            format!("{ip_part} · Read-Only")
        }
    } else if profile.flags.latency_first {
        if is_zh {
            format!("{ip_part} · 延迟优先")
        } else {
            format!("{ip_part} · Latency-First")
        }
    } else {
        ip_part
    }
}

/// Renders the active VPN Coexistence (`no_tun` + SOCKS5) summary and one-tap Clash / sing-box
/// rule copy controls inside Connection Details across Phone, Pad, and Desktop.
fn render_coexistence_details_card(store: AppStore, id: Uuid, is_phone: bool) -> View {
    let socks_label = move || {
        with_profile(store, id, |p| {
            p.socks5_proxy
                .clone()
                .unwrap_or_else(|| "—".to_string())
        })
        .unwrap_or_else(|| "—".to_string())
    };
    let mode_label = move || {
        let is_zh = store.language() == Language::ZhCn;
        let coexist = with_profile(store, id, is_vpn_coexistence_mode).unwrap_or(false);
        SharedString::from(if coexist {
            if is_zh {
                "无 TUN + SOCKS5 共存"
            } else {
                "No-TUN + SOCKS5 Coexistence"
            }
        } else if is_zh {
            "无虚拟网卡 (no_tun)"
        } else {
            "No-TUN Userspace"
        })
    };

    let clash_btn = app_button_icon(
        ButtonKind::Default,
        ButtonSize::Sm,
        Icon::Copy,
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "复制 Clash 规则"
            } else {
                "Copy Clash Rules"
            })
        },
        move || {
            if let Some(cfg) = store.profile_by_id(id) {
                store.copy_coexistence_clash_rules(&cfg);
            }
        },
    )
    .test_id("details-copy-clash-rules");

    let singbox_btn = app_button_icon(
        ButtonKind::Default,
        ButtonSize::Sm,
        Icon::Copy,
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "复制 sing-box 规则"
            } else {
                "Copy sing-box Rules"
            })
        },
        move || {
            if let Some(cfg) = store.profile_by_id(id) {
                store.copy_coexistence_singbox_rules(&cfg);
            }
        },
    )
    .test_id("details-copy-singbox-rules");

    let buttons_row = if is_phone {
        view()
            .w_full()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(clash_btn.flex_1().min_w(px(0.0)))
            .child(singbox_btn.flex_1().min_w(px(0.0)))
    } else {
        view()
            .w_full()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .child(clash_btn)
            .child(singbox_btn)
    };

    let body = view()
        .test_id("coexistence-details-card")
        .w_full()
        .p(px(if is_phone { 14.0 } else { 10.0 }))
        .rounded(px(if is_phone {
            radius::MOBILE_CARD
        } else {
            radius::INSET
        }))
        .bg(if is_phone {
            theme::mobile_card
        } else {
            theme::surface_inset
        })
        .gap(px(8.0))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    text(move || {
                        if store.language() == Language::ZhCn {
                            "VPN 共存代理"
                        } else {
                            "VPN Coexistence Proxy"
                        }
                    })
                    .text_size(px(font_size::CAPTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::fg),
                )
                .child(status_pill(Tone::Info, mode_label, false)),
        )
        .child(
            text(move || format!("SOCKS5: {}", socks_label()))
                .font_family(mono_font())
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
        )
        .child(buttons_row);

    #[cfg(target_env = "ohos")]
    let body = body
        .child(text(move || if store.language() == Language::ZhCn {
            "授权后重新连接此网络，允许 Paws 使用虚拟网卡并查看节点和路由。仅授权可信网络。"
        } else {
            "Reconnect this network to share its virtual interface, peers and routes with Paws. Only pair trusted networks."
        }).text_size(px(font_size::CAPTION)).text_color(theme::muted_fg))
        .child(view().w_full().flex_row().gap(px(8.0))
            .child(crate::ui::app_button(ButtonKind::Primary, ButtonSize::Sm, move || SharedString::from(
                if store.language() == Language::ZhCn { "授权给 Paws" } else { "Pair with Paws" }
            ), move || store.pair_paws(id, true)).test_id("details-pair-paws").flex_1())
            .child(crate::ui::app_button(ButtonKind::Default, ButtonSize::Sm, move || SharedString::from(
                if store.language() == Language::ZhCn { "撤销授权" } else { "Revoke" }
            ), move || store.pair_paws(id, false)).test_id("details-revoke-paws").flex_1()));


    if is_phone {
        view()
            .w_full()
            .gap(px(6.0))
            .child(section_head(
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "VPN 共存与代理分流"
                    } else {
                        "VPN Coexistence & Proxy Rules"
                    })
                },
                None,
            ))
            .child(body)
    } else {
        view().w_full().pt(px(8.0)).child(body)
    }
}
