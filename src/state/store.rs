//! Reactive `AppStore` (`#[derive(Clone, Copy)]`) modeled directly on `nsh-music/src/state/store.rs`.
//!
//! Coordinates `easytier-gui-core` (`ProfileStorage`, `EngineManager`, `probes`, `toml_codec`,
//! `share_codec`) with `crate::platform` (`PlatformBridge`, `SingleTunGuard`, `NetworkChangeWatchdog`)
//! via fine-grained `nsh_core::Signal`s so UI components re-render only affected subtrees.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use easytier_gui_core::{
    AppSettings, ConnectionState, DnsProbeResult, EngineDriverKind, EngineManager,
    HealthState, HttpProbeResult, ImportedPayload, Language, LocalSubnetCandidate, LogEntry,
    LogLevel, LogSource, LogStore, NetworkConfig, PersistedAppState, ProfileStorage,
    RunningInstanceInfo, ServiceOp, ServiceStatus, ShareArtifacts, ShareOptions,
    StoredProfileMeta, StructuredError, StunProbeResult, TcpProbeResult, ThemeMode,
    TrafficRingBuffer, TrafficSample, ValidationReport, VpnPortalClientConfig,
    VpnPortalClientPatch, VpnPortalPatchAction, allocate_next_wg_client_ip, build_share_artifacts,
    detect_local_subnets, generate_clash_mihomo_snippet, generate_desktop_bypass_snippet,
    generate_sing_box_snippet, generate_toml, generate_x25519_keypair, is_vpn_preempted_reason,
    merge_toml, parse_toml, probe_dns, probe_http, probe_stun_udp, probe_tcp, smart_import_text,
};
use nsh_base::ToastTransitionStatus;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::platform::{
    InstalledAppEntry, InstalledAppsState, LiveStatusSnapshot, NetworkChangeWatchdog,
    OrphanRecoveryStatus, PlatformBridge, PlatformCapabilities, SingleTunGuard, TargetPlatform,
    WatchdogAction, create_platform_bridge_with_dir, detect_target_platform, parse_app_bundle_ids,
    parse_installed_apps_reply,
};
use crate::state::i18n::translate;
use crate::state::telemetry::{apply_stale_heartbeat_guard, shared_tokio_runtime};
#[cfg(all(
    feature = "update",
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )
))]
use crate::state::updater::{
    self, AppUpdateState, RelaunchStrategy, UpdateCheckOutcome, UpdateError, UpdateProgress,
};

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
    SettingsAppearance,
    SettingsTunnel,
    SettingsLogs,
    SettingsPrivacy,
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

/// Sub-tabs inside the New / Import modal/sheet (official EasyTier v2.7.2 modes, zero snapshots).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImportTab {
    #[default]
    QuickCreate,
    Clipboard,
    TempCredential,
    ConfigServer,
}

/// v3 Quick-Start direct-routing entry enum for New / Import modal & sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NewImportTab {
    #[default]
    Blank,
    ClipboardOrFile,
    TempCredential,
    ConfigServer,
}

impl From<NewImportTab> for ImportTab {
    fn from(tab: NewImportTab) -> Self {
        match tab {
            NewImportTab::Blank => Self::QuickCreate,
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
            ImportTab::Clipboard => Self::ClipboardOrFile,
            ImportTab::TempCredential => Self::TempCredential,
            ImportTab::ConfigServer => Self::ConfigServer,
        }
    }
}

/// 5 categories in the dedicated Desktop macOS Preferences window (`760×560pt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsCategory {
    #[default]
    General,
    Engine,
    Logs,
    Privacy,
    About,
}

impl SettingsCategory {
    pub const ALL: [Self; 5] = [
        Self::General,
        Self::Engine,
        Self::Logs,
        Self::Privacy,
        Self::About,
    ];

    pub const fn title_key(self) -> &'static str {
        match self {
            Self::General => "settings.cat.general",
            Self::Engine => "settings.cat.engine",
            Self::Logs => "settings.cat.logs",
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
    AppUpdate,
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
    pub status: ToastTransitionStatus,
}

// ============================================================================
// Internal Non-Signal Services Bundle
// ============================================================================

struct StoreServices {
    storage: ProfileStorage,
    engine: Arc<EngineManager>,
    platform: Arc<dyn PlatformBridge>,
    single_tun: Arc<SingleTunGuard>,
    extension_hosted_ids: Mutex<HashSet<Uuid>>,
    watchdog: Mutex<NetworkChangeWatchdog>,
    last_incoming_import: Mutex<Option<(String, Instant)>>,
    log_store: Mutex<LogStore>,
    next_toast_id: Mutex<u64>,
    telemetry_started: Mutex<bool>,
    #[cfg(all(
        feature = "update",
        any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )
    ))]
    app_update_progress: Mutex<Option<Arc<UpdateProgress>>>,
    #[cfg(all(
        feature = "update",
        any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )
    ))]
    app_update_started: Mutex<bool>,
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
    pub log_paused_pending: Signal<usize>,
    pub log_instance_filter: Signal<Option<Uuid>>,
    pub expanded_event_ids: Signal<HashSet<u64>>,
    pub probe_busy: Signal<bool>,
    pub tcp_probe_loading: Signal<bool>,
    pub http_probe_loading: Signal<bool>,
    pub dns_probe_loading: Signal<bool>,
    pub stun_probe_loading: Signal<bool>,
    pub public_ip_loading: Signal<bool>,
    pub config_server_loading: Signal<bool>,
    pub service_op_loading: Signal<bool>,
    pub probe_tcp_result: Signal<Option<TcpProbeResult>>,
    pub probe_http_result: Signal<Option<HttpProbeResult>>,
    pub probe_dns_result: Signal<Option<DnsProbeResult>>,
    pub probe_stun_result: Signal<Option<StunProbeResult>>,
    pub my_public_ip_result: Signal<Option<MyPublicIpResult>>,
    pub local_subnets: Signal<Vec<LocalSubnetCandidate>>,
    pub clipboard_detected: Signal<Option<String>>,
    pub service_config_dir: Signal<String>,
    pub service_log_dir: Signal<String>,

    // Overlays, Form Validation, Session Reset, Command Palette, Hero Menu & Toasts
    pub active_modal: Signal<ModalKind>,
    pub modal_session_gen: Signal<u64>,
    pub modal_field_errors: Signal<BTreeMap<String, String>>,
    pub editor_field_errors: Signal<BTreeMap<String, String>>,
    pub command_open: Signal<bool>,
    pub command_query: Signal<String>,
    pub hero_menu_open: Signal<bool>,
    pub accent_citrus: Signal<bool>,
    pub toasts: Signal<Vec<ToastItem>>,
    pub toast_paused: Signal<bool>,

    // Desktop-only App Updates (`Windows` / `Linux` / `macOS`)
    #[cfg(all(
        feature = "update",
        any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )
    ))]
    pub app_update_state: Signal<AppUpdateState>,

    // Settings & Split Tunneling App Enumeration
    pub settings: Signal<AppSettings>,
    pub installed_apps: Signal<InstalledAppsState>,
    installed_apps_requested: Signal<bool>,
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

/// Returns `true` only when demo showcase profiles should be seeded (headless UI tests or
/// explicit `EASYTIER_SEED_DEMO=1`). Real user launches start with Zero-Data First-Launch
/// Onboarding so unconnectable fake showcase profiles never pollute production devices.
fn should_seed_demo_profiles() -> bool {
    if let Ok(flag) = std::env::var("EASYTIER_SEED_DEMO") {
        return matches!(
            flag.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        );
    }
    should_use_simulated_driver()
}

/// Identifies the 4 legacy fake showcase profiles previously auto-seeded on first launch so
/// upgrading an installed device automatically cleans them out without touching real user configs.
fn is_legacy_fake_demo_profile(cfg: &NetworkConfig) -> bool {
    match cfg.instance_name.as_str() {
        "prod-mesh-hq" => cfg.peers.iter().any(|p| {
            p.peer_public_key.as_deref() == Some("k8Z4pQ9wN2mR5vT8xY1bC3dF6hJ0lM4nP7qS9uW2zA0=")
        }),
        "home-lab-nas" => cfg.network_secret.as_deref() == Some("home_lab_secret_99"),
        "corp-staging-ro" => cfg.network_secret.as_deref() == Some("${ET_CORP_STAGING_SECRET}"),
        "guest-temp-debug" => {
            cfg.secure_mode.enabled
                && cfg.auth_mode == easytier_gui_core::AuthMode::TempCredential
        }
        _ => false,
    }
}

fn purge_legacy_fake_demo_profiles(
    storage: &ProfileStorage,
    persisted: &mut PersistedAppState,
    profiles: &mut Vec<NetworkConfig>,
) {
    let mut removed_ids = HashSet::new();
    profiles.retain(|p| {
        if is_legacy_fake_demo_profile(p) {
            let _ = storage.delete_profile(p.instance_id);
            removed_ids.insert(p.instance_id);
            false
        } else {
            true
        }
    });
    if !removed_ids.is_empty() {
        persisted.profile_order.retain(|id| !removed_ids.contains(id));
        persisted
            .enabled_instance_ids
            .retain(|id| !removed_ids.contains(id));
        persisted
            .profile_meta
            .retain(|id, _| !removed_ids.contains(id));
        if persisted
            .selected_instance_id
            .is_some_and(|id| removed_ids.contains(&id))
        {
            persisted.selected_instance_id = profiles.first().map(|p| p.instance_id);
        }
        let _ = storage.save_state(persisted);
    }
}

impl AppStore {
    /// Creates a live [`AppStore`] backed by the OS default app data directory.
    pub fn new() -> Self {
        Self::with_storage(ProfileStorage::default_app_dir())
    }

    /// Creates an [`AppStore`] guaranteed to seed the showcase demo profiles when empty.
    pub fn new_with_demo_profiles() -> Self {
        Self::with_storage_and_seed_policy(ProfileStorage::default_app_dir(), true)
    }

    /// Creates a test/isolated [`AppStore`] backed by a custom [`ProfileStorage`].
    pub fn with_storage(storage: ProfileStorage) -> Self {
        Self::with_storage_and_seed_policy(storage, should_seed_demo_profiles())
    }

    fn with_storage_and_seed_policy(storage: ProfileStorage, seed_demo: bool) -> Self {
        let target_platform = detect_target_platform();
        let platform_caps = PlatformCapabilities::for_platform(target_platform);
        let platform_bridge = create_platform_bridge_with_dir(
            target_platform,
            Some(storage.base_dir().to_path_buf()),
        );
        let (default_cfg_dir, default_log_dir) = load_service_dirs(&storage);

        let mut persisted = storage.load_state().unwrap_or_default();
        let mut loaded_profiles = storage.load_profiles(&persisted).unwrap_or_default();
        if seed_demo {
            if loaded_profiles.is_empty() {
                loaded_profiles = ProfileStorage::seed_sample_profiles();
                for p in &loaded_profiles {
                    let _ = storage.save_profile(p);
                }
            }
        } else {
            purge_legacy_fake_demo_profiles(&storage, &mut persisted, &mut loaded_profiles);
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
            extension_hosted_ids: Mutex::new(HashSet::new()),
            watchdog: Mutex::new(NetworkChangeWatchdog::default()),
            last_incoming_import: Mutex::new(None),
            log_store: Mutex::new(log_store),
            next_toast_id: Mutex::new(1),
            telemetry_started: Mutex::new(false),
            #[cfg(all(
                feature = "update",
                any(
                    target_os = "macos",
                    target_os = "windows",
                    all(target_os = "linux", not(target_env = "ohos"))
                )
            ))]
            app_update_progress: Mutex::new(None),
            #[cfg(all(
                feature = "update",
                any(
                    target_os = "macos",
                    target_os = "windows",
                    all(target_os = "linux", not(target_env = "ohos"))
                )
            ))]
            app_update_started: Mutex::new(false),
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
            log_paused_pending: signal(0),
            log_instance_filter: signal(None),
            expanded_event_ids: signal(HashSet::new()),
            probe_busy: signal(false),
            tcp_probe_loading: signal(false),
            http_probe_loading: signal(false),
            dns_probe_loading: signal(false),
            stun_probe_loading: signal(false),
            public_ip_loading: signal(false),
            config_server_loading: signal(false),
            service_op_loading: signal(false),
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
            modal_session_gen: signal(1),
            modal_field_errors: signal(BTreeMap::new()),
            editor_field_errors: signal(BTreeMap::new()),
            command_open: signal(false),
            command_query: signal(String::new()),
            hero_menu_open: signal(false),
            // v3 default: NSH Grass-Green (`#c6ef6a` / `#c4ec6a`)
            accent_citrus: signal(true),
            toasts: signal(Vec::new()),
            toast_paused: signal(false),
            #[cfg(all(
                feature = "update",
                any(
                    target_os = "macos",
                    target_os = "windows",
                    all(target_os = "linux", not(target_env = "ohos"))
                )
            ))]
            app_update_state: signal(AppUpdateState::Idle),
            settings: signal(persisted.settings),
            installed_apps: signal(InstalledAppsState::Loading),
            installed_apps_requested: signal(false),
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

    /// Returns `true` when `cfg` must execute inside an isolated OS VPN Extension process
    /// (HarmonyOS `EasyTierVpnExtensionAbility` `:vpn` or iOS `NEPacketTunnelProvider`, where
    /// `tunFd`, socket protection, and the 50 MB NetworkExtension memory budget live) rather
    /// than spawning a duplicate unprotected engine in the UI process.
    fn uses_out_of_process_vpn_extension(&self, cfg: &NetworkConfig) -> bool {
        platform_uses_out_of_process_vpn_extension(
            self.target_platform,
            cfg.flags.enable_tun,
            self.driver_kind.get_untracked().is_simulated(),
        )
    }

    fn is_extension_hosted(&self, id: Uuid) -> bool {
        self.svc()
            .extension_hosted_ids
            .lock()
            .map(|set| set.contains(&id))
            .unwrap_or(false)
    }

    fn set_extension_hosted(&self, id: Uuid, hosted: bool) {
        if let Ok(mut set) = self.svc().extension_hosted_ids.lock() {
            if hosted {
                set.insert(id);
            } else {
                set.remove(&id);
            }
        }
    }

    fn suppress_watchdog_self_vpn_flaps(&self) {
        if let Ok(mut wd) = self.svc().watchdog.lock() {
            wd.suppress_for(Duration::from_secs(3));
        }
    }

    /// Deduplicates identical incoming `easytier://` deep links or `easytier.importConfig` host
    /// payloads delivered within `1500ms` (e.g. `onCreate` + `onNewWant` double delivery).
    fn should_dedup_incoming_import(&self, trimmed: &str) -> bool {
        if trimmed.is_empty() {
            return true;
        }
        let now = Instant::now();
        if let Ok(mut guard) = self.svc().last_incoming_import.lock() {
            if let Some((ref prev, ts)) = *guard
                && prev == trimmed
                && now.saturating_duration_since(ts) < Duration::from_millis(1500)
            {
                return true;
            }
            *guard = Some((trimmed.to_string(), now));
        }
        false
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

    /// Returns `true` strictly on traditional desktop operating systems (`Windows`, `Linux`,
    /// `macOS`) when compiled with the `update` feature. Always returns `false` on HarmonyOS
    /// (including 2-in-1), iOS, and Android.
    pub fn supports_app_updates(&self) -> bool {
        cfg!(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        )) && self.platform_caps.supports_app_updates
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

    pub fn t_fmt(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut out = self.t(key).to_owned();
        for (name, val) in args {
            out = out.replace(&format!("{{{name}}}"), val);
        }
        out
    }

    pub fn t_fmt_untracked(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut out = self.t_untracked(key).to_owned();
        for (name, val) in args {
            out = out.replace(&format!("{{{name}}}"), val);
        }
        out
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
            .with(|list| list.iter().find(|p| p.instance_id == id).cloned())
    }

    pub fn profile_by_id_untracked(&self, id: Uuid) -> Option<NetworkConfig> {
        self.profiles
            .with_untracked(|list| list.iter().find(|p| p.instance_id == id).cloned())
    }

    pub fn connection_state(&self, id: Uuid) -> ConnectionState {
        self.runtime_states
            .with(|map| map.get(&id).cloned())
            .unwrap_or(ConnectionState::Disconnected)
    }

    pub fn is_profile_busy(&self, id: Uuid) -> bool {
        self.connection_state(id).is_busy()
    }

    pub fn connection_state_untracked(&self, id: Uuid) -> ConnectionState {
        self.runtime_states
            .with_untracked(|map| map.get(&id).cloned())
            .unwrap_or(ConnectionState::Disconnected)
    }

    pub fn running_info(&self, id: Uuid) -> Option<RunningInstanceInfo> {
        self.runtime_infos.with(|map| map.get(&id).cloned())
    }

    pub fn active_connection_count(&self) -> usize {
        self.runtime_states
            .with(|map| map.values().filter(|s| s.is_connected()).count())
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

    /// Triggers an initial dynamic installed-app query once when entering Split Tunneling UI.
    pub fn ensure_installed_apps_loaded(&self) {
        if !self.platform_caps().supports_app_split_tunnel {
            return;
        }
        if self.installed_apps_requested.get_untracked()
            || !matches!(
                self.installed_apps.get_untracked(),
                InstalledAppsState::Loading
            )
        {
            return;
        }
        self.refresh_installed_apps();
    }

    /// Queries the native mobile/HarmonyOS host (`easytier.listInstalledApps`) for installed apps,
    /// transitioning honestly to [`InstalledAppsState::Restricted`] whenever the OS restricts
    /// package enumeration (e.g. HarmonyOS sandbox or Android without `QUERY_ALL_PACKAGES`).
    pub fn refresh_installed_apps(&self) {
        if !self.platform_caps().supports_app_split_tunnel {
            return;
        }
        self.installed_apps_requested.set(true);

        let sync_apps: Vec<InstalledAppEntry> = self
            .svc()
            .platform
            .list_installed_apps()
            .into_iter()
            .map(|(bundle_id, display_name)| InstalledAppEntry {
                bundle_id,
                display_name,
            })
            .collect();
        if !sync_apps.is_empty() {
            self.installed_apps.set(InstalledAppsState::Loaded(sync_apps));
            return;
        }

        let default_reason = if self.target_platform.is_harmonyos() {
            "harmonyos_sandbox".to_string()
        } else {
            "android_package_visibility".to_string()
        };

        if try_os().is_none() {
            self.installed_apps.set(InstalledAppsState::Restricted {
                detected: Vec::new(),
                reason: Some(default_reason),
            });
            return;
        }

        self.installed_apps.set(InstalledAppsState::Loading);
        let store = *self;
        self.spawn_app(async move {
            let mut options = nsh_core::host_channel::HostCallOptions::default();
            options.timeout = Duration::from_secs(3);
            match host_call_with("easytier.listInstalledApps", serde_json::json!({}), options).await
            {
                Ok(val) => {
                    store.installed_apps.set(parse_installed_apps_reply(&val));
                }
                Err(_) => {
                    // Preserve any asynchronous `easytier.installedAppsResult` reply already received.
                    if matches!(
                        store.installed_apps.get_untracked(),
                        InstalledAppsState::Loading
                    ) {
                        store.installed_apps.set(InstalledAppsState::Restricted {
                            detected: Vec::new(),
                            reason: Some(default_reason),
                        });
                    }
                }
            }
        });
    }

    /// Validates and appends one or more manually entered Bundle/Package IDs to
    /// `settings.split_tunnel.bundle_ids`, returning `(added_count, duplicate_count)` or a
    /// localized validation error message.
    pub fn add_split_tunnel_bundle_ids(&self, raw: &str) -> Result<(usize, usize), String> {
        let is_zh = self.language() == Language::ZhCn;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(if is_zh {
                "请输入至少一个应用包名（如 com.tencent.wechat）".to_string()
            } else {
                "Enter at least one app bundle/package ID (e.g. com.tencent.wechat)".to_string()
            });
        }

        let (valid, invalid) = parse_app_bundle_ids(trimmed);
        if !invalid.is_empty() {
            let preview = invalid.into_iter().take(2).collect::<Vec<_>>().join(", ");
            return Err(if is_zh {
                format!("包名格式无效：{preview}（需为类似 com.vendor.app 的反域名格式）")
            } else {
                format!("Invalid package ID: {preview} (expected reverse-DNS format like com.vendor.app)")
            });
        }
        if valid.is_empty() {
            return Err(if is_zh {
                "未识别到有效的应用包名".to_string()
            } else {
                "No valid bundle/package ID found".to_string()
            });
        }

        let mut added = 0usize;
        let mut duplicates = 0usize;
        self.update_settings(|s| {
            for id in valid {
                if s.split_tunnel.bundle_ids.contains(&id) {
                    duplicates += 1;
                } else {
                    s.split_tunnel.bundle_ids.push(id);
                    added += 1;
                }
            }
        });

        let msg = if added > 0 {
            if is_zh {
                format!("已添加 {added} 个分流应用包名")
            } else {
                format!("Added {added} app package ID(s)")
            }
        } else if is_zh {
            "输入的包名已在分流列表中".to_string()
        } else {
            "Entered package ID(s) already configured".to_string()
        };
        self.show_toast(
            "split-tunnel-add",
            if added > 0 {
                ToastKind::Success
            } else {
                ToastKind::Info
            },
            msg,
        );
        Ok((added, duplicates))
    }

    pub fn remove_split_tunnel_bundle_id(&self, bundle_id: &str) {
        let target = bundle_id.to_string();
        self.update_settings(|s| {
            s.split_tunnel.bundle_ids.retain(|id| id != &target);
        });
    }

    pub fn clear_split_tunnel_bundle_ids(&self) {
        self.update_settings(|s| s.split_tunnel.bundle_ids.clear());
        let msg = if self.language() == Language::ZhCn {
            "已清空分流应用列表"
        } else {
            "Cleared split tunnel app list"
        };
        self.show_toast("split-tunnel-clear", ToastKind::Info, msg);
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

    /// Opens `Settings -> Logs & Diagnostics` across Desktop (`Preferences -> Logs`),
    /// Phone (`Settings` tab + push `PhoneRoute::SettingsLogs`), and Pad (`Settings` tab).
    pub fn open_logs_settings(&self, is_desktop: bool, is_phone: bool) {
        if is_desktop {
            self.open_desktop_settings_category(SettingsCategory::Logs);
        } else if is_phone {
            self.navigate_tab(NavTab::Settings);
            self.push_phone_route(PhoneRoute::SettingsLogs);
        } else {
            batch(|| {
                self.settings_category.set(SettingsCategory::Logs);
                self.navigate_tab(NavTab::Settings);
            });
        }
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
            self.close_modal();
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
    ///
    /// Tapping the switch while `Authorizing` or `Connecting` cancels the in-flight attempt
    /// immediately back to `Disconnected`; taps are ignored only during `Disconnecting` teardown.
    pub fn toggle_network(&self, id: Uuid) {
        let state = self.connection_state_untracked(id);
        match state {
            ConnectionState::Authorizing | ConnectionState::Connecting => {
                self.cancel_connecting(id);
            }
            ConnectionState::Disconnecting => {}
            _ if state.is_connected() => {
                self.disconnect_network(id);
            }
            _ => {
                self.connect_network(id);
            }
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
        let out_of_process_vpn = self.uses_out_of_process_vpn_extension(&cfg);
        let needs_os_auth =
            out_of_process_vpn || (cfg.flags.enable_tun && !self.platform_caps.supports_service_mode);

        self.suppress_watchdog_self_vpn_flaps();
        self.set_extension_hosted(id, out_of_process_vpn);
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

        if out_of_process_vpn {
            // HarmonyOS `:vpn` extension and iOS `NEPacketTunnelProvider` own `tunFd`, socket
            // protection, and the in-extension `EmbeddedEasyTierDriver` via C-ABI FFI / N-API.
            // Do NOT start a second unprotected engine in the UI process!
            if let Err(err) = svc.platform.begin_vpn_auth(&attempt, &toml_text, &split_policy) {
                self.set_extension_hosted(id, false);
                if svc.single_tun.is_current(gen_id) {
                    self.set_instance_state(
                        id,
                        ConnectionState::Error(StructuredError::new(
                            "VPN_AUTH_FAILED",
                            err.clone(),
                            format!("系统 VPN 授权失败：{err}"),
                        )),
                    );
                }
            }
            return;
        }

        let is_sim = svc.engine.driver_kind().is_simulated();
        let android_pre_tun_start =
            matches!(self.target_platform, TargetPlatform::Android) && cfg.flags.enable_tun && !is_sim;
        self.spawn_app(async move {
            let joined = if android_pre_tun_start {
                // Android runs `EmbeddedEasyTierDriver` in-process (sockets excluded from VPN loop
                // via `VpnService.Builder.addDisallowedApplication`). Start the engine BEFORE
                // calling `begin_vpn_auth` so DHCP leases a real virtual IPv4 + peer routes first;
                // once `EasyTierVpnService` establishes `tun0` with that real IP, `on_vpn_ready`
                // delivers `Some(tun_fd)` directly to `driver.attach_tun_fd(id, tun_fd)`!
                let driver = svc.engine.driver();
                let cfg_clone = cfg.clone();
                let toml_clone = toml_text.clone();
                let need_dhcp_lease = cfg.dhcp.is_enabled() || cfg.ipv4.is_none();
                let prestart = shared_tokio_runtime()
                    .spawn(async move {
                        driver.start_instance(&cfg_clone, &toml_clone, None).await?;
                        let mut latest_map = driver.collect_info(&[cfg_clone.instance_id]).await.ok();
                        if need_dhcp_lease {
                            for _ in 0..35 {
                                let has_ip = latest_map
                                    .as_ref()
                                    .and_then(|m| m.get(&cfg_clone.instance_id))
                                    .and_then(|i| i.node_info.virtual_ipv4.as_deref())
                                    .is_some_and(|ip| !ip.trim().is_empty());
                                if has_ip {
                                    break;
                                }
                                tokio::time::sleep(Duration::from_millis(100)).await;
                                latest_map = driver.collect_info(&[cfg_clone.instance_id]).await.ok();
                            }
                        }
                        Ok::<_, anyhow::Error>(latest_map)
                    })
                    .await;

                if !svc.single_tun.is_current(gen_id) {
                    let drv = svc.engine.driver();
                    drop(shared_tokio_runtime().spawn(async move {
                        let _ = drv.stop_instance(id).await;
                    }));
                    return;
                }

                match prestart {
                    Ok(Ok(maybe_map)) => {
                        let mut bootstrap_cfg = cfg.clone();
                        if let Some(ref map) = maybe_map
                            && let Some(info) = map.get(&id)
                        {
                            if let Some(ref leased_ip) = info.node_info.virtual_ipv4
                                && !leased_ip.trim().is_empty()
                            {
                                bootstrap_cfg.ipv4 = Some(leased_ip.clone());
                            }
                            for sr in &info.subnet_routes {
                                let cidr = sr.mapped_cidr.as_ref().unwrap_or(&sr.cidr);
                                if !bootstrap_cfg.routes.contains(cidr) {
                                    bootstrap_cfg.routes.push(cidr.clone());
                                }
                            }
                        }
                        let vpn_bootstrap_toml = generate_toml(&bootstrap_cfg, false);
                        if let Err(err) = svc.platform.begin_vpn_auth(
                            &attempt,
                            &vpn_bootstrap_toml,
                            &split_policy,
                        ) {
                            let drv = svc.engine.driver();
                            drop(shared_tokio_runtime().spawn(async move {
                                let _ = drv.stop_instance(id).await;
                            }));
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
                        if !svc.single_tun.is_current(gen_id) {
                            let drv = svc.engine.driver();
                            drop(shared_tokio_runtime().spawn(async move {
                                let _ = drv.stop_instance(id).await;
                            }));
                            return;
                        }
                        store.set_instance_state(id, ConnectionState::Connecting);
                        Ok((Ok(()), maybe_map))
                    }
                    Ok(Err(e)) => Ok((Err(e), None)),
                    Err(je) => Err(je),
                }
            } else {
                if needs_os_auth {
                    if let Err(err) =
                        svc.platform.begin_vpn_auth(&attempt, &toml_text, &split_policy)
                    {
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
                    if is_sim {
                        timer(Duration::from_millis(60)).await;
                    }
                    if !svc.single_tun.is_current(gen_id) {
                        return;
                    }
                    store.set_instance_state(id, ConnectionState::Connecting);
                }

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

                // Zero artificial delay on the real EmbeddedEasyTierDriver; keep a brief 160ms
                // window only on SimulatedPreview so headless tests can assert & cancel Connecting.
                if is_sim {
                    timer(Duration::from_millis(160)).await;
                }
                start_handle.await
            };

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
        self.set_extension_hosted(id, false);
        let gen_id = svc.single_tun.cancel_or_stop(id);
        let _ = svc.platform.cancel_or_stop_vpn(id, gen_id);
        self.set_instance_state(id, ConnectionState::Disconnected);
        self.sync_platform_live_status();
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
        let was_ext = self.is_extension_hosted(id);
        self.set_extension_hosted(id, false);
        let gen_id = svc.single_tun.cancel_or_stop(id);
        self.set_instance_state(id, ConnectionState::Disconnecting);
        let _ = svc.platform.cancel_or_stop_vpn(id, gen_id);

        let is_sim = svc.engine.driver_kind().is_simulated();
        self.spawn_app(async move {
            if !was_ext {
                let driver = svc.engine.driver();
                let stop_handle = shared_tokio_runtime().spawn(async move {
                    driver.stop_instance(id).await
                });
                if is_sim {
                    timer(Duration::from_millis(80)).await;
                }
                let _ = stop_handle.await;
            } else if is_sim {
                timer(Duration::from_millis(80)).await;
            } else {
                timer(Duration::from_millis(40)).await;
            }

            batch(|| {
                store.set_instance_state(id, ConnectionState::Disconnected);
                store.runtime_infos.update(|map| {
                    map.remove(&id);
                });
                store.traffic_history.update(|map| {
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
        self.close_modal();
        self.select_profile(to_id);
        let store = *self;
        let svc = self.svc();
        let was_ext = self.is_extension_hosted(from_id);
        self.set_extension_hosted(from_id, false);
        let gen_id = svc.single_tun.cancel_or_stop(from_id);
        self.set_instance_state(from_id, ConnectionState::Disconnecting);
        let _ = svc.platform.cancel_or_stop_vpn(from_id, gen_id);

        let is_sim = svc.engine.driver_kind().is_simulated();
        self.spawn_app(async move {
            if !was_ext {
                let driver = svc.engine.driver();
                let _ = shared_tokio_runtime()
                    .spawn(async move { driver.stop_instance(from_id).await })
                    .await;
            }
            if is_sim {
                timer(Duration::from_millis(80)).await;
            }
            batch(|| {
                store.set_instance_state(from_id, ConnectionState::Disconnected);
                store.runtime_infos.update(|map| {
                    map.remove(&from_id);
                });
                store.traffic_history.update(|map| {
                    map.remove(&from_id);
                });
            });
            store.sync_platform_live_status();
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
        if self.is_extension_hosted(id) {
            let _ = svc.platform.notify_network_roam(id, &toml_text);
            self.pending_reconnect_ids.update(|set| {
                set.remove(&id);
            });
            return;
        }
        let is_sim = svc.engine.driver_kind().is_simulated();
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
            if is_sim {
                timer(Duration::from_millis(80)).await;
            }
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
        let svc = self.svc();
        let active_ids: Vec<Uuid> = self
            .runtime_states
            .get_untracked()
            .iter()
            .filter(|(_, s)| s.is_active_or_transitioning())
            .map(|(id, _)| *id)
            .collect();
        let driver = svc.engine.driver();
        for id in active_ids {
            if self.is_extension_hosted(id) {
                self.set_extension_hosted(id, false);
                let gen_id = svc.single_tun.cancel_or_stop(id);
                let _ = svc.platform.cancel_or_stop_vpn(id, gen_id);
                continue;
            }
            let drv = driver.clone();
            shared_tokio_runtime().block_on(async move {
                let _ = tokio::time::timeout(Duration::from_millis(150), drv.stop_instance(id)).await;
            });
        }
    }

    pub fn clear_orphan_recovery_fence(&self) {
        let _ = self.svc().platform.clear_orphan_fence();
        self.orphan_recovery.set(OrphanRecoveryStatus::Clean);
        self.close_modal();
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

            // 2. Subscribe to HarmonyOS / Mobile host events (`antiPeep`, `vpnConnecting`,
            //    `vpnReady`, `vpnTelemetry`, `vpnStopped`, `vpnError`, `qrScanResult`,
            //    and cross-platform `easytier.importConfig`).
            if self.target_platform.is_harmonyos() {
                let platform_ref = svc.platform.clone();
                let platform_err_ref = svc.platform.clone();
                let platform_stop_ref = svc.platform.clone();
                let single_tun_connecting = svc.single_tun.clone();
                let single_tun_ready = svc.single_tun.clone();
                let single_tun_telem = svc.single_tun.clone();
                let single_tun_stop = svc.single_tun.clone();
                let single_tun_err = svc.single_tun.clone();

                crate::platform::harmonyos::HarmonyOsBridge::attach_host_listeners(
                    crate::platform::harmonyos::HarmonyHostCallbacks {
                        on_anti_peep: Box::new(move |active| {
                            store.anti_peep_active.set(active);
                        }),
                        on_vpn_connecting: Box::new(move |maybe_id, maybe_gen| {
                            let target_id = maybe_id
                                .or_else(|| single_tun_connecting.active_instance())
                                .or_else(|| store.selected_id.get_untracked());
                            if let Some(id) = target_id {
                                if let Some(g) = maybe_gen
                                    && !single_tun_connecting.is_current(g)
                                {
                                    return;
                                }
                                if matches!(
                                    store.connection_state_untracked(id),
                                    ConnectionState::Authorizing
                                ) {
                                    store.set_instance_state(id, ConnectionState::Connecting);
                                }
                            }
                        }),
                        on_vpn_ready: Box::new(move |ev| {
                            let _ = platform_ref.acknowledge_vpn_lifecycle_settled();
                            store.orphan_recovery.set(OrphanRecoveryStatus::Clean);
                            store.suppress_watchdog_self_vpn_flaps();
                            let is_ext = ev.engine_mode.as_deref() == Some("extension-embedded")
                                || ev.engine_mode.as_deref() != Some("ui-inprocess");
                            if is_ext {
                                let target_id = ev
                                    .instance_id
                                    .or_else(|| single_tun_ready.active_instance())
                                    .or_else(|| store.selected_id.get_untracked());
                                let Some(id) = target_id else {
                                    return;
                                };
                                let cur_state = store.connection_state_untracked(id);
                                if matches!(
                                    cur_state,
                                    ConnectionState::Disconnected | ConnectionState::Disconnecting
                                ) {
                                    return;
                                }
                                let gen_id = ev
                                    .generation
                                    .unwrap_or_else(|| single_tun_ready.current_generation());
                                single_tun_ready.mark_connected(id, gen_id);
                                store.set_extension_hosted(id, true);

                                if let Some(info) = ev.telemetry {
                                    let next_state = if info.state.is_connected() {
                                        info.state.clone()
                                    } else {
                                        ConnectionState::Connected {
                                            health: HealthState::Healthy,
                                        }
                                    };
                                    store.set_instance_state(id, next_state);
                                    store.ingest_instance_snapshot(id, info);
                                } else {
                                    store.set_instance_state(
                                        id,
                                        ConnectionState::Connected {
                                            health: HealthState::Healthy,
                                        },
                                    );
                                }
                                store.push_app_log(
                                    LogLevel::Info,
                                    Some(id),
                                    format!(
                                        "HarmonyOS :vpn tunnel ready (mode={}, ip={})",
                                        ev.engine_mode
                                            .as_deref()
                                            .unwrap_or("extension-embedded"),
                                        ev.virtual_ipv4.as_deref().unwrap_or("pending-dhcp")
                                    ),
                                );
                                store.sync_platform_live_status();
                                if try_os().is_some() {
                                    haptic(Haptic::Notification(HapticNotification::Success));
                                }
                            } else {
                                store.handle_host_vpn_ready(
                                    "HarmonyOS VpnExtensionAbility",
                                    ev.instance_id,
                                    ev.generation,
                                    ev.tun_fd,
                                    ev.telemetry,
                                );
                            }
                        }),
                        on_vpn_telemetry: Box::new(move |maybe_id, info| {
                            let id = maybe_id.unwrap_or(info.instance_id);
                            let cur = store.connection_state_untracked(id);
                            if matches!(
                                cur,
                                ConnectionState::Disconnected | ConnectionState::Disconnecting
                            ) {
                                return;
                            }
                            store.set_extension_hosted(id, true);
                            let gen_id = single_tun_telem.current_generation();
                            single_tun_telem.mark_connected(id, gen_id);
                            if cur.is_busy() {
                                let initial = if info.state.is_connected() {
                                    info.state.clone()
                                } else {
                                    ConnectionState::Connected {
                                        health: HealthState::Healthy,
                                    }
                                };
                                store.set_instance_state(id, initial);
                            }
                            store.ingest_instance_snapshot(id, info);
                            store.sync_platform_live_status();
                        }),
                        on_vpn_stopped: Box::new(move |maybe_id, reason| {
                            let _ = platform_stop_ref.acknowledge_vpn_lifecycle_settled();
                            store.orphan_recovery.set(OrphanRecoveryStatus::Clean);
                            let target_id = maybe_id
                                .or_else(|| single_tun_stop.active_instance())
                                .or_else(|| store.selected_id.get_untracked());
                            if let Some(id) = target_id {
                                store.handle_external_vpn_stopped(
                                    id,
                                    reason,
                                    "HarmonyOS :vpn extension",
                                );
                            }
                            store.sync_platform_live_status();
                        }),
                        on_vpn_error: Box::new(move |maybe_id, message| {
                            let _ = platform_err_ref.acknowledge_vpn_lifecycle_settled();
                            store.orphan_recovery.set(OrphanRecoveryStatus::Clean);
                            let target_id = maybe_id
                                .or_else(|| single_tun_err.active_instance())
                                .or_else(|| store.selected_id.get_untracked());
                            if let Some(id) = target_id {
                                store.set_extension_hosted(id, false);
                                let _ = single_tun_err.cancel_or_stop(id);
                                batch(|| {
                                    store.set_instance_state(
                                        id,
                                        ConnectionState::Error(StructuredError::new(
                                            "OHOS_VPN_ERROR",
                                            message.clone(),
                                            format!("HarmonyOS VPN 异常：{message}"),
                                        )),
                                    );
                                    store.runtime_infos.update(|map| {
                                        map.remove(&id);
                                    });
                                    store.traffic_history.update(|map| {
                                        map.remove(&id);
                                    });
                                });
                            }
                            store.push_app_log(LogLevel::Error, target_id, message);
                            store.sync_platform_live_status();
                        }),
                        on_qr_scan_result: Box::new(move |payload| {
                            store.handle_incoming_text(payload);
                        }),
                    },
                );
            } else if !self.target_platform.is_desktop_shell() {
                let single_tun_mob_telem = svc.single_tun.clone();
                let single_tun_mob_stop = svc.single_tun.clone();
                let single_tun_mob_err = svc.single_tun.clone();
                crate::platform::mobile::attach_mobile_host_listeners(
                    crate::platform::mobile::MobileHostCallbacks {
                        on_vpn_ready: Box::new(
                            move |maybe_id, maybe_gen, maybe_tun_fd, maybe_telem| {
                                store.handle_host_vpn_ready(
                                    "Mobile VPN bridge",
                                    maybe_id,
                                    maybe_gen,
                                    maybe_tun_fd,
                                    maybe_telem,
                                );
                            },
                        ),
                        on_vpn_telemetry: Box::new(move |maybe_id, info| {
                            let id = maybe_id.unwrap_or(info.instance_id);
                            let cur = store.connection_state_untracked(id);
                            if matches!(
                                cur,
                                ConnectionState::Disconnected | ConnectionState::Disconnecting
                            ) {
                                return;
                            }
                            if matches!(store.target_platform, TargetPlatform::Ios) {
                                store.set_extension_hosted(id, true);
                            }
                            let gen_id = single_tun_mob_telem.current_generation();
                            single_tun_mob_telem.mark_connected(id, gen_id);
                            if cur.is_busy() {
                                let initial = if info.state.is_connected() {
                                    info.state.clone()
                                } else {
                                    ConnectionState::Connected {
                                        health: HealthState::Healthy,
                                    }
                                };
                                store.set_instance_state(id, initial);
                            }
                            store.ingest_instance_snapshot(id, info);
                            store.sync_platform_live_status();
                        }),
                        on_vpn_stopped: Box::new(move |maybe_id, reason| {
                            let target_id = maybe_id
                                .or_else(|| single_tun_mob_stop.active_instance())
                                .or_else(|| store.selected_id.get_untracked());
                            if let Some(id) = target_id {
                                store.handle_external_vpn_stopped(
                                    id,
                                    reason,
                                    "Mobile VPN tunnel",
                                );
                            }
                            store.sync_platform_live_status();
                        }),
                        on_vpn_error: Box::new(move |maybe_id, message| {
                            let target_id = maybe_id
                                .or_else(|| single_tun_mob_err.active_instance())
                                .or_else(|| store.selected_id.get_untracked());
                            if let Some(id) = target_id {
                                store.set_extension_hosted(id, false);
                                let _ = single_tun_mob_err.cancel_or_stop(id);
                                batch(|| {
                                    store.set_instance_state(
                                        id,
                                        ConnectionState::Error(StructuredError::new(
                                            "MOBILE_VPN_ERROR",
                                            message.clone(),
                                            format!("系统 VPN 异常：{message}"),
                                        )),
                                    );
                                    store.runtime_infos.update(|map| {
                                        map.remove(&id);
                                    });
                                    store.traffic_history.update(|map| {
                                        map.remove(&id);
                                    });
                                });
                            }
                            store.push_app_log(LogLevel::Error, target_id, message);
                            store.sync_platform_live_status();
                        }),
                        on_qr_scan_result: Box::new(move |payload| {
                            store.handle_incoming_text(payload);
                        }),
                    },
                );
            }

            on_host_event("easytier.installedAppsResult", move |val| {
                store.installed_apps.set(parse_installed_apps_reply(val));
            });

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

                // Enforce HarmonyOS/iOS 60s first-use VPN authorization Pending-Promise deadline
                if let Some((auth_id, auth_gen)) = svc.single_tun.timed_out_auth_instance()
                    && matches!(
                        store.connection_state_untracked(auth_id),
                        ConnectionState::Authorizing
                    )
                {
                    store.set_extension_hosted(auth_id, false);
                    let next_gen = svc.single_tun.cancel_or_stop(auth_id);
                    let _ = svc.platform.cancel_or_stop_vpn(auth_id, next_gen);
                    store.set_instance_state(
                        auth_id,
                        ConnectionState::Error(StructuredError::new(
                            "VPN_AUTH_TIMEOUT",
                            format!("System VPN authorization timed out (gen {auth_gen})"),
                            "系统 VPN 授权等待超过 60 秒，请重新点击连接并在系统弹窗中允许。",
                        )),
                    );
                    store.push_app_log(
                        LogLevel::Warn,
                        Some(auth_id),
                        "VPN authorization Pending-Promise timed out after 60s",
                    );
                    store.sync_platform_live_status();
                }

                let active_ids: Vec<Uuid> = store
                    .runtime_states
                    .get_untracked()
                    .iter()
                    .filter(|(_, st)| st.is_connected())
                    .map(|(id, _)| *id)
                    .collect();

                if !active_ids.is_empty() {
                    let (ext_ids, local_ids): (Vec<Uuid>, Vec<Uuid>) = active_ids
                        .into_iter()
                        .partition(|id| store.is_extension_hosted(*id));

                    if !local_ids.is_empty() {
                        let driver = svc.engine.driver();
                        if let Ok(Ok(map)) = shared_tokio_runtime()
                            .spawn(async move { driver.collect_info(&local_ids).await })
                            .await
                        {
                            for (id, info) in map {
                                store.ingest_instance_snapshot(id, info);
                            }
                        }
                    }

                    // For out-of-process `:vpn` extension instances, telemetry arrives via 1Hz
                    // `easytier.vpnTelemetry`; re-evaluate staleness if `:vpn` goes silent >5s.
                    if !ext_ids.is_empty() {
                        let current_infos = store.runtime_infos.get_untracked();
                        for id in ext_ids {
                            if let Some(mut existing) = current_infos.get(&id).cloned() {
                                let was_stale = matches!(
                                    existing.state,
                                    ConnectionState::Connected {
                                        health: HealthState::Stale { .. }
                                    }
                                );
                                apply_stale_heartbeat_guard(&mut existing);
                                let now_stale = matches!(
                                    existing.state,
                                    ConnectionState::Connected {
                                        health: HealthState::Stale { .. }
                                    }
                                );
                                if now_stale && !was_stale {
                                    store.ingest_instance_snapshot(id, existing);
                                }
                            }
                        }
                    }

                    store.sync_platform_live_status();
                }

                // Drain core/tunnel logs into unified LogStore
                let drained = svc.engine.sync_driver_logs();
                if !drained.is_empty()
                    && let Ok(mut ls) = svc.log_store.lock()
                {
                    let drained_count = drained.len();
                    for e in drained {
                        ls.push(e.level, e.source, e.instance_id, e.message);
                    }
                    if !store.log_paused.get_untracked() {
                        let all = ls.filter("", &[], None, None);
                        store.log_entries.set(all);
                    } else {
                        store
                            .log_paused_pending
                            .update(|n| *n = n.saturating_add(drained_count));
                    }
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
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let field_errs = validation_report_to_field_map(&validation, is_zh);
        batch(|| {
            self.selected_id.set(Some(id));
            self.editor_draft.set(Some(cfg));
            self.editor_toml_text.set(toml_text);
            self.editor_toml_error.set(None);
            self.editor_dirty.set(false);
            self.editor_validation.set(validation);
            self.editor_field_errors.set(field_errs);
            self.editor_tab.set(EditorTab::Basic);
            self.editor_open.set(true);
            self.hero_menu_open.set(false);
            self.close_modal();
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
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let field_errs = validation_report_to_field_map(&validation, is_zh);
        batch(|| {
            self.editor_draft.set(Some(draft));
            self.editor_toml_text.set(toml_text);
            self.editor_toml_error.set(None);
            self.editor_dirty.set(true);
            self.editor_validation.set(validation);
            self.editor_field_errors.set(field_errs);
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
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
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
                let field_errs = validation_report_to_field_map(&validation, is_zh);
                batch(|| {
                    self.editor_draft.set(Some(parsed));
                    self.editor_toml_error.set(None);
                    self.editor_validation.set(validation);
                    self.editor_field_errors.set(field_errs);
                });
            }
            Err(err) => {
                let err_str = err.to_string();
                self.editor_toml_error.set(Some(err_str.clone()));
                self.editor_field_errors.update(|m| {
                    m.insert("toml".to_string(), err_str);
                });
            }
        }
    }

    /// Requests saving the current editor draft (prompts if running, else saves directly).
    pub fn request_save_editor(&self) {
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        if let Some(err) = self.editor_toml_error.get_untracked() {
            self.editor_field_errors.update(|m| {
                m.insert("toml".to_string(), err.clone());
            });
            self.editor_tab.set(EditorTab::Toml);
            let msg = if is_zh {
                format!("请查看标红项：TOML 配置源码（{err}）")
            } else {
                format!("Please check highlighted field: TOML Source ({err})")
            };
            self.show_toast("toml-err", ToastKind::Warn, msg);
            return;
        }
        let Some(draft) = self.editor_draft.get_untracked() else {
            return;
        };
        if draft.permission.is_read_only() {
            return;
        }
        let report = draft.validate(self.target_platform.os_hint());
        let field_errs = validation_report_to_field_map(&report, is_zh);
        self.editor_validation.set(report.clone());
        self.editor_field_errors.set(field_errs.clone());
        if !report.is_valid() {
            if let Some(first_tab) = first_editor_tab_for_errors(&field_errs) {
                self.editor_tab.set(first_tab);
            }
            let labels = summarize_editor_error_labels(&field_errs, is_zh);
            let msg = if is_zh {
                format!("请查看标红项：{labels}")
            } else {
                format!("Please check highlighted fields: {labels}")
            };
            self.show_toast("save-invalid", ToastKind::Warn, msg);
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
            self.editor_field_errors.set(BTreeMap::new());
            self.editor_open.set(false);
            self.close_modal();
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
        if was_running && !reconnect_now {
            let tip = if self.settings.get_untracked().language == Language::ZhCn {
                "配置已保存，重新连接后生效"
            } else {
                "Configuration saved; reconnect to apply"
            };
            self.show_toast("pending-reconnect", ToastKind::Info, tip);
        } else {
            self.show_toast("save-config", ToastKind::Success, self.t_untracked("toast.saved"));
        }

        if was_running && reconnect_now {
            if self.is_extension_hosted(id) || self.uses_out_of_process_vpn_extension(&draft) {
                // Full stop + connect cycle ensures `:vpn` recreates `vpn-tun` with updated
                // addresses/routes/TOML AND handles `enable_tun: true <-> false` mode switches!
                self.perform_tunnel_switch(id, id);
            } else {
                self.soft_reconnect(id);
            }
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
            self.editor_field_errors.set(BTreeMap::new());
            self.editor_open.set(false);
            self.close_modal();
            if matches!(self.phone_stack.get_untracked().last(), Some(PhoneRoute::Editor { .. })) {
                self.phone_stack.set(vec![PhoneRoute::Root]);
            }
        });
    }

    // ------------------------------------------------------------------------
    // Profile CRUD, 7-Way Import & Validated Forms (Official v2.7.2, Zero Snapshots)
    // ------------------------------------------------------------------------

    /// Validated submission for `+ 新建 -> 新建网络` (`QuickCreate`).
    /// Field keys: `"qc_name"`, `"qc_peer"`, `"qc_ipv4"`.
    pub fn submit_quick_create(
        &self,
        network_name: &str,
        network_secret: &str,
        peer_uri: &str,
        dhcp: bool,
        static_ipv4: &str,
        connect_now: bool,
    ) -> Result<Uuid, Vec<(String, String)>> {
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let mut errors = Vec::new();
        let mut bad_labels = Vec::new();

        let name_trimmed = network_name.trim();
        if name_trimmed.is_empty() {
            errors.push((
                "qc_name".to_string(),
                if is_zh {
                    "请填写网络名称".to_string()
                } else {
                    "Please enter a network name".to_string()
                },
            ));
            bad_labels.push(if is_zh {
                "网络名称".to_string()
            } else {
                "Network Name".to_string()
            });
        }

        let peer_trimmed = peer_uri.trim();
        let mut parsed_peers = Vec::new();
        if !peer_trimmed.is_empty() {
            match validate_peer_uri_str(peer_trimmed, is_zh) {
                Ok(u) => parsed_peers.push(easytier_gui_core::PeerConfig::new(u)),
                Err(reason) => {
                    errors.push(("qc_peer".to_string(), reason));
                    bad_labels.push(if is_zh {
                        "初始节点地址".to_string()
                    } else {
                        "Initial Peer URI".to_string()
                    });
                }
            }
        }

        let ip_trimmed = static_ipv4.trim();
        if !dhcp {
            if ip_trimmed.is_empty() {
                errors.push((
                    "qc_ipv4".to_string(),
                    if is_zh {
                        "关闭 DHCP 时请填写静态虚拟 IPv4（如 10.126.126.10/24）".to_string()
                    } else {
                        "Enter a static IPv4 CIDR (e.g. 10.126.126.10/24) when DHCP is off"
                            .to_string()
                    },
                ));
                bad_labels.push(if is_zh {
                    "静态虚拟 IPv4".to_string()
                } else {
                    "Static Virtual IPv4".to_string()
                });
            } else if easytier_gui_core::parse_ipv4_inet(ip_trimmed).is_err() {
                errors.push((
                    "qc_ipv4".to_string(),
                    if is_zh {
                        "请输入有效的 IPv4/掩码，例如 10.126.126.10/24".to_string()
                    } else {
                        "Invalid IPv4 CIDR (example: 10.126.126.10/24)".to_string()
                    },
                ));
                bad_labels.push(if is_zh {
                    "静态虚拟 IPv4".to_string()
                } else {
                    "Static Virtual IPv4".to_string()
                });
            }
        }

        if !errors.is_empty() {
            self.record_modal_validation_failure(&errors, &bad_labels, is_zh);
            return Err(errors);
        }

        let mut cfg = NetworkConfig::new_blank(name_trimmed);
        cfg.instance_name = name_trimmed.to_string();
        cfg.display_name = Some(name_trimmed.to_string());
        cfg.network_name = name_trimmed.to_string();
        cfg.network_secret = Some(network_secret.trim().to_string());
        cfg.peers = parsed_peers;
        if dhcp {
            cfg.dhcp = easytier_gui_core::DhcpMode::Enabled;
            cfg.ipv4 = None;
        } else {
            cfg.dhcp = easytier_gui_core::DhcpMode::Disabled;
            cfg.ipv4 = Some(ip_trimmed.to_string());
        }
        Ok(self.create_profile(cfg, connect_now))
    }

    /// Validated submission for `+ 新建 -> 剪贴板/文件` (`Clipboard`).
    /// Field key: `"clip_text"`.
    pub fn submit_clipboard_import(
        &self,
        raw_text: &str,
        connect_now: bool,
    ) -> Result<(), Vec<(String, String)>> {
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let trimmed = raw_text.trim();
        if trimmed.is_empty() {
            let errors = vec![(
                "clip_text".to_string(),
                if is_zh {
                    "请粘贴 easytier:// 分享链接、CLI 命令或 TOML 配置文本".to_string()
                } else {
                    "Paste an easytier:// URI, CLI command, or TOML config".to_string()
                },
            )];
            let labels = vec![if is_zh {
                "导入内容".to_string()
            } else {
                "Import Text".to_string()
            }];
            self.record_modal_validation_failure(&errors, &labels, is_zh);
            return Err(errors);
        }
        match self.parse_import_text(trimmed) {
            Ok(payload) => {
                if let Some(cfg) = payload.config {
                    self.create_profile(cfg, connect_now || payload.auto_connect);
                    Ok(())
                } else if !payload.derp_uris.is_empty() {
                    let mut cfg = NetworkConfig::new_blank("derp-imported");
                    cfg.peers = payload
                        .derp_uris
                        .into_iter()
                        .map(easytier_gui_core::PeerConfig::new)
                        .collect();
                    self.create_profile(cfg, connect_now || payload.auto_connect);
                    Ok(())
                } else {
                    let errors = vec![(
                        "clip_text".to_string(),
                        if is_zh {
                            "未识别到有效的网络配置内容".to_string()
                        } else {
                            "No valid network configuration recognized".to_string()
                        },
                    )];
                    let labels = vec![if is_zh {
                        "导入内容".to_string()
                    } else {
                        "Import Text".to_string()
                    }];
                    self.record_modal_validation_failure(&errors, &labels, is_zh);
                    Err(errors)
                }
            }
            Err(err) => {
                if let Ok((cfg, _)) = parse_toml(trimmed) {
                    self.create_profile(cfg, connect_now);
                    Ok(())
                } else {
                    let errors = vec![(
                        "clip_text".to_string(),
                        if is_zh {
                            format!("配置格式无法解析：{err}")
                        } else {
                            format!("Failed to parse config: {err}")
                        },
                    )];
                    let labels = vec![if is_zh {
                        "导入内容".to_string()
                    } else {
                        "Import Text".to_string()
                    }];
                    self.record_modal_validation_failure(&errors, &labels, is_zh);
                    Err(errors)
                }
            }
        }
    }

    /// Validated submission for `+ 新建 -> 临时凭证` (`TempCredential`).
    /// Field keys: `"cred_name"`, `"cred_secret"`, `"cred_peer"`.
    pub fn submit_temp_credential(
        &self,
        network_name: &str,
        credential_secret: &str,
        peer_uri: &str,
        connect_now: bool,
    ) -> Result<Uuid, Vec<(String, String)>> {
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let mut errors = Vec::new();
        let mut bad_labels = Vec::new();

        let name_trimmed = network_name.trim();
        if name_trimmed.is_empty() {
            errors.push((
                "cred_name".to_string(),
                if is_zh {
                    "请填写目标网络名称".to_string()
                } else {
                    "Please enter the target network name".to_string()
                },
            ));
            bad_labels.push(if is_zh {
                "网络名称".to_string()
            } else {
                "Network Name".to_string()
            });
        }

        let sec_trimmed = credential_secret.trim();
        if sec_trimmed.is_empty() {
            errors.push((
                "cred_secret".to_string(),
                if is_zh {
                    "请粘贴管理员签发的临时凭证私钥".to_string()
                } else {
                    "Please enter the issued temporary credential key".to_string()
                },
            ));
            bad_labels.push(if is_zh {
                "凭证密钥".to_string()
            } else {
                "Credential Key".to_string()
            });
        }

        let peer_trimmed = peer_uri.trim();
        let mut peer_uris = Vec::new();
        if !peer_trimmed.is_empty() {
            match validate_peer_uri_str(peer_trimmed, is_zh) {
                Ok(u) => peer_uris.push(u),
                Err(reason) => {
                    errors.push(("cred_peer".to_string(), reason));
                    bad_labels.push(if is_zh {
                        "接入节点地址".to_string()
                    } else {
                        "Bootstrap Peer URI".to_string()
                    });
                }
            }
        }

        if !errors.is_empty() {
            self.record_modal_validation_failure(&errors, &bad_labels, is_zh);
            return Err(errors);
        }

        let cfg = NetworkConfig::new_temp_credential(name_trimmed, sec_trimmed, peer_uris);
        Ok(self.create_profile(cfg, connect_now))
    }

    /// Validated submission for `+ 新建 -> Web` (`ConfigServer`).
    /// Field key: `"cfg_srv_url"`.
    pub fn submit_config_server(&self, server_url: &str) -> Result<(), Vec<(String, String)>> {
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let trimmed = server_url.trim();
        let normalized = if trimmed.contains("://") {
            trimmed.to_string()
        } else if !trimmed.is_empty() {
            format!("udp://{trimmed}")
        } else {
            String::new()
        };
        let valid = !normalized.is_empty()
            && url::Url::parse(&normalized)
                .ok()
                .is_some_and(|u| u.host_str().is_some_and(|h| !h.is_empty()));
        if !valid {
            let errors = vec![(
                "cfg_srv_url".to_string(),
                if is_zh {
                    "请填写有效的控制台地址，例如 udp://x.x.x.x:22020/<用户名>"
                        .to_string()
                } else {
                    "Enter a valid config server URL (e.g. udp://host:22020/user)".to_string()
                },
            )];
            let labels = vec![if is_zh {
                "Web 控制台地址".to_string()
            } else {
                "Config Server URL".to_string()
            }];
            self.record_modal_validation_failure(&errors, &labels, is_zh);
            return Err(errors);
        }
        self.close_modal();
        self.connect_config_server(trimmed.to_string());
        Ok(())
    }

    /// Validated submission for `AddWgClient` modal.
    /// Field keys: `"wg_name"`, `"wg_ip"`.
    pub fn submit_add_wg_client(
        &self,
        instance_id: Uuid,
        client_name: &str,
        virtual_ip: &str,
        groups_csv: &str,
    ) -> Result<(), Vec<(String, String)>> {
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let mut errors = Vec::new();
        let mut bad_labels = Vec::new();

        let name_trimmed = client_name.trim();
        if name_trimmed.is_empty() {
            errors.push((
                "wg_name".to_string(),
                if is_zh {
                    "请填写客户端设备名称".to_string()
                } else {
                    "Please enter a client device name".to_string()
                },
            ));
            bad_labels.push(if is_zh {
                "客户端名称".to_string()
            } else {
                "Client Name".to_string()
            });
        } else if self
            .profile_by_id_untracked(instance_id)
            .is_some_and(|p| p.vpn_portal.clients.iter().any(|c| c.name == name_trimmed))
        {
            errors.push((
                "wg_name".to_string(),
                if is_zh {
                    "该客户端名称已存在，请换用其他名称".to_string()
                } else {
                    "A client with this name already exists".to_string()
                },
            ));
            bad_labels.push(if is_zh {
                "客户端名称".to_string()
            } else {
                "Client Name".to_string()
            });
        }

        let ip_trimmed = virtual_ip.trim();
        if ip_trimmed.is_empty() || easytier_gui_core::parse_ipv4_inet(ip_trimmed).is_err() {
            errors.push((
                "wg_ip".to_string(),
                if is_zh {
                    "请填写有效的客户端虚拟 IPv4（如 10.126.126.105/24）".to_string()
                } else {
                    "Enter a valid client virtual IPv4 CIDR (e.g. 10.126.126.105/24)".to_string()
                },
            ));
            bad_labels.push(if is_zh {
                "分配虚拟 IP".to_string()
            } else {
                "Virtual IPv4".to_string()
            });
        }

        if !errors.is_empty() {
            self.record_modal_validation_failure(&errors, &bad_labels, is_zh);
            return Err(errors);
        }

        let groups = groups_csv
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        self.add_wg_client(
            instance_id,
            VpnPortalClientConfig {
                name: name_trimmed.to_string(),
                virtual_ip: ip_trimmed.to_string(),
                groups,
            },
        );
        Ok(())
    }

    /// Validated submission for `ServiceInstall` modal.
    /// Field keys: `"svc_cfg_dir"`, `"svc_rpc"`, `"svc_log_dir"`.
    pub fn submit_service_install(
        &self,
        config_dir: &str,
        rpc_portal: &str,
        log_dir: &str,
    ) -> Result<(), Vec<(String, String)>> {
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let mut errors = Vec::new();
        let mut bad_labels = Vec::new();

        if config_dir.trim().is_empty() {
            errors.push((
                "svc_cfg_dir".to_string(),
                if is_zh {
                    "请填写服务配置目录路径".to_string()
                } else {
                    "Please enter a service config directory".to_string()
                },
            ));
            bad_labels.push(if is_zh {
                "配置目录".to_string()
            } else {
                "Config Directory".to_string()
            });
        }
        if rpc_portal.trim().is_empty() || !rpc_portal.contains(':') {
            errors.push((
                "svc_rpc".to_string(),
                if is_zh {
                    "请填写有效的 RPC 监听地址（如 127.0.0.1:15888）".to_string()
                } else {
                    "Enter a valid host:port (e.g. 127.0.0.1:15888)".to_string()
                },
            ));
            bad_labels.push("RPC Portal".to_string());
        }
        if log_dir.trim().is_empty() {
            errors.push((
                "svc_log_dir".to_string(),
                if is_zh {
                    "请填写服务日志目录路径".to_string()
                } else {
                    "Please enter a service log directory".to_string()
                },
            ));
            bad_labels.push(if is_zh {
                "日志目录".to_string()
            } else {
                "Log Directory".to_string()
            });
        }

        if !errors.is_empty() {
            self.record_modal_validation_failure(&errors, &bad_labels, is_zh);
            return Err(errors);
        }

        self.close_modal();
        self.run_service_op(ServiceOp::Install {
            config_dir: config_dir.trim().to_string(),
            rpc_portal: rpc_portal.trim().to_string(),
            log_dir: log_dir.trim().to_string(),
        });
        Ok(())
    }

    /// Validated submission for `RenameProfile` modal.
    /// Field key: `"rename_input"`.
    pub fn submit_rename_profile(
        &self,
        id: Uuid,
        new_name: &str,
    ) -> Result<(), Vec<(String, String)>> {
        let is_zh = self.settings.get_untracked().language == Language::ZhCn;
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            let errors = vec![(
                "rename_input".to_string(),
                if is_zh {
                    "显示名称不能为空".to_string()
                } else {
                    "Display name cannot be empty".to_string()
                },
            )];
            let labels = vec![if is_zh {
                "显示名称".to_string()
            } else {
                "Display Name".to_string()
            }];
            self.record_modal_validation_failure(&errors, &labels, is_zh);
            return Err(errors);
        }
        self.rename_profile(id, trimmed.to_string());
        Ok(())
    }

    pub fn modal_field_error(&self, field: &str) -> Option<String> {
        self.modal_field_errors.with(|m| m.get(field).cloned())
    }

    pub fn clear_modal_field_error(&self, field: &str) {
        if self.modal_field_errors.with_untracked(|m| m.contains_key(field)) {
            self.modal_field_errors.update(|m| {
                m.remove(field);
            });
        }
    }

    pub fn clear_all_modal_field_errors(&self) {
        if !self.modal_field_errors.with_untracked(|m| m.is_empty()) {
            self.modal_field_errors.set(BTreeMap::new());
        }
    }

    pub fn editor_field_error(&self, field: &str) -> Option<String> {
        self.editor_field_errors.with(|m| m.get(field).cloned())
    }

    pub fn clear_editor_field_error(&self, field: &str) {
        if self.editor_field_errors.with_untracked(|m| m.contains_key(field)) {
            self.editor_field_errors.update(|m| {
                m.remove(field);
            });
        }
    }

    pub fn editor_tab_has_errors(&self, tab: EditorTab) -> bool {
        self.editor_field_errors
            .with(|m| m.keys().any(|k| map_editor_field_to_tab(k) == tab))
    }

    pub fn first_invalid_editor_tab(&self) -> Option<EditorTab> {
        self.editor_field_errors
            .with_untracked(first_editor_tab_for_errors)
    }

    fn record_modal_validation_failure(
        &self,
        errors: &[(String, String)],
        bad_labels: &[String],
        is_zh: bool,
    ) {
        let mut map = BTreeMap::new();
        for (k, v) in errors {
            map.insert(k.clone(), v.clone());
        }
        self.modal_field_errors.set(map);
        let joined = if is_zh {
            bad_labels.join("、")
        } else {
            bad_labels.join(", ")
        };
        let tip = if is_zh {
            format!("请查看标红项：{joined}")
        } else {
            format!("Please check highlighted fields: {joined}")
        };
        self.show_toast("form-validation", ToastKind::Warn, tip);
    }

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
            self.close_modal();
            self.active_tab.set(NavTab::Networks);
            if connect_now {
                self.editor_open.set(false);
                self.phone_stack.set(vec![PhoneRoute::Root]);
            }
        });
        self.persist_state();
        self.show_toast("profile-created", ToastKind::Success, self.t_untracked("toast.saved"));
        if connect_now {
            if self.platform_caps.is_single_tunnel()
                && let Some(from_id) = self
                    .runtime_states
                    .get_untracked()
                    .iter()
                    .find(|(oid, st)| **oid != id && st.is_active_or_transitioning())
                    .map(|(oid, _)| *oid)
            {
                self.perform_tunnel_switch(from_id, id);
            } else {
                self.connect_network(id);
            }
        }
        id
    }

    pub fn duplicate_profile(&self, id: Uuid) -> Option<Uuid> {
        let src = self.profile_by_id_untracked(id)?;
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
            .profile_by_id_untracked(id)
            .map(|p| p.label().to_string())
            .unwrap_or_default();
        if self.connection_state_untracked(id).is_active_or_transitioning() {
            self.disconnect_network(id);
        }
        #[cfg(target_env = "ohos")]
        let _ = std::fs::remove_file(self.svc().storage.base_dir().join("runtime").join(format!("paws-{}", id.simple())));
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
            self.close_modal();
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
            self.close_modal();
            self.persist_state();
            self.show_toast(
                "profile-renamed",
                ToastKind::Success,
                self.t_untracked("toast.profile_renamed"),
            );
        }
    }

    /// Proactively sniffs clipboard text when `profiles` is empty on desktop operating systems
    /// (`macOS` / `Windows` / `Linux`) so First-Launch Empty State can offer 1-click import
    /// (`empty.clipboard.detected`) without stealing focus.
    ///
    /// Skipped on HarmonyOS (including 2-in-1), iOS, and Android where unprompted clipboard reads
    /// trigger an intrusive OS paste-consent modal/toast on cold launch; explicit user taps on
    /// `从剪贴板粘贴` remain unaffected.
    pub fn sniff_clipboard_for_empty_state(&self) {
        if try_os().is_none() || !self.target_platform.is_desktop_os() {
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
        if self.should_dedup_incoming_import(trimmed) {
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

    /// Exports a portable JSON backup archive of current settings and all profiles using the
    /// store's active `ProfileStorage`.
    pub fn export_backup_json(&self) -> Result<String, String> {
        let settings = self.settings.get_untracked();
        let profiles = self.profiles.get_untracked();
        self.svc()
            .storage
            .export_backup_json(&settings, &profiles)
            .map_err(|e| e.to_string())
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
        if self.should_dedup_incoming_import(trimmed) {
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
    /// `VpnService`, iOS `NEPacketTunnelProvider`), marking the tunnel connected, ingesting any
    /// initial extension telemetry, and injecting `tun_fd` directly into the running in-process
    /// `EmbeddedEasyTierDriver` when provided.
    fn handle_host_vpn_ready(
        &self,
        source_label: &str,
        maybe_id: Option<Uuid>,
        maybe_gen: Option<u64>,
        maybe_tun_fd: Option<i32>,
        maybe_telemetry: Option<RunningInstanceInfo>,
    ) {
        let svc = self.svc();
        self.suppress_watchdog_self_vpn_flaps();
        let target_id = maybe_id
            .or_else(|| svc.single_tun.active_instance())
            .or_else(|| self.selected_id.get_untracked());
        if let Some(id) = target_id {
            let cur_state = self.connection_state_untracked(id);
            if matches!(
                cur_state,
                ConnectionState::Disconnected | ConnectionState::Disconnecting
            ) {
                return;
            }
            let gen_id = maybe_gen.unwrap_or_else(|| svc.single_tun.current_generation());
            svc.single_tun.mark_connected(id, gen_id);
            if matches!(self.target_platform, TargetPlatform::Ios) && maybe_tun_fd.is_none() {
                self.set_extension_hosted(id, true);
            }
            if let Some(info) = maybe_telemetry {
                let next_state = if info.state.is_connected() {
                    info.state.clone()
                } else {
                    ConnectionState::Connected {
                        health: HealthState::Healthy,
                    }
                };
                self.set_instance_state(id, next_state);
                self.ingest_instance_snapshot(id, info);
            } else {
                self.set_instance_state(
                    id,
                    ConnectionState::Connected {
                        health: HealthState::Healthy,
                    },
                );
            }
            self.sync_platform_live_status();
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

    fn sync_probe_busy(&self) {
        let busy = self.tcp_probe_loading.get_untracked()
            || self.http_probe_loading.get_untracked()
            || self.dns_probe_loading.get_untracked()
            || self.stun_probe_loading.get_untracked()
            || self.public_ip_loading.get_untracked();
        self.probe_busy.set(busy);
    }

    /// Queries the device's public external IP via RFC 5389 STUN (with HTTP echo fallback)
    /// for `etohos`-parity Diagnostics Network Tools.
    pub fn query_my_public_ip(&self) {
        if self.public_ip_loading.get_untracked() {
            return;
        }
        let store = *self;
        batch(|| {
            self.public_ip_loading.set(true);
            self.probe_busy.set(true);
        });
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
                store.public_ip_loading.set(false);
                store.sync_probe_busy();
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
        let Some(mut cfg) = self.profile_by_id_untracked(id) else {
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
        let Some(mut cfg) = self.profile_by_id_untracked(id) else {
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
        self.close_modal();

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
        let Some(mut cfg) = self.profile_by_id_untracked(id) else {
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
        if self.tcp_probe_loading.get_untracked() {
            return;
        }
        let store = *self;
        batch(|| {
            self.tcp_probe_loading.set(true);
            self.probe_busy.set(true);
        });
        self.spawn_app(async move {
            let res = shared_tokio_runtime()
                .spawn(async move { probe_tcp(&host, port, 4000).await })
                .await
                .ok();
            batch(|| {
                store.probe_tcp_result.set(res);
                store.tcp_probe_loading.set(false);
                store.sync_probe_busy();
            });
        });
    }

    pub fn run_http_probe(&self, url: String) {
        if self.http_probe_loading.get_untracked() {
            return;
        }
        let store = *self;
        batch(|| {
            self.http_probe_loading.set(true);
            self.probe_busy.set(true);
        });
        self.spawn_app(async move {
            let res = shared_tokio_runtime()
                .spawn(async move { probe_http(&url, 5000).await })
                .await
                .ok();
            batch(|| {
                store.probe_http_result.set(res);
                store.http_probe_loading.set(false);
                store.sync_probe_busy();
            });
        });
    }

    pub fn run_dns_probe(&self, query: String) {
        if self.dns_probe_loading.get_untracked() {
            return;
        }
        let store = *self;
        batch(|| {
            self.dns_probe_loading.set(true);
            self.probe_busy.set(true);
        });
        self.spawn_app(async move {
            let res = shared_tokio_runtime()
                .spawn(async move { probe_dns(&query, 4000).await })
                .await
                .ok();
            batch(|| {
                store.probe_dns_result.set(res);
                store.dns_probe_loading.set(false);
                store.sync_probe_busy();
            });
        });
    }

    pub fn run_stun_probe(&self, server: String) {
        if self.stun_probe_loading.get_untracked() {
            return;
        }
        let store = *self;
        batch(|| {
            self.stun_probe_loading.set(true);
            self.probe_busy.set(true);
        });
        self.spawn_app(async move {
            let res = shared_tokio_runtime()
                .spawn(async move { probe_stun_udp(&server, 4000).await })
                .await
                .ok();
            batch(|| {
                store.probe_stun_result.set(res);
                store.stun_probe_loading.set(false);
                store.sync_probe_busy();
            });
        });
    }

    pub fn refresh_local_subnets(&self) {
        self.local_subnets.set(detect_local_subnets());
    }

    /// Handles an asynchronous stop notification emitted by HarmonyOS `VpnExtensionAbility`,
    /// Android `VpnService`, or iOS `NEPacketTunnelProvider`. When another VPN application
    /// preempts the single system VPN slot (`system_revoked`, `extension_destroyed`, etc.) while
    /// EasyTier was active, surfaces a friendly actionable tip recommending VPN Coexistence Mode.
    pub fn handle_external_vpn_stopped(
        &self,
        id: Uuid,
        reason: Option<String>,
        source_label: &str,
    ) {
        let prev_state = self.connection_state_untracked(id);
        let was_active = matches!(
            prev_state,
            ConnectionState::Connected { .. }
                | ConnectionState::Connecting
                | ConnectionState::Authorizing
        );

        self.set_extension_hosted(id, false);
        let _ = self.svc().single_tun.cancel_or_stop(id);
        batch(|| {
            self.set_instance_state(id, ConnectionState::Disconnected);
            self.runtime_infos.update(|map| {
                map.remove(&id);
            });
            self.traffic_history.update(|map| {
                map.remove(&id);
            });
            self.pending_reconnect_ids.update(|set| {
                set.remove(&id);
            });
        });

        let preempted = was_active && is_vpn_preempted_reason(reason.as_deref());
        let reason_txt = reason.as_deref().unwrap_or("stopped");
        self.push_app_log(
            if preempted {
                LogLevel::Warn
            } else {
                LogLevel::Info
            },
            Some(id),
            format!("{source_label} stopped ({reason_txt})"),
        );

        if preempted {
            let msg = if self.language() == Language::ZhCn {
                "系统 VPN 已被其他应用接管，EasyTier 已断开。可在编辑配置中开启「VPN 共存模式 (无 TUN + SOCKS5)」与其他 VPN 同时运行。"
            } else {
                "System VPN was taken over by another app. Enable VPN Coexistence Mode (No-TUN + SOCKS5) in profile settings to run alongside another VPN."
            };
            self.show_toast("vpn-preempted", ToastKind::Warn, msg);
        }
    }

    fn resolve_coexistence_context(
        &self,
        cfg: &NetworkConfig,
    ) -> (Option<String>, Vec<easytier_gui_core::SubnetRouteEntry>) {
        self.runtime_infos
            .get_untracked()
            .get(&cfg.instance_id)
            .map(|info| {
                (
                    info.node_info.virtual_ipv4.clone(),
                    info.subnet_routes.clone(),
                )
            })
            .unwrap_or_default()
    }

    fn proxy_rule_context(
        &self,
        cfg: &NetworkConfig,
    ) -> Option<(Option<String>, Vec<easytier_gui_core::SubnetRouteEntry>)> {
        let (ip, routes) = self.resolve_coexistence_context(cfg);
        let zh = self.language() == Language::ZhCn;
        if cfg.socks5_proxy.as_deref().and_then(easytier_gui_core::parse_socks5_host_port)
            .is_none_or(|(_, port)| port == 0)
        {
            self.show_toast("coexist-port", ToastKind::Warn, if zh {
                "请填写有效的 SOCKS5 监听地址和端口"
            } else {
                "Enter a valid SOCKS5 address and port"
            });
            return None;
        }
        if easytier_gui_core::collect_coexistence_cidrs(cfg, ip.as_deref(), &routes).is_empty() {
            self.show_toast("coexist-wait", ToastKind::Warn, if zh {
                "请先连接并等待分配虚拟网段"
            } else {
                "Connect and wait for a mesh subnet before copying"
            });
            return None;
        }
        Some((ip, routes))
    }

    #[cfg(target_env = "ohos")]
    pub fn pair_paws(&self, id: Uuid, allow: bool) {
        let Some(cfg) = self.profile_by_id_untracked(id) else { return };
        if !easytier_gui_core::is_vpn_coexistence_mode(&cfg) { return; }
        let directory = self.svc().storage.base_dir().join("runtime");
        let store = *self;
        let zh = self.language() == Language::ZhCn;
        self.spawn_app(async move {
            let result = shared_tokio_runtime().spawn_blocking(move || -> std::io::Result<Option<String>> {
                use std::io::Write;
                use std::os::unix::fs::OpenOptionsExt;
                use rand::RngCore;
                let file = directory.join(format!("paws-{}", id.simple()));
                if !allow {
                    if file.exists() { std::fs::remove_file(file)?; }
                    return Ok(None);
                }
                std::fs::create_dir_all(&directory)?;
                let port = std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
                let mut key = [0u8; 32];
                rand::rngs::OsRng.try_fill_bytes(&mut key).map_err(|_| std::io::Error::other("random source unavailable"))?;
                let hex: String = key.iter().map(|v| format!("{v:02x}")).collect();
                let grant = format!("{port}.{hex}");
                let tmp = directory.join(format!(".grant-{}", Uuid::new_v4()));
                let mut writer = std::fs::OpenOptions::new().mode(0o600).write(true).create_new(true).open(&tmp)?;
                writer.write_all(grant.as_bytes())?;
                std::fs::rename(tmp, file)?;
                Ok(Some(format!("{}.{grant}", id.simple())))
            }).await;
            let Ok(Ok(grant)) = result else {
                store.show_toast("paws-error", ToastKind::Warn, if zh { "无法更新授权，请重试" } else { "Could not change access. Try again." });
                return;
            };
            if store.connection_state_untracked(id).is_connected() {
                store.soft_reconnect(id);
            }
            if let Some(offer) = grant {
                host_post("easytier.pairPaws", serde_json::json!({"offer":offer}));
            } else {
                store.show_toast("paws-revoked", ToastKind::Success, if zh { "已撤销 Paws 授权" } else { "Paws access revoked" });
            }
        });
    }

    /// Copies a ready-to-paste Clash / Mihomo / FlClash / Stash YAML rule snippet for `cfg`.
    pub fn copy_coexistence_clash_rules(&self, cfg: &NetworkConfig) {
        let Some((live_ip, live_routes)) = self.proxy_rule_context(cfg) else {
            return;
        };
        let snippet = generate_clash_mihomo_snippet(cfg, live_ip.as_deref(), &live_routes);
        let msg = if self.language() == Language::ZhCn {
            "已复制 Clash / Mihomo 共存分流规则"
        } else {
            "Copied Clash / Mihomo coexistence rules"
        };
        self.copy_text(snippet, "coexist-clash", msg);
    }

    /// Copies a ready-to-paste sing-box JSON rule snippet for `cfg`.
    pub fn copy_coexistence_singbox_rules(&self, cfg: &NetworkConfig) {
        let Some((live_ip, live_routes)) = self.proxy_rule_context(cfg) else {
            return;
        };
        let snippet = generate_sing_box_snippet(cfg, live_ip.as_deref(), &live_routes);
        let msg = if self.language() == Language::ZhCn {
            "已复制 sing-box 共存分流规则"
        } else {
            "Copied sing-box coexistence rules"
        };
        self.copy_text(snippet, "coexist-singbox", msg);
    }

    /// Copies a Desktop dual-TUN bypass CIDR & direct-peer rule snippet for `cfg`.
    pub fn copy_coexistence_bypass_rules(&self, cfg: &NetworkConfig) {
        let (live_ip, live_routes) = self.resolve_coexistence_context(cfg);
        let snippet = generate_desktop_bypass_snippet(cfg, live_ip.as_deref(), &live_routes);
        let msg = if self.language() == Language::ZhCn {
            "已复制双 TUN 代理绕过网段规则"
        } else {
            "Copied dual-TUN proxy bypass rules"
        };
        self.copy_text(snippet, "coexist-bypass", msg);
    }

    pub fn push_app_log(&self, level: LogLevel, instance_id: Option<Uuid>, msg: impl Into<String>) {
        if let Ok(mut ls) = self.svc().log_store.lock() {
            ls.push(level, LogSource::App, instance_id, msg);
            if !self.log_paused.get_untracked() {
                let all = ls.filter("", &[], None, None);
                self.log_entries.set(all);
            } else {
                self.log_paused_pending.update(|n| *n = n.saturating_add(1));
            }
        }
    }

    pub fn toggle_log_paused(&self) {
        let next_paused = !self.log_paused.get_untracked();
        batch(|| {
            self.log_paused.set(next_paused);
            if !next_paused {
                self.log_paused_pending.set(0);
                if let Ok(ls) = self.svc().log_store.lock() {
                    self.log_entries.set(ls.filter("", &[], None, None));
                }
            }
        });
    }

    pub fn clear_logs(&self) {
        if let Ok(mut ls) = self.svc().log_store.lock() {
            ls.clear();
        }
        batch(|| {
            self.log_entries.set(Vec::new());
            self.log_paused_pending.set(0);
        });
        let msg = if self.language() == Language::ZhCn {
            "已清空内存日志"
        } else {
            "Cleared in-memory logs"
        };
        self.show_toast("logs-clear", ToastKind::Info, msg);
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

    /// Opens `Settings -> Logs & Diagnostics` pre-filtered to `instance_id` and `ERROR`/`WARN`.
    pub fn jump_to_error_logs(&self, instance_id: Option<Uuid>) {
        batch(|| {
            self.diag_sub_tab.set(DiagnosticsSubTab::Logs);
            self.log_instance_filter.set(instance_id);
            self.log_levels.set(vec![LogLevel::Error, LogLevel::Warn]);
        });
        let form = crate::ui::theme::detect_device_form();
        self.open_logs_settings(form.is_desktop(), form.is_phone());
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
        if self.service_op_loading.get_untracked() {
            return;
        }
        let store = *self;
        let driver = self.svc().engine.driver();
        self.service_op_loading.set(true);
        self.spawn_app(async move {
            let outcome = shared_tokio_runtime()
                .spawn(async move { driver.service_control(op).await })
                .await;
            batch(|| {
                if let Ok(Ok(status)) = outcome {
                    store.service_status.set(status);
                }
                store.service_op_loading.set(false);
            });
        });
    }

    pub fn connect_config_server(&self, url: String) {
        if self.config_server_loading.get_untracked() {
            return;
        }
        let store = *self;
        self.update_settings(|s| s.config_server_url = url.clone());
        let driver = self.svc().engine.driver();
        self.config_server_loading.set(true);
        self.spawn_app(async move {
            let opt = (!url.trim().is_empty()).then_some(url);
            let outcome = shared_tokio_runtime()
                .spawn(async move { driver.configure_web_client(opt.as_deref()).await })
                .await;
            batch(|| {
                if let Ok(Ok(connected)) = outcome {
                    store.web_client_connected.set(connected);
                }
                store.config_server_loading.set(false);
            });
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

    /// Deterministic modal/sheet dismissal: clears `active_modal`, wipes `modal_field_errors`,
    /// and bumps `modal_session_gen` so every modal form input resets cleanly on Cancel/Submit.
    pub fn close_modal(&self) {
        #[cfg(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        ))]
        if matches!(self.active_modal.get_untracked(), ModalKind::AppUpdate)
            && self
                .app_update_state
                .with_untracked(AppUpdateState::is_installing)
        {
            return;
        }
        batch(|| {
            self.active_modal.set(ModalKind::None);
            self.modal_field_errors.set(BTreeMap::new());
            self.modal_session_gen.update(|g| *g = g.wrapping_add(1));
        });
    }

    /// Opens the desktop-only Software Update modal. Strict no-op on HarmonyOS, iOS, and Android.
    pub fn open_app_update_modal(&self) {
        if !self.supports_app_updates() {
            return;
        }
        batch(|| {
            self.desktop_settings_open.set(false);
            self.command_open.set(false);
            self.hero_menu_open.set(false);
            self.modal_field_errors.set(BTreeMap::new());
            self.modal_session_gen.update(|g| *g = g.wrapping_add(1));
            self.active_modal.set(ModalKind::AppUpdate);
        });
    }

    /// Runs desktop-only stale-update cleanup and optional cooldown-throttled startup update check.
    /// Strict no-op on HarmonyOS (including 2-in-1), iOS, and Android.
    pub fn start_app_update_background_tasks(&self) {
        #[cfg(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        ))]
        {
            if !self.supports_app_updates() {
                return;
            }
            let svc = self.svc();
            if let Ok(mut started) = svc.app_update_started.lock() {
                if *started {
                    return;
                }
                *started = true;
            }

            std::thread::spawn(updater::cleanup_stale_update_artifacts);

            if updater::should_auto_check_on_startup() {
                let stamp_path = self.update_check_stamp_path();
                if updater::is_auto_check_due(&stamp_path, updater::AUTO_CHECK_COOLDOWN) {
                    let store = *self;
                    self.spawn_app(async move {
                        timer(Duration::from_secs(4)).await;
                        store.check_app_update(false);
                    });
                }
            }
        }
    }

    #[cfg(all(
        feature = "update",
        any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )
    ))]
    fn update_check_stamp_path(&self) -> std::path::PathBuf {
        self.svc().storage.base_dir().join("last-update-check")
    }

    /// Checks GitHub Releases for a newer desktop version (`Windows`, `Linux`, `macOS` only).
    ///
    /// Strict no-op on HarmonyOS, iOS, and Android.
    pub fn check_app_update(&self, interactive: bool) {
        #[cfg(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        ))]
        {
            if !self.supports_app_updates() {
                return;
            }
            match self.app_update_state.get_untracked() {
                AppUpdateState::Checking => return,
                AppUpdateState::Downloading { .. }
                | AppUpdateState::Installing { .. }
                | AppUpdateState::ReadyToRestart { .. } => {
                    if interactive {
                        self.open_app_update_modal();
                    }
                    return;
                }
                _ => {}
            }

            self.app_update_state.set(AppUpdateState::Checking);
            let store = *self;
            self.spawn_app(async move {
                let res = blocking(updater::check_for_updates_blocking).await;
                let stamp_path = store.update_check_stamp_path();
                match res {
                    Ok(Ok(UpdateCheckOutcome::UpToDate { current_version })) => {
                        updater::record_update_check_time(&stamp_path);
                        store.app_update_state.set(AppUpdateState::UpToDate {
                            current_version: current_version.clone(),
                        });
                        if interactive {
                            store.show_toast(
                                "update-check",
                                ToastKind::Info,
                                store.t_fmt_untracked(
                                    "update.up_to_date",
                                    &[("version", current_version.as_str())],
                                ),
                            );
                        }
                    }
                    Ok(Ok(UpdateCheckOutcome::Available(info))) => {
                        updater::record_update_check_time(&stamp_path);
                        let info = *info;
                        let latest = info.latest_version.clone();
                        store.app_update_state.set(AppUpdateState::Available(info));
                        if interactive {
                            store.open_app_update_modal();
                        } else {
                            store.show_toast(
                                "update-available",
                                ToastKind::Info,
                                store.t_fmt_untracked(
                                    "update.available_toast",
                                    &[("version", latest.as_str())],
                                ),
                            );
                        }
                    }
                    Ok(Err(err)) => {
                        let msg = err.to_string();
                        if interactive {
                            store.app_update_state.set(AppUpdateState::Failed {
                                info: None,
                                message: msg.clone(),
                            });
                            store.show_toast(
                                "update-check-err",
                                ToastKind::Error,
                                store.t_fmt_untracked(
                                    "update.check_failed",
                                    &[("err", msg.as_str())],
                                ),
                            );
                        } else {
                            store.app_update_state.set(AppUpdateState::Idle);
                        }
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        if interactive {
                            store.app_update_state.set(AppUpdateState::Failed {
                                info: None,
                                message: msg.clone(),
                            });
                            store.show_toast(
                                "update-check-err",
                                ToastKind::Error,
                                store.t_fmt_untracked(
                                    "update.check_failed",
                                    &[("err", msg.as_str())],
                                ),
                            );
                        } else {
                            store.app_update_state.set(AppUpdateState::Idle);
                        }
                    }
                }
            });
        }
        #[cfg(not(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        )))]
        {
            let _ = interactive;
        }
    }

    /// Starts downloading, SHA-256 verifying, and installing a desktop self-update.
    /// Strict no-op on HarmonyOS, iOS, and Android.
    pub fn start_app_self_update(&self) {
        #[cfg(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        ))]
        {
            use std::sync::atomic::{AtomicBool, Ordering};

            if !self.supports_app_updates() {
                return;
            }
            let info = match self.app_update_state.get_untracked() {
                AppUpdateState::Available(info)
                | AppUpdateState::Failed {
                    info: Some(info), ..
                } => info,
                _ => return,
            };
            if !info.can_self_update() {
                self.open_app_update_url(info.primary_external_url().to_owned());
                return;
            }

            let progress = Arc::new(UpdateProgress::new(info.asset_size()));
            if let Ok(mut slot) = self.svc().app_update_progress.lock() {
                *slot = Some(Arc::clone(&progress));
            }
            self.app_update_state.set(AppUpdateState::Downloading {
                info: info.clone(),
                downloaded: 0,
                total: info.asset_size(),
            });

            let result_slot: Arc<Mutex<Option<Result<RelaunchStrategy, UpdateError>>>> =
                Arc::new(Mutex::new(None));
            let done_flag = Arc::new(AtomicBool::new(false));

            let worker_info = info.clone();
            let worker_progress = Arc::clone(&progress);
            let worker_result = Arc::clone(&result_slot);
            let worker_done = Arc::clone(&done_flag);

            std::thread::spawn(move || {
                let outcome = updater::download_and_install_update(&worker_info, &worker_progress);
                if let Ok(mut guard) = worker_result.lock() {
                    *guard = Some(outcome);
                }
                worker_done.store(true, Ordering::Release);
            });

            let store = *self;
            self.spawn_app(async move {
                let mut last_downloaded = u64::MAX;
                let mut last_total = None;
                let mut last_phase = u8::MAX;

                while !done_flag.load(Ordering::Acquire) {
                    let (downloaded, total, phase) = progress.snapshot();
                    if downloaded != last_downloaded || total != last_total || phase != last_phase {
                        last_downloaded = downloaded;
                        last_total = total;
                        last_phase = phase;
                        if phase == UpdateProgress::PHASE_INSTALLING {
                            store
                                .app_update_state
                                .set(AppUpdateState::Installing { info: info.clone() });
                        } else {
                            store.app_update_state.set(AppUpdateState::Downloading {
                                info: info.clone(),
                                downloaded,
                                total,
                            });
                        }
                    }
                    timer(Duration::from_millis(80)).await;
                }

                if let Ok(mut slot) = store.svc().app_update_progress.lock() {
                    *slot = None;
                }
                let outcome = result_slot
                    .lock()
                    .ok()
                    .and_then(|mut guard| guard.take())
                    .unwrap_or_else(|| {
                        Err(UpdateError::Install(
                            "update worker exited unexpectedly".into(),
                        ))
                    });

                match outcome {
                    Ok(relaunch) => {
                        store.app_update_state.set(AppUpdateState::ReadyToRestart {
                            info: info.clone(),
                            relaunch: relaunch.clone(),
                        });
                        match relaunch {
                            RelaunchStrategy::WindowsInstallerLaunched => {
                                store.show_toast(
                                    "update-installer",
                                    ToastKind::Info,
                                    store.t_untracked("update.installer_launched"),
                                );
                            }
                            RelaunchStrategy::NshRestart | RelaunchStrategy::LinuxAppImage(_) => {
                                if let Err(err) = updater::trigger_relaunch(&relaunch) {
                                    let msg = err.to_string();
                                    store.show_toast(
                                        "update-install-err",
                                        ToastKind::Error,
                                        store.t_fmt_untracked(
                                            "update.install_failed",
                                            &[("err", msg.as_str())],
                                        ),
                                    );
                                }
                            }
                        }
                    }
                    Err(UpdateError::Cancelled) => {
                        store.app_update_state.set(AppUpdateState::Available(info));
                        store.show_toast(
                            "update-cancelled",
                            ToastKind::Info,
                            store.t_untracked("update.cancelled"),
                        );
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        store.app_update_state.set(AppUpdateState::Failed {
                            info: Some(info),
                            message: msg.clone(),
                        });
                        store.show_toast(
                            "update-install-err",
                            ToastKind::Error,
                            store.t_fmt_untracked(
                                "update.install_failed",
                                &[("err", msg.as_str())],
                            ),
                        );
                    }
                }
            });
        }
    }

    /// Cancels an active in-progress update download (before atomic installation starts).
    pub fn cancel_app_update(&self) {
        #[cfg(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        ))]
        if self.supports_app_updates()
            && let Ok(slot) = self.svc().app_update_progress.lock()
            && let Some(progress) = slot.as_ref()
        {
            progress.cancel();
        }
    }

    /// Re-triggers post-update application restart when in [`AppUpdateState::ReadyToRestart`].
    pub fn restart_for_app_update(&self) {
        #[cfg(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        ))]
        if self.supports_app_updates()
            && let AppUpdateState::ReadyToRestart { relaunch, .. } =
                self.app_update_state.get_untracked()
            && let Err(err) = updater::trigger_relaunch(&relaunch)
        {
            let msg = err.to_string();
            self.show_toast(
                "update-install-err",
                ToastKind::Error,
                self.t_fmt_untracked("update.install_failed", &[("err", msg.as_str())]),
            );
        }
    }

    /// Opens an update download or GitHub Release URL in the system browser after scheme validation.
    pub fn open_app_update_url(&self, url: String) {
        #[cfg(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        ))]
        {
            if !self.supports_app_updates() {
                return;
            }
            let (_, allow_local_http) = updater::configured_release_api_url();
            if !updater::is_allowed_update_url(&url, allow_local_http) {
                return;
            }
            self.spawn_app(async move {
                let _ = open_url(url).await;
            });
        }
        #[cfg(not(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        )))]
        {
            let _ = url;
        }
    }

    /// Opens an arbitrary [`ModalKind`] with a fresh `modal_session_gen` and cleared field errors.
    pub fn open_modal(&self, kind: ModalKind) {
        batch(|| {
            self.hero_menu_open.set(false);
            self.modal_field_errors.set(BTreeMap::new());
            self.modal_session_gen.update(|g| *g = g.wrapping_add(1));
            self.active_modal.set(kind);
        });
    }

    pub fn open_new_import_modal(&self) {
        self.open_modal(ModalKind::NewImport {
            tab: ImportTab::QuickCreate,
        });
    }

    /// Opens New / Import modal/sheet directly on the requested Quick-Start tab (`Flow A`).
    /// Bumps `modal_session_gen` when opening from closed; preserves draft inputs when switching
    /// sub-tabs inside an already-open `NewImport` modal while clearing stale field errors.
    pub fn open_new_import_tab(&self, tab: NewImportTab) {
        let already_new_import = matches!(
            self.active_modal.get_untracked(),
            ModalKind::NewImport { .. }
        );
        batch(|| {
            self.hero_menu_open.set(false);
            self.modal_field_errors.set(BTreeMap::new());
            if !already_new_import {
                self.modal_session_gen.update(|g| *g = g.wrapping_add(1));
            }
            self.active_modal.set(ModalKind::NewImport { tab: tab.into() });
        });
    }

    pub fn open_share_modal(&self, instance_id: Uuid) {
        self.open_modal(ModalKind::Share {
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

    /// Shows a deduplicated NSH Toast (max 2 active simultaneous items; same `key` refreshes in
    /// place and moves to the newest slot; supports smooth `Starting -> Present -> Ending`
    /// lifecycle and pauses auto-dismiss while the user hovers or touches the stack).
    pub fn show_toast(&self, key: impl Into<String>, kind: ToastKind, message: impl Into<String>) {
        const TOAST_ENTER_MS: u64 = 180;

        let key = key.into();
        let message = message.into();
        let svc = self.svc();
        let id = {
            let mut guard = svc.next_toast_id.lock().expect("toast id lock");
            let id = *guard;
            *guard += 1;
            id
        };
        let instant_motion = try_os().is_none() || reduce_motion();
        let mut overflow_ids = Vec::new();

        self.toasts.update(|list| {
            overflow_ids = upsert_toast_item(list, id, key, kind, message, instant_motion);
        });

        for old_id in overflow_ids {
            self.dismiss_toast(old_id);
        }

        let duration_ms: u64 = match kind {
            ToastKind::Success | ToastKind::Info => 2600,
            ToastKind::Warn => 4200,
            ToastKind::Error => 5600,
        };

        if try_os().is_some() {
            let store = *self;
            self.spawn_app(async move {
                if !instant_motion {
                    timer(Duration::from_millis(TOAST_ENTER_MS)).await;
                    let still_alive = store.toasts.with_untracked(|list| {
                        list.iter()
                            .any(|t| t.id == id && t.status != ToastTransitionStatus::Ending)
                    });
                    if !still_alive {
                        return;
                    }
                    store.toasts.update(|list| {
                        if let Some(item) = list.iter_mut().find(|t| t.id == id)
                            && item.status == ToastTransitionStatus::Starting
                        {
                            item.status = ToastTransitionStatus::Present;
                        }
                    });
                }

                let mut remaining_ms = duration_ms;
                while remaining_ms > 0 {
                    let step = remaining_ms.min(100);
                    timer(Duration::from_millis(step)).await;
                    let still_active = store.toasts.with_untracked(|list| {
                        list.iter()
                            .any(|t| t.id == id && t.status != ToastTransitionStatus::Ending)
                    });
                    if !still_active {
                        return;
                    }
                    if !store.toast_paused.get_untracked() {
                        remaining_ms = remaining_ms.saturating_sub(step);
                    }
                }

                store.dismiss_toast(id);
            });
        }
    }

    pub fn dismiss_toast(&self, id: u64) {
        const TOAST_EXIT_MS: u64 = 160;

        if try_os().is_none() || reduce_motion() {
            self.toasts.update(|list| list.retain(|t| t.id != id));
            return;
        }

        let mut started_exit = false;
        self.toasts.update(|list| {
            if let Some(item) = list.iter_mut().find(|t| t.id == id)
                && item.status != ToastTransitionStatus::Ending
            {
                item.status = ToastTransitionStatus::Ending;
                started_exit = true;
            }
        });

        if started_exit {
            let store = *self;
            self.spawn_app(async move {
                timer(Duration::from_millis(TOAST_EXIT_MS)).await;
                store.toasts.update(|list| list.retain(|t| t.id != id));
            });
        }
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

/// Deduplicates by `key` (moving refreshed items to the newest slot), inserts new items in
/// `Starting` (or `Present` when motion is reduced/instant), and returns IDs of any oldest
/// active items exceeding the 2-toast cap for graceful exit dismissal.
fn upsert_toast_item(
    list: &mut Vec<ToastItem>,
    id: u64,
    key: String,
    kind: ToastKind,
    message: String,
    instant_motion: bool,
) -> Vec<u64> {
    if let Some(pos) = list.iter().position(|t| t.key == key) {
        let mut existing = list.remove(pos);
        let next_status = if instant_motion || existing.status == ToastTransitionStatus::Present {
            ToastTransitionStatus::Present
        } else {
            ToastTransitionStatus::Starting
        };
        existing.id = id;
        existing.kind = kind;
        existing.message = message;
        existing.status = next_status;
        list.push(existing);
    } else {
        list.push(ToastItem {
            id,
            key,
            kind,
            message,
            status: if instant_motion {
                ToastTransitionStatus::Present
            } else {
                ToastTransitionStatus::Starting
            },
        });
    }

    let mut overflow_ids = Vec::new();
    let active_count = list
        .iter()
        .filter(|t| t.status != ToastTransitionStatus::Ending)
        .count();
    if active_count > 2 {
        let mut to_evict = active_count - 2;
        for item in list.iter() {
            if to_evict == 0 {
                break;
            }
            if item.id != id && item.status != ToastTransitionStatus::Ending {
                overflow_ids.push(item.id);
                to_evict -= 1;
            }
        }
    }
    overflow_ids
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

fn validate_peer_uri_str(raw: &str, is_zh: bool) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(if is_zh {
            "请填写节点地址，例如 tcp://x.x.x.x:11010".to_string()
        } else {
            "Please enter a peer URI (e.g. tcp://x.x.x.x:11010)".to_string()
        });
    }
    let parsed = url::Url::parse(trimmed).map_err(|_| {
        if is_zh {
            "节点地址格式有误，需包含协议与端口（如 tcp://x.x.x.x:11010）".to_string()
        } else {
            "Invalid peer URI format (expected e.g. tcp://host:11010)".to_string()
        }
    })?;
    let scheme = parsed.scheme().to_ascii_lowercase();
    if !matches!(
        scheme.as_str(),
        "tcp" | "udp" | "ws" | "wss" | "wg" | "quic" | "ring" | "faketcp"
    ) {
        return Err(if is_zh {
            format!("不支持的协议“{scheme}://”，请使用 tcp/udp/ws/wss/wg/quic")
        } else {
            format!("Unsupported scheme '{scheme}://' (use tcp/udp/ws/wss/wg/quic)")
        });
    }
    if scheme != "ring" {
        if parsed.host_str().map(str::trim).unwrap_or("").is_empty() {
            return Err(if is_zh {
                "节点地址缺少主机名或 IP".to_string()
            } else {
                "Peer URI is missing hostname or IP".to_string()
            });
        }
        if parsed.port().is_none() && !matches!(scheme.as_str(), "ws" | "wss") {
            return Err(if is_zh {
                "节点地址缺少端口号（例如 :11010）".to_string()
            } else {
                "Peer URI is missing a port (e.g. :11010)".to_string()
            });
        }
    }
    Ok(trimmed.to_string())
}

fn validation_report_to_field_map(
    report: &ValidationReport,
    is_zh: bool,
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for issue in &report.issues {
        if issue.severity == easytier_gui_core::ValidationSeverity::Error {
            let msg = if is_zh {
                issue.message_zh.clone()
            } else {
                issue.message_en.clone()
            };
            map.entry(issue.field.clone()).or_insert(msg);
        }
    }
    map
}

fn map_editor_field_to_tab(field: &str) -> EditorTab {
    if field == "toml" {
        EditorTab::Toml
    } else if field.starts_with("proxy_networks")
        || field.starts_with("routes")
        || field.starts_with("exit_nodes")
        || field.starts_with("dns")
    {
        EditorTab::Routing
    } else if field.starts_with("listeners")
        || field.starts_with("mapped_listeners")
        || field.starts_with("flags")
        || field.starts_with("stun")
    {
        EditorTab::Transport
    } else if field.starts_with("port_forwards")
        || field.starts_with("socks5_proxy")
        || field.starts_with("vpn_portal")
        || field.starts_with("acl")
    {
        EditorTab::ForwardsAcl
    } else {
        EditorTab::Basic
    }
}

fn first_editor_tab_for_errors(errors: &BTreeMap<String, String>) -> Option<EditorTab> {
    let order = [
        EditorTab::Basic,
        EditorTab::Routing,
        EditorTab::Transport,
        EditorTab::ForwardsAcl,
        EditorTab::Toml,
    ];
    order
        .into_iter()
        .find(|&tab| errors.keys().any(|k| map_editor_field_to_tab(k) == tab))
}

fn humanize_editor_field_label(field: &str, is_zh: bool) -> &'static str {
    if field == "network_name" {
        if is_zh { "网络名称" } else { "Network Name" }
    } else if field == "ipv4" || field == "dhcp_ipv4_cidr" {
        if is_zh { "静态虚拟 IPv4" } else { "Virtual IPv4" }
    } else if field == "ipv6" || field == "dhcp_ipv6_cidr" {
        if is_zh { "虚拟 IPv6" } else { "Virtual IPv6" }
    } else if field == "hostname" {
        if is_zh { "本机主机名" } else { "Hostname" }
    } else if field.starts_with("secure_mode") {
        if is_zh { "凭证密钥" } else { "Credential Key" }
    } else if field.starts_with("peers") {
        if is_zh { "初始节点地址" } else { "Bootstrap Peers" }
    } else if field.starts_with("proxy_networks") {
        if is_zh { "子网代理 CIDR" } else { "Subnet Proxy" }
    } else if field.starts_with("routes") {
        if is_zh { "手动路由 CIDR" } else { "Manual Routes" }
    } else if field.starts_with("exit_nodes") {
        if is_zh { "出口节点" } else { "Exit Nodes" }
    } else if field.starts_with("dns") {
        "Magic DNS"
    } else if field.starts_with("listeners") {
        if is_zh { "监听地址" } else { "Listeners" }
    } else if field.starts_with("flags") {
        if is_zh { "传输与协议参数" } else { "Transport Flags" }
    } else if field.starts_with("port_forwards") {
        if is_zh { "端口转发" } else { "Port Forwards" }
    } else if field.starts_with("socks5_proxy") {
        "SOCKS5"
    } else if field.starts_with("vpn_portal") {
        if is_zh { "WireGuard 入口" } else { "WireGuard Portal" }
    } else if field.starts_with("acl") {
        "ACL"
    } else if field == "toml" {
        "TOML"
    } else if is_zh {
        "配置项"
    } else {
        "Config Field"
    }
}

fn summarize_editor_error_labels(errors: &BTreeMap<String, String>, is_zh: bool) -> String {
    let mut labels: Vec<&'static str> = Vec::new();
    for key in errors.keys() {
        let lbl = humanize_editor_field_label(key, is_zh);
        if !labels.contains(&lbl) {
            labels.push(lbl);
        }
    }
    if is_zh {
        labels.join("、")
    } else {
        labels.join(", ")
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

fn platform_uses_out_of_process_vpn_extension(
    platform: TargetPlatform,
    enable_tun: bool,
    is_simulated: bool,
) -> bool {
    (platform.is_harmonyos() || matches!(platform, TargetPlatform::Ios))
        && enable_tun
        && !is_simulated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_fake_demo_purge_removes_seeded_demos_and_preserves_user_profiles() {
        let tmp = std::env::temp_dir().join(format!("et-demo-purge-{}", Uuid::new_v4()));
        let storage = ProfileStorage::new(&tmp);
        let mut demos = ProfileStorage::seed_sample_profiles();
        assert_eq!(demos.len(), 4);
        assert!(demos.iter().all(is_legacy_fake_demo_profile));

        let mut user_cfg = NetworkConfig::new_blank("my-real-mesh");
        user_cfg.display_name = Some("我的真实组网".to_string());
        user_cfg.peers = vec![easytier_gui_core::PeerConfig::new(
            "tcp://198.51.100.10:11010",
        )];
        assert!(!is_legacy_fake_demo_profile(&user_cfg));
        demos.push(user_cfg.clone());

        for p in &demos {
            storage.save_profile(p).unwrap();
        }
        let mut persisted = PersistedAppState {
            selected_instance_id: Some(demos[0].instance_id),
            profile_order: demos.iter().map(|p| p.instance_id).collect(),
            ..Default::default()
        };
        storage.save_state(&persisted).unwrap();

        let mut loaded = storage.load_profiles(&persisted).unwrap();
        assert_eq!(loaded.len(), 5);
        purge_legacy_fake_demo_profiles(&storage, &mut persisted, &mut loaded);

        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].instance_id, user_cfg.instance_id);
        assert_eq!(persisted.selected_instance_id, Some(user_cfg.instance_id));

        let reloaded = storage.load_profiles(&persisted).unwrap();
        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].instance_id, user_cfg.instance_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn peer_uri_validator_and_editor_field_tab_routing_work() {
        assert!(validate_peer_uri_str("", true).is_err());
        assert!(validate_peer_uri_str("bogus://1.2.3.4:11010", true).is_err());
        assert!(validate_peer_uri_str("tcp://198.51.100.10", true).is_err());
        assert_eq!(
            validate_peer_uri_str(" tcp://198.51.100.10:11010 ", true).unwrap(),
            "tcp://198.51.100.10:11010"
        );
        assert_eq!(map_editor_field_to_tab("network_name"), EditorTab::Basic);
        assert_eq!(
            map_editor_field_to_tab("proxy_networks[0].cidr"),
            EditorTab::Routing
        );
        assert_eq!(
            map_editor_field_to_tab("listeners[0]"),
            EditorTab::Transport
        );
        assert_eq!(
            map_editor_field_to_tab("port_forwards[0]"),
            EditorTab::ForwardsAcl
        );
        assert_eq!(map_editor_field_to_tab("toml"), EditorTab::Toml);
    }

    #[test]
    fn out_of_process_vpn_extension_covers_harmonyos_and_ios_only() {
        assert!(platform_uses_out_of_process_vpn_extension(
            TargetPlatform::HarmonyOs { desktop_2in1: false },
            true,
            false
        ));
        assert!(platform_uses_out_of_process_vpn_extension(
            TargetPlatform::HarmonyOs { desktop_2in1: true },
            true,
            false
        ));
        assert!(platform_uses_out_of_process_vpn_extension(
            TargetPlatform::Ios,
            true,
            false
        ));
        // `no_tun` (`enable_tun = false`) or `SimulatedPreview` runs in-process.
        assert!(!platform_uses_out_of_process_vpn_extension(
            TargetPlatform::Ios,
            false,
            false
        ));
        assert!(!platform_uses_out_of_process_vpn_extension(
            TargetPlatform::Ios,
            true,
            true
        ));
        // Android (`VpnService.addDisallowedApplication`) and Desktop OSes run in-process.
        assert!(!platform_uses_out_of_process_vpn_extension(
            TargetPlatform::Android,
            true,
            false
        ));
        assert!(!platform_uses_out_of_process_vpn_extension(
            TargetPlatform::MacOs,
            true,
            false
        ));
        assert!(!platform_uses_out_of_process_vpn_extension(
            TargetPlatform::Windows,
            true,
            false
        ));
        assert!(!platform_uses_out_of_process_vpn_extension(
            TargetPlatform::Linux,
            true,
            false
        ));
    }

    #[test]
    fn toast_queue_deduplicates_promotes_and_evicts_cleanly() {
        let mut list = Vec::new();

        // First two distinct toasts enter `Starting` cleanly without evicting
        assert!(upsert_toast_item(
            &mut list,
            1,
            "copy".into(),
            ToastKind::Success,
            "已复制".into(),
            false
        )
        .is_empty());
        assert!(upsert_toast_item(
            &mut list,
            2,
            "save".into(),
            ToastKind::Info,
            "已保存".into(),
            false
        )
        .is_empty());
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].status, ToastTransitionStatus::Starting);
        list[0].status = ToastTransitionStatus::Present;

        // Deduplicating existing key moves it to the newest slot and preserves `Present`
        assert!(upsert_toast_item(
            &mut list,
            3,
            "copy".into(),
            ToastKind::Warn,
            "请重试复制".into(),
            false
        )
        .is_empty());
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].key, "save");
        assert_eq!(list[1].key, "copy");
        assert_eq!(list[1].kind, ToastKind::Warn);
        assert_eq!(list[1].message, "请重试复制");
        assert_eq!(list[1].status, ToastTransitionStatus::Present);

        // Adding a 3rd distinct key returns oldest active item ID (2) for graceful exit dismissal
        let evicted = upsert_toast_item(
            &mut list,
            4,
            "err".into(),
            ToastKind::Error,
            "连接失败".into(),
            false,
        );
        assert_eq!(evicted, vec![2]);

        // Reviving an `Ending` toast with the same key restarts it in `Starting`
        list[0].status = ToastTransitionStatus::Ending;
        assert!(upsert_toast_item(
            &mut list,
            5,
            "save".into(),
            ToastKind::Success,
            "再次保存".into(),
            false
        )
        .len() == 1);
        let revived = list.iter().find(|t| t.key == "save").unwrap();
        assert_eq!(revived.id, 5);
        assert_eq!(revived.status, ToastTransitionStatus::Starting);
    }
}
