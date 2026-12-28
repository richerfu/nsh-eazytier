//! Pure-Rust EasyTier `v2.7.2` domain, codec, diagnostic, storage, and engine core.
//!
//! Zero UI dependencies and zero unguarded OS-specific imports so it compiles cleanly on
//! Windows, macOS, Linux, Android, iOS, and HarmonyOS.

pub mod coexistence;
pub mod config;
#[cfg(feature = "embedded-easytier")]
pub mod embedded_driver;
pub mod engine;
pub mod ffi;
pub mod model;
pub mod probes;
pub mod share_codec;
pub mod storage;
pub mod toml_codec;

pub const EASYTIER_COMPAT_VERSION: &str = "2.7.2";
pub const MAX_VPN_PORTAL_CLIENTS: usize = 64;

pub use coexistence::{
    DEFAULT_COEXISTENCE_SOCKS5_PORT, DEFAULT_COEXISTENCE_SOCKS5_URI, collect_coexistence_cidrs,
    disable_vpn_coexistence_mode, enable_vpn_coexistence_mode, generate_clash_mihomo_snippet,
    generate_desktop_bypass_snippet, generate_sing_box_snippet, is_vpn_coexistence_mode,
    is_vpn_preempted_reason, parse_socks5_host_port,
};
pub use config::{
    AclAction, AclChain, AclChainType, AclConfig, AclGroupDeclaration, AclGroupInfo,
    AclIntentRule, AclProtocol, AclRule, AuthMode, CompressionAlgo, ConfigPermission,
    ConfigSource, DhcpMode, DnsConfig, DnsRecord, DnsRecordType, DnsZoneConfig,
    EncryptionAlgorithm, ManagedCredentialConfig, NetworkConfig, NetworkFlags, P2pMode,
    PeerConfig, PortForwardConfig, PortForwardProto, ProxyNetworkConfig, SecureModeConfig,
    TargetOsHint, ValidationIssue, ValidationReport, ValidationSeverity, VpnPortalClientConfig,
    VpnPortalConfig, parse_ipv4_inet,
};
#[cfg(feature = "embedded-easytier")]
pub use embedded_driver::EmbeddedEasyTierDriver;
pub use engine::{
    DriverCapabilities, EngineDriver, EngineDriverKind, EngineManager, MobileTunBridgeDriver,
    MobileTunCallbacks, MobileTunConfig, ProcessCliDriver, ServiceOp, ServiceStatus,
    SimulatedDriver, VpnPortalClientPatch, VpnPortalPatchAction,
};
pub use ffi::{
    easytier_gui_attach_tun_fd, easytier_gui_collect_info_json,
    easytier_gui_get_mobile_tun_config_json, easytier_gui_last_error,
    easytier_gui_register_socket_protector, easytier_gui_start_instance,
    easytier_gui_stop_instance, exported_ffi_symbol_table, global_attach_tun_fd,
    global_collect_info_json, global_get_mobile_tun_config_json, global_start_instance,
    global_stop_instance, install_socket_protector_fn,
};
pub use model::{
    AclRuleStat, AclStats, AppSettings, CloseBehavior, ConnectionState, ConnectorInfo,
    ConnectorStatus, DensityMode, EngineMode, EventKind, EventLogEntry, EventSeverity, HealthState,
    Language, LogEntry, LogLevel, LogSource, LogStore, NatType, NodeInfo, OsTunRouteStatus,
    PeerConnFecStats, PeerConnInfo, PeerRoutePair, RouteKind, RunningInstanceInfo,
    SplitTunnelMode, SplitTunnelPolicy, StructuredError, SubnetRouteEntry, TcpProxyEntry,
    TcpProxyState, TcpProxyTransport, ThemeMode, TrafficRingBuffer, TrafficSample,
    VpnPortalClientInfo, VpnPortalClientState, VpnPortalInfo,
};
pub use probes::{
    DnsProbeResult, HttpProbeResult, LocalSubnetCandidate, StunProbeResult, TcpProbeResult,
    detect_local_subnets, probe_dns, probe_http, probe_stun_udp, probe_tcp,
};
pub use share_codec::{
    EasytierUriOptions, ImportedPayload, ImportedSourceKind, KeyPairBase64, ShareArtifacts,
    ShareOptions, allocate_next_wg_client_ip, build_share_artifacts, decode_easytier_uri,
    decode_easytier_uri_with_options, encode_easytier_uri, export_cli_args,
    generate_random_secret, generate_wireguard_client_conf, generate_x25519_keypair,
    parse_cli_args, parse_derp_map_json, render_qr_svg, smart_import_text,
};
pub use storage::{PersistedAppState, ProfileStorage, StoredProfileMeta};
pub use toml_codec::{
    detect_env_placeholders, generate_toml, merge_toml, parse_toml, redact_toml_secrets,
};
