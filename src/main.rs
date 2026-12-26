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
fn main() -> impl std::process::Termination {
    env_logger::init();
    platform::set_ui_sets(vec![nsh_base::registry(), easytier_gui::registry()]);

    #[cfg(target_os = "macos")]
    let options = platform::AppOptions {
        title: "EasyTier".to_owned(),
        app_id: easytier_gui::APP_ID.to_owned(),
        size: (1360, 840),
        keep_alive_on_close: true,
        ..Default::default()
    };

    #[cfg(any(
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ))]
    let options = platform::AppOptions {
        title: "EasyTier".to_owned(),
        app_id: easytier_gui::APP_ID.to_owned(),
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
