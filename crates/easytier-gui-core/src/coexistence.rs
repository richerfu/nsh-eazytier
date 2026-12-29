//! VPN Coexistence Mode (`no_tun` + local RFC 1928 SOCKS5 proxy + proxy client rule snippets)
//! and OS VPN preemption classification across Desktop, HarmonyOS, Android, and iOS.
//!
//! Mobile operating systems (HarmonyOS `VpnExtensionAbility`, Android `VpnService`, and iOS
//! `NEPacketTunnelProvider`) only allow a single active system VPN TUN slot at a time. Enabling
//! EasyTier's userspace `smoltcp` (`no_tun = true`) mode with its built-in `socks5_proxy` lets
//! EasyTier coexist cleanly alongside Clash / Mihomo / FlClash / Stash / sing-box / Shadowrocket
//! without competing for the OS VPN slot.

use std::net::Ipv4Addr;

use crate::config::{DhcpMode, NetworkConfig, parse_ipv4_inet};
use crate::model::SubnetRouteEntry;

/// Default local SOCKS5 port used when enabling VPN Coexistence Mode (`no_tun` + SOCKS5).
pub const DEFAULT_COEXISTENCE_SOCKS5_PORT: u16 = 10852;

/// Default local SOCKS5 bind URI for VPN Coexistence Mode.
pub const DEFAULT_COEXISTENCE_SOCKS5_URI: &str = "socks5://127.0.0.1:10852";

/// Returns `true` when `cfg` is configured for VPN Coexistence Mode (`enable_tun == false` and a
/// non-empty local `socks5_proxy` listener is set).
pub fn is_vpn_coexistence_mode(cfg: &NetworkConfig) -> bool {
    !cfg.flags.enable_tun
        && cfg
            .socks5_proxy
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
}

/// Switches `cfg` into VPN Coexistence Mode (`no_tun` + local SOCKS5 listener), preserving any
/// custom `socks5_proxy` URI already configured by the user.
pub fn enable_vpn_coexistence_mode(cfg: &mut NetworkConfig, default_port: Option<u16>) {
    cfg.flags.enable_tun = false;
    let empty = cfg
        .socks5_proxy
        .as_deref()
        .is_none_or(|s| s.trim().is_empty());
    if empty {
        let port = default_port.unwrap_or(DEFAULT_COEXISTENCE_SOCKS5_PORT);
        cfg.socks5_proxy = Some(format!("socks5://127.0.0.1:{port}"));
    }
}

/// Restores system TUN mode (`enable_tun = true`) without erasing any custom SOCKS5 address.
pub fn disable_vpn_coexistence_mode(cfg: &mut NetworkConfig) {
    cfg.flags.enable_tun = true;
}

/// Parses `(host, port)` from a `socks5://host:port` (or bare `host:port`) listener string.
pub fn parse_socks5_host_port(raw: &str) -> Option<(String, u16)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_scheme = trimmed
        .strip_prefix("socks5://")
        .or_else(|| trimmed.strip_prefix("socks5h://"))
        .unwrap_or(trimmed);
    let authority = without_scheme.split('/').next()?.trim();
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);

    if let Some(rest) = host_port.strip_prefix('[') {
        let (host, port_part) = rest.split_once("]:")?;
        let port = port_part.parse::<u16>().ok()?;
        let normalized_host = if host == "::" { "::1" } else { host };
        return Some((normalized_host.to_string(), port));
    }

    let (host, port_str) = host_port.rsplit_once(':')?;
    let port = port_str.parse::<u16>().ok()?;
    let normalized_host = match host.trim() {
        "" | "0.0.0.0" => "127.0.0.1",
        other => other,
    };
    Some((normalized_host.to_string(), port))
}

fn mask_ipv4_cidr(raw: &str) -> Option<String> {
    let (addr, prefix) = parse_ipv4_inet(raw).ok()?;
    let bits = u32::from(addr);
    let mask = if prefix == 0 {
        0
    } else {
        u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0)
    };
    let net = Ipv4Addr::from(bits & mask);
    Some(format!("{net}/{prefix}"))
}

fn push_unique_cidr(out: &mut Vec<String>, raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let candidate = trimmed
        .rsplit_once("->")
        .map(|(_, mapped)| mapped.trim())
        .unwrap_or(trimmed);
    let Some(normalized) = mask_ipv4_cidr(candidate) else {
        return;
    };
    if !out.iter().any(|existing| existing == &normalized) {
        out.push(normalized);
    }
}

/// Collects all EasyTier virtual mesh & advertised subnet CIDRs for proxy routing / bypass rules.
pub fn collect_coexistence_cidrs(
    cfg: &NetworkConfig,
    runtime_ipv4: Option<&str>,
    runtime_routes: &[SubnetRouteEntry],
) -> Vec<String> {
    let mut cidrs = Vec::new();

    // A DHCP profile has no usable mesh route until it receives its lease.
    // Never advertise a guessed /24 or a previous static address.
    match &cfg.dhcp {
        DhcpMode::BootstrapCidr(subnet) => {
            push_unique_cidr(&mut cidrs, runtime_ipv4.filter(|ip| ip.contains('/')).unwrap_or(subnet));
        }
        DhcpMode::Enabled => {
            if let Some(lease) = runtime_ipv4.filter(|ip| ip.contains('/')) {
                push_unique_cidr(&mut cidrs, lease);
            }
        }
        DhcpMode::Disabled => {
            if let Some(ip) = cfg.ipv4.as_deref().or(runtime_ipv4) {
                push_unique_cidr(&mut cidrs, ip);
            }
        }
    }

    for pn in &cfg.proxy_networks {
        let target = pn.mapped_cidr.as_deref().unwrap_or(&pn.cidr);
        push_unique_cidr(&mut cidrs, target);
    }
    for route in &cfg.routes {
        push_unique_cidr(&mut cidrs, route);
    }
    for rr in runtime_routes {
        if rr.is_exit_node {
            continue;
        }
        let target = rr.mapped_cidr.as_deref().unwrap_or(&rr.cidr);
        if !target.trim().is_empty() {
            push_unique_cidr(&mut cidrs, target);
        }
    }

    cidrs
}

fn sanitize_proxy_name(cfg: &NetworkConfig) -> String {
    let base = cfg
        .network_name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect::<String>();
    let collapsed = base.trim_matches('-');
    if collapsed.is_empty() {
        "EasyTier".to_string()
    } else {
        format!("EasyTier-{collapsed}")
    }
}

fn effective_socks5_host_port(cfg: &NetworkConfig) -> (String, u16) {
    cfg.socks5_proxy
        .as_deref()
        .and_then(parse_socks5_host_port)
        .unwrap_or_else(|| ("127.0.0.1".to_string(), DEFAULT_COEXISTENCE_SOCKS5_PORT))
}

/// Generates a ready-to-paste **Clash / Mihomo / FlClash / Stash** YAML configuration snippet
/// routing EasyTier virtual & subnet CIDRs through EasyTier's local `no_tun` SOCKS5 listener.
pub fn generate_clash_mihomo_snippet(
    cfg: &NetworkConfig,
    runtime_ipv4: Option<&str>,
    runtime_routes: &[SubnetRouteEntry],
) -> String {
    let proxy_name = sanitize_proxy_name(cfg);
    let (host, port) = effective_socks5_host_port(cfg);
    let cidrs = collect_coexistence_cidrs(cfg, runtime_ipv4, runtime_routes);

    let mut out = String::new();
    out.push_str("# Clash / Mihomo / FlClash / Stash — EasyTier VPN Coexistence (No-TUN + SOCKS5)\n");
    out.push_str("proxies:\n");
    out.push_str(&format!("  - name: \"{proxy_name}\"\n"));
    out.push_str("    type: socks5\n");
    out.push_str(&format!("    server: {host}\n"));
    out.push_str(&format!("    port: {port}\n"));
    // EasyTier 2.7.2 does not enable UDP ASSOCIATE on this gateway.
    out.push_str("    udp: false\n\n");
    out.push_str("rules:\n");
    for cidr in cidrs {
        out.push_str(&format!("  - IP-CIDR,{cidr},{proxy_name},no-resolve\n"));
    }
    out
}

/// Generates a ready-to-paste **sing-box** JSON snippet (`outbounds` + `route.rules`) routing
/// EasyTier virtual & subnet CIDRs through EasyTier's local `no_tun` SOCKS5 listener.
pub fn generate_sing_box_snippet(
    cfg: &NetworkConfig,
    runtime_ipv4: Option<&str>,
    runtime_routes: &[SubnetRouteEntry],
) -> String {
    let tag = sanitize_proxy_name(cfg);
    let (host, port) = effective_socks5_host_port(cfg);
    let cidrs = collect_coexistence_cidrs(cfg, runtime_ipv4, runtime_routes);

    let snippet = serde_json::json!({
        "outbounds": [
            {
                "type": "socks",
                "tag": tag,
                "server": host,
                "server_port": port,
                "version": "5",
                "network": "tcp"
            }
        ],
        "route": {
            "rules": [
                {
                    "ip_cidr": cidrs,
                    "outbound": tag
                }
            ]
        }
    });
    serde_json::to_string_pretty(&snippet).unwrap_or_default()
}

/// Extracts bootstrap peer hostnames / IPs for desktop dual-TUN bypass configuration.
fn collect_peer_hosts(cfg: &NetworkConfig) -> Vec<String> {
    let mut hosts = Vec::new();
    for peer in &cfg.peers {
        if let Ok(parsed) = url::Url::parse(peer.uri.trim())
            && let Some(host) = parsed.host_str()
            && !host.is_empty()
            && !hosts.iter().any(|h| h == host)
        {
            hosts.push(host.to_string());
        }
    }
    hosts
}

/// Generates a Desktop dual-TUN bypass snippet (for Clash / Mihomo / sing-box TUN mode running
/// side-by-side with EasyTier's TUN interface on macOS, Windows, or Linux).
pub fn generate_desktop_bypass_snippet(
    cfg: &NetworkConfig,
    runtime_ipv4: Option<&str>,
    runtime_routes: &[SubnetRouteEntry],
) -> String {
    let cidrs = collect_coexistence_cidrs(cfg, runtime_ipv4, runtime_routes);
    let peer_hosts = collect_peer_hosts(cfg);

    let mut out = String::new();
    out.push_str("# Desktop Dual-TUN Coexistence — Exclude EasyTier CIDRs & Bootstrap Peers\n");
    out.push_str("# 1) Clash / Mihomo `tun.route-exclude-address` (or sing-box `route_exclude_address`):\n");
    out.push_str("route-exclude-address:\n");
    for cidr in &cidrs {
        out.push_str(&format!("  - {cidr}\n"));
    }
    out.push_str("\n# 2) Direct rules so EasyTier P2P / bootstrap peers bypass the other proxy:\n");
    out.push_str("rules:\n");
    for cidr in &cidrs {
        out.push_str(&format!("  - IP-CIDR,{cidr},DIRECT,no-resolve\n"));
    }
    for host in peer_hosts {
        if host.parse::<std::net::IpAddr>().is_ok() {
            let suffix = if host.contains(':') { "/128" } else { "/32" };
            out.push_str(&format!("  - IP-CIDR,{host}{suffix},DIRECT,no-resolve\n"));
        } else {
            out.push_str(&format!("  - DOMAIN,{host},DIRECT\n"));
        }
    }
    out
}

/// Returns `true` when an OS VPN stop reason indicates another VPN application or the OS took over
/// the single system VPN slot (rather than a clean user-initiated disconnect).
pub fn is_vpn_preempted_reason(reason: Option<&str>) -> bool {
    let Some(raw) = reason else {
        return false;
    };
    let lower = raw.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "system_revoked"
            | "extension_destroyed"
            | "preempted"
            | "superseded"
            | "vpn_replaced"
            | "revoked"
    ) || lower.contains("revoked")
        || lower.contains("superseded")
        || lower.contains("superceded")
        || lower.contains("preempt")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{PeerConfig, ProxyNetworkConfig};

    #[test]
    fn enables_and_disables_coexistence_mode_preserving_custom_port() {
        let mut cfg = NetworkConfig::default();
        assert!(!is_vpn_coexistence_mode(&cfg));
        enable_vpn_coexistence_mode(&mut cfg, None);
        assert!(is_vpn_coexistence_mode(&cfg));
        assert!(!cfg.flags.enable_tun);
        assert_eq!(cfg.socks5_proxy.as_deref(), Some(DEFAULT_COEXISTENCE_SOCKS5_URI));

        cfg.socks5_proxy = Some("socks5://127.0.0.1:15555".to_string());
        enable_vpn_coexistence_mode(&mut cfg, None);
        assert_eq!(cfg.socks5_proxy.as_deref(), Some("socks5://127.0.0.1:15555"));

        disable_vpn_coexistence_mode(&mut cfg);
        assert!(cfg.flags.enable_tun);
        assert!(!is_vpn_coexistence_mode(&cfg));
        assert_eq!(cfg.socks5_proxy.as_deref(), Some("socks5://127.0.0.1:15555"));
    }

    #[test]
    fn generates_clash_singbox_and_desktop_bypass_snippets_with_masked_cidrs() {
        let mut cfg = NetworkConfig {
            network_name: "home mesh".to_string(),
            ipv4: Some("10.144.144.8/24".to_string()),
            dhcp: DhcpMode::Disabled,
            ..Default::default()
        };
        cfg.peers.push(PeerConfig {
            uri: "tcp://public.easytier.cn:11010".to_string(),
            peer_public_key: None,
        });
        cfg.proxy_networks.push(ProxyNetworkConfig {
            cidr: "192.168.10.0/24".to_string(),
            mapped_cidr: Some("10.20.10.0/24".to_string()),
            allow: Vec::new(),
        });
        enable_vpn_coexistence_mode(&mut cfg, Some(15555));

        let runtime_routes = vec![SubnetRouteEntry {
            cidr: "172.20.0.0/16".to_string(),
            mapped_cidr: None,
            is_local_advertised: false,
            is_exit_node: false,
            source_hostname: "nas-home".to_string(),
            source_virtual_ip: Some("10.144.144.2".to_string()),
            hops: 1,
            path_latency_ms: 12.0,
            tun_status: crate::model::OsTunRouteStatus::default(),
            status_reason: None,
        }];

        let clash = generate_clash_mihomo_snippet(&cfg, None, &runtime_routes);
        assert!(clash.contains("name: \"EasyTier-home-mesh\""));
        assert!(clash.contains("port: 15555"));
        assert!(clash.contains("udp: false"));
        assert!(clash.contains("IP-CIDR,10.144.144.0/24,EasyTier-home-mesh,no-resolve"));
        assert!(clash.contains("IP-CIDR,10.20.10.0/24,EasyTier-home-mesh,no-resolve"));
        assert!(clash.contains("IP-CIDR,172.20.0.0/16,EasyTier-home-mesh,no-resolve"));

        let sb = generate_sing_box_snippet(&cfg, None, &runtime_routes);
        let parsed: serde_json::Value = serde_json::from_str(&sb).unwrap();
        assert_eq!(parsed["outbounds"][0]["server_port"], 15555);
        assert_eq!(parsed["outbounds"][0]["type"], "socks");
        assert_eq!(parsed["outbounds"][0]["network"], "tcp");
        assert!(parsed["route"]["rules"][0]["ip_cidr"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "10.144.144.0/24"));

        let bypass = generate_desktop_bypass_snippet(&cfg, None, &runtime_routes);
        assert!(bypass.contains("10.144.144.0/24"));
        assert!(bypass.contains("DOMAIN,public.easytier.cn,DIRECT"));
    }

    #[test]
    fn waits_for_dhcp_and_preserves_actual_network_prefix() {
        let mut cfg = NetworkConfig::default();
        enable_vpn_coexistence_mode(&mut cfg, None);
        cfg.routes = vec!["0.0.0.0/0".into(), "::/0".into(), "bad/24".into()];
        assert!(collect_coexistence_cidrs(&cfg, None, &[]).is_empty());
        assert!(collect_coexistence_cidrs(&cfg, Some("10.11.12.13"), &[]).is_empty());
        assert_eq!(
            collect_coexistence_cidrs(&cfg, Some("10.11.12.13/20"), &[]),
            ["10.11.0.0/20"]
        );
    }

    #[test]
    fn detects_os_vpn_preemption_reasons() {
        assert!(is_vpn_preempted_reason(Some("system_revoked")));
        assert!(is_vpn_preempted_reason(Some("extension_destroyed")));
        assert!(is_vpn_preempted_reason(Some("NEProviderStopReasonSuperceded")));
        assert!(!is_vpn_preempted_reason(Some("user_stop")));
        assert!(!is_vpn_preempted_reason(Some("stopped")));
        assert!(!is_vpn_preempted_reason(None));
    }
}
