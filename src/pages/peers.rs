//! Screen 2 — Peers & Routes (`peers_page`), Peer Detail Inspector (`peer_inspector_panel`),
//! and Phone Pushed Connectors & ACL sub-page (`connectors_acl_page`).
//!
//! v3 C-Side NSH Blueprint:
//! - Desktop: Flush `36pt` integrated toolbar + full-bleed whisper-soft 6-column `DataTable`
//!   (zero card-in-card margins).
//! - Phone: 100% borderless `20pt` `mobile_card` inset lists on `mobile_background`.
//! - Complete Sub-View Empty States & Zero-Match Search Recovery (strictly ZERO orphaned table
//!   headers!): Peers Disconnected / Standalone 0 remote peers w/ local summary bar / Search
//!   0-match w/ `清除筛选条件` / Subnet Routes 0 / WG Portal Disabled & 0 clients / ACL 0 rules.

use easytier_gui_core::{
    ConnectorStatus, Language, OsTunRouteStatus, PeerRoutePair, RouteKind, RunningInstanceInfo,
    TcpProxyTransport, VpnPortalClientState, render_qr_svg,
};
use nsh_base::{ButtonElement, button};
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::pages::networks::route_badge_meta;
use crate::state::{
    AppStore, DiagnosticsSubTab, EditorTab, ModalKind, NavTab, NewImportTab, PeerFilter,
    PeersSubTab, PhoneEditorPage, PhoneRoute,
};
use crate::ui::{
    ButtonKind, ButtonSize, DeviceForm, Icon, SegmentOption, Tone, app_button, app_button_icon,
    app_input, card, empty_state_v3, filter_chip, font_size, format_bytes, format_rate_bps,
    hairline, icon, icon_button, inset_disclosure_row, inset_group, kv_row, loading_spinner,
    mask_ip, meta_chip, mobile_card, mono_font, qr_code_view, radius, segmented_control,
    status_dot, status_pill, theme,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PeerSortKey {
    Latency,
    Rx,
    Hostname,
}

/// Main Peers & Routes screen across Desktop, Pad, and Phone.
pub fn peers_page(store: AppStore, form: DeviceForm) -> View {
    let sort_key: Signal<PeerSortKey> = signal(PeerSortKey::Latency);
    let selected_wg_client: Signal<Option<String>> = signal(None);

    let running_profiles = computed(move || -> Vec<(Uuid, String)> {
        store
            .profiles
            .get()
            .into_iter()
            .filter(|p| store.connection_state(p.instance_id).is_connected())
            .map(|p| (p.instance_id, p.label().to_string()))
            .collect()
    });
    let has_multi_running = computed(move || running_profiles.with(|v| v.len() >= 2));

    let seg_options = if form.is_phone() {
        vec![
            SegmentOption::new("peers", move || SharedString::from(store.t("peers.tab.peers"))),
            SegmentOption::new("routes", move || {
                SharedString::from(store.t("peers.tab.routes"))
            }),
            SegmentOption::new("portal", move || {
                SharedString::from(store.t("peers.tab.portal"))
            }),
        ]
    } else {
        vec![
            SegmentOption::new("peers", move || SharedString::from(store.t("peers.tab.peers"))),
            SegmentOption::new("routes", move || {
                SharedString::from(store.t("peers.tab.routes"))
            }),
            SegmentOption::new("portal", move || {
                SharedString::from(store.t("peers.tab.portal"))
            }),
            SegmentOption::new("connectors", move || {
                SharedString::from(store.t("peers.tab.connectors"))
            }),
        ]
    };

    let seg_ctrl = segmented_control(
        seg_options,
        move || {
            SharedString::from(match store.peers_sub_tab.get() {
                PeersSubTab::Peers => "peers",
                PeersSubTab::Routes => "routes",
                PeersSubTab::VpnPortal => "portal",
                PeersSubTab::Connectors => {
                    if form.is_phone() {
                        "peers"
                    } else {
                        "connectors"
                    }
                }
            })
        },
        form.is_phone(),
        move |next| match next.as_str() {
            "peers" => store.peers_sub_tab.set(PeersSubTab::Peers),
            "routes" => store.peers_sub_tab.set(PeersSubTab::Routes),
            "portal" => store.peers_sub_tab.set(PeersSubTab::VpnPortal),
            "connectors" => store.peers_sub_tab.set(PeersSubTab::Connectors),
            _ => {}
        },
    );

    let running_switcher = when(has_multi_running, move || {
        view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .flex_wrap()
            .child(each(
                move || running_profiles.get(),
                |(rid, _)| *rid,
                move |item_sig, _| {
                    let rid = item_sig.with_untracked(|(id, _)| *id);
                    filter_chip(
                        move || SharedString::from(item_sig.with(|(_, lbl)| lbl.clone())),
                        move || store.selected_id.get() == Some(rid),
                        Some(Tone::Connected),
                        move || store.select_profile(rid),
                    )
                },
            ))
    });

    let top_bar_el = if form.is_desktop() {
        view()
            .w_full()
            .flex_shrink_0()
            .child(
                view()
                    .w_full()
                    .min_h(px(40.0))
                    .px_6()
                    .py_1p5()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_3()
                    .child(seg_ctrl)
                    .child(running_switcher),
            )
            .child(hairline())
    } else {
        view()
            .w_full()
            .flex_shrink_0()
            .px(px(form.page_padding_x()))
            .pt(px(if form.is_phone() { 8.0 } else { 16.0 }))
            .pb_3()
            .gap_2p5()
            .child(running_switcher)
            .child(seg_ctrl)
    };

    let body_route = computed(move || {
        (
            store.selected_id.get(),
            store.peers_sub_tab.get(),
            store.language(),
        )
    });

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .bg(move || {
            if form.is_phone() {
                theme::mobile_bg()
            } else {
                theme::transparent()
            }
        })
        .child(top_bar_el)
        .child(
            scroll().flex_1().min_h(px(0.0)).w_full().child(
                view()
                    .w_full()
                    .px(move || {
                        px(
                            if form.is_desktop() && store.peers_sub_tab.get() == PeersSubTab::Peers
                            {
                                0.0
                            } else {
                                form.page_padding_x()
                            },
                        )
                    })
                    .pt(move || {
                        px(if form.is_desktop() {
                            if store.peers_sub_tab.get() == PeersSubTab::Peers {
                                0.0
                            } else {
                                16.0
                            }
                        } else {
                            0.0
                        })
                    })
                    .pb(px(24.0))
                    .child(dynamic(move || {
                        let (selected_id, active_sub, lang) = body_route.get();
                        let is_zh = lang == Language::ZhCn;
                        untracked(move || match selected_id {
                            None => wrap_empty_surface(
                                form,
                                empty_state_v3(
                                    Icon::Network,
                                    SharedString::from(store.t("empty.networks.title")),
                                    SharedString::from(store.t("empty.networks.desc")),
                                    Some(
                                        app_button_icon(
                                            ButtonKind::Primary,
                                            ButtonSize::Md,
                                            Icon::Plus,
                                            SharedString::from(
                                                store.t("empty.networks.cta_desktop"),
                                            ),
                                            move || store.open_new_import_tab(NewImportTab::Blank),
                                        )
                                        .into_element(),
                                    ),
                                    None,
                                    true,
                                ),
                            )
                            .into_element(),
                            Some(id) => match active_sub {
                                PeersSubTab::Peers => {
                                    render_peers_tab(store, form, id, sort_key, is_zh)
                                        .into_element()
                                }
                                PeersSubTab::Routes => {
                                    render_routes_tab(store, form, id, is_zh).into_element()
                                }
                                PeersSubTab::VpnPortal => render_vpn_portal_tab(
                                    store,
                                    form,
                                    id,
                                    selected_wg_client,
                                    is_zh,
                                )
                                .into_element(),
                                PeersSubTab::Connectors => {
                                    render_connectors_acl_reactive(store, form, id, is_zh)
                                        .into_element()
                                }
                            },
                        })
                    })),
            ),
        )
}

/// Phone pushed Connectors & ACL Stats page (`NavStack` sub-page).
pub fn connectors_acl_page(store: AppStore) -> View {
    let route_key = computed(move || (store.selected_id.get(), store.language()));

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
                    .pb(move || px(safe_area().bottom.0 + 24.0))
                    .child(dynamic(move || {
                        let (sel_id, lang) = route_key.get();
                        let is_zh = lang == Language::ZhCn;
                        untracked(move || match sel_id {
                            None => mobile_card()
                                .child(empty_state_v3(
                                    Icon::Layers,
                                    SharedString::from(store.t("empty.peers.stopped")),
                                    SharedString::from(store.t("empty.peers.stopped_desc")),
                                    None,
                                    None,
                                    false,
                                ))
                                .into_element(),
                            Some(id) => {
                                render_connectors_acl_reactive(store, DeviceForm::Phone, id, is_zh)
                                    .into_element()
                            }
                        })
                    })),
            ),
        )
}

/// Complete Peer Detail Inspector Panel (Desktop `380pt` side pane / Pad `360pt` Sheet / Phone pushed `NavPage`).
pub fn peer_inspector_panel(store: AppStore, peer_id: u32) -> View {
    let peer_state = computed(move || {
        let lang = store.language();
        let masked = store.is_privacy_masked();
        let sel = store.selected_id.get();
        let present = sel
            .and_then(|id| store.running_info(id))
            .is_some_and(|i| i.peers.iter().any(|p| p.peer_id == peer_id));
        (sel, lang, masked, present)
    });

    view().flex_1().w_full().min_h(px(0.0)).child(
        scroll().flex_1().w_full().child(dynamic(move || {
            let (sel_id, lang, masked, present) = peer_state.get();
            let is_zh = lang == Language::ZhCn;
            untracked(move || {
                let is_phone = theme::detect_device_form().is_phone();
                let Some(id) = sel_id else {
                    return view().into_element();
                };
                if !present {
                    return empty_state_v3(
                        Icon::Peers,
                        SharedString::from(if is_zh { "节点已离线" } else { "Peer Offline" }),
                        SharedString::from(format!("Peer #{peer_id}")),
                        None,
                        None,
                        false,
                    )
                    .into_element();
                }

                let live_peer = computed(move || {
                    store
                        .running_info(id)
                        .and_then(|i| i.peers.into_iter().find(|p| p.peer_id == peer_id))
                });
                let Some(initial_peer) = live_peer.get_untracked() else {
                    return view().into_element();
                };

                let copied_msg = store.t("toast.copied").to_string();

                let header = view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap_0p5()
                            .child(
                                text(move || {
                                    live_peer
                                        .with(|p| p.as_ref().map(|x| x.hostname.clone()))
                                        .unwrap_or_default()
                                })
                                .number_of_lines(1)
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .child(status_pill(
                                        move || {
                                            live_peer
                                                .with(|p| {
                                                    p.as_ref()
                                                        .map(|x| route_badge_meta(x.route_kind, is_zh).1)
                                                })
                                                .unwrap_or(Tone::Neutral)
                                        },
                                        move || {
                                            SharedString::from(
                                                live_peer
                                                    .with(|p| {
                                                        p.as_ref().map(|x| {
                                                            route_badge_meta(x.route_kind, is_zh).0
                                                        })
                                                    })
                                                    .unwrap_or_default(),
                                            )
                                        },
                                        true,
                                    ))
                                    .child(meta_chip(
                                        SharedString::from(format!("#{}", initial_peer.peer_id)),
                                        true,
                                    )),
                            ),
                    );

                let actions_row = view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Sm,
                        Icon::Copy,
                        SharedString::from(if is_zh { "复制 IP" } else { "Copy IP" }),
                        move || {
                            if let Some(ip) = live_peer
                                .with_untracked(|p| p.as_ref().and_then(|x| x.virtual_ipv4.clone()))
                            {
                                store.copy_text(ip, "copy-peer-ip", copied_msg.clone());
                            }
                        },
                    ))
                    .child(app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Sm,
                        Icon::Activity,
                        SharedString::from(if is_zh { "TCP 探测" } else { "TCP Probe" }),
                        move || {
                            if let Some(host) = live_peer.with_untracked(|p| {
                                p.as_ref()
                                    .and_then(|x| x.virtual_ipv4.as_deref())
                                    .map(|s| s.split('/').next().unwrap_or(s).to_string())
                            }) {
                                store.run_tcp_probe(host, 80);
                            }
                            store.diag_sub_tab.set(DiagnosticsSubTab::Tools);
                            store.navigate_tab(NavTab::Diagnostics);
                        },
                    ))
                    .child(app_button_icon(
                        ButtonKind::Ghost,
                        ButtonSize::Sm,
                        Icon::Terminal,
                        SharedString::from(if is_zh { "筛选日志" } else { "Filter Logs" }),
                        move || {
                            let host = live_peer
                                .with_untracked(|p| p.as_ref().map(|x| x.hostname.clone()))
                                .unwrap_or_default();
                            store.log_search.set(host);
                            store.diag_sub_tab.set(DiagnosticsSubTab::Logs);
                            let f = theme::detect_device_form();
                            store.open_logs_settings(f.is_desktop(), f.is_phone());
                        },
                    ));

                let summary = (if is_phone {
                    mobile_card().p_4().gap_1()
                } else {
                    card().p_3p5().gap_1()
                })
                .child(kv_row(
                    SharedString::from("Virtual IPv4"),
                    move || {
                        SharedString::from(
                            live_peer
                                .with(|p| {
                                    p.as_ref()
                                        .and_then(|x| x.virtual_ipv4.as_deref())
                                        .map(|ip| mask_ip(ip, masked))
                                })
                                .unwrap_or_else(|| "—".into()),
                        )
                    },
                    true,
                ))
                .child(kv_row(
                    SharedString::from("Virtual IPv6"),
                    move || {
                        SharedString::from(
                            live_peer
                                .with(|p| {
                                    p.as_ref()
                                        .and_then(|x| x.virtual_ipv6.as_deref())
                                        .map(|ip| mask_ip(ip, masked))
                                })
                                .unwrap_or_else(|| "—".into()),
                        )
                    },
                    true,
                ))
                .child(kv_row(
                    SharedString::from(if is_zh { "路径延迟" } else { "Path Latency" }),
                    move || {
                        SharedString::from(
                            live_peer
                                .with(|p| p.as_ref().map(|x| format!("{:.1} ms", x.path_latency_ms)))
                                .unwrap_or_default(),
                        )
                    },
                    true,
                ))
                .child(kv_row(
                    SharedString::from(if is_zh { "丢包率" } else { "Packet Loss" }),
                    move || {
                        SharedString::from(
                            live_peer
                                .with(|p| p.as_ref().map(|x| format!("{:.1}%", x.loss_rate)))
                                .unwrap_or_default(),
                        )
                    },
                    true,
                ))
                .child(kv_row(
                    SharedString::from("NAT"),
                    move || {
                        SharedString::from(
                            live_peer
                                .with(|p| p.as_ref().map(|x| x.nat_type.display_name()))
                                .unwrap_or("Unknown"),
                        )
                    },
                    true,
                ))
                .child(kv_row(
                    SharedString::from(if is_zh { "核心版本" } else { "Version" }),
                    move || {
                        SharedString::from(
                            live_peer
                                .with(|p| p.as_ref().map(|x| x.version.clone()))
                                .unwrap_or_default(),
                        )
                    },
                    true,
                ))
                .child(kv_row(
                    SharedString::from(if is_zh { "累计下行 / 上行" } else { "Total RX / TX" }),
                    move || {
                        SharedString::from(
                            live_peer
                                .with(|p| {
                                    p.as_ref().map(|x| {
                                        format!(
                                            "↓ {} · ↑ {}",
                                            format_bytes(x.rx_bytes),
                                            format_bytes(x.tx_bytes)
                                        )
                                    })
                                })
                                .unwrap_or_default(),
                        )
                    },
                    true,
                ));

                let details_tail = dynamic(move || {
                    let Some(peer) = live_peer.get() else {
                        return view().into_element();
                    };
                    untracked(move || {
                        let mut conns_box = if is_phone {
                            mobile_card().p_4().gap_2p5()
                        } else {
                            card().p_3p5().gap_2p5()
                        };
                        conns_box = conns_box.child(
                            text(format!(
                                "{} ({})",
                                if is_zh {
                                    "底层隧道连接"
                                } else {
                                    "Tunnel Connections"
                                },
                                peer.conns.len()
                            ))
                            .text_size(px(font_size::CAPTION))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::fg),
                        );
                        if peer.conns.is_empty() {
                            conns_box = conns_box.child(
                                text(if is_zh {
                                    "通过中继路径转发，无直连底层连接。"
                                } else {
                                    "Routed via relay peer (no direct tunnel socket)."
                                })
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::muted_fg),
                            );
                        } else {
                            for (idx, c) in peer.conns.iter().enumerate() {
                                if idx > 0 {
                                    conns_box = conns_box.child(hairline());
                                }
                                let remote_disp = mask_ip(&c.remote_addr, masked);
                                let mut conn_v = view()
                                    .gap_1()
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(meta_chip(
                                                        SharedString::from(c.protocol.clone()),
                                                        true,
                                                    ))
                                                    .child(
                                                        text(if c.is_client {
                                                            "Outbound"
                                                        } else {
                                                            "Inbound"
                                                        })
                                                        .text_size(px(font_size::MICRO))
                                                        .text_color(theme::muted_fg),
                                                    ),
                                            )
                                            .child(
                                                text(format!(
                                                    "{:.1} ms · {:.1}%",
                                                    c.latency_ms, c.loss_rate
                                                ))
                                                .font_family(mono_font)
                                                .tabular_nums()
                                                .text_size(px(font_size::CAPTION))
                                                .text_color(theme::fg),
                                            ),
                                    )
                                    .child(
                                        text(format!("{} → {}", c.local_addr, remote_disp))
                                            .font_family(mono_font)
                                            .text_size(px(font_size::MICRO))
                                            .text_color(theme::muted_fg),
                                    )
                                    .child(
                                        text(format!(
                                            "↓ {}  ↑ {} · {}",
                                            format_bytes(c.rx_bytes),
                                            format_bytes(c.tx_bytes),
                                            c.secure_auth_label
                                        ))
                                        .font_family(mono_font)
                                        .tabular_nums()
                                        .text_size(px(font_size::MICRO))
                                        .text_color(theme::text_faint),
                                    );

                                if let Some(ref fec) = c.fec
                                    && fec.active
                                {
                                    conn_v = conn_v.child(
                                        text(format!(
                                            "FEC Active · recovered {} pkts · repairs tx {} / rx {}",
                                            fec.recovered, fec.tx_repairs, fec.rx_repairs
                                        ))
                                        .font_family(mono_font)
                                        .text_size(px(font_size::MICRO))
                                        .text_color(theme::status_connected),
                                    );
                                }
                                conns_box = conns_box.child(conn_v);
                            }
                        }

                        let mut tail = view().w_full().gap_3().child(conns_box);
                        if !peer.proxy_cidrs.is_empty() {
                            let mut proxy_box = if is_phone {
                                mobile_card().p_4().gap_2()
                            } else {
                                card().p_3p5().gap_2()
                            };
                            proxy_box = proxy_box.child(
                                text(format!(
                                    "{} ({})",
                                    if is_zh { "广播子网" } else { "Advertised Subnets" },
                                    peer.proxy_cidrs.len()
                                ))
                                .text_size(px(font_size::CAPTION))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg),
                            );
                            for cidr in peer.proxy_cidrs {
                                let c_copy = cidr.clone();
                                let toast_txt = store.t("toast.copied").to_string();
                                proxy_box = proxy_box.child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            text(cidr)
                                                .font_family(mono_font)
                                                .text_size(px(font_size::CAPTION))
                                                .text_color(theme::fg),
                                        )
                                        .child(icon_button(
                                            Icon::Copy,
                                            ButtonKind::Ghost,
                                            true,
                                            SharedString::from("Copy CIDR"),
                                            move || {
                                                store.copy_text(
                                                    c_copy.clone(),
                                                    "copy-cidr",
                                                    toast_txt.clone(),
                                                )
                                            },
                                        )),
                                );
                            }
                            tail = tail.child(proxy_box);
                        }
                        tail.into_element()
                    })
                });

                view()
                    .w_full()
                    .p_4()
                    .pb(move || {
                        px(if is_phone {
                            safe_area().bottom.0 + 24.0
                        } else {
                            16.0
                        })
                    })
                    .gap_3()
                    .child(header)
                    .child(actions_row)
                    .child(summary)
                    .child(details_tail)
                    .into_element()
            })
        })),
    )
}

// ============================================================================
// Tab 1: Peers Table (Desktop Flush) / Pad 2-Col Cards / Phone Borderless List
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PeersTabMode {
    Stopped,
    Connecting,
    Standalone,
    Active,
}

fn render_peers_tab(
    store: AppStore,
    form: DeviceForm,
    id: Uuid,
    sort_key: Signal<PeerSortKey>,
    is_zh: bool,
) -> View {
    let tab_mode = computed(move || {
        let st = store.connection_state(id);
        if st.is_busy() {
            return PeersTabMode::Connecting;
        }
        if !st.is_connected() {
            return PeersTabMode::Stopped;
        }
        let Some(info) = store.running_info(id) else {
            return PeersTabMode::Connecting;
        };
        let has_filter =
            !store.peer_search.get().is_empty() || store.peer_filter.get() != PeerFilter::All;
        let remote_total = info
            .peers
            .iter()
            .filter(|p| p.route_kind != RouteKind::Local)
            .count();
        if remote_total == 0 && !has_filter {
            PeersTabMode::Standalone
        } else {
            PeersTabMode::Active
        }
    });

    view().w_full().child(dynamic(move || {
        let mode = tab_mode.get();
        untracked(move || match mode {
            PeersTabMode::Connecting => {
                let spinner_box = view()
                    .test_id("peers-connecting-spinner")
                    .w_full()
                    .py_8()
                    .px_4()
                    .items_center()
                    .justify_center()
                    .gap_2p5()
                    .child(loading_spinner(22.0, theme::status_info))
                    .child(
                        text(move || {
                            if store.language() == Language::ZhCn {
                                "正在建立隧道并握手对端节点…"
                            } else {
                                "Establishing tunnel & handshaking with peers…"
                            }
                        })
                        .text_size(px(font_size::BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg),
                    )
                    .child(
                        text(move || store.connection_state(id).label(store.language()))
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                    );
                if form.is_desktop() {
                    view()
                        .w_full()
                        .p_6()
                        .child(card().child(spinner_box))
                        .into_element()
                } else {
                    wrap_empty_surface(form, spinner_box).into_element()
                }
            }
            PeersTabMode::Stopped => {
                let empty = empty_state_v3(
                    Icon::Peers,
                    move || SharedString::from(store.t("empty.peers.stopped")),
                    move || SharedString::from(store.t("empty.peers.stopped_desc")),
                    Some(
                        app_button_icon(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            Icon::Play,
                            move || {
                                let net_name = store
                                    .profile_by_id(id)
                                    .map(|p| p.label().to_string())
                                    .unwrap_or_default();
                                SharedString::from(if store.language() == Language::ZhCn {
                                    format!("连接 {net_name}")
                                } else {
                                    format!("Connect {net_name}")
                                })
                            },
                            move || store.connect_network(id),
                        )
                        .into_element(),
                    ),
                    Some(
                        app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            move || SharedString::from(store.t("action.edit_config")),
                            move || store.open_editor(id, form.is_phone()),
                        )
                        .into_element(),
                    ),
                    false,
                );
                if form.is_desktop() {
                    view().w_full().p_6().child(card().child(empty)).into_element()
                } else {
                    wrap_empty_surface(form, empty).into_element()
                }
            }
            PeersTabMode::Standalone => {
                let Some(info) = store.running_info(id) else {
                    return view().into_element();
                };
                let masked = store.is_privacy_masked();
                let has_bootstrap = computed(move || {
                    store
                        .profile_by_id(id)
                        .is_some_and(|p| !p.peers.is_empty())
                });
                let discovery_banner = when(has_bootstrap, move || {
                    view()
                        .test_id("peers-discovery-banner")
                        .w_full()
                        .px_3p5()
                        .py_2p5()
                        .rounded(px(radius::INSET))
                        .bg(theme::status_info_tint)
                        .border_1()
                        .border_color(theme::status_info)
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(loading_spinner(14.0, theme::status_info))
                        .child(
                            text(move || {
                                if store.language() == Language::ZhCn {
                                    "已连接初始节点，正在发现使用相同网络名称与密钥的对端设备…"
                                } else {
                                    "Connected to bootstrap peer — discovering mesh peers with matching credentials…"
                                }
                            })
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(font_size::CAPTION))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::fg),
                        )
                });
                let local_strip = render_local_node_summary_strip(store, &info, form, masked, is_zh);
                let standalone_empty = wrap_empty_surface(
                    form,
                    empty_state_v3(
                        Icon::Peers,
                        move || SharedString::from(store.t("empty.peers.none")),
                        move || SharedString::from(store.t("empty.peers.none_desc")),
                        Some(
                            app_button_icon(
                                ButtonKind::Primary,
                                ButtonSize::Md,
                                Icon::QrCode,
                                move || SharedString::from(store.t("action.share")),
                                move || store.open_share_modal(id),
                            )
                            .into_element(),
                        ),
                        Some(
                            app_button(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("action.edit_bootstrap_peers")),
                                move || {
                                    store.open_editor_on_tab(
                                        id,
                                        EditorTab::Basic,
                                        PhoneEditorPage::Peers,
                                        form.is_phone(),
                                    )
                                },
                            )
                            .into_element(),
                        ),
                        false,
                    ),
                );
                if form.is_desktop() {
                    view()
                        .w_full()
                        .p_6()
                        .gap_4()
                        .child(discovery_banner)
                        .child(local_strip)
                        .child(standalone_empty)
                        .into_element()
                } else {
                    view()
                        .w_full()
                        .gap_4()
                        .child(discovery_banner)
                        .child(local_strip)
                        .child(standalone_empty)
                        .into_element()
                }
            }
            PeersTabMode::Active => {
                // Persistently mounted toolbar: search_input & filter_chips NEVER remount on
                // keystrokes, filter clicks, or 1-second telemetry ticks!
                let chips_row = if form.is_phone() {
                    view().flex_row().items_center().gap_1p5()
                } else {
                    view().flex_row().items_center().flex_wrap().gap_1p5()
                }
                .child(filter_chip(
                    SharedString::from(store.t("peers.filter.all")),
                    move || store.peer_filter.get() == PeerFilter::All,
                    None,
                    move || store.peer_filter.set(PeerFilter::All),
                ))
                .child(filter_chip(
                    SharedString::from(store.t("peers.filter.p2p")),
                    move || store.peer_filter.get() == PeerFilter::P2p,
                    Some(Tone::Connected),
                    move || store.peer_filter.set(PeerFilter::P2p),
                ))
                .child(filter_chip(
                    SharedString::from(store.t("peers.filter.relay")),
                    move || store.peer_filter.get() == PeerFilter::Relay,
                    Some(Tone::Relay),
                    move || store.peer_filter.set(PeerFilter::Relay),
                ))
                .child(filter_chip(
                    SharedString::from(store.t("peers.filter.server")),
                    move || store.peer_filter.get() == PeerFilter::Server,
                    Some(Tone::Info),
                    move || store.peer_filter.set(PeerFilter::Server),
                ))
                .child(filter_chip(
                    SharedString::from(store.t("peers.filter.high_loss")),
                    move || store.peer_filter.get() == PeerFilter::HighLoss,
                    Some(Tone::Error),
                    move || store.peer_filter.set(PeerFilter::HighLoss),
                ));

                let filter_chips: AnyElement = if form.is_phone() {
                    scroll()
                        .horizontal()
                        .scrollbar(false)
                        .w_full()
                        .child(chips_row)
                        .into_element()
                } else {
                    chips_row.into_element()
                };

                let search_input = app_input(
                    move || SharedString::from(store.peer_search.get()),
                    SharedString::from(if is_zh {
                        "搜索主机名、虚拟 IP 或 Peer ID…"
                    } else {
                        "Search hostname, virtual IP, or Peer ID…"
                    }),
                    false,
                    false,
                    move |val| store.peer_search.set(val),
                )
                .test_id("peers-search-input");

                let toolbar = if form.is_desktop() {
                    view()
                        .test_id("peers-flush-toolbar")
                        .w_full()
                        .child(
                            view()
                                .w_full()
                                .min_h(px(40.0))
                                .px_6()
                                .py_1p5()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .flex_wrap()
                                .gap_3()
                                .child(view().w(px(240.0)).child(search_input))
                                .child(filter_chips),
                        )
                        .child(hairline())
                } else {
                    view()
                        .w_full()
                        .gap_2p5()
                        .child(search_input)
                        .child(filter_chips)
                };

                let filtered_peers = computed(move || {
                    let Some(info) = store.running_info(id) else {
                        return Vec::new();
                    };
                    let query = store.peer_search.get().to_ascii_lowercase();
                    let active_filter = store.peer_filter.get();
                    let cur_sort = sort_key.get();
                    let mut list: Vec<PeerRoutePair> = info
                        .peers
                        .into_iter()
                        .filter(|p| match active_filter {
                            PeerFilter::All => true,
                            PeerFilter::P2p => matches!(p.route_kind, RouteKind::P2p),
                            PeerFilter::Relay => matches!(p.route_kind, RouteKind::Relay { .. }),
                            PeerFilter::Server => matches!(p.route_kind, RouteKind::Server),
                            PeerFilter::HighLoss => p.loss_rate > 1.0,
                        })
                        .filter(|p| {
                            query.is_empty()
                                || p.hostname.to_ascii_lowercase().contains(&query)
                                || p.virtual_ipv4
                                    .as_deref()
                                    .unwrap_or("")
                                    .to_ascii_lowercase()
                                    .contains(&query)
                                || p.peer_id.to_string().contains(&query)
                        })
                        .collect();
                    list.sort_by(|a, b| match cur_sort {
                        PeerSortKey::Latency => a
                            .path_latency_ms
                            .partial_cmp(&b.path_latency_ms)
                            .unwrap_or(std::cmp::Ordering::Equal),
                        PeerSortKey::Rx => b.rx_bps.cmp(&a.rx_bps),
                        PeerSortKey::Hostname => a.hostname.cmp(&b.hostname),
                    });
                    list
                });

                let is_empty = computed(move || filtered_peers.with(|v| v.is_empty()));

                let results_area = when(is_empty, move || {
                    untracked(move || {
                        let zero_match = empty_state_v3(
                            Icon::Search,
                            SharedString::from(store.t("empty.peers.no_match")),
                            SharedString::from(if is_zh {
                                "当前搜索关键词或筛选条件下没有符合的对等节点。"
                            } else {
                                "No peers match your current search query or filter."
                            }),
                            Some(
                                app_button(
                                    ButtonKind::Default,
                                    ButtonSize::Md,
                                    SharedString::from(store.t("action.clear_filters")),
                                    move || {
                                        store.peer_search.set(String::new());
                                        store.peer_filter.set(PeerFilter::All);
                                    },
                                )
                                .into_element(),
                            ),
                            None,
                            false,
                        );
                        if form.is_desktop() {
                            view()
                                .test_id("peers-zero-match-empty")
                                .w_full()
                                .p_6()
                                .child(zero_match)
                        } else {
                            wrap_empty_surface(form, zero_match).test_id("peers-zero-match-empty")
                        }
                    })
                })
                .otherwise(move || {
                    untracked(move || match form {
                        DeviceForm::Desktop => {
                            render_desktop_peers_table_keyed(store, filtered_peers, sort_key, is_zh)
                        }
                        DeviceForm::Pad { .. } => {
                            render_pad_peers_cards_keyed(store, filtered_peers, is_zh)
                        }
                        DeviceForm::Phone => {
                            render_phone_peers_list_keyed(store, id, filtered_peers, is_zh)
                        }
                    })
                });

                view()
                    .w_full()
                    .gap(px(if form.is_desktop() { 0.0 } else { 12.0 }))
                    .child(toolbar)
                    .child(results_area)
                    .into_element()
            }
        })
    }))
}

fn render_local_node_summary_strip(
    store: AppStore,
    info: &RunningInstanceInfo,
    form: DeviceForm,
    masked: bool,
    is_zh: bool,
) -> View {
    let ip_raw = info.node_info.virtual_ipv4.clone();
    let ip_disp = ip_raw
        .as_deref()
        .map(|ip| mask_ip(ip, masked))
        .unwrap_or_else(|| "DHCP".into());
    let copied = store.t("toast.copied").to_string();
    let container = if form.is_phone() {
        mobile_card()
    } else {
        card()
    };

    container
        .px_4()
        .py_3()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_2p5()
                .child(status_dot(Tone::Connected, 8.0))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_0p5()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(info.node_info.hostname.clone())
                                        .number_of_lines(1)
                                        .text_size(px(font_size::BODY))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::fg),
                                )
                                .child(status_pill(
                                    Tone::Connected,
                                    SharedString::from(if is_zh {
                                        "本机在线"
                                    } else {
                                        "Local Online"
                                    }),
                                    false,
                                )),
                        )
                        .child(
                            text(format!(
                                "{ip_disp} · {}",
                                info.node_info.udp_nat.display_name()
                            ))
                            .font_family(mono_font)
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                        ),
                ),
        )
        .child(icon_button(
            Icon::Copy,
            ButtonKind::Ghost,
            true,
            SharedString::from("Copy local virtual IP"),
            move || {
                if let Some(ref ip) = ip_raw {
                    store.copy_text(ip.clone(), "copy-local-ip", copied.clone());
                }
            },
        ))
}

/// Desktop full-bleed flush 6-column Peers Table (`34pt` keyed rows, zero 1s-tick row remount).
fn render_desktop_peers_table_keyed(
    store: AppStore,
    peers: Memo<Vec<PeerRoutePair>>,
    sort_key: Signal<PeerSortKey>,
    is_zh: bool,
) -> View {
    let header = view()
        .w_full()
        .h(px(32.0))
        .px_6()
        .bg(theme::surface_inset)
        .flex_row()
        .items_center()
        .gap_3()
        .child(sort_col_header_reactive(
            if is_zh { "主机名" } else { "Hostname" },
            move || sort_key.get() == PeerSortKey::Hostname,
            true,
            0.0,
            move || sort_key.set(PeerSortKey::Hostname),
        ))
        .child(static_col_header(
            if is_zh { "虚拟 IP" } else { "Virtual IP" },
            132.0,
        ))
        .child(static_col_header(
            if is_zh { "路径" } else { "Route" },
            92.0,
        ))
        .child(static_col_header(
            if is_zh { "协议" } else { "Proto" },
            64.0,
        ))
        .child(sort_col_header_reactive(
            if is_zh { "延迟" } else { "Latency" },
            move || sort_key.get() == PeerSortKey::Latency,
            false,
            76.0,
            move || sort_key.set(PeerSortKey::Latency),
        ))
        .child(sort_col_header_reactive(
            if is_zh { "下行" } else { "Download" },
            move || sort_key.get() == PeerSortKey::Rx,
            false,
            92.0,
            move || sort_key.set(PeerSortKey::Rx),
        ));

    view()
        .w_full()
        .child(header)
        .child(hairline())
        .child(each(
            move || peers.get(),
            |p| p.peer_id,
            move |p_sig, idx_sig| {
                let pid = p_sig.with_untracked(|p| p.peer_id);
                let is_sel = computed(move || store.inspector_peer_id.get() == Some(pid));

                view()
                    .w_full()
                    .child(when(
                        move || idx_sig.get() > 0,
                        move || view().px_6().child(hairline()),
                    ))
                    .child(
                        button()
                            .selected(move || is_sel.get())
                            .on_press(move || store.inspector_peer_id.set(Some(pid)))
                            .w_full()
                            .h(px(34.0))
                            .px_6()
                            .bg(move || {
                                if is_sel.get() {
                                    theme::accent()
                                } else {
                                    theme::transparent()
                                }
                            })
                            .hover(|s| s.bg(theme::hover_wash))
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(status_dot(
                                        move || {
                                            p_sig.with(|p| route_badge_meta(p.route_kind, is_zh).1)
                                        },
                                        7.0,
                                    ))
                                    .child(
                                        text(move || p_sig.with(|p| p.hostname.clone()))
                                            .number_of_lines(1)
                                            .text_size(px(font_size::CONTROL))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::fg),
                                    ),
                            )
                            .child(
                                text(move || {
                                    let masked = store.is_privacy_masked();
                                    p_sig.with(|p| {
                                        p.virtual_ipv4
                                            .as_deref()
                                            .map(|s| mask_ip(s, masked))
                                            .unwrap_or_else(|| "—".into())
                                    })
                                })
                                .w(px(132.0))
                                .number_of_lines(1)
                                .font_family(mono_font)
                                .tabular_nums()
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::muted_fg),
                            )
                            .child(view().w(px(92.0)).items_start().child(status_pill(
                                move || p_sig.with(|p| route_badge_meta(p.route_kind, is_zh).1),
                                move || {
                                    SharedString::from(
                                        p_sig.with(|p| route_badge_meta(p.route_kind, is_zh).0),
                                    )
                                },
                                false,
                            )))
                            .child(
                                text(move || p_sig.with(|p| p.protocol.clone()))
                                    .w(px(64.0))
                                    .font_family(mono_font)
                                    .text_size(px(font_size::CAPTION))
                                    .text_color(theme::muted_fg),
                            )
                            .child(
                                text(move || {
                                    p_sig.with(|p| {
                                        if p.route_kind == RouteKind::Local {
                                            "—".into()
                                        } else {
                                            format!("{:.1} ms", p.path_latency_ms)
                                        }
                                    })
                                })
                                .w(px(76.0))
                                .font_family(mono_font)
                                .tabular_nums()
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::fg),
                            )
                            .child(
                                text(move || {
                                    p_sig.with(|p| {
                                        if p.route_kind == RouteKind::Local {
                                            "—".into()
                                        } else {
                                            format_rate_bps(p.rx_bps)
                                        }
                                    })
                                })
                                .w(px(92.0))
                                .font_family(mono_font)
                                .tabular_nums()
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::traffic_rx),
                            ),
                    )
            },
        ))
}

fn render_pad_peers_cards_keyed(
    store: AppStore,
    peers: Memo<Vec<PeerRoutePair>>,
    is_zh: bool,
) -> View {
    let pair_keys = computed(move || {
        peers.with(|list| {
            list.chunks(2)
                .map(|pair| (pair[0].peer_id, pair.get(1).map(|p| p.peer_id)))
                .collect::<Vec<_>>()
        })
    });

    view().w_full().gap_3().child(each(
        move || pair_keys.get(),
        |&(first, second)| (first, second),
        move |pair_sig, _| {
            let (first_id, second_opt) = pair_sig.get_untracked();
            let render_card = move |pid: u32| {
                let selected = computed(move || store.inspector_peer_id.get() == Some(pid));
                let peer_memo = computed(move || {
                    peers.with(|list| list.iter().find(|p| p.peer_id == pid).cloned())
                });

                button()
                    .selected(move || selected.get())
                    .on_press(move || store.inspector_peer_id.set(Some(pid)))
                    .flex_1()
                    .min_w(px(0.0))
                    .rounded(px(radius::CARD))
                    .border_curve(BorderCurve::Continuous)
                    .bg(theme::card)
                    .border_1()
                    .border_color(move || {
                        if selected.get() {
                            theme::primary_border()
                        } else {
                            theme::card_border()
                        }
                    })
                    .p_3p5()
                    .gap_1p5()
                    .hover(|s| s.bg(theme::hover_wash))
                    .child(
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
                                    .gap_1p5()
                                    .child(status_dot(
                                        move || {
                                            peer_memo
                                                .with(|p| {
                                                    p.as_ref().map(|x| {
                                                        route_badge_meta(x.route_kind, is_zh).1
                                                    })
                                                })
                                                .unwrap_or(Tone::Neutral)
                                        },
                                        7.0,
                                    ))
                                    .child(
                                        text(move || {
                                            peer_memo
                                                .with(|p| p.as_ref().map(|x| x.hostname.clone()))
                                                .unwrap_or_default()
                                        })
                                        .number_of_lines(1)
                                        .text_size(px(font_size::BODY))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::fg),
                                    ),
                            )
                            .child(status_pill(
                                move || {
                                    peer_memo
                                        .with(|p| {
                                            p.as_ref()
                                                .map(|x| route_badge_meta(x.route_kind, is_zh).1)
                                        })
                                        .unwrap_or(Tone::Neutral)
                                },
                                move || {
                                    SharedString::from(
                                        peer_memo
                                            .with(|p| {
                                                p.as_ref()
                                                    .map(|x| route_badge_meta(x.route_kind, is_zh).0)
                                            })
                                            .unwrap_or_default(),
                                    )
                                },
                                false,
                            )),
                    )
                    .child(
                        text(move || {
                            let masked = store.is_privacy_masked();
                            peer_memo
                                .with(|p| {
                                    p.as_ref().map(|x| {
                                        let ip = x
                                            .virtual_ipv4
                                            .as_deref()
                                            .map(|s| mask_ip(s, masked))
                                            .unwrap_or_else(|| "—".into());
                                        format!("{ip} · {}", x.protocol)
                                    })
                                })
                                .unwrap_or_default()
                        })
                        .font_family(mono_font)
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::muted_fg),
                    )
                    .child(
                        text(move || {
                            peer_memo
                                .with(|p| {
                                    p.as_ref().map(|x| {
                                        format!(
                                            "{:.1} ms · ↓ {}",
                                            x.path_latency_ms,
                                            format_rate_bps(x.rx_bps)
                                        )
                                    })
                                })
                                .unwrap_or_default()
                        })
                        .font_family(mono_font)
                        .tabular_nums()
                        .text_size(px(font_size::MICRO))
                        .text_color(theme::text_faint),
                    )
            };

            let mut row = view()
                .w_full()
                .flex_row()
                .gap_3()
                .child(render_card(first_id));
            if let Some(sec_id) = second_opt {
                row = row.child(render_card(sec_id));
            } else {
                row = row.child(view().flex_1());
            }
            row
        },
    ))
}

fn render_phone_peers_list_keyed(
    store: AppStore,
    instance_id: Uuid,
    peers: Memo<Vec<PeerRoutePair>>,
    is_zh: bool,
) -> View {
    let list_card = mobile_card().child(each(
        move || peers.get(),
        |p| p.peer_id,
        move |p_sig, idx_sig| {
            let pid = p_sig.with_untracked(|p| p.peer_id);
            view()
                .w_full()
                .child(when(
                    move || idx_sig.get() > 0,
                    move || view().w_full().pl_4().child(hairline()),
                ))
                .child(
                    button()
                        .on_press(move || {
                            store.push_phone_route(PhoneRoute::PeerDetail {
                                instance_id,
                                peer_id: pid,
                            });
                        })
                        .w_full()
                        .min_h(px(56.0))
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
                                        p_sig.with(|p| route_badge_meta(p.route_kind, is_zh).1)
                                    },
                                    8.0,
                                ))
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .gap_0p5()
                                        .child(
                                            text(move || p_sig.with(|p| p.hostname.clone()))
                                                .number_of_lines(1)
                                                .text_size(px(font_size::BODY))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::fg),
                                        )
                                        .child(
                                            text(move || {
                                                let masked = store.is_privacy_masked();
                                                p_sig.with(|p| {
                                                    let (r_lbl, _) =
                                                        route_badge_meta(p.route_kind, is_zh);
                                                    let ip_disp = p
                                                        .virtual_ipv4
                                                        .as_deref()
                                                        .map(|s| mask_ip(s, masked))
                                                        .unwrap_or_else(|| "—".into());
                                                    if p.route_kind == RouteKind::Local {
                                                        format!(
                                                            "{ip_disp} · {}",
                                                            p.nat_type.display_name()
                                                        )
                                                    } else {
                                                        format!(
                                                            "{ip_disp} · {} · {r_lbl}",
                                                            p.protocol
                                                        )
                                                    }
                                                })
                                            })
                                            .number_of_lines(1)
                                            .font_family(mono_font)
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
                                        p_sig.with(|p| {
                                            if p.route_kind == RouteKind::Local {
                                                if is_zh { "本机".into() } else { "Local".into() }
                                            } else {
                                                format!("{:.1} ms", p.path_latency_ms)
                                            }
                                        })
                                    })
                                    .font_family(mono_font)
                                    .tabular_nums()
                                    .text_size(px(font_size::CAPTION))
                                    .text_color(theme::muted_fg),
                                )
                                .child(icon(Icon::ChevronRight, 14.0, theme::text_faint)),
                        ),
                )
        },
    ));

    let extra_group = inset_group(
        Some(SharedString::from(if is_zh {
            "更多网络信息"
        } else {
            "More Network Info"
        })),
        None,
        vec![
            inset_disclosure_row(
                Some(Icon::Shield),
                SharedString::from(store.t("peers.tab.connectors")),
                SharedString::from(if is_zh { "查看" } else { "View" }),
                move || store.push_phone_route(PhoneRoute::ConnectorsAcl(instance_id)),
            )
            .into_element(),
        ],
    );

    view()
        .w_full()
        .gap_4()
        .child(
            view()
                .w_full()
                .gap_1p5()
                .child(crate::ui::section_head(
                    SharedString::from(store.t("hero.online_peers")),
                    None,
                ))
                .child(list_card),
        )
        .child(extra_group)
}

// ============================================================================
// Tab 2: Subnet Routes (CIDR Remapping + Exit Node + OS TUN Status)
// ============================================================================

fn render_routes_tab(store: AppStore, form: DeviceForm, id: Uuid, is_zh: bool) -> View {
    let routes_memo = computed(move || {
        store
            .running_info(id)
            .map(|i| i.subnet_routes)
            .unwrap_or_default()
    });
    let has_routes = computed(move || routes_memo.with(|r| !r.is_empty()));

    view().w_full().child(
        when(has_routes, move || {
            untracked(move || {
                let container = if form.is_phone() {
                    mobile_card()
                } else {
                    card()
                };
                let list_box = container.overflow_hidden().child(each(
                    move || routes_memo.get(),
                    |r| format!("{}|{}|{:?}", r.cidr, r.source_hostname, r.mapped_cidr),
                    move |r_sig, idx_sig| {
                        view()
                            .w_full()
                            .child(when(
                                move || idx_sig.get() > 0,
                                move || view().w_full().pl_4().child(hairline()),
                            ))
                            .child(
                                view()
                                    .w_full()
                                    .px_4()
                                    .py_3()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .gap_0p5()
                                            .child(
                                                text(move || {
                                                    r_sig.with(|r| {
                                                        if let Some(ref mapped) = r.mapped_cidr {
                                                            format!("{} → {}", r.cidr, mapped)
                                                        } else {
                                                            r.cidr.clone()
                                                        }
                                                    })
                                                })
                                                .font_family(mono_font)
                                                .text_size(px(font_size::BODY))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::fg),
                                            )
                                            .child(
                                                text(move || {
                                                    r_sig.with(|r| {
                                                        let dir_badge = if r.is_exit_node {
                                                            if is_zh { "出口节点" } else { "Exit Node" }
                                                        } else if r.is_local_advertised {
                                                            if is_zh { "本机广播" } else { "Advertised" }
                                                        } else if is_zh {
                                                            "远端接收"
                                                        } else {
                                                            "Accepted"
                                                        };
                                                        format!(
                                                            "{} · {} · {:.1} ms{}",
                                                            dir_badge,
                                                            r.source_hostname,
                                                            r.path_latency_ms,
                                                            r.status_reason
                                                                .as_deref()
                                                                .map(|s| format!(" · {s}"))
                                                                .unwrap_or_default()
                                                        )
                                                    })
                                                })
                                                .number_of_lines(2)
                                                .text_size(px(font_size::CAPTION))
                                                .text_color(theme::muted_fg),
                                            ),
                                    )
                                    .child(status_pill(
                                        move || {
                                            r_sig.with(|r| match r.tun_status {
                                                OsTunRouteStatus::Active => Tone::Connected,
                                                OsTunRouteStatus::ManualOverride => Tone::Warn,
                                                OsTunRouteStatus::SkippedConflict => Tone::Error,
                                            })
                                        },
                                        move || {
                                            SharedString::from(r_sig.with(|r| match r.tun_status {
                                                OsTunRouteStatus::Active => {
                                                    if is_zh { "OS TUN 已生效" } else { "TUN Active" }
                                                }
                                                OsTunRouteStatus::ManualOverride => {
                                                    if is_zh {
                                                        "手动路由覆盖"
                                                    } else {
                                                        "Manual Override"
                                                    }
                                                }
                                                OsTunRouteStatus::SkippedConflict => {
                                                    if is_zh { "已跳过/冲突" } else { "Skipped" }
                                                }
                                            }))
                                        },
                                        true,
                                    )),
                            )
                    },
                ));

                view()
                    .w_full()
                    .gap_1p5()
                    .child(crate::ui::section_head(
                        SharedString::from(store.t("peers.tab.routes")),
                        None,
                    ))
                    .child(list_box)
            })
        })
        .otherwise(move || {
            untracked(move || {
                wrap_empty_surface(
                    form,
                    empty_state_v3(
                        Icon::Route,
                        SharedString::from(store.t("empty.routes.none")),
                        SharedString::from(if is_zh {
                            "在配置中添加本地网段以向网络广播，或等待对端宣布子网与出口路由。"
                        } else {
                            "Add local subnets in configuration to advertise, or wait for remote peers to announce routes."
                        }),
                        Some(
                            app_button_icon(
                                ButtonKind::Primary,
                                ButtonSize::Md,
                                Icon::Route,
                                SharedString::from(store.t("empty.routes.cta")),
                                move || {
                                    store.open_editor_on_tab(
                                        id,
                                        EditorTab::Routing,
                                        PhoneEditorPage::Routing,
                                        form.is_phone(),
                                    )
                                },
                            )
                            .into_element(),
                        ),
                        None,
                        false,
                    ),
                )
            })
        }),
    )
}

// ============================================================================
// Tab 3: WireGuard VPN Portal (Up to 64 Clients, Live Endpoint, Override, QR)
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
struct WgClientRowData {
    name: String,
    virtual_ip: String,
    endpoint: Option<String>,
    state: Option<VpnPortalClientState>,
    client_config: Option<String>,
}

fn render_vpn_portal_tab(
    store: AppStore,
    form: DeviceForm,
    id: Uuid,
    selected_wg_client: Signal<Option<String>>,
    is_zh: bool,
) -> View {
    let portal_enabled =
        computed(move || store.profile_by_id(id).is_some_and(|p| p.vpn_portal.enabled));

    view().w_full().child(dynamic(move || {
        let enabled = portal_enabled.get();
        untracked(move || {
            if !enabled {
                return wrap_empty_surface(
                    form,
                    empty_state_v3(
                        Icon::Key,
                        SharedString::from(store.t("empty.portal.disabled")),
                        SharedString::from(store.t("empty.portal.disabled_desc")),
                        Some(
                            app_button_icon(
                                ButtonKind::Primary,
                                ButtonSize::Md,
                                Icon::Key,
                                SharedString::from(store.t("action.enable_vpn_portal")),
                                move || store.enable_vpn_portal(id),
                            )
                            .into_element(),
                        ),
                        Some(
                            app_button(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                SharedString::from(store.t("action.edit_config")),
                                move || {
                                    store.open_editor_on_tab(
                                        id,
                                        EditorTab::ForwardsAcl,
                                        PhoneEditorPage::ForwardsAcl,
                                        form.is_phone(),
                                    )
                                },
                            )
                            .into_element(),
                        ),
                        false,
                    ),
                )
                .into_element();
            }

            let rows_memo = computed(move || -> Vec<WgClientRowData> {
                if let Some(vp) = store.running_info(id).and_then(|i| i.vpn_portal) {
                    vp.clients
                        .into_iter()
                        .map(|c| WgClientRowData {
                            name: c.name,
                            virtual_ip: c.virtual_ip,
                            endpoint: c.endpoint,
                            state: Some(c.state),
                            client_config: Some(c.client_config),
                        })
                        .collect()
                } else if let Some(p) = store.profile_by_id(id) {
                    p.vpn_portal
                        .clients
                        .into_iter()
                        .map(|c| WgClientRowData {
                            name: c.name,
                            virtual_ip: c.virtual_ip,
                            endpoint: None,
                            state: None,
                            client_config: None,
                        })
                        .collect()
                } else {
                    Vec::new()
                }
            });

            let header_container = if form.is_phone() {
                mobile_card()
            } else {
                card()
            };

            // Persistently mounted header card: External Endpoint Override Input NEVER remounts
            // on keystrokes or 1-second telemetry ticks!
            let header_card = header_container
                .p_4()
                .gap_3()
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            view()
                                .gap_0p5()
                                .child(
                                    text(move || {
                                        let count = rows_memo.with(|v| v.len());
                                        format!(
                                            "WireGuard Portal ({count} / {})",
                                            easytier_gui_core::MAX_VPN_PORTAL_CLIENTS
                                        )
                                    })
                                    .text_size(px(font_size::BODY))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::fg),
                                )
                                .child(
                                    text(move || {
                                        let listen = store
                                            .profile_by_id(id)
                                            .map(|p| p.vpn_portal.wireguard_listen)
                                            .unwrap_or_default();
                                        format!("Listen: {listen}")
                                    })
                                    .font_family(mono_font)
                                    .text_size(px(font_size::CAPTION))
                                    .text_color(theme::muted_fg),
                                ),
                        )
                        .child(app_button_icon(
                            ButtonKind::Default,
                            ButtonSize::Sm,
                            Icon::Plus,
                            SharedString::from(store.t("action.add_client")),
                            move || store.open_modal(ModalKind::AddWgClient { instance_id: id }),
                        )),
                )
                .child(
                    view()
                        .w_full()
                        .gap_1()
                        .child(
                            text(if is_zh {
                                "外部连接端点覆写（DDNS / 端口映射）"
                            } else {
                                "External Endpoint Override (DDNS / Port Forward)"
                            })
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                        )
                        .child(
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .profile_by_id(id)
                                            .and_then(|p| p.vpn_portal.external_endpoint_override)
                                            .unwrap_or_default(),
                                    )
                                },
                                SharedString::from("vpn.example.com:22022"),
                                move || {
                                    store
                                        .profile_by_id(id)
                                        .is_some_and(|p| p.permission.is_read_only())
                                },
                                true,
                                move |next| {
                                    store.profiles.update(|list| {
                                        if let Some(p) =
                                            list.iter_mut().find(|p| p.instance_id == id)
                                        {
                                            p.vpn_portal.external_endpoint_override = (!next
                                                .trim()
                                                .is_empty())
                                            .then_some(next.trim().to_string());
                                        }
                                    });
                                },
                            )
                            .test_id("vpn-portal-endpoint-input"),
                        ),
                );

            let has_clients = computed(move || rows_memo.with(|v| !v.is_empty()));
            let list_box = when(has_clients, move || {
                untracked(move || {
                    let container = if form.is_phone() {
                        mobile_card()
                    } else {
                        card()
                    };
                    let rows_list = container.overflow_hidden().child(each(
                        move || rows_memo.get(),
                        |c| c.name.clone(),
                        move |c_sig, idx_sig| {
                            let cname = c_sig.with_untracked(|c| c.name.clone());
                            let cname_sel = cname.clone();
                            let cname_qr = cname.clone();
                            let cname_rm = cname.clone();
                            let is_live = computed(move || c_sig.with(|c| c.state.is_some()));
                            let copied_lbl = store.t("toast.copied").to_string();

                            view()
                                .w_full()
                                .child(when(
                                    move || idx_sig.get() > 0,
                                    move || view().w_full().pl_4().child(hairline()),
                                ))
                                .child(
                                    view()
                                        .w_full()
                                        .px_4()
                                        .py_2p5()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .hover(|s| s.bg(theme::hover_wash))
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .gap_0p5()
                                                .on_press(move || {
                                                    selected_wg_client.set(Some(cname_sel.clone()));
                                                })
                                                .child(
                                                    view()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(
                                                            text(cname.clone())
                                                                .number_of_lines(1)
                                                                .text_size(px(font_size::BODY))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(theme::fg),
                                                        )
                                                        .child(when(is_live, move || {
                                                            status_pill(
                                                                move || {
                                                                    c_sig.with(|c| match c.state {
                                                                        Some(VpnPortalClientState::Online) => Tone::Connected,
                                                                        Some(VpnPortalClientState::Connecting) => Tone::Info,
                                                                        Some(VpnPortalClientState::Error) => Tone::Error,
                                                                        _ => Tone::Neutral,
                                                                    })
                                                                },
                                                                move || {
                                                                    SharedString::from(c_sig.with(|c| match c.state {
                                                                        Some(VpnPortalClientState::Online) => {
                                                                            if is_zh { "在线" } else { "Online" }
                                                                        }
                                                                        Some(VpnPortalClientState::Connecting) => {
                                                                            if is_zh { "连接中" } else { "Connecting" }
                                                                        }
                                                                        Some(VpnPortalClientState::Error) => {
                                                                            if is_zh { "错误" } else { "Error" }
                                                                        }
                                                                        _ => if is_zh { "离线" } else { "Offline" },
                                                                    }))
                                                                },
                                                                true,
                                                            )
                                                        })),
                                                )
                                                .child(
                                                    text(move || {
                                                        let masked = store.is_privacy_masked();
                                                        c_sig.with(|c| {
                                                            let ep = c
                                                                .endpoint
                                                                .as_deref()
                                                                .map(|e| format!(" · {}", mask_ip(e, masked)))
                                                                .unwrap_or_default();
                                                            format!("{}{ep}", mask_ip(&c.virtual_ip, masked))
                                                        })
                                                    })
                                                    .font_family(mono_font)
                                                    .text_size(px(font_size::CAPTION))
                                                    .text_color(theme::muted_fg),
                                                ),
                                        )
                                        .child({
                                            let copied_for_btn = copied_lbl.clone();
                                            let cname_qr_btn = cname_qr.clone();
                                            let cname_rm_btn = cname_rm.clone();
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap_1()
                                                .child(when(is_live, move || {
                                                    let cname_qr_inner = cname_qr_btn.clone();
                                                    let copied_inner = copied_for_btn.clone();
                                                    view()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(icon_button(
                                                            Icon::QrCode,
                                                            ButtonKind::Ghost,
                                                            true,
                                                            SharedString::from("Show QR & .conf"),
                                                            move || {
                                                                store.open_modal(
                                                                    ModalKind::WgClientQr {
                                                                        instance_id: id,
                                                                        client_name: cname_qr_inner
                                                                            .clone(),
                                                                    },
                                                                );
                                                            },
                                                        ))
                                                        .child(icon_button(
                                                            Icon::Copy,
                                                            ButtonKind::Ghost,
                                                            true,
                                                            SharedString::from("Copy .conf"),
                                                            move || {
                                                                if let Some(conf) =
                                                                    c_sig.with_untracked(|c| {
                                                                        c.client_config.clone()
                                                                    })
                                                                {
                                                                    store.copy_text(
                                                                        conf,
                                                                        "copy-wg-conf",
                                                                        copied_inner.clone(),
                                                                    );
                                                                }
                                                            },
                                                        ))
                                                }))
                                                .child(icon_button(
                                                    Icon::Trash,
                                                    ButtonKind::Ghost,
                                                    true,
                                                    SharedString::from("Remove client"),
                                                    move || {
                                                        store.remove_wg_client(
                                                            id,
                                                            cname_rm_btn.clone(),
                                                        );
                                                    },
                                                ))
                                        }),
                                )
                        },
                    ));

                    view()
                        .w_full()
                        .gap_1p5()
                        .child(crate::ui::section_head(
                            SharedString::from(if is_zh {
                                "已配置设备"
                            } else {
                                "Configured Clients"
                            }),
                            None,
                        ))
                        .child(rows_list)
                })
            })
            .otherwise(move || {
                untracked(move || {
                    wrap_empty_surface(
                        form,
                        empty_state_v3(
                            Icon::Smartphone,
                            SharedString::from(store.t("empty.portal.no_clients")),
                            SharedString::from(if is_zh {
                                "为需要接入的设备分配专属虚拟 IP 与密钥，支持导出 .conf 与扫码导入。"
                            } else {
                                "Assign a virtual IP and keypair for a device to export .conf or scan via QR."
                            }),
                            Some(
                                app_button_icon(
                                    ButtonKind::Primary,
                                    ButtonSize::Md,
                                    Icon::Plus,
                                    SharedString::from(store.t("empty.portal.add_first")),
                                    move || {
                                        store.open_modal(ModalKind::AddWgClient { instance_id: id })
                                    },
                                )
                                .into_element(),
                            ),
                            None,
                            false,
                        ),
                    )
                })
            });

            let preview_memo = computed(move || -> Option<(String, String)> {
                let cur_sel = selected_wg_client.get();
                rows_memo.with(|list| {
                    let chosen = cur_sel
                        .as_deref()
                        .and_then(|sel| {
                            list.iter()
                                .find(|c| c.name == sel && c.client_config.is_some())
                        })
                        .or_else(|| list.iter().find(|c| c.client_config.is_some()));
                    chosen.and_then(|c| {
                        c.client_config
                            .as_ref()
                            .map(|cfg| (c.name.clone(), cfg.clone()))
                    })
                })
            });

            let mut out = view().w_full().gap_4().child(header_card).child(list_box);
            if !form.is_phone() {
                out = out.child(dynamic(move || {
                    let Some((name, conf)) = preview_memo.get() else {
                        return view().into_element();
                    };
                    untracked(move || {
                        let Ok(svg_markup) = render_qr_svg(&conf, 180) else {
                            return view().into_element();
                        };
                        let conf_copy = conf.clone();
                        let copied_lbl = store.t("toast.copied").to_string();
                        card()
                            .p_4()
                            .flex_row()
                            .items_center()
                            .gap_5()
                            .child(qr_code_view(
                                SharedString::from(svg_markup),
                                172.0,
                                Some(SharedString::from(name)),
                            ))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap_2()
                                    .child(
                                        text(if is_zh {
                                            "扫码或复制 WireGuard 客户端配置"
                                        } else {
                                            "Scan QR or Copy WireGuard Client Config"
                                        })
                                        .text_size(px(font_size::BODY))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::fg),
                                    )
                                    .child(
                                        text(conf)
                                            .font_family(mono_font)
                                            .text_size(px(font_size::MICRO))
                                            .text_color(theme::muted_fg),
                                    )
                                    .child(app_button_icon(
                                        ButtonKind::Default,
                                        ButtonSize::Sm,
                                        Icon::Copy,
                                        SharedString::from(store.t("action.copy")),
                                        move || {
                                            store.copy_text(
                                                conf_copy.clone(),
                                                "copy-wg-inline",
                                                copied_lbl.clone(),
                                            )
                                        },
                                    )),
                            )
                            .into_element()
                    })
                }));
            }

            out.into_element()
        })
    }))
}

// ============================================================================
// Tab 4: Connectors, Active Proxies & ACL Stats (with `0`-rule Empty State)
// ============================================================================

fn render_connectors_acl_reactive(
    store: AppStore,
    form: DeviceForm,
    id: Uuid,
    is_zh: bool,
) -> View {
    let info_memo = computed(move || store.running_info(id));
    view().w_full().child(dynamic(move || {
        let info = info_memo.get();
        untracked(move || render_connectors_acl_body_from_info(store, form, id, is_zh, info))
    }))
}

fn render_connectors_acl_body_from_info(
    store: AppStore,
    form: DeviceForm,
    id: Uuid,
    is_zh: bool,
    info: Option<RunningInstanceInfo>,
) -> View {
    let Some(info) = info else {
        let net_name = store
            .profile_by_id(id)
            .map(|p| p.label().to_string())
            .unwrap_or_default();
        let connect_lbl = if is_zh {
            format!("连接 {net_name}")
        } else {
            format!("Connect {net_name}")
        };
        return wrap_empty_surface(
            form,
            empty_state_v3(
                Icon::Layers,
                SharedString::from(store.t("empty.peers.stopped")),
                SharedString::from(store.t("empty.peers.stopped_desc")),
                Some(
                    app_button_icon(
                        ButtonKind::Primary,
                        ButtonSize::Md,
                        Icon::Play,
                        SharedString::from(connect_lbl),
                        move || store.connect_network(id),
                    )
                    .into_element(),
                ),
                None,
                false,
            ),
        );
    };

    let conn_rows: Vec<AnyElement> = info
        .connectors
        .into_iter()
        .map(|c| {
            let (lbl, tone) = match c.status {
                ConnectorStatus::Connected => ("CONNECTED", Tone::Connected),
                ConnectorStatus::Connecting => ("CONNECTING", Tone::Info),
                ConnectorStatus::Disconnected => ("DISCONNECTED", Tone::Error),
            };
            view()
                .w_full()
                .px_4()
                .py_2p5()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(c.uri)
                        .flex_1()
                        .min_w(px(0.0))
                        .number_of_lines(1)
                        .font_family(mono_font)
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::fg),
                )
                .child(status_pill(tone, SharedString::from(lbl), true))
                .into_element()
        })
        .collect();

    let proxy_rows: Vec<AnyElement> = info
        .tcp_proxies
        .into_iter()
        .map(|px_entry| {
            let proto = match px_entry.transport {
                TcpProxyTransport::Tcp => "TCP",
                TcpProxyTransport::Kcp => "KCP",
                TcpProxyTransport::Quic => "QUIC",
            };
            view()
                .w_full()
                .px_4()
                .py_2p5()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(format!("{} → {}", px_entry.src, px_entry.dst))
                        .flex_1()
                        .min_w(px(0.0))
                        .number_of_lines(1)
                        .font_family(mono_font)
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::fg),
                )
                .child(meta_chip(SharedString::from(proto), true))
                .into_element()
        })
        .collect();

    let acl = info.acl_stats;
    let acl_header = format!(
        "{} (Allow {} · Drop {} · Conntrack {})",
        if is_zh {
            "ACL 访问策略命中统计"
        } else {
            "ACL Hit Statistics"
        },
        acl.total_allowed_packets,
        acl.total_dropped_packets,
        acl.active_conntrack_entries
    );
    let acl_rows: Vec<AnyElement> = acl
        .rules
        .into_iter()
        .map(|r| {
            let tone = if r.action.eq_ignore_ascii_case("drop") {
                Tone::Error
            } else {
                Tone::Connected
            };
            view()
                .w_full()
                .px_4()
                .py_2p5()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_0p5()
                        .child(
                            text(r.rule_name)
                                .text_size(px(font_size::CONTROL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::fg),
                        )
                        .child(
                            text(r.chain_name)
                                .font_family(mono_font)
                                .text_size(px(font_size::MICRO))
                                .text_color(theme::muted_fg),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(status_pill(tone, SharedString::from(r.action), false))
                        .child(
                            text(format!(
                                "{} pkts · {}",
                                r.packet_count,
                                format_bytes(r.byte_count)
                            ))
                            .font_family(mono_font)
                            .tabular_nums()
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                        ),
                )
                .into_element()
        })
        .collect();

    let mapped_rows: Vec<AnyElement> = info
        .mapped_listeners
        .into_iter()
        .map(|uri| {
            let u_copy = uri.clone();
            let copied = store.t("toast.copied").to_string();
            view()
                .w_full()
                .px_4()
                .py_2p5()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(uri)
                        .flex_1()
                        .min_w(px(0.0))
                        .number_of_lines(1)
                        .font_family(mono_font)
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::fg),
                )
                .child(icon_button(
                    Icon::Copy,
                    ButtonKind::Ghost,
                    true,
                    SharedString::from("Copy mapped listener"),
                    move || store.copy_text(u_copy.clone(), "copy-mapped-listener", copied.clone()),
                ))
                .into_element()
        })
        .collect();

    let mut stack = view().w_full().gap_4();
    if !conn_rows.is_empty() {
        stack = stack.child(inset_group(
            Some(SharedString::from(if is_zh {
                "连接器 (Connectors)"
            } else {
                "Connectors"
            })),
            None,
            conn_rows,
        ));
    }
    if !mapped_rows.is_empty() {
        stack = stack.child(
            view()
                .test_id("mapped-listeners-section")
                .w_full()
                .child(inset_group(
                    Some(SharedString::from(if is_zh {
                        "映射监听地址 (Mapped Listeners)"
                    } else {
                        "Mapped Listeners"
                    })),
                    None,
                    mapped_rows,
                )),
        );
    }
    if !proxy_rows.is_empty() {
        stack = stack.child(inset_group(
            Some(SharedString::from(if is_zh {
                "活跃代理会话 (TCP/KCP/QUIC)"
            } else {
                "Active Proxy Sessions (TCP/KCP/QUIC)"
            })),
            None,
            proxy_rows,
        ));
    }
    if acl_rows.is_empty() {
        stack = stack.child(wrap_empty_surface(
            form,
            empty_state_v3(
                Icon::Shield,
                SharedString::from(store.t("empty.acl.none")),
                SharedString::from(if is_zh {
                    "当前允许所有已认证节点自由互通；可按端口、节点或速率限制配置访问策略。"
                } else {
                    "All authenticated peers can communicate freely; add rules to restrict ports or traffic."
                }),
                Some(
                    app_button_icon(
                        ButtonKind::Primary,
                        ButtonSize::Md,
                        Icon::Shield,
                        SharedString::from(store.t("empty.acl.cta")),
                        move || {
                            store.open_editor_on_tab(
                                id,
                                EditorTab::ForwardsAcl,
                                PhoneEditorPage::ForwardsAcl,
                                form.is_phone(),
                            )
                        },
                    )
                    .into_element(),
                ),
                None,
                false,
            ),
        ));
    } else {
        stack = stack.child(inset_group(
            Some(SharedString::from(acl_header)),
            None,
            acl_rows,
        ));
    }
    stack
}

fn wrap_empty_surface(form: DeviceForm, content: View) -> View {
    if form.is_phone() {
        mobile_card().child(content)
    } else {
        card().child(content)
    }
}

fn sort_col_header_reactive(
    label: &str,
    active: impl IntoReactive<bool>,
    flex: bool,
    width_pt: f32,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let active_rx = active.into_reactive();
    let act_txt = active_rx.clone();
    let act_fg = active_rx;
    let label_str = label.to_string();

    let mut b = button()
        .on_press(on_press)
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            text(move || {
                if act_txt.get() {
                    format!("{label_str} ▾")
                } else {
                    label_str.clone()
                }
            })
            .text_size(px(font_size::MICRO))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(move || {
                if act_fg.get() {
                    theme::fg()
                } else {
                    theme::muted_fg()
                }
            }),
        );
    if flex {
        b = b.flex_1().min_w(px(0.0));
    } else {
        b = b.w(px(width_pt));
    }
    b
}

fn static_col_header(label: &str, width_pt: f32) -> View {
    view().w(px(width_pt)).child(
        text(label.to_string())
            .text_size(px(font_size::MICRO))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::muted_fg),
    )
}
