//! Atomic cross-platform persistence for EasyTier profiles (`profiles/<id>.toml`) and
//! application state/settings (`state.json`).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config::{
    AclAction, AclChainType, AclConfig, AclGroupInfo, AclIntentRule, AclProtocol,
    CompressionAlgo, ConfigPermission, ConfigSource, DhcpMode, DnsConfig, EncryptionAlgorithm,
    NetworkConfig, PeerConfig, PortForwardConfig, PortForwardProto, ProxyNetworkConfig,
    VpnPortalClientConfig, VpnPortalConfig,
};
use crate::model::AppSettings;
use crate::share_codec::generate_x25519_keypair;
use crate::toml_codec::{generate_toml, merge_toml, parse_toml};

/// Per-profile metadata stored alongside TOML files (UI display name, pin state, source).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredProfileMeta {
    pub instance_id: Uuid,
    pub display_name: Option<String>,
    pub pinned: bool,
    pub config_source: ConfigSource,
    pub external_wg_endpoint: Option<String>,
}

/// Top-level persisted application state (`state.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedAppState {
    pub settings: AppSettings,
    pub selected_instance_id: Option<Uuid>,
    pub enabled_instance_ids: Vec<Uuid>,
    pub profile_order: Vec<Uuid>,
    pub profile_meta: HashMap<Uuid, StoredProfileMeta>,
}

/// Full portable backup archive format (Settings + All Profiles).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupArchive {
    pub version: u32,
    pub easytier_compat: String,
    pub settings: AppSettings,
    pub profiles_toml: Vec<BackupProfileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupProfileEntry {
    pub meta: StoredProfileMeta,
    pub toml: String,
}

/// Atomic file-system storage manager for profiles & settings.
#[derive(Debug, Clone)]
pub struct ProfileStorage {
    base_dir: PathBuf,
}

impl ProfileStorage {
    /// Creates storage anchored at the OS-appropriate application data directory.
    ///
    /// On HarmonyOS (`aarch64-unknown-linux-ohos`) and Android (`target_os = "android"`),
    /// `$HOME` is unset inside the app sandbox so `dirs::data_dir()` returns `None`; we check
    /// `EASYTIER_DATA_DIR`, HarmonyOS EL2 sandbox directories, and Android app-private sandbox
    /// directories (`/data/user/0/com.eazytier.eazytier/files` and
    /// `/data/data/com.eazytier.eazytier/files`) before `dirs::data_dir()`.
    pub fn default_app_dir() -> Self {
        let env_override = std::env::var("EASYTIER_DATA_DIR")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let android_roots = [
            Path::new("/data/user/0/com.eazytier.eazytier"),
            Path::new("/data/data/com.eazytier.eazytier"),
        ];
        let base = resolve_default_app_base_dir(
            env_override,
            Path::new("/data/storage/el2/base"),
            cfg!(target_env = "ohos"),
            &android_roots,
            cfg!(target_os = "android"),
            dirs::data_dir().or_else(dirs::home_dir),
        );
        Self::new(base)
    }

    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    pub fn profiles_dir(&self) -> PathBuf {
        self.base_dir.join("profiles")
    }

    pub fn state_path(&self) -> PathBuf {
        self.base_dir.join("state.json")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.base_dir.join("logs")
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        fs::create_dir_all(self.profiles_dir())
            .with_context(|| format!("failed to create {}", self.profiles_dir().display()))?;
        fs::create_dir_all(self.logs_dir())
            .with_context(|| format!("failed to create {}", self.logs_dir().display()))?;
        Ok(())
    }

    pub fn load_state(&self) -> Result<PersistedAppState> {
        let path = self.state_path();
        if !path.exists() {
            return Ok(PersistedAppState::default());
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let state: PersistedAppState = serde_json::from_str(&raw)
            .with_context(|| format!("failed to parse {}", path.display()))?;
        Ok(state)
    }

    pub fn save_state(&self, state: &PersistedAppState) -> Result<()> {
        self.ensure_dirs()?;
        let json = serde_json::to_string_pretty(state)?;
        atomic_write(&self.state_path(), json.as_bytes())
    }

    /// Loads all saved `.toml` profiles from `profiles/`, re-attaching UI metadata and ordering.
    pub fn load_profiles(&self, state: &PersistedAppState) -> Result<Vec<NetworkConfig>> {
        let dir = self.profiles_dir();
        if !dir.exists() {
            return Ok(Vec::new());
        }

        let mut loaded = HashMap::new();
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            if let Ok((mut cfg, perm)) = parse_toml(&raw) {
                if let Some(file_id) = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                {
                    cfg.instance_id = file_id;
                }
                cfg.permission = perm;
                if let Some(meta) = state.profile_meta.get(&cfg.instance_id) {
                    cfg.display_name = meta.display_name.clone();
                    cfg.pinned = meta.pinned;
                    cfg.config_source = meta.config_source;
                    cfg.vpn_portal.external_endpoint_override = meta.external_wg_endpoint.clone();
                }
                loaded.insert(cfg.instance_id, cfg);
            }
        }

        let mut ordered = Vec::new();
        for id in &state.profile_order {
            if let Some(cfg) = loaded.remove(id) {
                ordered.push(cfg);
            }
        }
        let mut remaining: Vec<_> = loaded.into_values().collect();
        remaining.sort_by(|a, b| a.label().cmp(b.label()));
        ordered.extend(remaining);
        Ok(ordered)
    }

    /// Saves a single profile atomically using lossless `merge_toml` if original TOML exists.
    pub fn save_profile(&self, cfg: &NetworkConfig) -> Result<PathBuf> {
        self.ensure_dirs()?;
        let toml_text = if cfg.permission == ConfigPermission::ReadOnlyEnv
            && let Some(ref raw) = cfg.raw_toml_source
        {
            raw.clone()
        } else if let Some(ref raw) = cfg.raw_toml_source {
            merge_toml(raw, cfg)
        } else {
            generate_toml(cfg, false)
        };
        let path = self.profile_path(cfg.instance_id);
        atomic_write(&path, toml_text.as_bytes())?;
        Ok(path)
    }

    pub fn delete_profile(&self, instance_id: Uuid) -> Result<()> {
        // Reimporting a profile with the same UUID must require a new grant.
        let grant = self.base_dir.join("runtime").join(format!("paws-{}", instance_id.simple()));
        if let Err(error) = fs::remove_file(grant) {
            if error.kind() != std::io::ErrorKind::NotFound {
                return Err(error.into());
            }
        }
        let path = self.profile_path(instance_id);
        if path.exists() {
            fs::remove_file(&path)?;
        }
        Ok(())
    }

    pub fn profile_path(&self, instance_id: Uuid) -> PathBuf {
        self.profiles_dir().join(format!("{instance_id}.toml"))
    }

    /// Exports a full backup JSON archive containing settings and all profiles.
    pub fn export_backup_json(
        &self,
        settings: &AppSettings,
        profiles: &[NetworkConfig],
    ) -> Result<String> {
        let entries = profiles
            .iter()
            .map(|p| BackupProfileEntry {
                meta: StoredProfileMeta {
                    instance_id: p.instance_id,
                    display_name: p.display_name.clone(),
                    pinned: p.pinned,
                    config_source: p.config_source,
                    external_wg_endpoint: p.vpn_portal.external_endpoint_override.clone(),
                },
                toml: p
                    .raw_toml_source
                    .clone()
                    .unwrap_or_else(|| generate_toml(p, false)),
            })
            .collect();
        let archive = BackupArchive {
            version: 1,
            easytier_compat: crate::EASYTIER_COMPAT_VERSION.to_string(),
            settings: settings.clone(),
            profiles_toml: entries,
        };
        Ok(serde_json::to_string_pretty(&archive)?)
    }

    /// Imports a backup JSON archive into `(AppSettings, Vec<NetworkConfig>)`.
    pub fn import_backup_json(raw_json: &str) -> Result<(AppSettings, Vec<NetworkConfig>)> {
        let archive: BackupArchive =
            serde_json::from_str(raw_json).context("invalid EasyTier GUI backup JSON")?;
        let mut profiles = Vec::new();
        for entry in archive.profiles_toml {
            if let Ok((mut cfg, perm)) = parse_toml(&entry.toml) {
                cfg.permission = perm;
                cfg.display_name = entry.meta.display_name;
                cfg.pinned = entry.meta.pinned;
                cfg.config_source = entry.meta.config_source;
                cfg.vpn_portal.external_endpoint_override = entry.meta.external_wg_endpoint;
                profiles.push(cfg);
            }
        }
        Ok((archive.settings, profiles))
    }

    /// Generates representative seed profiles covering all EasyTier `v2.7.2` feature archetypes
    /// (mesh + CIDR remapping + WireGuard Portal + ACL, home lab, `${ENV}` read-only template,
    /// and temporary credential guest) for first-run evaluation or empty-state onboarding.
    pub fn seed_sample_profiles() -> Vec<NetworkConfig> {
        // 1. Primary production mesh with Subnet Proxy CIDR remapping, WG Portal, Port Forwards, ACL
        let mut prod = NetworkConfig::new_blank("prod-mesh-hq");
        prod.instance_name = "prod-mesh-hq".into();
        prod.display_name = Some("工作区核心组网".into());
        prod.pinned = true;
        prod.dhcp = DhcpMode::Disabled;
        prod.ipv4 = Some("10.126.126.14/24".into());
        prod.ipv6 = Some("fd00:e7::14/64".into());
        prod.hostname = Some("macbook-pro".into());
        prod.network_secret = Some("et_prod_mesh_secret_2026".into());
        prod.secure_mode.enabled = true;
        prod.peers = vec![
            PeerConfig::new("tcp://198.51.100.10:11010"),
            PeerConfig {
                uri: "wg://198.51.100.11:11011".into(),
                peer_public_key: Some("k8Z4pQ9wN2mR5vT8xY1bC3dF6hJ0lM4nP7qS9uW2zA0=".into()),
            },
        ];
        prod.proxy_networks = vec![
            ProxyNetworkConfig {
                cidr: "192.168.10.0/24".into(),
                mapped_cidr: Some("10.20.10.0/24".into()),
                allow: vec!["admin".into()],
            },
            ProxyNetworkConfig {
                cidr: "172.16.0.0/16".into(),
                mapped_cidr: None,
                allow: Vec::new(),
            },
        ];
        prod.dns = Some(DnsConfig {
            domain: Some("et.net".into()),
            zones: Vec::new(),
        });
        prod.flags.encryption_algorithm = EncryptionAlgorithm::Aes256Gcm;
        prod.flags.data_compress_algo = CompressionAlgo::Zstd;
        prod.flags.accept_dns = true;
        prod.flags.latency_first = true;
        prod.flags.mtu = 1360;
        prod.port_forwards = vec![PortForwardConfig {
            proto: PortForwardProto::Tcp,
            bind_ip: "127.0.0.1".into(),
            bind_port: 8443,
            dst_ip: "10.126.126.1".into(),
            dst_port: 443,
            comment: Some("NAS HTTPS Dashboard".into()),
        }];
        let wg_keys = generate_x25519_keypair();
        prod.vpn_portal = VpnPortalConfig {
            enabled: true,
            wireguard_listen: "0.0.0.0:22022".into(),
            wireguard_private_key: Some(wg_keys.private_key),
            external_endpoint_override: Some("vpn.home.example.com:22022".into()),
            clients: vec![
                VpnPortalClientConfig {
                    name: "iphone-16-pro".into(),
                    virtual_ip: "10.126.126.101/24".into(),
                    groups: vec!["admin".into()],
                },
                VpnPortalClientConfig {
                    name: "ipad-air-m3".into(),
                    virtual_ip: "10.126.126.102/24".into(),
                    groups: vec!["readonly".into()],
                },
            ],
        };
        prod.acl = AclConfig::from_intent_rules(
            true,
            AclAction::Allow,
            &[
                AclIntentRule {
                    name: "Allow Admin SSH".into(),
                    enabled: true,
                    chain_type: AclChainType::Inbound,
                    action: AclAction::Allow,
                    protocol: AclProtocol::Tcp,
                    ports: vec!["22".into()],
                    source: "@admin".into(),
                    destination: "*".into(),
                },
                AclIntentRule {
                    name: "Block Guest SMB".into(),
                    enabled: true,
                    chain_type: AclChainType::Inbound,
                    action: AclAction::Drop,
                    protocol: AclProtocol::Tcp,
                    ports: vec!["445".into()],
                    source: "@guest".into(),
                    destination: "*".into(),
                },
            ],
            AclGroupInfo {
                declares: Vec::new(),
                members: vec!["admin".into()],
            },
        );

        // 2. Home Lab NAS network
        let mut home = NetworkConfig::new_blank("home-lab-nas");
        home.instance_name = "home-lab-nas".into();
        home.display_name = Some("家庭实验室 NAS".into());
        home.dhcp = DhcpMode::Enabled;
        home.network_secret = Some("home_lab_secret_99".into());
        home.flags.enable_kcp_proxy = true;
        home.flags.latency_first = true;
        home.peers = vec![PeerConfig::new("udp://198.51.100.10:11010")];

        // 3. Read-only `${ENV}` template profile (tests `${ENV}` edit lock + start/stop allowed!)
        let ro_toml = r#"# Managed via environment variables — read-only in GUI editor
instance_name = "corp-staging-ro"
dhcp = true

[network_identity]
network_name = "corp-staging"
network_secret = "${ET_CORP_STAGING_SECRET}"

[[peer]]
uri = "wss://relay.corp.example.com:11012"

[source]
source = "web"

[flags]
enable_encryption = true
encryption_algorithm = "chacha20"
latency_first = true
"#;
        let (mut corp, perm) = parse_toml(ro_toml).expect("valid seed ro_toml");
        corp.permission = perm;
        corp.display_name = Some("企业测试网 (只读模板)".into());

        // 4. Temporary credential guest network (valid 32-byte X25519 private key)
        let guest_keys = generate_x25519_keypair();
        let mut guest = NetworkConfig::new_temp_credential(
            "guest-temp-debug",
            guest_keys.private_key,
            vec!["tcp://198.51.100.12:11010".into()],
        );
        guest.display_name = Some("临时访客调试".into());

        vec![prod, home, corp, guest]
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).with_context(|| format!("failed to write {}", tmp.display()))?;
    fs::rename(&tmp, path)
        .with_context(|| format!("failed to move {} -> {}", tmp.display(), path.display()))?;
    Ok(())
}

fn resolve_default_app_base_dir(
    env_override: Option<PathBuf>,
    ohos_el2_base: &Path,
    is_ohos_target: bool,
    android_pkg_roots: &[&Path],
    is_android_target: bool,
    os_data_dir: Option<PathBuf>,
) -> PathBuf {
    if let Some(custom) = env_override {
        return custom;
    }

    let hap_files = ohos_el2_base.join("haps/entry/files");
    if hap_files.is_dir() {
        return hap_files.join("easytier-gui");
    }
    let hap_entry = ohos_el2_base.join("haps/entry");
    if hap_entry.is_dir() && fs::create_dir_all(&hap_files).is_ok() {
        return hap_files.join("easytier-gui");
    }

    let app_files = ohos_el2_base.join("files");
    if app_files.is_dir() {
        return app_files.join("easytier-gui");
    }
    if ohos_el2_base.is_dir() && fs::create_dir_all(&app_files).is_ok() {
        return app_files.join("easytier-gui");
    }

    if is_ohos_target {
        return hap_files.join("easytier-gui");
    }

    for pkg_root in android_pkg_roots {
        let files_dir = pkg_root.join("files");
        if files_dir.is_dir() {
            return files_dir.join("easytier-gui");
        }
        if pkg_root.is_dir() && fs::create_dir_all(&files_dir).is_ok() {
            return files_dir.join("easytier-gui");
        }
    }

    if is_android_target {
        if let Some(primary) = android_pkg_roots.first() {
            return primary.join("files/easytier-gui");
        }
        return PathBuf::from("/data/user/0/com.eazytier.eazytier/files/easytier-gui");
    }

    os_data_dir
        .unwrap_or_else(std::env::temp_dir)
        .join("easytier-gui")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harmonyos_sandbox_app_dir_resolution_persists_profiles_and_state() {
        let fake_root = std::env::temp_dir().join(format!("et-ohos-el2-{}", Uuid::new_v4()));
        let hap_files = fake_root.join("haps/entry/files");
        fs::create_dir_all(&hap_files).unwrap();

        // 1. Prefers `/data/storage/el2/base/haps/entry/files/easytier-gui` even when `dirs::data_dir()` is None.
        let resolved_hap = resolve_default_app_base_dir(None, &fake_root, true, &[], false, None);
        assert_eq!(resolved_hap, hap_files.join("easytier-gui"));

        let storage = ProfileStorage::new(&resolved_hap);
        let mut cfg = NetworkConfig::new_blank("eazytier-lan");
        cfg.network_secret = Some("eazytier-2026".into());
        cfg.peers = vec![PeerConfig::new("tcp://192.168.3.28:11010")];
        storage.save_profile(&cfg).unwrap();
        let state = PersistedAppState {
            selected_instance_id: Some(cfg.instance_id),
            profile_order: vec![cfg.instance_id],
            ..Default::default()
        };
        storage.save_state(&state).unwrap();

        let reloaded_state = storage.load_state().unwrap();
        let reloaded_profiles = storage.load_profiles(&reloaded_state).unwrap();
        assert_eq!(reloaded_profiles.len(), 1);
        assert_eq!(reloaded_profiles[0].network_name, "eazytier-lan");
        assert_eq!(reloaded_profiles[0].peers[0].uri, "tcp://192.168.3.28:11010");

        // 2. Falls back cleanly to `/data/storage/el2/base/files/easytier-gui` when `haps/entry` is absent.
        let fake_app_root = std::env::temp_dir().join(format!("et-ohos-app-{}", Uuid::new_v4()));
        let app_files = fake_app_root.join("files");
        fs::create_dir_all(&app_files).unwrap();
        let resolved_app =
            resolve_default_app_base_dir(None, &fake_app_root, true, &[], false, None);
        assert_eq!(resolved_app, app_files.join("easytier-gui"));

        let _ = fs::remove_dir_all(&fake_root);
        let _ = fs::remove_dir_all(&fake_app_root);
    }

    #[test]
    fn android_sandbox_app_dir_resolution_persists_profiles_and_state() {
        let missing_ohos = std::env::temp_dir().join(format!("et-no-ohos-{}", Uuid::new_v4()));
        let fake_user0 = std::env::temp_dir().join(format!("et-and-u0-{}", Uuid::new_v4()));
        let fake_legacy = std::env::temp_dir().join(format!("et-and-data-{}", Uuid::new_v4()));
        fs::create_dir_all(fake_user0.join("files")).unwrap();

        // 1. Prefers `/data/user/0/com.eazytier.eazytier/files/easytier-gui` when present.
        let resolved_u0 = resolve_default_app_base_dir(
            None,
            &missing_ohos,
            false,
            &[fake_user0.as_path(), fake_legacy.as_path()],
            true,
            None,
        );
        assert_eq!(resolved_u0, fake_user0.join("files/easytier-gui"));

        let storage = ProfileStorage::new(&resolved_u0);
        let cfg = NetworkConfig::new_blank("android-mesh");
        storage.save_profile(&cfg).unwrap();
        let state = PersistedAppState {
            selected_instance_id: Some(cfg.instance_id),
            profile_order: vec![cfg.instance_id],
            ..Default::default()
        };
        storage.save_state(&state).unwrap();
        assert_eq!(storage.load_profiles(&storage.load_state().unwrap()).unwrap().len(), 1);

        // 2. Falls back to `/data/data/com.eazytier.eazytier/files/easytier-gui` when user/0 is absent.
        let _ = fs::remove_dir_all(&fake_user0);
        fs::create_dir_all(&fake_legacy).unwrap();
        let resolved_legacy = resolve_default_app_base_dir(
            None,
            &missing_ohos,
            false,
            &[fake_user0.as_path(), fake_legacy.as_path()],
            true,
            None,
        );
        assert_eq!(resolved_legacy, fake_legacy.join("files/easytier-gui"));

        let _ = fs::remove_dir_all(&fake_legacy);
    }
}
