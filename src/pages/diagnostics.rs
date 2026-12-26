//! Diagnostics & Logs screen across Desktop, Pad, and Phone (`Flow E`).
//!
//! 3 sub-tabs:
//! 1. **Events (`事件流`)**: Humanized 27-variant `EventKind` timeline with click-to-expand JSON.
//! 2. **Live Logs (`运行日志`)**: Searchable, multi-level (`ERROR`/`WARN`/`INFO`/`DEBUG`/`TRACE`),
//!    source-filtered (`Core`/`Tunnel`/`App`) log stream + Pause + Sanitized Diagnostic Bundle Export.
//! 3. **Network Tools (`网络工具`)**: Real async TCP/HTTP/DNS/STUN probes (with HarmonyOS non-ICMP
//!    sandbox banner) + read-only Effective TOML inspector.

use easytier_gui_core::{EventSeverity, LogLevel, LogSource, generate_toml};
use nsh_base::editor as code_editor;
use nsh_core::prelude::*;

use crate::state::{AppStore, DiagnosticsSubTab, ToastKind};
use crate::ui::theme::{self, DeviceForm, Tone, font_size, mono_font, radius, space};
use crate::ui::{
    ButtonKind, ButtonSize, Icon, SegmentOption, alert_banner, app_button, app_button_icon,
    app_input, card, empty_state_v3, filter_chip, hairline, meta_chip, mobile_card, section_head,
    segmented_control, status_dot, status_pill,
};

/// Renders the Diagnostics & Logs screen across Desktop, Pad, and Phone.
/// - Desktop: flush `36pt` integrated toolbar (`1px` bottom hairline) + full-bleed body.
/// - Phone: `mobile_background` canvas + 100% borderless `20pt` `mobile_card` sections.
pub fn diagnostics_page(store: AppStore, form: DeviceForm) -> AnyElement {
    let is_phone = form == DeviceForm::Phone;
    let is_desktop = form == DeviceForm::Desktop;

    let sub_tabs = segmented_control(
        vec![
            SegmentOption::new("events", store.t_untracked("diag.tab.events")),
            SegmentOption::new("logs", store.t_untracked("diag.tab.logs")),
            SegmentOption::new("tools", store.t_untracked("diag.tab.tools")),
        ],
        move || {
            SharedString::from(match store.diag_sub_tab.get() {
                DiagnosticsSubTab::Events => "events",
                DiagnosticsSubTab::Logs => "logs",
                DiagnosticsSubTab::Tools => "tools",
            })
        },
        is_phone,
        move |sel| {
            store.diag_sub_tab.set(match sel.as_ref() {
                "logs" => DiagnosticsSubTab::Logs,
                "tools" => DiagnosticsSubTab::Tools,
                _ => DiagnosticsSubTab::Events,
            });
        },
    );

    if is_desktop {
        let flush_toolbar = view()
            .test_id("diag-flush-toolbar")
            .w_full()
            .min_h(px(36.0))
            .px(px(space::PAGE_DESKTOP))
            .py(px(6.0))
            .border_b_1()
            .border_color(theme::surface_line)
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(sub_tabs)
            .child(when(
                move || store.diag_sub_tab.get() == DiagnosticsSubTab::Logs,
                move || logs_quick_actions(store),
            ));

        return view()
            .flex_1()
            .w_full()
            .h_full()
            .bg(theme::bg)
            .child(flush_toolbar)
            .child(
                scroll()
                    .flex_1()
                    .w_full()
                    .child(
                        view()
                            .w_full()
                            .px(px(space::PAGE_DESKTOP))
                            .py(px(16.0))
                            .pb(px(36.0))
                            .gap(px(space::SECTION_GAP))
                            .child(dynamic(move || {
                                let sub = store.diag_sub_tab.get();
                                untracked(move || match sub {
                                    DiagnosticsSubTab::Events => events_tab(store, form),
                                    DiagnosticsSubTab::Logs => logs_tab(store, form),
                                    DiagnosticsSubTab::Tools => tools_tab(store, form),
                                })
                            })),
                    ),
            )
            .into_element();
    }

    let pad_x = if is_phone {
        space::PAGE_PHONE
    } else {
        space::PAGE_PAD
    };

    scroll()
        .flex_1()
        .w_full()
        .bg(move || if is_phone { theme::mobile_bg() } else { theme::bg() })
        .child(
            view()
                .w_full()
                .px(px(pad_x))
                .py(px(14.0))
                .pb(px(36.0))
                .gap(px(space::SECTION_GAP))
                .child(sub_tabs)
                .child(dynamic(move || {
                    let sub = store.diag_sub_tab.get();
                    untracked(move || match sub {
                        DiagnosticsSubTab::Events => events_tab(store, form),
                        DiagnosticsSubTab::Logs => logs_tab(store, form),
                        DiagnosticsSubTab::Tools => tools_tab(store, form),
                    })
                })),
        )
        .into_element()
}

fn diag_surface(form: DeviceForm) -> View {
    if form == DeviceForm::Phone {
        mobile_card()
    } else {
        card()
    }
}

fn logs_quick_actions(store: AppStore) -> View {
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(app_button_icon(
            ButtonKind::Default,
            ButtonSize::Sm,
            Icon::Pause,
            move || {
                SharedString::from(if store.log_paused.get() {
                    "恢复跟随"
                } else {
                    "暂停"
                })
            },
            move || store.log_paused.update(|p| *p = !*p),
        ))
        .child(when(
            move || os().is_desktop(),
            move || {
                app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Sm,
                    Icon::ExternalLink,
                    move || SharedString::from(store.t("action.open_log_dir")),
                    move || store.open_log_directory(),
                )
                .test_id("diag-open-log-dir")
            },
        ))
        .child(
            app_button_icon(
                ButtonKind::Default,
                ButtonSize::Sm,
                Icon::Copy,
                move || SharedString::from(store.t("action.copy_log_path")),
                move || store.copy_log_path(),
            )
            .test_id("diag-copy-log-path"),
        )
        .child(app_button_icon(
            ButtonKind::Default,
            ButtonSize::Sm,
            Icon::Download,
            move || SharedString::from(store.t("action.export_diag")),
            move || export_diag_bundle(store),
        ))
        .child(app_button_icon(
            ButtonKind::Ghost,
            ButtonSize::Sm,
            Icon::Trash,
            move || SharedString::from(store.t("action.clear_logs")),
            move || store.clear_logs(),
        ))
}

fn export_diag_bundle(store: AppStore) {
    let bundle = store.build_sanitized_diagnostic_bundle();
    if os().is_desktop() {
        store.spawn_app(async move {
            if let Ok(Some(path)) = file_dialog()
                .file_name("easytier-diagnostic-sanitized.txt")
                .filter(FileFilter::new("Text", ["txt", "log"]))
                .save_file()
                .await
                && std::fs::write(&path, &bundle).is_ok()
            {
                store.show_toast(
                    "diag-export",
                    ToastKind::Success,
                    store.t_untracked("toast.diag_exported"),
                );
            }
        });
    } else {
        store.copy_text(
            bundle,
            "diag-export",
            store.t_untracked("toast.diag_exported"),
        );
    }
}

// ============================================================================
// Sub-Tab 1: Humanized Event Stream (Expandable Raw JSON + v3 Empty State)
// ============================================================================

fn events_tab(store: AppStore, form: DeviceForm) -> AnyElement {
    let events_memo = computed(move || {
        let lang = store.language();
        let selected_id = store.selected_id.get();
        let events = selected_id
            .and_then(|id| store.running_info(id))
            .map(|i| i.events)
            .unwrap_or_default();
        let can_connect = selected_id
            .map(|id| !store.connection_state(id).is_active_or_transitioning())
            .unwrap_or(false);
        (lang, selected_id, can_connect, events)
    });

    dynamic(move || {
        let (lang, selected_id, can_connect, events) = events_memo.get();
        untracked(move || {
            if events.is_empty() {
                let primary_cta: Option<AnyElement> = if let Some(id) = selected_id
                    && can_connect
                {
                    Some(
                        app_button(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            "连接当前网络",
                            move || store.connect_network(id),
                        )
                        .into_element(),
                    )
                } else {
                    None
                };
                let secondary_cta: Option<AnyElement> = Some(
                    app_button(
                        ButtonKind::Default,
                        ButtonSize::Md,
                        move || SharedString::from(store.t("action.run_connectivity_test")),
                        move || store.diag_sub_tab.set(DiagnosticsSubTab::Tools),
                    )
                    .into_element(),
                );

                return diag_surface(form)
                    .p(px(24.0))
                    .child(empty_state_v3(
                        Icon::Activity,
                        move || SharedString::from(store.t("empty.events.none")),
                        "连接网络后将按时间线记录隧道建立、节点上下线、DHCP 与路由变更。",
                        primary_cta,
                        secondary_cta,
                        false,
                    ))
                    .into_element();
            }

            let mut list_col = diag_surface(form).p(px(12.0)).gap(px(6.0));
            for ev in events.into_iter().rev() {
                let ev_id = ev.id;
                let tone = match ev.kind.severity() {
                    EventSeverity::Success => Tone::Connected,
                    EventSeverity::Info => Tone::Info,
                    EventSeverity::Warn => Tone::Warn,
                    EventSeverity::Error => Tone::Error,
                };
                let ts = ev.timestamp.format("%H:%M:%S").to_string();
                let summary = ev.kind.humanize(lang);
                let raw_json = ev.raw_json.clone();

                list_col = list_col.child(
                    view()
                        .w_full()
                        .rounded(px(radius::INSET))
                        .bg(theme::surface_inset)
                        .px(px(12.0))
                        .py(px(9.0))
                        .gap(px(6.0))
                        .on_press(move || {
                            store.expanded_event_ids.update(|set| {
                                if !set.remove(&ev_id) {
                                    set.insert(ev_id);
                                }
                            });
                        })
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .child(
                                    view()
                                        .flex_1()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(status_dot(tone, 8.0))
                                        .child(
                                            text(SharedString::from(summary))
                                                .text_size(px(font_size::BODY))
                                                .text_color(theme::fg),
                                        ),
                                )
                                .child(
                                    text(SharedString::from(ts))
                                        .font_family(mono_font())
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::text_faint),
                                ),
                        )
                        .child(when(
                            move || store.expanded_event_ids.get().contains(&ev_id),
                            move || {
                                view()
                                    .w_full()
                                    .p(px(8.0))
                                    .rounded(px(radius::CONTROL))
                                    .bg(theme::card)
                                    .border_1()
                                    .border_color(theme::surface_line)
                                    .child(
                                        text(SharedString::from(raw_json.clone()))
                                            .font_family(mono_font())
                                            .text_size(px(11.5))
                                            .text_color(theme::muted_fg),
                                    )
                            },
                        )),
                );
            }
            list_col.into_element()
        })
    })
    .into_element()
}

// ============================================================================
// Sub-Tab 2: Unified Searchable & Filterable Log Console + Sanitized Export
// ============================================================================

fn logs_tab(store: AppStore, form: DeviceForm) -> AnyElement {
    let is_desktop = form == DeviceForm::Desktop;

    let mut search_row = view()
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(
            app_input(
                move || SharedString::from(store.log_search.get()),
                "搜索日志关键字…",
                false,
                false,
                move |v| store.log_search.set(v),
            )
            .flex_1(),
        );
    if !is_desktop {
        search_row = search_row.child(logs_quick_actions(store));
    }

    let filter_bar = view()
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(level_chip(store, LogLevel::Error, Tone::Error))
        .child(level_chip(store, LogLevel::Warn, Tone::Warn))
        .child(level_chip(store, LogLevel::Info, Tone::Info))
        .child(level_chip(store, LogLevel::Debug, Tone::Neutral))
        .child(level_chip(store, LogLevel::Trace, Tone::Neutral))
        .child(source_chip(store, None, "全部来源"))
        .child(source_chip(store, Some(LogSource::Core), "Core"))
        .child(source_chip(store, Some(LogSource::Tunnel), "Tunnel"))
        .child(source_chip(store, Some(LogSource::App), "App"));

    let toolbar = if is_desktop {
        view()
            .w_full()
            .gap(px(8.0))
            .child(search_row)
            .child(filter_bar)
    } else {
        diag_surface(form)
            .p(px(12.0))
            .gap(px(10.0))
            .child(search_row)
            .child(filter_bar)
    };

    let filtered_logs_memo = computed(move || {
        let entries = store.log_entries.get();
        let total_entries = entries.len();
        let kw = store.log_search.get().trim().to_ascii_lowercase();
        let levels = store.log_levels.get();
        let src = store.log_source.get();
        let inst_filter = store.log_instance_filter.get();

        let filtered: Vec<_> = entries
            .into_iter()
            .filter(|e| levels.is_empty() || levels.contains(&e.level))
            .filter(|e| src.is_none() || src == Some(e.source))
            .filter(|e| {
                inst_filter.is_none() || e.instance_id == inst_filter || e.instance_id.is_none()
            })
            .filter(|e| kw.is_empty() || e.message.to_ascii_lowercase().contains(&kw))
            .rev()
            .take(200)
            .collect();
        (total_entries, filtered)
    });

    let log_list = dynamic(move || {
        let (total_entries, filtered) = filtered_logs_memo.get();
        untracked(move || {
            if total_entries == 0 {
                return diag_surface(form)
                    .p(px(24.0))
                    .child(empty_state_v3(
                        Icon::Terminal,
                        move || SharedString::from(store.t("empty.logs.empty")),
                        "连接网络或运行连通性探测后将实时显示核心与隧道日志。",
                        None,
                        Some(
                            app_button(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("action.run_connectivity_test")),
                                move || store.diag_sub_tab.set(DiagnosticsSubTab::Tools),
                            )
                            .into_element(),
                        ),
                        false,
                    ))
                    .into_element();
            }

            if filtered.is_empty() {
                return diag_surface(form)
                    .p(px(24.0))
                    .child(empty_state_v3(
                        Icon::Search,
                        move || SharedString::from(store.t("empty.logs.none")),
                        "当前搜索词或日志级别筛选未命中任何记录。",
                        Some(
                            app_button(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("action.clear_filters")),
                                move || {
                                    batch(|| {
                                        store.log_search.set(String::new());
                                        store.log_levels.set(LogLevel::ALL_ACTIVE.to_vec());
                                        store.log_source.set(None);
                                        store.log_instance_filter.set(None);
                                    });
                                },
                            )
                            .into_element(),
                        ),
                        None,
                        false,
                    ))
                    .into_element();
            }

            let mut col = diag_surface(form).p(px(10.0)).gap(px(4.0));
            for entry in filtered {
                let tone = match entry.level {
                    LogLevel::Error => Tone::Error,
                    LogLevel::Warn => Tone::Warn,
                    LogLevel::Info => Tone::Info,
                    _ => Tone::Neutral,
                };
                let line = format!(
                    "{} [{}] {}",
                    entry.timestamp.format("%H:%M:%S"),
                    entry.source.as_str(),
                    entry.message
                );
                col = col.child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(radius::CONTROL))
                        .child(status_pill(tone, entry.level.as_str(), false))
                        .child(
                            text(SharedString::from(line))
                                .flex_1()
                                .font_family(mono_font())
                                .text_size(px(12.0))
                                .text_color(theme::fg),
                        ),
                );
            }
            col.into_element()
        })
    });

    view()
        .w_full()
        .gap(px(12.0))
        .child(toolbar)
        .child(log_list)
        .into_element()
}

fn level_chip(store: AppStore, level: LogLevel, tone: Tone) -> impl IntoElement {
    filter_chip(
        level.as_str(),
        move || store.log_levels.get().contains(&level),
        Some(tone),
        move || {
            store.log_levels.update(|list| {
                if let Some(pos) = list.iter().position(|l| *l == level) {
                    list.remove(pos);
                } else {
                    list.push(level);
                }
            });
        },
    )
}

fn source_chip(store: AppStore, source: Option<LogSource>, label: &'static str) -> impl IntoElement {
    filter_chip(
        label,
        move || store.log_source.get() == source,
        None,
        move || store.log_source.set(source),
    )
}

// ============================================================================
// Sub-Tab 3: Real Async Network Probes (TCP / HTTP / DNS / RFC 5389 STUN)
// ============================================================================

fn tools_tab(store: AppStore, form: DeviceForm) -> AnyElement {
    let caps = store.platform_caps();
    let tcp_host = signal("public.easytier.cn".to_string());
    let tcp_port = signal("11010".to_string());
    let http_url = signal("https://connect.rom.miui.com/generate_204".to_string());
    let dns_query = signal("public.easytier.cn".to_string());
    let stun_server = signal("stun.miwifi.com:3478".to_string());

    let effective_toml = move || {
        store
            .selected_id
            .get()
            .and_then(|id| store.running_info(id))
            .map(|i| i.effective_toml)
            .or_else(|| store.selected_profile().map(|p| generate_toml(&p, true)))
            .unwrap_or_else(|| "# 未选中网络配置\n".to_string())
    };

    view()
        .w_full()
        .gap(px(18.0))
        .child(when(
            move || !caps.supports_raw_icmp_ping,
            move || alert_banner(Tone::Info, move || SharedString::from(store.t("notice.ohos_platform_limit")), None),
        ))
        .child(
            view()
                .w_full()
                .gap(px(8.0))
                .child(section_head("TCP 连通性与延迟探测", None))
                .child(
                    diag_surface(form)
                        .p(px(16.0))
                        .gap(px(12.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            app_input(
                                move || SharedString::from(tcp_host.get()),
                                "主机名或 IP",
                                false,
                                true,
                                move |v| tcp_host.set(v),
                            )
                            .flex_1(),
                        )
                        .child(
                            app_input(
                                move || SharedString::from(tcp_port.get()),
                                "端口",
                                false,
                                true,
                                move |v| tcp_port.set(v),
                            )
                            .w(px(96.0)),
                        )
                        .child(app_button(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            move || SharedString::from(store.t("action.run_probe")),
                            move || {
                                let port = tcp_port.get_untracked().trim().parse::<u16>().unwrap_or(11010);
                                store.run_tcp_probe(tcp_host.get_untracked(), port);
                            },
                        )),
                )
                .child(dynamic(move || {
                    let res_opt = store.probe_tcp_result.get();
                    untracked(move || {
                        let Some(res) = res_opt else {
                            return view().into_element();
                        };
                        let msg = if res.reachable {
                            format!(
                                "可达 {} · RTT {:.1} ms ({})",
                                res.target,
                                res.rtt_ms.unwrap_or(0.0),
                                res.resolved_addr.unwrap_or_default()
                            )
                        } else {
                            format!(
                                "不可达 {} · {}",
                                res.target,
                                res.error.unwrap_or_else(|| "connect failed".into())
                            )
                        };
                        alert_banner(
                            if res.reachable { Tone::Connected } else { Tone::Error },
                            SharedString::from(msg),
                            None,
                        )
                        .into_element()
                    })
                })),
                ),
        )
        .child(
            view()
                .test_id("diag-my-public-ip-card")
                .w_full()
                .gap(px(8.0))
                .child(section_head("我的公网 IP (My Public IP)", None))
                .child(
                    diag_surface(form)
                        .p(px(16.0))
                        .gap(px(10.0))
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    text("通过 RFC 5389 STUN 查询当前出口公网地址（支持隐私遮罩）")
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::muted_fg),
                                )
                                .child(
                                    app_button_icon(
                                        ButtonKind::Primary,
                                        ButtonSize::Md,
                                        Icon::Globe,
                                        move || SharedString::from(store.t("action.my_public_ip")),
                                        move || store.query_my_public_ip(),
                                    )
                                    .test_id("diag-my-public-ip-btn"),
                                ),
                        )
                        .child(dynamic(move || {
                            let res_opt = store.my_public_ip_result.get();
                            let masked = store.is_privacy_masked();
                            untracked(move || {
                                let Some(res) = res_opt else {
                                    return view().into_element();
                                };
                                if let Some(ip) = res.ip {
                                    let shown = theme::mask_ip(&ip, masked);
                                    let ip_copy = ip.clone();
                                    let detail = format!(
                                        "{shown} · {} · {:.1} ms",
                                        res.source,
                                        res.rtt_ms.unwrap_or(0.0)
                                    );
                                    alert_banner(
                                        Tone::Connected,
                                        SharedString::from(detail),
                                        Some(
                                            app_button_icon(
                                                ButtonKind::Ghost,
                                                ButtonSize::Xs,
                                                Icon::Copy,
                                                "复制",
                                                move || {
                                                    store.copy_text(
                                                        ip_copy.clone(),
                                                        "copy-pub-ip",
                                                        "已复制公网 IP",
                                                    );
                                                },
                                            )
                                            .into_element(),
                                        ),
                                    )
                                    .into_element()
                                } else {
                                    alert_banner(
                                        Tone::Warn,
                                        SharedString::from(format!(
                                            "公网 IP 查询失败：{}",
                                            res.error.unwrap_or_else(|| "timeout".into())
                                        )),
                                        None,
                                    )
                                    .into_element()
                                }
                            })
                        })),
                ),
        )
        .child(
            view()
                .w_full()
                .gap(px(8.0))
                .child(section_head("HTTP 204 · DNS · UDP STUN (RFC 5389)", None))
                .child(
                    diag_surface(form)
                        .p(px(16.0))
                        .gap(px(12.0))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            app_input(
                                move || SharedString::from(http_url.get()),
                                "https://connect.rom.miui.com/generate_204",
                                false,
                                true,
                                move |v| http_url.set(v),
                            )
                            .flex_1(),
                        )
                        .child(
                            app_button(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("action.http_204_test")),
                                move || {
                                    let target = "https://connect.rom.miui.com/generate_204".to_string();
                                    http_url.set(target.clone());
                                    store.run_http_probe(target);
                                },
                            )
                            .test_id("diag-http-204-btn"),
                        )
                        .child(app_button(
                            ButtonKind::Outline,
                            ButtonSize::Md,
                            "HTTP 探测",
                            move || store.run_http_probe(http_url.get_untracked()),
                        )),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(app_button(
                            ButtonKind::Ghost,
                            ButtonSize::Xs,
                            "MIUI 204",
                            move || {
                                let u = "https://connect.rom.miui.com/generate_204".to_string();
                                http_url.set(u.clone());
                                store.run_http_probe(u);
                            },
                        ))
                        .child(app_button(
                            ButtonKind::Ghost,
                            ButtonSize::Xs,
                            "gstatic 204",
                            move || {
                                let u = "https://connectivitycheck.gstatic.com/generate_204".to_string();
                                http_url.set(u.clone());
                                store.run_http_probe(u);
                            },
                        ))
                        .child(app_button(
                            ButtonKind::Ghost,
                            ButtonSize::Xs,
                            "easytier.cn",
                            move || {
                                let u = "https://easytier.cn".to_string();
                                http_url.set(u.clone());
                                store.run_http_probe(u);
                            },
                        )),
                )
                .child(dynamic(move || {
                    let res_opt = store.probe_http_result.get();
                    untracked(move || {
                        let Some(res) = res_opt else {
                            return view().into_element();
                        };
                        let msg = if res.reachable {
                            format!(
                                "HTTP {} · {:.1} ms",
                                res.status_code.unwrap_or(200),
                                res.rtt_ms.unwrap_or(0.0)
                            )
                        } else {
                            res.error.unwrap_or_else(|| "HTTP failed".into())
                        };
                        meta_chip(msg, true).into_element()
                    })
                }))
                .child(hairline())
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            app_input(
                                move || SharedString::from(dns_query.get()),
                                "域名或 <主机名>.et.net",
                                false,
                                true,
                                move |v| dns_query.set(v),
                            )
                            .flex_1(),
                        )
                        .child(app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            "DNS 解析",
                            move || store.run_dns_probe(dns_query.get_untracked()),
                        )),
                )
                .child(dynamic(move || {
                    let res_opt = store.probe_dns_result.get();
                    untracked(move || {
                        let Some(res) = res_opt else {
                            return view().into_element();
                        };
                        let msg = if let Some(err) = res.error {
                            format!("DNS 失败：{err}")
                        } else {
                            format!("{} ({:.1} ms)", res.addresses.join(", "), res.rtt_ms)
                        };
                        meta_chip(msg, true).into_element()
                    })
                }))
                .child(hairline())
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            app_input(
                                move || SharedString::from(stun_server.get()),
                                "stun.miwifi.com:3478",
                                false,
                                true,
                                move |v| stun_server.set(v),
                            )
                            .flex_1(),
                        )
                        .child(app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            "STUN / NAT 探测",
                            move || store.run_stun_probe(stun_server.get_untracked()),
                        )),
                )
                .child(dynamic(move || {
                    let res_opt = store.probe_stun_result.get();
                    untracked(move || {
                        let Some(res) = res_opt else {
                            return view().into_element();
                        };
                        let msg = if res.success {
                            format!(
                                "公网映射地址：{} · {:.1} ms",
                                res.mapped_addr.unwrap_or_default(),
                                res.rtt_ms.unwrap_or(0.0)
                            )
                        } else {
                            format!("STUN 失败：{}", res.error.unwrap_or_default())
                        };
                        alert_banner(
                            if res.success { Tone::Connected } else { Tone::Warn },
                            SharedString::from(msg),
                            None,
                        )
                        .into_element()
                    })
                })),
                ),
        )
        .child(
            view()
                .w_full()
                .gap(px(8.0))
                .child(section_head(
                    "生效 TOML（只读脱敏视图）",
                    Some(
                        app_button_icon(
                            ButtonKind::Default,
                            ButtonSize::Sm,
                            Icon::Copy,
                            "复制",
                            move || {
                                store.copy_text(
                                    effective_toml(),
                                    "copy-eff-toml",
                                    "已复制脱敏生效配置",
                                );
                            },
                        )
                        .into_element(),
                    ),
                ))
                .child(
                    diag_surface(form)
                        .p(px(12.0))
                        .child(
                            view()
                                .w_full()
                                .h(px(260.0))
                                .rounded(px(radius::INSET))
                                .border_1()
                                .border_color(theme::card_border)
                                .overflow_hidden()
                                .child(
                                    code_editor()
                                        .value(move || Some(SharedString::from(effective_toml())))
                                        .language(Some(SharedString::from("toml")))
                                        .read_only(true)
                                        .line_numbers(true)
                                        .font_size(px(12.0))
                                        .line_height(px(18.0))
                                        .w_full()
                                        .h_full(),
                                ),
                        ),
                ),
        )
        .into_element()
}
