//! Styled NSH `0.11.0` Layer-3 reusable UI controls for EasyTier (v3 C-Side NSH Spec).
//!
//! Strictly implements `design/01-design-system-and-nsh-spec.md` §2.6.1–§2.6.6:
//! - Exact NSH desktop/touch visual heights with invisible `hit_slop` (`>= 44pt` on touch)
//! - 6 button kinds (`Primary` Grass-Green, `Default`, `Outline`, `Ghost`, `Danger` w/ 32% border, `Destructive`)
//! - Unified NSH Grass-Green `master_switch` (`44×24pt` Desktop / `48×28pt` Pad / `52×30pt` Phone, white `knobOn`)
//! - Immediate Grass-Green `app_switch` (`28×16pt` / `38×22pt`, white `knobOn`, `hit_slop` ONLY when standalone)
//! - Deferred-save Grass-Green `app_checkbox` (`16×16pt` / `20×20pt`, full-row clickable, positive-framed)
//! - Single-select `radio_profile_row` (`56pt` Phone rows, zero muddy wash, single `accent_ink` `✓`)
//! - Whisper-soft Desktop `card` (`card_border`), `hero_card_with_aura` (`16pt` + connected Grass-Green glow),
//!   100% borderless `mobile_card` (`20pt`), `mobile_hero_card_with_aura`, `section_head` (outside cards),
//!   `nsh_pill_tabs`, `circular_aura_emblem`, `empty_state_v3`, `mobile_pill_cta`.

use std::rc::Rc;

use nsh_base::{
    ButtonElement, CheckboxElement, Input, SelectElement, SelectEntry, SelectItem, SelectValue,
    SwitchElement, TabsElement, button, checkbox, input, popover, select, switch, tab, tabs,
};
use nsh_core::prelude::*;

use super::{
    icons::{Icon, icon, icon_reactive},
    motion,
    theme::{self, DeviceForm, Elevated, Elevation, Tone, font_size, radius},
};

// ---------------------------------------------------------------------------
// 1. NSH Buttons (6 variants, 4 sizes, visual height vs touch hitSlop)
// ---------------------------------------------------------------------------

/// Semantic NSH button variant (§2.6.1 Table B & Primary Restraint Matrix).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonKind {
    /// Default commit in a decision area (Form Save/Import, Probe, Empty CTA).
    Primary,
    /// NSH raised neutral — ordinary visible actions (`+ 新建`, `编辑`, `复制 .conf`, `取消`).
    #[default]
    Default,
    /// Subtle framed button with transparent background.
    Outline,
    /// Quiet toolbar / inline action (`⋯`, `托盘`, close, row icons).
    Ghost,
    /// NSH soft danger tint WITH crisp `1px` 32% semantic border (never borderless!).
    Danger,
    /// Solid crimson commit — strictly inside confirmation Dialogs / Action Sheets ONLY.
    Destructive,
}

/// NSH button size tier (§2.6.1 Table A).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    /// Desktop `22pt` / Touch `28pt` (+ `8pt` hitSlop -> `44pt`).
    Xs,
    /// Desktop `24pt` / Touch `32pt` (+ `6pt` hitSlop -> `44pt`).
    Sm,
    /// Default: Desktop `28pt` / Touch `36pt` (+ `4pt` hitSlop -> `44pt`).
    #[default]
    Md,
    /// Primary Hero / Empty CTA: Desktop `32pt` / Touch `40pt` (+ `2pt` hitSlop -> `44pt`).
    Lg,
}

#[derive(Debug, Clone, Copy)]
struct ButtonDims {
    height: f32,
    font: f32,
    icon: f32,
    pad_x: f32,
    gap: f32,
    corner: f32,
}

fn button_dims(size: ButtonSize, form: DeviceForm) -> ButtonDims {
    if form.is_desktop() {
        match size {
            ButtonSize::Xs => ButtonDims {
                height: 22.0,
                font: 11.5,
                icon: 12.0,
                pad_x: 7.0,
                gap: 4.0,
                corner: radius::XS,
            },
            ButtonSize::Sm => ButtonDims {
                height: 24.0,
                font: 12.0,
                icon: 13.0,
                pad_x: 8.0,
                gap: 5.0,
                corner: radius::CONTROL,
            },
            ButtonSize::Md => ButtonDims {
                height: 28.0,
                font: 13.0,
                icon: 14.0,
                pad_x: 11.0,
                gap: 6.0,
                corner: radius::CONTROL,
            },
            ButtonSize::Lg => ButtonDims {
                height: 32.0,
                font: 13.5,
                icon: 15.0,
                pad_x: 14.0,
                gap: 6.0,
                corner: radius::CONTROL,
            },
        }
    } else {
        match size {
            ButtonSize::Xs => ButtonDims {
                height: 28.0,
                font: 12.0,
                icon: 12.0,
                pad_x: 9.0,
                gap: 4.0,
                corner: radius::XS,
            },
            ButtonSize::Sm => ButtonDims {
                height: 32.0,
                font: 13.0,
                icon: 14.0,
                pad_x: 10.0,
                gap: 6.0,
                corner: radius::CONTROL,
            },
            ButtonSize::Md => ButtonDims {
                height: 36.0,
                font: 14.0,
                icon: 15.0,
                pad_x: 14.0,
                gap: 6.0,
                corner: radius::TOUCH_CONTROL,
            },
            ButtonSize::Lg => ButtonDims {
                height: 40.0,
                font: 15.0,
                icon: 16.0,
                pad_x: 16.0,
                gap: 8.0,
                corner: radius::INSET,
            },
        }
    }
}

fn touch_slop(visual_h: f32, form: DeviceForm) -> EdgeInsets {
    if !form.is_touch() {
        return EdgeInsets::default();
    }
    let extra = ((44.0 - visual_h) * 0.5).max(0.0);
    EdgeInsets::all(px(extra))
}

fn button_ink(kind: ButtonKind) -> AdaptiveColor {
    match kind {
        ButtonKind::Primary => theme::primary_fg(),
        ButtonKind::Default | ButtonKind::Outline => theme::fg(),
        ButtonKind::Ghost => theme::muted_fg(),
        ButtonKind::Danger => theme::status_error(),
        ButtonKind::Destructive => theme::destructive_fg(),
    }
}

fn style_button_surface(btn: ButtonElement, kind: ButtonKind) -> ButtonElement {
    let btn = btn
        .border_1()
        .border_curve(BorderCurve::Continuous)
        .transition_all()
        .duration(move || motion::transition_ms(150.0))
        .focus_visible(theme::focus_ring)
        .disabled_style(|s| s.opacity(0.4));

    match kind {
        ButtonKind::Primary => btn
            .bg(theme::primary)
            .border_color(theme::primary_border)
            .hover(|s| s.opacity(0.94))
            .active(|s| s.opacity(0.88).scale(motion::press_scale)),
        ButtonKind::Default => btn
            .bg(theme::surface_raised)
            .border_color(theme::border)
            .hover(|s| s.bg(theme::raised_hover))
            .active(|s| s.bg(theme::raised_pressed).scale(motion::press_scale))
            .selected_style(|s| s.bg(theme::accent).border_color(theme::input)),
        ButtonKind::Outline => btn
            .bg(theme::transparent)
            .border_color(theme::input)
            .hover(|s| s.bg(theme::hover_wash))
            .active(|s| s.bg(theme::accent).scale(motion::press_scale))
            .selected_style(|s| s.bg(theme::accent).border_color(theme::ring)),
        ButtonKind::Ghost => btn
            .bg(theme::transparent)
            .border_color(theme::transparent)
            .hover(|s| s.bg(theme::hover_wash))
            .active(|s| s.bg(theme::press_wash).scale(motion::press_scale))
            .selected_style(|s| s.bg(theme::accent)),
        ButtonKind::Danger => btn
            .bg(theme::status_error_tint)
            .border_color(theme::danger_border)
            .hover(|s| s.bg(theme::danger_hover))
            .active(|s| s.bg(theme::danger_active).scale(motion::press_scale)),
        ButtonKind::Destructive => btn
            .bg(theme::destructive)
            .border_color(theme::destructive)
            .hover(|s| s.opacity(0.92))
            .active(|s| s.opacity(0.86).scale(motion::press_scale)),
    }
}

/// Standard NSH text button (`FontWeight::MEDIUM`, crisp visual height + touch `hit_slop`).
pub fn app_button(
    kind: ButtonKind,
    size: ButtonSize,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let label_rx = label.into_reactive();
    let dims = move || button_dims(size, theme::detect_device_form());

    style_button_surface(button(), kind)
        .on_press(on_press)
        .hit_slop(move || {
            let f = theme::detect_device_form();
            touch_slop(button_dims(size, f).height, f)
        })
        .min_h(move || px(dims().height))
        .px(move || px(dims().pad_x))
        .rounded(move || px(dims().corner))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(move || px(dims().gap))
        .flex_shrink_0()
        .child(
            text(move || label_rx.get())
                .number_of_lines(1)
                .text_size(move || px(dims().font))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || button_ink(kind)),
        )
}

/// Standard NSH button with leading vector [`Icon`] + label.
pub fn app_button_icon(
    kind: ButtonKind,
    size: ButtonSize,
    glyph: Icon,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let label_rx = label.into_reactive();
    let dims = move || button_dims(size, theme::detect_device_form());
    let icon_pt = button_dims(size, DeviceForm::Desktop).icon;

    style_button_surface(button(), kind)
        .on_press(on_press)
        .hit_slop(move || {
            let f = theme::detect_device_form();
            touch_slop(button_dims(size, f).height, f)
        })
        .min_h(move || px(dims().height))
        .px(move || px(dims().pad_x))
        .rounded(move || px(dims().corner))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(move || px(dims().gap))
        .flex_shrink_0()
        .child(icon(glyph, icon_pt, move || button_ink(kind)))
        .child(
            text(move || label_rx.get())
                .number_of_lines(1)
                .text_size(move || px(dims().font))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || button_ink(kind)),
        )
}

/// Async action NSH button with animated [`loading_spinner`], double-press lock (`disabled` + `busy`),
/// and live transitional label while `loading` evaluates to `true`.
pub fn app_button_loading(
    kind: ButtonKind,
    size: ButtonSize,
    glyph: Option<Icon>,
    loading: impl IntoReactive<bool>,
    idle_label: impl IntoReactive<SharedString>,
    loading_label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let load_rx = loading.into_reactive();
    let idle_rx = idle_label.into_reactive();
    let busy_lbl_rx = loading_label.into_reactive();
    let dims = move || button_dims(size, theme::detect_device_form());
    let icon_pt = button_dims(size, DeviceForm::Desktop).icon;

    let load_dis = load_rx.clone();
    let load_busy = load_rx.clone();
    let load_icon = load_rx.clone();
    let load_txt = load_rx;

    let lead: AnyElement = if let Some(g) = glyph {
        when(
            move || load_icon.get(),
            move || loading_spinner(icon_pt, move || button_ink(kind)),
        )
        .otherwise(move || icon(g, icon_pt, move || button_ink(kind)))
        .into_element()
    } else {
        when(
            move || load_icon.get(),
            move || loading_spinner(icon_pt, move || button_ink(kind)),
        )
        .into_element()
    };

    style_button_surface(button(), kind)
        .disabled(move || load_dis.get())
        .busy(move || load_busy.get())
        .on_press(on_press)
        .hit_slop(move || {
            let f = theme::detect_device_form();
            touch_slop(button_dims(size, f).height, f)
        })
        .min_h(move || px(dims().height))
        .px(move || px(dims().pad_x))
        .rounded(move || px(dims().corner))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(move || px(dims().gap))
        .flex_shrink_0()
        .child(lead)
        .child(
            text(move || {
                if load_txt.get() {
                    busy_lbl_rx.get()
                } else {
                    idle_rx.get()
                }
            })
            .number_of_lines(1)
            .text_size(move || px(dims().font))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || button_ink(kind)),
        )
}

/// Icon-only NSH button (`28×28` or compact `24×24` Desktop; `32–34pt` + `hit_slop` -> `44pt` Touch).
pub fn icon_button(
    glyph: impl IntoReactive<Icon>,
    kind: ButtonKind,
    compact_toolbar: bool,
    a11y_label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let label_rx = a11y_label.into_reactive();
    let box_pt = move || {
        let f = theme::detect_device_form();
        if f.is_desktop() {
            if compact_toolbar { 24.0 } else { 28.0 }
        } else if compact_toolbar {
            32.0
        } else {
            34.0
        }
    };
    let glyph_pt = if compact_toolbar { 14.0 } else { 15.0 };

    style_button_surface(button(), kind)
        .on_press(on_press)
        .accessibility_label(move || Some(label_rx.get()))
        .hit_slop(move || {
            let f = theme::detect_device_form();
            touch_slop(box_pt(), f)
        })
        .size(move || px(box_pt()))
        .rounded(px(radius::CONTROL))
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .active(|s| s.bg(theme::press_wash).scale(motion::icon_press_scale))
        .child(icon_reactive(glyph, glyph_pt, move || button_ink(kind)))
}

/// Warm tactile `48pt` full-pill NSH Grass-Green primary CTA for Phone First-Launch Onboarding.
pub fn mobile_pill_cta(
    glyph: Option<Icon>,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let label_rx = label.into_reactive();
    let mut btn = style_button_surface(button(), ButtonKind::Primary)
        .on_press(on_press)
        .w_full()
        .h(px(48.0))
        .px_5()
        .rounded_full()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2();
    if let Some(g) = glyph {
        btn = btn.child(icon(g, 17.0, theme::primary_fg));
    }
    btn.child(
        text(move || label_rx.get())
            .number_of_lines(1)
            .text_size(px(15.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::primary_fg),
    )
}

// ---------------------------------------------------------------------------
// 2. Hero Top-Right Master Connection Switch (§2.6.1 & §2.6.3 — Unified NSH Grass-Green)
// ---------------------------------------------------------------------------

/// Prominent Hero top-right Master Connection Switch (v3 Unified NSH Grass-Green):
/// - Desktop: `44×24pt` (`knob 20pt`, `travel 20pt`)
/// - Tablet / Pad: `48×28pt` (`knob 24pt`, `travel 20pt`, vertical `hit_slop 8pt` -> `44pt`)
/// - Phone: `52×30pt` (`knob 26pt`, `travel 22pt`, vertical `hit_slop 7pt` -> `44pt`)
/// - ON / Connecting track: **NSH Grass-Green [`theme::primary()`] + [`theme::primary_border()`]**
///   (`0.82` alpha while `spinning && visual_on`, `1.0` when `Connected`) with pure white
///   `knobOn` (`switch_thumb_white` + `switch_knob_on_border`).
/// - Transition state (`Authorizing | Connecting | Disconnecting`): renders an animated
///   circular [`loading_spinner`] centered directly inside the white circular thumb!
///   Input remains enabled during `Authorizing | Connecting` (`locked == false`) so tapping
///   the switch cancels the in-flight connection attempt immediately (`locked == true` only
///   while `Disconnecting`).
pub fn master_switch(
    visual_on: impl IntoReactive<bool>,
    spinning: impl IntoReactive<bool>,
    locked: impl IntoReactive<bool>,
    a11y_label: impl IntoReactive<SharedString>,
    on_toggle: impl Fn(bool) + 'static,
) -> View {
    let on_rx = visual_on.into_reactive();
    let spin_rx = spinning.into_reactive();
    let lock_rx = locked.into_reactive();
    let label_rx = a11y_label.into_reactive();

    let on_for_track = on_rx.clone();
    let spin_for_track = spin_rx.clone();
    let on_for_thumb = on_rx.clone();
    let spin_for_slot = spin_rx;
    let on_for_slot = on_rx.clone();

    let geom = || match theme::detect_device_form() {
        DeviceForm::Desktop => (44.0_f32, 24.0_f32, 20.0_f32, 20.0_f32, 0.0_f32),
        DeviceForm::Pad { .. } => (48.0_f32, 28.0_f32, 24.0_f32, 20.0_f32, 8.0_f32),
        DeviceForm::Phone => (52.0_f32, 30.0_f32, 26.0_f32, 22.0_f32, 7.0_f32),
    };

    view()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .child(
            switch()
                .test_id("master-switch")
                .checked(move || on_rx.get())
                .disabled(move || lock_rx.get())
                .accessibility_label(move || Some(label_rx.get()))
                .hit_slop(move || {
                    let v = geom().4;
                    if v > 0.0 {
                        EdgeInsets {
                            top: px(v),
                            bottom: px(v),
                            left: px(0.0),
                            right: px(0.0),
                        }
                    } else {
                        EdgeInsets::default()
                    }
                })
                .on_change(move |next: &bool| on_toggle(*next))
                .focus_visible(theme::focus_ring)
                .disabled_style(|s| s.opacity(0.65))
                .track_style(move |s| {
                    let spin_bg = spin_for_track.clone();
                    let on_bg = on_for_track.clone();
                    s.w(move || px(geom().0))
                        .h(move || px(geom().1))
                        .p(px(1.0))
                        .rounded_full()
                        .border_1()
                        .bg(move || {
                            if spin_bg.get() && on_bg.get() {
                                theme::color_with_alpha(theme::primary(), 0.82)
                            } else if on_bg.get() {
                                theme::primary()
                            } else {
                                theme::surface_inset()
                            }
                        })
                        .border_color(move || {
                            if on_for_track.get() {
                                theme::primary_border()
                            } else {
                                theme::input()
                            }
                        })
                        .transition_colors()
                        .duration(move || motion::transition_ms(150.0))
                })
                .thumb_style(move |s| {
                    let on_border = on_for_thumb.clone();
                    s.size(move || px(geom().2))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme::switch_thumb_white)
                        .border_1()
                        .border_color(move || {
                            if on_border.get() {
                                theme::switch_knob_on_border()
                            } else {
                                theme::border()
                            }
                        })
                        .shadow_xs()
                        .transition_transform()
                        .duration(move || motion::transition_ms(160.0))
                        .translate_x(move || {
                            if on_for_thumb.get() {
                                px(geom().3)
                            } else {
                                px(0.0)
                            }
                        })
                        .group_active(|s| s.scale_x(motion::switch_stretch_x))
                })
                .thumb(when(
                    move || spin_for_slot.get(),
                    move || {
                        let spinner_pt = if theme::detect_device_form().is_desktop() {
                            11.5
                        } else {
                            13.0
                        };
                        let on_spin = on_for_slot.clone();
                        loading_spinner(spinner_pt, move || {
                            if on_spin.get() {
                                theme::accent_ink()
                            } else {
                                theme::muted_fg()
                            }
                        })
                    },
                )),
        )
}

// ---------------------------------------------------------------------------
// 3. Regular Immediate Switch, Deferred Checkbox & Radio Profile Row (§2.6.3)
// ---------------------------------------------------------------------------

/// Immediate-effect NSH `Switch` (`switch-geometry.ts`):
/// - Desktop: `28×16pt` (`knob 12pt`, `travel 12pt`); compact `26×15pt` (`knob 11pt`, `travel 11pt`)
/// - Touch: `38×22pt` (`knob 18pt`, `travel 16pt`); compact `34×20pt` (`knob 16pt`, `travel 14pt`)
/// - `standalone = true`: adds invisible `hit_slop` to reach `>= 44×44pt` on Touch.
/// - `standalone = false`: omits `hit_slop` per `nsh-gallery-ui/look/switch.ts` L74 so adjacent rows never collide!
pub fn app_switch(
    checked: impl IntoReactive<bool>,
    disabled: impl IntoReactive<bool>,
    compact: bool,
    standalone: bool,
    a11y_label: impl IntoReactive<SharedString>,
    on_change: impl Fn(bool) + 'static,
) -> SwitchElement {
    let checked_rx = checked.into_reactive();
    let disabled_rx = disabled.into_reactive();
    let label_rx = a11y_label.into_reactive();
    let c_track = checked_rx.clone();
    let c_thumb = checked_rx.clone();

    let geom = move || {
        let desktop = theme::detect_device_form().is_desktop();
        match (desktop, compact) {
            (true, false) => (28.0_f32, 16.0_f32, 12.0_f32, 12.0_f32),
            (true, true) => (26.0_f32, 15.0_f32, 11.0_f32, 11.0_f32),
            (false, false) => (38.0_f32, 22.0_f32, 18.0_f32, 16.0_f32),
            (false, true) => (34.0_f32, 20.0_f32, 16.0_f32, 14.0_f32),
        }
    };

    switch()
        .checked(move || checked_rx.get())
        .disabled(move || disabled_rx.get())
        .accessibility_label(move || Some(label_rx.get()))
        .hit_slop(move || {
            if !standalone || theme::detect_device_form().is_desktop() {
                return EdgeInsets::default();
            }
            let (w, h, _, _) = geom();
            let v = ((44.0 - h) * 0.5).max(0.0);
            let hor = ((44.0 - w) * 0.5).max(0.0);
            EdgeInsets {
                top: px(v),
                bottom: px(v),
                left: px(hor),
                right: px(hor),
            }
        })
        .on_change(move |next: &bool| on_change(*next))
        .focus_visible(theme::focus_ring)
        .disabled_style(|s| s.opacity(0.4))
        .track_style(move |s| {
            let c_bg = c_track.clone();
            s.w(move || px(geom().0))
                .h(move || px(geom().1))
                .p(px(1.0))
                .rounded_full()
                .border_1()
                .bg(move || {
                    if c_bg.get() {
                        theme::primary()
                    } else {
                        theme::surface_inset()
                    }
                })
                .border_color(move || {
                    if c_track.get() {
                        theme::primary_border()
                    } else {
                        theme::input()
                    }
                })
                .transition_colors()
                .duration(move || motion::transition_ms(150.0))
        })
        .thumb_style(move |s| {
            let c_bg = c_thumb.clone();
            let c_border = c_thumb.clone();
            s.size(move || px(geom().2))
                .rounded_full()
                .bg(move || {
                    if c_bg.get() {
                        theme::switch_thumb_white()
                    } else {
                        theme::switch_thumb_off()
                    }
                })
                .border_1()
                .border_color(move || {
                    if c_border.get() {
                        theme::switch_knob_on_border()
                    } else {
                        theme::border()
                    }
                })
                .shadow_xs()
                .transition_transform()
                .duration(move || motion::transition_ms(160.0))
                .translate_x(move || {
                    if c_thumb.get() {
                        px(geom().3)
                    } else {
                        px(0.0)
                    }
                })
                .group_active(|s| s.scale_x(motion::switch_stretch_x))
        })
}

/// Full-row clickable immediate-effect Switch row (Settings, Split Tunneling, Share Strip, Phone Editor).
pub fn switch_row(
    title: impl IntoReactive<SharedString>,
    description: Option<SharedString>,
    checked: impl IntoReactive<bool>,
    disabled: impl IntoReactive<bool>,
    on_change: impl Fn(bool) + 'static,
) -> View {
    let title_rx = title.into_reactive();
    let checked_rx = checked.into_reactive();
    let disabled_rx = disabled.into_reactive();
    let on_change = Rc::new(on_change);

    let mut info = view().flex_1().min_w(px(0.0)).gap_0p5().child(
        text(move || title_rx.get())
            .text_size(move || {
                px(if theme::detect_device_form().is_desktop() {
                    font_size::CONTROL
                } else {
                    font_size::BODY_MOBILE
                })
            })
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::fg),
    );
    if let Some(desc) = description {
        info = info.child(
            text(desc)
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
        );
    }

    let c_row = checked_rx.clone();
    let d_row = disabled_rx.clone();
    let cb_row = on_change.clone();

    view()
        .w_full()
        .min_h(move || {
            px(if theme::detect_device_form().is_desktop() {
                34.0
            } else {
                48.0
            })
        })
        .py_1p5()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .on_press(move || {
            if !d_row.get() {
                cb_row(!c_row.get());
            }
        })
        .child(info)
        .child(app_switch(
            checked_rx,
            disabled_rx,
            false,
            false,
            SharedString::from("Toggle setting"),
            move |next| on_change(next),
        ))
}

/// Deferred-save NSH `Checkbox` (`choice.tsx`) for Desktop & Tablet Config Editor:
/// `16×16pt` Desktop / `20×20pt` Touch, `5–6px` radius, whole row clickable, `opacity: 0.4` disabled.
pub fn app_checkbox(
    title: impl IntoReactive<SharedString>,
    description: Option<SharedString>,
    checked: impl IntoReactive<bool>,
    disabled: impl IntoReactive<bool>,
    on_change: impl Fn(bool) + 'static,
) -> CheckboxElement {
    let title_rx = title.into_reactive();
    let checked_rx = checked.into_reactive();
    let disabled_rx = disabled.into_reactive();
    let c_prop = checked_rx.clone();
    let c_ind = checked_rx.clone();

    let box_pt = || {
        if theme::detect_device_form().is_desktop() {
            16.0
        } else {
            20.0
        }
    };
    let box_r = || {
        if theme::detect_device_form().is_desktop() {
            radius::XS
        } else {
            radius::CONTROL
        }
    };

    let mut label_col = view().flex_1().min_w(px(0.0)).gap_0p5().child(
        text(move || title_rx.get())
            .text_size(px(font_size::CONTROL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::fg),
    );
    if let Some(desc) = description {
        label_col = label_col.child(
            text(desc)
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
        );
    }

    checkbox()
        .checked(move || c_prop.get())
        .disabled(move || disabled_rx.get())
        .on_change(move |next: &bool| on_change(*next))
        .w_full()
        .min_h(move || {
            px(if theme::detect_device_form().is_desktop() {
                32.0
            } else {
                44.0
            })
        })
        .py_1()
        .px_1p5()
        .rounded(px(radius::CONTROL))
        .flex_row()
        .items_start()
        .gap_2p5()
        .hover(|s| s.bg(theme::hover_wash))
        .active(|s| s.bg(theme::press_wash))
        .focus_visible(theme::focus_ring)
        .disabled_style(|s| s.opacity(0.4))
        .indicator_style(move |s| {
            let c_bg = c_ind.clone();
            s.size(move || px(box_pt()))
                .mt(px(1.5))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(move || px(box_r()))
                .border_1()
                .bg(move || {
                    if c_bg.get() {
                        theme::primary()
                    } else {
                        theme::card()
                    }
                })
                .border_color(move || {
                    if c_ind.get() {
                        theme::primary_border()
                    } else {
                        theme::input()
                    }
                })
                .transition_all()
                .duration(move || motion::transition_ms(150.0))
                .group_active(|s| s.scale(motion::choice_press_scale))
        })
        .indicator(when(
            move || checked_rx.get(),
            move || icon(Icon::Check, 11.5, theme::primary_fg),
        ))
        .child(label_col)
}

/// Mutually exclusive single-select Radio / Checkmark (`✓`) profile row
/// for Phone & HarmonyOS Single-TUN `我的网络` lists (replaces competing switches!).
pub fn radio_profile_row(
    title: impl IntoReactive<SharedString>,
    subtitle: impl IntoReactive<SharedString>,
    status_tone: impl IntoReactive<Tone>,
    selected: impl IntoReactive<bool>,
    trailing_badge: impl IntoReactive<Option<SharedString>>,
    on_select: impl Fn() + 'static,
) -> ButtonElement {
    let title_rx = title.into_reactive();
    let sub_rx = subtitle.into_reactive();
    let tone_rx = status_tone.into_reactive();
    let sel_rx = selected.into_reactive();
    let badge_rx = trailing_badge.into_reactive();
    let badge_show = badge_rx.clone();
    let badge_txt = badge_rx;
    let sel_for_bg = sel_rx.clone();
    let sel_for_check = sel_rx.clone();
    let sel_for_weight = sel_rx.clone();

    let right = view()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_shrink_0()
        .child(when(
            move || badge_show.get().is_some(),
            move || {
                let bt = badge_txt.clone();
                text(move || bt.get().unwrap_or_default())
                    .text_size(px(font_size::MICRO))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::muted_fg)
            },
        ))
        .child(when(
            move || sel_for_check.get(),
            move || icon(Icon::Check, 16.0, theme::accent_ink),
        ));

    button()
        .role(Some(AccessibilityRole::Radio))
        .selected(move || sel_rx.get())
        .on_press(on_select)
        .w_full()
        .min_h(move || {
            px(if theme::detect_device_form().is_phone() {
                56.0
            } else {
                50.0
            })
        })
        .px_4()
        .py_2p5()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .bg(move || {
            if !theme::detect_device_form().is_phone() && sel_for_bg.get() {
                theme::hover_wash()
            } else {
                theme::transparent()
            }
        })
        .hover(|s| s.bg(theme::hover_wash))
        .active(|s| s.bg(theme::press_wash))
        .focus_visible(theme::focus_ring)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_2p5()
                .child(status_dot(tone_rx, 8.0))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_0p5()
                        .child(
                            text(move || title_rx.get())
                                .number_of_lines(1)
                                .text_size(px(font_size::BODY))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || {
                                    if sel_for_weight.get() {
                                        theme::fg()
                                    } else {
                                        theme::card_fg()
                                    }
                                }),
                        )
                        .child(
                            text(move || sub_rx.get())
                                .number_of_lines(1)
                                .font_family(theme::mono_font)
                                .tabular_nums()
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::muted_fg),
                        ),
                ),
        )
        .child(right)
}

// ---------------------------------------------------------------------------
// 4. Inputs, Selects, Segmented Control & Filter Chips (§2.6.1)
// ---------------------------------------------------------------------------

/// Styled single-line NSH `Input` (`28–30pt` Desktop / `38pt` Touch, recessed inset fill +
/// crisp visible border + readable medium-muted placeholder so empty inputs are unmistakable).
pub fn app_input(
    value: impl IntoReactive<SharedString>,
    placeholder: impl IntoReactive<SharedString>,
    disabled: impl IntoReactive<bool>,
    monospace: bool,
    on_change: impl Fn(String) + 'static,
) -> Input {
    app_validated_input(
        value,
        placeholder,
        disabled,
        monospace,
        None::<SharedString>,
        on_change,
    )
}

/// Validated single-line NSH `Input` rendering a crimson danger border & subtle crimson tint
/// whenever `error` evaluates to `Some(...)`.
pub fn app_validated_input(
    value: impl IntoReactive<SharedString>,
    placeholder: impl IntoReactive<SharedString>,
    disabled: impl IntoReactive<bool>,
    monospace: bool,
    error: impl IntoReactive<Option<SharedString>>,
    on_change: impl Fn(String) + 'static,
) -> Input {
    let value_rx = value.into_reactive();
    let ph_rx = placeholder.into_reactive();
    let dis_rx = disabled.into_reactive();
    let err_rx = error.into_reactive();
    let err_bg = err_rx.clone();
    let err_border = err_rx;

    let inp = input()
        .value(move || value_rx.get().as_str().to_owned())
        .placeholder(move || ph_rx.get().as_str().to_owned())
        .disabled(move || dis_rx.get())
        .on_change(move |text: &str| on_change(text.to_owned()))
        .w_full()
        .min_w(px(0.0))
        .h(move || {
            px(if theme::detect_device_form().is_desktop() {
                29.0
            } else {
                38.0
            })
        })
        .px(move || {
            px(if theme::detect_device_form().is_desktop() {
                9.5
            } else {
                12.0
            })
        })
        .rounded(move || {
            px(if theme::detect_device_form().is_desktop() {
                radius::CONTROL
            } else {
                10.0
            })
        })
        .border_curve(BorderCurve::Continuous)
        .bg(move || {
            if err_bg.get().is_some() {
                theme::status_error_tint()
            } else {
                theme::surface_inset()
            }
        })
        .border_1()
        .border_color(move || {
            if err_border.get().is_some() {
                theme::status_error()
            } else {
                theme::input()
            }
        })
        .text_size(move || {
            px(if theme::detect_device_form().is_desktop() {
                font_size::CONTROL
            } else {
                font_size::BODY
            })
        })
        .text_color(theme::fg)
        .placeholder_color(move || {
            theme::resolve_color(theme::color_with_alpha(theme::muted_fg(), 0.74))
        })
        .focus_visible(theme::focus_ring)
        .disabled_style(|s| s.opacity(0.45).bg(theme::surface_inset));

    if monospace {
        inp.font_family(theme::mono_font).tabular_nums()
    } else {
        inp
    }
}

/// Reusable labeled & validated form field container:
/// - Visible label + optional crimson `*` required marker + optional trailing action/help widget
/// - Crimson label & inline crimson caption (`AlertCircle` + localized message) when `error` is `Some`.
pub fn app_form_field(
    label: impl IntoReactive<SharedString>,
    required: bool,
    trailing: Option<AnyElement>,
    error: impl IntoReactive<Option<SharedString>>,
    control: impl IntoElement,
) -> View {
    let label_rx = label.into_reactive();
    let err_rx = error.into_reactive();
    let err_for_lbl = err_rx.clone();
    let err_for_show = err_rx.clone();
    let err_for_txt = err_rx;

    let mut label_group = view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            text(move || label_rx.get())
                .text_size(px(font_size::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if err_for_lbl.get().is_some() {
                        theme::status_error()
                    } else {
                        theme::muted_fg()
                    }
                }),
        );
    if required {
        label_group = label_group.child(
            text("*")
                .text_size(px(font_size::CAPTION))
                .font_weight(FontWeight::BOLD)
                .text_color(theme::status_error),
        );
    }

    let mut top = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(label_group);
    if let Some(tr) = trailing {
        top = top.child(tr);
    }

    view()
        .w_full()
        .gap_1()
        .child(top)
        .child(control)
        .child(when(
            move || err_for_show.get().is_some(),
            move || {
                let err_txt = err_for_txt.clone();
                view()
                    .test_id("form-field-error")
                    .w_full()
                    .pt_0p5()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(icon(Icon::AlertCircle, 12.0, theme::status_error))
                    .child(
                        text(move || err_txt.get().unwrap_or_default())
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(font_size::MICRO))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::status_error),
                    )
            },
        ))
}

/// Styled NSH `Select` (anchored `10pt` popover on Desktop, bottom `Sheet` on Phone/Tablet).
pub fn app_select(
    items: Vec<SelectItem>,
    value: impl IntoReactive<Option<SharedString>>,
    placeholder: impl IntoReactive<SharedString>,
    a11y_label: impl IntoReactive<SharedString>,
    disabled: impl IntoReactive<bool>,
    on_change: impl Fn(Option<SharedString>) + 'static,
) -> SelectElement {
    let value_rx = value.into_reactive();
    let ph_rx = placeholder.into_reactive();
    let label_rx = a11y_label.into_reactive();
    let dis_rx = disabled.into_reactive();
    let lookup = Rc::new(items.clone());

    let val_select = value_rx.clone();
    let val_trigger = value_rx;

    select()
        .items(items)
        .value(move || SelectValue::from(val_select.get()))
        .disabled(move || dis_rx.get())
        .on_change(move |next: &Option<SharedString>| on_change(next.clone()))
        .accessibility_label(move || Some(label_rx.get()))
        .offset(px(4.0))
        .margin(px(8.0))
        .backdrop_style(|s| s.bg(theme::scrim))
        .popup_style(|s| {
            s.p_1()
                .rounded(px(radius::POPOVER))
                .border_1()
                .border_color(theme::border)
                .bg(theme::popover)
                .surface_elevation(Elevation::Popover)
        })
        .item_class("rounded-[6px] focus:bg-accent selected:font-medium disabled:opacity-40")
        .render_item(|item: &SelectEntry| {
            view()
                .min_h(move || {
                    px(if theme::detect_device_form().is_desktop() {
                        28.0
                    } else {
                        44.0
                    })
                })
                .px_2p5()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(item.title.clone())
                        .number_of_lines(1)
                        .text_size(px(font_size::CONTROL))
                        .text_color(theme::popover_fg),
                )
        })
        .trigger(
            view()
                .h(move || {
                    px(if theme::detect_device_form().is_desktop() {
                        28.0
                    } else {
                        36.0
                    })
                })
                .px(move || {
                    px(if theme::detect_device_form().is_desktop() {
                        9.0
                    } else {
                        12.0
                    })
                })
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .rounded(move || {
                    px(if theme::detect_device_form().is_desktop() {
                        radius::CONTROL
                    } else {
                        radius::TOUCH_CONTROL
                    })
                })
                .bg(theme::surface_raised)
                .border_1()
                .border_color(theme::border)
                .hover(|s| s.bg(theme::raised_hover))
                .active(|s| s.bg(theme::raised_pressed))
                .focus_visible(theme::focus_ring)
                .disabled_style(|s| s.opacity(0.45).bg(theme::surface_inset))
                .child(
                    text(move || {
                        let cur = val_trigger.get();
                        cur.as_ref()
                            .and_then(|v| {
                                lookup
                                    .iter()
                                    .find(|it| &it.value == v)
                                    .map(|it| it.title.clone())
                            })
                            .unwrap_or_else(|| ph_rx.get())
                    })
                    .flex_1()
                    .min_w(px(0.0))
                    .number_of_lines(1)
                    .text_size(move || {
                        px(if theme::detect_device_form().is_desktop() {
                            font_size::CONTROL
                        } else {
                            font_size::BODY
                        })
                    })
                    .text_color(theme::fg),
                )
                .child(icon(Icon::ChevronDown, 13.0, theme::muted_fg)),
        )
}

/// Option descriptor for [`segmented_control`] and [`nsh_pill_tabs`].
#[derive(Clone)]
pub struct SegmentOption {
    pub id: SharedString,
    pub label: Reactive<SharedString>,
    pub has_error: Option<Rc<dyn Fn() -> bool>>,
}

impl std::fmt::Debug for SegmentOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SegmentOption")
            .field("id", &self.id)
            .finish()
    }
}

impl SegmentOption {
    pub fn new(id: impl Into<SharedString>, label: impl IntoReactive<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into_reactive(),
            has_error: None,
        }
    }

    pub fn with_error(mut self, predicate: impl Fn() -> bool + 'static) -> Self {
        self.has_error = Some(Rc::new(predicate));
        self
    }
}

/// NSH Segmented Control / Sub-Tabs (`tabs.tsx`):
/// - Desktop: `28pt` track (`p: 2pt`, `r: 8pt`), `24pt` tab (`r: 6pt`, `12pt` medium)
/// - Touch: `34pt` track (`p: 2pt`, `r: 9pt`), `30pt` tab + vertical `7pt` `hit_slop` (`44pt` target)
pub fn segmented_control(
    options: Vec<SegmentOption>,
    selected_id: impl IntoReactive<SharedString>,
    fill_width: bool,
    on_select: impl Fn(SharedString) + 'static,
) -> TabsElement {
    let sel_rx = selected_id.into_reactive();
    let on_select = Rc::new(on_select);
    let dense_phone = options.len() >= 5;

    let mut strip = tabs()
        .h(move || {
            px(if theme::detect_device_form().is_desktop() {
                28.0
            } else {
                34.0
            })
        })
        .p(px(2.0))
        .rounded(move || {
            px(if theme::detect_device_form().is_desktop() {
                radius::INSET
            } else {
                9.0
            })
        })
        .bg(theme::surface_inset)
        .border_1()
        .border_color(theme::border)
        .flex_row()
        .items_center()
        .gap(px(2.0));

    if fill_width {
        strip = strip.w_full();
    }

    for opt in options {
        let id_sel = opt.id.clone();
        let id_click = opt.id.clone();
        let sel_check = sel_rx.clone();
        let sel_for_border = sel_rx.clone();
        let sel_for_bg = sel_rx.clone();
        let sel_for_fg = sel_rx.clone();
        let cb = on_select.clone();

        let is_selected = {
            let id = id_sel.clone();
            move || sel_check.get() == id
        };
        let is_selected_border = {
            let id = id_sel.clone();
            move || sel_for_border.get() == id
        };
        let is_selected_bg = {
            let id = id_sel.clone();
            move || sel_for_bg.get() == id
        };
        let is_selected_fg = {
            let id = id_sel;
            move || sel_for_fg.get() == id
        };

        let err_pred = opt.has_error.clone();
        let lbl_rx = opt.label.clone();
        let mut lbl_row = view().flex_row().items_center().justify_center().gap_1().child(
            text(move || lbl_rx.get())
                .number_of_lines(1)
                .text_size(move || {
                    let f = theme::detect_device_form();
                    px(if f.is_desktop() {
                        font_size::CAPTION
                    } else if dense_phone && f.is_phone() {
                        12.5
                    } else {
                        font_size::CONTROL
                    })
                })
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if is_selected_fg() {
                        theme::fg()
                    } else {
                        theme::muted_fg()
                    }
                }),
        );
        if let Some(pred) = err_pred {
            lbl_row = lbl_row.child(when(
                move || pred(),
                move || status_dot(Tone::Error, 6.0),
            ));
        }

        let mut item = tab()
            .selected(is_selected)
            .hit_slop(move || {
                if theme::detect_device_form().is_touch() {
                    EdgeInsets {
                        top: px(7.0),
                        bottom: px(7.0),
                        left: px(0.0),
                        right: px(0.0),
                    }
                } else {
                    EdgeInsets::default()
                }
            })
            .on_press(move || cb(id_click.clone()))
            .h_full()
            .px(move || {
                px(if dense_phone && theme::detect_device_form().is_phone() {
                    6.0
                } else {
                    10.0
                })
            })
            .rounded(move || {
                px(if theme::detect_device_form().is_desktop() {
                    radius::CONTROL
                } else {
                    radius::TOUCH_CONTROL
                })
            })
            .border_1()
            .border_color(move || {
                if is_selected_border() {
                    theme::border()
                } else {
                    theme::transparent()
                }
            })
            .bg(move || {
                if is_selected_bg() {
                    theme::card()
                } else {
                    theme::transparent()
                }
            })
            .items_center()
            .justify_center()
            .hover(|s| s.bg(theme::hover_wash))
            .focus_visible(theme::focus_ring)
            .child(lbl_row);

        if fill_width {
            item = item.flex_1().min_w(px(0.0));
        }

        strip = strip.child(item);
    }

    strip
}

/// Compact NSH FilterChip (`24pt` Desktop / `28pt` + `8pt` `hit_slop` Touch — never `40pt` slabs!).
pub fn filter_chip(
    label: impl IntoReactive<SharedString>,
    active: impl IntoReactive<bool>,
    dot_tone: Option<Tone>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let label_rx = label.into_reactive();
    let act_rx = active.into_reactive();
    let act_border = act_rx.clone();
    let act_bg = act_rx.clone();
    let act_fg = act_rx.clone();

    let mut btn = button()
        .selected(move || act_rx.get())
        .on_press(on_press)
        .hit_slop(move || {
            let f = theme::detect_device_form();
            touch_slop(if f.is_desktop() { 24.0 } else { 28.0 }, f)
        })
        .h(move || {
            px(if theme::detect_device_form().is_desktop() {
                24.0
            } else {
                28.0
            })
        })
        .px(move || {
            px(if theme::detect_device_form().is_desktop() {
                8.0
            } else {
                10.0
            })
        })
        .rounded(px(radius::CONTROL))
        .border_1()
        .border_color(move || {
            if act_border.get() {
                theme::primary_border()
            } else {
                theme::card_border()
            }
        })
        .bg(move || {
            if act_bg.get() {
                theme::primary()
            } else {
                theme::surface_raised()
            }
        })
        .flex_row()
        .items_center()
        .gap_1p5()
        .flex_shrink_0()
        .transition_colors()
        .duration(move || motion::transition_ms(150.0))
        .active(|s| s.scale(motion::press_scale))
        .focus_visible(theme::focus_ring);

    if let Some(tone) = dot_tone {
        btn = btn.child(status_dot(tone, 6.0));
    }

    btn.child(
        text(move || label_rx.get())
            .number_of_lines(1)
            .text_size(move || {
                px(if theme::detect_device_form().is_desktop() {
                    11.5
                } else {
                    12.5
                })
            })
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || {
                if act_fg.get() {
                    theme::primary_fg()
                } else {
                    theme::muted_fg()
                }
            }),
    )
}

/// Centered `30pt` NSH pill `Tabs` bar for the Desktop single-sidebar Connection Config Editor
/// (`基础` / `路由` / `传输` / `转发与 ACL` / `TOML` — eliminates double-sidebars!).
pub fn nsh_pill_tabs(
    options: Vec<SegmentOption>,
    selected_id: impl IntoReactive<SharedString>,
    on_select: impl Fn(SharedString) + 'static,
) -> TabsElement {
    let sel_rx = selected_id.into_reactive();
    let on_select = Rc::new(on_select);

    let mut strip = tabs()
        .h(px(30.0))
        .p(px(2.5))
        .rounded(px(9.0))
        .border_curve(BorderCurve::Continuous)
        .bg(theme::surface_inset)
        .border_1()
        .border_color(theme::card_border)
        .flex_row()
        .items_center()
        .gap(px(2.0));

    for opt in options {
        let id_sel = opt.id.clone();
        let id_click = opt.id.clone();
        let sel_check = sel_rx.clone();
        let sel_for_border = sel_rx.clone();
        let sel_for_bg = sel_rx.clone();
        let sel_for_fg = sel_rx.clone();
        let cb = on_select.clone();

        let is_selected = {
            let id = id_sel.clone();
            move || sel_check.get() == id
        };
        let is_selected_border = {
            let id = id_sel.clone();
            move || sel_for_border.get() == id
        };
        let is_selected_bg = {
            let id = id_sel.clone();
            move || sel_for_bg.get() == id
        };
        let is_selected_fg = {
            let id = id_sel;
            move || sel_for_fg.get() == id
        };

        let err_pred = opt.has_error.clone();
        let lbl_rx = opt.label.clone();
        let mut pill_lbl = view().flex_row().items_center().justify_center().gap_1p5().child(
            text(move || lbl_rx.get())
                .number_of_lines(1)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if is_selected_fg() {
                        theme::fg()
                    } else {
                        theme::muted_fg()
                    }
                }),
        );
        if let Some(pred) = err_pred {
            pill_lbl = pill_lbl.child(when(
                move || pred(),
                move || status_dot(Tone::Error, 6.0),
            ));
        }

        strip = strip.child(
            tab()
                .selected(is_selected)
                .on_press(move || cb(id_click.clone()))
                .h_full()
                .px_3()
                .rounded(px(6.5))
                .border_curve(BorderCurve::Continuous)
                .border_1()
                .border_color(move || {
                    if is_selected_border() {
                        theme::card_border()
                    } else {
                        theme::transparent()
                    }
                })
                .bg(move || {
                    if is_selected_bg() {
                        theme::card()
                    } else {
                        theme::transparent()
                    }
                })
                .items_center()
                .justify_center()
                .hover(|s| s.bg(theme::hover_wash))
                .focus_visible(theme::focus_ring)
                .child(pill_lbl),
        );
    }

    strip
}

// ---------------------------------------------------------------------------
// 5. Whisper-Soft Desktop Cards, Borderless Phone Cards, SectionHead & Empty States
// ---------------------------------------------------------------------------

/// L1 Flat Whisper-Soft NSH Card (`bg: card`, `1px solid card_border` (`rgba 7%`), `12pt` radius, ZERO shadow!).
pub fn card() -> View {
    view()
        .w_full()
        .rounded(px(radius::CARD))
        .border_curve(BorderCurve::Continuous)
        .bg(theme::card)
        .border_1()
        .border_color(theme::card_border)
        .surface_elevation(Elevation::Flat)
}

/// Airy C-Side Desktop/Pad Hero Connection Card (`16pt` continuous corners, whisper `card_border`,
/// subtle top-right radial NSH Grass-Green `hero_aura` glow when `connected` is true!).
pub fn hero_card_with_aura(connected: impl IntoReactive<bool>) -> View {
    let conn_rx = connected.into_reactive();
    view()
        .w_full()
        .relative()
        .overflow_hidden()
        .rounded(px(radius::HERO))
        .border_curve(BorderCurve::Continuous)
        .bg(theme::card)
        .border_1()
        .border_color(theme::card_border)
        .surface_elevation(Elevation::Flat)
        .child(when(
            move || conn_rx.get(),
            move || {
                view()
                    .absolute()
                    .top(px(-90.0))
                    .right(px(-70.0))
                    .w(px(340.0))
                    .h(px(240.0))
                    .rounded_full()
                    .bg_radial()
                    .gradient_from(theme::hero_aura)
                    .gradient_to(theme::transparent)
                    .pointer_events(PointerEvents::None)
            },
        ))
}

/// 100% Borderless C-Side Phone Card (`20pt` continuous corners, `mobile_card` on `mobile_background`,
/// strictly ZERO outer border & ZERO shadow — iOS 26 / HarmonyOS Next native luminance separation).
pub fn mobile_card() -> View {
    view()
        .w_full()
        .overflow_hidden()
        .rounded(px(radius::MOBILE_CARD))
        .border_curve(BorderCurve::Continuous)
        .bg(theme::mobile_card)
        .surface_elevation(Elevation::Flat)
}

/// 100% Borderless `20pt` Phone Hero Card with soft top-right radial Grass-Green `hero_aura` when connected.
pub fn mobile_hero_card_with_aura(connected: impl IntoReactive<bool>) -> View {
    let conn_rx = connected.into_reactive();
    mobile_card().relative().child(when(
        move || conn_rx.get(),
        move || {
            view()
                .absolute()
                .top(px(-70.0))
                .right(px(-60.0))
                .w(px(260.0))
                .h(px(200.0))
                .rounded_full()
                .bg_radial()
                .gradient_from(theme::hero_aura)
                .gradient_to(theme::transparent)
                .pointer_events(PointerEvents::None)
        },
    ))
}

/// Clean section heading rendered *outside* and above cards (`nsh-music` / iOS Settings pattern).
pub fn section_head(
    title: impl IntoReactive<SharedString>,
    trailing: Option<AnyElement>,
) -> View {
    let title_rx = title.into_reactive();
    let mut row = view()
        .w_full()
        .px_1()
        .pb_1()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            text(move || title_rx.get())
                .role(AccessibilityRole::Header)
                .number_of_lines(1)
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::muted_fg),
        );
    if let Some(tr) = trailing {
        row = row.child(tr);
    }
    row
}

/// Soft circular Grass-Green aura emblem (`56pt` Desktop/Pad or `68pt` Phone) for Empty States —
/// zero harsh square icon boxes!
pub fn circular_aura_emblem(glyph: Icon, size_pt: f32) -> View {
    let icon_pt = (size_pt * 0.42).round();
    view()
        .size(px(size_pt))
        .rounded_full()
        .bg(theme::primary_tint)
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(icon(glyph, icon_pt, theme::accent_ink))
}

/// Recessed NSH inset well (`surface_inset`, `1px solid surface_line`, `8pt` radius)
/// for TOML code viewers, log streams, or standalone previews — NEVER nested inside Hero!
pub fn inset_panel() -> View {
    view()
        .w_full()
        .rounded(px(radius::INSET))
        .border_curve(BorderCurve::Continuous)
        .bg(theme::surface_inset)
        .border_1()
        .border_color(theme::surface_line)
}

/// Crisp `1 / pixel_ratio()` horizontal hairline divider (`0.5px` on 2x/3x Retina displays).
pub fn hairline() -> View {
    view()
        .w_full()
        .h(theme::hairline_pt)
        .bg(theme::surface_line)
        .flex_shrink_0()
}

/// Adaptive Inset Grouped List section (`nsh-music` / iOS 26 / HarmonyOS Next):
/// - Phone: **100% borderless `20pt` `mobile_card`** + `0.5px` inset hairlines
/// - Desktop/Pad: whisper-soft `12pt` `card` (`card_border`) + `section_head` outside card.
pub fn inset_group(
    header: Option<SharedString>,
    footer: Option<SharedString>,
    rows: Vec<AnyElement>,
) -> View {
    let mut container = view()
        .w_full()
        .overflow_hidden()
        .border_curve(BorderCurve::Continuous)
        .rounded(move || {
            px(if theme::detect_device_form().is_phone() {
                radius::MOBILE_CARD
            } else {
                radius::CARD
            })
        })
        .bg(move || {
            if theme::detect_device_form().is_phone() {
                theme::mobile_card()
            } else {
                theme::card()
            }
        })
        .border_1()
        .border_color(move || {
            if theme::detect_device_form().is_phone() {
                theme::transparent()
            } else {
                theme::card_border()
            }
        })
        .surface_elevation(Elevation::Flat);

    let count = rows.len();
    for (idx, row) in rows.into_iter().enumerate() {
        container = container.child(row);
        if idx + 1 < count {
            container = container.child(view().w_full().pl_4().child(hairline()));
        }
    }

    let mut section = view().w_full().gap_1p5();
    if let Some(h) = header {
        section = section.child(section_head(h, None));
    }
    section = section.child(container);
    if let Some(f) = footer {
        section = section.child(
            text(f)
                .px_1()
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
        );
    }
    section
}

/// Interactive disclosure row inside [`inset_group`] (`label` left, `value + ›` right).
pub fn inset_disclosure_row(
    lead_icon: Option<Icon>,
    title: impl IntoReactive<SharedString>,
    value: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    inset_disclosure_row_validated(lead_icon, title, value, false, on_press)
}

/// Interactive disclosure row inside [`inset_group`] with an optional crimson validation dot.
pub fn inset_disclosure_row_validated(
    lead_icon: Option<Icon>,
    title: impl IntoReactive<SharedString>,
    value: impl IntoReactive<SharedString>,
    has_error: impl IntoReactive<bool>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let title_rx = title.into_reactive();
    let val_rx = value.into_reactive();
    let err_rx = has_error.into_reactive();
    let err_dot = err_rx.clone();
    let err_fg = err_rx;

    let mut left = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_2p5();
    if let Some(ic) = lead_icon {
        left = left.child(icon(ic, 16.0, theme::muted_fg));
    }
    left = left
        .child(
            text(move || title_rx.get())
                .number_of_lines(1)
                .text_size(px(font_size::BODY))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if err_fg.get() {
                        theme::status_error()
                    } else {
                        theme::fg()
                    }
                }),
        )
        .child(when(
            move || err_dot.get(),
            move || status_dot(Tone::Error, 6.0),
        ));

    button()
        .on_press(on_press)
        .w_full()
        .min_h(move || {
            px(if theme::detect_device_form().is_phone() {
                50.0
            } else {
                48.0
            })
        })
        .px(move || {
            px(if theme::detect_device_form().is_phone() {
                16.0
            } else {
                14.0
            })
        })
        .py_2()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .hover(|s| s.bg(theme::hover_wash))
        .active(|s| s.bg(theme::press_wash))
        .focus_visible(theme::focus_ring)
        .child(left)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .flex_shrink_0()
                .child(
                    text(move || val_rx.get())
                        .number_of_lines(1)
                        .text_size(px(font_size::CONTROL))
                        .text_color(theme::muted_fg),
                )
                .child(icon(Icon::ChevronRight, 14.0, theme::text_faint)),
        )
}

/// Circular status dot (`6–8pt`) reflecting a semantic [`Tone`].
pub fn status_dot(tone: impl IntoReactive<Tone>, diameter: f32) -> View {
    let tone_rx = tone.into_reactive();
    view()
        .size(px(diameter))
        .rounded_full()
        .flex_shrink_0()
        .bg(move || theme::tone_colors(tone_rx.get()).0)
}

/// Compact semantic StatusPill (status dot + concise label on soft semantic tint).
pub fn status_pill(
    tone: impl IntoReactive<Tone>,
    label: impl IntoReactive<SharedString>,
    show_dot: bool,
) -> View {
    let tone_rx = tone.into_reactive();
    let label_rx = label.into_reactive();
    let t_bg = tone_rx.clone();
    let t_fg = tone_rx.clone();

    let mut pill = view()
        .h(px(20.0))
        .px_2()
        .rounded_full()
        .bg(move || theme::tone_colors(t_bg.get()).1)
        .flex_row()
        .items_center()
        .gap_1p5()
        .flex_shrink_0();

    if show_dot {
        pill = pill.child(status_dot(tone_rx, 6.0));
    }

    pill.child(
        text(move || label_rx.get())
            .number_of_lines(1)
            .text_size(px(font_size::MICRO))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || theme::tone_colors(t_fg.get()).0),
    )
}

/// Neutral small metadata chip (protocol tag, RO badge, CIDR badge).
pub fn meta_chip(label: impl IntoReactive<SharedString>, monospace: bool) -> View {
    let label_rx = label.into_reactive();
    let mut lbl = text(move || label_rx.get())
        .number_of_lines(1)
        .text_size(px(font_size::MICRO))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::muted_fg);
    if monospace {
        lbl = lbl.font_family(theme::mono_font).tabular_nums();
    }
    view()
        .h(px(20.0))
        .px_1p5()
        .rounded(px(radius::XS))
        .bg(theme::muted)
        .border_1()
        .border_color(theme::surface_line)
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(lbl)
}

/// Contextual AlertBanner (`stale`, `reconnecting`, `error`, `${ENV}` read-only, HarmonyOS sandbox).
pub fn alert_banner(
    tone: Tone,
    message: impl IntoReactive<SharedString>,
    action: Option<AnyElement>,
) -> View {
    let msg_rx = message.into_reactive();
    let glyph = match tone {
        Tone::Error => Icon::AlertCircle,
        Tone::Warn | Tone::Relay => Icon::AlertTriangle,
        Tone::Connected => Icon::ShieldCheck,
        _ => Icon::Info,
    };

    let mut row = view()
        .w_full()
        .px_3()
        .py_2()
        .rounded(px(radius::INSET))
        .bg(move || theme::tone_colors(tone).1)
        .border_1()
        .border_color(move || theme::tone_border(tone))
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2p5()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(glyph, 14.0, move || theme::tone_colors(tone).0))
                .child(
                    text(move || msg_rx.get())
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::fg),
                ),
        );

    if let Some(act) = action {
        row = row.child(act);
    }
    row
}

/// Compact key-value row (used in Connection Details disclosure & Peer Inspector).
pub fn kv_row(
    key: impl IntoReactive<SharedString>,
    value: impl IntoReactive<SharedString>,
    monospace_value: bool,
) -> View {
    let k_rx = key.into_reactive();
    let v_rx = value.into_reactive();
    let mut val = text(move || v_rx.get())
        .number_of_lines(1)
        .text_size(px(font_size::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::fg);
    if monospace_value {
        val = val.font_family(theme::mono_font).tabular_nums();
    }

    view()
        .w_full()
        .min_h(px(28.0))
        .py_1()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(move || k_rx.get())
                .number_of_lines(1)
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
        )
        .child(val)
}

/// Clean empty state with circular soft emblem, single explanatory sentence, and optional CTA.
pub fn empty_state(
    glyph: Icon,
    title: impl IntoReactive<SharedString>,
    subtitle: impl IntoReactive<SharedString>,
    cta: Option<AnyElement>,
) -> View {
    empty_state_v3(glyph, title, subtitle, cta, None, false)
}

/// v3 C-Side NSH Empty State supporting both prominent First-Launch Onboarding (`prominent_aura = true`,
/// `56pt` Desktop / `68pt` Phone circular Grass-Green aura emblem) and calm Sub-View / Filter Empty States.
pub fn empty_state_v3(
    glyph: Icon,
    title: impl IntoReactive<SharedString>,
    subtitle: impl IntoReactive<SharedString>,
    primary_cta: Option<AnyElement>,
    secondary_cta: Option<AnyElement>,
    prominent_aura: bool,
) -> View {
    let t_rx = title.into_reactive();
    let s_rx = subtitle.into_reactive();

    let emblem = if prominent_aura {
        let size = if theme::detect_device_form().is_phone() {
            68.0
        } else {
            56.0
        };
        circular_aura_emblem(glyph, size)
    } else {
        view()
            .size(px(44.0))
            .rounded_full()
            .bg(theme::muted)
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .child(icon(glyph, 20.0, theme::muted_fg))
    };

    let mut box_v = view()
        .w_full()
        .py(px(if prominent_aura { 24.0 } else { 32.0 }))
        .px_4()
        .items_center()
        .justify_center()
        .gap(px(if prominent_aura { 10.0 } else { 8.0 }))
        .child(emblem)
        .child(
            text(move || t_rx.get())
                .text_size(px(if prominent_aura { 19.0 } else { font_size::BODY }))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg),
        )
        .child(
            text(move || s_rx.get())
                .text_size(px(if prominent_aura {
                    13.5
                } else {
                    font_size::CAPTION
                }))
                .text_color(theme::muted_fg),
        );

    if primary_cta.is_some() || secondary_cta.is_some() {
        let mut actions = view()
            .mt_2()
            .flex_row()
            .items_center()
            .justify_center()
            .gap_2p5();
        if let Some(p) = primary_cta {
            actions = actions.child(p);
        }
        if let Some(s) = secondary_cta {
            actions = actions.child(s);
        }
        box_v = box_v.child(actions);
    }

    box_v
}

/// Click-triggered `?` Help `Popover` (`<= 260pt` wide, `10pt` radius, `var(--popover)` + shadow).
/// Replaces hover-only tooltips so Desktop & Tablet users can read technical flag docs reliably.
pub fn help_popover_trigger(
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
) -> impl IntoElement {
    let title: SharedString = title.into();
    let body: SharedString = body.into();

    popover()
        .placement(Placement::Bottom)
        .align(Align::Center)
        .offset(px(6.0))
        .margin(px(12.0))
        .popup_style(|s| {
            s.w(px(260.0))
                .px_3()
                .py_2p5()
                .rounded(px(radius::POPOVER))
                .bg(theme::popover)
                .border_1()
                .border_color(theme::border)
                .surface_elevation(Elevation::Popover)
        })
        .trigger(
            view()
                .label(SharedString::from("Parameter help"))
                .size(px(18.0))
                .rounded_full()
                .items_center()
                .justify_center()
                .hover(|s| s.bg(theme::hover_wash))
                .child(icon(Icon::HelpCircle, 13.0, theme::text_faint)),
        )
        .child(
            view()
                .gap_1()
                .child(
                    text(title)
                        .text_size(px(font_size::CAPTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::accent_ink),
                )
                .child(
                    text(body)
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::muted_fg),
                ),
        )
}

/// Compact animated circular arc spinner (static ring under Reduce Motion).
pub fn loading_spinner(size_pt: f32, color: impl IntoReactive<AdaptiveColor>) -> View {
    let spinner = view()
        .test_id("loading-spinner")
        .size(px(size_pt))
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(icon(Icon::Loader, size_pt, color));
    if reduce_motion() {
        spinner
    } else {
        spinner.animate_spin()
    }
}
