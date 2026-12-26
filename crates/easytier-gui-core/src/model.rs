//! Runtime telemetry models, 6-state + 4-health-substate machine, 27-variant humanized event
//! stream, unified log store, and cross-platform application settings.

use std::collections::VecDeque;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config::PortForwardConfig;

/// 4-state health sub-model while `ConnectionState::Connected`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HealthState {
    #[default]
    Healthy,
    /// Connected, but traffic is degraded (e.g. all peers relaying or high packet loss).
    Degraded { reason: String },
    /// Underlying tunnel/network bearer changed and soft-reconnect is in progress.
    Reconnecting,
    /// Heartbeat telemetry has not arrived within the freshness window (`>5s`).
    Stale { silent_secs: u64 },
}

/// Actionable error structure for `ConnectionState::Error`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredError {
    pub code: String,
    pub message_en: String,
    pub message_zh: String,
    pub recovery_hint: Option<String>,
}

impl StructuredError {
    pub fn new(
        code: impl Into<String>,
        en: impl Into<String>,
        zh: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_en: en.into(),
            message_zh: zh.into(),
            recovery_hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.recovery_hint = Some(hint.into());
        self
    }
}

/// Unified 6-state runtime connection state machine.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ConnectionState {
    #[default]
    Disconnected,
    Authorizing,
    Connecting,
    Connected { health: HealthState },
    Disconnecting,
    Error(StructuredError),
}

impl ConnectionState {
    pub fn is_connected(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Authorizing | Self::Connecting | Self::Disconnecting
        )
    }

    pub fn is_active_or_transitioning(&self) -> bool {
        !matches!(self, Self::Disconnected | Self::Error(_))
    }

    pub fn label(&self, lang: Language) -> String {
        match (self, lang) {
            (Self::Disconnected, Language::ZhCn) => "未连接".into(),
            (Self::Disconnected, Language::EnUs) => "Disconnected".into(),
            (Self::Authorizing, Language::ZhCn) => "授权中…".into(),
            (Self::Authorizing, Language::EnUs) => "Authorizing…".into(),
            (Self::Connecting, Language::ZhCn) => "连接中…".into(),
            (Self::Connecting, Language::EnUs) => "Connecting…".into(),
            (Self::Connected { health: HealthState::Healthy }, Language::ZhCn) => "已连接".into(),
            (Self::Connected { health: HealthState::Healthy }, Language::EnUs) => "Connected".into(),
            (Self::Connected { health: HealthState::Degraded { .. } }, Language::ZhCn) => "已连接 (降级)".into(),
            (Self::Connected { health: HealthState::Degraded { .. } }, Language::EnUs) => "Degraded".into(),
            (Self::Connected { health: HealthState::Reconnecting }, Language::ZhCn) => "重连中…".into(),
            (Self::Connected { health: HealthState::Reconnecting }, Language::EnUs) => "Reconnecting…".into(),
            (Self::Connected { health: HealthState::Stale { .. } }, Language::ZhCn) => "心跳延迟".into(),
            (Self::Connected { health: HealthState::Stale { .. } }, Language::EnUs) => "Stale".into(),
            (Self::Disconnecting, Language::ZhCn) => "断开中…".into(),
            (Self::Disconnecting, Language::EnUs) => "Disconnecting…".into(),
            (Self::Error(_), Language::ZhCn) => "连接异常".into(),
            (Self::Error(_), Language::EnUs) => "Error".into(),
        }
    }
}

/// 10-state EasyTier `common.proto::NatType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NatType {
    #[default]
    Unknown,
    OpenInternet,
    NoPat,
    FullCone,
    Restricted,
    PortRestricted,
    Symmetric,
    SymUdpFirewall,
    SymmetricEasyInc,
    SymmetricEasyDec,
}

impl NatType {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::OpenInternet => "Open Internet",
            Self::NoPat => "No PAT",
            Self::FullCone => "Full Cone",
            Self::Restricted => "Restricted",
            Self::PortRestricted => "Port Restricted",
            Self::Symmetric => "Symmetric",
            Self::SymUdpFirewall => "Sym UDP Firewall",
            Self::SymmetricEasyInc => "Symmetric (Easy Inc)",
            Self::SymmetricEasyDec => "Symmetric (Easy Dec)",
        }
    }

    pub fn from_proto_i32(v: i32) -> Self {
        match v {
            1 => Self::OpenInternet,
            2 => Self::NoPat,
            3 => Self::FullCone,
            4 => Self::Restricted,
            5 => Self::PortRestricted,
            6 => Self::Symmetric,
            7 => Self::SymUdpFirewall,
            8 => Self::SymmetricEasyInc,
            9 => Self::SymmetricEasyDec,
            _ => Self::Unknown,
        }
    }
}

/// Local node telemetry snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeInfo {
    pub peer_id: u32,
    pub virtual_ipv4: Option<String>,
    pub virtual_ipv6: Option<String>,
    pub public_ipv6: Option<String>,
    pub hostname: String,
    pub version: String,
    pub dev_name: String,
    pub mtu: u32,
    pub udp_nat: NatType,
    pub tcp_nat: NatType,
    pub public_ips: Vec<String>,
    pub stun_min_port: u32,
    pub stun_max_port: u32,
    pub listeners: Vec<String>,
    pub encryption_label: String,
    pub compression_label: String,
    pub secure_mode: bool,
}

/// Single throughput data point for `nsh_base::plot`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrafficSample {
    pub timestamp_ms: i64,
    pub rx_bps: u64,
    pub tx_bps: u64,
}

/// Fixed-capacity ring buffer (`120` samples default = 2 minutes at 1 Hz).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrafficRingBuffer {
    capacity: usize,
    samples: VecDeque<TrafficSample>,
}

impl Default for TrafficRingBuffer {
    fn default() -> Self {
        Self::new(120)
    }
}

impl TrafficRingBuffer {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(8);
        Self {
            capacity: cap,
            samples: VecDeque::with_capacity(cap),
        }
    }

    pub fn push(&mut self, sample: TrafficSample) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn latest(&self) -> Option<TrafficSample> {
        self.samples.back().copied()
    }

    pub fn samples(&self) -> Vec<TrafficSample> {
        self.samples.iter().copied().collect()
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// FEC telemetry per tunnel connection (`PeerConnFecStats`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerConnFecStats {
    pub active: bool,
    pub tx_sources: u64,
    pub tx_repairs: u64,
    pub rx_sources: u64,
    pub rx_repairs: u64,
    pub recovered: u64,
    pub duplicates: u64,
    pub invalid_packets: u64,
}

/// Underlying transport connection details (`PeerConnInfo`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PeerConnInfo {
    pub conn_id: String,
    pub protocol: String,
    pub local_addr: String,
    pub remote_addr: String,
    pub resolved_remote_addr: Option<String>,
    pub is_client: bool,
    pub latency_ms: f64,
    pub loss_rate: f32,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub secure_auth_label: String,
    pub fec: Option<PeerConnFecStats>,
}

/// Routing path classification for a peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RouteKind {
    Local,
    #[default]
    P2p,
    Relay { hops: u32 },
    Server,
    Overlay { owner_peer_id: u32 },
}

/// Unified Peer + Route row (`PeerRoutePair`), preserving latency for BOTH P2P & Relay nodes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PeerRoutePair {
    pub peer_id: u32,
    pub inst_id: String,
    pub hostname: String,
    pub virtual_ipv4: Option<String>,
    pub virtual_ipv6: Option<String>,
    pub route_kind: RouteKind,
    pub cost: i32,
    pub protocol: String,
    /// Path latency in ms — populated for BOTH P2P direct peers and Relay peers!
    pub path_latency_ms: f64,
    pub loss_rate: f32,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub nat_type: NatType,
    pub version: String,
    pub is_credential_peer: bool,
    pub next_hop_peer_id: Option<u32>,
    pub latency_first_alt_hop: Option<u32>,
    pub latency_first_alt_latency_ms: Option<f64>,
    pub proxy_cidrs: Vec<String>,
    pub conns: Vec<PeerConnInfo>,
}

/// OS TUN installation status for advertised/accepted subnet proxy routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OsTunRouteStatus {
    #[default]
    Active,
    ManualOverride,
    SkippedConflict,
}

/// Subnet proxy route row for the dedicated Subnet Routes tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubnetRouteEntry {
    pub cidr: String,
    pub mapped_cidr: Option<String>,
    pub is_local_advertised: bool,
    pub is_exit_node: bool,
    pub source_hostname: String,
    pub source_virtual_ip: Option<String>,
    pub hops: u32,
    pub path_latency_ms: f64,
    pub tun_status: OsTunRouteStatus,
    pub status_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorStatus {
    Connected,
    #[default]
    Connecting,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorInfo {
    pub uri: String,
    pub status: ConnectorStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VpnPortalClientState {
    #[default]
    Offline,
    Connecting,
    Online,
    Error,
}

/// WireGuard VPN Portal client runtime info — includes live `endpoint`, `tunnel_ip`, `peer_id`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpnPortalClientInfo {
    pub name: String,
    pub virtual_ip: String,
    pub groups: Vec<String>,
    pub state: VpnPortalClientState,
    pub peer_id: Option<u32>,
    pub endpoint: Option<String>,
    pub tunnel_ip: Option<String>,
    pub client_config: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpnPortalInfo {
    pub vpn_type: String,
    pub listener: Option<String>,
    pub clients: Vec<VpnPortalClientInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TcpProxyTransport {
    #[default]
    Tcp,
    Kcp,
    Quic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TcpProxyState {
    #[default]
    Unknown,
    SynReceived,
    ConnectingDst,
    Connected,
    Closed,
    ClosingSrc,
    ClosingDst,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TcpProxyEntry {
    pub src: String,
    pub dst: String,
    pub transport: TcpProxyTransport,
    pub state: TcpProxyState,
    pub start_time_secs: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclRuleStat {
    pub rule_name: String,
    pub chain_name: String,
    pub action: String,
    pub packet_count: u64,
    pub byte_count: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclStats {
    pub rules: Vec<AclRuleStat>,
    pub total_allowed_packets: u64,
    pub total_dropped_packets: u64,
    pub active_conntrack_entries: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventSeverity {
    Success,
    #[default]
    Info,
    Warn,
    Error,
}

/// All 27 `v2.7.2` `GlobalCtxEvent` variants (`easytier/src/common/global_ctx.rs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    TunDeviceReady { dev_name: String },
    TunDeviceError { message: String },
    PeerAdded { peer_id: u32 },
    PeerRemoved { peer_id: u32 },
    PeerConnAdded { peer_id: u32, protocol: String, remote_addr: String },
    PeerConnRemoved { peer_id: u32, protocol: String, remote_addr: String },
    ListenerAdded { uri: String },
    ListenerAddFailed { uri: String, error: String },
    ListenerAcceptFailed { uri: String, error: String },
    ConnectionAccepted { local_url: String, remote_url: String },
    ConnectionError { local_url: String, remote_url: String, error: String },
    ListenerPortMappingEstablished { local_listener: String, mapped_listener: String, backend: String },
    Connecting { uri: String },
    ConnectError { dst: String, ip_version: String, error: String },
    VpnPortalStarted { portal: String },
    VpnPortalClientConnected { portal: String, client_ip: String },
    VpnPortalClientDisconnected { portal: String, client_ip: String },
    DhcpIpv4Changed { old: Option<String>, new: Option<String> },
    DhcpIpv6Changed { old: Option<String>, new: Option<String> },
    DhcpIpv4Conflicted { addr: Option<String> },
    DhcpIpv6Conflicted { addr: Option<String> },
    PublicIpv6Changed { old: Option<String>, new: Option<String> },
    PublicIpv6RoutesUpdated { added: Vec<String>, removed: Vec<String> },
    PortForwardAdded { rule: PortForwardConfig },
    ConfigPatched { summary: String },
    ProxyCidrsUpdated { added: Vec<String>, removed: Vec<String> },
    UdpBroadcastRelayStartResult { capture_backend: Option<String>, error: Option<String> },
}

impl EventKind {
    pub fn severity(&self) -> EventSeverity {
        match self {
            Self::TunDeviceReady { .. }
            | Self::PeerAdded { .. }
            | Self::PeerConnAdded { .. }
            | Self::ListenerAdded { .. }
            | Self::ListenerPortMappingEstablished { .. }
            | Self::VpnPortalStarted { .. }
            | Self::VpnPortalClientConnected { .. }
            | Self::DhcpIpv4Changed { new: Some(_), .. }
            | Self::DhcpIpv6Changed { new: Some(_), .. } => EventSeverity::Success,

            Self::TunDeviceError { .. }
            | Self::ListenerAddFailed { .. }
            | Self::ListenerAcceptFailed { .. }
            | Self::ConnectionError { .. }
            | Self::ConnectError { .. }
            | Self::DhcpIpv4Conflicted { .. }
            | Self::DhcpIpv6Conflicted { .. } => EventSeverity::Error,

            Self::PeerRemoved { .. }
            | Self::PeerConnRemoved { .. }
            | Self::VpnPortalClientDisconnected { .. } => EventSeverity::Warn,

            Self::UdpBroadcastRelayStartResult { error: Some(_), .. } => EventSeverity::Warn,

            _ => EventSeverity::Info,
        }
    }

    pub fn humanize(&self, lang: Language) -> String {
        match (self, lang) {
            (Self::TunDeviceReady { dev_name }, Language::ZhCn) => format!("虚拟网卡 {dev_name} 已就绪"),
            (Self::TunDeviceReady { dev_name }, Language::EnUs) => format!("TUN device {dev_name} ready"),
            (Self::TunDeviceError { message }, Language::ZhCn) => format!("虚拟网卡异常：{message}"),
            (Self::TunDeviceError { message }, Language::EnUs) => format!("TUN device error: {message}"),
            (Self::PeerAdded { peer_id }, Language::ZhCn) => format!("发现新节点 #{peer_id}"),
            (Self::PeerAdded { peer_id }, Language::EnUs) => format!("Peer #{peer_id} added"),
            (Self::PeerRemoved { peer_id }, Language::ZhCn) => format!("节点 #{peer_id} 已离线"),
            (Self::PeerRemoved { peer_id }, Language::EnUs) => format!("Peer #{peer_id} removed"),
            (Self::PeerConnAdded { peer_id, protocol, remote_addr }, Language::ZhCn) => {
                format!("与节点 #{peer_id} 建立 {protocol} 隧道 ({remote_addr})")
            }
            (Self::PeerConnAdded { peer_id, protocol, remote_addr }, Language::EnUs) => {
                format!("Tunnel {protocol} established to peer #{peer_id} ({remote_addr})")
            }
            (Self::PeerConnRemoved { peer_id, protocol, remote_addr }, Language::ZhCn) => {
                format!("与节点 #{peer_id} 的 {protocol} 隧道已断开 ({remote_addr})")
            }
            (Self::PeerConnRemoved { peer_id, protocol, remote_addr }, Language::EnUs) => {
                format!("Tunnel {protocol} closed for peer #{peer_id} ({remote_addr})")
            }
            (Self::ListenerAdded { uri }, Language::ZhCn) => format!("已启动监听：{uri}"),
            (Self::ListenerAdded { uri }, Language::EnUs) => format!("Listener started: {uri}"),
            (Self::ListenerAddFailed { uri, error }, Language::ZhCn) => format!("监听失败 {uri}：{error}"),
            (Self::ListenerAddFailed { uri, error }, Language::EnUs) => format!("Listener failed {uri}: {error}"),
            (Self::ListenerAcceptFailed { uri, error }, Language::ZhCn) => format!("监听接收连接失败 {uri}：{error}"),
            (Self::ListenerAcceptFailed { uri, error }, Language::EnUs) => format!("Listener accept failed {uri}: {error}"),
            (Self::ConnectionAccepted { local_url, remote_url }, Language::ZhCn) => {
                format!("已接受来自 {remote_url} 的连接 ({local_url})")
            }
            (Self::ConnectionAccepted { local_url, remote_url }, Language::EnUs) => {
                format!("Accepted connection from {remote_url} on {local_url}")
            }
            (Self::ConnectionError { remote_url, error, .. }, Language::ZhCn) => {
                format!("连接错误 {remote_url}：{error}")
            }
            (Self::ConnectionError { remote_url, error, .. }, Language::EnUs) => {
                format!("Connection error {remote_url}: {error}")
            }
            (
                Self::ListenerPortMappingEstablished {
                    local_listener,
                    mapped_listener,
                    backend,
                },
                Language::ZhCn,
            ) => format!("{backend} 端口映射成功：{local_listener} → {mapped_listener}"),
            (
                Self::ListenerPortMappingEstablished {
                    local_listener,
                    mapped_listener,
                    backend,
                },
                Language::EnUs,
            ) => format!("{backend} port mapping established: {local_listener} -> {mapped_listener}"),
            (Self::Connecting { uri }, Language::ZhCn) => format!("正在连接初始节点 {uri}"),
            (Self::Connecting { uri }, Language::EnUs) => format!("Connecting to peer {uri}"),
            (Self::ConnectError { dst, ip_version, error }, Language::ZhCn) => {
                format!("连接 {dst} ({ip_version}) 失败：{error}")
            }
            (Self::ConnectError { dst, ip_version, error }, Language::EnUs) => {
                format!("Connect failed to {dst} ({ip_version}): {error}")
            }
            (Self::VpnPortalStarted { portal }, Language::ZhCn) => format!("WireGuard VPN 入口已启动：{portal}"),
            (Self::VpnPortalStarted { portal }, Language::EnUs) => format!("WireGuard VPN portal started: {portal}"),
            (Self::VpnPortalClientConnected { client_ip, .. }, Language::ZhCn) => {
                format!("WireGuard 客户端已上线：{client_ip}")
            }
            (Self::VpnPortalClientConnected { client_ip, .. }, Language::EnUs) => {
                format!("WireGuard client connected: {client_ip}")
            }
            (Self::VpnPortalClientDisconnected { client_ip, .. }, Language::ZhCn) => {
                format!("WireGuard 客户端已离线：{client_ip}")
            }
            (Self::VpnPortalClientDisconnected { client_ip, .. }, Language::EnUs) => {
                format!("WireGuard client disconnected: {client_ip}")
            }
            (Self::DhcpIpv4Changed { new, .. }, Language::ZhCn) => {
                format!("DHCP IPv4 已分配：{}", new.as_deref().unwrap_or("无"))
            }
            (Self::DhcpIpv4Changed { new, .. }, Language::EnUs) => {
                format!("DHCP IPv4 assigned: {}", new.as_deref().unwrap_or("none"))
            }
            (Self::DhcpIpv6Changed { new, .. }, Language::ZhCn) => {
                format!("DHCP IPv6 已分配：{}", new.as_deref().unwrap_or("无"))
            }
            (Self::DhcpIpv6Changed { new, .. }, Language::EnUs) => {
                format!("DHCP IPv6 assigned: {}", new.as_deref().unwrap_or("none"))
            }
            (Self::DhcpIpv4Conflicted { addr }, Language::ZhCn) => {
                format!("检测到 IPv4 地址冲突：{}", addr.as_deref().unwrap_or("未知"))
            }
            (Self::DhcpIpv4Conflicted { addr }, Language::EnUs) => {
                format!("DHCP IPv4 conflict: {}", addr.as_deref().unwrap_or("unknown"))
            }
            (Self::DhcpIpv6Conflicted { addr }, Language::ZhCn) => {
                format!("检测到 IPv6 地址冲突：{}", addr.as_deref().unwrap_or("未知"))
            }
            (Self::DhcpIpv6Conflicted { addr }, Language::EnUs) => {
                format!("DHCP IPv6 conflict: {}", addr.as_deref().unwrap_or("unknown"))
            }
            (Self::PublicIpv6Changed { new, .. }, Language::ZhCn) => {
                format!("公网 IPv6 更新：{}", new.as_deref().unwrap_or("无"))
            }
            (Self::PublicIpv6Changed { new, .. }, Language::EnUs) => {
                format!("Public IPv6 updated: {}", new.as_deref().unwrap_or("none"))
            }
            (Self::PublicIpv6RoutesUpdated { added, removed }, Language::ZhCn) => {
                format!("公网 IPv6 路由变更：+{} / -{}", added.len(), removed.len())
            }
            (Self::PublicIpv6RoutesUpdated { added, removed }, Language::EnUs) => {
                format!("Public IPv6 routes updated: +{} / -{}", added.len(), removed.len())
            }
            (Self::PortForwardAdded { rule }, Language::ZhCn) => {
                format!(
                    "已添加端口转发 {} {}:{} → {}:{}",
                    rule.proto.as_str(),
                    rule.bind_ip,
                    rule.bind_port,
                    rule.dst_ip,
                    rule.dst_port
                )
            }
            (Self::PortForwardAdded { rule }, Language::EnUs) => {
                format!(
                    "Port forward added {} {}:{} -> {}:{}",
                    rule.proto.as_str(),
                    rule.bind_ip,
                    rule.bind_port,
                    rule.dst_ip,
                    rule.dst_port
                )
            }
            (Self::ConfigPatched { summary }, Language::ZhCn) => format!("运行态配置已热更新：{summary}"),
            (Self::ConfigPatched { summary }, Language::EnUs) => format!("Runtime config patched: {summary}"),
            (Self::ProxyCidrsUpdated { added, removed }, Language::ZhCn) => {
                format!("子网代理路由更新：+{} / -{}", added.len(), removed.len())
            }
            (Self::ProxyCidrsUpdated { added, removed }, Language::EnUs) => {
                format!("Subnet proxy CIDRs updated: +{} / -{}", added.len(), removed.len())
            }
            (Self::UdpBroadcastRelayStartResult { capture_backend, error }, Language::ZhCn) => {
                if let Some(err) = error {
                    format!("UDP 广播中继启动失败：{err}")
                } else {
                    format!(
                        "UDP 广播中继已启动 ({})",
                        capture_backend.as_deref().unwrap_or("default")
                    )
                }
            }
            (Self::UdpBroadcastRelayStartResult { capture_backend, error }, Language::EnUs) => {
                if let Some(err) = error {
                    format!("UDP broadcast relay failed: {err}")
                } else {
                    format!(
                        "UDP broadcast relay active ({})",
                        capture_backend.as_deref().unwrap_or("default")
                    )
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventLogEntry {
    pub id: u64,
    pub timestamp: DateTime<Utc>,
    pub instance_id: Uuid,
    pub kind: EventKind,
    pub raw_json: String,
}

impl EventLogEntry {
    pub fn new(id: u64, instance_id: Uuid, kind: EventKind) -> Self {
        let raw_json = serde_json::to_string_pretty(&kind).unwrap_or_else(|_| "{}".to_string());
        Self {
            id,
            timestamp: Utc::now(),
            instance_id,
            kind,
            raw_json,
        }
    }
}

/// Complete telemetry snapshot returned by `EngineDriver::collect_info` for one instance.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RunningInstanceInfo {
    pub instance_id: Uuid,
    pub state: ConnectionState,
    pub uptime_secs: u64,
    pub last_heartbeat_ms: i64,
    pub node_info: NodeInfo,
    pub peers: Vec<PeerRoutePair>,
    pub subnet_routes: Vec<SubnetRouteEntry>,
    pub connectors: Vec<ConnectorInfo>,
    pub mapped_listeners: Vec<String>,
    pub vpn_portal: Option<VpnPortalInfo>,
    pub tcp_proxies: Vec<TcpProxyEntry>,
    pub acl_stats: AclStats,
    pub events: Vec<EventLogEntry>,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub effective_toml: String,
}

/// Log severity levels — explicitly includes `Error` (fixing official GUI omission).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Off,
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    pub const ALL_ACTIVE: &'static [Self] = &[
        Self::Error,
        Self::Warn,
        Self::Info,
        Self::Debug,
        Self::Trace,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
            Self::Trace => "TRACE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogSource {
    #[default]
    Core,
    Tunnel,
    App,
}

impl LogSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Core => "Core",
            Self::Tunnel => "Tunnel",
            Self::App => "App",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: u64,
    pub timestamp: DateTime<Utc>,
    pub level: LogLevel,
    pub source: LogSource,
    pub instance_id: Option<Uuid>,
    pub message: String,
}

/// Unified bounded log ring buffer aggregating Core + Tunnel/Extension + App logs.
#[derive(Debug, Clone)]
pub struct LogStore {
    max_entries: usize,
    next_id: u64,
    entries: VecDeque<LogEntry>,
}

impl Default for LogStore {
    fn default() -> Self {
        Self::new(5000)
    }
}

impl LogStore {
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(100),
            next_id: 1,
            entries: VecDeque::new(),
        }
    }

    /// Creates an iOS 50MB-safe bounded log store (`2000` lines).
    pub fn new_low_memory() -> Self {
        Self::new(2000)
    }

    pub fn push(
        &mut self,
        level: LogLevel,
        source: LogSource,
        instance_id: Option<Uuid>,
        message: impl Into<String>,
    ) -> LogEntry {
        let entry = LogEntry {
            id: self.next_id,
            timestamp: Utc::now(),
            level,
            source,
            instance_id,
            message: message.into(),
        };
        self.next_id += 1;
        if self.entries.len() >= self.max_entries {
            self.entries.pop_front();
        }
        self.entries.push_back(entry.clone());
        entry
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn count_by_level(&self, level: LogLevel) -> usize {
        self.entries.iter().filter(|e| e.level == level).count()
    }

    pub fn has_errors(&self) -> bool {
        self.entries.iter().any(|e| e.level == LogLevel::Error)
    }

    pub fn filter(
        &self,
        keyword: &str,
        levels: &[LogLevel],
        source: Option<LogSource>,
        instance_id: Option<Uuid>,
    ) -> Vec<LogEntry> {
        let kw = keyword.trim().to_ascii_lowercase();
        self.entries
            .iter()
            .filter(|e| levels.is_empty() || levels.contains(&e.level))
            .filter(|e| source.is_none() || source == Some(e.source))
            .filter(|e| instance_id.is_none() || e.instance_id == instance_id || e.instance_id.is_none())
            .filter(|e| kw.is_empty() || e.message.to_ascii_lowercase().contains(&kw))
            .cloned()
            .collect()
    }

    /// Exports a sanitized diagnostic bundle (redacting secrets & public IPs).
    pub fn export_sanitized_bundle(
        &self,
        effective_redacted_toml: &str,
        routes_summary: &[SubnetRouteEntry],
    ) -> String {
        let mut out = String::new();
        out.push_str("=== EasyTier GUI Diagnostic Bundle (Sanitized) ===\n");
        out.push_str(&format!(
            "Generated: {}\nEasyTier Compat: v{}\n\n",
            Utc::now().to_rfc3339(),
            crate::EASYTIER_COMPAT_VERSION
        ));
        out.push_str("--- Effective Config (Redacted) ---\n");
        out.push_str(effective_redacted_toml);
        out.push_str("\n\n--- Active Subnet Routes ---\n");
        if routes_summary.is_empty() {
            out.push_str("(none)\n");
        } else {
            for r in routes_summary {
                out.push_str(&format!(
                    "- {} (mapped: {:?}) via {} hops={} latency={:.1}ms tun={:?}\n",
                    r.cidr, r.mapped_cidr, r.source_hostname, r.hops, r.path_latency_ms, r.tun_status
                ));
            }
        }
        out.push_str("\n--- Logs (Sanitized) ---\n");
        for e in &self.entries {
            out.push_str(&format!(
                "{} {:5} [{}] {}\n",
                e.timestamp.format("%Y-%m-%dT%H:%M:%S%.3fZ"),
                e.level.as_str(),
                e.source.as_str(),
                sanitize_log_line(&e.message)
            ));
        }
        out
    }
}

fn sanitize_log_line(line: &str) -> String {
    let mut sanitized = line.to_string();
    for key in ["network_secret=", "secret=", "private_key=", "token="] {
        if let Some(pos) = sanitized.find(key) {
            let start = pos + key.len();
            let end = sanitized[start..]
                .find(|c: char| c.is_whitespace() || c == ',' || c == '"' || c == '\'')
                .map(|i| start + i)
                .unwrap_or(sanitized.len());
            sanitized.replace_range(start..end, "<redacted>");
        }
    }
    sanitized
}

/// Application language preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    ZhCn,
    EnUs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DensityMode {
    Compact,
    #[default]
    Standard,
    Comfortable,
}

/// Desktop core execution mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineMode {
    #[default]
    Normal,
    Service,
    Remote,
}

/// Desktop close-window behavior (3 exact options aligned with `02-*` & `03-*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseBehavior {
    #[default]
    MinimizeToTray,
    MinimizeWhenActiveQuitWhenIdle,
    QuitImmediately,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitTunnelMode {
    #[default]
    AllApps,
    BypassSelected,
    OnlySelected,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitTunnelPolicy {
    pub mode: SplitTunnelMode,
    pub bundle_ids: Vec<String>,
}

/// Cross-platform application settings covering all 6 platforms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    // Appearance & Language
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub density: DensityMode,
    #[serde(default)]
    pub privacy_vault: bool,

    // Desktop Engine & Integration (Windows / macOS / Linux / HarmonyOS 2-in-1)
    #[serde(default)]
    pub engine_mode: EngineMode,
    #[serde(default = "default_rpc_portal")]
    pub rpc_portal: String,
    #[serde(default)]
    pub rpc_portal_whitelist: Vec<String>,
    #[serde(default)]
    pub remote_rpc_url: String,
    #[serde(default)]
    pub config_server_url: String,
    #[serde(default)]
    pub easytier_bin_path: Option<String>,
    #[serde(default)]
    pub launch_at_login: bool,
    #[serde(default)]
    pub close_behavior: CloseBehavior,
    #[serde(default)]
    pub start_minimized: bool,
    #[serde(default)]
    pub hide_dock_on_close: bool,
    #[serde(default = "default_log_level")]
    pub core_log_level: LogLevel,

    // Mobile / HarmonyOS / iOS Runtime
    #[serde(default = "default_true")]
    pub harmony_live_view: bool,
    #[serde(default = "default_live_view_interval")]
    pub harmony_live_view_interval_secs: u32,
    #[serde(default = "default_true")]
    pub harmony_network_watchdog: bool,
    #[serde(default)]
    pub split_tunnel: SplitTunnelPolicy,
    #[serde(default = "default_true")]
    pub ios_low_memory_mode: bool,
}

fn default_rpc_portal() -> String {
    "127.0.0.1:15888".to_string()
}

fn default_log_level() -> LogLevel {
    LogLevel::Info
}

fn default_true() -> bool {
    true
}

fn default_live_view_interval() -> u32 {
    5
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: Language::ZhCn,
            density: DensityMode::Standard,
            privacy_vault: false,
            engine_mode: EngineMode::Normal,
            rpc_portal: default_rpc_portal(),
            rpc_portal_whitelist: Vec::new(),
            remote_rpc_url: String::new(),
            config_server_url: String::new(),
            easytier_bin_path: None,
            launch_at_login: false,
            close_behavior: CloseBehavior::MinimizeToTray,
            start_minimized: false,
            hide_dock_on_close: false,
            core_log_level: LogLevel::Info,
            harmony_live_view: true,
            harmony_live_view_interval_secs: 5,
            harmony_network_watchdog: true,
            split_tunnel: SplitTunnelPolicy::default(),
            ios_low_memory_mode: true,
        }
    }
}
