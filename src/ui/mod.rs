//! Layer-3 NSH `0.11.0` C-Side Grass-Green Design System UI kit for EasyTier.
//!
//! Aligned 1:1 with `design/theme.json` v3 and `design/01-design-system-and-nsh-spec.md`.

#![allow(dead_code, unused_imports)]

pub mod charts;
pub mod controls;
pub mod icons;
pub mod motion;
pub mod overlays;
pub mod qr;
pub mod theme;

pub use charts::{slim_sparkline, throughput_chart};
pub use controls::{
    ButtonKind, ButtonSize, SegmentOption, alert_banner, app_button, app_button_icon,
    app_button_loading, app_checkbox, app_form_field, app_input, app_select, app_switch,
    app_validated_input, card, circular_aura_emblem, empty_state, empty_state_v3, filter_chip,
    hairline, help_popover_trigger, hero_card_with_aura, icon_button, inset_disclosure_row,
    inset_disclosure_row_validated, inset_group, inset_panel, kv_row, loading_spinner,
    master_switch, meta_chip, mobile_card, mobile_hero_card_with_aura, mobile_pill_cta,
    nsh_pill_tabs, radio_profile_row, section_head, segmented_control, status_dot, status_pill,
    switch_row,
};
pub use icons::{Icon, icon, icon_reactive};
pub use motion::{
    SPRING_SHEET, SPRING_SNAPPY, TIMING_CHROME, TIMING_CONTROL, TIMING_SHEET, animate_spring,
    animate_timing, choice_press_scale, icon_press_scale, press_scale, switch_stretch_x,
    timing_chrome, timing_control, timing_sheet, transition_ms,
};
pub use overlays::{
    DialogSize, MenuAction, ToastController, ToastKind, ToastPayload, adaptive_dialog,
    anchored_menu, command_palette_dialog, confirm_destructive_dialog, phone_action_sheet,
    styled_context_menu, toast_overlay,
};
pub use qr::qr_code_view;
pub use theme::{
    AccentPreset, DeviceForm, Elevated, Elevation, GRASS_THEME_JSON, NEUTRAL_THEME_JSON,
    THEME_JSON, Tone, apply_accent_preset, citrus_tokens, detect_device_form, fold_crease_bounds,
    font_size, format_bytes, format_rate_bps, format_uptime, grass_tokens, mask_ip, mono_font,
    neutral_tokens, radius, space,
};
