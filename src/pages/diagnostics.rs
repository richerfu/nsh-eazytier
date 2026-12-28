//! Screen 3 — Network Tools (`diagnostics_page`, Tab 3 `工具` / `网络工具`)
//! AND Shared Live Logs & Events Panel (`logs_and_events_panel`, hosted under `设置 -> 日志与诊断`).
//!
//! - **`diagnostics_page` (Primary Tab 3 `工具`)**:
//!   - Pure Network Tools workspace: TCP Connectivity & RTT Probe, My Public IP (RFC 5389 STUN w/
//!     Privacy Vault masking), HTTP 204 / DNS / UDP STUN NAT Probe, and Read-Only Redacted Effective
//!     TOML Inspector.
//!   - Unmistakable animated [`app_button_loading`] spinners + live progress indicators on every
//!     async probe (`tcp_probe_loading`, `public_ip_loading`, `http_probe_loading`,
//!     `dns_probe_loading`, `stun_probe_loading`).
//!   - Clean `"查看运行日志 ›"` ghost shortcut routing directly to `设置 -> 日志与诊断` via
//!     [`AppStore::open_logs_settings`].
//! - **`logs_and_events_panel` (`设置 -> 日志与诊断` / Phone `运行日志与事件`)**:
//!   - Searchable, multi-level (`ERROR`/`WARN`/`INFO`/`DEBUG`/`TRACE`), source-filtered
//!     (`Core`/`Tunnel`/`App`) live log stream + Pause/Resume + Open Log Dir + Copy Path +
//!     Sanitized Diagnostic Bundle Export + Clear, paired with the humanized 27-variant expandable
//!     JSON Event Timeline (`each(...)` fine-grained reactive rows, zero snapshot freezes).

use easytier_gui_core::{EventSeverity, Language, LogLevel, LogSource, generate_toml};
use nsh_base::{ButtonElement, button, editor as code_editor};
use nsh_core::prelude::*;

use crate::state::{AppStore, DiagnosticsSubTab, NavTab, ToastKind};
use crate::ui::theme::{self, DeviceForm, Tone, font_size, mono_font, radius, space};
use crate::ui::{
    ButtonKind, ButtonSize, Icon, SegmentOption, alert_banner, app_button, app_button_icon,
    app_button_loading, app_input, card, empty_state_v3, filter_chip, hairline, icon_reactive,
    inset_panel, loading_spinner, meta_chip, mobile_card, motion, section_head, segmented_control,
    status_dot, status_pill,
};

/// Renders Tab 3 (`工具` / `网络工具`): pure Network Tools workspace across Desktop, Pad, and Phone.
pub fn diagnostics_page(store: AppStore, form: DeviceForm) -> AnyElement {
    let is_phone = form == DeviceForm::Phone;
    let is_desktop = form == DeviceForm::Desktop;

    let open_logs_btn = app_button(
        ButtonKind::Ghost,
        ButtonSize::Sm,
        move || SharedString::from(store.t("action.view_logs_more")),
        move || {
            store.diag_sub_tab.set(DiagnosticsSubTab::Logs);
            store.open_logs_settings(is_desktop, is_phone);
        },
    )
    .test_id("diag-view-logs-btn");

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
            .child(
                text(move || {
                    if store.language() == Language::ZhCn {
                        "连通性探测、RFC 5389 STUN 公网映射检测与生效配置检查"
                    } else {
                        "Connectivity probes, RFC 5389 STUN NAT check, and effective TOML inspector"
                    }
                })
                .number_of_lines(1)
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
            )
            .child(open_logs_btn);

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
                            .child(tools_tab(store, form)),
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
                .pt(px(if is_phone { 8.0 } else { 14.0 }))
                .pb(px(if is_phone { 24.0 } else { 36.0 }))
                .gap(px(space::SECTION_GAP))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(move || {
                                if store.language() == Language::ZhCn {
                                    "网络连通性与 NAT 检测"
                                } else {
                                    "Connectivity & NAT Diagnostics"
                                }
                            })
                            .number_of_lines(1)
                            .text_size(px(font_size::CAPTION))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::muted_fg),
                        )
                        .child(open_logs_btn),
                )
                .child(tools_tab(store, form)),
        )
        .into_element()
}

/// Shared Live Logs & Event Stream panel hosted inside `设置 -> 日志与诊断` (Desktop Preferences,
/// Pad Settings, and Phone `运行日志与事件` Level-2 sub-page).
///
/// - On **Phone**: stacks bounded `运行日志` and `事件流` sections cleanly with live recording status
///   pills (zero `segmented_control` tabs anywhere in Phone Settings L1 or L2!).
/// - On **Desktop / Pad**: clean 2-row header (`运行日志` / `事件流` switcher + live status pill on
///   Row 1, dedicated wrapping action toolbar on Row 2) so tabs and buttons never crowd or clip.
pub fn logs_and_events_panel(store: AppStore, form: DeviceForm) -> View {
    let is_phone = form == DeviceForm::Phone;

    if is_phone {
        return view()
            .test_id("settings-logs-events-panel")
            .w_full()
            .gap(px(18.0))
            .child(
                view()
                    .w_full()
                    .gap(px(8.0))
                    .child(section_head(
                        move || SharedString::from(store.t("diag.tab.logs")),
                        Some(log_recording_status_pill(store).into_element()),
                    ))
                    .child(logs_tab(store, form)),
            )
            .child(
                view()
                    .w_full()
                    .gap(px(8.0))
                    .child(section_head(
                        move || SharedString::from(store.t("diag.tab.events")),
                        Some(events_count_pill(store).into_element()),
                    ))
                    .child(events_tab(store, form)),
            );
    }

    let switcher = segmented_control(
        vec![
            SegmentOption::new("logs", move || SharedString::from(store.t("diag.tab.logs"))),
            SegmentOption::new("events", move || {
                SharedString::from(store.t("diag.tab.events"))
            }),
        ],
        move || {
            SharedString::from(match store.diag_sub_tab.get() {
                DiagnosticsSubTab::Events => "events",
                _ => "logs",
            })
        },
        false,
        move |sel| {
            store.diag_sub_tab.set(if sel.as_ref() == "events" {
                DiagnosticsSubTab::Events
            } else {
                DiagnosticsSubTab::Logs
            });
        },
    )
    .test_id("settings-logs-switcher");

    let header_status = when(
        move || store.diag_sub_tab.get() == DiagnosticsSubTab::Events,
        move || events_count_pill(store),
    )
    .otherwise(move || log_recording_status_pill(store));

    view()
        .test_id("settings-logs-events-panel")
        .w_full()
        .gap(px(12.0))
        .child(
            view()
                .w_full()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(switcher)
                .child(header_status),
        )
        .child(when(
            move || store.diag_sub_tab.get() != DiagnosticsSubTab::Events,
            move || logs_quick_actions(store),
        ))
        .child(
            when(
                move || store.diag_sub_tab.get() == DiagnosticsSubTab::Events,
                move || events_tab(store, form),
            )
            .otherwise(move || logs_tab(store, form)),
        )
}

fn diag_surface(form: DeviceForm) -> View {
    if form == DeviceForm::Phone {
        mobile_card()
    } else {
        card().overflow_hidden()
    }
}

fn log_recording_status_pill(store: AppStore) -> View {
    status_pill(
        move || {
            if store.log_paused.get() {
                Tone::Warn
            } else {
                Tone::Connected
            }
        },
        move || {
            let is_zh = store.language() == Language::ZhCn;
            if store.log_paused.get() {
                let pending = store.log_paused_pending.get();
                SharedString::from(if pending > 0 {
                    if is_zh {
                        format!("已暂停 · +{pending}")
                    } else {
                        format!("Paused · +{pending}")
                    }
                } else if is_zh {
                    "已暂停".to_string()
                } else {
                    "Paused".to_string()
                })
            } else {
                SharedString::from(if is_zh { "记录中" } else { "Recording" })
            }
        },
        true,
    )
    .test_id("logs-recording-status")
}

fn events_count_pill(store: AppStore) -> View {
    status_pill(
        Tone::Neutral,
        move || {
            let count = store
                .selected_id
                .get()
                .and_then(|id| store.running_info(id))
                .map(|i| i.events.len())
                .unwrap_or(0);
            let is_zh = store.language() == Language::ZhCn;
            SharedString::from(if is_zh {
                format!("{count} 条事件")
            } else {
                format!("{count} events")
            })
        },
        false,
    )
    .test_id("events-count-pill")
}

fn log_pause_toggle_button(store: AppStore) -> ButtonElement {
    let is_paused = computed(move || store.log_paused.get());

    button()
        .test_id("logs-pause-toggle")
        .selected(move || is_paused.get())
        .on_press(move || store.toggle_log_paused())
        .hit_slop(move || {
            if theme::detect_device_form().is_touch() {
                EdgeInsets::all(px(6.0))
            } else {
                EdgeInsets::default()
            }
        })
        .min_h(move || {
            px(if theme::detect_device_form().is_desktop() {
                24.0
            } else {
                32.0
            })
        })
        .px(move || {
            px(if theme::detect_device_form().is_desktop() {
                9.0
            } else {
                12.0
            })
        })
        .rounded(px(radius::CONTROL))
        .border_1()
        .border_curve(BorderCurve::Continuous)
        .bg(move || {
            if is_paused.get() {
                theme::primary()
            } else {
                theme::surface_raised()
            }
        })
        .border_color(move || {
            if is_paused.get() {
                theme::primary_border()
            } else {
                theme::border()
            }
        })
        .hover(|s| s.opacity(0.92))
        .active(|s| s.opacity(0.86).scale(motion::press_scale))
        .transition_all()
        .duration(move || motion::transition_ms(150.0))
        .focus_visible(theme::focus_ring)
        .flex_row()
        .items_center()
        .justify_center()
        .gap(move || {
            px(if theme::detect_device_form().is_desktop() {
                5.0
            } else {
                6.0
            })
        })
        .flex_shrink_0()
        .child(icon_reactive(
            move || {
                if is_paused.get() {
                    Icon::Play
                } else {
                    Icon::Pause
                }
            },
            13.5,
            move || {
                if is_paused.get() {
                    theme::primary_fg()
                } else {
                    theme::fg()
                }
            },
        ))
        .child(
            text(move || {
                let is_zh = store.language() == Language::ZhCn;
                SharedString::from(if is_paused.get() {
                    if is_zh { "继续记录" } else { "Resume" }
                } else if is_zh {
                    "暂停"
                } else {
                    "Pause"
                })
            })
            .number_of_lines(1)
            .text_size(move || {
                px(if theme::detect_device_form().is_desktop() {
                    12.0
                } else {
                    13.0
                })
            })
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || {
                if is_paused.get() {
                    theme::primary_fg()
                } else {
                    theme::fg()
                }
            }),
        )
}

fn logs_quick_actions(store: AppStore) -> View {
    view()
        .test_id("logs-quick-actions")
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(log_pause_toggle_button(store))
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
        .child(
            app_button_icon(
                ButtonKind::Default,
                ButtonSize::Sm,
                Icon::Download,
                move || SharedString::from(store.t("action.export_diag")),
                move || export_diag_bundle(store),
            )
            .test_id("diag-export-bundle"),
        )
        .child(
            app_button_icon(
                ButtonKind::Ghost,
                ButtonSize::Sm,
                Icon::Trash,
                move || SharedString::from(store.t("action.clear_logs")),
                move || store.clear_logs(),
            )
            .test_id("diag-clear-logs"),
        )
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

fn probe_loading_row(label: impl IntoReactive<SharedString>) -> View {
    let lbl_rx = label.into_reactive();
    view()
        .test_id("probe-loading-banner")
        .w_full()
        .px_3()
        .py_2()
        .rounded(px(radius::INSET))
        .bg(theme::status_info_tint)
        .border_1()
        .border_color(theme::status_info)
        .flex_row()
        .items_center()
        .gap_2()
        .child(loading_spinner(13.5, theme::status_info))
        .child(
            text(move || lbl_rx.get())
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(font_size::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::fg),
        )
}

// ============================================================================
// Humanized Event Stream (Keyed `each(...)` + Expandable Raw JSON)
// ============================================================================

fn events_tab(store: AppStore, form: DeviceForm) -> AnyElement {
    let reversed_events = computed(move || {
        store
            .selected_id
            .get()
            .and_then(|id| store.running_info(id))
            .map(|mut i| {
                i.events.reverse();
                i.events
            })
            .unwrap_or_default()
    });
    let is_empty = computed(move || reversed_events.with(|v| v.is_empty()));
    let is_phone = form == DeviceForm::Phone;

    when(is_empty, move || {
        let can_connect = computed(move || {
            store
                .selected_id
                .get()
                .map(|id| !store.connection_state(id).is_active_or_transitioning())
                .unwrap_or(false)
        });
        let primary_cta: Option<AnyElement> = Some(
            when(can_connect, move || {
                app_button(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "连接当前网络"
                        } else {
                            "Connect Selected Network"
                        })
                    },
                    move || {
                        if let Some(id) = store.selected_id.get_untracked() {
                            store.connect_network(id);
                        }
                    },
                )
            })
            .into_element(),
        );
        let secondary_cta: Option<AnyElement> = Some(
            app_button(
                ButtonKind::Default,
                ButtonSize::Md,
                move || SharedString::from(store.t("action.run_connectivity_test")),
                move || {
                    if store.desktop_settings_open.get_untracked() {
                        store.close_desktop_settings();
                    }
                    store.navigate_tab(NavTab::Diagnostics);
                },
            )
            .into_element(),
        );

        diag_surface(form).p(px(24.0)).child(empty_state_v3(
            Icon::Activity,
            move || SharedString::from(store.t("empty.events.none")),
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "连接网络后将按时间线记录隧道建立、节点上下线、DHCP 与路由变更。"
                } else {
                    "Connect a network to record tunnel handshakes, peer joins, DHCP, and route updates."
                })
            },
            primary_cta,
            secondary_cta,
            false,
        ))
    })
    .otherwise(move || {
        let viewport_max_h = match form {
            DeviceForm::Phone => 260.0,
            DeviceForm::Desktop => 320.0,
            DeviceForm::Pad { .. } => 380.0,
        };
        let header = view()
            .w_full()
            .px(px(12.0))
            .py(px(7.0))
            .bg(theme::surface_inset)
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                text(move || {
                    let count = reversed_events.with(|v| v.len());
                    if store.language() == Language::ZhCn {
                        format!("最新在前 · 共 {count} 条事件（点击展开 JSON）")
                    } else {
                        format!("Newest first · {count} events (tap for JSON)")
                    }
                })
                .number_of_lines(1)
                .text_size(px(font_size::MICRO))
                .text_color(theme::muted_fg),
            );

        diag_surface(form)
            .child(header)
            .child(hairline())
            .child(
                scroll()
                    .test_id("events-scroll-viewport")
                    .w_full()
                    .max_h(px(viewport_max_h))
                    .child(
                        view().w_full().p(px(10.0)).gap(px(6.0)).child(each(
                            move || reversed_events.get(),
                            |ev| ev.id,
                            move |ev_sig, _| {
                                let ev_id = ev_sig.with_untracked(|ev| ev.id);
                                let tone = move || {
                                    ev_sig.with(|ev| match ev.kind.severity() {
                                        EventSeverity::Success => Tone::Connected,
                                        EventSeverity::Info => Tone::Info,
                                        EventSeverity::Warn => Tone::Warn,
                                        EventSeverity::Error => Tone::Error,
                                    })
                                };

                                view()
                                    .test_id("diag-event-row")
                                    .w_full()
                                    .overflow_hidden()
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
                                                    .min_w(px(0.0))
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(status_dot(tone, 8.0))
                                                    .child(
                                                        text(move || {
                                                            let lang = store.language();
                                                            ev_sig.with(|ev| ev.kind.humanize(lang))
                                                        })
                                                        .test_id("diag-event-summary")
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .number_of_lines(1)
                                                        .text_size(px(if is_phone {
                                                            font_size::CONTROL
                                                        } else {
                                                            font_size::BODY
                                                        }))
                                                        .text_color(theme::fg),
                                                    ),
                                            )
                                            .child(
                                                text(move || {
                                                    ev_sig.with(|ev| {
                                                        ev.timestamp.format("%H:%M:%S").to_string()
                                                    })
                                                })
                                                .test_id("diag-event-ts")
                                                .flex_shrink_0()
                                                .font_family(mono_font())
                                                .tabular_nums()
                                                .text_size(px(font_size::MICRO))
                                                .text_color(theme::text_faint),
                                            ),
                                    )
                                    .child(when(
                                        move || store.expanded_event_ids.get().contains(&ev_id),
                                        move || {
                                            view()
                                                .w_full()
                                                .overflow_hidden()
                                                .p(px(8.0))
                                                .rounded(px(radius::CONTROL))
                                                .bg(theme::card)
                                                .border_1()
                                                .border_color(theme::surface_line)
                                                .child(
                                                    text(move || {
                                                        ev_sig.with(|ev| ev.raw_json.clone())
                                                    })
                                                    .w_full()
                                                    .min_w(px(0.0))
                                                    .font_family(mono_font())
                                                    .text_size(px(11.5))
                                                    .text_color(theme::muted_fg),
                                                )
                                        },
                                    ))
                            },
                        )),
                    ),
            )
    })
    .into_element()
}

// ============================================================================
// Unified Searchable & Filterable Log Console + Sanitized Export
// ============================================================================

const LOG_DISPLAY_LIMIT: usize = 200;

fn logs_tab(store: AppStore, form: DeviceForm) -> AnyElement {
    let is_desktop = form == DeviceForm::Desktop;
    let is_phone = form == DeviceForm::Phone;

    let search_input = app_input(
        move || SharedString::from(store.log_search.get()),
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "搜索日志关键字（如 peer、tun、route）…"
            } else {
                "Filter logs by keyword (peer, tun, route)…"
            })
        },
        false,
        false,
        move |v| store.log_search.set(v),
    )
    .test_id("logs-search-input");

    let search_section: AnyElement = if is_phone {
        view()
            .w_full()
            .gap(px(8.0))
            .child(search_input)
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(log_pause_toggle_button(store).flex_1().min_w(px(0.0)))
                    .child(
                        app_button_icon(
                            ButtonKind::Default,
                            ButtonSize::Sm,
                            Icon::Trash,
                            move || SharedString::from(store.t("action.clear_logs")),
                            move || store.clear_logs(),
                        )
                        .test_id("diag-clear-logs")
                        .flex_1()
                        .min_w(px(0.0)),
                    ),
            )
            .child(
                app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Sm,
                    Icon::Download,
                    move || SharedString::from(store.t("action.export_diag")),
                    move || export_diag_bundle(store),
                )
                .test_id("diag-export-bundle")
                .w_full(),
            )
            .into_element()
    } else {
        search_input.into_element()
    };

    let level_row = view()
        .test_id("logs-level-filters")
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(if is_phone { 5.0 } else { 6.0 }))
        .child(level_chip(store, LogLevel::Error, Tone::Error))
        .child(level_chip(store, LogLevel::Warn, Tone::Warn))
        .child(level_chip(store, LogLevel::Info, Tone::Info))
        .child(level_chip(store, LogLevel::Debug, Tone::Neutral))
        .child(level_chip(store, LogLevel::Trace, Tone::Neutral));

    let source_row = view()
        .test_id("logs-source-filters")
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(if is_phone { 5.0 } else { 6.0 }))
        .child(source_chip(store, None, "全部来源", "All"))
        .child(source_chip(store, Some(LogSource::Core), "Core", "Core"))
        .child(source_chip(
            store,
            Some(LogSource::Tunnel),
            "Tunnel",
            "Tunnel",
        ))
        .child(source_chip(store, Some(LogSource::App), "App", "App"));

    let filter_bar = view().w_full().gap(px(6.0)).child(level_row).child(source_row);

    let toolbar = if is_desktop {
        view()
            .w_full()
            .gap(px(8.0))
            .child(search_section)
            .child(filter_bar)
    } else {
        diag_surface(form)
            .p(px(12.0))
            .gap(px(10.0))
            .child(search_section)
            .child(filter_bar)
    };

    let paused_banner = when(
        move || store.log_paused.get(),
        move || {
            alert_banner(
                Tone::Warn,
                move || {
                    let is_zh = store.language() == Language::ZhCn;
                    let pending = store.log_paused_pending.get();
                    SharedString::from(if is_zh {
                        if pending > 0 {
                            format!(
                                "日志记录已暂停，当前视图已冻结（后台新缓冲 {pending} 条，点击「继续记录」同步）"
                            )
                        } else {
                            "日志记录已暂停，当前视图已冻结；点击「继续记录」恢复实时刷新"
                                .to_string()
                        }
                    } else if pending > 0 {
                        format!(
                            "Log stream paused — view frozen (+{pending} buffered; press Resume to sync)"
                        )
                    } else {
                        "Log stream paused — view frozen; press Resume for live updates".to_string()
                    })
                },
                None,
            )
            .test_id("logs-paused-banner")
        },
    );

    let total_count = computed(move || store.log_entries.with(|v| v.len()));
    let total_empty = computed(move || total_count.get() == 0);
    let filtered_state = computed(move || {
        let kw = store.log_search.get().trim().to_ascii_lowercase();
        let levels = store.log_levels.get();
        let src = store.log_source.get();
        let inst_filter = store.log_instance_filter.get();

        store.log_entries.with(|entries| {
            let mut matched = 0usize;
            let mut shown = Vec::new();
            for entry in entries.iter().rev() {
                if !levels.is_empty() && !levels.contains(&entry.level) {
                    continue;
                }
                if src.is_some() && src != Some(entry.source) {
                    continue;
                }
                if inst_filter.is_some()
                    && entry.instance_id != inst_filter
                    && entry.instance_id.is_some()
                {
                    continue;
                }
                if !kw.is_empty() && !entry.message.to_ascii_lowercase().contains(&kw) {
                    continue;
                }
                matched += 1;
                if shown.len() < LOG_DISPLAY_LIMIT {
                    shown.push(entry.clone());
                }
            }
            (shown, matched)
        })
    });
    let filtered_logs = computed(move || filtered_state.with(|(v, _)| v.clone()));
    let filtered_matched = computed(move || filtered_state.with(|(_, m)| *m));
    let filtered_empty = computed(move || filtered_matched.get() == 0);

    let log_list = when(total_empty, move || {
        diag_surface(form).p(px(24.0)).child(empty_state_v3(
            Icon::Terminal,
            move || SharedString::from(store.t("empty.logs.empty")),
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "连接网络或运行连通性探测后将实时显示核心与隧道日志。"
                } else {
                    "Connect a network or run a connectivity probe to stream live logs."
                })
            },
            None,
            Some(
                app_button(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    move || SharedString::from(store.t("action.run_connectivity_test")),
                    move || {
                        if store.desktop_settings_open.get_untracked() {
                            store.close_desktop_settings();
                        }
                        store.navigate_tab(NavTab::Diagnostics);
                    },
                )
                .into_element(),
            ),
            false,
        ))
    })
    .otherwise(move || {
        when(filtered_empty, move || {
            diag_surface(form).p(px(24.0)).child(empty_state_v3(
                Icon::Search,
                move || SharedString::from(store.t("empty.logs.none")),
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "当前搜索词或日志级别筛选未命中任何记录。"
                    } else {
                        "No log entries match your current search or level filters."
                    })
                },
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
        })
        .otherwise(move || {
            let viewport_max_h = match form {
                DeviceForm::Phone => 280.0,
                DeviceForm::Desktop => 300.0,
                DeviceForm::Pad { .. } => 360.0,
            };

            let console_header = view()
                .w_full()
                .px(px(12.0))
                .py(px(7.0))
                .bg(theme::surface_inset)
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    text(move || {
                        let shown = filtered_logs.with(|v| v.len());
                        let matched = filtered_matched.get();
                        let total = total_count.get();
                        let is_zh = store.language() == Language::ZhCn;
                        if matched > shown {
                            if is_zh {
                                format!("最新在前 · 显示 {shown} / 匹配 {matched} 条")
                            } else {
                                format!("Newest first · {shown} of {matched}")
                            }
                        } else if matched != total {
                            if is_zh {
                                format!("最新在前 · 匹配 {matched} / 共 {total} 条")
                            } else {
                                format!("Newest first · {matched} of {total}")
                            }
                        } else if is_zh {
                            format!("最新在前 · 共 {total} 条")
                        } else {
                            format!("Newest first · {total} entries")
                        }
                    })
                    .test_id("logs-count-summary")
                    .flex_1()
                    .min_w(px(0.0))
                    .number_of_lines(1)
                    .text_size(px(font_size::MICRO))
                    .text_color(theme::muted_fg),
                )
                .child(
                    view()
                        .flex_shrink_0()
                        .flex_row()
                        .items_center()
                        .gap(px(5.0))
                        .child(status_dot(
                            move || {
                                if store.log_paused.get() {
                                    Tone::Warn
                                } else {
                                    Tone::Connected
                                }
                            },
                            6.5,
                        ))
                        .child(
                            text(move || {
                                let is_zh = store.language() == Language::ZhCn;
                                if store.log_paused.get() {
                                    if is_zh { "已暂停" } else { "Paused" }
                                } else if is_zh {
                                    "实时"
                                } else {
                                    "Live"
                                }
                            })
                            .number_of_lines(1)
                            .text_size(px(font_size::MICRO))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if store.log_paused.get() {
                                    theme::status_warn()
                                } else {
                                    theme::accent_ink()
                                }
                            }),
                        ),
                );

            diag_surface(form)
                .child(console_header)
                .child(hairline())
                .child(
                    scroll()
                        .test_id("logs-scroll-viewport")
                        .w_full()
                        .max_h(px(viewport_max_h))
                        .child(
                            view().w_full().p(px(8.0)).gap(px(4.0)).child(each(
                                move || filtered_logs.get(),
                                |e| e.id,
                                move |row_sig, _| {
                                    let tone = move || {
                                        row_sig.with(|entry| match entry.level {
                                            LogLevel::Error => Tone::Error,
                                            LogLevel::Warn => Tone::Warn,
                                            LogLevel::Info => Tone::Info,
                                            _ => Tone::Neutral,
                                        })
                                    };
                                    view()
                                        .test_id("diag-log-row")
                                        .w_full()
                                        .overflow_hidden()
                                        .flex_row()
                                        .items_start()
                                        .gap(px(8.0))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(radius::CONTROL))
                                        .child(status_pill(
                                            tone,
                                            move || {
                                                SharedString::from(
                                                    row_sig.with(|e| e.level.as_str()),
                                                )
                                            },
                                            false,
                                        ))
                                        .child(
                                            text(move || {
                                                row_sig.with(|entry| {
                                                    format!(
                                                        "{} [{}] {}",
                                                        entry.timestamp.format("%H:%M:%S"),
                                                        entry.source.as_str(),
                                                        entry.message
                                                    )
                                                })
                                            })
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .font_family(mono_font())
                                            .text_size(px(12.0))
                                            .text_color(theme::fg),
                                        )
                                },
                            )),
                        ),
                )
        })
    });

    view()
        .w_full()
        .gap(px(10.0))
        .child(toolbar)
        .child(paused_banner)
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

fn source_chip(
    store: AppStore,
    source: Option<LogSource>,
    zh_lbl: &'static str,
    en_lbl: &'static str,
) -> impl IntoElement {
    filter_chip(
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                zh_lbl
            } else {
                en_lbl
            })
        },
        move || store.log_source.get() == source,
        None,
        move || store.log_source.set(source),
    )
}

// ============================================================================
// Pure Network Tools Workspace (TCP / My Public IP / HTTP 204 / DNS / STUN / Effective TOML)
// ============================================================================

fn tools_tab(store: AppStore, form: DeviceForm) -> AnyElement {
    let is_phone = form == DeviceForm::Phone;
    let caps = store.platform_caps();
    let tcp_host = signal("127.0.0.1".to_string());
    let tcp_port = signal("11010".to_string());
    let http_url = signal("https://connect.rom.miui.com/generate_204".to_string());
    let dns_query = signal("easytier.cn".to_string());
    let stun_server = signal("stun.miwifi.com:3478".to_string());

    let effective_toml = move || {
        store
            .selected_id
            .get()
            .and_then(|id| store.running_info(id))
            .map(|i| i.effective_toml)
            .or_else(|| store.selected_profile().map(|p| generate_toml(&p, true)))
            .unwrap_or_else(|| {
                if store.language() == Language::ZhCn {
                    "# 未选中网络配置\n".to_string()
                } else {
                    "# No network profile selected\n".to_string()
                }
            })
    };

    let run_tcp_btn = app_button_loading(
        ButtonKind::Primary,
        ButtonSize::Md,
        Some(Icon::Activity),
        store.tcp_probe_loading,
        move || SharedString::from(store.t("action.run_probe")),
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "检测中…"
            } else {
                "Probing…"
            })
        },
        move || {
            let port = tcp_port
                .get_untracked()
                .trim()
                .parse::<u16>()
                .unwrap_or(11010);
            store.run_tcp_probe(tcp_host.get_untracked(), port);
        },
    )
    .test_id("diag-tcp-probe-btn");

    let run_pub_ip_btn = app_button_loading(
        ButtonKind::Primary,
        ButtonSize::Md,
        Some(Icon::Globe),
        store.public_ip_loading,
        move || SharedString::from(store.t("action.my_public_ip")),
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "查询中…"
            } else {
                "Checking…"
            })
        },
        move || store.query_my_public_ip(),
    )
    .test_id("diag-my-public-ip-btn");

    let run_http_204_btn = app_button_loading(
        ButtonKind::Default,
        ButtonSize::Md,
        None,
        store.http_probe_loading,
        move || SharedString::from(store.t("action.http_204_test")),
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "探测中…"
            } else {
                "Probing…"
            })
        },
        move || {
            let target = "https://connect.rom.miui.com/generate_204".to_string();
            http_url.set(target.clone());
            store.run_http_probe(target);
        },
    )
    .test_id("diag-http-204-btn");

    let run_http_custom_btn = app_button_loading(
        ButtonKind::Outline,
        ButtonSize::Md,
        None,
        store.http_probe_loading,
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "HTTP 探测"
            } else {
                "HTTP Probe"
            })
        },
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "探测中…"
            } else {
                "Probing…"
            })
        },
        move || store.run_http_probe(http_url.get_untracked()),
    );

    let run_dns_btn = app_button_loading(
        ButtonKind::Default,
        ButtonSize::Md,
        None,
        store.dns_probe_loading,
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "DNS 解析"
            } else {
                "Resolve DNS"
            })
        },
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "解析中…"
            } else {
                "Resolving…"
            })
        },
        move || store.run_dns_probe(dns_query.get_untracked()),
    )
    .test_id("diag-dns-probe-btn");

    let run_stun_btn = app_button_loading(
        ButtonKind::Default,
        ButtonSize::Md,
        None,
        store.stun_probe_loading,
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "STUN / NAT 探测"
            } else {
                "STUN / NAT Probe"
            })
        },
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "探测中…"
            } else {
                "Probing…"
            })
        },
        move || store.run_stun_probe(stun_server.get_untracked()),
    )
    .test_id("diag-stun-probe-btn");

    view()
        .w_full()
        .gap(px(18.0))
        .child(when(
            move || !caps.supports_raw_icmp_ping,
            move || {
                alert_banner(
                    Tone::Info,
                    move || SharedString::from(store.t("notice.ohos_platform_limit")),
                    None,
                )
            },
        ))
        .child(
            view()
                .w_full()
                .gap(px(8.0))
                .child(section_head(
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "TCP 连通性与延迟探测"
                        } else {
                            "TCP Connectivity & Latency Probe"
                        })
                    },
                    None,
                ))
                .child(
                    diag_surface(form)
                        .p(px(16.0))
                        .gap(px(12.0))
                        .child(if is_phone {
                            view()
                                .w_full()
                                .gap(px(8.0))
                                .child(app_input(
                                    move || SharedString::from(tcp_host.get()),
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "输入目标主机或虚拟 IP，如 10.126.126.2"
                                        } else {
                                            "Target host or virtual IP (e.g. 10.126.126.2)"
                                        })
                                    },
                                    false,
                                    true,
                                    move |v| tcp_host.set(v),
                                ))
                                .child(
                                    view()
                                        .w_full()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            app_input(
                                                move || SharedString::from(tcp_port.get()),
                                                move || {
                                                    SharedString::from(
                                                        if store.language() == Language::ZhCn {
                                                            "端口，如 11010"
                                                        } else {
                                                            "Port (11010)"
                                                        },
                                                    )
                                                },
                                                false,
                                                true,
                                                move |v| tcp_port.set(v),
                                            )
                                            .w(px(112.0)),
                                        )
                                        .child(run_tcp_btn.flex_1()),
                                )
                        } else {
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    app_input(
                                        move || SharedString::from(tcp_host.get()),
                                        move || {
                                            SharedString::from(
                                                if store.language() == Language::ZhCn {
                                                    "输入目标主机或虚拟 IP，如 10.126.126.2"
                                                } else {
                                                    "Target host or virtual IP (e.g. 10.126.126.2)"
                                                },
             )
                                        },
                                        false,
                                        true,
                                        move |v| tcp_host.set(v),
                                    )
                                    .flex_1(),
                                )
                                .child(
                                    app_input(
                                        move || SharedString::from(tcp_port.get()),
                                        move || {
                                            SharedString::from(
                                                if store.language() == Language::ZhCn {
                                                    "端口"
                                                } else {
                                                    "Port"
                                                },
                                            )
                                        },
                                        false,
                                        true,
                                        move |v| tcp_port.set(v),
                                    )
                                    .w(px(96.0)),
                                )
                                .child(run_tcp_btn)
                        })
                        .child(
                            when(
                                move || store.tcp_probe_loading.get(),
                                move || {
                                    probe_loading_row(move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "正在发起 TCP 握手并测量往返延迟…"
                                        } else {
                                            "Measuring TCP handshake latency…"
                                        })
                                    })
                                },
                            )
                            .otherwise(move || {
                                when(
                                    move || store.probe_tcp_result.with(|r| r.is_some()),
                                    move || {
                                        let reachable = computed(move || {
                                            store
                                                .probe_tcp_result
                                                .with(|r| r.as_ref().is_some_and(|x| x.reachable))
                                        });
                                        let msg = move || {
                                            let is_zh = store.language() == Language::ZhCn;
                                            store
                                                .probe_tcp_result
                                                .with(|r| {
                                                    r.as_ref().map(|res| {
                                                        if res.reachable {
                                                            format!(
                                                                "{} {} · RTT {:.1} ms ({})",
                                                                if is_zh {
                                                                    "可达"
                                                                } else {
                                                                    "Reachable"
                                                                },
                                                                res.target,
                                                                res.rtt_ms.unwrap_or(0.0),
                                                                res.resolved_addr
                                                                    .clone()
                                                                    .unwrap_or_default()
                                                            )
                                                        } else {
                                                            format!(
                                                                "{} {} · {}",
                                                                if is_zh {
                                                                    "不可达"
                                                                } else {
                                                                    "Unreachable"
                                                                },
                                                                res.target,
                                                                res.error.clone().unwrap_or_else(
                                                                    || "connect failed".into()
                                                                )
                                                            )
                                                        }
                                                    })
                                                })
                                                .unwrap_or_default()
                                        };
                                        when(reachable, {
                                            let m = msg;
                                            move || {
                                                alert_banner(
                                                    Tone::Connected,
                                                    move || SharedString::from(m()),
                                                    None,
                                                )
                                            }
                                        })
                                        .otherwise(move || {
                                            alert_banner(
                                                Tone::Error,
                                                move || SharedString::from(msg()),
                                                None,
                                            )
                                        })
                                    },
                                )
                            }),
                        ),
                ),
        )
        .child(
            view()
                .test_id("diag-my-public-ip-card")
                .w_full()
                .gap(px(8.0))
                .child(section_head(
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "我的公网 IP (My Public IP)"
                        } else {
                            "My Public IP (RFC 5389 STUN)"
                        })
                    },
                    None,
                ))
                .child(
                    diag_surface(form)
                        .p(px(16.0))
                        .gap(px(10.0))
                        .child(if is_phone {
                            view()
                                .w_full()
                                .gap(px(10.0))
                                .child(
                                    text(move || {
                                        if store.language() == Language::ZhCn {
                                            "通过 RFC 5389 STUN 查询当前出口公网地址（支持隐私遮罩）"
                                        } else {
                                            "Query external public IP via RFC 5389 STUN (respects Privacy Vault)"
                                        }
                                    })
                                    .text_size(px(font_size::CAPTION))
                                    .text_color(theme::muted_fg),
                                )
                                .child(run_pub_ip_btn.w_full())
                        } else {
                            view()
                                .w_full()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    text(move || {
                                        if store.language() == Language::ZhCn {
                                            "通过 RFC 5389 STUN 查询当前出口公网地址（支持隐私遮罩）"
                                        } else {
                                            "Query external public IP via RFC 5389 STUN (respects Privacy Vault)"
                                        }
                                    })
                                    .text_size(px(font_size::CAPTION))
                                    .text_color(theme::muted_fg),
                                )
                                .child(run_pub_ip_btn)
                        })
                        .child(
                            when(
                                move || store.public_ip_loading.get(),
                                move || {
                                    probe_loading_row(move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "正在通过 STUN 服务器查询出口公网地址…"
                                        } else {
                                            "Querying external public IP via STUN…"
                                        })
                                    })
                                },
                            )
                            .otherwise(move || {
                                when(
                                    move || store.my_public_ip_result.with(|r| r.is_some()),
                                    move || {
                                        let has_ip = computed(move || {
                                            store
                                                .my_public_ip_result
                                                .with(|r| r.as_ref().is_some_and(|x| x.ip.is_some()))
                                        });
                                        when(has_ip, move || {
                                            alert_banner(
                                                Tone::Connected,
                                                move || {
                                                    let masked = store.is_privacy_masked();
                                                    let detail = store
                                                        .my_public_ip_result
                                                        .with(|r| {
                                                            r.as_ref().map(|res| {
                                                                let ip = res
                                                                    .ip
                                                                    .as_deref()
                                                                    .unwrap_or_default();
                                                                let shown =
                                                                    theme::mask_ip(ip, masked);
                                                                format!(
                                                                    "{shown} · {} · {:.1} ms",
                                                                    res.source,
                                                                    res.rtt_ms.unwrap_or(0.0)
                                                                )
                                                            })
                                                        })
                                                        .unwrap_or_default();
                                                    SharedString::from(detail)
                                                },
                                                Some(
                                                    app_button_icon(
                                                        ButtonKind::Ghost,
                                                        ButtonSize::Xs,
                                                        Icon::Copy,
                                                        move || {
                                                            SharedString::from(store.t("action.copy"))
                                                        },
                                                        move || {
                                                            if let Some(ip) = store
                                                                .my_public_ip_result
                                                                .with_untracked(|r| {
                                                                    r.as_ref()
                                                                        .and_then(|x| x.ip.clone())
                                                                })
                                                            {
                                                                store.copy_text(
                                                                    ip,
                                                                    "copy-pub-ip",
                                                                    store.t_untracked("toast.copied"),
                                                                );
                                                            }
                                                        },
                                                    )
                                                    .into_element(),
                                                ),
                                            )
                                        })
                                        .otherwise(move || {
                                            alert_banner(
                                                Tone::Warn,
                                                move || {
                                                    let is_zh = store.language() == Language::ZhCn;
                                                    let err = store
                                                        .my_public_ip_result
                                                        .with(|r| {
                                                            r.as_ref()
                                                                .and_then(|x| x.error.clone())
                                                        })
                                                        .unwrap_or_else(|| "timeout".into());
                                                    SharedString::from(if is_zh {
                                                        format!("公网 IP 查询失败：{err}")
                                                    } else {
                                                        format!("Public IP check failed: {err}")
                                                    })
                                                },
                                                None,
                                            )
                                        })
                                    },
                                )
                            }),
                        ),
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
                        .child(if is_phone {
                            view()
                                .w_full()
                                .gap(px(8.0))
                                .child(app_input(
                                    move || SharedString::from(http_url.get()),
                                    "输入 HTTP/HTTPS 探测地址，如 https://connect.rom.miui.com/generate_204",
                                    false,
                                    true,
                                    move |v| http_url.set(v),
                                ))
                                .child(
                                    view()
                                        .w_full()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(run_http_204_btn.flex_1())
                                        .child(run_http_custom_btn.flex_1()),
                                )
                        } else {
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    app_input(
                                        move || SharedString::from(http_url.get()),
                                        "输入 HTTP/HTTPS 探测地址，如 https://connect.rom.miui.com/generate_204",
                                        false,
                                        true,
                                        move |v| http_url.set(v),
                                    )
                                    .flex_1(),
                                )
                                .child(run_http_204_btn)
                                .child(run_http_custom_btn)
                        })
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
                                        let u =
                                            "https://connect.rom.miui.com/generate_204".to_string();
                                        http_url.set(u.clone());
                                        store.run_http_probe(u);
                                    },
                                ))
                                .child(app_button(
                                    ButtonKind::Ghost,
                                    ButtonSize::Xs,
                                    "gstatic 204",
                                    move || {
                                        let u = "https://connectivitycheck.gstatic.com/generate_204"
                                            .to_string();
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
                        .child(
                            when(
                                move || store.http_probe_loading.get(),
                                move || {
                                    probe_loading_row(move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "正在执行 HTTP 连通性探测…"
                                        } else {
                                            "Running HTTP connectivity probe…"
                                        })
                                    })
                                },
                            )
                            .otherwise(move || {
                                when(
                                    move || store.probe_http_result.with(|r| r.is_some()),
                                    move || {
                                        meta_chip(
                                            move || {
                                                SharedString::from(
                                                    store
                                                        .probe_http_result
                                                        .with(|r| {
                                                            r.as_ref().map(|res| {
                                                                if res.reachable {
                                                                    format!(
                                                                        "HTTP {} · {:.1} ms",
                                                                        res.status_code
                                                                            .unwrap_or(200),
                                                                        res.rtt_ms.unwrap_or(0.0)
                                                                    )
                                                                } else {
                                                                    res.error
                                                                        .clone()
                                                                        .unwrap_or_else(|| {
                                                                            "HTTP failed".into()
                                                                        })
                                                                }
                                                            })
                                                        })
                                                        .unwrap_or_default(),
                                                )
                                            },
                                            true,
                                        )
                                    },
                                )
                            }),
                        )
                        .child(hairline())
                        .child(if is_phone {
                            view()
                                .w_full()
                                .gap(px(8.0))
                                .child(app_input(
                                    move || SharedString::from(dns_query.get()),
                                    "输入域名或 <主机名>.et.net",
                                    false,
                                    true,
                                    move |v| dns_query.set(v),
                                ))
                                .child(run_dns_btn.w_full())
                        } else {
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    app_input(
                                        move || SharedString::from(dns_query.get()),
                                        "输入域名或 <主机名>.et.net",
                                        false,
                                        true,
                                        move |v| dns_query.set(v),
                                    )
                                    .flex_1(),
                                )
                                .child(run_dns_btn)
                        })
                        .child(
                            when(
                                move || store.dns_probe_loading.get(),
                                move || {
                                    probe_loading_row(move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "正在解析 DNS 记录…"
                                        } else {
                                            "Resolving DNS records…"
                                        })
                                    })
                                },
                            )
                            .otherwise(move || {
                                when(
                                    move || store.probe_dns_result.with(|r| r.is_some()),
                                    move || {
                                        meta_chip(
                                            move || {
                                                let is_zh = store.language() == Language::ZhCn;
                                                SharedString::from(
                                                    store
                                                        .probe_dns_result
                                                        .with(|r| {
                                                            r.as_ref().map(|res| {
                                                                if let Some(ref err) = res.error {
                                                                    if is_zh {
                                                                        format!("DNS 失败：{err}")
                                                                    } else {
                                                                        format!(
                                                                            "DNS failed: {err}"
                                                                        )
                                                                    }
                                                                } else {
                                                                    format!(
                                                                        "{} ({:.1} ms)",
                                                                        res.addresses.join(", "),
                                                                        res.rtt_ms
                                                                    )
                                                                }
                                                            })
                                                        })
                                                        .unwrap_or_default(),
                                                )
                                            },
                                            true,
                                        )
                                    },
                                )
                            }),
                        )
                        .child(hairline())
                        .child(if is_phone {
                            view()
                                .w_full()
                                .gap(px(8.0))
                                .child(app_input(
                                    move || SharedString::from(stun_server.get()),
                                    "输入 STUN 服务器，如 stun.miwifi.com:3478",
                                    false,
                                    true,
                                    move |v| stun_server.set(v),
                                ))
                                .child(run_stun_btn.w_full())
                        } else {
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    app_input(
                                        move || SharedString::from(stun_server.get()),
                                        "输入 STUN 服务器，如 stun.miwifi.com:3478",
                                        false,
                                        true,
                                        move |v| stun_server.set(v),
                                    )
                                    .flex_1(),
                                )
                                .child(run_stun_btn)
                        })
                        .child(
                            when(
                                move || store.stun_probe_loading.get(),
                                move || {
                                    probe_loading_row(move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "正在通过 UDP STUN 检测 NAT 映射地址…"
                                        } else {
                                            "Probing UDP STUN NAT mapping…"
                                        })
                                    })
                                },
                            )
                            .otherwise(move || {
                                when(
                                    move || store.probe_stun_result.with(|r| r.is_some()),
                                    move || {
                                        let ok = computed(move || {
                                            store
                                                .probe_stun_result
                                                .with(|r| r.as_ref().is_some_and(|x| x.success))
                                        });
                                        let msg = move || {
                                            let is_zh = store.language() == Language::ZhCn;
                                            store
                                                .probe_stun_result
                                                .with(|r| {
                                                    r.as_ref().map(|res| {
                                                        if res.success {
                                                            if is_zh {
                                                                format!(
                                                                    "公网映射地址：{} · {:.1} ms",
                                                                    res.mapped_addr
                                                                        .clone()
                                                                        .unwrap_or_default(),
                                                                    res.rtt_ms.unwrap_or(0.0)
                                                                )
                                                            } else {
                                                                format!(
                                                                    "Mapped address: {} · {:.1} ms",
                                                                    res.mapped_addr
                                                                        .clone()
                                                                        .unwrap_or_default(),
                                                                    res.rtt_ms.unwrap_or(0.0)
                                                                )
                                                            }
                                                        } else if is_zh {
                                                            format!(
                                                                "STUN 失败：{}",
                                                                res.error
                                                                    .clone()
                                                                    .unwrap_or_default()
                                                            )
                                                        } else {
                                                            format!(
                                                                "STUN failed: {}",
                                                                res.error
                                                                    .clone()
                                                                    .unwrap_or_default()
                                                            )
                                                        }
                                                    })
                                                })
                                                .unwrap_or_default()
                                        };
                                        when(ok, {
                                            let m = msg;
                                            move || {
                                                alert_banner(
                                                    Tone::Connected,
                                                    move || SharedString::from(m()),
                                                    None,
                                                )
                                            }
                                        })
                                        .otherwise(move || {
                                            alert_banner(
                                                Tone::Warn,
                                                move || SharedString::from(msg()),
                                                None,
                                            )
                                        })
                                    },
                                )
                            }),
                        ),
                ),
        )
        .child(
            view()
                .w_full()
                .gap(px(8.0))
                .child(section_head(
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "生效 TOML（只读脱敏视图）"
                        } else {
                            "Effective TOML (Read-Only Redacted)"
                        })
                    },
                    Some(
                        app_button_icon(
                            ButtonKind::Default,
                            ButtonSize::Sm,
                            Icon::Copy,
                            move || SharedString::from(store.t("action.copy")),
                            move || {
                                store.copy_text(
                                    effective_toml(),
                                    "copy-eff-toml",
                                    store.t_untracked("toast.copied"),
                                );
                            },
                        )
                        .into_element(),
                    ),
                ))
                .child(if is_phone {
                    diag_surface(form).p(px(12.0)).child(
                        inset_panel().p(px(12.0)).child(
                            scroll().w_full().max_h(px(220.0)).child(
                                text(move || SharedString::from(effective_toml()))
                                    .font_family(mono_font())
                                    .text_size(px(11.5))
                                    .text_color(theme::fg),
                            ),
                        ),
                    )
                } else {
                    diag_surface(form).p(px(12.0)).child(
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
                    )
                }),
        )
        .into_element()
}
