//! Shared background Tokio runtime, formatting helpers (`tabular-nums`), privacy masking,
//! and heartbeat staleness detection (`> 5000ms` -> `HealthState::Stale`).

use std::sync::OnceLock;

use chrono::Utc;
use easytier_gui_core::{ConnectionState, HealthState, RunningInstanceInfo};

/// Heartbeat staleness threshold (`5000ms`), aligned with `design/03-interaction-flows-and-states.md` §1.4.
pub const STALE_HEARTBEAT_THRESHOLD_MS: i64 = 5_000;

/// Returns a process-wide multi-threaded Tokio runtime for running async `EngineDriver`
/// calls and real network probes cleanly across Desktop, Mobile, HarmonyOS, and `nsh-testing`.
pub fn shared_tokio_runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("easytier-bg")
            .enable_all()
            .build()
            .expect("failed to build EasyTier background tokio runtime")
    })
}

/// Evaluates whether a running telemetry snapshot's heartbeat has gone stale (`> 5s`).
///
/// When stale, zeros displayed throughput so stale speeds are never masqueraded as live traffic.
pub fn apply_stale_heartbeat_guard(info: &mut RunningInstanceInfo) {
    if !info.state.is_connected() || info.last_heartbeat_ms <= 0 {
        return;
    }
    let now_ms = Utc::now().timestamp_millis();
    let elapsed_ms = now_ms.saturating_sub(info.last_heartbeat_ms);
    if elapsed_ms > STALE_HEARTBEAT_THRESHOLD_MS {
        let silent_secs = (elapsed_ms / 1000).max(5) as u64;
        info.state = ConnectionState::Connected {
            health: HealthState::Stale { silent_secs },
        };
        info.rx_bps = 0;
        info.tx_bps = 0;
    }
}

/// Formats bytes-per-second into compact `tabular-nums` string (`0 B/s`, `12.4 KB/s`, `3.2 MB/s`).
pub fn format_bps(bps: u64) -> String {
    if bps >= 1_073_741_824 {
        format!("{:.2} GB/s", bps as f64 / 1_073_741_824.0)
    } else if bps >= 1_048_576 {
        format!("{:.1} MB/s", bps as f64 / 1_048_576.0)
    } else if bps >= 1_024 {
        format!("{:.1} KB/s", bps as f64 / 1_024.0)
    } else {
        format!("{bps} B/s")
    }
}

/// Formats cumulative byte totals (`1.24 GB`, `410 MB`, `82 KB`).
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1_024 {
        format!("{:.1} KB", bytes as f64 / 1_024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Formats elapsed uptime seconds as `HH:MM:SS` or `MM:SS`.
pub fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Formats latency in ms (`11.4 ms` or `—`).
pub fn format_latency(ms: f64) -> String {
    if ms <= 0.0 || !ms.is_finite() {
        "—".to_string()
    } else {
        format!("{ms:.1} ms")
    }
}

/// Masks sensitive IP/endpoint/host strings when Privacy Vault or HarmonyOS `dlpAntiPeep` is ON.
pub fn mask_if_private(value: &str, private: bool) -> String {
    if !private || value.is_empty() {
        return value.to_string();
    }
    if value.contains('.') {
        // Mask middle octets of IPv4 / CIDR
        if let Some((ip, suffix)) = value.split_once('/') {
            let parts: Vec<&str> = ip.split('.').collect();
            if parts.len() == 4 {
                return format!("{}.•••.•••.{}/{}", parts[0], parts[3], suffix);
            }
        } else {
            let parts: Vec<&str> = value.split('.').collect();
            if parts.len() == 4 {
                return format!("{}.•••.•••.{}", parts[0], parts[3]);
            }
        }
    }
    if value.len() <= 4 {
        "••••".to_string()
    } else {
        format!("{}••••{}", &value[..2], &value[value.len() - 2..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_guard_flags_and_zeroes_after_5s() {
        let mut info = RunningInstanceInfo {
            state: ConnectionState::Connected {
                health: HealthState::Healthy,
            },
            last_heartbeat_ms: Utc::now().timestamp_millis() - 8_000,
            rx_bps: 1_234_567,
            tx_bps: 456_789,
            ..Default::default()
        };
        apply_stale_heartbeat_guard(&mut info);
        assert!(matches!(
            info.state,
            ConnectionState::Connected {
                health: HealthState::Stale { silent_secs }
            } if silent_secs >= 7
        ));
        assert_eq!(info.rx_bps, 0);
        assert_eq!(info.tx_bps, 0);
    }

    #[test]
    fn formatting_and_privacy_masking() {
        assert_eq!(format_bps(0), "0 B/s");
        assert_eq!(format_bps(2048), "2.0 KB/s");
        assert_eq!(format_bps(2_621_440), "2.5 MB/s");
        assert_eq!(format_uptime(268), "04:28");
        assert_eq!(
            mask_if_private("10.126.126.14/24", true),
            "10.•••.•••.14/24"
        );
    }
}
