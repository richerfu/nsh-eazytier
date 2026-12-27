//! Standalone native desktop launcher for `easytier-gui` (`cargo run`).
//!
//! On mobile & HarmonyOS targets (`ios`, `android`, `ohos`), `nsh run` / `nsh package` links the
//! library crate (`src/lib.rs` `#[native_module]`) directly into the native platform host, so this
//! binary emits a clean empty `main()` to keep `cargo check --all-targets` green on all 6 targets.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

#[cfg(any(
    all(target_os = "linux", not(target_env = "ohos")),
    target_os = "macos",
    target_os = "windows"
))]
const APP_ICON_FILE: &str = "icon-macos.png";
#[cfg(any(
    all(target_os = "linux", not(target_env = "ohos")),
    target_os = "macos",
    target_os = "windows"
))]
const APP_ICON_BYTES: &[u8] = include_bytes!("../assets/icon/icon-macos.png");

#[cfg(any(
    all(target_os = "linux", not(target_env = "ohos")),
    target_os = "macos",
    target_os = "windows"
))]
fn resolve_app_icon_path() -> Option<std::path::PathBuf> {
    use std::path::{Path, PathBuf};

    let rel = Path::new("assets").join("icon").join(APP_ICON_FILE);
    if rel.is_file() {
        return Some(rel);
    }

    let manifest_icon = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("icon")
        .join(APP_ICON_FILE);
    if manifest_icon.is_file() {
        return Some(manifest_icon);
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for candidate in [
            dir.join("assets").join("icon").join(APP_ICON_FILE),
            dir.join("../assets").join("icon").join(APP_ICON_FILE),
            dir.join("../Resources").join(APP_ICON_FILE),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("easytier-gui");
    let cached = cache_dir.join(APP_ICON_FILE);
    let needs_write = std::fs::metadata(&cached)
        .map(|m| m.len() != APP_ICON_BYTES.len() as u64)
        .unwrap_or(true);
    if needs_write {
        let _ = std::fs::create_dir_all(&cache_dir);
        if std::fs::write(&cached, APP_ICON_BYTES).is_err() {
            return None;
        }
    }
    Some(cached)
}

#[cfg(any(
    all(target_os = "linux", not(target_env = "ohos")),
    target_os = "macos",
    target_os = "windows"
))]
fn main() -> impl std::process::Termination {
    env_logger::init();
    platform::set_ui_sets(vec![nsh_base::registry(), easytier_gui::registry()]);

    #[cfg(target_os = "macos")]
    let options = platform::AppOptions {
        title: "EasyTier".to_owned(),
        app_id: easytier_gui::APP_ID.to_owned(),
        icon: resolve_app_icon_path(),
        size: (1360, 840),
        keep_alive_on_close: true,
        ..Default::default()
    };

    #[cfg(target_os = "windows")]
    let options = platform::AppOptions {
        title: "EasyTier".to_owned(),
        app_id: easytier_gui::APP_ID.to_owned(),
        icon: resolve_app_icon_path(),
        size: (1360, 840),
        ..Default::default()
    };

    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    let options = platform::AppOptions {
        title: "EasyTier".to_owned(),
        app_id: easytier_gui::APP_ID.to_owned(),
        icon: resolve_app_icon_path(),
        size: (1360, 840),
        ..Default::default()
    };

    platform::run_app(
        platform::AppSource::Rust(
            platform::Root::of::<easytier_gui::App>()
                .tokens(easytier_gui::app_tokens())
                .app_id(easytier_gui::APP_ID),
        ),
        options,
    )
}

#[cfg(not(any(
    all(target_os = "linux", not(target_env = "ohos")),
    target_os = "macos",
    target_os = "windows"
)))]
fn main() {}
