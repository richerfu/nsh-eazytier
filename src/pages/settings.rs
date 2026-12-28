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

use crate::platform::{InstalledAppEntry, InstalledAppsState, TargetPlatform};
#[cfg(all(
    feature = "update",
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )
))]
use crate::state::telemetry::format_bytes;
#[cfg(all(
    feature = "update",
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )
))]
use crate::state::{AppUpdateState, RelaunchStrategy};
use crate::state::{AppStore, DiagnosticsSubTab, PhoneRoute, SettingsCategory, ToastKind};
use crate::ui::theme::{
    self, AccentPreset, DeviceForm, Tone, apply_accent_preset, font_size, mono_font, radius, space,
};
use crate::ui::{
    ButtonKind, ButtonSize, Icon, SegmentOption, alert_banner, app_button, app_button_icon,
    app_button_loading, app_checkbox, app_input, app_select, app_validated_input, card, hairline,
    icon, icon_button, inset_disclosure_row, inset_group, kv_row, loading_spinner, mobile_card,
    motion, section_head, segmented_control, status_pill, switch_row,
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
                                SettingsCategory::Logs => prefs_logs_pane(store).into_element(),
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
        SettingsCategory::Logs => Icon::Terminal,
        SettingsCategory::Privacy => Icon::Shield,
        SettingsCategory::About => Icon::Info,
    };
    let tid = match cat {
        SettingsCategory::General => "prefs-cat-general",
        SettingsCategory::Engine => "prefs-cat-engine",
        SettingsCategory::Logs => "prefs-cat-logs",
        SettingsCategory::Privacy => "prefs-cat-privacy",
        SettingsCategory::About => "prefs-cat-about",
    };

    button()
        .test_id(tid)
        .selected(move || active.get())
        .on_press(move || {
            if cat == SettingsCategory::Logs {
                store.diag_sub_tab.set(DiagnosticsSubTab::Logs);
            }
            store.settings_category.set(cat);
        })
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
                .pb(move || px(safe_area().bottom.0 + 24.0))
                .gap(px(space::SECTION_GAP))
                .child(split_tunnel_section(store, true)),
        )
        .into_element()
}

/// Phone pushed Live Logs & Event Stream sub-page (`PhoneRoute::SettingsLogs`).
pub fn phone_settings_logs_page(store: AppStore) -> AnyElement {
    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(
            view()
                .w_full()
                .p(px(space::PAGE_PHONE))
                .pb(move || px(safe_area().bottom.0 + 24.0))
                .gap(px(space::SECTION_GAP))
                .child(crate::pages::diagnostics::logs_and_events_panel(
                    store,
                    DeviceForm::Phone,
                )),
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
                .pb(move || px(safe_area().bottom.0 + 24.0))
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
            container = container.child(
                view()
                    .w_full()
                    .pl(px(if is_phone { 16.0 } else { 14.0 }))
                    .child(hairline()),
            );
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
                                    .child(
                                        app_button(
                                            ButtonKind::Default,
                                            ButtonSize::Sm,
                                            "安装服务",
                                            move || {
                                                store.run_service_op(ServiceOp::Install {
                                                    config_dir: store
                                                        .service_config_dir
                                                        .get_untracked(),
                                                    rpc_portal: store
                                                        .settings
                                                        .get_untracked()
                                                        .rpc_portal,
                                                    log_dir: store.service_log_dir.get_untracked(),
                                                });
                                            },
                                        )
                                        .disabled(move || store.service_op_loading.get()),
                                    )
                                    .child(
                                        app_button(
                                            ButtonKind::Default,
                                            ButtonSize::Sm,
                                            "启动",
                                            move || store.run_service_op(ServiceOp::Start),
                                        )
                                        .disabled(move || store.service_op_loading.get()),
                                    )
                                    .child(
                                        app_button(
                                            ButtonKind::Default,
                                            ButtonSize::Sm,
                                            "停止",
                                            move || store.run_service_op(ServiceOp::Stop),
                                        )
                                        .disabled(move || store.service_op_loading.get()),
                                    )
                                    .child(
                                        app_button(
                                            ButtonKind::Danger,
                                            ButtonSize::Sm,
                                            "卸载",
                                            move || store.run_service_op(ServiceOp::Uninstall),
                                        )
                                        .disabled(move || store.service_op_loading.get()),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(when(
                                        move || store.service_op_loading.get(),
                                        move || loading_spinner(13.0, theme::status_info),
                                    ))
                                    .child(status_pill(
                                        Tone::Neutral,
                                        move || {
                                            SharedString::from(format!(
                                                "服务：{:?}",
                                                store.service_status.get()
                                            ))
                                        },
                                        false,
                                    )),
                            )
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
                        "如 udp://x.x.x.x:22020/用户名",
                        false,
                        true,
                        move |v| config_server_draft.set(v),
                    )
                    .w(px(210.0)),
                )
                .child(app_button_loading(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    None,
                    store.config_server_loading,
                    "连接",
                    "连接中…",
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

fn prefs_logs_pane(store: AppStore) -> View {
    view()
        .w_full()
        .gap(px(8.0))
        .child(section_head(
            move || SharedString::from(store.t("settings.cat.logs")),
            None,
        ))
        .child(crate::pages::diagnostics::logs_and_events_panel(
            store,
            DeviceForm::Desktop,
        ))
}

fn pad_logs_pane(store: AppStore) -> View {
    view()
        .w_full()
        .gap(px(8.0))
        .child(section_head(
            move || SharedString::from(store.t("settings.cat.logs")),
            None,
        ))
        .child(crate::pages::diagnostics::logs_and_events_panel(
            store,
            DeviceForm::Pad { landscape: true },
        ))
}

fn prefs_about_pane(store: AppStore) -> View {
    about_section(store, false)
}

// ============================================================================
// Pad Settings (Clean Centered Category Bar + Single Column Pane)
// ============================================================================

fn pad_settings(store: AppStore) -> AnyElement {
    let cat_id = |c: SettingsCategory| -> SharedString {
        SharedString::from(match c {
            SettingsCategory::General => "general",
            SettingsCategory::Engine => "engine",
            SettingsCategory::Logs => "logs",
            SettingsCategory::Privacy => "privacy",
            SettingsCategory::About => "about",
        })
    };

    let cat_options: Vec<SegmentOption> = SettingsCategory::ALL
        .iter()
        .copied()
        .map(|c| {
            SegmentOption::new(cat_id(c), move || {
                SharedString::from(store.t(c.title_key()))
            })
        })
        .collect();

    let category_bar = segmented_control(
        cat_options,
        move || cat_id(store.settings_category.get()),
        true,
        move |sel| {
            let next = match sel.as_str() {
                "engine" => SettingsCategory::Engine,
                "logs" => SettingsCategory::Logs,
                "privacy" => SettingsCategory::Privacy,
                "about" => SettingsCategory::About,
                _ => SettingsCategory::General,
            };
            if next == SettingsCategory::Logs {
                store.diag_sub_tab.set(DiagnosticsSubTab::Logs);
            }
            store.settings_category.set(next);
        },
    )
    .test_id("pad-settings-category-tabs");

    let active_pane = dynamic(move || {
        let cat = store.settings_category.get();
        untracked(move || match cat {
            SettingsCategory::General => prefs_general_pane(store).into_element(),
            SettingsCategory::Engine => prefs_engine_pane(store).into_element(),
            SettingsCategory::Logs => pad_logs_pane(store).into_element(),
            SettingsCategory::Privacy => prefs_privacy_pane(store).into_element(),
            SettingsCategory::About => prefs_about_pane(store).into_element(),
        })
    });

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
                        .gap(px(20.0))
                        .child(category_bar)
                        .child(active_pane),
                ),
        )
        .into_element()
}

// ============================================================================
// Phone Settings — 1:1 `nsh-music` Level-1 Grouped List -> Level-2 Sub-Pages
// (Zero `segmented_control` tabs on Phone Level-1 or Level-2; Radio `✓` lists)
// ============================================================================

fn phone_settings(store: AppStore) -> AnyElement {
    let caps = store.platform_caps();
    let lang_memo = computed(move || store.language());

    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(dynamic(move || {
            let is_zh = lang_memo.get() == Language::ZhCn;
            untracked(move || {
                let general_group = phone_settings_group(
                    if is_zh { "常规" } else { "General" },
                    None,
                    vec![phone_settings_nav_row(
                        "phone-settings-row-appearance",
                        Icon::Sliders,
                        Some(Tone::Connected),
                        if is_zh {
                            "外观与语言"
                        } else {
                            "Appearance & Language"
                        },
                        move || {
                            let s = store.settings.get();
                            let theme_lbl = match s.theme {
                                ThemeMode::System => if is_zh { "跟随系统" } else { "System" },
                                ThemeMode::Light => if is_zh { "浅色" } else { "Light" },
                                ThemeMode::Dark => if is_zh { "深色" } else { "Dark" },
                            };
                            let accent_lbl = if store.accent_citrus.get() {
                                if is_zh { "草绿" } else { "Grass" }
                            } else if is_zh {
                                "中性"
                            } else {
                                "Neutral"
                            };
                            let lang_lbl = match s.language {
                                Language::ZhCn => "简体中文",
                                Language::EnUs => "English",
                            };
                            SharedString::from(format!("{theme_lbl} · {accent_lbl} · {lang_lbl}"))
                        },
                        move || store.push_phone_route(PhoneRoute::SettingsAppearance),
                    )],
                );

                let mut tunnel_rows = vec![phone_settings_nav_row(
                    "phone-settings-row-tunnel",
                    Icon::Server,
                    Some(Tone::Info),
                    if is_zh {
                        "隧道与运行参数"
                    } else {
                        "Tunnel & Runtime"
                    },
                    move || {
                        let s = store.settings.get();
                        let lvl_lbl = match s.core_log_level {
                            LogLevel::Off => if is_zh { "关闭" } else { "Off" },
                            LogLevel::Error => if is_zh { "错误" } else { "Error" },
                            LogLevel::Warn => if is_zh { "警告" } else { "Warn" },
                            LogLevel::Info => if is_zh { "信息" } else { "Info" },
                            LogLevel::Debug | LogLevel::Trace => {
                                if is_zh { "调试" } else { "Debug" }
                            }
                        };
                        let prefix = if s.harmony_network_watchdog {
                            if is_zh {
                                "自动重连"
                            } else {
                                "Auto-Reconnect"
                            }
                        } else if is_zh {
                            "手动重连"
                        } else {
                            "Manual"
                        };
                        SharedString::from(if is_zh {
                            format!("{prefix} · 日志: {lvl_lbl}")
                        } else {
                            format!("{prefix} · Log: {lvl_lbl}")
                        })
                    },
                    move || store.push_phone_route(PhoneRoute::SettingsTunnel),
                )];

                if caps.supports_app_split_tunnel {
                    tunnel_rows.push(phone_settings_nav_row(
                        "phone-settings-row-split-tunnel",
                        Icon::Layers,
                        Some(Tone::Info),
                        if is_zh {
                            "应用分流"
                        } else {
                            "App Split Tunneling"
                        },
                        move || {
                            let st = store.settings.get().split_tunnel;
                            SharedString::from(match st.mode {
                                SplitTunnelMode::AllApps => {
                                    if is_zh { "全部应用" } else { "All Apps" }.to_string()
                                }
                                SplitTunnelMode::BypassSelected => {
                                    if is_zh {
                                        format!("绕过 {} 个", st.bundle_ids.len())
                                    } else {
                                        format!("Bypass {}", st.bundle_ids.len())
                                    }
                                }
                                SplitTunnelMode::OnlySelected => {
                                    if is_zh {
                                        format!("仅代理 {} 个", st.bundle_ids.len())
                                    } else {
                                        format!("Only {}", st.bundle_ids.len())
                                    }
                                }
                            })
                        },
                        move || store.push_phone_route(PhoneRoute::SplitTunnel),
                    ));
                }

                let tunnel_footer = format!(
                    "{} · {}",
                    store.target_platform().display_name(),
                    if caps.is_single_tunnel() {
                        if is_zh {
                            "单活跃系统 VPN 隧道"
                        } else {
                            "Single Active System VPN Tunnel"
                        }
                    } else if is_zh {
                        "多隧道并发"
                    } else {
                        "Multi-Tunnel Concurrent"
                    }
                );

                let tunnel_group = phone_settings_group(
                    if is_zh {
                        "网络与隧道"
                    } else {
                        "Network & Tunnel"
                    },
                    Some(SharedString::from(tunnel_footer)),
                    tunnel_rows,
                );

                let security_group = phone_settings_group(
                    if is_zh {
                        "日志与数据"
                    } else {
                        "Logs & Data"
                    },
                    None,
                    vec![
                        phone_settings_nav_row(
                            "phone-settings-row-logs",
                            Icon::Terminal,
                            Some(Tone::Info),
                            if is_zh {
                                "运行日志与事件"
                            } else {
                                "Logs & Events"
                            },
                            move || {
                                let count = store.log_entries.with(|v| v.len());
                                let paused = store.log_paused.get();
                                SharedString::from(if is_zh {
                                    if paused {
                                        format!("已暂停 · {count} 条")
                                    } else if count == 0 {
                                        "实时日志与时间线".to_string()
                                    } else {
                                        format!("{count} 条日志")
                                    }
                                } else if paused {
                                    format!("Paused · {count}")
                                } else if count == 0 {
                                    "Live stream".to_string()
                                } else {
                                    format!("{count} entries")
                                })
                            },
                            move || store.push_phone_route(PhoneRoute::SettingsLogs),
                        ),
                        phone_settings_nav_row(
                            "phone-settings-row-privacy",
                            Icon::Shield,
                            Some(Tone::Relay),
                            if is_zh {
                                "隐私与数据备份"
                            } else {
                                "Privacy & Backup"
                            },
                            move || {
                                let vault = store.settings.get().privacy_vault;
                                SharedString::from(if vault {
                                    if is_zh {
                                        "隐私保险库已开启"
                                    } else {
                                        "Privacy Vault On"
                                    }
                                } else if is_zh {
                                    "备份与恢复"
                                } else {
                                    "Backup & Restore"
                                })
                            },
                            move || store.push_phone_route(PhoneRoute::SettingsPrivacy),
                        ),
                    ],
                );

                let about_group = phone_settings_group(
                    if is_zh { "关于" } else { "About" },
                    None,
                    vec![phone_settings_nav_row(
                        "phone-settings-row-about",
                        Icon::Info,
                        None,
                        if is_zh {
                            "关于 EasyTier"
                        } else {
                            "About EasyTier"
                        },
                        move || SharedString::from("v0.1.0"),
                        move || store.push_phone_route(PhoneRoute::About),
                    )],
                );

                view()
                    .test_id("phone-settings-list")
                    .w_full()
                    .px(px(space::PAGE_PHONE))
                    .pt(px(8.0))
                    .pb(px(24.0))
                    .gap(px(18.0))
                    .child(general_group)
                    .child(tunnel_group)
                    .child(security_group)
                    .child(about_group)
                    .into_element()
            })
        }))
        .into_element()
}

fn phone_settings_group(
    header: &'static str,
    footer: Option<SharedString>,
    rows: Vec<View>,
) -> View {
    let mut container = mobile_card();
    let count = rows.len();
    for (idx, row) in rows.into_iter().enumerate() {
        container = container.child(row);
        if idx + 1 < count {
            container = container.child(view().w_full().pl(px(60.0)).child(hairline()));
        }
    }

    let mut section = view()
        .w_full()
        .gap(px(6.0))
        .child(section_head(header, None))
        .child(container);
    if let Some(foot) = footer {
        section = section.child(
            text(foot)
                .px_1()
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
        );
    }
    section
}

fn phone_settings_nav_row(
    test_id_str: &'static str,
    glyph: Icon,
    badge_tone: Option<Tone>,
    title: &'static str,
    value_label: impl Fn() -> SharedString + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    let badge = view()
        .size(px(32.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .border_curve(BorderCurve::Continuous)
        .bg(move || match badge_tone {
            Some(Tone::Connected) => theme::primary_tint(),
            Some(tone) => theme::tone_colors(tone).1,
            None => theme::surface_inset(),
        })
        .child(icon(glyph, 16.0, move || match badge_tone {
            Some(Tone::Connected) => theme::accent_ink(),
            Some(tone) => theme::tone_colors(tone).0,
            None => theme::muted_fg(),
        }));

    view().w_full().child(
        button()
            .test_id(test_id_str)
            .on_press(on_press)
            .w_full()
            .min_h(px(54.0))
            .px_4()
            .py_2p5()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .bg(theme::transparent)
            .transition_colors()
            .duration(move || motion::transition_ms(130.0))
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
                        text(title)
                            .flex_1()
                            .min_w(px(0.0))
                            .number_of_lines(1)
                            .text_size(px(font_size::BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::fg),
                    ),
            )
            .child(
                view()
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        text(value_label)
                            .number_of_lines(1)
                            .text_size(px(12.5))
                            .text_color(theme::muted_fg),
                    )
                    .child(icon(Icon::ChevronRight, 15.0, theme::text_faint)),
            ),
    )
}

fn phone_radio_option_row(
    title: impl IntoReactive<SharedString>,
    subtitle: Option<SharedString>,
    selected: impl IntoReactive<bool>,
    on_select: impl Fn() + 'static,
) -> AnyElement {
    let title_rx = title.into_reactive();
    let sel_rx = selected.into_reactive();
    let sel_check = sel_rx.clone();

    let mut left = view().flex_1().min_w(px(0.0)).gap_0p5().child(
        text(move || title_rx.get())
            .number_of_lines(1)
            .text_size(px(font_size::BODY))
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

    button()
        .role(Some(AccessibilityRole::Radio))
        .selected(move || sel_rx.get())
        .on_press(on_select)
        .w_full()
        .min_h(px(50.0))
        .px_4()
        .py_2p5()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .bg(theme::transparent)
        .hover(|s| s.bg(theme::hover_wash))
        .active(|s| s.bg(theme::press_wash))
        .focus_visible(theme::focus_ring)
        .child(left)
        .child(when(
            move || sel_check.get(),
            move || icon(Icon::Check, 16.0, theme::accent_ink),
        ))
        .into_element()
}

/// Level-2 Phone pushed sub-page: Appearance Theme, Accent Color & Language (Radio `✓` groups).
pub fn phone_settings_appearance_page(store: AppStore) -> AnyElement {
    let lang_memo = computed(move || store.language());

    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(dynamic(move || {
            let is_zh = lang_memo.get() == Language::ZhCn;
            untracked(move || {
                let theme_group = inset_group(
                    Some(SharedString::from(if is_zh {
                        "外观主题"
                    } else {
                        "Appearance Theme"
                    })),
                    None,
                    vec![
                        phone_radio_option_row(
                            if is_zh { "跟随系统" } else { "System" },
                            None,
                            move || store.settings.get().theme == ThemeMode::System,
                            move || store.update_settings(|s| s.theme = ThemeMode::System),
                        ),
                        phone_radio_option_row(
                            if is_zh { "浅色模式" } else { "Light Mode" },
                            None,
                            move || store.settings.get().theme == ThemeMode::Light,
                            move || store.update_settings(|s| s.theme = ThemeMode::Light),
                        ),
                        phone_radio_option_row(
                            if is_zh { "深色模式" } else { "Dark Mode" },
                            None,
                            move || store.settings.get().theme == ThemeMode::Dark,
                            move || store.update_settings(|s| s.theme = ThemeMode::Dark),
                        ),
                    ],
                );

                let accent_group = inset_group(
                    Some(SharedString::from(if is_zh {
                        "主题强调色"
                    } else {
                        "Accent Color"
                    })),
                    None,
                    vec![
                        phone_radio_option_row(
                            if is_zh {
                                "NSH 草绿"
                            } else {
                                "NSH Grass-Green"
                            },
                            Some(SharedString::from(if is_zh {
                                "活力清新品牌主色"
                            } else {
                                "Default NSH Grass-Green accent"
                            })),
                            move || store.accent_citrus.get(),
                            move || {
                                store.accent_citrus.set(true);
                                apply_accent_preset(AccentPreset::Grass);
                            },
                        ),
                        phone_radio_option_row(
                            if is_zh {
                                "极简中性"
                            } else {
                                "Minimal Neutral"
                            },
                            Some(SharedString::from(if is_zh {
                                "低饱和度石墨墨色"
                            } else {
                                "Monochrome graphite ink"
                            })),
                            move || !store.accent_citrus.get(),
                            move || {
                                store.accent_citrus.set(false);
                                apply_accent_preset(AccentPreset::Neutral);
                            },
                        ),
                    ],
                );

                let language_group = inset_group(
                    Some(SharedString::from(if is_zh {
                        "界面语言"
                    } else {
                        "Language"
                    })),
                    None,
                    vec![
                        phone_radio_option_row(
                            "简体中文",
                            None,
                            move || store.settings.get().language == Language::ZhCn,
                            move || store.update_settings(|s| s.language = Language::ZhCn),
                        ),
                        phone_radio_option_row(
                            "English",
                            None,
                            move || store.settings.get().language == Language::EnUs,
                            move || store.update_settings(|s| s.language = Language::EnUs),
                        ),
                    ],
                );

                view()
                    .w_full()
                    .p(px(space::PAGE_PHONE))
                    .pb(move || px(safe_area().bottom.0 + 24.0))
                    .gap(px(18.0))
                    .child(theme_group)
                    .child(accent_group)
                    .child(language_group)
                    .into_element()
            })
        }))
        .into_element()
}

/// Level-2 Phone pushed sub-page: Tunnel Watchdog, Live View, Config Server & Core Log Level.
pub fn phone_settings_tunnel_page(store: AppStore) -> AnyElement {
    let caps = store.platform_caps();
    let config_server_draft = signal(store.settings.get_untracked().config_server_url);
    let lang_memo = computed(move || store.language());

    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(dynamic(move || {
            let is_zh = lang_memo.get() == Language::ZhCn;
            untracked(move || {
                let mut integration_rows: Vec<AnyElement> = vec![
                    view()
                        .px(px(16.0))
                        .child(switch_row(
                            if is_zh {
                                "Wi-Fi / 5G 切网自动重连"
                            } else {
                                "Auto-Reconnect on Wi-Fi / 5G"
                            },
                            Some(SharedString::from(if is_zh {
                                "切网时自动保持系统隧道不闪烁"
                            } else {
                                "Keep system tunnel alive seamlessly across handoffs"
                            })),
                            move || store.settings.get().harmony_network_watchdog,
                            false,
                            move |on| store.update_settings(|s| s.harmony_network_watchdog = on),
                        ))
                        .into_element(),
                ];

                if caps.supports_live_view {
                    integration_rows.push(
                        view()
                            .px(px(16.0))
                            .child(switch_row(
                                if is_zh {
                                    "HarmonyOS 实况窗"
                                } else {
                                    "HarmonyOS Live View"
                                },
                                Some(SharedString::from(if is_zh {
                                    "锁屏与胶囊实时显示上下行速率"
                                } else {
                                    "Show live RX/TX throughput on lock screen & capsule"
                                })),
                                move || store.settings.get().harmony_live_view,
                                false,
                                move |on| store.update_settings(|s| s.harmony_live_view = on),
                            ))
                            .into_element(),
                    );
                }

                if caps.low_memory_ext_budget_mb.is_some() {
                    integration_rows.push(
                        view()
                            .px(px(16.0))
                            .child(switch_row(
                                if is_zh {
                                    "低内存网络扩展模式"
                                } else {
                                    "Low-Memory Extension Mode"
                                },
                                Some(SharedString::from(if is_zh {
                                    "限制日志缓冲以防系统回收扩展"
                                } else {
                                    "Cap log buffer to stay within extension memory limit"
                                })),
                                move || store.settings.get().ios_low_memory_mode,
                                false,
                                move |on| store.update_settings(|s| s.ios_low_memory_mode = on),
                            ))
                            .into_element(),
                    );
                }

                integration_rows.push(
                    view()
                        .w_full()
                        .px(px(16.0))
                        .py(px(12.0))
                        .gap(px(8.0))
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    text(if is_zh {
                                        "配置服务器 (Web)"
                                    } else {
                                        "Config Server (Web)"
                                    })
                                    .text_size(px(font_size::BODY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::fg),
                                )
                                .child(status_pill(
                                    move || {
                                        if store.web_client_connected.get() {
                                            Tone::Connected
                                        } else {
                                            Tone::Neutral
                                        }
                                    },
                                    move || {
                                        SharedString::from(if store.web_client_connected.get() {
                                            if is_zh { "已绑定" } else { "Connected" }
                                        } else if is_zh {
                                            "未绑定"
                                        } else {
                                            "Not Linked"
                                        })
                                    },
                                    true,
                                )),
                        )
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    app_input(
                                        move || SharedString::from(config_server_draft.get()),
                                        if is_zh {
                                            "如 udp://x.x.x.x:22020/用户名"
                                        } else {
                                            "e.g. udp://host:22020/username"
                                        },
                                        false,
                                        true,
                                        move |v| config_server_draft.set(v),
                                    )
                                    .flex_1(),
                                )
                                .child(app_button_loading(
                                    ButtonKind::Primary,
                                    ButtonSize::Md,
                                    None,
                                    store.config_server_loading,
                                    if is_zh { "连接" } else { "Connect" },
                                    if is_zh { "连接中…" } else { "Connecting…" },
                                    move || {
                                        store.connect_config_server(
                                            config_server_draft.get_untracked(),
                                        );
                                    },
                                )),
                        )
                        .into_element(),
                );

                let integration_group = inset_group(
                    Some(SharedString::from(if is_zh {
                        "连接保持与系统集成"
                    } else {
                        "Connection & System Integration"
                    })),
                    None,
                    integration_rows,
                );

                let log_levels: [(LogLevel, &'static str, &'static str); 5] = [
                    (LogLevel::Off, "关闭", "Off"),
                    (LogLevel::Error, "错误", "Error"),
                    (LogLevel::Warn, "警告", "Warn"),
                    (LogLevel::Info, "信息", "Info"),
                    (LogLevel::Debug, "调试", "Debug"),
                ];
                let log_rows: Vec<AnyElement> = log_levels
                    .into_iter()
                    .map(|(lvl, zh_lbl, en_lbl)| {
                        phone_radio_option_row(
                            if is_zh { zh_lbl } else { en_lbl },
                            None,
                            move || {
                                let cur = store.settings.get().core_log_level;
                                if lvl == LogLevel::Debug {
                                    matches!(cur, LogLevel::Debug | LogLevel::Trace)
                                } else {
                                    cur == lvl
                                }
                            },
                            move || store.update_settings(|s| s.core_log_level = lvl),
                        )
                    })
                    .collect();

                let log_group = inset_group(
                    Some(SharedString::from(if is_zh {
                        "核心日志级别"
                    } else {
                        "Core Log Level"
                    })),
                    None,
                    log_rows,
                );

                view()
                    .w_full()
                    .p(px(space::PAGE_PHONE))
                    .pb(move || px(safe_area().bottom.0 + 24.0))
                    .gap(px(18.0))
                    .child(integration_group)
                    .child(log_group)
                    .into_element()
            })
        }))
        .into_element()
}

/// Level-2 Phone pushed sub-page: Privacy Vault & JSON Backup / Restore.
pub fn phone_settings_privacy_page(store: AppStore) -> AnyElement {
    let caps = store.platform_caps();
    let lang_memo = computed(move || store.language());

    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(dynamic(move || {
            let is_zh = lang_memo.get() == Language::ZhCn;
            untracked(move || {
                let privacy_group = inset_group(
                    Some(SharedString::from(if is_zh {
                        "隐私保护"
                    } else {
                        "Privacy Protection"
                    })),
                    None,
                    vec![
                        view()
                            .px(px(16.0))
                            .child(switch_row(
                                if is_zh {
                                    "隐私保险库"
                                } else {
                                    "Privacy Vault"
                                },
                                Some(SharedString::from(if is_zh {
                                    "隐藏公网 IP、密钥与节点地址"
                                } else {
                                    "Mask public IPs, secrets, and peer endpoints"
                                })),
                                move || store.settings.get().privacy_vault,
                                false,
                                move |on| store.update_settings(|s| s.privacy_vault = on),
                            ))
                            .into_element(),
                    ],
                );

                let backup_group = inset_group(
                    Some(SharedString::from(if is_zh {
                        "配置备份与恢复"
                    } else {
                        "Backup & Restore"
                    })),
                    None,
                    vec![
                        inset_disclosure_row(
                            Some(Icon::Download),
                            if is_zh {
                                "导出全量备份 (JSON)"
                            } else {
                                "Export Backup (JSON)"
                            },
                            if is_zh {
                                "复制到剪贴板"
                            } else {
                                "Copy to Clipboard"
                            },
                            move || export_backup_action(store),
                        )
                        .into_element(),
                        inset_disclosure_row(
                            Some(Icon::Upload),
                            if is_zh {
                                "导入备份文件 (JSON)"
                            } else {
                                "Import Backup (JSON)"
                            },
                            if is_zh { "选择文件" } else { "Choose File" },
                            move || import_backup_action(store),
                        )
                        .into_element(),
                    ],
                );

                view()
                    .w_full()
                    .p(px(space::PAGE_PHONE))
                    .pb(move || px(safe_area().bottom.0 + 24.0))
                    .gap(px(18.0))
                    .child(privacy_group)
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
                    ))
                    .child(backup_group)
                    .into_element()
            })
        }))
        .into_element()
}

// ============================================================================
// Shared Sub-Sections & Actions
// ============================================================================

fn split_tunnel_section(store: AppStore, is_phone: bool) -> View {
    store.ensure_installed_apps_loaded();

    let is_zh = store.language() == Language::ZhCn;
    let is_harmony = store.target_platform().is_harmonyos();
    let manual_draft = signal(String::new());
    let manual_error = signal(None::<String>);
    let app_search = signal(String::new());

    let submit_manual = move || {
        let raw = manual_draft.get_untracked();
        match store.add_split_tunnel_bundle_ids(&raw) {
            Ok(_) => {
                batch(|| {
                    manual_draft.set(String::new());
                    manual_error.set(None);
                });
            }
            Err(err) => {
                manual_error.set(Some(err));
            }
        }
    };

    let surface = move || {
        if is_phone {
            mobile_card()
        } else {
            card().overflow_hidden()
        }
    };

    let active_rules_panel = when(
        move || store.settings.get().split_tunnel.mode != SplitTunnelMode::AllApps,
        move || {
            // 1. OS-restriction notice whenever the platform restricts installed app enumeration.
            let unavailable_notice = when(
        move || {
            matches!(
                store.installed_apps.get(),
                InstalledAppsState::Restricted { .. }
            )
        },
        move || {
            let refresh_action: Option<AnyElement> = (!is_harmony).then(|| {
                app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Sm,
                    Icon::Refresh,
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "重试获取"
                        } else {
                            "Retry"
                        })
                    },
                    move || store.refresh_installed_apps(),
                )
                .test_id("split-tunnel-refresh-btn")
                .into_element()
            });

            alert_banner(
                Tone::Info,
                move || {
                    let zh = store.language() == Language::ZhCn;
                    let has_partial = matches!(
                        store.installed_apps.get(),
                        InstalledAppsState::Restricted { ref detected, .. } if !detected.is_empty()
                    );
                    SharedString::from(if is_harmony {
                        if zh {
                            "受 HarmonyOS 系统权限限制，三方应用无法获取设备已安装应用列表。请在下方手动输入目标应用的包名（Bundle Name，如 com.huawei.hmos.browser、com.tencent.wechat）。"
                        } else {
                            "HarmonyOS restricts third-party apps from reading installed apps. Enter target Bundle Names manually below (e.g. com.huawei.hmos.browser, com.tencent.wechat)."
                        }
                    } else if has_partial {
                        if zh {
                            "系统仅返回了部分可见应用；未显示的应用可在下方手动输入包名添加。"
                        } else {
                            "Only partially visible apps were returned by the OS; enter any unlisted package name manually below."
                        }
                    } else if zh {
                        "当前系统未返回已安装应用列表（可能受应用可见性限制）。请手动输入应用包名（Package Name，如 com.android.chrome、com.tencent.mm）。"
                    } else {
                        "Installed apps could not be enumerated on this device. Enter package names manually below (e.g. com.android.chrome, com.tencent.mm)."
                    })
                },
                refresh_action,
            )
            .test_id("split-tunnel-unavailable-notice")
        },
    );

    // 2. Manual Bundle Name / Package Name entry (available on ALL split-tunnel platforms).
    let manual_card = surface()
        .test_id("split-tunnel-manual-card")
        .p(px(14.0))
        .gap(px(8.0))
        .child(
            text(move || {
                if store.language() == Language::ZhCn {
                    if is_harmony {
                        "手动添加应用包名 (Bundle Name)"
                    } else {
                        "手动添加应用包名 (Package Name)"
                    }
                } else if is_harmony {
                    "Add App Bundle Name Manually"
                } else {
                    "Add App Package Name Manually"
                }
            })
            .text_size(px(font_size::CONTROL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::fg),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    app_validated_input(
                        move || SharedString::from(manual_draft.get()),
                        move || {
                            SharedString::from(if store.language() == Language::ZhCn {
                                if is_harmony {
                                    "如 com.tencent.wechat（逗号/换行可批量）"
                                } else {
                                    "如 com.android.chrome（逗号/换行可批量）"
                                }
                            } else if is_harmony {
                                "e.g. com.tencent.wechat (comma or newline)"
                            } else {
                                "e.g. com.android.chrome (comma or newline)"
                            })
                        },
                        false,
                        true,
                        move || manual_error.get().map(SharedString::from),
                        move |v| {
                            batch(|| {
                                manual_draft.set(v);
                                if manual_error.get_untracked().is_some() {
                                    manual_error.set(None);
                                }
                            });
                        },
                    )
                    .test_id("split-tunnel-bundle-input")
                    .flex_1()
                    .min_w(px(0.0)),
                )
                .child(
                    app_button_icon(
                        ButtonKind::Primary,
                        ButtonSize::Md,
                        Icon::Plus,
                        move || {
                            SharedString::from(if store.language() == Language::ZhCn {
                                "添加"
                            } else {
                                "Add"
                            })
                        },
                        submit_manual,
                    )
                    .test_id("split-tunnel-add-btn"),
                ),
        )
        .child(when(
            move || manual_error.get().is_some(),
            move || {
                view()
                    .test_id("split-tunnel-bundle-error")
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0))
                    .child(icon(Icon::AlertCircle, 12.5, theme::status_error))
                    .child(
                        text(move || manual_error.get().unwrap_or_default())
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(font_size::MICRO))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::status_error),
                    )
            },
        ))
        .child(
            text(move || {
                if store.language() == Language::ZhCn {
                    "提示：支持一次粘贴多个包名，使用逗号、分号或换行分隔；留空时该分流列表不生效。"
                } else {
                    "Tip: Paste multiple package IDs separated by commas, semicolons, or newlines."
                }
            })
            .text_size(px(font_size::MICRO))
            .text_color(theme::muted_fg),
        );

    // 3. Configured Target Apps list (`settings.split_tunnel.bundle_ids`) — always visible & removable.
    let configured_ids = computed(move || store.settings.get().split_tunnel.bundle_ids);
    let configured_empty = computed(move || configured_ids.with(|v| v.is_empty()));

    let lookup_app_name = move |bundle_id: &str| -> Option<String> {
        store.installed_apps.with(|state| {
            let list: &[InstalledAppEntry] = match state {
                InstalledAppsState::Loaded(v) => v,
                InstalledAppsState::Restricted { detected, .. } => detected,
                InstalledAppsState::Loading => &[],
            };
            list.iter()
                .find(|entry| entry.bundle_id == bundle_id)
                .map(|entry| entry.display_name.clone())
        })
    };

    let selected_section = view()
        .test_id("split-tunnel-selected-list")
        .w_full()
        .gap(px(8.0))
        .child(section_head(
            move || {
                let count = configured_ids.with(|v| v.len());
                SharedString::from(if store.language() == Language::ZhCn {
                    format!("已配置应用 ({count})")
                } else {
                    format!("Configured Apps ({count})")
                })
            },
            Some(
                when(
                    move || !configured_empty.get(),
                    move || {
                        app_button(
                            ButtonKind::Ghost,
                            ButtonSize::Xs,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "清空"
                                } else {
                                    "Clear"
                                })
                            },
                            move || store.clear_split_tunnel_bundle_ids(),
                        )
                        .test_id("split-tunnel-clear-all-btn")
                    },
                )
                .into_element(),
            ),
        ))
        .child(
            when(configured_empty, move || {
                surface().p(px(14.0)).child(
                    text(move || {
                        if store.language() == Language::ZhCn {
                            "尚未添加任何应用包名。可在上方手动输入添加，或从已检测应用列表勾选。"
                        } else {
                            "No apps configured yet. Add a bundle/package ID above or select from detected apps."
                        }
                    })
                    .text_size(px(font_size::CAPTION))
                    .text_color(theme::muted_fg),
                )
            })
            .otherwise(move || {
                surface().p(px(8.0)).gap(px(4.0)).child(each(
                    move || configured_ids.get(),
                    |id| id.clone(),
                    move |id_sig, _| {
                        let bid_remove = id_sig.get_untracked();
                        let bid_title = bid_remove.clone();
                        let bid_mono = bid_remove.clone();
                        let bid_is_custom = bid_remove.clone();
                        let bid_has_name = bid_remove.clone();
                        view()
                            .test_id("split-tunnel-selected-row")
                            .w_full()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(radius::INSET))
                            .bg(theme::surface_inset)
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap(px(2.0))
                                    .child(
                                        view()
                                            .w_full()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                text(move || {
                                                    lookup_app_name(&bid_title)
                                                        .unwrap_or_else(|| bid_title.clone())
                                                })
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .number_of_lines(1)
                                                .text_size(px(font_size::CONTROL))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::fg),
                                            )
                                            .child(when(
                                                move || lookup_app_name(&bid_is_custom).is_none(),
                                                move || {
                                                    status_pill(
                                                        Tone::Neutral,
                                                        move || {
                                                            SharedString::from(
                                                                if store.language()
                                                                    == Language::ZhCn
                                                                {
                                                                    "手动"
                                                                } else {
                                                                    "Custom"
                                                                },
                                                            )
                                                        },
                                                        false,
                                                    )
                                                },
                                            )),
                                    )
                                    .child(when(
                                        move || lookup_app_name(&bid_has_name).is_some(),
                                        move || {
                                            text(bid_mono.clone())
                                                .number_of_lines(1)
                                                .font_family(mono_font())
                                                .text_size(px(font_size::MICRO))
                                                .text_color(theme::muted_fg)
                                        },
                                    )),
                            )
                            .child(
                                icon_button(
                                    Icon::Trash,
                                    ButtonKind::Ghost,
                                    true,
                                    SharedString::from("Remove app"),
                                    move || store.remove_split_tunnel_bundle_id(&bid_remove),
                                )
                                .test_id("split-tunnel-remove-btn"),
                            )
                    },
                ))
            }),
        );

    // 4. OS-provided Installed Apps Picker (only rendered when OS actually returns apps or is loading).
    let os_apps = computed(move || match store.installed_apps.get() {
        InstalledAppsState::Loaded(v) => v,
        InstalledAppsState::Restricted { detected, .. } => detected,
        InstalledAppsState::Loading => Vec::new(),
    });
    let is_loading_apps =
        computed(move || matches!(store.installed_apps.get(), InstalledAppsState::Loading));
    let has_os_apps = computed(move || !os_apps.with(|v| v.is_empty()));
    let filtered_os_apps = computed(move || {
        let kw = app_search.get().trim().to_ascii_lowercase();
        os_apps.with(|list| {
            list.iter()
                .filter(|app| {
                    kw.is_empty()
                        || app.display_name.to_ascii_lowercase().contains(&kw)
                        || app.bundle_id.to_ascii_lowercase().contains(&kw)
                })
                .cloned()
                .collect::<Vec<_>>()
        })
    });

    let os_apps_picker = when(is_loading_apps, move || {
        surface()
            .test_id("split-tunnel-loading")
            .p(px(14.0))
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(loading_spinner(14.0, theme::status_info))
            .child(
                text(move || {
                    if store.language() == Language::ZhCn {
                        "正在获取已安装应用列表…"
                    } else {
                        "Loading installed apps…"
                    }
                })
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
            )
    })
    .otherwise(move || {
        when(has_os_apps, move || {
            view()
                .test_id("split-tunnel-installed-list")
                .w_full()
                .gap(px(8.0))
                .child(section_head(
                    move || {
                        let count = os_apps.with(|v| v.len());
                        SharedString::from(if store.language() == Language::ZhCn {
                            format!("设备已安装应用 ({count})")
                        } else {
                            format!("Installed Apps ({count})")
                        })
                    },
                    Some(
                        app_button_icon(
                            ButtonKind::Ghost,
                            ButtonSize::Xs,
                            Icon::Refresh,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "刷新"
                                } else {
                                    "Refresh"
                                })
                            },
                            move || store.refresh_installed_apps(),
                        )
                        .test_id("split-tunnel-refresh-btn")
                        .into_element(),
                    ),
                ))
                .child(
                    surface()
                        .p(px(12.0))
                        .gap(px(8.0))
                        .child(
                            app_input(
                                move || SharedString::from(app_search.get()),
                                move || {
                                    SharedString::from(if store.language() == Language::ZhCn {
                                        "按应用名或包名搜索…"
                                    } else {
                                        "Search by app name or package ID…"
                                    })
                                },
                                false,
                                false,
                                move |v| app_search.set(v),
                            )
                            .test_id("split-tunnel-app-search"),
                        )
                        .child(
                            scroll()
                                .w_full()
                                .max_h(px(280.0))
                                .child(view().w_full().gap(px(6.0)).child(each(
                                    move || filtered_os_apps.get(),
                                    |app| app.bundle_id.clone(),
                                    move |app_sig, _| {
                                        let bid = app_sig.with_untracked(|a| a.bundle_id.clone());
                                        let bid_toggle = bid.clone();
                                        let title =
                                            app_sig.with_untracked(|a| a.display_name.clone());
                                        let sub = bid.clone();
                                        app_checkbox(
                                            SharedString::from(title),
                                            Some(SharedString::from(sub)),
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
                                                        if !s.split_tunnel.bundle_ids.contains(&target)
                                                        {
                                                            s.split_tunnel.bundle_ids.push(target);
                                                        }
                                                    } else {
                                                        s.split_tunnel
                                                            .bundle_ids
                                                            .retain(|id| id != &target);
                                                    }
                                                });
                                            },
                                        )
                                    },
                                ))),
                        ),
                )
        })
    });

            view()
                .w_full()
                .gap(px(14.0))
                .child(unavailable_notice)
                .child(manual_card)
                .child(selected_section)
                .child(os_apps_picker)
        },
    );

    if is_phone {
        let mode_group = inset_group(
            Some(SharedString::from(if is_zh {
                "分流模式"
            } else {
                "Split Tunnel Mode"
            })),
            None,
            vec![
                phone_radio_option_row(
                    if is_zh { "全部应用" } else { "All Apps" },
                    Some(SharedString::from(if is_zh {
                        "所有应用流量按路由表走虚拟专网"
                    } else {
                        "Route all app traffic through the virtual mesh"
                    })),
                    move || store.settings.get().split_tunnel.mode == SplitTunnelMode::AllApps,
                    move || {
                        store.update_settings(|s| s.split_tunnel.mode = SplitTunnelMode::AllApps)
                    },
                ),
                phone_radio_option_row(
                    if is_zh {
                        "绕过所选应用"
                    } else {
                        "Bypass Selected Apps"
                    },
                    Some(SharedString::from(if is_zh {
                        "列表中的应用直连物理网络，不经过 VPN"
                    } else {
                        "Listed apps bypass the VPN tunnel"
                    })),
                    move || {
                        store.settings.get().split_tunnel.mode == SplitTunnelMode::BypassSelected
                    },
                    move || {
                        store.update_settings(|s| {
                            s.split_tunnel.mode = SplitTunnelMode::BypassSelected
                        })
                    },
                ),
                phone_radio_option_row(
                    if is_zh {
                        "仅代理所选应用"
                    } else {
                        "Only Selected Apps"
                    },
                    Some(SharedString::from(if is_zh {
                        "仅列表中的应用接入虚拟专网"
                    } else {
                        "Only listed apps use the VPN tunnel"
                    })),
                    move || store.settings.get().split_tunnel.mode == SplitTunnelMode::OnlySelected,
                    move || {
                        store.update_settings(|s| {
                            s.split_tunnel.mode = SplitTunnelMode::OnlySelected
                        })
                    },
                ),
            ],
        );

        return view()
            .w_full()
            .gap(px(16.0))
            .child(mode_group)
            .child(active_rules_panel);
    }

    let mode_card = card().p(px(14.0)).child(segmented_control(
        vec![
            SegmentOption::new("all", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "全部应用"
                } else {
                    "All Apps"
                })
            }),
            SegmentOption::new("bypass", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "绕过所选"
                } else {
                    "Bypass Selected"
                })
            }),
            SegmentOption::new("only", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "仅代理所选"
                } else {
                    "Only Selected"
                })
            }),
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
    ));

    view()
        .w_full()
        .gap(px(10.0))
        .child(section_head(
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "应用分流"
                } else {
                    "App Split Tunneling"
                })
            },
            None,
        ))
        .child(mode_card)
        .child(active_rules_panel)
}

fn about_section(store: AppStore, is_phone: bool) -> View {
    let is_zh = store.language() == Language::ZhCn;
    let brand_hero = (if is_phone {
        mobile_card().relative().px(px(20.0)).py(px(22.0))
    } else {
        card().relative().overflow_hidden().px(px(20.0)).py(px(20.0))
    })
    .items_center()
    .gap(px(8.0))
    .child(
        view()
            .absolute()
            .top(px(-70.0))
            .right(px(-60.0))
            .w(px(240.0))
            .h(px(180.0))
            .rounded_full()
            .bg_radial()
            .gradient_from(theme::hero_aura)
            .gradient_to(theme::transparent)
            .pointer_events(PointerEvents::None),
    )
    .child(
        view()
            .size(px(56.0))
            .rounded(px(15.0))
            .border_curve(BorderCurve::Continuous)
            .bg(theme::primary_tint)
            .border_1()
            .border_color(theme::surface_line)
            .items_center()
            .justify_center()
            .child(icon(Icon::Network, 25.0, theme::accent_ink)),
    )
    .child(
        text("EasyTier")
            .text_size(px(18.0))
            .font_weight(FontWeight::BOLD)
            .letter_spacing(px(-0.25))
            .text_color(theme::fg),
    )
    .child(
        text(if is_zh {
            "去中心化加密异地组网与虚拟专网"
        } else {
            "Decentralized Encrypted Mesh VPN"
        })
        .text_size(px(font_size::CAPTION))
        .text_color(theme::muted_fg),
    )
    .child(status_pill(
        Tone::Connected,
        SharedString::from(format!(
            "GUI v{} · Core v{EASYTIER_COMPAT_VERSION}",
            env!("CARGO_PKG_VERSION")
        )),
        true,
    ));

    let row_px = if is_phone { 16.0 } else { 14.0 };
    let mut actions_row = view()
        .px(px(row_px))
        .py(px(10.0))
        .flex_row()
        .flex_wrap()
        .gap(px(8.0));

    // Update checking is strictly supported & displayed on Windows, Linux, and macOS only
    // (never supported or shown on HarmonyOS, iOS, or Android).
    #[cfg(all(
        feature = "update",
        any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )
    ))]
    if store.supports_app_updates() {
        actions_row = actions_row.child(desktop_check_update_button(store));
    }

    actions_row = actions_row.child(app_button_icon(
        ButtonKind::Ghost,
        ButtonSize::Sm,
        Icon::ExternalLink,
        if is_zh { "访问官网" } else { "Website" },
        move || {
            store.spawn_app(async move {
                let _ = open_url("https://easytier.cn").await;
            });
        },
    ));

    let rows: Vec<AnyElement> = vec![
        view()
            .px(px(row_px))
            .py(px(4.0))
            .child(kv_row("EasyTier", format!("v{}", env!("CARGO_PKG_VERSION")), true))
            .into_element(),
        view()
            .px(px(row_px))
            .py(px(4.0))
            .child(kv_row(
                if is_zh { "核心版本" } else { "Core Version" },
                format!("v{EASYTIER_COMPAT_VERSION}"),
                true,
            ))
            .into_element(),
        view()
            .px(px(row_px))
            .py(px(4.0))
            .child(kv_row(
                if is_zh { "当前平台" } else { "Platform" },
                store.target_platform().display_name(),
                false,
            ))
            .into_element(),
        view()
            .px(px(row_px))
            .py(px(4.0))
            .child(kv_row(
                if is_zh { "开源协议" } else { "License" },
                "LGPL-3.0",
                false,
            ))
            .into_element(),
        actions_row.into_element(),
    ];

    view()
        .w_full()
        .gap(px(14.0))
        .child(brand_hero)
        .child(
            view()
                .w_full()
                .gap(px(8.0))
                .child(section_head(
                    if is_zh {
                        "关于 EasyTier"
                    } else {
                        "About EasyTier"
                    },
                    None,
                ))
                .child(grouped_card(rows, is_phone)),
        )
}

#[cfg(all(
    feature = "update",
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )
))]
fn desktop_check_update_button(store: AppStore) -> AnyElement {
    let btn = button()
        .test_id("about-check-update-btn")
        .on_press(move || {
            match store.app_update_state.get_untracked() {
                AppUpdateState::Available(_)
                | AppUpdateState::Downloading { .. }
                | AppUpdateState::Installing { .. }
                | AppUpdateState::ReadyToRestart { .. } => {
                    store.open_app_update_modal();
                }
                AppUpdateState::Checking => {}
                AppUpdateState::Idle
                | AppUpdateState::UpToDate { .. }
                | AppUpdateState::Failed { .. } => {
                    store.check_app_update(true);
                }
            }
        })
        .disabled(move || matches!(store.app_update_state.get(), AppUpdateState::Checking))
        .h(px(24.0))
        .px(px(8.0))
        .rounded(px(radius::CONTROL))
        .border_curve(BorderCurve::Continuous)
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .bg(move || match store.app_update_state.get() {
            AppUpdateState::Available(_) | AppUpdateState::ReadyToRestart { .. } => {
                theme::primary_tint()
            }
            _ => theme::surface_raised(),
        })
        .border_1()
        .border_color(move || match store.app_update_state.get() {
            AppUpdateState::Available(_) | AppUpdateState::ReadyToRestart { .. } => {
                theme::primary_border()
            }
            _ => theme::surface_line(),
        })
        .hover(|s| s.bg(theme::raised_hover))
        .active(|s| s.opacity(0.9))
        .disabled_style(|s| s.opacity(0.6))
        .child(
            when(
                move || store.app_update_state.with(AppUpdateState::is_busy),
                || loading_spinner(12.0, theme::accent_ink),
            )
            .otherwise(move || {
                icon(Icon::Refresh, 13.0, move || match store.app_update_state.get() {
                    AppUpdateState::Available(_) | AppUpdateState::ReadyToRestart { .. } => {
                        theme::accent_ink()
                    }
                    _ => theme::fg(),
                })
            }),
        )
        .child(
            text(move || match store.app_update_state.get() {
                AppUpdateState::Checking => SharedString::from(store.t("update.checking")),
                AppUpdateState::Available(info) => SharedString::from(store.t_fmt(
                    "update.available_badge",
                    &[("version", info.latest_version.as_str())],
                )),
                AppUpdateState::Downloading { .. } => {
                    SharedString::from(store.t("update.downloading_simple"))
                }
                AppUpdateState::Installing { .. } => {
                    SharedString::from(store.t("update.installing"))
                }
                AppUpdateState::ReadyToRestart { .. } => {
                    SharedString::from(store.t("update.restart_now"))
                }
                AppUpdateState::Idle
                | AppUpdateState::UpToDate { .. }
                | AppUpdateState::Failed { .. } => SharedString::from(store.t("update.check")),
            })
            .number_of_lines(1)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || match store.app_update_state.get() {
                AppUpdateState::Available(_) | AppUpdateState::ReadyToRestart { .. } => {
                    theme::accent_ink()
                }
                _ => theme::fg(),
            }),
        );
    btn.into_element()
}

/// Desktop-only (`Windows` / `Linux` / `macOS`) Software Update dialog body.
#[cfg(all(
    feature = "update",
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )
))]
pub fn app_update_modal(store: AppStore) -> View {
    view()
        .test_id("app-update-modal")
        .w_full()
        .child(dynamic(move || {
            let state = store.app_update_state.get();
            let Some(info) = state.info().cloned() else {
                let status_text = match &state {
                    AppUpdateState::Checking => store.t("update.checking").to_owned(),
                    AppUpdateState::UpToDate { current_version } => {
                        store.t_fmt("update.up_to_date", &[("version", current_version)])
                    }
                    AppUpdateState::Failed { message, .. } => {
                        store.t_fmt("update.check_failed", &[("err", message)])
                    }
                    _ => format!("EasyTier v{}", env!("CARGO_PKG_VERSION")),
                };
                let is_checking = matches!(state, AppUpdateState::Checking);
                return view()
                    .w_full()
                    .gap(px(14.0))
                    .child(
                        view()
                            .w_full()
                            .p(px(14.0))
                            .rounded(px(radius::CARD))
                            .bg(theme::surface_inset)
                            .border_1()
                            .border_color(theme::surface_line)
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .children(is_checking.then(|| loading_spinner(15.0, theme::accent_ink)))
                            .child(
                                text(status_text)
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(font_size::BODY))
                                    .text_color(theme::fg),
                            ),
                    )
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(px(8.0))
                            .child(app_button(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("update.close")),
                                move || store.close_modal(),
                            ))
                            .child(
                                app_button(
                                    ButtonKind::Primary,
                                    ButtonSize::Md,
                                    move || SharedString::from(store.t("update.check")),
                                    move || store.check_app_update(true),
                                )
                                .disabled(is_checking),
                            ),
                    )
                    .into_element();
            };

            let version_delta = store.t_fmt(
                "update.version_change",
                &[
                    ("current", info.current_version.as_str()),
                    ("latest", info.latest_version.as_str()),
                ],
            );
            let can_self_update = info.can_self_update();
            let capability_hint = if can_self_update {
                store.t("update.self_update_hint")
            } else {
                store.t("update.external_hint")
            };
            let asset_summary = match (info.asset_name(), info.asset_size()) {
                (Some(name), Some(bytes)) => Some(format!("{name} · {}", format_bytes(bytes))),
                (Some(name), None) => Some(name.to_owned()),
                _ => None,
            };
            let notes_text = if info.release_notes.trim().is_empty() {
                store.t("update.no_notes").to_owned()
            } else {
                info.release_notes.clone()
            };

            let mut header_card = view()
                .w_full()
                .p(px(14.0))
                .gap(px(8.0))
                .rounded(px(radius::CARD))
                .bg(theme::surface_inset)
                .border_1()
                .border_color(theme::surface_line)
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            text(info.release_name.clone())
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::fg),
                        )
                        .child(
                            view()
                                .test_id("app-update-version-badge")
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded_full()
                                .bg(theme::primary_tint)
                                .border_1()
                                .border_color(theme::primary_border)
                                .child(
                                    text(version_delta)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::accent_ink),
                                ),
                        ),
                )
                .child(
                    text(capability_hint)
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::muted_fg),
                );

            if let Some(asset_line) = asset_summary {
                header_card = header_card.child(
                    text(asset_line)
                        .text_size(px(11.0))
                        .text_color(theme::muted_fg),
                );
            }

            let notes_card = view()
                .w_full()
                .gap(px(6.0))
                .child(
                    text(move || store.t("update.release_notes"))
                        .text_size(px(font_size::CAPTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::muted_fg),
                )
                .child(
                    view()
                        .w_full()
                        .rounded(px(radius::CONTROL))
                        .bg(theme::surface_inset)
                        .border_1()
                        .border_color(theme::surface_line)
                        .p(px(12.0))
                        .overflow_hidden()
                        .child(
                            scroll().w_full().max_h(px(180.0)).child(
                                text(notes_text)
                                    .w_full()
                                    .text_size(px(font_size::BODY))
                                    .text_color(theme::fg),
                            ),
                        ),
                );

            let status_section: Option<View> = match &state {
                AppUpdateState::Downloading {
                    downloaded, total, ..
                } => {
                    let (progress_label, ratio) = match total {
                        Some(tot) if *tot > 0 => {
                            let pct =
                                ((*downloaded as f64 / *tot as f64) * 100.0).clamp(0.0, 100.0);
                            let label = format!(
                                "{:.0}% ({} / {})",
                                pct,
                                format_bytes(*downloaded),
                                format_bytes(*tot)
                            );
                            (label, (pct as f32).clamp(2.0, 100.0))
                        }
                        _ => (format_bytes(*downloaded), 25.0),
                    };
                    let msg = store.t_fmt("update.downloading", &[("progress", &progress_label)]);
                    Some(
                        view()
                            .w_full()
                            .p(px(12.0))
                            .gap(px(8.0))
                            .rounded(px(radius::CONTROL))
                            .bg(theme::primary_tint)
                            .border_1()
                            .border_color(theme::primary_border)
                            .child(
                                view()
                                    .w_full()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(loading_spinner(14.0, theme::accent_ink))
                                    .child(
                                        text(msg)
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .text_size(px(font_size::CAPTION))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::accent_ink),
                                    ),
                            )
                            .child(
                                view()
                                    .w_full()
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(theme::surface_inset)
                                    .overflow_hidden()
                                    .child(
                                        view()
                                            .h_full()
                                            .w(percentage(ratio))
                                            .rounded_full()
                                            .bg(theme::primary),
                                    ),
                            ),
                    )
                }
                AppUpdateState::Installing { .. } => Some(
                    view()
                        .w_full()
                        .p(px(12.0))
                        .rounded(px(radius::CONTROL))
                        .bg(theme::primary_tint)
                        .border_1()
                        .border_color(theme::primary_border)
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(loading_spinner(14.0, theme::accent_ink))
                        .child(
                            text(move || store.t("update.installing"))
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(font_size::CAPTION))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::accent_ink),
                        ),
                ),
                AppUpdateState::ReadyToRestart { relaunch, .. } => {
                    let banner_key = match relaunch {
                        RelaunchStrategy::WindowsInstallerLaunched => "update.installer_launched",
                        RelaunchStrategy::NshRestart | RelaunchStrategy::LinuxAppImage(_) => {
                            "update.ready_restart"
                        }
                    };
                    Some(
                        view()
                            .w_full()
                            .p(px(12.0))
                            .rounded(px(radius::CONTROL))
                            .bg(theme::primary_tint)
                            .border_1()
                            .border_color(theme::primary_border)
                            .child(
                                text(move || store.t(banner_key))
                                    .text_size(px(font_size::CAPTION))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::accent_ink),
                            ),
                    )
                }
                AppUpdateState::Failed { message, .. } => Some(
                    view()
                        .w_full()
                        .p(px(12.0))
                        .rounded(px(radius::CONTROL))
                        .bg(theme::status_error_tint)
                        .child(
                            text(message.clone())
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::status_error),
                        ),
                ),
                _ => None,
            };

            let footer = match &state {
                AppUpdateState::Downloading { .. } => view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            move || SharedString::from(store.t("action.cancel")),
                            move || store.cancel_app_update(),
                        )
                        .test_id("app-update-cancel-btn"),
                    ),
                AppUpdateState::Installing { .. } => view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        app_button(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            move || SharedString::from(store.t("update.installing")),
                            || {},
                        )
                        .disabled(true),
                    ),
                AppUpdateState::ReadyToRestart { relaunch, .. } => match relaunch {
                    RelaunchStrategy::WindowsInstallerLaunched => view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .child(app_button(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            move || SharedString::from(store.t("update.done")),
                            move || store.close_modal(),
                        )),
                    RelaunchStrategy::NshRestart | RelaunchStrategy::LinuxAppImage(_) => view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .child(app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            move || SharedString::from(store.t("update.later")),
                            move || store.close_modal(),
                        ))
                        .child(
                            app_button(
                                ButtonKind::Primary,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("update.restart_now")),
                                move || store.restart_for_app_update(),
                            )
                            .test_id("app-update-restart-btn"),
                        ),
                },
                _ => {
                    let release_url = info.release_url.clone();
                    let external_url = info.primary_external_url().to_owned();
                    let show_separate_release_btn = can_self_update || external_url != release_url;
                    let mut row = view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            app_button(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("update.later")),
                                move || store.close_modal(),
                            )
                            .test_id("app-update-later-btn"),
                        );

                    if show_separate_release_btn {
                        let rel = release_url.clone();
                        row = row.child(
                            app_button(
                                ButtonKind::Ghost,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("update.view_release")),
                                move || store.open_app_update_url(rel.clone()),
                            )
                            .test_id("app-update-release-btn"),
                        );
                    }

                    if can_self_update {
                        row = row.child(
                            app_button(
                                ButtonKind::Primary,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("update.install_now")),
                                move || store.start_app_self_update(),
                            )
                            .test_id("app-update-install-btn"),
                        );
                    } else {
                        let dl = external_url.clone();
                        row = row.child(
                            app_button(
                                ButtonKind::Primary,
                                ButtonSize::Md,
                                move || SharedString::from(store.t("update.download")),
                                move || store.open_app_update_url(dl.clone()),
                            )
                            .test_id("app-update-download-btn"),
                        );
                    }
                    row
                }
            };

            let mut col = view()
                .w_full()
                .gap(px(14.0))
                .child(header_card)
                .child(notes_card);
            if let Some(status) = status_section {
                col = col.child(status);
            }
            col.child(footer).into_element()
        }))
}

fn export_backup_action(store: AppStore) {
    if let Ok(json) = store.export_backup_json() {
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
