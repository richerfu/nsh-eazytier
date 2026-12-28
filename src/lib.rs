//! Cross-platform EasyTier GUI built on Native Shell (`nsh 0.11.0`) for
//! Windows, macOS, Linux, Android, iOS, and HarmonyOS (Phone, Tablet, Foldable, 2-in-1).

#![allow(dead_code)]

pub mod pages;
pub mod platform;
pub mod shell;
pub mod state;
pub mod ui;

use std::rc::Rc;

use nsh_core::desktop::WindowKind;
use nsh_core::element::desktop::{
    WindowRef, current_window, on_reopen, window as desktop_window,
};
use nsh_core::prelude::*;

use crate::state::{AppStore, provide_store};

/// Reverse-DNS application identifier aligned with `nsh.json`.
pub const APP_ID: &str = "com.eazytier.eazytier";

/// NSH native module registration (`nsh.json` `"rust": "."`).
#[native_module("easytier-gui/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// Loads the bundled NSH Grass-Green v3 `design/theme.json` design tokens for standalone and test runners.
pub fn app_tokens() -> Tokens {
    ui::theme::grass_tokens()
}

/// Mounts the full adaptive EasyTier application root with a fresh [`AppStore`].
pub fn root_app() -> View {
    root_app_with_store(AppStore::new())
}

/// Mounts the full adaptive EasyTier application root bound to a caller-provided [`AppStore`].
pub fn root_app_with_store(store: AppStore) -> View {
    provide_store(store);
    store.start_telemetry_loop();
    store.start_app_update_background_tasks();

    let main_window_ref: Stored<Option<WindowRef>> = stored(None);
    let show_main: Rc<dyn Fn()> = Rc::new(move || {
        if !store.main_window_open.get_untracked() {
            store.open_main_window();
        } else if let Some(win) = main_window_ref.with(|w| w.clone()) {
            win.focus();
        }
    });

    // Global mobile/system back-gesture handler (Android / HarmonyOS predictive back).
    on_back_press(move || store.handle_back_press());

    // Incoming deep-link (`easytier://`), opened `.toml`/`.json` files, and OS shared text listeners.
    {
        let show_url = show_main.clone();
        store.spawn_app(async move {
            loop {
                let url = next_url_scheme_open().await;
                show_url();
                store.handle_incoming_url(url);
            }
        });

        let show_files = show_main.clone();
        store.spawn_app(async move {
            loop {
                let paths = next_open_files().await;
                if !paths.is_empty() {
                    show_files();
                    for path in paths {
                        store.handle_incoming_file(path.to_string_lossy().into_owned());
                    }
                }
            }
        });

        let show_text = show_main.clone();
        store.spawn_app(async move {
            loop {
                let shared = next_open_text().await;
                show_text();
                store.handle_incoming_text(shared.text);
            }
        });
    }

    // Desktop & HarmonyOS 2-in-1 window reopen, menu bar, close-to-tray, and system tray.
    if os().is_desktop() {
        let reopen = show_main.clone();
        on_reopen(move || reopen());
        platform::desktop::install_desktop_menu_and_tray(store, show_main);
    }

    let main_win = desktop_window()
        .id("main")
        .kind(WindowKind::Normal)
        .default_size(size(px(1360.0), px(840.0)))
        .restore_bounds(true)
        .title(move || store.t("app.name").to_string())
        .attributes(platform::desktop::main_window_attributes())
        .open(store.main_window_open)
        .on_open_change(move |e| {
            if !e.open {
                main_window_ref.with(|w| *w = None);
                store.close_main_window();
            }
        })
        .content(move || {
            main_window_ref.with(|w| *w = Some(current_window()));
            if os().is_desktop() {
                platform::desktop::attach_window_close_handler(store);
            }
            shell::device_shell(store)
        });

    // Outer wrapper has no visual paint so HarmonyOS hosts `"main"` directly inside EntryAbility
    // while Desktop also mounts the dedicated `760×560pt` macOS Preferences child window (`id = "settings"`).
    view()
        .flex_1()
        .w_full()
        .h_full()
        .child(main_win)
        .child(when(
            move || os().is_desktop(),
            move || shell::desktop::settings_window(store),
        ))
}

/// NSH root component named by `nsh.json` (`"root": "App"`).
#[component]
pub fn App() -> impl IntoElement {
    root_app()
}
