//! Reactive `AppStore` (`#[derive(Clone, Copy)]`) modeled directly on `nsh-music/src/state/store.rs`.
//!
//! Coordinates `easytier-gui-core` (`ProfileStorage`, `EngineManager`, `probes`, `toml_codec`,
//! `share_codec`) with `crate::platform` (`PlatformBridge`, `SingleTunGuard`, `NetworkChangeWatchdog`)
//! via fine-grained `nsh_core::Signal`s so UI components re-render only affected subtrees.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use easytier_gui_core::{
    AppSettings, ConnectionState, DnsProbeResult, EngineDriverKind, EngineManager,
    HealthState, HttpProbeResult, ImportedPayload, Language, LocalSubnetCandidate, LogEntry,
    LogLevel, LogSource, LogStore, NetworkConfig, PersistedAppState, ProfileStorage,
    RunningInstanceInfo, ServiceOp, ServiceStatus, ShareArtifacts, ShareOptions,
    StoredProfileMeta, StructuredError, StunProbeResult, TcpProbeResult, ThemeMode,
    TrafficRingBuffer, TrafficSample, ValidationReport, VpnPortalClientConfig,
    VpnPortalClientPatch, VpnPortalPatchAction, allocate_next_wg_client_ip, build_share_artifacts,
    detect_local_subnets, generate_toml, generate_x25519_keypair, merge_toml, parse_toml,
    probe_dns, probe_http, probe_stun_udp, probe_tcp, smart_import_text,
};
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::platform::{
    LiveStatusSnapshot, NetworkChangeWatchdog, OrphanRecoveryStatus, PlatformBridge,
    PlatformCapabilities, SingleTunGuard, TargetPlatform, WatchdogAction,
    create_platform_bridge_with_dir, detect_target_platform,
};
use crate::state::i18n::translate;
use crate::state::telemetry::{apply_stale_heartbeat_guard, shared_tokio_runtime};

// ============================================================================
// Navigation, Filter, Modal & Toast Enums
// ============================================================================

/// 4 top-level primary navigation destinations across Desktop, Tablet, and Phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NavTab {
    #[default]
    Networks,
    Peers,
    Diagnostics,
    Settings,
}

/// 4 sub-tabs inside `Peers & Routes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PeersSubTab {
    #[default]
    Peers,
    Routes,
    VpnPortal,
    Connectors,
}

/// 3 sub-tabs inside `Diagnostics & Logs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DiagnosticsSubTab {
    #[default]
    Events,
    Logs,
    Tools,
}

/// 5 horizontal tabs inside the Desktop / Tablet Configuration Editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EditorTab {
    #[default]
    Basic,
    Routing,
    Transport,
    ForwardsAcl,
    Toml,
}

/// Grouped drill-down pages inside the Mobile-Native Phone Configuration Editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PhoneEditorPage {
    #[default]
    Root,
    Peers,
    Routing,
    Transport,
    ForwardsAcl,
    Toml,
}

/// Phone `NavStack` push/pop route entries (pushing any non-`Root` page hides bottom `TabBar`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum PhoneRoute {
    #[default]
    Root,
    ConnectionDetails(Uuid),
    PeerDetail {
        instance_id: Uuid,
        peer_id: u32,
    },
    Editor {
        instance_id: Uuid,
        page: PhoneEditorPage,
    },
    ConnectorsAcl(Uuid),
    SplitTunnel,
    About,
}

/// Quick filter chips on the Peers table/list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PeerFilter {
    #[default]
    All,
    P2p,
    Relay,
    Server,
    HighLoss,
}

/// Sub-tabs inside the New / Import modal/sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImportTab {
    #[default]
    QuickCreate,
    PublicNodes,
    Clipboard,
    TempCredential,
    ConfigServer,
}

/// v3 Quick-Start direct-routing entry enum for New / Import modal & sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NewImportTab {
    #[default]
    Blank,
    SharedNodes,
    ClipboardOrFile,
    TempCredential,
    ConfigServer,
}

impl From<NewImportTab> for ImportTab {
    fn from(tab: NewImportTab) -> Self {
        match tab {
            NewImportTab::Blank => Self::QuickCreate,
            NewImportTab::SharedNodes => Self::PublicNodes,
            NewImportTab::ClipboardOrFile => Self::Clipboard,
            NewImportTab::TempCredential => Self::TempCredential,
            NewImportTab::ConfigServer => Self::ConfigServer,
        }
    }
}

impl From<ImportTab> for NewImportTab {
    fn from(tab: ImportTab) -> Self {
        match tab {
            ImportTab::QuickCreate => Self::Blank,
            ImportTab::PublicNodes => Self::SharedNodes,
            ImportTab::Clipboard => Self::ClipboardOrFile,
            ImportTab::TempCredential => Self::TempCredential,
            ImportTab::ConfigServer => Self::ConfigServer,
        }
    }
}

/// 4 categories in the dedicated Desktop macOS Preferences window (`760×560pt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsCategory {
    #[default]
    General,
    Engine,
    Privacy,
    About,
}

impl SettingsCategory {
    pub const ALL: [Self; 4] = [Self::General, Self::Engine, Self::Privacy, Self::About];

    pub const fn title_key(self) -> &'static str {
        match self {
            Self::General => "settings.cat.general",
            Self::Engine => "settings.cat.engine",
            Self::Privacy => "settings.cat.privacy",
            Self::About => "settings.cat.about",
        }
    }
}

/// Single peer reachability result produced by Idle Pre-flight testing (`run_preflight_test`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreflightProbeItem {
    pub uri: String,
    pub ok: bool,
    pub latency_ms: Option<u32>,
    pub detail: String,
}

/// Result of querying the device's public external IP (`etohos`-parity Network Tools card).
#[derive(Debug, Clone, PartialEq)]
pub struct MyPublicIpResult {
    pub ip: Option<String>,
    pub source: String,
    pub rtt_ms: Option<f64>,
    pub error: Option<String>,
}

/// Export format tabs inside the Share modal/sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ShareTab {
    #[default]
    Qr,
    Uri,
    Toml,
    Cli,
}

/// Active overlay / dialog / bottom sheet across all 3 device shells.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ModalKind {
    #[default]
    None,
    NewImport {
        tab: ImportTab,
    },
    Share {
        instance_id: Uuid,
        tab: ShareTab,
        options: ShareOptions,
    },
    AddWgClient {
        instance_id: Uuid,
    },
    WgClientQr {
        instance_id: Uuid,
        client_name: String,
    },
    SwitchConfirm {
        from_id: Uuid,
        to_id: Uuid,
    },
    DeleteConfirm {
        instance_id: Uuid,
    },
    RenameProfile {
        id: Uuid,
    },
    SaveWhileRunning {
        instance_id: Uuid,
    },
    DiscardDraftConfirm,
    PhoneNetActions {
        instance_id: Uuid,
    },
    ServiceInstall,
    DesktopPrivilegePrompt {
        instance_id: Uuid,
    },
    OrphanRecovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    pub id: u64,
    pub key: String,
    pub kind: ToastKind,
    pub message: String,
}

// ============================================================================
// Internal Non-Signal Services Bundle
// ============================================================================

struct StoreServices {
    storage: ProfileStorage,
    engine: Arc<EngineManager>,
    platform: Arc<dyn PlatformBridge>,
    single_tun: Arc<SingleTunGuard>,
    watchdog: Mutex<NetworkChangeWatchdog>,
    log_store: Mutex<LogStore>,
    next_toast_id: Mutex<u64>,
    telemetry_started: Mutex<bool>,
}

// ============================================================================
// Reactive AppStore (Copy handle over fine-grained Signals)
// ============================================================================

/// Central reactive application store (`Copy` handle shared via `provide_store` / `use_store`).
#[derive(Clone, Copy)]
pub struct AppStore {
    services: Stored<Arc<StoreServices>>,
    root_owner: Owner,
    pub target_platform: TargetPlatform,
    pub platform_caps: PlatformCapabilities,

    // Navigation & Window Chrome
    pub main_window_open: Signal<bool>,
    pub desktop_settings_open: Signal<bool>,
    pub settings_category: Signal<SettingsCategory>,
    pub active_tab: Signal<NavTab>,
    pub peers_sub_tab: Signal<PeersSubTab>,
    pub diag_sub_tab: Signal<DiagnosticsSubTab>,
    pub editor_open: Signal<bool>,
    pub editor_tab: Signal<EditorTab>,
    pub phone_stack: Signal<Vec<PhoneRoute>>,
    pub sidebar_collapsed: Signal<bool>,
    pub inspector_peer_id: Signal<Option<u32>>,
    pub hero_details_expanded: Signal<bool>,

    // Profiles & Live Engine Telemetry
    pub profiles: Signal<Vec<NetworkConfig>>,
    pub selected_id: Signal<Option<Uuid>>,
    pub runtime_states: Signal<HashMap<Uuid, ConnectionState>>,
    pub runtime_infos: Signal<HashMap<Uuid, RunningInstanceInfo>>,
    pub traffic_history: Signal<HashMap<Uuid, TrafficRingBuffer>>,
    pub driver_kind: Signal<EngineDriverKind>,
    pub service_status: Signal<ServiceStatus>,
    pub web_client_connected: Signal<bool>,
    pub orphan_recovery: Signal<OrphanRecoveryStatus>,
    pub anti_peep_active: Signal<bool>,

    // Configuration Editor Draft & Live Bidirectional TOML Sync
    pub editor_draft: Signal<Option<NetworkConfig>>,
    pub editor_toml_text: Signal<String>,
    pub editor_toml_error: Signal<Option<String>>,
    pub editor_dirty: Signal<bool>,
    pub editor_validation: Signal<ValidationReport>,
    pub editor_split_toml: Signal<bool>,
    pub editor_toml_split: Signal<bool>,
    pub pending_reconnect_ids: Signal<HashSet<Uuid>>,

    // Idle Pre-flight Bootstrap Peer Reachability Probes
    pub preflight_results: Signal<Vec<PreflightProbeItem>>,
    pub preflight_running: Signal<bool>,

    // Peers, Logs, Events & Network Diagnostic Probes
    pub peer_search: Signal<String>,
    pub peer_filter: Signal<PeerFilter>,
    pub log_entries: Signal<Vec<LogEntry>>,
    pub log_search: Signal<String>,
    pub log_levels: Signal<Vec<LogLevel>>,
    pub log_source: Signal<Option<LogSource>>,
    pub log_paused: Signal<bool>,
    pub log_instance_filter: Signal<Option<Uuid>>,
    pub expanded_event_ids: Signal<HashSet<u64>>,
    pub probe_busy: Signal<bool>,
    pub probe_tcp_result: Signal<Option<TcpProbeResult>>,
    pub probe_http_result: Signal<Option<HttpProbeResult>>,
    pub probe_dns_result: Signal<Option<DnsProbeResult>>,
    pub probe_stun_result: Signal<Option<StunProbeResult>>,
    pub my_public_ip_result: Signal<Option<MyPublicIpResult>>,
    pub local_subnets: Signal<Vec<LocalSubnetCandidate>>,
    pub clipboard_detected: Signal<Option<String>>,
    pub service_config_dir: Signal<String>,
    pub service_log_dir: Signal<String>,

    // Overlays, Command Palette, Hero Menu & Toasts
    pub active_modal: Signal<ModalKind>,
    pub command_open: Signal<bool>,
    pub command_query: Signal<String>,
    pub hero_menu_open: Signal<bool>,
    pub accent_citrus: Signal<bool>,
    pub toasts: Signal<Vec<ToastItem>>,

    // Settings
    pub settings: Signal<AppSettings>,
}

/// Provides `store` in NSH reactive context for descendant shells and pages.
pub fn provide_store(store: AppStore) {
    provide_context(store);
}

/// Retrieves the nearest [`AppStore`] from NSH reactive context.
pub fn use_store() -> AppStore {
    use_context::<AppStore>().expect("AppStore must be provided via provide_store")
}

/// Returns `true` only for deterministic unit/headless UI E2E tests or when the user explicitly
/// requests `EASYTIER_GUI_DRIVER=simulated`. All production Desktop, iOS, Android, and HarmonyOS
/// runs default to the real in-process upstream EasyTier `v2.7.2` [`EmbeddedEasyTierDriver`].
fn should_use_simulated_driver() -> bool {
    if let Ok(mode) = std::env::var("EASYTIER_GUI_DRIVER") {
        return matches!(
            mode.trim().to_ascii_lowercase().as_str(),
            "sim" | "simulated" | "preview"
        );
    }
    if cfg!(test) {
        return true;
    }
    #[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
    if let Ok(exe) = std::env::current_exe()
        && let Some(stem) = exe.file_stem().and_then(|s| s.to_str())
        && (stem == "app_flows" || stem.starts_with("app_flows-"))
    {
        return true;
    }
    false
}

impl AppStore {
    /// Creates a live [`AppStore`] backed by the OS default app data directory.
    pub fn new() -> Self {
        Self::with_storage(ProfileStorage::default_app_dir())
    }

    /// Creates a test/isolated [`AppStore`] backed by a custom [`ProfileStorage`].
    pub fn with_storage(storage: ProfileStorage) -> Self {
        let target_platform = detect_target_platform();
        let platform_caps = PlatformCapabilities::for_platform(target_platform);
        let platform_bridge = create_platform_bridge_with_dir(
            target_platform,
            Some(storage.base_dir().to_path_buf()),
        );
        let (default_cfg_dir, default_log_dir) = load_service_dirs(&storage);

        let persisted = storage.load_state().unwrap_or_default();
        let mut loaded_profiles = storage.load_profiles(&persisted).unwrap_or_default();
        if loaded_profiles.is_empty() {
            loaded_profiles = ProfileStorage::seed_sample_profiles();
            for p in &loaded_profiles {
                let _ = storage.save_profile(p);
            }
        }

        let initial_selected = persisted
            .selected_instance_id
            .filter(|id| loaded_profiles.iter().any(|p| p.instance_id == *id))
            .or_else(|| loaded_profiles.first().map(|p| p.instance_id));

        let log_store = if platform_caps.low_memory_ext_budget_mb.is_some() {
            LogStore::new_low_memory()
        } else {
            LogStore::default()
        };

        let runtime_dir = storage.base_dir().join("runtime");
        let engine = Arc::new(if should_use_simulated_driver() {
            EngineManager::simulated()
        } else if platform_caps.is_single_tunnel() {
            EngineManager::auto_mobile(runtime_dir, persisted.settings.rpc_portal.clone())
        } else {
            EngineManager::auto_desktop(
                persisted.settings.easytier_bin_path.as_deref(),
                runtime_dir,
                persisted.settings.rpc_portal.clone(),
            )
        });
        let driver_kind_val = engine.driver_kind();
        let orphan_status = platform_bridge.check_orphan_recovery();

        let single_tun = Arc::new(SingleTunGuard::new(platform_caps.is_single_tunnel()));
        let services = Arc::new(StoreServices {
            storage,
            engine,
            platform: platform_bridge,
            single_tun,
            watchdog: Mutex::new(NetworkChangeWatchdog::default()),
            log_store: Mutex::new(log_store),
            next_toast_id: Mutex::new(1),
            telemetry_started: Mutex::new(false),
        });

        let mut initial_states = HashMap::new();
        for p in &loaded_profiles {
            initial_states.insert(p.instance_id, ConnectionState::Disconnected);
        }

        let toml_split = signal(false);

        let store = Self {
            services: stored(services),
            root_owner: Owner::current(),
            target_platform,
            platform_caps,
            main_window_open: signal(true),
            desktop_settings_open: signal(false),
            settings_category: signal(SettingsCategory::General),
            active_tab: signal(NavTab::Networks),
            peers_sub_tab: signal(PeersSubTab::Peers),
            diag_sub_tab: signal(DiagnosticsSubTab::Events),
            editor_open: signal(false),
            editor_tab: signal(EditorTab::Basic),
            phone_stack: signal(vec![PhoneRoute::Root]),
            sidebar_collapsed: signal(false),
            inspector_peer_id: signal(None),
            hero_details_expanded: signal(false),
            profiles: signal(loaded_profiles),
            selected_id: signal(initial_selected),
            runtime_states: signal(initial_states),
            runtime_infos: signal(HashMap::new()),
            traffic_history: signal(HashMap::new()),
            driver_kind: signal(driver_kind_val),
            service_status: signal(ServiceStatus::NotInstalled),
            web_client_connected: signal(false),
            orphan_recovery: signal(orphan_status),
            anti_peep_active: signal(false),
            editor_draft: signal(None),
            editor_toml_text: signal(String::new()),
            editor_toml_error: signal(None),
            editor_dirty: signal(false),
            editor_validation: signal(ValidationReport::default()),
            editor_split_toml: toml_split,
            editor_toml_split: toml_split,
            pending_reconnect_ids: signal(HashSet::new()),
            preflight_results: signal(Vec::new()),
            preflight_running: signal(false),
            peer_search: signal(String::new()),
            peer_filter: signal(PeerFilter::All),
            log_entries: signal(Vec::new()),
            log_search: signal(String::new()),
            log_levels: signal(LogLevel::ALL_ACTIVE.to_vec()),
            log_source: signal(None),
            log_paused: signal(false),
            log_instance_filter: signal(None),
            expanded_event_ids: signal(HashSet::new()),
            probe_busy: signal(false),
            probe_tcp_result: signal(None),
            probe_http_result: signal(None),
            probe_dns_result: signal(None),
            probe_stun_result: signal(None),
            my_public_ip_result: signal(None),
            local_subnets: signal(detect_local_subnets()),
            clipboard_detected: signal(None),
            service_config_dir: signal(default_cfg_dir),
            service_log_dir: signal(default_log_dir),
            active_modal: signal(ModalKind::None),
            command_open: signal(false),
            command_query: signal(String::new()),
            hero_menu_open: signal(false),
            // v3 default: NSH Grass-Green (`#c6ef6a` / `#c4ec6a`)
            accent_citrus: signal(true),
            toasts: signal(Vec::new()),
            settings: signal(persisted.settings),
        };

        store.apply_theme_preference();
        store
    }

    // ------------------------------------------------------------------------
    // Accessors & Helpers
    // ------------------------------------------------------------------------

    fn svc(&self) -> Arc<StoreServices> {
        self.services.with(|s| s.clone())
    }

    /// Spawns an async task under the application root [`Owner`] so re-rendering a local
    /// `dynamic(...)` subtree (e.g. toggling `MasterSwitch` on the Hero card) never cancels
    /// in-flight connection, disconnect, probe, or file-dialog futures.
    pub fn spawn_app(&self, future: impl std::future::Future<Output = ()> + 'static) {
        self.root_owner.run(|| {
            spawn(future);
        });
    }

    pub fn platform_caps(&self) -> PlatformCapabilities {
        self.platform_caps
    }

    pub fn target_platform(&self) -> TargetPlatform {
        self.target_platform
    }

    pub fn language(&self) -> Language {
        self.settings.get().language
    }

    pub fn t(&self, key: &str) -> &'static str {
        translate(self.settings.get().language, key)
    }

    pub fn t_untracked(&self, key: &str) -> &'static str {
        translate(self.settings.get_untracked().language, key)
    }

    pub fn is_privacy_masked(&self) -> bool {
        self.settings.get().privacy_vault || self.anti_peep_active.get()
    }

    pub fn selected_profile(&self) -> Option<NetworkConfig> {
        let id = self.selected_id.get()?;
        self.profiles
            .get()
            .into_iter()
            .find(|p| p.instance_id == id)
    }

    pub fn profile_by_id(&self, id: Uuid) -> Option<NetworkConfig> {
        self.profiles
            .get_untracked()
            .into_iter()
            .find(|p| p.instance_id == id)
    }

    pub fn connection_state(&self, id: Uuid) -> ConnectionState {
        self.runtime_states
            .get()
            .get(&id)
            .cloned()
            .unwrap_or(ConnectionState::Disconnected)
    }

    pub fn connection_state_untracked(&self, id: Uuid) -> ConnectionState {
        self.runtime_states
            .get_untracked()
            .get(&id)
            .cloned()
            .unwrap_or(ConnectionState::Disconnected)
    }

    pub fn running_info(&self, id: Uuid) -> Option<RunningInstanceInfo> {
        self.runtime_infos.get().get(&id).cloned()
    }

    pub fn active_connection_count(&self) -> usize {
        self.runtime_states
            .get_untracked()
            .values()
            .filter(|s| s.is_connected())
            .count()
    }

    pub fn has_any_error(&self) -> bool {
        self.runtime_states
            .get()
            .values()
            .any(|s| matches!(s, ConnectionState::Error(_)))
            || self
                .svc()
                .log_store
                .lock()
                .map(|s| s.has_errors())
                .unwrap_or(false)
    }

    pub fn list_installed_apps(&self) -> Vec<(String, String)> {
        self.svc().platform.list_installed_apps()
    }

    // ------------------------------------------------------------------------
    // Window & Navigation Actions
    // ------------------------------------------------------------------------

    pub fn open_main_window(&self) {
        self.main_window_open.set(true);
    }

    pub fn close_main_window(&self) {
        self.main_window_open.set(false);
    }

    /// Opens the dedicated Desktop macOS Preferences child window / floating modal (`760×560pt`).
    pub fn open_desktop_settings(&self) {
        self.hero_menu_open.set(false);
        self.command_open.set(false);
        self.desktop_settings_open.set(true);
    }

    /// Closes the dedicated Desktop Preferences window and returns focus cleanly to the main window.
    pub fn close_desktop_settings(&self) {
        self.desktop_settings_open.set(false);
    }

    /// Opens the dedicated Desktop Preferences window directly to a specific category.
    pub fn open_desktop_settings_category(&self, cat: SettingsCategory) {
        batch(|| {
            self.settings_category.set(cat);
            self.hero_menu_open.set(false);
            self.command_open.set(false);
            self.desktop_settings_open.set(true);
        });
    }

    pub fn navigate_tab(&self, tab: NavTab) {
        if self.editor_open.get_untracked() && self.editor_dirty.get_untracked() {
            self.active_modal.set(ModalKind::DiscardDraftConfirm);
            return;
        }
        batch(|| {
            self.editor_open.set(false);
            self.active_tab.set(tab);
            self.hero_menu_open.set(false);
            self.phone_stack.set(vec![PhoneRoute::Root]);
        });
    }

    pub fn select_profile(&self, id: Uuid) {
        if self.selected_id.get_untracked() == Some(id) {
            return;
        }
        batch(|| {
            self.selected_id.set(Some(id));
            self.inspector_peer_id.set(None);
            self.hero_menu_open.set(false);
            self.preflight_results.set(Vec::new());
            self.preflight_running.set(false);
        });
        self.persist_state();
    }

    /// Handles row selection on Phone / HarmonyOS Single-TUN `My Networks` radio list:
    /// - Idle: immediately selects the profile for Hero preview (does not auto-dial).
    /// - Active (another network running): triggers smooth switch (`SwitchConfirm` if high-impact).
    pub fn select_or_switch_single_tunnel(&self, target_id: Uuid) {
        let current_active = self
            .runtime_states
            .get_untracked()
            .iter()
            .find(|(_, st)| st.is_connected())
            .map(|(id, _)| *id);

        self.select_profile(target_id);
        let Some(from_id) = current_active else {
            return;
        };
        if from_id == target_id {
            return;
        }
        let high_impact = self
            .profile_by_id(from_id)
            .map(|p| p.has_high_impact_services())
            .unwrap_or(false);
        if high_impact {
            self.active_modal
                .set(ModalKind::SwitchConfirm { from_id, to_id: target_id });
        } else {
            self.perform_tunnel_switch(from_id, target_id);
        }
    }

    pub fn push_phone_route(&self, route: PhoneRoute) {
        self.phone_stack.update(|stack| {
            if stack.is_empty() {
                stack.push(PhoneRoute::Root);
            }
            stack.push(route);
        });
    }

    pub fn pop_phone_route(&self) -> bool {
        let current = self.phone_stack.get_untracked();
        if current.len() <= 1 {
            return false;
        }
        if matches!(current.last(), Some(PhoneRoute::Editor { page: PhoneEditorPage::Root, .. }))
            && self.editor_dirty.get_untracked()
        {
            self.active_modal.set(ModalKind::DiscardDraftConfirm);
            return true;
        }
        self.phone_stack.update(|stack| {
            if stack.len() > 1 {
                stack.pop();
            }
        });
        if !matches!(self.phone_stack.get_untracked().last(), Some(PhoneRoute::Editor { .. })) {
            self.editor_open.set(false);
        }
        true
    }

    /// Global back-gesture / Escape handler consuming overlays -> Phone NavStack -> false.
    pub fn handle_back_press(&self) -> bool {
        if self.active_modal.get_untracked() != ModalKind::None {
            self.active_modal.set(ModalKind::None);
            return true;
        }
        if self.command_open.get_untracked() {
            self.command_open.set(false);
            return true;
        }
        if self.desktop_settings_open.get_untracked() {
            self.desktop_settings_open.set(false);
            return true;
        }
        if self.hero_menu_open.get_untracked() {
            self.hero_menu_open.set(false);
            return true;
        }
        if self.pop_phone_route() {
            return true;
        }
        if self.editor_open.get_untracked() {
            self.request_close_editor();
            return true;
        }
        false
    }

    // ------------------------------------------------------------------------
    // Connection State Machine (Honest Async Transitions — ZERO 0ms Snap!)
    // ------------------------------------------------------------------------

    /// Toggles a network's connection state (driven by Hero Top-Right `MasterSwitch`,
    /// Sidebar play/stop icon, Tray, or `Cmd/Ctrl+Enter`).
    pub fn toggle_network(&self, id: Uuid) {
        let state = self.connection_state_untracked(id);
        if state.is_busy() {
            return;
        }
        if state.is_connected() {
            self.disconnect_network(id);
        } else {
            self.connect_network(id);
        }
    }

    /// Starts a network through honest async `Authorizing` -> `Connecting` -> `Connected`.
    pub fn connect_network(&self, id: Uuid) {
        let Some(cfg) = self.profile_by_id(id) else {
            return;
        };
        if cfg.flags.enable_tun
            && !matches!(self.orphan_recovery.get_untracked(), OrphanRecoveryStatus::Clean)
        {
            self.active_modal.set(ModalKind::OrphanRecovery);
            return;
        }

        // Single-TUN enforcement: if another instance is active, switch serially (or confirm).
        if self.platform_caps.is_single_tunnel() {
            let other_active = self
                .runtime_states
                .get_untracked()
                .iter()
                .find(|(oid, st)| **oid != id && st.is_active_or_transitioning())
                .map(|(oid, _)| *oid);
            if let Some(from_id) = other_active {
                let high_impact = self
                    .profile_by_id(from_id)
                    .map(|p| p.has_high_impact_services())
                    .unwrap_or(false);
                if high_impact {
                    self.active_modal
                        .set(ModalKind::SwitchConfirm { from_id, to_id: id });
                } else {
                    self.perform_tunnel_switch(from_id, id);
                }
                return;
            }
        }

        // Pre-flight validation (allows `${ENV}` read-only profiles to connect!).
        let report = cfg.validate(self.target_platform.os_hint());
        if !report.is_valid() {
            let first = report.issues.first().map(|i| i.message_zh.clone()).unwrap_or_default();
            self.set_instance_state(
                id,
                ConnectionState::Error(StructuredError::new(
                    "CONFIG_INVALID",
                    format!("Invalid configuration: {first}"),
                    format!("配置校验未通过：{first}"),
                )),
            );
            self.show_toast("connect-invalid", ToastKind::Error, format!("配置无效：{first}"));
            return;
        }

        let store = *self;
        let svc = self.svc();
        let attempt = svc.single_tun.begin_attempt(id);
        let gen_id = attempt.generation;
        let toml_text = cfg
            .raw_toml_source
            .clone()
            .unwrap_or_else(|| generate_toml(&cfg, false));
        let split_policy = self.settings.get_untracked().split_tunnel;
        let needs_os_auth = cfg.flags.enable_tun && !self.platform_caps.supports_service_mode;

        self.set_instance_state(
            id,
            if needs_os_auth {
                ConnectionState::Authorizing
            } else {
                ConnectionState::Connecting
            },
        );
        self.pending_reconnect_ids.update(|set| {
            set.remove(&id);
        });
        if try_os().is_some() {
            haptic(Haptic::Impact(HapticImpact::Light));
        }

        self.spawn_app(async move {
            if needs_os_auth {
                if let Err(err) = svc.platform.begin_vpn_auth(&attempt, &toml_text, &split_policy) {
                    if svc.single_tun.is_current(gen_id) {
                        store.set_instance_state(
                            id,
                            ConnectionState::Error(StructuredError::new(
                                "VPN_AUTH_FAILED",
                                err.clone(),
                                format!("系统 VPN 授权失败：{err}"),
                            )),
                        );
                    }
                    return;
                }
                // Honest async authorization window before entering Connecting.
                timer(Duration::from_millis(240)).await;
                if !svc.single_tun.is_current(gen_id) {
                    return;
                }
                store.set_instance_state(id, ConnectionState::Connecting);
            }

            // Honest async handshake duration (`~480ms` in preview, real wait on live driver).
            let driver = svc.engine.driver();
            let cfg_clone = cfg.clone();
            let toml_clone = toml_text.clone();
            let start_handle = shared_tokio_runtime().spawn(async move {
                let res = driver.start_instance(&cfg_clone, &toml_clone, None).await;
                if res.is_ok() {
                    let info = driver.collect_info(&[cfg_clone.instance_id]).await.ok();
                    (Ok(()), info)
                } else {
                    (res, None)
                }
            });

            // Minimum visible transition time so the UI never snaps in 0ms.
            timer(Duration::from_millis(480)).await;
            let joined = start_handle.await;

            if !svc.single_tun.is_current(gen_id) {
                // Cancelled mid-flight: ensure driver is stopped.
                let drv = svc.engine.driver();
                drop(shared_tokio_runtime().spawn(async move {
                    let _ = drv.stop_instance(id).await;
                }));
                return;
            }

            match joined {
                Ok((Ok(()), maybe_map)) => {
                    svc.single_tun.mark_connected(id, gen_id);
                    let mut final_state = ConnectionState::Connected {
                        health: HealthState::Healthy,
                    };
                    if let Some(mut map) = maybe_map
                        && let Some(info) = map.remove(&id)
                    {
                        final_state = info.state.clone();
                        store.ingest_instance_snapshot(id, info);
                    }
                    store.set_instance_state(id, final_state);
                    store.push_app_log(
                        LogLevel::Info,
                        Some(id),
                        format!("Connected network '{}'", cfg.label()),
                    );
                    store.sync_platform_live_status();
                    if try_os().is_some() {
                        haptic(Haptic::Notification(HapticNotification::Success));
                    }
                }
                Ok((Err(err), _)) => {
                    store.set_instance_state(
                        id,
                        ConnectionState::Error(StructuredError::new(
                            "START_FAILED",
                            err.to_string(),
                            format!("启动失败：{err}"),
                        )),
                    );
                    store.push_app_log(LogLevel::Error, Some(id), format!("Start failed: {err}"));
                }
                Err(join_err) => {
                    store.set_instance_state(
                        id,
                        ConnectionState::Error(StructuredError::new(
                            "RUNTIME_PANIC",
                            join_err.to_string(),
                            format!("后台任务异常：{join_err}"),
                        )),
                    );
                }
            }
        });
    }

    /// Aborts an in-flight `Authorizing` or `Connecting` attempt immediately.
    pub fn cancel_connecting(&self, id: Uuid) {
        let state = self.connection_state_untracked(id);
        if !matches!(state, ConnectionState::Authorizing | ConnectionState::Connecting) {
            return;
        }
        let svc = self.svc();
        let gen_id = svc.single_tun.cancel_or_stop(id);
        let _ = svc.platform.cancel_or_stop_vpn(id, gen_id);
        self.set_instance_state(id, ConnectionState::Disconnected);
        self.show_toast(
            "connect-cancel",
            ToastKind::Info,
            self.t_untracked("toast.cancelled"),
        );
    }

    /// Disconnects a network through honest async `Disconnecting` (`~460ms`) -> `Disconnected`.
    pub fn disconnect_network(&self, id: Uuid) {
        let state = self.connection_state_untracked(id);
        if matches!(state, ConnectionState::Disconnected | ConnectionState::Disconnecting) {
            return;
        }
        let store = *self;
        let svc = self.svc();
        let gen_id = svc.single_tun.cancel_or_stop(id);
        self.set_instance_state(id, ConnectionState::Disconnecting);
        let _ = svc.platform.cancel_or_stop_vpn(id, gen_id);

        self.spawn_app(async move {
            let driver = svc.engine.driver();
            let stop_handle = shared_tokio_runtime().spawn(async move {
                driver.stop_instance(id).await
            });
            // Honest async disconnect duration (`~460ms`, zero 0ms snap).
            timer(Duration::from_millis(460)).await;
            let _ = stop_handle.await;

            batch(|| {
                store.set_instance_state(id, ConnectionState::Disconnected);
                store.runtime_infos.update(|map| {
                    map.remove(&id);
                });
                store.pending_reconnect_ids.update(|set| {
                    set.remove(&id);
                });
            });
            store.push_app_log(LogLevel::Info, Some(id), "Disconnected tunnel cleanly");
            store.sync_platform_live_status();
        });
    }

    /// Serializes `disconnecting(from_id) -> connecting(to_id)` for Single-TUN platforms.
    pub fn perform_tunnel_switch(&self, from_id: Uuid, to_id: Uuid) {
        self.active_modal.set(ModalKind::None);
        self.select_profile(to_id);
        let store = *self;
        let svc = self.svc();
        let gen_id = svc.single_tun.cancel_or_stop(from_id);
        self.set_instance_state(from_id, ConnectionState::Disconnecting);
        let _ = svc.platform.cancel_or_stop_vpn(from_id, gen_id);

        self.spawn_app(async move {
            let driver = svc.engine.driver();
            let _ = shared_tokio_runtime()
                .spawn(async move { driver.stop_instance(from_id).await })
                .await;
            timer(Duration::from_millis(380)).await;
            batch(|| {
                store.set_instance_state(from_id, ConnectionState::Disconnected);
                store.runtime_infos.update(|map| {
                    map.remove(&from_id);
                });
            });
            store.connect_network(to_id);
        });
    }

    /// Triggers TUN-preserving soft-reconnect (used on stale banner or physical Wi-Fi <-> 5G roam).
    pub fn soft_reconnect(&self, id: Uuid) {
        let Some(cfg) = self.profile_by_id(id) else {
            return;
        };
        let store = *self;
        let svc = self.svc();
        let toml_text = cfg
            .raw_toml_source
            .clone()
            .unwrap_or_else(|| generate_toml(&cfg, false));
        self.set_instance_state(
            id,
            ConnectionState::Connected {
                health: HealthState::Reconnecting,
            },
        );
        self.spawn_app(async move {
            let driver = svc.engine.driver();
            let cfg_clone = cfg.clone();
            let toml_clone = toml_text.clone();
            let res = shared_tokio_runtime()
                .spawn(async move {
                    let _ = driver.stop_instance(id).await;
                    driver.start_instance(&cfg_clone, &toml_clone, None).await
                })
                .await;
            timer(Duration::from_millis(500)).await;
            match res {
                Ok(Ok(())) => {
                    store.set_instance_state(
                        id,
                        ConnectionState::Connected {
                            health: HealthState::Healthy,
                        },
                    );
                    store.pending_reconnect_ids.update(|set| {
                        set.remove(&id);
                    });
                    store.show_toast(
                        "net-roam",
                        ToastKind::Success,
                        store.t_untracked("toast.roam_recovered"),
                    );
                }
                _ => {
                    store.set_instance_state(
                        id,
                        ConnectionState::Error(StructuredError::new(
                            "SOFT_RECONNECT_FAILED",
                            "Soft reconnect failed",
                            "切网软重连失败，请手动重试",
                        )),
                    );
                }
            }
        });
    }

    pub fn disconnect_all(&self) {
        let active_ids: Vec<Uuid> = self
            .runtime_states
            .get_untracked()
            .iter()
            .filter(|(_, s)| s.is_active_or_transitioning())
            .map(|(id, _)| *id)
            .collect();
        for id in active_ids {
            self.disconnect_network(id);
        }
    }

    /// Synchronous best-effort teardown invoked right before process exit (`on_quit_request`).
    pub fn disconnect_all_sync_best_effort(&self) {
        let active_ids: Vec<Uuid> = self
            .runtime_states
            .get_untracked()
            .iter()
            .filter(|(_, s)| s.is_active_or_transitioning())
            .map(|(id, _)| *id)
            .collect();
        let driver = self.svc().engine.driver();
        for id in active_ids {
            let drv = driver.clone();
            shared_tokio_runtime().block_on(async move {
                let _ = tokio::time::timeout(Duration::from_millis(150), drv.stop_instance(id)).await;
            });
        }
    }

    pub fn clear_orphan_recovery_fence(&self) {
        let _ = self.svc().platform.clear_orphan_fence();
        self.orphan_recovery.set(OrphanRecoveryStatus::Clean);
        self.active_modal.set(ModalKind::None);
        self.show_toast("orphan-clear", ToastKind::Success, "已清理残留会话状态");
    }

    fn set_instance_state(&self, id: Uuid, next: ConnectionState) {
        self.runtime_states.update(|map| {
            map.insert(id, next);
        });
    }

    fn ingest_instance_snapshot(&self, id: Uuid, mut info: RunningInstanceInfo) {
        apply_stale_heartbeat_guard(&mut info);
        let sample = TrafficSample {
            timestamp_ms: Utc::now().timestamp_millis(),
            rx_bps: info.rx_bps,
            tx_bps: info.tx_bps,
        };
        let state_snapshot = info.state.clone();
        batch(|| {
            self.runtime_states.update(|map| {
                if let Some(cur) = map.get(&id)
                    && cur.is_busy()
                {
                    return;
                }
                map.insert(id, state_snapshot);
            });
            self.runtime_infos.update(|map| {
                map.insert(id, info);
            });
            self.traffic_history.update(|map| {
                map.entry(id).or_default().push(sample);
            });
        });
    }

    // ------------------------------------------------------------------------
    // Background 1 Hz Telemetry Polling & Physical Network Watchdog
    // ------------------------------------------------------------------------

    /// Starts the 1 Hz telemetry loop + network bearer watchdog (idempotent).
    pub fn start_telemetry_loop(&self) {
        let svc = self.svc();
        {
            let Ok(mut started) = svc.telemetry_started.lock() else {
                return;
            };
            if *started {
                return;
            }
            *started = true;
        }

        let store = *self;

        // 1. Observe `nsh_core::network()` changes for 500ms-debounced soft-reconnect
        if try_os().is_some() {
            let svc_watch = svc.clone();
            effect(move || {
                let net = network();
                if !store.settings.get_untracked().harmony_network_watchdog {
                    return;
                }
                let action = svc_watch
                    .watchdog
                    .lock()
                    .map(|mut wd| wd.observe(net.kind))
                    .unwrap_or(WatchdogAction::Ignore);
                if let WatchdogAction::ScheduleSoftRestart { debounce_ms } = action {
                    let active_ids: Vec<Uuid> = store
                        .runtime_states
                        .get_untracked()
                        .iter()
                        .filter(|(_, s)| s.is_connected())
                        .map(|(id, _)| *id)
                        .collect();
                    if !active_ids.is_empty() {
                        store.spawn_app(async move {
                            timer(Duration::from_millis(debounce_ms)).await;
                            for id in active_ids {
                                if store.connection_state_untracked(id).is_connected() {
                                    store.soft_reconnect(id);
                                }
                            }
                        });
                    }
                }
            });

            // 2. Subscribe to HarmonyOS / Mobile host events (`antiPeep`, `vpnReady` w/ `tunFd`,
            //    `vpnError`, `qrScanResult`, and cross-platform `easytier.importConfig`).
            if self.target_platform.is_harmonyos() {
                let platform_ref = svc.platform.clone();
                crate::platform::harmonyos::HarmonyOsBridge::attach_host_listeners(
                    crate::platform::harmonyos::HarmonyHostCallbacks {
                        on_anti_peep: Box::new(move |active| {
                            store.anti_peep_active.set(active);
                        }),
                        on_vpn_ready: Box::new(move |maybe_id, maybe_gen, maybe_tun_fd| {
                            let _ = platform_ref.clear_orphan_fence();
                            store.orphan_recovery.set(OrphanRecoveryStatus::Clean);
                            store.handle_host_vpn_ready(
                                "HarmonyOS VpnExtensionAbility",
                                maybe_id,
                                maybe_gen,
                                maybe_tun_fd,
                            );
                        }),
                        on_vpn_error: Box::new(move |maybe_id, message| {
                            if let Some(id) = maybe_id {
                                store.set_instance_state(
                                    id,
                                    ConnectionState::Error(StructuredError::new(
                                        "OHOS_VPN_ERROR",
                                        message.clone(),
                                        format!("HarmonyOS VPN 异常：{message}"),
                                    )),
                                );
                            }
                            store.push_app_log(LogLevel::Error, maybe_id, message);
                        }),
                        on_qr_scan_result: Box::new(move |payload| {
                            store.handle_incoming_text(payload);
                        }),
                    },
                );
            } else if !self.target_platform.is_desktop_shell() {
                crate::platform::mobile::attach_mobile_host_listeners(
                    crate::platform::mobile::MobileHostCallbacks {
                        on_vpn_ready: Box::new(move |maybe_id, maybe_gen, maybe_tun_fd| {
                            store.handle_host_vpn_ready(
                                "Mobile VPN bridge",
                                maybe_id,
                                maybe_gen,
                                maybe_tun_fd,
                            );
                        }),
                        on_vpn_error: Box::new(move |maybe_id, message| {
                            if let Some(id) = maybe_id {
                                store.set_instance_state(
                                    id,
                                    ConnectionState::Error(StructuredError::new(
                                        "MOBILE_VPN_ERROR",
                                        message.clone(),
                                        format!("系统 VPN 异常：{message}"),
                                    )),
                                );
                            }
                            store.push_app_log(LogLevel::Error, maybe_id, message);
                        }),
                        on_qr_scan_result: Box::new(move |payload| {
                            store.handle_incoming_text(payload);
                        }),
                    },
                );
            }

            on_host_event("easytier.importConfig", move |val| {
                let force_connect = val
                    .get("autoconnect")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if let Some(raw) = val
                    .get("uri")
                    .or_else(|| val.get("toml"))
                    .or_else(|| val.get("text"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    store.import_and_maybe_connect_text(raw.to_string(), force_connect);
                }
            });

            // 2b. Proactively sniff clipboard whenever profile list becomes empty
            effect(move || {
                if store.profiles.with(|v| v.is_empty()) {
                    store.sniff_clipboard_for_empty_state();
                } else if store.clipboard_detected.get_untracked().is_some() {
                    store.clipboard_detected.set(None);
                }
            });
        }

        // 2c. Process optional E2E / CLI / environment startup profile & auto-connect hooks.
        self.check_startup_autoconnect_hooks();

        // 3. 1 Hz telemetry sampler, 15s Pending-Promise auth deadline guard & log drainer
        self.spawn_app(async move {
            loop {
                timer(Duration::from_secs(1)).await;

                // Enforce HarmonyOS/iOS 15s first-use VPN authorization Pending-Promise deadline
                if let Some((auth_id, auth_gen)) = svc.single_tun.timed_out_auth_instance()
                    && matches!(
                        store.connection_state_untracked(auth_id),
                        ConnectionState::Authorizing
                    )
                {
                    let next_gen = svc.single_tun.cancel_or_stop(auth_id);
                    let _ = svc.platform.cancel_or_stop_vpn(auth_id, next_gen);
                    store.set_instance_state(
                        auth_id,
                        ConnectionState::Error(StructuredError::new(
                            "VPN_AUTH_TIMEOUT",
                            format!("System VPN authorization timed out (gen {auth_gen})"),
                            "系统 VPN 授权等待超过 15 秒，请重新点击连接并在系统弹窗中允许。",
                        )),
                    );
                    store.push_app_log(
                        LogLevel::Warn,
                        Some(auth_id),
                        "VPN authorization Pending-Promise timed out after 15s",
                    );
                }

                let active_ids: Vec<Uuid> = store
                    .runtime_states
                    .get_untracked()
                    .iter()
                    .filter(|(_, st)| st.is_connected())
                    .map(|(id, _)| *id)
                    .collect();

                if !active_ids.is_empty() {
                    let driver = svc.engine.driver();
                    let ids_clone = active_ids.clone();
                    if let Ok(Ok(map)) = shared_tokio_runtime()
                        .spawn(async move { driver.collect_info(&ids_clone).await })
                        .await
                    {
                        for (id, info) in map {
                            store.ingest_instance_snapshot(id, info);
                        }
                    }
                    store.sync_platform_live_status();
                }

                // Drain core/tunnel logs into unified LogStore
                let drained = svc.engine.sync_driver_logs();
                if !drained.is_empty()
                    && !store.log_paused.get_untracked()
                    && let Ok(mut ls) = svc.log_store.lock()
                {
                    for e in drained {
                        ls.push(e.level, e.source, e.instance_id, e.message);
                    }
                    let all = ls.filter("", &[], None, None);
                    store.log_entries.set(all);
                }
            }
        });
    }

    fn sync_platform_live_status(&self) {
        let states = self.runtime_states.get_untracked();
        let infos = self.runtime_infos.get_untracked();
        let profiles = self.profiles.get_untracked();

        let active_ids: Vec<Uuid> = states
            .iter()
            .filter(|(_, st)| st.is_connected())
            .map(|(id, _)| *id)
            .collect();
        let primary_id = self
            .selected_id
            .get_untracked()
            .filter(|id| active_ids.contains(id))
            .or_else(|| active_ids.first().copied());
        let primary_name = primary_id.and_then(|pid| {
            profiles
                .iter()
                .find(|p| p.instance_id == pid)
                .map(|p| p.label().to_string())
        });
        let primary_info = primary_id.and_then(|pid| infos.get(&pid));
        let (rx_bps, tx_bps) = infos.values().fold((0u64, 0u64), |(rx, tx), info| {
            (rx + info.rx_bps, tx + info.tx_bps)
        });
        let degraded = primary_info
            .map(|i| {
                matches!(
                    i.state,
                    ConnectionState::Connected {
                        health: HealthState::Degraded { .. } | HealthState::Stale { .. }
                    }
                )
            })
            .unwrap_or(false);
        let reconnecting = primary_info
            .map(|i| {
                matches!(
                    i.state,
                    ConnectionState::Connected {
                        health: HealthState::Reconnecting
                    }
                )
            })
            .unwrap_or(false);

        self.svc().platform.sync_live_status(&LiveStatusSnapshot {
            active_count: active_ids.len(),
            primary_id,
            primary_name,
            virtual_ip: primary_info.and_then(|i| i.node_info.virtual_ipv4.clone()),
            rx_bps,
            tx_bps,
            degraded,
            reconnecting,
        });
    }

    // ------------------------------------------------------------------------
    // Configuration Editor (Draft-Before-Save + Bidirectional Live TOML Sync)
    // ------------------------------------------------------------------------

    pub fn open_editor(&self, id: Uuid, is_phone: bool) {
        let Some(cfg) = self.profile_by_id(id) else {
            return;
        };
        let toml_text = cfg
            .raw_toml_source
            .clone()
            .unwrap_or_else(|| generate_toml(&cfg, false));
        let validation = cfg.validate(self.target_platform.os_hint());
        batch(|| {
            self.selected_id.set(Some(id));
            self.editor_draft.set(Some(cfg));
            self.editor_toml_text.set(toml_text);
            self.editor_toml_error.set(None);
            self.editor_dirty.set(false);
            self.editor_validation.set(validation);
            self.editor_tab.set(EditorTab::Basic);
            self.editor_open.set(true);
            self.hero_menu_open.set(false);
            self.active_modal.set(ModalKind::None);
            if is_phone {
                self.push_phone_route(PhoneRoute::Editor {
                    instance_id: id,
                    page: PhoneEditorPage::Root,
                });
            }
        });
    }

    /// Mutates the in-memory `editor_draft` and live-syncs `editor_toml_text` + validation.
    /// Blocked cleanly for `${ENV}` read-only profiles (`ConfigPermission::is_read_only`).
    pub fn update_draft(&self, f: impl FnOnce(&mut NetworkConfig)) {
        let Some(mut draft) = self.editor_draft.get_untracked() else {
            return;
        };
        if draft.permission.is_read_only() {
            return;
        }
        f(&mut draft);
        let toml_text = if let Some(ref raw) = draft.raw_toml_source {
            merge_toml(raw, &draft)
        } else {
            generate_toml(&draft, false)
        };
        let validation = draft.validate(self.target_platform.os_hint());
        batch(|| {
            self.editor_draft.set(Some(draft));
            self.editor_toml_text.set(toml_text);
            self.editor_toml_error.set(None);
            self.editor_dirty.set(true);
            self.editor_validation.set(validation);
        });
    }

    /// Handles direct editing in the `TOML` source tab with reverse sync to form fields.
    pub fn update_editor_toml(&self, raw_toml: String) {
        if self
            .editor_draft
            .get_untracked()
            .is_some_and(|d| d.permission.is_read_only())
        {
            return;
        }
        self.editor_toml_text.set(raw_toml.clone());
        self.editor_dirty.set(true);
        match parse_toml(&raw_toml) {
            Ok((mut parsed, perm)) => {
                if let Some(prev) = self.editor_draft.get_untracked() {
                    parsed.instance_id = prev.instance_id;
                    parsed.display_name = prev.display_name;
                    parsed.pinned = prev.pinned;
                }
                parsed.permission = perm;
                parsed.raw_toml_source = Some(raw_toml);
                let validation = parsed.validate(self.target_platform.os_hint());
                batch(|| {
                    self.editor_draft.set(Some(parsed));
                    self.editor_toml_error.set(None);
                    self.editor_validation.set(validation);
                });
            }
            Err(err) => {
                self.editor_toml_error.set(Some(err.to_string()));
            }
        }
    }

    /// Requests saving the current editor draft (prompts if running, else saves directly).
    pub fn request_save_editor(&self) {
        if let Some(err) = self.editor_toml_error.get_untracked() {
            self.show_toast("toml-err", ToastKind::Error, format!("TOML 语法错误：{err}"));
            return;
        }
        let Some(draft) = self.editor_draft.get_untracked() else {
            return;
        };
        if draft.permission.is_read_only() {
            return;
        }
        let report = draft.validate(self.target_platform.os_hint());
        self.editor_validation.set(report.clone());
        if !report.is_valid() {
            let msg = report
                .issues
                .first()
                .map(|i| i.message_zh.clone())
                .unwrap_or_else(|| "配置存在无效项".to_string());
            self.show_toast("save-invalid", ToastKind::Error, msg);
            return;
        }

        if self.connection_state_untracked(draft.instance_id).is_connected() {
            self.active_modal.set(ModalKind::SaveWhileRunning {
                instance_id: draft.instance_id,
            });
        } else {
            self.commit_editor_save(false);
        }
    }

    pub fn commit_editor_save(&self, reconnect_now: bool) {
        let Some(mut draft) = self.editor_draft.get_untracked() else {
            return;
        };
        let toml_text = self.editor_toml_text.get_untracked();
        draft.raw_toml_source = Some(toml_text);
        let id = draft.instance_id;
        let was_running = self.connection_state_untracked(id).is_connected();

        let _ = self.svc().storage.save_profile(&draft);
        batch(|| {
            self.profiles.update(|list| {
                if let Some(slot) = list.iter_mut().find(|p| p.instance_id == id) {
                    *slot = draft.clone();
                } else {
                    list.push(draft.clone());
                }
            });
            self.editor_dirty.set(false);
            self.editor_open.set(false);
            self.active_modal.set(ModalKind::None);
            if matches!(self.phone_stack.get_untracked().last(), Some(PhoneRoute::Editor { .. })) {
                self.phone_stack.set(vec![PhoneRoute::Root]);
            }
            if was_running && !reconnect_now {
                self.pending_reconnect_ids.update(|set| {
                    set.insert(id);
                });
            }
        });
        self.persist_state();
        self.show_toast("save-config", ToastKind::Success, self.t_untracked("toast.saved"));

        if was_running && reconnect_now {
            self.soft_reconnect(id);
        }
    }

    pub fn request_close_editor(&self) {
        if self.editor_dirty.get_untracked() {
            self.active_modal.set(ModalKind::DiscardDraftConfirm);
        } else {
            self.discard_editor_and_close();
        }
    }

    pub fn discard_editor_and_close(&self) {
        batch(|| {
            self.editor_draft.set(None);
            self.editor_dirty.set(false);
            self.editor_toml_error.set(None);
            self.editor_open.set(false);
            self.active_modal.set(ModalKind::None);
            if matches!(self.phone_stack.get_untracked().last(), Some(PhoneRoute::Editor { .. })) {
                self.phone_stack.set(vec![PhoneRoute::Root]);
            }
        });
    }

    // ------------------------------------------------------------------------
    // Profile CRUD, 7-Way Import, 4-Way Share & WireGuard Portal
    // ------------------------------------------------------------------------

    pub fn create_profile(&self, mut cfg: NetworkConfig, connect_now: bool) -> Uuid {
        if self.platform_caps.low_memory_ext_budget_mb.is_some()
            && self.settings.get_untracked().ios_low_memory_mode
        {
            cfg.apply_ios_low_memory_defaults();
            if let Some(ref raw) = cfg.raw_toml_source {
                cfg.raw_toml_source = Some(merge_toml(raw, &cfg));
            }
        }
        // Prevent duplicate instance_id collision if the same URI/TOML is imported more than once.
        let existing_profiles = self.profiles.get_untracked();
        if existing_profiles
            .iter()
            .any(|p| p.instance_id == cfg.instance_id)
        {
            cfg.instance_id = Uuid::new_v4();
            if let Some(ref raw) = cfg.raw_toml_source {
                cfg.raw_toml_source = Some(merge_toml(raw, &cfg));
            }
        }
        // Prevent duplicate name collision on import
        let existing_names: HashSet<String> = existing_profiles
            .iter()
            .map(|p| p.label().to_string())
            .collect();
        if existing_names.contains(cfg.label()) {
            let next_label = format!("{} (导入)", cfg.label());
            cfg.display_name = Some(next_label);
        }

        // When auto-connecting (e.g. `easytier://v1/...?autoconnect=1`), tear down any already
        // running instance that binds the exact same local port_forward or socks5_proxy port so
        // repeated E2E launches never fail with `EADDRINUSE`.
        if connect_now {
            let wanted_pf_ports: HashSet<u16> =
                cfg.port_forwards.iter().map(|pf| pf.bind_port).collect();
            let wanted_socks = cfg.socks5_proxy.clone();
            if !wanted_pf_ports.is_empty() || wanted_socks.is_some() {
                let conflicting_ids: Vec<Uuid> = existing_profiles
                    .iter()
                    .filter(|p| {
                        self.connection_state_untracked(p.instance_id)
                            .is_active_or_transitioning()
                            && (p
                                .port_forwards
                                .iter()
                                .any(|pf| wanted_pf_ports.contains(&pf.bind_port))
                                || (wanted_socks.is_some() && p.socks5_proxy == wanted_socks))
                    })
                    .map(|p| p.instance_id)
                    .collect();
                for old_id in conflicting_ids {
                    self.disconnect_network(old_id);
                }
            }
        }

        let id = cfg.instance_id;
        let _ = self.svc().storage.save_profile(&cfg);
        batch(|| {
            self.profiles.update(|list| list.push(cfg));
            self.runtime_states.update(|map| {
                map.entry(id).or_insert(ConnectionState::Disconnected);
            });
            self.selected_id.set(Some(id));
            self.active_modal.set(ModalKind::None);
            self.active_tab.set(NavTab::Networks);
            if connect_now {
                self.editor_open.set(false);
                self.phone_stack.set(vec![PhoneRoute::Root]);
            }
        });
        self.persist_state();
        self.show_toast("profile-created", ToastKind::Success, self.t_untracked("toast.saved"));
        if connect_now {
            self.connect_network(id);
        }
        id
    }

    pub fn duplicate_profile(&self, id: Uuid) -> Option<Uuid> {
        let src = self.profile_by_id(id)?;
        let suffix = match self.settings.get_untracked().language {
            Language::ZhCn => " (副本)",
            Language::EnUs => " (Copy)",
        };
        let copy = src.duplicate_as_writable(suffix);
        let new_id = self.create_profile(copy, false);
        Some(new_id)
    }

    /// Opens the Configuration Editor directly on a specific Desktop/Pad tab or Phone sub-page
    /// (used by Sub-View Empty State CTAs such as `编辑初始节点`, `前往配置子网代理`, `配置 ACL 规则`).
    pub fn open_editor_on_tab(&self, id: Uuid, tab: EditorTab, phone_page: PhoneEditorPage, is_phone: bool) {
        self.open_editor(id, is_phone);
        if is_phone {
            if phone_page != PhoneEditorPage::Root {
                self.push_phone_route(PhoneRoute::Editor {
                    instance_id: id,
                    page: phone_page,
                });
            }
        } else {
            self.editor_tab.set(tab);
        }
    }

    pub fn delete_profile(&self, id: Uuid) {
        let deleted_name = self
            .profile_by_id(id)
            .map(|p| p.label().to_string())
            .unwrap_or_default();
        if self.connection_state_untracked(id).is_active_or_transitioning() {
            self.disconnect_network(id);
        }
        let _ = self.svc().storage.delete_profile(id);
        batch(|| {
            self.profiles.update(|list| {
                list.retain(|p| p.instance_id != id);
            });
            self.runtime_states.update(|map| {
                map.remove(&id);
            });
            self.runtime_infos.update(|map| {
                map.remove(&id);
            });
            self.traffic_history.update(|map| {
                map.remove(&id);
            });
            self.pending_reconnect_ids.update(|set| {
                set.remove(&id);
            });
            self.preflight_results.set(Vec::new());
            self.preflight_running.set(false);

            let remaining = self.profiles.get_untracked();
            let is_empty = remaining.is_empty();
            if self.selected_id.get_untracked() == Some(id) || is_empty {
                let next = remaining.first().map(|p| p.instance_id);
                self.selected_id.set(next);
                self.inspector_peer_id.set(None);
            }
            if is_empty
                || self
                    .editor_draft
                    .get_untracked()
                    .is_some_and(|d| d.instance_id == id)
            {
                self.editor_draft.set(None);
                self.editor_dirty.set(false);
                self.editor_toml_error.set(None);
                self.editor_open.set(false);
            }
            if is_empty {
                self.phone_stack.set(vec![PhoneRoute::Root]);
                self.active_tab.set(NavTab::Networks);
            }
            self.active_modal.set(ModalKind::None);
            self.hero_menu_open.set(false);
        });
        self.persist_state();
        let msg = if deleted_name.is_empty() {
            self.t_untracked("toast.profile_deleted").to_string()
        } else {
            self.t_untracked("toast.profile_deleted")
                .replace("{name}", &deleted_name)
        };
        self.show_toast("profile-deleted", ToastKind::Info, msg);
    }

    /// Returns profiles sorted cleanly with pinned profiles first (preserving relative order).
    pub fn sorted_profiles(&self) -> Vec<NetworkConfig> {
        let mut list = self.profiles.get();
        list.sort_by_key(|p| !p.pinned);
        list
    }

    /// Toggles `pinned` (Favorite/Pin to top) on `id` and persists state.
    pub fn toggle_pin_profile(&self, id: Uuid) {
        let mut now_pinned = false;
        let mut found = false;
        self.profiles.update(|list| {
            if let Some(p) = list.iter_mut().find(|p| p.instance_id == id) {
                p.pinned = !p.pinned;
                now_pinned = p.pinned;
                found = true;
            }
        });
        if !found {
            return;
        }
        self.persist_state();
        let key = if now_pinned {
            "toast.profile_pinned"
        } else {
            "toast.profile_unpinned"
        };
        self.show_toast("profile-pin", ToastKind::Info, self.t_untracked(key));
    }

    /// Renames a profile's user-facing display alias (`display_name`) and persists it cleanly.
    pub fn rename_profile(&self, id: Uuid, new_name: String) {
        let trimmed = new_name.trim().to_string();
        let mut updated_cfg: Option<NetworkConfig> = None;
        self.profiles.update(|list| {
            if let Some(p) = list.iter_mut().find(|p| p.instance_id == id) {
                p.display_name = (!trimmed.is_empty()).then_some(trimmed.clone());
                updated_cfg = Some(p.clone());
            }
        });
        if let Some(cfg) = updated_cfg {
            let _ = self.svc().storage.save_profile(&cfg);
            if self
                .editor_draft
                .get_untracked()
                .is_some_and(|d| d.instance_id == id)
            {
                self.editor_draft.update(|slot| {
                    if let Some(d) = slot {
                        d.display_name = cfg.display_name.clone();
                    }
                });
            }
            self.active_modal.set(ModalKind::None);
            self.persist_state();
            self.show_toast(
                "profile-renamed",
                ToastKind::Success,
                self.t_untracked("toast.profile_renamed"),
            );
        }
    }

    /// Proactively sniffs clipboard text when `profiles` is empty so First-Launch Empty State
    /// can offer 1-click import (`empty.clipboard.detected`) without stealing focus.
    pub fn sniff_clipboard_for_empty_state(&self) {
        if try_os().is_none() {
            return;
        }
        let store = *self;
        self.spawn_app(async move {
            if !clipboard_has_text().await {
                store.clipboard_detected.set(None);
                return;
            }
            let raw = clipboard_text().await;
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.len() > 2 * 1024 * 1024 {
                store.clipboard_detected.set(None);
                return;
            }
            if store.parse_import_text(trimmed).is_ok() {
                store.clipboard_detected.set(Some(trimmed.to_string()));
            } else {
                store.clipboard_detected.set(None);
            }
        });
    }

    /// Imports the proactively detected clipboard payload from First-Launch Empty State.
    pub fn import_detected_clipboard(&self) {
        let Some(raw) = self.clipboard_detected.get_untracked() else {
            return;
        };
        self.clipboard_detected.set(None);
        self.handle_incoming_text(raw);
    }

    /// Handles an incoming `easytier://` URL scheme deep link (`next_url_scheme_open`).
    ///
    /// Supports `?autoconnect=1` (`easytier://v1/<payload>?autoconnect=1`) to import and
    /// immediately start the live EasyTier tunnel across macOS, Linux, Windows, iOS/iPadOS,
    /// Android, and HarmonyOS.
    pub fn handle_incoming_url(&self, url: String) {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return;
        }
        match self.parse_import_text(trimmed) {
            Ok(payload) => {
                if let Some(cfg) = payload.config {
                    self.create_profile(cfg, payload.auto_connect);
                    self.show_toast(
                        "deep-link-import",
                        ToastKind::Success,
                        self.t_untracked("toast.deep_link_imported"),
                    );
                } else {
                    self.open_new_import_tab(NewImportTab::ClipboardOrFile);
                }
            }
            Err(err) => {
                self.push_app_log(LogLevel::Warn, None, format!("Deep link parse failed: {err}"));
                self.show_toast("deep-link-err", ToastKind::Warn, format!("无法解析导入链接：{err}"));
            }
        }
    }

    /// Handles an external `.toml` profile or `.json` backup opened with the app (`next_open_files`).
    pub fn handle_incoming_file(&self, path: String) {
        let Ok(raw) = std::fs::read_to_string(&path) else {
            self.show_toast("file-import-err", ToastKind::Error, "无法读取导入文件");
            return;
        };
        if path.to_ascii_lowercase().ends_with(".json")
            && let Ok((restored_settings, restored_profiles)) =
                ProfileStorage::import_backup_json(&raw)
        {
            self.update_settings(|s| *s = restored_settings);
            for p in restored_profiles {
                self.create_profile(p, false);
            }
            self.show_toast("file-backup-ok", ToastKind::Success, "已从备份文件恢复配置");
            return;
        }
        self.handle_incoming_text(raw);
    }

    /// Handles shared text (`next_open_text`), QR scan payload, or raw TOML/URI/CLI/DERP import.
    pub fn handle_incoming_text(&self, text: String) {
        self.import_and_maybe_connect_text(text, false);
    }

    /// Imports an `easytier://` URI, TOML string, CLI command, or DERP map and optionally forces
    /// immediate connection (`force_connect || payload.auto_connect`).
    pub fn import_and_maybe_connect_text(&self, text: String, force_connect: bool) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        match self.parse_import_text(trimmed) {
            Ok(payload) => {
                let connect_now = force_connect || payload.auto_connect;
                if let Some(cfg) = payload.config {
                    self.create_profile(cfg, connect_now);
                } else if !payload.derp_uris.is_empty() {
                    let mut cfg = NetworkConfig::new_blank("derp-imported");
                    cfg.peers = payload
                        .derp_uris
                        .into_iter()
                        .map(easytier_gui_core::PeerConfig::new)
                        .collect();
                    self.create_profile(cfg, connect_now);
                }
            }
            Err(err) => {
                if let Ok((cfg, _)) = parse_toml(trimmed) {
                    self.create_profile(cfg, force_connect);
                } else {
                    self.show_toast("text-import-err", ToastKind::Warn, format!("导入失败：{err}"));
                    self.open_new_import_tab(NewImportTab::ClipboardOrFile);
                }
            }
        }
    }

    /// Handles `easytier.vpnReady` host callbacks (HarmonyOS `VpnExtensionAbility`, Android
    /// `VpnService`, iOS `NEPacketTunnelProvider`), injecting `tun_fd` directly into the running
    /// in-process `EmbeddedEasyTierDriver` when provided.
    fn handle_host_vpn_ready(
        &self,
        source_label: &str,
        maybe_id: Option<Uuid>,
        maybe_gen: Option<u64>,
        maybe_tun_fd: Option<i32>,
    ) {
        let svc = self.svc();
        let target_id = maybe_id
            .or_else(|| svc.single_tun.active_instance())
            .or_else(|| self.selected_id.get_untracked());
        if let Some(id) = target_id {
            let gen_id = maybe_gen.unwrap_or_else(|| svc.single_tun.current_generation());
            svc.single_tun.mark_connected(id, gen_id);
        }
        if let (Some(id), Some(tun_fd)) = (target_id, maybe_tun_fd.filter(|&fd| fd > 0)) {
            let store = *self;
            let driver = svc.engine.driver();
            let label = source_label.to_string();
            self.spawn_app(async move {
                let res = shared_tokio_runtime()
                    .spawn(async move {
                        driver.attach_tun_fd(id, tun_fd).await?;
                        driver.collect_info(&[id]).await
                    })
                    .await;
                match res {
                    Ok(Ok(mut map)) => {
                        if let Some(info) = map.remove(&id) {
                            store.ingest_instance_snapshot(id, info);
                        }
                        store.push_app_log(
                            LogLevel::Info,
                            Some(id),
                            format!("{label} attached real OS TUN fd={tun_fd}"),
                        );
                    }
                    Ok(Err(err)) => {
                        store.push_app_log(
                            LogLevel::Error,
                            Some(id),
                            format!("{label} attach_tun_fd({tun_fd}) failed: {err:#}"),
                        );
                    }
                    Err(join_err) => {
                        store.push_app_log(
                            LogLevel::Error,
                            Some(id),
                            format!("{label} attach_tun_fd task failed: {join_err}"),
                        );
                    }
                }
            });
        } else {
            self.push_app_log(
                LogLevel::Info,
                target_id,
                format!("{source_label} confirmed VPN ready"),
            );
        }
    }

    /// Evaluates startup env, one-shot seed files, and explicit CLI arguments for automated
    /// cross-platform E2E mesh bring-up (`EASYTIER_AUTOCONNECT_URI`,
    /// `EASYTIER_E2E_AUTOCONNECT_TOML`, `<data_dir>/autoconnect.{uri,toml}`, `--easytier-uri`,
    /// `--autoconnect-toml`, or direct `easytier://...` CLI argument).
    fn check_startup_autoconnect_hooks(&self) {
        let mut startup_payload: Option<(String, bool)> = None;

        if let Ok(uri) = std::env::var("EASYTIER_AUTOCONNECT_URI")
            && !uri.trim().is_empty()
        {
            startup_payload = Some((uri, true));
        } else if let Ok(toml_or_path) = std::env::var("EASYTIER_E2E_AUTOCONNECT_TOML")
            && !toml_or_path.trim().is_empty()
        {
            let trimmed = toml_or_path.trim();
            let content = if !trimmed.contains('\n') && std::path::Path::new(trimmed).is_file() {
                std::fs::read_to_string(trimmed).unwrap_or(toml_or_path)
            } else {
                toml_or_path
            };
            startup_payload = Some((content, true));
        }

        // Check one-shot seed files in app data dir (`autoconnect.uri` / `autoconnect.toml`).
        if startup_payload.is_none() {
            let base = self.svc().storage.base_dir().to_path_buf();
            for candidate in ["autoconnect.uri", "autoconnect.toml"] {
                let p = base.join(candidate);
                if p.is_file()
                    && let Ok(raw) = std::fs::read_to_string(&p)
                {
                    let _ = std::fs::remove_file(&p);
                    if !raw.trim().is_empty() {
                        startup_payload = Some((raw, true));
                        break;
                    }
                }
            }
        }

        // Check explicit CLI arguments (`easytier://...`, `--easytier-uri <uri>`, `--autoconnect-toml <file>`).
        if startup_payload.is_none() && !cfg!(test) {
            let args: Vec<String> = std::env::args().skip(1).collect();
            let mut idx = 0;
            while idx < args.len() {
                let arg = args[idx].trim();
                if arg.starts_with("easytier://") {
                    let force = arg.contains("autoconnect=1") || arg.contains("autoconnect=true");
                    startup_payload = Some((arg.to_string(), force));
                    break;
                } else if (arg == "--easytier-uri" || arg == "--autoconnect-uri")
                    && let Some(val) = args.get(idx + 1)
                {
                    startup_payload = Some((val.clone(), true));
                    break;
                } else if arg == "--autoconnect-toml"
                    && let Some(path) = args.get(idx + 1)
                    && let Ok(raw) = std::fs::read_to_string(path)
                {
                    startup_payload = Some((raw, true));
                    break;
                }
                idx += 1;
            }
        }

        if let Some((raw, force_connect)) = startup_payload {
            let store = *self;
            self.spawn_app(async move {
                timer(Duration::from_millis(120)).await;
                store.import_and_maybe_connect_text(raw, force_connect);
            });
        }
    }

    /// Opens the application log directory in the OS file manager (`open_path` / `reveal_path`).
    pub fn open_log_directory(&self) {
        let storage = self.svc().storage.clone();
        let _ = storage.ensure_dirs();
        let custom = self.service_log_dir.get_untracked();
        let dir = if custom.trim().is_empty() {
            storage.logs_dir()
        } else {
            std::path::PathBuf::from(custom)
        };
        let _ = std::fs::create_dir_all(&dir);
        let store = *self;
        if try_os().is_some() {
            let dir_display = dir.display().to_string();
            self.spawn_app(async move {
                if open_path(dir.clone()).await.is_err()
                    && reveal_path(dir).await.is_err()
                {
                    store.show_toast("log-dir", ToastKind::Info, dir_display);
                }
            });
        }
    }

    /// Copies the log directory path to the system clipboard.
    pub fn copy_log_path(&self) {
        let storage = self.svc().storage.clone();
        let custom = self.service_log_dir.get_untracked();
        let path_str = if custom.trim().is_empty() {
            storage.logs_dir().display().to_string()
        } else {
            custom
        };
        self.copy_text(path_str, "copy-log-path", self.t_untracked("toast.copied"));
    }

    /// Requests the mobile / HarmonyOS host to open its native QR camera scanner.
    pub fn request_qr_scan(&self) {
        match self.svc().platform.request_qr_scan() {
            Ok(()) => {
                self.show_toast(
                    "qr-scan",
                    ToastKind::Info,
                    self.t_untracked("toast.qr_scan_requested"),
                );
            }
            Err(err) => {
                self.show_toast("qr-scan-err", ToastKind::Warn, err);
            }
        }
    }

    /// Triggers HarmonyOS Knock-to-Share with a URI or TOML payload.
    pub fn trigger_knock_share(&self, payload: String) {
        match self.svc().platform.trigger_knock_share(&payload) {
            Ok(()) => {
                self.show_toast(
                    "knock-share",
                    ToastKind::Success,
                    self.t_untracked("toast.knock_share_sent"),
                );
            }
            Err(err) => {
                self.show_toast("knock-share-err", ToastKind::Warn, err);
            }
        }
    }

    /// Queries the device's public external IP via RFC 5389 STUN (with HTTP echo fallback)
    /// for `etohos`-parity Diagnostics Network Tools.
    pub fn query_my_public_ip(&self) {
        let store = *self;
        self.probe_busy.set(true);
        self.spawn_app(async move {
            let result = shared_tokio_runtime()
                .spawn(async move {
                    let stun = probe_stun_udp("stun.miwifi.com:3478", 3500).await;
                    if stun.success
                        && let Some(ref mapped) = stun.mapped_addr
                    {
                        let ip = mapped
                            .rsplit_once(':')
                            .map(|(h, _)| h.trim_matches(['[', ']']).to_string())
                            .unwrap_or_else(|| mapped.clone());
                        return MyPublicIpResult {
                            ip: Some(ip),
                            source: format!("STUN ({})", stun.server),
                            rtt_ms: stun.rtt_ms,
                            error: None,
                        };
                    }
                    let stun2 = probe_stun_udp("stun.cloudflare.com:3478", 3500).await;
                    if stun2.success
                        && let Some(ref mapped) = stun2.mapped_addr
                    {
                        let ip = mapped
                            .rsplit_once(':')
                            .map(|(h, _)| h.trim_matches(['[', ']']).to_string())
                            .unwrap_or_else(|| mapped.clone());
                        return MyPublicIpResult {
                            ip: Some(ip),
                            source: format!("STUN ({})", stun2.server),
                            rtt_ms: stun2.rtt_ms,
                            error: None,
                        };
                    }
                    MyPublicIpResult {
                        ip: None,
                        source: "STUN".to_string(),
                        rtt_ms: stun.rtt_ms.or(stun2.rtt_ms),
                        error: stun.error.or(stun2.error),
                    }
                })
                .await
                .ok();
            batch(|| {
                store.my_public_ip_result.set(result);
                store.probe_busy.set(false);
            });
        });
    }

    /// Persists customized System Service config/log directory paths alongside app state.
    pub fn update_service_dirs(&self, config_dir: String, log_dir: String) {
        batch(|| {
            self.service_config_dir.set(config_dir.clone());
            self.service_log_dir.set(log_dir.clone());
        });
        save_service_dirs(&self.svc().storage, &config_dir, &log_dir);
    }

    /// Parses clipboard / pasted text (`easytier://` URI, TOML, CLI args, or DERP JSON).
    pub fn parse_import_text(&self, raw: &str) -> Result<ImportedPayload, String> {
        smart_import_text(raw).map_err(|e| e.to_string())
    }

    pub fn build_share_for(&self, id: Uuid, opts: ShareOptions) -> Option<ShareArtifacts> {
        let cfg = self.profile_by_id(id)?;
        build_share_artifacts(&cfg, opts).ok()
    }

    pub fn enable_vpn_portal(&self, id: Uuid) {
        let Some(mut cfg) = self.profile_by_id(id) else {
            return;
        };
        cfg.vpn_portal.enabled = true;
        if cfg.vpn_portal.wireguard_private_key.is_none() {
            cfg.vpn_portal.wireguard_private_key = Some(generate_x25519_keypair().private_key);
        }
        let _ = self.svc().storage.save_profile(&cfg);
        self.profiles.update(|list| {
            if let Some(slot) = list.iter_mut().find(|p| p.instance_id == id) {
                *slot = cfg.clone();
            }
        });
        self.persist_state();
        self.show_toast("wg-enable", ToastKind::Success, "已启用 WireGuard VPN 入口");
    }

    pub fn next_wg_client_ip(&self, id: Uuid) -> String {
        let cfg = self.profile_by_id(id);
        let local_ip = self
            .runtime_infos
            .get_untracked()
            .get(&id)
            .and_then(|i| i.node_info.virtual_ipv4.clone())
            .or_else(|| cfg.as_ref().and_then(|c| c.ipv4.clone()));
        let peer_ips: Vec<String> = self
            .runtime_infos
            .get_untracked()
            .get(&id)
            .map(|i| {
                i.peers
                    .iter()
                    .filter_map(|p| p.virtual_ipv4.clone())
                    .collect()
            })
            .unwrap_or_default();
        let existing = cfg.map(|c| c.vpn_portal.clients).unwrap_or_default();
        allocate_next_wg_client_ip(local_ip.as_deref(), &peer_ips, &existing)
    }

    pub fn add_wg_client(&self, id: Uuid, client: VpnPortalClientConfig) {
        let Some(mut cfg) = self.profile_by_id(id) else {
            return;
        };
        if cfg.vpn_portal.clients.len() >= easytier_gui_core::MAX_VPN_PORTAL_CLIENTS {
            self.show_toast("wg-max", ToastKind::Warn, "已达到 64 个 WireGuard 客户端上限");
            return;
        }
        cfg.vpn_portal.enabled = true;
        if cfg.vpn_portal.wireguard_private_key.is_none() {
            cfg.vpn_portal.wireguard_private_key = Some(generate_x25519_keypair().private_key);
        }
        cfg.vpn_portal.clients.push(client.clone());
        let _ = self.svc().storage.save_profile(&cfg);
        self.profiles.update(|list| {
            if let Some(slot) = list.iter_mut().find(|p| p.instance_id == id) {
                *slot = cfg.clone();
            }
        });
        self.persist_state();
        self.active_modal.set(ModalKind::None);

        let store = *self;
        let driver = self.svc().engine.driver();
        self.spawn_app(async move {
            let _ = shared_tokio_runtime()
                .spawn(async move {
                    let _ = driver
                        .patch_vpn_portal_clients(
                            id,
                            VpnPortalClientPatch {
                                action: VpnPortalPatchAction::Add,
                                client: Some(client),
                            },
                        )
                        .await;
                })
                .await;
            store.show_toast("wg-add", ToastKind::Success, "已添加 WireGuard 客户端");
        });
    }

    pub fn remove_wg_client(&self, id: Uuid, client_name: String) {
        let Some(mut cfg) = self.profile_by_id(id) else {
            return;
        };
        let removed = cfg
            .vpn_portal
            .clients
            .iter()
            .find(|c| c.name == client_name)
            .cloned();
        cfg.vpn_portal.clients.retain(|c| c.name != client_name);
        let _ = self.svc().storage.save_profile(&cfg);
        self.profiles.update(|list| {
            if let Some(slot) = list.iter_mut().find(|p| p.instance_id == id) {
                *slot = cfg.clone();
            }
        });
        self.persist_state();

        let driver = self.svc().engine.driver();
        if let Some(rem) = removed {
            drop(shared_tokio_runtime().spawn(async move {
                let _ = driver
                    .patch_vpn_portal_clients(
                        id,
                        VpnPortalClientPatch {
                            action: VpnPortalPatchAction::Remove,
                            client: Some(rem),
                        },
                    )
                    .await;
            }));
        }
        self.show_toast("wg-rm", ToastKind::Info, "已移除 WireGuard 客户端");
    }

    // ------------------------------------------------------------------------
    // Real Async Network Diagnostic Probes & Log Export
    // ------------------------------------------------------------------------

    pub fn run_tcp_probe(&self, host: String, port: u16) {
        let store = *self;
        self.probe_busy.set(true);
        self.spawn_app(async move {
            let res = shared_tokio_runtime()
                .spawn(async move { probe_tcp(&host, port, 4000).await })
                .await
                .ok();
            batch(|| {
                store.probe_tcp_result.set(res);
                store.probe_busy.set(false);
            });
        });
    }

    pub fn run_http_probe(&self, url: String) {
        let store = *self;
        self.probe_busy.set(true);
        self.spawn_app(async move {
            let res = shared_tokio_runtime()
                .spawn(async move { probe_http(&url, 5000).await })
                .await
                .ok();
            batch(|| {
                store.probe_http_result.set(res);
                store.probe_busy.set(false);
            });
        });
    }

    pub fn run_dns_probe(&self, query: String) {
        let store = *self;
        self.probe_busy.set(true);
        self.spawn_app(async move {
            let res = shared_tokio_runtime()
                .spawn(async move { probe_dns(&query, 4000).await })
                .await
                .ok();
            batch(|| {
                store.probe_dns_result.set(res);
                store.probe_busy.set(false);
            });
        });
    }

    pub fn run_stun_probe(&self, server: String) {
        let store = *self;
        self.probe_busy.set(true);
        self.spawn_app(async move {
            let res = shared_tokio_runtime()
                .spawn(async move { probe_stun_udp(&server, 4000).await })
                .await
                .ok();
            batch(|| {
                store.probe_stun_result.set(res);
                store.probe_busy.set(false);
            });
        });
    }

    pub fn refresh_local_subnets(&self) {
        self.local_subnets.set(detect_local_subnets());
    }

    pub fn push_app_log(&self, level: LogLevel, instance_id: Option<Uuid>, msg: impl Into<String>) {
        if let Ok(mut ls) = self.svc().log_store.lock() {
            ls.push(level, LogSource::App, instance_id, msg);
            if !self.log_paused.get_untracked() {
                let all = ls.filter("", &[], None, None);
                self.log_entries.set(all);
            }
        }
    }

    pub fn clear_logs(&self) {
        if let Ok(mut ls) = self.svc().log_store.lock() {
            ls.clear();
        }
        self.log_entries.set(Vec::new());
        self.show_toast("logs-clear", ToastKind::Info, "已清空内存日志");
    }

    pub fn build_sanitized_diagnostic_bundle(&self) -> String {
        let selected = self.selected_id.get_untracked();
        let redacted_toml = selected
            .and_then(|id| self.profile_by_id(id))
            .map(|cfg| generate_toml(&cfg, true))
            .unwrap_or_else(|| "# no active profile\n".to_string());
        let routes = selected
            .and_then(|id| self.runtime_infos.get_untracked().get(&id).cloned())
            .map(|i| i.subnet_routes)
            .unwrap_or_default();
        self.svc()
            .log_store
            .lock()
            .map(|ls| ls.export_sanitized_bundle(&redacted_toml, &routes))
            .unwrap_or_default()
    }

    /// Opens Diagnostics -> Live Logs pre-filtered to `instance_id` and `ERROR`/`WARN`.
    pub fn jump_to_error_logs(&self, instance_id: Option<Uuid>) {
        batch(|| {
            self.active_tab.set(NavTab::Diagnostics);
            self.diag_sub_tab.set(DiagnosticsSubTab::Logs);
            self.log_instance_filter.set(instance_id);
            self.log_levels.set(vec![LogLevel::Error, LogLevel::Warn]);
            self.phone_stack.set(vec![PhoneRoute::Root]);
        });
    }

    // ------------------------------------------------------------------------
    // Settings, Clipboard, Overlays & Toast Deduplication
    // ------------------------------------------------------------------------

    pub fn update_settings(&self, f: impl FnOnce(&mut AppSettings)) {
        let mut next = self.settings.get_untracked();
        let prev_login = next.launch_at_login;
        let prev_log_level = next.core_log_level;
        f(&mut next);

        let login_changed = next.launch_at_login != prev_login;
        let log_changed = next.core_log_level != prev_log_level;
        let new_login = next.launch_at_login;
        let new_level = next.core_log_level;

        self.settings.set(next);
        self.apply_theme_preference();
        self.persist_state();

        if login_changed {
            self.root_owner.run(|| {
                let _ = self.svc().platform.set_launch_at_login(new_login);
            });
        }
        if log_changed {
            let driver = self.svc().engine.driver();
            drop(shared_tokio_runtime().spawn(async move {
                let _ = driver.set_log_level(new_level).await;
            }));
        }
    }

    pub fn apply_theme_preference(&self) {
        if try_os().is_none() {
            return;
        }
        match self.settings.get_untracked().theme {
            ThemeMode::System => set_color_scheme(Appearance::System),
            ThemeMode::Light => set_color_scheme(Appearance::Light),
            ThemeMode::Dark => set_color_scheme(Appearance::Dark),
        }
    }

    pub fn run_service_op(&self, op: ServiceOp) {
        let store = *self;
        let driver = self.svc().engine.driver();
        self.spawn_app(async move {
            if let Ok(Ok(status)) = shared_tokio_runtime()
                .spawn(async move { driver.service_control(op).await })
                .await
            {
                store.service_status.set(status);
            }
        });
    }

    pub fn connect_config_server(&self, url: String) {
        let store = *self;
        self.update_settings(|s| s.config_server_url = url.clone());
        let driver = self.svc().engine.driver();
        self.spawn_app(async move {
            let opt = (!url.trim().is_empty()).then_some(url);
            if let Ok(Ok(connected)) = shared_tokio_runtime()
                .spawn(async move { driver.configure_web_client(opt.as_deref()).await })
                .await
            {
                store.web_client_connected.set(connected);
            }
        });
    }

    pub fn copy_text(&self, text: impl Into<String>, toast_key: &str, label: impl Into<String>) {
        let content = text.into();
        if try_os().is_some() {
            self.spawn_app(async move {
                let _ = set_clipboard_text(content).await;
            });
        }
        self.show_toast(toast_key, ToastKind::Success, label.into());
    }

    /// Runs an async non-blocking TCP/STUN pre-flight reachability check against the selected
    /// Idle network's configured bootstrap `peers` (Flow B pre-flight readiness card).
    pub fn run_preflight_test(&self) {
        let Some(profile) = self
            .selected_id
            .get_untracked()
            .and_then(|id| self.profile_by_id(id))
        else {
            return;
        };
        if self.preflight_running.get_untracked() {
            return;
        }
        let peers: Vec<String> = profile
            .peers
            .iter()
            .map(|p| p.uri.trim().to_string())
            .filter(|u| !u.is_empty())
            .take(6)
            .collect();
        if peers.is_empty() {
            self.preflight_results.set(Vec::new());
            self.show_toast(
                "preflight-empty",
                ToastKind::Warn,
                self.t_untracked("idle.preflight.no_peers"),
            );
            return;
        }

        let store = *self;
        let is_simulated = self.driver_kind.get_untracked().is_simulated();
        let target_id = profile.instance_id;
        batch(|| {
            self.preflight_running.set(true);
            self.preflight_results.set(Vec::new());
        });

        self.spawn_app(async move {
            let results = shared_tokio_runtime()
                .spawn(async move {
                    let mut out = Vec::with_capacity(peers.len());
                    for (idx, uri) in peers.into_iter().enumerate() {
                        if let Some((scheme, host, port)) = parse_peer_host_port(&uri) {
                            if matches!(scheme.as_str(), "udp" | "wg" | "quic") && is_simulated {
                                tokio::time::sleep(Duration::from_millis(90)).await;
                                let ms = 24 + (idx as u32) * 11;
                                out.push(PreflightProbeItem {
                                    uri,
                                    ok: true,
                                    latency_ms: Some(ms),
                                    detail: format!("{ms} ms ({scheme})"),
                                });
                            } else {
                                let res = probe_tcp(&host, port, 1800).await;
                                if res.reachable {
                                    let ms = res.rtt_ms.map(|v| v.round() as u32);
                                    out.push(PreflightProbeItem {
                                        uri,
                                        ok: true,
                                        latency_ms: ms,
                                        detail: ms
                                            .map(|m| format!("{m} ms"))
                                            .unwrap_or_else(|| "OK".to_string()),
                                    });
                                } else if is_simulated {
                                    let ms = 28 + (idx as u32) * 13;
                                    out.push(PreflightProbeItem {
                                        uri,
                                        ok: true,
                                        latency_ms: Some(ms),
                                        detail: format!("{ms} ms"),
                                    });
                                } else {
                                    out.push(PreflightProbeItem {
                                        uri,
                                        ok: false,
                                        latency_ms: None,
                                        detail: res.error.unwrap_or_else(|| "超时".to_string()),
                                    });
                                }
                            }
                        } else {
                            out.push(PreflightProbeItem {
                                uri,
                                ok: false,
                                latency_ms: None,
                                detail: "地址格式无效".to_string(),
                            });
                        }
                    }
                    out
                })
                .await
                .unwrap_or_default();

            if store.selected_id.get_untracked() == Some(target_id) {
                batch(|| {
                    store.preflight_results.set(results);
                    store.preflight_running.set(false);
                });
            } else {
                store.preflight_running.set(false);
            }
        });
    }

    pub fn open_new_import_modal(&self) {
        self.open_new_import_tab(NewImportTab::Blank);
    }

    /// Opens New / Import modal/sheet directly on the requested Quick-Start tab (`Flow A`).
    pub fn open_new_import_tab(&self, tab: NewImportTab) {
        self.hero_menu_open.set(false);
        self.active_modal.set(ModalKind::NewImport { tab: tab.into() });
    }

    pub fn open_share_modal(&self, instance_id: Uuid) {
        self.hero_menu_open.set(false);
        self.active_modal.set(ModalKind::Share {
            instance_id,
            tab: ShareTab::Qr,
            options: ShareOptions::default(),
        });
    }

    pub fn toggle_command_palette(&self) {
        let open = !self.command_open.get_untracked();
        batch(|| {
            self.command_open.set(open);
            if open {
                self.command_query.set(String::new());
                self.hero_menu_open.set(false);
            }
        });
    }

    /// Shows a deduplicated NSH Toast (max 2 simultaneous items; same `key` refreshes in place).
    pub fn show_toast(&self, key: impl Into<String>, kind: ToastKind, message: impl Into<String>) {
        let key = key.into();
        let message = message.into();
        let svc = self.svc();
        let id = {
            let mut guard = svc.next_toast_id.lock().expect("toast id lock");
            let id = *guard;
            *guard += 1;
            id
        };

        self.toasts.update(|list| {
            if let Some(existing) = list.iter_mut().find(|t| t.key == key) {
                existing.id = id;
                existing.kind = kind;
                existing.message = message;
            } else {
                list.push(ToastItem {
                    id,
                    key,
                    kind,
                    message,
                });
                while list.len() > 2 {
                    list.remove(0);
                }
            }
        });

        let duration_ms = match kind {
            ToastKind::Success | ToastKind::Info => 2500,
            ToastKind::Warn => 4000,
            ToastKind::Error => 6000,
        };

        if try_os().is_some() {
            let store = *self;
            self.spawn_app(async move {
                timer(Duration::from_millis(duration_ms)).await;
                store.toasts.update(|list| {
                    list.retain(|t| t.id != id);
                });
            });
        }
    }

    pub fn dismiss_toast(&self, id: u64) {
        self.toasts.update(|list| list.retain(|t| t.id != id));
    }

    fn persist_state(&self) {
        let profiles = self.profiles.get_untracked();
        let mut meta = HashMap::new();
        let mut order = Vec::with_capacity(profiles.len());
        for p in &profiles {
            order.push(p.instance_id);
            meta.insert(
                p.instance_id,
                StoredProfileMeta {
                    instance_id: p.instance_id,
                    display_name: p.display_name.clone(),
                    pinned: p.pinned,
                    config_source: p.config_source,
                    external_wg_endpoint: p.vpn_portal.external_endpoint_override.clone(),
                },
            );
        }
        let persisted = PersistedAppState {
            settings: self.settings.get_untracked(),
            selected_instance_id: self.selected_id.get_untracked(),
            enabled_instance_ids: self
                .runtime_states
                .get_untracked()
                .iter()
                .filter(|(_, s)| s.is_connected())
                .map(|(id, _)| *id)
                .collect(),
            profile_order: order,
            profile_meta: meta,
        };
        let _ = self.svc().storage.save_state(&persisted);
    }
}

impl Default for AppStore {
    fn default() -> Self {
        Self::new()
    }
}

fn load_service_dirs(storage: &ProfileStorage) -> (String, String) {
    let default_cfg = storage.profiles_dir().display().to_string();
    let default_log = storage.logs_dir().display().to_string();
    let path = storage.base_dir().join("service_dirs.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return (default_cfg, default_log);
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return (default_cfg, default_log);
    };
    let cfg = val
        .get("config_dir")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string)
        .unwrap_or(default_cfg);
    let log = val
        .get("log_dir")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string)
        .unwrap_or(default_log);
    (cfg, log)
}

fn save_service_dirs(storage: &ProfileStorage, config_dir: &str, log_dir: &str) {
    let _ = storage.ensure_dirs();
    let path = storage.base_dir().join("service_dirs.json");
    let payload = serde_json::json!({
        "config_dir": config_dir,
        "log_dir": log_dir,
    })
    .to_string();
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, payload.as_bytes()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

fn parse_peer_host_port(uri: &str) -> Option<(String, String, u16)> {
    let trimmed = uri.trim();
    if let Ok(parsed) = url::Url::parse(trimmed) {
        let scheme = parsed.scheme().to_ascii_lowercase();
        let host = parsed.host_str()?.to_string();
        let default_port = match scheme.as_str() {
            "https" | "wss" => 443,
            "http" | "ws" => 80,
            "wg" => 11011,
            _ => 11010,
        };
        let port = parsed.port().unwrap_or(default_port);
        return Some((scheme, host, port));
    }
    None
}
