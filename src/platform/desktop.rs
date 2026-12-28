//! Desktop platform adapter (`macOS`, `Windows`, `Linux`) + shared NSH desktop tray,
//! application menu, close-to-tray lifecycle, and hidden TitleBar configuration.

use std::rc::Rc;

use easytier_gui_core::{CloseBehavior, EngineMode, SplitTunnelPolicy};
use nsh_core::desktop::{
    MenuItem as CoreMenuItem, QuitMode, TitleBarOptions, TitleBarStyle, WindowAttributes,
};
use nsh_core::element::desktop::{
    MenuItem, current_window, on_quit_request, quit, set_application_menu, set_launch_at_login,
    set_quit_mode, set_tray, tray,
};
use nsh_core::geometry::{Size, px};
use nsh_core::prelude::*;
use uuid::Uuid;

use super::{
    LiveStatusSnapshot, OrphanRecoveryStatus, PlatformBridge, PlatformCapabilities, TargetPlatform,
    VpnAuthAttempt,
};
use crate::state::AppStore;
use crate::state::telemetry::format_bps;

/// Desktop implementation of [`PlatformBridge`] for macOS, Windows, and Linux.
pub struct DesktopBridge {
    platform: TargetPlatform,
    caps: PlatformCapabilities,
}

impl DesktopBridge {
    pub fn new(platform: TargetPlatform) -> Self {
        Self {
            platform,
            caps: PlatformCapabilities::for_platform(platform),
        }
    }
}

impl PlatformBridge for DesktopBridge {
    fn platform(&self) -> TargetPlatform {
        self.platform
    }

    fn capabilities(&self) -> PlatformCapabilities {
        self.caps
    }

    fn begin_vpn_auth(
        &self,
        _attempt: &VpnAuthAttempt,
        _toml_config: &str,
        _split: &SplitTunnelPolicy,
    ) -> Result<(), String> {
        // Desktop Normal/Service/Remote modes do not use mobile OS VPN consent dialogs.
        Ok(())
    }

    fn cancel_or_stop_vpn(&self, _instance_id: Uuid, _generation: u64) -> Result<(), String> {
        Ok(())
    }

    fn check_orphan_recovery(&self) -> OrphanRecoveryStatus {
        OrphanRecoveryStatus::Clean
    }

    fn clear_orphan_fence(&self) -> Result<(), String> {
        Ok(())
    }

    fn sync_live_status(&self, _snapshot: &LiveStatusSnapshot) {
        // Tray updates reactively from the NSH engine thread via `install_desktop_tray_and_menu`.
    }

    fn apply_close_behavior(&self, minimize_to_tray: bool) {
        if try_os().is_some_and(|o| o.is_desktop()) {
            set_quit_mode(if minimize_to_tray {
                QuitMode::Explicit
            } else {
                QuitMode::LastWindowClosed
            });
        }
    }

    fn set_launch_at_login(&self, enabled: bool) -> Result<(), String> {
        if try_os().is_some_and(|o| o.is_desktop()) {
            let fut = set_launch_at_login(enabled);
            spawn(async move {
                if let Err(err) = fut.await {
                    log::warn!("set_launch_at_login({enabled}) failed: {err:?}");
                }
            });
        }
        Ok(())
    }
}

/// Shared NSH `0.11.0` Window Model v2 attributes for the main Desktop / 2-in-1 window.
///
/// Uses a `38pt` hidden titlebar matching `design/01-design-system-and-nsh-spec.md` §2.6.1.
pub fn main_window_attributes() -> WindowAttributes {
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    bar.height = Some(px(38.0));
    let mut attrs = WindowAttributes::default();
    attrs.min_size = Some(Some(Size::new(px(760.0), px(540.0))));
    attrs.title_bar = Some(bar);
    attrs
}

/// Installs reactive system tray, application menu, and close-to-tray quit handlers on
/// macOS, Windows, Linux, AND HarmonyOS 2-in-1 (where `nsh-platform-harmonyos` transparently
/// bridges `set_tray` to `HmsTrayProvider`).
pub fn install_desktop_menu_and_tray(store: AppStore, show_main: Rc<dyn Fn()>) {
    let caps = store.platform_caps();

    // 1. Reactive QuitMode based on `settings.close_behavior` + active connection state
    effect(move || {
        let settings = store.settings.get();
        let active_count = store.active_connection_count();
        let keep_alive = match settings.close_behavior {
            CloseBehavior::MinimizeToTray => true,
            CloseBehavior::MinimizeWhenActiveQuitWhenIdle => active_count > 0,
            CloseBehavior::QuitImmediately => false,
        };
        set_quit_mode(if keep_alive {
            QuitMode::Explicit
        } else {
            QuitMode::LastWindowClosed
        });
    });

    // 2. Intercept Quit requests so Normal-mode tunnels perform clean teardown before exit
    on_quit_request(move || {
        let mode = store.settings.get_untracked().engine_mode;
        if mode == EngineMode::Normal && store.active_connection_count() > 0 {
            store.disconnect_all_sync_best_effort();
        }
        quit();
    });

    // 3. Application menu bar (macOS menu bar / Windows & Linux menu)
    let show_for_menu = show_main.clone();
    effect(move || {
        let lang = store.language();
        let show = show_for_menu.clone();
        let show_settings = show_for_menu.clone();
        let mut file_items = vec![
            MenuItem::new(store.t("action.new_import"))
                .shortcut("mod+n")
                .on_select(move || {
                    show();
                    store.open_new_import_modal();
                }),
            MenuItem::new(store.t("action.command_palette"))
                .shortcut("mod+k")
                .on_select(move || {
                    store.toggle_command_palette();
                }),
            MenuItem::separator(),
            MenuItem::new(store.t("nav.settings"))
                .shortcut("mod+,")
                .on_select(move || {
                    show_settings();
                    store.navigate_tab(crate::state::NavTab::Settings);
                }),
        ];
        if store.supports_app_updates() {
            let show_update = show_for_menu.clone();
            file_items.push(MenuItem::new(store.t("update.check")).on_select(move || {
                show_update();
                store.check_app_update(true);
            }));
        }
        let file_menu = MenuItem::submenu(store.t("menu.file"), file_items);

        let _ = lang;
        let _ = CoreMenuItem::Separator;
        set_application_menu(vec![file_menu]);
    });

    // 4. Reactive System Tray (Desktop + HarmonyOS 2-in-1 `HmsTrayProvider`)
    if caps.supports_system_tray {
        let show_for_tray = show_main.clone();
        effect(move || {
            let profiles = store.profiles.get();
            let states = store.runtime_states.get();
            let infos = store.runtime_infos.get();
            let settings = store.settings.get();
            let lang = settings.language;

            let active_count = states.values().filter(|s| s.is_connected()).count();
            let (total_rx, total_tx): (u64, u64) = infos.values().fold((0, 0), |(rx, tx), info| {
                (rx + info.rx_bps, tx + info.tx_bps)
            });

            let header = if active_count == 0 {
                format!("EasyTier · {}", store.t("state.disconnected"))
            } else {
                format!(
                    "EasyTier · {} ({}) · ↓ {} ↑ {}",
                    store.t("state.connected"),
                    active_count,
                    format_bps(total_rx),
                    format_bps(total_tx)
                )
            };

            let mut items: Vec<MenuItem> = vec![
                MenuItem::new(header).disabled(true),
                MenuItem::separator(),
            ];

            for profile in profiles.iter().take(6) {
                let id = profile.instance_id;
                let state = states.get(&id).cloned().unwrap_or_default();
                let indicator = if state.is_connected() {
                    "●"
                } else if state.is_busy() {
                    "◌"
                } else {
                    "○"
                };
                let ip_suffix = infos
                    .get(&id)
                    .and_then(|i| i.node_info.virtual_ipv4.as_deref())
                    .map(|ip| format!("  {ip}"))
                    .unwrap_or_default();
                let label = format!("{indicator} {}{ip_suffix}", profile.label());
                items.push(
                    MenuItem::new(label)
                        .disabled(state.is_busy())
                        .on_select(move || {
                            store.toggle_network(id);
                        }),
                );
            }

            if active_count > 0 {
                items.push(MenuItem::separator());
                items.push(MenuItem::new(store.t("tray.disconnect_all")).on_select(move || {
                    store.disconnect_all();
                }));
            }

            items.push(MenuItem::separator());
            let show_open = show_for_tray.clone();
            items.push(MenuItem::new(store.t("tray.open_window")).on_select(move || {
                show_open();
            }));
            let show_new = show_for_tray.clone();
            items.push(MenuItem::new(store.t("action.new_import")).on_select(move || {
                show_new();
                store.open_new_import_modal();
            }));
            items.push(MenuItem::separator());
            let quit_label = if settings.engine_mode == EngineMode::Service {
                match lang {
                    easytier_gui_core::Language::ZhCn => "退出 EasyTier（后台服务保持运行）",
                    easytier_gui_core::Language::EnUs => "Quit EasyTier (Service stays running)",
                }
            } else {
                store.t("tray.quit")
            };
            items.push(MenuItem::new(quit_label).on_select(move || {
                if store.settings.get_untracked().engine_mode == EngineMode::Normal {
                    store.disconnect_all_sync_best_effort();
                }
                quit();
            }));

            let show_click = show_for_tray.clone();
            let mut t = tray()
                .menu(items)
                .on_click(move |_| {
                    show_click();
                });

            // macOS `#2918` guard: omit `.tooltip(...)` to prevent NSToolTipManager freezes.
            if !caps.avoid_tray_tooltip {
                t = t.tooltip("EasyTier");
            }
            set_tray(t);
        });
    }
}

/// Applies hide-on-close when the user clicks the main window close button on Desktop.
pub fn attach_window_close_handler(store: AppStore) {
    let win = current_window();
    let win_for_cb = win.clone();
    win.on_close_press(move |_| {
        let settings = store.settings.get_untracked();
        let active = store.active_connection_count() > 0;
        let should_minimize = match settings.close_behavior {
            CloseBehavior::MinimizeToTray => true,
            CloseBehavior::MinimizeWhenActiveQuitWhenIdle => active,
            CloseBehavior::QuitImmediately => false,
        };
        if should_minimize {
            win_for_cb.hide();
        } else {
            if settings.engine_mode == EngineMode::Normal && active {
                store.disconnect_all_sync_best_effort();
            }
            quit();
        }
    });
}
