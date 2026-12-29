//! Real in-process EasyTier `v2.7.2` runtime driver (`EmbeddedEasyTierDriver`).
//!
//! Directly links upstream `easytier`, `easytier_core`, and `easytier_proto` APIs:
//! - `easytier::common::config::TomlConfigLoader` (`TomlConfigLoader::new_from_str`)
//! - `easytier::instance::factory::{NativeInstanceManager, native_instance_manager_with_runtime,
//!   subscribe_native_instance_event}`
//! - `NativeInstanceManager::{create, delete_network_instances, network_info, attach_tun_fd,
//!   instance, instance_ids}`
//! - `easytier_core::management::apply_config_patch` (live VPN Portal client patching)
//! - `easytier::web_client::run_web_client` (EasyTier Web Console Config Server)
//! - `GlobalCtxEvent` broadcast stream mapped to all 27 humanized `EventKind` variants.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::{Context, Result, anyhow};
use async_trait::async_trait;
use chrono::Utc;
use easytier::common::MachineIdOptions;
use easytier::common::config::TomlConfigLoader;
use easytier::common::global_ctx::GlobalCtxEvent;
use easytier::instance::factory::{
    NativeInstanceManager, native_instance_manager_with_runtime, subscribe_native_instance_event,
};
use easytier::web_client::{WebClient, run_web_client};
use easytier_core::config::toml::ConfigLoader as _;
use easytier_core::connectivity::manual::ManualConnectorStatus;
use easytier_core::gateway::proxy::tcp_proxy_engine::{
    TcpNatEntrySnapshot, TcpNatEntryState as CoreTcpNatEntryState,
};
use easytier_core::gateway::proxy::wrapped_transport::{WrappedTransportKind, WrappedTransportRole};
use easytier_core::gateway::vpn_portal::PortalClientState;
use easytier_core::instance::CoreInstanceState;
use easytier_core::management::apply_config_patch;
use easytier_proto::api::config::{
    ConfigPatchAction, InstanceConfigPatch, VpnPortalClientPatch as ProtoVpnPortalClientPatch,
};
use easytier_proto::api::instance::{
    PeerConnInfo as ProtoPeerConnInfo, PeerRoutePair as ProtoPeerRoutePair,
};
use easytier_proto::api::manage::{
    NetworkInstanceRunningInfo, VpnPortalClientConfig as ProtoVpnPortalClientConfig,
};
use easytier_proto::common::SocketType as ProtoSocketType;
use easytier_proto::peer_rpc::{PeerIdentityType, SecureAuthLevel};
use tokio::sync::{OnceCell, RwLock};
use uuid::Uuid;

use crate::config::{
    NetworkConfig, PortForwardConfig, PortForwardProto, VpnPortalClientConfig,
};
use crate::engine::{
    DriverCapabilities, EngineDriver, EngineDriverKind, MobileTunConfig, ProcessCliDriver,
    ServiceOp, ServiceStatus, VpnPortalClientPatch, VpnPortalPatchAction,
    discover_easytier_binaries,
};
use crate::model::{
    AclRuleStat, AclStats, ConnectionState, ConnectorInfo, ConnectorStatus, EventKind,
    EventLogEntry, HealthState, LogEntry, LogLevel, LogSource, NatType, NodeInfo, OsTunRouteStatus,
    PeerConnFecStats, PeerConnInfo, PeerRoutePair, RouteKind, RunningInstanceInfo,
    StructuredError, SubnetRouteEntry, TcpProxyEntry, TcpProxyState, TcpProxyTransport,
    VpnPortalClientInfo, VpnPortalClientState, VpnPortalInfo,
};

#[cfg(any(target_env = "ohos", all(test, unix)))]
mod paws;

const MAX_RETAINED_EVENTS: usize = 128;
const MAX_RETAINED_LOGS: usize = 512;

type PeerByteSampleMap = HashMap<(Uuid, u32), (Instant, u64, u64)>;

/// Production `EngineDriver` running real upstream EasyTier `v2.7.2` instances in-process.
///
/// Supports Desktop (macOS, Windows, Linux) and Mobile/HarmonyOS (iOS, Android, HarmonyOS)
/// including external OS TUN file-descriptor attachment (`attach_tun_fd`), graceful `no_tun`
/// user-space fallback when unprivileged/simulator, optional `Remote` RPC delegation, and real
/// OS System Service control (`launchctl`/`sc`/`systemctl`).
pub struct EmbeddedEasyTierDriver {
    manager: OnceCell<Arc<NativeInstanceManager>>,
    #[cfg(any(target_env = "ohos", all(test, unix)))]
    bridges: RwLock<HashMap<Uuid, paws::Bridge>>,
    compact_mobile: bool,
    runtime_dir: PathBuf,
    rpc_portal: String,
    custom_bin_dir: Option<String>,
    configs: RwLock<HashMap<Uuid, NetworkConfig>>,
    effective_no_tun: RwLock<HashMap<Uuid, bool>>,
    pending_tun_fds: RwLock<HashMap<Uuid, i32>>,
    attached_tun_fds: RwLock<HashMap<Uuid, i32>>,
    started_at: RwLock<HashMap<Uuid, Instant>>,
    last_byte_samples: RwLock<PeerByteSampleMap>,
    events: Arc<RwLock<HashMap<Uuid, Vec<EventLogEntry>>>>,
    next_event_seq: Arc<AtomicU64>,
    logs: Arc<Mutex<Vec<LogEntry>>>,
    web_client: RwLock<Option<WebClient>>,
    remote_rpc_delegate: RwLock<Option<ProcessCliDriver>>,
    log_level: RwLock<LogLevel>,
}

impl EmbeddedEasyTierDriver {
    pub fn new(
        runtime_dir: PathBuf,
        rpc_portal: String,
        custom_bin_dir: Option<String>,
        compact_mobile: bool,
    ) -> Self {
        Self {
            manager: OnceCell::new(),
            #[cfg(any(target_env = "ohos", all(test, unix)))]
            bridges: RwLock::new(HashMap::new()),
            compact_mobile,
            runtime_dir,
            rpc_portal,
            custom_bin_dir,
            configs: RwLock::new(HashMap::new()),
            effective_no_tun: RwLock::new(HashMap::new()),
            pending_tun_fds: RwLock::new(HashMap::new()),
            attached_tun_fds: RwLock::new(HashMap::new()),
            started_at: RwLock::new(HashMap::new()),
            last_byte_samples: RwLock::new(HashMap::new()),
            events: Arc::new(RwLock::new(HashMap::new())),
            next_event_seq: Arc::new(AtomicU64::new(1)),
            logs: Arc::new(Mutex::new(Vec::new())),
            web_client: RwLock::new(None),
            remote_rpc_delegate: RwLock::new(None),
            log_level: RwLock::new(LogLevel::Info),
        }
    }

    /// Validates an EasyTier TOML string using the upstream `TomlConfigLoader::new_from_str` API.
    pub fn parse_and_validate_toml(toml_text: &str) -> Result<()> {
        TomlConfigLoader::new_from_str(toml_text)
            .map(|_| ())
            .context("upstream EasyTier TomlConfigLoader rejected TOML")
    }

    async fn get_manager(&self) -> Arc<NativeInstanceManager> {
        self.manager
            .get_or_init(|| async {
                let handle = tokio::runtime::Handle::current();
                // Always use `native_instance_manager_with_runtime` across Desktop, Mobile, and
                // HarmonyOS: upstream `runtime_core_host_config()` already applies mobile/OHOS
                // host policy (`requires_smoltcp = true`, `allow_interface_bind = false`,
                // `local_exit_node_fallback = cfg!(target_env = "ohos")`) while keeping the
                // full data-plane gateway (`port_forwards` + `socks5_proxy`), QUIC/WS/WG/DERP
                // transports, WireGuard VPN Portal, and Magic DNS enabled!
                // (`native_compact_instance_manager_with_runtime` disables `gateway_enabled`,
                // which would drop `port_forwards` and `socks5_proxy` on iOS/HarmonyOS.)
                Arc::new(native_instance_manager_with_runtime(handle))
            })
            .await
            .clone()
    }

    /// Attaches a live OS VPN TUN file descriptor (Android `VpnService`, iOS `NEPacketTunnel`,
    /// HarmonyOS `VpnExtensionAbility`) directly to a running (or starting) EasyTier instance.
    ///
    /// Race-safe: if `attach_tun_fd` arrives from the OS host bridge while `start_instance` is
    /// still initializing the instance, `fd` is queued in `pending_tun_fds` and automatically
    /// attached immediately after `CoreInstance::start()` completes.
    pub async fn attach_tun_fd(&self, instance_id: Uuid, fd: i32) -> Result<()> {
        let manager = self.get_manager().await;
        if manager.instance(instance_id).is_none() {
            if fd > 0 {
                self.pending_tun_fds.write().await.insert(instance_id, fd);
                self.push_log(
                    LogLevel::Info,
                    LogSource::Tunnel,
                    Some(instance_id),
                    format!("Queued OS TUN fd={fd} for starting EasyTier instance {instance_id}"),
                );
            } else {
                self.pending_tun_fds.write().await.remove(&instance_id);
            }
            return Ok(());
        }

        self.attach_tun_fd_to_running(&manager, instance_id, fd).await
    }

    /// Attaches `fd` to all currently running TUN-enabled EasyTier instances in this process.
    pub async fn attach_tun_fd_all(&self, fd: i32) -> Result<()> {
        let manager = self.get_manager().await;
        #[cfg(any(target_os = "android", target_os = "ios", target_env = "ohos"))]
        {
            let cfg = easytier::instance::factory::attach_mobile_tun_fd(&manager, fd, None)
                .await
                .with_context(|| format!("failed to attach mobile TUN fd {fd}"))?;
            for id in &cfg.instance_ids {
                if fd > 0 {
                    self.attached_tun_fds.write().await.insert(*id, fd);
                    self.effective_no_tun.write().await.insert(*id, false);
                    self.push_event(
                        *id,
                        EventKind::TunDeviceReady {
                            dev_name: format!("vpn-tun(fd={fd})"),
                        },
                    )
                    .await;
                } else {
                    self.attached_tun_fds.write().await.remove(id);
                }
            }
            self.push_log(
                LogLevel::Info,
                LogSource::Tunnel,
                None,
                format!(
                    "Attached mobile OS TUN fd={fd} to {:?} (addrs={:?})",
                    cfg.instance_ids, cfg.addresses
                ),
            );
            Ok(())
        }
        #[cfg(not(any(target_os = "android", target_os = "ios", target_env = "ohos")))]
        {
            let ids = manager.instance_ids();
            if ids.is_empty() {
                anyhow::bail!("no running EasyTier instances available for TUN fd={fd}");
            }
            for id in ids {
                self.attach_tun_fd_to_running(&manager, id, fd).await?;
            }
            Ok(())
        }
    }

    async fn attach_tun_fd_to_running(
        &self,
        manager: &Arc<NativeInstanceManager>,
        instance_id: Uuid,
        fd: i32,
    ) -> Result<()> {
        #[cfg(any(target_os = "android", target_os = "ios", target_env = "ohos"))]
        {
            let res = easytier::instance::factory::attach_mobile_tun_fd(
                manager,
                fd,
                Some(&[instance_id]),
            )
            .await
            .with_context(|| format!("failed to attach mobile TUN fd {fd} to {instance_id}"))?;
            if let Some(rej) = res.rejected.first() {
                anyhow::bail!(
                    "mobile TUN fd {fd} rejected for {}: {}",
                    rej.instance_id,
                    rej.error
                );
            }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios", target_env = "ohos")))]
        {
            manager
                .attach_tun_fd(instance_id, fd)
                .with_context(|| format!("failed to attach TUN fd {fd} to instance {instance_id}"))?;
        }

        if fd > 0 {
            self.attached_tun_fds.write().await.insert(instance_id, fd);
            self.effective_no_tun.write().await.insert(instance_id, false);
            self.push_event(
                instance_id,
                EventKind::TunDeviceReady {
                    dev_name: format!("vpn-tun(fd={fd})"),
                },
            )
            .await;
            self.push_log(
                LogLevel::Info,
                LogSource::Tunnel,
                Some(instance_id),
                format!("Attached OS TUN fd={fd} to EasyTier instance"),
            );
        } else {
            self.attached_tun_fds.write().await.remove(&instance_id);
            self.effective_no_tun.write().await.insert(instance_id, true);
        }
        Ok(())
    }

    /// Computes [`MobileTunConfig`] (addresses, routes, DNS, MTU) for the requested running instances.
    pub async fn mobile_tun_config(&self, instance_ids: &[Uuid]) -> MobileTunConfig {
        let manager = self.get_manager().await;
        let ids: Vec<Uuid> = if instance_ids.is_empty() {
            manager.instance_ids()
        } else {
            instance_ids.to_vec()
        };
        let configs = self.configs.read().await;
        let mtu = ids
            .iter()
            .filter_map(|id| configs.get(id).map(|c| c.flags.mtu))
            .min()
            .unwrap_or(1380);

        #[cfg(any(target_os = "android", target_os = "ios", target_env = "ohos"))]
        {
            let upstream = easytier::instance::factory::get_mobile_tun_config(&manager, &ids).await;
            let ipv4_addr = upstream.addresses.iter().find(|a| a.contains('.')).cloned();
            let ipv6_addr = upstream.addresses.iter().find(|a| a.contains(':')).cloned();
            let dns_servers = upstream.dns.into_iter().collect();
            MobileTunConfig {
                ipv4_addr,
                ipv6_addr,
                mtu,
                routes: upstream.routes,
                dns_servers,
            }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios", target_env = "ohos")))]
        {
            let first = ids.iter().find_map(|id| configs.get(id));
            MobileTunConfig {
                ipv4_addr: first.and_then(|c| c.ipv4.clone()),
                ipv6_addr: first.and_then(|c| c.ipv6.clone()),
                mtu,
                routes: first.map(|c| c.routes.clone()).unwrap_or_default(),
                dns_servers: first
                    .filter(|c| c.flags.accept_dns)
                    .map(|_| vec!["100.100.100.101".to_string()])
                    .unwrap_or_default(),
            }
        }
    }

    /// Lists all instance UUIDs currently managed by the in-process `NativeInstanceManager`.
    pub async fn list_running_instance_ids(&self) -> Vec<Uuid> {
        let manager = self.get_manager().await;
        manager.instance_ids()
    }

    fn push_log(
        &self,
        level: LogLevel,
        source: LogSource,
        instance_id: Option<Uuid>,
        message: impl Into<String>,
    ) {
        push_log_to_buf(&self.logs, level, source, instance_id, message.into());
    }

    async fn push_event(&self, instance_id: Uuid, kind: EventKind) {
        let seq = self.next_event_seq.fetch_add(1, Ordering::Relaxed);
        let entry = EventLogEntry::new(seq, instance_id, kind);
        let mut map = self.events.write().await;
        let list = map.entry(instance_id).or_default();
        list.insert(0, entry);
        if list.len() > MAX_RETAINED_EVENTS {
            list.truncate(MAX_RETAINED_EVENTS);
        }
    }

    fn build_service_helper(&self) -> ProcessCliDriver {
        let (core_bin, cli_bin) = discover_easytier_binaries(self.custom_bin_dir.as_deref())
            .unwrap_or_else(|| {
                (
                    PathBuf::from("easytier-core"),
                    Some(PathBuf::from("easytier-cli")),
                )
            });
        ProcessCliDriver::new(
            core_bin,
            cli_bin,
            self.runtime_dir.clone(),
            self.rpc_portal.clone(),
        )
    }

    async fn compute_peer_bps(
        &self,
        instance_id: Uuid,
        peer_id: u32,
        rx_bytes: u64,
        tx_bytes: u64,
    ) -> (u64, u64) {
        let now = Instant::now();
        let mut samples = self.last_byte_samples.write().await;
        let prev = samples.insert((instance_id, peer_id), (now, rx_bytes, tx_bytes));
        if let Some((last_t, last_rx, last_tx)) = prev {
            let dt = now.duration_since(last_t).as_secs_f64();
            if dt >= 0.1 {
                let drx = rx_bytes.saturating_sub(last_rx);
                let dtx = tx_bytes.saturating_sub(last_tx);
                return (
                    ((drx as f64) / dt).round() as u64,
                    ((dtx as f64) / dt).round() as u64,
                );
            }
        }
        (0, 0)
    }
}

#[async_trait]
impl EngineDriver for EmbeddedEasyTierDriver {
    fn kind(&self) -> EngineDriverKind {
        if self
            .remote_rpc_delegate
            .try_read()
            .ok()
            .and_then(|g| g.as_ref().map(|_| ()))
            .is_some()
        {
            EngineDriverKind::RemoteRpc
        } else {
            EngineDriverKind::EmbeddedCore
        }
    }

    fn capabilities(&self) -> DriverCapabilities {
        DriverCapabilities {
            supports_multi_instance: !self.compact_mobile,
            supports_system_service: cfg!(any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )),
            supports_remote_rpc: cfg!(any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )),
            supports_web_client: true,
            is_simulated: false,
        }
    }

    async fn start_instance(
        &self,
        cfg: &NetworkConfig,
        toml_text: &str,
        tun_fd: Option<i32>,
    ) -> Result<()> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.start_instance(cfg, toml_text, tun_fd).await;
        }

        let manager = self.get_manager().await;

        // Clean up any stale instance under the same UUID so reconnects never hit AlreadyExists.
        if manager.instance(cfg.instance_id).is_some() {
            manager.delete_network_instances([cfg.instance_id]).await?;
            #[cfg(any(target_env = "ohos", all(test, unix)))]
            self.bridges.write().await.remove(&cfg.instance_id);
        }

        // Parse TOML through real upstream EasyTier TomlConfigLoader!
        let toml_cfg = match TomlConfigLoader::new_from_str(toml_text) {
            Ok(loader) => loader,
            Err(_) => TomlConfigLoader::new_from_str(&crate::toml_codec::generate_toml(cfg, false))
                .with_context(|| {
                    format!(
                        "EasyTier TomlConfigLoader failed to parse profile '{}'",
                        cfg.label()
                    )
                })?,
        };
        toml_cfg.set_id(cfg.instance_id);
        if !cfg.instance_name.trim().is_empty() {
            toml_cfg.set_inst_name(cfg.instance_name.clone());
        }
        // Sync any normalized legacy `external_node` / `public_server_url` peers into `toml_cfg`.
        if toml_cfg.get_peers().is_empty() && !cfg.peers.is_empty() {
            let synced: Vec<_> = cfg
                .peers
                .iter()
                .filter_map(|p| {
                    url::Url::parse(p.uri.trim()).ok().map(|uri| {
                        easytier::common::config::PeerConfig {
                            uri,
                            peer_public_key: p.peer_public_key.clone(),
                        }
                    })
                })
                .collect();
            if !synced.is_empty() {
                toml_cfg.set_peers(synced);
            }
        }

        // Pre-check local listener ports (`0.0.0.0:<port>`, `127.0.0.1:<port>`, `[::]:<port>`):
        // if another process or EasyTier instance already holds a configured listener port, fall
        // back that listener smoothly to `:0` (OS ephemeral port) instead of failing `start()`
        // with `EADDRINUSE`!
        for (old_uri, new_uri) in sanitize_conflicting_listener_ports(&toml_cfg) {
            self.push_log(
                LogLevel::Warn,
                LogSource::Core,
                Some(cfg.instance_id),
                format!(
                    "Listener {old_uri} is already in use on this device; fell back to ephemeral {new_uri}"
                ),
            );
        }

        // Self-peer deduplication: when multiple devices (e.g. Mac `192.168.3.28` + HarmonyOS
        // `192.168.3.163`) import the EXACT SAME `easytier://` link or `.toml` containing
        // `listeners = ["tcp://0.0.0.0:11010"]` and `peers = ["tcp://192.168.3.28:11010"]`,
        // skip dialing any peer URI that resolves directly to THIS instance's own active listener
        // socket so Mac listens cleanly without self-connect retry noise while keeping the saved
        // profile on disk intact for sharing.
        for skipped_uri in sanitize_self_peer_uris(&toml_cfg) {
            self.push_log(
                LogLevel::Info,
                LogSource::Core,
                Some(cfg.instance_id),
                format!(
                    "Skipped self-referential peer {skipped_uri} matching local listener on this device"
                ),
            );
        }

        // Pick up any TUN fd already delivered by the OS host bridge while connecting.
        let resolved_tun_fd = match tun_fd.filter(|&fd| fd > 0) {
            Some(fd) => Some(fd),
            None => self.pending_tun_fds.write().await.remove(&cfg.instance_id),
        };

        // Determine whether kernel TUN can be created or if we should run in graceful no_tun mode:
        // - On Desktop (macOS/Linux/Windows): non-root without CAP_NET_ADMIN cannot open utun/tun,
        //   so unless `EASYTIER_STRICT_TUN=1` is set, fall back cleanly to `no_tun = true` +
        //   `use_smoltcp = true` so the real EasyTier mesh + SOCKS5 + port_forwards run 100% live!
        // - On Mobile & HarmonyOS (`ios`, `android`, `ohos`): upstream EasyTier uses `tun_mobile.rs`
        //   which NEVER opens `/dev/tun` during `start()`, keeping its async channel open for
        //   `attach_tun_fd`! Keep `flags.no_tun` false when `enable_tun == true` so `tun_fd` can
        //   attach before or after `start()`, while enabling `use_smoltcp = true` so port_forwards
        //   & SOCKS5 work immediately even on iOS Simulator before any `tun_fd` is attached.
        let mut flags = toml_cfg.get_flags();
        let mut auto_no_tun_notice: Option<String> = None;
        if resolved_tun_fd.is_none() && !flags.no_tun {
            if should_fallback_to_no_tun() {
                flags.no_tun = true;
                flags.use_smoltcp = true;
                toml_cfg.set_flags(flags.clone());
                auto_no_tun_notice = Some(unprivileged_no_tun_message());
            } else if cfg!(any(
                target_os = "ios",
                target_os = "android",
                target_env = "ohos"
            )) && !flags.use_smoltcp
            {
                flags.use_smoltcp = true;
                toml_cfg.set_flags(flags.clone());
            }
        } else if flags.no_tun && !flags.use_smoltcp {
            flags.use_smoltcp = true;
            toml_cfg.set_flags(flags.clone());
        }
        #[cfg(any(target_env = "ohos", all(test, unix)))]
        let grant = paws::grant(&self.runtime_dir, cfg).filter(|_| resolved_tun_fd.is_none());
        #[cfg(target_env = "ohos")]
        if grant.is_some() {
            // The private socket NIC is the only recipient for paired IP traffic.
            flags.no_tun = false;
            flags.use_smoltcp = true;
            toml_cfg.set_flags(flags.clone());
        }
        let mut is_no_tun = flags.no_tun || resolved_tun_fd.is_none() && cfg!(any(
            target_os = "ios",
            target_os = "android",
            target_env = "ohos"
        ));

        // Reset previous event/byte caches for this instance.
        self.events.write().await.remove(&cfg.instance_id);
        self.last_byte_samples
            .write()
            .await
            .retain(|(id, _), _| *id != cfg.instance_id);

        if let Some(ref notice) = auto_no_tun_notice {
            self.push_log(LogLevel::Warn, LogSource::Tunnel, Some(cfg.instance_id), notice.clone());
            self.push_event(
                cfg.instance_id,
                EventKind::TunDeviceError {
                    message: notice.clone(),
                },
            )
            .await;
        }

        let instance = manager
            .create(toml_cfg, ())
            .map_err(|e| anyhow!("failed to create EasyTier instance: {e}"))?;

        // Subscribe to the real EasyTier GlobalCtxEvent broadcast BEFORE `start()` so zero startup
        // events (ListenerAdded, TunDeviceReady, Connecting, PeerAdded, etc.) are missed!
        if let Some(mut rx) = subscribe_native_instance_event(&instance) {
            let instance_id = cfg.instance_id;
            let events_map = self.events.clone();
            let seq_counter = self.next_event_seq.clone();
            let logs_buf = self.logs.clone();
            tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(ev) => {
                            if let Some(mapped) = map_global_ctx_event(&ev) {
                                let level = match mapped.severity() {
                                    crate::model::EventSeverity::Error => LogLevel::Error,
                                    crate::model::EventSeverity::Warn => LogLevel::Warn,
                                    _ => LogLevel::Info,
                                };
                                let msg = mapped.humanize(crate::model::Language::EnUs);
                                push_log_to_buf(
                                    &logs_buf,
                                    level,
                                    LogSource::Core,
                                    Some(instance_id),
                                    msg,
                                );
                                let seq = seq_counter.fetch_add(1, Ordering::Relaxed);
                                let entry = EventLogEntry::new(seq, instance_id, mapped);
                                let mut map = events_map.write().await;
                                let list = map.entry(instance_id).or_default();
                                list.insert(0, entry);
                                if list.len() > MAX_RETAINED_EVENTS {
                                    list.truncate(MAX_RETAINED_EVENTS);
                                }
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                            push_log_to_buf(
                                &logs_buf,
                                LogLevel::Warn,
                                LogSource::Core,
                                Some(instance_id),
                                format!("Event bus lagged; skipped {skipped} EasyTier events"),
                            );
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }

        if let Err(err) = instance.start().await {
            let _ = manager.delete_network_instances([cfg.instance_id]).await;
            self.push_log(
                LogLevel::Error,
                LogSource::Core,
                Some(cfg.instance_id),
                format!("EasyTier instance start failed: {err:#}"),
            );
            return Err(err.context("EasyTier CoreInstance::start failed"));
        }

        // Attach external OS VPN TUN fd (Android/iOS/HarmonyOS) when provided or queued.
        let late_fd = self.pending_tun_fds.write().await.remove(&cfg.instance_id);
        if let Some(fd) = resolved_tun_fd.or(late_fd).filter(|&fd| fd > 0) {
            if let Err(err) = self.attach_tun_fd_to_running(&manager, cfg.instance_id, fd).await {
                self.push_log(
                    LogLevel::Warn,
                    LogSource::Tunnel,
                    Some(cfg.instance_id),
                    format!("attach_tun_fd({fd}) failed: {err:#}"),
                );
                return Err(err.context("failed to attach OS TUN file descriptor"));
            }
            is_no_tun = false;
        }

        #[cfg(any(target_env = "ohos", all(test, unix)))]
        if is_no_tun && let Some((port, key)) = grant {
            match paws::Bridge::start(manager.clone(), instance.clone(), cfg.clone(), port, key).await {
                Ok(bridge) => { self.bridges.write().await.insert(cfg.instance_id, bridge); }
                Err(error) => {
                    manager.delete_network_instances([cfg.instance_id]).await?;
                    return Err(error).context("Could not open the Paws connection");
                }
            }
        }
        self.configs.write().await.insert(cfg.instance_id, cfg.clone());
        self.effective_no_tun
            .write()
            .await
            .insert(cfg.instance_id, is_no_tun);
        self.started_at
            .write()
            .await
            .insert(cfg.instance_id, Instant::now());

        self.push_log(
            LogLevel::Info,
            LogSource::Core,
            Some(cfg.instance_id),
            format!(
                "Started real EasyTier v{} instance '{}' (peer_id={}, no_tun={})",
                easytier::VERSION,
                cfg.label(),
                instance.peer_id(),
                is_no_tun
            ),
        );

        Ok(())
    }

    async fn stop_instance(&self, instance_id: Uuid) -> Result<()> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.stop_instance(instance_id).await;
        }

        let manager = self.get_manager().await;
        if manager.instance(instance_id).is_some() {
            manager
                .delete_network_instances([instance_id])
                .await
                .with_context(|| format!("failed to stop EasyTier instance {instance_id}"))?;
        }
        #[cfg(any(target_env = "ohos", all(test, unix)))]
        self.bridges.write().await.remove(&instance_id);
        self.configs.write().await.remove(&instance_id);
        self.effective_no_tun.write().await.remove(&instance_id);
        self.pending_tun_fds.write().await.remove(&instance_id);
        self.attached_tun_fds.write().await.remove(&instance_id);
        self.started_at.write().await.remove(&instance_id);
        self.last_byte_samples
            .write()
            .await
            .retain(|(id, _), _| *id != instance_id);

        self.push_log(
            LogLevel::Info,
            LogSource::Core,
            Some(instance_id),
            format!("Stopped EasyTier instance {instance_id}"),
        );
        Ok(())
    }

    async fn collect_info(
        &self,
        instance_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, RunningInstanceInfo>> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.collect_info(instance_ids).await;
        }

        let manager = self.get_manager().await;
        let ids: Vec<Uuid> = if instance_ids.is_empty() {
            manager.instance_ids()
        } else {
            instance_ids.to_vec()
        };

        let mut out = HashMap::new();
        let configs = self.configs.read().await.clone();
        let no_tun_map = self.effective_no_tun.read().await.clone();
        let started_map = self.started_at.read().await.clone();

        for id in ids {
            let Some(instance) = manager.instance(id) else {
                continue;
            };
            let raw_info = manager
                .network_info(id)
                .await
                .unwrap_or_else(|| NetworkInstanceRunningInfo {
                    running: instance.state() == CoreInstanceState::Running,
                    error_msg: instance.latest_error(),
                    ..Default::default()
                });
            let cfg = configs.get(&id);
            let effective_no_tun = no_tun_map.get(&id).copied().unwrap_or(false);
            let uptime_secs = started_map
                .get(&id)
                .map(|t| t.elapsed().as_secs())
                .unwrap_or(0);

            let node_info = map_node_info(
                &raw_info,
                instance.peer_id(),
                &instance.running_listeners(),
                cfg,
                effective_no_tun,
            );

            let mut peer_route_pairs = Vec::with_capacity(raw_info.peer_route_pairs.len());
            let mut total_rx_bps = 0u64;
            let mut total_tx_bps = 0u64;
            for pair in &raw_info.peer_route_pairs {
                if let Some(mut mapped) = map_peer_route_pair(pair, node_info.peer_id) {
                    let (rx_bps, tx_bps) = self
                        .compute_peer_bps(id, mapped.peer_id, mapped.rx_bytes, mapped.tx_bytes)
                        .await;
                    mapped.rx_bps = rx_bps;
                    mapped.tx_bps = tx_bps;
                    total_rx_bps = total_rx_bps.saturating_add(rx_bps);
                    total_tx_bps = total_tx_bps.saturating_add(tx_bps);
                    peer_route_pairs.push(mapped);
                }
            }

            let subnet_routes = build_subnet_routes(cfg, &node_info, &peer_route_pairs);
            let connectors = map_connectors(instance.list_connectors());
            let mapped_listeners = instance
                .toml_config()
                .map(|c| {
                    c.get_mapped_listeners()
                        .into_iter()
                        .map(|u| u.to_string())
                        .collect()
                })
                .unwrap_or_default();
            let vpn_portal = map_vpn_portal_snapshot(instance.vpn_portal_info().await);
            let tcp_proxies = collect_tcp_proxies(&instance);
            let acl_stats = map_acl_stats(instance.acl_stats());
            let events = self
                .events
                .read()
                .await
                .get(&id)
                .cloned()
                .unwrap_or_default();

            let state = compute_connection_state(instance.state(), &raw_info);

            let effective_toml = instance
                .toml_config()
                .map(|c| c.dump())
                .unwrap_or_default();

            out.insert(
                id,
                RunningInstanceInfo {
                    instance_id: id,
                    state,
                    uptime_secs,
                    last_heartbeat_ms: Utc::now().timestamp_millis(),
                    node_info,
                    peers: peer_route_pairs,
                    subnet_routes,
                    connectors,
                    mapped_listeners,
                    vpn_portal,
                    tcp_proxies,
                    acl_stats,
                    events,
                    rx_bps: total_rx_bps,
                    tx_bps: total_tx_bps,
                    effective_toml,
                },
            );
        }

        Ok(out)
    }

    async fn get_vpn_portal_info(&self, instance_id: Uuid) -> Result<Option<VpnPortalInfo>> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.get_vpn_portal_info(instance_id).await;
        }
        let manager = self.get_manager().await;
        let Some(instance) = manager.instance(instance_id) else {
            return Ok(None);
        };
        Ok(map_vpn_portal_snapshot(instance.vpn_portal_info().await))
    }

    async fn patch_vpn_portal_clients(
        &self,
        instance_id: Uuid,
        patch: VpnPortalClientPatch,
    ) -> Result<()> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.patch_vpn_portal_clients(instance_id, patch).await;
        }
        let manager = self.get_manager().await;
        let instance = manager
            .instance(instance_id)
            .ok_or_else(|| anyhow!("instance {instance_id} is not running"))?;

        let action = match patch.action {
            VpnPortalPatchAction::Add => ConfigPatchAction::Add,
            VpnPortalPatchAction::Remove => ConfigPatchAction::Remove,
            VpnPortalPatchAction::Clear => ConfigPatchAction::Clear,
        };
        let proto_client = patch.client.map(|c: VpnPortalClientConfig| ProtoVpnPortalClientConfig {
            name: c.name,
            virtual_ip: c.virtual_ip,
            groups: c.groups,
        });

        let config_patch = InstanceConfigPatch {
            vpn_portal_clients: vec![ProtoVpnPortalClientPatch {
                action: action as i32,
                client: proto_client,
            }],
            ..Default::default()
        };

        apply_config_patch(&instance, config_patch, None)
            .await
            .context("EasyTier apply_config_patch (vpn_portal_clients) failed")?;
        Ok(())
    }

    async fn list_connectors(&self, instance_id: Uuid) -> Result<Vec<ConnectorInfo>> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.list_connectors(instance_id).await;
        }
        let manager = self.get_manager().await;
        let Some(instance) = manager.instance(instance_id) else {
            return Ok(Vec::new());
        };
        Ok(map_connectors(instance.list_connectors()))
    }

    async fn list_mapped_listeners(&self, instance_id: Uuid) -> Result<Vec<String>> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.list_mapped_listeners(instance_id).await;
        }
        let manager = self.get_manager().await;
        let Some(instance) = manager.instance(instance_id) else {
            return Ok(Vec::new());
        };
        Ok(instance
            .toml_config()
            .map(|c| {
                c.get_mapped_listeners()
                    .into_iter()
                    .map(|u| u.to_string())
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn list_tcp_proxies(&self, instance_id: Uuid) -> Result<Vec<TcpProxyEntry>> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.list_tcp_proxies(instance_id).await;
        }
        let manager = self.get_manager().await;
        let Some(instance) = manager.instance(instance_id) else {
            return Ok(Vec::new());
        };
        Ok(collect_tcp_proxies(&instance))
    }

    async fn get_acl_stats(&self, instance_id: Uuid) -> Result<AclStats> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.get_acl_stats(instance_id).await;
        }
        let manager = self.get_manager().await;
        let Some(instance) = manager.instance(instance_id) else {
            return Ok(AclStats::default());
        };
        Ok(map_acl_stats(instance.acl_stats()))
    }

    async fn set_log_level(&self, level: LogLevel) -> Result<()> {
        *self.log_level.write().await = level;
        self.push_log(
            LogLevel::Info,
            LogSource::App,
            None,
            format!("Embedded EasyTier log level set to {}", level.as_str()),
        );
        Ok(())
    }

    async fn configure_web_client(&self, config_server_url: Option<&str>) -> Result<bool> {
        // Drop any existing WebClient cleanly before reconnecting or disconnecting.
        self.web_client.write().await.take();
        let Some(raw) = config_server_url.map(str::trim).filter(|s| !s.is_empty()) else {
            self.push_log(
                LogLevel::Info,
                LogSource::App,
                None,
                "Disconnected from EasyTier Config Server",
            );
            return Ok(false);
        };

        let manager = self.get_manager().await;
        let opts = MachineIdOptions {
            explicit_machine_id: None,
            state_dir: Some(self.runtime_dir.clone()),
        };
        let client = run_web_client(raw, opts, None, false, manager, None)
            .await
            .with_context(|| format!("failed to start EasyTier WebClient for {raw}"))?;
        *self.web_client.write().await = Some(client);
        self.push_log(
            LogLevel::Info,
            LogSource::App,
            None,
            format!("Connected EasyTier WebClient to Config Server: {raw}"),
        );
        Ok(true)
    }

    async fn is_web_client_connected(&self) -> bool {
        self.web_client.read().await.is_some()
    }

    async fn attach_tun_fd(&self, instance_id: Uuid, tun_fd: i32) -> Result<()> {
        if let Some(remote) = self.remote_rpc_delegate.read().await.as_ref() {
            return remote.attach_tun_fd(instance_id, tun_fd).await;
        }
        EmbeddedEasyTierDriver::attach_tun_fd(self, instance_id, tun_fd).await
    }

    async fn configure_remote_rpc(&self, remote_rpc_url: Option<&str>) -> Result<()> {
        let Some(url) = remote_rpc_url.map(str::trim).filter(|s| !s.is_empty()) else {
            self.remote_rpc_delegate.write().await.take();
            self.push_log(
                LogLevel::Info,
                LogSource::App,
                None,
                "Switched back to in-process Embedded EasyTier Core",
            );
            return Ok(());
        };
        let helper = self.build_service_helper();
        helper.configure_remote_rpc(Some(url)).await?;
        *self.remote_rpc_delegate.write().await = Some(helper);
        self.push_log(
            LogLevel::Info,
            LogSource::App,
            None,
            format!("Delegated engine to Remote RPC endpoint: {url}"),
        );
        Ok(())
    }

    async fn service_status(&self) -> ServiceStatus {
        self.build_service_helper().service_status().await
    }

    async fn service_control(&self, op: ServiceOp) -> Result<ServiceStatus> {
        self.build_service_helper().service_control(op).await
    }

    fn drain_logs(&self) -> Vec<LogEntry> {
        let mut out = match self.logs.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(_) => Vec::new(),
        };
        if let Ok(guard) = self.remote_rpc_delegate.try_read()
            && let Some(remote) = guard.as_ref()
        {
            out.extend(remote.drain_logs());
        }
        out
    }
}

// ============================================================================
// Privilege, Listener Port-Conflict & Platform TUN Detection Helpers
// ============================================================================

fn is_local_bind_host(host: &str) -> bool {
    let trimmed = host.trim_matches(['[', ']']);
    matches!(
        trimmed,
        "" | "0.0.0.0" | "127.0.0.1" | "::" | "::1" | "localhost"
    )
}

fn is_local_port_in_use(scheme: &str, host: &str, port: u16) -> bool {
    if port == 0 || !is_local_bind_host(host) {
        return false;
    }
    let bind_host = match host.trim_matches(['[', ']']) {
        "" => "0.0.0.0",
        "localhost" => "127.0.0.1",
        other => other,
    };
    match scheme {
        "tcp" | "ws" | "wss" => {
            let primary_busy = match std::net::TcpListener::bind((bind_host, port)) {
                Ok(sock) => {
                    drop(sock);
                    false
                }
                Err(err) => err.kind() == std::io::ErrorKind::AddrInUse,
            };
            if primary_busy {
                return true;
            }
            if bind_host == "0.0.0.0" {
                return match std::net::TcpListener::bind(("127.0.0.1", port)) {
                    Ok(sock) => {
                        drop(sock);
                        false
                    }
                    Err(err) => err.kind() == std::io::ErrorKind::AddrInUse,
                };
            }
            false
        }
        "udp" | "wg" | "quic" => match std::net::UdpSocket::bind((bind_host, port)) {
            Ok(sock) => {
                drop(sock);
                false
            }
            Err(err) => err.kind() == std::io::ErrorKind::AddrInUse,
        },
        _ => false,
    }
}

/// Checks configured listeners on `toml_cfg`; any local listener whose port is already bound on
/// the OS is rewritten to `:0` (ephemeral port) so `CoreInstance::start()` never aborts with
/// `EADDRINUSE`.
fn sanitize_conflicting_listener_ports(toml_cfg: &TomlConfigLoader) -> Vec<(String, String)> {
    let Some(mut listeners) = toml_cfg.get_listeners() else {
        return Vec::new();
    };
    let mut rewritten = Vec::new();
    for url in &mut listeners {
        let Some(port) = url.port() else {
            continue;
        };
        if port == 0 {
            continue;
        }
        let scheme = url.scheme().to_ascii_lowercase();
        let host = url.host_str().unwrap_or("0.0.0.0").to_string();
        if is_local_port_in_use(&scheme, &host, port) {
            let before = url.to_string();
            if url.set_port(Some(0)).is_ok() {
                rewritten.push((before, url.to_string()));
            }
        }
    }
    if !rewritten.is_empty() {
        toml_cfg.set_listeners(listeners);
    }
    rewritten
}

fn is_ip_assigned_to_this_device(ip: std::net::IpAddr) -> bool {
    if ip.is_loopback() {
        return true;
    }
    if ip.is_unspecified() {
        return false;
    }
    std::net::UdpSocket::bind(std::net::SocketAddr::new(ip, 0)).is_ok()
}

fn sanitize_self_peer_uris(toml_cfg: &TomlConfigLoader) -> Vec<String> {
    let Some(listeners) = toml_cfg.get_listeners() else {
        return Vec::new();
    };
    if listeners.is_empty() {
        return Vec::new();
    }
    let peers = toml_cfg.get_peers();
    if peers.is_empty() {
        return Vec::new();
    }

    let mut kept = Vec::with_capacity(peers.len());
    let mut skipped = Vec::new();
    for peer in peers {
        let peer_scheme = peer.uri.scheme().to_ascii_lowercase();
        let peer_port = peer.uri.port().unwrap_or(11010);
        let maybe_peer_ip = peer
            .uri
            .host_str()
            .map(|h| h.trim_matches(['[', ']']))
            .and_then(|h| h.parse::<std::net::IpAddr>().ok());

        let is_self_listener = if let Some(peer_ip) = maybe_peer_ip {
            listeners.iter().any(|l| {
                let Some(l_port) = l.port() else {
                    return false;
                };
                if l_port == 0 || l_port != peer_port {
                    return false;
                }
                if !l.scheme().eq_ignore_ascii_case(&peer_scheme) {
                    return false;
                }
                let l_host = l
                    .host_str()
                    .unwrap_or("0.0.0.0")
                    .trim_matches(['[', ']']);
                let Ok(l_ip) = l_host.parse::<std::net::IpAddr>() else {
                    return false;
                };
                if l_ip == peer_ip {
                    return true;
                }
                l_ip.is_unspecified()
                    && l_ip.is_ipv4() == peer_ip.is_ipv4()
                    && is_ip_assigned_to_this_device(peer_ip)
            })
        } else {
            false
        };

        if is_self_listener {
            skipped.push(peer.uri.to_string());
        } else {
            kept.push(peer);
        }
    }

    if !skipped.is_empty() {
        toml_cfg.set_peers(kept);
    }
    skipped
}

fn should_fallback_to_no_tun() -> bool {
    if std::env::var("EASYTIER_STRICT_TUN")
        .ok()
        .is_some_and(|v| matches!(v.trim(), "1" | "true" | "TRUE"))
    {
        return false;
    }

    // Mobile & HarmonyOS (`ios`, `android`, `ohos`) use upstream `tun_mobile.rs`, which never
    // opens `/dev/tun` directly during `start()` and instead awaits async `attach_tun_fd`!
    #[cfg(any(target_os = "ios", target_os = "android", target_env = "ohos"))]
    {
        false
    }

    // On macOS/Linux desktop, creating utun / /dev/net/tun requires root (euid == 0) or CAP_NET_ADMIN.
    #[cfg(all(
        unix,
        not(any(target_os = "ios", target_os = "android", target_env = "ohos"))
    ))]
    {
        unsafe extern "C" {
            fn geteuid() -> u32;
        }
        // SAFETY: `geteuid` is an async-signal-safe, side-effect-free POSIX syscall wrapper.
        if unsafe { geteuid() == 0 } {
            return false;
        }
        if linux_has_cap_net_admin() {
            return false;
        }
        true
    }

    #[cfg(not(unix))]
    {
        false
    }
}

#[cfg(all(
    unix,
    not(any(target_os = "ios", target_os = "android", target_env = "ohos"))
))]
fn linux_has_cap_net_admin() -> bool {
    #[cfg(target_os = "linux")]
    {
        const CAP_NET_ADMIN_BIT: u64 = 1u64 << 12;
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(hex) = line.strip_prefix("CapEff:")
                    && let Ok(mask) = u64::from_str_radix(hex.trim(), 16)
                {
                    return (mask & CAP_NET_ADMIN_BIT) != 0 && std::path::Path::new("/dev/net/tun").exists();
                }
            }
        }
        false
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

fn unprivileged_no_tun_message() -> String {
    #[cfg(any(target_os = "ios", target_os = "android", target_env = "ohos"))]
    {
        "Running EasyTier in user-space no_tun mode (no OS VPN TUN fd attached yet; mesh/peers/SOCKS5 active)."
            .to_string()
    }
    #[cfg(not(any(target_os = "ios", target_os = "android", target_env = "ohos")))]
    {
        "Running EasyTier in user-space no_tun mode (non-root desktop process; install System Service or run elevated for kernel TUN)."
            .to_string()
    }
}

fn push_log_to_buf(
    buf: &Arc<Mutex<Vec<LogEntry>>>,
    level: LogLevel,
    source: LogSource,
    instance_id: Option<Uuid>,
    message: String,
) {
    if let Ok(mut guard) = buf.lock() {
        guard.push(LogEntry {
            id: 0,
            timestamp: Utc::now(),
            level,
            source,
            instance_id,
            message,
        });
        if guard.len() > MAX_RETAINED_LOGS {
            let drain = guard.len() - MAX_RETAINED_LOGS;
            guard.drain(0..drain);
        }
    }
}

// ============================================================================
// Upstream EasyTier Proto / Snapshot -> easytier-gui-core Model Mappers
// ============================================================================

fn map_node_info(
    raw: &NetworkInstanceRunningInfo,
    fallback_peer_id: u32,
    running_listeners: &[url::Url],
    cfg: Option<&NetworkConfig>,
    effective_no_tun: bool,
) -> NodeInfo {
    let my = raw.my_node_info.as_ref();
    let virtual_ipv4 = my
        .and_then(|n| n.virtual_ipv4.as_ref())
        .map(ToString::to_string)
        .or_else(|| cfg.and_then(|c| c.ipv4.clone()));
    let virtual_ipv6 = my
        .and_then(|n| n.virtual_ipv6.as_ref())
        .map(ToString::to_string)
        .or_else(|| cfg.and_then(|c| c.ipv6.clone()));
    let public_ipv6 = my
        .and_then(|n| n.ips.as_ref())
        .and_then(|ips| ips.public_ipv6.as_ref())
        .map(ToString::to_string);

    let mut public_ips = Vec::new();
    if let Some(stun) = my.and_then(|n| n.stun_info.as_ref()) {
        for ip in &stun.public_ip {
            if !ip.is_empty() && !public_ips.contains(ip) {
                public_ips.push(ip.clone());
            }
        }
    }
    if let Some(ips) = my.and_then(|n| n.ips.as_ref()) {
        if let Some(v4) = ips.public_ipv4.as_ref() {
            let s = v4.to_string();
            if !public_ips.contains(&s) {
                public_ips.push(s);
            }
        }
        if let Some(v6) = ips.public_ipv6.as_ref() {
            let s = v6.to_string();
            if !public_ips.contains(&s) {
                public_ips.push(s);
            }
        }
    }

    let mut listeners: Vec<String> = my
        .map(|n| n.listeners.iter().map(|u| u.url.clone()).collect())
        .unwrap_or_default();
    if listeners.is_empty() {
        listeners = running_listeners.iter().map(ToString::to_string).collect();
    }

    let dev_name = if !raw.dev_name.is_empty() {
        raw.dev_name.clone()
    } else if effective_no_tun {
        "no-tun".to_string()
    } else {
        cfg.map(|c| c.flags.dev_name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "et0".to_string())
    };

    let hostname = my
        .map(|n| n.hostname.clone())
        .filter(|h| !h.is_empty())
        .or_else(|| cfg.and_then(|c| c.hostname.clone()))
        .or_else(|| cfg.map(|c| c.label().to_string()))
        .unwrap_or_else(|| "easytier-node".to_string());

    let version = my
        .map(|n| n.version.clone())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| easytier::VERSION.to_string());

    NodeInfo {
        peer_id: my.map(|n| n.peer_id).filter(|&id| id != 0).unwrap_or(fallback_peer_id),
        virtual_ipv4,
        virtual_ipv6,
        public_ipv6,
        hostname,
        version,
        dev_name,
        mtu: cfg.map(|c| c.flags.mtu).unwrap_or(1380),
        udp_nat: my
            .and_then(|n| n.stun_info.as_ref())
            .map(|s| NatType::from_proto_i32(s.udp_nat_type))
            .unwrap_or(NatType::Unknown),
        tcp_nat: my
            .and_then(|n| n.stun_info.as_ref())
            .map(|s| NatType::from_proto_i32(s.tcp_nat_type))
            .unwrap_or(NatType::Unknown),
        public_ips,
        stun_min_port: my
            .and_then(|n| n.stun_info.as_ref())
            .map(|s| s.min_port)
            .unwrap_or(0),
        stun_max_port: my
            .and_then(|n| n.stun_info.as_ref())
            .map(|s| s.max_port)
            .unwrap_or(0),
        listeners,
        encryption_label: cfg
            .map(|c| {
                if c.flags.enable_encryption {
                    c.flags.encryption_algorithm.display_name().to_string()
                } else {
                    "Plaintext".to_string()
                }
            })
            .unwrap_or_else(|| "AES-GCM".to_string()),
        compression_label: cfg
            .map(|c| c.flags.data_compress_algo.as_toml_str().to_string())
            .unwrap_or_else(|| "none".to_string()),
        secure_mode: cfg.map(|c| c.secure_mode.enabled).unwrap_or(false),
    }
}

fn map_peer_route_pair(
    pair: &ProtoPeerRoutePair,
    my_peer_id: u32,
) -> Option<PeerRoutePair> {
    let route = pair.route.as_ref()?;
    let peer_id = route.peer_id;
    let conns: Vec<PeerConnInfo> = pair
        .peer
        .as_ref()
        .map(|p| p.conns.iter().map(map_peer_conn_info).collect())
        .unwrap_or_default();

    let rx_bytes: u64 = conns.iter().map(|c| c.rx_bytes).sum();
    let tx_bytes: u64 = conns.iter().map(|c| c.tx_bytes).sum();
    let loss_rate: f32 = conns
        .iter()
        .map(|c| c.loss_rate)
        .fold(0.0f32, f32::max);

    let best_conn_latency_ms = conns
        .iter()
        .filter(|c| c.latency_ms > 0.0)
        .map(|c| c.latency_ms)
        .fold(f64::INFINITY, f64::min);
    let path_latency_ms = if best_conn_latency_ms.is_finite() {
        best_conn_latency_ms
    } else if route.path_latency > 0 {
        route.path_latency as f64
    } else {
        0.0
    };

    let protocol = conns
        .first()
        .map(|c| c.protocol.clone())
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| {
            if route.cost <= 1 {
                "direct".to_string()
            } else {
                "relay".to_string()
            }
        });

    let ff = route.feature_flag.as_ref();
    let route_kind = if peer_id == my_peer_id {
        RouteKind::Local
    } else if let Some(owner) = ff.and_then(|f| f.overlay_owner_peer_id) {
        RouteKind::Overlay {
            owner_peer_id: owner,
        }
    } else if ff.is_some_and(|f| f.is_public_server) {
        RouteKind::Server
    } else if route.cost <= 1 && !conns.is_empty() {
        RouteKind::P2p
    } else {
        RouteKind::Relay {
            hops: route.cost.max(1) as u32,
        }
    };

    let is_credential_peer = ff.is_some_and(|f| f.is_credential_peer)
        || pair.peer.as_ref().is_some_and(|p| {
            p.conns
                .iter()
                .any(|c| c.peer_identity_type == PeerIdentityType::Credential as i32)
        });

    Some(PeerRoutePair {
        peer_id,
        inst_id: route.inst_id.clone(),
        hostname: if route.hostname.is_empty() {
            format!("peer-{peer_id}")
        } else {
            route.hostname.clone()
        },
        virtual_ipv4: route.ipv4_addr.as_ref().map(ToString::to_string),
        virtual_ipv6: route.ipv6_addr.as_ref().map(ToString::to_string),
        route_kind,
        cost: route.cost,
        protocol,
        path_latency_ms,
        loss_rate,
        rx_bytes,
        tx_bytes,
        rx_bps: 0,
        tx_bps: 0,
        nat_type: route
            .stun_info
            .as_ref()
            .map(|s| NatType::from_proto_i32(s.udp_nat_type))
            .unwrap_or(NatType::Unknown),
        version: route.version.clone(),
        is_credential_peer,
        next_hop_peer_id: (route.next_hop_peer_id != 0).then_some(route.next_hop_peer_id),
        latency_first_alt_hop: route.next_hop_peer_id_latency_first,
        latency_first_alt_latency_ms: route.path_latency_latency_first.map(|ms| ms as f64),
        proxy_cidrs: route.proxy_cidrs.clone(),
        conns,
    })
}

fn map_peer_conn_info(c: &ProtoPeerConnInfo) -> PeerConnInfo {
    let tunnel = c.tunnel.as_ref();
    let stats = c.stats.as_ref();
    let latency_ms = stats
        .map(|s| {
            if s.latency_us == 0 {
                0.0
            } else {
                (((s.latency_us as f64) / 1000.0 * 10.0).round() / 10.0).max(0.1)
            }
        })
        .unwrap_or(0.0);
    let secure_auth_label = match SecureAuthLevel::try_from(c.secure_auth_level) {
        Ok(SecureAuthLevel::NetworkSecretConfirmed) => "Noise Verified (Secret)".to_string(),
        Ok(SecureAuthLevel::PeerVerified) => "Noise Peer Verified".to_string(),
        Ok(SecureAuthLevel::EncryptedUnauthenticated) => "Encrypted (Unauth)".to_string(),
        _ => "Standard".to_string(),
    };
    let fec = c.fec.as_ref().map(|f| PeerConnFecStats {
        active: f.active,
        tx_sources: f.tx_sources,
        tx_repairs: f.tx_repairs,
        rx_sources: f.rx_sources,
        rx_repairs: f.rx_repairs,
        recovered: f.recovered,
        duplicates: f.duplicates,
        invalid_packets: f.invalid_packets,
    });

    PeerConnInfo {
        conn_id: c.conn_id.clone(),
        protocol: tunnel.map(|t| t.tunnel_type.clone()).unwrap_or_default(),
        local_addr: tunnel
            .and_then(|t| t.local_addr.as_ref())
            .map(|u| u.url.clone())
            .unwrap_or_default(),
        remote_addr: tunnel
            .and_then(|t| t.remote_addr.as_ref())
            .map(|u| u.url.clone())
            .unwrap_or_default(),
        resolved_remote_addr: tunnel
            .and_then(|t| t.resolved_remote_addr.as_ref())
            .map(|u| u.url.clone())
            .filter(|s| !s.is_empty()),
        is_client: c.is_client,
        latency_ms,
        loss_rate: c.loss_rate,
        rx_bytes: stats.map(|s| s.rx_bytes).unwrap_or(0),
        tx_bytes: stats.map(|s| s.tx_bytes).unwrap_or(0),
        rx_packets: stats.map(|s| s.rx_packets).unwrap_or(0),
        tx_packets: stats.map(|s| s.tx_packets).unwrap_or(0),
        secure_auth_label,
        fec,
    }
}

fn build_subnet_routes(
    cfg: Option<&NetworkConfig>,
    node_info: &NodeInfo,
    peers: &[PeerRoutePair],
) -> Vec<SubnetRouteEntry> {
    let mut out = Vec::new();
    if let Some(c) = cfg {
        for p in &c.proxy_networks {
            out.push(SubnetRouteEntry {
                cidr: p.cidr.clone(),
                mapped_cidr: p.mapped_cidr.clone(),
                is_local_advertised: true,
                is_exit_node: p.cidr == "0.0.0.0/0" || p.cidr == "::/0",
                source_hostname: node_info.hostname.clone(),
                source_virtual_ip: node_info.virtual_ipv4.clone(),
                hops: 0,
                path_latency_ms: 0.0,
                tun_status: OsTunRouteStatus::Active,
                status_reason: None,
            });
        }
    }
    for peer in peers {
        for raw_cidr in &peer.proxy_cidrs {
            let (cidr, mapped_cidr) = if let Some((l, r)) = raw_cidr.split_once("->") {
                (l.trim().to_string(), Some(r.trim().to_string()))
            } else {
                (raw_cidr.clone(), None)
            };
            let is_exit_node = cidr == "0.0.0.0/0" || cidr == "::/0";
            out.push(SubnetRouteEntry {
                cidr,
                mapped_cidr,
                is_local_advertised: false,
                is_exit_node,
                source_hostname: peer.hostname.clone(),
                source_virtual_ip: peer.virtual_ipv4.clone(),
                hops: peer.cost.max(1) as u32,
                path_latency_ms: peer.path_latency_ms,
                tun_status: if cfg.is_some_and(|c| c.enable_manual_routes) {
                    OsTunRouteStatus::ManualOverride
                } else {
                    OsTunRouteStatus::Active
                },
                status_reason: None,
            });
        }
    }
    out
}

fn map_connectors(
    snaps: Vec<easytier_core::connectivity::manual::ManualConnectorSnapshot>,
) -> Vec<ConnectorInfo> {
    snaps
        .into_iter()
        .map(|s| ConnectorInfo {
            uri: s.url.to_string(),
            status: match s.status {
                ManualConnectorStatus::Connected => ConnectorStatus::Connected,
                ManualConnectorStatus::Connecting => ConnectorStatus::Connecting,
                ManualConnectorStatus::Disconnected => ConnectorStatus::Disconnected,
            },
        })
        .collect()
}

fn map_vpn_portal_snapshot(
    snap: easytier_core::gateway::vpn_portal::PortalInfoSnapshot,
) -> Option<VpnPortalInfo> {
    if snap.vpn_type.is_empty() && snap.listener.is_none() && snap.clients.is_empty() {
        return None;
    }
    Some(VpnPortalInfo {
        vpn_type: snap.vpn_type,
        listener: snap.listener,
        clients: snap
            .clients
            .into_iter()
            .map(|c| VpnPortalClientInfo {
                name: c.name,
                virtual_ip: c.virtual_ip.to_string(),
                groups: c.groups,
                state: match c.state {
                    PortalClientState::Offline => VpnPortalClientState::Offline,
                    PortalClientState::Connecting => VpnPortalClientState::Connecting,
                    PortalClientState::Online => VpnPortalClientState::Online,
                    PortalClientState::Error => VpnPortalClientState::Error,
                },
                peer_id: c.peer_id,
                endpoint: c.endpoint,
                tunnel_ip: c.tunnel_ip.map(|ip| ip.to_string()),
                client_config: c.client_config,
                error: c.error,
            })
            .collect(),
    })
}

fn collect_tcp_proxies(
    instance: &easytier::instance::factory::NativeCoreInstance,
) -> Vec<TcpProxyEntry> {
    let mut out = Vec::new();
    for e in instance.tcp_proxy_entry_snapshots() {
        out.push(map_tcp_proxy_entry(e, TcpProxyTransport::Tcp));
    }
    for (kind, transport) in [
        (WrappedTransportKind::Kcp, TcpProxyTransport::Kcp),
        (WrappedTransportKind::Quic, TcpProxyTransport::Quic),
    ] {
        for role in [
            WrappedTransportRole::Source,
            WrappedTransportRole::Destination,
        ] {
            if instance.wrapped_transport_is_started(kind, role) {
                for e in instance.wrapped_tcp_proxy_entry_snapshots(kind, role) {
                    out.push(map_tcp_proxy_entry(e, transport));
                }
            }
        }
    }
    out
}

fn map_tcp_proxy_entry(
    entry: TcpNatEntrySnapshot,
    transport: TcpProxyTransport,
) -> TcpProxyEntry {
    TcpProxyEntry {
        src: entry.src.to_string(),
        dst: entry.dst.to_string(),
        transport,
        state: match entry.state {
            CoreTcpNatEntryState::SynReceived => TcpProxyState::SynReceived,
            CoreTcpNatEntryState::ConnectingDst => TcpProxyState::ConnectingDst,
            CoreTcpNatEntryState::Connected => TcpProxyState::Connected,
            CoreTcpNatEntryState::ClosingSrc => TcpProxyState::ClosingSrc,
            CoreTcpNatEntryState::ClosingDst => TcpProxyState::ClosingDst,
            CoreTcpNatEntryState::Closed => TcpProxyState::Closed,
        },
        start_time_secs: entry.start_time,
    }
}

fn map_acl_stats(stats: easytier_proto::acl::AclStats) -> AclStats {
    let mut total_allowed_packets = 0u64;
    let mut total_dropped_packets = 0u64;
    let mut rules = Vec::with_capacity(stats.rules.len());
    for rs in stats.rules {
        let pkts = rs.stat.as_ref().map(|s| s.packet_count).unwrap_or(0);
        let bytes = rs.stat.as_ref().map(|s| s.byte_count).unwrap_or(0);
        let (rule_name, action_label) = match rs.rule {
            Some(r) => {
                let action = match r.action {
                    1 => {
                        total_allowed_packets = total_allowed_packets.saturating_add(pkts);
                        "Allow"
                    }
                    2 => {
                        total_dropped_packets = total_dropped_packets.saturating_add(pkts);
                        "Drop"
                    }
                    _ => "Noop",
                };
                (r.name, action.to_string())
            }
            None => ("rule".to_string(), "Noop".to_string()),
        };
        rules.push(AclRuleStat {
            rule_name,
            chain_name: "acl".to_string(),
            action: action_label,
            packet_count: pkts,
            byte_count: bytes,
        });
    }
    if let Some(&allowed) = stats.global.get("allowed_packets") {
        total_allowed_packets = total_allowed_packets.max(allowed);
    }
    if let Some(&dropped) = stats.global.get("dropped_packets") {
        total_dropped_packets = total_dropped_packets.max(dropped);
    }
    AclStats {
        rules,
        total_allowed_packets,
        total_dropped_packets,
        active_conntrack_entries: stats.conn_track.len(),
    }
}

fn compute_connection_state(
    core_state: CoreInstanceState,
    raw: &NetworkInstanceRunningInfo,
) -> ConnectionState {
    if let Some(ref err) = raw.error_msg
        && !err.is_empty()
        && !raw.running
    {
        return ConnectionState::Error(StructuredError::new(
            "EASYTIER_RUNTIME_ERROR",
            err.clone(),
            format!("EasyTier 运行异常：{err}"),
        ));
    }

    match core_state {
        CoreInstanceState::Created | CoreInstanceState::Starting => ConnectionState::Connecting,
        CoreInstanceState::Stopping => ConnectionState::Disconnecting,
        CoreInstanceState::Stopped => ConnectionState::Disconnected,
        CoreInstanceState::Running => ConnectionState::Connected {
            health: HealthState::Healthy,
        },
    }
}

fn map_global_ctx_event(ev: &GlobalCtxEvent) -> Option<EventKind> {
    match ev {
        GlobalCtxEvent::TunDeviceReady(dev) => Some(EventKind::TunDeviceReady {
            dev_name: dev.clone(),
        }),
        GlobalCtxEvent::TunDeviceError(msg) => Some(EventKind::TunDeviceError {
            message: msg.clone(),
        }),
        GlobalCtxEvent::PeerAdded(peer_id) => Some(EventKind::PeerAdded { peer_id: *peer_id }),
        GlobalCtxEvent::PeerRemoved(peer_id) => Some(EventKind::PeerRemoved { peer_id: *peer_id }),
        GlobalCtxEvent::PeerConnAdded(conn) => Some(EventKind::PeerConnAdded {
            peer_id: conn.peer_id,
            protocol: conn
                .tunnel
                .as_ref()
                .map(|t| t.tunnel_type.clone())
                .unwrap_or_default(),
            remote_addr: conn
                .tunnel
                .as_ref()
                .and_then(|t| t.remote_addr.as_ref())
                .map(|u| u.url.clone())
                .unwrap_or_default(),
        }),
        GlobalCtxEvent::PeerConnRemoved(conn) => Some(EventKind::PeerConnRemoved {
            peer_id: conn.peer_id,
            protocol: conn
                .tunnel
                .as_ref()
                .map(|t| t.tunnel_type.clone())
                .unwrap_or_default(),
            remote_addr: conn
                .tunnel
                .as_ref()
                .and_then(|t| t.remote_addr.as_ref())
                .map(|u| u.url.clone())
                .unwrap_or_default(),
        }),
        GlobalCtxEvent::ListenerAdded(uri) => Some(EventKind::ListenerAdded {
            uri: uri.to_string(),
        }),
        GlobalCtxEvent::ListenerAddFailed(uri, err) => Some(EventKind::ListenerAddFailed {
            uri: uri.to_string(),
            error: err.clone(),
        }),
        GlobalCtxEvent::ListenerAcceptFailed(uri, err) => Some(EventKind::ListenerAcceptFailed {
            uri: uri.to_string(),
            error: err.clone(),
        }),
        GlobalCtxEvent::ConnectionAccepted(local_url, remote_url) => {
            Some(EventKind::ConnectionAccepted {
                local_url: local_url.clone(),
                remote_url: remote_url.clone(),
            })
        }
        GlobalCtxEvent::ConnectionError(local_url, remote_url, error) => {
            Some(EventKind::ConnectionError {
                local_url: local_url.clone(),
                remote_url: remote_url.clone(),
                error: error.clone(),
            })
        }
        GlobalCtxEvent::ListenerPortMappingEstablished {
            local_listener,
            mapped_listener,
            backend,
        } => Some(EventKind::ListenerPortMappingEstablished {
            local_listener: local_listener.to_string(),
            mapped_listener: mapped_listener.to_string(),
            backend: backend.clone(),
        }),
        GlobalCtxEvent::Connecting(uri) => Some(EventKind::Connecting {
            uri: uri.to_string(),
        }),
        GlobalCtxEvent::ConnectError(dst, ip_version, error) => Some(EventKind::ConnectError {
            dst: dst.clone(),
            ip_version: ip_version.clone(),
            error: error.clone(),
        }),
        GlobalCtxEvent::VpnPortalStarted(portal) => Some(EventKind::VpnPortalStarted {
            portal: portal.clone(),
        }),
        GlobalCtxEvent::VpnPortalClientConnected(portal, client_ip) => {
            Some(EventKind::VpnPortalClientConnected {
                portal: portal.clone(),
                client_ip: client_ip.clone(),
            })
        }
        GlobalCtxEvent::VpnPortalClientDisconnected(portal, client_ip) => {
            Some(EventKind::VpnPortalClientDisconnected {
                portal: portal.clone(),
                client_ip: client_ip.clone(),
            })
        }
        GlobalCtxEvent::DhcpIpv4Changed(old, new) => Some(EventKind::DhcpIpv4Changed {
            old: old.map(|v| v.to_string()),
            new: new.map(|v| v.to_string()),
        }),
        GlobalCtxEvent::DhcpIpv6Changed(old, new) => Some(EventKind::DhcpIpv6Changed {
            old: old.map(|v| v.to_string()),
            new: new.map(|v| v.to_string()),
        }),
        GlobalCtxEvent::DhcpIpv4Conflicted(addr) => Some(EventKind::DhcpIpv4Conflicted {
            addr: addr.map(|v| v.to_string()),
        }),
        GlobalCtxEvent::DhcpIpv6Conflicted(addr) => Some(EventKind::DhcpIpv6Conflicted {
            addr: addr.map(|v| v.to_string()),
        }),
        GlobalCtxEvent::PublicIpv6Changed(old, new) => Some(EventKind::PublicIpv6Changed {
            old: old.map(|v| v.to_string()),
            new: new.map(|v| v.to_string()),
        }),
        GlobalCtxEvent::PublicIpv6RoutesUpdated(added, removed) => {
            Some(EventKind::PublicIpv6RoutesUpdated {
                added: added.iter().map(ToString::to_string).collect(),
                removed: removed.iter().map(ToString::to_string).collect(),
            })
        }
        GlobalCtxEvent::PortForwardAdded(pf) => {
            let bind_str = pf
                .bind_addr
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
            let dst_str = pf
                .dst_addr
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
            let (bind_ip, bind_port) = split_host_port(&bind_str);
            let (dst_ip, dst_port) = split_host_port(&dst_str);
            let proto = if pf.socket_type == ProtoSocketType::Udp as i32 {
                PortForwardProto::Udp
            } else {
                PortForwardProto::Tcp
            };
            Some(EventKind::PortForwardAdded {
                rule: PortForwardConfig {
                    bind_ip,
                    bind_port,
                    dst_ip,
                    dst_port,
                    proto,
                    comment: pf.comment.clone(),
                },
            })
        }
        GlobalCtxEvent::ConfigPatched(patch) => Some(EventKind::ConfigPatched {
            summary: format!(
                "hostname={:?}, pf={}, wg_clients={}",
                patch.hostname,
                patch.port_forwards.len(),
                patch.vpn_portal_clients.len()
            ),
        }),
        GlobalCtxEvent::ProxyCidrsUpdated(added, removed) => Some(EventKind::ProxyCidrsUpdated {
            added: added.iter().map(ToString::to_string).collect(),
            removed: removed.iter().map(ToString::to_string).collect(),
        }),
        GlobalCtxEvent::UdpBroadcastRelayStartResult {
            capture_backend,
            error,
        } => Some(EventKind::UdpBroadcastRelayStartResult {
            capture_backend: capture_backend.clone(),
            error: error.clone(),
        }),
        GlobalCtxEvent::CredentialChanged => Some(EventKind::ConfigPatched {
            summary: "managed credentials updated".to_string(),
        }),
    }
}

fn split_host_port(addr: &str) -> (String, u16) {
    if let Some((h, p)) = addr.rsplit_once(':')
        && let Ok(port) = p.parse::<u16>()
    {
        return (h.trim_matches(['[', ']']).to_string(), port);
    }
    (addr.to_string(), 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DhcpMode, PeerConfig};
    use crate::storage::ProfileStorage;
    use crate::toml_codec::generate_toml;
    use std::time::Duration;

    pub(super) fn make_isolated_test_profile(
        name: &str,
        hostname: &str,
        ipv4: &str,
        peers: Vec<PeerConfig>,
    ) -> NetworkConfig {
        let mut cfg = NetworkConfig::new_blank(name);
        cfg.instance_name = name.to_string();
        cfg.network_name = "et-real-api-test-mesh".to_string();
        cfg.network_secret = Some("et-real-api-test-secret".to_string());
        cfg.hostname = Some(hostname.to_string());
        cfg.dhcp = DhcpMode::Disabled;
        cfg.ipv4 = Some(ipv4.to_string());
        cfg.peers = peers;
        cfg.listeners = Some(Vec::new());
        cfg.flags.enable_tun = false;
        cfg.flags.enable_ipv6 = false;
        cfg.flags.p2p_mode = crate::config::P2pMode::from_raw_flags(true, false, false);
        cfg.flags.enable_udp_hole_punching = false;
        cfg.flags.enable_tcp_hole_punching = false;
        cfg.flags.enable_upnp = false;
        cfg.flags.multi_thread = false;
        cfg.stun_servers = Vec::new();
        cfg.stun_servers_v6 = Vec::new();
        cfg.tcp_stun_servers = Vec::new();
        cfg
    }

    #[test]
    fn all_seeded_profiles_parse_cleanly_in_upstream_toml_config_loader() {
        for profile in ProfileStorage::seed_sample_profiles() {
            // Skip template profiles containing `${ENV}` placeholders because upstream
            // TomlConfigLoader expects env expansion before runtime load.
            let toml = generate_toml(&profile, false);
            if crate::toml_codec::detect_env_placeholders(&toml) {
                continue;
            }
            EmbeddedEasyTierDriver::parse_and_validate_toml(&toml).unwrap_or_else(|err| {
                panic!(
                    "Seeded profile '{}' TOML rejected by real upstream EasyTier TomlConfigLoader:\n{err:#}\n--- TOML ---\n{toml}",
                    profile.label()
                )
            });
        }
    }

    #[tokio::test]
    async fn real_easytier_instance_lifecycle_telemetry_and_two_node_ring_mesh() {
        let temp_dir = std::env::temp_dir().join(format!("et-embedded-test-{}", Uuid::new_v4()));
        let driver = EmbeddedEasyTierDriver::new(
            temp_dir,
            "127.0.0.1:0".to_string(),
            None,
            false,
        );
        assert_eq!(driver.kind(), EngineDriverKind::EmbeddedCore);
        assert!(!driver.capabilities().is_simulated);

        // Node A: real EasyTier v2.7.2 instance in no_tun mode with a local TCP listener on port 0.
        let mut cfg_a = make_isolated_test_profile(
            "node-a",
            "embedded-node-a",
            "10.144.144.1/24",
            Vec::new(),
        );
        cfg_a.listeners = Some(vec!["tcp://127.0.0.1:0".to_string()]);
        let toml_a = generate_toml(&cfg_a, false);
        EmbeddedEasyTierDriver::parse_and_validate_toml(&toml_a)
            .expect("node A TOML parses cleanly in upstream TomlConfigLoader");

        driver
            .start_instance(&cfg_a, &toml_a, None)
            .await
            .expect("real EasyTier node A starts");

        assert!(
            driver
                .list_running_instance_ids()
                .await
                .contains(&cfg_a.instance_id)
        );

        // Collect real RunningInstanceInfo from Node A and verify real Peer ID, hostname,
        // version, virtual IP, and running listener!
        let mut info_a = None;
        for _ in 0..30 {
            let infos = driver.collect_info(&[cfg_a.instance_id]).await.unwrap();
            if let Some(info) = infos.get(&cfg_a.instance_id)
                && info.state.is_connected()
                && !info.node_info.listeners.is_empty()
            {
                info_a = Some(info.clone());
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let info_a = info_a.expect("real EasyTier node A should report Connected with listener");
        assert_ne!(info_a.node_info.peer_id, 0);
        assert_eq!(info_a.node_info.hostname, "embedded-node-a");
        assert_eq!(info_a.node_info.virtual_ipv4.as_deref(), Some("10.144.144.1/24"));
        assert!(!info_a.node_info.version.is_empty());
        assert!(
            info_a
                .node_info
                .listeners
                .iter()
                .any(|u| u.starts_with("tcp://127.0.0.1:")),
            "expected real bound TCP listener, got {:?}",
            info_a.node_info.listeners
        );

        // Node B: connect to Node A over the real in-process `ring://<uuid>` tunnel!
        let cfg_b = make_isolated_test_profile(
            "node-b",
            "embedded-node-b",
            "10.144.144.2/24",
            vec![PeerConfig {
                uri: format!("ring://{}", cfg_a.instance_id),
                peer_public_key: None,
            }],
        );
        let toml_b = generate_toml(&cfg_b, false);
        driver
            .start_instance(&cfg_b, &toml_b, None)
            .await
            .expect("real EasyTier node B starts");

        // Wait for real EasyTier peer discovery & route propagation between Node A and Node B!
        let mut discovered_peer = false;
        for _ in 0..80 {
            let infos = driver
                .collect_info(&[cfg_a.instance_id, cfg_b.instance_id])
                .await
                .unwrap();
            if let Some(ia) = infos.get(&cfg_a.instance_id)
                && ia.peers.iter().any(|p| p.hostname == "embedded-node-b")
            {
                discovered_peer = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(
            discovered_peer,
            "Node A must discover Node B via real EasyTier v2.7.2 mesh protocol"
        );

        // Verify real GlobalCtxEvent entries & logs were captured from upstream EasyTier.
        let infos = driver.collect_info(&[cfg_a.instance_id]).await.unwrap();
        let ia = infos.get(&cfg_a.instance_id).unwrap();
        assert!(
            !ia.events.is_empty(),
            "expected real EasyTier GlobalCtxEvent entries on Node A"
        );
        let drained_logs = driver.drain_logs();
        assert!(!drained_logs.is_empty(), "expected real EasyTier lifecycle/event logs");

        // Clean teardown of both real instances.
        driver.stop_instance(cfg_b.instance_id).await.unwrap();
        driver.stop_instance(cfg_a.instance_id).await.unwrap();
        assert!(driver.list_running_instance_ids().await.is_empty());
    }

    #[tokio::test]
    async fn real_easytier_two_node_encrypted_mesh_tcp_socks5_and_port_forward_dataplane() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        // 1. Start a real local TCP responder that Node A will expose onto the virtual mesh
        //    (`10.188.88.1:<echo_port>`) via EasyTier v2.7.2's userspace `smoltcp` proxy engine.
        let echo_listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind local TCP echo responder");
        let echo_port = echo_listener.local_addr().unwrap().port();
        let echo_task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = echo_listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = [0u8; 1024];
                    if let Ok(n) = stream.read(&mut buf).await
                        && n > 0
                    {
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let reply = format!("EASYTIER_MESH_PONG:{}", req.trim());
                        let _ = stream.write_all(reply.as_bytes()).await;
                        let _ = stream.shutdown().await;
                    }
                });
            }
        });

        // Reserve ephemeral localhost ports for Node B's `port_forward` and `socks5_proxy`.
        let pf_port = {
            let tmp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            tmp.local_addr().unwrap().port()
        };
        let socks_port = {
            let tmp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            tmp.local_addr().unwrap().port()
        };

        let driver_a = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-e2e-dataplane-a-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            false,
        );
        // Exercise `compact_mobile = true` (`EngineManager::auto_mobile` on iOS & HarmonyOS) on
        // Node B to guarantee `port_forwards` + `socks5_proxy` gateway works on mobile/OHOS too!
        let driver_b = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-e2e-dataplane-b-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            true,
        );

        // 2. Start Node A (`10.188.88.1/24`, AES-GCM encrypted, `no_tun = true`, `use_smoltcp = true`)
        //    listening on real localhost TCP (`tcp://127.0.0.1:0`) and UDP (`udp://127.0.0.1:0`).
        let mut cfg_a = make_isolated_test_profile(
            "dataplane-hub-a",
            "e2e-hub-a",
            "10.188.88.1/24",
            Vec::new(),
        );
        cfg_a.network_name = "eazytier-e2e-dataplane-mesh".to_string();
        cfg_a.network_secret = Some("eazytier-e2e-secret-2026".to_string());
        cfg_a.flags.enable_encryption = true;
        cfg_a.flags.use_smoltcp = true;
        cfg_a.listeners = Some(vec![
            "tcp://127.0.0.1:0".to_string(),
            "udp://127.0.0.1:0".to_string(),
        ]);
        let toml_a = generate_toml(&cfg_a, false);
        driver_a
            .start_instance(&cfg_a, &toml_a, None)
            .await
            .expect("Node A starts");

        // Discover Node A's actual OS-bound TCP port from live telemetry.
        let mut node_a_tcp_uri = None;
        for _ in 0..40 {
            let map = driver_a.collect_info(&[cfg_a.instance_id]).await.unwrap();
            if let Some(ia) = map.get(&cfg_a.instance_id)
                && let Some(uri) = ia
                    .node_info
                    .listeners
                    .iter()
                    .find(|u| u.starts_with("tcp://127.0.0.1:"))
            {
                node_a_tcp_uri = Some(uri.clone());
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let node_a_tcp_uri = node_a_tcp_uri.expect("Node A bound real TCP listener");

        // 3. Start Node B with DHCP (`DhcpMode::Enabled`) + real `port_forward` (`127.0.0.1:pf_port`
        //    -> `10.188.88.1:echo_port`) + real `socks5_proxy` (`socks5://127.0.0.1:socks_port`),
        //    connecting over real TCP socket to Node A!
        let mut cfg_b = make_isolated_test_profile(
            "dataplane-client-b",
            "e2e-client-b",
            "10.188.88.2/24",
            vec![PeerConfig::new(node_a_tcp_uri)],
        );
        cfg_b.network_name = "eazytier-e2e-dataplane-mesh".to_string();
        cfg_b.network_secret = Some("eazytier-e2e-secret-2026".to_string());
        cfg_b.dhcp = DhcpMode::Enabled;
        cfg_b.ipv4 = None;
        cfg_b.flags.enable_encryption = true;
        cfg_b.flags.use_smoltcp = true;
        cfg_b.port_forwards = vec![PortForwardConfig {
            proto: PortForwardProto::Tcp,
            bind_ip: "127.0.0.1".to_string(),
            bind_port: pf_port,
            dst_ip: "10.188.88.1".to_string(),
            dst_port: echo_port,
            comment: Some("e2e-tcp-forward".to_string()),
        }];
        cfg_b.socks5_proxy = Some(format!("socks5://127.0.0.1:{socks_port}"));
        let toml_b = generate_toml(&cfg_b, false);
        driver_b
            .start_instance(&cfg_b, &toml_b, None)
            .await
            .expect("Node B starts");

        // 4. Wait for real P2P handshake AND distributed DHCP IPv4 lease (`10.188.88.x/24`) on Node B!
        let mut leased_ip_b = None;
        for _ in 0..120 {
            let map_a = driver_a.collect_info(&[cfg_a.instance_id]).await.unwrap();
            let map_b = driver_b.collect_info(&[cfg_b.instance_id]).await.unwrap();
            if let (Some(ia), Some(ib)) = (map_a.get(&cfg_a.instance_id), map_b.get(&cfg_b.instance_id))
            {
                let has_peer_on_b = ib
                    .peers
                    .iter()
                    .any(|p| p.hostname == "e2e-hub-a" && matches!(p.route_kind, RouteKind::P2p));
                let has_peer_on_a = ia.peers.iter().any(|p| p.hostname == "e2e-client-b");
                if has_peer_on_a
                    && has_peer_on_b
                    && let Some(ref vip) = ib.node_info.virtual_ipv4
                    && vip.starts_with("10.188.88.")
                {
                    leased_ip_b = Some(vip.clone());
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let leased_ip_b =
            leased_ip_b.expect("Node B must complete P2P handshake and receive DHCP 10.188.88.x/24");
        assert!(leased_ip_b.starts_with("10.188.88."));

        // 5. Send REAL TCP payload bytes through Node B's EasyTier `port_forward`
        //    (`127.0.0.1:pf_port` -> encrypted EasyTier mesh -> `10.188.88.1:echo_port` on Node A)!
        let mut pf_reply = String::new();
        for attempt in 0..20 {
            if let Ok(mut stream) =
                tokio::net::TcpStream::connect(("127.0.0.1", pf_port)).await
            {
                stream
                    .write_all(b"REAL_PACKET_VIA_PORT_FORWARD\n")
                    .await
                    .unwrap();
                let mut buf = Vec::new();
                if tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut buf))
                    .await
                    .is_ok()
                    && !buf.is_empty()
                {
                    pf_reply = String::from_utf8_lossy(&buf).to_string();
                    break;
                }
            }
            assert!(attempt < 19, "EasyTier port_forward TCP data plane did not respond");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(
            pf_reply,
            "EASYTIER_MESH_PONG:REAL_PACKET_VIA_PORT_FORWARD"
        );

        // 6. Also send REAL TCP payload bytes through Node B's EasyTier RFC 1928 `socks5_proxy`
        //    (`127.0.0.1:socks_port` -> CONNECT `10.188.88.1:echo_port` -> encrypted mesh -> Node A)!
        let mut s5 = tokio::net::TcpStream::connect(("127.0.0.1", socks_port))
            .await
            .expect("connect to Node B EasyTier SOCKS5 proxy");
        s5.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
        let mut greeting = [0u8; 2];
        s5.read_exact(&mut greeting).await.unwrap();
        assert_eq!(greeting, [0x05, 0x00]);

        let mut connect_req = vec![0x05, 0x01, 0x00, 0x01, 10, 188, 88, 1];
        connect_req.extend_from_slice(&echo_port.to_be_bytes());
        s5.write_all(&connect_req).await.unwrap();
        let mut connect_resp = [0u8; 10];
        s5.read_exact(&mut connect_resp).await.unwrap();
        assert_eq!(connect_resp[0], 0x05);
        assert_eq!(connect_resp[1], 0x00, "SOCKS5 CONNECT to 10.188.88.1 must succeed");

        s5.write_all(b"REAL_PACKET_VIA_SOCKS5\n").await.unwrap();
        let mut s5_buf = Vec::new();
        tokio::time::timeout(Duration::from_secs(3), s5.read_to_end(&mut s5_buf))
            .await
            .expect("SOCKS5 read timeout")
            .expect("SOCKS5 read ok");
        assert_eq!(
            String::from_utf8_lossy(&s5_buf),
            "EASYTIER_MESH_PONG:REAL_PACKET_VIA_SOCKS5"
        );

        // 7. Assert live telemetry counters (`rx_bytes > 0`, `tx_bytes > 0`, `path_latency_ms > 0`)!
        let final_map_a = driver_a.collect_info(&[cfg_a.instance_id]).await.unwrap();
        let final_map_b = driver_b.collect_info(&[cfg_b.instance_id]).await.unwrap();
        let info_a_final = final_map_a.get(&cfg_a.instance_id).unwrap();
        let info_b_final = final_map_b.get(&cfg_b.instance_id).unwrap();
        let peer_hub_on_b = info_b_final
            .peers
            .iter()
            .find(|p| p.hostname == "e2e-hub-a")
            .expect("hub peer on Node B");
        let peer_client_on_a = info_a_final
            .peers
            .iter()
            .find(|p| p.hostname == "e2e-client-b")
            .expect("client peer on Node A");

        assert!(
            peer_hub_on_b.rx_bytes > 0 && peer_hub_on_b.tx_bytes > 0,
            "expected nonzero RX/TX bytes on Node B peer stats, got rx={} tx={}",
            peer_hub_on_b.rx_bytes,
            peer_hub_on_b.tx_bytes
        );
        assert!(
            peer_client_on_a.rx_bytes > 0 && peer_client_on_a.tx_bytes > 0,
            "expected nonzero RX/TX bytes on Node A peer stats, got rx={} tx={}",
            peer_client_on_a.rx_bytes,
            peer_client_on_a.tx_bytes
        );
        assert!(
            peer_hub_on_b.path_latency_ms > 0.0,
            "expected real nonzero RTT on Node B -> Hub peer, got {}",
            peer_hub_on_b.path_latency_ms
        );

        echo_task.abort();
        driver_b.stop_instance(cfg_b.instance_id).await.unwrap();
        driver_a.stop_instance(cfg_a.instance_id).await.unwrap();
    }

    #[tokio::test]
    async fn occupied_listener_port_falls_back_to_ephemeral_instead_of_eaddrinuse() {
        let occupied = std::net::TcpListener::bind("127.0.0.1:0").expect("bind occupied port");
        let occupied_port = occupied.local_addr().unwrap().port();

        let driver = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-port-fallback-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            false,
        );
        let mut cfg = make_isolated_test_profile(
            "port-fallback-node",
            "fallback-host",
            "10.177.77.1/24",
            Vec::new(),
        );
        cfg.listeners = Some(vec![format!("tcp://127.0.0.1:{occupied_port}")]);
        let toml = generate_toml(&cfg, false);

        driver
            .start_instance(&cfg, &toml, None)
            .await
            .expect("instance starts cleanly via ephemeral fallback despite occupied TCP port");

        let mut actual_port = None;
        for _ in 0..30 {
            let map = driver.collect_info(&[cfg.instance_id]).await.unwrap();
            if let Some(info) = map.get(&cfg.instance_id)
                && let Some(uri) = info
                    .node_info
                    .listeners
                    .iter()
                    .find(|u| u.starts_with("tcp://127.0.0.1:"))
                && let Ok(parsed) = url::Url::parse(uri)
                && let Some(p) = parsed.port()
            {
                actual_port = Some(p);
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let actual_port = actual_port.expect("bound ephemeral TCP port");
        assert_ne!(actual_port, 0);
        assert_ne!(actual_port, occupied_port);

        driver.stop_instance(cfg.instance_id).await.unwrap();
        drop(occupied);
    }

    #[tokio::test]
    async fn three_node_mac_and_two_harmonyos_peers_form_full_mesh_dhcp_and_cross_node_dataplane() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        // Start two local TCP responders: one hosted behind Mac Hub (`10.188.99.1`),
        // and one hosted behind HarmonyOS Phone (`ALN-AL00`, dynamically DHCP-leased `10.188.99.x`).
        let spawn_responder = |tag: &'static str| async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let task = tokio::spawn(async move {
                loop {
                    let Ok((mut s, _)) = listener.accept().await else {
                        break;
                    };
                    tokio::spawn(async move {
                        let mut b = [0u8; 256];
                        if let Ok(n) = s.read(&mut b).await
                            && n > 0
                        {
                            let msg = String::from_utf8_lossy(&b[..n]);
                            let out = format!("{tag}_PONG:{}", msg.trim());
                            let _ = s.write_all(out.as_bytes()).await;
                            let _ = s.shutdown().await;
                        }
                    });
                }
            });
            (port, task)
        };

        let (mac_echo_port, mac_echo_task) = spawn_responder("MAC_HUB").await;
        let (phone_echo_port, phone_echo_task) = spawn_responder("OHOS_PHONE").await;

        let driver_mac = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-3node-mac-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            false,
        );
        let driver_phone = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-3node-phone-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            true,
        );
        let driver_2in1 = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-3node-2in1-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            true,
        );

        // 1. Mac Hub (`10.188.99.1/24`)
        let mut cfg_mac = make_isolated_test_profile(
            "mac-hub",
            "macbook-pro",
            "10.188.99.1/24",
            Vec::new(),
        );
        cfg_mac.network_name = "et-3device-mesh".to_string();
        cfg_mac.network_secret = Some("et-3device-secret-2026".to_string());
        cfg_mac.flags.enable_encryption = true;
        cfg_mac.flags.use_smoltcp = true;
        cfg_mac.listeners = Some(vec!["tcp://127.0.0.1:0".to_string()]);
        driver_mac
            .start_instance(&cfg_mac, &generate_toml(&cfg_mac, false), None)
            .await
            .expect("Mac hub starts");

        let mut mac_tcp_uri = None;
        for _ in 0..40 {
            let map = driver_mac.collect_info(&[cfg_mac.instance_id]).await.unwrap();
            if let Some(im) = map.get(&cfg_mac.instance_id)
                && let Some(u) = im
                    .node_info
                    .listeners
                    .iter()
                    .find(|u| u.starts_with("tcp://127.0.0.1:"))
            {
                mac_tcp_uri = Some(u.clone());
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let mac_tcp_uri = mac_tcp_uri.expect("Mac hub TCP listener");

        // 2. HarmonyOS Phone (`harmonyos-aln-al00`, DHCP) + SOCKS5
        let phone_socks_port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut cfg_phone = make_isolated_test_profile(
            "ohos-phone",
            "harmonyos-aln-al00",
            "10.188.99.2/24",
            vec![PeerConfig::new(mac_tcp_uri.clone())],
        );
        cfg_phone.network_name = "et-3device-mesh".to_string();
        cfg_phone.network_secret = Some("et-3device-secret-2026".to_string());
        cfg_phone.dhcp = DhcpMode::Enabled;
        cfg_phone.ipv4 = None;
        cfg_phone.flags.enable_encryption = true;
        cfg_phone.flags.use_smoltcp = true;
        cfg_phone.socks5_proxy = Some(format!("socks5://127.0.0.1:{phone_socks_port}"));
        driver_phone
            .start_instance(&cfg_phone, &generate_toml(&cfg_phone, false), None)
            .await
            .expect("HarmonyOS Phone starts");

        // 3. HarmonyOS 2-in-1 (`harmonyos-had-w24`, DHCP) + SOCKS5
        let pc_socks_port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut cfg_2in1 = make_isolated_test_profile(
            "ohos-2in1",
            "harmonyos-had-w24",
            "10.188.99.3/24",
            vec![PeerConfig::new(mac_tcp_uri)],
        );
        cfg_2in1.network_name = "et-3device-mesh".to_string();
        cfg_2in1.network_secret = Some("et-3device-secret-2026".to_string());
        cfg_2in1.dhcp = DhcpMode::Enabled;
        cfg_2in1.ipv4 = None;
        cfg_2in1.flags.enable_encryption = true;
        cfg_2in1.flags.use_smoltcp = true;
        cfg_2in1.socks5_proxy = Some(format!("socks5://127.0.0.1:{pc_socks_port}"));
        driver_2in1
            .start_instance(&cfg_2in1, &generate_toml(&cfg_2in1, false), None)
            .await
            .expect("HarmonyOS 2-in-1 starts");

        // 4. Wait for full 3-node mesh convergence: ALL 3 nodes see BOTH other remote peers,
        //    report `HealthState::Healthy`, and Phone + 2-in-1 receive distinct DHCP IPs!
        let mut phone_vip = None;
        let mut pc_vip = None;
        for _ in 0..160 {
            let mm = driver_mac.collect_info(&[cfg_mac.instance_id]).await.unwrap();
            let mp = driver_phone.collect_info(&[cfg_phone.instance_id]).await.unwrap();
            let mc = driver_2in1.collect_info(&[cfg_2in1.instance_id]).await.unwrap();
            if let (Some(im), Some(ip), Some(ic)) = (
                mm.get(&cfg_mac.instance_id),
                mp.get(&cfg_phone.instance_id),
                mc.get(&cfg_2in1.instance_id),
            ) {
                let mac_remotes = im
                    .peers
                    .iter()
                    .filter(|p| !matches!(p.route_kind, RouteKind::Local))
                    .count();
                let phone_remotes = ip
                    .peers
                    .iter()
                    .filter(|p| !matches!(p.route_kind, RouteKind::Local))
                    .count();
                let pc_remotes = ic
                    .peers
                    .iter()
                    .filter(|p| !matches!(p.route_kind, RouteKind::Local))
                    .count();
                if mac_remotes == 2
                    && phone_remotes == 2
                    && pc_remotes == 2
                    && let (Some(vp), Some(vc)) = (
                        ip.node_info.virtual_ipv4.as_deref(),
                        ic.node_info.virtual_ipv4.as_deref(),
                    )
                    && vp.starts_with("10.188.99.")
                    && vc.starts_with("10.188.99.")
                    && vp != vc
                {
                    assert_eq!(
                        ip.state,
                        ConnectionState::Connected {
                            health: HealthState::Healthy
                        }
                    );
                    assert_eq!(
                        ic.state,
                        ConnectionState::Connected {
                            health: HealthState::Healthy
                        }
                    );
                    phone_vip = Some(vp.split('/').next().unwrap().to_string());
                    pc_vip = Some(vc.split('/').next().unwrap().to_string());
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let phone_vip = phone_vip.expect("HarmonyOS Phone converged in 3-node mesh with DHCP IP");
        let pc_vip = pc_vip.expect("HarmonyOS 2-in-1 converged in 3-node mesh with distinct DHCP IP");
        assert_ne!(phone_vip, pc_vip);
        assert_ne!(phone_vip, "10.188.99.1");
        assert_ne!(pc_vip, "10.188.99.1");

        // Helper for SOCKS5 TCP roundtrip to any virtual IPv4 in the 3-node mesh.
        let socks5_request = |socks_port: u16, dst_ipv4: [u8; 4], dst_port: u16, payload: &'static [u8]| async move {
            let mut s = tokio::net::TcpStream::connect(("127.0.0.1", socks_port))
                .await
                .unwrap();
            s.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
            let mut g = [0u8; 2];
            s.read_exact(&mut g).await.unwrap();
            assert_eq!(g, [0x05, 0x00]);
            let mut req = vec![0x05, 0x01, 0x00, 0x01];
            req.extend_from_slice(&dst_ipv4);
            req.extend_from_slice(&dst_port.to_be_bytes());
            s.write_all(&req).await.unwrap();
            let mut resp = [0u8; 10];
            s.read_exact(&mut resp).await.unwrap();
            assert_eq!(resp[1], 0x00, "SOCKS5 connect to {dst_ipv4:?}:{dst_port} succeeded");
            s.write_all(payload).await.unwrap();
            let mut out = Vec::new();
            tokio::time::timeout(Duration::from_secs(3), s.read_to_end(&mut out))
                .await
                .unwrap()
                .unwrap();
            String::from_utf8_lossy(&out).to_string()
        };

        // 5. Phone -> Mac (`10.188.99.1`), 2-in-1 -> Mac (`10.188.99.1`), AND 2-in-1 -> Phone (`phone_vip`)!
        let r1 = socks5_request(phone_socks_port, [10, 188, 99, 1], mac_echo_port, b"FROM_PHONE\n").await;
        assert_eq!(r1, "MAC_HUB_PONG:FROM_PHONE");

        let r2 = socks5_request(pc_socks_port, [10, 188, 99, 1], mac_echo_port, b"FROM_2IN1\n").await;
        assert_eq!(r2, "MAC_HUB_PONG:FROM_2IN1");

        let phone_octets: [u8; 4] = phone_vip
            .parse::<std::net::Ipv4Addr>()
            .unwrap()
            .octets();
        let r3 = socks5_request(pc_socks_port, phone_octets, phone_echo_port, b"2IN1_TO_PHONE\n").await;
        assert_eq!(r3, "OHOS_PHONE_PONG:2IN1_TO_PHONE");

        mac_echo_task.abort();
        phone_echo_task.abort();
        driver_2in1.stop_instance(cfg_2in1.instance_id).await.unwrap();
        driver_phone.stop_instance(cfg_phone.instance_id).await.unwrap();
        driver_mac.stop_instance(cfg_mac.instance_id).await.unwrap();
    }

    #[tokio::test]
    async fn first_node_with_zero_online_peers_reports_healthy_instead_of_stuck_reconnecting() {
        let driver = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-zero-peer-healthy-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            true,
        );
        // Reserve and close a port so the configured bootstrap peer currently has 0 online nodes
        // (matching a user launching the 1st device of their virtual network!).
        let offline_port = {
            let tmp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            tmp.local_addr().unwrap().port()
        };
        let mut cfg = make_isolated_test_profile(
            "first-device-node",
            "ohos-first-device",
            "10.155.55.1/24",
            vec![PeerConfig::new(format!("tcp://127.0.0.1:{offline_port}"))],
        );
        cfg.listeners = Some(Vec::new());
        let toml = generate_toml(&cfg, false);

        driver
            .start_instance(&cfg, &toml, None)
            .await
            .expect("first node starts cleanly");

        let map = driver.collect_info(&[cfg.instance_id]).await.unwrap();
        let info = map.get(&cfg.instance_id).expect("running info");
        assert_eq!(
            info.state,
            ConnectionState::Connected {
                health: HealthState::Healthy
            },
            "0 online remote peers must report Healthy rather than stuck Reconnecting/Degraded"
        );

        driver.stop_instance(cfg.instance_id).await.unwrap();
    }

    #[tokio::test]
    async fn two_instances_form_healthy_mesh_and_forward_traffic_via_official_shared_relay_node() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        assert!(
            NetworkConfig::new_blank("official-blank").peers.is_empty(),
            "official EasyTier v2.7.2 blank config must have zero preset/snapshot peer URIs"
        );

        // Spawn a real TCP responder hosted behind Client A's userspace smoltcp stack.
        let echo_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let a_echo_port = echo_listener.local_addr().unwrap().port();
        let echo_task = tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = echo_listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut b = [0u8; 256];
                    if let Ok(n) = s.read(&mut b).await
                        && n > 0
                    {
                        let msg = String::from_utf8_lossy(&b[..n]);
                        let out = format!("OFFICIAL_RELAY_PONG:{}", msg.trim());
                        let _ = s.write_all(out.as_bytes()).await;
                        let _ = s.shutdown().await;
                    }
                });
            }
        });

        let driver_relay = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-official-relay-s-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            false,
        );
        let driver_a = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-official-client-a-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            true,
        );
        let driver_b = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-official-client-b-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            true,
        );

        // 1. Instance S: Official EasyTier Shared/Public Relay Server (foreign network, `relay_network_whitelist = "*"`)
        let mut cfg_relay = NetworkConfig::new_blank("et-public-relay-host");
        cfg_relay.instance_name = "relay-server-s".to_string();
        cfg_relay.hostname = Some("shared-relay-s".to_string());
        cfg_relay.network_secret = Some("relay-host-secret".to_string());
        cfg_relay.dhcp = DhcpMode::Disabled;
        cfg_relay.ipv4 = None;
        cfg_relay.listeners = Some(vec!["tcp://127.0.0.1:0".to_string()]);
        cfg_relay.flags.enable_tun = false;
        cfg_relay.flags.use_smoltcp = true;
        cfg_relay.flags.private_mode = false;
        cfg_relay.flags.enable_relay_data = true;
        cfg_relay.flags.relay_network_whitelist = "*".to_string();
        cfg_relay.flags.enable_relay_foreign_network_kcp = true;
        cfg_relay.flags.enable_ipv6 = false;
        cfg_relay.flags.enable_upnp = false;

        driver_relay
            .start_instance(&cfg_relay, &generate_toml(&cfg_relay, false), None)
            .await
            .expect("Shared Relay Instance S starts");

        let mut relay_tcp_uri = None;
        for _ in 0..50 {
            let map = driver_relay
                .collect_info(&[cfg_relay.instance_id])
                .await
                .unwrap();
            if let Some(ir) = map.get(&cfg_relay.instance_id)
                && let Some(u) = ir
                    .node_info
                    .listeners
                    .iter()
                    .find(|u| u.starts_with("tcp://127.0.0.1:"))
            {
                relay_tcp_uri = Some(u.clone());
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let relay_tcp_uri = relay_tcp_uri.expect("Shared Relay S bound TCP listener");

        // 2. Instance A & Instance B: User's private mesh (`user-private-mesh`), zero local listeners
        //    and P2P disabled so discovery & encrypted data forwarding MUST traverse Relay S!
        let unique_suffix = &Uuid::new_v4().simple().to_string()[..8];
        let user_net_name = format!("user-private-mesh-{unique_suffix}");
        let user_secret = format!("user-sec-{unique_suffix}");

        let b_socks_port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();

        let build_client = |inst_name: &str, host_name: &str, socks_port: Option<u16>| {
            let mut cfg = NetworkConfig::new_blank(&user_net_name);
            cfg.instance_name = inst_name.to_string();
            cfg.hostname = Some(host_name.to_string());
            cfg.network_name = user_net_name.clone();
            cfg.network_secret = Some(user_secret.clone());
            cfg.dhcp = DhcpMode::Enabled;
            cfg.ipv4 = None;
            cfg.peers = vec![PeerConfig::new(relay_tcp_uri.clone())];
            cfg.listeners = Some(Vec::new());
            cfg.flags.p2p_mode = crate::config::P2pMode::Disabled;
            cfg.flags.enable_udp_hole_punching = false;
            cfg.flags.enable_tcp_hole_punching = false;
            cfg.flags.enable_tun = false;
            cfg.flags.use_smoltcp = true;
            cfg.flags.private_mode = false;
            cfg.flags.enable_ipv6 = false;
            cfg.flags.enable_upnp = false;
            if let Some(sp) = socks_port {
                cfg.socks5_proxy = Some(format!("socks5://127.0.0.1:{sp}"));
            }
            cfg
        };

        let cfg_a = build_client("shared-peer-a", "ohos-shared-a", None);
        let cfg_b = build_client("shared-peer-b", "macos-shared-b", Some(b_socks_port));

        driver_a
            .start_instance(&cfg_a, &generate_toml(&cfg_a, false), None)
            .await
            .expect("Client A starts");
        driver_b
            .start_instance(&cfg_b, &generate_toml(&cfg_b, false), None)
            .await
            .expect("Client B starts");

        let mut converged = None;
        for _ in 0..200 {
            let ma = driver_a.collect_info(&[cfg_a.instance_id]).await.unwrap();
            let mb = driver_b.collect_info(&[cfg_b.instance_id]).await.unwrap();
            if let (Some(ia), Some(ib)) = (ma.get(&cfg_a.instance_id), mb.get(&cfg_b.instance_id))
            {
                let saw_b_on_a = ia.peers.iter().any(|p| p.hostname == "macos-shared-b");
                let saw_a_on_b = ib.peers.iter().any(|p| p.hostname == "ohos-shared-a");
                if saw_b_on_a
                    && saw_a_on_b
                    && let (Some(ipa), Some(ipb)) = (
                        ia.node_info.virtual_ipv4.as_deref(),
                        ib.node_info.virtual_ipv4.as_deref(),
                    )
                    && ipa != ipb
                {
                    converged = Some((
                        ia.clone(),
                        ib.clone(),
                        ipa.split('/').next().unwrap().to_string(),
                        ipb.split('/').next().unwrap().to_string(),
                    ));
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        let (info_a, info_b, vip_a, vip_b) = converged.unwrap_or_else(|| {
            panic!("Clients A and B failed to discover each other via official shared relay {relay_tcp_uri}")
        });

        assert_ne!(vip_a, vip_b);
        assert_eq!(
            info_a.state,
            ConnectionState::Connected {
                health: HealthState::Healthy
            }
        );
        assert_eq!(
            info_b.state,
            ConnectionState::Connected {
                health: HealthState::Healthy
            }
        );

        // 3. Verify real encrypted TCP data-plane forwarding from Client B -> Relay S -> Client A!
        let a_octets: [u8; 4] = vip_a.parse::<std::net::Ipv4Addr>().unwrap().octets();
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", b_socks_port))
            .await
            .unwrap();
        s.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
        let mut greet = [0u8; 2];
        s.read_exact(&mut greet).await.unwrap();
        assert_eq!(greet, [0x05, 0x00]);
        let mut req = vec![0x05, 0x01, 0x00, 0x01];
        req.extend_from_slice(&a_octets);
        req.extend_from_slice(&a_echo_port.to_be_bytes());
        s.write_all(&req).await.unwrap();
        let mut resp = [0u8; 10];
        s.read_exact(&mut resp).await.unwrap();
        assert_eq!(resp[1], 0x00, "SOCKS5 connect over shared relay succeeded");
        s.write_all(b"OFFICIAL_SHARED_RELAY_DATA\n").await.unwrap();
        let mut out = Vec::new();
        tokio::time::timeout(Duration::from_secs(4), s.read_to_end(&mut out))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out),
            "OFFICIAL_RELAY_PONG:OFFICIAL_SHARED_RELAY_DATA"
        );

        echo_task.abort();
        driver_b.stop_instance(cfg_b.instance_id).await.unwrap();
        driver_a.stop_instance(cfg_a.instance_id).await.unwrap();
        driver_relay
            .stop_instance(cfg_relay.instance_id)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn two_instances_importing_identical_shared_link_with_self_peer_mutually_discover_each_other() {
        use crate::share_codec::{ShareOptions, decode_easytier_uri, encode_easytier_uri};

        // Reserve a free localhost port to act as the shared profile's listener & bootstrap peer
        // (simulating Mac `192.168.3.28:11010` + HarmonyOS importing the EXACT SAME `easytier://` link!).
        let shared_port = {
            let tmp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            tmp.local_addr().unwrap().port()
        };

        let mut base = NetworkConfig::new_blank("eazytier-lan");
        base.network_secret = Some("eazytier-2026".to_string());
        base.dhcp = DhcpMode::Enabled;
        base.ipv4 = None;
        base.listeners = Some(vec![format!("tcp://0.0.0.0:{shared_port}")]);
        base.peers = vec![PeerConfig::new(format!("tcp://127.0.0.1:{shared_port}"))];
        base.flags.enable_tun = false;
        base.flags.use_smoltcp = true;
        base.flags.enable_ipv6 = false;
        base.flags.enable_upnp = false;

        // Encode ONE identical `easytier://v1/...` URI and decode it on BOTH devices!
        let shared_uri = encode_easytier_uri(
            &base,
            ShareOptions {
                strip_device_local: true,
                include_secrets: true,
            },
        )
        .expect("encode shared link");

        let mut cfg_mac = decode_easytier_uri(&shared_uri).expect("Mac imports shared link");
        cfg_mac.instance_id = Uuid::new_v4();
        cfg_mac.hostname = Some("mac-lan-host".to_string());

        let mut cfg_ohos = decode_easytier_uri(&shared_uri).expect("HarmonyOS imports shared link");
        cfg_ohos.instance_id = Uuid::new_v4();
        cfg_ohos.hostname = Some("ohos-lan-peer".to_string());

        let driver_mac = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-same-link-mac-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            false,
        );
        let driver_ohos = EmbeddedEasyTierDriver::new(
            std::env::temp_dir().join(format!("et-same-link-ohos-{}", Uuid::new_v4())),
            "127.0.0.1:0".to_string(),
            None,
            true,
        );

        // 1. Mac starts first: binds `0.0.0.0:<shared_port>` and cleanly strips self-peer `127.0.0.1:<shared_port>`!
        driver_mac
            .start_instance(&cfg_mac, &generate_toml(&cfg_mac, false), None)
            .await
            .expect("Mac starts with self-peer in shared profile");
        assert_eq!(
            cfg_mac.peers.len(),
            1,
            "stored profile on disk retains peer URI for sharing"
        );
        for _ in 0..40 {
            let mm = driver_mac.collect_info(&[cfg_mac.instance_id]).await.unwrap();
            if mm
                .get(&cfg_mac.instance_id)
                .is_some_and(|im| !im.node_info.listeners.is_empty())
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        // Verify a non-local peer IP (e.g. remote LAN/WAN device `198.51.100.10`) is NEVER stripped.
        assert!(
            !is_ip_assigned_to_this_device("198.51.100.10".parse().unwrap()),
            "remote IP must never be treated as self-assigned"
        );

        // 2. HarmonyOS starts with the exact same profile: connects to `<shared_port>`!
        driver_ohos
            .start_instance(&cfg_ohos, &generate_toml(&cfg_ohos, false), None)
            .await
            .expect("HarmonyOS starts with identical shared profile");

        let mut converged = false;
        for _ in 0..220 {
            let mm = driver_mac.collect_info(&[cfg_mac.instance_id]).await.unwrap();
            let mo = driver_ohos.collect_info(&[cfg_ohos.instance_id]).await.unwrap();
            if let (Some(im), Some(io)) = (mm.get(&cfg_mac.instance_id), mo.get(&cfg_ohos.instance_id)) {
                let mac_sees_ohos = im.peers.iter().any(|p| p.hostname == "ohos-lan-peer");
                let ohos_sees_mac = io.peers.iter().any(|p| p.hostname == "mac-lan-host");
                if mac_sees_ohos
                    && ohos_sees_mac
                    && let (Some(ip_m), Some(ip_o)) = (
                        im.node_info.virtual_ipv4.as_deref(),
                        io.node_info.virtual_ipv4.as_deref(),
                    )
                    && ip_m != ip_o
                {
                    assert_eq!(
                        im.state,
                        ConnectionState::Connected {
                            health: HealthState::Healthy
                        }
                    );
                    assert_eq!(
                        io.state,
                        ConnectionState::Connected {
                            health: HealthState::Healthy
                        }
                    );
                    // Verify Mac stripped its self-peer connector (0 failed self-connectors!).
                    assert!(
                        im.connectors.is_empty(),
                        "Mac should strip self-referential connector, got {:?}",
                        im.connectors
                    );
                    converged = true;
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        if !converged {
            let mm = driver_mac.collect_info(&[cfg_mac.instance_id]).await.unwrap();
            let mo = driver_ohos.collect_info(&[cfg_ohos.instance_id]).await.unwrap();
            panic!(
                "Two devices importing identical easytier:// link failed to mutually discover each other:\nMAC={:?}\nOHOS={:?}",
                mm.get(&cfg_mac.instance_id),
                mo.get(&cfg_ohos.instance_id),
            );
        }

        driver_ohos.stop_instance(cfg_ohos.instance_id).await.unwrap();
        driver_mac.stop_instance(cfg_mac.instance_id).await.unwrap();
    }
}
