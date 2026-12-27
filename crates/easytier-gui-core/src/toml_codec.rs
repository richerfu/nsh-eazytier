//! Lossless EasyTier `v2.7.2` TOML parser, serializer, secret redactor, `${ENV}` read-only
//! detector, and `toml_edit`-based `merge_toml` preserving user comments and unknown keys.

use std::str::FromStr;

use anyhow::{Context, Result};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value, value};
use uuid::Uuid;

use crate::config::{
    AclAction, AclChain, AclChainType, AclConfig, AclGroupDeclaration, AclGroupInfo, AclProtocol,
    AclRule, AuthMode, CompressionAlgo, ConfigPermission, ConfigSource, DhcpMode, DnsConfig,
    DnsRecord, DnsRecordType, DnsZoneConfig, EncryptionAlgorithm, ManagedCredentialConfig,
    NetworkConfig, NetworkFlags, P2pMode, PeerConfig, PortForwardConfig, PortForwardProto,
    ProxyNetworkConfig, SecureModeConfig, VpnPortalClientConfig, VpnPortalConfig,
};

const REDACTED: &str = "<redacted>";

/// Detects `${VAR}` or `$VAR` environment placeholders outside TOML comments.
///
/// EasyTier marks profiles containing env placeholders as read-only (`ConfigPermission::ReadOnlyEnv`)
/// so the GUI never overwrites templates while still allowing start/stop.
pub fn detect_env_placeholders(raw_toml: &str) -> bool {
    for line in raw_toml.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            continue;
        }
        let bytes = trimmed.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'$' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                    if let Some(close) = trimmed[i + 2..].find('}') {
                        let var = &trimmed[i + 2..i + 2 + close];
                        if is_valid_env_ident(var) {
                            return true;
                        }
                    }
                } else if i + 1 < bytes.len() {
                    let next = bytes[i + 1] as char;
                    if next.is_ascii_uppercase() || next == '_' {
                        let rest = &trimmed[i + 1..];
                        let len = rest
                            .chars()
                            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
                            .count();
                        if len >= 2 {
                            return true;
                        }
                    }
                }
            }
            i += 1;
        }
    }
    false
}

fn is_valid_env_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':' || c == '-')
}

/// Parses an EasyTier `v2.7.2` TOML document into a strongly typed `NetworkConfig` + `ConfigPermission`.
pub fn parse_toml(raw_toml: &str) -> Result<(NetworkConfig, ConfigPermission)> {
    let doc: toml::Table = toml::from_str(raw_toml).context("failed to parse EasyTier TOML")?;
    let permission = if detect_env_placeholders(raw_toml) {
        ConfigPermission::ReadOnlyEnv
    } else {
        ConfigPermission::Writable
    };

    let mut cfg = NetworkConfig::new_blank("");
    cfg.peers.clear();
    cfg.listeners = None;
    cfg.permission = permission;
    cfg.raw_toml_source = Some(raw_toml.to_string());

    if let Some(id_str) = get_str(&doc, "instance_id")
        && let Ok(id) = Uuid::parse_str(id_str)
    {
        cfg.instance_id = id;
    }
    if let Some(name) = get_str(&doc, "instance_name") {
        cfg.instance_name = name.to_string();
    }
    if let Some(host) = get_str(&doc, "hostname") {
        cfg.hostname = Some(host.to_string());
    }
    if let Some(ns) = get_str(&doc, "netns") {
        cfg.netns = Some(ns.to_string());
    }
    if let Some(ip) = get_str(&doc, "ipv4") {
        cfg.ipv4 = Some(ip.to_string());
    }
    if let Some(ip6) = get_str(&doc, "ipv6") {
        cfg.ipv6 = Some(ip6.to_string());
    }
    if let Some(v) = get_bool(&doc, "ipv6_public_addr_provider") {
        cfg.ipv6_public_addr_provider = v;
    }
    if let Some(v) = get_bool(&doc, "ipv6_public_addr_auto") {
        cfg.ipv6_public_addr_auto = v;
    }
    if let Some(p) = get_str(&doc, "ipv6_public_addr_prefix") {
        cfg.ipv6_public_addr_prefix = Some(p.to_string());
    }

    if let Some(dhcp_val) = doc.get("dhcp") {
        cfg.dhcp = parse_dhcp_value(dhcp_val);
    } else {
        cfg.dhcp = if cfg.ipv4.is_some() {
            DhcpMode::Disabled
        } else {
            DhcpMode::Enabled
        };
    }
    if let Some(cidr) = get_str(&doc, "dhcp_ipv4_cidr")
        && !cidr.trim().is_empty()
    {
        cfg.dhcp_ipv4_cidr = Some(cidr.trim().to_string());
    } else if let DhcpMode::BootstrapCidr(ref cidr) = cfg.dhcp {
        cfg.dhcp_ipv4_cidr = Some(cidr.clone());
    }
    if let Some(dhcpv6_val) = doc.get("dhcpv6") {
        cfg.dhcpv6 = parse_dhcp_value(dhcpv6_val);
    }
    if let Some(cidr) = get_str(&doc, "dhcp_ipv6_cidr")
        && !cidr.trim().is_empty()
    {
        cfg.dhcp_ipv6_cidr = Some(cidr.trim().to_string());
    } else if let DhcpMode::BootstrapCidr(ref cidr) = cfg.dhcpv6 {
        cfg.dhcp_ipv6_cidr = Some(cidr.clone());
    }

    if let Some(id_tbl) = doc.get("network_identity").and_then(|v| v.as_table()) {
        if let Some(nn) = get_str(id_tbl, "network_name") {
            cfg.network_name = nn.to_string();
        }
        cfg.network_secret = get_str(id_tbl, "network_secret").map(|s| s.to_string());
    }

    if let Some(sm_tbl) = doc.get("secure_mode").and_then(|v| v.as_table()) {
        cfg.secure_mode = SecureModeConfig {
            enabled: get_bool(sm_tbl, "enabled").unwrap_or(false),
            local_private_key: get_str(sm_tbl, "local_private_key").map(|s| s.to_string()),
            local_public_key: get_str(sm_tbl, "local_public_key").map(|s| s.to_string()),
        };
    }

    if cfg.secure_mode.enabled
        && cfg
            .network_secret
            .as_deref()
            .map(str::is_empty)
            .unwrap_or(true)
    {
        cfg.auth_mode = AuthMode::TempCredential;
        cfg.network_secret = None;
    } else {
        cfg.auth_mode = AuthMode::SharedSecret;
    }

    if let Some(cf) = get_str(&doc, "credential_file") {
        cfg.credential_file = Some(cf.to_string());
    }

    if let Some(creds) = doc.get("managed_credentials").and_then(|v| v.as_array()) {
        for item in creds {
            if let Some(t) = item.as_table() {
                cfg.managed_credentials.push(ManagedCredentialConfig {
                    credential_id: get_str(t, "credential_id").unwrap_or_default().to_string(),
                    credential_secret: get_str(t, "credential_secret")
                        .unwrap_or_default()
                        .to_string(),
                    groups: get_str_vec(t, "groups"),
                    allow_relay: get_bool(t, "allow_relay").unwrap_or(false),
                    allowed_proxy_cidrs: get_str_vec(t, "allowed_proxy_cidrs"),
                    expiry_unix: t.get("expiry_unix").and_then(|v| v.as_integer()).unwrap_or(0),
                    reusable: get_bool(t, "reusable").unwrap_or(true),
                });
            }
        }
    }

    if let Some(src_tbl) = doc.get("source").and_then(|v| v.as_table())
        && let Some(src) = get_str(src_tbl, "source")
    {
        cfg.config_source = if src.eq_ignore_ascii_case("web") {
            ConfigSource::Web
        } else {
            ConfigSource::User
        };
    }

    if let Some(peers) = doc.get("peer").and_then(|v| v.as_array()) {
        for p in peers {
            if let Some(t) = p.as_table()
                && let Some(uri) = get_str(t, "uri")
            {
                cfg.peers.push(PeerConfig {
                    uri: uri.to_string(),
                    peer_public_key: get_str(t, "peer_public_key").map(|s| s.to_string()),
                });
            }
        }
    }
    // Official EasyTier v2.7.2 normalization (`applyNetworkingMethod` / legacy `external_node`):
    // normalize top-level `external_node` or `public_server_url` directly into `cfg.peers`.
    for legacy_key in ["external_node", "public_server_url"] {
        if let Some(raw_uri) = get_str(&doc, legacy_key) {
            let uri = raw_uri.trim();
            if !uri.is_empty() && !cfg.peers.iter().any(|p| p.uri == uri) {
                cfg.peers.push(PeerConfig::new(uri));
            }
        }
    }

    if let Some(listeners) = doc.get("listeners").and_then(|v| v.as_array()) {
        cfg.listeners = Some(
            listeners
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect(),
        );
    }
    cfg.mapped_listeners = get_str_vec(&doc, "mapped_listeners");
    cfg.rpc_portal_whitelist = get_str_vec(&doc, "rpc_portal_whitelist");
    cfg.exit_nodes = get_str_vec(&doc, "exit_nodes");

    if let Some(routes) = doc.get("routes").and_then(|v| v.as_array()) {
        cfg.routes = routes
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
        cfg.enable_manual_routes = !cfg.routes.is_empty();
    }

    if let Some(proxies) = doc.get("proxy_network").and_then(|v| v.as_array()) {
        for p in proxies {
            if let Some(t) = p.as_table()
                && let Some(cidr) = get_str(t, "cidr")
            {
                cfg.proxy_networks.push(ProxyNetworkConfig {
                    cidr: cidr.to_string(),
                    mapped_cidr: get_str(t, "mapped_cidr").map(|s| s.to_string()),
                    allow: get_str_vec(t, "allow"),
                });
            }
        }
    }

    if let Some(s5) = get_str(&doc, "socks5_proxy") {
        cfg.socks5_proxy = Some(s5.to_string());
    }

    if let Some(pfs) = doc.get("port_forward").and_then(|v| v.as_array()) {
        for item in pfs {
            if let Some(t) = item.as_table() {
                let proto = match get_str(t, "proto").unwrap_or("tcp").to_ascii_lowercase().as_str() {
                    "udp" => PortForwardProto::Udp,
                    _ => PortForwardProto::Tcp,
                };
                let (bind_ip, bind_port) = split_socket_addr(
                    get_str(t, "bind_addr").unwrap_or("127.0.0.1:8080"),
                );
                let (dst_ip, dst_port) = split_socket_addr(
                    get_str(t, "dst_addr").unwrap_or("10.126.126.1:80"),
                );
                cfg.port_forwards.push(PortForwardConfig {
                    proto,
                    bind_ip,
                    bind_port,
                    dst_ip,
                    dst_port,
                    comment: get_str(t, "comment").map(|s| s.to_string()),
                });
            }
        }
    }

    if let Some(vp) = doc.get("vpn_portal_config").and_then(|v| v.as_table()) {
        let mut clients = Vec::new();
        if let Some(arr) = vp.get("clients").and_then(|v| v.as_array()) {
            for c in arr {
                if let Some(ct) = c.as_table() {
                    clients.push(VpnPortalClientConfig {
                        name: get_str(ct, "name").unwrap_or_default().to_string(),
                        virtual_ip: get_str(ct, "virtual_ip").unwrap_or_default().to_string(),
                        groups: get_str_vec(ct, "groups"),
                    });
                }
            }
        }
        cfg.vpn_portal = VpnPortalConfig {
            enabled: get_bool(vp, "enabled").unwrap_or(true),
            wireguard_listen: get_str(vp, "wireguard_listen")
                .unwrap_or("0.0.0.0:22022")
                .to_string(),
            wireguard_private_key: get_str(vp, "wireguard_private_key").map(|s| s.to_string()),
            external_endpoint_override: None,
            clients,
        };
    }

    if let Some(dns_tbl) = doc.get("dns").and_then(|v| v.as_table()) {
        cfg.dns = Some(parse_dns_table(dns_tbl));
    }

    if let Some(acl_tbl) = doc.get("acl").and_then(|v| v.as_table()) {
        cfg.acl = parse_acl_table(acl_tbl);
    }

    cfg.tcp_whitelist = get_str_vec(&doc, "tcp_whitelist");
    cfg.udp_whitelist = get_str_vec(&doc, "udp_whitelist");
    cfg.stun_servers = get_str_vec(&doc, "stun_servers");
    cfg.tcp_stun_servers = get_str_vec(&doc, "tcp_stun_servers");
    cfg.stun_servers_v6 = get_str_vec(&doc, "stun_servers_v6");

    if let Some(flags_tbl) = doc.get("flags").and_then(|v| v.as_table()) {
        cfg.flags = parse_flags_table(flags_tbl);
        // Legacy deprecated `tld_dns_zone` fallback into `[dns].domain`
        if cfg.dns.is_none()
            && let Some(tld) = get_str(flags_tbl, "tld_dns_zone")
            && !tld.trim().is_empty()
        {
            cfg.dns = Some(DnsConfig {
                domain: Some(tld.to_string()),
                zones: Vec::new(),
            });
        }
    }

    if cfg.instance_name.trim().is_empty() || cfg.instance_name == "new-network" {
        cfg.instance_name = if !cfg.network_name.is_empty() {
            cfg.network_name.clone()
        } else {
            "default".to_string()
        };
    }

    Ok((cfg, permission))
}

fn parse_dhcp_value(v: &toml::Value) -> DhcpMode {
    if let Some(b) = v.as_bool() {
        if b {
            DhcpMode::Enabled
        } else {
            DhcpMode::Disabled
        }
    } else if let Some(s) = v.as_str() {
        let t = s.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("false") {
            DhcpMode::Disabled
        } else if t.eq_ignore_ascii_case("true") {
            DhcpMode::Enabled
        } else {
            DhcpMode::BootstrapCidr(t.to_string())
        }
    } else {
        DhcpMode::Disabled
    }
}

fn parse_dns_table(tbl: &toml::Table) -> DnsConfig {
    let domain = get_str(tbl, "domain").map(|s| s.to_string());
    let mut zones = Vec::new();
    if let Some(arr) = tbl.get("zone").and_then(|v| v.as_array()) {
        for z in arr {
            if let Some(zt) = z.as_table() {
                let mut records = Vec::new();
                if let Some(recs) = zt.get("records").and_then(|v| v.as_array()) {
                    for r in recs {
                        if let Some(rt) = r.as_table() {
                            let rr_type = get_str(rt, "type")
                                .and_then(|s| DnsRecordType::from_str(s).ok())
                                .unwrap_or(DnsRecordType::A);
                            records.push(DnsRecord {
                                name: get_str(rt, "name").unwrap_or_default().to_string(),
                                rr_type,
                                ttl: rt.get("ttl").and_then(|v| v.as_integer()).map(|n| n as u32),
                                value: get_str(rt, "value").unwrap_or_default().to_string(),
                            });
                        }
                    }
                }
                zones.push(DnsZoneConfig {
                    origin: get_str(zt, "origin").unwrap_or_default().to_string(),
                    ttl: zt.get("ttl").and_then(|v| v.as_integer()).map(|n| n as u32),
                    records,
                });
            }
        }
    }
    DnsConfig { domain, zones }
}

fn parse_acl_table(tbl: &toml::Table) -> AclConfig {
    let Some(v1) = tbl.get("acl_v1").and_then(|v| v.as_table()) else {
        return AclConfig::default();
    };
    let mut chains = Vec::new();
    if let Some(arr) = v1.get("chains").and_then(|v| v.as_array()) {
        for c in arr {
            if let Some(ct) = c.as_table() {
                let chain_type = match get_str(ct, "chain_type").unwrap_or("Inbound") {
                    "Outbound" | "outbound" => AclChainType::Outbound,
                    "Forward" | "forward" => AclChainType::Forward,
                    _ => AclChainType::Inbound,
                };
                let default_action = parse_acl_action(get_str(ct, "default_action").unwrap_or("Allow"));
                let mut rules = Vec::new();
                if let Some(rarr) = ct.get("rules").and_then(|v| v.as_array()) {
                    for r in rarr {
                        if let Some(rt) = r.as_table() {
                            rules.push(AclRule {
                                name: get_str(rt, "name").unwrap_or_default().to_string(),
                                description: get_str(rt, "description").unwrap_or_default().to_string(),
                                priority: rt
                                    .get("priority")
                                    .and_then(|v| v.as_integer())
                                    .unwrap_or(100) as u32,
                                enabled: get_bool(rt, "enabled").unwrap_or(true),
                                protocol: parse_acl_protocol(get_str(rt, "protocol").unwrap_or("Any")),
                                ports: get_str_vec(rt, "ports"),
                                source_ports: get_str_vec(rt, "source_ports"),
                                source_ips: get_str_vec(rt, "source_ips"),
                                destination_ips: get_str_vec(rt, "destination_ips"),
                                source_groups: get_str_vec(rt, "source_groups"),
                                destination_groups: get_str_vec(rt, "destination_groups"),
                                action: parse_acl_action(get_str(rt, "action").unwrap_or("Allow")),
                                rate_limit: rt
                                    .get("rate_limit")
                                    .and_then(|v| v.as_integer())
                                    .unwrap_or(0) as u32,
                                burst_limit: rt
                                    .get("burst_limit")
                                    .and_then(|v| v.as_integer())
                                    .unwrap_or(0) as u32,
                                stateful: get_bool(rt, "stateful").unwrap_or(false),
                            });
                        }
                    }
                }
                chains.push(AclChain {
                    name: get_str(ct, "name").unwrap_or("chain").to_string(),
                    chain_type,
                    description: get_str(ct, "description").unwrap_or_default().to_string(),
                    enabled: get_bool(ct, "enabled").unwrap_or(true),
                    default_action,
                    rules,
                });
            }
        }
    }

    let mut group = AclGroupInfo::default();
    if let Some(gt) = v1.get("group").and_then(|v| v.as_table()) {
        group.members = get_str_vec(gt, "members");
        if let Some(decls) = gt.get("declares").and_then(|v| v.as_array()) {
            for d in decls {
                if let Some(dt) = d.as_table() {
                    group.declares.push(AclGroupDeclaration {
                        group_name: get_str(dt, "group_name").unwrap_or_default().to_string(),
                        group_secret: get_str(dt, "group_secret").unwrap_or_default().to_string(),
                    });
                }
            }
        }
    }

    let default_inbound = chains
        .iter()
        .find(|c| c.chain_type == AclChainType::Inbound)
        .map(|c| c.default_action)
        .unwrap_or(AclAction::Allow);

    AclConfig {
        enabled: !chains.is_empty() || !group.declares.is_empty() || !group.members.is_empty(),
        default_inbound_action: default_inbound,
        chains,
        group,
    }
}

fn parse_acl_protocol(s: &str) -> AclProtocol {
    match s.trim().to_ascii_lowercase().as_str() {
        "tcp" => AclProtocol::Tcp,
        "udp" => AclProtocol::Udp,
        "icmp" => AclProtocol::Icmp,
        "icmpv6" => AclProtocol::Icmpv6,
        _ => AclProtocol::Any,
    }
}

fn parse_acl_action(s: &str) -> AclAction {
    match s.trim().to_ascii_lowercase().as_str() {
        "drop" | "deny" => AclAction::Drop,
        "noop" => AclAction::Noop,
        _ => AclAction::Allow,
    }
}

fn parse_flags_table(t: &toml::Table) -> NetworkFlags {
    let mut f = NetworkFlags::default();

    if let Some(v) = get_str(t, "default_protocol") {
        f.default_protocol = v.to_string();
    }
    if let Some(v) = get_str(t, "dev_name") {
        f.dev_name = v.to_string();
    }
    // Positive & legacy negated compat for encryption & ipv6
    if let Some(v) = get_bool(t, "enable_encryption") {
        f.enable_encryption = v;
    } else if let Some(v) = get_bool(t, "disable_encryption") {
        f.enable_encryption = !v;
    }
    if let Some(v) = get_str(t, "encryption_algorithm")
        && let Ok(algo) = EncryptionAlgorithm::from_str(v)
    {
        f.encryption_algorithm = algo;
    }
    if let Some(v) = get_bool(t, "enable_ipv6") {
        f.enable_ipv6 = v;
    } else if let Some(v) = get_bool(t, "disable_ipv6") {
        f.enable_ipv6 = !v;
    }
    if let Some(v) = t.get("mtu").and_then(|x| x.as_integer()) {
        f.mtu = v as u32;
    }
    if let Some(v) = get_bool(t, "latency_first") {
        f.latency_first = v;
    }
    if let Some(v) = get_bool(t, "enable_exit_node") {
        f.enable_exit_node = v;
    }
    if let Some(v) = get_bool(t, "no_tun") {
        f.enable_tun = !v;
    }
    if let Some(v) = get_bool(t, "use_smoltcp") {
        f.use_smoltcp = v;
    }
    if let Some(v) = get_str(t, "relay_network_whitelist") {
        f.relay_network_whitelist = v.to_string();
    }
    let disable_p2p = get_bool(t, "disable_p2p").unwrap_or(false);
    let lazy_p2p = get_bool(t, "lazy_p2p").unwrap_or(false);
    let p2p_only = get_bool(t, "p2p_only").unwrap_or(false);
    f.p2p_mode = P2pMode::from_raw_flags(disable_p2p, lazy_p2p, p2p_only);

    if let Some(v) = get_bool(t, "need_p2p") {
        f.need_p2p = v;
    }
    if let Some(v) = get_bool(t, "relay_all_peer_rpc") {
        f.relay_all_peer_rpc = v;
    }
    if let Some(v) = get_bool(t, "disable_udp_hole_punching") {
        f.enable_udp_hole_punching = !v;
    }
    if let Some(v) = get_bool(t, "disable_tcp_hole_punching") {
        f.enable_tcp_hole_punching = !v;
    }
    if let Some(v) = get_bool(t, "disable_sym_hole_punching") {
        f.enable_sym_hole_punching = !v;
    }
    if let Some(v) = get_bool(t, "disable_upnp") {
        f.enable_upnp = !v;
    }
    if let Some(v) = get_bool(t, "multi_thread") {
        f.multi_thread = v;
    }
    if let Some(v) = t.get("multi_thread_count").and_then(|x| x.as_integer()) {
        f.multi_thread_count = v.max(1) as u32;
    }
    if let Some(v) = get_str(t, "data_compress_algo")
        && let Ok(algo) = CompressionAlgo::from_str(v)
    {
        f.data_compress_algo = algo;
    }
    if let Some(v) = get_bool(t, "bind_device") {
        f.bind_device = v;
    }
    if let Some(v) = get_bool(t, "enable_kcp_proxy") {
        f.enable_kcp_proxy = v;
    }
    if let Some(v) = get_bool(t, "disable_kcp_input") {
        f.enable_kcp_input = !v;
    }
    if let Some(v) = get_bool(t, "disable_relay_kcp") {
        f.enable_relay_kcp = !v;
    }
    if let Some(v) = get_bool(t, "proxy_forward_by_system") {
        f.proxy_forward_by_system = v;
    }
    if let Some(v) = get_bool(t, "accept_dns") {
        f.accept_dns = v;
    } else if let Some(v) = get_bool(t, "enable_magic_dns") {
        f.accept_dns = v;
    }
    if let Some(v) = get_bool(t, "private_mode") {
        f.private_mode = v;
    } else if let Some(v) = get_bool(t, "enable_private_mode") {
        f.private_mode = v;
    }
    if let Some(v) = get_bool(t, "enable_quic_proxy") {
        f.enable_quic_proxy = v;
    }
    if let Some(v) = get_bool(t, "disable_quic_input") {
        f.enable_quic_input = !v;
    }
    if let Some(v) = get_bool(t, "disable_relay_quic") {
        f.enable_relay_quic = !v;
    }
    if let Some(v) = t.get("foreign_relay_bps_limit").and_then(|x| x.as_integer())
        && v >= 0
    {
        f.foreign_relay_bps_limit = Some(v as u64);
    }
    if let Some(v) = t.get("instance_recv_bps_limit").and_then(|x| x.as_integer())
        && v >= 0
    {
        f.instance_recv_bps_limit = Some(v as u64);
    }
    if let Some(v) = get_bool(t, "enable_relay_foreign_network_kcp") {
        f.enable_relay_foreign_network_kcp = v;
    }
    if let Some(v) = get_bool(t, "enable_relay_foreign_network_quic") {
        f.enable_relay_foreign_network_quic = v;
    }
    if let Some(v) = get_bool(t, "disable_relay_data") {
        f.enable_relay_data = !v;
    }
    if let Some(v) = get_bool(t, "enable_udp_broadcast_relay") {
        f.enable_udp_broadcast_relay = v;
    }
    if let Some(v) = t.get("socket_mark").and_then(|x| x.as_integer())
        && v >= 0
    {
        f.socket_mark = Some(v as u32);
    }
    if let Some(v) = get_bool(t, "prefer_peer_relay") {
        f.prefer_peer_relay = v;
    }
    if let Some(v) = get_bool(t, "enable_udp_fec") {
        f.enable_udp_fec = v;
    }
    if let Some(v) = get_bool(t, "enable_udp_fec_kcp") {
        f.enable_udp_fec_kcp = v;
    }
    if let Some(v) = get_bool(t, "enable_udp_fec_quic") {
        f.enable_udp_fec_quic = v;
    }

    f
}

/// Generates canonical EasyTier `v2.7.2` TOML from a `NetworkConfig`.
pub fn generate_toml(cfg: &NetworkConfig, redact_secrets: bool) -> String {
    let mut doc = DocumentMut::new();
    apply_config_to_doc(&mut doc, cfg, redact_secrets);
    doc.to_string()
}

/// Lossless `merge_toml`: updates structured EasyTier keys inside `original_raw` using `toml_edit`,
/// preserving user comments, formatting, and unknown/custom TOML keys.
pub fn merge_toml(original_raw: &str, updated: &NetworkConfig) -> String {
    let mut doc = original_raw
        .parse::<DocumentMut>()
        .unwrap_or_else(|_| DocumentMut::new());
    apply_config_to_doc(&mut doc, updated, false);
    doc.to_string()
}

/// Redacts secrets in an arbitrary EasyTier TOML string (for diagnostic export / live safe view).
pub fn redact_toml_secrets(raw_toml: &str) -> String {
    let Ok(mut doc) = raw_toml.parse::<DocumentMut>() else {
        return raw_toml.to_string();
    };
    if let Some(tbl) = doc.get_mut("network_identity").and_then(|v| v.as_table_mut())
        && tbl.get("network_secret").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty())
    {
        tbl["network_secret"] = value(REDACTED);
    }
    if let Some(tbl) = doc.get_mut("secure_mode").and_then(|v| v.as_table_mut())
        && tbl.get("local_private_key").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty())
    {
        tbl["local_private_key"] = value(REDACTED);
    }
    if let Some(tbl) = doc.get_mut("vpn_portal_config").and_then(|v| v.as_table_mut())
        && tbl.get("wireguard_private_key").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty())
    {
        tbl["wireguard_private_key"] = value(REDACTED);
    }
    if let Some(arr) = doc
        .get_mut("managed_credentials")
        .and_then(|v| v.as_array_of_tables_mut())
    {
        for tbl in arr.iter_mut() {
            if tbl.get("credential_secret").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty()) {
                tbl["credential_secret"] = value(REDACTED);
            }
        }
    }
    if let Some(decls) = doc
        .get_mut("acl")
        .and_then(|v| v.as_table_mut())
        .and_then(|t| t.get_mut("acl_v1"))
        .and_then(|v| v.as_table_mut())
        .and_then(|t| t.get_mut("group"))
        .and_then(|v| v.as_table_mut())
        .and_then(|t| t.get_mut("declares"))
        .and_then(|v| v.as_array_of_tables_mut())
    {
        for tbl in decls.iter_mut() {
            if tbl.get("group_secret").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty()) {
                tbl["group_secret"] = value(REDACTED);
            }
        }
    }
    doc.to_string()
}

fn apply_config_to_doc(doc: &mut DocumentMut, cfg: &NetworkConfig, redact: bool) {
    doc["instance_name"] = value(cfg.instance_name.as_str());
    doc["instance_id"] = value(cfg.instance_id.to_string());

    set_opt_str(doc, "hostname", cfg.hostname.as_deref());
    set_opt_str(doc, "netns", cfg.netns.as_deref());

    match &cfg.dhcp {
        DhcpMode::Disabled => {
            doc["dhcp"] = value(false);
            doc.remove("dhcp_ipv4_cidr");
            set_opt_str(doc, "ipv4", cfg.ipv4.as_deref());
        }
        DhcpMode::Enabled => {
            doc["dhcp"] = value(true);
            doc.remove("ipv4");
            set_opt_str(doc, "dhcp_ipv4_cidr", cfg.dhcp_ipv4_cidr.as_deref());
        }
        DhcpMode::BootstrapCidr(cidr) => {
            doc["dhcp"] = value(cidr.as_str());
            doc.remove("ipv4");
            if let Some(explicit) = cfg.dhcp_ipv4_cidr.as_deref()
                && !explicit.trim().is_empty()
                && explicit.trim() != cidr.trim()
            {
                doc["dhcp_ipv4_cidr"] = value(explicit.trim());
            } else {
                doc.remove("dhcp_ipv4_cidr");
            }
        }
    }

    match &cfg.dhcpv6 {
        DhcpMode::Disabled => {
            doc.remove("dhcpv6");
            doc.remove("dhcp_ipv6_cidr");
            set_opt_str(doc, "ipv6", cfg.ipv6.as_deref());
        }
        DhcpMode::Enabled => {
            doc["dhcpv6"] = value(true);
            doc.remove("ipv6");
            set_opt_str(doc, "dhcp_ipv6_cidr", cfg.dhcp_ipv6_cidr.as_deref());
        }
        DhcpMode::BootstrapCidr(cidr) => {
            doc["dhcpv6"] = value(cidr.as_str());
            doc.remove("ipv6");
            if let Some(explicit) = cfg.dhcp_ipv6_cidr.as_deref()
                && !explicit.trim().is_empty()
                && explicit.trim() != cidr.trim()
            {
                doc["dhcp_ipv6_cidr"] = value(explicit.trim());
            } else {
                doc.remove("dhcp_ipv6_cidr");
            }
        }
    }

    if cfg.ipv6_public_addr_provider {
        doc["ipv6_public_addr_provider"] = value(true);
    } else {
        doc.remove("ipv6_public_addr_provider");
    }
    if cfg.ipv6_public_addr_auto {
        doc["ipv6_public_addr_auto"] = value(true);
    } else {
        doc.remove("ipv6_public_addr_auto");
    }
    set_opt_str(
        doc,
        "ipv6_public_addr_prefix",
        cfg.ipv6_public_addr_prefix.as_deref(),
    );

    if let Some(ref listeners) = cfg.listeners {
        doc["listeners"] = Item::Value(Value::Array(str_array(listeners)));
    } else {
        doc.remove("listeners");
    }
    set_str_list(doc, "mapped_listeners", &cfg.mapped_listeners);
    set_str_list(doc, "rpc_portal_whitelist", &cfg.rpc_portal_whitelist);
    set_str_list(doc, "exit_nodes", &cfg.exit_nodes);
    if cfg.enable_manual_routes && !cfg.routes.is_empty() {
        doc["routes"] = Item::Value(Value::Array(str_array(&cfg.routes)));
    } else {
        doc.remove("routes");
    }
    set_opt_str(doc, "socks5_proxy", cfg.socks5_proxy.as_deref());
    set_str_list(doc, "tcp_whitelist", &cfg.tcp_whitelist);
    set_str_list(doc, "udp_whitelist", &cfg.udp_whitelist);
    set_str_list(doc, "stun_servers", &cfg.stun_servers);
    set_str_list(doc, "tcp_stun_servers", &cfg.tcp_stun_servers);
    set_str_list(doc, "stun_servers_v6", &cfg.stun_servers_v6);
    set_opt_str(doc, "credential_file", cfg.credential_file.as_deref());

    // [network_identity]
    let id_tbl = ensure_table(doc, "network_identity");
    id_tbl["network_name"] = value(cfg.network_name.as_str());
    if cfg.auth_mode == AuthMode::TempCredential {
        id_tbl.remove("network_secret");
    } else if let Some(ref sec) = cfg.network_secret {
        if redact && !sec.is_empty() {
            id_tbl["network_secret"] = value(REDACTED);
        } else {
            id_tbl["network_secret"] = value(sec.as_str());
        }
    }

    // [secure_mode]
    if cfg.secure_mode.enabled || cfg.auth_mode == AuthMode::TempCredential {
        let sm = ensure_table(doc, "secure_mode");
        sm["enabled"] = value(true);
        if let Some(ref pk) = cfg.secure_mode.local_private_key
            && !pk.is_empty()
        {
            sm["local_private_key"] = value(if redact { REDACTED } else { pk.as_str() });
        } else {
            sm.remove("local_private_key");
        }
        if let Some(ref pubk) = cfg.secure_mode.local_public_key
            && !pubk.is_empty()
        {
            sm["local_public_key"] = value(pubk.as_str());
        } else {
            sm.remove("local_public_key");
        }
    } else {
        doc.remove("secure_mode");
    }

    // [[peer]]
    if cfg.peers.is_empty() {
        doc.remove("peer");
    } else {
        let mut aot = ArrayOfTables::new();
        for p in &cfg.peers {
            let mut t = Table::new();
            t["uri"] = value(p.uri.as_str());
            if let Some(ref pk) = p.peer_public_key
                && !pk.trim().is_empty()
            {
                t["peer_public_key"] = value(pk.as_str());
            }
            aot.push(t);
        }
        doc["peer"] = Item::ArrayOfTables(aot);
    }

    // [[proxy_network]]
    if cfg.proxy_networks.is_empty() {
        doc.remove("proxy_network");
    } else {
        let mut aot = ArrayOfTables::new();
        for pn in &cfg.proxy_networks {
            let mut t = Table::new();
            t["cidr"] = value(pn.cidr.as_str());
            if let Some(ref mapped) = pn.mapped_cidr
                && !mapped.trim().is_empty()
            {
                t["mapped_cidr"] = value(mapped.as_str());
            }
            if !pn.allow.is_empty() {
                t["allow"] = Item::Value(Value::Array(str_array(&pn.allow)));
            }
            aot.push(t);
        }
        doc["proxy_network"] = Item::ArrayOfTables(aot);
    }

    // [[port_forward]]
    if cfg.port_forwards.is_empty() {
        doc.remove("port_forward");
    } else {
        let mut aot = ArrayOfTables::new();
        for pf in &cfg.port_forwards {
            let mut t = Table::new();
            t["proto"] = value(pf.proto.as_str());
            t["bind_addr"] = value(format!("{}:{}", pf.bind_ip, pf.bind_port));
            t["dst_addr"] = value(format!("{}:{}", pf.dst_ip, pf.dst_port));
            if let Some(ref comment) = pf.comment
                && !comment.trim().is_empty()
            {
                t["comment"] = value(comment.as_str());
            }
            aot.push(t);
        }
        doc["port_forward"] = Item::ArrayOfTables(aot);
    }

    // [vpn_portal_config]
    if cfg.vpn_portal.enabled {
        let vp = ensure_table(doc, "vpn_portal_config");
        vp["enabled"] = value(true);
        vp["wireguard_listen"] = value(cfg.vpn_portal.wireguard_listen.as_str());
        if let Some(ref pk) = cfg.vpn_portal.wireguard_private_key
            && !pk.is_empty()
        {
            vp["wireguard_private_key"] = value(if redact { REDACTED } else { pk.as_str() });
        } else {
            vp.remove("wireguard_private_key");
        }
        if cfg.vpn_portal.clients.is_empty() {
            vp.remove("clients");
        } else {
            let mut aot = ArrayOfTables::new();
            for c in &cfg.vpn_portal.clients {
                let mut ct = Table::new();
                ct["name"] = value(c.name.as_str());
                ct["virtual_ip"] = value(c.virtual_ip.as_str());
                if !c.groups.is_empty() {
                    ct["groups"] = Item::Value(Value::Array(str_array(&c.groups)));
                }
                aot.push(ct);
            }
            vp["clients"] = Item::ArrayOfTables(aot);
        }
    } else {
        doc.remove("vpn_portal_config");
    }

    // [dns]
    if let Some(ref dns) = cfg.dns
        && (dns.domain.as_deref().is_some_and(|s| !s.trim().is_empty()) || !dns.zones.is_empty())
    {
        let dt = ensure_table(doc, "dns");
        if let Some(ref dom) = dns.domain
            && !dom.trim().is_empty()
        {
            dt["domain"] = value(dom.as_str());
        } else {
            dt.remove("domain");
        }
        if dns.zones.is_empty() {
            dt.remove("zone");
        } else {
            let mut zones = ArrayOfTables::new();
            for z in &dns.zones {
                let mut zt = Table::new();
                zt["origin"] = value(z.origin.as_str());
                if let Some(ttl) = z.ttl {
                    zt["ttl"] = value(ttl as i64);
                }
                if !z.records.is_empty() {
                    let mut recs = ArrayOfTables::new();
                    for r in &z.records {
                        let mut rt = Table::new();
                        rt["name"] = value(r.name.as_str());
                        rt["type"] = value(r.rr_type.as_str());
                        if let Some(ttl) = r.ttl {
                            rt["ttl"] = value(ttl as i64);
                        }
                        rt["value"] = value(r.value.as_str());
                        recs.push(rt);
                    }
                    zt["records"] = Item::ArrayOfTables(recs);
                }
                zones.push(zt);
            }
            dt["zone"] = Item::ArrayOfTables(zones);
        }
    } else {
        doc.remove("dns");
    }

    // [acl.acl_v1]
    if cfg.acl.enabled
        && (!cfg.acl.chains.is_empty()
            || !cfg.acl.group.declares.is_empty()
            || !cfg.acl.group.members.is_empty())
    {
        let mut v1 = Table::new();
        if !cfg.acl.chains.is_empty() {
            let mut chains = ArrayOfTables::new();
            for ch in &cfg.acl.chains {
                let mut ct = Table::new();
                ct["name"] = value(ch.name.as_str());
                ct["chain_type"] = value(ch.chain_type.as_toml_str());
                if !ch.description.is_empty() {
                    ct["description"] = value(ch.description.as_str());
                }
                ct["enabled"] = value(ch.enabled);
                ct["default_action"] = value(ch.default_action.as_toml_str());
                if !ch.rules.is_empty() {
                    let mut rules = ArrayOfTables::new();
                    for r in &ch.rules {
                        let mut rt = Table::new();
                        rt["name"] = value(r.name.as_str());
                        if !r.description.is_empty() {
                            rt["description"] = value(r.description.as_str());
                        }
                        rt["priority"] = value(r.priority as i64);
                        rt["enabled"] = value(r.enabled);
                        rt["protocol"] = value(r.protocol.as_toml_str());
                        rt["action"] = value(r.action.as_toml_str());
                        if !r.ports.is_empty() {
                            rt["ports"] = Item::Value(Value::Array(str_array(&r.ports)));
                        }
                        if !r.source_ports.is_empty() {
                            rt["source_ports"] = Item::Value(Value::Array(str_array(&r.source_ports)));
                        }
                        if !r.source_ips.is_empty() {
                            rt["source_ips"] = Item::Value(Value::Array(str_array(&r.source_ips)));
                        }
                        if !r.destination_ips.is_empty() {
                            rt["destination_ips"] =
                                Item::Value(Value::Array(str_array(&r.destination_ips)));
                        }
                        if !r.source_groups.is_empty() {
                            rt["source_groups"] =
                                Item::Value(Value::Array(str_array(&r.source_groups)));
                        }
                        if !r.destination_groups.is_empty() {
                            rt["destination_groups"] =
                                Item::Value(Value::Array(str_array(&r.destination_groups)));
                        }
                        if r.rate_limit > 0 {
                            rt["rate_limit"] = value(r.rate_limit as i64);
                        }
                        if r.burst_limit > 0 {
                            rt["burst_limit"] = value(r.burst_limit as i64);
                        }
                        if r.stateful {
                            rt["stateful"] = value(true);
                        }
                        rules.push(rt);
                    }
                    ct["rules"] = Item::ArrayOfTables(rules);
                }
                chains.push(ct);
            }
            v1["chains"] = Item::ArrayOfTables(chains);
        }
        if !cfg.acl.group.declares.is_empty() || !cfg.acl.group.members.is_empty() {
            let mut gt = Table::new();
            if !cfg.acl.group.members.is_empty() {
                gt["members"] = Item::Value(Value::Array(str_array(&cfg.acl.group.members)));
            }
            if !cfg.acl.group.declares.is_empty() {
                let mut decls = ArrayOfTables::new();
                for d in &cfg.acl.group.declares {
                    let mut dt = Table::new();
                    dt["group_name"] = value(d.group_name.as_str());
                    dt["group_secret"] = value(if redact && !d.group_secret.is_empty() {
                        REDACTED
                    } else {
                        d.group_secret.as_str()
                    });
                    decls.push(dt);
                }
                gt["declares"] = Item::ArrayOfTables(decls);
            }
            v1["group"] = Item::Table(gt);
        }
        let mut acl_tbl = Table::new();
        acl_tbl.set_implicit(true);
        acl_tbl["acl_v1"] = Item::Table(v1);
        doc["acl"] = Item::Table(acl_tbl);
    } else {
        doc.remove("acl");
    }

    // [[managed_credentials]]
    if cfg.managed_credentials.is_empty() {
        doc.remove("managed_credentials");
    } else {
        let mut aot = ArrayOfTables::new();
        for c in &cfg.managed_credentials {
            let mut ct = Table::new();
            ct["credential_id"] = value(c.credential_id.as_str());
            ct["credential_secret"] = value(if redact && !c.credential_secret.is_empty() {
                REDACTED
            } else {
                c.credential_secret.as_str()
            });
            if !c.groups.is_empty() {
                ct["groups"] = Item::Value(Value::Array(str_array(&c.groups)));
            }
            if c.allow_relay {
                ct["allow_relay"] = value(true);
            }
            if !c.allowed_proxy_cidrs.is_empty() {
                ct["allowed_proxy_cidrs"] =
                    Item::Value(Value::Array(str_array(&c.allowed_proxy_cidrs)));
            }
            ct["expiry_unix"] = value(c.expiry_unix);
            if !c.reusable {
                ct["reusable"] = value(false);
            }
            aot.push(ct);
        }
        doc["managed_credentials"] = Item::ArrayOfTables(aot);
    }

    if cfg.config_source == ConfigSource::Web {
        let st = ensure_table(doc, "source");
        st["source"] = value("web");
    } else {
        doc.remove("source");
    }

    // [flags] — write all non-default or core flags in canonical v2.7.2 TOML form
    let ft = ensure_table(doc, "flags");
    let f = &cfg.flags;
    let (disable_p2p, lazy_p2p, p2p_only) = f.p2p_mode.to_raw_flags();

    ft["default_protocol"] = value(f.default_protocol.as_str());
    if !f.dev_name.trim().is_empty() {
        ft["dev_name"] = value(f.dev_name.as_str());
    } else {
        ft.remove("dev_name");
    }
    ft["enable_encryption"] = value(f.enable_encryption);
    ft.remove("disable_encryption");
    ft["encryption_algorithm"] = value(f.encryption_algorithm.as_str());
    ft["enable_ipv6"] = value(f.enable_ipv6);
    ft.remove("disable_ipv6");
    ft["mtu"] = value(f.mtu as i64);
    ft["latency_first"] = value(f.latency_first);
    ft["enable_exit_node"] = value(f.enable_exit_node);
    ft["no_tun"] = value(!f.enable_tun);
    ft["use_smoltcp"] = value(f.use_smoltcp);
    ft["relay_network_whitelist"] = value(f.relay_network_whitelist.as_str());
    ft["disable_p2p"] = value(disable_p2p);
    ft["lazy_p2p"] = value(lazy_p2p);
    ft["p2p_only"] = value(p2p_only);
    ft["need_p2p"] = value(f.need_p2p);
    ft["relay_all_peer_rpc"] = value(f.relay_all_peer_rpc);
    ft["disable_udp_hole_punching"] = value(!f.enable_udp_hole_punching);
    ft["disable_tcp_hole_punching"] = value(!f.enable_tcp_hole_punching);
    ft["disable_sym_hole_punching"] = value(!f.enable_sym_hole_punching);
    ft["disable_upnp"] = value(!f.enable_upnp);
    ft["multi_thread"] = value(f.multi_thread);
    ft["multi_thread_count"] = value(f.multi_thread_count as i64);
    ft["data_compress_algo"] = value(f.data_compress_algo.as_easytier_toml_variant());
    ft["bind_device"] = value(f.bind_device);
    ft["enable_kcp_proxy"] = value(f.enable_kcp_proxy);
    ft["disable_kcp_input"] = value(!f.enable_kcp_input);
    ft["disable_relay_kcp"] = value(!f.enable_relay_kcp);
    ft["enable_relay_foreign_network_kcp"] = value(f.enable_relay_foreign_network_kcp);
    ft["proxy_forward_by_system"] = value(f.proxy_forward_by_system);
    ft["accept_dns"] = value(f.accept_dns);
    ft.remove("enable_magic_dns");
    ft["private_mode"] = value(f.private_mode);
    ft.remove("enable_private_mode");
    ft["enable_quic_proxy"] = value(f.enable_quic_proxy);
    ft["disable_quic_input"] = value(!f.enable_quic_input);
    ft["disable_relay_quic"] = value(!f.enable_relay_quic);
    ft["enable_relay_foreign_network_quic"] = value(f.enable_relay_foreign_network_quic);
    ft["disable_relay_data"] = value(!f.enable_relay_data);
    ft["prefer_peer_relay"] = value(f.prefer_peer_relay);
    ft["enable_udp_fec"] = value(f.enable_udp_fec);
    ft["enable_udp_fec_kcp"] = value(f.enable_udp_fec_kcp);
    ft["enable_udp_fec_quic"] = value(f.enable_udp_fec_quic);
    ft["enable_udp_broadcast_relay"] = value(f.enable_udp_broadcast_relay);

    if let Some(bps) = f.foreign_relay_bps_limit {
        ft["foreign_relay_bps_limit"] = value(bps as i64);
    } else {
        ft.remove("foreign_relay_bps_limit");
    }
    if let Some(bps) = f.instance_recv_bps_limit {
        ft["instance_recv_bps_limit"] = value(bps as i64);
    } else {
        ft.remove("instance_recv_bps_limit");
    }
    if let Some(mark) = f.socket_mark {
        ft["socket_mark"] = value(mark as i64);
    } else {
        ft.remove("socket_mark");
    }
}

fn ensure_table<'a>(doc: &'a mut DocumentMut, key: &str) -> &'a mut Table {
    if !doc.contains_key(key) || !doc[key].is_table() {
        doc[key] = Item::Table(Table::new());
    }
    doc[key].as_table_mut().expect("table inserted")
}

fn set_opt_str(doc: &mut DocumentMut, key: &str, val: Option<&str>) {
    if let Some(s) = val
        && !s.trim().is_empty()
    {
        doc[key] = value(s);
    } else {
        doc.remove(key);
    }
}

fn set_str_list(doc: &mut DocumentMut, key: &str, items: &[String]) {
    if items.is_empty() {
        doc.remove(key);
    } else {
        doc[key] = Item::Value(Value::Array(str_array(items)));
    }
}

fn str_array(items: &[String]) -> Array {
    let mut arr = Array::new();
    for s in items {
        arr.push(s.as_str());
    }
    arr
}

fn get_str<'a>(tbl: &'a toml::Table, key: &str) -> Option<&'a str> {
    tbl.get(key).and_then(|v| v.as_str())
}

fn get_bool(tbl: &toml::Table, key: &str) -> Option<bool> {
    tbl.get(key).and_then(|v| v.as_bool())
}

fn get_str_vec(tbl: &toml::Table, key: &str) -> Vec<String> {
    tbl.get(key)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn split_socket_addr(addr: &str) -> (String, u16) {
    if let Ok(sa) = addr.parse::<std::net::SocketAddr>() {
        return (sa.ip().to_string(), sa.port());
    }
    if let Some((ip, port_str)) = addr.rsplit_once(':')
        && let Ok(port) = port_str.parse::<u16>()
    {
        return (ip.trim_matches(&['[', ']'][..]).to_string(), port);
    }
    (addr.to_string(), 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share_codec::parse_cli_args;

    #[test]
    fn official_v272_blank_has_empty_peers_and_legacy_external_node_normalizes_to_peers() {
        let blank = NetworkConfig::new_blank("official-net");
        assert!(blank.peers.is_empty());

        let legacy_toml = r#"
instance_name = "legacy-public-server"
dhcp = true
external_node = "tcp://198.51.100.10:11010"
public_server_url = "tcp://198.51.100.10:11010"

[network_identity]
network_name = "legacy-mesh"
network_secret = "sec123"
"#;
        let (parsed, _) = parse_toml(legacy_toml).expect("parse legacy external_node");
        assert_eq!(parsed.peers.len(), 1);
        assert_eq!(parsed.peers[0].uri, "tcp://198.51.100.10:11010");

        let cli_cfg = parse_cli_args(
            "easytier-core --network-name cli-mesh -e tcp://198.51.100.20:11010 -d",
        )
        .expect("parse -e external-node CLI");
        assert_eq!(cli_cfg.peers.len(), 1);
        assert_eq!(cli_cfg.peers[0].uri, "tcp://198.51.100.20:11010");
    }
}
