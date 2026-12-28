//! Tablet & Foldable application shell (`600 <= w < 1024` or `Idiom::Tablet` / unfolded Mate X):
//! - Adaptive sidebar (`200pt` expanded in wide landscape, `72pt` touch Icon Rail when
//!   collapsed or in portrait) with `>= 44×44pt` touch targets
//! - Crease-safe split spacing using [`theme::fold_crease_bounds()`] (`reserved_regions()`
//!   `ReservedRegionKind::FoldCrease`) so controls and cards never straddle a foldable hinge
//! - Slide-over `360pt` Peer Inspector `Sheet` (`Placement::Right`) when inspecting a peer
//! - Compact top bar (`48pt` + `safe_area().top`) with section title, Command Palette trigger,
//!   active-only amber Privacy pill, and `+ 新建` action

use easytier_gui_core::Language;
use nsh_base::{SheetEvent, button, sheet};
use nsh_core::{element::desktop::title_bar as title_bar_insets, prelude::*};

use crate::{
    pages,
    shell::desktop::state_tone,
    state::{AppStore, ModalKind, NavTab},
    ui::{
        controls::{
            ButtonKind, ButtonSize, app_button_icon, hairline, icon_button, status_dot,
        },
        icons::{Icon, icon},
        motion,
        overlays::{MenuAction, styled_context_menu},
        theme::{self, DeviceForm, Elevated, Elevation, Tone, font_size, radius},
    },
};

const PAD_RAIL_W: f32 = 72.0;
const PAD_SIDEBAR_W: f32 = 200.0;
const PAD_INSPECTOR_SHEET_W: f32 = 360.0;

/// Renders the adaptive Tablet / Foldable shell.
pub fn pad_shell(store: AppStore, landscape: bool) -> View {
    let form = DeviceForm::Pad { landscape };
    let drawer_open = signal(false);

    // Wide landscape shows the `200pt` sidebar unless collapsed; portrait uses the `72pt` rail.
    let show_expanded_sidebar = computed(move || {
        landscape && window().width.0 >= 860.0 && !store.sidebar_collapsed.get()
    });

    // Fold crease gap: when a vertical hinge splits the unfolded canvas, insert a crease-safe
    // spacer between left navigation and detail workspace so UI never straddles the hinge.
    let crease_gap = computed(move || {
        theme::fold_crease_bounds()
            .filter(|b| b.size.height.0 > b.size.width.0 && b.size.width.0 > 0.0)
            .map(|b| b.size.width.0.clamp(12.0, 40.0))
            .unwrap_or(0.0)
    });

    view()
        .test_id(if landscape {
            "shell-pad-landscape"
        } else {
            "shell-pad-portrait"
        })
        .flex_1()
        .w_full()
        .h_full()
        .bg(theme::bg)
        .text_color(theme::fg)
        .flex_row()
        // Left navigation column (`200pt` sidebar or `72pt` touch icon rail)
        .child(
            when(show_expanded_sidebar, move || pad_expanded_sidebar(store))
                .otherwise(move || pad_icon_rail(store, drawer_open)),
        )
        // Optional foldable crease clearance band
        .child(when(
            move || crease_gap.get() > 0.0,
            move || {
                view()
                    .test_id("pad-fold-crease-spacer")
                    .w(move || px(crease_gap.get()))
                    .h_full()
                    .flex_shrink_0()
                    .bg(theme::bg)
            },
        ))
        // Right detail workspace
        .child(
            view()
                .test_id("pad-workspace")
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .pr(move || safe_area().right)
                .child(pad_top_bar(store, form))
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .child(pad_main_content(store, form)),
                ),
        )
        // Slide-over left drawer when rail menu button is tapped
        .child(pad_drawer_sheet(store, drawer_open))
        // Slide-over `360pt` right Peer Inspector sheet
        .child(pad_inspector_sheet(store))
}

fn pad_icon_rail(store: AppStore, drawer_open: Signal<bool>) -> View {
    view()
        .test_id("pad-icon-rail")
        .w(move || px(PAD_RAIL_W + safe_area().left.0))
        .flex_shrink_0()
        .h_full()
        .pt(move || px(safe_area().top.0 + 10.0))
        .pb(move || px(safe_area().bottom.0 + 12.0))
        .pl(move || px(safe_area().left.0 + 6.0))
        .pr_1p5()
        .bg(theme::sidebar)
        .border_r_1()
        .border_color(theme::sidebar_border)
        .items_center()
        .justify_between()
        .child(
            view()
                .w_full()
                .items_center()
                .gap_2()
                .child(
                    icon_button(
                        Icon::Sidebar,
                        ButtonKind::Ghost,
                        false,
                        SharedString::from("Open navigation drawer"),
                        move || {
                            if window().width.0 >= 860.0 {
                                store.sidebar_collapsed.set(false);
                            } else {
                                drawer_open.set(true);
                            }
                        },
                    )
                    .test_id("pad-rail-expand-btn"),
                )
                .child(pad_rail_nav_button(
                    store,
                    NavTab::Networks,
                    Icon::Network,
                    "nav.networks",
                    "pad-nav-networks",
                    false,
                ))
                .child(pad_rail_nav_button(
                    store,
                    NavTab::Peers,
                    Icon::Peers,
                    "nav.peers_short",
                    "pad-nav-peers",
                    false,
                ))
                .child(pad_rail_nav_button(
                    store,
                    NavTab::Diagnostics,
                    Icon::Diagnostics,
                    "nav.diagnostics_short",
                    "pad-nav-diagnostics",
                    true,
                ))
                .child(pad_rail_nav_button(
                    store,
                    NavTab::Settings,
                    Icon::Settings,
                    "nav.settings",
                    "pad-nav-settings",
                    false,
                )),
        )
        .child(
            icon_button(
                Icon::Plus,
                ButtonKind::Default,
                false,
                move || SharedString::from(store.t("action.new")),
                move || store.open_new_import_modal(),
            )
            .test_id("pad-rail-new-btn"),
        )
}

fn pad_rail_nav_button(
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
        .w(px(56.0))
        .min_h(px(50.0))
        .py_1p5()
        .rounded(px(radius::INSET))
        .bg(move || {
            if active.get() {
                theme::sidebar_accent()
            } else {
                theme::transparent()
            }
        })
        .items_center()
        .justify_center()
        .gap_1()
        .hover(|s| s.bg(theme::hover_wash))
        .active(|s| s.scale(motion::press_scale))
        .focus_visible(theme::focus_ring)
        .child(
            view()
                .flex_row()
                .items_start()
                .gap_0p5()
                .child(icon(glyph, 18.0, move || {
                    if active.get() {
                        theme::accent_ink()
                    } else {
                        theme::muted_fg()
                    }
                }))
                .child(when(
                    move || show_error_dot && store.has_any_error(),
                    move || status_dot(Tone::Error, 6.0),
                )),
        )
        .child(
            text(move || store.t(label_key))
                .number_of_lines(1)
                .text_size(px(10.5))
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

fn pad_expanded_sidebar(store: AppStore) -> View {
    view()
        .test_id("pad-sidebar")
        .w(move || px(PAD_SIDEBAR_W + safe_area().left.0))
        .flex_shrink_0()
        .h_full()
        .pt(move || px(safe_area().top.0 + 8.0))
        .pb(move || px(safe_area().bottom.0 + 10.0))
        .pl(move || px(safe_area().left.0))
        .bg(theme::sidebar)
        .border_r_1()
        .border_color(theme::sidebar_border)
        .child(
            view()
                .w_full()
                .px_3()
                .pb_2()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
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
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg),
                        ),
                )
                .child(
                    icon_button(
                        Icon::Sidebar,
                        ButtonKind::Ghost,
                        true,
                        SharedString::from("Collapse sidebar"),
                        move || store.sidebar_collapsed.set(true),
                    )
                    .test_id("pad-sidebar-collapse-btn"),
                ),
        )
        .child(pad_sidebar_nav_list(store, None))
}

fn pad_sidebar_nav_list(store: AppStore, close_drawer: Option<Signal<bool>>) -> View {
    let nav_items: [(NavTab, Icon, &'static str, &'static str, bool); 4] = [
        (NavTab::Networks, Icon::Network, "nav.networks", "pad-sb-networks", false),
        (NavTab::Peers, Icon::Peers, "nav.peers", "pad-sb-peers", false),
        (
            NavTab::Diagnostics,
            Icon::Diagnostics,
            "nav.diagnostics",
            "pad-sb-diagnostics",
            true,
        ),
        (NavTab::Settings, Icon::Settings, "nav.settings", "pad-sb-settings", false),
    ];

    let mut nav_col = view().w_full().px_2().gap_1();
    for (tab, glyph, key, tid, err_dot) in nav_items {
        let active = computed(move || store.active_tab.get() == tab && !store.editor_open.get());
        nav_col = nav_col.child(
            button()
                .test_id(tid)
                .selected(move || active.get())
                .on_press(move || {
                    store.navigate_tab(tab);
                    if let Some(d) = close_drawer {
                        d.set(false);
                    }
                })
                .w_full()
                .min_h(px(40.0))
                .px_2p5()
                .rounded(px(radius::TOUCH_CONTROL))
                .bg(move || {
                    if active.get() {
                        theme::sidebar_accent()
                    } else {
                        theme::transparent()
                    }
                })
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .hover(|s| s.bg(theme::hover_wash))
                .active(|s| s.bg(theme::press_wash))
                .focus_visible(theme::focus_ring)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon(glyph, 16.0, move || {
                            if active.get() {
                                theme::accent_ink()
                            } else {
                                theme::muted_fg()
                            }
                        }))
                        .child(
                            text(move || store.t(key))
                                .number_of_lines(1)
                                .text_size(px(font_size::BODY))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || {
                                    if active.get() {
                                        theme::fg()
                                    } else {
                                        theme::sidebar_fg()
                                    }
                                }),
                        ),
                )
                .child(when(
                    move || err_dot && store.has_any_error(),
                    move || status_dot(Tone::Error, 6.0),
                )),
        );
    }

    view()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .child(nav_col)
        .child(view().my_2().child(hairline()))
        .child(
            view()
                .px_3()
                .pb_1()
                .child(
                    text(move || store.t("hero.my_networks"))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text_faint),
                ),
        )
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .child(view().w_full().px_2().gap_0p5().child(each(
                    move || store.sorted_profiles(),
                    |p| p.instance_id,
                    move |p_sig, _| {
                        let id = p_sig.with_untracked(|p| p.instance_id);
                        let selected = computed(move || store.selected_id.get() == Some(id));
                        let menu_meta =
                            computed(move || (p_sig.with(|p| p.pinned), store.language()));
                        let pin_tid = format!("pad-pin-{id}");
                        dynamic(move || {
                            let (is_pinned, _lang) = menu_meta.get();
                            let pin_tid = pin_tid.clone();
                            untracked(move || {
                                let row_btn = button()
                                    .on_press(move || {
                                        store.select_profile(id);
                                        store.navigate_tab(NavTab::Networks);
                                        if let Some(d) = close_drawer {
                                            d.set(false);
                                        }
                                    })
                                    .w_full()
                                    .min_h(px(38.0))
                                    .px_2p5()
                                    .rounded(px(radius::TOUCH_CONTROL))
                                    .bg(move || {
                                        if selected.get() {
                                            theme::sidebar_accent()
                                        } else {
                                            theme::transparent()
                                        }
                                    })
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .hover(|s| s.bg(theme::hover_wash))
                                    .child(status_dot(
                                        move || state_tone(&store.connection_state(id)),
                                        7.0,
                                    ))
                                    .child(
                                        text(move || p_sig.with(|p| p.label().to_string()))
                                            .number_of_lines(1)
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::fg),
                                    )
                                    .child(when(
                                        move || is_pinned,
                                        move || {
                                            view()
                                                .test_id(&pin_tid)
                                                .flex_shrink_0()
                                                .child(icon(Icon::Pin, 11.5, theme::accent_ink))
                                        },
                                    ));

                                let pin_label = if is_pinned {
                                    store.t_untracked("action.unpin")
                                } else {
                                    store.t_untracked("action.pin")
                                };
                                let actions = vec![
                                    MenuAction::new(SharedString::from(pin_label), move || {
                                        store.toggle_pin_profile(id);
                                    })
                                    .icon(Icon::Pin),
                                    MenuAction::new(
                                        SharedString::from(store.t_untracked("action.rename")),
                                        move || {
                                            store.open_modal(ModalKind::RenameProfile { id });
                                        },
                                    )
                                    .icon(Icon::Edit),
                                    MenuAction::new(
                                        SharedString::from(store.t_untracked("action.edit_config")),
                                        move || {
                                            store.open_editor(id, false);
                                        },
                                    )
                                    .icon(Icon::Sliders)
                                    .separator_before(),
                                    MenuAction::new(
                                        SharedString::from(store.t_untracked("action.delete")),
                                        move || {
                                            store
                                                .open_modal(ModalKind::DeleteConfirm { instance_id: id });
                                        },
                                    )
                                    .icon(Icon::Trash)
                                    .destructive(true)
                                    .separator_before(),
                                ];
                                styled_context_menu(row_btn, actions).into_element()
                            })
                        })
                    },
                ))),
        )
}

fn pad_top_bar(store: AppStore, _form: DeviceForm) -> View {
    let title = computed(move || {
        if store.editor_open.get() {
            return store.t("action.edit_config");
        }
        match store.active_tab.get() {
            NavTab::Networks => store.t("nav.networks"),
            NavTab::Peers => store.t("nav.peers"),
            NavTab::Diagnostics => store.t("nav.diagnostics"),
            NavTab::Settings => store.t("nav.settings"),
        }
    });

    view()
        .test_id("pad-topbar")
        .w_full()
        .flex_shrink_0()
        .pt(move || px(safe_area().top.0.max(title_bar_insets().top.0 * 0.25) + 4.0))
        .pb_2()
        .pl_4()
        .pr(move || px(title_bar_insets().right.0 + 16.0))
        .min_h(px(48.0))
        .bg(theme::bg)
        .border_b_1()
        .border_color(theme::surface_line)
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            text(move || title.get())
                .number_of_lines(1)
                .text_size(px(font_size::PAGE_TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(when(
                    move || store.is_privacy_masked(),
                    move || {
                        view()
                            .h(px(24.0))
                            .px_2()
                            .rounded_full()
                            .bg(theme::status_relay_tint)
                            .border_1()
                            .border_color(theme::status_relay)
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(icon(Icon::EyeOff, 12.0, theme::status_relay))
                            .child(
                                text(move || {
                                    if store.language() == Language::ZhCn {
                                        "隐私"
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
                .child(
                    icon_button(
                        Icon::Search,
                        ButtonKind::Ghost,
                        false,
                        move || SharedString::from(store.t("action.command_palette")),
                        move || store.toggle_command_palette(),
                    )
                    .test_id("pad-search-btn"),
                )
                .child(
                    app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Sm,
                        Icon::Plus,
                        move || SharedString::from(store.t("action.new")),
                        move || store.open_new_import_modal(),
                    )
                    .test_id("pad-new-btn"),
                ),
        )
}

fn pad_main_content(store: AppStore, form: DeviceForm) -> impl IntoElement {
    dynamic(move || {
        let editor_open = store.editor_open.get();
        let tab = store.active_tab.get();
        untracked(move || {
            if editor_open {
                pages::editor::editor_page(store, form).into_element()
            } else {
                match tab {
                    NavTab::Networks => pages::networks::networks_page(store, form).into_element(),
                    NavTab::Peers => pages::peers::peers_page(store, form).into_element(),
                    NavTab::Diagnostics => {
                        pages::diagnostics::diagnostics_page(store, form).into_element()
                    }
                    NavTab::Settings => pages::settings::settings_page(store, form).into_element(),
                }
            }
        })
    })
}

fn pad_drawer_sheet(store: AppStore, drawer_open: Signal<bool>) -> impl IntoElement {
    sheet()
        .side(Placement::Left)
        .open(move || Some(drawer_open.get()))
        .on_open_change(move |ev: &SheetEvent| {
            if let SheetEvent::OpenChange(open, _) = ev {
                drawer_open.set(*open);
            }
        })
        .on_cancel(move || drawer_open.set(false))
        .backdrop_style(|s| s.bg(theme::scrim))
        .popup_style(|s| {
            s.w(px(264.0))
                .h_full()
                .bg(theme::sidebar)
                .border_r_1()
                .border_color(theme::sidebar_border)
                .surface_elevation(Elevation::Modal)
        })
        .child(
            view()
                .flex_1()
                .w_full()
                .h_full()
                .pt(move || px(safe_area().top.0 + 10.0))
                .pb(move || px(safe_area().bottom.0 + 12.0))
                .child(
                    view()
                        .w_full()
                        .px_3()
                        .pb_2()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            text(move || store.t("app.name"))
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg),
                        )
                        .child(icon_button(
                            Icon::Close,
                            ButtonKind::Ghost,
                            false,
                            SharedString::from("Close drawer"),
                            move || drawer_open.set(false),
                        )),
                )
                .child(pad_sidebar_nav_list(store, Some(drawer_open))),
        )
}

fn pad_inspector_sheet(store: AppStore) -> impl IntoElement {
    let open = computed(move || store.inspector_peer_id.get().is_some());

    sheet()
        .side(Placement::Right)
        .open(move || Some(open.get()))
        .on_open_change(move |ev: &SheetEvent| {
            if let SheetEvent::OpenChange(false, _) = ev {
                store.inspector_peer_id.set(None);
            }
        })
        .on_cancel(move || store.inspector_peer_id.set(None))
        .backdrop_style(|s| s.bg(theme::scrim))
        .popup_style(|s| {
            s.w(px(PAD_INSPECTOR_SHEET_W))
                .h_full()
                .bg(theme::card)
                .border_l_1()
                .border_color(theme::card_border)
                .surface_elevation(Elevation::Modal)
        })
        .child(
            view()
                .test_id("pad-inspector-sheet")
                .flex_1()
                .w_full()
                .h_full()
                .pt(move || px(safe_area().top.0 + 4.0))
                .pb(move || px(safe_area().bottom.0 + 8.0))
                .child(
                    view()
                        .w_full()
                        .h(px(46.0))
                        .px_3()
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
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::fg),
                        )
                        .child(
                            icon_button(
                                Icon::Close,
                                ButtonKind::Ghost,
                                false,
                                SharedString::from("Close inspector"),
                                move || store.inspector_peer_id.set(None),
                            )
                            .test_id("pad-inspector-close"),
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
                        store.active_modal.get() == ModalKind::None && !store.command_open.get()
                    },
                    move || crate::shell::store_toast_overlay(store),
                )),
        )
}
