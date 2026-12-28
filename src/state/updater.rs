//! Desktop-only application update checker and in-place self-updater for EasyTier (`nsh-eazytier`).
//!
//! Strictly supports traditional desktop operating systems (**Windows**, **Linux**, and **macOS**).
//! HarmonyOS (including 2-in-1), iOS, and Android do not compile or expose any update functionality.
//!
//! - Queries the latest stable GitHub Release for `richerfu/nsh-eazytier` using a rate-limit-free
//!   multi-tier chain:
//!   1. Static `latest.json` manifest hosted on GitHub Releases CDN (zero REST API quota).
//!   2. No-redirect `HEAD` probe of `/releases/latest` to discover the tag cleanly.
//!   3. GitHub REST API `/repos/richerfu/nsh-eazytier/releases/latest` (with `ETag` caching)
//!      or `SHA256SUMS.txt` asset synthesis fallback if rate-limited (`403` / `429`).
//! - Supports direct in-place self-updates with mandatory SHA-256 verification against
//!   `SHA256SUMS.txt` on writable packaged desktop installations:
//!   - **macOS**: Writable `.app` bundle replaced atomically from `.app.tar.gz` with
//!     `codesign --verify --deep --strict` validation and `nsh_core::element::desktop::restart()`.
//!   - **Windows**: Inno Setup (`-setup.exe` launched with silent Restart Manager flags) or
//!     writable portable directory swapped entry-by-entry from `-portable.zip` with rollback.
//!   - **Linux**: Writable `.AppImage` replaced atomically in place (ELF verified + `0o755`),
//!     or writable extracted `.tar.gz` bundle swapped atomically.
//! - Falls back cleanly to opening the matching desktop release download / release page in the
//!   browser for dev runs (`cargo run`), read-only installs, and sandboxed Linux packages
//!   (Flatpak / Snap / App Translocation).

use std::cmp::Ordering as CmpOrdering;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// GitHub repository hosting official releases.
pub const GITHUB_REPO: &str = "richerfu/nsh-eazytier";
/// Stable NSH application identifier written into packaged `nsh/app.json`.
pub const APP_ID: &str = crate::APP_ID;
/// Current application version compiled from `Cargo.toml`.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Fallback release page when a payload omits `html_url` and redirect endpoint for tag discovery.
pub const DEFAULT_RELEASES_URL: &str = "https://github.com/richerfu/nsh-eazytier/releases/latest";
/// Primary static JSON manifest hosted on GitHub Releases CDN (avoids `api.github.com` 403 rate limits).
pub const DEFAULT_RELEASE_MANIFEST_URL: &str =
    "https://github.com/richerfu/nsh-eazytier/releases/latest/download/latest.json";
/// Base URL for direct GitHub Release asset downloads.
pub const DEFAULT_RELEASE_DOWNLOAD_BASE_URL: &str =
    "https://github.com/richerfu/nsh-eazytier/releases/download";
/// Base URL for GitHub Release tag pages.
pub const DEFAULT_RELEASE_TAG_BASE_URL: &str =
    "https://github.com/richerfu/nsh-eazytier/releases/tag";
/// Secondary GitHub REST API endpoint for the latest stable release.
pub const DEFAULT_RELEASE_API_URL: &str =
    "https://api.github.com/repos/richerfu/nsh-eazytier/releases/latest";
/// Optional environment override for tests or self-hosted release mirrors.
pub const RELEASE_API_ENV: &str = "EASYTIER_UPDATE_API_URL";
/// Optional opt-out for quiet startup update checks in release builds.
pub const DISABLE_AUTO_CHECK_ENV: &str = "EASYTIER_DISABLE_AUTO_UPDATE_CHECK";
/// Minimum interval between quiet automatic startup update checks (6 hours).
pub const AUTO_CHECK_COOLDOWN: Duration = Duration::from_secs(6 * 60 * 60);

const ASSET_PREFIX: &str = "EasyTier";
const UPDATE_PREFIX: &str = ".easytier-update-";
const STAGE_PREFIX: &str = ".easytier-update-stage-";
const OLD_PREFIX: &str = ".easytier-update-old-";
const TEMP_UPDATES_DIR: &str = "easytier-updates";
const SHA256SUMS_ASSET: &str = "SHA256SUMS.txt";
/// Safety cap on uncompressed archive size during self-update extraction (512 MiB).
const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;
/// Safety cap on downloaded release artifact size (512 MiB).
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
/// Safety cap on `SHA256SUMS.txt` size (1 MiB).
const MAX_CHECKSUMS_BYTES: usize = 1024 * 1024;
/// Safety cap on release JSON metadata size (2 MiB).
const MAX_METADATA_BYTES: u64 = 2 * 1024 * 1024;

/// Supported desktop operating systems for release asset resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopOs {
    MacOs,
    Windows,
    Linux,
}

impl DesktopOs {
    /// Detects the compiled desktop OS at build time.
    pub const fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        {
            Self::Linux
        }
    }
}

/// CPU architecture mapped to GitHub Release artifact naming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetArch {
    X86_64,
    Arm64,
    Other,
}

impl TargetArch {
    /// Detects the compiled target CPU architecture.
    pub const fn current() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            Self::X86_64
        }
        #[cfg(target_arch = "aarch64")]
        {
            Self::Arm64
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            Self::Other
        }
    }

    const fn release_tag(self) -> Option<&'static str> {
        match self {
            Self::X86_64 => Some("x86_64"),
            Self::Arm64 => Some("arm64"),
            Self::Other => None,
        }
    }
}

/// Detected desktop runtime installation layout on the current machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallEnvironment {
    MacOsAppBundle {
        bundle_root: PathBuf,
        executable_rel: PathBuf,
        writable: bool,
    },
    WindowsInnoSetup {
        install_dir: PathBuf,
    },
    WindowsPortable {
        install_dir: PathBuf,
        executable_rel: PathBuf,
        writable: bool,
    },
    LinuxAppImage {
        appimage_path: PathBuf,
        writable: bool,
    },
    LinuxTarball {
        install_dir: PathBuf,
        executable_rel: PathBuf,
        writable: bool,
    },
    ExternalOnly,
}

/// Concrete in-place desktop installation plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfUpdatePlan {
    MacOsAppBundle {
        bundle_root: PathBuf,
        executable_rel: PathBuf,
    },
    WindowsInnoSetup,
    WindowsPortable {
        install_dir: PathBuf,
        executable_rel: PathBuf,
    },
    LinuxAppImage {
        appimage_path: PathBuf,
    },
    LinuxTarball {
        install_dir: PathBuf,
        executable_rel: PathBuf,
    },
}

/// How the user can apply a discovered update on this desktop installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateAction {
    /// Direct in-app download, SHA-256 verification, and installation.
    SelfUpdate {
        plan: SelfUpdatePlan,
        asset_name: String,
        download_url: String,
        asset_size: u64,
        sha256_url: String,
    },
    /// Prompt the user and open the browser to download or view the release.
    ExternalDownload {
        download_url: String,
        asset_name: Option<String>,
        asset_size: Option<u64>,
    },
}

/// Metadata for a newer application version discovered on GitHub Releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub tag_name: String,
    pub release_name: String,
    pub release_notes: String,
    pub release_url: String,
    pub published_at: Option<String>,
    pub action: UpdateAction,
}

impl AppUpdateInfo {
    /// Returns `true` when this installation can self-update in place.
    pub fn can_self_update(&self) -> bool {
        matches!(self.action, UpdateAction::SelfUpdate { .. })
    }

    /// Primary download or release URL suitable for opening externally.
    pub fn primary_external_url(&self) -> &str {
        match &self.action {
            UpdateAction::SelfUpdate { .. } => &self.release_url,
            UpdateAction::ExternalDownload { download_url, .. } => download_url,
        }
    }

    /// Matched release asset filename, if any.
    pub fn asset_name(&self) -> Option<&str> {
        match &self.action {
            UpdateAction::SelfUpdate { asset_name, .. } => Some(asset_name.as_str()),
            UpdateAction::ExternalDownload { asset_name, .. } => asset_name.as_deref(),
        }
    }

    /// Matched release asset size in bytes, if known.
    pub fn asset_size(&self) -> Option<u64> {
        match &self.action {
            UpdateAction::SelfUpdate { asset_size, .. } => (*asset_size > 0).then_some(*asset_size),
            UpdateAction::ExternalDownload { asset_size, .. } => asset_size.filter(|&s| s > 0),
        }
    }
}

/// How the process should restart after a self-update completes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelaunchStrategy {
    /// Restart via `nsh_core::element::desktop::restart()`.
    NshRestart,
    /// Wait for current PID to exit and exec the replaced AppImage path.
    LinuxAppImage(PathBuf),
    /// Windows Inno Setup installer was spawned and will close & restart via Restart Manager.
    WindowsInstallerLaunched,
}

/// Reactive update lifecycle state exposed to the desktop UI.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AppUpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate {
        current_version: String,
    },
    Available(AppUpdateInfo),
    Downloading {
        info: AppUpdateInfo,
        downloaded: u64,
        total: Option<u64>,
    },
    Installing {
        info: AppUpdateInfo,
    },
    ReadyToRestart {
        info: AppUpdateInfo,
        relaunch: RelaunchStrategy,
    },
    Failed {
        info: Option<AppUpdateInfo>,
        message: String,
    },
}

impl AppUpdateState {
    /// Returns the discovered [`AppUpdateInfo`] if one is associated with this state.
    pub fn info(&self) -> Option<&AppUpdateInfo> {
        match self {
            Self::Available(info)
            | Self::Downloading { info, .. }
            | Self::Installing { info }
            | Self::ReadyToRestart { info, .. } => Some(info),
            Self::Failed { info, .. } => info.as_ref(),
            Self::Idle | Self::Checking | Self::UpToDate { .. } => None,
        }
    }

    /// Returns `true` while a network check, download, or install is running.
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading { .. } | Self::Installing { .. }
        )
    }

    /// Returns `true` during the non-cancellable atomic installation swap.
    pub fn is_installing(&self) -> bool {
        matches!(self, Self::Installing { .. })
    }
}

/// Result of checking GitHub Releases for a newer application version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    UpToDate { current_version: String },
    Available(Box<AppUpdateInfo>),
}

/// Lock-free progress and cancellation channel shared with the download worker thread.
#[derive(Debug, Default)]
pub struct UpdateProgress {
    pub downloaded: AtomicU64,
    pub total: AtomicU64,
    /// `0` = downloading, `1` = verifying / installing.
    pub phase: AtomicU8,
    pub cancelled: AtomicBool,
}

impl UpdateProgress {
    pub const PHASE_DOWNLOADING: u8 = 0;
    pub const PHASE_INSTALLING: u8 = 1;

    pub fn new(total_hint: Option<u64>) -> Self {
        Self {
            downloaded: AtomicU64::new(0),
            total: AtomicU64::new(total_hint.unwrap_or(0)),
            phase: AtomicU8::new(Self::PHASE_DOWNLOADING),
            cancelled: AtomicBool::new(false),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn snapshot(&self) -> (u64, Option<u64>, u8) {
        let downloaded = self.downloaded.load(Ordering::Relaxed);
        let raw_total = self.total.load(Ordering::Relaxed);
        let phase = self.phase.load(Ordering::Acquire);
        (downloaded, (raw_total > 0).then_some(raw_total), phase)
    }
}

/// Structured error returned by update check or self-update installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    Cancelled,
    Network(String),
    InvalidResponse(String),
    Integrity(String),
    Install(String),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("update cancelled"),
            Self::Network(msg)
            | Self::InvalidResponse(msg)
            | Self::Integrity(msg)
            | Self::Install(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for UpdateError {}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

/// Returns whether quiet startup update checks should be enabled for this run.
///
/// Always disabled in debug builds, under `cargo test` (`target/...` executables),
/// and whenever `EASYTIER_DISABLE_AUTO_UPDATE_CHECK` is set.
pub fn should_auto_check_on_startup() -> bool {
    if cfg!(debug_assertions) || cfg!(test) {
        return false;
    }
    if std::env::var_os(DISABLE_AUTO_CHECK_ENV).is_some() {
        return false;
    }
    if let Ok(exe) = std::env::current_exe() {
        let lowered = exe.to_string_lossy().to_ascii_lowercase();
        if lowered.contains("/target/") || lowered.contains("\\target\\") {
            return false;
        }
    }
    true
}

/// Endpoints consulted during a default multi-tier GitHub release lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseEndpoints {
    /// Static `latest.json` manifest served via GitHub Releases CDN (no REST API quota).
    pub manifest_url: String,
    /// Web `/releases/latest` URL probed via no-redirect `HEAD` to discover the latest tag.
    pub latest_redirect_url: String,
    /// Base URL for release asset downloads (`.../releases/download`, without trailing slash).
    pub download_base_url: String,
    /// Base URL for release tag pages (`.../releases/tag`, without trailing slash).
    pub tag_base_url: String,
    /// Secondary GitHub REST API endpoint (`https://api.github.com/repos/.../releases/latest`).
    pub api_url: String,
}

impl ReleaseEndpoints {
    /// Default GitHub Releases endpoints for `richerfu/nsh-eazytier`.
    pub fn github_default() -> Self {
        Self {
            manifest_url: DEFAULT_RELEASE_MANIFEST_URL.to_owned(),
            latest_redirect_url: DEFAULT_RELEASES_URL.to_owned(),
            download_base_url: DEFAULT_RELEASE_DOWNLOAD_BASE_URL.to_owned(),
            tag_base_url: DEFAULT_RELEASE_TAG_BASE_URL.to_owned(),
            api_url: DEFAULT_RELEASE_API_URL.to_owned(),
        }
    }
}

/// Returns whether a quiet automatic startup update check is due based on the
/// persisted unix-second timestamp at `stamp_path`.
pub fn is_auto_check_due(stamp_path: &Path, cooldown: Duration) -> bool {
    let Ok(raw) = fs::read_to_string(stamp_path) else {
        return true;
    };
    let Ok(last_secs) = raw.trim().parse::<u64>() else {
        return true;
    };
    let Ok(now_secs) = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
    else {
        return true;
    };
    if now_secs < last_secs {
        return true;
    }
    now_secs.saturating_sub(last_secs) >= cooldown.as_secs()
}

/// Persists the current unix timestamp (seconds) to `stamp_path` after a successful update check.
pub fn record_update_check_time(stamp_path: &Path) {
    let Ok(now_secs) = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
    else {
        return;
    };
    if let Some(parent) = stamp_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(stamp_path, now_secs.to_string());
}

/// Returns the explicit `EASYTIER_UPDATE_API_URL` override if set, or `None` when
/// the default multi-tier GitHub release chain should be used.
pub fn custom_release_api_url() -> Option<(String, bool)> {
    let custom = std::env::var(RELEASE_API_ENV).ok()?;
    let trimmed = custom.trim();
    if trimmed.is_empty() {
        return None;
    }
    let allow_local = is_loopback_http_url(trimmed);
    Some((trimmed.to_owned(), allow_local))
}

/// Returns the configured release API URL and whether loopback HTTP is allowed.
pub fn configured_release_api_url() -> (String, bool) {
    custom_release_api_url().unwrap_or_else(|| (DEFAULT_RELEASE_API_URL.to_owned(), false))
}

/// Validates that a URL is safe to fetch or open externally (`https://`, or
/// loopback `http://` only when explicitly permitted for local mock testing).
pub fn is_allowed_update_url(raw: &str, allow_local_http: bool) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    match parsed.scheme() {
        "https" => parsed.host_str().is_some(),
        "http" if allow_local_http => is_loopback_host(parsed.host_str()),
        _ => false,
    }
}

fn is_loopback_http_url(raw: &str) -> bool {
    url::Url::parse(raw)
        .ok()
        .is_some_and(|u| u.scheme() == "http" && is_loopback_host(u.host_str()))
}

fn is_loopback_host(host: Option<&str>) -> bool {
    matches!(
        host.map(|h| h.to_ascii_lowercase()).as_deref(),
        Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
    )
}

/// Normalizes a release tag or version string (strips leading `v`/`V` and whitespace).
pub fn normalize_version(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .trim()
        .to_owned()
}

/// Returns `true` if `candidate` is strictly newer than `current` according to
/// SemVer numeric + prerelease ordering.
pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    let Some(cand) = ParsedSemver::parse(candidate) else {
        return false;
    };
    let Some(curr) = ParsedSemver::parse(current) else {
        return false;
    };
    cand.cmp(&curr) == CmpOrdering::Greater
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedSemver {
    core: Vec<u64>,
    pre: Option<Vec<String>>,
}

impl ParsedSemver {
    fn parse(raw: &str) -> Option<Self> {
        let normalized = normalize_version(raw);
        let without_build = normalized.split('+').next().unwrap_or(&normalized);
        let (core_str, pre_str) = match without_build.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (without_build, None),
        };
        let mut core = Vec::new();
        for seg in core_str.split('.') {
            if seg.is_empty() {
                return None;
            }
            core.push(seg.parse::<u64>().ok()?);
        }
        if core.is_empty() {
            return None;
        }
        let pre = pre_str
            .filter(|s| !s.is_empty())
            .map(|s| s.split('.').map(ToOwned::to_owned).collect());
        Some(Self { core, pre })
    }
}

impl Ord for ParsedSemver {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        let len = self.core.len().max(other.core.len());
        for i in 0..len {
            let a = self.core.get(i).copied().unwrap_or(0);
            let b = other.core.get(i).copied().unwrap_or(0);
            match a.cmp(&b) {
                CmpOrdering::Equal => continue,
                ord => return ord,
            }
        }
        match (&self.pre, &other.pre) {
            (None, None) => CmpOrdering::Equal,
            (None, Some(_)) => CmpOrdering::Greater,
            (Some(_), None) => CmpOrdering::Less,
            (Some(a), Some(b)) => {
                for (ai, bi) in a.iter().zip(b.iter()) {
                    let ord = match (ai.parse::<u64>(), bi.parse::<u64>()) {
                        (Ok(an), Ok(bn)) => an.cmp(&bn),
                        (Ok(_), Err(_)) => CmpOrdering::Less,
                        (Err(_), Ok(_)) => CmpOrdering::Greater,
                        (Err(_), Err(_)) => ai.cmp(bi),
                    };
                    if ord != CmpOrdering::Equal {
                        return ord;
                    }
                }
                a.len().cmp(&b.len())
            }
        }
    }
}

impl PartialOrd for ParsedSemver {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

/// Parses a `SHA256SUMS.txt` file generated by `sha256sum` / `shasum -a 256`
/// into a map of `filename -> lowercase 64-char hex digest`.
pub fn parse_sha256sums(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(rest) = parts.next() else {
            continue;
        };
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let name = rest
            .trim_start()
            .strip_prefix('*')
            .unwrap_or_else(|| rest.trim_start())
            .trim();
        let name = name.strip_prefix("./").unwrap_or(name);
        if !name.is_empty() {
            map.insert(name.to_owned(), hash.to_ascii_lowercase());
        }
    }
    map
}

/// Detects the current desktop installation environment for the running process.
pub fn detect_install_environment() -> InstallEnvironment {
    let exe = std::env::current_exe().ok().map(|p| strip_deleted(&p));
    let appimage = std::env::var_os("APPIMAGE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let sandboxed_linux =
        std::env::var_os("FLATPAK_ID").is_some() || std::env::var_os("SNAP").is_some();
    detect_install_environment_for(
        DesktopOs::current(),
        exe.as_deref(),
        appimage.as_deref(),
        sandboxed_linux,
    )
}

/// Pure testable installation layout detector for any desktop OS & paths.
pub fn detect_install_environment_for(
    desktop_os: DesktopOs,
    exe_path: Option<&Path>,
    appimage_env: Option<&Path>,
    sandboxed_linux: bool,
) -> InstallEnvironment {
    match desktop_os {
        DesktopOs::MacOs => {
            let Some(exe) = exe_path else {
                return InstallEnvironment::ExternalOnly;
            };
            let Some(bundle_root) = macos_bundle_root(exe) else {
                return InstallEnvironment::ExternalOnly;
            };
            if bundle_root.to_string_lossy().contains("/AppTranslocation/") {
                return InstallEnvironment::ExternalOnly;
            }
            if !has_matching_app_json(&bundle_root.join("Contents/Resources/nsh/app.json")) {
                return InstallEnvironment::ExternalOnly;
            }
            let Ok(executable_rel) = exe.strip_prefix(bundle_root) else {
                return InstallEnvironment::ExternalOnly;
            };
            let writable = bundle_root.parent().is_some_and(dir_is_writable);
            InstallEnvironment::MacOsAppBundle {
                bundle_root: bundle_root.to_path_buf(),
                executable_rel: executable_rel.to_path_buf(),
                writable,
            }
        }
        DesktopOs::Windows => {
            let Some(exe) = exe_path else {
                return InstallEnvironment::ExternalOnly;
            };
            let Some(install_dir) = exe.parent() else {
                return InstallEnvironment::ExternalOnly;
            };
            if !has_matching_app_json(&install_dir.join("nsh").join("app.json")) {
                return InstallEnvironment::ExternalOnly;
            }
            if has_inno_uninstaller(install_dir) {
                return InstallEnvironment::WindowsInnoSetup {
                    install_dir: install_dir.to_path_buf(),
                };
            }
            let Ok(executable_rel) = exe.strip_prefix(install_dir) else {
                return InstallEnvironment::ExternalOnly;
            };
            let writable = dir_is_writable(install_dir);
            InstallEnvironment::WindowsPortable {
                install_dir: install_dir.to_path_buf(),
                executable_rel: executable_rel.to_path_buf(),
                writable,
            }
        }
        DesktopOs::Linux => {
            if sandboxed_linux {
                return InstallEnvironment::ExternalOnly;
            }
            if let Some(appimage) = appimage_env
                && appimage.is_file()
                && !appimage.to_string_lossy().contains("/tmp/.mount_")
            {
                let writable = appimage.parent().is_some_and(dir_is_writable);
                return InstallEnvironment::LinuxAppImage {
                    appimage_path: appimage.to_path_buf(),
                    writable,
                };
            }
            let Some(exe) = exe_path else {
                return InstallEnvironment::ExternalOnly;
            };
            let exe_text = exe.to_string_lossy();
            if exe_text.starts_with("/app/") || exe_text.starts_with("/snap/") {
                return InstallEnvironment::ExternalOnly;
            }
            let Some(install_dir) = exe.parent() else {
                return InstallEnvironment::ExternalOnly;
            };
            if !has_matching_app_json(&install_dir.join("nsh").join("app.json")) {
                return InstallEnvironment::ExternalOnly;
            }
            let Ok(executable_rel) = exe.strip_prefix(install_dir) else {
                return InstallEnvironment::ExternalOnly;
            };
            let writable = install_dir.parent().is_some_and(dir_is_writable);
            InstallEnvironment::LinuxTarball {
                install_dir: install_dir.to_path_buf(),
                executable_rel: executable_rel.to_path_buf(),
                writable,
            }
        }
    }
}

fn macos_bundle_root(exe: &Path) -> Option<&Path> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then_some(bundle)
}

fn has_matching_app_json(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    val.get("id").and_then(|v| v.as_str()) == Some(APP_ID)
}

fn has_inno_uninstaller(install_dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(install_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_ascii_lowercase();
        if lower.starts_with("unins") && lower.ends_with(".exe") && entry.path().is_file() {
            return true;
        }
    }
    false
}

fn dir_is_writable(dir: &Path) -> bool {
    let pid = std::process::id();
    for attempt in 0..16 {
        let probe = dir.join(format!("{UPDATE_PREFIX}probe-{pid}-{attempt}"));
        match fs::create_dir(&probe) {
            Ok(()) => {
                let _ = fs::remove_dir(&probe);
                return true;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => return false,
        }
    }
    false
}

fn strip_deleted(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_suffix(" (deleted)") {
        Some(clean) => PathBuf::from(clean),
        None => path.to_path_buf(),
    }
}

/// Removes leftover staging/backup artifacts from previous updates (e.g. a
/// running Windows `.exe` renamed aside during a portable update, or old
/// downloaded installers in `%TEMP%`).
pub fn cleanup_stale_update_artifacts() {
    let env = detect_install_environment();
    cleanup_stale_for_env(&env, Some(&std::env::temp_dir().join(TEMP_UPDATES_DIR)));
}

/// Testable helper backing [`cleanup_stale_update_artifacts`].
pub fn cleanup_stale_for_env(env: &InstallEnvironment, temp_updates_dir: Option<&Path>) {
    let pid = std::process::id();
    match env {
        InstallEnvironment::MacOsAppBundle { bundle_root, .. }
        | InstallEnvironment::LinuxTarball {
            install_dir: bundle_root,
            ..
        } => {
            if let Some(parent) = bundle_root.parent() {
                remove_stale_entries_in(parent, pid);
            }
        }
        InstallEnvironment::WindowsPortable { install_dir, .. } => {
            if let Some(parent) = install_dir.parent() {
                remove_stale_entries_in(parent, pid);
            }
            remove_stale_entries_in(install_dir, pid);
        }
        InstallEnvironment::LinuxAppImage { appimage_path, .. } => {
            if let Some(parent) = appimage_path.parent() {
                remove_stale_entries_in(parent, pid);
            }
        }
        InstallEnvironment::WindowsInnoSetup { .. } | InstallEnvironment::ExternalOnly => {}
    }

    if let Some(temp_dir) = temp_updates_dir
        && let Ok(entries) = fs::read_dir(temp_dir)
    {
        let own_pid_dir = pid.to_string();
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy() == own_pid_dir {
                continue;
            }
            let _ = remove_any(&entry.path());
        }
    }
}

fn remove_stale_entries_in(dir: &Path, current_pid: u32) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let own_stage = format!("{STAGE_PREFIX}{current_pid}-");
    let own_old = format!("{OLD_PREFIX}{current_pid}-");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let is_ours = name_str.starts_with(&own_stage) || name_str.starts_with(&own_old);
        let is_update_artifact =
            name_str.starts_with(STAGE_PREFIX) || name_str.starts_with(OLD_PREFIX);
        if is_update_artifact && !is_ours {
            let _ = remove_any(&entry.path());
        }
    }
}

fn remove_any(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn find_asset<'a>(
    assets: &'a [GitHubAsset],
    version: &str,
    suffix: &str,
    allow_local_http: bool,
) -> Option<&'a GitHubAsset> {
    let exact = format!("{ASSET_PREFIX}-v{version}-{suffix}");
    assets
        .iter()
        .find(|a| {
            a.name == exact && is_allowed_update_url(&a.browser_download_url, allow_local_http)
        })
        .or_else(|| {
            let tail = format!("-{suffix}");
            assets.iter().find(|a| {
                a.name.ends_with(&tail)
                    && is_allowed_update_url(&a.browser_download_url, allow_local_http)
            })
        })
}

fn find_checksums_asset(assets: &[GitHubAsset], allow_local_http: bool) -> Option<&GitHubAsset> {
    assets.iter().find(|a| {
        a.name.eq_ignore_ascii_case(SHA256SUMS_ASSET)
            && is_allowed_update_url(&a.browser_download_url, allow_local_http)
    })
}

/// Evaluates a parsed GitHub Release against `current_version`, desktop platform,
/// CPU architecture, and detected installation environment.
pub fn evaluate_release(
    release: &GitHubRelease,
    current_version: &str,
    desktop_os: DesktopOs,
    target_arch: TargetArch,
    install_env: &InstallEnvironment,
    allow_local_http: bool,
) -> UpdateCheckOutcome {
    let current = normalize_version(current_version);
    if release.draft || release.prerelease {
        return UpdateCheckOutcome::UpToDate {
            current_version: current,
        };
    }

    let latest = normalize_version(&release.tag_name);
    if !is_newer_version(&latest, &current) {
        return UpdateCheckOutcome::UpToDate {
            current_version: current,
        };
    }

    let release_url = if is_allowed_update_url(&release.html_url, allow_local_http) {
        release.html_url.clone()
    } else {
        DEFAULT_RELEASES_URL.to_owned()
    };

    let release_name = if release.name.trim().is_empty() {
        format!("EasyTier v{latest}")
    } else {
        release.name.trim().to_owned()
    };

    let action = resolve_update_action(
        &latest,
        &release.assets,
        &release_url,
        desktop_os,
        target_arch,
        install_env,
        allow_local_http,
    );

    UpdateCheckOutcome::Available(Box::new(AppUpdateInfo {
        current_version: current,
        latest_version: latest,
        tag_name: release.tag_name.trim().to_owned(),
        release_name,
        release_notes: release.body.trim().to_owned(),
        release_url,
        published_at: release.published_at.clone(),
        action,
    }))
}

fn resolve_update_action(
    latest_version: &str,
    assets: &[GitHubAsset],
    release_url: &str,
    desktop_os: DesktopOs,
    target_arch: TargetArch,
    install_env: &InstallEnvironment,
    allow_local_http: bool,
) -> UpdateAction {
    let sha256_url =
        find_checksums_asset(assets, allow_local_http).map(|a| a.browser_download_url.clone());

    match desktop_os {
        DesktopOs::MacOs => {
            let arch = target_arch.release_tag();
            let tar_asset = arch.and_then(|a| {
                find_asset(
                    assets,
                    latest_version,
                    &format!("macos-{a}.app.tar.gz"),
                    allow_local_http,
                )
            });
            let dmg_asset = arch.and_then(|a| {
                find_asset(
                    assets,
                    latest_version,
                    &format!("macos-{a}.dmg"),
                    allow_local_http,
                )
            });

            if let (
                InstallEnvironment::MacOsAppBundle {
                    bundle_root,
                    executable_rel,
                    writable: true,
                },
                Some(asset),
                Some(checksums_url),
            ) = (install_env, tar_asset, sha256_url.as_ref())
            {
                return UpdateAction::SelfUpdate {
                    plan: SelfUpdatePlan::MacOsAppBundle {
                        bundle_root: bundle_root.clone(),
                        executable_rel: executable_rel.clone(),
                    },
                    asset_name: asset.name.clone(),
                    download_url: asset.browser_download_url.clone(),
                    asset_size: asset.size,
                    sha256_url: checksums_url.clone(),
                };
            }

            external_from_asset(dmg_asset.or(tar_asset), release_url)
        }
        DesktopOs::Windows => {
            let arch = target_arch.release_tag();
            let setup_asset = arch.and_then(|a| {
                find_asset(
                    assets,
                    latest_version,
                    &format!("windows-{a}-setup.exe"),
                    allow_local_http,
                )
            });
            let portable_asset = arch.and_then(|a| {
                find_asset(
                    assets,
                    latest_version,
                    &format!("windows-{a}-portable.zip"),
                    allow_local_http,
                )
            });

            match (install_env, sha256_url.as_ref()) {
                (InstallEnvironment::WindowsInnoSetup { .. }, Some(checksums_url))
                    if let Some(asset) = setup_asset =>
                {
                    return UpdateAction::SelfUpdate {
                        plan: SelfUpdatePlan::WindowsInnoSetup,
                        asset_name: asset.name.clone(),
                        download_url: asset.browser_download_url.clone(),
                        asset_size: asset.size,
                        sha256_url: checksums_url.clone(),
                    };
                }
                (
                    InstallEnvironment::WindowsPortable {
                        install_dir,
                        executable_rel,
                        writable: true,
                    },
                    Some(checksums_url),
                ) if let Some(asset) = portable_asset => {
                    return UpdateAction::SelfUpdate {
                        plan: SelfUpdatePlan::WindowsPortable {
                            install_dir: install_dir.clone(),
                            executable_rel: executable_rel.clone(),
                        },
                        asset_name: asset.name.clone(),
                        download_url: asset.browser_download_url.clone(),
                        asset_size: asset.size,
                        sha256_url: checksums_url.clone(),
                    };
                }
                _ => {}
            }

            let preferred = match install_env {
                InstallEnvironment::WindowsPortable { .. } => portable_asset.or(setup_asset),
                _ => setup_asset.or(portable_asset),
            };
            external_from_asset(preferred, release_url)
        }
        DesktopOs::Linux => {
            let arch = target_arch.release_tag();
            let appimage_asset = arch.and_then(|a| {
                find_asset(
                    assets,
                    latest_version,
                    &format!("linux-{a}.AppImage"),
                    allow_local_http,
                )
            });
            let tarball_asset = arch.and_then(|a| {
                find_asset(
                    assets,
                    latest_version,
                    &format!("linux-{a}.tar.gz"),
                    allow_local_http,
                )
            });

            match (install_env, sha256_url.as_ref()) {
                (
                    InstallEnvironment::LinuxAppImage {
                        appimage_path,
                        writable: true,
                    },
                    Some(checksums_url),
                ) if let Some(asset) = appimage_asset => {
                    return UpdateAction::SelfUpdate {
                        plan: SelfUpdatePlan::LinuxAppImage {
                            appimage_path: appimage_path.clone(),
                        },
                        asset_name: asset.name.clone(),
                        download_url: asset.browser_download_url.clone(),
                        asset_size: asset.size,
                        sha256_url: checksums_url.clone(),
                    };
                }
                (
                    InstallEnvironment::LinuxTarball {
                        install_dir,
                        executable_rel,
                        writable: true,
                    },
                    Some(checksums_url),
                ) if let Some(asset) = tarball_asset => {
                    return UpdateAction::SelfUpdate {
                        plan: SelfUpdatePlan::LinuxTarball {
                            install_dir: install_dir.clone(),
                            executable_rel: executable_rel.clone(),
                        },
                        asset_name: asset.name.clone(),
                        download_url: asset.browser_download_url.clone(),
                        asset_size: asset.size,
                        sha256_url: checksums_url.clone(),
                    };
                }
                _ => {}
            }

            let preferred = match install_env {
                InstallEnvironment::LinuxTarball { .. } => tarball_asset.or(appimage_asset),
                _ => appimage_asset.or(tarball_asset),
            };
            external_from_asset(preferred, release_url)
        }
    }
}

fn external_from_asset(asset: Option<&GitHubAsset>, release_url: &str) -> UpdateAction {
    match asset {
        Some(a) => UpdateAction::ExternalDownload {
            download_url: a.browser_download_url.clone(),
            asset_name: Some(a.name.clone()),
            asset_size: Some(a.size),
        },
        None => UpdateAction::ExternalDownload {
            download_url: release_url.to_owned(),
            asset_name: None,
            asset_size: None,
        },
    }
}

fn build_tls_config() -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build()
}

fn build_metadata_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .user_agent(format!("nsh-eazytier/{CURRENT_VERSION}"))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(30)))
        .max_redirects(5)
        .tls_config(build_tls_config())
        .build()
        .into()
}

fn build_download_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .user_agent(format!("nsh-eazytier/{CURRENT_VERSION}"))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .max_redirects(10)
        .tls_config(build_tls_config())
        .build()
        .into()
}

fn build_no_redirect_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .user_agent(format!("nsh-eazytier/{CURRENT_VERSION}"))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(20)))
        .max_redirects(0)
        .max_redirects_will_error(false)
        .tls_config(build_tls_config())
        .build()
        .into()
}

#[derive(Debug, Clone)]
struct CachedReleaseResponse {
    etag: String,
    release: GitHubRelease,
}

fn release_etag_cache() -> &'static Mutex<HashMap<String, CachedReleaseResponse>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedReleaseResponse>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cached_release_for(url: &str) -> Option<CachedReleaseResponse> {
    release_etag_cache()
        .lock()
        .ok()
        .and_then(|map| map.get(url).cloned())
}

fn store_cached_release(url: &str, etag: String, release: GitHubRelease) {
    if let Ok(mut map) = release_etag_cache().lock() {
        if map.len() >= 16 && !map.contains_key(url) {
            map.clear();
        }
        map.insert(url.to_owned(), CachedReleaseResponse { etag, release });
    }
}

fn github_auth_token_for(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    if parsed.host_str() != Some("api.github.com") {
        return None;
    }
    std::env::var("GITHUB_TOKEN")
        .or_else(|_| std::env::var("GH_TOKEN"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Extracts the release tag from a GitHub `/releases/latest` `Location` redirect header.
pub fn extract_release_tag_from_location(location: &str) -> Option<String> {
    let trimmed = location.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let without_query = without_frag.split('?').next().unwrap_or(without_frag);
    let marker = "/releases/tag/";
    let idx = without_query.rfind(marker)?;
    let raw_tag = without_query[idx + marker.len()..].trim_matches('/');
    if raw_tag.is_empty() || raw_tag.contains('/') || raw_tag.contains('\\') {
        return None;
    }
    let decoded = percent_decode_tag(raw_tag);
    if decoded.is_empty()
        || decoded.contains('/')
        || decoded.contains('\\')
        || decoded.contains("..")
        || decoded.chars().any(char::is_control)
    {
        return None;
    }
    Some(decoded)
}

fn percent_decode_tag(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn fetch_release_json(agent: &ureq::Agent, url: &str) -> Result<GitHubRelease, UpdateError> {
    let cached = cached_release_for(url);
    let mut token = github_auth_token_for(url);
    let is_github_api = url::Url::parse(url)
        .ok()
        .is_some_and(|u| u.host_str() == Some("api.github.com"));

    let mut resp = loop {
        let mut req = agent.get(url);
        if is_github_api {
            req = req
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28");
        } else {
            req = req.header("Accept", "application/json");
        }
        if let Some(ref entry) = cached {
            req = req.header("If-None-Match", &entry.etag);
        }
        if let Some(ref tok) = token {
            req = req.header("Authorization", format!("Bearer {tok}"));
        }
        let resp = req
            .call()
            .map_err(|e| UpdateError::Network(format!("failed to reach release server: {e}")))?;
        if resp.status().as_u16() == 401 && token.is_some() {
            token = None;
            continue;
        }
        break resp;
    };

    let status = resp.status().as_u16();
    if status == 304
        && let Some(entry) = cached
    {
        return Ok(entry.release);
    }
    if status == 404 {
        return Err(UpdateError::InvalidResponse(
            "no published GitHub release found".to_owned(),
        ));
    }
    if status == 403 || status == 429 {
        return Err(UpdateError::Network(format!(
            "GitHub API rate limit exceeded (HTTP {status})"
        )));
    }
    if !(200..300).contains(&status) {
        return Err(UpdateError::Network(format!(
            "release server returned HTTP {status}"
        )));
    }

    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let release = resp
        .body_mut()
        .with_config()
        .limit(MAX_METADATA_BYTES)
        .read_json::<GitHubRelease>()
        .map_err(|e| UpdateError::InvalidResponse(format!("invalid release JSON: {e}")))?;
    if let Some(etag) = etag {
        store_cached_release(url, etag, release.clone());
    }
    Ok(release)
}

fn probe_latest_tag_via_redirect(
    no_redirect_agent: &ureq::Agent,
    latest_redirect_url: &str,
    allow_local_http: bool,
) -> Option<String> {
    if !is_allowed_update_url(latest_redirect_url, allow_local_http) {
        return None;
    }
    let mut resp = no_redirect_agent.head(latest_redirect_url).call().ok()?;
    if resp.status().as_u16() == 405 {
        resp = no_redirect_agent.get(latest_redirect_url).call().ok()?;
    }
    if !resp.status().is_redirection() {
        return None;
    }
    let location = resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())?;
    if (location.starts_with("http://") || location.starts_with("https://"))
        && !is_allowed_update_url(location, allow_local_http)
    {
        return None;
    }
    extract_release_tag_from_location(location)
}

fn synthesize_release_from_tag(
    agent: &ureq::Agent,
    endpoints: &ReleaseEndpoints,
    tag: &str,
    allow_local_http: bool,
) -> GitHubRelease {
    let download_base = endpoints.download_base_url.trim_end_matches('/');
    let tag_base = endpoints.tag_base_url.trim_end_matches('/');
    let checksums_url = format!("{download_base}/{tag}/{SHA256SUMS_ASSET}");
    let mut assets = Vec::new();

    if is_allowed_update_url(&checksums_url, allow_local_http)
        && let Ok(mut resp) = agent.get(&checksums_url).call()
        && resp.status().is_success()
        && let Ok(bytes) = resp
            .body_mut()
            .with_config()
            .limit(MAX_CHECKSUMS_BYTES as u64)
            .read_to_vec()
        && let Ok(text) = std::str::from_utf8(&bytes)
    {
        let checksums = parse_sha256sums(text);
        if !checksums.is_empty() {
            let mut names: Vec<String> = checksums.into_keys().collect();
            names.sort();
            for name in names {
                if name.contains('/') || name.contains('\\') || name.contains("..") {
                    continue;
                }
                assets.push(GitHubAsset {
                    browser_download_url: format!("{download_base}/{tag}/{name}"),
                    name,
                    size: 0,
                });
            }
            assets.push(GitHubAsset {
                name: SHA256SUMS_ASSET.to_owned(),
                browser_download_url: checksums_url,
                size: bytes.len() as u64,
            });
        }
    }

    let normalized = normalize_version(tag);
    GitHubRelease {
        tag_name: tag.to_owned(),
        name: format!("EasyTier v{normalized}"),
        body: String::new(),
        html_url: format!("{tag_base}/{tag}"),
        draft: false,
        prerelease: normalized.contains('-'),
        published_at: None,
        assets,
    }
}

/// Checks GitHub Releases synchronously (safe to call from `blocking(...)` or a worker thread).
///
/// When `EASYTIER_UPDATE_API_URL` is unset, prefers the zero-rate-limit static
/// `latest.json` manifest on GitHub Releases CDN, then probes the `/releases/latest`
/// 302 redirect (avoiding `api.github.com` completely when already up to date), and
/// falls back to the REST API (with `ETag` caching) or `SHA256SUMS.txt` synthesis if
/// the REST API is rate-limited (`403`/`429`).
pub fn check_for_updates_blocking() -> Result<UpdateCheckOutcome, UpdateError> {
    let install_env = detect_install_environment();
    if let Some((custom_url, allow_local_http)) = custom_release_api_url() {
        return check_for_updates_from_url(
            &custom_url,
            CURRENT_VERSION,
            DesktopOs::current(),
            TargetArch::current(),
            &install_env,
            allow_local_http,
        );
    }
    check_for_updates_with_endpoints(
        &ReleaseEndpoints::github_default(),
        CURRENT_VERSION,
        DesktopOs::current(),
        TargetArch::current(),
        &install_env,
        false,
    )
}

/// Runs the multi-tier update check (CDN `latest.json` -> `/releases/latest` 302 redirect
/// -> REST API with `ETag` -> `SHA256SUMS.txt` fallback) against `endpoints`.
pub fn check_for_updates_with_endpoints(
    endpoints: &ReleaseEndpoints,
    current_version: &str,
    desktop_os: DesktopOs,
    target_arch: TargetArch,
    install_env: &InstallEnvironment,
    allow_local_http: bool,
) -> Result<UpdateCheckOutcome, UpdateError> {
    if !is_allowed_update_url(&endpoints.manifest_url, allow_local_http)
        || !is_allowed_update_url(&endpoints.api_url, allow_local_http)
    {
        return Err(UpdateError::InvalidResponse(
            "unsupported update endpoint URL".to_owned(),
        ));
    }

    let agent = build_metadata_agent();

    let release = if let Ok(manifest_release) = fetch_release_json(&agent, &endpoints.manifest_url) {
        manifest_release
    } else {
        let no_redir = build_no_redirect_agent();
        let discovered_tag = probe_latest_tag_via_redirect(
            &no_redir,
            &endpoints.latest_redirect_url,
            allow_local_http,
        );

        if let Some(tag) = discovered_tag {
            let latest = normalize_version(&tag);
            let current = normalize_version(current_version);
            if !is_newer_version(&latest, &current) {
                GitHubRelease {
                    tag_name: tag.clone(),
                    name: format!("EasyTier v{latest}"),
                    body: String::new(),
                    html_url: format!("{}/{}", endpoints.tag_base_url.trim_end_matches('/'), tag),
                    draft: false,
                    prerelease: latest.contains('-'),
                    published_at: None,
                    assets: Vec::new(),
                }
            } else if let Ok(api_release) = fetch_release_json(&agent, &endpoints.api_url) {
                api_release
            } else {
                synthesize_release_from_tag(&agent, endpoints, &tag, allow_local_http)
            }
        } else {
            fetch_release_json(&agent, &endpoints.api_url)?
        }
    };

    Ok(evaluate_release(
        &release,
        current_version,
        desktop_os,
        target_arch,
        install_env,
        allow_local_http,
    ))
}

/// Checks a specific single release JSON endpoint with explicit platform metadata (used in tests and custom mirrors).
pub fn check_for_updates_from_url(
    api_url: &str,
    current_version: &str,
    desktop_os: DesktopOs,
    target_arch: TargetArch,
    install_env: &InstallEnvironment,
    allow_local_http: bool,
) -> Result<UpdateCheckOutcome, UpdateError> {
    if !is_allowed_update_url(api_url, allow_local_http) {
        return Err(UpdateError::InvalidResponse(format!(
            "unsupported update endpoint URL: {api_url}"
        )));
    }
    let agent = build_metadata_agent();
    let release = fetch_release_json(&agent, api_url)?;

    Ok(evaluate_release(
        &release,
        current_version,
        desktop_os,
        target_arch,
        install_env,
        allow_local_http,
    ))
}

/// Downloads, verifies SHA-256 against `SHA256SUMS.txt`, and installs a desktop
/// self-update described by `info`.
pub fn download_and_install_update(
    info: &AppUpdateInfo,
    progress: &UpdateProgress,
) -> Result<RelaunchStrategy, UpdateError> {
    let (_, allow_local_http) = configured_release_api_url();
    download_and_install_with_policy(info, progress, allow_local_http, true)
}

fn download_and_install_with_policy(
    info: &AppUpdateInfo,
    progress: &UpdateProgress,
    allow_local_http: bool,
    verify_codesign: bool,
) -> Result<RelaunchStrategy, UpdateError> {
    let UpdateAction::SelfUpdate {
        plan,
        asset_name,
        download_url,
        asset_size,
        sha256_url,
    } = &info.action
    else {
        return Err(UpdateError::Install(
            "direct self-update is not available for this installation".to_owned(),
        ));
    };

    if !is_allowed_update_url(download_url, allow_local_http)
        || !is_allowed_update_url(sha256_url, allow_local_http)
    {
        return Err(UpdateError::Integrity(
            "refusing non-HTTPS update download URL".to_owned(),
        ));
    }

    if progress.is_cancelled() {
        return Err(UpdateError::Cancelled);
    }

    if *asset_size > 0 {
        progress.total.store(*asset_size, Ordering::Relaxed);
    }

    // 1. Fetch and parse SHA256SUMS.txt first so we fail fast if checksum metadata is missing.
    let expected_sha256 = fetch_expected_sha256(sha256_url, asset_name)?;
    if progress.is_cancelled() {
        return Err(UpdateError::Cancelled);
    }

    // 2. Choose download destination (same volume for AppImage, temp dir for archives/installers).
    let (download_path, cleanup_guard) = prepare_download_path(plan, asset_name)?;

    // 3. Stream download to disk while computing SHA-256.
    let actual_sha256 = match stream_download_to_file(download_url, &download_path, progress) {
        Ok(hash) => hash,
        Err(err) => {
            let _ = fs::remove_file(&download_path);
            drop(cleanup_guard);
            return Err(err);
        }
    };

    // 4. Enter non-cancellable verification & installation phase.
    progress
        .phase
        .store(UpdateProgress::PHASE_INSTALLING, Ordering::Release);

    if actual_sha256 != expected_sha256 {
        let _ = fs::remove_file(&download_path);
        drop(cleanup_guard);
        return Err(UpdateError::Integrity(format!(
            "SHA-256 mismatch for {asset_name}: expected {expected_sha256}, got {actual_sha256}"
        )));
    }

    // 5. Execute OS-specific staging, validation, atomic swap / installer launch.
    let result = match plan {
        SelfUpdatePlan::MacOsAppBundle {
            bundle_root,
            executable_rel,
        } => install_macos_app_bundle(&download_path, bundle_root, executable_rel, verify_codesign),
        SelfUpdatePlan::WindowsInnoSetup => {
            // Keep the verified installer file alive for Inno Setup to execute.
            let _ = cleanup_guard;
            return launch_windows_inno_installer(&download_path);
        }
        SelfUpdatePlan::WindowsPortable {
            install_dir,
            executable_rel,
        } => install_windows_portable_zip(&download_path, install_dir, executable_rel),
        SelfUpdatePlan::LinuxAppImage { appimage_path } => {
            install_linux_appimage(&download_path, appimage_path)
        }
        SelfUpdatePlan::LinuxTarball {
            install_dir,
            executable_rel,
        } => install_linux_tarball(&download_path, install_dir, executable_rel),
    };

    let _ = fs::remove_file(&download_path);
    drop(cleanup_guard);
    result
}

struct TempDirGuard(Option<PathBuf>);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if let Some(dir) = self.0.take() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn prepare_download_path(
    plan: &SelfUpdatePlan,
    asset_name: &str,
) -> Result<(PathBuf, TempDirGuard), UpdateError> {
    let safe_name = Path::new(asset_name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && !n.contains('/') && !n.contains('\\'))
        .ok_or_else(|| UpdateError::InvalidResponse(format!("invalid asset name: {asset_name}")))?;

    if let SelfUpdatePlan::LinuxAppImage { appimage_path } = plan {
        let parent = appimage_path.parent().ok_or_else(|| {
            UpdateError::Install("AppImage path has no parent directory".to_owned())
        })?;
        let dest = parent.join(format!("{STAGE_PREFIX}{}-{safe_name}", std::process::id()));
        let _ = fs::remove_file(&dest);
        return Ok((dest, TempDirGuard(None)));
    }

    let temp_dir = std::env::temp_dir()
        .join(TEMP_UPDATES_DIR)
        .join(std::process::id().to_string());
    fs::create_dir_all(&temp_dir)
        .map_err(|e| UpdateError::Install(format!("failed to create temp update dir: {e}")))?;
    let dest = temp_dir.join(safe_name);
    let _ = fs::remove_file(&dest);

    let guard = if matches!(plan, SelfUpdatePlan::WindowsInnoSetup) {
        // Installer runs asynchronously after we return; cleaned up on next launch.
        TempDirGuard(None)
    } else {
        TempDirGuard(Some(temp_dir))
    };
    Ok((dest, guard))
}

fn fetch_expected_sha256(sha256_url: &str, asset_name: &str) -> Result<String, UpdateError> {
    let agent = build_metadata_agent();
    let mut resp = agent
        .get(sha256_url)
        .call()
        .map_err(|e| UpdateError::Network(format!("failed to fetch SHA256SUMS.txt: {e}")))?;
    if !resp.status().is_success() {
        return Err(UpdateError::Integrity(format!(
            "SHA256SUMS.txt returned HTTP {}",
            resp.status().as_u16()
        )));
    }
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(MAX_CHECKSUMS_BYTES as u64)
        .read_to_vec()
        .map_err(|e| UpdateError::Integrity(format!("failed to read SHA256SUMS.txt: {e}")))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| UpdateError::Integrity("SHA256SUMS.txt is not valid UTF-8".to_owned()))?;
    let sums = parse_sha256sums(&text);
    sums.get(asset_name).cloned().ok_or_else(|| {
        UpdateError::Integrity(format!(
            "SHA256SUMS.txt does not contain checksum for {asset_name}"
        ))
    })
}

fn stream_download_to_file(
    url: &str,
    dest: &Path,
    progress: &UpdateProgress,
) -> Result<String, UpdateError> {
    let agent = build_download_agent();
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| UpdateError::Network(format!("failed to download update: {e}")))?;
    if !resp.status().is_success() {
        return Err(UpdateError::Network(format!(
            "update download returned HTTP {}",
            resp.status().as_u16()
        )));
    }
    if let Some(len) = resp.body().content_length() {
        if len > MAX_DOWNLOAD_BYTES {
            return Err(UpdateError::Integrity(
                "update artifact exceeds maximum allowed size".to_owned(),
            ));
        }
        if len > 0 {
            progress.total.store(len, Ordering::Relaxed);
        }
    }

    let mut reader = resp.into_body().into_reader();
    let mut file = File::create(dest)
        .map_err(|e| UpdateError::Install(format!("failed to create update file: {e}")))?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut buf = [0u8; 32 * 1024];

    loop {
        if progress.is_cancelled() {
            return Err(UpdateError::Cancelled);
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| UpdateError::Network(format!("update download interrupted: {e}")))?;
        if n == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(n as u64);
        if downloaded > MAX_DOWNLOAD_BYTES {
            return Err(UpdateError::Integrity(
                "update artifact exceeded maximum allowed download size".to_owned(),
            ));
        }
        file.write_all(&buf[..n])
            .map_err(|e| UpdateError::Install(format!("failed writing update file: {e}")))?;
        hasher.update(&buf[..n]);
        progress.downloaded.store(downloaded, Ordering::Relaxed);
    }

    file.flush()
        .map_err(|e| UpdateError::Install(format!("failed flushing update file: {e}")))?;
    Ok(hex_encode(&hasher.finalize()))
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Validates tar archive entries before extracting and unpacks via system `tar`.
fn unpack_tar_gz_safely(archive: &Path, into: &Path) -> Result<(), UpdateError> {
    let list_out = Command::new("tar")
        .arg("-tzf")
        .arg(archive)
        .output()
        .map_err(|e| UpdateError::Install(format!("failed to inspect tar.gz archive: {e}")))?;
    if !list_out.status.success() {
        let stderr = String::from_utf8_lossy(&list_out.stderr);
        return Err(UpdateError::Install(format!(
            "tar archive listing failed: {}",
            stderr.trim()
        )));
    }
    let listing = String::from_utf8(list_out.stdout)
        .map_err(|_| UpdateError::Integrity("tar archive contains non-UTF-8 entry names".into()))?;
    validate_tar_listing(&listing)?;

    let extract_out = Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .arg("--no-same-owner")
        .output()
        .map_err(|e| UpdateError::Install(format!("failed to extract tar.gz archive: {e}")))?;
    if !extract_out.status.success() {
        let stderr = String::from_utf8_lossy(&extract_out.stderr);
        return Err(UpdateError::Install(format!(
            "tar extraction failed: {}",
            stderr.trim()
        )));
    }
    Ok(())
}

/// Validates that every tar listing path is strictly relative and free of `..` traversal.
pub fn validate_tar_listing(listing: &str) -> Result<(), UpdateError> {
    let mut count = 0usize;
    for raw in listing.lines() {
        let entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        count += 1;
        if entry.starts_with('/') || entry.starts_with('\\') || entry.contains('\0') {
            return Err(UpdateError::Integrity(format!(
                "unsafe tar entry path: {entry}"
            )));
        }
        let path = Path::new(entry);
        for comp in path.components() {
            match comp {
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(UpdateError::Integrity(format!(
                        "path traversal rejected in tar archive: {entry}"
                    )));
                }
                Component::CurDir | Component::Normal(_) => {}
            }
        }
    }
    if count == 0 {
        return Err(UpdateError::Integrity(
            "tar archive contains no entries".to_owned(),
        ));
    }
    Ok(())
}

/// Safely extracts a `.zip` archive into `into` with Zip-Slip, symlink, and size protection.
pub fn unpack_zip_safely(archive: &Path, into: &Path) -> Result<(), UpdateError> {
    let file = File::open(archive)
        .map_err(|e| UpdateError::Install(format!("failed to open zip archive: {e}")))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| UpdateError::Integrity(format!("invalid zip archive: {e}")))?;

    let mut total_unpacked: u64 = 0;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| UpdateError::Integrity(format!("failed reading zip entry {i}: {e}")))?;
        let entry_name = entry.name().to_owned();
        if entry.is_symlink() {
            return Err(UpdateError::Integrity(format!(
                "symlink entry rejected in zip archive: {entry_name}"
            )));
        }
        let rel = entry.enclosed_name().ok_or_else(|| {
            UpdateError::Integrity(format!(
                "path traversal rejected in zip archive: {entry_name}"
            ))
        })?;
        let out_path = into.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| UpdateError::Install(format!("failed creating directory: {e}")))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    UpdateError::Install(format!("failed creating parent dir: {e}"))
                })?;
            }
            let mut out = File::create(&out_path).map_err(|e| {
                UpdateError::Install(format!("failed creating extracted file: {e}"))
            })?;
            let mut buf = [0u8; 32 * 1024];
            loop {
                let n = entry
                    .read(&mut buf)
                    .map_err(|e| UpdateError::Install(format!("failed reading zip data: {e}")))?;
                if n == 0 {
                    break;
                }
                total_unpacked = total_unpacked.saturating_add(n as u64);
                if total_unpacked > MAX_UNPACKED_BYTES {
                    return Err(UpdateError::Integrity(
                        "unpacked archive exceeds maximum allowed size".to_owned(),
                    ));
                }
                out.write_all(&buf[..n]).map_err(|e| {
                    UpdateError::Install(format!("failed writing extracted file: {e}"))
                })?;
            }
        }
    }
    Ok(())
}

fn strip_appledouble_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with("._") {
            let _ = remove_any(&path);
            continue;
        }
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            strip_appledouble_files(&path);
        }
    }
}

fn single_extracted_dir(staging: &Path) -> Result<PathBuf, UpdateError> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(staging)
        .map_err(|e| UpdateError::Install(format!("failed reading staging directory: {e}")))?
    {
        let entry = entry
            .map_err(|e| UpdateError::Install(format!("failed reading staging entry: {e}")))?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with("._") || name_str == "__MACOSX" {
            continue;
        }
        dirs.push(entry.path());
    }
    match (dirs.pop(), dirs.is_empty()) {
        (Some(path), true) if path.is_dir() => Ok(path),
        _ => Err(UpdateError::Integrity(
            "update archive must contain a single app directory".to_owned(),
        )),
    }
}

fn make_staging_dir(parent: &Path, label: &str) -> Result<PathBuf, UpdateError> {
    let pid = std::process::id();
    for attempt in 0..32 {
        let suffix = if attempt == 0 {
            String::new()
        } else {
            format!("-{attempt}")
        };
        let path = parent.join(format!("{STAGE_PREFIX}{pid}-{label}{suffix}"));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(UpdateError::Install(format!(
                    "failed to create staging directory in {}: {e}",
                    parent.display()
                )));
            }
        }
    }
    Err(UpdateError::Install(
        "could not allocate a fresh update staging directory".to_owned(),
    ))
}

fn verify_runnable_executable(new_root: &Path, expected_rel: &Path) -> Result<(), UpdateError> {
    let exe_path = new_root.join(expected_rel);
    if !exe_path.is_file() {
        return Err(UpdateError::Integrity(format!(
            "updated package is missing executable {}",
            expected_rel.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(&exe_path)
            .map_err(|e| UpdateError::Install(format!("failed reading executable metadata: {e}")))?
            .permissions()
            .mode();
        if mode & 0o111 == 0 {
            return Err(UpdateError::Integrity(
                "updated executable is not marked executable".to_owned(),
            ));
        }
    }
    Ok(())
}

fn install_macos_app_bundle(
    archive: &Path,
    bundle_root: &Path,
    executable_rel: &Path,
    verify_codesign: bool,
) -> Result<RelaunchStrategy, UpdateError> {
    let parent = bundle_root
        .parent()
        .ok_or_else(|| UpdateError::Install("bundle path has no parent directory".to_owned()))?;
    let label = bundle_root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app");
    let staging = make_staging_dir(parent, label)?;
    let _guard = TempDirGuard(Some(staging.clone()));

    unpack_tar_gz_safely(archive, &staging)?;
    strip_appledouble_files(&staging);

    let new_app = single_extracted_dir(&staging)?;
    if new_app.extension().and_then(|e| e.to_str()) != Some("app") {
        return Err(UpdateError::Integrity(
            "macOS update archive did not contain a .app bundle".to_owned(),
        ));
    }
    if !has_matching_app_json(&new_app.join("Contents/Resources/nsh/app.json")) {
        return Err(UpdateError::Integrity(format!(
            "updated .app bundle does not match app id {APP_ID}"
        )));
    }
    verify_runnable_executable(&new_app, executable_rel)?;

    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/usr/bin/xattr")
            .args(["-dr", "com.apple.quarantine"])
            .arg(&new_app)
            .status();
    }

    #[cfg(target_os = "macos")]
    if verify_codesign {
        let status = Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&new_app)
            .status()
            .map_err(|e| UpdateError::Install(format!("failed running codesign: {e}")))?;
        if !status.success() {
            return Err(UpdateError::Integrity(
                "updated .app bundle failed macOS codesign verification".to_owned(),
            ));
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = verify_codesign;

    nsh_core::restart::remember_program();
    swap_directory(bundle_root, &new_app)?;
    Ok(RelaunchStrategy::NshRestart)
}

fn install_linux_tarball(
    archive: &Path,
    install_dir: &Path,
    executable_rel: &Path,
) -> Result<RelaunchStrategy, UpdateError> {
    let parent = install_dir
        .parent()
        .ok_or_else(|| UpdateError::Install("install directory has no parent".to_owned()))?;
    let label = install_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app");
    let staging = make_staging_dir(parent, label)?;
    let _guard = TempDirGuard(Some(staging.clone()));

    unpack_tar_gz_safely(archive, &staging)?;
    let new_dir = single_extracted_dir(&staging)?;
    if !has_matching_app_json(&new_dir.join("nsh").join("app.json")) {
        return Err(UpdateError::Integrity(format!(
            "updated Linux package does not match app id {APP_ID}"
        )));
    }
    verify_runnable_executable(&new_dir, executable_rel)?;

    nsh_core::restart::remember_program();
    swap_directory(install_dir, &new_dir)?;
    Ok(RelaunchStrategy::NshRestart)
}

fn install_linux_appimage(
    staged_file: &Path,
    appimage_path: &Path,
) -> Result<RelaunchStrategy, UpdateError> {
    let mut header = [0u8; 4];
    File::open(staged_file)
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(|e| UpdateError::Install(format!("failed reading downloaded AppImage: {e}")))?;
    if &header != b"\x7fELF" {
        return Err(UpdateError::Integrity(
            "downloaded AppImage is not a valid ELF executable".to_owned(),
        ));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(staged_file, fs::Permissions::from_mode(0o755)).map_err(|e| {
            UpdateError::Install(format!("failed to chmod new AppImage executable: {e}"))
        })?;
    }

    fs::rename(staged_file, appimage_path)
        .map_err(|e| UpdateError::Install(format!("failed to replace AppImage: {e}")))?;
    Ok(RelaunchStrategy::LinuxAppImage(appimage_path.to_path_buf()))
}

fn install_windows_portable_zip(
    archive: &Path,
    install_dir: &Path,
    executable_rel: &Path,
) -> Result<RelaunchStrategy, UpdateError> {
    let staging_parent = install_dir
        .parent()
        .filter(|p| dir_is_writable(p))
        .unwrap_or(install_dir);
    let label = install_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app");
    let staging = make_staging_dir(staging_parent, label)?;
    let _guard = TempDirGuard(Some(staging.clone()));

    unpack_zip_safely(archive, &staging)?;

    // Support both single-root-directory portable zips (`EasyTier/...`) and flat zips.
    let new_dir = if has_matching_app_json(&staging.join("nsh").join("app.json")) {
        staging.clone()
    } else {
        single_extracted_dir(&staging)?
    };
    if !has_matching_app_json(&new_dir.join("nsh").join("app.json")) {
        return Err(UpdateError::Integrity(format!(
            "updated Windows portable archive does not match app id {APP_ID}"
        )));
    }
    if !new_dir.join(executable_rel).is_file() {
        return Err(UpdateError::Integrity(format!(
            "updated Windows portable archive is missing {}",
            executable_rel.display()
        )));
    }

    nsh_core::restart::remember_program();
    swap_entries(install_dir, &new_dir, executable_rel)?;
    Ok(RelaunchStrategy::NshRestart)
}

fn launch_windows_inno_installer(installer: &Path) -> Result<RelaunchStrategy, UpdateError> {
    let mut magic = [0u8; 2];
    File::open(installer)
        .and_then(|mut f| f.read_exact(&mut magic))
        .map_err(|e| UpdateError::Install(format!("failed reading downloaded installer: {e}")))?;
    if &magic != b"MZ" {
        return Err(UpdateError::Integrity(
            "downloaded Windows installer is not a valid PE executable".to_owned(),
        ));
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let args = [
            "/SILENT",
            "/SP-",
            "/CLOSEAPPLICATIONS",
            "/RESTARTAPPLICATIONS",
        ];
        match Command::new(installer).args(args).spawn() {
            Ok(_) => Ok(RelaunchStrategy::WindowsInstallerLaunched),
            Err(err) if err.raw_os_error() == Some(740) => {
                Command::new("cmd")
                    .arg("/C")
                    .arg("start")
                    .arg("")
                    .arg(installer)
                    .args(args)
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                    .map_err(|e| {
                        UpdateError::Install(format!("failed to launch elevated installer: {e}"))
                    })?;
                Ok(RelaunchStrategy::WindowsInstallerLaunched)
            }
            Err(err) => Err(UpdateError::Install(format!(
                "failed to launch Windows installer: {err}"
            ))),
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = installer;
        Err(UpdateError::Install(
            "Windows installer execution is only supported on Windows".to_owned(),
        ))
    }
}

/// Atomically swaps `root` with `new_dir` via two same-volume renames, rolling
/// back if the second rename fails.
pub fn swap_directory(root: &Path, new_dir: &Path) -> Result<(), UpdateError> {
    let name = root
        .file_name()
        .ok_or_else(|| UpdateError::Install("app directory has no name".to_owned()))?;
    let old = root.with_file_name(format!(
        "{OLD_PREFIX}{}-{}",
        std::process::id(),
        name.to_string_lossy()
    ));
    let _ = remove_any(&old);
    fs::rename(root, &old).map_err(|e| {
        UpdateError::Install(format!(
            "failed moving previous installation aside ({}): {e}",
            root.display()
        ))
    })?;
    if let Err(err) = fs::rename(new_dir, root) {
        let _ = fs::rename(&old, root);
        return Err(UpdateError::Install(format!(
            "failed moving new installation into place ({}): {err}",
            root.display()
        )));
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Entry-by-entry directory swap for Windows portable installations where the
/// running `.exe` can be renamed aside in place while its parent directory
/// cannot be moved. Rolls back all prior renames if any step fails.
pub fn swap_entries(root: &Path, new_dir: &Path, executable_rel: &Path) -> Result<(), UpdateError> {
    let mut renames = Vec::new();
    if let Err(err) = swap_entries_into(root, new_dir, executable_rel, &mut renames) {
        for (from, to) in renames.iter().rev() {
            let _ = fs::rename(to, from);
        }
        return Err(err);
    }
    for (_, to) in &renames {
        if to
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with(OLD_PREFIX))
        {
            let _ = remove_any(to);
        }
    }
    Ok(())
}

fn swap_entries_into(
    root: &Path,
    new_dir: &Path,
    executable_rel: &Path,
    renames: &mut Vec<(PathBuf, PathBuf)>,
) -> Result<(), UpdateError> {
    let pid = std::process::id();
    let mut components = executable_rel.components();
    let first = components.next().map(|c| c.as_os_str().to_owned());
    let rest = components.as_path();
    let descend = first.filter(|first| {
        !rest.as_os_str().is_empty() && root.join(first).is_dir() && new_dir.join(first).is_dir()
    });

    let mut do_rename = |from: PathBuf, to: PathBuf| -> Result<(), UpdateError> {
        fs::rename(&from, &to).map_err(|e| {
            UpdateError::Install(format!(
                "failed swapping {} -> {}: {e}",
                from.display(),
                to.display()
            ))
        })?;
        renames.push((from, to));
        Ok(())
    };

    let existing_entries: Vec<_> = fs::read_dir(root)
        .map_err(|e| UpdateError::Install(format!("failed reading install directory: {e}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| UpdateError::Install(format!("failed iterating install directory: {e}")))?;

    for entry in existing_entries {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with(OLD_PREFIX)
            || name_str.starts_with(STAGE_PREFIX)
            || Some(&name) == descend.as_ref()
        {
            continue;
        }
        let mut old_name = OsString::from(format!("{OLD_PREFIX}{pid}-"));
        old_name.push(&name);
        do_rename(entry.path(), root.join(old_name))?;
    }

    let incoming_entries: Vec<_> = fs::read_dir(new_dir)
        .map_err(|e| UpdateError::Install(format!("failed reading staged directory: {e}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| UpdateError::Install(format!("failed iterating staged directory: {e}")))?;

    for entry in incoming_entries {
        let name = entry.file_name();
        if Some(&name) == descend.as_ref() {
            continue;
        }
        do_rename(entry.path(), root.join(&name))?;
    }

    match descend {
        Some(dir) => swap_entries_into(&root.join(&dir), &new_dir.join(&dir), rest, renames),
        None => Ok(()),
    }
}

/// Triggers the appropriate post-install relaunch on desktop platforms.
pub fn trigger_relaunch(strategy: &RelaunchStrategy) -> Result<(), UpdateError> {
    match strategy {
        RelaunchStrategy::NshRestart => {
            nsh_core::element::desktop::restart();
            Ok(())
        }
        RelaunchStrategy::LinuxAppImage(path) => {
            spawn_detached_after_exit(path)?;
            nsh_core::element::desktop::quit();
            Ok(())
        }
        RelaunchStrategy::WindowsInstallerLaunched => Ok(()),
    }
}

fn spawn_detached_after_exit(executable: &Path) -> Result<(), UpdateError> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        use std::process::Stdio;

        let args: Vec<OsString> = std::env::args_os().skip(1).collect();
        let script = "i=0; while kill -0 \"$0\" 2>/dev/null && [ $i -lt 100 ]; do sleep 0.1; i=$((i+1)); done; exec \"$@\"";
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c")
            .arg(script)
            .arg(std::process::id().to_string())
            .arg(executable)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        cmd.spawn()
            .map_err(|e| UpdateError::Install(format!("failed to schedule relaunch: {e}")))?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = executable;
        Err(UpdateError::Install(
            "AppImage relaunch is only supported on Unix".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::AtomicUsize;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(tag: &str) -> Self {
            static SEQ: AtomicUsize = AtomicUsize::new(0);
            let n = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "easytier-updater-test-{tag}-{}-{n}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp test dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_assets(version: &str) -> Vec<GitHubAsset> {
        let base = format!("https://github.com/{GITHUB_REPO}/releases/download/v{version}");
        [
            format!("EasyTier-v{version}-macos-arm64.app.tar.gz"),
            format!("EasyTier-v{version}-macos-arm64.dmg"),
            format!("EasyTier-v{version}-windows-x86_64-setup.exe"),
            format!("EasyTier-v{version}-windows-x86_64-portable.zip"),
            format!("EasyTier-v{version}-windows-arm64-setup.exe"),
            format!("EasyTier-v{version}-windows-arm64-portable.zip"),
            format!("EasyTier-v{version}-linux-x86_64.AppImage"),
            format!("EasyTier-v{version}-linux-x86_64.tar.gz"),
            format!("EasyTier-v{version}-linux-arm64.AppImage"),
            format!("EasyTier-v{version}-linux-arm64.tar.gz"),
            "SHA256SUMS.txt".to_owned(),
        ]
        .into_iter()
        .map(|name| GitHubAsset {
            browser_download_url: format!("{base}/{name}"),
            size: 20_000_000,
            name,
        })
        .collect()
    }

    fn sample_release(version: &str) -> GitHubRelease {
        GitHubRelease {
            tag_name: format!("v{version}"),
            name: format!("EasyTier v{version}"),
            body: "### Changes\n- Added desktop update checker".to_owned(),
            html_url: format!("https://github.com/{GITHUB_REPO}/releases/tag/v{version}"),
            draft: false,
            prerelease: false,
            published_at: Some("2026-12-28T00:00:00Z".to_owned()),
            assets: sample_assets(version),
        }
    }

    #[test]
    fn semver_comparison_handles_prefixes_padding_and_prereleases() {
        assert!(is_newer_version("v0.1.2", "0.1.1"));
        assert!(is_newer_version("0.2.0", "0.1.9"));
        assert!(is_newer_version("0.10.0", "0.2.0"));
        assert!(is_newer_version("1.0.0", "0.99.99"));
        assert!(is_newer_version("0.2.0", "0.2.0-rc.1"));
        assert!(is_newer_version("0.2.0-rc.2", "0.2.0-rc.1"));
        assert!(is_newer_version("0.2.0-rc.10", "0.2.0-rc.2"));
        assert!(!is_newer_version("v0.1.1", "0.1.1"));
        assert!(!is_newer_version("0.1.0", "0.1.1"));
        assert!(!is_newer_version("0.1.1-beta.1", "0.1.1"));
        assert!(!is_newer_version("invalid", "0.1.1"));
    }

    #[test]
    fn sha256sums_parser_handles_standard_and_binary_marker_lines() {
        let h1 = "a".repeat(64);
        let h2 = "B".repeat(64);
        let text = format!(
            "# comment\n{h1}  EasyTier-v0.2.0-macos-arm64.app.tar.gz\n{h2} *./EasyTier-v0.2.0-windows-x86_64-setup.exe\ninvalid line\n"
        );
        let parsed = parse_sha256sums(&text);
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed
                .get("EasyTier-v0.2.0-macos-arm64.app.tar.gz")
                .map(String::as_str),
            Some(h1.as_str())
        );
        assert_eq!(
            parsed
                .get("EasyTier-v0.2.0-windows-x86_64-setup.exe")
                .map(String::as_str),
            Some("b".repeat(64).as_str())
        );
    }

    #[test]
    fn evaluate_release_selects_self_update_on_writable_desktop_and_external_fallback() {
        let release = sample_release("0.2.0");

        let mac_env = InstallEnvironment::MacOsAppBundle {
            bundle_root: PathBuf::from("/Applications/EasyTier.app"),
            executable_rel: PathBuf::from("Contents/MacOS/EasyTier"),
            writable: true,
        };
        let UpdateCheckOutcome::Available(mac_info) = evaluate_release(
            &release,
            "0.1.0",
            DesktopOs::MacOs,
            TargetArch::Arm64,
            &mac_env,
            false,
        ) else {
            panic!("expected macOS update");
        };
        assert!(mac_info.can_self_update());
        assert_eq!(
            mac_info.asset_name(),
            Some("EasyTier-v0.2.0-macos-arm64.app.tar.gz")
        );

        let mac_ro = InstallEnvironment::MacOsAppBundle {
            bundle_root: PathBuf::from("/Applications/EasyTier.app"),
            executable_rel: PathBuf::from("Contents/MacOS/EasyTier"),
            writable: false,
        };
        let UpdateCheckOutcome::Available(mac_ro_info) = evaluate_release(
            &release,
            "0.1.0",
            DesktopOs::MacOs,
            TargetArch::Arm64,
            &mac_ro,
            false,
        ) else {
            panic!("expected macOS external fallback");
        };
        assert!(!mac_ro_info.can_self_update());
        assert_eq!(
            mac_ro_info.asset_name(),
            Some("EasyTier-v0.2.0-macos-arm64.dmg")
        );

        let win_inno = InstallEnvironment::WindowsInnoSetup {
            install_dir: PathBuf::from(r"C:\Program Files\EasyTier"),
        };
        let UpdateCheckOutcome::Available(win_info) = evaluate_release(
            &release,
            "0.1.0",
            DesktopOs::Windows,
            TargetArch::X86_64,
            &win_inno,
            false,
        ) else {
            panic!("expected Windows Inno Setup update");
        };
        assert!(matches!(
            win_info.action,
            UpdateAction::SelfUpdate {
                plan: SelfUpdatePlan::WindowsInnoSetup,
                ..
            }
        ));
        assert_eq!(
            win_info.asset_name(),
            Some("EasyTier-v0.2.0-windows-x86_64-setup.exe")
        );

        let linux_ai = InstallEnvironment::LinuxAppImage {
            appimage_path: PathBuf::from("/home/user/Applications/EasyTier.AppImage"),
            writable: true,
        };
        let UpdateCheckOutcome::Available(linux_info) = evaluate_release(
            &release,
            "0.1.0",
            DesktopOs::Linux,
            TargetArch::Arm64,
            &linux_ai,
            false,
        ) else {
            panic!("expected Linux AppImage update");
        };
        assert!(linux_info.can_self_update());
        assert_eq!(
            linux_info.asset_name(),
            Some("EasyTier-v0.2.0-linux-arm64.AppImage")
        );

        let mut draft = release.clone();
        draft.draft = true;
        assert!(matches!(
            evaluate_release(
                &draft,
                "0.1.0",
                DesktopOs::MacOs,
                TargetArch::Arm64,
                &mac_env,
                false,
            ),
            UpdateCheckOutcome::UpToDate { .. }
        ));
    }

    #[test]
    fn tar_listing_validation_rejects_traversal_and_absolute_paths() {
        assert!(validate_tar_listing("EasyTier.app/\nEasyTier.app/Contents/Info.plist\n").is_ok());
        assert!(validate_tar_listing("").is_err());
        assert!(validate_tar_listing("/etc/passwd\n").is_err());
        assert!(validate_tar_listing("EasyTier.app/../../evil\n").is_err());
    }

    #[test]
    fn local_http_mock_server_checks_multi_tier_and_verifies_appimage_swap() {
        let dir = TestDir::new("mock-http");
        let appimage_path = dir.path().join("EasyTier.AppImage");
        fs::write(&appimage_path, b"\x7fELF-old").unwrap();

        let new_payload = b"\x7fELF-new-easytier-binary".to_vec();
        let digest = hex_encode(&Sha256::digest(&new_payload));
        let asset_name = "EasyTier-v0.2.0-linux-x86_64.AppImage";
        let checksums_body = format!("{digest}  {asset_name}\n");

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");

        let manifest_json = format!(
            r#"{{
              "tag_name": "v0.2.0",
              "name": "EasyTier v0.2.0",
              "body": "Desktop release notes",
              "html_url": "{base}/releases/tag/v0.2.0",
              "draft": false,
              "prerelease": false,
              "assets": [
                {{"name": "{asset_name}", "browser_download_url": "{base}/download/{asset_name}", "size": {}}},
                {{"name": "SHA256SUMS.txt", "browser_download_url": "{base}/download/SHA256SUMS.txt", "size": {}}}
              ]
            }}"#,
            new_payload.len(),
            checksums_body.len()
        );

        let payload_clone = new_payload.clone();
        let handle = std::thread::spawn(move || {
            for _ in 0..3 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut req_buf = [0u8; 4096];
                let n = stream.read(&mut req_buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&req_buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (content_type, body): (&str, Vec<u8>) = if path == "/latest.json" {
                    ("application/json", manifest_json.as_bytes().to_vec())
                } else if path == "/download/SHA256SUMS.txt" {
                    ("text/plain", checksums_body.as_bytes().to_vec())
                } else if path == format!("/download/{asset_name}") {
                    ("application/octet-stream", payload_clone.clone())
                } else {
                    ("text/plain", b"not found".to_vec())
                };
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });

        let endpoints = ReleaseEndpoints {
            manifest_url: format!("{base}/latest.json"),
            latest_redirect_url: format!("{base}/releases/latest"),
            download_base_url: format!("{base}/download"),
            tag_base_url: format!("{base}/releases/tag"),
            api_url: format!("{base}/api/latest"),
        };
        let env = InstallEnvironment::LinuxAppImage {
            appimage_path: appimage_path.clone(),
            writable: true,
        };

        let outcome = check_for_updates_with_endpoints(
            &endpoints,
            "0.1.0",
            DesktopOs::Linux,
            TargetArch::X86_64,
            &env,
            true,
        )
        .expect("update check should succeed");

        let UpdateCheckOutcome::Available(info) = outcome else {
            panic!("expected Available outcome");
        };
        assert!(info.can_self_update());

        let progress = UpdateProgress::new(info.asset_size());
        let relaunch = download_and_install_with_policy(&info, &progress, true, false)
            .expect("AppImage self-update should succeed");
        assert_eq!(relaunch, RelaunchStrategy::LinuxAppImage(appimage_path.clone()));
        assert_eq!(fs::read(&appimage_path).unwrap(), new_payload);

        let _ = handle.join();
    }
}
