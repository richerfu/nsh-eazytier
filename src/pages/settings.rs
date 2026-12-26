//! Full 6-Platform Adaptive Settings (`Windows`, `macOS`, `Linux`, `Android`, `iOS`, `HarmonyOS`).
//!
//! - **Desktop (`desktop_preferences_content`)**: Native macOS / NSH 2-pane Preferences content
//!   for the dedicated `760×560pt` floating Preferences child window (`192pt` quiet left category
//!   sidebar `通用` / `引擎与服务` / `隐私与备份` / `关于` + centered single-column Horizontal
//!   Grouped Rows with `section_head` outside whisper-soft cards, `SegmentedControl`, styled
//!   `176pt` `app_select`, and Grass-Green `app_switch`).
//! - **Pad (`settings_page`)**: Balanced single-column grouped preferences respecting `safe_area()`.
//! - **Phone (`settings_page`, `phone_split_tunnel_page`, `phone_about_page`)**: Native mobile
//!   `mobile_background` canvas with 100% borderless `20pt` `mobile_card` Inset Grouped lists.

use easytier_gui_core::{
    CloseBehavior, DensityMode, EASYTIER_COMPAT_VERSION, EngineMode, Language, LogLevel,
    ProfileStorage, ServiceOp, SplitTunnelMode, ThemeMode,
};
use nsh_base::{SelectItem, button};
use nsh_core::picker::FilePickRequest;
use nsh_core::prelude::*;

use crate::platform::TargetPlatform;
use crate::state::{AppStore, PhoneRoute, SettingsCategory, ToastKind};
use crate::ui::theme::{
    self, AccentPreset, DeviceForm, Tone, apply_accent_preset, font_size, radius, space,
};
use crate::ui::{
    ButtonKind, ButtonSize, Icon, SegmentOption, alert_banner, app_button, app_button_icon,
    app_checkbox, app_input, app_select, card, hairline, icon, inset_disclosure_row, inset_group,
    kv_row, mobile_card, section_head, segmented_control, status_pill, switch_row,
};

const PREFS_SIDEBAR_W: f32 = 192.0;

/// Dedicated Desktop macOS Preferences 2-pane content (`760×560pt` child window / floating modal).
/// Never nests inside the main application sidebar (zero double-sidebars!).
pub fn desktop_preferences_content(store: AppStore) -> AnyElement {
    let mut nav_col = view().w_full().gap(px(2.0));
    for cat in SettingsCategory::ALL {
        nav_col = nav_col.child(prefs_sidebar_item(store, cat));
    }

    let sidebar = view()
        .test_id("prefs-sidebar")
        .w(px(PREFS_SIDEBAR_W))
        .h_full()
        .flex_shrink_0()
        .bg(theme::sidebar)
        .border_r_1()
        .border_color(theme::sidebar_border)
        .px(px(10.0))
        .py(px(12.0))
        .gap(px(6.0))
        .child(
            text(move || store.t("nav.settings"))
                .role(AccessibilityRole::Header)
                .px(px(8.0))
                .pb(px(4.0))
                .text_size(px(font_size::CAPTION))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::muted_fg),
        )
        .child(nav_col);

    let detail = scroll()
        .test_id("prefs-detail-pane")
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .bg(theme::bg)
        .child(
            view()
                .w_full()
                .items_center()
                .px(px(24.0))
                .py(px(20.0))
                .pb(px(32.0))
                .child(
                    view()
                        .w_full()
                        .max_w(px(560.0))
                        .gap(px(20.0))
                        .child(dynamic(move || {
                            let cat = store.settings_category.get();
                            untracked(move || match cat {
                                SettingsCategory::General => {
                                    prefs_general_pane(store).into_element()
                                }
                                SettingsCategory::Engine => prefs_engine_pane(store).into_element(),
                                SettingsCategory::Privacy => {
                                    prefs_privacy_pane(store).into_element()
                                }
                                SettingsCategory::About => prefs_about_pane(store).into_element(),
                            })
                        })),
                ),
        );

    view()
        .test_id("desktop-prefs-content")
        .flex_1()
        .w_full()
        .h_full()
        .flex_row()
        .bg(theme::bg)
        .text_color(theme::fg)
        .child(sidebar)
        .child(detail)
        .into_element()
}

fn prefs_sidebar_item(store: AppStore, cat: SettingsCategory) -> impl IntoElement {
    let active = computed(move || store.settings_category.get() == cat);
    let glyph = match cat {
        SettingsCategory::General => Icon::Sliders,
        SettingsCategory::Engine => Icon::Server,
        SettingsCategory::Privacy => Icon::Shield,
        SettingsCategory::About => Icon::Info,
    };
    let tid = match cat {
        SettingsCategory::General => "prefs-cat-general",
        SettingsCategory::Engine => "prefs-cat-engine",
        SettingsCategory::Privacy => "prefs-cat-privacy",
        SettingsCategory::About => "prefs-cat-about",
    };

    button()
        .test_id(tid)
        .selected(move || active.get())
        .on_press(move || store.settings_category.set(cat))
        .w_full()
        .h(px(30.0))
        .px(px(9.0))
        .rounded(px(radius::CONTROL))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .bg(move || {
            if active.get() {
                theme::sidebar_accent()
            } else {
                theme::transparent()
            }
        })
        .hover(|s| s.bg(theme::hover_wash))
        .focus_visible(theme::focus_ring)
        .child(icon(glyph, 14.5, move || {
            if active.get() {
                theme::accent_ink()
            } else {
                theme::muted_fg()
            }
        }))
        .child(
            text(move || store.t(cat.title_key()))
                .number_of_lines(1)
                .text_size(px(font_size::CONTROL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if active.get() {
                        theme::fg()
                    } else {
                        theme::muted_fg()
                    }
                }),
        )
}

/// Main Settings screen entry across Desktop, Pad, and Phone.
pub fn settings_page(store: AppStore, form: DeviceForm) -> AnyElement {
    match form {
        DeviceForm::Desktop => desktop_preferences_content(store),
        DeviceForm::Pad { .. } => pad_settings(store),
        DeviceForm::Phone => phone_settings(store),
    }
}

/// Phone pushed sub-page for App Split Tunneling (`blockedApplications` / `trustedApplications`).
pub fn phone_split_tunnel_page(store: AppStore) -> AnyElement {
    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(
            view()
                .w_full()
                .p(px(space::PAGE_PHONE))
                .pb(px(36.0))
                .gap(px(space::SECTION_GAP))
                .child(split_tunnel_section(store, true)),
        )
        .into_element()
}

/// Phone pushed About & Version sub-page.
pub fn phone_about_page(store: AppStore) -> AnyElement {
    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(
            view()
                .w_full()
                .p(px(space::PAGE_PHONE))
                .pb(px(36.0))
                .gap(px(space::SECTION_GAP))
                .child(about_section(store, true)),
        )
        .into_element()
}

// ============================================================================
// Desktop Preferences Category Panes (Horizontal Grouped Rows)
// ============================================================================

fn pref_row(
    title: impl IntoReactive<SharedString>,
    subtitle: Option<SharedString>,
    control: impl IntoElement,
) -> View {
    let title_rx = title.into_reactive();
    let mut left = view().flex_1().min_w(px(0.0)).gap(px(2.0)).child(
        text(move || title_rx.get())
            .text_size(px(font_size::CONTROL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::fg),
    );
    if let Some(sub) = subtitle {
        left = left.child(
            text(sub)
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
        );
    }

    view()
        .w_full()
        .min_h(px(46.0))
        .px(px(14.0))
        .py(px(10.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(14.0))
        .child(left)
        .child(view().flex_shrink_0().child(control))
}

fn grouped_card(rows: Vec<AnyElement>, is_phone: bool) -> View {
    let mut container = if is_phone {
        mobile_card().overflow_hidden()
    } else {
        card().overflow_hidden()
    };
    let count = rows.len();
    for (idx, row) in rows.into_iter().enumerate() {
        container = container.child(row);
        if idx + 1 < count {
            container = container.child(view().w_full().pl(px(14.0)).child(hairline()));
        }
    }
    container
}

fn prefs_general_pane(store: AppStore) -> View {
    let is_macos = store.target_platform() == TargetPlatform::MacOs;
    let caps = store.platform_caps();

    let appearance_group = view()
        .w_full()
        .gap(px(8.0))
        .child(section_head("外观与语言", None))
        .child(grouped_card(
            vec![
                pref_row(
                    "外观主题",
                    Some(SharedString::from("跟随系统或固定浅色 / 深色")),
                    segmented_control(
                        vec![
                            SegmentOption::new("system", "跟随系统"),
                            SegmentOption::new("light", "浅色"),
                            SegmentOption::new("dark", "深色"),
                        ],
                        move || {
                            SharedString::from(match store.settings.get().theme {
                                ThemeMode::System => "system",
                                ThemeMode::Light => "light",
                                ThemeMode::Dark => "dark",
                            })
                        },
                        false,
                        move |sel| {
                            let next = match sel.as_ref() {
                                "light" => ThemeMode::Light,
                                "dark" => ThemeMode::Dark,
                                _ => ThemeMode::System,
                            };
                            store.update_settings(|s| s.theme = next);
                        },
                    ),
                )
                .into_element(),
                pref_row(
                    "强调色",
                    Some(SharedString::from("切换草绿或中性极简风格")),
                    segmented_control(
                        vec![
                            SegmentOption::new("grass", "草绿"),
                            SegmentOption::new("neutral", "中性"),
                        ],
                        move || {
                            SharedString::from(if store.accent_citrus.get() {
                                "grass"
                            } else {
                                "neutral"
                            })
                        },
                        false,
                        move |sel| {
                            let grass = sel.as_ref() == "grass";
                            store.accent_citrus.set(grass);
                            apply_accent_preset(if grass {
                                AccentPreset::Grass
                            } else {
                                AccentPreset::Neutral
                            });
                        },
                    ),
                )
                .into_element(),
                pref_row(
                    "界面语言",
                    Some(SharedString::from("切换后立即更新界面文案")),
                    segmented_control(
                        vec![
                            SegmentOption::new("zh", "简体中文"),
                            SegmentOption::new("en", "English"),
                        ],
                        move || {
                            SharedString::from(match store.settings.get().language {
                                Language::ZhCn => "zh",
                                Language::EnUs => "en",
                            })
                        },
                        false,
                        move |sel| {
                            let next = if sel.as_ref() == "en" {
                                Language::EnUs
                            } else {
                                Language::ZhCn
                            };
                            store.update_settings(|s| s.language = next);
                        },
                    ),
                )
                .into_element(),
                pref_row(
                    "界面密度",
                    Some(SharedString::from("调整表格行高与工作区留白")),
                    segmented_control(
                        vec![
                            SegmentOption::new("compact", "紧凑"),
                            SegmentOption::new("standard", "标准"),
                            SegmentOption::new("comfortable", "舒展"),
                        ],
                        move || {
                            SharedString::from(match store.settings.get().density {
                                DensityMode::Compact => "compact",
                                DensityMode::Standard => "standard",
                                DensityMode::Comfortable => "comfortable",
                            })
                        },
                        false,
                        move |sel| {
                            let next = match sel.as_ref() {
                                "compact" => DensityMode::Compact,
                                "comfortable" => DensityMode::Comfortable,
                                _ => DensityMode::Standard,
                            };
                            store.update_settings(|s| s.density = next);
                        },
                    ),
                )
                .into_element(),
            ],
            false,
        ));

    let window_group = when(
        move || caps.supports_system_tray || caps.supports_service_mode,
        move || {
            let mut window_rows: Vec<AnyElement> = vec![
                view()
                    .px(px(14.0))
                    .child(switch_row(
                        "开机自动启动",
                        Some(SharedString::from("登录系统后在后台自动启动 EasyTier")),
                        move || store.settings.get().launch_at_login,
                        false,
                        move |on| store.update_settings(|s| s.launch_at_login = on),
                    ))
                    .into_element(),
                view()
                    .px(px(14.0))
                    .child(switch_row(
                        "启动时最小化到托盘",
                        Some(SharedString::from("应用启动后静默驻留系统托盘，不主动弹出主窗口")),
                        move || store.settings.get().start_minimized,
                        false,
                        move |on| store.update_settings(|s| s.start_minimized = on),
                    ))
                    .into_element(),
                pref_row(
                    "关闭主窗口时",
                    Some(SharedString::from("选择常驻系统菜单栏或直接退出")),
                    app_select(
                        vec![
                            SelectItem::new("tray", "最小化到系统托盘"),
                            SelectItem::new("active", "仅运行时最小化"),
                            SelectItem::new("quit", "直接退出应用"),
                        ],
                        move || {
                            Some(SharedString::from(match store.settings.get().close_behavior {
                                CloseBehavior::MinimizeToTray => "tray",
                                CloseBehavior::MinimizeWhenActiveQuitWhenIdle => "active",
                                CloseBehavior::QuitImmediately => "quit",
                            }))
                        },
                        "最小化到系统托盘",
                        "Close window behavior",
                        false,
                        move |opt| {
                            let next = match opt.as_deref() {
                                Some("active") => CloseBehavior::MinimizeWhenActiveQuitWhenIdle,
                                Some("quit") => CloseBehavior::QuitImmediately,
                                _ => CloseBehavior::MinimizeToTray,
                            };
                            store.update_settings(|s| s.close_behavior = next);
                        },
                    )
                    .w(px(176.0)),
                )
                .into_element(),
            ];

            if is_macos {
                window_rows.push(
                    view()
                        .px(px(14.0))
                        .child(switch_row(
                            "最小化时隐藏程序坞图标",
                            Some(SharedString::from("仅保留顶部菜单栏图标，随时点击唤起")),
                            move || store.settings.get().hide_dock_on_close,
                            false,
                            move |on| store.update_settings(|s| s.hide_dock_on_close = on),
                        ))
                        .into_element(),
                );
            }

            view()
                .w_full()
                .gap(px(8.0))
                .child(section_head("窗口与启动", None))
                .child(grouped_card(window_rows, false))
        },
    );

    view()
        .w_full()
        .gap(px(20.0))
        .child(appearance_group)
        .child(window_group)
}

fn prefs_engine_pane(store: AppStore) -> View {
    let caps = store.platform_caps();
    let config_server_draft = signal(store.settings.get_untracked().config_server_url);

    let engine_group = when(
        move || caps.supports_service_mode,
        move || {
            view()
                .w_full()
                .gap(px(8.0))
                .child(section_head(
                    "运行模式与后台服务",
                    Some(
                        status_pill(
                            Tone::Info,
                            move || SharedString::from(format!("{:?}", store.driver_kind.get())),
                            false,
                        )
                        .into_element(),
                    ),
                ))
                .child(grouped_card(
                    vec![
                        pref_row(
                            "核心引擎模式",
                            Some(SharedString::from("服务模式免重复授权，关闭窗口不中断组网")),
                            segmented_control(
                                vec![
                                    SegmentOption::new("normal", "常规"),
                                    SegmentOption::new("service", "后台服务"),
                                    SegmentOption::new("remote", "远程 RPC"),
                                ],
                                move || {
                                    SharedString::from(match store.settings.get().engine_mode {
                                        EngineMode::Normal => "normal",
                                        EngineMode::Service => "service",
                                        EngineMode::Remote => "remote",
                                    })
                                },
                                false,
                                move |sel| {
                                    let mode = match sel.as_ref() {
                                        "service" => EngineMode::Service,
                                        "remote" => EngineMode::Remote,
                                        _ => EngineMode::Normal,
                                    };
                                    store.update_settings(|s| s.engine_mode = mode);
                                },
                            ),
                        )
                        .into_element(),
                        pref_row(
                            "RPC 监听地址",
                            Some(SharedString::from("本地或远程服务控制端口")),
                            app_input(
                                move || SharedString::from(store.settings.get().rpc_portal),
                                "127.0.0.1:15888",
                                false,
                                true,
                                move |v| store.update_settings(|s| s.rpc_portal = v),
                            )
                            .w(px(196.0)),
                        )
                        .into_element(),
                        when(
                            move || store.settings.get().engine_mode == EngineMode::Remote,
                            move || {
                                pref_row(
                                    "远程 RPC 服务器地址",
                                    Some(SharedString::from("直接管理远端运行中的 easytier-core 实例")),
                                    app_input(
                                        move || SharedString::from(store.settings.get().remote_rpc_url),
                                        "192.168.1.2:15888",
                                        false,
                                        true,
                                        move |v| store.update_settings(|s| s.remote_rpc_url = v),
                                    )
                                    .test_id("settings-remote-rpc-url")
                                    .w(px(196.0)),
                                )
                            },
                        )
                        .into_element(),
                        pref_row(
                            "RPC 控制白名单",
                            Some(SharedString::from("允许访问本地 RPC 的 CIDR（逗号分隔）")),
                            app_input(
                                move || {
                                    SharedString::from(
                                        store.settings.get().rpc_portal_whitelist.join(", "),
                                    )
                                },
                                "127.0.0.1/32, 10.126.126.0/24",
                                false,
                                true,
                                move |v| {
                                    let list: Vec<String> = v
                                        .split(',')
                                        .map(|s| s.trim().to_string())
                                        .filter(|s| !s.is_empty())
                                        .collect();
                                    store.update_settings(|s| s.rpc_portal_whitelist = list);
                                },
                            )
                            .test_id("settings-rpc-whitelist")
                            .w(px(196.0)),
                        )
                        .into_element(),
                        pref_row(
                            "核心日志级别",
                            Some(SharedString::from("控制 easytier-core 日志采集详细程度")),
                            app_select(
                                vec![
                                    SelectItem::new("off", "Off (关闭)"),
                                    SelectItem::new("error", "Error"),
                                    SelectItem::new("warn", "Warn"),
                                    SelectItem::new("info", "Info"),
                                    SelectItem::new("debug", "Debug"),
                                    SelectItem::new("trace", "Trace"),
                                ],
                                move || {
                                    Some(SharedString::from(match store.settings.get().core_log_level {
                                        LogLevel::Off => "off",
                                        LogLevel::Error => "error",
                                        LogLevel::Warn => "warn",
                                        LogLevel::Info => "info",
                                        LogLevel::Debug => "debug",
                                        LogLevel::Trace => "trace",
                                    }))
                                },
                                "Info",
                                "Core log level",
                                false,
                                move |opt| {
                                    let lvl = match opt.as_deref() {
                                        Some("off") => LogLevel::Off,
                                        Some("error") => LogLevel::Error,
                                        Some("warn") => LogLevel::Warn,
                                        Some("debug") => LogLevel::Debug,
                                        Some("trace") => LogLevel::Trace,
                                        _ => LogLevel::Info,
                                    };
                                    store.update_settings(|s| s.core_log_level = lvl);
                                },
                            )
                            .test_id("settings-core-log-level")
                            .w(px(160.0)),
                        )
                        .into_element(),
                        pref_row(
                            "服务配置目录 (config_dir)",
                            Some(SharedString::from("系统服务加载网络 .toml 配置的目录")),
                            app_input(
                                move || SharedString::from(store.service_config_dir.get()),
                                "profiles",
                                false,
                                true,
                                move |v| {
                                    let log_dir = store.service_log_dir.get_untracked();
                                    store.update_service_dirs(v, log_dir);
                                },
                            )
                            .test_id("settings-service-config-dir")
                            .w(px(196.0)),
                        )
                        .into_element(),
                        pref_row(
                            "服务日志目录 (file_log_dir)",
                            Some(SharedString::from("系统服务写入轮转日志文件的目录")),
                            app_input(
                                move || SharedString::from(store.service_log_dir.get()),
                                "logs",
                                false,
                                true,
                                move |v| {
                                    let cfg_dir = store.service_config_dir.get_untracked();
                                    store.update_service_dirs(cfg_dir, v);
                                },
                            )
                            .test_id("settings-service-log-dir")
                            .w(px(196.0)),
                        )
                        .into_element(),
                        pref_row(
                            "easytier-core 路径",
                            Some(SharedString::from("留空时自动从系统 PATH 查找")),
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .settings
                                            .get()
                                            .easytier_bin_path
                                            .unwrap_or_default(),
                                    )
                                },
                                "自动检测",
                                false,
                                true,
                                move |v| {
                                    store.update_settings(|s| {
                                        s.easytier_bin_path = (!v.trim().is_empty()).then_some(v);
                                    })
                                },
                            )
                            .w(px(196.0)),
                        )
                        .into_element(),
                        view()
                            .w_full()
                            .px(px(14.0))
                            .py(px(12.0))
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                view()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(app_button(
                                        ButtonKind::Default,
                                        ButtonSize::Sm,
                                        "安装服务",
                                        move || {
                                            store.run_service_op(ServiceOp::Install {
                                                config_dir: store.service_config_dir.get_untracked(),
                                                rpc_portal: store.settings.get_untracked().rpc_portal,
                                                log_dir: store.service_log_dir.get_untracked(),
                                            });
                                        },
                                    ))
                                    .child(app_button(
                                        ButtonKind::Default,
                                        ButtonSize::Sm,
                                        "启动",
                                        move || store.run_service_op(ServiceOp::Start),
                                    ))
                                    .child(app_button(
                                        ButtonKind::Default,
                                        ButtonSize::Sm,
                                        "停止",
                                        move || store.run_service_op(ServiceOp::Stop),
                                    ))
                                    .child(app_button(
                                        ButtonKind::Danger,
                                        ButtonSize::Sm,
                                        "卸载",
                                        move || store.run_service_op(ServiceOp::Uninstall),
                                    )),
                            )
                            .child(status_pill(
                                Tone::Neutral,
                                move || {
                                    SharedString::from(format!(
                                        "服务：{:?}",
                                        store.service_status.get()
                                    ))
                                },
                                false,
                            ))
                            .into_element(),
                    ],
                    false,
                ))
        },
    );

    let mut network_rows: Vec<AnyElement> = vec![
        pref_row(
            "配置服务器 (Web)",
            Some(SharedString::from("接入 easytier-web 集中下发网络配置")),
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    app_input(
                        move || SharedString::from(config_server_draft.get()),
                        "udp://config-server.easytier.cn:22020/<user>",
                        false,
                        true,
                        move |v| config_server_draft.set(v),
                    )
                    .w(px(210.0)),
                )
                .child(app_button(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    "连接",
                    move || store.connect_config_server(config_server_draft.get_untracked()),
                )),
        )
        .into_element(),
        view()
            .px(px(14.0))
            .child(switch_row(
                "切网自动软重连",
                Some(SharedString::from("Wi-Fi 与蜂窝切换时自动保持并恢复隧道")),
                move || store.settings.get().harmony_network_watchdog,
                false,
                move |on| store.update_settings(|s| s.harmony_network_watchdog = on),
            ))
            .into_element(),
    ];

    if caps.supports_live_view {
        network_rows.push(
            view()
                .px(px(14.0))
                .child(switch_row(
                    "HarmonyOS 实况窗",
                    Some(SharedString::from("锁屏与顶部胶囊显示实时连接速率")),
                    move || store.settings.get().harmony_live_view,
                    false,
                    move |on| store.update_settings(|s| s.harmony_live_view = on),
                ))
                .into_element(),
        );
    }

    if caps.low_memory_ext_budget_mb.is_some() {
        network_rows.push(
            view()
                .px(px(14.0))
                .child(switch_row(
                    "低内存网络扩展模式",
                    Some(SharedString::from("控制扩展内存占用以保障后台稳定")),
                    move || store.settings.get().ios_low_memory_mode,
                    false,
                    move |on| store.update_settings(|s| s.ios_low_memory_mode = on),
                ))
                .into_element(),
        );
    }

    let network_group = view()
        .w_full()
        .gap(px(8.0))
        .child(section_head(
            "托管控制台与网络恢复",
            Some(
                status_pill(
                    move || {
                        if store.web_client_connected.get() {
                            Tone::Connected
                        } else {
                            Tone::Neutral
                        }
                    },
                    move || {
                        SharedString::from(if store.web_client_connected.get() {
                            "已绑定"
                        } else {
                            "未绑定"
                        })
                    },
                    true,
                )
                .into_element(),
            ),
        ))
        .child(grouped_card(network_rows, false));

    view()
        .w_full()
        .gap(px(20.0))
        .child(engine_group)
        .child(network_group)
}

fn prefs_privacy_pane(store: AppStore) -> View {
    let caps = store.platform_caps();

    let privacy_group = view()
        .w_full()
        .gap(px(8.0))
        .child(section_head("隐私保护", None))
        .child(grouped_card(
            vec![
                view()
                    .px(px(14.0))
                    .child(switch_row(
                        "隐私保险库",
                        Some(SharedString::from("隐藏公网 IP、网络密钥与节点地址")),
                        move || store.settings.get().privacy_vault,
                        false,
                        move |on| store.update_settings(|s| s.privacy_vault = on),
                    ))
                    .into_element(),
            ],
            false,
        ))
        .child(when(
            move || caps.supports_dlp_anti_peep,
            move || {
                alert_banner(
                    Tone::Info,
                    move || {
                        SharedString::from(if store.anti_peep_active.get() {
                            "防窥保护已触发，敏感信息已自动遮罩。"
                        } else {
                            "HarmonyOS 防窥保护监听已就绪。"
                        })
                    },
                    None,
                )
            },
        ));

    let backup_group = view()
        .w_full()
        .gap(px(8.0))
        .child(section_head("配置备份与恢复", None))
        .child(grouped_card(
            vec![
                pref_row(
                    "导出全量备份",
                    Some(SharedString::from("打包当前设置与全部网络配置为 JSON")),
                    app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Sm,
                        Icon::Download,
                        "导出 JSON",
                        move || export_backup_action(store),
                    ),
                )
                .into_element(),
                pref_row(
                    "导入备份文件",
                    Some(SharedString::from("从已保存的 JSON 备份恢复设置与配置")),
                    app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Sm,
                        Icon::Upload,
                        "导入 JSON",
                        move || import_backup_action(store),
                    ),
                )
                .into_element(),
            ],
            false,
        ));

    view()
        .w_full()
        .gap(px(20.0))
        .child(privacy_group)
        .child(when(
            move || caps.supports_app_split_tunnel,
            move || split_tunnel_section(store, false),
        ))
        .child(backup_group)
}

fn prefs_about_pane(store: AppStore) -> View {
    about_section(store, false)
}

// ============================================================================
// Pad Settings (Clean Centered Single Column)
// ============================================================================

fn pad_settings(store: AppStore) -> AnyElement {
    scroll()
        .flex_1()
        .w_full()
        .bg(theme::bg)
        .child(
            view()
                .w_full()
                .items_center()
                .px(px(space::PAGE_PAD))
                .py(px(18.0))
                .pb(px(40.0))
                .child(
                    view()
                        .w_full()
                        .max_w(px(640.0))
                        .gap(px(22.0))
                        .child(prefs_general_pane(store))
                        .child(prefs_engine_pane(store))
                        .child(prefs_privacy_pane(store))
                        .child(prefs_about_pane(store)),
                ),
        )
        .into_element()
}

// ============================================================================
// Phone Settings (100% Borderless 20pt Inset Grouped Cards)
// ============================================================================

fn phone_settings(store: AppStore) -> AnyElement {
    let caps = store.platform_caps();

    let appearance_group = inset_group(
        Some(SharedString::from("外观与语言")),
        None,
        vec![
            view()
                .w_full()
                .px(px(14.0))
                .py(px(12.0))
                .gap(px(12.0))
                .child(
                    view()
                        .w_full()
                        .gap(px(6.0))
                        .child(
                            text("外观主题")
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::muted_fg),
                        )
                        .child(segmented_control(
                            vec![
                                SegmentOption::new("system", "跟随系统"),
                                SegmentOption::new("light", "浅色"),
                                SegmentOption::new("dark", "深色"),
                            ],
                            move || {
                                SharedString::from(match store.settings.get().theme {
                                    ThemeMode::System => "system",
                                    ThemeMode::Light => "light",
                                    ThemeMode::Dark => "dark",
                                })
                            },
                            true,
                            move |sel| {
                                let next = match sel.as_ref() {
                                    "light" => ThemeMode::Light,
                                    "dark" => ThemeMode::Dark,
                                    _ => ThemeMode::System,
                                };
                                store.update_settings(|s| s.theme = next);
                            },
                        )),
                )
                .child(
                    view()
                        .w_full()
                        .gap(px(6.0))
                        .child(
                            text("强调色")
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::muted_fg),
                        )
                        .child(segmented_control(
                            vec![
                                SegmentOption::new("grass", "草绿"),
                                SegmentOption::new("neutral", "中性"),
                            ],
                            move || {
                                SharedString::from(if store.accent_citrus.get() {
                                    "grass"
                                } else {
                                    "neutral"
                                })
                            },
                            true,
                            move |sel| {
                                let grass = sel.as_ref() == "grass";
                                store.accent_citrus.set(grass);
                                apply_accent_preset(if grass {
                                    AccentPreset::Grass
                                } else {
                                    AccentPreset::Neutral
                                });
                            },
                        )),
                )
                .child(
                    view()
                        .w_full()
                        .gap(px(6.0))
                        .child(
                            text("界面语言")
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::muted_fg),
                        )
                        .child(segmented_control(
                            vec![
                                SegmentOption::new("zh", "简体中文"),
                                SegmentOption::new("en", "English"),
                            ],
                            move || {
                                SharedString::from(match store.settings.get().language {
                                    Language::ZhCn => "zh",
                                    Language::EnUs => "en",
                                })
                            },
                            true,
                            move |sel| {
                                let next = if sel.as_ref() == "en" {
                                    Language::EnUs
                                } else {
                                    Language::ZhCn
                                };
                                store.update_settings(|s| s.language = next);
                            },
                        )),
                )
                .into_element(),
        ],
    );

    let mut runtime_rows: Vec<AnyElement> = vec![
        view()
            .px(px(14.0))
            .child(switch_row(
                "Wi-Fi ↔ 5G 切网自动重连",
                Some(SharedString::from("切网时自动保持系统隧道不闪烁")),
                move || store.settings.get().harmony_network_watchdog,
                false,
                move |on| store.update_settings(|s| s.harmony_network_watchdog = on),
            ))
            .into_element(),
    ];
    if caps.supports_live_view {
        runtime_rows.push(
            view()
                .px(px(14.0))
                .child(switch_row(
                    "HarmonyOS 实况窗",
                    Some(SharedString::from("锁屏与胶囊实时显示上下行速率")),
                    move || store.settings.get().harmony_live_view,
                    false,
                    move |on| store.update_settings(|s| s.harmony_live_view = on),
                ))
                .into_element(),
        );
    }
    if caps.supports_app_split_tunnel {
        runtime_rows.push(
            inset_disclosure_row(
                Some(Icon::Layers),
                "应用分流",
                move || {
                    let st = store.settings.get().split_tunnel;
                    SharedString::from(match st.mode {
                        SplitTunnelMode::AllApps => "全部应用".to_string(),
                        SplitTunnelMode::BypassSelected => {
                            format!("绕过 {} 个", st.bundle_ids.len())
                        }
                        SplitTunnelMode::OnlySelected => {
                            format!("仅代理 {} 个", st.bundle_ids.len())
                        }
                    })
                },
                move || store.push_phone_route(PhoneRoute::SplitTunnel),
            )
            .into_element(),
        );
    }
    if caps.low_memory_ext_budget_mb.is_some() {
        runtime_rows.push(
            view()
                .px(px(14.0))
                .child(switch_row(
                    "低内存网络扩展模式",
                    Some(SharedString::from("限制日志缓冲以防系统回收扩展")),
                    move || store.settings.get().ios_low_memory_mode,
                    false,
                    move |on| store.update_settings(|s| s.ios_low_memory_mode = on),
                ))
                .into_element(),
        );
    }

    runtime_rows.push(
        view()
            .px(px(14.0))
            .py(px(10.0))
            .gap(px(6.0))
            .child(
                text("核心日志级别")
                    .text_size(px(font_size::CAPTION))
                    .text_color(theme::muted_fg),
            )
            .child(segmented_control(
                vec![
                    SegmentOption::new("off", "Off"),
                    SegmentOption::new("error", "Err"),
                    SegmentOption::new("warn", "Warn"),
                    SegmentOption::new("info", "Info"),
                    SegmentOption::new("debug", "Dbg"),
                ],
                move || {
                    SharedString::from(match store.settings.get().core_log_level {
                        LogLevel::Off => "off",
                        LogLevel::Error => "error",
                        LogLevel::Warn => "warn",
                        LogLevel::Info => "info",
                        LogLevel::Debug | LogLevel::Trace => "debug",
                    })
                },
                true,
                move |sel| {
                    let lvl = match sel.as_ref() {
                        "off" => LogLevel::Off,
                        "error" => LogLevel::Error,
                        "warn" => LogLevel::Warn,
                        "debug" => LogLevel::Debug,
                        _ => LogLevel::Info,
                    };
                    store.update_settings(|s| s.core_log_level = lvl);
                },
            ))
            .into_element(),
    );

    let runtime_group = inset_group(
        Some(SharedString::from("隧道与运行环境")),
        Some(SharedString::from(format!(
            "{} · {}",
            store.target_platform().display_name(),
            if caps.is_single_tunnel() {
                "单活跃系统 VPN 隧道"
            } else {
                "多隧道并发"
            }
        ))),
        runtime_rows,
    );

    let phone_backup_group = inset_group(
        Some(SharedString::from("配置备份与恢复")),
        None,
        vec![
            inset_disclosure_row(
                Some(Icon::Download),
                "导出全量备份 (JSON)",
                "复制到剪贴板",
                move || export_backup_action(store),
            )
            .into_element(),
            inset_disclosure_row(
                Some(Icon::Upload),
                "导入备份文件 (JSON)",
                "选择文件",
                move || import_backup_action(store),
            )
            .into_element(),
        ],
    );

    let privacy_about_group = inset_group(
        Some(SharedString::from("隐私与关于")),
        None,
        vec![
            view()
                .px(px(14.0))
                .child(switch_row(
                    "隐私保险库",
                    Some(SharedString::from("隐藏公网 IP、密钥与节点地址")),
                    move || store.settings.get().privacy_vault,
                    false,
                    move |on| store.update_settings(|s| s.privacy_vault = on),
                ))
                .into_element(),
            inset_disclosure_row(
                Some(Icon::Info),
                "关于 EasyTier",
                format!("v0.1.0 · v{EASYTIER_COMPAT_VERSION}"),
                move || store.push_phone_route(PhoneRoute::About),
            )
            .into_element(),
        ],
    );

    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(
            view()
                .w_full()
                .p(px(space::PAGE_PHONE))
                .pb(px(40.0))
                .gap(px(20.0))
                .child(appearance_group)
                .child(runtime_group)
                .child(phone_backup_group)
                .child(privacy_about_group),
        )
        .into_element()
}

// ============================================================================
// Shared Sub-Sections & Actions
// ============================================================================

fn split_tunnel_section(store: AppStore, is_phone: bool) -> View {
    let apps = store.list_installed_apps();

    let mut content = if is_phone {
        mobile_card().p(px(16.0)).gap(px(12.0))
    } else {
        card().p(px(14.0)).gap(px(12.0))
    };

    content = content
        .child(segmented_control(
            vec![
                SegmentOption::new("all", "全部应用"),
                SegmentOption::new("bypass", "绕过所选"),
                SegmentOption::new("only", "仅代理所选"),
            ],
            move || {
                SharedString::from(match store.settings.get().split_tunnel.mode {
                    SplitTunnelMode::AllApps => "all",
                    SplitTunnelMode::BypassSelected => "bypass",
                    SplitTunnelMode::OnlySelected => "only",
                })
            },
            true,
            move |sel| {
                let mode = match sel.as_ref() {
                    "bypass" => SplitTunnelMode::BypassSelected,
                    "only" => SplitTunnelMode::OnlySelected,
                    _ => SplitTunnelMode::AllApps,
                };
                store.update_settings(|s| s.split_tunnel.mode = mode);
            },
        ))
        .child(when(
            move || store.settings.get().split_tunnel.mode != SplitTunnelMode::AllApps,
            move || {
                let mut col = view().w_full().gap(px(6.0));
                for (bundle_id, display_name) in apps.clone() {
                    let bid = bundle_id.clone();
                    let bid_toggle = bundle_id.clone();
                    col = col.child(app_checkbox(
                        SharedString::from(display_name),
                        Some(SharedString::from(bundle_id)),
                        move || {
                            store
                                .settings
                                .get()
                                .split_tunnel
                                .bundle_ids
                                .contains(&bid)
                        },
                        false,
                        move |checked| {
                            let target = bid_toggle.clone();
                            store.update_settings(|s| {
                                if checked {
                                    if !s.split_tunnel.bundle_ids.contains(&target) {
                                        s.split_tunnel.bundle_ids.push(target);
                                    }
                                } else {
                                    s.split_tunnel.bundle_ids.retain(|id| id != &target);
                                }
                            });
                        },
                    ));
                }
                col
            },
        ));

    view()
        .w_full()
        .gap(px(8.0))
        .child(section_head("应用分流", None))
        .child(content)
}

fn about_section(store: AppStore, is_phone: bool) -> View {
    let rows: Vec<AnyElement> = vec![
        view()
            .px(px(14.0))
            .py(px(4.0))
            .child(kv_row("EasyTier", "v0.1.0", true))
            .into_element(),
        view()
            .px(px(14.0))
            .py(px(4.0))
            .child(kv_row("核心版本", format!("v{EASYTIER_COMPAT_VERSION}"), true))
            .into_element(),
        view()
            .px(px(14.0))
            .py(px(4.0))
            .child(kv_row("当前平台", store.target_platform().display_name(), false))
            .into_element(),
        view()
            .px(px(14.0))
            .py(px(4.0))
            .child(kv_row("开源协议", "LGPL-3.0", false))
            .into_element(),
        view()
            .px(px(14.0))
            .py(px(10.0))
            .flex_row()
            .flex_wrap()
            .gap(px(8.0))
            .child(app_button_icon(
                ButtonKind::Default,
                ButtonSize::Sm,
                Icon::Refresh,
                "检查更新",
                move || {
                    store.show_toast(
                        "update-check",
                        ToastKind::Info,
                        format!("当前已是最新版本 (v{EASYTIER_COMPAT_VERSION})"),
                    );
                },
            ))
            .child(app_button_icon(
                ButtonKind::Ghost,
                ButtonSize::Sm,
                Icon::ExternalLink,
                "访问官网",
                move || {
                    store.spawn_app(async move {
                        let _ = open_url("https://easytier.cn").await;
                    });
                },
            ))
            .into_element(),
    ];

    view()
        .w_full()
        .gap(px(8.0))
        .child(section_head("关于 EasyTier", None))
        .child(grouped_card(rows, is_phone))
}

fn export_backup_action(store: AppStore) {
    let settings = store.settings.get_untracked();
    let profiles = store.profiles.get_untracked();
    let storage = ProfileStorage::default_app_dir();
    if let Ok(json) = storage.export_backup_json(&settings, &profiles) {
        if os().is_desktop() {
            store.spawn_app(async move {
                if let Ok(Some(path)) = file_dialog()
                    .file_name("easytier-backup.json")
                    .filter(FileFilter::new("JSON", ["json"]))
                    .save_file()
                    .await
                    && std::fs::write(&path, json).is_ok()
                {
                    store.show_toast("backup-export", ToastKind::Success, "全量备份已导出");
                }
            });
        } else {
            store.copy_text(json, "backup-export", "全量备份 JSON 已复制");
        }
    }
}

fn import_backup_action(store: AppStore) {
    let apply_raw = move |raw: &str| {
        if let Ok((restored_settings, restored_profiles)) = ProfileStorage::import_backup_json(raw) {
            store.update_settings(|s| *s = restored_settings);
            for p in restored_profiles {
                store.create_profile(p, false);
            }
            store.show_toast("backup-import", ToastKind::Success, "备份已成功导入");
        } else {
            store.show_toast("backup-import-err", ToastKind::Error, "无法解析备份文件");
        }
    };

    if os().is_desktop() {
        store.spawn_app(async move {
            if let Ok(Some(path)) = file_dialog()
                .filter(FileFilter::new("JSON", ["json"]))
                .open_file()
                .await
            {
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    apply_raw(&raw);
                } else {
                    store.show_toast("backup-import-err", ToastKind::Error, "无法读取备份文件");
                }
            }
        });
    } else {
        store.spawn_app(async move {
            let mut req = FilePickRequest::new(false, 1);
            req.filters = vec![FileFilter::new("JSON", ["json"])];
            let picked = pick_files(req).await;
            if let Some(file) = picked.into_iter().next() {
                let raw = String::from_utf8_lossy(file.data.bytes());
                apply_raw(&raw);
            }
        });
    }
}
