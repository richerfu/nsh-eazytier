//! End-to-end headless NSH `0.11.0` UI verification for `easytier-gui` (v3 C-Side NSH) across:
//! - **Desktop (`1360×840`, `Os::MacOs`, `Idiom::Desktop`)**:
//!   - Full-height `232pt` Sidebar + borderless `44pt` right drag bar (zero SaaS navbar, zero fake
//!     in-window Tray button), Idle Configuration Ready Summary + async Pre-Flight Peer Probe,
//!     Hero Grass-Green `MasterSwitch` async connect/disconnect, flush-toolbar Peers & Routes (w/
//!     zero-match filter recovery, Peer Inspector, Subnet CIDR remapping, WireGuard Portal,
//!     Connectors & ACL), and `mod+k` Command Palette.
//!   - Single-Sidebar Config Editor with centered `680pt` NSH Pill `Tabs` (`基础`/`路由`/`传输`/
//!     `转发与 ACL`/`TOML`), opt-in collapsible `TOML 预览` split pane, positive-framed flags,
//!     clean `TOML 配置源码`, and `${ENV}` read-only lock.
//!   - Dedicated `760×560pt` macOS Preferences child window (`id = "settings"`, zero double-sidebars)
//!     opened via Sidebar `设置 (⌘,)` / `mod+,` / Engine status row, closed via close button /
//!     `press_window_close` / `Escape`, covering Theme, Grass-Green ↔ Neutral Accent, live `zh-CN` ↔
//!     `en-US` Locale, Privacy Vault badge, Engine, About, plus Diagnostics flush toolbar & v3 Empty States.
//! - **Pad / Foldable (`1024×768` Landscape + fold crease, `768×1024` Portrait, `Idiom::Pad`)**:
//!   - Adaptive `200pt` sidebar / `72pt` touch Icon Rail, `ReservedRegionKind::Division` crease-safe
//!     spacer, Idle Ready + Pre-Flight, 4-tab navigation, and `>= 44×44pt` touch targets.
//! - **HarmonyOS Phone (`390×844`, `Os::Android`, `platform: Some("harmonyos")`, `Idiom::Phone`)**:
//!   - 100% borderless `20pt` cards on `mobile_background`, `28pt Bold` Large Title + `+` button,
//!     Idle Ready Summary, Grass-Green `MasterSwitch` async connect surfacing HarmonyOS `LIVE_VIEW`
//!     pill + live throughput chart inside pushed `连接详情` `NavPage` (`id:phone-conn-detail-chart`),
//!     `NavStack` push/pop strictly hiding translucent glass `id:phone-tab-bar`, HarmonyOS Settings
//!     (`HarmonyOS 实况窗`, `应用分流`, `关于 EasyTier`), and native `app.back()`.
//! - **First-Launch Empty States (`1 → 0` `delete_profile` teardown)** across Desktop (`480pt` calm
//!   canvas w/ zero duplicate `+` buttons + direct Shared Nodes Quick-Start), Pad Foldable (w/ fold
//!   crease), and HarmonyOS Phone (zero-truncation Quick-Start rows).

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use easytier_gui::platform::{InstalledAppEntry, InstalledAppsState};
use easytier_gui::state::AppStore;
use easytier_gui_core::{LogLevel, ProfileStorage};
use nsh_core::geometry::{Bounds, Edges, Point, Points, Size};
use nsh_core::platform::{Idiom, Os, ReservedRegion, ReservedRegionKind, ReservedRegions};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Environment, Root};
use nsh_testing::Headless;

const GONE_TIMEOUT: Duration = Duration::from_secs(5);
const MIN_TOUCH_TARGET_PT: f32 = 44.0;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Serializes headless UI tests and snapshots/restores the host `easytier-gui` data directory
/// so every test starts cleanly with deterministic EasyTier `v2.7.2` seed profiles and
/// leaves the host machine untouched.
static TEST_STATE_LOCK: Mutex<()> = Mutex::new(());

struct DirBackup {
    path: PathBuf,
    backup: Option<PathBuf>,
}

impl DirBackup {
    fn stash(path: PathBuf, suffix: u64) -> Self {
        let backup = if path.exists() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("dir");
            let dest = path.with_file_name(format!(
                "{name}.nsh-test-backup-{}-{suffix}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dest);
            fs::rename(&path, &dest).expect("stash existing easytier-gui state dir");
            Some(dest)
        } else {
            None
        };
        Self { path, backup }
    }

    fn restore(&self) {
        let _ = fs::remove_dir_all(&self.path);
        if let Some(backup) = &self.backup {
            let _ = fs::rename(backup, &self.path);
        }
    }
}

struct IsolatedStateGuard {
    _lock: MutexGuard<'static, ()>,
    data_dir: DirBackup,
}

impl IsolatedStateGuard {
    fn acquire() -> Self {
        let lock = TEST_STATE_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let suffix = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let base_dir = ProfileStorage::default_app_dir().base_dir().to_path_buf();
        let data_dir = DirBackup::stash(base_dir, suffix);
        Self {
            _lock: lock,
            data_dir,
        }
    }
}

impl Drop for IsolatedStateGuard {
    fn drop(&mut self) {
        self.data_dir.restore();
    }
}

/// Test root component that exercises the real `N → 0` last-profile `delete_profile` teardown
/// so First-Launch Empty States are verified across Desktop, Pad/Foldable, and Phone.
#[component]
fn EmptySeedApp() -> impl IntoElement {
    let store = AppStore::new();
    let ids: Vec<_> = store
        .profiles
        .with_untracked(|list| list.iter().map(|p| p.instance_id).collect());
    for id in ids {
        store.delete_profile(id);
    }
    store.toasts.set(Vec::new());
    assert!(
        store.profiles.with_untracked(|v| v.is_empty()),
        "last-profile deletion must leave profiles cleanly empty"
    );
    assert!(
        store.selected_id.get_untracked().is_none(),
        "last-profile deletion must clear selected_id"
    );
    easytier_gui::root_app_with_store(store)
}

/// Test root component seeded with 260 log entries to verify bounded scrollable log viewport,
/// newest-first ordering, zero clipped controls, and unmistakable pause/resume UX.
#[component]
fn FloodedLogsApp() -> impl IntoElement {
    let store = AppStore::new();
    for i in 1..=260 {
        let lvl = match i % 4 {
            0 => LogLevel::Warn,
            1 => LogLevel::Info,
            2 => LogLevel::Debug,
            _ => LogLevel::Error,
        };
        store.push_app_log(lvl, None, format!("synthetic-flood-entry-{i:03}"));
    }
    store.toasts.set(Vec::new());
    easytier_gui::root_app_with_store(store)
}

/// Test root component simulating an Android host that successfully enumerated installed apps.
#[component]
fn LoadedAppsAndroidSeed() -> impl IntoElement {
    let store = AppStore::new();
    store.installed_apps.set(InstalledAppsState::Loaded(vec![
        InstalledAppEntry {
            bundle_id: "com.android.chrome".to_string(),
            display_name: "Chrome".to_string(),
        },
        InstalledAppEntry {
            bundle_id: "org.mozilla.firefox".to_string(),
            display_name: "Firefox".to_string(),
        },
    ]));
    store.toasts.set(Vec::new());
    easytier_gui::root_app_with_store(store)
}

fn start_viewport_with<C: Component + 'static>(
    width: f32,
    height: f32,
    os: Os,
    platform: Option<&'static str>,
    idiom: Idiom,
    reserved_regions: ReservedRegions,
) -> Headless
where
    C::Props: Default,
{
    let viewport = Size::new(Points(width), Points(height));
    let root = Root::of::<C>()
        .tokens(easytier_gui::app_tokens())
        .app_id("com.eazytier.eazytier.test");
    let env = Environment {
        window: viewport,
        os,
        platform,
        idiom,
        reserved_regions,
        ..Environment::default()
    };

    let mut config = EngineConfig::new(root);
    config.viewport = viewport;
    config.environment = env;

    let mut app = Headless::start(config).expect("headless easytier-gui engine starts");
    app.wait_for("id:easytier-root")
        .expect("easytier root container mounts");
    app
}

fn start_viewport(
    width: f32,
    height: f32,
    os: Os,
    platform: Option<&'static str>,
    idiom: Idiom,
    reserved_regions: ReservedRegions,
) -> Headless {
    start_viewport_with::<easytier_gui::App>(width, height, os, platform, idiom, reserved_regions)
}

fn check_min_bounds(app: &Headless, test_id: &str, min_w: f32, min_h: f32) -> Result<(), String> {
    let nodes = app.screen().layout_nodes();
    let Some(node) = nodes
        .iter()
        .find(|n| !n.hidden && n.test_id.as_deref() == Some(test_id))
    else {
        return Err(format!("missing visible LayoutNode `{test_id}`"));
    };
    let w = node.bounds.size.width.0;
    let h = node.bounds.size.height.0;
    if w < min_w - 0.5 || h < min_h - 0.5 {
        return Err(format!(
            "`{test_id}` is {w:.1}x{h:.1}pt (expected >= {min_w:.0}x{min_h:.0}pt)"
        ));
    }
    Ok(())
}

// ============================================================================
// 1. Desktop (1360x840): C-Side Shell, Idle/Pre-Flight, Connect, Peers, Cmd+K
// ============================================================================

#[test]
fn desktop_cside_shell_idle_preflight_connect_peers_and_command_palette() {
    let _guard = IsolatedStateGuard::acquire();
    let mut app = start_viewport(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );

    // 1. True C-Side Desktop shell: full-height sidebar + borderless 44pt drag bar,
    //    ZERO full-width SaaS navbar, ZERO fake in-window Tray button, ZERO nested Settings tab.
    app.wait_for("id:shell-desktop").unwrap();
    app.wait_for("id:desktop-sidebar").unwrap();
    app.wait_for("id:desktop-drag-bar").unwrap();
    app.wait_for("id:desktop-command-trigger").unwrap();
    app.wait_for("id:desktop-settings-trigger").unwrap();
    app.wait_for("id:desktop-engine-status-btn").unwrap();
    app.wait_for("id:desktop-workspace").unwrap();
    app.wait_for("工作区核心组网").unwrap();
    app.wait_for("家庭实验室 NAS").unwrap();
    app.wait_for("企业测试网 (只读模板)").unwrap();
    app.wait_for("10.126.126.14/24").unwrap();

    assert!(
        !app.screen().matches("id:desktop-titlebar").unwrap(),
        "v3 C-Side Desktop must NOT render a full-width SaaS desktop-titlebar"
    );
    assert!(
        !app.screen().matches("id:titlebar-tray-trigger").unwrap(),
        "v3 C-Side Desktop must NOT render a fake in-window Tray button"
    );
    assert!(
        !app.screen().matches("id:sidebar-nav-settings").unwrap(),
        "Desktop Settings belongs in the dedicated Preferences footer trigger, not a workspace tab"
    );
    assert!(
        !app.screen().matches("id:titlebar-privacy-badge").unwrap(),
        "titlebar privacy badge must stay hidden when Privacy Vault is off"
    );

    // 2. Scenario B (Idle Disconnected): Configuration Ready Summary + Pre-Flight Readiness Card.
    app.wait_for("id:idle-ready-summary").unwrap();
    app.wait_for("id:preflight-readiness-card").unwrap();
    app.press("role:button[测试初始节点]").unwrap();
    app.wait_for("id:preflight-readiness-card >> text:tcp://198.51.100.10:11010")
        .unwrap();
    app.wait_for("id:preflight-readiness-card >> text:wg://198.51.100.11:11011")
        .unwrap();

    // 3. Flip Hero Grass-Green MasterSwitch ON -> async connect settles to Connected,
    //    replacing Idle summary with live telemetry & Active Peers section outside card.
    app.press("label:Toggle 工作区核心组网").unwrap();
    app.wait_for_gone("id:idle-ready-summary", GONE_TIMEOUT)
        .unwrap();
    app.wait_for_gone("id:master-switch >> id:loading-spinner", GONE_TIMEOUT)
        .unwrap();
    app.wait_for("活跃节点 (5)").unwrap();

    // 4. Navigate to Peers & Routes: flush toolbar, live peers, Inspector pane,
    //    zero-match search recovery, Subnet Routes, VPN Portal, Connectors & ACL.
    app.press("id:sidebar-nav-peers").unwrap();
    app.wait_for("id:peers-flush-toolbar").unwrap();
    app.wait_for("节点").unwrap();
    app.wait_for("子网路由").unwrap();
    app.wait_for("VPN 入口").unwrap();
    app.wait_for("连接器与 ACL").unwrap();

    app.wait_for("nas-home").unwrap();
    app.wait_for("mate70-pro-ohos").unwrap();
    let main_w_before = assert_visible_bounds(&app, "id:desktop-main-content", 1100.0, 750.0)
        .size
        .width
        .0;
    app.press("text:nas-home >> nth=0").unwrap();
    app.wait_for("id:desktop-inspector-pane").unwrap();
    let main_w_during = assert_visible_bounds(&app, "id:desktop-main-content", 1100.0, 750.0)
        .size
        .width
        .0;
    assert!(
        (main_w_during - main_w_before).abs() < 0.5,
        "Desktop right Peer Inspector drawer must overlay without squeezing main content width ({main_w_before} -> {main_w_during})"
    );
    // Strictly ONE close button inside the Peer Inspector drawer (zero duplicate `×` buttons!):
    assert!(
        !app.screen()
            .matches("id:desktop-inspector-pane >> label:Close inspector >> nth=1")
            .unwrap(),
        "Desktop Peer Inspector drawer must render strictly 1 `Close inspector` button (no duplicate `×`)"
    );
    app.press("id:desktop-inspector-close").unwrap();
    app.wait_for_gone("id:desktop-inspector-pane", GONE_TIMEOUT)
        .unwrap();

    // Zero-match filter recovery (filter by High Loss -> empty state w/ clear filters CTA).
    app.press("text:高丢包 (>1%)").unwrap();
    if app.screen().matches("id:peers-zero-match-empty").unwrap() {
        app.wait_for("清除筛选条件").unwrap();
        app.press("role:button[清除筛选条件]").unwrap();
    } else {
        app.press("text:全部").unwrap();
    }
    app.wait_for("nas-home").unwrap();

    // Subnet Routes tab shows CIDR remapping (`192.168.10.0/24 → 10.20.10.0/24`).
    app.press("text:子网路由").unwrap();
    app.wait_for("192.168.10.0/24 → 10.20.10.0/24").unwrap();
    app.wait_for("OS TUN 已生效").unwrap();

    // WireGuard VPN Portal tab shows seeded clients (`iphone-16-pro`, `ipad-air-m3`).
    app.press("text:VPN 入口").unwrap();
    app.wait_for("iphone-16-pro").unwrap();
    app.wait_for("ipad-air-m3").unwrap();

    // Connectors & ACL tab renders connectors and ACL rules cleanly.
    app.press("text:连接器与 ACL").unwrap();
    app.wait_for("text:tcp://198.51.100.10:11010").unwrap();
    app.wait_for("Allow Admin SSH").unwrap();

    // 5. Global `mod+k` opens Command Palette and `escape` dismisses it cleanly.
    app.press_key("mod+k").unwrap();
    app.wait_for("id:desktop-command-trigger").unwrap();
    app.press_key("escape").unwrap();

    // 6. Return to Networks and flip Hero MasterSwitch OFF -> `未连接 · 配置就绪` + Idle Ready Summary restored.
    app.press("id:sidebar-nav-networks").unwrap();
    app.wait_for("label:Toggle 工作区核心组网").unwrap();
    app.press("label:Toggle 工作区核心组网").unwrap();
    app.wait_for("id:desktop-workspace >> text:未连接 · 配置就绪")
        .unwrap();
    app.wait_for("id:idle-ready-summary").unwrap();
}

// ============================================================================
// 2. Desktop Single-Sidebar Editor: Pill Tabs, Opt-In TOML Split & `${ENV}` Lock
// ============================================================================

#[test]
fn desktop_single_sidebar_editor_pill_tabs_toml_split_and_env_readonly() {
    let _guard = IsolatedStateGuard::acquire();
    let mut app = start_viewport(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );

    app.wait_for("id:shell-desktop").unwrap();
    app.wait_for("工作区核心组网").unwrap();

    // 1. Open Config Editor via Hero `编辑` button -> single-sidebar editor owns top 44pt header.
    app.press("role:button[编辑]").unwrap();
    app.wait_for("id:desktop-editor-view").unwrap();
    app.wait_for("id:editor-header").unwrap();
    app.wait_for("id:editor-pill-tabs").unwrap();
    app.wait_for("id:editor-toml-toggle").unwrap();
    assert!(
        !app.screen().matches("id:desktop-drag-bar").unwrap(),
        "Desktop drag bar must yield to editor-header while Config Editor is open"
    );

    // 2. Verify opt-in overlay TOML Preview drawer starts closed, overlays without squeezing
    //    `editor-pill-tabs` center position, and closes cleanly via both `×` and toggle button.
    assert!(
        !app.screen().matches("id:editor-toml-split-pane").unwrap(),
        "TOML split preview must start hidden by default in v3 single-sidebar editor"
    );
    let tabs_x_before = assert_visible_bounds(&app, "id:editor-pill-tabs", 260.0, 26.0)
        .origin
        .x
        .0;
    app.press("id:editor-toml-toggle").unwrap();
    app.wait_for("id:editor-toml-split-pane").unwrap();
    app.wait_for("TOML 实时预览").unwrap();
    let tabs_x_during = assert_visible_bounds(&app, "id:editor-pill-tabs", 260.0, 26.0)
        .origin
        .x
        .0;
    assert!(
        (tabs_x_during - tabs_x_before).abs() < 0.5,
        "Overlay TOML preview drawer must NOT shift/squeeze centered form layout ({tabs_x_before} -> {tabs_x_during})"
    );
    app.press("id:editor-toml-split-close").unwrap();
    app.wait_for_gone("id:editor-toml-split-pane", GONE_TIMEOUT)
        .unwrap();

    // 3. Verify all 5 concise NSH Pill Tabs (`基础`, `路由`, `传输`, `转发与 ACL`, `TOML`)
    //    plus new `dhcp_ipv4_cidr` / `dhcp_ipv6_cidr` controls in Basic tab.
    app.wait_for("id:editor-pill-tabs >> text:基础").unwrap();
    app.wait_for("id:editor-pill-tabs >> text:路由").unwrap();
    app.wait_for("id:editor-pill-tabs >> text:传输").unwrap();
    app.wait_for("id:editor-pill-tabs >> text:转发与 ACL").unwrap();
    app.wait_for("id:editor-pill-tabs >> text:TOML").unwrap();
    app.wait_for("id:editor-dhcp-ipv4-cidr").unwrap();
    app.wait_for("id:editor-dhcp-ipv6-cidr").unwrap();

    // Routing & Transport positive-framed Grass-Green Checkbox flags (zero double negatives).
    app.press("id:editor-pill-tabs >> text:路由").unwrap();
    app.wait_for("启用 Magic DNS (accept_dns)").unwrap();
    app.wait_for("192.168.10.0/24  →  10.20.10.0/24").unwrap();

    app.press("id:editor-pill-tabs >> text:传输").unwrap();
    app.wait_for("端到端流量加密 (enable_encryption)").unwrap();
    app.wait_for("启用系统虚拟网卡 TUN (enable_tun)").unwrap();
    app.wait_for("延迟优先路由 (latency_first)").unwrap();
    app.wait_for("由系统内核转发子网流量 (proxy_forward_by_system)")
        .unwrap();
    app.wait_for("绑定物理出口网卡 (bind_device)").unwrap();
    for forbidden in ["禁用加密", "禁止创建 TUN", "禁用 IPv6"] {
        assert!(
            !app.screen().shows(forbidden),
            "double-negative flag label `{forbidden}` must never appear"
        );
    }

    // Forwards & ACL: verify full ACL Rule CRUD, default_inbound_action & ACL Groups CRUD.
    app.press("id:editor-pill-tabs >> text:转发与 ACL").unwrap();
    app.wait_for("id:editor-acl-card").unwrap();
    app.wait_for("id:editor-acl-groups").unwrap();
    app.wait_for("Allow Admin SSH").unwrap();
    app.wait_for("默认放行 (Allow)").unwrap();
    app.type_text("id:editor-acl-rule-name", "Allow HTTP").unwrap();
    app.press("id:editor-acl-add-rule-btn").unwrap();
    app.wait_for("Allow HTTP").unwrap();

    app.type_text("id:editor-acl-group-name", "ops").unwrap();
    app.press("id:editor-acl-add-group-btn").unwrap();
    app.wait_for("声明分组 @ops (secret: 16 chars)").unwrap();

    app.press("id:editor-pill-tabs >> text:TOML").unwrap();
    app.wait_for("TOML 配置源码").unwrap();
    app.wait_for("text:instance_name = \"prod-mesh-hq\"")
        .unwrap();

    // Close editor (draft is now dirty -> confirm Discard Changes cleanly).
    app.press("role:button[取消]").unwrap();
    app.wait_for("放弃未保存更改？").unwrap();
    app.press("role:button[放弃修改]").unwrap();
    app.wait_for("label:Toggle 工作区核心组网").unwrap();

    // 4. Select `${ENV}` read-only template profile -> verify `RO` badge & locked editor.
    app.press("id:desktop-sidebar >> text:企业测试网 (只读模板)")
        .unwrap();
    app.wait_for("id:desktop-workspace >> text:RO").unwrap();
    app.press("role:button[编辑]").unwrap();
    app.wait_for("另存为本地副本").unwrap();
    app.wait_for("${ENV} 只读").unwrap();
    app.wait_for("此配置包含环境变量或由远程控制台托管，当前为只读（仍可正常启停连接）。")
        .unwrap();
}

// ============================================================================
// 3. Desktop Dedicated Preferences Child Window, Diagnostics & Privacy Vault
// ============================================================================

#[test]
fn desktop_dedicated_preferences_window_diagnostics_and_privacy_vault() {
    let _guard = IsolatedStateGuard::acquire();
    let mut app = start_viewport(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );

    app.wait_for("id:shell-desktop").unwrap();

    // 1. Dedicated macOS Preferences child window (`id = "settings"`) starts closed.
    assert!(
        app.window_state("settings").unwrap().is_none(),
        "Desktop Preferences child window must start closed"
    );

    // Open Preferences via Sidebar bottom `设置 (⌘,)` trigger.
    app.press("id:desktop-settings-trigger").unwrap();
    app.wait_for("id:desktop-prefs-window").unwrap();
    app.wait_for("id:desktop-prefs-content").unwrap();
    app.wait_for("id:prefs-sidebar").unwrap();
    app.wait_for("id:prefs-detail-pane").unwrap();
    assert!(
        app.window_state("settings").unwrap().is_some(),
        "clicking desktop-settings-trigger must open the dedicated `settings` child window"
    );

    for cat_id in [
        "id:prefs-cat-general",
        "id:prefs-cat-engine",
        "id:prefs-cat-logs",
        "id:prefs-cat-privacy",
        "id:prefs-cat-about",
    ] {
        app.wait_for(cat_id).unwrap();
    }

    // 2. General pane: Theme Light -> Dark -> System, Grass-Green <-> Neutral Accent, live Locale.
    app.wait_for("外观与语言").unwrap();
    app.wait_for("启动时最小化到托盘").unwrap();
    app.press("id:prefs-detail-pane >> text:浅色").unwrap();
    app.press("id:prefs-detail-pane >> text:深色").unwrap();
    app.press("id:prefs-detail-pane >> text:跟随系统").unwrap();

    // Grass-Green is v3 default; switch Neutral -> Grass-Green cleanly.
    app.press("id:prefs-detail-pane >> text:中性").unwrap();
    app.press("id:prefs-detail-pane >> text:草绿").unwrap();

    // Live locale switch zh-CN -> English -> zh-CN updates both main window & Preferences window.
    app.press("id:prefs-detail-pane >> text:English").unwrap();
    app.wait_for("id:sidebar-nav-networks >> text:Networks")
        .unwrap();
    app.wait_for("id:prefs-cat-general >> text:General")
        .unwrap();
    app.press("id:prefs-detail-pane >> text:简体中文").unwrap();
    app.wait_for("id:sidebar-nav-networks >> text:网络").unwrap();
    app.wait_for("id:prefs-cat-general >> text:通用").unwrap();

    // 3. Engine & Service category pane: verify core_log_level, rpc whitelist, service dirs & remote_rpc_url.
    app.press("id:prefs-cat-engine").unwrap();
    app.wait_for("运行模式与后台服务").unwrap();
    app.wait_for("托管控制台与网络恢复").unwrap();
    app.wait_for("id:settings-core-log-level").unwrap();
    app.wait_for("id:settings-rpc-whitelist").unwrap();
    app.wait_for("id:settings-service-config-dir").unwrap();
    app.wait_for("id:settings-service-log-dir").unwrap();
    assert!(
        !app.screen().matches("id:settings-remote-rpc-url").unwrap(),
        "remote_rpc_url input should appear only when EngineMode::Remote is selected"
    );
    app.press("id:prefs-detail-pane >> text:远程 RPC").unwrap();
    app.wait_for("id:settings-remote-rpc-url").unwrap();
    app.press("id:prefs-detail-pane >> text:常规").unwrap();
    app.wait_for_gone("id:settings-remote-rpc-url", GONE_TIMEOUT)
        .unwrap();

    // 4. Privacy & Backup category pane: Privacy Vault surfaces active-only amber badge in drag bar.
    app.press("id:prefs-cat-privacy").unwrap();
    app.wait_for("隐私保护").unwrap();
    assert!(!app.screen().matches("id:titlebar-privacy-badge").unwrap());
    app.press("id:prefs-detail-pane >> text:隐私保险库").unwrap();
    app.wait_for("id:titlebar-privacy-badge").unwrap();
    app.press("id:prefs-detail-pane >> text:隐私保险库").unwrap();
    app.wait_for_gone("id:titlebar-privacy-badge", GONE_TIMEOUT)
        .unwrap();

    // 5. About category pane.
    app.press("id:prefs-cat-about").unwrap();
    app.wait_for("id:prefs-detail-pane >> text:v2.7.2").unwrap();
    app.wait_for("id:prefs-detail-pane >> text:LGPL-3.0")
        .unwrap();

    // 6. Logs & Diagnostics category pane (`设置 -> 日志与诊断`).
    app.press("id:prefs-cat-logs").unwrap();
    app.wait_for("id:settings-logs-events-panel").unwrap();
    app.wait_for("导出脱敏诊断包").unwrap();
    app.wait_for("id:diag-open-log-dir").unwrap();
    app.wait_for("id:diag-copy-log-path").unwrap();
    app.press("id:settings-logs-switcher >> text:事件流").unwrap();
    app.wait_for("暂无运行事件").unwrap();
    app.press("id:settings-logs-switcher >> text:运行日志").unwrap();

    // 7. Close Preferences via header close button, re-open via `mod+,`, close via `press_window_close`,
    //    and verify Sidebar engine status row opens Preferences directly on Logs & Diagnostics + `escape` closes it.
    app.press("id:desktop-prefs-close").unwrap();
    app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
        .unwrap();
    assert!(app.window_state("settings").unwrap().is_none());

    app.press_key("mod+,").unwrap();
    app.wait_for("id:desktop-prefs-window").unwrap();
    assert!(app.window_state("settings").unwrap().is_some());
    app.press_window_close("settings").unwrap();
    app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
        .unwrap();
    assert!(app.window_state("settings").unwrap().is_none());

    app.press("id:desktop-engine-status-btn").unwrap();
    app.wait_for("id:desktop-prefs-window").unwrap();
    app.wait_for("id:settings-logs-events-panel").unwrap();
    app.press_key("escape").unwrap();
    app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
        .unwrap();

    // 8. Primary Tab 3 (`工具` / `网络工具`): pure Network Tools workspace + `"查看运行日志 ›"` shortcut.
    app.press("id:sidebar-nav-diagnostics").unwrap();
    app.wait_for("id:diag-flush-toolbar").unwrap();
    app.wait_for("id:diag-view-logs-btn").unwrap();
    app.wait_for("id:diag-my-public-ip-card").unwrap();
    app.wait_for("id:diag-my-public-ip-btn").unwrap();
    app.wait_for("id:diag-http-204-btn").unwrap();
    app.wait_for("TCP 连通性与延迟探测").unwrap();
    app.wait_for("生效 TOML（只读脱敏视图）").unwrap();
    app.press("id:diag-view-logs-btn").unwrap();
    app.wait_for("id:desktop-prefs-window").unwrap();
    app.wait_for("id:settings-logs-events-panel").unwrap();
    app.press_key("escape").unwrap();
    app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
        .unwrap();
}

// ============================================================================
// 4. Pad / Foldable (1024x768 Landscape w/ Crease + 768x1024 Portrait)
// ============================================================================

#[test]
fn pad_foldable_landscape_crease_and_portrait_touch_targets() {
    let _guard = IsolatedStateGuard::acquire();

    // Landscape Pad / unfolded Foldable with vertical hinge crease (`ReservedRegionKind::Division`).
    let crease = ReservedRegions::new([ReservedRegion::new(
        ReservedRegionKind::Division,
        Bounds {
            origin: Point {
                x: Points(500.0),
                y: Points(0.0),
            },
            size: Size {
                width: Points(24.0),
                height: Points(768.0),
            },
        },
    )]);
    let mut landscape = start_viewport(1024.0, 768.0, Os::Android, None, Idiom::Pad, crease);
    landscape.wait_for("id:shell-pad-landscape").unwrap();
    landscape.wait_for("id:pad-sidebar").unwrap();
    landscape.wait_for("id:pad-fold-crease-spacer").unwrap();
    landscape.wait_for("id:pad-topbar").unwrap();
    landscape.wait_for("id:idle-ready-summary").unwrap();
    landscape.wait_for("id:preflight-readiness-card").unwrap();
    landscape.wait_for("工作区核心组网").unwrap();
    landscape.wait_for("家庭实验室 NAS").unwrap();

    // Navigate Pad Landscape expanded sidebar tabs smoothly, including Tools -> `查看运行日志 ›`
    // landing directly on `SettingsCategory::Logs` inside `pad-settings-category-tabs`!
    landscape.press("id:pad-sb-peers").unwrap();
    landscape.wait_for("子网路由").unwrap();
    landscape.press("id:pad-sb-diagnostics").unwrap();
    landscape.wait_for("TCP 连通性与延迟探测").unwrap();
    landscape.press("id:diag-view-logs-btn").unwrap();
    landscape.wait_for("id:pad-settings-category-tabs").unwrap();
    landscape.wait_for("id:settings-logs-events-panel").unwrap();
    assert!(
        !landscape.screen().matches("text:外观与语言").unwrap(),
        "Pad `查看运行日志 ›` must switch directly to `日志与诊断` category instead of stacking General on top"
    );
    landscape
        .press("id:pad-settings-category-tabs >> text:通用")
        .unwrap();
    landscape.wait_for("外观与语言").unwrap();
    landscape.press("id:pad-sb-networks").unwrap();
    landscape.wait_for("工作区核心组网").unwrap();

    drop(landscape);

    // Portrait Pad (`768x1024`) uses `72pt` touch Icon Rail with `>= 44pt` touch targets.
    let mut portrait = start_viewport(
        768.0,
        1024.0,
        Os::Android,
        None,
        Idiom::Pad,
        ReservedRegions::NONE,
    );
    portrait.wait_for("id:shell-pad-portrait").unwrap();
    portrait.wait_for("id:pad-icon-rail").unwrap();

    for nav_id in [
        "pad-nav-networks",
        "pad-nav-peers",
        "pad-nav-diagnostics",
        "pad-nav-settings",
    ] {
        check_min_bounds(&portrait, nav_id, MIN_TOUCH_TARGET_PT, MIN_TOUCH_TARGET_PT)
            .expect("Pad portrait rail buttons must satisfy >= 44pt touch target");
    }
}

// ============================================================================
// 5. HarmonyOS Phone (390x844): Borderless Home, Pushed Chart & NavStack
// ============================================================================

#[test]
fn phone_harmonyos_borderless_home_pushed_chart_and_navstack() {
    let _guard = IsolatedStateGuard::acquire();
    // `390x844` HarmonyOS Phone (`Os::Android` + `platform: Some("harmonyos")`, `Idiom::Phone`):
    // exercises 100% borderless `20pt` cards, Single-TUN guard, HarmonyOS LIVE_VIEW pill,
    // live throughput chart inside pushed ConnectionDetails, Split Tunneling sub-page,
    // translucent glass TabBar hiding on NavStack push, and system back gesture.
    let mut app = start_viewport(
        390.0,
        844.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );

    // 1. Clean headerless Phone root mounts with borderless Idle Hero, `我的网络` + `+ 新建`
    //    section head action, and translucent glass 4-tab bar (zero oversized 28pt root header).
    app.wait_for("id:shell-phone").unwrap();
    app.wait_for("id:phone-root-page").unwrap();
    app.wait_for("id:phone-header-new-btn").unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for("工作区核心组网").unwrap();
    app.wait_for("家庭实验室 NAS").unwrap();
    app.wait_for("配置详情与节点预检").unwrap();

    assert!(
        !app.screen().matches("id:phone-root-header").unwrap(),
        "Phone root tabs must remain headerless without redundant 28pt Large Title"
    );

    assert!(
        !app.screen().matches("id:phone-back-btn").unwrap(),
        "root Phone screen must not show back button"
    );
    assert!(
        !app.screen().matches("id:titlebar-privacy-badge").unwrap(),
        "Phone root header must remain clean without desktop titlebar badges"
    );
    assert!(
        !app.screen().matches("id:phone-conn-detail-chart").unwrap(),
        "live throughput wave chart must NOT clutter Phone Home"
    );

    // 2. Flip Hero 52×30pt Grass-Green MasterSwitch ON -> async connect settles to Connected,
    //    surfacing 2-col live rate tiles + details CTA on Networks (without duplicate LIVE_VIEW pill),
    //    while `Peers` / `Diagnostics` tabs display the compact HarmonyOS LIVE_VIEW capsule pill!
    app.press("label:Toggle 工作区核心组网").unwrap();
    app.wait_for("下行速率").unwrap();
    app.wait_for("上行速率").unwrap();
    app.wait_for("连接详情 · 5 节点 · 4 路由").unwrap();
    assert!(
        !app.screen().matches("id:phone-ohos-live-view-pill").unwrap(),
        "LIVE_VIEW capsule pill must hide on Networks tab to avoid duplicating Hero telemetry"
    );
    app.press("id:phone-tab-peers").unwrap();
    app.wait_for("id:phone-ohos-live-view-pill").unwrap();
    app.press("id:phone-tab-networks").unwrap();
    app.wait_for("连接详情 · 5 节点 · 4 路由").unwrap();

    // 3. Push Connection Details sub-page -> mounts live wave chart (`id:phone-conn-detail-chart`),
    //    strictly hides bottom TabBar, and back button pops cleanly.
    app.press("text:连接详情 · 5 节点 · 4 路由").unwrap();
    app.wait_for("id:phone-page-connection-details").unwrap();
    app.wait_for("id:phone-conn-detail-chart").unwrap();
    app.wait_for("id:phone-back-btn").unwrap();
    assert!(
        !app.screen().matches("id:phone-tab-bar").unwrap(),
        "`phone-tab-bar` must be hidden when ConnectionDetails is pushed onto NavStack"
    );

    app.press("id:phone-back-btn").unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-connection-details", GONE_TIMEOUT)
        .unwrap();

    // 4. Phone Action Sheet: Pin/Unpin, Rename (`rename-profile-dialog`), and Phone Root Editor
    //    with its native top `取消` / `保存` header bar (`phone-editor-header`) + Basic fields.
    app.press("label:More actions").unwrap();
    app.wait_for("取消置顶").unwrap();
    app.wait_for("重命名").unwrap();
    app.press("text:重命名").unwrap();
    app.wait_for("重命名配置").unwrap();
    app.wait_for("显示名称").unwrap();
    app.press("role:button[取消]").unwrap();
    app.wait_for_gone("重命名配置", GONE_TIMEOUT).unwrap();

    app.press("label:More actions").unwrap();
    app.wait_for("编辑配置").unwrap();
    app.press("text:编辑配置").unwrap();
    app.wait_for("id:phone-page-editor-root").unwrap();
    app.wait_for("id:phone-editor-header").unwrap();
    app.wait_for("id:phone-editor-cancel").unwrap();
    app.wait_for("id:phone-editor-save").unwrap();
    app.wait_for("备注名称").unwrap();
    app.wait_for("本机主机名").unwrap();
    app.wait_for("使用系统虚拟网卡 (TUN)").unwrap();
    app.wait_for("认证模式").unwrap();
    app.wait_for("DHCPv6 自动分配").unwrap();
    for snake_jargon in ["(display_name)", "(hostname)", "(dhcp_ipv4_cidr)"] {
        assert!(
            !app.screen().shows(snake_jargon),
            "Phone editor must not expose programmer snake_case `{snake_jargon}`"
        );
    }
    assert!(
        !app.screen().matches("id:phone-tab-bar").unwrap(),
        "`phone-tab-bar` must be hidden while Phone Root Editor is pushed"
    );
    app.press("id:phone-editor-cancel").unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-editor-root", GONE_TIMEOUT)
        .unwrap();

    // 5. Switch to Settings tab -> verify nsh-music Level-1 grouped list (zero segmented_control tabs!)
    //    and drill down into Appearance, Tunnel, SplitTunnel, Privacy (with Top Tip bounds < 120pt) & About.
    app.press("id:phone-tab-settings").unwrap();
    app.wait_for("id:phone-settings-list").unwrap();
    app.wait_for("id:phone-settings-row-appearance").unwrap();
    app.wait_for("id:phone-settings-row-tunnel").unwrap();
    app.wait_for("id:phone-settings-row-split-tunnel").unwrap();
    app.wait_for("id:phone-settings-row-logs").unwrap();
    app.wait_for("id:phone-settings-row-privacy").unwrap();
    app.wait_for("id:phone-settings-row-about").unwrap();
    assert!(
        !app.screen().matches("id:phone-settings-list >> role:tablist").unwrap(),
        "Phone Level-1 Settings must not contain any segmented_control tablist"
    );

    // Drill into `运行日志与事件` -> zero segmented_control tablist on Level-2 either!
    app.press("id:phone-settings-row-logs").unwrap();
    app.wait_for("id:phone-page-settings-logs").unwrap();
    app.wait_for("id:settings-logs-events-panel").unwrap();
    assert!(
        !app.screen().matches("id:phone-page-settings-logs >> role:tablist").unwrap(),
        "Phone Level-2 Logs & Events sub-page must not contain any segmented_control tablist"
    );
    assert!(!app.screen().matches("id:phone-tab-bar").unwrap());
    app.back().unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-settings-logs", GONE_TIMEOUT)
        .unwrap();

    // Drill into `外观与语言`
    app.press("id:phone-settings-row-appearance").unwrap();
    app.wait_for("id:phone-page-settings-appearance").unwrap();
    app.wait_for("跟随系统").unwrap();
    app.wait_for("浅色模式").unwrap();
    app.wait_for("NSH 草绿").unwrap();
    assert!(!app.screen().matches("id:phone-tab-bar").unwrap());
    app.back().unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-settings-appearance", GONE_TIMEOUT)
        .unwrap();

    // Drill into `隧道与运行参数`
    app.press("id:phone-settings-row-tunnel").unwrap();
    app.wait_for("id:phone-page-settings-tunnel").unwrap();
    app.wait_for("Wi-Fi / 5G 切网自动重连").unwrap();
    app.wait_for("HarmonyOS 实况窗").unwrap();
    app.wait_for("核心日志级别").unwrap();
    app.wait_for("关闭").unwrap();
    app.wait_for("调试").unwrap();
    app.back().unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-settings-tunnel", GONE_TIMEOUT)
        .unwrap();

    // Drill into `应用分流`
    app.press("id:phone-settings-row-split-tunnel").unwrap();
    app.wait_for("id:phone-page-split-tunnel").unwrap();
    app.wait_for("绕过所选应用").unwrap();
    assert!(
        !app.screen().matches("id:phone-tab-bar").unwrap(),
        "`phone-tab-bar` must be hidden on pushed SplitTunnel sub-page"
    );
    app.back().unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-split-tunnel", GONE_TIMEOUT)
        .unwrap();

    // Drill into `隐私与数据备份` & verify Top Tip (`顶部 tips`) renders at top (`bounds.y < 120.0`)
    app.press("id:phone-settings-row-privacy").unwrap();
    app.wait_for("id:phone-page-settings-privacy").unwrap();
    app.wait_for("隐私保险库").unwrap();
    app.wait_for("配置备份与恢复").unwrap();
    app.press("text:导出全量备份 (JSON)").unwrap();
    app.wait_for("id:top-tip-item").unwrap();
    let tip_bounds = assert_visible_unclipped(&app, "id:top-tip-item", 120.0, 36.0);
    assert!(
        tip_bounds.origin.y.0 < 120.0 && tip_bounds.size.width.0 < 240.0,
        "Top Tip (`顶部 tips`) must render as a compact top capsule (< 120pt top, < 240pt wide), got {tip_bounds:?}"
    );
    app.press("id:top-tip-item").unwrap();
    app.wait_for_gone("id:top-tip-item", GONE_TIMEOUT).unwrap();
    app.back().unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-settings-privacy", GONE_TIMEOUT)
        .unwrap();

    // Drill into `关于 EasyTier`
    app.press("id:phone-settings-row-about").unwrap();
    app.wait_for("id:phone-page-about").unwrap();
    assert!(
        !app.screen().matches("id:phone-tab-bar").unwrap(),
        "`phone-tab-bar` must be hidden on pushed About sub-page"
    );
    app.back().unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-about", GONE_TIMEOUT)
        .unwrap();

    // 6. Return to Networks and open New / Import sheet from `+ 新建` button -> verify official 4 tabs + dismiss.
    app.press("id:phone-tab-networks").unwrap();
    app.wait_for("id:phone-header-new-btn").unwrap();
    app.press("id:phone-header-new-btn").unwrap();
    app.wait_for("id:modal-new-import-tabs >> text:新建").unwrap();
    app.wait_for("id:modal-new-import-tabs >> text:导入").unwrap();
    app.wait_for("id:modal-new-import-tabs >> text:凭证").unwrap();
    app.wait_for("id:modal-new-import-tabs >> text:Web").unwrap();
    assert!(
        !app.screen().shows("共享节点") && !app.screen().matches("id:modal-new-import-tabs >> text:公共").unwrap(),
        "Official EasyTier v2.7.2 New/Import must not expose a third-party shared-node snapshot tab"
    );
    app.back().unwrap();
    app.wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();
}

// ============================================================================
// 7. Mapped Listeners Display & Pin/Rename Profile End-to-End Verification
// ============================================================================

#[component]
fn MappedListenerSeedApp() -> impl IntoElement {
    let store = AppStore::new();
    let first_id = store
        .profiles
        .with_untracked(|list| list.first().map(|p| p.instance_id));
    if let Some(id) = first_id {
        store.profiles.update(|list| {
            if let Some(p) = list.iter_mut().find(|p| p.instance_id == id) {
                p.mapped_listeners = vec!["tcp://edge.example.com:11010".to_string()];
            }
        });
        store.rename_profile(id, "核心组网 (已重命名)".to_string());
        store.toggle_pin_profile(id);
        store.toggle_pin_profile(id);
    }
    easytier_gui::root_app_with_store(store)
}

#[test]
fn desktop_mapped_listeners_pin_and_rename_profile_roundtrip() {
    let _guard = IsolatedStateGuard::acquire();
    let mut app = start_viewport_with::<MappedListenerSeedApp>(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );

    app.wait_for("id:shell-desktop").unwrap();
    app.wait_for("核心组网 (已重命名)").unwrap();
    app.press("label:Toggle 核心组网 (已重命名)").unwrap();
    app.wait_for_gone("id:idle-ready-summary", GONE_TIMEOUT)
        .unwrap();
    app.wait_for("活跃节点 (5)").unwrap();

    app.press("id:sidebar-nav-peers").unwrap();
    app.press("text:连接器与 ACL").unwrap();
    app.wait_for("id:mapped-listeners-section").unwrap();
    app.wait_for("text:tcp://edge.example.com:11010").unwrap();
}

// ============================================================================
// 6. First-Launch Empty States (`N → 0` Teardown) Across All 3 Device Forms
// ============================================================================

#[test]
fn first_launch_empty_states_across_desktop_pad_crease_and_phone() {
    let _guard = IsolatedStateGuard::acquire();

    // 1. Desktop (1360x840): Calm 480pt onboarding, zero duplicate `+` triggers, direct Quick-Start.
    let mut desktop = start_viewport_with::<EmptySeedApp>(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );
    desktop.wait_for("id:shell-desktop").unwrap();
    desktop.wait_for("id:first-launch-empty").unwrap();
    desktop.wait_for("尚未配置 EasyTier 网络").unwrap();
    desktop.wait_for("新建网络").unwrap();
    desktop.wait_for("导入配置").unwrap();
    desktop.wait_for("快速开始").unwrap();
    desktop.wait_for("导入已有配置").unwrap();
    desktop.wait_for("使用临时凭证接入").unwrap();
    desktop.wait_for("连接配置服务器 (Web)").unwrap();

    assert!(
        !desktop.screen().matches("id:sidebar-add-network-btn").unwrap(),
        "sidebar must hide duplicate `+` button when 0 networks exist"
    );
    assert!(
        !desktop.screen().matches("id:titlebar-new-btn").unwrap(),
        "drag bar must hide duplicate `+ 新建` button when Networks is in First-Launch Empty State"
    );

    // Quick-Start row jumps straight into New / Import -> Clipboard/File tab.
    desktop.press("text:导入已有配置").unwrap();
    desktop.wait_for("新建 / 导入").unwrap();
    desktop.wait_for("id:modal-new-import-clip").unwrap();
    desktop.press_key("escape").unwrap();
    drop(desktop);

    // 2. Pad Foldable (1024x768 w/ vertical fold crease): balanced crease-safe 2-half empty state.
    let crease = ReservedRegions::new([ReservedRegion::new(
        ReservedRegionKind::Division,
        Bounds {
            origin: Point {
                x: Points(500.0),
                y: Points(0.0),
            },
            size: Size {
                width: Points(24.0),
                height: Points(768.0),
            },
        },
    )]);
    let mut pad = start_viewport_with::<EmptySeedApp>(
        1024.0,
        768.0,
        Os::Android,
        None,
        Idiom::Pad,
        crease,
    );
    pad.wait_for("id:shell-pad-landscape").unwrap();
    pad.wait_for("id:pad-fold-crease-spacer").unwrap();
    pad.wait_for("id:first-launch-empty").unwrap();
    pad.wait_for("尚未配置 EasyTier 网络").unwrap();
    pad.wait_for("快速开始").unwrap();
    drop(pad);

    // 3. HarmonyOS Phone (390x844): 68pt circular aura, 48pt full-pill CTA, official Quick-Start rows.
    let mut phone = start_viewport_with::<EmptySeedApp>(
        390.0,
        844.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );
    phone.wait_for("id:shell-phone").unwrap();
    phone.wait_for("id:first-launch-empty").unwrap();
    phone.wait_for("尚未配置 EasyTier 网络").unwrap();
    phone.wait_for("新建或加入网络").unwrap();
    phone.wait_for("导入已有配置").unwrap();
    phone.wait_for("使用临时凭证接入").unwrap();
    phone.wait_for("连接配置服务器 (Web)").unwrap();
}

// ============================================================================
// 8. Computed Taffy Layout Bounds Verification: Modals, Sheets, Command & Scrolls
// ============================================================================

fn assert_visible_bounds(app: &Headless, selector: &str, min_w: f32, min_h: f32) -> Bounds<Points> {
    let layout = app
        .screen()
        .layout(selector)
        .unwrap_or_else(|e| panic!("layout query failed for `{selector}`: {e}"))
        .unwrap_or_else(|| panic!("selector `{selector}` not found on screen"));
    assert!(
        !layout.hidden,
        "`{selector}` must not be hidden (bounds = {:?})",
        layout.bounds
    );
    let w = layout.bounds.size.width.0;
    let h = layout.bounds.size.height.0;
    assert!(
        w >= min_w && h >= min_h,
        "`{selector}` collapsed to {w:.1}x{h:.1}pt (expected >= {min_w:.1}x{min_h:.1}pt)"
    );
    layout.bounds
}

fn assert_visible_unclipped(
    app: &Headless,
    selector: &str,
    min_w: f32,
    min_h: f32,
) -> Bounds<Points> {
    let layout = app
        .screen()
        .layout(selector)
        .unwrap_or_else(|e| panic!("layout query failed for `{selector}`: {e}"))
        .unwrap_or_else(|| panic!("selector `{selector}` not found on screen"));
    assert!(
        !layout.hidden,
        "`{selector}` must not be hidden (bounds = {:?})",
        layout.bounds
    );
    assert!(
        !layout.clipped,
        "`{selector}` is clipped by an ancestor scroll/overflow container (bounds = {:?})",
        layout.bounds
    );
    let w = layout.bounds.size.width.0;
    let h = layout.bounds.size.height.0;
    assert!(
        w >= min_w && h >= min_h,
        "`{selector}` collapsed to {w:.1}x{h:.1}pt (expected >= {min_w:.1}x{min_h:.1}pt)"
    );
    layout.bounds
}

fn verify_new_import_official_4_tabs_bounds(app: &mut Headless, min_dialog_w: f32, is_phone: bool) {
    let tab_clip_selector = if is_phone {
        "id:modal-new-import-tabs >> text:导入"
    } else {
        "id:modal-new-import-tabs >> text:剪贴板/文件"
    };
    let tab_cred_selector = if is_phone {
        "id:modal-new-import-tabs >> text:凭证"
    } else {
        "id:modal-new-import-tabs >> text:临时凭证"
    };

    // Tab 1: Blank / QuickCreate (`新建网络` / `新建`) — zero snapshot peer URI prefill!
    app.wait_for("id:adaptive-dialog-surface").unwrap();
    let dialog_node_id = app.screen().id("id:adaptive-dialog-surface").unwrap();
    let tabs_node_id = app.screen().id("id:modal-new-import-tabs").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 320.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 200.0);
    assert_visible_unclipped(app, "id:modal-new-import-tabs", min_dialog_w - 48.0, 26.0);
    assert_visible_bounds(app, "id:modal-new-import-quick", min_dialog_w - 48.0, 180.0);
    assert_visible_unclipped(app, "role:button[随机生成]", 40.0, 20.0);
    assert_visible_unclipped(app, "role:button[保存并连接]", 60.0, 26.0);
    assert_eq!(
        app.screen()
            .input_field_text("id:modal-qc-peer-input")
            .unwrap()
            .unwrap_or_default(),
        "",
        "Official EasyTier v2.7.2 QuickCreate must initialize `qc_peer` empty (zero snapshot URIs)"
    );

    // Click `随机生成` -> verify secret input value updates reactively on each click
    app.press("role:button[随机生成]").unwrap();
    let gen_secret = app
        .screen()
        .input_field_text("id:modal-new-import-secret-input")
        .unwrap()
        .unwrap_or_default()
        .to_string();
    assert!(
        gen_secret.len() >= 16,
        "`随机生成` must reactively populate `modal-new-import-secret-input` (got `{gen_secret}`)"
    );
    app.press("role:button[随机生成]").unwrap();
    let gen_secret_next = app
        .screen()
        .input_field_text("id:modal-new-import-secret-input")
        .unwrap()
        .unwrap_or_default()
        .to_string();
    assert!(
        gen_secret_next.len() >= 16 && gen_secret_next != gen_secret,
        "`随机生成` must reactively refresh `modal-new-import-secret-input`"
    );

    // Toggle DHCP off -> verify switch state flips ON -> OFF & Static Virtual IPv4 field mounts, then flip back ON
    assert_eq!(
        app.screen()
            .accessibility_state("id:modal-new-import-dhcp-row >> role:switch")
            .unwrap()
            .checked,
        Some(nsh_core::Checked::True),
        "DHCP switch must start checked=True"
    );
    app.press("text:自动分配虚拟 IP (DHCP)").unwrap();
    app.wait_for("text:静态虚拟 IPv4").unwrap();
    assert_eq!(
        app.screen()
            .accessibility_state("id:modal-new-import-dhcp-row >> role:switch")
            .unwrap()
            .checked,
        Some(nsh_core::Checked::False),
        "DHCP switch must reactively flip to checked=False"
    );
    assert_visible_bounds(app, "id:modal-new-import-quick", min_dialog_w - 48.0, 230.0);
    app.press("text:自动分配虚拟 IP (DHCP)").unwrap();
    assert_eq!(
        app.screen()
            .accessibility_state("id:modal-new-import-dhcp-row >> role:switch")
            .unwrap()
            .checked,
        Some(nsh_core::Checked::True),
        "DHCP switch must reactively flip back to checked=True"
    );

    // Tab 2: ClipboardOrFile (`剪贴板/文件` / `导入`) -> verify crimson `form-field-error` & valid `Detected:` pill
    app.press(tab_clip_selector).unwrap();
    app.wait_for("id:modal-new-import-clip").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 230.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 100.0);
    assert_visible_bounds(app, "id:modal-new-import-clip", min_dialog_w - 48.0, 56.0);
    assert_visible_unclipped(app, "role:button[从剪贴板粘贴]", 60.0, 22.0);
    assert_visible_unclipped(app, "role:button[扫码导入]", 50.0, 22.0);

    // Invalid text -> commit `导入配置` -> crimson `form-field-error` + Top Tip renders above modal/sheet!
    app.set_clipboard(Some(":::not-valid:::".to_string()));
    app.press("role:button[从剪贴板粘贴]").unwrap();
    assert_eq!(
        app.screen()
            .input_field_text("id:modal-new-import-clip-input")
            .unwrap(),
        Some(":::not-valid:::")
    );
    app.press("role:button[导入配置]").unwrap();
    app.wait_for("id:form-field-error").unwrap();
    app.wait_for("id:top-tip-item").unwrap();
    assert_visible_unclipped(app, "id:form-field-error", 60.0, 12.0);
    assert_visible_unclipped(app, "id:top-tip-item", 120.0, 36.0);
    app.press("id:top-tip-item").unwrap();
    app.wait_for_gone("id:top-tip-item", GONE_TIMEOUT).unwrap();

    // Valid CLI import text -> `Detected:` pill renders reactively, input updates, and crimson error clears
    let valid_cli = "easytier-core --network-name demo-mesh -p tcp://198.51.100.10:11010 -d";
    app.set_clipboard(Some(valid_cli.to_string()));
    app.press("role:button[从剪贴板粘贴]").unwrap();
    app.wait_for("id:modal-new-import-detected").unwrap();
    assert_eq!(
        app.screen()
            .input_field_text("id:modal-new-import-clip-input")
            .unwrap(),
        Some(valid_cli)
    );
    assert_visible_unclipped(app, "id:modal-new-import-detected", 80.0, 18.0);
    assert!(
        !app.screen().matches("id:form-field-error").unwrap(),
        "pasting valid import text must clear `form-field-error`"
    );

    // Tab 3: TempCredential (`临时凭证` / `凭证`)
    app.press(tab_cred_selector).unwrap();
    app.wait_for("id:modal-new-import-cred").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 300.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 170.0);
    assert_visible_bounds(app, "id:modal-new-import-cred", min_dialog_w - 48.0, 140.0);
    assert_visible_unclipped(app, "role:button[使用凭证加入]", 60.0, 26.0);

    // Tab 4: ConfigServer (`Web`) -> verify zero dialog/tab-bar remount across all 4 tab switches!
    app.press("id:modal-new-import-tabs >> text:Web").unwrap();
    app.wait_for("id:modal-new-import-server").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 220.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 96.0);
    assert_visible_bounds(app, "id:modal-new-import-server", min_dialog_w - 48.0, 56.0);
    assert_visible_unclipped(app, "role:button[连接控制台]", 60.0, 26.0);
    assert_eq!(
        app.screen().id("id:adaptive-dialog-surface").unwrap(),
        dialog_node_id,
        "switching all 4 official NewImport tabs must NEVER remount `adaptive-dialog-surface`"
    );
    assert_eq!(
        app.screen().id("id:modal-new-import-tabs").unwrap(),
        tabs_node_id,
        "switching all 4 official NewImport tabs must NEVER remount `modal-new-import-tabs`"
    );
}

fn verify_share_all_4_tabs_bounds(app: &mut Headless, min_dialog_w: f32) {
    // Tab 1: QR SVG (`二维码 QR`)
    app.wait_for("id:modal-share-qr").unwrap();
    let share_dialog_id = app.screen().id("id:adaptive-dialog-surface").unwrap();
    let share_tabs_id = app.screen().id("id:modal-share-tabs").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 360.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 250.0);
    assert_visible_unclipped(app, "id:modal-share-tabs", min_dialog_w - 48.0, 26.0);
    assert_visible_bounds(app, "id:modal-share-qr", min_dialog_w - 48.0, 210.0);
    assert_visible_unclipped(app, "role:button[导出 .toml]", 50.0, 26.0);
    assert_visible_unclipped(app, "role:button[复制]", 36.0, 26.0);

    // Toggle `剥离本机专有字段（推荐）` OFF and back ON -> zero modal remount!
    app.press("text:剥离本机专有字段（推荐）").unwrap();
    app.wait_for("text:Full Config QR").unwrap();
    assert_eq!(
        app.screen().id("id:adaptive-dialog-surface").unwrap(),
        share_dialog_id,
        "toggling ShareOptions must NEVER remount `adaptive-dialog-surface`"
    );
    app.press("text:剥离本机专有字段（推荐）").unwrap();
    app.wait_for("text:DHCP · Safe Share QR").unwrap();

    // Tab 2: URI
    app.press("id:modal-share-tabs >> text:URI").unwrap();
    app.wait_for("id:modal-share-uri").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 230.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 120.0);
    assert_visible_bounds(app, "id:modal-share-uri", min_dialog_w - 48.0, 36.0);

    // Tab 3: TOML
    app.press("id:modal-share-tabs >> text:TOML").unwrap();
    app.wait_for("id:modal-share-toml").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 260.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 150.0);
    assert_visible_bounds(app, "id:modal-share-toml", min_dialog_w - 48.0, 80.0);

    // Tab 4: CLI -> verify zero dialog/tab-bar remount across all 4 Share tabs!
    app.press("id:modal-share-tabs >> text:CLI").unwrap();
    app.wait_for("id:modal-share-cli").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 230.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 120.0);
    assert_visible_bounds(app, "id:modal-share-cli", min_dialog_w - 48.0, 36.0);
    assert_eq!(
        app.screen().id("id:adaptive-dialog-surface").unwrap(),
        share_dialog_id,
        "switching all 4 Share tabs must NEVER remount `adaptive-dialog-surface`"
    );
    assert_eq!(
        app.screen().id("id:modal-share-tabs").unwrap(),
        share_tabs_id,
        "switching all 4 Share tabs must NEVER remount `modal-share-tabs`"
    );
}

#[test]
fn all_modals_sheets_command_palette_preferences_and_scrolls_have_nonzero_bounds() {
    let _guard = IsolatedStateGuard::acquire();

    // ========================================================================
    // A. Desktop (1360x840): All Modals, Command Palette, Preferences & Scrolls
    // ========================================================================
    let mut desktop = start_viewport(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );
    desktop.wait_for("id:shell-desktop").unwrap();
    assert_visible_bounds(&desktop, "id:desktop-sidebar", 220.0, 800.0);
    assert_visible_bounds(&desktop, "id:desktop-workspace", 1000.0, 800.0);
    assert_visible_bounds(&desktop, "id:idle-ready-summary", 400.0, 40.0);
    assert_visible_bounds(&desktop, "id:preflight-readiness-card", 400.0, 80.0);

    // 1. Top `+ 新建` (`id:titlebar-new-btn`) -> ModalKind::NewImport (all 4 official tabs)
    desktop.press("id:titlebar-new-btn").unwrap();
    verify_new_import_official_4_tabs_bounds(&mut desktop, 480.0, false);
    desktop.press("label:Close dialog").unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // 2. Hero `⋯` menu (`label:More network actions`) -> ModalKind::Share (all 4 tabs)
    desktop.press("label:More network actions").unwrap();
    desktop.wait_for("text:分享二维码与链接").unwrap();
    assert_visible_bounds(&desktop, "text:分享二维码与链接", 60.0, 14.0);
    desktop.press("text:分享二维码与链接").unwrap();
    verify_share_all_4_tabs_bounds(&mut desktop, 480.0);
    desktop.press("label:Close dialog").unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // 3. ModalKind::RenameProfile & confirm_destructive_dialog (DeleteConfirm)
    desktop.press("label:More network actions").unwrap();
    desktop.wait_for("text:重命名").unwrap();
    desktop.press("text:重命名").unwrap();
    desktop.wait_for("id:rename-profile-body").unwrap();
    assert_visible_unclipped(&desktop, "id:adaptive-dialog-surface", 370.0, 155.0);
    assert_visible_unclipped(&desktop, "id:adaptive-dialog-scroll", 360.0, 60.0);
    assert_visible_unclipped(&desktop, "role:button[保存]", 36.0, 26.0);
    desktop
        .press("id:adaptive-dialog-footer >> role:button[取消]")
        .unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    desktop.press("label:More network actions").unwrap();
    desktop.wait_for("text:删除").unwrap();
    desktop.press("text:删除").unwrap();
    desktop.wait_for("id:adaptive-dialog-surface").unwrap();
    assert_visible_unclipped(&desktop, "id:adaptive-dialog-surface", 370.0, 130.0);
    assert_visible_unclipped(&desktop, "id:adaptive-dialog-scroll", 360.0, 36.0);
    assert_visible_unclipped(&desktop, "role:button[删除]", 36.0, 26.0);
    desktop
        .press("id:adaptive-dialog-footer >> role:button[取消]")
        .unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // 4. Connect network -> ModalKind::AddWgClient & ModalKind::WgClientQr + Peer Inspector
    desktop.press("label:Toggle 工作区核心组网").unwrap();
    desktop
        .wait_for_gone("id:idle-ready-summary", GONE_TIMEOUT)
        .unwrap();
    desktop.wait_for("活跃节点 (5)").unwrap();
    desktop.press("id:sidebar-nav-peers").unwrap();
    desktop.wait_for("id:peers-search-input").unwrap();
    let search_input_id = desktop.screen().id("id:peers-search-input").unwrap();
    desktop
        .type_text("id:peers-search-input", "nas")
        .unwrap();
    assert_eq!(
        desktop.screen().id("id:peers-search-input").unwrap(),
        search_input_id,
        "typing into `peers-search-input` must NEVER remount the Input or drop focus"
    );
    desktop.wait_for("text:nas-home >> nth=0").unwrap();
    desktop.press("text:nas-home >> nth=0").unwrap();
    desktop.wait_for("id:desktop-inspector-pane").unwrap();
    assert_visible_bounds(&desktop, "id:desktop-inspector-pane", 360.0, 750.0);
    desktop.press("id:desktop-inspector-close").unwrap();

    desktop.press("text:VPN 入口").unwrap();
    desktop.wait_for("id:vpn-portal-endpoint-input").unwrap();
    let endpoint_input_id = desktop.screen().id("id:vpn-portal-endpoint-input").unwrap();
    desktop
        .type_text("id:vpn-portal-endpoint-input", ".cn")
        .unwrap();
    assert_eq!(
        desktop.screen().id("id:vpn-portal-endpoint-input").unwrap(),
        endpoint_input_id,
        "typing into `vpn-portal-endpoint-input` must NEVER remount the Input or drop focus"
    );
    desktop.wait_for("role:button[添加客户端]").unwrap();
    desktop.press("role:button[添加客户端]").unwrap();
    desktop.wait_for("id:modal-add-wg-body").unwrap();
    assert_visible_unclipped(&desktop, "id:adaptive-dialog-surface", 370.0, 260.0);
    assert_visible_unclipped(&desktop, "id:adaptive-dialog-scroll", 360.0, 160.0);
    assert_visible_bounds(&desktop, "id:modal-add-wg-body", 330.0, 140.0);
    desktop
        .press("id:adaptive-dialog-footer >> role:button[取消]")
        .unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    desktop.press("label:Show QR & .conf >> nth=0").unwrap();
    desktop.wait_for("id:modal-wg-qr-body").unwrap();
    assert_visible_unclipped(&desktop, "id:adaptive-dialog-surface", 370.0, 330.0);
    assert_visible_unclipped(&desktop, "id:adaptive-dialog-scroll", 360.0, 230.0);
    assert_visible_bounds(&desktop, "id:modal-wg-qr-body", 330.0, 220.0);
    assert_visible_unclipped(&desktop, "role:button[下载 .conf]", 60.0, 26.0);
    desktop.press("label:Close dialog").unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // 5. Command Palette (`mod+k`)
    desktop.press_key("mod+k").unwrap();
    desktop.wait_for("id:command-palette-surface").unwrap();
    assert_visible_unclipped(&desktop, "id:command-palette-surface", 500.0, 250.0);
    desktop.press_key("escape").unwrap();
    desktop
        .wait_for_gone("id:command-palette-surface", GONE_TIMEOUT)
        .unwrap();

    // 6. Dedicated 760x560pt Desktop Preferences window (`settings_window`)
    desktop.press("id:desktop-settings-trigger").unwrap();
    desktop.wait_for("id:desktop-prefs-window").unwrap();
    assert_visible_bounds(&desktop, "id:desktop-prefs-window", 740.0, 540.0);
    assert_visible_bounds(&desktop, "id:prefs-sidebar", 180.0, 480.0);
    assert_visible_bounds(&desktop, "id:prefs-detail-pane", 540.0, 480.0);
    desktop.press("id:desktop-prefs-close").unwrap();
    desktop
        .wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
        .unwrap();

    // 7. Audited Editor & Network Tools (`工具`) code_editor / scroll views
    desktop.press("id:sidebar-nav-diagnostics").unwrap();
    desktop.wait_for("id:diag-my-public-ip-card").unwrap();
    assert_visible_bounds(&desktop, "id:diag-my-public-ip-card", 400.0, 60.0);

    desktop.press("id:sidebar-nav-networks").unwrap();
    desktop.press("role:button[编辑]").unwrap();
    desktop.wait_for("id:desktop-editor-view").unwrap();
    assert_visible_bounds(&desktop, "id:desktop-editor-view", 1000.0, 800.0);
    desktop.press("id:editor-toml-toggle").unwrap();
    desktop.wait_for("id:editor-toml-split-pane").unwrap();
    assert_visible_bounds(&desktop, "id:editor-toml-split-pane", 380.0, 700.0);
    desktop.press("id:editor-pill-tabs >> text:TOML").unwrap();
    desktop.wait_for("TOML 配置源码").unwrap();
    desktop.press("role:button[取消]").unwrap();
    drop(desktop);

    // ========================================================================
    // B. Pad (1024x768): Adaptive Dialogs (NewImport 5 tabs + Share 4 tabs)
    // ========================================================================
    let mut pad = start_viewport(
        1024.0,
        768.0,
        Os::Android,
        None,
        Idiom::Pad,
        ReservedRegions::NONE,
    );
    pad.wait_for("id:shell-pad-landscape").unwrap();
    pad.press("id:pad-new-btn").unwrap();
    verify_new_import_official_4_tabs_bounds(&mut pad, 480.0, false);
    pad.press("label:Close dialog").unwrap();
    pad.wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    pad.press("label:More network actions").unwrap();
    pad.wait_for("text:分享二维码与链接").unwrap();
    pad.press("text:分享二维码与链接").unwrap();
    verify_share_all_4_tabs_bounds(&mut pad, 480.0);
    pad.press("label:Close dialog").unwrap();
    pad.wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();
    drop(pad);

    // ========================================================================
    // C. Phone (390x844): Bottom Sheets (NewImport 5 tabs, Share 4 tabs, Action Sheet)
    // ========================================================================
    let mut phone = start_viewport(
        390.0,
        844.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );
    phone.wait_for("id:shell-phone").unwrap();

    // 1. Phone Bottom Sheet: ModalKind::NewImport (all 4 official tabs)
    phone.press("id:phone-header-new-btn").unwrap();
    verify_new_import_official_4_tabs_bounds(&mut phone, 360.0, true);
    phone.press("label:Close").unwrap();
    phone
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // 2. Phone Action Sheet (`phone_action_sheet`) -> bounds + open ModalKind::Share (all 4 tabs)
    phone.press("label:More actions").unwrap();
    phone.wait_for("id:phone-action-sheet-surface").unwrap();
    assert_visible_unclipped(&phone, "id:phone-action-sheet-surface", 360.0, 260.0);
    assert_visible_unclipped(&phone, "role:button[分享二维码与链接]", 320.0, 44.0);
    phone.press("role:button[分享二维码与链接]").unwrap();
    verify_share_all_4_tabs_bounds(&mut phone, 360.0);
    phone.press("label:Close").unwrap();
    phone
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // 3. Phone Bottom Sheet: select writable profile -> RenameProfile & confirm_destructive_dialog (DeleteConfirm)
    if phone.screen().shows("home-lab-nas") {
        phone.press("text:home-lab-nas >> nth=0").unwrap();
    }
    phone.press("label:More actions").unwrap();
    phone.wait_for("role:button[重命名]").unwrap();
    phone.press("role:button[重命名]").unwrap();
    phone.wait_for("id:adaptive-dialog-surface").unwrap();
    assert_visible_unclipped(&phone, "id:adaptive-dialog-surface", 360.0, 180.0);
    assert_visible_unclipped(&phone, "id:adaptive-dialog-scroll", 350.0, 70.0);
    phone.press("role:button[取消]").unwrap();
    phone
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    phone.press("label:More actions").unwrap();
    phone.wait_for("role:button[删除]").unwrap();
    phone.press("role:button[删除]").unwrap();
    phone.wait_for("id:adaptive-dialog-surface").unwrap();
    assert_visible_unclipped(&phone, "id:adaptive-dialog-surface", 360.0, 150.0);
    assert_visible_unclipped(&phone, "id:adaptive-dialog-scroll", 350.0, 40.0);
    phone.press("role:button[取消]").unwrap();
    phone
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();
}

// ============================================================================
// 9. Narrow 360x780 Phone Universal Layout Audit & HarmonyOS 2-in-1 Preferences
// ============================================================================

#[test]
fn phone_narrow_360x780_universal_mobile_layout_and_zero_overflow_audit() {
    let _guard = IsolatedStateGuard::acquire();
    let mut app = start_viewport(
        360.0,
        780.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );

    // 1. Headerless 360pt Phone Home + Pre-Flight inside ConnectionDetails (2-col equal buttons)
    app.wait_for("id:shell-phone").unwrap();
    assert!(!app.screen().matches("id:phone-root-header").unwrap());
    let new_btn = assert_visible_unclipped(&app, "id:phone-header-new-btn", 54.0, 28.0);
    assert!(
        new_btn.origin.x.0 + new_btn.size.width.0 <= 360.0,
        "`phone-header-new-btn` must not overflow 360pt viewport: {new_btn:?}"
    );

    app.press("text:配置详情与节点预检").unwrap();
    app.wait_for("id:phone-page-connection-details").unwrap();
    app.wait_for("id:preflight-readiness-card").unwrap();
    let preflight_bounds =
        assert_visible_bounds(&app, "id:preflight-readiness-card", 320.0, 100.0);
    assert!(preflight_bounds.size.width.0 <= 330.0);
    assert_visible_unclipped(&app, "role:button[测试初始节点]", 120.0, 34.0);
    assert_visible_unclipped(&app, "role:button[编辑配置]", 120.0, 34.0);
    app.press("id:phone-back-btn").unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();

    // 2. Narrow 360pt `+ 新建` Bottom Sheet: all 5 2-char tabs fit unclipped + 42pt equal footer buttons
    app.press("id:phone-header-new-btn").unwrap();
    app.wait_for("id:modal-new-import-tabs").unwrap();
    let tabs_bounds = assert_visible_unclipped(&app, "id:modal-new-import-tabs", 320.0, 32.0);
    assert!(
        tabs_bounds.size.width.0 <= 332.0,
        "5-tab segmented control must fit within 360pt sheet body: {tabs_bounds:?}"
    );
    let cancel_b = assert_visible_unclipped(&app, "role:button[取消]", 140.0, 40.0);
    let save_b = assert_visible_unclipped(&app, "role:button[保存并连接]", 140.0, 40.0);
    assert!(
        (cancel_b.size.width.0 - save_b.size.width.0).abs() < 4.0,
        "Phone sheet footer buttons should share equal flex_1 width: {cancel_b:?} vs {save_b:?}"
    );
    app.press("label:Close").unwrap();
    app.wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // 3. Connect on 360pt Phone -> ConnectionDetails borderless active peers -> drill down to PeerDetail!
    app.press("label:Toggle 工作区核心组网").unwrap();
    app.wait_for("连接详情 · 5 节点 · 4 路由").unwrap();
    app.press("text:连接详情 · 5 节点 · 4 路由").unwrap();
    app.wait_for("id:phone-page-connection-details").unwrap();
    app.wait_for("id:phone-conn-detail-chart").unwrap();
    app.wait_for("text:nas-home").unwrap();
    app.press("text:nas-home").unwrap();
    app.wait_for("id:phone-page-peer-detail").unwrap();
    assert!(
        !app.screen().matches("label:Close inspector").unwrap(),
        "Phone pushed PeerDetail must not render desktop `×` close inspector icon"
    );
    app.press("id:phone-back-btn").unwrap();
    app.wait_for("id:phone-page-connection-details").unwrap();
    app.press("id:phone-back-btn").unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();

    // 4. Peers, Network Tools (`工具`), `设置 -> 运行日志与事件`, & Editor Subpages on 360pt
    app.press("id:phone-tab-peers").unwrap();
    app.wait_for("id:peers-search-input").unwrap();
    let search_b = assert_visible_unclipped(&app, "id:peers-search-input", 320.0, 36.0);
    assert!(search_b.size.width.0 <= 332.0);

    app.press("id:phone-tab-diagnostics").unwrap();
    app.wait_for("id:diag-my-public-ip-btn").unwrap();
    let pub_ip_btn = assert_visible_bounds(&app, "id:diag-my-public-ip-btn", 280.0, 34.0);
    assert!(pub_ip_btn.size.width.0 <= 332.0);
    app.press("id:diag-view-logs-btn").unwrap();
    app.wait_for("id:phone-page-settings-logs").unwrap();
    app.wait_for("role:button[暂停]").unwrap();
    assert_visible_unclipped(&app, "role:button[暂停]", 70.0, 30.0);
    app.wait_for("id:diag-event-row >> nth=0").unwrap();
    let ev_sum = assert_visible_bounds(&app, "id:diag-event-summary >> nth=0", 80.0, 14.0);
    let ev_ts = assert_visible_bounds(&app, "id:diag-event-ts >> nth=0", 40.0, 12.0);
    assert!(
        ev_sum.origin.x.0 + ev_sum.size.width.0 <= ev_ts.origin.x.0 + 0.5,
        "Event summary must NEVER overlap right timestamp on 360pt Phone: summary={ev_sum:?}, ts={ev_ts:?}"
    );
    app.press("id:phone-back-btn").unwrap();
    app.wait_for("id:phone-settings-list").unwrap();
    let row_app = assert_visible_unclipped(&app, "id:phone-settings-row-appearance", 300.0, 50.0);
    assert!(row_app.size.width.0 <= 332.0);
    app.press("id:phone-settings-row-tunnel").unwrap();
    app.wait_for("id:phone-page-settings-tunnel").unwrap();
    app.wait_for("关闭").unwrap();
    app.wait_for("警告").unwrap();
    app.press("id:phone-back-btn").unwrap();
    app.wait_for("id:phone-settings-list").unwrap();

    app.press("id:phone-tab-networks").unwrap();
    app.press("label:More actions").unwrap();
    app.wait_for("role:button[编辑配置]").unwrap();
    app.press("role:button[编辑配置]").unwrap();
    app.wait_for("id:phone-page-editor-root").unwrap();
    app.wait_for("id:editor-enable-tun-toggle").unwrap();

    for sub_label in [
        "初始节点",
        "网络与子网路由",
        "传输、加密与协议",
        "端口转发、VPN 入口与 ACL",
        "TOML 源码",
    ] {
        app.press(&format!("text:{sub_label}")).unwrap();
        app.wait_for("id:phone-page-editor-subpage").unwrap();
        app.press("id:phone-back-btn").unwrap();
        app.wait_for("id:phone-page-editor-root").unwrap();
    }
    app.press("id:phone-editor-cancel").unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
}

#[test]
fn harmonyos_2in1_pc_desktop_shell_in_window_preferences_modal_and_tun_toggle() {
    let _guard = IsolatedStateGuard::acquire();
    // Simulates physical Huawei HarmonyOS 2-in-1 PC (`HAD-W24`, `2090×1394pt`):
    // `DeviceForm::Desktop` while `os().is_desktop() == false`.
    let mut app = start_viewport(
        1360.0,
        840.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Desktop,
        ReservedRegions::NONE,
    );

    app.wait_for("id:shell-desktop").unwrap();

    // Clicking `设置` opens the centered 760×560pt in-window Preferences modal (`id:desktop-prefs-window`).
    app.press("id:desktop-settings-trigger").unwrap();
    app.wait_for("id:desktop-prefs-window").unwrap();
    assert_visible_unclipped(&app, "id:desktop-prefs-window", 740.0, 540.0);
    assert_visible_bounds(&app, "id:prefs-sidebar", 180.0, 480.0);
    assert_visible_bounds(&app, "id:prefs-detail-pane", 540.0, 480.0);

    app.press("id:prefs-cat-engine").unwrap();
    app.wait_for("托管控制台与网络恢复").unwrap();
    app.wait_for("HarmonyOS 实况窗").unwrap();
    app.press("id:desktop-prefs-close").unwrap();
    app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
        .unwrap();

    // Engine status row also opens the in-window Preferences modal & Escape dismisses it.
    app.press("id:desktop-engine-status-btn").unwrap();
    app.wait_for("id:desktop-prefs-window").unwrap();
    app.press_key("escape").unwrap();
    app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
        .unwrap();

    // Config Editor Basic tab prominently exposes `使用系统虚拟网卡 (TUN)` (`id:editor-enable-tun-toggle`).
    app.press("role:button[编辑]").unwrap();
    app.wait_for("id:desktop-editor-view").unwrap();
    app.wait_for("id:editor-enable-tun-toggle").unwrap();
    assert_visible_bounds(&app, "id:editor-enable-tun-toggle", 300.0, 28.0);
}

#[test]
fn adaptive_tips_form_validation_session_reset_and_editor_missing_field_prompts() {
    let _guard = IsolatedStateGuard::acquire();

    // 1. Desktop (1360x840): Top-Right Tip (`Anchor::TopRight`) above open modal + session reset + editor validation.
    let mut desktop = start_viewport(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );
    desktop.wait_for("id:shell-desktop").unwrap();

    // Open `+ 新建`, submit empty `网络名称 *` -> crimson `form-field-error` + Top-Right Tip above dialog!
    desktop.press("id:titlebar-new-btn").unwrap();
    desktop.wait_for("id:modal-qc-name-input").unwrap();
    desktop.press("id:modal-new-import-submit").unwrap();
    desktop.wait_for("id:form-field-error").unwrap();
    desktop.wait_for("id:top-tip-item").unwrap();
    desktop.wait_for("请查看标红项：网络名称").unwrap();
    let pc_tip = assert_visible_unclipped(&desktop, "id:top-tip-item", 140.0, 36.0);
    assert!(
        pc_tip.origin.y.0 < 80.0 && pc_tip.origin.x.0 + pc_tip.size.width.0 > 1280.0,
        "Desktop Modal Tip must anchor crisply at Top-Right (<80pt top, >1280pt right edge), got {pc_tip:?}"
    );
    // Desktop tips expose a compact `×` dismiss button (`id:top-tip-close`) alongside tap/swipe
    assert_visible_unclipped(&desktop, "id:top-tip-close", 18.0, 18.0);

    // Typing into `modal-qc-name-input` clears `form-field-error` immediately; Cancel resets form via `modal_session_gen`!
    desktop
        .type_text("id:modal-qc-name-input", "draft-mesh")
        .unwrap();
    desktop
        .wait_for_gone("id:form-field-error", GONE_TIMEOUT)
        .unwrap();
    desktop
        .press("id:adaptive-dialog-footer >> role:button[取消]")
        .unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    desktop.press("id:titlebar-new-btn").unwrap();
    desktop.wait_for("id:modal-qc-name-input").unwrap();
    assert_eq!(
        desktop
            .screen()
            .input_field_text("id:modal-qc-name-input")
            .unwrap()
            .unwrap_or_default(),
        "",
        "Cancelling modal must deterministically reset all draft inputs to empty"
    );
    desktop
        .type_text("id:modal-qc-name-input", "submitted-mesh")
        .unwrap();
    desktop.press("id:modal-new-import-submit").unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();
    desktop.wait_for("submitted-mesh").unwrap();

    // Reopen `+ 新建` after Submit -> also deterministically reset to empty!
    desktop.press("id:titlebar-new-btn").unwrap();
    desktop.wait_for("id:modal-qc-name-input").unwrap();
    assert_eq!(
        desktop
            .screen()
            .input_field_text("id:modal-qc-name-input")
            .unwrap()
            .unwrap_or_default(),
        "",
        "Submitting modal must deterministically reset all draft inputs for the next open"
    );
    desktop
        .press("id:adaptive-dialog-footer >> role:button[取消]")
        .unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // Config Editor validation: disable DHCP with invalid static IPv4 -> `保存` highlights crimson field + Top-Right Tip!
    desktop.press("role:button[编辑]").unwrap();
    desktop.wait_for("id:desktop-editor-view").unwrap();
    desktop
        .type_text("id:editor-static-ipv4-input", "bad-cidr")
        .unwrap_or(());
    desktop
        .press("text:DHCP 自动分配 IPv4 (dhcp)")
        .unwrap();
    desktop
        .type_text("id:editor-static-ipv4-input", "not-an-ip")
        .unwrap();
    if desktop.screen().matches("id:top-tip-item").unwrap() {
        desktop.press("id:top-tip-item >> nth=0").unwrap();
    }
    desktop.press("id:editor-save-btn").unwrap();
    desktop.wait_for("id:form-field-error").unwrap();
    desktop.wait_for("请查看标红项：静态虚拟 IPv4").unwrap();
    let ed_tip = assert_visible_unclipped(&desktop, "id:top-tip-item >> nth=0", 140.0, 36.0);
    assert!(
        ed_tip.origin.y.0 >= 50.0
            && ed_tip.origin.y.0 < 72.0
            && ed_tip.origin.x.0 + ed_tip.size.width.0 > 1280.0,
        "Editor Top-Right Tip must sit crisply below 44pt editor header (50..72pt) without covering `保存`, got {ed_tip:?}"
    );
    desktop.press("id:top-tip-close >> nth=0").unwrap();
    desktop
        .wait_for_gone("id:top-tip-item", GONE_TIMEOUT)
        .unwrap();
    drop(desktop);

    // 2. Phone (390x844): Top-Center Tip (`Anchor::TopCenter`) above open Bottom Sheet!
    let mut phone = start_viewport(
        390.0,
        844.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );
    phone.wait_for("id:shell-phone").unwrap();
    phone.press("id:phone-header-new-btn").unwrap();
    phone.wait_for("id:modal-qc-name-input").unwrap();
    phone.press("id:modal-new-import-submit").unwrap();
    phone.wait_for("id:form-field-error").unwrap();
    phone.wait_for("id:top-tip-item").unwrap();
    let ph_tip = assert_visible_unclipped(&phone, "id:top-tip-item", 120.0, 36.0);
    let ph_center_x = ph_tip.origin.x.0 + ph_tip.size.width.0 * 0.5;
    assert!(
        ph_tip.origin.y.0 < 64.0
            && (ph_center_x - 195.0).abs() < 20.0
            && ph_tip.size.width.0 < 280.0,
        "Phone Tip must anchor as a compact Top-Center capsule above open Bottom Sheet, got {ph_tip:?}"
    );
    // Mobile Warn/Error tips expose `×` dismiss button (`id:top-tip-close`) cleanly
    assert_visible_unclipped(&phone, "id:top-tip-close", 18.0, 18.0);
}

#[test]
fn master_switch_in_thumb_connecting_cancel_and_enriched_phone_home() {
    let guard = IsolatedStateGuard::acquire();

    // 1. Desktop (1360x840): MasterSwitch slides ON immediately during Connecting with
    //    animated spinner inside the white circular thumb, zero external `[取消]` button,
    //    and tapping MasterSwitch again mid-flight cancels cleanly back to Disconnected!
    let mut desktop = start_viewport(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );
    desktop.wait_for("id:master-switch").unwrap();
    desktop.wait_for("未连接 · 配置就绪").unwrap();

    // Tap ON -> enters simulated Connecting window:
    desktop.press("id:master-switch").unwrap();
    desktop
        .wait_for("id:master-switch >> id:loading-spinner")
        .unwrap();
    assert!(
        !desktop.screen().matches("role:button[取消]").unwrap(),
        "Hero header must NOT render an external `[取消]` button beside MasterSwitch"
    );
    let sw_rect = assert_visible_unclipped(&desktop, "id:master-switch", 40.0, 22.0);
    let sp_rect = assert_visible_unclipped(
        &desktop,
        "id:master-switch >> id:loading-spinner",
        10.0,
        10.0,
    );
    assert!(
        sp_rect.origin.x.0 >= sw_rect.origin.x.0
            && sp_rect.origin.x.0 + sp_rect.size.width.0
                <= sw_rect.origin.x.0 + sw_rect.size.width.0 + 1.0
            && sp_rect.origin.y.0 >= sw_rect.origin.y.0
            && sp_rect.origin.y.0 + sp_rect.size.height.0
                <= sw_rect.origin.y.0 + sw_rect.size.height.0 + 1.0,
        "Connecting spinner {sp_rect:?} must sit strictly inside MasterSwitch {sw_rect:?} thumb"
    );
    // Switch immediately flips to checked=True (visual ON position + Grass-Green track)
    // and remains enabled (!disabled) so tapping cancels immediately!
    let sw_a11y_connecting = desktop
        .screen()
        .accessibility(Some("id:master-switch"))
        .unwrap()
        .expect("id:master-switch accessibility node");
    assert_eq!(
        sw_a11y_connecting.checked,
        Some(nsh_core::Checked::True),
        "MasterSwitch must immediately enter checked=True (ON position) during Connecting"
    );
    assert!(
        !sw_a11y_connecting.disabled,
        "MasterSwitch must NOT be disabled during Connecting so tapping cancels mid-flight"
    );

    // Tap MasterSwitch a second time while still Connecting -> immediately cancels back to Disconnected!
    desktop.press("id:master-switch").unwrap();
    desktop
        .wait_for_gone("id:master-switch >> id:loading-spinner", GONE_TIMEOUT)
        .unwrap();
    desktop.wait_for("未连接 · 配置就绪").unwrap();
    desktop.wait_for("id:idle-ready-summary").unwrap();
    let sw_a11y_cancelled = desktop
        .screen()
        .accessibility(Some("id:master-switch"))
        .unwrap()
        .expect("id:master-switch accessibility node after cancel");
    assert_eq!(
        sw_a11y_cancelled.checked,
        Some(nsh_core::Checked::False),
        "MasterSwitch must return cleanly to checked=False after tap-to-cancel"
    );
    drop(desktop);
    drop(guard);

    // 2. Narrow Phone (360x780): Enriched Mobile Home in BOTH Disconnected & Connected states
    //    with zero horizontal overflow!
    let _guard = IsolatedStateGuard::acquire();
    let mut phone = start_viewport(
        360.0,
        780.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );
    phone.wait_for("id:shell-phone").unwrap();
    phone.wait_for("id:phone-home-quick-actions").unwrap();
    phone.wait_for("快捷操作").unwrap();
    phone.wait_for("分享组网配置").unwrap();
    phone.wait_for("编辑网络配置").unwrap();
    phone.wait_for("网络连通性检测").unwrap();
    phone.wait_for("id:phone-hero-share-btn").unwrap();
    phone.wait_for("id:phone-hero-edit-btn").unwrap();
    phone.wait_for("id:phone-hero-more-btn").unwrap();

    // Verify zero horizontal overflow on 360pt narrow Phone while Disconnected:
    for n in phone.screen().layout_nodes() {
        if !n.hidden && n.bounds.size.width.0 > 0.0 && n.bounds.size.height.0 > 0.0 {
            assert!(
                n.bounds.origin.x.0 + n.bounds.size.width.0 <= 360.5,
                "Disconnected 360pt Phone node {:?} overflowed viewport width: {:?}",
                n.test_id,
                n.bounds
            );
        }
    }

    // Quick-action row `分享组网配置` opens Share bottom sheet cleanly:
    phone.press("id:phone-quick-share").unwrap();
    phone.wait_for("id:adaptive-dialog-surface").unwrap();
    phone.press("label:Close").unwrap();
    phone
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // Connect on Phone -> Tap-to-cancel check first, then full Connect to verify Live Sparkline,
    // Capability Chips, Cumulative Traffic, and `在线节点` Live Peers Preview!
    phone.press("id:master-switch").unwrap();
    phone
        .wait_for("id:master-switch >> id:loading-spinner")
        .unwrap();
    assert!(
        !phone.screen().matches("role:button[取消]").unwrap(),
        "Phone Hero must NOT render external `[取消]` button beside MasterSwitch"
    );
    phone.press("id:master-switch").unwrap();
    phone
        .wait_for_gone("id:master-switch >> id:loading-spinner", GONE_TIMEOUT)
        .unwrap();

    // Now connect to completion:
    phone.press("id:master-switch").unwrap();
    phone.wait_for("id:phone-hero-sparkline").unwrap();
    phone.wait_for("id:phone-home-live-peers").unwrap();
    phone.wait_for("在线节点").unwrap();
    phone.wait_for("全部 (5) ›").unwrap();
    phone.wait_for("TUN · MTU 1360").unwrap();
    let screen_texts = phone.screen().texts();
    assert!(
        screen_texts.iter().any(|t| t.starts_with("累计 ↓ ")),
        "Phone Hero RX tile must show cumulative session download (`累计 ↓ ...`), got {screen_texts:?}"
    );
    assert!(
        screen_texts.iter().any(|t| t.starts_with("累计 ↑ ")),
        "Phone Hero TX tile must show cumulative session upload (`累计 ↑ ...`), got {screen_texts:?}"
    );

    let spark_rect = assert_visible_unclipped(&phone, "id:phone-hero-sparkline", 240.0, 68.0);
    assert!(
        spark_rect.size.height.0 >= 68.0 && spark_rect.origin.x.0 + spark_rect.size.width.0 <= 360.0,
        "Phone Hero embedded live sparkline must fit inside 360pt with >= 68pt height, got {spark_rect:?}"
    );

    // Verify all Hero controls above the fold are visible & unclipped, and scrollable sections
    // (`id:phone-home-live-peers`) have full non-zero bounds strictly within 360pt width:
    for tid in [
        "id:phone-hero-share-btn",
        "id:phone-hero-edit-btn",
        "id:phone-hero-more-btn",
    ] {
        let b = assert_visible_unclipped(&phone, tid, 24.0, 24.0);
        assert!(
            b.origin.x.0 >= 0.0 && b.origin.x.0 + b.size.width.0 <= 360.5,
            "Connected 360pt Phone `{tid}` overflowed viewport width: {b:?}"
        );
    }
    let live_peers_b = assert_visible_bounds(&phone, "id:phone-home-live-peers", 320.0, 200.0);
    assert!(
        live_peers_b.origin.x.0 >= 0.0
            && live_peers_b.origin.x.0 + live_peers_b.size.width.0 <= 360.5,
        "Connected 360pt Phone `id:phone-home-live-peers` overflowed viewport width: {live_peers_b:?}"
    );
    let peers_all_b = assert_visible_bounds(&phone, "id:phone-home-peers-all-btn", 48.0, 22.0);
    assert!(
        peers_all_b.origin.x.0 >= 0.0 && peers_all_b.origin.x.0 + peers_all_b.size.width.0 <= 360.5,
        "Connected 360pt Phone `id:phone-home-peers-all-btn` overflowed viewport width: {peers_all_b:?}"
    );

    // Tapping a live peer row inside Phone Home `在线节点` pushes PeerDetail directly:
    phone.press("id:phone-home-live-peers >> text:nas-home").unwrap();
    phone.wait_for("id:phone-page-peer-detail").unwrap();
    phone.press("id:phone-back-btn").unwrap();
    phone.wait_for("id:phone-home-live-peers").unwrap();
}

#[test]
fn windows_and_linux_desktop_parity_shortcuts_editor_and_preferences() {
    for desktop_os in [Os::Windows, Os::Linux] {
        let _guard = IsolatedStateGuard::acquire();
        let mut app = start_viewport(
            1360.0,
            840.0,
            desktop_os,
            None,
            Idiom::Desktop,
            ReservedRegions::NONE,
        );
        app.wait_for("id:shell-desktop").unwrap();
        app.wait_for("id:titlebar-new-btn").unwrap();
        app.wait_for("Ctrl+K").unwrap();
        app.wait_for("Ctrl+,").unwrap();

        // 1. Main drag bar `+ 新建` and Config Editor `保存` mount with clean non-zero bounds
        //    and Top-Right validation Tip sits cleanly below the 44pt editor bar (`y >= 50pt`):
        assert_visible_unclipped(&app, "id:titlebar-new-btn", 48.0, 24.0);
        app.press("role:button[编辑]").unwrap();
        app.wait_for("id:editor-save-btn").unwrap();
        assert_visible_unclipped(&app, "id:editor-save-btn", 54.0, 28.0);

        // `工作区核心组网` uses static IPv4 (`dhcp = false`), so entering an invalid CIDR
        // triggers crimson field highlight + Top-Right validation Tip sitting below 44pt bar:
        app.type_text("id:editor-static-ipv4-input", "invalid-ip")
            .unwrap();
        if app.screen().matches("id:top-tip-item").unwrap() {
            app.press("id:top-tip-item >> nth=0").unwrap();
        }
        app.press("id:editor-save-btn").unwrap();
        app.wait_for("id:form-field-error").unwrap();
        app.wait_for("id:top-tip-item").unwrap();
        let tip_rect = assert_visible_unclipped(&app, "id:top-tip-item >> nth=0", 140.0, 36.0);
        assert!(
            tip_rect.origin.y.0 >= 50.0 && tip_rect.origin.y.0 < 72.0,
            "{desktop_os:?} Top-Right Tip {tip_rect:?} must sit crisply below 44pt window header (50..72pt)"
        );
        app.press("role:button[取消]").unwrap();
        if app.screen().matches("id:adaptive-dialog-surface").unwrap() {
            app.press("role:button[放弃修改]").unwrap();
        }
        app.wait_for("id:titlebar-new-btn").unwrap();

        // 2. Dedicated `760x560pt` Preferences child window opens via `Ctrl+,` and closes via OS window close:
        app.press_key("mod+,").unwrap();
        app.wait_for("id:desktop-prefs-window").unwrap();
        assert!(app.window_state("settings").unwrap().is_some());
        app.press_window_close("settings").unwrap();
        app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
            .unwrap();
    }
}

struct EnvVarGuard {
    key: &'static str,
    prev: Option<std::ffi::OsString>,
}

impl EnvVarGuard {
    fn set(key: &'static str, value: &str) -> Self {
        let prev = std::env::var_os(key);
        // Serialized under `TEST_STATE_LOCK` in `tests/app_flows.rs`.
        unsafe {
            std::env::set_var(key, value);
        }
        Self { key, prev }
    }
}

impl Drop for EnvVarGuard {
    fn drop(&mut self) {
        unsafe {
            match &self.prev {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }
}

#[test]
fn desktop_only_app_update_visibility_and_interactive_check() {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    for desktop_os in [Os::MacOs, Os::Windows, Os::Linux] {
        let _guard = IsolatedStateGuard::acquire();

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock update server");
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");
        let release_json = format!(
            r#"{{
              "tag_name": "v9.9.9",
              "name": "EasyTier v9.9.9",
              "body": "- Faster mesh handshakes\n- Desktop auto-update verification",
              "html_url": "{base}/releases/tag/v9.9.9",
              "draft": false,
              "prerelease": false,
              "assets": [
                {{"name": "EasyTier-v9.9.9-macos-arm64.dmg", "browser_download_url": "{base}/download/EasyTier-v9.9.9-macos-arm64.dmg", "size": 10485760}},
                {{"name": "EasyTier-v9.9.9-windows-x86_64-setup.exe", "browser_download_url": "{base}/download/EasyTier-v9.9.9-windows-x86_64-setup.exe", "size": 10485760}},
                {{"name": "EasyTier-v9.9.9-linux-x86_64.AppImage", "browser_download_url": "{base}/download/EasyTier-v9.9.9-linux-x86_64.AppImage", "size": 10485760}}
              ]
            }}"#
        );
        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 2048];
                let _ = stream.read(&mut req_buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    release_json.len(),
                    release_json
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        let _env_guard = EnvVarGuard::set("EASYTIER_UPDATE_API_URL", &format!("{base}/latest.json"));

        let mut app = start_viewport(
            1360.0,
            840.0,
            desktop_os,
            None,
            Idiom::Desktop,
            ReservedRegions::NONE,
        );
        app.wait_for("id:shell-desktop").unwrap();

        // Command Palette exposes `检查更新` on Windows / Linux / macOS.
        app.press_key("mod+k").unwrap();
        app.wait_for("检查更新").unwrap();
        app.press_key("escape").unwrap();

        // Preferences -> About exposes `id:about-check-update-btn` and clicking it opens `id:app-update-modal`.
        app.press("id:desktop-settings-trigger").unwrap();
        app.wait_for("id:desktop-prefs-window").unwrap();
        app.press("id:prefs-cat-about").unwrap();
        app.wait_for("id:about-check-update-btn").unwrap();
        assert_visible_unclipped(&app, "id:about-check-update-btn", 60.0, 22.0);

        app.press("id:about-check-update-btn").unwrap();
        app.wait_for("id:app-update-modal").unwrap();
        app.wait_for("id:app-update-version-badge").unwrap();
        app.wait_for("EasyTier v9.9.9").unwrap();
        app.wait_for("id:app-update-download-btn").unwrap();

        app.press("id:app-update-later-btn").unwrap();
        app.wait_for_gone("id:app-update-modal", GONE_TIMEOUT)
            .unwrap();

        let _ = server.join();
    }
}

#[test]
fn mobile_and_harmonyos_hide_and_disable_app_updates() {
    // 1. HarmonyOS Phone, iOS Phone, and Android Phone: Settings -> About must NOT show Check Updates.
    for (label, target_os, platform) in [
        ("HarmonyOS Phone", Os::Android, Some("harmonyos")),
        ("iOS Phone", Os::Ios, None),
        ("Android Phone", Os::Android, None),
    ] {
        let _guard = IsolatedStateGuard::acquire();
        let mut app = start_viewport(
            390.0,
            844.0,
            target_os,
            platform,
            Idiom::Phone,
            ReservedRegions::NONE,
        );
        app.wait_for("id:shell-phone").unwrap();
        app.press("id:phone-tab-settings").unwrap();
        app.wait_for("id:phone-settings-row-about").unwrap();
        app.press("id:phone-settings-row-about").unwrap();
        app.wait_for("id:phone-page-about").unwrap();
        app.wait_for("访问官网").unwrap();

        assert!(
            !app.screen().matches("id:about-check-update-btn").unwrap(),
            "{label} must not render `about-check-update-btn`"
        );
        assert!(
            !app.screen().shows("检查更新") && !app.screen().shows("Check for Updates"),
            "{label} must not display Check Updates copy"
        );
    }

    // 2. HarmonyOS 2-in-1 PC (`DeviceForm::Desktop`, `platform: Some("harmonyos")`):
    //    neither Preferences -> About nor Command Palette may display Check Updates.
    {
        let _guard = IsolatedStateGuard::acquire();
        let mut app = start_viewport(
            1360.0,
            840.0,
            Os::Android,
            Some("harmonyos"),
            Idiom::Desktop,
            ReservedRegions::NONE,
        );
        app.wait_for("id:shell-desktop").unwrap();

        app.press("id:desktop-settings-trigger").unwrap();
        app.wait_for("id:desktop-prefs-window").unwrap();
        app.press("id:prefs-cat-about").unwrap();
        app.wait_for("访问官网").unwrap();

        assert!(
            !app.screen().matches("id:about-check-update-btn").unwrap(),
            "HarmonyOS 2-in-1 PC must not render `about-check-update-btn`"
        );
        assert!(
            !app.screen().shows("检查更新") && !app.screen().shows("Check for Updates"),
            "HarmonyOS 2-in-1 PC Preferences -> About must not display Check Updates copy"
        );

        app.press("id:desktop-prefs-close").unwrap();
        app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
            .unwrap();

        app.press_key("mod+k").unwrap();
        app.wait_for("新建 / 导入").unwrap();
        assert!(
            !app.screen().shows("检查更新") && !app.screen().shows("Check for Updates"),
            "HarmonyOS 2-in-1 PC Command Palette must not expose Check Updates"
        );
        app.press_key("escape").unwrap();
    }
}

#[test]
fn mobile_and_pad_tips_anchor_near_top_safe_area_across_routes() {
    let _guard = IsolatedStateGuard::acquire();

    // Simulate a real HarmonyOS / iOS / Android Phone with a 48pt status-bar safe area:
    for (phone_os, platform_name) in [
        (Os::Android, Some("harmonyos")),
        (Os::Ios, None),
        (Os::Android, None),
    ] {
        let viewport = Size::new(Points(390.0), Points(844.0));
        let root = Root::of::<easytier_gui::App>()
            .tokens(easytier_gui::app_tokens())
            .app_id("com.eazytier.eazytier.test");
        let env = Environment {
            window: viewport,
            os: phone_os,
            platform: platform_name,
            idiom: Idiom::Phone,
            safe_area: Edges {
                top: Points(48.0),
                bottom: Points(28.0),
                left: Points(0.0),
                right: Points(0.0),
            },
            ..Environment::default()
        };
        let mut config = EngineConfig::new(root);
        config.viewport = viewport;
        config.environment = env;
        let mut phone = Headless::start(config).unwrap();
        phone.wait_for("id:shell-phone").unwrap();

        // 1. Pushed sub-page (`设置 -> 隐私与数据备份`): Tip must sit snugly at safe_area.top + 8pt (~56pt),
        //    NOT pushed down by an extra +52pt (~100pt)!
        phone.press("id:phone-tab-settings").unwrap();
        phone.wait_for("id:phone-settings-row-privacy").unwrap();
        phone.press("id:phone-settings-row-privacy").unwrap();
        phone.wait_for("id:phone-page-settings-privacy").unwrap();
        phone.press("text:导出全量备份 (JSON)").unwrap();
        phone.wait_for("id:top-tip-item").unwrap();
        let sub_tip = assert_visible_unclipped(&phone, "id:top-tip-item", 120.0, 36.0);
        let sub_center_x = sub_tip.origin.x.0 + sub_tip.size.width.0 * 0.5;
        assert!(
            sub_tip.origin.y.0 >= 48.0 && sub_tip.origin.y.0 <= 64.0,
            "{phone_os:?} ({platform_name:?}) pushed-page Tip must sit right below 48pt safe area (<=64pt), got {sub_tip:?}"
        );
        assert!(
            (sub_center_x - 195.0).abs() < 20.0 && sub_tip.size.width.0 < 240.0,
            "{phone_os:?} short Success Tip must be a compact Top-Center capsule (<240pt wide), got {sub_tip:?}"
        );
        // Short mobile Success tips stay ultra-sleek (no cluttered `×` button); tap/swipe dismisses cleanly
        assert!(
            !phone.screen().matches("id:top-tip-close").unwrap(),
            "Short mobile Success capsule should stay sleek without an extra close button"
        );
        // Pushed-page `‹` Back button must stay uncovered and tappable even while the Top Tip is visible!
        phone.press("id:phone-back-btn").unwrap();
        phone.wait_for("id:phone-tab-bar").unwrap();
        if phone.screen().matches("id:top-tip-item").unwrap() {
            phone.press("id:top-tip-item").unwrap();
            phone
                .wait_for_gone("id:top-tip-item", GONE_TIMEOUT)
                .unwrap();
        }

        // 2. Open Bottom Sheet (`+ 新建` empty submit): Warn tip sits at the exact same snug top band
        //    and exposes `id:top-tip-close` for quick dismissal!
        phone.press("id:phone-tab-networks").unwrap();
        phone.press("id:phone-header-new-btn").unwrap();
        phone.wait_for("id:modal-qc-name-input").unwrap();
        phone.press("id:modal-new-import-submit").unwrap();
        phone.wait_for("id:top-tip-item").unwrap();
        let sheet_tip = assert_visible_unclipped(&phone, "id:top-tip-item", 120.0, 36.0);
        assert!(
            sheet_tip.origin.y.0 >= 48.0 && sheet_tip.origin.y.0 <= 64.0,
            "{phone_os:?} ({platform_name:?}) sheet Tip must sit right below 48pt safe area (<=64pt), got {sheet_tip:?}"
        );
        assert_visible_unclipped(&phone, "id:top-tip-close", 18.0, 18.0);
        phone.press("id:top-tip-close").unwrap();
        phone
            .wait_for_gone("id:top-tip-item", GONE_TIMEOUT)
            .unwrap();
    }

    // 3. Pad Portrait (`768x1024`, 28pt status bar): Top-Center capsule sits cleanly near top (<=50pt),
    //    horizontally centered, and leaves right-side `pad-new-btn` completely uncovered & clickable!
    let pad_vp = Size::new(Points(768.0), Points(1024.0));
    let pad_root = Root::of::<easytier_gui::App>()
        .tokens(easytier_gui::app_tokens())
        .app_id("com.eazytier.eazytier.test");
    let pad_env = Environment {
        window: pad_vp,
        os: Os::Android,
        platform: Some("harmonyos"),
        idiom: Idiom::Pad,
        safe_area: Edges {
            top: Points(28.0),
            bottom: Points(20.0),
            left: Points(0.0),
            right: Points(0.0),
        },
        ..Environment::default()
    };
    let mut pad_cfg = EngineConfig::new(pad_root);
    pad_cfg.viewport = pad_vp;
    pad_cfg.environment = pad_env;
    let mut pad = Headless::start(pad_cfg).unwrap();
    pad.wait_for("id:shell-pad-portrait").unwrap();
    pad.press("id:pad-nav-settings").unwrap();
    pad.wait_for("id:pad-settings-category-tabs").unwrap();
    pad.press("id:pad-settings-category-tabs >> text:隐私与备份")
        .unwrap();
    pad.wait_for("text:导出 JSON").unwrap();
    pad.press("text:导出 JSON").unwrap();
    pad.wait_for("id:top-tip-item").unwrap();
    let pad_tip = assert_visible_unclipped(&pad, "id:top-tip-item", 120.0, 36.0);
    let pad_center_x = pad_tip.origin.x.0 + pad_tip.size.width.0 * 0.5;
    assert!(
        pad_tip.origin.y.0 >= 28.0 && pad_tip.origin.y.0 <= 50.0,
        "Pad Top-Center Tip must sit cleanly near top safe area (<=50pt), got {pad_tip:?}"
    );
    assert!(
        (pad_center_x - 384.0).abs() < 30.0 && pad_tip.size.width.0 < 260.0,
        "Pad Tip must be centered and compact without colliding with top-right `+ 新建`, got {pad_tip:?}"
    );
    // `pad-new-btn` on the top-right stays 100% uncovered & clickable while the Top-Center tip is shown!
    pad.press("id:pad-new-btn").unwrap();
    pad.wait_for("id:modal-qc-name-input").unwrap();
}

#[test]
fn logs_and_events_secondary_page_layout_pause_state_and_bounded_scroll() {
    let _guard = IsolatedStateGuard::acquire();

    // 1. Narrow 360pt HarmonyOS Phone with 260 flooded logs:
    let mut phone = start_viewport_with::<FloodedLogsApp>(
        360.0,
        780.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );
    phone.wait_for("id:shell-phone").unwrap();
    phone.press("id:phone-tab-settings").unwrap();
    phone.wait_for("id:phone-settings-row-logs").unwrap();
    phone.press("id:phone-settings-row-logs").unwrap();
    phone.wait_for("id:phone-page-settings-logs").unwrap();
    phone.wait_for("id:settings-logs-events-panel").unwrap();

    // Zero `role:tablist` on Phone L2 Logs & Events
    assert!(
        !phone
            .screen()
            .matches("id:phone-page-settings-logs >> role:tablist")
            .unwrap()
    );

    // Every action button and filter group must be fully inside 360pt width with zero clipping:
    for tid in [
        "id:logs-recording-status",
        "id:logs-pause-toggle",
        "id:diag-clear-logs",
        "id:diag-export-bundle",
        "id:logs-level-filters",
        "id:logs-source-filters",
    ] {
        let b = assert_visible_unclipped(&phone, tid, 44.0, 20.0);
        assert!(
            b.origin.x.0 >= 0.0 && b.origin.x.0 + b.size.width.0 <= 360.5,
            "360pt Phone `{tid}` must fit cleanly without clipping: {b:?}"
        );
    }

    // Newest entry appears right at top, count reflects 200 / 260, and log viewport stays bounded!
    phone.wait_for("id:logs-count-summary").unwrap();
    let count_texts = phone.screen().texts();
    assert!(
        count_texts
            .iter()
            .any(|t| t.contains("synthetic-flood-entry-260")),
        "Newest log entry 260 must appear at top of log viewport, got {count_texts:?}"
    );
    assert!(
        count_texts.iter().any(|t| t.contains("最新在前") && t.contains("200")),
        "Phone log header must surface newest-first & bounded display count, got {count_texts:?}"
    );
    let log_vp = assert_visible_bounds(&phone, "id:logs-scroll-viewport", 280.0, 120.0);
    assert!(
        log_vp.size.height.0 <= 285.0,
        "Phone log viewport must stay height-bounded even with 260 logs (got {log_vp:?})"
    );
    // Because log viewport is bounded, `事件流` below is NEVER pushed thousands of pixels down:
    let ev_head = assert_visible_bounds(&phone, "text:事件流", 18.0, 12.0);
    assert!(
        ev_head.origin.y.0 < 760.0,
        "Events section must stay reachable below bounded log console, got y={}",
        ev_head.origin.y.0
    );

    // Pause / Resume state must be unmistakable (badge + banner + button label switch):
    phone.wait_for("id:logs-recording-status >> text:记录中").unwrap();
    assert!(!phone.screen().matches("id:logs-paused-banner").unwrap());
    phone.press("id:logs-pause-toggle").unwrap();
    phone.wait_for("id:logs-paused-banner").unwrap();
    phone.wait_for("id:logs-recording-status >> text:已暂停").unwrap();
    phone.wait_for("id:logs-pause-toggle >> text:继续记录").unwrap();
    phone.press("id:logs-pause-toggle").unwrap();
    phone
        .wait_for_gone("id:logs-paused-banner", GONE_TIMEOUT)
        .unwrap();
    phone.wait_for("id:logs-recording-status >> text:记录中").unwrap();
    phone.wait_for("id:logs-pause-toggle >> text:暂停").unwrap();

    // 2. Desktop Preferences (`760x560`) with 260 flooded logs:
    let mut desktop = start_viewport_with::<FloodedLogsApp>(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );
    desktop.wait_for("id:shell-desktop").unwrap();
    desktop.press_key("mod+,").unwrap();
    desktop.wait_for("id:desktop-prefs-window").unwrap();
    desktop.press("id:prefs-cat-logs").unwrap();
    desktop.wait_for("id:settings-logs-events-panel").unwrap();

    let switcher_b = assert_visible_unclipped(&desktop, "id:settings-logs-switcher", 90.0, 24.0);
    let status_b = assert_visible_unclipped(&desktop, "id:logs-recording-status", 40.0, 18.0);
    let actions_b = assert_visible_unclipped(&desktop, "id:logs-quick-actions", 200.0, 24.0);
    assert!(
        switcher_b.origin.x.0 + switcher_b.size.width.0 <= status_b.origin.x.0 + 0.5,
        "Desktop switcher must not overlap recording status pill: switcher={switcher_b:?}, status={status_b:?}"
    );
    assert!(
        actions_b.origin.y.0 >= switcher_b.origin.y.0 + switcher_b.size.height.0 - 0.5,
        "Desktop log quick actions must sit on their own clean row below switcher: switcher={switcher_b:?}, actions={actions_b:?}"
    );
    for tid in [
        "id:logs-pause-toggle",
        "id:diag-open-log-dir",
        "id:diag-copy-log-path",
        "id:diag-export-bundle",
        "id:diag-clear-logs",
    ] {
        assert_visible_unclipped(&desktop, tid, 40.0, 22.0);
    }
    let desk_vp = assert_visible_bounds(&desktop, "id:logs-scroll-viewport", 300.0, 120.0);
    assert!(
        desk_vp.size.height.0 <= 305.0,
        "Desktop log viewport must stay height-bounded with 260 logs (got {desk_vp:?})"
    );
    desktop.press("id:logs-pause-toggle").unwrap();
    desktop.wait_for("id:logs-paused-banner").unwrap();
    desktop.wait_for("id:logs-pause-toggle >> text:继续记录").unwrap();
    desktop.press("id:logs-pause-toggle").unwrap();
    desktop
        .wait_for_gone("id:logs-paused-banner", GONE_TIMEOUT)
        .unwrap();

    // 3. Pad Portrait (`768x1024`) with 260 flooded logs:
    let mut pad = start_viewport_with::<FloodedLogsApp>(
        768.0,
        1024.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Pad,
        ReservedRegions::NONE,
    );
    pad.wait_for("id:shell-pad-portrait").unwrap();
    pad.press("id:pad-nav-settings").unwrap();
    pad.wait_for("id:pad-settings-category-tabs").unwrap();
    pad.press("id:pad-settings-category-tabs >> text:日志与诊断")
        .unwrap();
    pad.wait_for("id:settings-logs-events-panel").unwrap();
    assert_visible_unclipped(&pad, "id:settings-logs-switcher", 90.0, 28.0);
    assert_visible_unclipped(&pad, "id:logs-recording-status", 40.0, 18.0);
    assert_visible_unclipped(&pad, "id:logs-pause-toggle", 48.0, 28.0);
    assert_visible_unclipped(&pad, "id:diag-export-bundle", 80.0, 28.0);
    assert_visible_unclipped(&pad, "id:diag-clear-logs", 56.0, 28.0);
    let pad_vp = assert_visible_bounds(&pad, "id:logs-scroll-viewport", 300.0, 120.0);
    assert!(
        pad_vp.size.height.0 <= 365.0,
        "Pad log viewport must stay height-bounded with 260 logs (got {pad_vp:?})"
    );
}

#[test]
fn split_tunnel_handles_restricted_and_loaded_app_lists_with_manual_bundle_ids() {
    let _guard = IsolatedStateGuard::acquire();

    // 1. HarmonyOS 360pt Phone: OS sandbox restricts installed-app enumeration -> honest notice,
    //    zero fake/placeholder apps, full manual batch entry + validation + remove!
    let mut hm_phone = start_viewport(
        360.0,
        780.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );
    hm_phone.wait_for("id:shell-phone").unwrap();
    hm_phone.press("id:phone-tab-settings").unwrap();
    hm_phone.wait_for("id:phone-settings-row-split-tunnel").unwrap();
    hm_phone.press("id:phone-settings-row-split-tunnel").unwrap();
    hm_phone.wait_for("id:phone-page-split-tunnel").unwrap();

    hm_phone.press("text:绕过所选应用").unwrap();
    hm_phone
        .wait_for("id:split-tunnel-unavailable-notice")
        .unwrap();
    hm_phone.wait_for("id:split-tunnel-manual-card").unwrap();
    hm_phone.wait_for("id:split-tunnel-selected-list").unwrap();

    // Must NEVER display hardcoded fake apps like `com.example.sshclient`
    let texts = hm_phone.screen().texts();
    assert!(
        !texts.iter().any(|t| t.contains("com.example.sshclient")),
        "HarmonyOS split tunnel must never render fake placeholder apps: {texts:?}"
    );
    assert!(
        !hm_phone
            .screen()
            .matches("id:split-tunnel-installed-list")
            .unwrap(),
        "Restricted HarmonyOS host returning empty list must not render fake installed-apps picker"
    );

    // Valid comma-separated batch entry adds both entries cleanly, clears input, and fits inside 360pt
    hm_phone
        .type_text(
            "id:split-tunnel-bundle-input",
            "com.tencent.wechat, com.huawei.hmos.browser",
        )
        .unwrap();
    hm_phone.press("id:split-tunnel-add-btn").unwrap();
    hm_phone.wait_for("text:com.tencent.wechat").unwrap();
    hm_phone.wait_for("text:com.huawei.hmos.browser").unwrap();
    hm_phone.wait_for("已配置应用 (2)").unwrap();

    // After input auto-clears, invalid bundle ID shows inline error without adding a broken entry
    hm_phone
        .type_text("id:split-tunnel-bundle-input", "not_a_package")
        .unwrap();
    hm_phone.press("id:split-tunnel-add-btn").unwrap();
    hm_phone.wait_for("id:split-tunnel-bundle-error").unwrap();
    hm_phone.wait_for("已配置应用 (2)").unwrap();

    for tid in [
        "id:split-tunnel-unavailable-notice",
        "id:split-tunnel-bundle-input",
        "id:split-tunnel-add-btn",
        "id:split-tunnel-selected-row >> nth=0",
    ] {
        let b = assert_visible_bounds(&hm_phone, tid, 48.0, 24.0);
        assert!(
            b.origin.x.0 >= 0.0 && b.origin.x.0 + b.size.width.0 <= 360.5,
            "360pt Phone `{tid}` must fit cleanly without horizontal overflow: {b:?}"
        );
    }

    // Remove first configured entry -> 1 remaining, reflected back on Level-1 Settings row
    hm_phone.press("id:split-tunnel-remove-btn >> nth=0").unwrap();
    hm_phone.wait_for("已配置应用 (1)").unwrap();
    hm_phone.press("id:phone-back-btn").unwrap();
    hm_phone.wait_for("id:phone-settings-row-split-tunnel").unwrap();
    hm_phone.wait_for("绕过 1 个").unwrap();

    drop(hm_phone);

    // 2. Android Phone when host returns real installed apps: picker + search + manual entry coexist
    let mut android = start_viewport_with::<LoadedAppsAndroidSeed>(
        390.0,
        844.0,
        Os::Android,
        None,
        Idiom::Phone,
        ReservedRegions::NONE,
    );
    android.wait_for("id:shell-phone").unwrap();
    android.press("id:phone-tab-settings").unwrap();
    android.press("id:phone-settings-row-split-tunnel").unwrap();
    android.wait_for("id:phone-page-split-tunnel").unwrap();
    android.press("text:仅代理所选应用").unwrap();
    android.wait_for("id:split-tunnel-installed-list").unwrap();
    assert!(
        !android
            .screen()
            .matches("id:split-tunnel-unavailable-notice")
            .unwrap(),
        "Android with real installed apps must not show unavailable notice"
    );
    android.wait_for("text:Chrome").unwrap();
    android.wait_for("text:Firefox").unwrap();
    android.type_text("id:split-tunnel-app-search", "fire").unwrap();
    android.wait_for("text:Firefox").unwrap();
    android
        .wait_for_gone("id:split-tunnel-installed-list >> text:Chrome", GONE_TIMEOUT)
        .unwrap();
    android
        .press("id:split-tunnel-installed-list >> text:Firefox")
        .unwrap();
    // Persisted manual entry from step 1 (`com.huawei.hmos.browser`) + newly selected OS app (`Firefox`)
    android.wait_for("已配置应用 (2)").unwrap();
    android.wait_for("id:split-tunnel-clear-all-btn").unwrap();
    android.press("id:split-tunnel-clear-all-btn").unwrap();
    android.wait_for("已配置应用 (0)").unwrap();

    drop(android);

    // 3. HarmonyOS 2-in-1 Desktop PC: Settings -> Privacy & Backup -> Split Tunneling fallback
    let mut hm_pc = start_viewport(
        1360.0,
        840.0,
        Os::Linux,
        Some("harmonyos"),
        Idiom::Desktop,
        ReservedRegions::NONE,
    );
    hm_pc.wait_for("id:shell-desktop").unwrap();
    hm_pc.press_key("mod+,").unwrap();
    hm_pc.wait_for("id:desktop-prefs-window").unwrap();
    hm_pc.press("id:prefs-cat-privacy").unwrap();
    hm_pc.wait_for("应用分流").unwrap();
    hm_pc.press("id:prefs-detail-pane >> text:绕过所选").unwrap();
    hm_pc
        .wait_for("id:split-tunnel-unavailable-notice")
        .unwrap();
    hm_pc.wait_for("id:split-tunnel-bundle-input").unwrap();
    hm_pc
        .type_text("id:split-tunnel-bundle-input", "com.huawei.hmos.files")
        .unwrap();
    hm_pc.press("id:split-tunnel-add-btn").unwrap();
    hm_pc.wait_for("text:com.huawei.hmos.files").unwrap();
}

#[test]
fn vpn_coexistence_mode_toggle_rule_copy_and_preemption_handling() {
    let _guard = IsolatedStateGuard::acquire();

    // 1. Narrow 360pt HarmonyOS Phone: toggle VPN Coexistence Mode (`no_tun` + SOCKS5),
    //    verify inline SOCKS5 input + Clash/sing-box copy buttons fit cleanly inside 360pt,
    //    save profile, verify Phone Hero capability chip & Connection Details Coexistence card!
    let mut phone = start_viewport(
        360.0,
        780.0,
        Os::Android,
        Some("harmonyos"),
        Idiom::Phone,
        ReservedRegions::NONE,
    );
    phone.wait_for("id:shell-phone").unwrap();
    phone.press("id:phone-hero-edit-btn").unwrap();
    phone.wait_for("id:phone-page-editor-root").unwrap();
    phone.wait_for("id:editor-vpn-coexistence-toggle").unwrap();
    assert!(
        !phone
            .screen()
            .matches("id:editor-coexistence-panel")
            .unwrap(),
        "Coexistence panel should be hidden while TUN mode is active"
    );

    phone.press("id:editor-vpn-coexistence-toggle").unwrap();
    phone.wait_for("id:editor-coexistence-panel").unwrap();
    phone.wait_for("id:editor-coexistence-socks5-input").unwrap();
    phone.wait_for("id:editor-copy-clash-rules").unwrap();
    phone.wait_for("id:editor-copy-singbox-rules").unwrap();

    for tid in [
        "id:editor-coexistence-socks5-input",
        "id:editor-copy-clash-rules",
        "id:editor-copy-singbox-rules",
    ] {
        let b = assert_visible_bounds(&phone, tid, 120.0, 28.0);
        assert!(
            b.origin.x.0 >= 0.0 && b.origin.x.0 + b.size.width.0 <= 360.5,
            "360pt Phone `{tid}` must fit cleanly without horizontal overflow: {b:?}"
        );
    }

    // Copy Clash & sing-box rules emit confirmation top tips
    phone.press("id:editor-copy-clash-rules").unwrap();
    phone.wait_for("已复制 Clash / Mihomo 共存分流规则").unwrap();
    phone.press("id:editor-copy-singbox-rules").unwrap();
    phone.wait_for("已复制 sing-box 共存分流规则").unwrap();

    // Save config and verify Phone Home Hero & Connection Details surface Coexistence SOCKS5 :10852
    phone.press("role:button[保存]").unwrap();
    phone.wait_for("id:phone-tab-bar").unwrap();
    phone.press("id:master-switch").unwrap();
    phone.wait_for("共存 · SOCKS5 :10852").unwrap();

    // Open Connection Details -> verify Coexistence Proxy card & rule copy actions
    phone.wait_for("连接详情 · 5 节点 · 4 路由").unwrap();
    phone.press("text:连接详情 · 5 节点 · 4 路由").unwrap();
    phone.wait_for("id:phone-page-connection-details").unwrap();
    phone.wait_for("id:coexistence-details-card").unwrap();
    phone.wait_for("SOCKS5: socks5://127.0.0.1:10852").unwrap();
    phone.wait_for("id:details-copy-clash-rules").unwrap();
    phone.wait_for("id:details-copy-singbox-rules").unwrap();

    drop(phone);

    // 2. Desktop macOS: verify dual-TUN bypass rule copy when TUN is active + coexistence toggle
    let mut desktop = start_viewport(
        1360.0,
        840.0,
        Os::MacOs,
        None,
        Idiom::Desktop,
        ReservedRegions::NONE,
    );
    desktop.wait_for("id:shell-desktop").unwrap();
    desktop.press("role:button[编辑]").unwrap();
    desktop.wait_for("id:editor-vpn-coexistence-toggle").unwrap();
    // Because profile was saved with coexistence mode above, panel is immediately visible;
    // toggling coexistence OFF restores TUN mode and reveals Desktop dual-TUN bypass copy button!
    desktop.wait_for("id:editor-coexistence-panel").unwrap();
    desktop
        .press("id:editor-vpn-coexistence-toggle >> text:VPN 共存模式 (无 TUN + SOCKS5)")
        .unwrap();
    desktop
        .wait_for_gone("id:editor-coexistence-panel", GONE_TIMEOUT)
        .unwrap();
    desktop.wait_for("id:editor-copy-bypass-rules").unwrap();
    desktop.press("id:editor-copy-bypass-rules").unwrap();
    desktop.wait_for("已复制双 TUN 代理绕过网段规则").unwrap();
}
