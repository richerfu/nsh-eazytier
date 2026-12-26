//! True Mobile-Native C-Side Phone shell (`w < 600pt`, `390×844` iOS 26 / HarmonyOS Next):
//! - Native grouped canvas (`theme::mobile_background`: `#f2f2f7` Light / `#0c0e12` OLED Dark)
//!   supporting 100% borderless `20pt` continuous cards (`theme::mobile_card`)
//! - Native `NavStack` / `NavPage` push-pop driven by `store.phone_stack`:
//!   - Root tabs: `28pt Bold` native Large Title (`网络` + circular `34pt` soft `+` button w/
//!     `44pt` hitSlop — transparent seamless top at rest, zero Privacy eye or clutter)
//!   - Pushed sub-pages (`ConnectionDetails`, `PeerDetail`, `Editor`, `ConnectorsAcl`,
//!     `SplitTunnel`, `About`): translucent glass `NavBar` + strictly HIDES the bottom `TabBar`
//!     and honors unsaved-draft `on_back_press` guard
//! - Native `nsh_core::mobile::tab_bar()` on iOS/Android AND translucent glass custom 4-tab
//!   `TabBar` (`glass_surface` + `backdrop_blur(24pt)` + `0.5px` top hairline, **ZERO clunky
//!   Material-3 oval icon pill**, crisp `accent_ink` active tint) on HarmonyOS / preview / tests
//! - HarmonyOS `LIVE_VIEW` compact NSH Grass-Green capsule preview pill when tunnel is active

use easytier_gui_core::Language;
use nsh_base::{button, nav_page, nav_stack};
use nsh_core::{
    mobile::{TabBarItem, tab_bar},
    prelude::*,
};

use crate::{
    pages,
    state::{AppStore, NavTab, PhoneEditorPage, PhoneRoute},
    ui::{
        controls::{ButtonKind, hairline, icon_button, status_dot},
        icons::{Icon, icon},
        motion,
        theme::{self, DeviceForm, Tone, font_size},
    },
};

/// Renders the compact Mobile-Native C-Side Phone shell (`w < 600pt`).
pub fn phone_shell(store: AppStore) -> View {
    let is_pushed = computed(move || store.phone_stack.with(|s| s.len() > 1));
    // Use our glass 4-tab bar with `theme::accent_ink()` (`#3f7306` in Light / `#c6ef6a` in Dark)
    // across iOS, Android, and HarmonyOS so Light-mode active tabs stay WCAG-AA crisp (upstream
    // `nsh_core::mobile::TabBar` currently binds `tint` solely to `tokens().color("primary")`).
    let use_native_tab_bar = false;

    view()
        .test_id("shell-phone")
        .flex_1()
        .w_full()
        .h_full()
        .bg(theme::mobile_background)
        .text_color(theme::fg)
        // Native push/pop NavStack covering full viewport above translucent bottom TabBar
        .child(
            view()
                .flex_1()
                .w_full()
                .min_h(px(0.0))
                .child(
                    nav_stack()
                        .flex_1()
                        .w_full()
                        .h_full()
                        .child(each(
                            store.phone_stack,
                            phone_route_key,
                            move |route_sig, _| {
                                let route = route_sig.get_untracked();
                                untracked(move || {
                                    let pushed = !matches!(route, PhoneRoute::Root);
                                    let title = phone_route_title(store, &route);

                                    nav_page()
                                        .header_visible(false)
                                        .title(title)
                                        .hides_bottom_bar_when_pushed(pushed)
                                        .pop_on_back(false)
                                        .on_back_press(move || {
                                            let _ = store.pop_phone_route();
                                        })
                                        .on_dismiss(move || {
                                            let _ = store.pop_phone_route();
                                        })
                                        .child(render_phone_route(store, route))
                                })
                            },
                        )),
                ),
        )
        // Bottom 4-Tab Glass Bar (strictly hidden whenever ANY sub-page is pushed onto `phone_stack`)
        .child(if use_native_tab_bar {
            phone_native_tab_bar(store, is_pushed).into_element()
        } else {
            when(move || !is_pushed.get(), move || phone_custom_tab_bar(store)).into_element()
        })
}

fn phone_route_key(route: &PhoneRoute) -> String {
    match route {
        PhoneRoute::Root => "root".to_string(),
        PhoneRoute::ConnectionDetails(id) => format!("conn-details-{id}"),
        PhoneRoute::PeerDetail {
            instance_id,
            peer_id,
        } => format!("peer-{instance_id}-{peer_id}"),
        PhoneRoute::Editor { instance_id, page } => format!("editor-{instance_id}-{page:?}"),
        PhoneRoute::ConnectorsAcl(id) => format!("connectors-acl-{id}"),
        PhoneRoute::SplitTunnel => "split-tunnel".to_string(),
        PhoneRoute::About => "about".to_string(),
    }
}

fn phone_route_title(store: AppStore, route: &PhoneRoute) -> SharedString {
    let zh = store.language() == Language::ZhCn;
    let s = match route {
        PhoneRoute::Root => store.t("nav.networks"),
        PhoneRoute::ConnectionDetails(_) => store.t("hero.connection_details"),
        PhoneRoute::PeerDetail { .. } => {
            if zh {
                "节点详情"
            } else {
                "Peer Details"
            }
        }
        PhoneRoute::Editor { page, .. } => match page {
            PhoneEditorPage::Root => store.t("action.edit_config"),
            PhoneEditorPage::Peers => {
                if zh {
                    "初始节点"
                } else {
                    "Bootstrap Peers"
                }
            }
            PhoneEditorPage::Routing => store.t("editor.tab.routing"),
            PhoneEditorPage::Transport => store.t("editor.tab.transport"),
            PhoneEditorPage::ForwardsAcl => store.t("editor.tab.forwards_acl"),
            PhoneEditorPage::Toml => store.t("editor.tab.toml"),
        },
        PhoneRoute::ConnectorsAcl(_) => store.t("peers.tab.connectors"),
        PhoneRoute::SplitTunnel => {
            if zh {
                "应用分流"
            } else {
                "App Split Tunneling"
            }
        }
        PhoneRoute::About => {
            if zh {
                "关于 EasyTier"
            } else {
                "About EasyTier"
            }
        }
    };
    SharedString::from(s)
}

fn render_phone_route(store: AppStore, route: PhoneRoute) -> View {
    match route {
        PhoneRoute::Root => view()
            .test_id("phone-root-page")
            .flex_1()
            .w_full()
            .h_full()
            .bg(theme::mobile_background)
            .child(phone_harmony_live_view_pill(store))
            .child(phone_root_header(store))
            .child(
                view()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.0))
                    .child(dynamic(move || {
                        let tab = store.active_tab.get();
                        untracked(move || match tab {
                            NavTab::Networks => {
                                pages::networks::networks_page(store, DeviceForm::Phone)
                                    .into_element()
                            }
                            NavTab::Peers => {
                                pages::peers::peers_page(store, DeviceForm::Phone).into_element()
                            }
                            NavTab::Diagnostics => {
                                pages::diagnostics::diagnostics_page(store, DeviceForm::Phone)
                                    .into_element()
                            }
                            NavTab::Settings => {
                                pages::settings::settings_page(store, DeviceForm::Phone)
                                    .into_element()
                            }
                        })
                    })),
            ),

        PhoneRoute::ConnectionDetails(_) => phone_pushed_scaffold(
            store,
            "phone-page-connection-details",
            move || SharedString::from(store.t("hero.connection_details")),
            pages::networks::connection_detail_page(store),
        ),

        PhoneRoute::PeerDetail { peer_id, .. } => phone_pushed_scaffold(
            store,
            "phone-page-peer-detail",
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "节点详情"
                } else {
                    "Peer Details"
                })
            },
            pages::peers::peer_inspector_panel(store, peer_id),
        ),

        // Root Phone Editor provides its own native `取消` / `保存` top navigation bar.
        PhoneRoute::Editor {
            page: PhoneEditorPage::Root,
            ..
        } => view()
            .test_id("phone-page-editor-root")
            .flex_1()
            .w_full()
            .h_full()
            .bg(theme::mobile_background)
            .pt(move || safe_area().top)
            .pb(move || safe_area().bottom)
            .child(pages::editor::editor_page(store, DeviceForm::Phone)),

        PhoneRoute::Editor { page, .. } => {
            let route_for_title = PhoneRoute::Editor {
                instance_id: uuid::Uuid::nil(),
                page,
            };
            phone_pushed_scaffold(
                store,
                "phone-page-editor-subpage",
                move || phone_route_title(store, &route_for_title),
                pages::editor::phone_editor_subpage(store, page),
            )
        }

        PhoneRoute::ConnectorsAcl(_) => phone_pushed_scaffold(
            store,
            "phone-page-connectors-acl",
            move || SharedString::from(store.t("peers.tab.connectors")),
            pages::peers::connectors_acl_page(store),
        ),

        PhoneRoute::SplitTunnel => phone_pushed_scaffold(
            store,
            "phone-page-split-tunnel",
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "应用分流"
                } else {
                    "App Split Tunneling"
                })
            },
            pages::settings::phone_split_tunnel_page(store),
        ),

        PhoneRoute::About => phone_pushed_scaffold(
            store,
            "phone-page-about",
            move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "关于 EasyTier"
                } else {
                    "About EasyTier"
                })
            },
            pages::settings::phone_about_page(store),
        ),
    }
}

/// Native iOS 26 / HarmonyOS Next root header:
/// `28pt Bold` Large Title on seamless `mobile_background` + circular `34pt` soft `+` button
/// (`44pt` touch hitSlop) on `Networks` tab only — zero borders or extra chrome at rest.
fn phone_root_header(store: AppStore) -> View {
    let is_networks = computed(move || store.active_tab.get() == NavTab::Networks);

    view()
        .test_id("phone-root-header")
        .w_full()
        .flex_shrink_0()
        .pt(move || px(safe_area().top.0 + 10.0))
        .pb_2()
        .pl(move || px(safe_area().left.0 + 18.0))
        .pr(move || px(safe_area().right.0 + 16.0))
        .min_h(px(54.0))
        .bg(theme::mobile_background)
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            text(move || match store.active_tab.get() {
                NavTab::Networks => store.t("nav.networks"),
                NavTab::Peers => store.t("nav.peers"),
                NavTab::Diagnostics => store.t("nav.diagnostics"),
                NavTab::Settings => store.t("nav.settings"),
            })
            .number_of_lines(1)
            .text_size(px(font_size::PHONE_LARGE_TITLE))
            .font_weight(FontWeight::BOLD)
            .letter_spacing(px(-0.45))
            .text_color(theme::fg),
        )
        .child(when(is_networks, move || {
            button()
                .test_id("phone-header-new-btn")
                .accessibility_label(move || Some(SharedString::from(store.t("action.new_import"))))
                .on_press(move || store.open_new_import_modal())
                .hit_slop(EdgeInsets::all(px(5.0)))
                .size(px(34.0))
                .rounded_full()
                .bg(theme::mobile_card)
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .hover(|s| s.bg(theme::hover_wash))
                .active(|s| s.bg(theme::press_wash).scale(motion::icon_press_scale))
                .focus_visible(theme::focus_ring)
                .child(icon(Icon::Plus, 18.0, theme::accent_ink))
        }))
}

/// Standard pushed Level-2/3 mobile page with translucent glass nav bar (`‹` Back + centered title)
/// and borderless `mobile_background` body canvas.
fn phone_pushed_scaffold(
    store: AppStore,
    test_id_str: &'static str,
    title: impl IntoReactive<SharedString>,
    body: impl IntoElement,
) -> View {
    let title_rx = title.into_reactive();

    view()
        .test_id(test_id_str)
        .flex_1()
        .w_full()
        .h_full()
        .bg(theme::mobile_background)
        .child(
            view()
                .w_full()
                .flex_shrink_0()
                .pt(move || px(safe_area().top.0 + 4.0))
                .pb_1p5()
                .pl(move || px(safe_area().left.0 + 6.0))
                .pr(move || px(safe_area().right.0 + 6.0))
                .min_h(px(48.0))
                .bg(theme::glass_surface)
                .backdrop_blur(px(24.0))
                .border_b_1()
                .border_color(theme::surface_line)
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    icon_button(
                        Icon::ChevronLeft,
                        ButtonKind::Ghost,
                        false,
                        SharedString::from("Back"),
                        move || {
                            let _ = store.pop_phone_route();
                        },
                    )
                    .test_id("phone-back-btn"),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .items_center()
                        .justify_center()
                        .child(
                            text(move || title_rx.get())
                                .number_of_lines(1)
                                .text_size(px(font_size::NAV_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg),
                        ),
                )
                .child(view().w(px(34.0)).h(px(34.0)).flex_shrink_0()),
        )
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .pb(move || safe_area().bottom)
                .child(body),
        )
}

/// HarmonyOS `LIVE_VIEW` compact NSH Grass-Green capsule preview pill displayed while connected.
fn phone_harmony_live_view_pill(store: AppStore) -> impl IntoElement {
    let show = computed(move || {
        store.platform_caps.supports_live_view
            && store.settings.get().harmony_live_view
            && store
                .runtime_states
                .get()
                .values()
                .any(|s| s.is_connected())
    });

    when(show, move || {
        let active_summary = computed(move || {
            let states = store.runtime_states.get();
            let infos = store.runtime_infos.get();
            let profiles = store.profiles.get();
            let active_id = states
                .iter()
                .find(|(_, st)| st.is_connected())
                .map(|(id, _)| *id);
            let Some(id) = active_id else {
                return (None, String::new(), String::new());
            };
            let name = profiles
                .iter()
                .find(|p| p.instance_id == id)
                .map(|p| p.label().to_string())
                .unwrap_or_else(|| "EasyTier".to_string());
            let detail = infos
                .get(&id)
                .map(|info| {
                    let ip = info
                        .node_info
                        .virtual_ipv4
                        .as_deref()
                        .map(|ip| theme::mask_ip(ip, store.is_privacy_masked()))
                        .unwrap_or_default();
                    format!(
                        "{} · ↓{} ↑{}",
                        ip,
                        theme::format_rate_bps(info.rx_bps),
                        theme::format_rate_bps(info.tx_bps)
                    )
                })
                .unwrap_or_default();
            (Some(id), name, detail)
        });

        view()
            .w_full()
            .pt(move || px(safe_area().top.0 + 4.0))
            .px_4()
            .items_center()
            .child(
                button()
                    .test_id("phone-ohos-live-view-pill")
                    .on_press(move || {
                        if let (Some(id), _, _) = active_summary.get_untracked() {
                            store.select_profile(id);
                            store.push_phone_route(PhoneRoute::ConnectionDetails(id));
                        }
                    })
                    .h(px(28.0))
                    .px_3()
                    .rounded_full()
                    .bg(theme::primary)
                    .border_1()
                    .border_color(theme::primary_border)
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .active(|s| s.scale(motion::press_scale))
                    .child(status_dot(Tone::Connected, 6.5))
                    .child(
                        text(move || active_summary.get().1)
                            .number_of_lines(1)
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::primary_fg),
                    )
                    .child(
                        text(move || active_summary.get().2)
                            .number_of_lines(1)
                            .font_family(theme::mono_font)
                            .tabular_nums()
                            .text_size(px(11.0))
                            .text_color(theme::primary_fg),
                    ),
            )
    })
}

fn phone_native_tab_bar(store: AppStore, is_pushed: Memo<bool>) -> impl IntoElement {
    let selected_index = computed(move || match store.active_tab.get() {
        NavTab::Networks => 0_u32,
        NavTab::Peers => 1_u32,
        NavTab::Diagnostics => 2_u32,
        NavTab::Settings => 3_u32,
    });

    let items = computed(move || {
        let diag_item = {
            let base = TabBarItem::new(store.t("nav.diagnostics_short"))
                .icon(Icon::Diagnostics.tab_icon());
            if store.has_any_error() {
                base.badge("!")
            } else {
                base
            }
        };
        vec![
            TabBarItem::new(store.t("nav.networks")).icon(Icon::Network.tab_icon()),
            TabBarItem::new(store.t("nav.peers_short")).icon(Icon::Peers.tab_icon()),
            diag_item,
            TabBarItem::new(store.t("nav.settings")).icon(Icon::Settings.tab_icon()),
        ]
    });

    tab_bar()
        .test_id("phone-native-tabbar")
        .items(move || items.get())
        .selected_index(move || selected_index.get())
        .hidden(move || is_pushed.get())
        .on_change(move |idx: &u32| {
            let next = match *idx {
                0 => NavTab::Networks,
                1 => NavTab::Peers,
                2 => NavTab::Diagnostics,
                _ => NavTab::Settings,
            };
            store.navigate_tab(next);
        })
}

/// Translucent glass native-style Phone `TabBar` (`glass_surface` + `backdrop_blur(24pt)` +
/// crisp `0.5px` top hairline, ZERO chunky Material-3 oval icon pill, crisp `accent_ink` tint).
fn phone_custom_tab_bar(store: AppStore) -> View {
    let tabs: [(NavTab, Icon, &'static str, &'static str, bool); 4] = [
        (NavTab::Networks, Icon::Network, "nav.networks", "phone-tab-networks", false),
        (NavTab::Peers, Icon::Peers, "nav.peers_short", "phone-tab-peers", false),
        (
            NavTab::Diagnostics,
            Icon::Diagnostics,
            "nav.diagnostics_short",
            "phone-tab-diagnostics",
            true,
        ),
        (NavTab::Settings, Icon::Settings, "nav.settings", "phone-tab-settings", false),
    ];

    let mut row = view()
        .w_full()
        .min_h(px(52.0))
        .px_2()
        .pt_1p5()
        .pb(move || px(safe_area().bottom.0.max(8.0)))
        .flex_row()
        .items_center()
        .justify_around();

    for (tab, glyph, key, tid, show_err) in tabs {
        let active = computed(move || store.active_tab.get() == tab);
        row = row.child(
            button()
                .test_id(tid)
                .selected(move || active.get())
                .accessibility_label(move || Some(SharedString::from(store.t(key))))
                .on_press(move || store.navigate_tab(tab))
                .flex_1()
                .min_h(px(44.0))
                .items_center()
                .justify_center()
                .gap(px(3.0))
                .bg(theme::transparent)
                .active(|s| s.scale(motion::press_scale))
                .focus_visible(theme::focus_ring)
                .child(
                    view()
                        .flex_row()
                        .items_start()
                        .gap_0p5()
                        .child(icon(glyph, 22.0, move || {
                            if active.get() {
                                theme::accent_ink()
                            } else {
                                theme::muted_fg()
                            }
                        }))
                        .child(when(
                            move || show_err && store.has_any_error(),
                            move || status_dot(Tone::Error, 6.0),
                        )),
                )
                .child(
                    text(move || store.t(key))
                        .number_of_lines(1)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if active.get() {
                                theme::accent_ink()
                            } else {
                                theme::muted_fg()
                            }
                        }),
                ),
        );
    }

    view()
        .test_id("phone-tab-bar")
        .w_full()
        .flex_shrink_0()
        .bg(theme::glass_surface)
        .backdrop_blur(px(24.0))
        .child(hairline())
        .child(row)
}
