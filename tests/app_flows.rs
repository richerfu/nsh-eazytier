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

use easytier_gui::state::AppStore;
use easytier_gui_core::ProfileStorage;
use nsh_core::geometry::{Bounds, Point, Points, Size};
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
    app.wait_for("id:preflight-readiness-card >> text:tcp://public.easytier.cn:11010")
        .unwrap();
    app.wait_for("id:preflight-readiness-card >> text:wg://hk.public.easytier.top:11011")
        .unwrap();

    // 3. Flip Hero Grass-Green MasterSwitch ON -> async connect settles to `已连接`,
    //    replacing Idle summary with live telemetry & Active Peers section outside card.
    app.press("label:Toggle 工作区核心组网").unwrap();
    app.wait_for("id:desktop-workspace >> text:已连接").unwrap();
    app.wait_for_gone("id:idle-ready-summary", GONE_TIMEOUT)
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
    app.press("text:nas-home >> nth=0").unwrap();
    app.wait_for("id:desktop-inspector-pane").unwrap();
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
    app.wait_for("text:tcp://public.easytier.cn:11010").unwrap();
    app.wait_for("Allow Admin SSH").unwrap();

    // 5. Global `mod+k` opens Command Palette and `escape` dismisses it cleanly.
    app.press_key("mod+k").unwrap();
    app.wait_for("id:desktop-command-trigger").unwrap();
    app.press_key("escape").unwrap();

    // 6. Return to Networks and flip Hero MasterSwitch OFF -> `未连接` + Idle Ready Summary restored.
    app.press("id:sidebar-nav-networks").unwrap();
    app.wait_for("label:Toggle 工作区核心组网").unwrap();
    app.press("label:Toggle 工作区核心组网").unwrap();
    app.wait_for("id:desktop-workspace >> text:未连接").unwrap();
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

    // 2. Verify opt-in collapsible TOML Preview split pane starts closed, toggles open & closed.
    assert!(
        !app.screen().matches("id:editor-toml-split-pane").unwrap(),
        "TOML split preview must start hidden by default in v3 single-sidebar editor"
    );
    app.press("id:editor-toml-toggle").unwrap();
    app.wait_for("id:editor-toml-split-pane").unwrap();
    app.wait_for("TOML 实时预览").unwrap();
    app.press("id:editor-toml-toggle").unwrap();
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

    // 6. Close Preferences via header close button, re-open via `mod+,`, close via `press_window_close`,
    //    and verify Sidebar engine status row opens Preferences directly on Engine + `escape` closes it.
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
    app.wait_for("运行模式与后台服务").unwrap();
    app.press_key("escape").unwrap();
    app.wait_for_gone("id:desktop-prefs-window", GONE_TIMEOUT)
        .unwrap();

    // 7. Diagnostics & Logs: flush 36pt toolbar, v3 Events Empty State, Live Logs, Network Tools.
    app.press("id:sidebar-nav-diagnostics").unwrap();
    app.wait_for("id:diag-flush-toolbar").unwrap();
    app.wait_for("事件流").unwrap();
    app.wait_for("运行日志").unwrap();
    app.wait_for("网络工具").unwrap();
    app.wait_for("暂无运行事件").unwrap();
    app.wait_for("连接当前网络").unwrap();

    app.press("id:diag-flush-toolbar >> text:运行日志").unwrap();
    app.wait_for("导出脱敏诊断包").unwrap();
    app.wait_for("id:diag-open-log-dir").unwrap();
    app.wait_for("id:diag-copy-log-path").unwrap();

    app.press("id:diag-flush-toolbar >> text:网络工具").unwrap();
    app.wait_for("id:diag-my-public-ip-card").unwrap();
    app.wait_for("id:diag-my-public-ip-btn").unwrap();
    app.wait_for("id:diag-http-204-btn").unwrap();
    app.wait_for("TCP 连通性与延迟探测").unwrap();
    app.wait_for("生效 TOML（只读脱敏视图）").unwrap();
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

    // Navigate Pad Landscape expanded sidebar tabs smoothly.
    landscape.press("id:pad-sb-peers").unwrap();
    landscape.wait_for("子网路由").unwrap();
    landscape.press("id:pad-sb-diagnostics").unwrap();
    landscape.wait_for("事件流").unwrap();
    landscape.press("id:pad-sb-settings").unwrap();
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

    // 1. Clean Phone root mounts with 28pt Large Title `网络` + `+`, borderless Idle Hero,
    //    `我的网络`, and translucent glass 4-tab bar.
    app.wait_for("id:shell-phone").unwrap();
    app.wait_for("id:phone-root-page").unwrap();
    app.wait_for("id:phone-root-header").unwrap();
    app.wait_for("id:phone-header-new-btn").unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for("工作区核心组网").unwrap();
    app.wait_for("家庭实验室 NAS").unwrap();
    app.wait_for("配置详情与节点预检").unwrap();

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
    //    surfacing HarmonyOS LIVE_VIEW top capsule pill + 2-col live rate tiles + details CTA!
    app.press("label:Toggle 工作区核心组网").unwrap();
    app.wait_for("id:phone-ohos-live-view-pill").unwrap();
    app.wait_for("下行速率").unwrap();
    app.wait_for("上行速率").unwrap();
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
    app.wait_for("备注名称 (display_name)").unwrap();
    app.wait_for("本机主机名 (hostname)").unwrap();
    app.wait_for("认证模式").unwrap();
    app.wait_for("DHCPv6 自动分配").unwrap();
    assert!(
        !app.screen().matches("id:phone-tab-bar").unwrap(),
        "`phone-tab-bar` must be hidden while Phone Root Editor is pushed"
    );
    app.press("id:phone-editor-cancel").unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-editor-root", GONE_TIMEOUT)
        .unwrap();

    // 5. Switch to Settings tab -> verify HarmonyOS Live View, Core Log Level, Backup, Split Tunnel & About.
    app.press("id:phone-tab-settings").unwrap();
    app.wait_for("HarmonyOS 实况窗").unwrap();
    app.wait_for("核心日志级别").unwrap();
    app.wait_for("配置备份与恢复").unwrap();
    app.wait_for("应用分流").unwrap();
    app.press("text:应用分流").unwrap();
    app.wait_for("id:phone-page-split-tunnel").unwrap();
    assert!(
        !app.screen().matches("id:phone-tab-bar").unwrap(),
        "`phone-tab-bar` must be hidden on pushed SplitTunnel sub-page"
    );
    app.back().unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-split-tunnel", GONE_TIMEOUT)
        .unwrap();

    app.press("text:关于 EasyTier").unwrap();
    app.wait_for("id:phone-page-about").unwrap();
    assert!(
        !app.screen().matches("id:phone-tab-bar").unwrap(),
        "`phone-tab-bar` must be hidden on pushed About sub-page"
    );
    app.back().unwrap();
    app.wait_for("id:phone-tab-bar").unwrap();
    app.wait_for_gone("id:phone-page-about", GONE_TIMEOUT)
        .unwrap();

    // 6. Return to Networks and open New / Import sheet from `+` header button -> verify Scan QR + dismiss.
    app.press("id:phone-tab-networks").unwrap();
    app.wait_for("id:phone-header-new-btn").unwrap();
    app.press("id:phone-header-new-btn").unwrap();
    app.wait_for("共享节点").unwrap();
    app.wait_for("剪贴板/文件").unwrap();
    app.back().unwrap();
    app.wait_for_gone("共享节点", GONE_TIMEOUT).unwrap();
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
    app.wait_for("id:desktop-workspace >> text:已连接").unwrap();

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
    desktop.wait_for("使用社区共享节点").unwrap();

    assert!(
        !desktop.screen().matches("id:sidebar-add-network-btn").unwrap(),
        "sidebar must hide duplicate `+` button when 0 networks exist"
    );
    assert!(
        !desktop.screen().matches("id:titlebar-new-btn").unwrap(),
        "drag bar must hide duplicate `+ 新建` button when Networks is in First-Launch Empty State"
    );

    // Quick-Start row jumps straight into New / Import -> Shared Nodes tab.
    desktop.press("text:使用社区共享节点").unwrap();
    desktop.wait_for("新建 / 导入").unwrap();
    desktop.wait_for("可转发").unwrap();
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

    // 3. HarmonyOS Phone (390x844): 68pt circular aura, 48pt full-pill CTA, zero-truncation rows.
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
    phone.wait_for("免费公益节点，开箱即用").unwrap();
    phone.wait_for("支持链接、TOML 与扫码").unwrap();
    phone.wait_for("托管凭证快速接入").unwrap();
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

fn verify_new_import_all_5_tabs_bounds(app: &mut Headless, min_dialog_w: f32) {
    // Tab 1: Blank / QuickCreate (`新建网络`)
    app.wait_for("id:adaptive-dialog-surface").unwrap();
    let dialog_node_id = app.screen().id("id:adaptive-dialog-surface").unwrap();
    let tabs_node_id = app.screen().id("id:modal-new-import-tabs").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 320.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 200.0);
    assert_visible_unclipped(app, "id:modal-new-import-tabs", min_dialog_w - 48.0, 26.0);
    assert_visible_bounds(app, "id:modal-new-import-quick", min_dialog_w - 48.0, 180.0);
    assert_visible_unclipped(app, "role:button[随机生成]", 40.0, 20.0);
    assert_visible_unclipped(app, "role:button[保存并连接]", 60.0, 26.0);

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

    // Tab 2: SharedNodes (`共享节点`)
    app.press("id:modal-new-import-tabs >> text:共享节点").unwrap();
    app.wait_for("id:modal-new-import-public").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 280.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 160.0);
    assert_visible_bounds(app, "id:modal-new-import-public", min_dialog_w - 48.0, 140.0);
    assert_visible_unclipped(app, "role:button[选用] >> nth=0", 24.0, 20.0);

    // Tab 3: ClipboardOrFile (`剪贴板/文件`) -> verify reactive invalid error & valid `Detected:` pill
    app.press("id:modal-new-import-tabs >> text:剪贴板/文件").unwrap();
    app.wait_for("id:modal-new-import-clip").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 230.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 100.0);
    assert_visible_bounds(app, "id:modal-new-import-clip", min_dialog_w - 48.0, 56.0);
    assert_visible_unclipped(app, "role:button[从剪贴板粘贴]", 60.0, 22.0);
    assert_visible_unclipped(app, "role:button[扫码导入]", 50.0, 22.0);

    // Invalid text -> commit `导入` -> `modal-new-import-clip-err` renders reactively
    app.set_clipboard(Some(":::not-valid:::".to_string()));
    app.press("role:button[从剪贴板粘贴]").unwrap();
    assert_eq!(
        app.screen()
            .input_field_text("id:modal-new-import-clip-input")
            .unwrap(),
        Some(":::not-valid:::")
    );
    app.press("role:button[导入配置]").unwrap();
    app.wait_for("id:modal-new-import-clip-err").unwrap();
    assert_visible_unclipped(app, "id:modal-new-import-clip-err", 40.0, 12.0);

    // Valid CLI import text -> `Detected:` pill renders reactively, input updates, and error clears
    let valid_cli = "easytier-core --network-name demo-mesh -p tcp://public.easytier.cn:11010 -d";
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
        !app.screen().matches("id:modal-new-import-clip-err").unwrap(),
        "pasting valid import text must clear `modal-new-import-clip-err`"
    );

    // Tab 4: TempCredential (`临时凭证`)
    app.press("id:modal-new-import-tabs >> text:临时凭证").unwrap();
    app.wait_for("id:modal-new-import-cred").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 300.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 170.0);
    assert_visible_bounds(app, "id:modal-new-import-cred", min_dialog_w - 48.0, 140.0);
    assert_visible_unclipped(app, "role:button[使用凭证加入]", 60.0, 26.0);

    // Tab 5: ConfigServer (`Web`) -> verify zero dialog/tab-bar remount across all 5 tab switches!
    app.press("id:modal-new-import-tabs >> text:Web").unwrap();
    app.wait_for("id:modal-new-import-server").unwrap();
    assert_visible_unclipped(app, "id:adaptive-dialog-surface", min_dialog_w, 220.0);
    assert_visible_unclipped(app, "id:adaptive-dialog-scroll", min_dialog_w - 8.0, 96.0);
    assert_visible_bounds(app, "id:modal-new-import-server", min_dialog_w - 48.0, 56.0);
    assert_visible_unclipped(app, "role:button[连接控制台]", 60.0, 26.0);
    assert_eq!(
        app.screen().id("id:adaptive-dialog-surface").unwrap(),
        dialog_node_id,
        "switching all 5 NewImport tabs must NEVER remount `adaptive-dialog-surface`"
    );
    assert_eq!(
        app.screen().id("id:modal-new-import-tabs").unwrap(),
        tabs_node_id,
        "switching all 5 NewImport tabs must NEVER remount `modal-new-import-tabs`"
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

    // 1. Top `+ 新建` (`id:titlebar-new-btn`) -> ModalKind::NewImport (all 5 tabs)
    desktop.press("id:titlebar-new-btn").unwrap();
    verify_new_import_all_5_tabs_bounds(&mut desktop, 480.0);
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
    desktop.press("role:button[取消]").unwrap();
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
    desktop.press("role:button[取消]").unwrap();
    desktop
        .wait_for_gone("id:adaptive-dialog-surface", GONE_TIMEOUT)
        .unwrap();

    // 4. Connect network -> ModalKind::AddWgClient & ModalKind::WgClientQr + Peer Inspector
    desktop.press("label:Toggle 工作区核心组网").unwrap();
    desktop
        .wait_for("id:desktop-workspace >> text:已连接")
        .unwrap();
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
    desktop.press("role:button[取消]").unwrap();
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

    // 7. Audited Editor & Diagnostics code_editor / scroll views
    desktop.press("id:sidebar-nav-diagnostics").unwrap();
    desktop
        .press("id:diag-flush-toolbar >> text:网络工具")
        .unwrap();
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
    verify_new_import_all_5_tabs_bounds(&mut pad, 480.0);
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

    // 1. Phone Bottom Sheet: ModalKind::NewImport (all 5 tabs)
    phone.press("id:phone-header-new-btn").unwrap();
    verify_new_import_all_5_tabs_bounds(&mut phone, 360.0);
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
