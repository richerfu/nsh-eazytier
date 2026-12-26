//! Motion presets and reduced-motion-safe animation helpers aligned with
//! `design/01-design-system-and-nsh-spec.md` §2.6–§2.7.

use nsh_core::{
    animation::{Curve, EaseMode},
    prelude::*,
};

/// Fast control state transition (`150ms` Cubic Out — buttons, switches, popovers, dialogs).
pub const TIMING_CONTROL: Timing = Timing::new(150.0, Easing::Curve(Curve::Cubic, EaseMode::Out));

/// TitleBar chrome / sidebar transition (`180ms` Cubic Out).
pub const TIMING_CHROME: Timing = Timing::new(180.0, Easing::Curve(Curve::Cubic, EaseMode::Out));

/// Sheet / drawer entrance (`300ms` Cubic Out).
pub const TIMING_SHEET: Timing = Timing::new(300.0, Easing::Curve(Curve::Cubic, EaseMode::Out));

/// Snappy spring for switches and micro-interactions (no visible overshoot).
pub const SPRING_SNAPPY: Spring = Spring {
    stiffness: 460.0,
    damping: 36.0,
    mass: 1.0,
    velocity: None,
    frame_rate: None,
};

/// Critically damped sheet spring matching `nsh-base` `Sheet` (`320ms`, `damping_ratio ~ 0.9`).
pub const SPRING_SHEET: Spring = Spring {
    stiffness: 310.0,
    damping: 32.0,
    mass: 1.0,
    velocity: None,
    frame_rate: None,
};

/// Returns `ms` normally, or `0.0` when the user enabled Reduce Motion.
pub fn transition_ms(ms: f32) -> f32 {
    if reduce_motion() { 0.0 } else { ms }
}

/// Standard button active press sink (`0.97` normally, `1.0` under Reduce Motion).
pub fn press_scale() -> f32 {
    if reduce_motion() { 1.0 } else { 0.97 }
}

/// Icon-only button active press sink (`0.92` normally, `1.0` under Reduce Motion).
pub fn icon_press_scale() -> f32 {
    if reduce_motion() { 1.0 } else { 0.92 }
}

/// Checkbox / Radio indicator active press sink (`0.90` normally, `1.0` under Reduce Motion).
pub fn choice_press_scale() -> f32 {
    if reduce_motion() { 1.0 } else { 0.90 }
}

/// Switch thumb subtle press stretch (`1.14` normally, `1.0` under Reduce Motion).
pub fn switch_stretch_x() -> f32 {
    if reduce_motion() { 1.0 } else { 1.14 }
}

/// Control timing preset, collapsing to `0ms` under Reduce Motion.
pub fn timing_control() -> Timing {
    if reduce_motion() {
        Timing::new(0.0, Easing::Linear)
    } else {
        TIMING_CONTROL
    }
}

/// Chrome timing preset, collapsing to `0ms` under Reduce Motion.
pub fn timing_chrome() -> Timing {
    if reduce_motion() {
        Timing::new(0.0, Easing::Linear)
    } else {
        TIMING_CHROME
    }
}

/// Sheet timing preset, collapsing to `0ms` under Reduce Motion.
pub fn timing_sheet() -> Timing {
    if reduce_motion() {
        Timing::new(0.0, Easing::Linear)
    } else {
        TIMING_SHEET
    }
}

/// Drives an [`AnimatedValue`] with a spring or jumps immediately under Reduce Motion.
pub fn animate_spring(value: &AnimatedValue, target: f32, spring: Spring) {
    if reduce_motion() {
        value.set(target);
    } else {
        value.spring(target, spring);
    }
}

/// Drives an [`AnimatedValue`] with a timing curve or jumps immediately under Reduce Motion.
pub fn animate_timing(value: &AnimatedValue, target: f32, timing: Timing) {
    if reduce_motion() {
        value.set(target);
    } else {
        value.timing(target, timing.duration_ms, timing.easing);
    }
}
