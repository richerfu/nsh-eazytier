//! Generalized 6-platform abstraction (`Windows`, `macOS`, `Linux`, `Android`, `iOS`, `HarmonyOS`).
//!
//! Zero unguarded Unix/Windows-only imports live in this module so the crate compiles cleanly on
//! all 6 target triples while preserving HarmonyOS/iOS Single-TUN invariants, pending-Promise VPN
//! authorization guards, TUN-preserving network-change soft-restart, and desktop tray/service hooks.

pub mod desktop;
pub mod harmonyos;
pub mod mobile;

pub use easytier_gui_core::ffi;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use easytier_gui_core::{DhcpMode, SplitTunnelPolicy, TargetOsHint, parse_ipv4_inet, parse_toml};
use nsh_core::platform::{Idiom, NetworkKind, Os};
use uuid::Uuid;

/// The 6 supported runtime target platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPlatform {
    MacOs,
    Windows,
    Linux,
    Android,
    Ios,
    HarmonyOs { desktop_2in1: bool },
}

impl TargetPlatform {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::MacOs => "macOS",
            Self::Windows => "Windows",
            Self::Linux => "Linux",
            Self::Android => "Android",
            Self::Ios => "iOS / iPadOS",
            Self::HarmonyOs { desktop_2in1: true } => "HarmonyOS 2-in-1",
            Self::HarmonyOs { desktop_2in1: false } => "HarmonyOS",
        }
    }

    pub fn is_harmonyos(self) -> bool {
        matches!(self, Self::HarmonyOs { .. })
    }

    /// Returns `true` strictly on traditional desktop operating systems (`macOS`, `Windows`,
    /// `Linux`) where background clipboard inspection does not trigger an OS paste-permission
    /// modal (unlike HarmonyOS Phone/2-in-1, iOS 16+, and Android 13+).
    pub fn is_desktop_os(self) -> bool {
        matches!(self, Self::MacOs | Self::Windows | Self::Linux)
    }

    pub fn is_desktop_shell(self) -> bool {
        matches!(
            self,
            Self::MacOs | Self::Windows | Self::Linux | Self::HarmonyOs { desktop_2in1: true }
        )
    }

    pub fn os_hint(self) -> TargetOsHint {
        match self {
            Self::MacOs => TargetOsHint::MacOs,
            Self::Windows => TargetOsHint::Windows,
            Self::Linux => TargetOsHint::Linux,
            Self::Android => TargetOsHint::Android,
            Self::Ios => TargetOsHint::Ios,
            Self::HarmonyOs { .. } => TargetOsHint::HarmonyOs,
        }
    }
}

/// System-level VPN tunnel concurrency contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TunnelConcurrency {
    /// Desktop (`macOS`/`Windows`/`Linux`) and Android multiplexed `VpnService`.
    MultiInstance,
    /// iOS (`NEPacketTunnelProvider`) and HarmonyOS (`VpnExtensionAbility`, including 2-in-1).
    SingleActiveTunnel,
}

/// Static capability matrix derived from [`TargetPlatform`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformCapabilities {
    pub concurrency: TunnelConcurrency,
    /// `false` on HarmonyOS due to sandbox raw-socket restrictions.
    pub supports_faketcp: bool,
    /// `false` on HarmonyOS & iOS (Diagnostics automatically uses TCP/HTTP probes).
    pub supports_raw_icmp_ping: bool,
    /// Windows-only EasyTier `enable_udp_broadcast_relay` option.
    pub supports_udp_broadcast_relay: bool,
    /// Linux-only EasyTier `socket_mark` (`SO_MARK`) option.
    pub supports_socket_mark: bool,
    /// macOS / Windows / Linux background daemon/service installation.
    pub supports_service_mode: bool,
    /// macOS / Windows / Linux in-app update checking and desktop self-updates
    /// (`false` on HarmonyOS including 2-in-1, iOS, and Android).
    pub supports_app_updates: bool,
    /// macOS / Windows / Linux + HarmonyOS 2-in-1 (`HmsTrayProvider`).
    pub supports_system_tray: bool,
    /// `true` on macOS: omit `Tray::tooltip` to avoid upstream `NSToolTipManager` freeze (`#2918`).
    pub avoid_tray_tooltip: bool,
    /// HarmonyOS `LIVE_VIEW` continuous notification capsule (5s throttle / 30s heartbeat).
    pub supports_live_view: bool,
    /// Android Quick Settings Tile hook.
    pub supports_quick_tile: bool,
    /// Android (`VpnService.Builder`) & HarmonyOS (`blockedApplications`/`trustedApplications`).
    pub supports_app_split_tunnel: bool,
    /// HarmonyOS `systemShare` / `knockShare` / `onContinue`.
    pub supports_knock_share: bool,
    /// HarmonyOS `DLP_GET_HIDE_STATUS` anti-peep sensor.
    pub supports_dlp_anti_peep: bool,
    /// iOS `NEPacketTunnelProvider` ~50 MB NetworkExtension memory ceiling.
    pub low_memory_ext_budget_mb: Option<u32>,
    /// `true` on HarmonyOS: always render custom styled `Dialog` / Bottom Action `Sheet`
    /// instead of ArkUI native `AlertDialog` (which lacks a native red destructive role).
    pub destructive_uses_custom_dialog: bool,
}

impl PlatformCapabilities {
    pub fn for_platform(platform: TargetPlatform) -> Self {
        match platform {
            TargetPlatform::MacOs => Self {
                concurrency: TunnelConcurrency::MultiInstance,
                supports_faketcp: true,
                supports_raw_icmp_ping: true,
                supports_udp_broadcast_relay: false,
                supports_socket_mark: false,
                supports_service_mode: true,
                supports_app_updates: true,
                supports_system_tray: true,
                avoid_tray_tooltip: true,
                supports_live_view: false,
                supports_quick_tile: false,
                supports_app_split_tunnel: false,
                supports_knock_share: false,
                supports_dlp_anti_peep: false,
                low_memory_ext_budget_mb: None,
                destructive_uses_custom_dialog: false,
            },
            TargetPlatform::Windows => Self {
                concurrency: TunnelConcurrency::MultiInstance,
                supports_faketcp: true,
                supports_raw_icmp_ping: true,
                supports_udp_broadcast_relay: true,
                supports_socket_mark: false,
                supports_service_mode: true,
                supports_app_updates: true,
                supports_system_tray: true,
                avoid_tray_tooltip: false,
                supports_live_view: false,
                supports_quick_tile: false,
                supports_app_split_tunnel: false,
                supports_knock_share: false,
                supports_dlp_anti_peep: false,
                low_memory_ext_budget_mb: None,
                destructive_uses_custom_dialog: false,
            },
            TargetPlatform::Linux => Self {
                concurrency: TunnelConcurrency::MultiInstance,
                supports_faketcp: true,
                supports_raw_icmp_ping: true,
                supports_udp_broadcast_relay: false,
                supports_socket_mark: true,
                supports_service_mode: true,
                supports_app_updates: true,
                supports_system_tray: true,
                avoid_tray_tooltip: false,
                supports_live_view: false,
                supports_quick_tile: false,
                supports_app_split_tunnel: false,
                supports_knock_share: false,
                supports_dlp_anti_peep: false,
                low_memory_ext_budget_mb: None,
                destructive_uses_custom_dialog: false,
            },
            TargetPlatform::Android => Self {
                concurrency: TunnelConcurrency::MultiInstance,
                supports_faketcp: true,
                supports_raw_icmp_ping: true,
                supports_udp_broadcast_relay: false,
                supports_socket_mark: false,
                supports_service_mode: false,
                supports_app_updates: false,
                supports_system_tray: false,
                avoid_tray_tooltip: false,
                supports_live_view: false,
                supports_quick_tile: true,
                supports_app_split_tunnel: true,
                supports_knock_share: false,
                supports_dlp_anti_peep: false,
                low_memory_ext_budget_mb: None,
                destructive_uses_custom_dialog: false,
            },
            TargetPlatform::Ios => Self {
                concurrency: TunnelConcurrency::SingleActiveTunnel,
                supports_faketcp: false,
                supports_raw_icmp_ping: false,
                supports_udp_broadcast_relay: false,
                supports_socket_mark: false,
                supports_service_mode: false,
                supports_app_updates: false,
                supports_system_tray: false,
                avoid_tray_tooltip: false,
                supports_live_view: false,
                supports_quick_tile: false,
                supports_app_split_tunnel: false,
                supports_knock_share: false,
                supports_dlp_anti_peep: false,
                low_memory_ext_budget_mb: Some(50),
                destructive_uses_custom_dialog: false,
            },
            TargetPlatform::HarmonyOs { desktop_2in1 } => Self {
                concurrency: TunnelConcurrency::SingleActiveTunnel,
                supports_faketcp: false,
                supports_raw_icmp_ping: false,
                supports_udp_broadcast_relay: false,
                supports_socket_mark: false,
                supports_service_mode: false,
                supports_app_updates: false,
                supports_system_tray: desktop_2in1,
                avoid_tray_tooltip: false,
                supports_live_view: true,
                supports_quick_tile: false,
                supports_app_split_tunnel: true,
                supports_knock_share: true,
                supports_dlp_anti_peep: true,
                low_memory_ext_budget_mb: None,
                destructive_uses_custom_dialog: true,
            },
        }
    }

    pub fn is_single_tunnel(self) -> bool {
        matches!(self.concurrency, TunnelConcurrency::SingleActiveTunnel)
    }
}

/// Detects the current platform using `nsh_core` ambient signals.
///
/// Always checks `platform_name() == "harmonyos"` BEFORE `os()`, because HarmonyOS reports
/// `Os::Android` on phones/tablets and `Os::Linux` on 2-in-1 desktop devices.
/// Safe to call outside an active NSH engine (e.g. unit tests) via compile-time fallback.
pub fn detect_target_platform() -> TargetPlatform {
    if let Some(os_val) = nsh_core::prelude::try_os() {
        let name = nsh_core::prelude::platform_name();
        if name.eq_ignore_ascii_case("harmonyos") {
            let desktop_2in1 =
                nsh_core::prelude::is_desktop() || nsh_core::prelude::idiom() == Idiom::Desktop;
            return TargetPlatform::HarmonyOs { desktop_2in1 };
        }
        return match os_val {
            Os::MacOs => TargetPlatform::MacOs,
            Os::Windows => TargetPlatform::Windows,
            Os::Linux => TargetPlatform::Linux,
            Os::Android => TargetPlatform::Android,
            Os::Ios => TargetPlatform::Ios,
            Os::Web => {
                if nsh_core::prelude::is_desktop() {
                    TargetPlatform::Linux
                } else {
                    TargetPlatform::Android
                }
            }
        };
    }

    // Outside an NSH engine thread (pure unit tests): infer from compile-time target.
    #[cfg(target_env = "ohos")]
    {
        TargetPlatform::HarmonyOs { desktop_2in1: false }
    }
    #[cfg(all(target_os = "macos", not(target_env = "ohos")))]
    {
        TargetPlatform::MacOs
    }
    #[cfg(target_os = "windows")]
    {
        TargetPlatform::Windows
    }
    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    {
        TargetPlatform::Linux
    }
    #[cfg(target_os = "android")]
    {
        TargetPlatform::Android
    }
    #[cfg(target_os = "ios")]
    {
        TargetPlatform::Ios
    }
    #[cfg(not(any(
        target_env = "ohos",
        target_os = "macos",
        target_os = "windows",
        target_os = "linux",
        target_os = "android",
        target_os = "ios"
    )))]
    {
        TargetPlatform::Linux
    }
}

/// A single selectable application returned by the platform host for App Split Tunneling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledAppEntry {
    pub bundle_id: String,
    pub display_name: String,
}

/// Result of querying installed applications from the native OS host for App Split Tunneling.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum InstalledAppsState {
    /// Host query has not completed yet.
    #[default]
    Loading,
    /// Native OS returned a full installed-app list (e.g. Android `PackageManager`).
    Loaded(Vec<InstalledAppEntry>),
    /// Native OS restricts or cannot enumerate installed applications (e.g. HarmonyOS sandbox
    /// without `ohos.permission.GET_INSTALLED_BUNDLE_LIST`, or Android without package visibility).
    /// `detected` holds any verified entries returned by the host (typically empty on HarmonyOS).
    Restricted {
        detected: Vec<InstalledAppEntry>,
        reason: Option<String>,
    },
}

/// Validates a HarmonyOS Bundle Name or Android Package Name (reverse-DNS identifier, e.g.
/// `com.tencent.wechat`, `com.huawei.hmos.browser`, `org.mozilla.firefox`).
pub fn is_valid_app_bundle_id(raw: &str) -> bool {
    let s = raw.trim();
    if s.len() < 3 || s.len() > 128 || !s.contains('.') {
        return false;
    }
    let mut segment_count = 0usize;
    for seg in s.split('.') {
        if seg.is_empty() {
            return false;
        }
        let mut chars = seg.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if !first.is_ascii_alphabetic() {
            return false;
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return false;
        }
        segment_count += 1;
    }
    segment_count >= 2
}

/// Splits user-entered bundle/package IDs (comma, Chinese comma, semicolon, whitespace, or
/// newline separated) into deduplicated `(valid, invalid)` vectors.
pub fn parse_app_bundle_ids(raw: &str) -> (Vec<String>, Vec<String>) {
    let mut valid = Vec::new();
    let mut invalid = Vec::new();
    for token in raw.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | '，' | ';' | '；')
    }) {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            continue;
        }
        if is_valid_app_bundle_id(trimmed) {
            if !valid.iter().any(|existing| existing == trimmed) {
                valid.push(trimmed.to_string());
            }
        } else if !invalid.iter().any(|existing| existing == trimmed) {
            invalid.push(trimmed.to_string());
        }
    }
    (valid, invalid)
}

/// Parses a host `easytier.listInstalledApps` / `easytier.installedAppsResult` JSON payload.
pub fn parse_installed_apps_reply(val: &serde_json::Value) -> InstalledAppsState {
    let restricted_flag = val
        .get("restricted")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let reason = val
        .get("reason")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let items = val
        .get("apps")
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array());

    let mut apps = Vec::new();
    if let Some(arr) = items {
        for item in arr {
            let bundle_id = item
                .get("bundleName")
                .or_else(|| item.get("bundle_id"))
                .or_else(|| item.get("bundleId"))
                .or_else(|| item.get("packageName"))
                .or_else(|| item.get("package_name"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let Some(bundle_id) = bundle_id else {
                continue;
            };
            if apps
                .iter()
                .any(|existing: &InstalledAppEntry| existing.bundle_id == bundle_id)
            {
                continue;
            }
            let display_name = item
                .get("label")
                .or_else(|| item.get("displayName"))
                .or_else(|| item.get("display_name"))
                .or_else(|| item.get("name"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(bundle_id)
                .to_string();
            apps.push(InstalledAppEntry {
                bundle_id: bundle_id.to_string(),
                display_name,
            });
        }
    }
    apps.sort_by(|a, b| {
        a.display_name
            .to_ascii_lowercase()
            .cmp(&b.display_name.to_ascii_lowercase())
            .then_with(|| a.bundle_id.cmp(&b.bundle_id))
    });

    if restricted_flag || apps.is_empty() {
        InstalledAppsState::Restricted {
            detected: apps,
            reason,
        }
    } else {
        InstalledAppsState::Loaded(apps)
    }
}

/// Summary pushed to OS system tray, HarmonyOS Live View, or Android Quick Tile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveStatusSnapshot {
    pub active_count: usize,
    pub primary_id: Option<Uuid>,
    pub primary_name: Option<String>,
    pub virtual_ip: Option<String>,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub degraded: bool,
    pub reconnecting: bool,
}

/// Cold-start orphan recovery fence check result.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OrphanRecoveryStatus {
    #[default]
    Clean,
    RequiresCleanup {
        stale_attempt_id: String,
        reason: String,
    },
}

/// Token issued when a VPN authorization attempt is initiated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpnAuthAttempt {
    pub instance_id: Uuid,
    pub attempt_id: String,
    pub generation: u64,
    pub timeout_secs: u64,
}

/// Unified 6-platform system bridge implemented by desktop, mobile, and HarmonyOS adapters.
pub trait PlatformBridge: Send + Sync {
    fn platform(&self) -> TargetPlatform;
    fn capabilities(&self) -> PlatformCapabilities;

    /// Initiates OS VPN authorization / extension bootstrap.
    ///
    /// On HarmonyOS (`VpnExtensionAbility`), `startVpnExtensionAbility()` may leave its system
    /// Promise pending on first consent — callers MUST NOT treat `Ok(())` here as `Connected`
    /// until the engine confirms a live TUN fd & runtime snapshot.
    fn begin_vpn_auth(
        &self,
        attempt: &VpnAuthAttempt,
        toml_config: &str,
        split: &SplitTunnelPolicy,
    ) -> Result<(), String>;

    /// Requests cancellation / teardown of an in-flight or active OS VPN extension attempt.
    fn cancel_or_stop_vpn(&self, instance_id: Uuid, generation: u64) -> Result<(), String>;

    /// Notifies an out-of-process OS VPN extension (e.g. HarmonyOS `:vpn`) of a physical network
    /// bearer change (`Wi-Fi <-> Cellular`) so it soft-reconnects inside the extension process.
    fn notify_network_roam(&self, _instance_id: Uuid, _toml_config: &str) -> Result<(), String> {
        Ok(())
    }

    /// Reconciles persistent `operationMarker` / lease fence on cold start.
    fn check_orphan_recovery(&self) -> OrphanRecoveryStatus;

    /// Clears local persistent orphan-fence state when the OS VPN extension confirms a live
    /// `vpnReady` or clean `vpnStopped`/`vpnError` transition — WITHOUT posting any host teardown!
    fn acknowledge_vpn_lifecycle_settled(&self) -> Result<(), String> {
        Ok(())
    }

    /// Clears a residual orphan recovery fence after user explicitly confirms cold-start cleanup.
    fn clear_orphan_fence(&self) -> Result<(), String>;

    /// Syncs OS-level live indicators (Desktop/2-in-1 Tray, HarmonyOS Live View, Android Tile).
    fn sync_live_status(&self, snapshot: &LiveStatusSnapshot);

    /// Updates OS close-to-tray policy (`QuitMode::Explicit` vs `QuitMode::LastWindowClosed`).
    fn apply_close_behavior(&self, minimize_to_tray: bool);

    /// Updates OS login-item / autostart registration.
    fn set_launch_at_login(&self, enabled: bool) -> Result<(), String>;

    /// Lists selectable applications for Split Tunneling (Android & HarmonyOS).
    fn list_installed_apps(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Reports whether HarmonyOS `dlpAntiPeep` anti-peep masking is currently active.
    fn is_anti_peep_active(&self) -> bool {
        false
    }

    /// Requests the native mobile/HarmonyOS host to open its camera QR scanner
    /// (result delivered asynchronously via `easytier.qrScanResult` host event).
    fn request_qr_scan(&self) -> Result<(), String> {
        Err("QR scanning requires a mobile or HarmonyOS host camera".to_string())
    }

    /// Triggers HarmonyOS Knock-to-Share / system share handoff with `payload`.
    fn trigger_knock_share(&self, _payload: &str) -> Result<(), String> {
        Err("Knock-to-Share is only available on HarmonyOS".to_string())
    }
}

/// Constructs the platform-appropriate [`PlatformBridge`] for `platform`.
pub fn create_platform_bridge(platform: TargetPlatform) -> Arc<dyn PlatformBridge> {
    create_platform_bridge_with_dir(platform, None)
}

/// Extracts structured TUN address/route/MTU/DNS fields from an EasyTier TOML string for
/// Android `VpnService.Builder`, HarmonyOS `VpnConnection.create`, and iOS `NEPacketTunnelProvider`.
pub(crate) fn extract_tun_bootstrap_fields(toml_config: &str) -> serde_json::Map<String, serde_json::Value> {
    let mut map = serde_json::Map::new();
    let Ok((cfg, _)) = parse_toml(toml_config) else {
        map.insert("routes".into(), serde_json::Value::Array(Vec::new()));
        return map;
    };
    map.insert(
        "dhcp".into(),
        serde_json::Value::Bool(cfg.dhcp == DhcpMode::Enabled),
    );
    map.insert(
        "networkName".into(),
        serde_json::Value::String(cfg.network_name.clone()),
    );
    if let Some(ref v4) = cfg.ipv4
        && let Ok((addr, prefix)) = parse_ipv4_inet(v4)
    {
        map.insert("virtualIpv4".into(), serde_json::Value::String(addr.to_string()));
        map.insert("ipv4Prefix".into(), serde_json::Value::Number(prefix.into()));
    }
    if let Some(ref v6) = cfg.ipv6
        && let Some((addr, pref_str)) = v6.trim().split_once('/')
        && let Ok(prefix) = pref_str.parse::<u8>()
    {
        map.insert("virtualIpv6".into(), serde_json::Value::String(addr.to_string()));
        map.insert("ipv6Prefix".into(), serde_json::Value::Number(prefix.into()));
    }
    map.insert("mtu".into(), serde_json::Value::Number(cfg.flags.mtu.into()));
    map.insert("magicDns".into(), serde_json::Value::Bool(cfg.flags.accept_dns));
    map.insert(
        "enableExitNode".into(),
        serde_json::Value::Bool(cfg.flags.enable_exit_node || !cfg.exit_nodes.is_empty()),
    );
    map.insert("noTun".into(), serde_json::Value::Bool(!cfg.flags.enable_tun));
    let mut routes: Vec<serde_json::Value> = cfg
        .routes
        .iter()
        .map(|r| serde_json::Value::String(r.clone()))
        .collect();
    for pn in &cfg.proxy_networks {
        let cidr = pn.mapped_cidr.as_ref().unwrap_or(&pn.cidr);
        routes.push(serde_json::Value::String(cidr.clone()));
    }
    map.insert("routes".into(), serde_json::Value::Array(routes));
    map
}

/// Constructs the platform-appropriate [`PlatformBridge`] anchored at an optional app data dir
/// (used by [`harmonyos::HarmonyOsBridge`] for crash-durable orphan VPN fence persistence).
pub fn create_platform_bridge_with_dir(
    platform: TargetPlatform,
    data_dir: Option<PathBuf>,
) -> Arc<dyn PlatformBridge> {
    // Ensure exported C-ABI FFI symbols (`easytier_gui_attach_tun_fd`, etc.) stay linked in cdylibs.
    std::hint::black_box(easytier_gui_core::exported_ffi_symbol_table());
    match platform {
        TargetPlatform::MacOs | TargetPlatform::Windows | TargetPlatform::Linux => {
            Arc::new(desktop::DesktopBridge::new(platform))
        }
        TargetPlatform::HarmonyOs { desktop_2in1 } => {
            Arc::new(harmonyos::HarmonyOsBridge::with_data_dir(
                desktop_2in1,
                data_dir,
            ))
        }
        TargetPlatform::Android => Arc::new(mobile::AndroidBridge::new()),
        TargetPlatform::Ios => Arc::new(mobile::IosBridge::new()),
    }
}

// ============================================================================
// Pure-Rust SingleTunGuard (FIFO + Monotonic Generation + 15s Pending-Promise)
// ============================================================================

/// Pending serialized operation recorded in [`SingleTunGuard`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TunOpKind {
    Start { instance_id: Uuid },
    Stop { instance_id: Uuid },
    Switch { from_id: Uuid, to_id: Uuid },
    SoftRestart { instance_id: Uuid },
}

#[derive(Debug, Default)]
struct SingleTunState {
    active_instance: Option<Uuid>,
    active_attempt_id: Option<String>,
    auth_started_at: Option<Instant>,
    queue: VecDeque<TunOpKind>,
}

/// Enforces Single-TUN exclusivity, monotonic `generation` fencing, FIFO op serialization,
/// and the 60-second HarmonyOS/iOS first-use VPN Pending-Promise authorization timeout.
pub struct SingleTunGuard {
    single_tunnel: bool,
    generation: AtomicU64,
    auth_timeout: Duration,
    state: Mutex<SingleTunState>,
}

impl SingleTunGuard {
    pub const DEFAULT_AUTH_TIMEOUT_SECS: u64 = 60;

    pub fn new(single_tunnel: bool) -> Self {
        Self {
            single_tunnel,
            generation: AtomicU64::new(1),
            auth_timeout: Duration::from_secs(Self::DEFAULT_AUTH_TIMEOUT_SECS),
            state: Mutex::new(SingleTunState::default()),
        }
    }

    pub fn is_single_tunnel(&self) -> bool {
        self.single_tunnel
    }

    pub fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Advances the monotonic generation, invalidating all stale/late async callbacks.
    pub fn next_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Returns `true` only if `gen` matches the latest active generation.
    pub fn is_current(&self, gen_id: u64) -> bool {
        self.current_generation() == gen_id
    }

    /// Starts a tracked VPN authorization attempt with fresh `generation` & `attempt_id`.
    pub fn begin_attempt(&self, instance_id: Uuid) -> VpnAuthAttempt {
        let generation = self.next_generation();
        let attempt_id = format!("att-{}-{}", generation, Uuid::new_v4().simple());
        if let Ok(mut guard) = self.state.lock() {
            guard.active_instance = Some(instance_id);
            guard.active_attempt_id = Some(attempt_id.clone());
            guard.auth_started_at = Some(Instant::now());
            guard.queue.push_back(TunOpKind::Start { instance_id });
        }
        VpnAuthAttempt {
            instance_id,
            attempt_id,
            generation,
            timeout_secs: self.auth_timeout.as_secs(),
        }
    }

    /// Checks whether an active `authorizing` phase has exceeded the 15s Pending-Promise limit.
    pub fn is_auth_timed_out(&self) -> bool {
        self.state
            .lock()
            .ok()
            .and_then(|g| g.auth_started_at)
            .is_some_and(|started| started.elapsed() >= self.auth_timeout)
    }

    /// Returns `(instance_id, generation)` if an `Authorizing` attempt has exceeded the 15s
    /// HarmonyOS Pending-Promise timeout so the store can cleanly fail and fence it.
    pub fn timed_out_auth_instance(&self) -> Option<(Uuid, u64)> {
        let guard = self.state.lock().ok()?;
        let started = guard.auth_started_at?;
        if started.elapsed() >= self.auth_timeout {
            Some((guard.active_instance?, self.current_generation()))
        } else {
            None
        }
    }

    /// Marks authorization/connection settled for `generation` (clears pending-Promise clock).
    pub fn mark_connected(&self, instance_id: Uuid, generation: u64) -> bool {
        if !self.is_current(generation) {
            return false;
        }
        if let Ok(mut guard) = self.state.lock() {
            guard.active_instance = Some(instance_id);
            guard.auth_started_at = None;
            guard.queue.pop_front();
        }
        true
    }

    /// Invalidates current attempt on user cancel/stop and returns the new fence generation.
    pub fn cancel_or_stop(&self, instance_id: Uuid) -> u64 {
        let generation = self.next_generation();
        if let Ok(mut guard) = self.state.lock() {
            if guard.active_instance == Some(instance_id) {
                guard.active_instance = None;
                guard.active_attempt_id = None;
                guard.auth_started_at = None;
            }
            guard.queue.push_back(TunOpKind::Stop { instance_id });
            if guard.queue.len() > 16 {
                guard.queue.pop_front();
            }
        }
        generation
    }

    pub fn active_instance(&self) -> Option<Uuid> {
        self.state.lock().ok().and_then(|g| g.active_instance)
    }
}

// ============================================================================
// Pure-Rust NetworkChangeWatchdog (Baseline + Self-VPN Filter + 500ms Debounce)
// ============================================================================

/// Outcome returned when evaluating a network bearer observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogAction {
    /// Initial baseline captured or non-physical (`vpn-tun` / `Other`) flap ignored.
    Ignore,
    /// Physical bearer switched; caller should debounce `500ms` before soft-restarting kernel.
    ScheduleSoftRestart { debounce_ms: u64 },
    /// Network went completely offline; pause retries until bearer returns.
    PausedOffline,
}

/// Pure-Rust bearer-transition state machine mirroring `EasyTier-ArkTS` `NetworkChangeWatchdog`.
#[derive(Debug)]
pub struct NetworkChangeWatchdog {
    baseline: Option<NetworkKind>,
    last_trigger: Option<Instant>,
    suppress_until: Option<Instant>,
    debounce_ms: u64,
    retry_count: u8,
    max_retries: u8,
}

impl Default for NetworkChangeWatchdog {
    fn default() -> Self {
        Self::new(500, 3)
    }
}

impl NetworkChangeWatchdog {
    pub fn new(debounce_ms: u64, max_retries: u8) -> Self {
        Self {
            baseline: None,
            last_trigger: None,
            suppress_until: None,
            debounce_ms,
            retry_count: 0,
            max_retries,
        }
    }

    pub fn debounce_ms(&self) -> u64 {
        self.debounce_ms
    }

    /// Suppresses soft-restart triggers for `duration` (e.g. `3s` while `vpn-tun` is activating)
    /// while keeping `baseline` synchronized with the physical bearer.
    pub fn suppress_for(&mut self, duration: Duration) {
        self.suppress_until = Some(Instant::now() + duration);
    }

    /// Processes a new `nsh_core::network().kind` sample.
    ///
    /// - First physical observation sets the baseline without triggering a spurious cold restart.
    /// - `NetworkKind::Unknown` / self-VPN `Other` flaps are ignored to prevent restart loops.
    /// - Genuine physical switches (e.g. `Wifi <-> Cellular`, `Wifi <-> Wired`) request a
    ///   500ms route-stability debounced soft-restart.
    pub fn observe(&mut self, next: NetworkKind) -> WatchdogAction {
        if matches!(next, NetworkKind::None) {
            if self
                .suppress_until
                .is_some_and(|deadline| Instant::now() < deadline)
            {
                return WatchdogAction::Ignore;
            }
            self.baseline = Some(NetworkKind::None);
            return WatchdogAction::PausedOffline;
        }
        if !matches!(
            next,
            NetworkKind::Wifi | NetworkKind::Cellular | NetworkKind::Wired
        ) {
            // Ignore VPN-interface or indeterminate bearer updates to avoid restart loops.
            return WatchdogAction::Ignore;
        }

        if self
            .suppress_until
            .is_some_and(|deadline| Instant::now() < deadline)
        {
            self.baseline = Some(next);
            return WatchdogAction::Ignore;
        }

        let Some(prev) = self.baseline else {
            self.baseline = Some(next);
            return WatchdogAction::Ignore;
        };

        if prev == next {
            return WatchdogAction::Ignore;
        }

        self.baseline = Some(next);
        self.last_trigger = Some(Instant::now());
        self.retry_count = 0;
        WatchdogAction::ScheduleSoftRestart {
            debounce_ms: self.debounce_ms,
        }
    }

    /// Consumes a retry slot during TUN/kernel soft-restart recovery (returns `false` when exhausted).
    pub fn consume_retry(&mut self) -> bool {
        if self.retry_count >= self.max_retries {
            return false;
        }
        self.retry_count += 1;
        true
    }

    pub fn reset_retries(&mut self) {
        self.retry_count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harmonyos_and_ios_enforce_single_tunnel_while_desktop_and_android_multi() {
        assert!(PlatformCapabilities::for_platform(TargetPlatform::HarmonyOs { desktop_2in1: false }).is_single_tunnel());
        assert!(PlatformCapabilities::for_platform(TargetPlatform::HarmonyOs { desktop_2in1: true }).is_single_tunnel());
        assert!(PlatformCapabilities::for_platform(TargetPlatform::Ios).is_single_tunnel());
        assert!(!PlatformCapabilities::for_platform(TargetPlatform::MacOs).is_single_tunnel());
        assert!(!PlatformCapabilities::for_platform(TargetPlatform::Windows).is_single_tunnel());
        assert!(!PlatformCapabilities::for_platform(TargetPlatform::Linux).is_single_tunnel());
        assert!(!PlatformCapabilities::for_platform(TargetPlatform::Android).is_single_tunnel());

        assert!(PlatformCapabilities::for_platform(TargetPlatform::MacOs).avoid_tray_tooltip);
        assert!(PlatformCapabilities::for_platform(TargetPlatform::Windows).supports_udp_broadcast_relay);
        assert!(PlatformCapabilities::for_platform(TargetPlatform::Linux).supports_socket_mark);
        assert_eq!(PlatformCapabilities::for_platform(TargetPlatform::Ios).low_memory_ext_budget_mb, Some(50));

        // Update checking is strictly supported on Windows, Linux, and macOS only.
        assert!(PlatformCapabilities::for_platform(TargetPlatform::MacOs).supports_app_updates);
        assert!(PlatformCapabilities::for_platform(TargetPlatform::Windows).supports_app_updates);
        assert!(PlatformCapabilities::for_platform(TargetPlatform::Linux).supports_app_updates);
        assert!(!PlatformCapabilities::for_platform(TargetPlatform::Android).supports_app_updates);
        assert!(!PlatformCapabilities::for_platform(TargetPlatform::Ios).supports_app_updates);
        assert!(!PlatformCapabilities::for_platform(TargetPlatform::HarmonyOs { desktop_2in1: false }).supports_app_updates);
        assert!(!PlatformCapabilities::for_platform(TargetPlatform::HarmonyOs { desktop_2in1: true }).supports_app_updates);
    }

    #[test]
    fn single_tun_guard_invalidates_stale_generations() {
        let guard = SingleTunGuard::new(true);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let att_a = guard.begin_attempt(a);
        assert!(guard.is_current(att_a.generation));
        let att_b = guard.begin_attempt(b);
        assert!(!guard.is_current(att_a.generation));
        assert!(guard.is_current(att_b.generation));
        assert!(!guard.mark_connected(a, att_a.generation));
        assert!(guard.mark_connected(b, att_b.generation));
        assert_eq!(guard.active_instance(), Some(b));
    }

    #[test]
    fn network_watchdog_ignores_baseline_and_triggers_500ms_on_wifi_to_cellular() {
        let mut wd = NetworkChangeWatchdog::default();
        assert_eq!(wd.observe(NetworkKind::Wifi), WatchdogAction::Ignore);
        assert_eq!(wd.observe(NetworkKind::Wifi), WatchdogAction::Ignore);
        assert_eq!(wd.observe(NetworkKind::Unknown), WatchdogAction::Ignore);
        assert_eq!(
            wd.observe(NetworkKind::Cellular),
            WatchdogAction::ScheduleSoftRestart { debounce_ms: 500 }
        );
        assert!(wd.consume_retry());
        assert!(wd.consume_retry());
        assert!(wd.consume_retry());
        assert!(!wd.consume_retry());

        // Grace window absorbs self-VPN activation bearer flaps without scheduling a soft restart.
        wd.suppress_for(Duration::from_secs(3));
        assert_eq!(wd.observe(NetworkKind::Wifi), WatchdogAction::Ignore);
    }

    #[test]
    fn validates_and_parses_split_tunnel_bundle_ids() {
        assert!(is_valid_app_bundle_id("com.tencent.wechat"));
        assert!(is_valid_app_bundle_id("com.huawei.hmos.browser"));
        assert!(is_valid_app_bundle_id("org.mozilla.firefox_beta"));
        assert!(is_valid_app_bundle_id("com.my-org.app2"));
        assert!(!is_valid_app_bundle_id("wechat"));
        assert!(!is_valid_app_bundle_id(".com.tencent.mm"));
        assert!(!is_valid_app_bundle_id("com..mm"));
        assert!(!is_valid_app_bundle_id("com.123.app"));
        assert!(!is_valid_app_bundle_id("com.tencent. mm"));

        let (valid, invalid) = parse_app_bundle_ids(
            "com.tencent.wechat, com.huawei.hmos.browser\ncom.tencent.wechat; badid，com.android.chrome",
        );
        assert_eq!(
            valid,
            vec![
                "com.tencent.wechat".to_string(),
                "com.huawei.hmos.browser".to_string(),
                "com.android.chrome".to_string(),
            ]
        );
        assert_eq!(invalid, vec!["badid".to_string()]);
    }

    #[test]
    fn parses_host_installed_apps_reply_for_loaded_and_restricted_states() {
        let restricted_val = serde_json::json!({
            "apps": [],
            "restricted": true,
            "reason": "harmonyos_sandbox",
        });
        assert_eq!(
            parse_installed_apps_reply(&restricted_val),
            InstalledAppsState::Restricted {
                detected: Vec::new(),
                reason: Some("harmonyos_sandbox".to_string()),
            }
        );

        let loaded_val = serde_json::json!({
            "apps": [
                { "bundleName": "org.mozilla.firefox", "label": "Firefox" },
                { "packageName": "com.android.chrome", "displayName": "Chrome" },
                { "bundleName": "com.android.chrome", "label": "Duplicate" },
            ],
            "restricted": false,
        });
        assert_eq!(
            parse_installed_apps_reply(&loaded_val),
            InstalledAppsState::Loaded(vec![
                InstalledAppEntry {
                    bundle_id: "com.android.chrome".to_string(),
                    display_name: "Chrome".to_string(),
                },
                InstalledAppEntry {
                    bundle_id: "org.mozilla.firefox".to_string(),
                    display_name: "Firefox".to_string(),
                },
            ])
        );
    }
}
