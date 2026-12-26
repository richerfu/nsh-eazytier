//! Reactive application state (`AppStore`), live telemetry/probe orchestration, and `zh-CN` / `en-US` i18n.

pub mod i18n;
pub mod store;
pub mod telemetry;

pub use store::{
    AppStore, DiagnosticsSubTab, EditorTab, ImportTab, ModalKind, MyPublicIpResult, NavTab,
    NewImportTab, PeerFilter, PeersSubTab, PhoneEditorPage, PhoneRoute, PreflightProbeItem,
    SettingsCategory, ShareTab, ToastItem, ToastKind, provide_store, use_store,
};
