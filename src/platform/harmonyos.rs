//! HarmonyOS / OpenHarmony platform adapter (Phone, Tablet, Foldable, and 2-in-1 PC).
//!
//! Communicates cleanly with the ArkTS host / `EasyTierVpnExtensionAbility.ets` via NSH's
//! JSON `host_post` / `on_host_event` channel so the crate compiles cleanly on macOS, Windows,
//! Linux, Android, iOS, and `aarch64-unknown-linux-ohos` without unsafe FFI in the UI crate.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use easytier_gui_core::{
    ProfileStorage, RunningInstanceInfo, SplitTunnelMode, SplitTunnelPolicy,
};
use nsh_core::prelude::*;
use serde_json::json;
use uuid::Uuid;

use super::{
    LiveStatusSnapshot, OrphanRecoveryStatus, PlatformBridge, PlatformCapabilities, TargetPlatform,
    VpnAuthAttempt, extract_tun_bootstrap_fields,
};

const LIVE_VIEW_MIN_INTERVAL: Duration = Duration::from_secs(5);
const LIVE_VIEW_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);
const ORPHAN_FENCE_FILE: &str = "harmonyos_vpn_fence.json";

#[derive(Default)]
struct LiveViewThrottle {
    last_sent_at: Option<Instant>,
    last_signature: String,
}

/// Payload emitted by `EasyTierHostProvider.ets` when `EasyTierVpnExtensionAbility` (`:vpn`)
/// finishes creating `vpn-tun` and starting its embedded EasyTier `v2.7.2` runtime.
#[derive(Debug, Clone, Default)]
pub struct HarmonyVpnReadyEvent {
    pub instance_id: Option<Uuid>,
    pub attempt_id: Option<String>,
    pub generation: Option<u64>,
    pub tun_fd: Option<i32>,
    pub engine_mode: Option<String>,
    pub virtual_ipv4: Option<String>,
    pub telemetry: Option<RunningInstanceInfo>,
}

pub type HarmonyVpnConnectingFn = Box<dyn Fn(Option<Uuid>, Option<u64>) + 'static>;
pub type HarmonyVpnReadyFn = Box<dyn Fn(HarmonyVpnReadyEvent) + 'static>;
pub type HarmonyVpnTelemetryFn = Box<dyn Fn(Option<Uuid>, RunningInstanceInfo) + 'static>;
pub type HarmonyVpnStoppedFn = Box<dyn Fn(Option<Uuid>, Option<String>) + 'static>;
pub type HarmonyVpnErrorFn = Box<dyn Fn(Option<Uuid>, String) + 'static>;

/// HarmonyOS host event callback bundle subscribed at app root initialization.
pub struct HarmonyHostCallbacks {
    pub on_anti_peep: Box<dyn Fn(bool) + 'static>,
    pub on_vpn_connecting: HarmonyVpnConnectingFn,
    pub on_vpn_ready: HarmonyVpnReadyFn,
    pub on_vpn_telemetry: HarmonyVpnTelemetryFn,
    pub on_vpn_stopped: HarmonyVpnStoppedFn,
    pub on_vpn_error: HarmonyVpnErrorFn,
    pub on_qr_scan_result: Box<dyn Fn(String) + 'static>,
}

fn parse_optional_instance_id(val: &serde_json::Value) -> Option<Uuid> {
    val.get("instanceId")
        .or_else(|| val.get("instance_id"))
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
}

/// Parses a [`RunningInstanceInfo`] snapshot from any `easytier.vpnTelemetry` / `vpnReady` JSON
/// shape (`telemetryJson` string, nested `telemetry`/`info` object or string, or root object).
pub(crate) fn parse_harmony_telemetry_payload(
    val: &serde_json::Value,
) -> Option<RunningInstanceInfo> {
    for key in ["telemetryJson", "telemetry_json", "infoJson", "telemetry", "info"] {
        if let Some(field) = val.get(key) {
            if let Some(raw_str) = field.as_str()
                && !raw_str.trim().is_empty()
                && let Ok(parsed) = serde_json::from_str::<RunningInstanceInfo>(raw_str)
            {
                return Some(parsed);
            }
            if field.is_object()
                && let Ok(parsed) = serde_json::from_value::<RunningInstanceInfo>(field.clone())
            {
                return Some(parsed);
            }
        }
    }
    if val.get("node_info").is_some()
        && let Ok(parsed) = serde_json::from_value::<RunningInstanceInfo>(val.clone())
    {
        return Some(parsed);
    }
    None
}

/// HarmonyOS platform bridge covering Phone, Tablet/Foldable, and HarmonyOS 2-in-1.
pub struct HarmonyOsBridge {
    desktop_2in1: bool,
    caps: PlatformCapabilities,
    live_view: Mutex<LiveViewThrottle>,
    anti_peep: AtomicBool,
    fence_path: PathBuf,
    orphan_marker: Mutex<Option<String>>,
}

impl HarmonyOsBridge {
    pub fn new(desktop_2in1: bool) -> Self {
        Self::with_data_dir(desktop_2in1, None)
    }

    pub fn with_data_dir(desktop_2in1: bool, data_dir: Option<PathBuf>) -> Self {
        let platform = TargetPlatform::HarmonyOs { desktop_2in1 };
        let base_dir =
            data_dir.unwrap_or_else(|| ProfileStorage::default_app_dir().base_dir().to_path_buf());
        let fence_path = base_dir.join(ORPHAN_FENCE_FILE);
        let persisted_marker = Self::read_fence_file(&fence_path);
        Self {
            desktop_2in1,
            caps: PlatformCapabilities::for_platform(platform),
            live_view: Mutex::new(LiveViewThrottle::default()),
            anti_peep: AtomicBool::new(false),
            fence_path,
            orphan_marker: Mutex::new(persisted_marker),
        }
    }

    fn read_fence_file(path: &PathBuf) -> Option<String> {
        let raw = fs::read_to_string(path).ok()?;
        let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
        val.get("attemptId")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    }

    fn persist_fence_file(&self, marker: Option<&str>) {
        match marker {
            Some(attempt_id) => {
                if let Some(parent) = self.fence_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let payload = json!({ "attemptId": attempt_id }).to_string();
                let tmp = self.fence_path.with_extension("json.tmp");
                if fs::write(&tmp, payload.as_bytes()).is_ok() {
                    let _ = fs::rename(&tmp, &self.fence_path);
                }
            }
            None => {
                let _ = fs::remove_file(&self.fence_path);
            }
        }
    }

    /// Updates cached `dlpAntiPeep` anti-peep flag when the HarmonyOS host emits an event.
    pub fn set_anti_peep_active(&self, active: bool) {
        self.anti_peep.store(active, Ordering::Release);
    }

    /// Subscribes the active NSH surface to HarmonyOS host events (`easytier.antiPeep`,
    /// `easytier.vpnConnecting`, `easytier.vpnReady`, `easytier.vpnTelemetry`,
    /// `easytier.vpnStopped`, `easytier.vpnError`, `easytier.qrScanResult`).
    pub fn attach_host_listeners(callbacks: HarmonyHostCallbacks) {
        if try_os().is_none() {
            return;
        }
        let on_anti_peep = callbacks.on_anti_peep;
        on_host_event("easytier.antiPeep", move |val| {
            let active = val
                .get("active")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            on_anti_peep(active);
        });

        let on_vpn_connecting = callbacks.on_vpn_connecting;
        on_host_event("easytier.vpnConnecting", move |val| {
            let instance_id = parse_optional_instance_id(val);
            let generation = val.get("generation").and_then(|v| v.as_u64());
            on_vpn_connecting(instance_id, generation);
        });

        let on_vpn_ready = callbacks.on_vpn_ready;
        on_host_event("easytier.vpnReady", move |val| {
            let ev = HarmonyVpnReadyEvent {
                instance_id: parse_optional_instance_id(val),
                attempt_id: val
                    .get("attemptId")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
                generation: val.get("generation").and_then(|v| v.as_u64()),
                tun_fd: val
                    .get("tunFd")
                    .or_else(|| val.get("fd"))
                    .or_else(|| val.get("tun_fd"))
                    .and_then(|v| v.as_i64())
                    .and_then(|n| i32::try_from(n).ok()),
                engine_mode: val
                    .get("engineMode")
                    .or_else(|| val.get("engine_mode"))
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
                virtual_ipv4: val
                    .get("virtualIpv4")
                    .or_else(|| val.get("virtual_ipv4"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(ToString::to_string),
                telemetry: parse_harmony_telemetry_payload(val),
            };
            on_vpn_ready(ev);
        });

        let on_vpn_telemetry = callbacks.on_vpn_telemetry;
        on_host_event("easytier.vpnTelemetry", move |val| {
            let instance_id = parse_optional_instance_id(val);
            if let Some(info) = parse_harmony_telemetry_payload(val) {
                on_vpn_telemetry(instance_id, info);
            }
        });

        let on_vpn_stopped = callbacks.on_vpn_stopped;
        on_host_event("easytier.vpnStopped", move |val| {
            let instance_id = parse_optional_instance_id(val);
            let reason = val
                .get("reason")
                .or_else(|| val.get("message"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            on_vpn_stopped(instance_id, reason);
        });

        let on_vpn_error = callbacks.on_vpn_error;
        on_host_event("easytier.vpnError", move |val| {
            let instance_id = parse_optional_instance_id(val);
            let message = val
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("HarmonyOS VPN extension reported an error")
                .to_string();
            on_vpn_error(instance_id, message);
        });

        let on_qr_scan_result = callbacks.on_qr_scan_result;
        on_host_event("easytier.qrScanResult", move |val| {
            if let Some(payload) = val
                .get("text")
                .or_else(|| val.get("payload"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                on_qr_scan_result(payload.to_string());
            }
        });
    }
}

impl PlatformBridge for HarmonyOsBridge {
    fn platform(&self) -> TargetPlatform {
        TargetPlatform::HarmonyOs {
            desktop_2in1: self.desktop_2in1,
        }
    }

    fn capabilities(&self) -> PlatformCapabilities {
        self.caps
    }

    fn begin_vpn_auth(
        &self,
        attempt: &VpnAuthAttempt,
        toml_config: &str,
        split: &SplitTunnelPolicy,
    ) -> Result<(), String> {
        // Persist durable in-flight attempt marker to disk so cold-start orphan recovery
        // survives process crashes/kills until explicit teardown or cleanup.
        if let Ok(mut marker) = self.orphan_marker.lock() {
            *marker = Some(attempt.attempt_id.clone());
        }
        self.persist_fence_file(Some(&attempt.attempt_id));

        let split_mode = match split.mode {
            SplitTunnelMode::AllApps => "off",
            SplitTunnelMode::BypassSelected => "blacklist",
            SplitTunnelMode::OnlySelected => "whitelist",
        };

        // Descriptor-free bootstrap payload forwarded to `EasyTierVpnExtensionAbility.ets`
        // via NSH host channel (`NshSurface.handle("easytier.vpnStart", ...)`).
        if try_os().is_some() {
            let mut payload = extract_tun_bootstrap_fields(toml_config);
            payload.insert("instanceId".into(), json!(attempt.instance_id.to_string()));
            payload.insert("attemptId".into(), json!(attempt.attempt_id));
            payload.insert("generation".into(), json!(attempt.generation));
            payload.insert("timeoutSecs".into(), json!(attempt.timeout_secs));
            payload.insert("splitMode".into(), json!(split_mode));
            payload.insert("splitApps".into(), json!(split.bundle_ids));
            payload.insert("tomlConfig".into(), json!(toml_config));
            host_post("easytier.vpnStart", serde_json::Value::Object(payload));
        }
        Ok(())
    }

    fn cancel_or_stop_vpn(&self, instance_id: Uuid, generation: u64) -> Result<(), String> {
        if let Ok(mut marker) = self.orphan_marker.lock() {
            *marker = None;
        }
        self.persist_fence_file(None);
        if try_os().is_some() {
            host_post(
                "easytier.vpnStop",
                json!({
                    "instanceId": instance_id.to_string(),
                    "generation": generation,
                }),
            );
        }
        Ok(())
    }

    fn notify_network_roam(&self, instance_id: Uuid, toml_config: &str) -> Result<(), String> {
        if try_os().is_some() {
            let mut payload = extract_tun_bootstrap_fields(toml_config);
            payload.insert("instanceId".into(), json!(instance_id.to_string()));
            payload.insert("tomlConfig".into(), json!(toml_config));
            host_post("easytier.vpnReconnect", serde_json::Value::Object(payload));
        }
        Ok(())
    }

    fn check_orphan_recovery(&self) -> OrphanRecoveryStatus {
        let stale = self
            .orphan_marker
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .or_else(|| Self::read_fence_file(&self.fence_path));
        match stale {
            Some(stale_attempt_id) => OrphanRecoveryStatus::RequiresCleanup {
                stale_attempt_id,
                reason: "Previous HarmonyOS VPN session did not confirm teardown.".to_string(),
            },
            None => OrphanRecoveryStatus::Clean,
        }
    }

    fn acknowledge_vpn_lifecycle_settled(&self) -> Result<(), String> {
        if let Ok(mut marker) = self.orphan_marker.lock() {
            *marker = None;
        }
        self.persist_fence_file(None);
        Ok(())
    }

    fn clear_orphan_fence(&self) -> Result<(), String> {
        if let Ok(mut marker) = self.orphan_marker.lock() {
            *marker = None;
        }
        self.persist_fence_file(None);
        if try_os().is_some() {
            host_post("easytier.vpnClearFence", json!({}));
        }
        Ok(())
    }

    fn sync_live_status(&self, snapshot: &LiveStatusSnapshot) {
        if try_os().is_none() {
            return;
        }
        // HarmonyOS `LIVE_VIEW` notification throttle: >=5s min update interval, 30s heartbeat
        // when unchanged (verified from `EasyTier-ArkTS/NoticeHelper.ets`).
        let signature = format!(
            "{}:{}:{}:{}:{}:{}",
            snapshot.active_count,
            snapshot.primary_name.as_deref().unwrap_or(""),
            snapshot.rx_bps / 1024,
            snapshot.tx_bps / 1024,
            snapshot.degraded,
            snapshot.reconnecting
        );
        let now = Instant::now();
        let should_send = if let Ok(mut guard) = self.live_view.lock() {
            let force_clear = snapshot.active_count == 0 && !guard.last_signature.is_empty();
            let elapsed = guard
                .last_sent_at
                .map(|t| now.saturating_duration_since(t))
                .unwrap_or(LIVE_VIEW_HEARTBEAT_INTERVAL);
            let allowed = force_clear
                || (elapsed >= LIVE_VIEW_MIN_INTERVAL && signature != guard.last_signature)
                || (snapshot.active_count > 0 && elapsed >= LIVE_VIEW_HEARTBEAT_INTERVAL);
            if allowed {
                guard.last_sent_at = Some(now);
                guard.last_signature = if snapshot.active_count == 0 {
                    String::new()
                } else {
                    signature
                };
            }
            allowed
        } else {
            false
        };

        if should_send {
            host_post(
                "easytier.liveView",
                json!({
                    "active": snapshot.active_count > 0,
                    "title": snapshot.primary_name,
                    "virtualIp": snapshot.virtual_ip,
                    "rxBps": snapshot.rx_bps,
                    "txBps": snapshot.tx_bps,
                    "degraded": snapshot.degraded,
                    "reconnecting": snapshot.reconnecting,
                }),
            );
        }
    }

    fn apply_close_behavior(&self, minimize_to_tray: bool) {
        if self.desktop_2in1 && try_os().is_some() {
            nsh_core::element::desktop::set_quit_mode(if minimize_to_tray {
                nsh_core::desktop::QuitMode::Explicit
            } else {
                nsh_core::desktop::QuitMode::LastWindowClosed
            });
        }
    }

    fn set_launch_at_login(&self, _enabled: bool) -> Result<(), String> {
        Ok(())
    }

    fn list_installed_apps(&self) -> Vec<(String, String)> {
        // Non-system HarmonyOS apps cannot call `bundleManager.getAllBundleInfo()`
        // (`ohos.permission.GET_INSTALLED_BUNDLE_LIST` is restricted). Never return hardcoded
        // placeholder packages; `AppStore::refresh_installed_apps()` queries `easytier.listInstalledApps`
        // dynamically and falls back to manual Bundle Name entry when restricted.
        Vec::new()
    }

    fn is_anti_peep_active(&self) -> bool {
        self.anti_peep.load(Ordering::Acquire)
    }

    fn request_qr_scan(&self) -> Result<(), String> {
        if try_os().is_some() {
            host_post("easytier.qrScan", json!({ "source": "harmonyos" }));
        }
        Ok(())
    }

    fn trigger_knock_share(&self, payload: &str) -> Result<(), String> {
        if try_os().is_some() {
            host_post(
                "easytier.knockShare",
                json!({
                    "payload": payload,
                    "mimeType": "text/plain",
                }),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use easytier_gui_core::{ConnectionState, HealthState};

    use super::*;

    #[test]
    fn parses_harmony_telemetry_from_string_nested_object_and_root() {
        let id = Uuid::new_v4();
        let mut snap = RunningInstanceInfo {
            instance_id: id,
            state: ConnectionState::Connected {
                health: HealthState::Healthy,
            },
            rx_bps: 4096,
            tx_bps: 2048,
            ..Default::default()
        };
        snap.node_info.virtual_ipv4 = Some("10.144.144.8/24".to_string());
        let raw_json = serde_json::to_string(&snap).unwrap();

        let wrapped_str = json!({
            "instanceId": id.to_string(),
            "telemetryJson": raw_json,
        });
        let p1 = parse_harmony_telemetry_payload(&wrapped_str).expect("telemetryJson string");
        assert_eq!(p1.instance_id, id);
        assert_eq!(
            p1.node_info.virtual_ipv4.as_deref(),
            Some("10.144.144.8/24")
        );
        assert_eq!(p1.rx_bps, 4096);

        let wrapped_obj = json!({
            "instanceId": id.to_string(),
            "telemetry": serde_json::to_value(&snap).unwrap(),
        });
        let p2 = parse_harmony_telemetry_payload(&wrapped_obj).expect("nested telemetry object");
        assert_eq!(p2.instance_id, id);

        let root_val = serde_json::to_value(&snap).unwrap();
        let p3 = parse_harmony_telemetry_payload(&root_val).expect("root RunningInstanceInfo");
        assert_eq!(p3.instance_id, id);
    }
}
