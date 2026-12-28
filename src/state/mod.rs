//! Reactive application state (`AppStore`), live telemetry/probe orchestration, and `zh-CN` / `en-US` i18n.

pub mod i18n;
pub mod store;
pub mod telemetry;
#[cfg(all(
    feature = "update",
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )
))]
pub mod updater;

pub use store::{
    AppStore, DiagnosticsSubTab, EditorTab, ImportTab, ModalKind, MyPublicIpResult, NavTab,
    NewImportTab, PeerFilter, PeersSubTab, PhoneEditorPage, PhoneRoute, PreflightProbeItem,
    SettingsCategory, ShareTab, ToastItem, ToastKind, provide_store, use_store,
};
#[cfg(all(
    feature = "update",
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )
))]
pub use updater::{AppUpdateInfo, AppUpdateState, RelaunchStrategy, UpdateAction};
