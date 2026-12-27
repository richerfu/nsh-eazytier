//! Adaptive 3-device application shells (`Desktop`, `Pad`/Foldable, `Phone`) modeled on
//! `nsh-music/src/shell/{device,desktop,pad,phone}.rs` over `nsh 0.11.0`.

pub mod desktop;
pub mod device;
pub mod pad;
pub mod phone;

pub use device::{device_shell, store_toast_overlay};
