//! True C-Side NSH Desktop & HarmonyOS 2-in-1 application shell (`w >= 900pt`, default `1360×840`),
//! modeled 1:1 on `nsh-music/src/shell/desktop.rs` & `nsh/examples/gallery`:
//! - **ZERO full-width top SaaS navbar** and **ZERO fake in-window `[托盘]` button** (OS Tray lives
//!   exclusively in the native OS menu bar via `platform::desktop::install_desktop_menu_and_tray`)
//! - **Full-height `232pt` collapsible Sidebar (`y=0..bottom` directly under macOS traffic lights)**:
//!   - Brand mark + collapse toggle (`desktop-sidebar-toggle`)
//!   - Compact integrated **`⌘K` Command Palette search trigger** (`desktop-command-trigger`)
//!   - **3 quiet workspace nav items** (`网络`, `节点与路由`, `诊断与日志` — zero count pills, tiny
//!     crimson dot on Diagnostics ONLY when `store.has_any_error()` is true)
//!   - Clean consumer network list (hides duplicate `+ 新建` when `profiles.is_empty()`!) with
//!     status dots, quiet `24×24pt` sibling play/stop button (`busy` locked), and right-click menu
//!   - Quiet bottom footer: **`设置 (⌘,)` trigger** (`desktop-settings-trigger`) opening the
//!     dedicated `760×560pt` macOS Preferences child window + clickable engine status row
//! - **Right workspace starts at `y=0`** with a borderless **`44pt` drag bar** (`desktop-drag-bar`,
//!   hidden when Config Editor owns its own sticky `44pt` bar) + main content + optional `380pt`
//!   Peer Inspector pane
//! - **Dedicated `760×560pt` macOS Preferences Child Window** ([`settings_window`], `id = "settings"`,
//!   `parent = "main"`, `test_id = "desktop-prefs-window"`) hosting
//!   `pages::settings::desktop_preferences_content(store)` — **ZERO double-sidebars**!

use easytier_gui_core::{ConnectionState, EngineDriverKind, HealthState, Language, NetworkConfig};
use nsh_base::{SheetEvent, button, dialog, sheet};
use nsh_core::{
    desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes, WindowKind},
    element::desktop::{title_bar as title_bar_insets, window as desktop_window},
    geometry::{Size, size},
    keymap::{Keystroke, When},
    prelude::*,
};

use crate::{
    pages,
    state::{AppStore, DiagnosticsSubTab, ModalKind, NavTab, SettingsCategory},
    ui::{
        controls::{
            ButtonKind, ButtonSize, app_button_icon, hairline, icon_button, loading_spinner,
            status_dot,
        },
        icons::{Icon, icon, icon_reactive},
        motion,
        overlays::{MenuAction, styled_context_menu},
        theme::{self, DeviceForm, Elevated, Elevation, Tone, font_size, radius},
    },
};

const DRAG_BAR_H: f32 = 44.0;
const SIDEBAR_EXPANDED_W: f32 = 232.0;
const SIDEBAR_COLLAPSED_W: f32 = 60.0;
const INSPECTOR_PANE_W: f32 = 380.0;

fn sidebar_top_clearance() -> f32 {
    let tb = title_bar_insets();
    if tb.left.0 > 0.0 || tb.top.0 > 0.0 {
        tb.top.0.max(DRAG_BAR_H)
    } else {
        12.0
    }
}

/// Builds hidden-titlebar attributes for the dedicated `760×560pt` macOS Preferences child window.
fn settings_window_attributes() -> WindowAttributes {
    let mut bar = TitleBarOptions::default();
    bar.style = TitleBarStyle::Hidden;
    bar.height = Some(px(38.0));
    let mut attrs = WindowAttributes::default();
    attrs.title_bar = Some(bar);
    attrs.min_size = Some(Some(Size::new(px(640.0), px(460.0))));
    attrs
}

/// Dedicated `760×560pt` macOS Preferences child window (`id = "settings"`, `parent = "main"`).
/// Mounted as a sibling of `"main"` in [`crate::root_app_with_store`] so Desktop Preferences
/// never nests a second sidebar inside the main application window!
pub fn settings_window(store: AppStore) -> AnyElement {
    desktop_window()
        .id("settings")
        .parent("main")
        .kind(WindowKind::Normal)
        .default_size(size(px(760.0), px(560.0)))
        .restore_bounds(true)
        .title(move || store.t("nav.settings").to_string())
        .attributes(settings_window_attributes())
        .open(store.desktop_settings_open)
        .on_open_change(move |e| {
            if !e.open {
                store.close_desktop_settings();
            }
        })
        .content(move || {
            on_key_with(
                "escape",
                KeyOptions {
                    when: When::Always,
                    ..KeyOptions::default()
                },
                move |_| {
                    store.close_desktop_settings();
                },
            );

            view()
                .test_id("desktop-prefs-window")
                .flex_1()
                .w_full()
                .h_full()
                .bg(theme::bg)
                .text_color(theme::fg)
                // Clean 38pt Desktop Preferences drag chrome bar (respects left macOS traffic lights
                // AND right Windows/Linux/2-in-1 native window caption controls!)
                .child(
                    view()
                        .w_full()
                        .h(move || px(title_bar_insets().top.0.max(38.0)))
                        .flex_shrink_0()
                        .pl(move || px(title_bar_insets().left.0.max(14.0)))
                        .pr(move || px(title_bar_insets().right.0 + 12.0))
                        .bg(theme::sidebar)
                        .border_b_1()
                        .border_color(theme::surface_line)
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .window_drag(true)
                        .child(view().w(px(28.0)).flex_shrink_0())
                        .child(
                            text(move || {
                                if store.language() == Language::ZhCn {
                                    "EasyTier 偏好设置"
                                } else {
                                    "EasyTier Preferences"
                                }
                            })
                            .number_of_lines(1)
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::fg),
                        )
                        .child(
                            when(
                                move || {
                                    title_bar_insets().left.0 <= 0.0
                                        && title_bar_insets().right.0 <= 0.0
                                },
                                move || {
                                    view().window_drag(false).child(
                                        icon_button(
                                            Icon::Close,
                                            ButtonKind::Ghost,
                                            true,
                                            SharedString::from("Close preferences"),
                                            move || store.close_desktop_settings(),
                                        )
                                        .test_id("desktop-prefs-close"),
                                    )
                                },
                            )
                            .otherwise(move || view().w(px(28.0)).flex_shrink_0()),
                        ),
                )
                .child(
                    view()
                        .flex_1()
                        .w_full()
                        .min_h(px(0.0))
                        .child(pages::settings::desktop_preferences_content(store)),
                )
                .child(when(
                    move || store.desktop_settings_open.get(),
                    move || crate::shell::store_toast_overlay(store),
                ))
        })
        .into_element()
}

/// Renders the full-height sidebar C-Side Desktop & HarmonyOS 2-in-1 workspace shell.
pub fn desktop_shell(store: AppStore) -> View {
    // Route any legacy `NavTab::Settings` navigation on Desktop cleanly to the dedicated
    // Preferences child window so a second sidebar never nests inside the main window.
    effect(move || {
        if store.active_tab.get() == NavTab::Settings {
            untracked(|| {
                store.active_tab.set(NavTab::Networks);
                store.open_desktop_settings();
            });
        }
    });

    let show_inspector = computed(move || {
        store.inspector_peer_id.get().is_some()
            && !store.editor_open.get()
            && matches!(store.active_tab.get(), NavTab::Peers | NavTab::Networks)
    });

    view()
        .test_id("shell-desktop")
        .flex_1()
        .w_full()
        .h_full()
        .flex_row()
        .bg(theme::bg)
        .text_color(theme::fg)
        // Left full-height Sidebar (`y=0..bottom` directly under macOS traffic lights)
        .child(desktop_sidebar(store))
        // Right workspace starting at `y=0` with borderless `44pt` drag bar (100% full width —
        // Peer Inspector mounts as an overlay Right Sheet so it NEVER squeezes layout!)
        .child(
            view()
                .test_id("desktop-workspace")
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .bg(theme::bg)
                .child(when(
                    move || !store.editor_open.get(),
                    move || desktop_drag_bar(store),
                ))
                .child(
                    view()
                        .test_id("desktop-main-content")
                        .flex_1()
                        .w_full()
                        .min_h(px(0.0))
                        .child(desktop_main_content(store)),
                ),
        )
        // Overlay Right Slide-Over Peer Inspector Sheet (zero layout squeeze, single `×` button)
        .child(desktop_inspector_sheet(store, show_inspector))
        // On non-desktop OS hosts running in `DeviceForm::Desktop` (e.g. HarmonyOS 2-in-1 `HAD-W24`
        // or wide 12.9" tablets where multi-NSWindow `settings_window` is not mounted), host the
        // `760×560pt` 2-pane Preferences UI as a centered in-window modal dialog.
        .child(when(
            move || !os().is_desktop() && store.desktop_settings_open.get(),
            move || untracked(move || desktop_settings_in_window_modal(store)),
        ))
}

fn desktop_settings_in_window_modal(store: AppStore) -> impl IntoElement {
    dialog()
        .animation(if reduce_motion() {
            ModalAnimation::None
        } else {
            ModalAnimation::Fade
        })
        .label(move || SharedString::from(store.t("nav.settings")))
        .on_cancel(move || store.close_desktop_settings())
        .child(
            view()
                .flex_1()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .p_4()
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .bg(theme::scrim)
                        .focusable(false)
                        .on_press(move || store.close_desktop_settings()),
                )
                .child(
                    view()
                        .test_id("desktop-prefs-window")
                        .w(move || px((window().width.0 - 32.0).clamp(320.0, 760.0)))
                        .h(move || px((window().height.0 - 48.0).clamp(300.0, 560.0)))
                        .rounded(px(radius::CARD))
                        .border_curve(BorderCurve::Continuous)
                        .bg(theme::bg)
                        .text_color(theme::fg)
                        .border_1()
                        .border_color(theme::border)
                        .surface_elevation(Elevation::Modal)
                        .overflow_hidden()
                        .child(
                            view()
                                .w_full()
                                .h(px(40.0))
                                .flex_shrink_0()
                                .px_3p5()
                                .bg(theme::sidebar)
                                .border_b_1()
                                .border_color(theme::surface_line)
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(view().w(px(28.0)).flex_shrink_0())
                                .child(
                                    text(move || {
                                        if store.language() == Language::ZhCn {
                                            "EasyTier 偏好设置"
                                        } else {
                                            "EasyTier Preferences"
                                        }
                                    })
                                    .number_of_lines(1)
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::fg),
                                )
                                .child(
                                    icon_button(
                                        Icon::Close,
                                        ButtonKind::Ghost,
                                        true,
                                        SharedString::from("Close preferences"),
                                        move || store.close_desktop_settings(),
                                    )
                                    .test_id("desktop-prefs-close"),
                                ),
                        )
                        .child(
                            view()
                                .flex_1()
                                .w_full()
                                .min_h(px(0.0))
                                .child(pages::settings::desktop_preferences_content(store)),
                        ),
                )
                .child(crate::shell::store_toast_overlay(store)),
        )
}

/// Quiet borderless `44pt` right-pane drag header (zero full-width SaaS navbar, zero fake Tray!).
fn desktop_drag_bar(store: AppStore) -> View {
    let show_new_btn = computed(move || match store.active_tab.get() {
        // Hide top `+ 新建` when Networks is in First-Launch Empty State so there is only 1 primary CTA
        NavTab::Networks => !store.profiles.with(|v| v.is_empty()),
        NavTab::Peers => true,
        NavTab::Diagnostics | NavTab::Settings => false,
    });

    let header_title = computed(move || match store.active_tab.get() {
        NavTab::Networks => {
            if store.profiles.with(|v| v.is_empty()) {
                ""
            } else {
                store.t("nav.networks")
            }
        }
        NavTab::Peers => store.t("nav.peers"),
        NavTab::Diagnostics => store.t("nav.diagnostics"),
        NavTab::Settings => store.t("nav.settings"),
    });

    view()
        .test_id("desktop-drag-bar")
        .w_full()
        .h(move || px(title_bar_insets().top.0.max(DRAG_BAR_H)))
        .flex_shrink_0()
        .pl_6()
        .pr(move || px(title_bar_insets().right.0 + 24.0))
        .bg(theme::bg)
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .window_drag(true)
        .child(
            text(move || header_title.get())
                .number_of_lines(1)
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .window_drag(false)
                .child(when(
                    move || store.is_privacy_masked(),
                    move || {
                        button()
                            .test_id("titlebar-privacy-badge")
                            .accessibility_label(move || {
                                Some(SharedString::from(store.t("hero.privacy_active")))
                            })
                            .on_press(move || {
                                store.open_desktop_settings_category(SettingsCategory::Privacy);
                            })
                            .h(px(24.0))
                            .px_2p5()
                            .rounded_full()
                            .bg(theme::status_relay_tint)
                            .border_1()
                            .border_color(theme::status_relay)
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .hover(|s| s.opacity(0.88))
                            .focus_visible(theme::focus_ring)
                            .child(icon(Icon::EyeOff, 12.0, theme::status_relay))
                            .child(
                                text(move || {
                                    if store.language() == Language::ZhCn {
                                        "隐私隐藏"
                                    } else {
                                        "Private"
                                    }
                                })
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::status_relay),
                            )
                    },
                ))
                .child(when(show_new_btn, move || {
                    app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Sm,
                        Icon::Plus,
                        move || SharedString::from(store.t("action.new")),
                        move || store.open_new_import_modal(),
                    )
                    .test_id("titlebar-new-btn")
                })),
        )
}

/// Full-height `232pt` Sidebar (`y=0..bottom` under traffic lights) modeled 1:1 on `nsh-music`.
fn desktop_sidebar(store: AppStore) -> View {
    let collapsed = store.sidebar_collapsed;

    let cmd_shortcut = computed(move || {
        Keystroke::parse("mod+k", os())
            .map(keystroke_label)
            .unwrap_or_else(|_| {
                if os() == nsh_core::platform::Os::MacOs {
                    "⌘K".to_string()
                } else {
                    "Ctrl+K".to_string()
                }
            })
    });

    let prefs_shortcut = computed(move || {
        Keystroke::parse("mod+,", os())
            .map(keystroke_label)
            .unwrap_or_else(|_| {
                if os() == nsh_core::platform::Os::MacOs {
                    "⌘,".to_string()
                } else {
                    "Ctrl+,".to_string()
                }
            })
    });

    view()
        .test_id("desktop-sidebar")
        .w(move || {
            px(if collapsed.get() {
                SIDEBAR_COLLAPSED_W
            } else {
                SIDEBAR_EXPANDED_W
            })
        })
        .flex_shrink_0()
        .h_full()
        .bg(theme::sidebar)
        .border_r_1()
        .border_color(theme::sidebar_border)
        // Top traffic-light drag clearance
        .child(
            view()
                .w_full()
                .h(move || px(sidebar_top_clearance()))
                .flex_shrink_0()
                .window_drag(true),
        )
        // Brand row + sidebar collapse button
        .child(
            view()
                .w_full()
                .px(move || px(if collapsed.get() { 0.0 } else { 12.0 }))
                .pb_2()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(when(
                    move || !collapsed.get(),
                    move || {
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                view()
                                    .size(px(22.0))
                                    .rounded(px(6.5))
                                    .border_curve(BorderCurve::Continuous)
                                    .bg(theme::primary_tint)
                                    .items_center()
                                    .justify_center()
                                    .child(icon(Icon::Network, 13.0, theme::accent_ink)),
                            )
                            .child(
                                text(move || store.t("app.name"))
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::fg),
                            )
                    },
                ))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .w(move || {
                            if collapsed.get() {
                                px(SIDEBAR_COLLAPSED_W)
                            } else {
                                px(24.0)
                            }
                        })
                        .child(
                            icon_button(
                                Icon::Sidebar,
                                ButtonKind::Ghost,
                                true,
                                move || {
                                    SharedString::from(if store.sidebar_collapsed.get() {
                                        "Expand sidebar"
                                    } else {
                                        "Collapse sidebar"
                                    })
                                },
                                move || {
                                    store.sidebar_collapsed.update(|c| *c = !*c);
                                },
                            )
                            .test_id("desktop-sidebar-toggle"),
                        ),
                ),
        )
        // Integrated compact `⌘K` Command Palette search trigger at top of Sidebar
        .child(
            view()
                .w_full()
                .px(px(10.0))
                .pb_2p5()
                .items_center()
                .child(
                    when(
                        move || !collapsed.get(),
                        move || {
                            button()
                                .test_id("desktop-command-trigger")
                                .accessibility_label(move || {
                                    Some(SharedString::from(store.t("action.command_palette")))
                                })
                                .on_press(move || store.toggle_command_palette())
                                .w_full()
                                .h(px(30.0))
                                .px_2p5()
                                .rounded(px(radius::CONTROL))
                                .bg(theme::card)
                                .border_1()
                                .border_color(theme::card_border)
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .hover(|s| s.bg(theme::surface_raised))
                                .active(|s| s.scale(motion::press_scale))
                                .focus_visible(theme::focus_ring)
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex_row()
                                        .items_center()
                                        .gap_1p5()
                                        .child(icon(Icon::Search, 13.0, theme::text_faint))
                                        .child(
                                            text(move || {
                                                if store.language() == Language::ZhCn {
                                                    "搜索或命令…"
                                                } else {
                                                    "Search…"
                                                }
                                            })
                                            .number_of_lines(1)
                                            .text_size(px(12.0))
                                            .text_color(theme::text_faint),
                                        ),
                                )
                                .child(
                                    view()
                                        .px_1p5()
                                        .py(px(1.0))
                                        .rounded(px(radius::XS))
                                        .bg(theme::surface_inset)
                                        .child(
                                            text(move || cmd_shortcut.get())
                                                .font_family(theme::mono_font)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::muted_fg),
                                        ),
                                )
                        },
                    )
                    .otherwise(move || {
                        icon_button(
                            Icon::Search,
                            ButtonKind::Ghost,
                            false,
                            move || SharedString::from(store.t("action.command_palette")),
                            move || store.toggle_command_palette(),
                        )
                        .test_id("desktop-command-trigger")
                    }),
                ),
        )
        // 3 quiet workspace navigation items (Settings lives in bottom footer opening Preferences window!)
        .child(
            view()
                .w_full()
                .px_2()
                .pb_2()
                .gap_0p5()
                .child(desktop_nav_item(
                    store,
                    NavTab::Networks,
                    Icon::Network,
                    "nav.networks",
                    "sidebar-nav-networks",
                    false,
                ))
                .child(desktop_nav_item(
                    store,
                    NavTab::Peers,
                    Icon::Peers,
                    "nav.peers",
                    "sidebar-nav-peers",
                    false,
                ))
                .child(desktop_nav_item(
                    store,
                    NavTab::Diagnostics,
                    Icon::Diagnostics,
                    "nav.diagnostics",
                    "sidebar-nav-diagnostics",
                    true,
                )),
        )
        .child(hairline())
        // Live Network Profiles list (expanded sidebar only; hides duplicate `+` when empty!)
        .child(
            when(
                move || !collapsed.get(),
                move || {
                    let has_profiles = computed(move || !store.profiles.with(|v| v.is_empty()));

                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .child(
                            view()
                                .w_full()
                                .px_3()
                                .pt_2p5()
                                .pb_1()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    text(move || store.t("hero.my_networks"))
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::text_faint),
                                )
                                .child(when(
                                    move || has_profiles.get(),
                                    move || {
                                        icon_button(
                                            Icon::Plus,
                                            ButtonKind::Ghost,
                                            true,
                                            move || SharedString::from(store.t("action.new_import")),
                                            move || store.open_new_import_modal(),
                                        )
                                        .test_id("sidebar-add-network-btn")
                                    },
                                )),
                        )
                        .child(
                            when(
                                move || has_profiles.get(),
                                move || {
                                    scroll()
                                        .flex_1()
                                        .min_h(px(0.0))
                                        .w_full()
                                        .child(
                                            view().w_full().px_2().pb_2().gap_0p5().child(each(
                                                move || store.sorted_profiles(),
                                                |p| p.instance_id,
                                                move |p_sig, _| {
                                                    desktop_sidebar_profile_row(store, p_sig)
                                                },
                                            )),
                                        )
                                },
                            )
                            .otherwise(move || {
                                view().flex_1().px_3().pt_1().child(
                                    text(move || {
                                        if store.language() == Language::ZhCn {
                                            "暂无网络"
                                        } else {
                                            "No networks yet"
                                        }
                                    })
                                    .text_size(px(12.0))
                                    .text_color(theme::text_faint),
                                )
                            }),
                        )
                },
            )
            .otherwise(move || view().flex_1()),
        )
        // Quiet bottom footer: `设置 (⌘,)` trigger + clickable engine status
        .child(hairline())
        .child(desktop_sidebar_footer(store, prefs_shortcut))
}

fn desktop_nav_item(
    store: AppStore,
    tab: NavTab,
    glyph: Icon,
    label_key: &'static str,
    test_id_str: &'static str,
    show_error_dot: bool,
) -> impl IntoElement {
    let active = computed(move || store.active_tab.get() == tab && !store.editor_open.get());

    button()
        .test_id(test_id_str)
        .selected(move || active.get())
        .accessibility_label(move || Some(SharedString::from(store.t(label_key))))
        .on_press(move || store.navigate_tab(tab))
        .w_full()
        .h(px(30.0))
        .px(move || px(if store.sidebar_collapsed.get() { 0.0 } else { 8.0 }))
        .rounded(px(radius::CONTROL))
        .bg(move || {
            if active.get() {
                theme::sidebar_accent()
            } else {
                theme::transparent()
            }
        })
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .hover(|s| s.bg(theme::hover_wash))
        .active(|s| s.bg(theme::press_wash))
        .focus_visible(theme::focus_ring)
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_center()
                .child(icon(glyph, 15.0, move || {
                    if active.get() {
                        theme::accent_ink()
                    } else {
                        theme::muted_fg()
                    }
                })),
        )
        .child(when(
            move || !store.sidebar_collapsed.get(),
            move || {
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_1p5()
                    .child(
                        text(move || store.t(label_key))
                            .number_of_lines(1)
                            .text_size(px(font_size::CONTROL))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if active.get() {
                                    theme::fg()
                                } else {
                                    theme::sidebar_fg()
                                }
                            }),
                    )
                    .child(when(
                        move || show_error_dot && store.has_any_error(),
                        move || status_dot(Tone::Error, 6.0),
                    ))
            },
        ))
}

fn desktop_sidebar_profile_row(
    store: AppStore,
    profile_sig: ReadSignal<NetworkConfig>,
) -> impl IntoElement {
    let id = profile_sig.with_untracked(|p| p.instance_id);
    let selected = computed(move || store.selected_id.get() == Some(id));
    let conn_state = computed(move || store.connection_state(id));

    let menu_meta = computed(move || {
        let st = conn_state.get();
        let active_or_connecting = matches!(
            st,
            ConnectionState::Authorizing
                | ConnectionState::Connecting
                | ConnectionState::Connected { .. }
        );
        (
            profile_sig.with(|p| p.pinned),
            st.is_connected(),
            active_or_connecting,
            store.language(),
        )
    });

    let row_tid = format!("sidebar-profile-{id}");
    let toggle_tid = format!("sidebar-toggle-{id}");
    let pin_tid = format!("sidebar-pin-{id}");

    dynamic(move || {
        let (is_pinned, is_connected_now, active_or_connecting, lang) = menu_meta.get();
        let row_tid = row_tid.clone();
        let toggle_tid = toggle_tid.clone();
        let pin_tid = pin_tid.clone();

        untracked(move || {
            let row_content = view()
                .test_id(&row_tid)
                .w_full()
                .min_h(px(40.0))
                .pl_2()
                .pr_1()
                .py_1()
                .rounded(px(radius::CONTROL))
                .bg(move || {
                    if selected.get() {
                        theme::sidebar_accent()
                    } else {
                        theme::transparent()
                    }
                })
                .border_1()
                .border_color(move || {
                    if selected.get() {
                        theme::card_border()
                    } else {
                        theme::transparent()
                    }
                })
                .flex_row()
                .items_center()
                .gap_1p5()
                .hover(|s| s.bg(theme::hover_wash))
                // Sibling 1: Row selection target (prevents bubbling conflicts with sibling Play/Stop button)
                .child(
                    button()
                        .flex_1()
                        .min_w(px(0.0))
                        .on_press(move || {
                            store.select_profile(id);
                            if store.active_tab.get_untracked() != NavTab::Networks
                                && !store.editor_open.get_untracked()
                            {
                                store.navigate_tab(NavTab::Networks);
                            }
                        })
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .focus_visible(theme::focus_ring)
                        .child(status_dot(move || state_tone(&conn_state.get()), 7.0))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap_0p5()
                                .child(
                                    view()
                                        .w_full()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            text(move || {
                                                profile_sig.with(|p| p.label().to_string())
                                            })
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .number_of_lines(1)
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::fg),
                                        )
                                        .child(when(
                                            move || is_pinned,
                                            move || {
                                                view()
                                                    .test_id(&pin_tid)
                                                    .flex_shrink_0()
                                                    .child(icon(Icon::Pin, 11.0, theme::accent_ink))
                                            },
                                        )),
                                )
                                .child(
                                    text(move || {
                                        let masked = store.is_privacy_masked();
                                        if let Some(info) = store.running_info(id)
                                            && let Some(ip) = info.node_info.virtual_ipv4
                                        {
                                            return theme::mask_ip(&ip, masked);
                                        }
                                        profile_sig.with(|p| {
                                            p.ipv4
                                                .as_deref()
                                                .map(|ip| theme::mask_ip(ip, masked))
                                                .unwrap_or_else(|| {
                                                    store.t("hero.dhcp_auto").to_string()
                                                })
                                        })
                                    })
                                    .number_of_lines(1)
                                    .font_family(theme::mono_font)
                                    .tabular_nums()
                                    .text_size(px(11.0))
                                    .text_color(theme::text_faint),
                                ),
                        ),
                )
                // Sibling 2: Quiet 24×24pt ghost play/stop icon button (tap while connecting cancels!)
                .child(
                    button()
                        .test_id(&toggle_tid)
                        .disabled(move || {
                            matches!(conn_state.get(), ConnectionState::Disconnecting)
                        })
                        .busy(move || conn_state.get().is_busy())
                        .accessibility_label(move || {
                            let st = conn_state.get();
                            Some(SharedString::from(if st.is_connected() {
                                "Disconnect network"
                            } else if matches!(
                                st,
                                ConnectionState::Authorizing | ConnectionState::Connecting
                            ) {
                                "Cancel connecting"
                            } else {
                                "Connect network"
                            }))
                        })
                        .on_press(move || store.toggle_network(id))
                        .size(px(24.0))
                        .flex_shrink_0()
                        .rounded(px(radius::CONTROL))
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(theme::card))
                        .active(|s| s.scale(motion::icon_press_scale))
                        .focus_visible(theme::focus_ring)
                        .disabled_style(|s| s.opacity(0.45))
                        .child(
                            when(
                                move || conn_state.get().is_busy(),
                                move || loading_spinner(12.0, theme::accent_ink),
                            )
                            .otherwise(move || {
                                icon_reactive(
                                    move || {
                                        if conn_state.get().is_connected() {
                                            Icon::Square
                                        } else {
                                            Icon::Play
                                        }
                                    },
                                    11.5,
                                    move || {
                                        if conn_state.get().is_connected() {
                                            theme::status_connected()
                                        } else {
                                            theme::muted_fg()
                                        }
                                    },
                                )
                            }),
                        ),
                );

            let pin_label = if is_pinned {
                store.t_untracked("action.unpin")
            } else {
                store.t_untracked("action.pin")
            };
            let actions = vec![
                MenuAction::new(
                    SharedString::from(if is_connected_now {
                        if lang == Language::ZhCn {
                            "断开连接"
                        } else {
                            "Disconnect"
                        }
                    } else if active_or_connecting {
                        if lang == Language::ZhCn {
                            "取消连接"
                        } else {
                            "Cancel Connecting"
                        }
                    } else if lang == Language::ZhCn {
                        "连接网络"
                    } else {
                        "Connect"
                    }),
                    move || store.toggle_network(id),
                )
                .icon(Icon::Play),
                MenuAction::new(SharedString::from(pin_label), move || {
                    store.toggle_pin_profile(id);
                })
                .icon(Icon::Pin)
                .separator_before(),
                MenuAction::new(SharedString::from(store.t_untracked("action.rename")), move || {
                    store.open_modal(ModalKind::RenameProfile { id });
                })
                .icon(Icon::Edit),
                MenuAction::new(
                    SharedString::from(store.t_untracked("action.edit_config")),
                    move || {
                        store.open_editor(id, false);
                    },
                )
                .icon(Icon::Sliders)
                .separator_before(),
                MenuAction::new(SharedString::from(store.t_untracked("action.share")), move || {
                    store.open_share_modal(id);
                })
                .icon(Icon::Share),
                MenuAction::new(
                    SharedString::from(store.t_untracked("action.duplicate")),
                    move || {
                        let _ = store.duplicate_profile(id);
                    },
                )
                .icon(Icon::Copy),
                MenuAction::new(SharedString::from(store.t_untracked("action.delete")), move || {
                    store.open_modal(ModalKind::DeleteConfirm { instance_id: id });
                })
                .icon(Icon::Trash)
                .destructive(true)
                .separator_before(),
            ];

            styled_context_menu(row_content, actions).into_element()
        })
    })
}

/// Quiet Sidebar bottom footer: `设置 (⌘,)` trigger (opens dedicated macOS Preferences window)
/// + clickable engine status pill (`SERVICE · v2.7.2` -> opens Preferences -> Engine).
fn desktop_sidebar_footer(store: AppStore, prefs_shortcut: Memo<String>) -> impl IntoElement {
    let collapsed = store.sidebar_collapsed;

    view()
        .w_full()
        .p_2()
        .gap_1()
        // Dedicated Preferences window trigger (`设置 ⌘,`)
        .child(
            button()
                .test_id("desktop-settings-trigger")
                .selected(move || store.desktop_settings_open.get())
                .accessibility_label(move || Some(SharedString::from(store.t("nav.settings"))))
                .on_press(move || store.open_desktop_settings())
                .w_full()
                .h(px(30.0))
                .px(move || px(if collapsed.get() { 0.0 } else { 8.0 }))
                .rounded(px(radius::CONTROL))
                .bg(move || {
                    if store.desktop_settings_open.get() {
                        theme::sidebar_accent()
                    } else {
                        theme::transparent()
                    }
                })
                .flex_row()
                .items_center()
                .justify_center()
                .gap_2()
                .hover(|s| s.bg(theme::hover_wash))
                .active(|s| s.bg(theme::press_wash))
                .focus_visible(theme::focus_ring)
                .child(icon(Icon::Settings, 15.0, move || {
                    if store.desktop_settings_open.get() {
                        theme::accent_ink()
                    } else {
                        theme::muted_fg()
                    }
                }))
                .child(when(
                    move || !collapsed.get(),
                    move || {
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_1p5()
                            .child(
                                text(move || store.t("nav.settings"))
                                    .number_of_lines(1)
                                    .text_size(px(font_size::CONTROL))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::sidebar_fg),
                            )
                            .child(
                                text(move || prefs_shortcut.get())
                                    .font_family(theme::mono_font)
                                    .text_size(px(10.5))
                                    .text_color(theme::text_faint),
                            )
                    },
                )),
        )
        // Clickable Engine & Logs Status Row (opens Preferences -> Logs & Diagnostics)
        .child(
            button()
                .test_id("desktop-engine-status-btn")
                .accessibility_label(SharedString::from("Engine and live logs status"))
                .on_press(move || {
                    store.diag_sub_tab.set(DiagnosticsSubTab::Logs);
                    store.open_desktop_settings_category(SettingsCategory::Logs);
                })
                .w_full()
                .h(px(26.0))
                .px(move || px(if collapsed.get() { 0.0 } else { 8.0 }))
                .rounded(px(radius::CONTROL))
                .flex_row()
                .items_center()
                .justify_center()
                .gap_1p5()
                .hover(|s| s.bg(theme::hover_wash))
                .focus_visible(theme::focus_ring)
                .child(status_dot(
                    move || {
                        if store.driver_kind.get().is_simulated() {
                            Tone::Info
                        } else {
                            Tone::Connected
                        }
                    },
                    6.5,
                ))
                .child(when(
                    move || !collapsed.get(),
                    move || {
                        text(move || {
                            let drv = match store.driver_kind.get() {
                                EngineDriverKind::ProcessCli => "SERVICE · v2.7.2",
                                EngineDriverKind::EmbeddedCore => "CORE · v2.7.2",
                                EngineDriverKind::RemoteRpc => "RPC · v2.7.2",
                                EngineDriverKind::MobileTunBridge => "TUN · v2.7.2",
                                EngineDriverKind::SimulatedPreview => "SERVICE · v2.7.2",
                            };
                            format!("{drv} · {}", store.target_platform().display_name())
                        })
                        .flex_1()
                        .min_w(px(0.0))
                        .number_of_lines(1)
                        .font_family(theme::mono_font)
                        .text_size(px(10.5))
                        .text_color(theme::text_faint)
                    },
                )),
        )
}

fn desktop_main_content(store: AppStore) -> impl IntoElement {
    dynamic(move || {
        let editor_open = store.editor_open.get();
        let tab = store.active_tab.get();
        untracked(move || {
            if editor_open {
                pages::editor::editor_page(store, DeviceForm::Desktop).into_element()
            } else {
                match tab {
                    NavTab::Networks | NavTab::Settings => {
                        pages::networks::networks_page(store, DeviceForm::Desktop).into_element()
                    }
                    NavTab::Peers => {
                        pages::peers::peers_page(store, DeviceForm::Desktop).into_element()
                    }
                    NavTab::Diagnostics => {
                        pages::diagnostics::diagnostics_page(store, DeviceForm::Desktop)
                            .into_element()
                    }
                }
            }
        })
    })
}

fn desktop_inspector_sheet(store: AppStore, open: Memo<bool>) -> impl IntoElement {
    sheet()
        .side(Placement::Right)
        .grabber(false)
        .close_on_escape(true)
        .close_on_backdrop_press(true)
        .open(move || Some(open.get()))
        .on_open_change(move |ev: &SheetEvent| {
            if let SheetEvent::OpenChange(false, _) = ev {
                store.inspector_peer_id.set(None);
            }
        })
        .on_cancel(move || store.inspector_peer_id.set(None))
        .backdrop_style(|s| s.bg(theme::scrim))
        .popup_style(|s| {
            s.w(px(INSPECTOR_PANE_W))
                .h_full()
                .bg(theme::popover)
                .border_l_1()
                .border_color(theme::border)
                .surface_elevation(Elevation::Modal)
        })
        .child(
            view()
                .test_id("desktop-inspector-pane")
                .flex_1()
                .w_full()
                .h_full()
                .child(
                    view()
                        .w_full()
                        .min_h(move || px(title_bar_insets().top.0.max(44.0)))
                        .pl_4()
                        .pr(move || px(title_bar_insets().right.0 + 12.0))
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            text(move || {
                                if store.language() == Language::ZhCn {
                                    "节点详情"
                                } else {
                                    "Peer Inspector"
                                }
                            })
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::fg),
                        )
                        .child(
                            icon_button(
                                Icon::Close,
                                ButtonKind::Ghost,
                                true,
                                SharedString::from("Close inspector"),
                                move || store.inspector_peer_id.set(None),
                            )
                            .test_id("desktop-inspector-close"),
                        ),
                )
                .child(hairline())
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .child(dynamic(move || {
                            let pid = store.inspector_peer_id.get();
                            untracked(move || match pid {
                                Some(id) => {
                                    pages::peers::peer_inspector_panel(store, id).into_element()
                                }
                                None => view().into_element(),
                            })
                        })),
                )
                .child(when(
                    move || {
                        store.active_modal.get() == ModalKind::None
                            && !store.command_open.get()
                            && !store.desktop_settings_open.get()
                    },
                    move || crate::shell::store_toast_overlay(store),
                )),
        )
}

pub(crate) fn state_tone(state: &ConnectionState) -> Tone {
    match state {
        ConnectionState::Disconnected => Tone::Neutral,
        ConnectionState::Authorizing
        | ConnectionState::Connecting
        | ConnectionState::Disconnecting => Tone::Info,
        ConnectionState::Connected { health } => match health {
            HealthState::Healthy => Tone::Connected,
            HealthState::Degraded { .. }
            | HealthState::Reconnecting
            | HealthState::Stale { .. } => Tone::Warn,
        },
        ConnectionState::Error(_) => Tone::Error,
    }
}
