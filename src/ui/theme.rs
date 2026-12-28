//! Semantic theme accessors, adaptive form-factor detection (`Desktop` / `Pad` / `Phone`),
//! fold-crease region detection, spacing/radius/typography scales, and NSH elevation helpers.
//!
//! All colors come strictly from [`nsh_base::theme()`] backed by `design/theme.json`
//! (**NSH Grass-Green v3** default: Porcelain Light / Deep Graphite Dark, whisper-soft
//! Desktop surfaces, 100% borderless Phone surfaces, and unified NSH Grass-Green focus),
//! with an optional runtime switcher to NSH Neutral monochrome graphite.

use nsh_base::theme as base_theme;
use nsh_core::{
    Hsla,
    element::{AdaptiveColor, StyleRefinement, Styled, rgb, rgba},
    geometry::{Bounds, Points, px},
    platform::{Idiom, ReservedRegionKind},
    prelude::*,
};

/// Bundled default NSH Grass-Green v3 theme (`design/theme.json`).
pub const THEME_JSON: &str = include_str!("../../design/theme.json");

/// Alias for the bundled NSH Grass-Green v3 theme (`design/theme.json`).
pub const GRASS_THEME_JSON: &str = THEME_JSON;

/// Backwards-compatible alias pointing to `design/theme.json`.
pub const NEUTRAL_THEME_JSON: &str = THEME_JSON;

/// Optional theme accent presets for live user comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccentPreset {
    /// Default NSH Grass-Green (`#c6ef6a` Light / `#c4ec6a` Dark, `design/theme.json`).
    #[default]
    Grass,
    /// Optional NSH Neutral monochrome ink primary (`#181a20` Light / `#e8e9ec` Dark).
    Neutral,
}

impl AccentPreset {
    /// Legacy alias for [`AccentPreset::Grass`] during v2 -> v3 migration.
    #[allow(non_upper_case_globals)]
    pub const Citrus: Self = Self::Grass;
}

/// Loads the bundled NSH Grass-Green v3 design tokens directly from `design/theme.json`.
pub fn grass_tokens() -> Tokens {
    nsh_base::Theme::from_json(THEME_JSON)
        .expect("design/theme.json must parse as valid NSH theme")
        .into_tokens()
}

/// Legacy alias for [`grass_tokens()`].
pub fn citrus_tokens() -> Tokens {
    grass_tokens()
}

/// Builds optional NSH Neutral monochrome graphite tokens over `design/theme.json`.
pub fn neutral_tokens() -> Tokens {
    let mut val: serde_json::Value =
        serde_json::from_str(THEME_JSON).expect("design/theme.json is valid JSON");
    if let Some(light) = val.pointer_mut("/cssVars/light").and_then(|v| v.as_object_mut()) {
        light.insert("primary".into(), "#181a20".into());
        light.insert("primary-foreground".into(), "#ffffff".into());
        light.insert("primary-border".into(), "#181a20".into());
        light.insert("primary-tint".into(), "rgba(16, 19, 25, 0.08)".into());
        light.insert("hero-aura".into(), "rgba(16, 19, 25, 0.06)".into());
        light.insert("accent-ink".into(), "#181a20".into());
        light.insert("ring".into(), "#5f636a".into());
        light.insert("selection".into(), "rgba(16, 19, 25, 0.12)".into());
    }
    if let Some(dark) = val.pointer_mut("/cssVars/dark").and_then(|v| v.as_object_mut()) {
        dark.insert("primary".into(), "#e8e9ec".into());
        dark.insert("primary-foreground".into(), "#101217".into());
        dark.insert("primary-border".into(), "#d2d4da".into());
        dark.insert("primary-tint".into(), "rgba(232, 233, 236, 0.12)".into());
        dark.insert("hero-aura".into(), "rgba(232, 233, 236, 0.08)".into());
        dark.insert("accent-ink".into(), "#eeeff1".into());
        dark.insert("ring".into(), "#a0a4ac".into());
        dark.insert("selection".into(), "rgba(232, 233, 236, 0.18)".into());
    }
    let json = serde_json::to_string(&val).expect("serialize neutral theme");
    nsh_base::Theme::from_json(&json)
        .expect("neutral theme must parse as valid NSH theme")
        .into_tokens()
}

/// Applies the selected NSH accent preset live to the current NSH runtime.
pub fn apply_accent_preset(preset: AccentPreset) {
    match preset {
        AccentPreset::Grass => set_tokens(grass_tokens()),
        AccentPreset::Neutral => set_tokens(neutral_tokens()),
    }
}

/// Adaptive form factor matching `design/01-design-system-and-nsh-spec.md` §2.6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceForm {
    /// Compact mobile phone (`window().width < 600pt`).
    Phone,
    /// Medium tablet or unfolded foldable (`600..900pt` or `Idiom::Pad`).
    Pad { landscape: bool },
    /// Expanded desktop / PC / HarmonyOS 2-in-1 (`width >= 900pt` or `is_desktop()`).
    Desktop,
}

impl DeviceForm {
    pub const fn is_phone(self) -> bool {
        matches!(self, Self::Phone)
    }

    pub const fn is_pad(self) -> bool {
        matches!(self, Self::Pad { .. })
    }

    pub const fn is_desktop(self) -> bool {
        matches!(self, Self::Desktop)
    }

    pub const fn is_touch(self) -> bool {
        !self.is_desktop()
    }

    /// Minimum hit target (`44pt` on Touch per NSH Accessibility spec; `24pt` on Desktop pointer).
    pub const fn min_hit_target(self) -> f32 {
        if self.is_touch() { 44.0 } else { 24.0 }
    }

    /// Horizontal page margin in points (`16pt` Phone / `20pt` Pad / `24pt` Desktop).
    pub const fn page_padding_x(self) -> f32 {
        match self {
            Self::Phone => 16.0,
            Self::Pad { .. } => 20.0,
            Self::Desktop => 24.0,
        }
    }
}

/// Reactively detects the active [`DeviceForm`] from `window()` and `idiom()`.
pub fn detect_device_form() -> DeviceForm {
    let win = window();
    let w = win.width.0;
    let h = win.height.0;
    if w < 600.0 {
        return DeviceForm::Phone;
    }
    if idiom() == Idiom::Pad {
        return DeviceForm::Pad { landscape: w >= h };
    }
    if w >= 900.0 || is_desktop() {
        DeviceForm::Desktop
    } else {
        DeviceForm::Pad { landscape: w >= h }
    }
}

/// Returns the active foldable hinge / division crease rectangle if reported by the platform
/// (`nsh-platform-harmonyos`, Android Jetpack WindowManager, etc.).
pub fn fold_crease_bounds() -> Option<Bounds<Points>> {
    reserved_regions()
        .iter()
        .find(|r| r.kind == ReservedRegionKind::Division)
        .map(|r| r.bounds)
}

/// Concentric radius scale matching `design/theme.json` v3 & §2.4.
pub mod radius {
    /// Extra-compact controls (`xs` buttons, desktop checkboxes).
    pub const XS: f32 = 5.0;
    /// Standard controls (desktop `sm`/`md`/`lg`/`icon` buttons, inputs, chips, menu rows).
    pub const CONTROL: f32 = 6.0;
    /// Touch medium controls & inputs.
    pub const TOUCH_CONTROL: f32 = 7.0;
    /// Inset surfaces, segmented tracks, toasts, touch `lg` buttons.
    pub const INSET: f32 = 8.0;
    /// Anchored popovers, menus, tray panel, help popover.
    pub const POPOVER: f32 = 10.0;
    /// Desktop/Pad grouped cards, Desktop Dialog, Command palette.
    pub const CARD: f32 = 12.0;
    /// Desktop/Pad Hero connection card (`radius-hero`).
    pub const HERO: f32 = 16.0;
    /// Phone bottom sheet top corners & tablet side sheet inner corners.
    pub const SHEET: f32 = 16.0;
    /// Phone 100% borderless Hero & Inset Grouped cards (`radius-mobile-card`).
    pub const MOBILE_CARD: f32 = 20.0;
}

/// Spacing scale (4pt base step) matching §2.4.
pub mod space {
    pub const HAIR: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
    pub const SECTION_GAP: f32 = MD;
    pub const PAGE_PHONE: f32 = LG;
    pub const PAGE_PAD: f32 = LG;
    pub const PAGE_DESKTOP: f32 = XL;
}

/// Converged 6-step typography scale matching §2.3 & v3 C-Side specs.
pub mod font_size {
    pub const MICRO: f32 = 11.0;
    pub const CAPTION: f32 = 12.0;
    pub const CONTROL: f32 = 13.0;
    pub const LABEL: f32 = CONTROL;
    pub const BODY: f32 = 14.0;
    pub const BODY_MOBILE: f32 = 15.0;
    pub const SECTION: f32 = 16.0;
    pub const H2: f32 = SECTION;
    pub const NAV_TITLE: f32 = 17.0;
    pub const PAGE_TITLE: f32 = 20.0;
    /// Native iOS 26 / HarmonyOS Next Phone Large Title (`28pt Bold`).
    pub const PHONE_LARGE_TITLE: f32 = 28.0;
    pub const HERO_IP_MOBILE: f32 = 24.0;
    pub const HERO_IP_DESKTOP: f32 = 26.0;
}

/// Semantic tone for status dots, pills, banners, and toasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Connected,
    Relay,
    Warn,
    Error,
    Info,
}

impl IntoReactive<Tone> for Tone {
    fn into_reactive(self) -> Reactive<Tone> {
        Reactive::Static(self)
    }
}

/// Elevation tiers matching §2.5 (L0/L1 are strictly flat — zero card shadows!).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    /// L0/L1 base & card surfaces: strictly NO shadow.
    Flat,
    /// L2 anchored floating surfaces (`Popover`, `Menu`, `Tray`, `Tooltip`).
    Popover,
    /// L3 modal surfaces (`Dialog`, `Sheet`, `Command`, Preferences window).
    Modal,
    /// Floating `Toast` notifications.
    Toast,
}

/// Helper trait applying NSH elevation tiers cleanly on any styled view
/// without colliding with `nsh_core::element::Interactive::elevation`.
pub trait Elevated: Styled + Sized {
    fn surface_elevation(self, tier: Elevation) -> Self {
        match tier {
            Elevation::Flat => self.shadow_none(),
            Elevation::Popover => self.shadow_lg(),
            Elevation::Modal => self.shadow_2xl(),
            Elevation::Toast => self.shadow_xl(),
        }
    }
}

impl<T: Styled + Sized> Elevated for T {}

/// Resolves an [`AdaptiveColor`] to concrete [`Hsla`] for the active appearance
/// (subscribes reactively to `nsh_core::element::color`).
pub fn resolve_color(c: AdaptiveColor) -> Hsla {
    nsh_core::element::color(c)
}

// ---------------------------------------------------------------------------
// Reactive theme color accessors (backed 100% by `design/theme.json` v3)
// ---------------------------------------------------------------------------

const fn adaptive(light: Rgba, dark: Rgba) -> AdaptiveColor {
    AdaptiveColor {
        light: light.to_hsla(),
        dark: dark.to_hsla(),
    }
}

fn custom_color(name: &str, fallback: AdaptiveColor) -> AdaptiveColor {
    base_theme().color(name).unwrap_or(fallback)
}

pub fn bg() -> AdaptiveColor {
    base_theme().background
}
pub fn fg() -> AdaptiveColor {
    base_theme().foreground
}
pub fn card() -> AdaptiveColor {
    base_theme().card
}
pub fn card_fg() -> AdaptiveColor {
    base_theme().card_foreground
}
/// Whisper-soft Desktop/Pad card edge (`rgba(16,19,25,0.07)` Light / `rgba(255,255,255,0.07)` Dark).
pub fn card_border() -> AdaptiveColor {
    custom_color(
        "card-border",
        adaptive(rgba(0x10131912), rgba(0xffffff12)),
    )
}
/// Native C-Side Phone grouped canvas (`#f2f2f7` Light / `#0c0e12` OLED Dark).
pub fn mobile_background() -> AdaptiveColor {
    custom_color(
        "mobile-background",
        adaptive(rgb(0xf2f2f7), rgb(0x0c0e12)),
    )
}
/// Shorthand alias for [`mobile_background()`].
pub fn mobile_bg() -> AdaptiveColor {
    mobile_background()
}
/// Native C-Side Phone borderless card surface (`#ffffff` Light / `#1a1d24` Dark).
pub fn mobile_card() -> AdaptiveColor {
    custom_color("mobile-card", adaptive(rgb(0xffffff), rgb(0x1a1d24)))
}
/// Translucent glass surface for Phone `TabBar` & scroll-collapsed header (pair with `backdrop_blur`).
pub fn glass_surface() -> AdaptiveColor {
    custom_color(
        "glass-surface",
        adaptive(rgba(0xffffffd1), rgba(0x12141ad6)),
    )
}
pub fn popover() -> AdaptiveColor {
    base_theme().popover
}
pub fn popover_fg() -> AdaptiveColor {
    base_theme().popover_foreground
}
pub fn sidebar() -> AdaptiveColor {
    base_theme().sidebar
}
pub fn sidebar_fg() -> AdaptiveColor {
    base_theme().sidebar_foreground
}
pub fn sidebar_accent() -> AdaptiveColor {
    base_theme().sidebar_accent
}
pub fn sidebar_border() -> AdaptiveColor {
    base_theme().sidebar_border
}
pub fn primary() -> AdaptiveColor {
    base_theme().primary
}
pub fn primary_fg() -> AdaptiveColor {
    base_theme().primary_foreground
}
/// Crisp olive-green border for NSH Grass-Green buttons, switches & checkboxes (`#9cc43a` / `#8db536`).
pub fn primary_border() -> AdaptiveColor {
    custom_color("primary-border", adaptive(rgb(0x9cc43a), rgb(0x8db536)))
}
/// Soft Grass-Green tint for circular empty-state emblems & active chips (`14%` alpha).
pub fn primary_tint() -> AdaptiveColor {
    custom_color(
        "primary-tint",
        adaptive(rgba(0x8cc01d24), rgba(0xc4ec6a24)),
    )
}
/// Subtle top-right radial Grass-Green ambient glow on connected Hero cards (`0.18` L / `0.10` D).
pub fn hero_aura() -> AdaptiveColor {
    custom_color(
        "hero-aura",
        adaptive(rgba(0xc6ef6a2e), rgba(0xc4ec6a1a)),
    )
}
/// High-contrast calibrated Grass-Green text/icon ink (`#3f7306` Light >= 4.89:1 / `#c6ef6a` Dark).
/// NEVER paint bright `#c6ef6a` directly as text on Light surfaces — always use `accent_ink()`!
pub fn accent_ink() -> AdaptiveColor {
    custom_color("accent-ink", adaptive(rgb(0x3f7306), rgb(0xc6ef6a)))
}
pub fn secondary() -> AdaptiveColor {
    base_theme().secondary
}
pub fn secondary_fg() -> AdaptiveColor {
    base_theme().secondary_foreground
}
pub fn muted() -> AdaptiveColor {
    base_theme().muted
}
pub fn muted_fg() -> AdaptiveColor {
    base_theme().muted_foreground
}
pub fn accent() -> AdaptiveColor {
    base_theme().accent
}
pub fn accent_fg() -> AdaptiveColor {
    base_theme().accent_foreground
}
pub fn destructive() -> AdaptiveColor {
    base_theme().destructive
}
pub fn destructive_fg() -> AdaptiveColor {
    custom_color(
        "destructive-foreground",
        adaptive(rgb(0xffffff), rgb(0x1a0709)),
    )
}
pub fn border() -> AdaptiveColor {
    base_theme().border
}
pub fn input() -> AdaptiveColor {
    base_theme().input
}
pub fn ring() -> AdaptiveColor {
    base_theme().ring
}
pub fn selection() -> AdaptiveColor {
    custom_color(
        "selection",
        adaptive(rgba(0x8cc01d38), rgba(0xc4ec6a38)),
    )
}
pub fn scrim() -> AdaptiveColor {
    custom_color("scrim", adaptive(rgba(0x00000073), rgba(0x0000008f)))
}

pub fn surface_inset() -> AdaptiveColor {
    custom_color("surface-inset", adaptive(rgb(0xf1f2f5), rgb(0x181b21)))
}
pub fn surface_raised() -> AdaptiveColor {
    custom_color("surface-raised", adaptive(rgb(0xf3f4f7), rgb(0x262930)))
}
pub fn surface_line() -> AdaptiveColor {
    custom_color("surface-line", adaptive(rgba(0x10131912), rgba(0xffffff14)))
}
pub fn text_faint() -> AdaptiveColor {
    custom_color("text-faint", adaptive(rgb(0x686d76), rgb(0x868b94)))
}

pub fn status_connected() -> AdaptiveColor {
    custom_color("status-connected", adaptive(rgb(0x0d734a), rgb(0x45d49a)))
}
pub fn status_connected_tint() -> AdaptiveColor {
    custom_color(
        "status-connected-tint",
        adaptive(rgba(0x138a5a1a), rgba(0x45d49a29)),
    )
}
pub fn status_relay() -> AdaptiveColor {
    custom_color("status-relay", adaptive(rgb(0x945600), rgb(0xffb547)))
}
pub fn status_relay_tint() -> AdaptiveColor {
    custom_color(
        "status-relay-tint",
        adaptive(rgba(0xb26a001a), rgba(0xffb54729)),
    )
}
pub fn status_warn() -> AdaptiveColor {
    custom_color("status-warn", adaptive(rgb(0x945600), rgb(0xffb547)))
}
pub fn status_warn_tint() -> AdaptiveColor {
    custom_color(
        "status-warn-tint",
        adaptive(rgba(0xb26a001a), rgba(0xffb54729)),
    )
}
pub fn status_error() -> AdaptiveColor {
    custom_color("status-error", adaptive(rgb(0xbe2b3b), rgb(0xff7380)))
}
pub fn status_error_tint() -> AdaptiveColor {
    custom_color(
        "status-error-tint",
        adaptive(rgba(0xd43a4a1a), rgba(0xff617029)),
    )
}
pub fn status_info() -> AdaptiveColor {
    custom_color("status-info", adaptive(rgb(0x375bc7), rgb(0x7ea8ff)))
}
pub fn status_info_tint() -> AdaptiveColor {
    custom_color(
        "status-info-tint",
        adaptive(rgba(0x3d63d11a), rgba(0x7ea8ff29)),
    )
}
pub fn traffic_rx() -> AdaptiveColor {
    custom_color("traffic-rx", adaptive(rgb(0x1f6f86), rgb(0x5cc8d7)))
}
pub fn traffic_tx() -> AdaptiveColor {
    custom_color("traffic-tx", adaptive(rgb(0x6e56c4), rgb(0xb9a2ff)))
}

/// Subtle NSH interactive hover wash (`5%` foreground tint).
pub fn hover_wash() -> AdaptiveColor {
    adaptive(rgba(0x1013190d), rgba(0xeeeff112))
}
/// Subtle NSH interactive active/press wash (`10%` foreground tint).
pub fn press_wash() -> AdaptiveColor {
    adaptive(rgba(0x1013191a), rgba(0xeeeff11f))
}
/// Raised neutral button hover surface.
pub fn raised_hover() -> AdaptiveColor {
    adaptive(rgb(0xf8f8fb), rgb(0x30333a))
}
/// Raised neutral button pressed surface.
pub fn raised_pressed() -> AdaptiveColor {
    adaptive(rgb(0xe8eaee), rgb(0x21242a))
}
/// NSH `danger` variant `32%` semantic red border (never borderless!).
pub fn danger_border() -> AdaptiveColor {
    adaptive(rgba(0xbe2b3b52), rgba(0xff738057))
}
/// NSH `danger` hover tint (`16%`).
pub fn danger_hover() -> AdaptiveColor {
    adaptive(rgba(0xbe2b3b29), rgba(0xff738038))
}
/// NSH `danger` active tint (`22%`).
pub fn danger_active() -> AdaptiveColor {
    adaptive(rgba(0xbe2b3b38), rgba(0xff738047))
}
/// Olive border for pure white `knobOn` thumb on NSH Grass-Green switches (`finishes.json`).
pub fn switch_knob_on_border() -> AdaptiveColor {
    adaptive(rgb(0x8fb536), rgb(0x8db536))
}
/// Legacy emerald border helper kept for telemetry pills if needed.
pub fn connected_border() -> AdaptiveColor {
    adaptive(rgb(0x0b603e), rgb(0x2fb37e))
}
/// Switch off-state thumb (cool soft neutral in Dark for unmistakable ON vs OFF contrast).
pub fn switch_thumb_off() -> AdaptiveColor {
    adaptive(rgb(0xffffff), rgb(0xcfd6e2))
}
/// Pure white `knobOn` thumb for NSH Grass-Green switches (`MasterSwitch` & `AppSwitch`).
pub fn switch_thumb_white() -> AdaptiveColor {
    adaptive(rgb(0xffffff), rgb(0xffffff))
}
/// Transparent adaptive color.
pub fn transparent() -> AdaptiveColor {
    AdaptiveColor::TRANSPARENT
}

/// Returns `(foreground, tint_background)` for a semantic [`Tone`].
pub fn tone_colors(tone: Tone) -> (AdaptiveColor, AdaptiveColor) {
    match tone {
        Tone::Neutral => (muted_fg(), muted()),
        Tone::Connected => (status_connected(), status_connected_tint()),
        Tone::Relay => (status_relay(), status_relay_tint()),
        Tone::Warn => (status_warn(), status_warn_tint()),
        Tone::Error => (status_error(), status_error_tint()),
        Tone::Info => (status_info(), status_info_tint()),
    }
}

/// Returns the border color for a semantic [`Tone`] banner or pill.
pub fn tone_border(tone: Tone) -> AdaptiveColor {
    match tone {
        Tone::Neutral => card_border(),
        Tone::Connected => adaptive(rgba(0x0d734a40), rgba(0x45d49a45)),
        Tone::Relay | Tone::Warn => adaptive(rgba(0x94560040), rgba(0xffb54745)),
        Tone::Error => danger_border(),
        Tone::Info => adaptive(rgba(0x375bc740), rgba(0x7ea8ff45)),
    }
}

/// High-contrast frosted floating surface for Top Tips (`Toast` capsules).
/// Clearly separates from pure `#ffffff` mobile cards in Light mode and `#0c0e12` OLED Dark.
pub fn toast_surface() -> AdaptiveColor {
    adaptive(rgba(0xfffffffa), rgba(0x1f242ef2))
}

/// Crisp semantic rim border for Top Tips (`Toast` capsules).
pub fn toast_border(tone: Tone) -> AdaptiveColor {
    match tone {
        Tone::Neutral => border(),
        Tone::Connected => adaptive(rgba(0x0d734a54), rgba(0x45d49a66)),
        Tone::Relay | Tone::Warn => adaptive(rgba(0xb4620066), rgba(0xffb5476b)),
        Tone::Error => adaptive(rgba(0xbe2b3b6b), rgba(0xff738073)),
        Tone::Info => adaptive(rgba(0x375bc754), rgba(0x7ea8ff66)),
    }
}

/// Returns the bundled monospace font family list (`design/theme.json` `font-mono`).
pub fn mono_font() -> SharedString {
    base_theme()
        .font_mono
        .clone()
        .unwrap_or_else(|| SharedString::from("'SF Mono', 'JetBrains Mono', Menlo, Consolas, monospace"))
}

/// Device-pixel crisp hairline thickness (`1 / pixel_ratio()`, clamped to `>= 0.5pt`).
pub fn hairline_pt() -> Points {
    let ratio = pixel_ratio().max(1.0);
    px((1.0 / ratio).max(0.5))
}

/// Helper to create a semi-transparent version of a resolved [`AdaptiveColor`] if needed.
#[allow(dead_code)]
pub fn color_with_alpha(c: AdaptiveColor, alpha: f32) -> AdaptiveColor {
    let a = alpha.clamp(0.0, 1.0);
    AdaptiveColor {
        light: Hsla { a, ..c.light },
        dark: Hsla { a, ..c.dark },
    }
}

/// Helper applying NSH focus-visible styling cleanly (`border_color(ring)` + crisp `outline`).
pub fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.border_color(ring)
        .outline(px(2.0))
        .outline_color(ring)
        .outline_offset(px(1.0))
}

// ---------------------------------------------------------------------------
// Formatting utilities shared across all views
// ---------------------------------------------------------------------------

/// Formats byte counts cleanly (`12.4 MB`, `840 KB`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats bytes-per-second throughput (`4.82 MB/s`, `620 KB/s`).
pub fn format_rate_bps(bps: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let v = bps as f64;
    if v >= MB {
        format!("{:.2} MB/s", v / MB)
    } else if v >= KB {
        format!("{:.1} KB/s", v / KB)
    } else {
        format!("{bps} B/s")
    }
}

/// Formats elapsed connection seconds (`04:28:15`).
pub fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// Masks sensitive IP addresses or secrets when Privacy Vault is enabled.
pub fn mask_ip(ip: &str, privacy_on: bool) -> String {
    if !privacy_on {
        return ip.to_owned();
    }
    if ip.contains('.') {
        let parts: Vec<&str> = ip.split('.').collect();
        if parts.len() == 4 {
            return format!("{}.{}.•••.•••", parts[0], parts[1]);
        }
    }
    if ip.contains(':') {
        return "fd••:••••::••".to_owned();
    }
    "••••••••".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v3_grass_and_neutral_themes_parse_all_custom_tokens() {
        let grass = nsh_base::Theme::from_json(THEME_JSON)
            .expect("design/theme.json v3 parses cleanly");
        for key in [
            "card-border",
            "mobile-background",
            "mobile-card",
            "glass-surface",
            "primary-border",
            "primary-tint",
            "hero-aura",
            "accent-ink",
            "surface-line",
            "status-connected",
        ] {
            assert!(
                grass.color(key).is_some(),
                "missing expected v3 color token `{key}` in design/theme.json"
            );
        }
        assert_eq!(grass.number("radius-hero"), Some(16.0));
        assert_eq!(grass.number("radius-mobile-card"), Some(20.0));
        assert_eq!(AccentPreset::default(), AccentPreset::Grass);
        let _neutral = neutral_tokens();
    }
}
