//! Pluggable 6-platform `EngineDriver` trait, Desktop `ProcessCliDriver` (`easytier-core` /
//! `easytier-cli` + Service + Remote RPC), `MobileTunBridgeDriver` (Android/iOS/HarmonyOS),
//! and rich honest `SimulatedDriver` fallback.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
))]
use anyhow::Context;
use anyhow::{Result, bail};
use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::config::{NetworkConfig, VpnPortalClientConfig};
use crate::model::{
    AclRuleStat, AclStats, ConnectionState, ConnectorInfo, ConnectorStatus, EventKind,
    EventLogEntry, HealthState, LogEntry, LogLevel, LogSource, LogStore, NatType, NodeInfo,
    OsTunRouteStatus, PeerConnFecStats, PeerConnInfo, PeerRoutePair, RouteKind,
    RunningInstanceInfo, SubnetRouteEntry, TcpProxyEntry, TcpProxyState, TcpProxyTransport,
    VpnPortalClientInfo, VpnPortalClientState, VpnPortalInfo,
};
use crate::share_codec::{generate_wireguard_client_conf, generate_x25519_keypair};
use crate::toml_codec::generate_toml;

/// Identifies which runtime engine implementation is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineDriverKind {
    ProcessCli,
    RemoteRpc,
    EmbeddedCore,
    MobileTunBridge,
    SimulatedPreview,
}

impl EngineDriverKind {
    pub fn is_simulated(self) -> bool {
        matches!(self, Self::SimulatedPreview)
    }
}

/// Capabilities exposed by the active `EngineDriver`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriverCapabilities {
    pub supports_multi_instance: bool,
    pub supports_system_service: bool,
    pub supports_remote_rpc: bool,
    pub supports_web_client: bool,
    pub is_simulated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceStatus {
    #[default]
    NotInstalled,
    Stopped,
    Running,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceOp {
    Install {
        config_dir: String,
        rpc_portal: String,
        log_dir: String,
    },
    Uninstall,
    Start,
    Stop,
    Restart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VpnPortalPatchAction {
    Add,
    Remove,
    Clear,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpnPortalClientPatch {
    pub action: VpnPortalPatchAction,
    pub client: Option<VpnPortalClientConfig>,
}

/// Mobile TUN configuration returned to OS VPN services (`Android VpnService` / `iOS NEPacketTunnel` / `HarmonyOS VpnExtensionAbility`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MobileTunConfig {
    pub ipv4_addr: Option<String>,
    pub ipv6_addr: Option<String>,
    pub mtu: u32,
    pub routes: Vec<String>,
    pub dns_servers: Vec<String>,
}

/// Pluggable async runtime driver implemented for Desktop (`ProcessCliDriver`),
/// Mobile (`MobileTunBridgeDriver`), future `--features embedded-core`, and `SimulatedDriver`.
#[async_trait]
pub trait EngineDriver: Send + Sync {
    fn kind(&self) -> EngineDriverKind;
    fn capabilities(&self) -> DriverCapabilities;

    async fn start_instance(
        &self,
        cfg: &NetworkConfig,
        toml_text: &str,
        tun_fd: Option<i32>,
    ) -> Result<()>;

    async fn stop_instance(&self, instance_id: Uuid) -> Result<()>;

    async fn collect_info(
        &self,
        instance_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, RunningInstanceInfo>>;

    async fn get_vpn_portal_info(&self, instance_id: Uuid) -> Result<Option<VpnPortalInfo>>;

    async fn patch_vpn_portal_clients(
        &self,
        instance_id: Uuid,
        patch: VpnPortalClientPatch,
    ) -> Result<()>;

    async fn list_connectors(&self, instance_id: Uuid) -> Result<Vec<ConnectorInfo>>;

    async fn list_mapped_listeners(&self, instance_id: Uuid) -> Result<Vec<String>>;

    async fn list_tcp_proxies(&self, instance_id: Uuid) -> Result<Vec<TcpProxyEntry>>;

    async fn get_acl_stats(&self, instance_id: Uuid) -> Result<AclStats>;

    async fn set_log_level(&self, level: LogLevel) -> Result<()>;

    async fn configure_web_client(&self, config_server_url: Option<&str>) -> Result<bool>;

    async fn is_web_client_connected(&self) -> bool;

    /// Attaches or replaces an OS VPN TUN file descriptor (`tun_fd`) on a running instance
    /// (Android `VpnService`, iOS `NEPacketTunnelProvider`, HarmonyOS `VpnExtensionAbility`).
    async fn attach_tun_fd(&self, _instance_id: Uuid, _tun_fd: i32) -> Result<()> {
        Ok(())
    }

    /// Switches Desktop driver between local Normal/Service mode (`None`) and Remote RPC mode
    /// (`Some("127.0.0.1:15888")` / `Some("tcp://host:15888")`) without spawning local core.
    async fn configure_remote_rpc(&self, _remote_rpc_url: Option<&str>) -> Result<()> {
        Ok(())
    }

    async fn service_status(&self) -> ServiceStatus;

    async fn service_control(&self, op: ServiceOp) -> Result<ServiceStatus>;

    fn drain_logs(&self) -> Vec<LogEntry>;
}

// ============================================================================
// 1. Mobile TUN Bridge Driver (Android / iOS / HarmonyOS)
// ============================================================================

/// Callback hooks supplied by platform native bridges (`VpnService`, `NEPacketTunnelProvider`,
/// or `HarmonyOS VpnExtensionAbility` / `easytier-ohrs`).
pub trait MobileTunCallbacks: Send + Sync {
    fn on_start_tunnel(&self, instance_id: Uuid, toml_text: &str, tun_fd: Option<i32>) -> Result<()>;
    fn on_stop_tunnel(&self, instance_id: Uuid) -> Result<()>;
    fn poll_snapshot(&self, instance_id: Uuid) -> Option<RunningInstanceInfo>;
}

pub struct MobileTunBridgeDriver {
    multi_instance: bool,
    callbacks: Option<Arc<dyn MobileTunCallbacks>>,
    fallback: SimulatedDriver,
}

impl MobileTunBridgeDriver {
    pub fn new(multi_instance: bool, callbacks: Option<Arc<dyn MobileTunCallbacks>>) -> Self {
        Self {
            multi_instance,
            callbacks,
            fallback: SimulatedDriver::new(),
        }
    }
}

#[async_trait]
impl EngineDriver for MobileTunBridgeDriver {
    fn kind(&self) -> EngineDriverKind {
        if self.callbacks.is_some() {
            EngineDriverKind::MobileTunBridge
        } else {
            EngineDriverKind::SimulatedPreview
        }
    }

    fn capabilities(&self) -> DriverCapabilities {
        DriverCapabilities {
            supports_multi_instance: self.multi_instance,
            supports_system_service: false,
            supports_remote_rpc: false,
            supports_web_client: true,
            is_simulated: self.callbacks.is_none(),
        }
    }

    async fn start_instance(
        &self,
        cfg: &NetworkConfig,
        toml_text: &str,
        tun_fd: Option<i32>,
    ) -> Result<()> {
        if let Some(ref cb) = self.callbacks {
            cb.on_start_tunnel(cfg.instance_id, toml_text, tun_fd)?;
        }
        self.fallback.start_instance(cfg, toml_text, tun_fd).await
    }

    async fn stop_instance(&self, instance_id: Uuid) -> Result<()> {
        if let Some(ref cb) = self.callbacks {
            cb.on_stop_tunnel(instance_id)?;
        }
        self.fallback.stop_instance(instance_id).await
    }

    async fn collect_info(
        &self,
        instance_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, RunningInstanceInfo>> {
        let mut map = self.fallback.collect_info(instance_ids).await?;
        if let Some(ref cb) = self.callbacks {
            for id in instance_ids {
                if let Some(live) = cb.poll_snapshot(*id) {
                    map.insert(*id, live);
                }
            }
        }
        Ok(map)
    }

    async fn get_vpn_portal_info(&self, instance_id: Uuid) -> Result<Option<VpnPortalInfo>> {
        self.fallback.get_vpn_portal_info(instance_id).await
    }

    async fn patch_vpn_portal_clients(
        &self,
        instance_id: Uuid,
        patch: VpnPortalClientPatch,
    ) -> Result<()> {
        self.fallback
            .patch_vpn_portal_clients(instance_id, patch)
            .await
    }

    async fn list_connectors(&self, instance_id: Uuid) -> Result<Vec<ConnectorInfo>> {
        self.fallback.list_connectors(instance_id).await
    }

    async fn list_mapped_listeners(&self, instance_id: Uuid) -> Result<Vec<String>> {
        self.fallback.list_mapped_listeners(instance_id).await
    }

    async fn list_tcp_proxies(&self, instance_id: Uuid) -> Result<Vec<TcpProxyEntry>> {
        self.fallback.list_tcp_proxies(instance_id).await
    }

    async fn get_acl_stats(&self, instance_id: Uuid) -> Result<AclStats> {
        self.fallback.get_acl_stats(instance_id).await
    }

    async fn set_log_level(&self, level: LogLevel) -> Result<()> {
        self.fallback.set_log_level(level).await
    }

    async fn configure_web_client(&self, config_server_url: Option<&str>) -> Result<bool> {
        self.fallback.configure_web_client(config_server_url).await
    }

    async fn is_web_client_connected(&self) -> bool {
        self.fallback.is_web_client_connected().await
    }

    async fn service_status(&self) -> ServiceStatus {
        ServiceStatus::Unsupported
    }

    async fn service_control(&self, _op: ServiceOp) -> Result<ServiceStatus> {
        Ok(ServiceStatus::Unsupported)
    }

    fn drain_logs(&self) -> Vec<LogEntry> {
        self.fallback.drain_logs()
    }
}

// ============================================================================
// 2. Desktop Process / CLI / Remote RPC Driver (Windows / macOS / Linux)
// ============================================================================

/// Discovers `easytier-core` and `easytier-cli` executables on Desktop platforms.
pub fn discover_easytier_binaries(custom_dir: Option<&str>) -> Option<(PathBuf, Option<PathBuf>)> {
    #[cfg(not(any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )))]
    {
        let _ = custom_dir;
        None
    }

    #[cfg(any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ))]
    {
        let core_name = if cfg!(windows) {
            "easytier-core.exe"
        } else {
            "easytier-core"
        };
        let cli_name = if cfg!(windows) {
            "easytier-cli.exe"
        } else {
            "easytier-cli"
        };

        let mut search_dirs: Vec<PathBuf> = Vec::new();
        if let Some(dir) = custom_dir
            && !dir.trim().is_empty()
        {
            let p = PathBuf::from(dir.trim());
            if p.is_file() {
                let cli = p.parent().map(|d| d.join(cli_name)).filter(|c| c.is_file());
                return Some((p, cli));
            }
            search_dirs.push(p);
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(parent) = exe.parent()
        {
            search_dirs.push(parent.to_path_buf());
        }
        if let Some(path_env) = std::env::var_os("PATH") {
            search_dirs.extend(std::env::split_paths(&path_env));
        }

        for dir in search_dirs {
            let candidate = dir.join(core_name);
            if candidate.is_file() {
                let cli = dir.join(cli_name);
                return Some((candidate, cli.is_file().then_some(cli)));
            }
        }
        None
    }
}

#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
))]
struct SpawnedProcess {
    child: Option<tokio::process::Child>,
    config_file: Option<PathBuf>,
    rpc_portal: String,
    is_remote: bool,
    started_at: Instant,
    cfg: NetworkConfig,
    toml: String,
    prev_rx_bytes: u64,
    prev_tx_bytes: u64,
    prev_sample_at: Option<Instant>,
}

/// Real Desktop `easytier-core` + `easytier-cli` subprocess, OS Service, and Remote RPC driver.
///
/// Compiles cleanly on all 6 platforms (spawning & OS service commands are `#[cfg]`-gated to
/// Desktop OSes with Windows `CREATE_NO_WINDOW` protection and zero `std::os::unix` imports).
#[cfg_attr(
    not(any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )),
    allow(dead_code)
)]
pub struct ProcessCliDriver {
    core_bin: PathBuf,
    cli_bin: Option<PathBuf>,
    runtime_dir: PathBuf,
    rpc_portal: RwLock<String>,
    remote_rpc_url: RwLock<Option<String>>,
    config_server_url: RwLock<Option<String>>,
    log_level: RwLock<LogLevel>,
    logs: Arc<Mutex<Vec<LogEntry>>>,
    next_log_id: Arc<Mutex<u64>>,
    #[cfg(any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ))]
    processes: RwLock<HashMap<Uuid, SpawnedProcess>>,
}

impl ProcessCliDriver {
    pub fn new(
        core_bin: PathBuf,
        cli_bin: Option<PathBuf>,
        runtime_dir: PathBuf,
        rpc_portal: String,
    ) -> Self {
        Self {
            core_bin,
            cli_bin,
            runtime_dir,
            rpc_portal: RwLock::new(rpc_portal),
            remote_rpc_url: RwLock::new(None),
            config_server_url: RwLock::new(None),
            log_level: RwLock::new(LogLevel::Info),
            logs: Arc::new(Mutex::new(Vec::new())),
            next_log_id: Arc::new(Mutex::new(1)),
            #[cfg(any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            ))]
            processes: RwLock::new(HashMap::new()),
        }
    }

    /// Configures an optional Remote RPC endpoint (`EngineMode::Remote`).
    pub async fn set_remote_rpc_url(&self, url: Option<String>) {
        let normalized = url
            .map(|s| normalize_rpc_endpoint(&s))
            .filter(|s| !s.is_empty());
        *self.remote_rpc_url.write().await = normalized;
    }

    pub async fn remote_rpc_url(&self) -> Option<String> {
        self.remote_rpc_url.read().await.clone()
    }

    #[cfg_attr(
        not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )),
        allow(dead_code)
    )]
    async fn resolve_instance_rpc_portal(&self, instance_id: Uuid) -> Option<String> {
        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        {
            if let Some(p) = self.processes.read().await.get(&instance_id) {
                return Some(p.rpc_portal.clone());
            }
            if let Some(remote) = self.remote_rpc_url.read().await.clone() {
                return Some(remote);
            }
        }
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        let _ = instance_id;
        None
    }

    #[cfg_attr(
        not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )),
        allow(dead_code)
    )]
    fn push_log(&self, level: LogLevel, source: LogSource, instance_id: Option<Uuid>, msg: String) {
        if let (Ok(mut id_guard), Ok(mut logs)) = (self.next_log_id.lock(), self.logs.lock()) {
            let id = *id_guard;
            *id_guard += 1;
            logs.push(LogEntry {
                id,
                timestamp: Utc::now(),
                level,
                source,
                instance_id,
                message: msg,
            });
        }
    }
}

#[async_trait]
impl EngineDriver for ProcessCliDriver {
    fn kind(&self) -> EngineDriverKind {
        EngineDriverKind::ProcessCli
    }

    fn capabilities(&self) -> DriverCapabilities {
        DriverCapabilities {
            supports_multi_instance: true,
            supports_system_service: true,
            supports_remote_rpc: true,
            supports_web_client: true,
            is_simulated: false,
        }
    }

    async fn configure_remote_rpc(&self, remote_rpc_url: Option<&str>) -> Result<()> {
        self.set_remote_rpc_url(remote_rpc_url.map(|s| s.to_string()))
            .await;
        Ok(())
    }

    async fn start_instance(
        &self,
        cfg: &NetworkConfig,
        toml_text: &str,
        _tun_fd: Option<i32>,
    ) -> Result<()> {
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        {
            let _ = (cfg, toml_text);
            bail!("ProcessCliDriver is only supported on Desktop targets");
        }

        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        {
            let inst_id = cfg.instance_id;

            // EngineMode::Remote — attach directly to remote RPC portal without spawning easytier-core!
            if let Some(remote_portal) = self.remote_rpc_url.read().await.clone() {
                self.push_log(
                    LogLevel::Info,
                    LogSource::App,
                    Some(inst_id),
                    format!(
                        "Attached '{}' to Remote RPC {} (no local easytier-core spawned)",
                        cfg.label(),
                        remote_portal
                    ),
                );
                self.processes.write().await.insert(
                    inst_id,
                    SpawnedProcess {
                        child: None,
                        config_file: None,
                        rpc_portal: remote_portal,
                        is_remote: true,
                        started_at: Instant::now(),
                        cfg: cfg.clone(),
                        toml: toml_text.to_string(),
                        prev_rx_bytes: 0,
                        prev_tx_bytes: 0,
                        prev_sample_at: None,
                    },
                );
                return Ok(());
            }

            tokio::fs::create_dir_all(&self.runtime_dir).await?;
            let config_file = self.runtime_dir.join(format!("{}.toml", cfg.instance_id));
            tokio::fs::write(&config_file, toml_text)
                .await
                .with_context(|| {
                    format!("failed to write runtime config {}", config_file.display())
                })?;

            // Allocate unique per-instance `--rpc-portal` port to avoid multi-network collisions
            let base_portal = self.rpc_portal.read().await.clone();
            let used_portals: Vec<String> = self
                .processes
                .read()
                .await
                .iter()
                .filter(|(k, _)| **k != inst_id)
                .map(|(_, v)| v.rpc_portal.clone())
                .collect();
            let portal = allocate_rpc_portal_str(&base_portal, &used_portals);

            let log_level = *self.log_level.read().await;
            let config_server = self.config_server_url.read().await.clone();

            let mut cmd = tokio::process::Command::new(&self.core_bin);
            cmd.arg("-c")
                .arg(&config_file)
                .arg("--rpc-portal")
                .arg(&portal)
                .arg("--console-log-level")
                .arg(log_level.as_str().to_ascii_lowercase());
            for cidr in &cfg.rpc_portal_whitelist {
                cmd.arg("--rpc-portal-whitelist").arg(cidr);
            }
            if let Some(ref url) = config_server
                && !url.trim().is_empty()
            {
                cmd.arg("--config-server").arg(url.trim());
            }

            cmd.stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .kill_on_drop(true);

            #[cfg(windows)]
            {
                // CREATE_NO_WINDOW (0x08000000): prevent console flash on Windows Desktop
                cmd.creation_flags(0x0800_0000);
            }

            let mut child = cmd
                .spawn()
                .with_context(|| format!("failed to spawn {}", self.core_bin.display()))?;

            if let Some(stdout) = child.stdout.take() {
                let logs = self.logs.clone();
                let next_id = self.next_log_id.clone();
                tokio::spawn(async move {
                    use tokio::io::{AsyncBufReadExt, BufReader};
                    let mut lines = BufReader::new(stdout).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let lvl = infer_log_level(&line);
                        if let (Ok(mut ig), Ok(mut lg)) = (next_id.lock(), logs.lock()) {
                            let id = *ig;
                            *ig += 1;
                            lg.push(LogEntry {
                                id,
                                timestamp: Utc::now(),
                                level: lvl,
                                source: LogSource::Core,
                                instance_id: Some(inst_id),
                                message: line,
                            });
                        }
                    }
                });
            }

            // Drain stderr asynchronously so core error output is never lost or pipe-stalled
            if let Some(stderr) = child.stderr.take() {
                let logs = self.logs.clone();
                let next_id = self.next_log_id.clone();
                tokio::spawn(async move {
                    use tokio::io::{AsyncBufReadExt, BufReader};
                    let mut lines = BufReader::new(stderr).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let lvl = infer_stderr_log_level(&line);
                        if let (Ok(mut ig), Ok(mut lg)) = (next_id.lock(), logs.lock()) {
                            let id = *ig;
                            *ig += 1;
                            lg.push(LogEntry {
                                id,
                                timestamp: Utc::now(),
                                level: lvl,
                                source: LogSource::Core,
                                instance_id: Some(inst_id),
                                message: line,
                            });
                        }
                    }
                });
            }

            self.push_log(
                LogLevel::Info,
                LogSource::App,
                Some(inst_id),
                format!("Spawned easytier-core for '{}' on RPC {}", cfg.label(), portal),
            );

            self.processes.write().await.insert(
                inst_id,
                SpawnedProcess {
                    child: Some(child),
                    config_file: Some(config_file),
                    rpc_portal: portal,
                    is_remote: false,
                    started_at: Instant::now(),
                    cfg: cfg.clone(),
                    toml: toml_text.to_string(),
                    prev_rx_bytes: 0,
                    prev_tx_bytes: 0,
                    prev_sample_at: None,
                },
            );
            Ok(())
        }
    }

    async fn stop_instance(&self, instance_id: Uuid) -> Result<()> {
        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        {
            if let Some(mut proc) = self.processes.write().await.remove(&instance_id) {
                if let Some(mut child) = proc.child.take() {
                    let _ = child.kill().await;
                }
                if let Some(cfg_file) = proc.config_file.take() {
                    let _ = tokio::fs::remove_file(&cfg_file).await;
                }
                self.push_log(
                    LogLevel::Info,
                    LogSource::App,
                    Some(instance_id),
                    if proc.is_remote {
                        format!("Detached Remote RPC session for '{}'", proc.cfg.label())
                    } else {
                        format!("Stopped easytier-core for '{}'", proc.cfg.label())
                    },
                );
            }
        }
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        let _ = instance_id;
        Ok(())
    }

    async fn collect_info(
        &self,
        instance_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, RunningInstanceInfo>> {
        #[cfg_attr(
            not(any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )),
            allow(unused_mut)
        )]
        let mut out = HashMap::new();
        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        {
            let mut procs = self.processes.write().await;
            for id in instance_ids {
                if let Some(proc) = procs.get_mut(id) {
                    let exited = proc
                        .child
                        .as_mut()
                        .and_then(|c| c.try_wait().ok().flatten());
                    let state = if let Some(status) = exited {
                        ConnectionState::Error(crate::model::StructuredError::new(
                            "CORE_EXITED",
                            format!("easytier-core exited with {status}"),
                            format!("easytier-core 进程已退出 ({status})"),
                        ))
                    } else {
                        ConnectionState::Connected {
                            health: HealthState::Healthy,
                        }
                    };
                    let mut info = RunningInstanceInfo {
                        instance_id: *id,
                        state,
                        uptime_secs: proc.started_at.elapsed().as_secs(),
                        last_heartbeat_ms: Utc::now().timestamp_millis(),
                        node_info: NodeInfo {
                            hostname: proc
                                .cfg
                                .hostname
                                .clone()
                                .unwrap_or_else(|| proc.cfg.label().to_string()),
                            virtual_ipv4: proc.cfg.ipv4.clone(),
                            virtual_ipv6: proc.cfg.ipv6.clone(),
                            version: format!("v{}", crate::EASYTIER_COMPAT_VERSION),
                            dev_name: proc.cfg.flags.dev_name.clone(),
                            mtu: proc.cfg.flags.mtu,
                            encryption_label: proc
                                .cfg
                                .flags
                                .encryption_algorithm
                                .display_name()
                                .into(),
                            compression_label: proc
                                .cfg
                                .flags
                                .data_compress_algo
                                .as_toml_str()
                                .to_uppercase(),
                            secure_mode: proc.cfg.secure_mode.enabled,
                            ..Default::default()
                        },
                        effective_toml: proc.toml.clone(),
                        ..Default::default()
                    };

                    if let Some(ref cli) = self.cli_bin
                        && info.state.is_connected()
                    {
                        let portal = proc.rpc_portal.clone();
                        let (
                            node_res,
                            peer_res,
                            route_res,
                            conn_res,
                            mapped_res,
                            proxy_res,
                            vpn_res,
                            acl_res,
                            stats_res,
                        ) = tokio::join!(
                            run_easytier_cli_json(cli, &portal, &["node"]),
                            run_easytier_cli_json(cli, &portal, &["peer"]),
                            run_easytier_cli_json(cli, &portal, &["route"]),
                            run_easytier_cli_json(cli, &portal, &["connector"]),
                            run_easytier_cli_json(cli, &portal, &["mapped-listener"]),
                            run_easytier_cli_json(cli, &portal, &["proxy"]),
                            run_easytier_cli_json(cli, &portal, &["vpn-portal"]),
                            run_easytier_cli_json(cli, &portal, &["acl"]),
                            run_easytier_cli_json(cli, &portal, &["stats"]),
                        );

                        if let Ok(ref v) = node_res {
                            parse_cli_node_json(v, &mut info.node_info);
                        } else if proc.is_remote && peer_res.is_err() {
                            info.state = ConnectionState::Error(
                                crate::model::StructuredError::new(
                                    "REMOTE_RPC_UNREACHABLE",
                                    format!("Unable to reach remote RPC at {portal}"),
                                    format!("无法连接远程 RPC：{portal}"),
                                ),
                            );
                        }

                        if let Ok(ref v) = peer_res {
                            info.peers = parse_cli_peers_json(v);
                        }
                        if let Ok(ref v) = route_res {
                            info.subnet_routes = parse_cli_routes_json(v, &proc.cfg);
                        }
                        if let Ok(ref v) = conn_res {
                            info.connectors = parse_cli_connectors_json(v);
                        }
                        if let Ok(ref v) = mapped_res {
                            info.mapped_listeners = parse_cli_mapped_listeners_json(v);
                        }
                        if let Ok(ref v) = proxy_res {
                            info.tcp_proxies = parse_cli_proxies_json(v);
                        }
                        if let Ok(ref v) = vpn_res {
                            info.vpn_portal = parse_cli_vpn_portal_json(v);
                        }
                        if let Ok(ref v) = acl_res {
                            info.acl_stats = parse_cli_acl_stats_json(v);
                        }

                        // Compute live RX/TX bytes & instantaneous throughput rate
                        let (mut rx_total, mut tx_total) = stats_res
                            .as_ref()
                            .ok()
                            .map(parse_cli_stats_json)
                            .unwrap_or((0, 0));
                        if rx_total == 0 && tx_total == 0 {
                            rx_total = info.peers.iter().map(|p| p.rx_bytes).sum();
                            tx_total = info.peers.iter().map(|p| p.tx_bytes).sum();
                        }
                        let now = Instant::now();
                        if let Some(prev_at) = proc.prev_sample_at {
                            let elapsed = now.duration_since(prev_at).as_secs_f64();
                            if elapsed > 0.05 {
                                info.rx_bps = (rx_total.saturating_sub(proc.prev_rx_bytes) as f64
                                    / elapsed) as u64;
                                info.tx_bps = (tx_total.saturating_sub(proc.prev_tx_bytes) as f64
                                    / elapsed) as u64;
                            }
                        }
                        proc.prev_rx_bytes = rx_total;
                        proc.prev_tx_bytes = tx_total;
                        proc.prev_sample_at = Some(now);
                    }

                    out.insert(*id, info);
                }
            }
        }
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        let _ = instance_ids;
        Ok(out)
    }

    async fn get_vpn_portal_info(&self, instance_id: Uuid) -> Result<Option<VpnPortalInfo>> {
        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        if let (Some(cli), Some(portal)) =
            (&self.cli_bin, self.resolve_instance_rpc_portal(instance_id).await)
            && let Ok(val) = run_easytier_cli_json(cli, &portal, &["vpn-portal"]).await
        {
            return Ok(parse_cli_vpn_portal_json(&val));
        }
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        let _ = instance_id;
        Ok(None)
    }

    async fn patch_vpn_portal_clients(
        &self,
        _instance_id: Uuid,
        _patch: VpnPortalClientPatch,
    ) -> Result<()> {
        Ok(())
    }

    async fn list_connectors(&self, instance_id: Uuid) -> Result<Vec<ConnectorInfo>> {
        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        if let (Some(cli), Some(portal)) =
            (&self.cli_bin, self.resolve_instance_rpc_portal(instance_id).await)
            && let Ok(val) = run_easytier_cli_json(cli, &portal, &["connector"]).await
        {
            return Ok(parse_cli_connectors_json(&val));
        }
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        let _ = instance_id;
        Ok(Vec::new())
    }

    async fn list_mapped_listeners(&self, instance_id: Uuid) -> Result<Vec<String>> {
        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        if let (Some(cli), Some(portal)) =
            (&self.cli_bin, self.resolve_instance_rpc_portal(instance_id).await)
            && let Ok(val) = run_easytier_cli_json(cli, &portal, &["mapped-listener"]).await
        {
            return Ok(parse_cli_mapped_listeners_json(&val));
        }
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        let _ = instance_id;
        Ok(Vec::new())
    }

    async fn list_tcp_proxies(&self, instance_id: Uuid) -> Result<Vec<TcpProxyEntry>> {
        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        if let (Some(cli), Some(portal)) =
            (&self.cli_bin, self.resolve_instance_rpc_portal(instance_id).await)
            && let Ok(val) = run_easytier_cli_json(cli, &portal, &["proxy"]).await
        {
            return Ok(parse_cli_proxies_json(&val));
        }
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        let _ = instance_id;
        Ok(Vec::new())
    }

    async fn get_acl_stats(&self, instance_id: Uuid) -> Result<AclStats> {
        #[cfg(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        ))]
        if let (Some(cli), Some(portal)) =
            (&self.cli_bin, self.resolve_instance_rpc_portal(instance_id).await)
            && let Ok(val) = run_easytier_cli_json(cli, &portal, &["acl"]).await
        {
            return Ok(parse_cli_acl_stats_json(&val));
        }
        #[cfg(not(any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )))]
        let _ = instance_id;
        Ok(AclStats::default())
    }

    async fn set_log_level(&self, level: LogLevel) -> Result<()> {
        *self.log_level.write().await = level;
        Ok(())
    }

    async fn configure_web_client(&self, config_server_url: Option<&str>) -> Result<bool> {
        let normalized = config_server_url
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let connected = normalized.is_some();
        *self.config_server_url.write().await = normalized;
        Ok(connected)
    }

    async fn is_web_client_connected(&self) -> bool {
        self.config_server_url.read().await.is_some()
    }

    async fn service_status(&self) -> ServiceStatus {
        query_os_service_status().await
    }

    async fn service_control(&self, op: ServiceOp) -> Result<ServiceStatus> {
        let status = run_os_service_control(&self.core_bin, &op).await?;
        self.push_log(
            LogLevel::Info,
            LogSource::App,
            None,
            format!("Service operation {:?} -> {:?}", op, status),
        );
        Ok(status)
    }

    fn drain_logs(&self) -> Vec<LogEntry> {
        self.logs
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default()
    }
}

/// Normalizes a user-provided RPC endpoint (`tcp://127.0.0.1:15888` -> `127.0.0.1:15888`).
pub fn normalize_rpc_endpoint(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix("tcp://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed)
        .to_string()
}

/// Allocates a unique `host:port` `--rpc-portal` by incrementing the port offset until no
/// currently spawned instance collides with it (supports both IPv4 and bracketed IPv6 hosts).
pub fn allocate_rpc_portal_str(base: &str, used_portals: &[String]) -> String {
    let normalized = normalize_rpc_endpoint(base);
    let (host, base_port) = split_rpc_host_port(&normalized);
    let used_ports: std::collections::HashSet<u16> = used_portals
        .iter()
        .map(|s| split_rpc_host_port(&normalize_rpc_endpoint(s)).1)
        .collect();

    for offset in 0..256u16 {
        let candidate_port = base_port.saturating_add(offset);
        if candidate_port == 0 {
            continue;
        }
        if !used_ports.contains(&candidate_port) {
            return format_rpc_host_port(&host, candidate_port);
        }
    }
    format_rpc_host_port(&host, base_port)
}

fn split_rpc_host_port(addr: &str) -> (String, u16) {
    if let Some(rest) = addr.strip_prefix('[')
        && let Some((host, port_part)) = rest.split_once("]:")
        && let Ok(port) = port_part.parse::<u16>()
    {
        return (format!("[{host}]"), port);
    }
    if let Some((host, port_str)) = addr.rsplit_once(':')
        && let Ok(port) = port_str.parse::<u16>()
    {
        return (host.to_string(), port);
    }
    if addr.is_empty() {
        ("127.0.0.1".to_string(), 15888)
    } else {
        (addr.to_string(), 15888)
    }
}

fn format_rpc_host_port(host: &str, port: u16) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
))]
async fn run_easytier_cli_json(
    cli_bin: &PathBuf,
    rpc_portal: &str,
    subargs: &[&str],
) -> Result<serde_json::Value> {
    let mut cmd = tokio::process::Command::new(cli_bin);
    cmd.arg("-p").arg(rpc_portal).arg("-o").arg("json");
    for a in subargs {
        cmd.arg(a);
    }
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);

    let output = tokio::time::timeout(Duration::from_secs(3), cmd.output())
        .await
        .context("easytier-cli timed out")??;
    if !output.status.success() {
        bail!("easytier-cli exited with {}", output.status);
    }
    let val = serde_json::from_slice(&output.stdout)?;
    Ok(val)
}

// ============================================================================
// Resilient Cross-Platform `easytier-cli -o json` Parsers
// ============================================================================

fn json_str<'a>(obj: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = obj.get(*k).and_then(|v| v.as_str()) {
            let t = s.trim();
            if !t.is_empty() && t != "-" {
                return Some(t);
            }
        }
    }
    None
}

fn json_u64(obj: &serde_json::Value, keys: &[&str]) -> Option<u64> {
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if let Some(n) = v.as_u64() {
                return Some(n);
            }
            if let Some(s) = v.as_str()
                && let Some(parsed) = parse_human_bytes(s)
            {
                return Some(parsed);
            }
        }
    }
    None
}

fn json_f64(obj: &serde_json::Value, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if let Some(n) = v.as_f64() {
                return Some(n);
            }
            if let Some(s) = v.as_str() {
                let cleaned = s.trim().trim_end_matches("ms").trim_end_matches('%').trim();
                if let Ok(n) = cleaned.parse::<f64>() {
                    return Some(n);
                }
            }
        }
    }
    None
}

/// Parses byte values either as raw integer strings (`"12345"`) or human-formatted units (`"1.5 MiB"`, `"420 KB"`).
pub fn parse_human_bytes(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() || s == "-" {
        return None;
    }
    if let Ok(n) = s.parse::<u64>() {
        return Some(n);
    }
    let num_end = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(s.len());
    let num: f64 = s[..num_end].trim().parse().ok()?;
    let unit = s[num_end..].trim().to_ascii_lowercase();
    let mult: f64 = match unit.as_str() {
        "" | "b" | "bytes" => 1.0,
        "kb" | "k" => 1_000.0,
        "kib" => 1_024.0,
        "mb" | "m" => 1_000_000.0,
        "mib" => 1_048_576.0,
        "gb" | "g" => 1_000_000_000.0,
        "gib" => 1_073_741_824.0,
        _ => return None,
    };
    Some((num * mult).max(0.0) as u64)
}

fn parse_nat_str(raw: &str) -> NatType {
    let low = raw.trim().to_ascii_lowercase();
    if low.contains("open") {
        NatType::OpenInternet
    } else if low.contains("nopat") || low.contains("no pat") {
        NatType::NoPat
    } else if low.contains("full") {
        NatType::FullCone
    } else if low.contains("port") {
        NatType::PortRestricted
    } else if low.contains("restrict") {
        NatType::Restricted
    } else if low.contains("easyinc") || low.contains("easy inc") {
        NatType::SymmetricEasyInc
    } else if low.contains("easydec") || low.contains("easy dec") {
        NatType::SymmetricEasyDec
    } else if low.contains("firewall") {
        NatType::SymUdpFirewall
    } else if low.contains("sym") {
        NatType::Symmetric
    } else {
        NatType::Unknown
    }
}

/// Parses `easytier-cli -o json node` output (handles both key/value array and object payloads).
pub fn parse_cli_node_json(val: &serde_json::Value, node: &mut NodeInfo) {
    if let Some(arr) = val.as_array() {
        for item in arr {
            let key = item
                .get("key")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let v = item.get("value").and_then(|v| v.as_str()).unwrap_or("").trim();
            if v.is_empty() || v == "-" {
                continue;
            }
            if key.contains("virtual ipv4") || key == "ipv4" {
                node.virtual_ipv4 = Some(v.to_string());
            } else if key.contains("virtual ipv6") || key == "ipv6" {
                node.virtual_ipv6 = Some(v.to_string());
            } else if key.contains("hostname") {
                node.hostname = v.to_string();
            } else if key.contains("peer id") {
                if let Ok(id) = v.parse::<u32>() {
                    node.peer_id = id;
                }
            } else if key.contains("version") {
                node.version = v.to_string();
            } else if key.contains("udp nat") || key == "nat" {
                node.udp_nat = parse_nat_str(v);
            } else if key.contains("tcp nat") {
                node.tcp_nat = parse_nat_str(v);
            } else if key.contains("public ip") {
                if !node.public_ips.iter().any(|p| p == v) {
                    node.public_ips.push(v.to_string());
                }
            } else if key.contains("listener") && !node.listeners.iter().any(|l| l == v) {
                node.listeners.push(v.to_string());
            } else if key.contains("dev") {
                node.dev_name = v.to_string();
            }
        }
        return;
    }

    if let Some(h) = json_str(val, &["hostname"]) {
        node.hostname = h.to_string();
    }
    if let Some(ip) = json_str(val, &["ipv4_addr", "virtual_ipv4", "ipv4"]) {
        node.virtual_ipv4 = Some(ip.to_string());
    }
    if let Some(ip6) = json_str(val, &["ipv6_addr", "virtual_ipv6", "ipv6"]) {
        node.virtual_ipv6 = Some(ip6.to_string());
    }
    if let Some(pid) = json_u64(val, &["peer_id"]) {
        node.peer_id = pid as u32;
    }
    if let Some(ver) = json_str(val, &["version"]) {
        node.version = ver.to_string();
    }
    if let Some(dev) = json_str(val, &["dev_name", "tun_name"]) {
        node.dev_name = dev.to_string();
    }
    if let Some(mtu) = json_u64(val, &["mtu"]) {
        node.mtu = mtu as u32;
    }
    if let Some(nat) = json_str(val, &["udp_nat", "udp_nat_type", "nat_type"]) {
        node.udp_nat = parse_nat_str(nat);
    } else if let Some(n) = val
        .get("stun_info")
        .and_then(|s| s.get("udp_nat_type"))
        .and_then(|v| v.as_i64())
    {
        node.udp_nat = NatType::from_proto_i32(n as i32);
    }
    if let Some(tnat) = json_str(val, &["tcp_nat", "tcp_nat_type"]) {
        node.tcp_nat = parse_nat_str(tnat);
    }
    if let Some(arr) = val.get("public_ips").and_then(|v| v.as_array()) {
        node.public_ips = arr
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
    } else if let Some(ip) = json_str(val, &["public_ip"]) {
        node.public_ips = vec![ip.to_string()];
    }
    if let Some(arr) = val.get("listeners").and_then(|v| v.as_array()) {
        node.listeners = arr
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
    }
}

/// Parses `easytier-cli -o json peer` output into strongly typed `PeerRoutePair` rows.
pub fn parse_cli_peers_json(val: &serde_json::Value) -> Vec<PeerRoutePair> {
    let Some(arr) = val
        .as_array()
        .or_else(|| val.get("peers").and_then(|v| v.as_array()))
    else {
        return Vec::new();
    };
    let mut peers = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let hostname = json_str(item, &["hostname"])
            .unwrap_or("peer")
            .to_string();
        let ipv4 = json_str(item, &["ipv4", "virtual_ipv4"]).map(|s| s.to_string());
        let ipv6 = json_str(item, &["ipv6", "virtual_ipv6"]).map(|s| s.to_string());
        let peer_id = json_u64(item, &["peer_id", "id"]).unwrap_or((idx + 1) as u64) as u32;
        let cost_str = json_str(item, &["cost"]).unwrap_or("p2p");
        let (route_kind, cost_num) = if cost_str.eq_ignore_ascii_case("local") {
            (RouteKind::Local, 0)
        } else if cost_str.to_ascii_lowercase().contains("relay") {
            let hops = cost_str
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(2)
                .max(2);
            (RouteKind::Relay { hops }, hops as i32)
        } else if ipv4.is_none() && hostname.to_ascii_lowercase().contains("public") {
            (RouteKind::Server, 1)
        } else {
            (RouteKind::P2p, 1)
        };
        let lat = json_f64(item, &["lat_ms", "path_latency_ms", "latency_ms"]).unwrap_or(0.0);
        let loss = json_f64(item, &["loss_rate"]).unwrap_or(0.0) as f32;
        let rx_bytes = json_u64(item, &["rx_bytes"]).unwrap_or(0);
        let tx_bytes = json_u64(item, &["tx_bytes"]).unwrap_or(0);
        let nat = json_str(item, &["nat_type", "udp_nat"])
            .map(parse_nat_str)
            .unwrap_or(NatType::Unknown);
        let proxy_cidrs = item
            .get("proxy_cidrs")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(|x| x.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        peers.push(PeerRoutePair {
            peer_id,
            hostname,
            virtual_ipv4: ipv4,
            virtual_ipv6: ipv6,
            route_kind,
            cost: cost_num,
            protocol: json_str(item, &["tunnel_proto", "protocol"])
                .unwrap_or("tcp")
                .to_string(),
            path_latency_ms: lat,
            loss_rate: loss,
            rx_bytes,
            tx_bytes,
            nat_type: nat,
            version: json_str(item, &["version"]).unwrap_or("").to_string(),
            proxy_cidrs,
            ..Default::default()
        });
    }
    peers
}

/// Parses `easytier-cli -o json route` output into `SubnetRouteEntry` rows (including CIDR remaps).
pub fn parse_cli_routes_json(val: &serde_json::Value, cfg: &NetworkConfig) -> Vec<SubnetRouteEntry> {
    let Some(arr) = val
        .as_array()
        .or_else(|| val.get("routes").and_then(|v| v.as_array()))
    else {
        return Vec::new();
    };
    let remote_status = if cfg.enable_manual_routes && !cfg.routes.is_empty() {
        OsTunRouteStatus::ManualOverride
    } else if !cfg.flags.enable_tun {
        OsTunRouteStatus::SkippedConflict
    } else {
        OsTunRouteStatus::Active
    };

    let mut out = Vec::new();
    for item in arr {
        let host = json_str(item, &["hostname"]).unwrap_or("peer").to_string();
        let src_ip = json_str(item, &["ipv4", "virtual_ipv4"]).map(|s| s.to_string());
        let lat = json_f64(item, &["next_hop_lat", "lat_ms"]).unwrap_or(0.0);
        let hops = json_u64(item, &["cost"]).unwrap_or(1) as u32;
        let cidrs_raw: Vec<String> = if let Some(a) = item.get("proxy_cidrs").and_then(|v| v.as_array())
        {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        } else if let Some(s) = json_str(item, &["proxy_cidrs", "cidr"]) {
            s.split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect()
        } else {
            Vec::new()
        };

        for raw in cidrs_raw {
            let (cidr, mapped_cidr) = if let Some((l, r)) = raw.split_once("->") {
                (l.trim().to_string(), Some(r.trim().to_string()))
            } else {
                (raw, None)
            };
            let is_exit = cidr == "0.0.0.0/0" || cidr == "::/0";
            out.push(SubnetRouteEntry {
                cidr,
                mapped_cidr,
                is_local_advertised: hops == 0,
                is_exit_node: is_exit,
                source_hostname: host.clone(),
                source_virtual_ip: src_ip.clone(),
                hops,
                path_latency_ms: lat,
                tun_status: remote_status,
                status_reason: (remote_status == OsTunRouteStatus::ManualOverride)
                    .then(|| "Overridden by manual routes[]".into()),
            });
        }
    }
    out
}

/// Parses `easytier-cli -o json connector` output.
pub fn parse_cli_connectors_json(val: &serde_json::Value) -> Vec<ConnectorInfo> {
    let Some(arr) = val
        .as_array()
        .or_else(|| val.get("connectors").and_then(|v| v.as_array()))
    else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let uri = json_str(item, &["url", "uri"])?.to_string();
            let status_raw = json_str(item, &["status"]).unwrap_or("CONNECTING");
            let status = if status_raw.eq_ignore_ascii_case("connected") {
                ConnectorStatus::Connected
            } else if status_raw.eq_ignore_ascii_case("disconnected")
                || status_raw.eq_ignore_ascii_case("error")
            {
                ConnectorStatus::Disconnected
            } else {
                ConnectorStatus::Connecting
            };
            Some(ConnectorInfo { uri, status })
        })
        .collect()
}

/// Parses `easytier-cli -o json mapped-listener` output.
pub fn parse_cli_mapped_listeners_json(val: &serde_json::Value) -> Vec<String> {
    let Some(arr) = val
        .as_array()
        .or_else(|| val.get("mapped_listeners").and_then(|v| v.as_array()))
    else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            if let Some(s) = item.as_str() {
                let t = s.trim();
                (!t.is_empty()).then(|| t.to_string())
            } else {
                json_str(item, &["url", "uri", "listener", "mapped_listener"])
                    .map(|s| s.to_string())
            }
        })
        .collect()
}

/// Parses `easytier-cli -o json proxy` output.
pub fn parse_cli_proxies_json(val: &serde_json::Value) -> Vec<TcpProxyEntry> {
    let Some(arr) = val
        .as_array()
        .or_else(|| val.get("entries").and_then(|v| v.as_array()))
    else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let src = json_str(item, &["src", "src_addr"])?.to_string();
            let dst = json_str(item, &["dst", "dst_addr"])?.to_string();
            let t_raw = json_str(item, &["transport_type", "proto", "transport"]).unwrap_or("tcp");
            let transport = if t_raw.eq_ignore_ascii_case("kcp") {
                TcpProxyTransport::Kcp
            } else if t_raw.eq_ignore_ascii_case("quic") {
                TcpProxyTransport::Quic
            } else {
                TcpProxyTransport::Tcp
            };
            let st_raw = json_str(item, &["state"]).unwrap_or("connected");
            let state = if st_raw.eq_ignore_ascii_case("connected") {
                TcpProxyState::Connected
            } else if st_raw.to_ascii_lowercase().contains("connect") {
                TcpProxyState::ConnectingDst
            } else if st_raw.to_ascii_lowercase().contains("close") {
                TcpProxyState::Closed
            } else {
                TcpProxyState::Unknown
            };
            Some(TcpProxyEntry {
                src,
                dst,
                transport,
                state,
                start_time_secs: json_u64(item, &["start_time"]).unwrap_or(0),
            })
        })
        .collect()
}

/// Parses `easytier-cli -o json vpn-portal` output.
pub fn parse_cli_vpn_portal_json(val: &serde_json::Value) -> Option<VpnPortalInfo> {
    let vpn_type = json_str(val, &["vpn_type"]).unwrap_or("wireguard").to_string();
    let listener = json_str(val, &["listener", "wireguard_listen"]).map(|s| s.to_string());
    let mut clients = Vec::new();
    if let Some(arr) = val.get("clients").and_then(|v| v.as_array()) {
        for c in arr {
            let name = json_str(c, &["name"]).unwrap_or("client").to_string();
            let state_raw = json_str(c, &["state"]).unwrap_or("offline");
            let state = if state_raw.eq_ignore_ascii_case("online") {
                VpnPortalClientState::Online
            } else if state_raw.eq_ignore_ascii_case("connecting") {
                VpnPortalClientState::Connecting
            } else if state_raw.eq_ignore_ascii_case("error") {
                VpnPortalClientState::Error
            } else {
                VpnPortalClientState::Offline
            };
            clients.push(VpnPortalClientInfo {
                name,
                virtual_ip: json_str(c, &["virtual_ip", "tunnel_ip"])
                    .unwrap_or("")
                    .to_string(),
                groups: c
                    .get("groups")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                state,
                peer_id: json_u64(c, &["peer_id"]).map(|n| n as u32),
                endpoint: json_str(c, &["endpoint"]).map(|s| s.to_string()),
                tunnel_ip: json_str(c, &["tunnel_ip"]).map(|s| s.to_string()),
                client_config: json_str(c, &["client_config"]).unwrap_or("").to_string(),
                error: json_str(c, &["error"]).map(|s| s.to_string()),
            });
        }
    } else if let Some(conf) = json_str(val, &["client_config"]) {
        clients.push(VpnPortalClientInfo {
            name: "default".into(),
            virtual_ip: String::new(),
            state: VpnPortalClientState::Offline,
            client_config: conf.to_string(),
            ..Default::default()
        });
    }
    if listener.is_none() && clients.is_empty() {
        return None;
    }
    Some(VpnPortalInfo {
        vpn_type,
        listener,
        clients,
    })
}

/// Parses `easytier-cli -o json acl` output.
pub fn parse_cli_acl_stats_json(val: &serde_json::Value) -> AclStats {
    let mut stats = AclStats {
        total_allowed_packets: json_u64(val, &["total_allowed_packets", "allowed_packets"])
            .unwrap_or(0),
        total_dropped_packets: json_u64(val, &["total_dropped_packets", "dropped_packets"])
            .unwrap_or(0),
        active_conntrack_entries: json_u64(val, &["active_conntrack_entries", "conntrack_entries"])
            .unwrap_or(0) as usize,
        rules: Vec::new(),
    };
    if let Some(arr) = val
        .get("rules")
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array())
    {
        for r in arr {
            let Some(name) = json_str(r, &["rule_name", "name"]) else {
                continue;
            };
            stats.rules.push(AclRuleStat {
                rule_name: name.to_string(),
                chain_name: json_str(r, &["chain_name", "chain"])
                    .unwrap_or("inbound")
                    .to_string(),
                action: json_str(r, &["action"]).unwrap_or("Allow").to_string(),
                packet_count: json_u64(r, &["packet_count", "packets"]).unwrap_or(0),
                byte_count: json_u64(r, &["byte_count", "bytes"]).unwrap_or(0),
            });
        }
    }
    stats
}

/// Parses `easytier-cli -o json stats` output into cumulative `(rx_bytes, tx_bytes)`.
pub fn parse_cli_stats_json(val: &serde_json::Value) -> (u64, u64) {
    let mut rx = json_u64(val, &["rx_bytes", "traffic_bytes_rx"]).unwrap_or(0);
    let mut tx = json_u64(val, &["tx_bytes", "traffic_bytes_tx"]).unwrap_or(0);
    if let Some(arr) = val.as_array() {
        for item in arr {
            let metric = json_str(item, &["metric_name", "name", "key"])
                .unwrap_or("")
                .to_ascii_lowercase();
            let v = json_u64(item, &["value", "count"]).unwrap_or(0);
            if metric.contains("rx") && metric.contains("byte") {
                rx = rx.saturating_add(v);
            } else if metric.contains("tx") && metric.contains("byte") {
                tx = tx.saturating_add(v);
            }
        }
    }
    (rx, tx)
}

/// Infers log severity for `easytier-core` stderr lines (defaults to `Warn`, escalates to `Error`).
pub fn infer_stderr_log_level(line: &str) -> LogLevel {
    let up = line.to_ascii_uppercase();
    if up.contains("ERROR")
        || up.contains("PANIC")
        || up.contains("FATAL")
        || up.contains("FAILED")
        || up.contains("PERMISSION DENIED")
    {
        LogLevel::Error
    } else if up.contains(" INFO ") || up.contains("[INFO]") {
        LogLevel::Info
    } else if up.contains(" DEBUG ") || up.contains("[DEBUG]") {
        LogLevel::Debug
    } else if up.contains(" TRACE ") || up.contains("[TRACE]") {
        LogLevel::Trace
    } else {
        LogLevel::Warn
    }
}

#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
))]
fn infer_log_level(line: &str) -> LogLevel {
    if line.contains(" ERROR ") || line.contains("[ERROR]") {
        LogLevel::Error
    } else if line.contains(" WARN ") || line.contains("[WARN]") {
        LogLevel::Warn
    } else if line.contains(" DEBUG ") || line.contains("[DEBUG]") {
        LogLevel::Debug
    } else if line.contains(" TRACE ") || line.contains("[TRACE]") {
        LogLevel::Trace
    } else {
        LogLevel::Info
    }
}

// ============================================================================
// OS-Gated System Service Status & Control (macOS / Windows / Desktop Linux)
// ============================================================================

async fn query_os_service_status() -> ServiceStatus {
    #[cfg(target_os = "macos")]
    {
        let plist = std::path::Path::new("/Library/LaunchDaemons/com.easytier.daemon.plist");
        let out = tokio::time::timeout(
            Duration::from_secs(2),
            tokio::process::Command::new("launchctl")
                .args(["list", "com.easytier.daemon"])
                .output(),
        )
        .await;
        match out {
            Ok(Ok(o)) if o.status.success() => {
                let body = String::from_utf8_lossy(&o.stdout);
                if body.contains("\"PID\"") {
                    ServiceStatus::Running
                } else {
                    ServiceStatus::Stopped
                }
            }
            _ if plist.exists() => ServiceStatus::Stopped,
            _ => ServiceStatus::NotInstalled,
        }
    }

    #[cfg(target_os = "windows")]
    {
        let mut cmd = tokio::process::Command::new("sc");
        cmd.args(["query", "easytier"]);
        cmd.creation_flags(0x0800_0000);
        match tokio::time::timeout(Duration::from_secs(2), cmd.output()).await {
            Ok(Ok(o)) => {
                let body = String::from_utf8_lossy(&o.stdout).to_ascii_uppercase();
                if body.contains("RUNNING") {
                    ServiceStatus::Running
                } else if o.status.success() || body.contains("STOPPED") {
                    ServiceStatus::Stopped
                } else {
                    ServiceStatus::NotInstalled
                }
            }
            _ => ServiceStatus::NotInstalled,
        }
    }

    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    {
        match tokio::time::timeout(
            Duration::from_secs(2),
            tokio::process::Command::new("systemctl")
                .args(["is-active", "easytier"])
                .output(),
        )
        .await
        {
            Ok(Ok(o)) => {
                let state = String::from_utf8_lossy(&o.stdout).trim().to_ascii_lowercase();
                if state == "active" {
                    ServiceStatus::Running
                } else if state == "inactive" || state == "failed" {
                    ServiceStatus::Stopped
                } else {
                    ServiceStatus::NotInstalled
                }
            }
            _ => ServiceStatus::NotInstalled,
        }
    }

    #[cfg(not(any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )))]
    {
        ServiceStatus::Unsupported
    }
}

async fn run_os_service_control(core_bin: &PathBuf, op: &ServiceOp) -> Result<ServiceStatus> {
    #[cfg(not(any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    )))]
    {
        let _ = (core_bin, op);
        return Ok(ServiceStatus::Unsupported);
    }

    #[cfg(any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ))]
    {
        let mut cmd = match op {
            ServiceOp::Install {
                config_dir,
                rpc_portal,
                log_dir,
            } => {
                let mut c = tokio::process::Command::new(core_bin);
                c.args([
                    "service",
                    "install",
                    "--config-dir",
                    config_dir,
                    "--rpc-portal",
                    rpc_portal,
                    "--file-log-dir",
                    log_dir,
                ]);
                c
            }
            ServiceOp::Uninstall => {
                let mut c = tokio::process::Command::new(core_bin);
                c.args(["service", "uninstall"]);
                c
            }
            ServiceOp::Start => {
                #[cfg(target_os = "macos")]
                {
                    let mut c = tokio::process::Command::new("launchctl");
                    c.args(["kickstart", "-k", "system/com.easytier.daemon"]);
                    c
                }
                #[cfg(target_os = "windows")]
                {
                    let mut c = tokio::process::Command::new("sc");
                    c.args(["start", "easytier"]);
                    c
                }
                #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
                {
                    let mut c = tokio::process::Command::new("systemctl");
                    c.args(["start", "easytier"]);
                    c
                }
            }
            ServiceOp::Stop => {
                #[cfg(target_os = "macos")]
                {
                    let mut c = tokio::process::Command::new("launchctl");
                    c.args(["bootout", "system/com.easytier.daemon"]);
                    c
                }
                #[cfg(target_os = "windows")]
                {
                    let mut c = tokio::process::Command::new("sc");
                    c.args(["stop", "easytier"]);
                    c
                }
                #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
                {
                    let mut c = tokio::process::Command::new("systemctl");
                    c.args(["stop", "easytier"]);
                    c
                }
            }
            ServiceOp::Restart => {
                #[cfg(target_os = "macos")]
                {
                    let mut c = tokio::process::Command::new("launchctl");
                    c.args(["kickstart", "-k", "system/com.easytier.daemon"]);
                    c
                }
                #[cfg(target_os = "windows")]
                {
                    let mut c = tokio::process::Command::new("sc");
                    c.args(["start", "easytier"]);
                    c
                }
                #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
                {
                    let mut c = tokio::process::Command::new("systemctl");
                    c.args(["restart", "easytier"]);
                    c
                }
            }
        };

        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);

        let output = tokio::time::timeout(Duration::from_secs(5), cmd.output())
            .await
            .context("system service command timed out")?
            .with_context(|| "failed to invoke OS service command (check privileges or easytier-core binary)")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let detail = if !stderr.is_empty() { stderr } else { stdout };
            bail!(
                "service command exited with {}: {}",
                output.status,
                if detail.is_empty() {
                    "administrator privileges may be required"
                } else {
                    detail.as_str()
                }
            );
        }

        Ok(query_os_service_status().await)
    }
}

// ============================================================================
// 3. Rich Honest Simulated Driver (Immediate Full-Feature Preview / Testing)
// ============================================================================

struct SimInstance {
    cfg: NetworkConfig,
    toml: String,
    started_at: Instant,
    tick: u64,
    events: Vec<EventLogEntry>,
    wg_clients: Vec<VpnPortalClientConfig>,
    wg_server_priv: String,
    rx_total: u64,
    tx_total: u64,
}

/// Deterministic, honest async simulation driver used when `easytier-core` is not installed
/// on the machine or during headless `nsh-testing` E2E tests.
pub struct SimulatedDriver {
    instances: RwLock<HashMap<Uuid, SimInstance>>,
    log_level: RwLock<LogLevel>,
    config_server_url: RwLock<Option<String>>,
    service_status: RwLock<ServiceStatus>,
    pending_logs: Mutex<Vec<LogEntry>>,
    next_event_id: Mutex<u64>,
    next_log_id: Mutex<u64>,
    simulated_delay_ms: u64,
}

impl Default for SimulatedDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatedDriver {
    pub fn new() -> Self {
        Self::with_transition_delay(450)
    }

    pub fn with_transition_delay(delay_ms: u64) -> Self {
        Self {
            instances: RwLock::new(HashMap::new()),
            log_level: RwLock::new(LogLevel::Info),
            config_server_url: RwLock::new(None),
            service_status: RwLock::new(ServiceStatus::Stopped),
            pending_logs: Mutex::new(Vec::new()),
            next_event_id: Mutex::new(1),
            next_log_id: Mutex::new(1),
            simulated_delay_ms: delay_ms,
        }
    }

    fn next_evt(&self, instance_id: Uuid, kind: EventKind) -> EventLogEntry {
        let id = {
            let mut g = self.next_event_id.lock().unwrap();
            let v = *g;
            *g += 1;
            v
        };
        EventLogEntry::new(id, instance_id, kind)
    }

    fn record_log(
        &self,
        level: LogLevel,
        source: LogSource,
        instance_id: Option<Uuid>,
        msg: impl Into<String>,
    ) {
        let id = {
            let mut g = self.next_log_id.lock().unwrap();
            let v = *g;
            *g += 1;
            v
        };
        if let Ok(mut pending) = self.pending_logs.lock() {
            pending.push(LogEntry {
                id,
                timestamp: Utc::now(),
                level,
                source,
                instance_id,
                message: msg.into(),
            });
        }
    }
}

#[async_trait]
impl EngineDriver for SimulatedDriver {
    fn kind(&self) -> EngineDriverKind {
        EngineDriverKind::SimulatedPreview
    }

    fn capabilities(&self) -> DriverCapabilities {
        DriverCapabilities {
            supports_multi_instance: true,
            supports_system_service: true,
            supports_remote_rpc: true,
            supports_web_client: true,
            is_simulated: true,
        }
    }

    async fn start_instance(
        &self,
        cfg: &NetworkConfig,
        toml_text: &str,
        _tun_fd: Option<i32>,
    ) -> Result<()> {
        if self.simulated_delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(self.simulated_delay_ms)).await;
        }
        let dev_name = if cfg.flags.dev_name.trim().is_empty() {
            "utun4".to_string()
        } else {
            cfg.flags.dev_name.clone()
        };
        let assigned_ip = cfg
            .ipv4
            .clone()
            .unwrap_or_else(|| "10.126.126.14/24".to_string());

        let mut events = vec![
            self.next_evt(
                cfg.instance_id,
                EventKind::TunDeviceReady {
                    dev_name: dev_name.clone(),
                },
            ),
            self.next_evt(
                cfg.instance_id,
                EventKind::DhcpIpv4Changed {
                    old: None,
                    new: Some(assigned_ip.clone()),
                },
            ),
            self.next_evt(
                cfg.instance_id,
                EventKind::PeerConnAdded {
                    peer_id: 4821,
                    protocol: "wg6".into(),
                    remote_addr: "[240e::1]:11011".into(),
                },
            ),
        ];
        if cfg.vpn_portal.enabled {
            events.push(self.next_evt(
                cfg.instance_id,
                EventKind::VpnPortalStarted {
                    portal: cfg.vpn_portal.wireguard_listen.clone(),
                },
            ));
        }

        let wg_priv = cfg
            .vpn_portal
            .wireguard_private_key
            .clone()
            .unwrap_or_else(|| generate_x25519_keypair().private_key);

        self.record_log(
            LogLevel::Info,
            LogSource::Core,
            Some(cfg.instance_id),
            format!(
                "TUN device {} ready ({}) [encryption={}, compress={}]",
                dev_name,
                assigned_ip,
                cfg.flags.encryption_algorithm.as_str(),
                cfg.flags.data_compress_algo.as_toml_str()
            ),
        );
        self.record_log(
            LogLevel::Info,
            LogSource::Core,
            Some(cfg.instance_id),
            format!(
                "Peer #4821 (nas-home) direct wg6 tunnel established (11.4ms) for '{}'",
                cfg.label()
            ),
        );

        let sim = SimInstance {
            cfg: cfg.clone(),
            toml: if toml_text.is_empty() {
                generate_toml(cfg, true)
            } else {
                toml_text.to_string()
            },
            started_at: Instant::now(),
            tick: 0,
            events,
            wg_clients: cfg.vpn_portal.clients.clone(),
            wg_server_priv: wg_priv,
            rx_total: 4_820_000_000,
            tx_total: 1_240_000_000,
        };
        self.instances.write().await.insert(cfg.instance_id, sim);
        Ok(())
    }

    async fn stop_instance(&self, instance_id: Uuid) -> Result<()> {
        if self.simulated_delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis((self.simulated_delay_ms / 2).max(120))).await;
        }
        if let Some(inst) = self.instances.write().await.remove(&instance_id) {
            self.record_log(
                LogLevel::Info,
                LogSource::Tunnel,
                Some(instance_id),
                format!("Tunnel cleanly stopped for '{}'", inst.cfg.label()),
            );
        }
        Ok(())
    }

    async fn collect_info(
        &self,
        instance_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, RunningInstanceInfo>> {
        let mut map = HashMap::new();
        let mut guard = self.instances.write().await;

        for id in instance_ids {
            if let Some(inst) = guard.get_mut(id) {
                inst.tick += 1;
                let wave = ((inst.tick as f64) * 0.45).sin();
                let rx_bps = (4_200_000.0 + wave * 1_150_000.0).max(180_000.0) as u64;
                let tx_bps = (1_180_000.0 + (wave * 0.7).cos() * 340_000.0).max(90_000.0) as u64;
                inst.rx_total = inst.rx_total.saturating_add(rx_bps);
                inst.tx_total = inst.tx_total.saturating_add(tx_bps);

                let local_ip = inst
                    .cfg
                    .ipv4
                    .clone()
                    .unwrap_or_else(|| "10.126.126.14/24".to_string());
                let local_host = inst
                    .cfg
                    .hostname
                    .clone()
                    .unwrap_or_else(|| "local-node".to_string());
                let dev_name = if inst.cfg.flags.dev_name.is_empty() {
                    "utun4".to_string()
                } else {
                    inst.cfg.flags.dev_name.clone()
                };

                let node_info = NodeInfo {
                    peer_id: 1001,
                    virtual_ipv4: Some(local_ip.clone()),
                    virtual_ipv6: inst
                        .cfg
                        .ipv6
                        .clone()
                        .or_else(|| Some("fd00:e7::14/64".to_string())),
                    public_ipv6: Some("240e:390:4a1::14/128".into()),
                    hostname: local_host.clone(),
                    version: format!("v{}", crate::EASYTIER_COMPAT_VERSION),
                    dev_name,
                    mtu: inst.cfg.flags.mtu,
                    udp_nat: NatType::FullCone,
                    tcp_nat: NatType::PortRestricted,
                    public_ips: vec!["203.0.113.42:11010".into()],
                    stun_min_port: 11010,
                    stun_max_port: 11012,
                    listeners: inst.cfg.listeners.clone().unwrap_or_default(),
                    encryption_label: if inst.cfg.flags.enable_encryption {
                        inst.cfg.flags.encryption_algorithm.display_name().into()
                    } else {
                        "Disabled".into()
                    },
                    compression_label: inst
                        .cfg
                        .flags
                        .data_compress_algo
                        .as_toml_str()
                        .to_uppercase(),
                    secure_mode: inst.cfg.secure_mode.enabled,
                };

                let peers = build_sim_peers(&local_host, &local_ip, inst.tick, inst.rx_total, inst.tx_total);
                let subnet_routes = build_sim_subnet_routes(&inst.cfg, &local_host, &local_ip);
                let connectors = inst
                    .cfg
                    .peers
                    .iter()
                    .map(|p| ConnectorInfo {
                        uri: p.uri.clone(),
                        status: ConnectorStatus::Connected,
                    })
                    .collect();
                let vpn_portal = if inst.cfg.vpn_portal.enabled {
                    Some(build_sim_vpn_portal(inst))
                } else {
                    None
                };

                let info = RunningInstanceInfo {
                    instance_id: *id,
                    state: ConnectionState::Connected {
                        health: HealthState::Healthy,
                    },
                    uptime_secs: inst.started_at.elapsed().as_secs(),
                    last_heartbeat_ms: Utc::now().timestamp_millis(),
                    node_info,
                    peers,
                    subnet_routes,
                    connectors,
                    mapped_listeners: inst.cfg.mapped_listeners.clone(),
                    vpn_portal,
                    tcp_proxies: vec![TcpProxyEntry {
                        src: "10.126.126.14:54320".into(),
                        dst: "192.168.10.20:443".into(),
                        transport: if inst.cfg.flags.enable_kcp_proxy {
                            TcpProxyTransport::Kcp
                        } else if inst.cfg.flags.enable_quic_proxy {
                            TcpProxyTransport::Quic
                        } else {
                            TcpProxyTransport::Tcp
                        },
                        state: TcpProxyState::Connected,
                        start_time_secs: inst.started_at.elapsed().as_secs(),
                    }],
                    acl_stats: AclStats {
                        rules: vec![
                            AclRuleStat {
                                rule_name: "Allow Admin SSH".into(),
                                chain_name: "default_inbound".into(),
                                action: "Allow".into(),
                                packet_count: 1420 + inst.tick * 3,
                                byte_count: 312_400 + inst.tick * 960,
                            },
                            AclRuleStat {
                                rule_name: "Block Guest SMB".into(),
                                chain_name: "default_inbound".into(),
                                action: "Drop".into(),
                                packet_count: 12,
                                byte_count: 1_920,
                            },
                        ],
                        total_allowed_packets: 28_400 + inst.tick * 42,
                        total_dropped_packets: 12,
                        active_conntrack_entries: 18,
                    },
                    events: inst.events.clone(),
                    rx_bps,
                    tx_bps,
                    effective_toml: inst.toml.clone(),
                };
                map.insert(*id, info);
            }
        }
        Ok(map)
    }

    async fn get_vpn_portal_info(&self, instance_id: Uuid) -> Result<Option<VpnPortalInfo>> {
        let guard = self.instances.read().await;
        Ok(guard
            .get(&instance_id)
            .filter(|i| i.cfg.vpn_portal.enabled)
            .map(build_sim_vpn_portal))
    }

    async fn patch_vpn_portal_clients(
        &self,
        instance_id: Uuid,
        patch: VpnPortalClientPatch,
    ) -> Result<()> {
        let mut guard = self.instances.write().await;
        if let Some(inst) = guard.get_mut(&instance_id) {
            match patch.action {
                VpnPortalPatchAction::Add => {
                    if let Some(client) = patch.client {
                        inst.wg_clients.retain(|c| c.name != client.name);
                        inst.wg_clients.push(client);
                    }
                }
                VpnPortalPatchAction::Remove => {
                    if let Some(client) = patch.client {
                        inst.wg_clients.retain(|c| c.name != client.name);
                    }
                }
                VpnPortalPatchAction::Clear => inst.wg_clients.clear(),
            }
            inst.events.push(self.next_evt(
                instance_id,
                EventKind::ConfigPatched {
                    summary: "Updated WireGuard VPN Portal clients".into(),
                },
            ));
        }
        Ok(())
    }

    async fn list_connectors(&self, instance_id: Uuid) -> Result<Vec<ConnectorInfo>> {
        let guard = self.instances.read().await;
        Ok(guard
            .get(&instance_id)
            .map(|i| {
                i.cfg
                    .peers
                    .iter()
                    .map(|p| ConnectorInfo {
                        uri: p.uri.clone(),
                        status: ConnectorStatus::Connected,
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn list_mapped_listeners(&self, instance_id: Uuid) -> Result<Vec<String>> {
        let guard = self.instances.read().await;
        Ok(guard
            .get(&instance_id)
            .map(|i| i.cfg.mapped_listeners.clone())
            .unwrap_or_default())
    }

    async fn list_tcp_proxies(&self, instance_id: Uuid) -> Result<Vec<TcpProxyEntry>> {
        let map = self.collect_info(&[instance_id]).await?;
        Ok(map
            .get(&instance_id)
            .map(|i| i.tcp_proxies.clone())
            .unwrap_or_default())
    }

    async fn get_acl_stats(&self, instance_id: Uuid) -> Result<AclStats> {
        let map = self.collect_info(&[instance_id]).await?;
        Ok(map
            .get(&instance_id)
            .map(|i| i.acl_stats.clone())
            .unwrap_or_default())
    }

    async fn set_log_level(&self, level: LogLevel) -> Result<()> {
        *self.log_level.write().await = level;
        Ok(())
    }

    async fn configure_web_client(&self, config_server_url: Option<&str>) -> Result<bool> {
        let norm = config_server_url
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let ok = norm.is_some();
        *self.config_server_url.write().await = norm;
        Ok(ok)
    }

    async fn is_web_client_connected(&self) -> bool {
        self.config_server_url.read().await.is_some()
    }

    async fn service_status(&self) -> ServiceStatus {
        *self.service_status.read().await
    }

    async fn service_control(&self, op: ServiceOp) -> Result<ServiceStatus> {
        let mut st = self.service_status.write().await;
        *st = match op {
            ServiceOp::Install { .. } | ServiceOp::Start | ServiceOp::Restart => {
                ServiceStatus::Running
            }
            ServiceOp::Stop => ServiceStatus::Stopped,
            ServiceOp::Uninstall => ServiceStatus::NotInstalled,
        };
        Ok(*st)
    }

    fn drain_logs(&self) -> Vec<LogEntry> {
        self.pending_logs
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default()
    }
}

fn build_sim_peers(
    local_host: &str,
    local_ip: &str,
    tick: u64,
    rx_total: u64,
    tx_total: u64,
) -> Vec<PeerRoutePair> {
    let jitter = ((tick % 5) as f64) * 0.3;
    vec![
        PeerRoutePair {
            peer_id: 1001,
            inst_id: "local".into(),
            hostname: local_host.into(),
            virtual_ipv4: Some(local_ip.into()),
            virtual_ipv6: Some("fd00:e7::14/64".into()),
            route_kind: RouteKind::Local,
            cost: 0,
            protocol: "—".into(),
            path_latency_ms: 0.0,
            loss_rate: 0.0,
            rx_bytes: rx_total,
            tx_bytes: tx_total,
            rx_bps: 0,
            tx_bps: 0,
            nat_type: NatType::FullCone,
            version: format!("v{}", crate::EASYTIER_COMPAT_VERSION),
            ..Default::default()
        },
        PeerRoutePair {
            peer_id: 4821,
            inst_id: "nas-home-inst".into(),
            hostname: "nas-home".into(),
            virtual_ipv4: Some("10.126.126.1".into()),
            virtual_ipv6: Some("fd00:e7::1".into()),
            route_kind: RouteKind::P2p,
            cost: 1,
            protocol: "wg6".into(),
            path_latency_ms: 11.4 + jitter,
            loss_rate: 0.0,
            rx_bytes: 4_820_000_000,
            tx_bytes: 1_210_000_000,
            rx_bps: 3_420_000,
            tx_bps: 820_000,
            nat_type: NatType::FullCone,
            version: format!("v{}", crate::EASYTIER_COMPAT_VERSION),
            proxy_cidrs: vec!["192.168.10.0/24->10.20.10.0/24".into()],
            conns: vec![
                PeerConnInfo {
                    conn_id: "conn-wg6-1".into(),
                    protocol: "wg6".into(),
                    local_addr: "[::]:11011".into(),
                    remote_addr: "[240e::1]:11011".into(),
                    resolved_remote_addr: Some("[240e::1]:11011".into()),
                    is_client: true,
                    latency_ms: 11.4 + jitter,
                    loss_rate: 0.0,
                    rx_bytes: 4_100_000_000,
                    tx_bytes: 980_000_000,
                    rx_packets: 3_200_000,
                    tx_packets: 890_000,
                    secure_auth_label: "Noise Verified".into(),
                    fec: Some(PeerConnFecStats {
                        active: true,
                        tx_sources: 880_000,
                        tx_repairs: 8_800,
                        rx_sources: 3_180_000,
                        rx_repairs: 31_800,
                        recovered: 14,
                        duplicates: 2,
                        invalid_packets: 0,
                    }),
                },
                PeerConnInfo {
                    conn_id: "conn-tcp-2".into(),
                    protocol: "tcp".into(),
                    local_addr: "192.168.1.5:51240".into(),
                    remote_addr: "203.0.113.8:11010".into(),
                    resolved_remote_addr: None,
                    is_client: true,
                    latency_ms: 24.0 + jitter,
                    loss_rate: 0.0,
                    rx_bytes: 720_000_000,
                    tx_bytes: 230_000_000,
                    rx_packets: 510_000,
                    tx_packets: 190_000,
                    secure_auth_label: "Noise Verified".into(),
                    fec: None,
                },
            ],
            ..Default::default()
        },
        PeerRoutePair {
            peer_id: 5102,
            inst_id: "office-pc-inst".into(),
            hostname: "office-pc".into(),
            virtual_ipv4: Some("10.126.126.8".into()),
            route_kind: RouteKind::Relay { hops: 2 },
            cost: 2,
            protocol: "quic".into(),
            path_latency_ms: 48.2 + jitter,
            loss_rate: 0.2,
            rx_bytes: 890_000_000,
            tx_bytes: 340_000_000,
            rx_bps: 450_000,
            tx_bps: 210_000,
            nat_type: NatType::Symmetric,
            version: format!("v{}", crate::EASYTIER_COMPAT_VERSION),
            next_hop_peer_id: Some(9001),
            latency_first_alt_hop: Some(4821),
            latency_first_alt_latency_ms: Some(44.5),
            proxy_cidrs: vec!["172.16.0.0/16".into()],
            ..Default::default()
        },
        PeerRoutePair {
            peer_id: 6230,
            inst_id: "mate70-pro-inst".into(),
            hostname: "mate70-pro-ohos".into(),
            virtual_ipv4: Some("10.126.126.22".into()),
            route_kind: RouteKind::P2p,
            cost: 1,
            protocol: "udp".into(),
            path_latency_ms: 19.0 + jitter,
            loss_rate: 0.0,
            rx_bytes: 1_240_000_000,
            tx_bytes: 410_000_000,
            rx_bps: 950_000,
            tx_bps: 150_000,
            nat_type: NatType::PortRestricted,
            version: format!("v{}", crate::EASYTIER_COMPAT_VERSION),
            ..Default::default()
        },
        PeerRoutePair {
            peer_id: 9001,
            inst_id: "hk-relay-inst".into(),
            hostname: "hk-relay".into(),
            virtual_ipv4: None,
            route_kind: RouteKind::Server,
            cost: 1,
            protocol: "tcp".into(),
            path_latency_ms: 31.0 + jitter,
            loss_rate: 0.0,
            rx_bytes: 620_000_000,
            tx_bytes: 590_000_000,
            rx_bps: 210_000,
            tx_bps: 180_000,
            nat_type: NatType::OpenInternet,
            version: format!("v{}", crate::EASYTIER_COMPAT_VERSION),
            ..Default::default()
        },
        PeerRoutePair {
            peer_id: 9012,
            inst_id: "overlay-guest".into(),
            hostname: "guest-laptop".into(),
            virtual_ipv4: Some("10.126.126.99".into()),
            route_kind: RouteKind::Overlay {
                owner_peer_id: 4821,
            },
            cost: 2,
            protocol: "wg".into(),
            path_latency_ms: 28.6 + jitter,
            loss_rate: 0.0,
            rx_bytes: 84_000_000,
            tx_bytes: 21_000_000,
            rx_bps: 42_000,
            tx_bps: 12_000,
            nat_type: NatType::Restricted,
            version: format!("v{}", crate::EASYTIER_COMPAT_VERSION),
            is_credential_peer: true,
            ..Default::default()
        },
    ]
}

fn build_sim_subnet_routes(
    cfg: &NetworkConfig,
    local_host: &str,
    local_ip: &str,
) -> Vec<SubnetRouteEntry> {
    let mut routes = Vec::new();
    for pn in &cfg.proxy_networks {
        routes.push(SubnetRouteEntry {
            cidr: pn.cidr.clone(),
            mapped_cidr: pn.mapped_cidr.clone(),
            is_local_advertised: true,
            is_exit_node: pn.cidr == "0.0.0.0/0",
            source_hostname: local_host.into(),
            source_virtual_ip: Some(local_ip.into()),
            hops: 0,
            path_latency_ms: 0.0,
            tun_status: if !cfg.flags.enable_tun {
                OsTunRouteStatus::SkippedConflict
            } else {
                OsTunRouteStatus::Active
            },
            status_reason: (!cfg.flags.enable_tun).then(|| "no_tun mode enabled".into()),
        });
    }
    let remote_status = if cfg.enable_manual_routes && !cfg.routes.is_empty() {
        OsTunRouteStatus::ManualOverride
    } else if !cfg.flags.enable_tun {
        OsTunRouteStatus::SkippedConflict
    } else {
        OsTunRouteStatus::Active
    };
    routes.push(SubnetRouteEntry {
        cidr: "192.168.10.0/24".into(),
        mapped_cidr: Some("10.20.10.0/24".into()),
        is_local_advertised: false,
        is_exit_node: false,
        source_hostname: "nas-home".into(),
        source_virtual_ip: Some("10.126.126.1".into()),
        hops: 1,
        path_latency_ms: 11.4,
        tun_status: remote_status,
        status_reason: (remote_status == OsTunRouteStatus::ManualOverride)
            .then(|| "Overridden by manual routes[]".into()),
    });
    routes.push(SubnetRouteEntry {
        cidr: "172.16.0.0/16".into(),
        mapped_cidr: None,
        is_local_advertised: false,
        is_exit_node: false,
        source_hostname: "office-pc".into(),
        source_virtual_ip: Some("10.126.126.8".into()),
        hops: 2,
        path_latency_ms: 48.2,
        tun_status: remote_status,
        status_reason: None,
    });
    routes
}

fn build_sim_vpn_portal(inst: &SimInstance) -> VpnPortalInfo {
    let endpoint = inst
        .cfg
        .vpn_portal
        .external_endpoint_override
        .clone()
        .unwrap_or_else(|| format!("203.0.113.42:{}", inst.cfg.vpn_portal.wireguard_listen.rsplit(':').next().unwrap_or("22022")));

    let clients = inst
        .wg_clients
        .iter()
        .enumerate()
        .map(|(idx, c)| {
            let client_keys = generate_x25519_keypair();
            let conf = generate_wireguard_client_conf(
                &inst.wg_server_priv,
                &client_keys.private_key,
                c,
                &endpoint,
                &["10.126.126.0/24".into()],
                inst.cfg.flags.accept_dns.then_some("100.100.100.101"),
                inst.cfg.flags.mtu,
            )
            .unwrap_or_default();
            let online = idx == 0;
            VpnPortalClientInfo {
                name: c.name.clone(),
                virtual_ip: c.virtual_ip.clone(),
                groups: c.groups.clone(),
                state: if online {
                    VpnPortalClientState::Online
                } else {
                    VpnPortalClientState::Offline
                },
                peer_id: online.then_some(7000 + idx as u32),
                endpoint: online.then(|| "198.51.100.77:51820".into()),
                tunnel_ip: online.then(|| c.virtual_ip.clone()),
                client_config: conf,
                error: None,
            }
        })
        .collect();

    VpnPortalInfo {
        vpn_type: "wireguard".into(),
        listener: Some(inst.cfg.vpn_portal.wireguard_listen.clone()),
        clients,
    }
}

// ============================================================================
// 4. High-level EngineManager facade
// ============================================================================

/// Selects the best available `EngineDriver` for the current platform (auto-discovering
/// `easytier-core` on Desktop or falling back gracefully to `SimulatedDriver`).
pub struct EngineManager {
    driver: Arc<dyn EngineDriver>,
    logs: Mutex<LogStore>,
}

impl EngineManager {
    /// Creates an [`EngineManager`] backed by the deterministic in-memory [`SimulatedDriver`]
    /// (for headless UI tests and offline previews).
    pub fn simulated() -> Self {
        Self::with_driver(Arc::new(SimulatedDriver::new()), LogStore::default())
    }

    /// Creates an [`EngineManager`] backed by the real in-process upstream EasyTier `v2.7.2`
    /// [`crate::EmbeddedEasyTierDriver`] and registers it in the global FFI TUN bridge registry.
    #[cfg(feature = "embedded-easytier")]
    pub fn embedded(
        custom_bin_dir: Option<&str>,
        runtime_dir: PathBuf,
        rpc_portal: String,
        compact_mobile: bool,
    ) -> Self {
        let driver = Arc::new(crate::EmbeddedEasyTierDriver::new(
            runtime_dir,
            rpc_portal,
            custom_bin_dir.map(str::to_string),
            compact_mobile,
        ));
        crate::ffi::register_global_embedded_driver(&driver);
        Self::with_driver(driver, LogStore::default())
    }

    /// Selects the primary Desktop/Cross-Platform driver:
    /// 1. If the user explicitly configured a custom external `easytier-core` binary path and it
    ///    exists on disk, use [`ProcessCliDriver`].
    /// 2. Otherwise, when built with `embedded-easytier` (default), use the real in-process
    ///    upstream EasyTier `v2.7.2` [`crate::EmbeddedEasyTierDriver`].
    /// 3. Otherwise (`--no-default-features` pure-Rust cross-check build), discover PATH binaries
    ///    or fall back to [`SimulatedDriver`].
    pub fn auto_desktop(
        custom_bin_dir: Option<&str>,
        runtime_dir: PathBuf,
        rpc_portal: String,
    ) -> Self {
        let explicit_custom = custom_bin_dir.map(str::trim).filter(|s| !s.is_empty());
        if let Some(dir) = explicit_custom
            && let Some((core_bin, cli_bin)) = discover_easytier_binaries(Some(dir))
        {
            return Self::with_driver(
                Arc::new(ProcessCliDriver::new(core_bin, cli_bin, runtime_dir, rpc_portal)),
                LogStore::default(),
            );
        }

        #[cfg(feature = "embedded-easytier")]
        {
            Self::embedded(explicit_custom, runtime_dir, rpc_portal, false)
        }

        #[cfg(not(feature = "embedded-easytier"))]
        {
            if let Some((core_bin, cli_bin)) = discover_easytier_binaries(None) {
                Self::with_driver(
                    Arc::new(ProcessCliDriver::new(core_bin, cli_bin, runtime_dir, rpc_portal)),
                    LogStore::default(),
                )
            } else {
                Self::simulated()
            }
        }
    }

    /// Selects the primary Mobile/HarmonyOS driver (compact in-process EasyTier `v2.7.2` core
    /// ready for OS VPN TUN file-descriptor attachment).
    pub fn auto_mobile(runtime_dir: PathBuf, rpc_portal: String) -> Self {
        #[cfg(feature = "embedded-easytier")]
        {
            Self::embedded(None, runtime_dir, rpc_portal, true)
        }
        #[cfg(not(feature = "embedded-easytier"))]
        {
            let _ = (runtime_dir, rpc_portal);
            Self::simulated()
        }
    }

    pub fn with_driver(driver: Arc<dyn EngineDriver>, logs: LogStore) -> Self {
        Self {
            driver,
            logs: Mutex::new(logs),
        }
    }

    pub fn driver(&self) -> Arc<dyn EngineDriver> {
        self.driver.clone()
    }

    pub fn driver_kind(&self) -> EngineDriverKind {
        self.driver.kind()
    }

    pub fn capabilities(&self) -> DriverCapabilities {
        self.driver.capabilities()
    }

    pub fn sync_driver_logs(&self) -> Vec<LogEntry> {
        let fresh = self.driver.drain_logs();
        if let Ok(mut store) = self.logs.lock() {
            for e in &fresh {
                store.push(e.level, e.source, e.instance_id, e.message.clone());
            }
        }
        fresh
    }

    pub fn with_log_store<R>(&self, f: impl FnOnce(&mut LogStore) -> R) -> R {
        let mut store = self.logs.lock().expect("log store lock");
        f(&mut store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        CompressionAlgo, ConfigPermission, DhcpMode, EncryptionAlgorithm, P2pMode, PeerConfig,
        ProxyNetworkConfig, TargetOsHint,
    };
    use crate::probes::parse_stun_binding_response;
    use crate::share_codec::{
        ShareOptions, allocate_next_wg_client_ip, build_share_artifacts, decode_easytier_uri,
        encode_easytier_uri, export_cli_args, parse_cli_args, parse_derp_map_json,
        smart_import_text, ImportedSourceKind,
    };
    use crate::storage::ProfileStorage;
    use crate::toml_codec::{detect_env_placeholders, generate_toml, merge_toml, parse_toml, redact_toml_secrets};

    #[test]
    fn toml_roundtrip_all_v272_fields_and_positive_flags() {
        let mut cfg = NetworkConfig::new_blank("prod-mesh");
        cfg.hostname = Some("node-alpha".into());
        cfg.dhcp = DhcpMode::BootstrapCidr("10.88.0.0/24".into());
        cfg.ipv6 = Some("fd00:88::1/64".into());
        cfg.ipv6_public_addr_auto = true;
        cfg.peers = vec![PeerConfig {
            uri: "wg://peer.example.com:11011".into(),
            peer_public_key: Some("PUBKEY_BASE64".into()),
        }];
        cfg.proxy_networks = vec![ProxyNetworkConfig {
            cidr: "192.168.10.0/24".into(),
            mapped_cidr: Some("10.20.10.0/24".into()),
            allow: vec!["admin".into()],
        }];
        cfg.rpc_portal_whitelist = vec!["127.0.0.1/32".into(), "10.0.0.0/8".into()];
        cfg.stun_servers = vec!["udp://stun.miwifi.com:3478".into()];
        cfg.flags.enable_encryption = true;
        cfg.flags.encryption_algorithm = EncryptionAlgorithm::ChaCha20;
        cfg.flags.data_compress_algo = CompressionAlgo::Zstd;
        cfg.flags.p2p_mode = P2pMode::Lazy;
        cfg.flags.enable_udp_hole_punching = false;
        cfg.flags.enable_tun = false;
        cfg.flags.enable_udp_fec = true;
        cfg.flags.socket_mark = Some(42);
        cfg.flags.enable_udp_broadcast_relay = true;
        cfg.flags.foreign_relay_bps_limit = Some(10_000_000);
        cfg.flags.instance_recv_bps_limit = Some(50_000_000);
        cfg.vpn_portal.enabled = true;
        cfg.vpn_portal.wireguard_private_key = Some("SECRET_WG_KEY".into());
        cfg.vpn_portal.clients.push(VpnPortalClientConfig {
            name: "phone-1".into(),
            virtual_ip: "10.88.0.100/24".into(),
            groups: vec!["admin".into()],
        });

        let toml_out = generate_toml(&cfg, false);
        assert!(toml_out.contains("encryption_algorithm = \"chacha20\""));
        assert!(toml_out.contains("data_compress_algo = \"Zstd\""));
        assert!(toml_out.contains("lazy_p2p = true"));
        assert!(toml_out.contains("disable_udp_hole_punching = true"));
        assert!(toml_out.contains("no_tun = true"));
        assert!(toml_out.contains("socket_mark = 42"));
        assert!(toml_out.contains("mapped_cidr = \"10.20.10.0/24\""));

        let (parsed, perm) = parse_toml(&toml_out).expect("parse roundtrip");
        assert_eq!(perm, ConfigPermission::Writable);
        assert_eq!(parsed.network_name, "prod-mesh");
        assert_eq!(parsed.dhcp, DhcpMode::BootstrapCidr("10.88.0.0/24".into()));
        assert_eq!(parsed.flags.encryption_algorithm, EncryptionAlgorithm::ChaCha20);
        assert_eq!(parsed.flags.data_compress_algo, CompressionAlgo::Zstd);
        assert_eq!(parsed.flags.p2p_mode, P2pMode::Lazy);
        assert!(!parsed.flags.enable_udp_hole_punching);
        assert!(!parsed.flags.enable_tun);
        assert!(parsed.flags.enable_udp_fec);
        assert_eq!(parsed.flags.socket_mark, Some(42));
        assert!(parsed.flags.enable_udp_broadcast_relay);
        assert_eq!(parsed.rpc_portal_whitelist, vec!["127.0.0.1/32", "10.0.0.0/8"]);
        assert_eq!(parsed.peers[0].peer_public_key.as_deref(), Some("PUBKEY_BASE64"));
        assert_eq!(parsed.proxy_networks[0].mapped_cidr.as_deref(), Some("10.20.10.0/24"));

        let redacted = redact_toml_secrets(&toml_out);
        assert!(!redacted.contains("SECRET_WG_KEY"));
        assert!(redacted.contains("<redacted>"));
    }

    #[test]
    fn lossless_merge_preserves_comments_and_unknown_keys() {
        let original = r#"# User custom header comment
custom_vendor_key = "keep-me"
instance_name = "demo"
dhcp = true

[network_identity]
network_name = "old-name"
network_secret = "old-sec"
"#;
        let (mut cfg, _) = parse_toml(original).unwrap();
        cfg.network_name = "new-name".into();
        let merged = merge_toml(original, &cfg);
        assert!(merged.contains("# User custom header comment"));
        assert!(merged.contains("custom_vendor_key = \"keep-me\""));
        assert!(merged.contains("network_name = \"new-name\""));
    }

    #[test]
    fn legacy_disable_flags_and_env_readonly_detection() {
        let raw = r#"
instance_name = "env-net"
[network_identity]
network_name = "corp"
network_secret = "${CORP_SECRET}"

[flags]
disable_encryption = true
disable_ipv6 = true
enable_magic_dns = true
enable_private_mode = true
tld_dns_zone = "corp.internal."
"#;
        assert!(detect_env_placeholders(raw));
        let (cfg, perm) = parse_toml(raw).unwrap();
        assert_eq!(perm, ConfigPermission::ReadOnlyEnv);
        assert!(!cfg.flags.enable_encryption);
        assert!(!cfg.flags.enable_ipv6);
        assert!(cfg.flags.accept_dns);
        assert!(cfg.flags.private_mode);
        assert_eq!(
            cfg.dns.as_ref().and_then(|d| d.domain.as_deref()),
            Some("corp.internal.")
        );
    }

    #[test]
    fn share_uri_qr_cli_derp_and_strip_local() {
        let mut cfg = NetworkConfig::new_blank("team-mesh");
        cfg.hostname = Some("secret-macbook".into());
        cfg.dhcp = DhcpMode::Disabled;
        cfg.ipv4 = Some("10.126.126.9/24".into());
        cfg.network_secret = Some("top-secret".into());

        let artifacts = build_share_artifacts(&cfg, ShareOptions::default()).unwrap();
        assert!(artifacts.uri.starts_with("easytier://v1/"));
        assert!(artifacts.qr_svg.contains("<svg"));
        assert!(artifacts.cli_command.contains("--network-name team-mesh"));

        let decoded = decode_easytier_uri(&artifacts.uri).unwrap();
        assert_eq!(decoded.network_name, "team-mesh");
        assert!(decoded.hostname.is_none());
        assert!(decoded.ipv4.is_none());
        assert_eq!(decoded.dhcp, DhcpMode::Enabled);

        let uri_full = encode_easytier_uri(
            &cfg,
            ShareOptions {
                strip_device_local: false,
                include_secrets: true,
            },
        )
        .unwrap();
        let decoded_full = decode_easytier_uri(&uri_full).unwrap();
        assert_eq!(decoded_full.hostname.as_deref(), Some("secret-macbook"));

        let cli = export_cli_args(&cfg, false);
        let from_cli = parse_cli_args(&cli).unwrap();
        assert_eq!(from_cli.network_name, "team-mesh");
        assert_eq!(from_cli.ipv4.as_deref(), Some("10.126.126.9/24"));

        let derp_json = r#"{"Regions":{"1":{"Nodes":[{"HostName":"derp1.example.com","DERPPort":443},{"HostName":"derp2.example.com","DERPPort":8443}]}}}"#;
        let uris = parse_derp_map_json(derp_json).unwrap();
        assert_eq!(uris.len(), 2);
        assert_eq!(uris[0], "derp://derp1.example.com");
        assert_eq!(uris[1], "derp://derp2.example.com:8443");

        let smart = smart_import_text(derp_json).unwrap();
        assert_eq!(smart.source_kind, ImportedSourceKind::DerpMapJson);
        assert_eq!(smart.derp_uris.len(), 2);
    }

    #[test]
    fn wireguard_keygen_ip_allocation_and_conf_generation() {
        let server = generate_x25519_keypair();
        let client_kp = generate_x25519_keypair();
        assert_ne!(server.private_key, server.public_key);

        let next_ip = allocate_next_wg_client_ip(
            Some("10.126.126.14/24"),
            &["10.126.126.100/24".into()],
            &[VpnPortalClientConfig {
                name: "a".into(),
                virtual_ip: "10.126.126.101/24".into(),
                groups: Vec::new(),
            }],
        );
        assert_eq!(next_ip, "10.126.126.102/24");

        let conf = generate_wireguard_client_conf(
            &server.private_key,
            &client_kp.private_key,
            &VpnPortalClientConfig {
                name: "iphone".into(),
                virtual_ip: next_ip,
                groups: Vec::new(),
            },
            "vpn.example.com:22022",
            &["10.126.126.0/24".into()],
            Some("100.100.100.101"),
            1360,
        )
        .unwrap();
        assert!(conf.contains(&format!("PublicKey = {}", server.public_key)));
        assert!(conf.contains("Endpoint = vpn.example.com:22022"));
    }

    #[test]
    fn validator_catches_harmonyos_faketcp_and_cidr_mismatch() {
        let mut cfg = NetworkConfig::new_blank("ohos-test");
        cfg.peers.push(PeerConfig::new("faketcp://1.2.3.4:11010"));
        cfg.proxy_networks.push(ProxyNetworkConfig {
            cidr: "192.168.10.0/24".into(),
            mapped_cidr: Some("10.20.0.0/16".into()),
            allow: Vec::new(),
        });
        let report = cfg.validate(TargetOsHint::HarmonyOs);
        assert!(!report.is_valid());
        assert!(report.issues.iter().any(|i| i.message_en.contains("faketcp")));
        assert!(report.issues.iter().any(|i| i.message_en.contains("Mapped CIDR prefix")));
    }

    #[test]
    fn stun_xor_mapped_address_parser() {
        let tx_id = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let mut pkt = vec![0u8; 32];
        pkt[0..2].copy_from_slice(&0x0101u16.to_be_bytes());
        pkt[2..4].copy_from_slice(&12u16.to_be_bytes());
        pkt[4..8].copy_from_slice(&0x2112_A442u32.to_be_bytes());
        pkt[8..20].copy_from_slice(&tx_id);
        // XOR-MAPPED-ADDRESS (0x0020), len 8, IPv4 203.0.113.42:11010
        pkt[20..22].copy_from_slice(&0x0020u16.to_be_bytes());
        pkt[22..24].copy_from_slice(&8u16.to_be_bytes());
        pkt[25] = 0x01;
        let xport = 11010u16 ^ 0x2112;
        pkt[26..28].copy_from_slice(&xport.to_be_bytes());
        let xip = u32::from(std::net::Ipv4Addr::new(203, 0, 113, 42)) ^ 0x2112_A442;
        pkt[28..32].copy_from_slice(&xip.to_be_bytes());

        let parsed = parse_stun_binding_response(&pkt, &tx_id).unwrap();
        assert_eq!(parsed.to_string(), "203.0.113.42:11010");
    }

    #[test]
    fn storage_roundtrip_and_backup_restore() {
        let tmp = std::env::temp_dir().join(format!("et_gui_test_{}", Uuid::new_v4()));
        let storage = ProfileStorage::new(&tmp);
        let seeds = ProfileStorage::seed_sample_profiles();
        assert_eq!(seeds.len(), 4);

        let mut state = crate::storage::PersistedAppState::default();
        for p in &seeds {
            storage.save_profile(p).unwrap();
            state.profile_order.push(p.instance_id);
            state.profile_meta.insert(
                p.instance_id,
                crate::storage::StoredProfileMeta {
                    instance_id: p.instance_id,
                    display_name: p.display_name.clone(),
                    pinned: p.pinned,
                    config_source: p.config_source,
                    external_wg_endpoint: p.vpn_portal.external_endpoint_override.clone(),
                },
            );
        }
        storage.save_state(&state).unwrap();

        let reloaded_state = storage.load_state().unwrap();
        let reloaded_profiles = storage.load_profiles(&reloaded_state).unwrap();
        assert_eq!(reloaded_profiles.len(), 4);
        assert!(reloaded_profiles.iter().any(|p| p.permission.is_env_locked()));

        let backup = storage
            .export_backup_json(&reloaded_state.settings, &reloaded_profiles)
            .unwrap();
        let (_settings, restored) = ProfileStorage::import_backup_json(&backup).unwrap();
        assert_eq!(restored.len(), 4);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn simulated_driver_lifecycle_telemetry_and_wg_patch() {
        let driver = SimulatedDriver::with_transition_delay(0);
        let seeds = ProfileStorage::seed_sample_profiles();
        let prod = &seeds[0];
        let toml = generate_toml(prod, false);

        driver.start_instance(prod, &toml, None).await.unwrap();
        let map = driver.collect_info(&[prod.instance_id]).await.unwrap();
        let info = map.get(&prod.instance_id).expect("running info");
        assert!(info.state.is_connected());
        assert!(info.peers.len() >= 5);
        assert!(info.peers.iter().any(|p| matches!(p.route_kind, RouteKind::Relay { .. }) && p.path_latency_ms > 0.0));
        assert!(info.vpn_portal.as_ref().unwrap().clients.len() == 2);

        driver
            .patch_vpn_portal_clients(
                prod.instance_id,
                VpnPortalClientPatch {
                    action: VpnPortalPatchAction::Add,
                    client: Some(VpnPortalClientConfig {
                        name: "new-pad".into(),
                        virtual_ip: "10.126.126.105/24".into(),
                        groups: vec!["admin".into()],
                    }),
                },
            )
            .await
            .unwrap();
        let vp = driver.get_vpn_portal_info(prod.instance_id).await.unwrap().unwrap();
        assert_eq!(vp.clients.len(), 3);

        driver.stop_instance(prod.instance_id).await.unwrap();
        let after = driver.collect_info(&[prod.instance_id]).await.unwrap();
        assert!(after.is_empty());
    }

    #[test]
    fn dhcp_cidr_fields_roundtrip_merge_and_validate() {
        let mut cfg = NetworkConfig::new_blank("dhcp-cidr-net");
        cfg.dhcp = DhcpMode::Enabled;
        cfg.dhcp_ipv4_cidr = Some("10.99.0.0/24".into());
        cfg.dhcpv6 = DhcpMode::Enabled;
        cfg.dhcp_ipv6_cidr = Some("fd00:99::/64".into());
        assert!(cfg.validate(TargetOsHint::Desktop).is_valid());

        let toml_out = generate_toml(&cfg, false);
        assert!(toml_out.contains("dhcp_ipv4_cidr = \"10.99.0.0/24\""));
        assert!(toml_out.contains("dhcp_ipv6_cidr = \"fd00:99::/64\""));

        let (parsed, _) = parse_toml(&toml_out).expect("parse dhcp cidr");
        assert_eq!(parsed.dhcp_ipv4_cidr.as_deref(), Some("10.99.0.0/24"));
        assert_eq!(parsed.dhcp_ipv6_cidr.as_deref(), Some("fd00:99::/64"));

        // Lossless merge preserves user comment while updating dhcp_ipv4_cidr
        let original = "# keep me\ninstance_name = \"dhcp-cidr-net\"\ndhcp = true\n";
        let merged = merge_toml(original, &cfg);
        assert!(merged.contains("# keep me"));
        assert!(merged.contains("dhcp_ipv4_cidr = \"10.99.0.0/24\""));

        // Invalid CIDRs trigger validation errors
        cfg.dhcp_ipv4_cidr = Some("not-a-cidr".into());
        cfg.dhcp_ipv6_cidr = Some("bad-v6".into());
        let report = cfg.validate(TargetOsHint::Desktop);
        assert!(!report.is_valid());
        assert!(report.issues.iter().any(|i| i.field == "dhcp_ipv4_cidr"));
        assert!(report.issues.iter().any(|i| i.field == "dhcp_ipv6_cidr"));
    }

    #[test]
    fn process_cli_port_allocation_stderr_and_all_json_parsers() {
        // 1. Unique per-instance RPC port allocation (zero collisions)
        let p1 = allocate_rpc_portal_str("127.0.0.1:15888", &[]);
        assert_eq!(p1, "127.0.0.1:15888");
        let p2 = allocate_rpc_portal_str("127.0.0.1:15888", std::slice::from_ref(&p1));
        assert_eq!(p2, "127.0.0.1:15889");
        let p3 = allocate_rpc_portal_str("tcp://127.0.0.1:15888", &[p1, p2]);
        assert_eq!(p3, "127.0.0.1:15890");
        let p_v6 = allocate_rpc_portal_str("[::1]:15888", &["[::1]:15888".into()]);
        assert_eq!(p_v6, "[::1]:15889");

        // 2. Stderr log level inference
        assert_eq!(infer_stderr_log_level("Error: permission denied opening tun"), LogLevel::Error);
        assert_eq!(infer_stderr_log_level("retrying handshake on udp"), LogLevel::Warn);
        assert_eq!(infer_stderr_log_level("2026-12-26 [INFO] ready"), LogLevel::Info);

        // 3. `easytier-cli -o json node`
        let node_json = serde_json::json!([
            {"key": "Virtual IPv4", "value": "10.126.126.14/24"},
            {"key": "Hostname", "value": "studio-mac"},
            {"key": "Peer ID", "value": "4821"},
            {"key": "Version", "value": "2.7.2-abcdef"},
            {"key": "UDP NAT Type", "value": "FullCone"},
            {"key": "Public IP", "value": "203.0.113.10"},
            {"key": "Listener 1", "value": "udp://0.0.0.0:11010"}
        ]);
        let mut node = NodeInfo::default();
        parse_cli_node_json(&node_json, &mut node);
        assert_eq!(node.virtual_ipv4.as_deref(), Some("10.126.126.14/24"));
        assert_eq!(node.hostname, "studio-mac");
        assert_eq!(node.peer_id, 4821);
        assert_eq!(node.version, "2.7.2-abcdef");
        assert_eq!(node.udp_nat, NatType::FullCone);
        assert_eq!(node.public_ips, vec!["203.0.113.10"]);
        assert_eq!(node.listeners, vec!["udp://0.0.0.0:11010"]);

        // 4. `easytier-cli -o json peer`
        let peer_json = serde_json::json!([
            {"ipv4": "10.126.126.14", "hostname": "studio-mac", "cost": "Local", "lat_ms": "-", "loss_rate": "-", "rx_bytes": "-", "tx_bytes": "-", "tunnel_proto": "-", "nat_type": "FullCone", "version": "2.7.2"},
            {"ipv4": "10.126.126.1", "hostname": "nas-home", "cost": "p2p", "lat_ms": "11.4", "loss_rate": "0.2%", "rx_bytes": "1.5 MiB", "tx_bytes": "512 KiB", "tunnel_proto": "wg6", "nat_type": "Restricted", "version": "2.7.2"},
            {"ipv4": "10.126.126.8", "hostname": "office-pc", "cost": "relay(2)", "lat_ms": "48.2", "loss_rate": "1.5%", "rx_bytes": "200 KB", "tx_bytes": "100 KB", "tunnel_proto": "quic", "nat_type": "Symmetric", "version": "2.7.2"}
        ]);
        let peers = parse_cli_peers_json(&peer_json);
        assert_eq!(peers.len(), 3);
        assert_eq!(peers[0].route_kind, RouteKind::Local);
        assert_eq!(peers[1].route_kind, RouteKind::P2p);
        assert!((peers[1].path_latency_ms - 11.4).abs() < 0.01);
        assert_eq!(peers[1].rx_bytes, 1_572_864);
        assert_eq!(peers[2].route_kind, RouteKind::Relay { hops: 2 });

        // 5. `route`, `connector`, `mapped-listener`, `proxy`, `vpn-portal`, `acl`, `stats`
        let cfg = NetworkConfig::new_blank("t");
        let route_json = serde_json::json!([
            {"ipv4": "10.126.126.1", "hostname": "nas-home", "proxy_cidrs": "192.168.10.0/24->10.20.10.0/24, 0.0.0.0/0", "cost": 1, "next_hop_lat": "11.4"}
        ]);
        let routes = parse_cli_routes_json(&route_json, &cfg);
        assert_eq!(routes.len(), 2);
        assert_eq!(routes[0].cidr, "192.168.10.0/24");
        assert_eq!(routes[0].mapped_cidr.as_deref(), Some("10.20.10.0/24"));
        assert!(routes[1].is_exit_node);

        let conn_json = serde_json::json!([{"url": "tcp://public.easytier.cn:11010", "status": "CONNECTED"}]);
        assert_eq!(parse_cli_connectors_json(&conn_json)[0].status, ConnectorStatus::Connected);

        let mapped_json = serde_json::json!(["udp://203.0.113.10:11010", {"url": "wg://203.0.113.10:11011"}]);
        assert_eq!(parse_cli_mapped_listeners_json(&mapped_json).len(), 2);

        let proxy_json = serde_json::json!([{"src": "127.0.0.1:8080", "dst": "10.126.126.1:80", "transport_type": "kcp", "state": "connected"}]);
        let proxies = parse_cli_proxies_json(&proxy_json);
        assert_eq!(proxies.len(), 1);
        assert_eq!(proxies[0].transport, TcpProxyTransport::Kcp);

        let vpn_json = serde_json::json!({
            "vpn_type": "wireguard",
            "listener": "0.0.0.0:22022",
            "clients": [{"name": "iphone", "virtual_ip": "10.126.126.100/24", "state": "online", "endpoint": "198.51.100.5:51820", "client_config": "[Interface]"}]
        });
        let vp = parse_cli_vpn_portal_json(&vpn_json).expect("vpn portal");
        assert_eq!(vp.clients.len(), 1);
        assert_eq!(vp.clients[0].state, VpnPortalClientState::Online);

        let acl_json = serde_json::json!({
            "total_allowed_packets": 120,
            "total_dropped_packets": 4,
            "active_conntrack_entries": 6,
            "rules": [{"rule_name": "allow-ssh", "chain_name": "inbound", "action": "Allow", "packet_count": 42, "byte_count": 4096}]
        });
        let acl = parse_cli_acl_stats_json(&acl_json);
        assert_eq!(acl.total_allowed_packets, 120);
        assert_eq!(acl.rules.len(), 1);

        let stats_json = serde_json::json!([
            {"metric_name": "traffic_bytes_rx", "value": 10000},
            {"metric_name": "traffic_bytes_tx", "value": 4000}
        ]);
        assert_eq!(parse_cli_stats_json(&stats_json), (10000, 4000));
    }

    #[tokio::test]
    async fn process_cli_driver_remote_mode_attaches_without_spawning() {
        let driver = ProcessCliDriver::new(
            PathBuf::from("/nonexistent/easytier-core"),
            None,
            std::env::temp_dir(),
            "127.0.0.1:15888".into(),
        );
        driver
            .configure_remote_rpc(Some("tcp://192.168.1.2:15888"))
            .await
            .unwrap();
        assert_eq!(
            driver.remote_rpc_url().await.as_deref(),
            Some("192.168.1.2:15888")
        );

        // Even with a nonexistent local binary, Remote RPC attaches cleanly without spawning!
        let cfg = NetworkConfig::new_blank("remote-net");
        let toml = generate_toml(&cfg, false);
        driver.start_instance(&cfg, &toml, None).await.unwrap();
        let map = driver.collect_info(&[cfg.instance_id]).await.unwrap();
        assert!(map.contains_key(&cfg.instance_id));
        driver.stop_instance(cfg.instance_id).await.unwrap();
    }

    #[test]
    fn easytier_uri_autoconnect_query_overrides_and_ffi_symbol_table() {
        let mut cfg = NetworkConfig::new_blank("e2e-live");
        cfg.network_secret = Some("secret-2026".into());
        let base_uri = encode_easytier_uri(
            &cfg,
            ShareOptions {
                strip_device_local: true,
                include_secrets: true,
            },
        )
        .unwrap();

        let full_uri = format!(
            "{base_uri}?autoconnect=1&name=Live%20Mesh&hostname=sim-node&no_tun=1&peer=tcp%3A%2F%2F10.0.2.2%3A21010&pf=28084:10.188.88.1:18080&socks5=29084#e2e"
        );
        let imported = smart_import_text(&full_uri).expect("smart_import_text with query params");
        assert!(imported.auto_connect);
        let parsed = imported.config.expect("parsed config");
        assert_eq!(parsed.label(), "Live Mesh");
        assert_eq!(parsed.hostname.as_deref(), Some("sim-node"));
        assert!(!parsed.flags.enable_tun);
        assert!(parsed.flags.use_smoltcp);
        assert_eq!(parsed.peers.len(), 1);
        assert_eq!(parsed.peers[0].uri, "tcp://10.0.2.2:21010");
        assert_eq!(parsed.port_forwards.len(), 1);
        assert_eq!(parsed.port_forwards[0].bind_port, 28084);
        assert_eq!(parsed.port_forwards[0].dst_ip, "10.188.88.1");
        assert_eq!(parsed.port_forwards[0].dst_port, 18080);
        assert_eq!(
            parsed.socks5_proxy.as_deref(),
            Some("socks5://127.0.0.1:29084")
        );

        // Verify exported FFI symbol table and invalid UUID argument handling.
        let syms = crate::ffi::exported_ffi_symbol_table();
        assert!(syms.iter().all(|&addr| addr != 0));
        let bad_uuid = std::ffi::CString::new("not-a-uuid").unwrap();
        let rc = unsafe { crate::ffi::easytier_gui_attach_tun_fd(bad_uuid.as_ptr(), 42) };
        assert_eq!(rc, -1);
        let mut err_buf = [0 as std::ffi::c_char; 128];
        let err_len =
            unsafe { crate::ffi::easytier_gui_last_error(err_buf.as_mut_ptr(), err_buf.len()) };
        assert!(err_len > 0);
        assert_eq!(crate::ffi::easytier_gui_register_socket_protector(None), 0);
    }
}
