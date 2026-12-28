//! Mobile platform adapters for Android (`VpnService` multi-TUN + Quick Tile + Split Tunnel)
//! and iOS (`NEPacketTunnelProvider` Single-TUN + 50 MB NetworkExtension memory budget).

use easytier_gui_core::{RunningInstanceInfo, SplitTunnelMode, SplitTunnelPolicy};
use nsh_core::prelude::*;
use serde_json::json;
use uuid::Uuid;

use super::{
    LiveStatusSnapshot, OrphanRecoveryStatus, PlatformBridge, PlatformCapabilities, TargetPlatform,
    VpnAuthAttempt, extract_tun_bootstrap_fields,
    harmonyos::parse_harmony_telemetry_payload,
};

pub type MobileVpnReadyFn =
    Box<dyn Fn(Option<Uuid>, Option<u64>, Option<i32>, Option<RunningInstanceInfo>) + 'static>;
pub type MobileVpnTelemetryFn = Box<dyn Fn(Option<Uuid>, RunningInstanceInfo) + 'static>;
pub type MobileVpnStoppedFn = Box<dyn Fn(Option<Uuid>, Option<String>) + 'static>;
pub type MobileVpnErrorFn = Box<dyn Fn(Option<Uuid>, String) + 'static>;

/// Mobile host event callback bundle for Android (`VpnService`) and iOS (`NEPacketTunnelProvider`).
pub struct MobileHostCallbacks {
    pub on_vpn_ready: MobileVpnReadyFn,
    pub on_vpn_telemetry: MobileVpnTelemetryFn,
    pub on_vpn_stopped: MobileVpnStoppedFn,
    pub on_vpn_error: MobileVpnErrorFn,
    pub on_qr_scan_result: Box<dyn Fn(String) + 'static>,
}

fn parse_mobile_instance_id(val: &serde_json::Value) -> Option<Uuid> {
    val.get("instanceId")
        .or_else(|| val.get("instance_id"))
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
}

/// Subscribes Android and iOS NSH hosts to `easytier.vpnReady` (including optional `tunFd` and
/// initial extension telemetry), `easytier.vpnTelemetry`, `easytier.vpnStopped`,
/// `easytier.vpnError`, and `easytier.qrScanResult`.
pub fn attach_mobile_host_listeners(callbacks: MobileHostCallbacks) {
    if try_os().is_none() {
        return;
    }
    let on_vpn_ready = callbacks.on_vpn_ready;
    on_host_event("easytier.vpnReady", move |val| {
        let instance_id = parse_mobile_instance_id(val);
        let generation = val.get("generation").and_then(|v| v.as_u64());
        let tun_fd = val
            .get("tunFd")
            .or_else(|| val.get("fd"))
            .or_else(|| val.get("tun_fd"))
            .and_then(|v| v.as_i64())
            .and_then(|n| i32::try_from(n).ok());
        let telemetry = parse_harmony_telemetry_payload(val);
        on_vpn_ready(instance_id, generation, tun_fd, telemetry);
    });

    let on_vpn_telemetry = callbacks.on_vpn_telemetry;
    on_host_event("easytier.vpnTelemetry", move |val| {
        let instance_id = parse_mobile_instance_id(val);
        if let Some(info) = parse_harmony_telemetry_payload(val) {
            on_vpn_telemetry(instance_id, info);
        }
    });

    let on_vpn_stopped = callbacks.on_vpn_stopped;
    on_host_event("easytier.vpnStopped", move |val| {
        let instance_id = parse_mobile_instance_id(val);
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
        let instance_id = parse_mobile_instance_id(val);
        let message = val
            .get("message")
            .or_else(|| val.get("error"))
            .and_then(|v| v.as_str())
            .unwrap_or("Mobile VPN tunnel reported an error")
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

/// Android platform bridge (`VpnService` multiplexed multi-TUN + Quick Settings Tile).
pub struct AndroidBridge {
    caps: PlatformCapabilities,
}

impl AndroidBridge {
    pub fn new() -> Self {
        Self {
            caps: PlatformCapabilities::for_platform(TargetPlatform::Android),
        }
    }
}

impl Default for AndroidBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformBridge for AndroidBridge {
    fn platform(&self) -> TargetPlatform {
        TargetPlatform::Android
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
        if try_os().is_some() {
            let split_mode = match split.mode {
                SplitTunnelMode::AllApps => "off",
                SplitTunnelMode::BypassSelected => "disallow",
                SplitTunnelMode::OnlySelected => "allow",
            };
            let mut payload = extract_tun_bootstrap_fields(toml_config);
            payload.insert("instanceId".into(), json!(attempt.instance_id.to_string()));
            payload.insert("attemptId".into(), json!(attempt.attempt_id));
            payload.insert("generation".into(), json!(attempt.generation));
            payload.insert("splitMode".into(), json!(split_mode));
            payload.insert("packages".into(), json!(split.bundle_ids));
            payload.insert("tomlConfig".into(), json!(toml_config));
            host_post("easytier.androidVpnStart", serde_json::Value::Object(payload));
        }
        Ok(())
    }

    fn cancel_or_stop_vpn(&self, instance_id: Uuid, generation: u64) -> Result<(), String> {
        if try_os().is_some() {
            host_post(
                "easytier.androidVpnStop",
                json!({
                    "instanceId": instance_id.to_string(),
                    "generation": generation,
                }),
            );
        }
        Ok(())
    }

    fn check_orphan_recovery(&self) -> OrphanRecoveryStatus {
        OrphanRecoveryStatus::Clean
    }

    fn clear_orphan_fence(&self) -> Result<(), String> {
        Ok(())
    }

    fn sync_live_status(&self, snapshot: &LiveStatusSnapshot) {
        if try_os().is_some() {
            host_post(
                "easytier.androidQuickTile",
                json!({
                    "activeCount": snapshot.active_count,
                    "label": snapshot.primary_name,
                    "rxBps": snapshot.rx_bps,
                    "txBps": snapshot.tx_bps,
                }),
            );
        }
    }

    fn apply_close_behavior(&self, _minimize_to_tray: bool) {}

    fn set_launch_at_login(&self, _enabled: bool) -> Result<(), String> {
        Ok(())
    }

    fn list_installed_apps(&self) -> Vec<(String, String)> {
        // Installed apps are queried dynamically from `EasyTierAndroidHostBridge` via
        // `easytier.listInstalledApps`; never return hardcoded placeholder packages when
        // Android package visibility restricts enumeration.
        Vec::new()
    }

    fn request_qr_scan(&self) -> Result<(), String> {
        if try_os().is_some() {
            host_post("easytier.qrScan", json!({ "source": "android" }));
        }
        Ok(())
    }
}

/// iOS / iPadOS platform bridge (`NEPacketTunnelProvider` Single-TUN + 50 MB RAM budget).
pub struct IosBridge {
    caps: PlatformCapabilities,
}

impl IosBridge {
    pub fn new() -> Self {
        Self {
            caps: PlatformCapabilities::for_platform(TargetPlatform::Ios),
        }
    }
}

impl Default for IosBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformBridge for IosBridge {
    fn platform(&self) -> TargetPlatform {
        TargetPlatform::Ios
    }

    fn capabilities(&self) -> PlatformCapabilities {
        self.caps
    }

    fn begin_vpn_auth(
        &self,
        attempt: &VpnAuthAttempt,
        toml_config: &str,
        _split: &SplitTunnelPolicy,
    ) -> Result<(), String> {
        if try_os().is_some() {
            let mut payload = extract_tun_bootstrap_fields(toml_config);
            payload.insert("instanceId".into(), json!(attempt.instance_id.to_string()));
            payload.insert("attemptId".into(), json!(attempt.attempt_id));
            payload.insert("generation".into(), json!(attempt.generation));
            payload.insert("lowMemoryBudgetMb".into(), json!(50));
            payload.insert("tomlConfig".into(), json!(toml_config));
            host_post("easytier.iosTunnelStart", serde_json::Value::Object(payload));
        }
        Ok(())
    }

    fn cancel_or_stop_vpn(&self, instance_id: Uuid, generation: u64) -> Result<(), String> {
        if try_os().is_some() {
            host_post(
                "easytier.iosTunnelStop",
                json!({
                    "instanceId": instance_id.to_string(),
                    "generation": generation,
                }),
            );
        }
        Ok(())
    }

    fn check_orphan_recovery(&self) -> OrphanRecoveryStatus {
        OrphanRecoveryStatus::Clean
    }

    fn clear_orphan_fence(&self) -> Result<(), String> {
        Ok(())
    }

    fn sync_live_status(&self, _snapshot: &LiveStatusSnapshot) {}

    fn apply_close_behavior(&self, _minimize_to_tray: bool) {}

    fn set_launch_at_login(&self, _enabled: bool) -> Result<(), String> {
        Ok(())
    }

    fn request_qr_scan(&self) -> Result<(), String> {
        if try_os().is_some() {
            host_post("easytier.qrScan", json!({ "source": "ios" }));
        }
        Ok(())
    }
}
