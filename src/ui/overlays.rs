//! NSH `0.11.0` Overlay family aligned 1:1 with `design/01-design-system-and-nsh-spec.md` §2.6.4:
//! - Tiered `adaptive_dialog`: Desktop/Tablet centered `12pt` Dialog (`Sm 392pt` / `Md 500pt`,
//!   strict 3-part Header w/ `24×24pt` ghost `×`, Body `16pt`, Footer Cancel left / Commit right);
//!   Phone auto-adapts to native Bottom `Sheet` (`16pt` top corners, `36×4pt` grabber, safe area).
//! - `confirm_destructive_dialog`: Custom styled NSH Dialog / Bottom Sheet with solid crimson
//!   commit (avoids HarmonyOS ArkUI `AlertDialog` missing destructive red role).
//! - `phone_action_sheet`: Mobile native Bottom Action Sheet (`46pt` grouped rows + separated `取消`).
//! - `anchored_menu` & `styled_context_menu`: Concentric `10pt` outer / `4pt` `p_1` / `6pt` item,
//!   `28pt` Desktop / `46pt` Touch items, `1px` separator, destructive red item.
//! - `command_palette_dialog`: `520pt` top-third NSH Command Palette (`nsh_base::command`).
//! - `ToastController` & `toast_overlay`: Compact `min-h 34pt` / `max-w 320pt` ToastStack w/ SVG icons.

use std::rc::Rc;
use std::time::Duration;

use nsh_base::{
    Anchor, CommandEntry, CommandGroup, CommandItem, ContextMenuElement, MenuElement, SheetEvent,
    SwipeDirection, ToastManager, ToastMotion, ToastOptions, ToastStackState,
    ToastTransitionStatus, button, command, context_menu, dialog, menu, menu_item,
    menu_separator, sheet, toast, toast_stack,
};
use nsh_core::{prelude::*, time::now};

use super::{
    controls::{ButtonKind, ButtonSize, app_button, hairline, icon_button},
    icons::{Icon, icon, icon_reactive},
    motion,
    theme::{self, DeviceForm, Elevated, Elevation, Tone, font_size, radius},
};

// ---------------------------------------------------------------------------
// 1. Tiered Adaptive Dialog & Phone Bottom Sheet
// ---------------------------------------------------------------------------

/// Decision-driven NSH Dialog width tier (§2.6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DialogSize {
    /// Short confirmations & compact forms (`392pt`: Delete, Switch Tunnel, Add WG Client).
    Sm,
    /// Medium multi-section workflows (`500pt`: New/Import, Share QR/URI/TOML).
    #[default]
    Md,
}

impl DialogSize {
    pub const fn width_pt(self) -> f32 {
        match self {
            Self::Sm => 392.0,
            Self::Md => 500.0,
        }
    }
}

/// Adaptive NSH Dialog (Desktop/Tablet centered `12pt` card) ↔ Native Bottom `Sheet` (Phone).
pub fn adaptive_dialog<FB, EB, FF, EF>(
    open: impl IntoReactive<bool>,
    size: DialogSize,
    title: impl IntoReactive<SharedString>,
    subtitle: Option<SharedString>,
    on_close: impl Fn() + 'static,
    build_body: FB,
    build_footer: Option<FF>,
) -> View
where
    FB: Fn() -> EB + 'static,
    EB: IntoElement,
    FF: Fn() -> EF + 'static,
    EF: IntoElement,
{
    let open_rx = open.into_reactive();
    let title_rx = title.into_reactive();
    let on_close: Rc<dyn Fn()> = Rc::new(on_close);
    let body_fn: Rc<dyn Fn() -> AnyElement> = Rc::new(move || build_body().into_element());
    let footer_fn: Option<Rc<dyn Fn() -> AnyElement>> =
        build_footer.map(|f| Rc::new(move || f().into_element()) as Rc<dyn Fn() -> AnyElement>);
    let form = computed(theme::detect_device_form);

    view().child(dynamic(move || {
        let current_form = form.get();
        let open_rx = open_rx.clone();
        let title_rx = title_rx.clone();
        let subtitle = subtitle.clone();
        let close = on_close.clone();
        let make_body = body_fn.clone();
        let make_footer = footer_fn.clone();

        untracked(move || match current_form {
            DeviceForm::Phone => {
                let close_evt = close.clone();
                let close_btn = close.clone();
                let title_a11y = title_rx.clone();
                let title_head = title_rx.clone();
                let has_subtitle = subtitle.is_some();
                let has_footer = make_footer.is_some();

                let mut head_text = view().flex_1().min_w(px(0.0)).gap_0p5().child(
                    text(move || title_head.get())
                        .number_of_lines(1)
                        .text_size(px(15.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::popover_fg),
                );
                if let Some(sub) = subtitle {
                    head_text = head_text.child(
                        text(sub)
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                    );
                }

                let sheet_metrics = move || {
                    let win_h = window().height.0;
                    let insets = safe_area();
                    let kb = keyboard_height().0;
                    let pb_val = kb.max(insets.bottom.0) + 16.0;
                    let avail = (win_h - insets.top.0 - 24.0).max(260.0);
                    let panel_max_h = if kb > insets.bottom.0 {
                        avail.max(240.0)
                    } else {
                        (avail * 0.90).max(260.0)
                    };
                    let header_est = if has_subtitle { 68.0 } else { 48.0 };
                    let footer_est = if has_footer { 66.0 } else { 0.0 };
                    let scroll_max_h =
                        (panel_max_h - header_est - footer_est - pb_val).max(120.0);
                    (panel_max_h, pb_val, scroll_max_h)
                };

                let mut panel = view()
                    .test_id("adaptive-dialog-surface")
                    .w_full()
                    .max_h(move || px(sheet_metrics().0))
                    .pb(move || px(sheet_metrics().1))
                    .child(
                        view()
                            .w_full()
                            .flex_shrink_0()
                            .px_4()
                            .py_2p5()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(head_text)
                            .child(icon_button(
                                Icon::Close,
                                ButtonKind::Ghost,
                                true,
                                SharedString::from("Close"),
                                move || close_btn(),
                            )),
                    )
                    .child(hairline())
                    .child(
                        scroll()
                            .test_id("adaptive-dialog-scroll")
                            .w_full()
                            .max_h(move || px(sheet_metrics().2))
                            .keyboard_taps(KeyboardTaps::Handled)
                            .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
                            .child(
                                view()
                                    .test_id("adaptive-dialog-body")
                                    .w_full()
                                    .p_4()
                                    .gap_3()
                                    .child(make_body()),
                            ),
                    );

                if let Some(foot) = make_footer {
                    panel = panel.child(hairline()).child(
                        view()
                            .test_id("adaptive-dialog-footer")
                            .w_full()
                            .flex_shrink_0()
                            .px_4()
                            .pt_3()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(foot()),
                    );
                }
                if let Some(store) = use_context::<crate::state::AppStore>() {
                    panel = panel.child(crate::shell::store_toast_overlay(store));
                }

                sheet()
                    .open(move || Some(open_rx.get()))
                    .side(Placement::Bottom)
                    .close_on_swipe(true)
                    .close_on_escape(true)
                    .close_on_backdrop_press(true)
                    .grabber(true)
                    .accessibility_label(move || Some(title_a11y.get()))
                    .on_open_change(move |e: &SheetEvent| {
                        if let SheetEvent::OpenChange(false, _) = e {
                            close_evt();
                        }
                    })
                    .backdrop_style(|s| s.bg(theme::scrim))
                    .grabber_style(|s| {
                        s.w(px(36.0))
                            .h(px(4.0))
                            .mt_2()
                            .mb_1()
                            .self_center()
                            .rounded_full()
                            .bg(theme::input)
                    })
                    .popup_style(|s| {
                        s.rounded_t(px(radius::SHEET))
                            .bg(theme::popover)
                            .border_t_1()
                            .border_color(theme::border)
                            .surface_elevation(Elevation::Modal)
                    })
                    .child(panel)
                    .into_element()
            }
            DeviceForm::Desktop | DeviceForm::Pad { .. } => {
                let open_when = open_rx.clone();
                let close_cancel = close.clone();
                let close_scrim = close.clone();
                let close_btn = close.clone();
                let title_a11y = title_rx.clone();
                let title_head = title_rx.clone();
                let target_w = size.width_pt();

                when(
                    move || open_when.get(),
                    move || {
                        let close_cancel = close_cancel.clone();
                        let close_scrim = close_scrim.clone();
                        let close_btn = close_btn.clone();
                        let title_a11y = title_a11y.clone();
                        let title_head = title_head.clone();
                        let subtitle = subtitle.clone();
                        let make_body = make_body.clone();
                        let make_footer = make_footer.clone();

                        untracked(move || {
                            let has_subtitle = subtitle.is_some();
                            let has_footer = make_footer.is_some();
                            let dialog_metrics = move || {
                                let card_max_h = (window().height.0 - 48.0).max(240.0);
                                let header_est = if has_subtitle { 78.0 } else { 52.0 };
                                let footer_est = if has_footer { 58.0 } else { 0.0 };
                                let scroll_max_h =
                                    (card_max_h - header_est - footer_est).max(120.0);
                                (card_max_h, scroll_max_h)
                            };

                            let mut head_text = view().flex_1().min_w(px(0.0)).gap_0p5().child(
                                text(move || title_head.get())
                                    .number_of_lines(1)
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::popover_fg),
                            );
                            if let Some(sub) = subtitle {
                                head_text = head_text.child(
                                    text(sub)
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::muted_fg),
                                );
                            }

                            let mut card = view()
                                .test_id("adaptive-dialog-surface")
                                .w(move || px((window().width.0 - 28.0).min(target_w)))
                                .max_h(move || px(dialog_metrics().0))
                                .rounded(px(radius::CARD))
                                .border_curve(BorderCurve::Continuous)
                                .bg(theme::popover)
                                .border_1()
                                .border_color(theme::border)
                                .surface_elevation(Elevation::Modal)
                                .overflow_hidden()
                                .child(
                                    view()
                                        .w_full()
                                        .flex_shrink_0()
                                        .px_4()
                                        .py_3()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(head_text)
                                        .child(icon_button(
                                            Icon::Close,
                                            ButtonKind::Ghost,
                                            true,
                                            SharedString::from("Close dialog"),
                                            move || close_btn(),
                                        )),
                                )
                                .child(hairline())
                                .child(
                                    scroll()
                                        .test_id("adaptive-dialog-scroll")
                                        .w_full()
                                        .max_h(move || px(dialog_metrics().1))
                                        .child(
                                            view()
                                                .test_id("adaptive-dialog-body")
                                                .w_full()
                                                .p_4()
                                                .gap_3()
                                                .child(make_body()),
                                        ),
                                );

                            if let Some(foot) = make_footer {
                                card = card.child(hairline()).child(
                                    view()
                                        .test_id("adaptive-dialog-footer")
                                        .w_full()
                                        .flex_shrink_0()
                                        .px_4()
                                        .py_2p5()
                                        .flex_row()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .child(foot()),
                                );
                            }

                            let mut modal_root = view()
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
                                        .on_press(move || close_scrim()),
                                )
                                .child(card);
                            if let Some(store) = use_context::<crate::state::AppStore>() {
                                modal_root =
                                    modal_root.child(crate::shell::store_toast_overlay(store));
                            }

                            dialog()
                                .animation(if reduce_motion() {
                                    ModalAnimation::None
                                } else {
                                    ModalAnimation::Fade
                                })
                                .label(move || title_a11y.get())
                                .on_cancel(move || close_cancel())
                                .child(modal_root)
                        })
                    },
                )
                .into_element()
            }
        })
    }))
}

/// Custom styled destructive confirmation (`Sm 392pt` Dialog on Desktop/Tablet, Bottom Sheet on Phone).
/// Used instead of native `AlertDialog` so HarmonyOS renders a clear crimson destructive action.
pub fn confirm_destructive_dialog(
    open: impl IntoReactive<bool>,
    title: impl IntoReactive<SharedString>,
    body: impl IntoReactive<SharedString>,
    cancel_label: impl IntoReactive<SharedString>,
    confirm_label: impl IntoReactive<SharedString>,
    on_cancel: impl Fn() + 'static,
    on_confirm: impl Fn() + 'static,
) -> View {
    let body_rx = body.into_reactive();
    let cancel_rx = cancel_label.into_reactive();
    let confirm_rx = confirm_label.into_reactive();
    let on_cancel: Rc<dyn Fn()> = Rc::new(on_cancel);
    let on_confirm: Rc<dyn Fn()> = Rc::new(on_confirm);

    let close_for_dialog = on_cancel.clone();
    let cancel_for_btn = on_cancel;

    adaptive_dialog(
        open,
        DialogSize::Sm,
        title,
        None,
        move || close_for_dialog(),
        move || {
            let b = body_rx.clone();
            text(move || b.get())
                .text_size(px(font_size::CONTROL))
                .text_color(theme::muted_fg)
        },
        Some(move || {
            let c_lbl = cancel_rx.clone();
            let ok_lbl = confirm_rx.clone();
            let c_cb = cancel_for_btn.clone();
            let ok_cb = on_confirm.clone();
            let cancel_btn = app_button(
                ButtonKind::Default,
                ButtonSize::Md,
                move || c_lbl.get(),
                move || c_cb(),
            );
            let ok_btn = app_button(
                ButtonKind::Destructive,
                ButtonSize::Md,
                move || ok_lbl.get(),
                move || ok_cb(),
            );
            if theme::detect_device_form().is_phone() {
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .child(cancel_btn.flex_1().h(px(42.0)).rounded(move || px(10.0)))
                    .child(ok_btn.flex_1().h(px(42.0)).rounded(move || px(10.0)))
            } else {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(cancel_btn)
                    .child(ok_btn)
            }
        }),
    )
}

// ---------------------------------------------------------------------------
// 2. Native Mobile Bottom Action Sheet (`⋯` More Actions on Phone)
// ---------------------------------------------------------------------------

/// Action item descriptor shared by [`anchored_menu`], [`styled_context_menu`], and [`phone_action_sheet`].
pub struct MenuAction {
    pub label: SharedString,
    pub icon: Option<Icon>,
    pub shortcut: Option<SharedString>,
    pub destructive: bool,
    pub disabled: bool,
    pub separator_before: bool,
    pub on_select: Rc<dyn Fn()>,
}

impl MenuAction {
    pub fn new(label: impl Into<SharedString>, on_select: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            icon: None,
            shortcut: None,
            destructive: false,
            disabled: false,
            separator_before: false,
            on_select: Rc::new(on_select),
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn separator_before(mut self) -> Self {
        self.separator_before = true;
        self
    }
}

/// Native Phone Bottom Action Sheet (§2.6.4):
/// - `36×4pt` centered grabber + muted title (ZERO redundant `×` button!)
/// - `46pt` grouped action rows w/ `1px` inset hairlines, destructive item in red
/// - Separated full-width `取消` row at bottom + bottom safe area.
pub fn phone_action_sheet(
    open: impl IntoReactive<bool>,
    title: impl IntoReactive<SharedString>,
    actions: Vec<MenuAction>,
    cancel_label: impl IntoReactive<SharedString>,
    on_close: impl Fn() + 'static,
) -> impl IntoElement {
    let open_rx = open.into_reactive();
    let title_rx = title.into_reactive();
    let cancel_rx = cancel_label.into_reactive();
    let on_close: Rc<dyn Fn()> = Rc::new(on_close);
    let close_evt = on_close.clone();
    let close_cancel = on_close.clone();
    let title_a11y = title_rx.clone();

    let (normal, destructive): (Vec<_>, Vec<_>) =
        actions.into_iter().partition(|a| !a.destructive);

    let build_group = |items: Vec<MenuAction>, close_after: Rc<dyn Fn()>| {
        let mut group = view()
            .w_full()
            .rounded(px(radius::MOBILE_CARD))
            .border_curve(BorderCurve::Continuous)
            .bg(theme::mobile_card)
            .overflow_hidden();
        let count = items.len();
        for (idx, act) in items.into_iter().enumerate() {
            let cb = act.on_select;
            let closer = close_after.clone();
            let is_danger = act.destructive;
            let mut row = button()
                .disabled(act.disabled)
                .on_press(move || {
                    closer();
                    cb();
                })
                .w_full()
                .h(px(46.0))
                .px_4()
                .flex_row()
                .items_center()
                .gap_3()
                .hover(|s| s.bg(theme::hover_wash))
                .active(|s| s.bg(theme::press_wash))
                .disabled_style(|s| s.opacity(0.4));

            if let Some(ic) = act.icon {
                row = row.child(icon(ic, 17.0, move || {
                    if is_danger {
                        theme::status_error()
                    } else {
                        theme::muted_fg()
                    }
                }));
            }
            row = row.child(
                text(act.label)
                    .flex_1()
                    .min_w(px(0.0))
                    .number_of_lines(1)
                    .text_size(px(font_size::BODY_MOBILE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if is_danger {
                            theme::status_error()
                        } else {
                            theme::fg()
                        }
                    }),
            );
            group = group.child(row);
            if idx + 1 < count {
                group = group.child(view().w_full().pl_4().child(hairline()));
            }
        }
        group
    };

    let mut groups_col = view()
        .w_full()
        .gap_2p5()
        .child(build_group(normal, on_close.clone()));

    if !destructive.is_empty() {
        groups_col = groups_col.child(build_group(destructive, on_close));
    }

    let mut content = view()
        .test_id("phone-action-sheet-surface")
        .w_full()
        .px_3p5()
        .pt_1()
        .pb(move || px(safe_area().bottom.0 + 16.0))
        .gap_2p5()
        .child(
            view()
                .w_full()
                .flex_shrink_0()
                .py_1()
                .items_center()
                .child(
                    text(move || title_rx.get())
                        .number_of_lines(1)
                        .text_size(px(font_size::CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::muted_fg),
                ),
        )
        .child(
            scroll()
                .w_full()
                .max_h(move || px((window().height.0 * 0.62).max(160.0)))
                .child(groups_col),
        )
        .child(
            button()
                .on_press(move || close_cancel())
                .w_full()
                .h(px(48.0))
                .flex_shrink_0()
                .rounded(px(radius::MOBILE_CARD))
                .border_curve(BorderCurve::Continuous)
                .bg(theme::mobile_card)
                .items_center()
                .justify_center()
                .hover(|s| s.bg(theme::hover_wash))
                .active(|s| s.bg(theme::press_wash))
                .child(
                    text(move || cancel_rx.get())
                        .text_size(px(font_size::BODY_MOBILE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg),
                ),
        );
    if let Some(store) = use_context::<crate::state::AppStore>() {
        content = content.child(crate::shell::store_toast_overlay(store));
    }

    sheet()
        .open(move || Some(open_rx.get()))
        .side(Placement::Bottom)
        .close_on_swipe(true)
        .close_on_escape(true)
        .close_on_backdrop_press(true)
        .grabber(true)
        .accessibility_label(move || Some(title_a11y.get()))
        .on_open_change(move |e: &SheetEvent| {
            if let SheetEvent::OpenChange(false, _) = e {
                close_evt();
            }
        })
        .backdrop_style(|s| s.bg(theme::scrim))
        .grabber_style(|s| {
            s.w(px(36.0))
                .h(px(4.0))
                .mt_2()
                .mb_1()
                .self_center()
                .rounded_full()
                .bg(theme::input)
        })
        .popup_style(|s| {
            s.rounded_t(px(radius::SHEET))
                .bg(theme::mobile_background)
                .surface_elevation(Elevation::Modal)
        })
        .child(content)
}

// ---------------------------------------------------------------------------
// 3. Anchored NSH Menu & ContextMenu (Concentric 10pt / p-1 / 6pt geometry)
// ---------------------------------------------------------------------------

fn render_menu_items(actions: Vec<MenuAction>) -> Vec<AnyElement> {
    let mut nodes = Vec::with_capacity(actions.len() + 2);
    for act in actions {
        if act.separator_before {
            nodes.push(
                menu_separator()
                    .h(px(1.0))
                    .my_1()
                    .mx_1()
                    .bg(theme::surface_line)
                    .into_element(),
            );
        }
        let cb = act.on_select;
        let danger = act.destructive;
        let mut item = menu_item()
            .disabled(act.disabled)
            .on_select(move || cb())
            .min_h(move || {
                px(if theme::detect_device_form().is_desktop() {
                    28.0
                } else {
                    46.0
                })
            })
            .px_2()
            .rounded(px(radius::CONTROL))
            .flex_row()
            .items_center()
            .gap_2()
            .hover(|s| s.bg(theme::accent))
            .focus(|s| s.bg(theme::accent))
            .disabled_style(|s| s.opacity(0.35));

        if let Some(ic) = act.icon {
            item = item.child(icon(ic, 14.0, move || {
                if danger {
                    theme::status_error()
                } else {
                    theme::muted_fg()
                }
            }));
        }
        item = item.child(
            text(act.label)
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(1)
                .text_size(px(font_size::CONTROL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if danger {
                        theme::status_error()
                    } else {
                        theme::popover_fg()
                    }
                }),
        );
        if let Some(sc) = act.shortcut {
            item = item.child(
                text(sc)
                    .font_family(theme::mono_font)
                    .text_size(px(11.5))
                    .text_color(theme::text_faint),
            );
        }
        nodes.push(item.into_element());
    }
    nodes
}

/// Anchored NSH `Menu` (`10pt` radius, `p_1` `4pt` padding, concentric `6pt` rows, viewport-clamped).
pub fn anchored_menu(trigger: impl IntoElement, actions: Vec<MenuAction>) -> MenuElement {
    menu()
        .offset(px(4.0))
        .margin(px(8.0))
        .backdrop_style(|s| s.bg(theme::scrim))
        .popup_style(|s| {
            s.min_w(px(196.0))
                .p_1()
                .rounded(px(radius::POPOVER))
                .border_1()
                .border_color(theme::border)
                .bg(theme::popover)
                .surface_elevation(Elevation::Popover)
        })
        .trigger(trigger)
        .children(render_menu_items(actions))
}

/// Right-click / long-press NSH `ContextMenu` sharing the exact `Menu` surface & row geometry.
pub fn styled_context_menu(
    trigger: impl IntoElement,
    actions: Vec<MenuAction>,
) -> ContextMenuElement {
    context_menu()
        .margin(px(8.0))
        .backdrop_style(|s| s.bg(theme::scrim))
        .popup_style(|s| {
            s.min_w(px(196.0))
                .p_1()
                .rounded(px(radius::POPOVER))
                .border_1()
                .border_color(theme::border)
                .bg(theme::popover)
                .surface_elevation(Elevation::Popover)
        })
        .trigger(trigger)
        .children(render_menu_items(actions))
}

// ---------------------------------------------------------------------------
// 4. NSH Command Palette (`Cmd/Ctrl+K`, 520pt top-third)
// ---------------------------------------------------------------------------

/// `520pt` top-third NSH Command Palette wrapping `nsh_base::command` with grouped headers,
/// keyboard `↑`/`↓`/`Enter`/`Esc`, and slim `28pt` footer keyhint bar.
pub fn command_palette_dialog(
    open: impl IntoReactive<bool>,
    items: impl IntoReactive<Vec<CommandItem>>,
    placeholder: impl IntoReactive<SharedString>,
    empty_label: impl IntoReactive<SharedString>,
    footer_hint: impl IntoReactive<SharedString>,
    on_select: impl Fn(SharedString) + 'static,
    on_close: impl Fn() + 'static,
) -> impl IntoElement {
    let open_rx = open.into_reactive();
    let items_rx = items.into_reactive();
    let ph_rx = placeholder.into_reactive();
    let empty_rx = empty_label.into_reactive();
    let footer_rx = footer_hint.into_reactive();
    let on_select: Rc<dyn Fn(SharedString)> = Rc::new(on_select);
    let on_close: Rc<dyn Fn()> = Rc::new(on_close);

    when(
        move || open_rx.get(),
        move || {
            let items_rx = items_rx.clone();
            let ph_rx = ph_rx.clone();
            let empty_rx = empty_rx.clone();
            let footer_rx = footer_rx.clone();
            let on_select = on_select.clone();
            let close_dialog = on_close.clone();
            let close_scrim = on_close.clone();
            let close_cmd = on_close.clone();

            untracked(move || {
                let mut modal_root = view()
                    .flex_1()
                    .w_full()
                    .h_full()
                    .items_center()
                    .pt(px(68.0))
                    .px_4()
                    .child(
                        view()
                            .absolute()
                            .inset_0()
                            .bg(theme::scrim)
                            .focusable(false)
                            .on_press(move || close_scrim()),
                    )
                    .child(
                        view()
                            .test_id("command-palette-surface")
                                .w(move || px((window().width.0 - 32.0).min(520.0)))
                                .rounded(px(radius::CARD))
                                .border_curve(BorderCurve::Continuous)
                                .bg(theme::popover)
                                .border_1()
                                .border_color(theme::border)
                                .surface_elevation(Elevation::Modal)
                                .overflow_hidden()
                                .child(
                                    command()
                                        .items(move || items_rx.get())
                                        .auto_focus(true)
                                        .placeholder(move || Some(ph_rx.get()))
                                        .on_select(move |id: &SharedString| {
                                            on_select(id.clone());
                                        })
                                        .on_cancel(move || close_cmd())
                                        .search_prefix(icon(Icon::Search, 15.0, theme::muted_fg))
                                        .search_suffix(
                                            view()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded(px(radius::XS))
                                                .bg(theme::muted)
                                                .border_1()
                                                .border_color(theme::border)
                                                .child(
                                                    text("ESC")
                                                        .font_family(theme::mono_font)
                                                        .text_size(px(10.0))
                                                        .text_color(theme::muted_fg),
                                                ),
                                        )
                                        .search_bar_style(|s| {
                                            s.h(px(42.0))
                                                .px_3p5()
                                                .flex_row()
                                                .items_center()
                                                .gap_2p5()
                                                .border_b_1()
                                                .border_color(theme::border)
                                        })
                                        .search_class("flex-1 text-[13.5px] text-foreground")
                                        .list_class("max-h-[320px] p-1")
                                        .item_class("h-[30px] px-2.5 rounded-[6px] flex-row items-center justify-between focus:bg-accent hover:bg-accent disabled:opacity-40")
                                        .render_group(|g: &CommandGroup| {
                                            text(g.heading.clone())
                                                .px_2p5()
                                                .pt_2()
                                                .pb_1()
                                                .text_size(px(font_size::MICRO))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::text_faint)
                                        })
                                        .render_item(|entry: &CommandEntry| {
                                            let mut row = view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    text(entry.label.clone())
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .number_of_lines(1)
                                                        .text_size(px(font_size::CONTROL))
                                                        .text_color(theme::popover_fg),
                                                );
                                            if let Some(sc) = &entry.shortcut_label {
                                                row = row.child(
                                                    text(sc.clone())
                                                        .font_family(theme::mono_font)
                                                        .text_size(px(11.0))
                                                        .text_color(theme::text_faint),
                                                );
                                            }
                                            row
                                        })
                                        .empty(
                                            view()
                                                .py_6()
                                                .items_center()
                                                .child(
                                                    text(move || empty_rx.get())
                                                        .text_size(px(font_size::CONTROL))
                                                        .text_color(theme::muted_fg),
                                                ),
                                        )
                                        .footer(
                                            view()
                                                .h(px(28.0))
                                                .px_3()
                                                .bg(theme::surface_inset)
                                                .border_t_1()
                                                .border_color(theme::surface_line)
                                                .flex_row()
                                                .items_center()
                                                .child(
                                                    text(move || footer_rx.get())
                                                        .text_size(px(font_size::MICRO))
                                                        .text_color(theme::text_faint),
                                                ),
                                        ),
                                ),
                        );
                if let Some(store) = use_context::<crate::state::AppStore>() {
                    modal_root = modal_root.child(crate::shell::store_toast_overlay(store));
                }
                dialog()
                    .animation(if reduce_motion() {
                        ModalAnimation::None
                    } else {
                        ModalAnimation::Fade
                    })
                    .label(SharedString::from("Command Palette"))
                    .on_cancel(move || close_dialog())
                    .child(modal_root)
            })
        },
    )
}

// ---------------------------------------------------------------------------
// 5. Compact NSH ToastStack (`min-h 34pt`, `max-w 320pt`, 14pt SVG status icon)
// ---------------------------------------------------------------------------

/// Toast semantic category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Connected,
    Warn,
    Error,
}

/// Toast notification payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastPayload {
    pub kind: ToastKind,
    pub message: SharedString,
}

/// Reactive controller managing non-blocking toasts over `nsh_base::ToastManager`.
#[derive(Clone, Copy)]
pub struct ToastController {
    manager: Stored<ToastManager<u64, ToastPayload>>,
    next_id: Stored<u64>,
    state: ToastStackState,
    shown: Signal<Vec<(u64, ToastPayload, ToastTransitionStatus)>>,
}

impl Default for ToastController {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastController {
    pub fn new() -> Self {
        let mut motion = ToastMotion::sonner();
        motion.duration = Duration::from_millis(180);
        motion.exit_duration = Duration::from_millis(150);
        let mgr = ToastManager::<u64, ToastPayload>::new(motion);
        Self {
            manager: stored(mgr),
            next_id: stored(1_u64),
            state: ToastStackState::new(),
            shown: signal(Vec::new()),
        }
    }

    pub fn push(&self, kind: ToastKind, message: impl Into<SharedString>) {
        let payload = ToastPayload {
            kind,
            message: message.into(),
        };
        let duration = match kind {
            ToastKind::Error => Duration::from_millis(4500),
            ToastKind::Warn => Duration::from_millis(3600),
            _ => Duration::from_millis(2600),
        };
        let id = self.next_id.with(|n| {
            let cur = *n;
            *n = cur.wrapping_add(1).max(1);
            cur
        });
        let now_instant = now();
        self.manager.with(|m| {
            m.push(
                id,
                payload,
                ToastOptions::timeout(Some(duration)),
                now_instant,
            );
        });
        self.sync();
    }

    pub fn info(&self, msg: impl Into<SharedString>) {
        self.push(ToastKind::Info, msg);
    }

    pub fn connected(&self, msg: impl Into<SharedString>) {
        self.push(ToastKind::Connected, msg);
    }

    pub fn warn(&self, msg: impl Into<SharedString>) {
        self.push(ToastKind::Warn, msg);
    }

    pub fn error(&self, msg: impl Into<SharedString>) {
        self.push(ToastKind::Error, msg);
    }

    pub fn dismiss(&self, id: u64) {
        let now_instant = now();
        self.manager.with(|m| {
            m.dismiss(&id, now_instant);
        });
        self.sync();
    }

    pub fn dismiss_newest(&self) {
        if let Some(id) = self.shown.with_untracked(|v| v.last().map(|(id, _, _)| *id)) {
            self.dismiss(id);
        }
    }

    fn advance(&self) {
        let paused = self.state.is_expanded();
        let changed = self.manager.with(|m| m.advance(now(), paused).changed);
        if changed {
            self.sync();
        }
    }

    fn sync(&self) {
        let items = self.manager.with(|m| {
            m.visible(3)
                .map(|(id, payload, status)| (*id, payload.clone(), status))
                .collect::<Vec<_>>()
        });
        self.shown.set(items);
    }
}

/// Shared crisp spring motion for all Top Tips stacks (`store_toast_overlay` & `toast_overlay`).
pub fn top_tip_motion() -> ToastMotion {
    let mut motion = ToastMotion::sonner();
    motion.duration = Duration::from_millis(240);
    motion.exit_duration = Duration::from_millis(160);
    motion.collapsed_peek = px(10.0);
    motion.expanded_gap = px(8.0);
    motion.collapsed_scale_step = 0.04;
    motion.collapsed_visible = 2;
    motion
}

/// Shared floating Top Tip capsule item used across Phone, Pad/Foldable, Desktop, and all modals.
///
/// - **Adaptive compact capsule width**: hugs short messages cleanly (`min_w 120–148pt`) instead
///   of stretching to a giant fixed bar, and wraps long messages gracefully up to 3 lines within
///   the stack's safe `max_w`.
/// - **High-contrast semantic badge & rim**: frosted elevated surface (`toast_surface`), crisp
///   semantic rim border (`toast_border`), and a `22×22pt` rounded-full tinted icon badge.
/// - **Natural swipe & tap dismissal**: swipe UP for Top-Center (Phone/Pad), swipe RIGHT for
///   Top-Right (Desktop), tap anywhere to dismiss, plus a subtle `×` button on Desktop and on
///   longer-lived `Warn`/`Error` tips.
pub(crate) fn render_top_tip_card<FT, FM, FS, FD>(
    top_center: bool,
    is_desktop: bool,
    tone_fn: FT,
    message_fn: FM,
    status_fn: FS,
    on_dismiss: FD,
) -> impl IntoElement
where
    FT: Fn() -> Tone + 'static,
    FM: Fn() -> SharedString + 'static,
    FS: Fn() -> ToastTransitionStatus + 'static,
    FD: Fn() + 'static,
{
    let tone_fn: Rc<dyn Fn() -> Tone> = Rc::new(tone_fn);
    let message_fn: Rc<dyn Fn() -> SharedString> = Rc::new(message_fn);
    let on_dismiss: Rc<dyn Fn()> = Rc::new(on_dismiss);

    let tone_glyph = tone_fn.clone();
    let glyph = move || match tone_glyph() {
        Tone::Connected => Icon::Check,
        Tone::Warn | Tone::Relay => Icon::AlertTriangle,
        Tone::Error => Icon::AlertCircle,
        _ => Icon::Info,
    };
    let tone_fg_rc = tone_fn.clone();
    let tone_fg = move || theme::tone_colors(tone_fg_rc()).0;
    let tone_tint_rc = tone_fn.clone();
    let tone_tint = move || theme::tone_colors(tone_tint_rc()).1;
    let tone_border_rc = tone_fn.clone();
    let tone_border = move || theme::toast_border(tone_border_rc());
    let tone_close_pad = tone_fn.clone();
    let show_close_pad = move || is_desktop || matches!(tone_close_pad(), Tone::Warn | Tone::Error);
    let tone_close_btn = tone_fn;
    let show_close_btn = move || is_desktop || matches!(tone_close_btn(), Tone::Warn | Tone::Error);

    let msg_a11y = message_fn.clone();
    let dismiss_swipe = on_dismiss.clone();
    let dismiss_tap = on_dismiss.clone();
    let dismiss_btn = on_dismiss;

    let swipe_dir = if top_center {
        SwipeDirection::Up
    } else {
        SwipeDirection::Right
    };
    let start_cls = if top_center {
        "opacity-0 -translate-y-3 scale-95"
    } else {
        "opacity-0 -translate-y-1.5 translate-x-3 scale-95"
    };
    let end_cls = if top_center {
        "opacity-0 -translate-y-2 scale-95"
    } else {
        "opacity-0 translate-x-3 scale-95"
    };

    let item_wrapper = toast()
        .transition_status(status_fn)
        .swipe_direction(Some(swipe_dir))
        .swipe_threshold(px(36.0))
        .accessibility_label(move || Some(msg_a11y()))
        .on_dismiss_request(move || dismiss_swipe())
        .w_full()
        .pointer_events(PointerEvents::BoxNone)
        .transition_all()
        .duration(move || motion::transition_ms(180.0))
        .starting_class(start_cls)
        .ending_class(end_cls)
        .swiping_class("transition-none");

    let item_wrapper = if top_center {
        item_wrapper.items_center()
    } else {
        item_wrapper.items_end()
    };

    item_wrapper.child(
        view()
            .test_id("top-tip-item")
            .pointer_events(PointerEvents::Auto)
            .min_w(px(if is_desktop { 148.0 } else { 120.0 }))
            .max_w_full()
            .min_h(px(40.0))
            .pl_2p5()
            .pr(move || px(if show_close_pad() { 8.0 } else { 14.0 }))
            .py_2()
            .rounded(px(20.0))
            .border_curve(BorderCurve::Continuous)
            .bg(theme::toast_surface)
            .backdrop_blur(px(20.0))
            .border_1()
            .border_color(tone_border)
            .surface_elevation(Elevation::Toast)
            .flex_row()
            .items_center()
            .justify_center()
            .gap_2()
            .on_press(move || dismiss_tap())
            .child(
                view()
                    .size(px(22.0))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(tone_tint)
                    .items_center()
                    .justify_center()
                    .child(icon_reactive(glyph, 13.0, tone_fg)),
            )
            .child(
                text(move || message_fn())
                    .flex_shrink_1()
                    .min_w(px(0.0))
                    .number_of_lines(3)
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::popover_fg),
            )
            .child(when(show_close_btn, move || {
                let dismiss_x = dismiss_btn.clone();
                button()
                    .test_id("top-tip-close")
                    .accessibility_label(SharedString::from("Dismiss notification"))
                    .on_press(move || dismiss_x())
                    .size(px(22.0))
                    .rounded_full()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .bg(theme::transparent)
                    .hover(|s| s.bg(theme::hover_wash))
                    .active(|s| s.bg(theme::press_wash))
                    .child(icon(Icon::Close, 12.0, theme::text_faint))
            })),
    )
}

/// Mounts the compact NSH `ToastStack` sharing the exact capsule design of `store_toast_overlay`.
pub fn toast_overlay(controller: ToastController) -> impl IntoElement {
    set_interval(Duration::from_millis(50), move || {
        controller.advance();
    });

    let form = computed(theme::detect_device_form);

    dynamic(move || {
        let current = form.get();
        let top_center = !current.is_desktop();
        let is_desktop = current.is_desktop();
        let placement = if top_center {
            Anchor::TopCenter
        } else {
            Anchor::TopRight
        };

        let host = overlay()
            .z_index(10_000)
            .inset_0()
            .pointer_events(PointerEvents::BoxNone)
            .px_4()
            .pt(move || {
                let offset = if current.is_phone() {
                    8.0
                } else if current.is_desktop() {
                    12.0
                } else {
                    10.0
                };
                px(safe_area().top.0 + offset)
            })
            .justify_start();
        let host = if top_center {
            host.items_center()
        } else {
            host.items_end()
        };

        host.child(
            toast_stack()
                .placement(placement)
                .motion(top_tip_motion())
                .state(controller.state)
                .on_cancel(move || controller.dismiss_newest())
                .pointer_events(PointerEvents::BoxNone)
                .w(move || {
                    let cap = if is_desktop { 368.0 } else { 348.0 };
                    px((window().width.0 - 32.0).clamp(220.0, cap))
                })
                .child(each(
                    controller.shown,
                    |(id, _, _)| *id,
                    move |item, _| {
                        render_top_tip_card(
                            top_center,
                            is_desktop,
                            move || match item.with(|(_, p, _)| p.kind) {
                                ToastKind::Connected => Tone::Connected,
                                ToastKind::Warn => Tone::Warn,
                                ToastKind::Error => Tone::Error,
                                ToastKind::Info => Tone::Info,
                            },
                            move || item.with(|(_, p, _)| p.message.clone()),
                            move || item.with(|(_, _, s)| *s),
                            move || {
                                let id = item.with_untracked(|(id, _, _)| *id);
                                controller.dismiss(id);
                            },
                        )
                    },
                )),
        )
        .into_element()
    })
}
