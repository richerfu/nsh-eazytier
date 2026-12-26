//! Complete EasyTier `v2.7.2` configuration schema, positive-framed flags, community nodes,
//! and multi-platform configuration validator.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr};
use std::str::FromStr;

use ipnet::{Ipv4Net, Ipv6Net};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::MAX_VPN_PORTAL_CLIENTS;

/// Target OS hint passed to configuration validators for platform-specific checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetOsHint {
    #[default]
    Desktop,
    Windows,
    MacOs,
    Linux,
    Android,
    Ios,
    HarmonyOs,
}

impl TargetOsHint {
    pub fn is_harmonyos(self) -> bool {
        matches!(self, Self::HarmonyOs)
    }

    pub fn is_ios(self) -> bool {
        matches!(self, Self::Ios)
    }

    pub fn is_linux(self) -> bool {
        matches!(self, Self::Linux)
    }

    pub fn is_windows(self) -> bool {
        matches!(self, Self::Windows)
    }
}

/// Origin of a network configuration profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigSource {
    #[default]
    User,
    Web,
}

/// Editability boundary matching EasyTier `ConfigFilePermission`.
///
/// Profiles containing `${ENV}` placeholders or loaded from read-only files lock editor inputs
/// while still permitting runtime start/stop from Hero, Sidebar, Phone Home, and Tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigPermission {
    #[default]
    Writable,
    ReadOnlyEnv,
    ReadOnlyFs,
}

impl ConfigPermission {
    pub fn is_read_only(self) -> bool {
        !matches!(self, Self::Writable)
    }

    pub fn is_env_locked(self) -> bool {
        matches!(self, Self::ReadOnlyEnv)
    }
}

/// Authentication method for joining a mesh network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMode {
    #[default]
    SharedSecret,
    TempCredential,
}

/// Noise Protocol secure handshake settings (`[secure_mode]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecureModeConfig {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_private_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_public_key: Option<String>,
}

/// Temporary / managed credential issued for Noise-authenticated guest peers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedCredentialConfig {
    pub credential_id: String,
    pub credential_secret: String,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub allow_relay: bool,
    #[serde(default)]
    pub allowed_proxy_cidrs: Vec<String>,
    pub expiry_unix: i64,
    #[serde(default = "default_true")]
    pub reusable: bool,
}

/// DHCP allocation mode supporting `false`, `true`, or bootstrap CIDR string (EasyTier v2.7.2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "cidr", rename_all = "snake_case")]
pub enum DhcpMode {
    Disabled,
    #[default]
    Enabled,
    BootstrapCidr(String),
}

impl DhcpMode {
    pub fn is_enabled(&self) -> bool {
        !matches!(self, Self::Disabled)
    }

    pub fn bootstrap_cidr(&self) -> Option<&str> {
        match self {
            Self::BootstrapCidr(cidr) if !cidr.trim().is_empty() => Some(cidr.as_str()),
            _ => None,
        }
    }
}

/// Initial / manual peer entry (`[[peer]]`), including optional Noise `peer_public_key` pinning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerConfig {
    pub uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer_public_key: Option<String>,
}

impl PeerConfig {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            peer_public_key: None,
        }
    }
}

/// Subnet proxy advertisement (`[[proxy_network]]`) with optional CIDR remapping & allowlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyNetworkConfig {
    pub cidr: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapped_cidr: Option<String>,
    #[serde(default)]
    pub allow: Vec<String>,
}

/// Port forwarding protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortForwardProto {
    #[default]
    Tcp,
    Udp,
}

impl PortForwardProto {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
        }
    }
}

/// Port forward rule (`[[port_forward]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortForwardConfig {
    #[serde(default)]
    pub proto: PortForwardProto,
    pub bind_ip: String,
    pub bind_port: u16,
    pub dst_ip: String,
    pub dst_port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// WireGuard VPN Portal client record (`[[vpn_portal_config.clients]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpnPortalClientConfig {
    pub name: String,
    pub virtual_ip: String,
    #[serde(default)]
    pub groups: Vec<String>,
}

/// WireGuard VPN Portal configuration (`[vpn_portal_config]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpnPortalConfig {
    pub enabled: bool,
    pub wireguard_listen: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wireguard_private_key: Option<String>,
    /// Optional GUI override for external DDNS/public endpoint when generating client `.conf` & QR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_endpoint_override: Option<String>,
    #[serde(default)]
    pub clients: Vec<VpnPortalClientConfig>,
}

impl Default for VpnPortalConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            wireguard_listen: "0.0.0.0:22022".to_string(),
            wireguard_private_key: None,
            external_endpoint_override: None,
            clients: Vec::new(),
        }
    }
}

/// Supported DNS resource record types from EasyTier `core_config.proto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DnsRecordType {
    #[default]
    A,
    NS,
    CNAME,
    SOA,
    PTR,
    HINFO,
    MX,
    TXT,
    AAAA,
    SRV,
    NAPTR,
    CERT,
    SSHFP,
    TLSA,
    CSYNC,
    SVCB,
    HTTPS,
    OPENPGPKEY,
    CAA,
    ANAME,
}

impl DnsRecordType {
    pub const ALL: &'static [Self] = &[
        Self::A,
        Self::AAAA,
        Self::CNAME,
        Self::TXT,
        Self::SRV,
        Self::MX,
        Self::NS,
        Self::PTR,
        Self::SOA,
        Self::HINFO,
        Self::NAPTR,
        Self::CERT,
        Self::SSHFP,
        Self::TLSA,
        Self::CSYNC,
        Self::SVCB,
        Self::HTTPS,
        Self::OPENPGPKEY,
        Self::CAA,
        Self::ANAME,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::NS => "NS",
            Self::CNAME => "CNAME",
            Self::SOA => "SOA",
            Self::PTR => "PTR",
            Self::HINFO => "HINFO",
            Self::MX => "MX",
            Self::TXT => "TXT",
            Self::AAAA => "AAAA",
            Self::SRV => "SRV",
            Self::NAPTR => "NAPTR",
            Self::CERT => "CERT",
            Self::SSHFP => "SSHFP",
            Self::TLSA => "TLSA",
            Self::CSYNC => "CSYNC",
            Self::SVCB => "SVCB",
            Self::HTTPS => "HTTPS",
            Self::OPENPGPKEY => "OPENPGPKEY",
            Self::CAA => "CAA",
            Self::ANAME => "ANAME",
        }
    }
}

impl FromStr for DnsRecordType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_uppercase().as_str() {
            "A" => Ok(Self::A),
            "NS" => Ok(Self::NS),
            "CNAME" => Ok(Self::CNAME),
            "SOA" => Ok(Self::SOA),
            "PTR" => Ok(Self::PTR),
            "HINFO" => Ok(Self::HINFO),
            "MX" => Ok(Self::MX),
            "TXT" => Ok(Self::TXT),
            "AAAA" => Ok(Self::AAAA),
            "SRV" => Ok(Self::SRV),
            "NAPTR" => Ok(Self::NAPTR),
            "CERT" => Ok(Self::CERT),
            "SSHFP" => Ok(Self::SSHFP),
            "TLSA" => Ok(Self::TLSA),
            "CSYNC" => Ok(Self::CSYNC),
            "SVCB" => Ok(Self::SVCB),
            "HTTPS" => Ok(Self::HTTPS),
            "OPENPGPKEY" => Ok(Self::OPENPGPKEY),
            "CAA" => Ok(Self::CAA),
            "ANAME" => Ok(Self::ANAME),
            other => Err(format!("unsupported DNS RR type: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsRecord {
    pub name: String,
    #[serde(default)]
    pub rr_type: DnsRecordType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u32>,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsZoneConfig {
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u32>,
    #[serde(default)]
    pub records: Vec<DnsRecord>,
}

/// Custom Magic DNS configuration (`[dns]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(default)]
    pub zones: Vec<DnsZoneConfig>,
}

/// ACL protocol enum matching `acl.proto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AclProtocol {
    #[default]
    Any,
    Tcp,
    Udp,
    Icmp,
    Icmpv6,
}

impl AclProtocol {
    pub fn as_toml_str(self) -> &'static str {
        match self {
            Self::Any => "Any",
            Self::Tcp => "TCP",
            Self::Udp => "UDP",
            Self::Icmp => "ICMP",
            Self::Icmpv6 => "ICMPv6",
        }
    }
}

/// ACL action enum matching `acl.proto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AclAction {
    #[default]
    Allow,
    Drop,
    Noop,
}

impl AclAction {
    pub fn as_toml_str(self) -> &'static str {
        match self {
            Self::Allow => "Allow",
            Self::Drop => "Drop",
            Self::Noop => "Noop",
        }
    }
}

/// ACL chain direction matching `acl.proto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AclChainType {
    #[default]
    Inbound,
    Outbound,
    Forward,
}

impl AclChainType {
    pub fn as_toml_str(self) -> &'static str {
        match self {
            Self::Inbound => "Inbound",
            Self::Outbound => "Outbound",
            Self::Forward => "Forward",
        }
    }
}

/// Expert ACL rule (`[[acl.acl_v1.chains.rules]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclRule {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_acl_priority")]
    pub priority: u32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub protocol: AclProtocol,
    #[serde(default)]
    pub ports: Vec<String>,
    #[serde(default)]
    pub source_ports: Vec<String>,
    #[serde(default)]
    pub source_ips: Vec<String>,
    #[serde(default)]
    pub destination_ips: Vec<String>,
    #[serde(default)]
    pub source_groups: Vec<String>,
    #[serde(default)]
    pub destination_groups: Vec<String>,
    #[serde(default)]
    pub action: AclAction,
    #[serde(default)]
    pub rate_limit: u32,
    #[serde(default)]
    pub burst_limit: u32,
    #[serde(default)]
    pub stateful: bool,
}

fn default_acl_priority() -> u32 {
    100
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclChain {
    pub name: String,
    #[serde(default)]
    pub chain_type: AclChainType,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub default_action: AclAction,
    #[serde(default)]
    pub rules: Vec<AclRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclGroupDeclaration {
    pub group_name: String,
    pub group_secret: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclGroupInfo {
    #[serde(default)]
    pub declares: Vec<AclGroupDeclaration>,
    #[serde(default)]
    pub members: Vec<String>,
}

/// Simplified intent-level ACL rule (mirrors `easytier-web` `AclPolicyTab`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclIntentRule {
    pub name: String,
    pub enabled: bool,
    pub chain_type: AclChainType,
    pub action: AclAction,
    pub protocol: AclProtocol,
    pub ports: Vec<String>,
    pub source: String,
    pub destination: String,
}

/// Unified ACL configuration supporting both Simple Intent View and Expert `AclV1` Chains/Groups.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclConfig {
    pub enabled: bool,
    #[serde(default)]
    pub default_inbound_action: AclAction,
    #[serde(default)]
    pub chains: Vec<AclChain>,
    #[serde(default)]
    pub group: AclGroupInfo,
}

impl AclConfig {
    /// Compiles simplified intent rules into standard `AclV1` chains while keeping `group`.
    pub fn from_intent_rules(
        enabled: bool,
        default_inbound_action: AclAction,
        rules: &[AclIntentRule],
        group: AclGroupInfo,
    ) -> Self {
        let mut inbound = Vec::new();
        let mut outbound = Vec::new();
        let mut forward = Vec::new();

        for (idx, r) in rules.iter().enumerate() {
            let priority = 1000u32.saturating_sub((idx as u32) * 10);
            let mut rule = AclRule {
                name: r.name.clone(),
                description: String::new(),
                priority,
                enabled: r.enabled,
                protocol: r.protocol,
                ports: r.ports.clone(),
                source_ports: Vec::new(),
                source_ips: Vec::new(),
                destination_ips: Vec::new(),
                source_groups: Vec::new(),
                destination_groups: Vec::new(),
                action: r.action,
                rate_limit: 0,
                burst_limit: 0,
                stateful: true,
            };
            if let Some(grp) = r.source.strip_prefix('@') {
                if !grp.is_empty() {
                    rule.source_groups.push(grp.to_string());
                }
            } else if !r.source.trim().is_empty() && r.source.trim() != "*" {
                rule.source_ips.push(r.source.trim().to_string());
            }
            if let Some(grp) = r.destination.strip_prefix('@') {
                if !grp.is_empty() {
                    rule.destination_groups.push(grp.to_string());
                }
            } else if !r.destination.trim().is_empty() && r.destination.trim() != "*" {
                rule.destination_ips.push(r.destination.trim().to_string());
            }

            match r.chain_type {
                AclChainType::Inbound => inbound.push(rule),
                AclChainType::Outbound => outbound.push(rule),
                AclChainType::Forward => forward.push(rule),
            }
        }

        let mut chains = Vec::new();
        if !inbound.is_empty() || enabled {
            chains.push(AclChain {
                name: "default_inbound".to_string(),
                chain_type: AclChainType::Inbound,
                description: "Managed inbound ACL chain".to_string(),
                enabled: true,
                default_action: default_inbound_action,
                rules: inbound,
            });
        }
        if !outbound.is_empty() {
            chains.push(AclChain {
                name: "default_outbound".to_string(),
                chain_type: AclChainType::Outbound,
                description: "Managed outbound ACL chain".to_string(),
                enabled: true,
                default_action: AclAction::Allow,
                rules: outbound,
            });
        }
        if !forward.is_empty() {
            chains.push(AclChain {
                name: "default_forward".to_string(),
                chain_type: AclChainType::Forward,
                description: "Managed subnet forward ACL chain".to_string(),
                enabled: true,
                default_action: AclAction::Allow,
                rules: forward,
            });
        }

        Self {
            enabled,
            default_inbound_action,
            chains,
            group,
        }
    }
}

/// EasyTier `v2.7.2` packet encryption algorithm (`easytier-core/src/config/encryption.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EncryptionAlgorithm {
    #[default]
    #[serde(rename = "aes-gcm", alias = "openssl-aes-gcm")]
    AesGcm,
    #[serde(rename = "aes-256-gcm", alias = "openssl-aes-256-gcm")]
    Aes256Gcm,
    #[serde(
        rename = "chacha20",
        alias = "chacha20-poly1305",
        alias = "openssl-chacha20"
    )]
    ChaCha20,
    #[serde(rename = "xor")]
    Xor,
}

impl EncryptionAlgorithm {
    pub const ALL: &'static [Self] = &[Self::AesGcm, Self::Aes256Gcm, Self::ChaCha20, Self::Xor];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AesGcm => "aes-gcm",
            Self::Aes256Gcm => "aes-256-gcm",
            Self::ChaCha20 => "chacha20",
            Self::Xor => "xor",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::AesGcm => "AES-128-GCM",
            Self::Aes256Gcm => "AES-256-GCM",
            Self::ChaCha20 => "ChaCha20-Poly1305",
            Self::Xor => "XOR (Lightweight)",
        }
    }
}

impl FromStr for EncryptionAlgorithm {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "aes-gcm" | "aes-128-gcm" | "openssl-aes-gcm" => Ok(Self::AesGcm),
            "aes-256-gcm" | "openssl-aes-256-gcm" => Ok(Self::Aes256Gcm),
            "chacha20" | "chacha20-poly1305" | "openssl-chacha20" => Ok(Self::ChaCha20),
            "xor" => Ok(Self::Xor),
            other => Err(format!("unknown encryption algorithm: {other}")),
        }
    }
}

/// EasyTier `v2.7.2` payload compression algorithm (`CompressionAlgoPb`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CompressionAlgo {
    #[default]
    None,
    Zstd,
    Lzo,
}

impl CompressionAlgo {
    pub const ALL: &'static [Self] = &[Self::None, Self::Zstd, Self::Lzo];

    pub fn as_toml_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Zstd => "zstd",
            Self::Lzo => "lzo",
        }
    }

    /// PascalCase variant expected by upstream EasyTier `v2.7.2` `TomlConfigLoader` (`CompressionAlgoPb`).
    pub fn as_easytier_toml_variant(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Zstd => "Zstd",
            Self::Lzo => "Lzo",
        }
    }
}

impl FromStr for CompressionAlgo {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "none" | "invalid" => Ok(Self::None),
            "zstd" => Ok(Self::Zstd),
            "lzo" => Ok(Self::Lzo),
            other => Err(format!("unknown compression algorithm: {other}")),
        }
    }
}

/// Mutually exclusive 4-state P2P strategy replacing contradictory `disable_p2p`/`lazy_p2p`/`p2p_only` booleans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum P2pMode {
    #[default]
    Auto,
    Lazy,
    P2pOnly,
    Disabled,
}

impl P2pMode {
    pub fn from_raw_flags(disable_p2p: bool, lazy_p2p: bool, p2p_only: bool) -> Self {
        if disable_p2p {
            Self::Disabled
        } else if p2p_only {
            Self::P2pOnly
        } else if lazy_p2p {
            Self::Lazy
        } else {
            Self::Auto
        }
    }

    pub fn to_raw_flags(self) -> (bool, bool, bool) {
        match self {
            Self::Auto => (false, false, false),
            Self::Lazy => (false, true, false),
            Self::P2pOnly => (false, false, true),
            Self::Disabled => (true, false, false),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_protocol() -> String {
    "tcp".to_string()
}

fn default_mtu() -> u32 {
    1380
}

fn default_multi_thread_count() -> u32 {
    2
}

fn default_relay_whitelist() -> String {
    "*".to_string()
}

/// All 44 non-deprecated EasyTier `v2.7.2` `[flags]` stored with **positive-framed UI semantics**
/// (zero double negatives in GUI; mapped cleanly to exact EasyTier TOML `disable_*` / `no_tun` keys
/// by `toml_codec`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkFlags {
    // 1. Security & Compression
    #[serde(default = "default_true")]
    pub enable_encryption: bool,
    #[serde(default)]
    pub encryption_algorithm: EncryptionAlgorithm,
    #[serde(default)]
    pub private_mode: bool,
    #[serde(default)]
    pub data_compress_algo: CompressionAlgo,

    // 2. P2P & NAT Hole Punching
    #[serde(default)]
    pub p2p_mode: P2pMode,
    #[serde(default)]
    pub need_p2p: bool,
    #[serde(default = "default_true")]
    pub enable_udp_hole_punching: bool,
    #[serde(default = "default_true")]
    pub enable_tcp_hole_punching: bool,
    #[serde(default = "default_true")]
    pub enable_sym_hole_punching: bool,
    #[serde(default = "default_true")]
    pub enable_upnp: bool,

    // 3. Relay & Path Selection
    #[serde(default)]
    pub latency_first: bool,
    #[serde(default = "default_true")]
    pub enable_relay_data: bool,
    #[serde(default)]
    pub prefer_peer_relay: bool,
    #[serde(default)]
    pub relay_all_peer_rpc: bool,
    #[serde(default = "default_relay_whitelist")]
    pub relay_network_whitelist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreign_relay_bps_limit: Option<u64>,
    #[serde(default = "default_true")]
    pub enable_relay_kcp: bool,
    #[serde(default = "default_true")]
    pub enable_relay_quic: bool,
    #[serde(default)]
    pub enable_relay_foreign_network_kcp: bool,
    #[serde(default)]
    pub enable_relay_foreign_network_quic: bool,

    // 4. Transport Acceleration & UDP FEC
    #[serde(default = "default_protocol")]
    pub default_protocol: String,
    #[serde(default)]
    pub enable_kcp_proxy: bool,
    #[serde(default = "default_true")]
    pub enable_kcp_input: bool,
    #[serde(default)]
    pub enable_quic_proxy: bool,
    #[serde(default = "default_true")]
    pub enable_quic_input: bool,
    #[serde(default)]
    pub enable_udp_fec: bool,
    #[serde(default)]
    pub enable_udp_fec_kcp: bool,
    #[serde(default)]
    pub enable_udp_fec_quic: bool,

    // 5. IPv6, Routing, TUN & Runtime
    #[serde(default = "default_true")]
    pub enable_ipv6: bool,
    #[serde(default)]
    pub accept_dns: bool,
    #[serde(default)]
    pub enable_exit_node: bool,
    #[serde(default = "default_true")]
    pub enable_tun: bool,
    #[serde(default)]
    pub dev_name: String,
    #[serde(default = "default_mtu")]
    pub mtu: u32,
    #[serde(default)]
    pub use_smoltcp: bool,
    #[serde(default)]
    pub proxy_forward_by_system: bool,
    #[serde(default = "default_true")]
    pub bind_device: bool,
    #[serde(default = "default_true")]
    pub multi_thread: bool,
    #[serde(default = "default_multi_thread_count")]
    pub multi_thread_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_recv_bps_limit: Option<u64>,
    /// Linux-only `SO_MARK` (fwmark).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket_mark: Option<u32>,
    /// Windows-only UDP broadcast relay.
    #[serde(default)]
    pub enable_udp_broadcast_relay: bool,
}

impl Default for NetworkFlags {
    fn default() -> Self {
        Self {
            enable_encryption: true,
            encryption_algorithm: EncryptionAlgorithm::AesGcm,
            private_mode: false,
            data_compress_algo: CompressionAlgo::None,
            p2p_mode: P2pMode::Auto,
            need_p2p: false,
            enable_udp_hole_punching: true,
            enable_tcp_hole_punching: true,
            enable_sym_hole_punching: true,
            enable_upnp: true,
            latency_first: false,
            enable_relay_data: true,
            prefer_peer_relay: false,
            relay_all_peer_rpc: false,
            relay_network_whitelist: "*".to_string(),
            foreign_relay_bps_limit: None,
            enable_relay_kcp: true,
            enable_relay_quic: true,
            enable_relay_foreign_network_kcp: false,
            enable_relay_foreign_network_quic: false,
            default_protocol: "tcp".to_string(),
            enable_kcp_proxy: false,
            enable_kcp_input: true,
            enable_quic_proxy: false,
            enable_quic_input: true,
            enable_udp_fec: false,
            enable_udp_fec_kcp: false,
            enable_udp_fec_quic: false,
            enable_ipv6: true,
            accept_dns: false,
            enable_exit_node: false,
            enable_tun: true,
            dev_name: String::new(),
            mtu: 1380,
            use_smoltcp: false,
            proxy_forward_by_system: false,
            bind_device: true,
            multi_thread: true,
            multi_thread_count: 2,
            instance_recv_bps_limit: None,
            socket_mark: None,
            enable_udp_broadcast_relay: false,
        }
    }
}

/// Complete EasyTier `v2.7.2` network profile configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub instance_id: Uuid,
    pub instance_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub config_source: ConfigSource,
    #[serde(default)]
    pub permission: ConfigPermission,

    // Tab 1: Basic / Identity
    pub network_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_secret: Option<String>,
    #[serde(default)]
    pub auth_mode: AuthMode,
    #[serde(default)]
    pub secure_mode: SecureModeConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_file: Option<String>,
    #[serde(default)]
    pub managed_credentials: Vec<ManagedCredentialConfig>,

    // Addressing (IPv4 & IPv6)
    #[serde(default)]
    pub dhcp: DhcpMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dhcp_ipv4_cidr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ipv4: Option<String>,
    #[serde(default = "default_disabled_dhcp")]
    pub dhcpv6: DhcpMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dhcp_ipv6_cidr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ipv6: Option<String>,
    #[serde(default)]
    pub ipv6_public_addr_provider: bool,
    #[serde(default)]
    pub ipv6_public_addr_auto: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ipv6_public_addr_prefix: Option<String>,

    // Peers
    #[serde(default)]
    pub peers: Vec<PeerConfig>,

    // Tab 2: Network & Routing
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(default)]
    pub proxy_networks: Vec<ProxyNetworkConfig>,
    #[serde(default)]
    pub enable_manual_routes: bool,
    #[serde(default)]
    pub routes: Vec<String>,
    #[serde(default)]
    pub exit_nodes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns: Option<DnsConfig>,

    // Tab 3: Transport & Runtime
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listeners: Option<Vec<String>>,
    #[serde(default)]
    pub mapped_listeners: Vec<String>,
    #[serde(default)]
    pub rpc_portal_whitelist: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socks5_proxy: Option<String>,
    #[serde(default)]
    pub stun_servers: Vec<String>,
    #[serde(default)]
    pub tcp_stun_servers: Vec<String>,
    #[serde(default)]
    pub stun_servers_v6: Vec<String>,
    /// Linux-only network namespace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub netns: Option<String>,
    #[serde(default)]
    pub flags: NetworkFlags,

    // Tab 4: Port Forwards, WireGuard VPN Portal & ACL
    #[serde(default)]
    pub port_forwards: Vec<PortForwardConfig>,
    #[serde(default)]
    pub vpn_portal: VpnPortalConfig,
    #[serde(default)]
    pub acl: AclConfig,
    #[serde(default)]
    pub tcp_whitelist: Vec<String>,
    #[serde(default)]
    pub udp_whitelist: Vec<String>,

    /// Preserves raw TOML source for lossless `merge_toml` and `${ENV}` read-only inspection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_toml_source: Option<String>,
}

fn default_disabled_dhcp() -> DhcpMode {
    DhcpMode::Disabled
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self::new_blank("")
    }
}

impl NetworkConfig {
    /// Creates an unsaved blank draft (Draft-before-Save; never auto-persists `"easytier"`).
    pub fn new_blank(network_name: impl Into<String>) -> Self {
        let name = network_name.into();
        let inst = if name.trim().is_empty() {
            "new-network".to_string()
        } else {
            name.clone()
        };
        Self {
            instance_id: Uuid::new_v4(),
            instance_name: inst,
            display_name: None,
            pinned: false,
            config_source: ConfigSource::User,
            permission: ConfigPermission::Writable,
            network_name: name,
            network_secret: Some(String::new()),
            auth_mode: AuthMode::SharedSecret,
            secure_mode: SecureModeConfig::default(),
            credential_file: None,
            managed_credentials: Vec::new(),
            dhcp: DhcpMode::Enabled,
            dhcp_ipv4_cidr: None,
            ipv4: None,
            dhcpv6: DhcpMode::Disabled,
            dhcp_ipv6_cidr: None,
            ipv6: None,
            ipv6_public_addr_provider: false,
            ipv6_public_addr_auto: false,
            ipv6_public_addr_prefix: None,
            peers: vec![PeerConfig::new("tcp://public.easytier.cn:11010")],
            hostname: None,
            proxy_networks: Vec::new(),
            enable_manual_routes: false,
            routes: Vec::new(),
            exit_nodes: Vec::new(),
            dns: None,
            listeners: Some(vec![
                "tcp://0.0.0.0:11010".to_string(),
                "udp://0.0.0.0:11010".to_string(),
                "wg://0.0.0.0:11011".to_string(),
            ]),
            mapped_listeners: Vec::new(),
            rpc_portal_whitelist: Vec::new(),
            socks5_proxy: None,
            stun_servers: Vec::new(),
            tcp_stun_servers: Vec::new(),
            stun_servers_v6: Vec::new(),
            netns: None,
            flags: NetworkFlags::default(),
            port_forwards: Vec::new(),
            vpn_portal: VpnPortalConfig::default(),
            acl: AclConfig::default(),
            tcp_whitelist: Vec::new(),
            udp_whitelist: Vec::new(),
            raw_toml_source: None,
        }
    }

    /// Creates a new configuration for joining via a temporary credential.
    pub fn new_temp_credential(
        network_name: impl Into<String>,
        credential_secret: impl Into<String>,
        peer_uris: Vec<String>,
    ) -> Self {
        let mut cfg = Self::new_blank(network_name);
        cfg.auth_mode = AuthMode::TempCredential;
        cfg.network_secret = None;
        cfg.secure_mode = SecureModeConfig {
            enabled: true,
            local_private_key: Some(credential_secret.into()),
            local_public_key: None,
        };
        if !peer_uris.is_empty() {
            cfg.peers = peer_uris.into_iter().map(PeerConfig::new).collect();
        }
        cfg
    }

    /// Clones this configuration as a brand-new writable local copy (e.g. from `${ENV}` RO).
    pub fn duplicate_as_writable(&self, suffix: &str) -> Self {
        let mut cloned = self.clone();
        cloned.instance_id = Uuid::new_v4();
        let base_label = self.label().to_string();
        cloned.display_name = Some(format!("{base_label}{suffix}"));
        cloned.instance_name = format!("{}-copy", self.instance_name);
        cloned.permission = ConfigPermission::Writable;
        cloned.config_source = ConfigSource::User;
        cloned.raw_toml_source = None;
        cloned
    }

    /// Human-visible display label.
    pub fn label(&self) -> &str {
        if let Some(ref d) = self.display_name
            && !d.trim().is_empty()
        {
            return d.as_str();
        }
        if !self.instance_name.trim().is_empty() {
            return self.instance_name.as_str();
        }
        if !self.network_name.trim().is_empty() {
            return self.network_name.as_str();
        }
        "untitled-network"
    }

    /// Whether this profile uses an active high-impact service that warrants switch confirmation
    /// on Single-TUN platforms (iOS / HarmonyOS).
    pub fn has_high_impact_services(&self) -> bool {
        self.flags.enable_exit_node
            || !self.exit_nodes.is_empty()
            || self.vpn_portal.enabled
            || !self.port_forwards.is_empty()
            || !self.proxy_networks.is_empty()
    }

    /// Returns a copy stripped of device-local identifiers (`hostname`, static `ipv4`/`ipv6`),
    /// resetting DHCP to enabled so recipients avoid IP collisions.
    pub fn stripped_for_sharing(&self) -> Self {
        let mut out = self.clone();
        out.hostname = None;
        out.ipv4 = None;
        out.ipv6 = None;
        out.dhcp = DhcpMode::Enabled;
        out.raw_toml_source = None;
        out
    }

    /// Applies iOS 50MB NetworkExtension memory-conscious defaults when needed.
    ///
    /// Preserves explicit user-space `smoltcp` settings whenever `no_tun` (`!enable_tun`),
    /// `port_forwards`, or `socks5_proxy` are configured.
    pub fn apply_ios_low_memory_defaults(&mut self) {
        self.flags.multi_thread_count = 1;
        if self.flags.enable_tun && self.port_forwards.is_empty() && self.socks5_proxy.is_none() {
            self.flags.use_smoltcp = false;
        }
        self.flags.data_compress_algo = CompressionAlgo::None;
    }

    /// Validates all EasyTier `v2.7.2` invariants plus platform-specific restrictions.
    pub fn validate(&self, os_hint: TargetOsHint) -> ValidationReport {
        let mut issues = Vec::new();

        if self.network_name.trim().is_empty() {
            issues.push(ValidationIssue::error(
                "network_name",
                "Network name cannot be empty",
                "网络名称不能为空",
            ));
        }

        if let Some(ref h) = self.hostname
            && h.chars().count() > 32
        {
            issues.push(ValidationIssue::warning(
                "hostname",
                "Hostname exceeds 32 characters and will be truncated by EasyTier core",
                "主机名超过 32 个字符，内核将自动截断",
            ));
        }

        if self.auth_mode == AuthMode::TempCredential
            && self
                .secure_mode
                .local_private_key
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            issues.push(ValidationIssue::error(
                "secure_mode.local_private_key",
                "Temporary credential mode requires a credential secret key",
                "临时凭证模式必须填写凭证密钥",
            ));
        }

        if !self.dhcp.is_enabled() {
            match self.ipv4.as_deref().map(str::trim) {
                Some(ip) if !ip.is_empty() => {
                    if parse_ipv4_inet(ip).is_err() {
                        issues.push(ValidationIssue::error(
                            "ipv4",
                            format!("Invalid static IPv4 CIDR: {ip}"),
                            format!("静态虚拟 IPv4 格式无效：{ip}"),
                        ));
                    }
                }
                _ => issues.push(ValidationIssue::warning(
                    "ipv4",
                    "DHCP is disabled and no static IPv4 is assigned (relay/no-IP mode)",
                    "已关闭 DHCP 且未填写静态 IPv4，节点将不分配虚拟 IP",
                )),
            }
        } else {
            if let DhcpMode::BootstrapCidr(ref cidr) = self.dhcp
                && !cidr.trim().is_empty()
                && cidr.parse::<Ipv4Net>().is_err()
            {
                issues.push(ValidationIssue::error(
                    "dhcp",
                    format!("Invalid DHCP bootstrap IPv4 CIDR: {cidr}"),
                    format!("DHCP 引导网段格式无效：{cidr}"),
                ));
            }
            if let Some(ref cidr) = self.dhcp_ipv4_cidr
                && !cidr.trim().is_empty()
                && cidr.parse::<Ipv4Net>().is_err()
            {
                issues.push(ValidationIssue::error(
                    "dhcp_ipv4_cidr",
                    format!("Invalid DHCP IPv4 CIDR: {cidr}"),
                    format!("DHCP IPv4 引导网段格式无效：{cidr}"),
                ));
            }
        }

        if self.flags.enable_ipv6 {
            if let Some(ref v6) = self.ipv6
                && !v6.trim().is_empty()
                && v6.parse::<Ipv6Net>().is_err()
            {
                issues.push(ValidationIssue::error(
                    "ipv6",
                    format!("Invalid static IPv6 CIDR: {v6}"),
                    format!("静态虚拟 IPv6 格式无效：{v6}"),
                ));
            }
            if let DhcpMode::BootstrapCidr(ref cidr) = self.dhcpv6
                && !cidr.trim().is_empty()
                && cidr.parse::<Ipv6Net>().is_err()
            {
                issues.push(ValidationIssue::error(
                    "dhcpv6",
                    format!("Invalid DHCPv6 bootstrap CIDR: {cidr}"),
                    format!("DHCPv6 引导网段格式无效：{cidr}"),
                ));
            }
            if let Some(ref cidr) = self.dhcp_ipv6_cidr
                && !cidr.trim().is_empty()
                && cidr.parse::<Ipv6Net>().is_err()
            {
                issues.push(ValidationIssue::error(
                    "dhcp_ipv6_cidr",
                    format!("Invalid DHCPv6 CIDR: {cidr}"),
                    format!("DHCPv6 引导网段格式无效：{cidr}"),
                ));
            }
        }

        if !(400..=1380).contains(&self.flags.mtu) {
            issues.push(ValidationIssue::error(
                "flags.mtu",
                format!("MTU must be between 400 and 1380 (got {})", self.flags.mtu),
                format!("MTU 必须在 400 至 1380 之间（当前 {}）", self.flags.mtu),
            ));
        }

        const ALLOWED_SCHEMES: &[&str] = &[
            "tcp", "udp", "wg", "ws", "wss", "quic", "faketcp", "derp", "http", "https", "txt",
            "srv", "ring",
        ];

        for (idx, peer) in self.peers.iter().enumerate() {
            let trimmed = peer.uri.trim();
            match Url::parse(trimmed) {
                Ok(parsed) => {
                    let scheme = parsed.scheme();
                    if !ALLOWED_SCHEMES.contains(&scheme) {
                        issues.push(ValidationIssue::error(
                            format!("peers[{idx}]"),
                            format!("Unsupported peer URI scheme: {scheme}"),
                            format!("不支持的初始节点协议：{scheme}"),
                        ));
                    }
                    if os_hint.is_harmonyos() && scheme == "faketcp" {
                        issues.push(ValidationIssue::warning(
                            format!("peers[{idx}]"),
                            "HarmonyOS sandbox does not support faketcp peers",
                            "鸿蒙沙盒环境不支持 FakeTCP 协议节点",
                        ));
                    }
                }
                Err(_) => issues.push(ValidationIssue::error(
                    format!("peers[{idx}]"),
                    format!("Invalid peer URI: {trimmed}"),
                    format!("初始节点 URI 格式无效：{trimmed}"),
                )),
            }
        }

        for (idx, proxy) in self.proxy_networks.iter().enumerate() {
            match proxy.cidr.parse::<Ipv4Net>() {
                Ok(real) => {
                    if let Some(ref mapped_str) = proxy.mapped_cidr
                        && !mapped_str.trim().is_empty()
                    {
                        match mapped_str.parse::<Ipv4Net>() {
                            Ok(mapped) => {
                                if real.prefix_len() != mapped.prefix_len() {
                                    issues.push(ValidationIssue::error(
                                        format!("proxy_networks[{idx}].mapped_cidr"),
                                        format!(
                                            "Mapped CIDR prefix /{} must match real CIDR /{}",
                                            mapped.prefix_len(),
                                            real.prefix_len()
                                        ),
                                        format!(
                                            "映射网段掩码 /{} 必须与原始网段 /{} 一致",
                                            mapped.prefix_len(),
                                            real.prefix_len()
                                        ),
                                    ));
                                }
                            }
                            Err(_) => issues.push(ValidationIssue::error(
                                format!("proxy_networks[{idx}].mapped_cidr"),
                                format!("Invalid mapped CIDR: {mapped_str}"),
                                format!("映射网段 CIDR 格式无效：{mapped_str}"),
                            )),
                        }
                    }
                }
                Err(_) => issues.push(ValidationIssue::error(
                    format!("proxy_networks[{idx}].cidr"),
                    format!("Invalid proxy CIDR: {}", proxy.cidr),
                    format!("子网代理 CIDR 格式无效：{}", proxy.cidr),
                )),
            }
        }

        for (idx, r) in self.routes.iter().enumerate() {
            if r.parse::<Ipv4Net>().is_err() {
                issues.push(ValidationIssue::error(
                    format!("routes[{idx}]"),
                    format!("Invalid manual route CIDR: {r}"),
                    format!("手动路由 CIDR 格式无效：{r}"),
                ));
            }
        }

        for (idx, exit) in self.exit_nodes.iter().enumerate() {
            if exit.parse::<IpAddr>().is_err() {
                issues.push(ValidationIssue::error(
                    format!("exit_nodes[{idx}]"),
                    format!("Invalid exit node IP: {exit}"),
                    format!("出口节点 IP 格式无效：{exit}"),
                ));
            }
        }

        for (idx, cidr) in self.rpc_portal_whitelist.iter().enumerate() {
            if cidr.parse::<Ipv4Net>().is_err() && cidr.parse::<Ipv6Net>().is_err() {
                issues.push(ValidationIssue::error(
                    format!("rpc_portal_whitelist[{idx}]"),
                    format!("Invalid RPC whitelist CIDR: {cidr}"),
                    format!("RPC 放行网段格式无效：{cidr}"),
                ));
            }
        }

        if let Some(ref socks) = self.socks5_proxy
            && !socks.trim().is_empty()
            && Url::parse(socks).is_err()
        {
            issues.push(ValidationIssue::error(
                "socks5_proxy",
                format!("Invalid SOCKS5 proxy URL: {socks}"),
                format!("SOCKS5 代理地址无效：{socks}"),
            ));
        }

        if self.vpn_portal.enabled {
            if self
                .vpn_portal
                .wireguard_listen
                .parse::<std::net::SocketAddr>()
                .is_err()
            {
                issues.push(ValidationIssue::error(
                    "vpn_portal.wireguard_listen",
                    format!(
                        "Invalid WireGuard listen SocketAddr: {}",
                        self.vpn_portal.wireguard_listen
                    ),
                    format!(
                        "WireGuard 监听地址无效：{}",
                        self.vpn_portal.wireguard_listen
                    ),
                ));
            }
            if self.vpn_portal.clients.len() > MAX_VPN_PORTAL_CLIENTS {
                issues.push(ValidationIssue::error(
                    "vpn_portal.clients",
                    format!("WireGuard Portal supports at most {MAX_VPN_PORTAL_CLIENTS} clients"),
                    format!("WireGuard 入口最多支持 {MAX_VPN_PORTAL_CLIENTS} 台设备"),
                ));
            }
            let mut seen_ips = HashSet::new();
            for (idx, client) in self.vpn_portal.clients.iter().enumerate() {
                if client.name.trim().is_empty() {
                    issues.push(ValidationIssue::error(
                        format!("vpn_portal.clients[{idx}].name"),
                        "WireGuard client name cannot be empty",
                        "WireGuard 设备名不能为空",
                    ));
                }
                match parse_ipv4_inet(&client.virtual_ip) {
                    Ok((addr, _)) => {
                        if !seen_ips.insert(addr) {
                            issues.push(ValidationIssue::error(
                                format!("vpn_portal.clients[{idx}].virtual_ip"),
                                format!("Duplicate WireGuard client IP: {addr}"),
                                format!("WireGuard 客户端虚拟 IP 重复：{addr}"),
                            ));
                        }
                    }
                    Err(_) => issues.push(ValidationIssue::error(
                        format!("vpn_portal.clients[{idx}].virtual_ip"),
                        format!("Invalid WireGuard client IP: {}", client.virtual_ip),
                        format!("WireGuard 客户端虚拟 IP 无效：{}", client.virtual_ip),
                    )),
                }
            }
        }

        if !self.flags.enable_encryption {
            issues.push(ValidationIssue::warning(
                "flags.enable_encryption",
                "Traffic encryption is disabled — mesh packets are transmitted in plaintext",
                "流量加密已关闭，组网流量将以明文传输",
            ));
        }

        if self.enable_manual_routes && !self.routes.is_empty() {
            issues.push(ValidationIssue::warning(
                "routes",
                "Manual routes override automatic remote subnet proxy & WireGuard routes",
                "开启手动路由将禁用远端自动广播的子网代理与 WireGuard 路由",
            ));
        }

        ValidationReport { issues }
    }
}

pub fn parse_ipv4_inet(input: &str) -> Result<(Ipv4Addr, u8), String> {
    let trimmed = input.trim();
    if let Some((ip_part, len_part)) = trimmed.split_once('/') {
        let addr: Ipv4Addr = ip_part
            .parse()
            .map_err(|_| format!("invalid ipv4: {trimmed}"))?;
        let prefix: u8 = len_part
            .parse()
            .map_err(|_| format!("invalid prefix length: {trimmed}"))?;
        if prefix == 0 || prefix > 32 {
            return Err(format!("prefix length out of range 1..=32: {trimmed}"));
        }
        Ok((addr, prefix))
    } else {
        let addr: Ipv4Addr = trimmed
            .parse()
            .map_err(|_| format!("invalid ipv4: {trimmed}"))?;
        Ok((addr, 24))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub field: String,
    pub severity: ValidationSeverity,
    pub message_en: String,
    pub message_zh: String,
}

impl ValidationIssue {
    pub fn error(
        field: impl Into<String>,
        en: impl Into<String>,
        zh: impl Into<String>,
    ) -> Self {
        Self {
            field: field.into(),
            severity: ValidationSeverity::Error,
            message_en: en.into(),
            message_zh: zh.into(),
        }
    }

    pub fn warning(
        field: impl Into<String>,
        en: impl Into<String>,
        zh: impl Into<String>,
    ) -> Self {
        Self {
            field: field.into(),
            severity: ValidationSeverity::Warning,
            message_en: en.into(),
            message_zh: zh.into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Warning)
            .count()
    }

    pub fn is_valid(&self) -> bool {
        self.error_count() == 0
    }
}

/// Community shared public server entry for zero-friction onboarding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunityNode {
    pub name: String,
    pub uri: String,
    pub region: String,
    pub protocol: String,
    pub allows_relay: bool,
    pub version: String,
    pub load_percent: u8,
}

/// Built-in curated EasyTier community public nodes (restoring official v1 convenience).
pub fn community_shared_nodes() -> Vec<CommunityNode> {
    vec![
        CommunityNode {
            name: "EasyTier Official Public (CN)".to_string(),
            uri: "tcp://public.easytier.cn:11010".to_string(),
            region: "China Mainland".to_string(),
            protocol: "TCP".to_string(),
            allows_relay: true,
            version: "v2.7.2".to_string(),
            load_percent: 38,
        },
        CommunityNode {
            name: "EasyTier Public UDP (CN)".to_string(),
            uri: "udp://public.easytier.cn:11010".to_string(),
            region: "China Mainland".to_string(),
            protocol: "UDP".to_string(),
            allows_relay: true,
            version: "v2.7.2".to_string(),
            load_percent: 31,
        },
        CommunityNode {
            name: "EasyTier Public WSS (CN)".to_string(),
            uri: "wss://public.easytier.cn:11012".to_string(),
            region: "China Mainland".to_string(),
            protocol: "WSS".to_string(),
            allows_relay: true,
            version: "v2.7.2".to_string(),
            load_percent: 24,
        },
        CommunityNode {
            name: "EasyTier Public (Hong Kong)".to_string(),
            uri: "tcp://hk.public.easytier.top:11010".to_string(),
            region: "Hong Kong".to_string(),
            protocol: "TCP".to_string(),
            allows_relay: true,
            version: "v2.7.2".to_string(),
            load_percent: 45,
        },
        CommunityNode {
            name: "EasyTier Public (Singapore)".to_string(),
            uri: "tcp://sg.public.easytier.top:11010".to_string(),
            region: "Singapore".to_string(),
            protocol: "TCP".to_string(),
            allows_relay: true,
            version: "v2.7.2".to_string(),
            load_percent: 29,
        },
        CommunityNode {
            name: "EasyTier Public (US West · STUN Only)".to_string(),
            uri: "tcp://us.public.easytier.top:11010".to_string(),
            region: "US West".to_string(),
            protocol: "TCP".to_string(),
            allows_relay: false,
            version: "v2.7.2".to_string(),
            load_percent: 18,
        },
    ]
}
