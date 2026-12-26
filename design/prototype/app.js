/* ============================================================================
 * EasyTier GUI (NSH 0.11.0) — 3-Device Interactive Prototype Controller
 * - Exact NSH 0.11.0 Button/Control Sizing, Finishes & Primary Restraint
 * - Ground-Up Mobile-Native Phone Architecture (NavStack + Inset Grouped Lists + Bottom Sheets)
 * - Crease-Safe Tablet/Foldable Split + Desktop Window v2 / Sidebar / DataTable / Inspector
 * ============================================================================ */

(function () {
  'use strict';

  const deepClone = (obj) => JSON.parse(JSON.stringify(obj));

  const state = {
    device: 'desktop', // 'desktop' | 'tablet' | 'phone'
    tabletOrientation: 'landscape', // 'landscape' (1024x768) | 'portrait' (820x1024)
    showCrease: false,
    theme: 'light', // 'light' | 'dark'
    accent: 'grass', // 'grass' (NSH Grass-Green default) | 'neutral' (monochrome)
    dataMode: 'populated', // 'populated' | 'idle' | 'empty'
    platform: 'desktop', // 'desktop' | 'harmonyos'
    lang: 'zh', // 'zh' | 'en'
    density: 'standard', // 'compact' | 'standard' | 'comfortable'
    sidebarCollapsed: false,
    railExpanded: false,

    view: 'networks', // 'networks' | 'peers' | 'editor' | 'diagnostics' | 'settings'
    peersSubtab: 'peers', // 'peers' | 'routes' | 'portal' | 'connectors'
    editorTab: 'basic', // 'basic' | 'routing' | 'transport' | 'acl' | 'toml'
    editorTomlSplit: false,
    diagSubtab: 'events', // 'events' | 'logs' | 'tools'
    settingsTab: 'general', // 'general' | 'engine' | 'privacy' | 'about'
    preferencesOpen: false, // Dedicated 760x560 macOS Preferences child window on Desktop!

    preflightStatus: 'idle', // 'idle' | 'testing' | 'done'
    preflightNetId: null,
    preflightResults: [],

    // Native Mobile NavStack (Phone only — hides bottom TabBar when non-empty!)
    // Entry: { page: 'connDetail'|'peerDetail'|'connectorsAcl'|'editorRoot'|'editorNodes'|'editorRouting'|'editorTransport'|'editorAcl'|'editorToml'|'splitTunneling'|'aboutPage', peerId?: string }
    phoneStack: [],

    networks: deepClone(window.ET_INITIAL_NETWORKS),
    selectedNetId: 'net-prod-hq',
    editorDraft: null,
    editorDirty: false,
    editorIsNew: false,
    showSecretInEditor: false,

    peers: deepClone(window.ET_PEERS),
    subnetRoutes: deepClone(window.ET_SUBNET_ROUTES),
    connectors: deepClone(window.ET_CONNECTORS),
    peerFilter: 'all',
    peerSearch: '',
    selectedPeerId: null,

    portalClients: deepClone(window.ET_PORTAL_CLIENTS),
    selectedWgClientId: 'wg-1',
    newWgName: '',
    newWgGroup: 'office',

    events: deepClone(window.ET_EVENTS),
    expandedEvents: {},
    logs: deepClone(window.ET_LOGS),
    logSearch: '',
    logLevels: { ERROR: true, WARN: true, INFO: true, DEBUG: true, TRACE: false },
    logSource: 'All',
    logsPaused: false,

    dnsQueryInput: 'sz-nas-pve.et.net',
    probeTarget: 'bj-office-gw (10.126.126.2)',
    toolResults: {
      dns: '10.126.126.20 · via 100.100.100.101 · 3.2 ms (A record, TTL 60s)',
      conn: null,
      stun: null
    },

    privacyVault: false,
    liveViewEnabled: true,
    liveViewExpanded: false,
    autoReconnect: true,
    desktopEngineMode: 'service',
    closeToTray: true,
    launchAtLogin: true,
    hideDock: false,
    configServerUrl: 'udp://config-server.easytier.cn:22020/studio',
    remoteRpcAddr: 'tcp://127.0.0.1:15999',
    splitTunnelApps: [
      { id: 'wx', nameZh: '微信 WeChat', nameEn: 'WeChat', mode: 'bypass' },
      { id: 'br', nameZh: '系统浏览器', nameEn: 'Browser', mode: 'proxy' },
      { id: 'rdp', nameZh: '远程桌面 RDP', nameEn: 'Remote Desktop', mode: 'proxy' },
      { id: 'ssh', nameZh: 'SSH 终端', nameEn: 'SSH Terminal', mode: 'proxy' },
      { id: 'oa', nameZh: '企业内网 OA', nameEn: 'Corp Intranet', mode: 'proxy' }
    ],
    showAdvancedOhos: false,

    // Floating Overlays / Bottom Sheets & Progressive Disclosure
    // activeModal: null | 'newImport' | 'share' | 'addWgClient' | 'switchConfirm' | 'deleteConfirm'
    //            | 'phoneNetActions' | 'phoneSaveRunning' | 'phoneWgQr' | 'picker'
    heroDetailsExpanded: false,
    heroMenuOpen: false,
    heroMenuActiveIdx: 0,
    activeModal: null,
    pickerKind: null, // 'theme' | 'lang' | 'density' | 'cipher' | 'compress' | 'logSource'
    switchPendingNetId: null,
    deletePendingNetId: null,
    shareTab: 'uri',
    shareStripLocal: true,
    newImportTab: 'public',
    clipboardText: 'easytier://join?name=dev-sandbox&secret=et_dev_8841&peer=tcp%3A%2F%2Fpublic.easytier.cn%3A11010&algo=aes-256-gcm',
    cmdOpen: false,
    cmdQuery: '',
    cmdActiveIdx: 0,
    trayOpen: false,
    toasts: []
  };

  let lastOverlayTriggerSel = '';
  let initialOpenMenu = false;

  /* ------------------------------------------------------------------------
   * Core Helpers
   * ------------------------------------------------------------------------ */
  const t = (key) => {
    const dict = window.ET_I18N[state.lang] || window.ET_I18N.zh;
    return dict[key] !== undefined ? dict[key] : key;
  };

  const stateLabel = (st) => {
    const dict = window.ET_I18N[state.lang] || window.ET_I18N.zh;
    return (dict.stateLabels && dict.stateLabels[st]) || st;
  };

  const esc = (s) => String(s == null ? '' : s)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');

  const getSelectedNet = () => state.networks.find(n => n.id === state.selectedNetId) || state.networks[0] || null;
  const getActiveNetworks = () => state.networks.filter(n => ['connected', 'degraded', 'reconnecting', 'stale'].includes(n.status));

  function clearAllNetTimers() {
    netTimers.forEach((arr) => arr.forEach(id => clearTimeout(id)));
    netTimers.clear();
  }

  function setDataMode(mode) {
    if (!['populated', 'idle', 'empty'].includes(mode)) return;
    clearAllNetTimers();
    closeHeroMenu(false);
    closeHelpPopover();
    state.dataMode = mode;
    state.activeModal = null;
    state.cmdOpen = false;
    state.trayOpen = false;
    state.selectedPeerId = null;
    state.phoneStack = [];
    state.preflightStatus = 'idle';
    state.preflightNetId = null;
    state.preflightResults = [];
    state.peerSearch = '';
    state.peerFilter = 'all';
    state.logSearch = '';

    if (mode === 'empty') {
      state.networks = [];
      state.selectedNetId = null;
      state.editorDraft = null;
      state.editorDirty = false;
      state.editorIsNew = false;
      state.peers = [];
      state.subnetRoutes = [];
      state.connectors = [];
      state.portalClients = [];
      state.events = [];
      state.logs = [];
      if (state.view === 'editor') state.view = 'networks';
    } else if (mode === 'idle') {
      state.networks = deepClone(window.ET_INITIAL_NETWORKS).map(n => ({
        ...n,
        status: 'disconnected',
        uptimeSec: 0,
        rxMbps: 0,
        txMbps: 0,
        p2pCount: 0,
        relayCount: 0,
        rxSeries: Array(20).fill(0),
        txSeries: Array(20).fill(0)
      }));
      state.selectedNetId = state.networks[0].id;
      state.peers = [];
      state.subnetRoutes = [];
      state.connectors = [];
      state.portalClients = deepClone(window.ET_PORTAL_CLIENTS);
      state.events = [];
      state.logs = [];
      if (state.view === 'editor') state.editorDraft = deepClone(state.networks[0]);
    } else {
      state.networks = deepClone(window.ET_INITIAL_NETWORKS);
      state.selectedNetId = 'net-prod-hq';
      state.peers = deepClone(window.ET_PEERS);
      state.subnetRoutes = deepClone(window.ET_SUBNET_ROUTES);
      state.connectors = deepClone(window.ET_CONNECTORS);
      state.portalClients = deepClone(window.ET_PORTAL_CLIENTS);
      state.events = deepClone(window.ET_EVENTS);
      state.logs = deepClone(window.ET_LOGS);
      if (state.platform === 'harmonyos') enforceHarmonySingleTun('net-prod-hq');
      if (state.view === 'editor') state.editorDraft = deepClone(getSelectedNet());
    }
    syncPlatformHostnames();
  }

  function runPreflight(netId) {
    const net = state.networks.find(n => n.id === netId);
    if (!net) return;
    state.preflightStatus = 'testing';
    state.preflightNetId = net.id;
    state.preflightResults = [];
    renderAll();

    setTimeout(() => {
      const peers = (net.peers && net.peers.length)
        ? net.peers
        : [{ url: net.stunServers || 'stun.easytier.cn:3478', pubkey: '' }];
      state.preflightResults = peers.map((p, idx) => {
        const isTimeout = p.url.includes('198.51.100.');
        return {
          url: p.url,
          ok: !isTimeout,
          rtt: isTimeout ? 'timeout (2s)' : `${(16.2 + idx * 9.4 + Math.random() * 4).toFixed(1)} ms`
        };
      });
      state.preflightStatus = 'done';
      renderAll();
    }, 450);
  }

  function getV2Ctx() {
    return {
      state, t, stateLabel, esc, maskIp,
      getSelectedNet, getActiveNetworks, isNetRunning, isNetBusy,
      isFoldCreaseSplit, formatUptime, formatRate, modKey,
      renderSwitch, renderCheckbox, renderMasterSwitchCluster,
      renderStatusBanner, renderThroughputSvg, renderQuickNetBtn,
      renderProfileCards, renderActivePeersPreview, helpBtn
    };
  }

  const AUTO_HOSTNAMES = new Set(['macbook-m4-pro', 'mate70-pro-ohos', 'mate-x6-fold', 'matebook-ohos-2in1']);
  const getLocalHostname = () => {
    if (state.platform === 'harmonyos') {
      if (state.device === 'phone') return 'mate70-pro-ohos';
      if (state.device === 'tablet') return 'mate-x6-fold';
      return 'matebook-ohos-2in1';
    }
    return 'macbook-m4-pro';
  };
  const modKey = () => (state.platform === 'harmonyos' ? 'Ctrl+' : '⌘');
  const isFoldCreaseSplit = () => state.device === 'tablet' && state.tabletOrientation === 'landscape' && state.showCrease;

  function syncPlatformHostnames() {
    const localHost = getLocalHostname();
    state.networks.forEach(n => {
      if (!n.hostname || AUTO_HOSTNAMES.has(n.hostname)) n.hostname = localHost;
    });
    if (state.editorDraft && (!state.editorDraft.hostname || AUTO_HOSTNAMES.has(state.editorDraft.hostname))) {
      state.editorDraft.hostname = localHost;
    }
    const localPeer = state.peers.find(p => p.id === 'p-local');
    if (localPeer) {
      localPeer.hostname = localHost;
      localPeer.tags = state.platform === 'harmonyos' ? ['Local', 'HarmonyOS'] : ['Local'];
    }
    const swappedPeer = state.peers.find(p => p.id === 'p-mate70');
    if (swappedPeer) {
      if (state.platform === 'harmonyos') {
        swappedPeer.hostname = 'macbook-m4-pro';
        swappedPeer.tags = ['macOS'];
      } else {
        swappedPeer.hostname = 'mate70-pro-ohos';
        swappedPeer.tags = ['HarmonyOS'];
      }
    }
  }

  const formatUptime = (sec) => {
    if (!sec || sec <= 0) return '00:00:00';
    const h = Math.floor(sec / 3600);
    const m = Math.floor((sec % 3600) / 60);
    const s = sec % 60;
    return [h, m, s].map(v => String(v).padStart(2, '0')).join(':');
  };

  const formatRate = (mbps) => {
    if (!mbps || mbps <= 0) return '0.00 MB/s';
    if (mbps < 1) return `${(mbps * 1024).toFixed(0)} KB/s`;
    return `${mbps.toFixed(2)} MB/s`;
  };

  const maskIp = (v) => window.etMaskIp(v, state.privacyVault);

  let toastSeq = 1;
  function showToast(msg, tone = 'info') {
    const id = toastSeq++;
    state.toasts = [...state.toasts.slice(-2), { id, msg, tone }];
    renderToasts();
    setTimeout(() => {
      state.toasts = state.toasts.filter(x => x.id !== id);
      renderToasts();
    }, 2600);
  }

  function copyText(text, label) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).catch(() => {});
    }
    showToast(state.lang === 'zh' ? `已复制 ${label}` : `Copied ${label}`, 'connected');
  }

  function pushPhone(page, extra = {}) {
    state.phoneStack = [...state.phoneStack, { page, ...extra }];
    renderAll();
  }

  function popPhone() {
    if (state.phoneStack.length > 0) {
      state.phoneStack = state.phoneStack.slice(0, -1);
      renderAll();
    }
  }

  /* ------------------------------------------------------------------------
   * URL Parameter Initialization
   * ------------------------------------------------------------------------ */
  function applyUrlParams() {
    const p = new URLSearchParams(window.location.search);
    const dev = p.get('device');
    if (['desktop', 'tablet', 'phone'].includes(dev)) state.device = dev;
    const tm = p.get('tabletMode');
    if (['landscape', 'portrait'].includes(tm)) state.tabletOrientation = tm;
    if (p.get('crease') === '1') state.showCrease = true;
    const th = p.get('theme');
    if (['light', 'dark'].includes(th)) state.theme = th;
    const ac = p.get('accent');
    if (ac === 'neutral') state.accent = 'neutral';
    else if (ac === 'grass' || ac === 'citrus') state.accent = 'grass';
    const pl = p.get('platform');
    if (['desktop', 'harmonyos'].includes(pl)) {
      state.platform = pl;
      if (pl === 'harmonyos') enforceHarmonySingleTun('net-prod-hq');
    }
    const ln = p.get('lang');
    if (['zh', 'en'].includes(ln)) state.lang = ln;
    const dm = p.get('data');
    if (['populated', 'idle', 'empty'].includes(dm)) {
      setDataMode(dm);
    }
    if (p.get('standalone') === '1' && state.peers.length > 0) {
      state.peers = state.peers.slice(0, 1);
    }
    const stab = p.get('settingsTab');
    if (['general', 'engine', 'privacy', 'about'].includes(stab)) state.settingsTab = stab;
    if (p.get('tomlSplit') === '1') state.editorTomlSplit = true;
    const vw = p.get('view');
    if (['networks', 'peers', 'editor', 'diagnostics', 'settings'].includes(vw)) {
      const selNet = getSelectedNet();
      if (vw === 'settings' && state.device === 'desktop') {
        state.view = 'networks';
        state.preferencesOpen = true;
      } else if (vw === 'editor' && selNet && state.device === 'phone') {
        state.editorDraft = deepClone(selNet);
        state.phoneStack = [{ page: 'editorRoot' }];
      } else if (vw === 'editor' && selNet) {
        state.view = vw;
        state.editorDraft = deepClone(selNet);
      } else if (vw !== 'editor') {
        state.view = vw;
      }
    }
    const sub = p.get('subtab');
    if (sub) {
      if (state.view === 'peers') state.peersSubtab = sub;
      if (state.view === 'editor') state.editorTab = sub;
      if (state.view === 'diagnostics') state.diagSubtab = sub;
    }
    const pp = p.get('phonePage');
    if (pp && state.device === 'phone') {
      const selNet = getSelectedNet();
      if (pp.startsWith('editor') && selNet) {
        state.editorDraft = deepClone(selNet);
        state.phoneStack = pp === 'editorRoot' ? [{ page: 'editorRoot' }] : [{ page: 'editorRoot' }, { page: pp }];
      } else if (pp === 'peerDetail') {
        state.view = 'peers';
        state.phoneStack = [{ page: 'peerDetail', peerId: p.get('peer') || 'p-bj-gw' }];
      } else {
        state.phoneStack = [{ page: pp }];
      }
    }
    const st = p.get('state');
    if (['connected', 'degraded', 'authorizing', 'connecting', 'reconnecting', 'stale', 'disconnecting', 'error', 'disconnected'].includes(st) && getSelectedNet()) {
      getSelectedNet().status = st;
    }
    if (p.get('peer') && state.device !== 'phone') state.selectedPeerId = p.get('peer');
    if (p.get('details') === '1') state.heroDetailsExpanded = true;
    const mod = p.get('modal');
    if (['newImport', 'share', 'addWgClient', 'switchConfirm', 'deleteConfirm', 'phoneNetActions', 'picker'].includes(mod)) {
      if (mod === 'switchConfirm') state.switchPendingNetId = 'net-home-lab';
      if (mod === 'deleteConfirm') state.deletePendingNetId = state.selectedNetId;
      if (mod === 'picker') state.pickerKind = p.get('picker') || 'theme';
      state.activeModal = mod;
    }
    if (p.get('cmd') === '1') state.cmdOpen = true;
    if (p.get('tray') === '1') state.trayOpen = true;
    if (p.get('menu') === '1') initialOpenMenu = true;
    if (p.get('stage') === 'device') {
      document.body.classList.add('capture-device');
    }
    syncPlatformHostnames();
  }

  /* ------------------------------------------------------------------------
   * Core Network State Transitions, HarmonyOS Single-TUN & NSH Control Helpers
   * ------------------------------------------------------------------------ */
  const netTimers = new Map();

  function clearNetTimers(netId) {
    const arr = netTimers.get(netId);
    if (arr) {
      arr.forEach(id => clearTimeout(id));
      netTimers.delete(netId);
    }
  }

  function scheduleNetTimer(netId, fn, ms) {
    const arr = netTimers.get(netId) || [];
    const id = setTimeout(() => {
      const cur = netTimers.get(netId);
      if (cur) netTimers.set(netId, cur.filter(x => x !== id));
      fn();
    }, ms);
    arr.push(id);
    netTimers.set(netId, arr);
  }

  function isNetRunning(n) {
    return !!n && ['connected', 'degraded', 'reconnecting', 'stale'].includes(n.status);
  }

  function isNetBusy(n) {
    return !!n && ['authorizing', 'connecting', 'disconnecting'].includes(n.status);
  }

  function renderSwitch({ checked, disabled = false, busy = false, cls = '', label = '', attrs = '' }) {
    const isDisabled = disabled || busy;
    return `<button type="button" class="et-switch ${cls} ${checked ? 'on' : ''}" role="switch" aria-checked="${checked ? 'true' : 'false'}" ${isDisabled ? 'disabled aria-disabled="true"' : ''} ${busy ? 'aria-busy="true"' : ''} ${label ? `aria-label="${esc(label)}"` : ''} ${attrs}><span class="et-switch-thumb"></span></button>`;
  }

  function renderCheckbox({ checked, disabled = false, label = '', attrs = '' }) {
    return `<button type="button" class="et-checkbox ${checked ? 'checked' : ''}" role="checkbox" aria-checked="${checked ? 'true' : 'false'}" ${disabled ? 'disabled aria-disabled="true"' : ''} ${label ? `aria-label="${esc(label)}"` : ''} ${attrs}>${checked ? window.etIcon('check', 11) : ''}</button>`;
  }

  function renderQuickNetBtn(n) {
    const zh = state.lang === 'zh';
    const busy = isNetBusy(n);
    const running = isNetRunning(n);
    if (busy) {
      return `<button type="button" class="btn btn-ghost btn-icon btn-sm sidebar-net-act" disabled aria-busy="true" aria-label="${esc(zh ? `正在切换 ${n.name}` : `Transitioning ${n.name}`)}" data-act="quick-toggle-net" data-id="${n.id}">${window.etIcon('refresh', 12, 'spin')}</button>`;
    }
    if (running) {
      return `<button type="button" class="btn btn-ghost btn-icon btn-sm sidebar-net-act is-active" title="${esc(`${t('disconnect')} ${n.name}`)}" aria-label="${esc(`${t('disconnect')} ${n.name}`)}" data-act="quick-toggle-net" data-id="${n.id}">${window.etIcon('square', 11)}</button>`;
    }
    return `<button type="button" class="btn btn-ghost btn-icon btn-sm sidebar-net-act" title="${esc(`${t('connect')} ${n.name}`)}" aria-label="${esc(`${t('connect')} ${n.name}`)}" data-act="quick-toggle-net" data-id="${n.id}">${window.etIcon('play', 11)}</button>`;
  }

  function enforceHarmonySingleTun(keepId) {
    state.networks.forEach(n => {
      if (n.id !== keepId && (isNetRunning(n) || isNetBusy(n))) {
        clearNetTimers(n.id);
        n.status = 'disconnected';
        n.rxMbps = 0;
        n.txMbps = 0;
      }
    });
  }

  function beginStartNetwork(net) {
    clearNetTimers(net.id);
    net.status = state.platform === 'harmonyos' ? 'authorizing' : 'connecting';
    renderAll();

    if (state.platform === 'harmonyos') {
      scheduleNetTimer(net.id, () => {
        if (net.status === 'authorizing') {
          net.status = 'connecting';
          renderAll();
        }
      }, 320);
    }

    scheduleNetTimer(net.id, () => {
      if (net.status === 'connecting' || net.status === 'authorizing') {
        net.status = 'connected';
        net.uptimeSec = net.uptimeSec || 12;
        net.rxMbps = net.rxMbps || 2.85;
        net.txMbps = net.txMbps || 0.74;
        if (net.rxSeries.every(v => v === 0)) {
          net.rxSeries = [0.4, 0.9, 1.5, 2.2, 2.6, 3.1, 2.8, 2.4, 3.0, 3.4, 2.9, 2.7, 3.2, 3.6, 3.1, 2.8, 2.9, 3.2, 2.7, 2.85];
          net.txSeries = [0.1, 0.3, 0.4, 0.6, 0.7, 0.9, 0.7, 0.6, 0.8, 0.9, 0.8, 0.7, 0.8, 1.0, 0.8, 0.7, 0.7, 0.8, 0.7, 0.74];
        }
        if (state.peers.length === 0) {
          if (net.peers && net.peers.length > 0) {
            state.peers = deepClone(window.ET_PEERS);
            state.subnetRoutes = deepClone(window.ET_SUBNET_ROUTES);
            state.connectors = deepClone(window.ET_CONNECTORS);
          } else {
            state.peers = deepClone(window.ET_PEERS.slice(0, 1));
          }
          syncPlatformHostnames();
        }
        if (state.events.length === 0) state.events = deepClone(window.ET_EVENTS.slice(-2));
        if (state.logs.length === 0) state.logs = deepClone(window.ET_LOGS.slice(0, 4));
        if (state.dataMode === 'idle') state.dataMode = 'populated';
        showToast(state.lang === 'zh' ? `${net.name} 已连接 (${maskIp(net.ipv4)})` : `${net.name} connected (${maskIp(net.ipv4)})`, 'connected');
        renderAll();
      }
    }, state.platform === 'harmonyos' ? 760 : 680);
  }

  function stopNetwork(netId, onComplete = null, silentToast = false) {
    const net = state.networks.find(n => n.id === netId);
    if (!net) return;
    if (net.status === 'disconnected') {
      if (onComplete) onComplete();
      return;
    }
    if (net.status === 'disconnecting') return;

    clearNetTimers(net.id);
    net.status = 'disconnecting';
    net.rxMbps = 0;
    net.txMbps = 0;
    renderAll();

    scheduleNetTimer(net.id, () => {
      if (net.status === 'disconnecting') {
        net.status = 'disconnected';
        if (!silentToast) {
          showToast(state.lang === 'zh' ? `已断开 ${net.name}` : `Disconnected ${net.name}`, 'info');
        }
        renderAll();
        if (onComplete) onComplete();
      }
    }, 480);
  }

  function startNetwork(netId, forceSwitch = false) {
    const net = state.networks.find(n => n.id === netId);
    if (!net || isNetBusy(net)) return;

    if (state.platform === 'harmonyos') {
      const busyOther = state.networks.find(n => n.id !== netId && isNetBusy(n));
      if (busyOther) return;
      const others = state.networks.filter(n => n.id !== netId && isNetRunning(n));
      if (others.length > 0) {
        const activeOther = others[0];
        if (!forceSwitch && (activeOther.vpnPortalEnabled || activeOther.exitNodeEnabled || (activeOther.portForwards && activeOther.portForwards.length > 0))) {
          state.switchPendingNetId = netId;
          openModal('switchConfirm');
          return;
        }
        showToast(state.lang === 'zh'
          ? `HarmonyOS 单隧道槽位：正在断开 ${activeOther.name} 并切换至 ${net.name}`
          : `HarmonyOS Single TUN: stopping ${activeOther.name}, switching to ${net.name}`, 'info');
        stopNetwork(activeOther.id, () => {
          enforceHarmonySingleTun(netId);
          beginStartNetwork(net);
        }, true);
        return;
      }
    }

    beginStartNetwork(net);
  }

  function toggleNetwork(netId) {
    const net = state.networks.find(n => n.id === netId);
    if (!net || isNetBusy(net)) return;
    if (isNetRunning(net)) {
      stopNetwork(netId);
    } else {
      startNetwork(netId);
    }
  }

  function openEditorFor(netId, isNew = false, draftOverride = null) {
    const base = draftOverride || state.networks.find(n => n.id === netId) || state.networks[0];
    if (!base) return;
    state.editorDraft = deepClone(base);
    state.editorDirty = isNew;
    state.editorIsNew = isNew;
    state.selectedPeerId = null;
    state.activeModal = null;
    syncPlatformHostnames();
    if (state.device === 'phone') {
      state.phoneStack = [{ page: 'editorRoot' }];
    } else {
      state.view = 'editor';
    }
    renderAll();
  }

  function saveEditorDraft(reconnectAfter = false) {
    if (!state.editorDraft) return;
    const d = deepClone(state.editorDraft);
    if (state.editorIsNew) {
      state.networks.push(d);
      state.selectedNetId = d.id;
      if (state.dataMode === 'empty') state.dataMode = 'idle';
    } else {
      const idx = state.networks.findIndex(n => n.id === d.id);
      if (idx > -1) state.networks[idx] = d;
    }
    state.editorDirty = false;
    state.editorIsNew = false;
    state.activeModal = null;
    if (state.device === 'phone') state.phoneStack = [];
    else state.view = 'networks';

    if (reconnectAfter) {
      d.status = 'reconnecting';
      renderAll();
      setTimeout(() => {
        d.status = 'connected';
        showToast(state.lang === 'zh' ? `已保存并完成软重连：${d.name}` : `Saved & reconnected ${d.name}`, 'connected');
        renderAll();
      }, 650);
    } else {
      showToast(state.lang === 'zh' ? `配置已保存：${d.name}` : `Configuration saved: ${d.name}`, 'connected');
      renderAll();
    }
  }

  /* ------------------------------------------------------------------------
   * Studio Toolbar Renderer
   * ------------------------------------------------------------------------ */
  function renderStudioToolbar() {
    document.documentElement.setAttribute('data-theme', state.theme);
    document.documentElement.setAttribute('data-accent', state.accent);
    document.body.className = `${document.body.classList.contains('capture-device') ? 'capture-device ' : ''}density-${state.density}`;
    document.getElementById('studio-brand-sub').textContent = t('brandSub');

    const devSw = document.getElementById('device-switcher');
    devSw.innerHTML = [
      { id: 'desktop', icon: 'monitor', label: `${t('desktop')} 1360×840` },
      { id: 'tablet', icon: 'tablet', label: t('tablet') },
      { id: 'phone', icon: 'phone', label: `${t('phone')} 390×844` }
    ].map(d => `
      <button type="button" class="studio-seg-btn ${state.device === d.id ? 'active' : ''}" data-act="set-device" data-val="${d.id}">
        ${window.etIcon(d.icon, 13)}
        <span>${d.label}</span>
      </button>
    `).join('');

    const sub = document.getElementById('tablet-subbar');
    if (state.device === 'tablet') {
      sub.hidden = false;
      sub.innerHTML = `
        <div class="studio-seg">
          <button type="button" class="studio-seg-btn ${state.tabletOrientation === 'landscape' ? 'active' : ''}" data-act="set-tablet-ori" data-val="landscape">${t('unfolded')}</button>
          <button type="button" class="studio-seg-btn ${state.tabletOrientation === 'portrait' ? 'active' : ''}" data-act="set-tablet-ori" data-val="portrait">${t('portrait')}</button>
        </div>
        <button type="button" class="studio-btn ${state.showCrease ? 'active' : ''}" data-act="toggle-crease">
          ${window.etIcon('fold', 13)}
          <span>${t('foldCrease')}</span>
        </button>
      `;
    } else {
      sub.hidden = true;
      sub.innerHTML = '';
    }

    const dataWrap = document.getElementById('data-mode-wrap');
    if (dataWrap) {
      dataWrap.innerHTML = `
        <span class="studio-label">${t('dataLabel')}</span>
        <select class="studio-select" id="data-mode-select" aria-label="Data Mode">
          <option value="populated" ${state.dataMode === 'populated' ? 'selected' : ''}>${t('dataPopulated')}</option>
          <option value="idle" ${state.dataMode === 'idle' ? 'selected' : ''}>${t('dataIdle')}</option>
          <option value="empty" ${state.dataMode === 'empty' ? 'selected' : ''}>${t('dataEmpty')}</option>
        </select>
      `;
    }

    const net = getSelectedNet();
    const simWrap = document.getElementById('state-sim-wrap');
    simWrap.innerHTML = `
      <span class="studio-label">${t('stateSim')}</span>
      <select class="studio-select" id="state-sim-select" aria-label="Simulate Network State" ${!net ? 'disabled' : ''}>
        ${!net ? `<option value="">—</option>` : ['connected', 'degraded', 'reconnecting', 'stale', 'authorizing', 'connecting', 'disconnecting', 'error', 'disconnected'].map(st => `
          <option value="${st}" ${net.status === st ? 'selected' : ''}>${stateLabel(st)}</option>
        `).join('')}
      </select>
    `;

    const platSw = document.getElementById('platform-switcher');
    platSw.innerHTML = `
      <button type="button" class="studio-seg-btn ${state.platform === 'desktop' ? 'active' : ''}" data-act="set-platform" data-val="desktop">${t('platDesktop')}</button>
      <button type="button" class="studio-seg-btn ${state.platform === 'harmonyos' ? 'active' : ''}" data-act="set-platform" data-val="harmonyos">${t('platHarmony')}</button>
    `;

    const trayBtn = document.getElementById('tray-preview-toggle');
    if (trayBtn) {
      trayBtn.hidden = state.device !== 'desktop';
      trayBtn.classList.toggle('active', state.trayOpen);
      trayBtn.innerHTML = `${window.etIcon('tray', 13)}<span>${state.lang === 'zh' ? '系统托盘' : 'OS Tray'}</span>`;
    }

    const accBtn = document.getElementById('accent-toggle');
    if (accBtn) {
      const isGrass = state.accent === 'grass';
      const swatch = isGrass ? '#c6ef6a' : (state.theme === 'dark' ? '#e8e9ec' : '#181a20');
      accBtn.classList.toggle('active', isGrass);
      accBtn.innerHTML = `<span style="width:9px;height:9px;border-radius:50%;background:${swatch};border:1px solid var(--border);display:inline-block;"></span><span>${state.lang === 'zh' ? (isGrass ? 'NSH 草绿' : 'NSH 中性') : (isGrass ? 'NSH Grass-Green' : 'NSH Neutral')}</span>`;
    }

    const thBtn = document.getElementById('theme-toggle');
    thBtn.innerHTML = `${window.etIcon(state.theme === 'light' ? 'sun' : 'moon', 13)}<span>${state.theme === 'light' ? t('light') : t('dark')}</span>`;

    const langBtn = document.getElementById('lang-toggle');
    langBtn.textContent = state.lang === 'zh' ? '中文 / EN' : 'EN / 中文';
  }

  /* ------------------------------------------------------------------------
   * SVG Throughput Dual-Series Chart & Mobile Slim Sparkline
   * ------------------------------------------------------------------------ */
  function renderThroughputSvg(net, slim = false) {
    const W = 440, H = slim ? 44 : 104, padT = slim ? 4 : 8, padB = slim ? 4 : 10;
    const rx = net.rxSeries || [];
    const tx = net.txSeries || [];
    const maxVal = Math.max(2.0, ...rx, ...tx) * 1.15;
    const n = Math.max(rx.length, 2);

    const buildPts = (arr) => arr.map((v, i) => {
      const x = (i / (n - 1)) * W;
      const y = H - padB - ((v / maxVal) * (H - padT - padB));
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    }).join(' ');

    const rxPts = buildPts(rx);
    const txPts = buildPts(tx);
    const rxArea = `0,${H - padB} ${rxPts} ${W},${H - padB}`;
    const txArea = `0,${H - padB} ${txPts} ${W},${H - padB}`;

    const gradIdRx = `grad-rx-${net.id}-${slim ? 'm' : 'd'}`;
    const gradIdTx = `grad-tx-${net.id}-${slim ? 'm' : 'd'}`;

    return `
      <svg class="${slim ? 'm-hero-sparkline' : 'chart-svg'}" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="RX/TX Live Throughput Chart">
        <defs>
          <linearGradient id="${gradIdRx}" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stop-color="var(--traffic-rx)" stop-opacity="0.22"/>
            <stop offset="100%" stop-color="var(--traffic-rx)" stop-opacity="0.01"/>
          </linearGradient>
          <linearGradient id="${gradIdTx}" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stop-color="var(--traffic-tx)" stop-opacity="0.18"/>
            <stop offset="100%" stop-color="var(--traffic-tx)" stop-opacity="0.01"/>
          </linearGradient>
        </defs>
        ${slim ? '' : `<line x1="0" y1="${padT}" x2="${W}" y2="${padT}" stroke="var(--surface-line)" stroke-width="1"/>
        <line x1="0" y1="${(H / 2).toFixed(1)}" x2="${W}" y2="${(H / 2).toFixed(1)}" stroke="var(--surface-line)" stroke-dasharray="3 3" stroke-width="1"/>`}
        <line x1="0" y1="${H - padB}" x2="${W}" y2="${H - padB}" stroke="var(--surface-line)" stroke-width="1"/>
        <polygon points="${rxArea}" fill="url(#${gradIdRx})" data-chart-area="rx"/>
        <polygon points="${txArea}" fill="url(#${gradIdTx})" data-chart-area="tx"/>
        <polyline points="${txPts}" fill="none" stroke="var(--traffic-tx)" stroke-width="${slim ? '1.5' : '1.8'}" stroke-linejoin="round" stroke-linecap="round" data-chart-line="tx"/>
        <polyline points="${rxPts}" fill="none" stroke="var(--traffic-rx)" stroke-width="${slim ? '1.8' : '2'}" stroke-linejoin="round" stroke-linecap="round" data-chart-line="rx"/>
      </svg>
    `;
  }

  /* ------------------------------------------------------------------------
   * Runtime Health / Status Banner
   * ------------------------------------------------------------------------ */
  function renderStatusBanner(net) {
    const zh = state.lang === 'zh';
    if (net.status === 'degraded') {
      return `
        <div class="et-banner banner-warn">
          <div class="banner-left">
            ${window.etIcon('alert', 15)}
            <div>
              <strong>${zh ? '连接降级：2 个节点经由中继或丢包率 > 1%' : 'Degraded health: 2 relayed peers or loss > 1%'}</strong>
              <div style="color:var(--muted-foreground);font-size:12px;">${zh ? '建议开启 KCP 代理 / UDP FEC 或检查对称 NAT。' : 'Consider enabling KCP Proxy / UDP FEC.'}</div>
            </div>
          </div>
          <div class="banner-actions">
            <button type="button" class="btn btn-xs" data-act="goto" data-view="peers" data-sub="peers">${zh ? '检查节点' : 'Inspect'}</button>
          </div>
        </div>`;
    }
    if (net.status === 'disconnecting') {
      return `
        <div class="et-banner banner-info">
          <div class="banner-left">
            ${window.etIcon('refresh', 15, 'spin')}
            <div>
              <strong>${zh ? '正在安全断开隧道并清理系统 TUN 路由…' : 'Gracefully stopping tunnel and restoring OS routes…'}</strong>
            </div>
          </div>
        </div>`;
    }
    if (net.status === 'authorizing') {
      return `
        <div class="et-banner banner-info">
          <div class="banner-left">
            ${window.etIcon('shield', 15)}
            <div>
              <strong>${zh ? '正在等待系统 VPN 隧道授权…' : 'Waiting for OS VPN tunnel authorization…'}</strong>
              <div style="color:var(--muted-foreground);font-size:12px;">${zh ? '仅在 TUN fd 绑定成功后才进入已连接态。' : 'Publishes Connected only after TUN fd binds.'}</div>
            </div>
          </div>
          <div class="banner-actions">
            <button type="button" class="btn btn-xs" data-act="stop-net" data-id="${net.id}">${t('cancel')}</button>
          </div>
        </div>`;
    }
    if (net.status === 'connecting') {
      return `
        <div class="et-banner banner-info">
          <div class="banner-left">
            ${window.etIcon('refresh', 15, 'spin')}
            <div>
              <strong>${zh ? '正在握手并分配虚拟 IP…' : 'Handshaking & allocating virtual IP…'}</strong>
              <div style="color:var(--muted-foreground);font-size:12px;">${esc(net.peers[0] ? net.peers[0].url : 'Standalone Mesh')}</div>
            </div>
          </div>
          <div class="banner-actions">
            <button type="button" class="btn btn-xs" data-act="stop-net" data-id="${net.id}">${t('cancel')}</button>
          </div>
        </div>`;
    }
    if (net.status === 'reconnecting') {
      return `
        <div class="et-banner banner-warn">
          <div class="banner-left">
            ${window.etIcon('refresh', 15, 'spin')}
            <div>
              <strong>${zh ? 'NetworkChangeWatchdog：Wi-Fi ↔ 5G 软重连中…' : 'NetworkChangeWatchdog: Wi-Fi ↔ 5G soft restart…'}</strong>
              <div style="color:var(--muted-foreground);font-size:12px;">${zh ? '保留现有 TUN fd (et0)，500ms 路由防抖。' : 'Preserving TUN fd (et0) with 500ms settle.'}</div>
            </div>
          </div>
          <div class="banner-actions">
            <button type="button" class="btn btn-xs" data-act="set-sim-state" data-val="connected">${zh ? '模拟恢复' : 'Recover'}</button>
          </div>
        </div>`;
    }
    if (net.status === 'stale') {
      return `
        <div class="et-banner banner-warn">
          <div class="banner-left">
            ${window.etIcon('alert', 15)}
            <div>
              <strong>${zh ? '运行态快照已超过 8 秒未刷新' : 'Runtime snapshot stale (> 8s)'}</strong>
              <div style="color:var(--muted-foreground);font-size:12px;">${zh ? '建议触发软重连或查看扩展进程日志。' : 'Trigger soft reconnect or inspect logs.'}</div>
            </div>
          </div>
          <div class="banner-actions">
            <button type="button" class="btn btn-xs btn-primary" data-act="soft-reconnect" data-id="${net.id}">${zh ? '软重连' : 'Reconnect'}</button>
            <button type="button" class="btn btn-xs" data-act="goto" data-view="diagnostics" data-sub="logs">${zh ? '日志' : 'Logs'}</button>
          </div>
        </div>`;
    }
    if (net.status === 'error') {
      return `
        <div class="et-banner banner-error">
          <div class="banner-left">
            ${window.etIcon('alert', 15)}
            <div>
              <strong>${zh ? '隧道启动失败 (E_TUN_HANDSHAKE)' : 'Tunnel failed (E_TUN_HANDSHAKE)'}</strong>
              <div style="color:var(--muted-foreground);font-size:12px;">${zh ? '请检查 VPN 授权或初始节点可达性。' : 'Check OS VPN consent or peer reachability.'}</div>
            </div>
          </div>
          <div class="banner-actions">
            <button type="button" class="btn btn-xs btn-primary" data-act="start-net" data-id="${net.id}">${zh ? '重试' : 'Retry'}</button>
            <button type="button" class="btn btn-xs" data-act="goto" data-view="diagnostics" data-sub="tools">${zh ? '诊断' : 'Tools'}</button>
          </div>
        </div>`;
    }
    return '';
  }

  /* ========================================================================
   * PART A: DESKTOP & TABLET VIEWS (NSH Crisp Controls + Primary Restraint)
   * ======================================================================== */
  function renderMasterSwitchCluster(net, showLabel = true) {
    const zh = state.lang === 'zh';
    const isRunning = isNetRunning(net);
    const isBusy = isNetBusy(net);
    const labelTone = net.status === 'connected' ? 'is-connected'
      : ['degraded', 'reconnecting', 'stale'].includes(net.status) ? 'is-warn'
      : isBusy ? 'is-busy'
      : net.status === 'error' ? 'is-error' : 'is-off';

    const labelText = net.status === 'authorizing' ? (zh ? '授权中…' : 'Authorizing…')
      : net.status === 'connecting' ? (zh ? '连接中…' : 'Connecting…')
      : net.status === 'disconnecting' ? (zh ? '断开中…' : 'Disconnecting…')
      : stateLabel(net.status);

    const canAbort = net.status === 'authorizing' || net.status === 'connecting';

    return `
      <div class="master-switch-cluster">
        ${showLabel ? `
          <span class="master-state-label ${labelTone}">
            ${isBusy ? window.etIcon('refresh', 12, 'spin') : `<span class="status-dot dot-${net.status}"></span>`}
            <span>${esc(labelText)}</span>
          </span>
        ` : ''}
        ${showLabel && canAbort ? `<button type="button" class="btn btn-xs btn-ghost" data-act="stop-net" data-id="${net.id}">${t('cancel')}</button>` : ''}
        ${renderSwitch({
          checked: isRunning,
          busy: isBusy,
          cls: 'et-master-switch',
          label: `${isRunning ? t('disconnect') : t('connect')} ${net.name}`,
          attrs: `data-act="master-toggle-net" data-id="${net.id}"`
        })}
      </div>
    `;
  }

  function renderHeroCard(net) {
    const zh = state.lang === 'zh';
    const isRunning = isNetRunning(net);
    const isBusy = isNetBusy(net);
    const displayV4 = isBusy ? 'waiting…' : `${maskIp(net.ipv4)}/${net.prefix}`;
    const displayV6 = net.enableIpv6 && net.ipv6 ? `${maskIp(net.ipv6)}/${net.ipv6Prefix}` : (zh ? '未启用' : 'Disabled');
    const peakRx = Math.max(...(net.rxSeries || [0]));
    const showEditBtn = state.device === 'desktop';

    return `
      <section class="et-card hero-card ${isRunning ? 'is-connected' : ''}" aria-label="Active Network Overview">
        <!-- Header Band: Network Identity Left | Prominent Master Switch + Quiet Actions Right -->
        <div class="hero-header-bar">
          <div class="hero-identity">
            <div class="hero-name-row">
              <span class="hero-name">${esc(net.name)}</span>
              ${net.readOnlyEnv ? `<span class="pill pill-outline mono" style="height:18px;font-size:10px;">${window.etIcon('lock', 10)} RO</span>` : ''}
            </div>
            <div class="hero-subline">
              <span>${esc(zh ? net.labelZh : net.labelEn)}</span>
              <span>·</span>
              <span class="mono tnum" data-live="uptime">${isRunning ? formatUptime(net.uptimeSec) : (zh ? '未运行' : 'Idle')}</span>
            </div>
          </div>

          <div class="hero-header-controls">
            ${renderMasterSwitchCluster(net, true)}
            <span class="hero-ctrl-divider" aria-hidden="true"></span>
            ${showEditBtn ? `<button type="button" class="btn btn-sm" data-act="open-editor" data-id="${net.id}">${window.etIcon('edit', 12)}<span>${zh ? '编辑' : 'Edit'}</span></button>` : ''}
            <button type="button" class="btn btn-sm btn-ghost btn-icon ${state.heroMenuOpen ? 'selected' : ''}" id="hero-more-btn" data-act="toggle-hero-menu" aria-haspopup="menu" aria-expanded="${state.heroMenuOpen ? 'true' : 'false'}" aria-label="${zh ? '更多网络操作' : 'More network actions'}" title="${zh ? '更多操作' : 'More'}">
              ${window.etIcon('more', 15)}
            </button>
          </div>
        </div>

        ${renderStatusBanner(net) ? `<div class="hero-banner-slot">${renderStatusBanner(net)}</div>` : ''}

        <!-- Single Clean Hairline Key Metrics Strip (ZERO nested gray boxes, ZERO 6-badge wall!) -->
        <div class="hero-metrics-strip">
          <button type="button" class="hero-metric-cell" data-act="copy" data-val="${esc(net.ipv4)}" data-label="Virtual IPv4" title="${zh ? '点击复制虚拟 IPv4' : 'Click to copy Virtual IPv4'}">
            <span class="hero-metric-label">${zh ? '虚拟 IP' : 'Virtual IP'}</span>
            <span class="hero-metric-val hero-metric-ip mono">${esc(displayV4)} ${window.etIcon('copy', 13)}</span>
          </button>

          <div class="hero-metric-cell">
            <span class="hero-metric-label"><span class="chart-swatch" style="background:var(--traffic-rx)"></span>${t('rxLabel')}</span>
            <span class="hero-metric-val mono tnum" data-live="rx">${isRunning ? formatRate(net.rxMbps) : '0.00 MB/s'}</span>
          </div>

          <div class="hero-metric-cell">
            <span class="hero-metric-label"><span class="chart-swatch" style="background:var(--traffic-tx)"></span>${t('txLabel')}</span>
            <span class="hero-metric-val mono tnum" data-live="tx">${isRunning ? formatRate(net.txMbps) : '0.00 MB/s'}</span>
          </div>

          <button type="button" class="hero-metric-cell" data-act="goto" data-view="peers" data-sub="peers">
            <span class="hero-metric-label">${zh ? '在线节点' : 'Peers'}</span>
            <span class="hero-metric-val hero-metric-link mono">${isRunning ? `${net.peerCount} ${zh ? '个' : ''}` : '0'} →</span>
          </button>

          <button type="button" class="hero-metric-cell" data-act="goto" data-view="peers" data-sub="routes">
            <span class="hero-metric-label">${zh ? '子网路由' : 'Routes'}</span>
            <span class="hero-metric-val hero-metric-link mono">${isRunning ? (zh ? `${(state.subnetRoutes || []).filter(r => r.tunStatus === 'active').length} 条` : `${(state.subnetRoutes || []).filter(r => r.tunStatus === 'active').length} active`) : '0'} →</span>
          </button>
        </div>

        <!-- Frameless Slim Throughput Chart -->
        <div class="hero-chart-band">
          <div class="chart-head">
            <span style="font-size:11.5px;font-weight:500;color:var(--muted-foreground);">${t('throughput')}</span>
            <span class="mono" style="font-size:11px;color:var(--text-faint);">${t('peakLabel')} ${formatRate(isRunning ? peakRx : 0)}</span>
          </div>
          ${renderThroughputSvg(net, false)}
        </div>

        <!-- Collapsed Progressive Disclosure: Connection Details (NAT / STUN / IPv6 / Cipher / Noise) -->
        <button type="button" class="hero-details-trigger" data-act="toggle-hero-details" aria-expanded="${state.heroDetailsExpanded ? 'true' : 'false'}">
          <span style="display:inline-flex;align-items:center;gap:5px;">
            <span>${zh ? '连接详情' : 'Connection Details'}</span>
            ${window.etIcon(state.heroDetailsExpanded ? 'chevronDown' : 'chevronRight', 13)}
          </span>
          <span class="mono" style="font-size:11px;color:var(--text-faint);">${state.heroDetailsExpanded ? (zh ? '收起' : 'Hide') : 'IPv6 · NAT · STUN · Cipher'}</span>
        </button>

        ${state.heroDetailsExpanded ? `
          <div class="hero-details-panel">
            <div class="hero-detail-item"><span class="hero-detail-k">${t('virtualIpv6')}</span><span class="hero-detail-v mono">${esc(displayV6)}</span></div>
            <div class="hero-detail-item"><span class="hero-detail-k">UDP / TCP NAT</span><span class="hero-detail-v mono">${esc(net.udpNat)} · ${esc(net.tcpNat)}</span></div>
            <div class="hero-detail-item"><span class="hero-detail-k">STUN RTT</span><span class="hero-detail-v mono">${net.stunMs ? `${net.stunMs} ms` : '—'}</span></div>
            <div class="hero-detail-item"><span class="hero-detail-k">${zh ? '加密与压缩' : 'Cipher & Compress'}</span><span class="hero-detail-v mono">${net.enableEncryption ? esc(net.encryptionAlgo.toUpperCase()) : 'PLAIN'} · ${esc(net.compressAlgo.toUpperCase())}</span></div>
            <div class="hero-detail-item"><span class="hero-detail-k">${zh ? '安全握手' : 'Handshake'}</span><span class="hero-detail-v">${net.secureMode ? 'Noise Auth' : 'Shared Secret'}</span></div>
            <div class="hero-detail-item"><span class="hero-detail-k">${zh ? '本机主机名' : 'Hostname'}</span><span class="hero-detail-v mono">${esc(net.hostname || 'auto')}</span></div>
            <div class="hero-detail-item"><span class="hero-detail-k">TUN / MTU</span><span class="hero-detail-v mono">${esc(net.devName || 'et0')} · ${net.mtu}</span></div>
            <div class="hero-detail-item"><span class="hero-detail-k">${zh ? '隧道模式' : 'Tunnel Mode'}</span><span class="hero-detail-v">${state.platform === 'harmonyos' ? t('singleTunBadge') : t('multiTunBadge')}</span></div>
          </div>
        ` : ''}
      </section>
    `;
  }

  function renderProfileCards(compactList = false) {
    const zh = state.lang === 'zh';
    const isSingleTun = state.platform === 'harmonyos';

    if (isSingleTun) {
      return `
        <div class="${compactList ? 'tablet-profile-list' : 'profiles-grid'}" role="radiogroup" aria-label="${esc(t('profilesTitle'))}">
          ${state.networks.map(n => {
            const isSel = n.id === state.selectedNetId;
            const busy = isNetBusy(n);
            return `
              <button type="button" class="profile-card profile-card-radio ${isSel ? 'selected' : ''}" role="radio" aria-checked="${isSel ? 'true' : 'false'}" ${busy ? 'aria-busy="true"' : ''} data-act="select-net" data-id="${n.id}">
                <div class="profile-card-left">
                  <div class="profile-card-title">
                    <span class="status-dot dot-${n.status}"></span>
                    <span>${esc(n.name)}</span>
                    ${n.readOnlyEnv ? `<span class="pill pill-outline mono" style="height:18px;font-size:10px;">RO</span>` : ''}
                  </div>
                  <div class="mono" style="font-size:11.5px;color:var(--muted-foreground);">
                    ${esc(maskIp(n.ipv4))}/${n.prefix} · ${n.peerCount} ${zh ? '节点' : 'peers'}
                  </div>
                  <div class="badge-strip" style="margin-top:2px;">
                    <span class="pill pill-${n.status}" style="height:18px;font-size:10.5px;">${busy ? window.etIcon('refresh', 10, 'spin') : ''}${stateLabel(n.status)}</span>
                    ${n.vpnPortalEnabled ? `<span class="meta-chip" style="height:18px;font-size:10px;">WG Portal</span>` : ''}
                    ${n.exitNodeEnabled ? `<span class="meta-chip" style="height:18px;font-size:10px;">Exit Node</span>` : ''}
                  </div>
                </div>
                ${isSel ? `<span class="profile-card-check" aria-hidden="true">${window.etIcon('check', 14)}</span>` : ''}
              </button>
            `;
          }).join('')}
        </div>
      `;
    }

    return `
      <div class="${compactList ? 'tablet-profile-list' : 'profiles-grid'}">
        ${state.networks.map(n => {
          const isSel = n.id === state.selectedNetId;
          const busy = isNetBusy(n);
          return `
            <div class="profile-card ${isSel ? 'selected' : ''}">
              <div class="profile-card-left" data-act="select-net" data-id="${n.id}" style="cursor:pointer;">
                <div class="profile-card-title">
                  <span class="status-dot dot-${n.status}"></span>
                  <span>${esc(n.name)}</span>
                  ${n.readOnlyEnv ? `<span class="pill pill-outline mono" style="height:18px;font-size:10px;">RO</span>` : ''}
                </div>
                <div class="mono" style="font-size:11.5px;color:var(--muted-foreground);">
                  ${esc(maskIp(n.ipv4))}/${n.prefix} · ${n.peerCount} ${zh ? '节点' : 'peers'}
                </div>
                <div class="badge-strip" style="margin-top:2px;">
                  <span class="pill pill-${n.status}" style="height:18px;font-size:10.5px;">${busy ? window.etIcon('refresh', 10, 'spin') : ''}${stateLabel(n.status)}</span>
                  ${n.vpnPortalEnabled ? `<span class="meta-chip" style="height:18px;font-size:10px;">WG Portal</span>` : ''}
                  ${n.exitNodeEnabled ? `<span class="meta-chip" style="height:18px;font-size:10px;">Exit Node</span>` : ''}
                  ${n.latencyFirst ? `<span class="meta-chip" style="height:18px;font-size:10px;">Latency-First</span>` : ''}
                </div>
              </div>
              ${renderQuickNetBtn(n)}
            </div>
          `;
        }).join('')}
      </div>
    `;
  }

  function renderActivePeersPreview(limit = 5) {
    const zh = state.lang === 'zh';
    const net = getSelectedNet();
    const list = state.peers.filter(p => p.pathType !== 'local').slice(0, limit);
    if (list.length === 0) {
      return `
        <section class="et-card" style="padding:0;overflow:hidden;" aria-label="${zh ? '活跃节点' : 'Active Mesh Peers'}">
          ${net ? window.ET_V2.renderLocalNodeBar(getV2Ctx(), net, true) : ''}
          ${window.ET_V2.renderEmptyPanel({
            icon: 'peers',
            flush: true,
            title: esc(t('emptyPeersNoneTitle')),
            desc: esc(t('emptyPeersNoneDesc')),
            actionsHtml: net ? `
              <button type="button" class="btn btn-primary btn-sm" data-act="open-share" data-id="${net.id}">${window.etIcon('qr', 13)}<span>${esc(t('emptyShareQrBtn'))}</span></button>
              <button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="basic">${window.etIcon('edit', 13)}<span>${esc(t('emptyEditPeersBtn'))}</span></button>
            ` : ''
          })}
        </section>
      `;
    }
    return `
      <div>
        <div class="nsh-section-label">
          <span style="display:inline-flex;align-items:center;gap:6px;">
            <span>${zh ? '活跃节点' : 'Active Peers'}</span>
            <span class="mono" style="font-weight:500;color:var(--text-faint);">${state.peers.filter(p => p.pathType !== 'local').length}</span>
          </span>
          <button type="button" class="btn btn-xs btn-ghost" data-act="goto" data-view="peers" data-sub="peers">${zh ? '查看全部 →' : 'View All →'}</button>
        </div>
        <section class="et-card peers-preview-card" aria-label="${zh ? '活跃节点' : 'Active Mesh Peers'}">
          <div>
            ${list.map(p => `
              <button type="button" class="peers-preview-row" data-act="select-peer" data-id="${p.id}">
                <span style="display:inline-flex;align-items:center;gap:8px;min-width:0;">
                  <span class="status-dot ${p.pathType === 'p2p' ? 'dot-connected' : 'dot-reconnecting'}"></span>
                  <strong style="font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(p.hostname)}</strong>
                  <span class="pill ${p.pathType === 'p2p' ? 'pill-connected' : 'pill-relay'}" style="height:18px;font-size:10px;">${p.pathType === 'p2p' ? 'P2P' : `Relay(${p.cost})`}</span>
                </span>
                <span class="mono" style="display:inline-flex;align-items:center;gap:12px;font-size:12px;flex-shrink:0;">
                  <span style="color:var(--muted-foreground);">${esc(maskIp(p.ipv4))}</span>
                  <span style="font-weight:600;min-width:48px;text-align:right;color:${p.latencyMs > 45 ? 'var(--status-warn)' : 'var(--status-connected)'};">${p.latencyMs.toFixed(1)} ms</span>
                </span>
              </button>
            `).join('')}
          </div>
        </section>
      </div>
    `;
  }

  function renderNetworksView() {
    if (state.networks.length === 0) {
      return window.ET_V2.renderEmptyNetworksView(getV2Ctx());
    }
    const net = getSelectedNet();
    const zh = state.lang === 'zh';
    const showIdleLayout = net.status === 'disconnected' || (isNetBusy(net) && net.uptimeSec === 0);
    const heroHtml = showIdleLayout
      ? window.ET_V2.renderIdleHeroCard(getV2Ctx(), net)
      : state.device === 'desktop'
        ? window.ET_V2.renderDesktopHeroV3(getV2Ctx(), net)
        : renderHeroCard(net);
    const lowerHtml = showIdleLayout
      ? window.ET_V2.renderIdlePreflightCard(getV2Ctx(), net)
      : renderActivePeersPreview(state.device === 'tablet' ? 3 : 5);

    if (state.device === 'tablet' && state.tabletOrientation === 'landscape') {
      return `
        <div class="crease-split-grid">
          <div class="crease-left-col">
            <div class="section-header" style="margin-bottom:2px;">
              <div>
                <h2 class="section-title">${t('navNetworks')}</h2>
                <div class="section-subtitle">${state.platform === 'harmonyos' ? (zh ? '单隧道槽位 · 点选并在右侧开关启停' : 'Single TUN · Select & toggle on right') : (zh ? '多网络并行 · 独立启停控制' : 'Multi-instance concurrent tunnels')}</div>
              </div>
              <button type="button" class="btn btn-sm" data-act="open-new-import">${window.etIcon('plus', 13)}<span>${zh ? '新建' : 'New'}</span></button>
            </div>
            ${renderProfileCards(true)}
          </div>
          <div class="crease-right-col">
            ${heroHtml}
            ${lowerHtml}
          </div>
        </div>
      `;
    }

    if (state.device === 'tablet') {
      return `
        <div style="display:flex;flex-direction:column;gap:14px;">
          <div class="section-header" style="margin-bottom:0;">
            <h2 class="section-title">${t('navNetworks')}</h2>
            <button type="button" class="btn btn-sm" data-act="open-new-import">${window.etIcon('plus', 13)}<span>${t('newImport')}</span></button>
          </div>
          ${heroHtml}
          ${showIdleLayout ? lowerHtml : ''}
          ${renderProfileCards(false)}
        </div>
      `;
    }

    // Desktop Overview: STRICTLY 2 calm cards (Connection/Idle Card + Active Peers/Pre-flight)
    return `
      <div style="display:flex;flex-direction:column;gap:16px;">
        ${heroHtml}
        ${lowerHtml}
      </div>
    `;
  }

  /* ------------------------------------------------------------------------
   * Desktop & Tablet View 2: Peers & Routes
   * ------------------------------------------------------------------------ */
  function renderPeersTableOrCards() {
    const zh = state.lang === 'zh';
    const q = state.peerSearch.trim().toLowerCase();
    const list = state.peers.filter(p => {
      if (state.peerFilter === 'p2p' && p.pathType !== 'p2p') return false;
      if (state.peerFilter === 'relay' && p.pathType !== 'relay') return false;
      if (q && !(p.hostname.toLowerCase().includes(q) || p.ipv4.includes(q) || p.protocol.toLowerCase().includes(q))) return false;
      return true;
    });

    const p2pCnt = state.peers.filter(p => p.pathType === 'p2p').length;
    const relayCnt = state.peers.filter(p => p.pathType === 'relay').length;

    const toolbar = `
      <div class="toolbar-row">
        <div class="search-box">
          ${window.etIcon('search', 13)}
          <input type="text" class="et-input" id="peer-search-input" value="${esc(state.peerSearch)}" placeholder="${t('searchPeers')}">
        </div>
        <div class="chip-row">
          <button type="button" class="filter-chip ${state.peerFilter === 'all' ? 'active' : ''}" data-act="set-peer-filter" data-val="all">${t('filterAll')} (${state.peers.length})</button>
          <button type="button" class="filter-chip ${state.peerFilter === 'p2p' ? 'active' : ''}" data-act="set-peer-filter" data-val="p2p"><span class="status-dot dot-connected"></span>${t('filterP2P')} (${p2pCnt})</button>
          <button type="button" class="filter-chip ${state.peerFilter === 'relay' ? 'active' : ''}" data-act="set-peer-filter" data-val="relay"><span class="status-dot dot-reconnecting"></span>${t('filterRelay')} (${relayCnt})</button>
        </div>
      </div>
    `;

    const pathPill = (p) => {
      if (p.pathType === 'local') return `<span class="pill pill-info">Local</span>`;
      if (p.pathType === 'p2p') return `<span class="pill pill-connected"><span class="status-dot dot-connected"></span>P2P</span>`;
      return `<span class="pill pill-relay"><span class="status-dot dot-reconnecting"></span>Relay(${p.cost})</span>`;
    };

    if (state.device === 'desktop') {
      return `
        ${toolbar}
        <div class="et-table-wrap">
          <table class="et-table">
            <thead>
              <tr>
                <th>${zh ? '主机名' : 'Hostname'}</th>
                <th>${zh ? '虚拟 IP' : 'Virtual IP'}</th>
                <th>${zh ? '路径' : 'Path'}</th>
                <th>${zh ? '协议' : 'Proto'}</th>
                <th>${zh ? '延迟' : 'Latency'}</th>
                <th>${zh ? '下行' : 'RX'}</th>
              </tr>
            </thead>
            <tbody>
              ${list.map(p => `
                <tr class="${state.selectedPeerId === p.id ? 'selected' : ''}" data-act="select-peer" data-id="${p.id}" style="cursor:pointer;">
                  <td>
                    <div style="display:flex;align-items:center;gap:6px;">
                      <span style="font-weight:600;">${esc(p.hostname)}</span>
                      ${p.tags.slice(0, 1).map(tg => `<span class="meta-chip" style="height:18px;font-size:10px;">${esc(tg)}</span>`).join('')}
                    </div>
                  </td>
                  <td class="mono">${esc(maskIp(p.ipv4))}</td>
                  <td>${pathPill(p)}</td>
                  <td class="mono"><span class="meta-chip" style="height:19px;">${esc(p.protocol)}</span></td>
                  <td class="mono" style="color:${p.latencyMs > 45 ? 'var(--status-warn)' : 'var(--foreground)'};font-weight:600;">${p.cost === 0 ? '—' : `${p.latencyMs.toFixed(1)} ms`}</td>
                  <td class="mono" style="font-size:12px;color:var(--muted-foreground);">↓ ${p.rxBytes}</td>
                </tr>
              `).join('')}
            </tbody>
          </table>
        </div>
      `;
    }

    return `
      ${toolbar}
      ${list.length === 0 ? window.ET_V2.renderEmptyPanel({
        icon: 'search', muted: true,
        title: esc(t('emptyNoMatchPeersTitle')),
        desc: esc(t('emptyNoMatchPeersDesc')),
        actionsHtml: `<button type="button" class="btn btn-sm" data-act="clear-peer-filters">${window.etIcon('close', 12)}<span>${esc(t('emptyClearFilters'))}</span></button>`
      }) : `<div class="peer-cards-grid">
        ${list.map(p => `
          <button type="button" class="peer-card ${state.selectedPeerId === p.id ? 'selected' : ''}" data-act="select-peer" data-id="${p.id}">
            <div class="peer-card-top">
              <div style="min-width:0;">
                <div style="font-weight:600;font-size:13.5px;display:flex;align-items:center;gap:6px;">
                  <span>${esc(p.hostname)}</span>
                  <span class="meta-chip mono" style="height:19px;font-size:10px;">${esc(p.protocol)}</span>
                </div>
                <div class="mono" style="font-size:12px;color:var(--muted-foreground);margin-top:2px;">${esc(maskIp(p.ipv4))}</div>
              </div>
              ${pathPill(p)}
            </div>
            <div class="peer-card-stats mono">
              <span>${p.cost === 0 ? 'Local TUN' : `${p.latencyMs.toFixed(1)} ms · ${p.lossPct.toFixed(1)}% loss`}</span>
              <span>↓ ${p.rxBytes} / ↑ ${p.txBytes}</span>
            </div>
          </button>
        `).join('')}
      </div>`}
    `;
  }

  function renderSubnetRoutesTab() {
    const zh = state.lang === 'zh';
    const isOhos = state.platform === 'harmonyos';
    return `
      <div style="display:flex;flex-direction:column;gap:12px;">
        <div class="et-banner banner-info">
          <div class="banner-left">
            ${window.etIcon('route', 15)}
            <div>
              <strong>${zh ? '子网代理与系统 TUN 路由表同步' : 'Subnet Proxy & OS TUN Route Sync'}</strong>
              <div style="font-size:12px;color:var(--muted-foreground);">${t('subnetRoutesDesc')}</div>
            </div>
          </div>
          <span class="pill pill-connected mono">2 Active · 2 Skipped</span>
        </div>

        ${state.device === 'desktop' ? `
          <div class="et-table-wrap">
            <table class="et-table">
              <thead>
                <tr>
                  <th>${zh ? '通告 / 映射网段 (CIDR)' : 'Advertised → Mapped CIDR'}</th>
                  <th>${zh ? '下一跳节点' : 'Via Peer'}</th>
                  <th>${zh ? '类型' : 'Type'}</th>
                  <th>${zh ? '系统 TUN 状态' : 'OS TUN Status'}</th>
                </tr>
              </thead>
              <tbody>
                ${window.ET_SUBNET_ROUTES.map(r => `
                  <tr>
                    <td class="mono" style="font-weight:600;">
                      ${esc(r.advertisedCidr)}
                      ${r.mappedCidr ? `<span class="route-arrow">→</span><span style="color:var(--accent-ink);">${esc(r.mappedCidr)}</span>` : ''}
                    </td>
                    <td><strong>${esc(r.viaPeer)}</strong> <span class="mono" style="color:var(--muted-foreground);font-size:11.5px;">(${esc(maskIp(r.viaIp))})</span></td>
                    <td>${r.kind === 'remapped' ? `<span class="pill pill-info">CIDR Remap</span>` : r.kind === 'exit' ? `<span class="pill pill-warn">Exit Node</span>` : `<span class="pill pill-muted">Subnet Proxy</span>`}</td>
                    <td>
                      <span class="pill ${r.tunStatus === 'active' ? 'pill-connected' : 'pill-muted'}">
                        <span class="status-dot ${r.tunStatus === 'active' ? 'dot-connected' : 'dot-disconnected'}"></span>
                        ${r.tunStatus === 'active' ? 'Active' : 'Skipped'}
                      </span>
                      <span style="font-size:11.5px;color:var(--muted-foreground);margin-left:6px;">
                        ${esc(isOhos ? (zh ? r.ohosNoteZh : r.ohosNoteEn) : (zh ? r.tunNoteZh : r.tunNoteEn))}
                      </span>
                    </td>
                  </tr>
                `).join('')}
              </tbody>
            </table>
          </div>
        ` : `
          <div class="peer-cards-grid">
            ${window.ET_SUBNET_ROUTES.map(r => `
              <div class="et-card" style="display:flex;flex-direction:column;gap:7px;">
                <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;">
                  <span class="mono" style="font-weight:600;font-size:13px;">${esc(r.advertisedCidr)}${r.mappedCidr ? ` → ${esc(r.mappedCidr)}` : ''}</span>
                  <span class="pill ${r.tunStatus === 'active' ? 'pill-connected' : 'pill-muted'}">${r.tunStatus === 'active' ? 'Active' : 'Skipped'}</span>
                </div>
                <div style="font-size:12px;color:var(--muted-foreground);">${zh ? '节点' : 'Via'}: <strong>${esc(r.viaPeer)}</strong> (<span class="mono">${esc(maskIp(r.viaIp))}</span>)</div>
                <div style="font-size:11.5px;color:var(--text-faint);">${esc(isOhos ? (zh ? r.ohosNoteZh : r.ohosNoteEn) : (zh ? r.tunNoteZh : r.tunNoteEn))}</div>
              </div>
            `).join('')}
          </div>
        `}
      </div>
    `;
  }

  function renderVpnPortalTab() {
    const zh = state.lang === 'zh';
    const net = getSelectedNet();
    const selClient = state.portalClients.find(c => c.id === state.selectedWgClientId) || state.portalClients[0];
    const conf = window.etBuildWgConf(selClient, net, state.privacyVault);

    return `
      <div style="display:flex;flex-direction:column;gap:12px;">
        <div class="et-card" style="display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;">
          <div>
            <div class="card-title">${window.etIcon('key', 14)} WireGuard VPN Portal <span class="pill pill-connected">Running</span></div>
            <div class="mono" style="font-size:12px;color:var(--muted-foreground);margin-top:3px;">
              Listen: ${esc(net.vpnPortalListen)} · Subnet: ${esc(net.vpnPortalCidr)} · ${state.portalClients.length} / 64 ${zh ? '客户端' : 'clients'}
            </div>
          </div>
          <button type="button" class="btn btn-sm" data-act="open-add-wg">
            ${window.etIcon('plus', 13)}<span>${t('addClient')}</span>
          </button>
        </div>

        <div class="portal-grid">
          <div style="display:flex;flex-direction:column;gap:8px;">
            ${state.portalClients.map(c => `
              <div class="profile-card ${selClient.id === c.id ? 'selected' : ''}" data-act="select-wg" data-id="${c.id}" style="cursor:pointer;">
                <div class="profile-card-left">
                  <div class="profile-card-title">
                    <span class="status-dot ${c.status === 'online' ? 'dot-connected' : c.status === 'connecting' ? 'dot-connecting' : 'dot-disconnected'}"></span>
                    <span>${esc(c.name)}</span>
                    <span class="pill ${c.status === 'online' ? 'pill-connected' : c.status === 'connecting' ? 'pill-info' : 'pill-muted'}" style="height:18px;font-size:10.5px;">${c.status}</span>
                  </div>
                  <div class="mono" style="font-size:11.5px;color:var(--muted-foreground);">${esc(maskIp(c.tunnelIp))} · ${esc(maskIp(c.endpoint))}</div>
                  <div class="badge-strip mono" style="font-size:11px;color:var(--text-faint);">
                    <span>↓ ${c.rx} / ↑ ${c.tx}</span>
                    ${c.groups.map(g => `<span class="meta-chip" style="height:18px;font-size:10px;">group:${esc(g)}</span>`).join('')}
                  </div>
                </div>
                <button type="button" class="btn btn-xs btn-ghost btn-icon" data-act="delete-wg" data-id="${c.id}" title="${zh ? '移除客户端' : 'Remove'}">
                  ${window.etIcon('trash', 13)}
                </button>
              </div>
            `).join('')}
          </div>

          <div class="et-card" style="display:flex;flex-direction:column;gap:10px;">
            <div class="card-title-row" style="margin-bottom:0;">
              <span class="card-title">${esc(selClient.name)} · WireGuard QR</span>
              <span class="mono" style="font-size:11.5px;color:var(--muted-foreground);">${esc(maskIp(selClient.tunnelIp))}</span>
            </div>
            <div class="qr-preview-box">
              ${window.etGenerateQrSvg(`wg:${selClient.id}:${selClient.tunnelIp}:${net.name}`, 148)}
              <div style="display:flex;gap:6px;flex-wrap:wrap;justify-content:center;">
                <button type="button" class="btn btn-sm" data-act="copy" data-val="${esc(conf)}" data-label="WireGuard .conf">
                  ${window.etIcon('copy', 12)}<span>${zh ? '复制 .conf' : 'Copy .conf'}</span>
                </button>
                <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? `已导出 ${selClient.name}.conf` : `Exported ${selClient.name}.conf`}">
                  ${window.etIcon('download', 12)}<span>${zh ? '下载 .conf' : 'Download'}</span>
                </button>
              </div>
            </div>
            <pre class="code-block">${esc(conf)}</pre>
          </div>
        </div>
      </div>
    `;
  }

  function renderConnectorsAclTab() {
    const zh = state.lang === 'zh';
    const net = getSelectedNet();
    return `
      <div style="display:flex;flex-direction:column;gap:12px;">
        <div class="et-card">
          <div class="card-title-row">
            <span class="card-title">${window.etIcon('server', 14)} ${zh ? '初始节点连接器 (Connectors)' : 'Initial Node Connectors'}</span>
            <span class="pill pill-connected mono">2 Connected · 1 Connecting</span>
          </div>
          <div class="kv-list">
            ${window.ET_CONNECTORS.map(cn => `
              <div class="kv-row">
                <span class="mono" style="font-weight:500;">${esc(cn.url)}</span>
                <div style="display:flex;align-items:center;gap:8px;">
                  <span class="mono" style="color:var(--muted-foreground);">${esc(cn.rtt)}</span>
                  <span class="pill ${cn.state === 'connected' ? 'pill-connected' : 'pill-info'}">${cn.state}</span>
                </div>
              </div>
            `).join('')}
          </div>
        </div>

        ${net.aclEnabled && net.aclRules && net.aclRules.length > 0 ? `<div class="et-card">
          <div class="card-title-row">
            <span class="card-title">${window.etIcon('shieldCheck', 14)} ${zh ? 'ACL 规则命中统计' : 'ACL Rule Hit Counters'}</span>
            <button type="button" class="btn btn-xs" data-act="open-editor-tab" data-tab="acl">${zh ? '编辑策略' : 'Edit ACL'}</button>
          </div>
          <div class="kv-list">
            ${net.aclRules.map(r => `
              <div class="kv-row" style="flex-wrap:wrap;">
                <div style="display:flex;align-items:center;gap:7px;">
                  <span class="pill ${r.action === 'Allow' ? 'pill-connected' : 'pill-error'}">${r.action}</span>
                  <span class="mono" style="font-weight:600;">#${r.priority} ${esc(r.proto)}</span>
                  <span class="mono" style="color:var(--muted-foreground);">${esc(r.src)} → ${esc(r.dst)}</span>
                </div>
                <span class="mono" style="font-weight:600;">${r.hits.toLocaleString()} pkts · ${r.bytes}</span>
              </div>
            `).join('')}
          </div>
        </div>` : window.ET_V2.renderEmptyPanel({
          icon: 'shield', muted: true,
          title: esc(t('emptyAclTitle')),
          desc: esc(t('emptyAclDesc')),
          actionsHtml: `<button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="acl">${window.etIcon('shield', 13)}<span>${esc(t('emptyAclCta'))}</span></button>`
        })}
      </div>
    `;
  }

  function renderPeersView() {
    if (state.device === 'desktop') {
      return window.ET_V2.renderDesktopPeersFlush(getV2Ctx());
    }
    const zh = state.lang === 'zh';
    const net = getSelectedNet();
    const isRunning = isNetRunning(net);
    const routes = state.subnetRoutes || [];
    const connectors = state.connectors || [];
    const subtabs = [
      { id: 'peers', label: `${t('peersTab')} (${isRunning ? state.peers.length : 0})` },
      { id: 'routes', label: `${t('routesTab')} (${isRunning ? routes.length : 0})` },
      { id: 'portal', label: `${t('portalTab')} (${net && net.vpnPortalEnabled ? state.portalClients.length : 0})` },
      { id: 'connectors', label: t('connectorsTab') }
    ];

    if (!net) {
      return `
        <div style="display:flex;flex-direction:column;gap:12px;">
          <h2 class="section-title">${t('navPeers')}</h2>
          ${window.ET_V2.renderEmptyPanel({
            icon: 'mesh',
            title: esc(t('emptyNetTitle')),
            desc: esc(t('emptyNetDesc')),
            actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="create-blank-draft">${window.etIcon('plus', 13)}<span>${esc(t('emptyNetCtaDesktop'))}</span></button>`
          })}
        </div>
      `;
    }

    const renderTabletEmptyPeers = () => {
      if (!isRunning) {
        return window.ET_V2.renderEmptyPanel({
          icon: 'peers', muted: true,
          title: esc(t('emptyPeersStoppedTitle')),
          desc: esc(t('emptyPeersStoppedDesc')),
          actionsHtml: `
            <button type="button" class="btn btn-primary btn-sm" data-act="start-net" data-id="${net.id}">${window.etIcon('play', 12)}<span>${zh ? `连接 ${esc(net.name)}` : `Connect ${esc(net.name)}`}</span></button>
            <button type="button" class="btn btn-sm" data-act="open-editor" data-id="${net.id}">${window.etIcon('edit', 12)}<span>${esc(t('editConfig'))}</span></button>
          `
        });
      }
      if (state.peers.filter(p => p.pathType !== 'local').length === 0) {
        return `
          ${window.ET_V2.renderLocalNodeBar(getV2Ctx(), net, false)}
          ${window.ET_V2.renderEmptyPanel({
            icon: 'peers',
            title: esc(t('emptyPeersNoneTitle')),
            desc: esc(t('emptyPeersNoneDesc')),
            actionsHtml: `
              <button type="button" class="btn btn-primary btn-sm" data-act="open-share" data-id="${net.id}">${window.etIcon('qr', 13)}<span>${esc(t('emptyShareQrBtn'))}</span></button>
              <button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="basic">${window.etIcon('edit', 13)}<span>${esc(t('emptyEditPeersBtn'))}</span></button>
            `
          })}
        `;
      }
      return '';
    };

    const emptyPeersCheck = state.peersSubtab === 'peers' ? renderTabletEmptyPeers() : '';
    if (emptyPeersCheck) {
      return `
        <div style="display:flex;flex-direction:column;gap:12px;">
          <div class="section-header" style="margin-bottom:0;">
            <h2 class="section-title">${t('navPeers')}</h2>
            <div class="et-tabs" role="tablist">
              ${subtabs.map(st => `<button type="button" role="tab" aria-selected="${state.peersSubtab === st.id}" class="et-tab ${state.peersSubtab === st.id ? 'active' : ''}" data-act="set-peers-subtab" data-val="${st.id}">${st.label}</button>`).join('')}
            </div>
          </div>
          ${emptyPeersCheck}
        </div>
      `;
    }

    if (state.peersSubtab === 'routes' && (!isRunning || routes.length === 0)) {
      return `
        <div style="display:flex;flex-direction:column;gap:12px;">
          <div class="section-header" style="margin-bottom:0;">
            <h2 class="section-title">${t('navPeers')}</h2>
            <div class="et-tabs" role="tablist">${subtabs.map(st => `<button type="button" role="tab" aria-selected="${state.peersSubtab === st.id}" class="et-tab ${state.peersSubtab === st.id ? 'active' : ''}" data-act="set-peers-subtab" data-val="${st.id}">${st.label}</button>`).join('')}</div>
          </div>
          ${window.ET_V2.renderEmptyPanel({
            icon: 'route', muted: !isRunning,
            title: esc(t('emptyRoutesTitle')),
            desc: esc(t('emptyRoutesDesc')),
            actionsHtml: `<button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="routing">${window.etIcon('route', 13)}<span>${esc(t('emptyRoutesCta'))}</span></button>`
          })}
        </div>
      `;
    }

    if (state.peersSubtab === 'portal' && (!net.vpnPortalEnabled || state.portalClients.length === 0)) {
      return `
        <div style="display:flex;flex-direction:column;gap:12px;">
          <div class="section-header" style="margin-bottom:0;">
            <h2 class="section-title">${t('navPeers')}</h2>
            <div class="et-tabs" role="tablist">${subtabs.map(st => `<button type="button" role="tab" aria-selected="${state.peersSubtab === st.id}" class="et-tab ${state.peersSubtab === st.id ? 'active' : ''}" data-act="set-peers-subtab" data-val="${st.id}">${st.label}</button>`).join('')}</div>
          </div>
          ${!net.vpnPortalEnabled
            ? window.ET_V2.renderEmptyPanel({
                icon: 'key', muted: true,
                title: esc(t('emptyPortalDisabledTitle')),
                desc: esc(t('emptyPortalDisabledDesc')),
                actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="open-editor-tab" data-tab="routing">${window.etIcon('sliders', 13)}<span>${esc(t('emptyPortalEnableCta'))}</span></button>`
              })
            : `<div class="et-card" style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;"><span class="mono" style="font-size:12px;color:var(--muted-foreground);">Listen: ${esc(net.vpnPortalListen)} · Subnet: ${esc(net.vpnPortalCidr)} · 0 / 64</span></div>
               ${window.ET_V2.renderEmptyPanel({
                icon: 'qr',
                title: esc(t('emptyPortalNoClientsTitle')),
                desc: esc(t('emptyPortalNoClientsDesc')),
                actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="open-add-wg">${window.etIcon('plus', 13)}<span>${esc(t('emptyPortalAddFirstCta'))}</span></button>`
              })}`}
        </div>
      `;
    }

    if (isFoldCreaseSplit()) {
      const tabsBar = `
        <div class="et-tabs" role="tablist" style="height:auto;flex-wrap:wrap;">
          ${subtabs.map(st => `
            <button type="button" role="tab" aria-selected="${state.peersSubtab === st.id}" class="et-tab ${state.peersSubtab === st.id ? 'active' : ''}" data-act="set-peers-subtab" data-val="${st.id}">${st.label}</button>
          `).join('')}
        </div>
      `;

      if (state.peersSubtab === 'peers') {
        const q = state.peerSearch.trim().toLowerCase();
        const list = state.peers.filter(p => {
          if (state.peerFilter === 'p2p' && p.pathType !== 'p2p') return false;
          if (state.peerFilter === 'relay' && p.pathType !== 'relay') return false;
          if (q && !(p.hostname.toLowerCase().includes(q) || p.ipv4.includes(q) || p.protocol.toLowerCase().includes(q))) return false;
          return true;
        });
        const p2pCnt = state.peers.filter(p => p.pathType === 'p2p').length;
        const relayCnt = state.peers.filter(p => p.pathType === 'relay').length;
        const pathPill = (p) => p.pathType === 'local' ? `<span class="pill pill-info">Local</span>`
          : p.pathType === 'p2p' ? `<span class="pill pill-connected"><span class="status-dot dot-connected"></span>P2P</span>`
          : `<span class="pill pill-relay"><span class="status-dot dot-reconnecting"></span>Relay(${p.cost})</span>`;
        const renderCard = (p) => `
          <button type="button" class="peer-card ${state.selectedPeerId === p.id ? 'selected' : ''}" data-act="select-peer" data-id="${p.id}">
            <div class="peer-card-top">
              <div style="min-width:0;">
                <div style="font-weight:600;font-size:13.5px;display:flex;align-items:center;gap:6px;">
                  <span>${esc(p.hostname)}</span>
                  <span class="meta-chip mono" style="height:18px;font-size:10px;">${esc(p.protocol)}</span>
                </div>
                <div class="mono" style="font-size:12px;color:var(--muted-foreground);margin-top:2px;">${esc(maskIp(p.ipv4))}</div>
              </div>
              ${pathPill(p)}
            </div>
            <div class="peer-card-stats mono">
              <span>${p.cost === 0 ? 'Local TUN' : `${p.latencyMs.toFixed(1)} ms · ${p.lossPct.toFixed(1)}% loss`}</span>
              <span>↓ ${p.rxBytes} / ↑ ${p.txBytes}</span>
            </div>
          </button>`;
        const mid = Math.ceil(list.length / 2);
        return `
          <div class="crease-split-grid">
            <div class="crease-left-col">
              <h2 class="section-title">${t('navPeers')}</h2>
              ${tabsBar}
              <div class="search-box" style="max-width:none;">
                ${window.etIcon('search', 14)}
                <input type="text" class="et-input" id="peer-search-input" value="${esc(state.peerSearch)}" placeholder="${t('searchPeers')}">
              </div>
              ${list.slice(0, mid).map(renderCard).join('')}
            </div>
            <div class="crease-right-col">
              <div class="chip-row">
                <button type="button" class="filter-chip ${state.peerFilter === 'all' ? 'active' : ''}" data-act="set-peer-filter" data-val="all">${t('filterAll')} (${state.peers.length})</button>
                <button type="button" class="filter-chip ${state.peerFilter === 'p2p' ? 'active' : ''}" data-act="set-peer-filter" data-val="p2p"><span class="status-dot dot-connected"></span>${t('filterP2P')} (${p2pCnt})</button>
                <button type="button" class="filter-chip ${state.peerFilter === 'relay' ? 'active' : ''}" data-act="set-peer-filter" data-val="relay"><span class="status-dot dot-reconnecting"></span>${t('filterRelay')} (${relayCnt})</button>
              </div>
              ${list.slice(mid).map(renderCard).join('')}
            </div>
          </div>`;
      }

      if (state.peersSubtab === 'routes') {
        const isOhos = state.platform === 'harmonyos';
        const routeCard = (r) => `
          <div class="et-card" style="display:flex;flex-direction:column;gap:7px;">
            <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;">
              <span class="mono" style="font-weight:600;font-size:13px;">${esc(r.advertisedCidr)}${r.mappedCidr ? ` → ${esc(r.mappedCidr)}` : ''}</span>
              <span class="pill ${r.tunStatus === 'active' ? 'pill-connected' : 'pill-muted'}">${r.tunStatus === 'active' ? 'Active' : 'Skipped'}</span>
            </div>
            <div style="font-size:12px;color:var(--muted-foreground);">${zh ? '节点' : 'Via'}: <strong>${esc(r.viaPeer)}</strong> (<span class="mono">${esc(maskIp(r.viaIp))}</span>)</div>
            <div style="font-size:11.5px;color:var(--text-faint);">${esc(isOhos ? (zh ? r.ohosNoteZh : r.ohosNoteEn) : (zh ? r.tunNoteZh : r.tunNoteEn))}</div>
          </div>`;
        return `
          <div class="crease-split-grid">
            <div class="crease-left-col">
              <h2 class="section-title">${t('navPeers')}</h2>
              ${tabsBar}
              ${window.ET_SUBNET_ROUTES.slice(0, 2).map(routeCard).join('')}
            </div>
            <div class="crease-right-col">
              <div class="et-banner banner-info">
                <div class="banner-left">${window.etIcon('route', 15)}<div><strong>${zh ? '系统 TUN 路由表同步' : 'OS TUN Route Sync'}</strong><div style="font-size:12px;color:var(--muted-foreground);">${t('subnetRoutesDesc')}</div></div></div>
              </div>
              ${window.ET_SUBNET_ROUTES.slice(2).map(routeCard).join('')}
            </div>
          </div>`;
      }

      if (state.peersSubtab === 'portal') {
        const net = getSelectedNet();
        const selClient = state.portalClients.find(c => c.id === state.selectedWgClientId) || state.portalClients[0];
        const conf = window.etBuildWgConf(selClient, net, state.privacyVault);
        return `
          <div class="crease-split-grid">
            <div class="crease-left-col">
              <div class="section-header" style="margin-bottom:0;">
                <h2 class="section-title">${t('navPeers')}</h2>
                <button type="button" class="btn btn-sm" data-act="open-add-wg">${window.etIcon('plus', 13)}<span>${t('addClient')}</span></button>
              </div>
              ${tabsBar}
              ${state.portalClients.map(c => `
                <div class="profile-card ${selClient.id === c.id ? 'selected' : ''}" data-act="select-wg" data-id="${c.id}" style="cursor:pointer;">
                  <div class="profile-card-left">
                    <div class="profile-card-title">
                      <span class="status-dot ${c.status === 'online' ? 'dot-connected' : c.status === 'connecting' ? 'dot-connecting' : 'dot-disconnected'}"></span>
                      <span>${esc(c.name)}</span>
                      <span class="pill ${c.status === 'online' ? 'pill-connected' : c.status === 'connecting' ? 'pill-info' : 'pill-muted'}" style="height:18px;font-size:10.5px;">${c.status}</span>
                    </div>
                    <div class="mono" style="font-size:12px;color:var(--muted-foreground);">${esc(maskIp(c.tunnelIp))} · ${esc(maskIp(c.endpoint))}</div>
                  </div>
                  <button type="button" class="btn btn-xs btn-ghost btn-icon" data-act="delete-wg" data-id="${c.id}">${window.etIcon('trash', 13)}</button>
                </div>
              `).join('')}
            </div>
            <div class="crease-right-col">
              <div class="et-card" style="display:flex;flex-direction:column;gap:10px;">
                <div class="card-title-row" style="margin-bottom:0;">
                  <span class="card-title">${esc(selClient.name)} · WireGuard QR</span>
                  <span class="mono" style="font-size:11.5px;color:var(--muted-foreground);">${esc(maskIp(selClient.tunnelIp))}</span>
                </div>
                <div class="qr-preview-box">
                  ${window.etGenerateQrSvg(`wg:${selClient.id}:${selClient.tunnelIp}:${net.name}`, 140)}
                  <button type="button" class="btn btn-sm" data-act="copy" data-val="${esc(conf)}" data-label="WireGuard .conf">${window.etIcon('copy', 12)}<span>${zh ? '复制 .conf' : 'Copy .conf'}</span></button>
                </div>
                <pre class="code-block">${esc(conf)}</pre>
              </div>
            </div>
          </div>`;
      }

      const net = getSelectedNet();
      return `
        <div class="crease-split-grid">
          <div class="crease-left-col">
            <h2 class="section-title">${t('navPeers')}</h2>
            ${tabsBar}
            <div class="et-card">
              <div class="card-title-row"><span class="card-title">${window.etIcon('server', 14)} ${zh ? '初始节点连接器' : 'Initial Connectors'}</span></div>
              <div class="kv-list">
                ${window.ET_CONNECTORS.map(cn => `
                  <div class="kv-row" style="flex-wrap:wrap;">
                    <span class="mono" style="font-weight:500;font-size:11.5px;">${esc(cn.url)}</span>
                    <span class="pill ${cn.state === 'connected' ? 'pill-connected' : 'pill-info'}">${cn.state}</span>
                  </div>
                `).join('')}
              </div>
            </div>
          </div>
          <div class="crease-right-col">
            <div class="et-card">
              <div class="card-title-row">
                <span class="card-title">${window.etIcon('shieldCheck', 14)} ${zh ? 'ACL 命中统计' : 'ACL Hit Counters'}</span>
                <button type="button" class="btn btn-xs" data-act="open-editor-tab" data-tab="acl">${zh ? '编辑策略' : 'Edit ACL'}</button>
              </div>
              <div class="kv-list">
                ${(net.aclRules.length ? net.aclRules : window.ET_INITIAL_NETWORKS[0].aclRules).map(r => `
                  <div class="kv-row" style="flex-wrap:wrap;">
                    <span class="mono" style="font-weight:600;">#${r.priority} ${r.action} ${esc(r.proto)}</span>
                    <span class="mono">${r.hits.toLocaleString()} pkts · ${r.bytes}</span>
                  </div>
                `).join('')}
              </div>
            </div>
          </div>
        </div>`;
    }

    let body = '';
    if (state.peersSubtab === 'peers') body = renderPeersTableOrCards();
    else if (state.peersSubtab === 'routes') body = renderSubnetRoutesTab();
    else if (state.peersSubtab === 'portal') body = renderVpnPortalTab();
    else body = renderConnectorsAclTab();

    return `
      <div style="display:flex;flex-direction:column;gap:12px;">
        <div class="section-header" style="margin-bottom:0;">
          <h2 class="section-title">${t('navPeers')}</h2>
          <div class="et-tabs" role="tablist">
            ${subtabs.map(st => `
              <button type="button" role="tab" aria-selected="${state.peersSubtab === st.id}" class="et-tab ${state.peersSubtab === st.id ? 'active' : ''}" data-act="set-peers-subtab" data-val="${st.id}">${st.label}</button>
            `).join('')}
          </div>
        </div>
        ${body}
      </div>
    `;
  }

  function renderPeerInspectorContent(peer) {
    const zh = state.lang === 'zh';
    return `
      <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;">
        <div>
          <div style="font-size:15px;font-weight:700;">${esc(peer.hostname)}</div>
          <div class="mono" style="font-size:11.5px;color:var(--muted-foreground);">Peer ID: ${esc(peer.peerId)}</div>
        </div>
        <span class="pill ${peer.pathType === 'p2p' ? 'pill-connected' : peer.pathType === 'relay' ? 'pill-relay' : 'pill-info'}">
          ${peer.pathType === 'p2p' ? 'Direct P2P' : peer.pathType === 'relay' ? `Relay(${peer.cost})` : 'Local'}
        </span>
      </div>

      <div class="kv-list">
        <div class="kv-row"><span class="kv-k">Virtual IPv4</span><span class="kv-v mono">${esc(maskIp(peer.ipv4))}</span></div>
        <div class="kv-row"><span class="kv-k">Virtual IPv6</span><span class="kv-v mono">${esc(maskIp(peer.ipv6))}</span></div>
        <div class="kv-row"><span class="kv-k">${zh ? '传输协议 / 延迟' : 'Proto / Latency'}</span><span class="kv-v mono">${esc(peer.protocol)} · ${peer.cost === 0 ? '0 ms' : `${peer.latencyMs} ms (${peer.lossPct}% loss)`}</span></div>
        <div class="kv-row"><span class="kv-k">${zh ? '当前路径' : 'Active Path'}</span><span class="kv-v mono">${esc(peer.nextHop)}</span></div>
        <div class="kv-row"><span class="kv-k">${zh ? '延迟优先备选跳' : 'Latency-First Alt'}</span><span class="kv-v mono">${esc(peer.altHop)}</span></div>
        <div class="kv-row"><span class="kv-k">${zh ? '身份认证' : 'Auth Level'}</span><span class="kv-v">${esc(peer.authLevel)}</span></div>
        <div class="kv-row"><span class="kv-k">NAT / Version</span><span class="kv-v mono">${esc(peer.nat)} · ${esc(peer.version)}</span></div>
      </div>

      <div>
        <div class="card-title" style="margin-bottom:7px;font-size:12px;">${zh ? '底层连接与 FEC 统计' : 'Active Connections & FEC'}</div>
        <div style="display:flex;flex-direction:column;gap:7px;">
          ${peer.conns.map(c => `
            <div class="et-card-inset mono" style="font-size:11.5px;display:flex;flex-direction:column;gap:3px;">
              <div style="display:flex;justify-content:space-between;">
                <span style="font-weight:600;color:var(--accent-ink);">${esc(c.proto)} (${esc(c.dir)})</span>
                <span>${esc(c.rtt)}</span>
              </div>
              <div style="color:var(--muted-foreground);word-break:break-all;">${esc(maskIp(c.localAddr))} → ${esc(maskIp(c.remoteAddr))}</div>
              <div style="color:var(--text-faint);">FEC: ${esc(c.fec)}</div>
            </div>
          `).join('')}
        </div>
      </div>

      ${peer.proxyCidrs.length ? `
        <div>
          <div class="card-title" style="margin-bottom:6px;font-size:12px;">${zh ? '通告的子网代理' : 'Advertised Subnets'}</div>
          <div class="badge-strip">
            ${peer.proxyCidrs.map(c => `<span class="pill pill-info mono">${esc(c)}</span>`).join('')}
          </div>
        </div>
      ` : ''}

      <div style="display:flex;gap:6px;flex-wrap:wrap;padding-top:4px;">
        <button type="button" class="btn btn-sm" data-act="copy" data-val="${esc(peer.ipv4)}" data-label="Peer IP">${window.etIcon('copy', 12)}<span>${t('copyIp')}</span></button>
        <button type="button" class="btn btn-sm" data-act="probe-peer" data-host="${esc(peer.hostname)}" data-ip="${esc(peer.ipv4)}">${window.etIcon('zap', 12)}<span>${t('probePeer')}</span></button>
        <button type="button" class="btn btn-sm" data-act="filter-logs-peer" data-host="${esc(peer.hostname)}">${window.etIcon('terminal', 12)}<span>${t('filterPeerLogs')}</span></button>
      </div>
    `;
  }

  /* ------------------------------------------------------------------------
   * Desktop & Tablet View 3: Config Editor
   * ------------------------------------------------------------------------ */
  function helpBtn(key) {
    return `<button type="button" class="help-btn" data-help="${key}" aria-label="Help">?</button>`;
  }

  function checkRow(field, title, desc, checked, helpKey = '', disabled = false) {
    return `
      <div class="et-check-row" data-row-ed-bool="${field}" ${disabled ? 'aria-disabled="true"' : ''} style="${disabled ? '' : 'cursor:pointer;'}">
        ${renderCheckbox({ checked, disabled, label: title, attrs: `data-ed-bool="${field}"` })}
        <div class="switch-row-info" style="flex:1;min-width:0;">
          <div class="switch-row-title">
            <span>${title}</span>
            ${helpKey ? helpBtn(helpKey) : ''}
          </div>
          ${desc ? `<div class="switch-row-desc">${desc}</div>` : ''}
        </div>
      </div>
    `;
  }

  function renderEditorView() {
    if (!state.editorDraft && getSelectedNet()) state.editorDraft = deepClone(getSelectedNet());
    if (!state.editorDraft) return window.ET_V2.renderEmptyNetworksView(getV2Ctx());
    if (state.device === 'desktop') {
      return window.ET_V2.renderDesktopEditorV2(getV2Ctx());
    }
    const d = state.editorDraft;
    const zh = state.lang === 'zh';
    const ro = !!d.readOnlyEnv;
    const isRunning = !state.editorIsNew && ['connected', 'degraded', 'reconnecting', 'stale'].includes(d.status);

    const tabs = [
      { id: 'basic', label: t('editorBasic') },
      { id: 'routing', label: t('editorRouting') },
      { id: 'transport', label: t('editorTransport') },
      { id: 'acl', label: t('editorAcl') },
      { id: 'toml', label: t('editorToml') }
    ];

    let tabBody = '';
    if (state.editorTab === 'basic') {
      tabBody = `
        <div class="et-card" style="display:flex;flex-direction:column;gap:11px;">
          <div class="card-title">${zh ? '网络身份 (Network Identity)' : 'Network Identity'}</div>
          <div class="editor-grid-2">
            <div class="field-group">
              <label class="field-label">${zh ? '网络名称 (network_name)' : 'Network Name'}</label>
              <input class="et-input mono" data-ed-field="name" value="${esc(d.name)}" ${ro ? 'disabled' : ''}>
            </div>
            <div class="field-group">
              <label class="field-label">${zh ? '本机主机名 (hostname)' : 'Device Hostname'}</label>
              <input class="et-input mono" data-ed-field="hostname" value="${esc(d.hostname)}" placeholder="Auto OS Hostname" ${ro ? 'disabled' : ''}>
            </div>
          </div>

          <div class="editor-grid-2">
            <div class="field-group">
              <label class="field-label">
                <span>${d.useTempCredential ? (zh ? '管理员临时凭证' : 'Temporary Credential') : (zh ? '共享密钥 (network_secret)' : 'Network Secret')}</span>
                <button type="button" class="btn btn-xs btn-ghost" style="margin-left:auto;" data-act="toggle-temp-cred" ${ro ? 'disabled' : ''}>
                  ${d.useTempCredential ? (zh ? '改用共享密钥' : 'Use Shared Secret') : (zh ? '我有临时凭证' : 'Use Temp Credential')}
                </button>
              </label>
              <div style="display:flex;gap:6px;">
                <input class="et-input mono" type="${state.showSecretInEditor && !state.privacyVault ? 'text' : 'password'}" data-ed-field="${d.useTempCredential ? 'tempCredential' : 'secret'}" value="${esc(d.useTempCredential ? d.tempCredential : d.secret)}" ${ro ? 'disabled' : ''}>
                <button type="button" class="btn btn-icon" data-act="toggle-ed-secret" title="Reveal">${window.etIcon(state.showSecretInEditor ? 'eyeOff' : 'eye', 14)}</button>
              </div>
            </div>
            <div class="field-group">
              <label class="field-label">${zh ? '安全握手模式' : 'Handshake Auth'} ${helpBtn('secureMode')}</label>
              <div class="et-card-inset" style="padding:2px 10px;">
                ${checkRow('secureMode', zh ? '启用 Noise 安全模式' : 'Enable Noise Secure Mode', '', d.secureMode, '', ro)}
              </div>
            </div>
          </div>
        </div>

        <div class="et-card" style="display:flex;flex-direction:column;gap:10px;">
          <div class="card-title">${zh ? '虚拟 IPv4 分配' : 'Virtual IPv4 Addressing'}</div>
          ${checkRow('dhcp', zh ? '启用 DHCP 自动分配虚拟 IP' : 'Auto-assign Virtual IP via DHCP', zh ? '开启后由组网自动协调不冲突的 IPv4 地址' : 'Automatically negotiates a conflict-free IPv4', d.dhcp, '', ro)}
          <div class="editor-grid-2">
            <div class="field-group">
              <label class="field-label">${zh ? '静态虚拟 IPv4' : 'Static Virtual IPv4'}</label>
              <input class="et-input mono" data-ed-field="ipv4" value="${esc(state.privacyVault ? maskIp(d.ipv4) : d.ipv4)}" ${d.dhcp || ro ? 'disabled' : ''}>
            </div>
            <div class="field-group">
              <label class="field-label">${zh ? '子网掩码前缀长度' : 'Prefix Length'}</label>
              <input class="et-input mono" type="number" min="8" max="32" data-ed-field="prefix" value="${esc(d.prefix)}" ${d.dhcp || ro ? 'disabled' : ''}>
            </div>
          </div>
        </div>

        <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
          <div class="card-title-row" style="margin-bottom:0;">
            <span class="card-title">${zh ? '初始节点 (Initial Nodes)' : 'Initial Nodes (peer_urls)'}</span>
            <div style="display:flex;gap:6px;">
              <button type="button" class="btn btn-xs" data-act="open-new-import-public" ${ro ? 'disabled' : ''}>${window.etIcon('globe', 12)}<span>${zh ? '社区公共节点' : 'Public Nodes'}</span></button>
              <button type="button" class="btn btn-xs" data-act="add-draft-peer" ${ro ? 'disabled' : ''}>${window.etIcon('plus', 12)}<span>${zh ? '添加节点' : 'Add Node'}</span></button>
            </div>
          </div>
          <div style="display:flex;flex-direction:column;gap:6px;">
            ${d.peers.map((p, idx) => `
              <div class="et-card-inset" style="display:flex;align-items:center;gap:8px;padding:6px 9px;">
                <input class="et-input mono" style="flex:1;" data-ed-peer="${idx}" value="${esc(p.url)}" ${ro ? 'disabled' : ''}>
                ${p.pubkey ? `<span class="pill pill-connected mono" style="font-size:10px;">Pinned Key</span>` : ''}
                <button type="button" class="btn btn-xs btn-ghost btn-icon" data-act="rm-draft-peer" data-idx="${idx}" ${ro ? 'disabled' : ''}>${window.etIcon('trash', 13)}</button>
              </div>
            `).join('')}
          </div>
        </div>
      `;
    } else if (state.editorTab === 'routing') {
      tabBody = `
        <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
          <div class="card-title">${zh ? 'IPv6 与 Magic DNS' : 'IPv6 & Magic DNS'}</div>
          ${checkRow('enableIpv6', zh ? '启用 IPv6 传输与虚拟地址' : 'Enable IPv6 Underlay & Virtual IP', zh ? '支持 IPv6 物理打洞与虚拟 IPv6 地址分配' : 'Enables IPv6 hole-punching and virtual IPv6 addressing', d.enableIpv6, 'ipv6', ro)}
          ${checkRow('dhcpv6', zh ? '启用 DHCPv6 自动分配' : 'Enable DHCPv6 Auto-Assign', '', d.dhcpv6, '', ro || !d.enableIpv6)}
          ${checkRow('magicDns', zh ? '启用 Magic DNS 内网域名解析' : 'Enable Magic DNS Resolution', zh ? '自动接管 .et.net 等组网主机名解析 (100.100.100.101)' : 'Resolves peer hostnames via 100.100.100.101', d.magicDns, '', ro)}
          <div class="editor-grid-2">
            <div class="field-group">
              <label class="field-label">${zh ? '自定义 DNS 域 ([dns].domain)' : 'Custom DNS Domain'}</label>
              <input class="et-input mono" data-ed-field="dnsDomain" value="${esc(d.dnsDomain)}" ${ro || !d.magicDns ? 'disabled' : ''}>
            </div>
            <div class="field-group">
              <label class="field-label">${zh ? '上游 DNS 地址' : 'Upstream DNS'}</label>
              <input class="et-input mono" data-ed-field="customDns" value="${esc(d.customDns)}" ${ro ? 'disabled' : ''}>
            </div>
          </div>
        </div>

        <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
          <div class="card-title-row" style="margin-bottom:0;">
            <span class="card-title">${zh ? '子网代理与 CIDR 映射 (real → mapped)' : 'Subnet Proxy & CIDR Remapping'}</span>
            <button type="button" class="btn btn-xs" data-act="add-draft-cidr" ${ro ? 'disabled' : ''}>${window.etIcon('plus', 12)}<span>${zh ? '添加网段' : 'Add CIDR'}</span></button>
          </div>
          ${d.proxyCidrs.length === 0 ? `<div class="field-hint">${zh ? '未配置本机通告的子网代理网段' : 'No local subnet proxies configured'}</div>` : ''}
          ${d.proxyCidrs.map((c, idx) => `
            <div class="et-card-inset" style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
              <input class="et-input mono" style="flex:1;min-width:120px;" placeholder="192.168.10.0/24" data-ed-cidr-real="${idx}" value="${esc(c.real)}" ${ro ? 'disabled' : ''}>
              <span class="route-arrow">→</span>
              <input class="et-input mono" style="flex:1;min-width:120px;" placeholder="${zh ? '映射目标 CIDR (可选)' : 'Mapped CIDR (opt)'}" data-ed-cidr-map="${idx}" value="${esc(c.mapped || '')}" ${ro ? 'disabled' : ''}>
              <button type="button" class="btn btn-xs btn-ghost btn-icon" data-act="rm-draft-cidr" data-idx="${idx}" ${ro ? 'disabled' : ''}>${window.etIcon('trash', 13)}</button>
            </div>
          `).join('')}

          <div style="border-top:1px solid var(--surface-line);padding-top:6px;display:flex;flex-direction:column;gap:6px;">
            ${checkRow('manualRoutesEnabled', zh ? '手动覆盖路由表 (Manual Routes)' : 'Manual Routes Override', zh ? '覆盖对端通告的子网代理与 WireGuard 路由' : 'Overrides propagated subnet proxy & WG routes', d.manualRoutesEnabled, 'manualRoutes', ro)}
            ${d.manualRoutesEnabled ? `<div class="et-banner banner-warn" style="margin-top:2px;"><div class="banner-left">${window.etIcon('alert', 14)}<span>${zh ? '注意：已启用手动路由，自动广播的子网代理不会写入本机 TUN。' : 'Warning: Auto-propagated subnet routes are ignored while Manual Routes is active.'}</span></div></div>` : ''}
            ${checkRow('vpnPortalEnabled', zh ? '启用 WireGuard VPN 入口' : 'Enable WireGuard VPN Portal', zh ? '监听地址与客户端子网' : 'Listen address & client CIDR', d.vpnPortalEnabled, '', ro)}
            <div class="editor-grid-2" style="padding:2px 0 4px 26px;">
              <div class="field-group">
                <label class="field-label">${zh ? '入口监听地址' : 'Portal Listen'}</label>
                <input class="et-input mono" data-ed-field="vpnPortalListen" value="${esc(d.vpnPortalListen)}" ${ro || !d.vpnPortalEnabled ? 'disabled' : ''}>
              </div>
              <div class="field-group">
                <label class="field-label">${zh ? '客户端虚拟子网' : 'Client CIDR'}</label>
                <input class="et-input mono" data-ed-field="vpnPortalCidr" value="${esc(d.vpnPortalCidr)}" ${ro || !d.vpnPortalEnabled ? 'disabled' : ''}>
              </div>
            </div>
            ${checkRow('socks5Enabled', zh ? '启用本地 SOCKS5 代理' : 'Enable Local SOCKS5 Proxy', `socks5://0.0.0.0:${d.socks5Port}`, d.socks5Enabled, '', ro)}
            <div class="editor-grid-2" style="padding:2px 0 2px 26px;">
              <div class="field-group">
                <label class="field-label">${zh ? 'SOCKS5 监听端口' : 'SOCKS5 Port'}</label>
                <input class="et-input mono" type="number" min="1" max="65535" data-ed-field="socks5Port" value="${esc(d.socks5Port)}" ${ro || !d.socks5Enabled ? 'disabled' : ''}>
              </div>
            </div>
          </div>
        </div>
      `;
    } else if (state.editorTab === 'transport') {
      tabBody = `
        <div class="et-card" style="display:flex;flex-direction:column;gap:8px;">
          <div class="card-title">${zh ? '加密与压缩' : 'Encryption & Compression'}</div>
          ${checkRow('enableEncryption', zh ? '启用端到端流量加密' : 'Enable Traffic Encryption', zh ? '加密所有节点间传输的数据流量' : 'Encrypts all data traffic exchanged between mesh peers', d.enableEncryption, 'encryption', ro)}
          <div class="editor-grid-2" style="padding:4px 0;">
            <div class="field-group">
              <label class="field-label">${zh ? '加密算法 (encryption_algorithm)' : 'Encryption Algorithm'}</label>
              <select class="et-select mono" data-ed-field="encryptionAlgo" ${!d.enableEncryption || ro ? 'disabled' : ''}>
                <option value="aes-256-gcm" ${d.encryptionAlgo === 'aes-256-gcm' ? 'selected' : ''}>AES-256-GCM (Recommended)</option>
                <option value="chacha20" ${d.encryptionAlgo === 'chacha20' ? 'selected' : ''}>ChaCha20-Poly1305 (ARM/Mobile)</option>
                <option value="aes-gcm" ${d.encryptionAlgo === 'aes-gcm' ? 'selected' : ''}>AES-128-GCM (Default)</option>
                <option value="xor" ${d.encryptionAlgo === 'xor' ? 'selected' : ''}>XOR (Lightweight)</option>
              </select>
            </div>
            <div class="field-group">
              <label class="field-label">${zh ? '数据压缩 (data_compress_algo)' : 'Data Compression'} ${helpBtn('compress')}</label>
              <select class="et-select mono" data-ed-field="compressAlgo" ${ro ? 'disabled' : ''}>
                <option value="zstd" ${d.compressAlgo === 'zstd' ? 'selected' : ''}>Zstd (High Ratio)</option>
                <option value="lzo" ${d.compressAlgo === 'lzo' ? 'selected' : ''}>LZO (Low Latency)</option>
                <option value="none" ${d.compressAlgo === 'none' ? 'selected' : ''}>None (Disabled)</option>
              </select>
            </div>
          </div>
        </div>

        <div class="et-card" style="display:flex;flex-direction:column;gap:4px;">
          <div class="card-title" style="margin-bottom:5px;">${zh ? 'P2P 打洞、延迟优先与传输加速' : 'P2P Hole-Punching & Transport Acceleration'}</div>
          ${state.platform === 'harmonyos' ? `
            <div class="et-banner banner-warn" style="margin-bottom:6px;">
              <div class="banner-left">
                ${window.etIcon('info', 14)}
                <span>${zh ? 'HarmonyOS 沙箱限制：FakeTCP 与 raw ICMP 协议不可用，建议使用 WG / QUIC / UDP / WSS。' : 'HarmonyOS sandbox note: FakeTCP and raw ICMP are unavailable; use WG, QUIC, UDP, or WSS.'}</span>
              </div>
            </div>
          ` : ''}
          ${checkRow('latencyFirst', zh ? '延迟优先路由 (Latency-First)' : 'Latency-First Routing', zh ? '跨运营商弱网下优先走低 RTT 路径' : 'Prefers lowest-RTT path over direct hop count', d.latencyFirst, 'latencyFirst', ro)}
          ${checkRow('enableP2p', zh ? '允许直连 P2P 打洞' : 'Enable Direct P2P Hole-Punching', zh ? '支持 UDP / TCP / 对称 NAT 穿透' : 'UDP, TCP, and Symmetric NAT traversal', d.enableP2p, '', ro)}
          ${checkRow('enableKcpProxy', zh ? '启用 KCP 传输代理' : 'Enable KCP Proxy', zh ? '优化跨海高丢包链路下的 TCP 吞吐' : 'Accelerates TCP flows over lossy UDP links', d.enableKcpProxy, 'kcpProxy', ro)}
          ${checkRow('enableQuicProxy', zh ? '启用 QUIC 传输代理' : 'Enable QUIC Proxy', zh ? '基于 QUIC 复用组网内部 TCP 流' : 'Multiplexes internal TCP streams over QUIC', d.enableQuicProxy, '', ro)}
          ${checkRow('enableUdpFec', zh ? '启用 UDP FEC 前向纠错' : 'Enable UDP FEC', zh ? '弱网丢包恢复，降低语音/远程桌面卡顿' : 'Recovers packet loss on jittery wireless links', d.enableUdpFec, 'udpFec', ro)}
          ${checkRow('enableRelayData', zh ? '允许中继转发流量' : 'Allow Relayed Data Forwarding', zh ? '无法直连时自动降级为中继转发' : 'Falls back to relay nodes when NAT blocks P2P', d.enableRelayData, '', ro)}
          ${checkRow('enableTun', zh ? '创建系统虚拟网卡 (TUN)' : 'Create OS TUN Interface', zh ? '关闭即无 TUN 模式 (no_tun，仅 SOCKS5/端口转发)' : 'Disable for no_tun userspace-only proxy mode', d.enableTun, '', ro)}
        </div>

        <div class="et-card">
          <div class="card-title" style="margin-bottom:9px;">${zh ? '接口与底层参数' : 'Interface & Low-Level Tuning'}</div>
          <div class="editor-grid-2">
            <div class="field-group"><label class="field-label">MTU (400–1380)</label><input class="et-input mono" type="number" min="400" max="1380" data-ed-field="mtu" value="${esc(d.mtu)}" ${ro ? 'disabled' : ''}></div>
            <div class="field-group"><label class="field-label">${zh ? '自定义 STUN 服务器' : 'Custom STUN Servers'}</label><input class="et-input mono" data-ed-field="stunServers" value="${esc(d.stunServers)}" ${ro ? 'disabled' : ''}></div>
            <div class="field-group"><label class="field-label">${zh ? '网卡名 (dev_name)' : 'TUN Device Name'}</label><input class="et-input mono" data-ed-field="devName" value="${esc(d.devName)}" placeholder="Auto" ${ro ? 'disabled' : ''}></div>
            <div class="field-group"><label class="field-label">Linux SO_MARK (socket_mark)</label><input class="et-input mono" data-ed-field="socketMark" value="${esc(d.socketMark)}" placeholder="e.g. 0x1a4" ${ro ? 'disabled' : ''}></div>
          </div>
        </div>
      `;
    } else if (state.editorTab === 'acl') {
      tabBody = `
        <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
          <div class="card-title-row" style="margin-bottom:0;">
            <span class="card-title">${zh ? '端口转发 (Port Forwards)' : 'Port Forwards'}</span>
            <button type="button" class="btn btn-xs" data-act="add-draft-pf" ${ro ? 'disabled' : ''}>${window.etIcon('plus', 12)}<span>${zh ? '新增规则' : 'Add Forward'}</span></button>
          </div>
          ${d.portForwards.length === 0 ? `<div class="field-hint">${zh ? '暂无端口转发映射' : 'No port forward mappings configured'}</div>` : ''}
          ${d.portForwards.map((pf, idx) => `
            <div class="et-card-inset" style="display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;">
              <div class="mono" style="font-size:12px;">
                <span class="pill pill-info" style="margin-right:6px;">${esc(pf.proto.toUpperCase())}</span>
                <strong>${esc(pf.bind)}</strong> <span class="route-arrow">→</span> <strong>${esc(maskIp(pf.dst))}</strong>
                ${pf.comment ? `<span style="color:var(--muted-foreground);margin-left:6px;">(${esc(pf.comment)})</span>` : ''}
              </div>
              <button type="button" class="btn btn-xs btn-ghost btn-icon" data-act="rm-draft-pf" data-idx="${idx}" ${ro ? 'disabled' : ''}>${window.etIcon('trash', 13)}</button>
            </div>
          `).join('')}
        </div>

        <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
          <div class="card-title">${window.etIcon('shield', 14)} ${zh ? '意图驱动 ACL 访问控制' : 'Intent-Based ACL Policy'}</div>
          ${checkRow('aclEnabled', zh ? '启用 ACL 访问控制策略' : 'Enable ACL Access Control Policy', zh ? '按分组、端口与速率限制控制节点互访（保存配置后生效）' : 'Enforces group, port, and rate-limited policies upon save', d.aclEnabled, '', ro)}
          ${d.aclEnabled ? `
            <div class="field-group">
              <label class="field-label">${zh ? 'Inbound 默认动作' : 'Inbound Default Action'}</label>
              <select class="et-select" data-ed-field="aclDefaultInbound" ${ro ? 'disabled' : ''}>
                <option value="allow" ${d.aclDefaultInbound === 'allow' ? 'selected' : ''}>Allow (${zh ? '放行未匹配流量' : 'Allow unmatched traffic'})</option>
                <option value="drop" ${d.aclDefaultInbound === 'drop' ? 'selected' : ''}>Drop (${zh ? '零信任默认拒绝' : 'Zero-trust default deny'})</option>
              </select>
            </div>
            <div class="kv-list">
              ${(d.aclRules.length ? d.aclRules : window.ET_INITIAL_NETWORKS[0].aclRules).map(r => `
                <div class="kv-row" style="flex-wrap:wrap;">
                  <div style="display:flex;align-items:center;gap:6px;">
                    <span class="pill ${r.action === 'Allow' ? 'pill-connected' : 'pill-error'}">${r.action}</span>
                    <span class="mono" style="font-weight:600;">P${r.priority} · ${esc(r.proto)}</span>
                  </div>
                  <span class="mono" style="color:var(--muted-foreground);">${esc(r.src)} → ${esc(r.dst)}</span>
                </div>
              `).join('')}
            </div>
          ` : `<div class="field-hint">${zh ? '开启 ACL 后可按组、端口与速率限制控制节点互访。' : 'Enable ACL to enforce group, port, and rate-limited policies.'}</div>`}
        </div>
      `;
    } else {
      const tomlText = window.etBuildToml(d, { maskSecrets: state.privacyVault });
      tabBody = `
        <div class="et-card" style="display:flex;flex-direction:column;gap:10px;">
          <div class="card-title-row" style="margin-bottom:0;">
            <span class="pill pill-connected">${window.etIcon('check', 12)} ${t('liveTomlValid')}</span>
            <div style="display:flex;gap:6px;">
              <button type="button" class="btn btn-xs" data-act="copy" data-val="${esc(tomlText)}" data-label="TOML">${window.etIcon('copy', 12)}<span>Copy</span></button>
              <button type="button" class="btn btn-xs" data-act="toast-msg" data-msg="${zh ? `已导出 ${d.name}.toml` : `Exported ${d.name}.toml`}">${window.etIcon('download', 12)}<span>.toml</span></button>
            </div>
          </div>
          <div class="toml-viewer">${window.etHighlightToml(tomlText)}</div>
        </div>
      `;
    }

    const headerBlock = `
      <div class="section-header" style="margin-bottom:0;">
        <div style="display:flex;align-items:center;gap:10px;flex-wrap:wrap;">
          <button type="button" class="btn btn-sm" data-act="cancel-editor">${window.etIcon('arrowLeft', 13)}<span>${t('back')}</span></button>
          <div>
            <h2 class="section-title" style="font-size:15.5px;">${state.editorIsNew ? (zh ? '新建网络配置' : 'New Network') : esc(d.name)}</h2>
            ${state.editorDirty ? `<div class="section-subtitle"><span style="color:var(--status-warn);font-weight:500;">● ${t('unsavedChanges')}</span></div>` : ''}
          </div>
        </div>
        <div style="display:flex;gap:6px;flex-wrap:wrap;">
          ${ro ? `
            <button type="button" class="btn btn-sm btn-primary" data-act="clone-net" data-id="${d.id}">${window.etIcon('copy', 12)}<span>${zh ? '另存为可编辑副本' : 'Clone Editable Copy'}</span></button>
          ` : isRunning ? `
            <button type="button" class="btn btn-sm" data-act="save-editor" data-reconnect="0">${t('saveLater')}</button>
            <button type="button" class="btn btn-sm btn-primary" data-act="save-editor" data-reconnect="1">${window.etIcon('refresh', 12)}<span>${t('saveReconnect')}</span></button>
          ` : `
            <button type="button" class="btn btn-sm btn-primary" data-act="save-editor" data-reconnect="0">${window.etIcon('check', 12)}<span>${t('saveApply')}</span></button>
          `}
        </div>
      </div>
      ${ro ? `<div class="et-banner banner-warn"><div class="banner-left">${window.etIcon('lock', 14)}<span>${t('roEnvBanner')}</span></div></div>` : ''}
      <div class="et-tabs" role="tablist" style="${isFoldCreaseSplit() ? 'height:auto;flex-wrap:wrap;' : ''}">
        ${tabs.map(tb => `
          <button type="button" role="tab" aria-selected="${state.editorTab === tb.id}" class="et-tab ${state.editorTab === tb.id ? 'active' : ''}" data-act="set-editor-tab" data-val="${tb.id}">${tb.label}</button>
        `).join('')}
      </div>
    `;

    if (isFoldCreaseSplit()) {
      const tomlText = window.etBuildToml(d, { maskSecrets: state.privacyVault });
      const leftContent = state.editorTab === 'toml'
        ? `<div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
            <div class="card-title">${window.etIcon('fileCode', 14)} ${zh ? 'TOML 配置校验' : 'TOML Validation'}</div>
            <span class="pill pill-connected" style="align-self:flex-start;">${window.etIcon('check', 12)} ${t('liveTomlValid')}</span>
            <div class="field-hint">${zh ? '右侧半屏实时展示完整语法高亮 TOML。' : 'Full syntax-highlighted TOML renders on the right half.'}</div>
            <div style="display:flex;gap:6px;flex-wrap:wrap;">
              <button type="button" class="btn btn-sm" data-act="copy" data-val="${esc(tomlText)}" data-label="TOML">${window.etIcon('copy', 12)}<span>Copy TOML</span></button>
              <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? `已导出 ${d.name}.toml` : `Exported ${d.name}.toml`}">${window.etIcon('download', 12)}<span>.toml</span></button>
            </div>
          </div>`
        : tabBody;
      return `
        <div class="crease-split-grid">
          <div class="crease-left-col">${headerBlock}${leftContent}</div>
          <div class="crease-right-col">
            <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
              <div class="card-title-row" style="margin-bottom:0;">
                <span class="card-title">${window.etIcon('fileCode', 14)} ${t('liveTomlTitle')}</span>
                <button type="button" class="btn btn-xs" data-act="copy" data-val="${esc(tomlText)}" data-label="TOML">${window.etIcon('copy', 12)}<span>Copy</span></button>
              </div>
              <span class="pill pill-connected" style="align-self:flex-start;">${window.etIcon('check', 12)} ${t('liveTomlValid')}</span>
              <div class="toml-viewer" id="live-toml-box" style="max-height:560px;">${window.etHighlightToml(tomlText)}</div>
            </div>
          </div>
        </div>
      `;
    }

    return `
      <div style="display:flex;flex-direction:column;gap:12px;">
        ${headerBlock}
        ${tabBody}
      </div>
    `;
  }

  /* ------------------------------------------------------------------------
   * Desktop & Tablet View 4: Diagnostics & Logs
   * ------------------------------------------------------------------------ */
  function renderDiagnosticsView() {
    if (state.device === 'desktop') {
      return window.ET_V2.renderDesktopDiagnosticsFlush(getV2Ctx());
    }
    const zh = state.lang === 'zh';
    const net = getSelectedNet();
    const isRunning = isNetRunning(net);
    const tabs = [
      { id: 'events', label: `${t('eventsTab')} (${state.events.length})` },
      { id: 'logs', label: t('logsTab') },
      { id: 'tools', label: t('toolsTab') }
    ];

    if (state.diagSubtab === 'events' && state.events.length === 0) {
      const cta = !net
        ? `<button type="button" class="btn btn-primary btn-sm" data-act="create-blank-draft">${window.etIcon('plus', 13)}<span>${esc(t('emptyNetCtaDesktop'))}</span></button>`
        : !isRunning
          ? `<button type="button" class="btn btn-primary btn-sm" data-act="start-net" data-id="${net.id}">${window.etIcon('play', 12)}<span>${zh ? `连接 ${esc(net.name)}` : `Connect ${esc(net.name)}`}</span></button>`
          : `<button type="button" class="btn btn-sm" data-act="set-diag-subtab" data-val="tools">${window.etIcon('zap', 12)}<span>${esc(t('emptyRunProbeCta'))}</span></button>`;
      return `
        <div style="display:flex;flex-direction:column;gap:12px;">
          <div class="section-header" style="margin-bottom:0;">
            <h2 class="section-title">${t('navDiagnostics')}</h2>
            <div class="et-tabs" role="tablist">${tabs.map(tb => `<button type="button" role="tab" aria-selected="${state.diagSubtab === tb.id}" class="et-tab ${state.diagSubtab === tb.id ? 'active' : ''}" data-act="set-diag-subtab" data-val="${tb.id}">${tb.label}</button>`).join('')}</div>
          </div>
          ${window.ET_V2.renderEmptyPanel({ icon: 'diagnostics', muted: true, title: esc(t('emptyEventsTitle')), desc: esc(t('emptyEventsDesc')), actionsHtml: cta })}
        </div>
      `;
    }

    if (state.diagSubtab === 'logs' && state.logs.length === 0) {
      return `
        <div style="display:flex;flex-direction:column;gap:12px;">
          <div class="section-header" style="margin-bottom:0;">
            <h2 class="section-title">${t('navDiagnostics')}</h2>
            <div class="et-tabs" role="tablist">${tabs.map(tb => `<button type="button" role="tab" aria-selected="${state.diagSubtab === tb.id}" class="et-tab ${state.diagSubtab === tb.id ? 'active' : ''}" data-act="set-diag-subtab" data-val="${tb.id}">${tb.label}</button>`).join('')}</div>
          </div>
          ${window.ET_V2.renderEmptyPanel({
            icon: 'terminal', muted: true,
            title: esc(t('emptyLogsTitle')),
            desc: esc(t('emptyLogsDesc')),
            actionsHtml: `<button type="button" class="btn btn-sm" data-act="set-diag-subtab" data-val="tools">${window.etIcon('zap', 12)}<span>${esc(t('emptyRunProbeCta'))}</span></button>`
          })}
        </div>
      `;
    }

    if (isFoldCreaseSplit()) {
      const diagTabs = `
        <div class="et-tabs" role="tablist" style="height:auto;flex-wrap:wrap;">
          ${tabs.map(tb => `
            <button type="button" role="tab" aria-selected="${state.diagSubtab === tb.id}" class="et-tab ${state.diagSubtab === tb.id ? 'active' : ''}" data-act="set-diag-subtab" data-val="${tb.id}">${tb.label}</button>
          `).join('')}
        </div>
      `;
      if (state.diagSubtab === 'events') {
        const renderEv = (ev) => {
          const expanded = !!state.expandedEvents[ev.id];
          const pillCls = ev.severity === 'success' ? 'pill-connected' : ev.severity === 'warn' ? 'pill-warn' : ev.severity === 'error' ? 'pill-error' : 'pill-info';
          return `
            <div class="event-item">
              <div class="event-top">
                <div style="display:flex;flex-direction:column;gap:4px;min-width:0;">
                  <span class="pill ${pillCls} mono" style="align-self:flex-start;">${esc(ev.type)}</span>
                  <strong style="font-size:13px;">${esc(zh ? ev.titleZh : ev.titleEn)}</strong>
                  <div style="font-size:12px;color:var(--muted-foreground);">${esc(zh ? ev.detailZh : ev.detailEn)}</div>
                </div>
                <button type="button" class="btn btn-xs" data-act="toggle-ev-json" data-id="${ev.id}">${window.etIcon('fileCode', 12)}</button>
              </div>
              ${expanded ? `<pre class="code-block" style="margin:0;">${esc(JSON.stringify(ev.raw, null, 2))}</pre>` : ''}
            </div>`;
        };
        return `
          <div class="crease-split-grid">
            <div class="crease-left-col"><h2 class="section-title">${t('navDiagnostics')}</h2>${diagTabs}${state.events.slice(0, 3).map(renderEv).join('')}</div>
            <div class="crease-right-col">${state.events.slice(3).map(renderEv).join('')}</div>
          </div>`;
      }
      if (state.diagSubtab === 'logs') {
        const levels = ['ERROR', 'WARN', 'INFO', 'DEBUG', 'TRACE'];
        const q = state.logSearch.trim().toLowerCase();
        const filtered = state.logs.filter(l => state.logLevels[l.level] && (state.logSource === 'All' || l.src === state.logSource) && (!q || l.msg.toLowerCase().includes(q) || l.src.toLowerCase().includes(q)));
        return `
          <div class="crease-split-grid">
            <div class="crease-left-col">
              <h2 class="section-title">${t('navDiagnostics')}</h2>
              ${diagTabs}
              <div class="et-card" style="display:flex;flex-direction:column;gap:10px;">
                <div class="search-box" style="max-width:none;">${window.etIcon('search', 13)}<input type="text" class="et-input" id="log-search-input" value="${esc(state.logSearch)}" placeholder="${t('searchLogs')}"></div>
                <div class="chip-row">${levels.map(lv => `<button type="button" class="filter-chip mono ${state.logLevels[lv] ? 'active' : ''}" data-act="toggle-log-lvl" data-val="${lv}">${lv}</button>`).join('')}</div>
                <div style="display:flex;gap:6px;flex-wrap:wrap;">
                  <select class="et-select" id="log-source-select" style="width:auto;font-size:12px;">${['All', 'Core', 'Extension', 'App'].map(s => `<option value="${s}" ${state.logSource === s ? 'selected' : ''}>${s}</option>`).join('')}</select>
                  <button type="button" class="btn btn-sm ${state.logsPaused ? 'selected' : ''}" data-act="toggle-log-pause">${window.etIcon(state.logsPaused ? 'play' : 'pause', 12)}<span>${state.logsPaused ? t('followLogs') : t('pauseLogs')}</span></button>
                  <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '已导出脱敏诊断包' : 'Exported diagnostic bundle'}">${window.etIcon('download', 12)}<span>${t('exportDiag')}</span></button>
                </div>
              </div>
            </div>
            <div class="crease-right-col">
              <div class="log-console">${filtered.map(l => `<div class="log-line"><span class="log-lvl lvl-${l.level}">${l.level}</span><span class="log-msg">${esc(l.msg)}</span></div>`).join('')}</div>
            </div>
          </div>`;
      }
      return `
        <div class="crease-split-grid">
          <div class="crease-left-col">
            <h2 class="section-title">${t('navDiagnostics')}</h2>
            ${diagTabs}
            <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
              <div class="card-title">${window.etIcon('globe', 14)} Magic DNS ${zh ? '解析测试' : 'Lookup'}</div>
              <div style="display:flex;gap:6px;">
                <input class="et-input mono" id="dns-query-input" value="${esc(state.dnsQueryInput)}">
                <button type="button" class="btn btn-primary btn-sm" data-act="run-dns">${zh ? '解析' : 'Query'}</button>
              </div>
              <div class="et-card-inset mono" style="font-size:12px;">${state.toolResults.dns ? esc(state.toolResults.dns) : '—'}</div>
            </div>
          </div>
          <div class="crease-right-col">
            <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
              <div class="card-title">${window.etIcon('zap', 14)} ${zh ? '节点连通性探测' : 'Connectivity Probe'}</div>
              <div style="display:flex;gap:6px;">
                <select class="et-select mono" id="probe-target-select"><option value="bj-office-gw (10.126.126.2)">bj-office-gw</option><option value="hk-edge-01 (10.126.126.1)">hk-edge-01</option></select>
                <button type="button" class="btn btn-primary btn-sm" data-act="run-conn">${zh ? '探测' : 'Probe'}</button>
              </div>
              <div class="et-card-inset mono" style="font-size:12px;">${state.toolResults.conn ? esc(state.toolResults.conn) : (zh ? '选择节点并运行探测' : 'Run reachability probe')}</div>
            </div>
            <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
              <div class="card-title-row" style="margin-bottom:0;"><span class="card-title">${window.etIcon('network', 14)} STUN & NAT</span><button type="button" class="btn btn-sm" data-act="run-stun">${zh ? '重新检测' : 'Run STUN'}</button></div>
              <div class="et-card-inset mono" style="font-size:12px;">${state.toolResults.stun ? esc(state.toolResults.stun) : `UDP: PortRestricted · TCP: OpenInternet`}</div>
            </div>
          </div>
        </div>`;
    }

    let body = '';
    if (state.diagSubtab === 'events') {
      body = `
        <div class="event-list">
          ${state.events.map(ev => {
            const expanded = !!state.expandedEvents[ev.id];
            const pillCls = ev.severity === 'success' ? 'pill-connected' : ev.severity === 'warn' ? 'pill-warn' : ev.severity === 'error' ? 'pill-error' : 'pill-info';
            return `
              <div class="event-item">
                <div class="event-top">
                  <div style="display:flex;flex-direction:column;gap:4px;">
                    <div style="display:flex;align-items:center;gap:7px;flex-wrap:wrap;">
                      <span class="pill ${pillCls} mono">${esc(ev.type)}</span>
                      <strong style="font-size:13px;">${esc(zh ? ev.titleZh : ev.titleEn)}</strong>
                    </div>
                    <div style="font-size:12px;color:var(--muted-foreground);">${esc(zh ? ev.detailZh : ev.detailEn)}</div>
                  </div>
                  <div style="display:flex;flex-direction:column;align-items:flex-end;gap:5px;flex-shrink:0;">
                    <span class="mono" style="font-size:11px;color:var(--text-faint);">${ev.time} · ${esc(zh ? ev.relZh : ev.relEn)}</span>
                    <button type="button" class="btn btn-xs" data-act="toggle-ev-json" data-id="${ev.id}">${window.etIcon('fileCode', 12)}<span>${t('rawJson')}</span></button>
                  </div>
                </div>
                ${expanded ? `<pre class="code-block" style="margin:0;">${esc(JSON.stringify(ev.raw, null, 2))}</pre>` : ''}
              </div>
            `;
          }).join('')}
        </div>`;
    } else if (state.diagSubtab === 'logs') {
      const levels = ['ERROR', 'WARN', 'INFO', 'DEBUG', 'TRACE'];
      const q = state.logSearch.trim().toLowerCase();
      const filtered = state.logs.filter(l => {
        if (!state.logLevels[l.level]) return false;
        if (state.logSource !== 'All' && l.src !== state.logSource) return false;
        if (q && !(l.msg.toLowerCase().includes(q) || l.src.toLowerCase().includes(q))) return false;
        return true;
      });
      const highlightMsg = (msg) => {
        const safe = esc(state.privacyVault ? msg.replace(/\b\d+\.\d+\.\d+\.\d+\b/g, m => maskIp(m)) : msg);
        if (!q) return safe;
        const re = new RegExp(`(${q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')})`, 'gi');
        return safe.replace(re, '<mark class="log-mark">$1</mark>');
      };
      body = `
        <div style="display:flex;flex-direction:column;gap:9px;">
          <div class="toolbar-row" style="margin-bottom:0;">
            <div class="search-box">${window.etIcon('search', 13)}<input type="text" class="et-input" id="log-search-input" value="${esc(state.logSearch)}" placeholder="${t('searchLogs')}"></div>
            <div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center;">
              <select class="et-select" id="log-source-select" style="width:auto;font-size:12px;">${['All', 'Core', 'Extension', 'App'].map(s => `<option value="${s}" ${state.logSource === s ? 'selected' : ''}>${s}</option>`).join('')}</select>
              <button type="button" class="btn btn-sm ${state.logsPaused ? 'selected' : ''}" data-act="toggle-log-pause">${window.etIcon(state.logsPaused ? 'play' : 'pause', 12)}<span>${state.logsPaused ? t('followLogs') : t('pauseLogs')}</span></button>
              <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '已导出脱敏诊断包 easytier-diag-20261225.zip' : 'Exported sanitized bundle easytier-diag-20261225.zip'}">${window.etIcon('download', 12)}<span>${t('exportDiag')}</span></button>
            </div>
          </div>
          <div class="chip-row">
            ${levels.map(lv => `<button type="button" class="filter-chip mono ${state.logLevels[lv] ? 'active' : ''}" data-act="toggle-log-lvl" data-val="${lv}">${lv} (${state.logs.filter(l => l.level === lv).length})</button>`).join('')}
          </div>
          ${filtered.length === 0 ? window.ET_V2.renderEmptyPanel({
            icon: 'search', muted: true,
            title: esc(t('emptyLogsNoMatchTitle')),
            desc: esc(t('emptyLogsNoMatchDesc')),
            actionsHtml: `<button type="button" class="btn btn-sm" data-act="clear-log-filters">${window.etIcon('close', 12)}<span>${esc(t('emptyClearFilters'))}</span></button>`
          }) : `<div class="log-console">${filtered.map(l => `
              <div class="log-line"><span class="log-ts">${l.ts}</span><span class="log-lvl lvl-${l.level}">${l.level}</span><span class="log-src">${l.src}</span><span class="log-msg">${highlightMsg(l.msg)}</span></div>
            `).join('')}</div>`}
        </div>`;
    } else {
      body = `
        <div class="tools-grid">
          <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
            <div class="card-title">${window.etIcon('globe', 14)} Magic DNS ${zh ? '解析测试' : 'Lookup'}</div>
            <div style="display:flex;gap:6px;">
              <input class="et-input mono" id="dns-query-input" value="${esc(state.dnsQueryInput)}">
              <button type="button" class="btn btn-primary btn-sm" data-act="run-dns">${zh ? '解析' : 'Query'}</button>
            </div>
            <div class="et-card-inset mono" style="font-size:12px;">${state.toolResults.dns ? esc(state.privacyVault ? state.toolResults.dns.replace(/\d+\.\d+\.\d+\.\d+/g, m => maskIp(m)) : state.toolResults.dns) : (zh ? '点击解析以查询内网域名' : 'Run a query against 100.100.100.101')}</div>
          </div>
          <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
            <div class="card-title">${window.etIcon('zap', 14)} ${zh ? '节点连通性探测 (TCP / HTTP 204)' : 'Connectivity Probe (TCP / HTTP 204)'}</div>
            ${state.platform === 'harmonyos' ? `<div class="field-hint" style="color:var(--status-warn);">${zh ? 'HarmonyOS 沙箱限制 raw ICMP，已自动使用 TCP/HTTP 204 探测' : 'HarmonyOS sandbox blocks raw ICMP; using TCP/HTTP 204 probe'}</div>` : ''}
            <div style="display:flex;gap:6px;">
              <select class="et-select mono" id="probe-target-select">
                <option value="bj-office-gw (10.126.126.2)" ${state.probeTarget.includes('bj-office') ? 'selected' : ''}>bj-office-gw (10.126.126.2)</option>
                <option value="hk-edge-01 (10.126.126.1)" ${state.probeTarget.includes('hk-edge') ? 'selected' : ''}>hk-edge-01 (10.126.126.1)</option>
                <option value="sz-nas-pve (10.126.126.20)" ${state.probeTarget.includes('sz-nas') ? 'selected' : ''}>sz-nas-pve (10.126.126.20)</option>
              </select>
              <button type="button" class="btn btn-primary btn-sm" data-act="run-conn">${zh ? '探测' : 'Probe'}</button>
            </div>
            <div class="et-card-inset mono" style="font-size:12px;">${state.toolResults.conn ? esc(state.toolResults.conn) : (zh ? '选择节点并运行端到端延迟探测' : 'Select a peer and run reachability probe')}</div>
          </div>
          <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
            <div class="card-title">${window.etIcon('network', 14)} STUN & NAT ${zh ? '类型检测' : 'Type Check'}</div>
            <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;">
              <span class="mono" style="font-size:12px;color:var(--muted-foreground);">stun.easytier.cn:3478</span>
              <button type="button" class="btn btn-sm" data-act="run-stun">${zh ? '重新检测' : 'Run STUN'}</button>
            </div>
            <div class="et-card-inset mono" style="font-size:12px;">${state.toolResults.stun ? esc(state.toolResults.stun) : `UDP: PortRestricted · TCP: OpenInternet · Mapped: ${maskIp('114.242.19.88:41902')}`}</div>
          </div>
          <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
            <div class="card-title">${window.etIcon('fileCode', 14)} ${zh ? '生效配置快照 (Effective TOML)' : 'Effective Runtime TOML'}</div>
            <div class="field-hint">${zh ? '查看 EasyTier Core 当前实际生效的合并配置' : 'Inspect merged configuration running in easytier-core'}</div>
            <div><button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="toml">${zh ? '查看生效 TOML' : 'Inspect Effective TOML'}</button></div>
          </div>
        </div>`;
    }

    return `
      <div style="display:flex;flex-direction:column;gap:12px;">
        <div class="section-header" style="margin-bottom:0;">
          <h2 class="section-title">${t('navDiagnostics')}</h2>
          <div class="et-tabs" role="tablist">
            ${tabs.map(tb => `<button type="button" role="tab" aria-selected="${state.diagSubtab === tb.id}" class="et-tab ${state.diagSubtab === tb.id ? 'active' : ''}" data-act="set-diag-subtab" data-val="${tb.id}">${tb.label}</button>`).join('')}
          </div>
        </div>
        ${body}
      </div>
    `;
  }

  /* ------------------------------------------------------------------------
   * Desktop & Tablet View 5: Settings
   * ------------------------------------------------------------------------ */
  function renderSettingsView() {
    if (state.device === 'desktop') {
      return window.ET_V2.renderDesktopSettingsV2(getV2Ctx());
    }
    const zh = state.lang === 'zh';
    const isOhos = state.platform === 'harmonyos';

    const appearanceCard = `
      <section class="et-card" style="display:flex;flex-direction:column;gap:8px;">
        <div class="card-title">${window.etIcon('sliders', 14)} ${t('settingsAppearance')}</div>
        <div class="switch-row">
          <div class="switch-row-info"><div class="switch-row-title">${t('themeLabel')}</div><div class="switch-row-desc">${zh ? '切换浅色或深色界面外观' : 'Switch between light and dark appearance'}</div></div>
          <div class="et-tabs">
            <button type="button" class="et-tab ${state.theme === 'light' ? 'active' : ''}" data-act="set-theme" data-val="light">${t('light')}</button>
            <button type="button" class="et-tab ${state.theme === 'dark' ? 'active' : ''}" data-act="set-theme" data-val="dark">${t('dark')}</button>
          </div>
        </div>
        <div class="switch-row">
          <div class="switch-row-info"><div class="switch-row-title">${t('langLabel')}</div></div>
          <div class="et-tabs">
            <button type="button" class="et-tab ${state.lang === 'zh' ? 'active' : ''}" data-act="set-lang" data-val="zh">简体中文</button>
            <button type="button" class="et-tab ${state.lang === 'en' ? 'active' : ''}" data-act="set-lang" data-val="en">English</button>
          </div>
        </div>
        <div class="switch-row">
          <div class="switch-row-info"><div class="switch-row-title">${t('densityLabel')}</div><div class="switch-row-desc">${zh ? '调整表格行高与工作区留白密度' : 'Adjusts table row height and workspace padding'}</div></div>
          <div class="et-tabs">
            ${['compact', 'standard', 'comfortable'].map(dn => `
              <button type="button" class="et-tab ${state.density === dn ? 'active' : ''}" data-act="set-density" data-val="${dn}">
                ${dn === 'compact' ? t('densityCompact') : dn === 'standard' ? t('densityStandard') : t('densityComfortable')}
              </button>
            `).join('')}
          </div>
        </div>
      </section>
    `;

    const engineCard = isOhos ? `
      <section class="et-card" style="display:flex;flex-direction:column;gap:8px;">
        <div class="card-title-row" style="margin-bottom:0;">
          <span class="card-title">${window.etIcon('shieldCheck', 14)} ${zh ? 'HarmonyOS 隧道与系统集成' : 'HarmonyOS Tunnel & OS Runtime'}</span>
          <span class="pill pill-connected mono">VpnExtensionAbility · API 23</span>
        </div>
        <div class="et-banner banner-connected"><div class="banner-left">${window.etIcon('shieldCheck', 14)}<span>${zh ? '默认运行在独立 VpnExtensionAbility 进程中，折叠或划掉主界面均不断网。' : 'Isolated VpnExtensionAbility host; swiping UI or folding never drops tunnels.'}</span></div></div>
        <div class="et-toggle-row" data-row-act="toggle-setting" data-row-key="liveViewEnabled" style="cursor:pointer;">
          <div class="switch-row-info"><div class="switch-row-title">${zh ? '实况窗实时速率 (Live View)' : 'HarmonyOS Live View Pill'}</div><div class="switch-row-desc">${zh ? '在状态栏顶部胶囊展示上下行速率与快捷断开' : 'Live RX/TX speeds & quick disconnect in status bar capsule'}</div></div>
          ${renderSwitch({ checked: state.liveViewEnabled, label: zh ? '实况窗实时速率' : 'HarmonyOS Live View Pill', attrs: 'data-act="toggle-setting" data-key="liveViewEnabled"' })}
        </div>
        <div class="et-toggle-row" data-row-act="toggle-setting" data-row-key="autoReconnect" style="cursor:pointer;">
          <div class="switch-row-info"><div class="switch-row-title">${zh ? '网络切换无感软重连 (NetworkChangeWatchdog)' : 'Seamless Roam Auto-Reconnect'}</div><div class="switch-row-desc">${zh ? 'Wi-Fi ↔ 5G 切换保留 TUN fd 并执行 500ms 防抖' : 'Preserves TUN fd on Wi-Fi ↔ 5G roam with 500ms settle'}</div></div>
          ${renderSwitch({ checked: state.autoReconnect, label: zh ? '网络切换无感软重连' : 'Seamless Roam Auto-Reconnect', attrs: 'data-act="toggle-setting" data-key="autoReconnect"' })}
        </div>
        <div>
          <div class="field-label" style="margin-bottom:6px;">${zh ? '应用分流 (点击切换直连/走组网)' : 'App Split Tunneling (tap to toggle)'}</div>
          <div class="chip-row">
            ${state.splitTunnelApps.map(a => `
              <button type="button" class="filter-chip ${a.mode === 'proxy' ? 'active' : ''}" data-act="toggle-split-app" data-id="${a.id}">
                <span>${esc(zh ? a.nameZh : a.nameEn)}</span>
                <span class="mono" style="font-size:10px;opacity:0.8;">${a.mode === 'proxy' ? 'VPN' : 'Bypass'}</span>
              </button>
            `).join('')}
          </div>
        </div>
        <div style="border-top:1px solid var(--surface-line);padding-top:6px;">
          <button type="button" class="btn btn-xs btn-ghost" data-act="toggle-setting" data-key="showAdvancedOhos">
            ${window.etIcon(state.showAdvancedOhos ? 'chevronDown' : 'chevronRight', 12)}
            <span>${zh ? '高级排障与回退保活选项（默认隐藏）' : 'Advanced Troubleshooting Fallbacks'}</span>
          </button>
          ${state.showAdvancedOhos ? `<div class="et-card-inset" style="margin-top:6px;font-size:12px;color:var(--muted-foreground);">${zh ? '主进程 dataTransfer 保活 / 静音音频回退已收拢至此，避免干扰日常使用。' : 'Legacy main-process fallbacks are isolated here.'}</div>` : ''}
        </div>
      </section>
    ` : `
      <section class="et-card" style="display:flex;flex-direction:column;gap:8px;">
        <div class="card-title-row" style="margin-bottom:0;">
          <span class="card-title">${window.etIcon('server', 14)} ${t('settingsEngine')}</span>
          <span class="pill pill-connected mono">Service Daemon · v2.7.2</span>
        </div>
        <div class="switch-row">
          <div class="switch-row-info"><div class="switch-row-title">${zh ? '运行模式' : 'Engine Mode'}</div><div class="switch-row-desc">${zh ? '推荐 Service 系统服务模式，后台常驻且免重复提权确认' : 'Service mode runs persistently without repeated elevation prompts'}</div></div>
          <div class="et-tabs">
            ${['normal', 'service', 'remote'].map(m => `<button type="button" class="et-tab ${state.desktopEngineMode === m ? 'active' : ''}" data-act="set-engine-mode" data-val="${m}">${m === 'normal' ? 'Normal' : m === 'service' ? 'Service' : 'Remote RPC'}</button>`).join('')}
          </div>
        </div>
        <div class="field-group">
          <label class="field-label">${state.desktopEngineMode === 'remote' ? 'Remote RPC Address' : 'Web Console Config Server (--config-server)'}</label>
          <div style="display:flex;gap:8px;align-items:center;">
            <input class="et-input mono" value="${esc(state.desktopEngineMode === 'remote' ? state.remoteRpcAddr : state.configServerUrl)}" readonly>
            <span class="pill pill-connected" style="height:28px;padding:0 9px;">Connected</span>
          </div>
        </div>
        <div class="et-toggle-row" data-row-act="toggle-setting" data-row-key="launchAtLogin" style="cursor:pointer;"><div class="switch-row-info"><div class="switch-row-title">${zh ? '开机自动启动 (LoginItem)' : 'Launch at Login (LoginItem)'}</div></div>${renderSwitch({ checked: state.launchAtLogin, label: zh ? '开机自动启动' : 'Launch at Login', attrs: 'data-act="toggle-setting" data-key="launchAtLogin"' })}</div>
        <div class="et-toggle-row" data-row-act="toggle-setting" data-row-key="closeToTray" style="cursor:pointer;"><div class="switch-row-info"><div class="switch-row-title">${zh ? '关闭窗口时最小化到系统托盘' : 'Close Window to System Tray'}</div><div class="switch-row-desc">${zh ? '保持活跃组网隧道在后台运行' : 'Keeps active mesh tunnels running in background'}</div></div>${renderSwitch({ checked: state.closeToTray, label: zh ? '关闭窗口时最小化到系统托盘' : 'Close Window to System Tray', attrs: 'data-act="toggle-setting" data-key="closeToTray"' })}</div>
        <div class="et-toggle-row" data-row-act="toggle-setting" data-row-key="hideDock" style="cursor:pointer;"><div class="switch-row-info"><div class="switch-row-title">${zh ? '隐藏 macOS Dock 图标（仅托盘驻留）' : 'Hide macOS Dock Icon (Tray Only)'}</div></div>${renderSwitch({ checked: state.hideDock, label: zh ? '隐藏 macOS Dock 图标' : 'Hide macOS Dock Icon', attrs: 'data-act="toggle-setting" data-key="hideDock"' })}</div>
      </section>
    `;

    const privacyCard = `
      <section class="et-card" style="display:flex;flex-direction:column;gap:8px;">
        <div class="card-title">${window.etIcon('eyeOff', 14)} ${t('settingsPrivacy')}</div>
        <div class="et-toggle-row" data-row-act="toggle-privacy" style="cursor:pointer;">
          <div class="switch-row-info"><div class="switch-row-title">${t('privacyVault')} ${state.privacyVault ? `<span class="pill pill-warn">ACTIVE</span>` : ''}</div><div class="switch-row-desc">${t('privacyVaultDesc')}</div></div>
          ${renderSwitch({ checked: state.privacyVault, label: t('privacyVault'), attrs: 'data-act="toggle-privacy"' })}
        </div>
        ${isOhos ? `<div class="field-hint">${window.etIcon('shield', 12)} ${zh ? '已接入 HarmonyOS 防窥保护 (dlpAntiPeep)。' : 'Integrated with HarmonyOS dlpAntiPeep.'}</div>` : ''}
      </section>
    `;

    const aboutCard = `
      <section class="et-card" style="display:flex;flex-direction:column;gap:9px;">
        <div class="card-title-row" style="margin-bottom:0;">
          <span class="card-title">${window.etIcon('info', 14)} ${t('settingsAbout')}</span>
          <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '已是最新版本 (NSH Delta Updater: v2.7.2)' : 'Up to date (NSH Delta Updater: v2.7.2)'}">${zh ? '检查增量更新' : 'Check Updates'}</button>
        </div>
        <div class="kv-list">
          <div class="kv-row"><span class="kv-k">EasyTier Core</span><span class="kv-v mono">v2.7.2 (08f0c3f8)</span></div>
          <div class="kv-row"><span class="kv-k">License</span><span class="kv-v mono">LGPL-3.0 / Apache-2.0</span></div>
        </div>
      </section>
    `;

    if (state.device === 'tablet' && state.tabletOrientation === 'landscape') {
      return `
        <div class="crease-split-grid">
          <div class="crease-left-col">${appearanceCard}${privacyCard}</div>
          <div class="crease-right-col">${engineCard}${aboutCard}</div>
        </div>
      `;
    }

    return `
      <div style="display:flex;flex-direction:column;gap:12px;max-width:860px;">
        <h2 class="section-title">${t('navSettings')}</h2>
        ${appearanceCard}${engineCard}${privacyCard}${aboutCard}
      </div>
    `;
  }

  /* ========================================================================
   * PART B: GROUND-UP MOBILE-NATIVE PHONE SCREENS (390×844)
   * Inset Grouped Lists + NavStack Push/Pop + Bottom Sheets (ZERO PC/Pad port!)
   * ======================================================================== */
  function renderPhoneNetworksHome() {
    if (state.networks.length === 0) {
      return window.ET_V2.renderPhoneEmptyNetworks(getV2Ctx());
    }
    const zh = state.lang === 'zh';
    const net = getSelectedNet();
    const isRunning = isNetRunning(net);
    const isBusy = isNetBusy(net);
    const isIdleHero = net.status === 'disconnected' || (isBusy && net.uptimeSec === 0);
    const displayV4 = isBusy ? 'waiting…' : `${maskIp(net.ipv4)}/${net.prefix}`;
    const stateTxt = net.status === 'authorizing' ? (zh ? '授权中…' : 'Authorizing…')
      : net.status === 'connecting' ? (zh ? '连接中…' : 'Connecting…')
      : net.status === 'disconnecting' ? (zh ? '断开中…' : 'Disconnecting…')
      : stateLabel(net.status);
    const shortUptime = isRunning ? formatUptime(net.uptimeSec).slice(0, 5) : '';

    return `
      <div style="display:flex;flex-direction:column;gap:18px;">
        ${isIdleHero ? window.ET_V2.renderPhoneIdleHero(getV2Ctx(), net) : `
        <!-- Borderless 20px C-Side Mobile Hero Card: Grass-Green MasterSwitch + Radial Glow + Airy 2-Col Rate (Chart in Connection Details!) -->
        <section class="m-hero-card ${isRunning ? 'is-connected' : ''}" aria-label="Active Network">
          <div class="m-hero-body">
            <div class="m-hero-head">
              <div class="m-hero-title-col">
                <div class="m-hero-name-row">
                  <span class="m-hero-name">${esc(net.name)}</span>
                  ${net.readOnlyEnv ? '<span class="pill pill-outline mono" style="height:17px;font-size:9.5px;">RO</span>' : ''}
                </div>
                <div class="m-hero-substate">
                  ${isBusy ? window.etIcon('refresh', 11, 'spin') : `<span class="status-dot dot-${net.status}"></span>`}
                  <span style="${net.status === 'connected' ? 'color:var(--status-connected);font-weight:500;' : ''}">${esc(stateTxt)}</span>
                  ${shortUptime ? `<span>·</span><span class="mono tnum" data-live="uptime">${shortUptime}</span>` : ''}
                </div>
              </div>
              ${renderMasterSwitchCluster(net, false)}
            </div>

            ${renderStatusBanner(net)}

            <button type="button" class="m-hero-ip-pill mono" data-act="copy" data-val="${esc(net.ipv4)}" data-label="Virtual IPv4">
              <span>${esc(displayV4)}</span>
              ${window.etIcon('copy', 14)}
            </button>

            <div class="m-hero-rate-grid">
              <div class="m-hero-rate-box">
                <span class="m-hero-rate-k"><span class="chart-swatch" style="background:var(--traffic-rx)"></span>${t('rxLabel')}</span>
                <span class="m-hero-rate-v mono tnum" data-live="rx">${isRunning ? formatRate(net.rxMbps) : '0.00 MB/s'}</span>
              </div>
              <div class="m-hero-rate-box">
                <span class="m-hero-rate-k"><span class="chart-swatch" style="background:var(--traffic-tx)"></span>${t('txLabel')}</span>
                <span class="m-hero-rate-v mono tnum" data-live="tx">${isRunning ? formatRate(net.txMbps) : '0.00 MB/s'}</span>
              </div>
            </div>
          </div>

          <div class="m-hero-footer-bar">
            <button type="button" class="m-hero-disclosure" data-act="phone-push" data-page="connDetail">
              <span style="font-weight:500;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${zh ? `连接详情 · ${isRunning ? net.peerCount : 0} 节点 · ${isRunning ? (state.subnetRoutes || []).filter(r => r.tunStatus === 'active').length : 0} 路由` : `Details · ${isRunning ? net.peerCount : 0} peers · ${isRunning ? (state.subnetRoutes || []).filter(r => r.tunStatus === 'active').length : 0} routes`}</span>
              <span style="color:var(--text-faint);display:inline-flex;flex-shrink:0;">${window.etIcon('chevronRight', 15)}</span>
            </button>
            <button type="button" class="m-hero-more-btn" data-act="open-phone-actions" aria-label="${zh ? '更多网络操作' : 'More network actions'}" title="${zh ? '更多操作' : 'More'}">
              ${window.etIcon('more', 17)}
            </button>
          </div>
        </section>`}

        <!-- Borderless 20px Inset Grouped List: My Networks ONLY (Clean dot + title + single ✓, ZERO muddy green wash!) -->
        <section class="m-section">
          <div class="m-section-head">
            <span>${zh ? '我的网络' : 'MY NETWORKS'}</span>
            <span class="mono" style="font-weight:500;">${state.networks.length}</span>
          </div>
          <div class="m-group" role="radiogroup" aria-label="${zh ? '我的网络' : 'My Networks'}">
            ${state.networks.map(n => {
              const busy = isNetBusy(n);
              const isSel = n.id === state.selectedNetId;
              return `
                <button type="button" class="m-row has-dot" role="radio" aria-checked="${isSel ? 'true' : 'false'}" ${busy ? 'aria-busy="true"' : ''} data-act="phone-select-net" data-id="${n.id}">
                  <span class="m-row-left">
                    <span class="status-dot dot-${n.status}"></span>
                    <span class="m-row-text">
                      <span class="m-row-title" style="${isSel ? 'font-weight:600;' : ''}">${esc(n.name)} ${n.readOnlyEnv ? '<span class="pill pill-outline mono" style="height:17px;font-size:9.5px;margin-left:4px;">RO</span>' : ''}</span>
                      <span class="m-row-sub mono">${esc(maskIp(n.ipv4))} · ${n.peerCount} ${zh ? '节点' : 'peers'}</span>
                    </span>
                  </span>
                  <span class="m-row-right">
                    ${busy ? `<span class="pill pill-${n.status}" style="height:20px;font-size:10.5px;">${window.etIcon('refresh', 10, 'spin')}${stateLabel(n.status)}</span>` : ''}
                    ${isSel ? `<span class="m-radio-check" aria-hidden="true">${window.etIcon('check', 18)}</span>` : ''}
                  </span>
                </button>
              `;
            }).join('')}
          </div>
          <div class="m-section-footer">
            ${state.platform === 'harmonyos'
              ? (zh ? '点选网络切换配置，右上角开关控制连接。' : 'Tap to switch profile; use the top-right switch to connect.')
              : (zh ? '点选任意网络可在上方卡片独立启停。' : 'Select any profile to toggle independently above.')}
          </div>
        </section>
      </div>
    `;
  }

  function renderPhonePeersRoot() {
    const zh = state.lang === 'zh';
    const net = getSelectedNet();
    if (!net) {
      return window.ET_V2.renderEmptyPanel({
        icon: 'mesh',
        title: esc(t('emptyNetTitle')),
        desc: esc(t('emptyNetDesc')),
        actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="open-new-import">${window.etIcon('plus', 13)}<span>${esc(t('emptyNetCtaPhone'))}</span></button>`
      });
    }
    const isRunning = isNetRunning(net);
    const routes = state.subnetRoutes || [];
    const activeSeg = state.peersSubtab === 'connectors' ? 'peers' : state.peersSubtab;

    const segHtml = `
      <div class="et-tabs m-full" role="tablist">
        <button type="button" role="tab" aria-selected="${activeSeg === 'peers'}" class="et-tab ${activeSeg === 'peers' ? 'active' : ''}" data-act="set-peers-subtab" data-val="peers">${t('peersTab')} (${isRunning ? state.peers.length : 0})</button>
        <button type="button" role="tab" aria-selected="${activeSeg === 'routes'}" class="et-tab ${activeSeg === 'routes' ? 'active' : ''}" data-act="set-peers-subtab" data-val="routes">${zh ? '路由' : 'Routes'} (${isRunning ? routes.length : 0})</button>
        <button type="button" role="tab" aria-selected="${activeSeg === 'portal'}" class="et-tab ${activeSeg === 'portal' ? 'active' : ''}" data-act="set-peers-subtab" data-val="portal">${zh ? '入口' : 'Portal'} (${net.vpnPortalEnabled ? state.portalClients.length : 0})</button>
      </div>
    `;

    let body = '';
    if (activeSeg === 'peers') {
      if (!isRunning) {
        body = window.ET_V2.renderEmptyPanel({
          icon: 'peers', muted: true,
          title: esc(t('emptyPeersStoppedTitle')),
          desc: esc(t('emptyPeersStoppedDesc')),
          actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="start-net" data-id="${net.id}">${window.etIcon('play', 12)}<span>${zh ? `连接 ${esc(net.name)}` : `Connect ${esc(net.name)}`}</span></button>`
        });
      } else if (state.peers.filter(p => p.pathType !== 'local').length === 0) {
        body = `
          ${window.ET_V2.renderLocalNodeBar(getV2Ctx(), net, false)}
          ${window.ET_V2.renderEmptyPanel({
            icon: 'peers',
            title: esc(t('emptyPeersNoneTitle')),
            desc: esc(t('emptyPeersNoneDesc')),
            actionsHtml: `
              <button type="button" class="btn btn-primary btn-sm" data-act="open-share" data-id="${net.id}">${window.etIcon('qr', 13)}<span>${esc(t('emptyShareQrBtn'))}</span></button>
              <button type="button" class="btn btn-sm" data-act="open-editor" data-id="${net.id}">${window.etIcon('edit', 13)}<span>${esc(t('emptyEditPeersBtn'))}</span></button>
            `
          })}
        `;
      } else {
        const q = state.peerSearch.trim().toLowerCase();
        const list = state.peers.filter(p => {
          if (state.peerFilter === 'p2p' && p.pathType !== 'p2p') return false;
          if (state.peerFilter === 'relay' && p.pathType !== 'relay') return false;
          if (q && !(p.hostname.toLowerCase().includes(q) || p.ipv4.includes(q) || p.protocol.toLowerCase().includes(q))) return false;
          return true;
        });
        const p2pCnt = state.peers.filter(p => p.pathType === 'p2p').length;
        const relayCnt = state.peers.filter(p => p.pathType === 'relay').length;

        body = `
          <div class="search-box" style="max-width:none;">
            ${window.etIcon('search', 14)}
            <input type="text" class="et-input" id="peer-search-input" value="${esc(state.peerSearch)}" placeholder="${t('searchPeers')}">
          </div>
          <div class="chip-row">
            <button type="button" class="filter-chip ${state.peerFilter === 'all' ? 'active' : ''}" data-act="set-peer-filter" data-val="all">${t('filterAll')} (${state.peers.length})</button>
            <button type="button" class="filter-chip ${state.peerFilter === 'p2p' ? 'active' : ''}" data-act="set-peer-filter" data-val="p2p"><span class="status-dot dot-connected"></span>P2P (${p2pCnt})</button>
            <button type="button" class="filter-chip ${state.peerFilter === 'relay' ? 'active' : ''}" data-act="set-peer-filter" data-val="relay"><span class="status-dot dot-reconnecting"></span>Relay (${relayCnt})</button>
          </div>
          ${list.length === 0 ? window.ET_V2.renderEmptyPanel({
            icon: 'search', muted: true,
            title: esc(t('emptyNoMatchPeersTitle')),
            desc: esc(t('emptyNoMatchPeersDesc')),
            actionsHtml: `<button type="button" class="btn btn-sm" data-act="clear-peer-filters">${window.etIcon('close', 12)}<span>${esc(t('emptyClearFilters'))}</span></button>`
          }) : `
          <section class="m-section">
            <div class="m-group">
              ${list.map(p => `
                <button type="button" class="m-row has-dot" data-act="phone-push-peer" data-id="${p.id}">
                  <span class="m-row-left">
                    <span class="status-dot ${p.pathType === 'p2p' ? 'dot-connected' : p.pathType === 'relay' ? 'dot-reconnecting' : 'dot-connecting'}"></span>
                    <span class="m-row-text">
                      <span class="m-row-title">${esc(p.hostname)}</span>
                      <span class="m-row-sub mono">${esc(maskIp(p.ipv4))} · ${esc(p.protocol)} · ${p.pathType === 'p2p' ? 'P2P' : p.pathType === 'relay' ? `Relay(${p.cost})` : 'Local'}</span>
                    </span>
                  </span>
                  <span class="m-row-right mono" style="font-size:12.5px;color:${p.cost === 0 ? 'var(--muted-foreground)' : p.latencyMs > 45 ? 'var(--status-warn)' : 'var(--status-connected)'};font-weight:600;">
                    ${p.cost === 0 ? 'Local' : `${p.latencyMs.toFixed(1)} ms`}
                    <span style="color:var(--text-faint);">${window.etIcon('chevronRight', 15)}</span>
                  </span>
                </button>
              `).join('')}
            </div>
          </section>`}

          <section class="m-section">
            <div class="m-section-head"><span>${zh ? '进阶视图' : 'ADVANCED'}</span></div>
            <div class="m-group">
              <button type="button" class="m-row" data-act="phone-push" data-page="connectorsAcl">
                <span class="m-row-left">${window.etIcon('shieldCheck', 17)}<span class="m-row-title">${zh ? '连接器与访问策略 (ACL)' : 'Connectors & ACL Policy'}</span></span>
                <span class="m-row-right mono">${(state.connectors || []).filter(c => c.state === 'connected').length} ${zh ? '活跃' : 'up'}${window.etIcon('chevronRight', 15)}</span>
              </button>
            </div>
          </section>
        `;
      }
    } else if (activeSeg === 'routes') {
      const isOhos = state.platform === 'harmonyos';
      if (!isRunning || routes.length === 0) {
        body = window.ET_V2.renderEmptyPanel({
          icon: 'route', muted: !isRunning,
          title: esc(t('emptyRoutesTitle')),
          desc: esc(t('emptyRoutesDesc')),
          actionsHtml: `<button type="button" class="btn btn-sm" data-act="open-editor" data-id="${net.id}">${window.etIcon('route', 13)}<span>${esc(t('emptyRoutesCta'))}</span></button>`
        });
      } else {
        body = `
          <section class="m-section">
            <div class="m-section-head"><span>${zh ? '通告的子网代理路由' : 'SUBNET PROXY ROUTES'}</span><span class="mono">${routes.filter(r => r.tunStatus === 'active').length} Active</span></div>
            <div class="m-group">
              ${routes.map(r => `
                <div class="m-row">
                  <div class="m-row-left">
                    <div class="m-row-text">
                      <div class="m-row-title mono" style="font-size:13.5px;">${esc(r.advertisedCidr)}${r.mappedCidr ? ` → ${esc(r.mappedCidr)}` : ''}</div>
                      <div class="m-row-sub">${esc(r.viaPeer)} · ${esc(isOhos ? (zh ? r.ohosNoteZh : r.ohosNoteEn) : (zh ? r.tunNoteZh : r.tunNoteEn))}</div>
                    </div>
                  </div>
                  <div class="m-row-right">
                    <span class="pill ${r.tunStatus === 'active' ? 'pill-connected' : 'pill-muted'}">${r.tunStatus === 'active' ? 'Active' : 'Skipped'}</span>
                  </div>
                </div>
              `).join('')}
            </div>
            <div class="m-section-footer">${t('subnetRoutesDesc')}</div>
          </section>
        `;
      }
    } else {
      if (!net.vpnPortalEnabled) {
        body = window.ET_V2.renderEmptyPanel({
          icon: 'key', muted: true,
          title: esc(t('emptyPortalDisabledTitle')),
          desc: esc(t('emptyPortalDisabledDesc')),
          actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="open-editor" data-id="${net.id}">${window.etIcon('sliders', 13)}<span>${esc(t('emptyPortalEnableCta'))}</span></button>`
        });
      } else if (state.portalClients.length === 0) {
        body = `
          <div class="et-card mono" style="font-size:12px;color:var(--muted-foreground);">Listen ${esc(net.vpnPortalListen)} · ${esc(net.vpnPortalCidr)} · 0 / 64</div>
          ${window.ET_V2.renderEmptyPanel({
            icon: 'qr',
            title: esc(t('emptyPortalNoClientsTitle')),
            desc: esc(t('emptyPortalNoClientsDesc')),
            actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="open-add-wg">${window.etIcon('plus', 13)}<span>${esc(t('emptyPortalAddFirstCta'))}</span></button>`
          })}
        `;
      } else {
        body = `
          <section class="m-section">
            <div class="m-section-head">
              <span>WireGuard Portal</span>
              <span class="mono">${state.portalClients.length} / 64</span>
            </div>
            <div class="m-group">
              ${state.portalClients.map(c => `
                <button type="button" class="m-row has-dot" data-act="open-phone-wg-qr" data-id="${c.id}">
                  <span class="m-row-left">
                    <span class="status-dot ${c.status === 'online' ? 'dot-connected' : c.status === 'connecting' ? 'dot-connecting' : 'dot-disconnected'}"></span>
                    <span class="m-row-text">
                      <span class="m-row-title">${esc(c.name)}</span>
                      <span class="m-row-sub mono">${esc(maskIp(c.tunnelIp))} · ${esc(c.status)}</span>
                    </span>
                  </span>
                  <span class="m-row-right">${window.etIcon('qr', 15)}${window.etIcon('chevronRight', 15)}</span>
                </button>
              `).join('')}
            </div>
            <div class="m-section-footer mono">Listen ${esc(net.vpnPortalListen)} · ${esc(net.vpnPortalCidr)} — ${zh ? '点击客户端查看二维码与 .conf' : 'Tap any client for QR & .conf'}</div>
          </section>
          <button type="button" class="btn" style="width:100%;" data-act="open-add-wg">${window.etIcon('plus', 14)}<span>${t('addClient')}</span></button>
        `;
      }
    }

    return `<div style="display:flex;flex-direction:column;gap:14px;">${segHtml}${body}</div>`;
  }

  function renderPhoneDiagnosticsRoot() {
    const zh = state.lang === 'zh';
    const segHtml = `
      <div class="et-tabs m-full" role="tablist">
        <button type="button" role="tab" aria-selected="${state.diagSubtab === 'events'}" class="et-tab ${state.diagSubtab === 'events' ? 'active' : ''}" data-act="set-diag-subtab" data-val="events">${t('eventsTab')}</button>
        <button type="button" role="tab" aria-selected="${state.diagSubtab === 'logs'}" class="et-tab ${state.diagSubtab === 'logs' ? 'active' : ''}" data-act="set-diag-subtab" data-val="logs">${t('logsTab')}</button>
        <button type="button" role="tab" aria-selected="${state.diagSubtab === 'tools'}" class="et-tab ${state.diagSubtab === 'tools' ? 'active' : ''}" data-act="set-diag-subtab" data-val="tools">${t('toolsTab')}</button>
      </div>
    `;

    let body = '';
    if (state.diagSubtab === 'events') {
      const net = getSelectedNet();
      if (state.events.length === 0) {
        body = window.ET_V2.renderEmptyPanel({
          icon: 'diagnostics', muted: true,
          title: esc(t('emptyEventsTitle')),
          desc: esc(t('emptyEventsDesc')),
          actionsHtml: net && !isNetRunning(net)
            ? `<button type="button" class="btn btn-primary btn-sm" data-act="start-net" data-id="${net.id}">${window.etIcon('play', 12)}<span>${zh ? `连接 ${esc(net.name)}` : `Connect ${esc(net.name)}`}</span></button>`
            : `<button type="button" class="btn btn-sm" data-act="set-diag-subtab" data-val="tools">${window.etIcon('zap', 12)}<span>${esc(t('emptyRunProbeCta'))}</span></button>`
        });
      } else {
        body = `
          <section class="m-section">
            <div class="m-group">
              ${state.events.map(ev => {
                const exp = !!state.expandedEvents[ev.id];
                return `
                  <div class="m-row" style="flex-direction:column;align-items:stretch;gap:6px;">
                    <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:8px;" data-act="toggle-ev-json" data-id="${ev.id}">
                      <div class="m-row-text">
                        <div class="m-row-title" style="white-space:normal;">${esc(zh ? ev.titleZh : ev.titleEn)}</div>
                        <div class="m-row-sub" style="white-space:normal;">${esc(zh ? ev.detailZh : ev.detailEn)}</div>
                      </div>
                      <span class="mono" style="font-size:11px;color:var(--text-faint);flex-shrink:0;">${esc(zh ? ev.relZh : ev.relEn)}</span>
                    </div>
                    ${exp ? `<pre class="code-block" style="margin:0;">${esc(JSON.stringify(ev.raw, null, 2))}</pre>` : ''}
                  </div>
                `;
              }).join('')}
            </div>
            <div class="m-section-footer">${zh ? '点击任意事件行可展开查看底层原始 JSON。' : 'Tap any event row to toggle raw JSON payload.'}</div>
          </section>
        `;
      }
    } else if (state.diagSubtab === 'logs') {
      if (state.logs.length === 0) {
        body = window.ET_V2.renderEmptyPanel({
          icon: 'terminal', muted: true,
          title: esc(t('emptyLogsTitle')),
          desc: esc(t('emptyLogsDesc')),
          actionsHtml: `<button type="button" class="btn btn-sm" data-act="set-diag-subtab" data-val="tools">${window.etIcon('zap', 12)}<span>${esc(t('emptyRunProbeCta'))}</span></button>`
        });
      } else {
        const levels = ['ERROR', 'WARN', 'INFO', 'DEBUG', 'TRACE'];
        const q = state.logSearch.trim().toLowerCase();
        const filtered = state.logs.filter(l => state.logLevels[l.level] && (state.logSource === 'All' || l.src === state.logSource) && (!q || l.msg.toLowerCase().includes(q)));
        body = `
          <div class="search-box" style="max-width:none;">${window.etIcon('search', 14)}<input type="text" class="et-input" id="log-search-input" value="${esc(state.logSearch)}" placeholder="${t('searchLogs')}"></div>
          <div class="chip-row">
            ${levels.map(lv => `<button type="button" class="filter-chip mono ${state.logLevels[lv] ? 'active' : ''}" data-act="toggle-log-lvl" data-val="${lv}">${lv}</button>`).join('')}
          </div>
          <div style="display:flex;gap:8px;">
            <button type="button" class="btn btn-sm" style="flex:1;" data-act="open-picker" data-kind="logSource">${zh ? '日志源' : 'Source'}: ${state.logSource}</button>
            <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '已导出脱敏诊断包' : 'Exported diagnostic bundle'}">${window.etIcon('download', 13)}<span>${zh ? '导出' : 'Export'}</span></button>
          </div>
          ${filtered.length === 0 ? window.ET_V2.renderEmptyPanel({
            icon: 'search', muted: true,
            title: esc(t('emptyLogsNoMatchTitle')),
            desc: esc(t('emptyLogsNoMatchDesc')),
            actionsHtml: `<button type="button" class="btn btn-sm" data-act="clear-log-filters">${window.etIcon('close', 12)}<span>${esc(t('emptyClearFilters'))}</span></button>`
          }) : `<div class="log-console">
            ${filtered.map(l => `<div class="log-line"><span class="log-lvl lvl-${l.level}">${l.level}</span><span class="log-msg">${esc(state.privacyVault ? l.msg.replace(/\b\d+\.\d+\.\d+\.\d+\b/g, m => maskIp(m)) : l.msg)}</span></div>`).join('')}
          </div>`}
        `;
      }
    } else {
      body = `
        <section class="m-section">
          <div class="m-section-head"><span>Magic DNS</span></div>
          <div class="m-group">
            <div class="m-row-input">
              <div style="display:flex;gap:8px;">
                <input class="et-input mono" id="dns-query-input" value="${esc(state.dnsQueryInput)}">
                <button type="button" class="btn btn-primary btn-sm" data-act="run-dns">${zh ? '解析' : 'Query'}</button>
              </div>
              <div class="mono" style="font-size:12px;color:var(--muted-foreground);margin-top:4px;">${state.toolResults.dns ? esc(state.toolResults.dns) : '—'}</div>
            </div>
          </div>
        </section>
        <section class="m-section">
          <div class="m-section-head"><span>${zh ? '连通性与 NAT 探测' : 'PROBES & STUN'}</span></div>
          <div class="m-group">
            <button type="button" class="m-row" data-act="run-conn">
              <span class="m-row-text"><span class="m-row-title">${zh ? 'TCP / HTTP 204 节点探测' : 'TCP / HTTP 204 Probe'}</span><span class="m-row-sub mono">${state.toolResults.conn ? esc(state.toolResults.conn) : esc(state.probeTarget)}</span></span>
              <span class="m-row-right">${window.etIcon('zap', 15)}</span>
            </button>
            <button type="button" class="m-row" data-act="run-stun">
              <span class="m-row-text"><span class="m-row-title">STUN & NAT ${zh ? '检测' : 'Check'}</span><span class="m-row-sub mono">${state.toolResults.stun ? esc(state.toolResults.stun) : 'UDP PortRestricted · TCP OpenInternet'}</span></span>
              <span class="m-row-right">${window.etIcon('refresh', 15)}</span>
            </button>
          </div>
          ${state.platform === 'harmonyos' ? `<div class="m-section-footer">${zh ? 'HarmonyOS 沙箱不支持 raw ICMP ping，已自动切换为 TCP/HTTP 204 探测。' : 'HarmonyOS sandbox disables raw ICMP; using TCP/HTTP 204 probes.'}</div>` : ''}
        </section>
      `;
    }

    return `<div style="display:flex;flex-direction:column;gap:14px;">${segHtml}${body}</div>`;
  }

  function renderPhoneSettingsRoot() {
    const zh = state.lang === 'zh';
    const isOhos = state.platform === 'harmonyos';
    const densityTxt = state.density === 'compact' ? t('densityCompact') : state.density === 'standard' ? t('densityStandard') : t('densityComfortable');
    const bypassCount = state.splitTunnelApps.filter(a => a.mode === 'bypass').length;

    return `
      <div style="display:flex;flex-direction:column;gap:16px;">
        <section class="m-section">
          <div class="m-section-head"><span>${t('settingsAppearance')}</span></div>
          <div class="m-group">
            <button type="button" class="m-row" data-act="open-picker" data-kind="theme">
              <span class="m-row-title">${t('themeLabel')}</span>
              <span class="m-row-right">${state.theme === 'light' ? t('light') : t('dark')}${window.etIcon('chevronRight', 15)}</span>
            </button>
            <button type="button" class="m-row" data-act="open-picker" data-kind="lang">
              <span class="m-row-title">${t('langLabel')}</span>
              <span class="m-row-right">${state.lang === 'zh' ? '简体中文' : 'English'}${window.etIcon('chevronRight', 15)}</span>
            </button>
            <button type="button" class="m-row" data-act="open-picker" data-kind="density">
              <span class="m-row-title">${t('densityLabel')}</span>
              <span class="m-row-right">${densityTxt}${window.etIcon('chevronRight', 15)}</span>
            </button>
          </div>
        </section>

        <section class="m-section">
          <div class="m-section-head"><span>${isOhos ? (zh ? 'HarmonyOS 隧道运行态' : 'HARMONYOS RUNTIME') : t('settingsEngine')}</span></div>
          <div class="m-group">
            ${isOhos ? `
              <div class="m-row tappable" data-row-act="toggle-setting" data-row-key="liveViewEnabled" style="cursor:pointer;">
                <span class="m-row-text"><span class="m-row-title">${zh ? '实况窗实时速率' : 'Live View Capsule'}</span><span class="m-row-sub">${zh ? '顶部状态栏显示实时速率' : 'Live RX/TX in status pill'}</span></span>
                ${renderSwitch({ checked: state.liveViewEnabled, label: zh ? '实况窗实时速率' : 'Live View Capsule', attrs: 'data-act="toggle-setting" data-key="liveViewEnabled"' })}
              </div>
              <div class="m-row tappable" data-row-act="toggle-setting" data-row-key="autoReconnect" style="cursor:pointer;">
                <span class="m-row-text"><span class="m-row-title">${zh ? 'Wi-Fi ↔ 5G 无感软重连' : 'Seamless Roam Watchdog'}</span><span class="m-row-sub">${zh ? '保留 TUN fd 并防抖 500ms' : 'Preserves TUN fd on roam'}</span></span>
                ${renderSwitch({ checked: state.autoReconnect, label: zh ? 'Wi-Fi ↔ 5G 无感软重连' : 'Seamless Roam Watchdog', attrs: 'data-act="toggle-setting" data-key="autoReconnect"' })}
              </div>
              <button type="button" class="m-row" data-act="phone-push" data-page="splitTunneling">
                <span class="m-row-title">${zh ? '应用分流' : 'App Split Tunneling'}</span>
                <span class="m-row-right">${bypassCount} ${zh ? '绕过' : 'bypass'}${window.etIcon('chevronRight', 15)}</span>
              </button>
            ` : `
              <div class="m-row">
                <span class="m-row-title">${zh ? '运行模式' : 'Engine Mode'}</span>
                <span class="m-row-right mono">${state.desktopEngineMode.toUpperCase()}</span>
              </div>
              <div class="m-row tappable" data-row-act="toggle-setting" data-row-key="launchAtLogin" style="cursor:pointer;">
                <span class="m-row-title">${zh ? '开机自启' : 'Launch at Login'}</span>
                ${renderSwitch({ checked: state.launchAtLogin, label: zh ? '开机自启' : 'Launch at Login', attrs: 'data-act="toggle-setting" data-key="launchAtLogin"' })}
              </div>
            `}
          </div>
          <div class="m-section-footer">
            ${isOhos
              ? (zh ? '默认由独立 VpnExtensionAbility (API 23) 托管核心隧道，上滑清理主界面不会断开连接。' : 'Managed by isolated VpnExtensionAbility (API 23); swiping the app away never drops the mesh.')
              : (zh ? '系统服务模式可在后台维护多条独立组网隧道。' : 'Background daemon manages concurrent mesh instances.')}
          </div>
        </section>

        <section class="m-section">
          <div class="m-section-head"><span>${t('settingsPrivacy')}</span></div>
          <div class="m-group">
            <div class="m-row tappable" data-row-act="toggle-privacy" style="cursor:pointer;">
              <span class="m-row-text"><span class="m-row-title">${t('privacyVault')}</span><span class="m-row-sub">${zh ? '脱敏密钥与虚拟/公网 IP' : 'Masks secrets & IPs globally'}</span></span>
              ${renderSwitch({ checked: state.privacyVault, label: t('privacyVault'), attrs: 'data-act="toggle-privacy"' })}
            </div>
          </div>
          ${isOhos ? `<div class="m-section-footer">${zh ? '支持与 HarmonyOS 防窥保护 (dlpAntiPeep) 自动联动。' : 'Integrates automatically with HarmonyOS dlpAntiPeep.'}</div>` : ''}
        </section>

        <section class="m-section">
          <div class="m-group">
            <button type="button" class="m-row" data-act="phone-push" data-page="aboutPage">
              <span class="m-row-title">${t('settingsAbout')}</span>
              <span class="m-row-right mono">v2.7.2${window.etIcon('chevronRight', 15)}</span>
            </button>
          </div>
        </section>
      </div>
    `;
  }

  /* ------------------------------------------------------------------------
   * Phone Pushed NavStack Sub-Pages (Full-Screen, Native Back Bar, NO TabBar!)
   * ------------------------------------------------------------------------ */
  function renderPhonePushedPage(entry) {
    const zh = state.lang === 'zh';
    const net = getSelectedNet();

    if (entry.page === 'connDetail') {
      const isRunning = isNetRunning(net);
      const peakRx = Math.max(...(net.rxSeries || [0]));
      return {
        backLabel: t('navNetworks'),
        title: zh ? '连接详情' : 'Connection Details',
        rightHtml: `<button type="button" class="phone-bar-btn" data-act="open-editor" data-id="${net.id}">${zh ? '编辑' : 'Edit'}</button>`,
        body: `
          <div style="display:flex;flex-direction:column;gap:16px;">
            ${isRunning ? `
              <section class="m-section">
                <div class="m-section-head"><span>${esc(t('throughput'))}</span><span class="mono">${esc(t('peakLabel'))} ${formatRate(peakRx)}</span></div>
                <div class="et-card" style="padding:14px 16px;">
                  <div style="display:flex;justify-content:space-between;margin-bottom:8px;font-size:12px;" class="mono">
                    <span style="color:var(--traffic-rx);font-weight:600;">↓ ${formatRate(net.rxMbps)}</span>
                    <span style="color:var(--traffic-tx);font-weight:600;">↑ ${formatRate(net.txMbps)}</span>
                  </div>
                  ${renderThroughputSvg(net, false)}
                </div>
              </section>
            ` : ''}
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '虚拟地址与接口' : 'ADDRESSING & INTERFACE'}</span></div>
              <div class="m-group">
                <button type="button" class="m-row" data-act="copy" data-val="${esc(net.ipv4)}" data-label="IPv4">
                  <span class="m-row-title">Virtual IPv4</span>
                  <span class="m-row-right mono">${esc(maskIp(net.ipv4))}/${net.prefix}</span>
                </button>
                <div class="m-row"><span class="m-row-title">Virtual IPv6</span><span class="m-row-right mono" style="font-size:12px;">${net.enableIpv6 && net.ipv6 ? esc(maskIp(net.ipv6)) : 'Disabled'}</span></div>
                <div class="m-row"><span class="m-row-title">${zh ? '本机主机名' : 'Hostname'}</span><span class="m-row-right mono">${esc(net.hostname)}</span></div>
                <div class="m-row"><span class="m-row-title">TUN / MTU</span><span class="m-row-right mono">${esc(net.devName || 'et0')} · ${net.mtu}</span></div>
              </div>
            </section>
            <section class="m-section">
              <div class="m-section-head"><span>NAT & STUN</span></div>
              <div class="m-group">
                <div class="m-row"><span class="m-row-title">UDP NAT</span><span class="m-row-right mono">${esc(net.udpNat)}</span></div>
                <div class="m-row"><span class="m-row-title">TCP NAT</span><span class="m-row-right mono">${esc(net.tcpNat)}</span></div>
                <div class="m-row"><span class="m-row-title">STUN RTT</span><span class="m-row-right mono">${net.stunMs || 24} ms</span></div>
                <div class="m-row"><span class="m-row-title">${zh ? '公网映射' : 'Public Endpoint'}</span><span class="m-row-right mono">${esc(maskIp(net.publicIp))}</span></div>
              </div>
            </section>
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '安全与传输' : 'SECURITY & TRANSPORT'}</span></div>
              <div class="m-group">
                <div class="m-row"><span class="m-row-title">${zh ? '加密算法' : 'Cipher'}</span><span class="m-row-right mono">${net.enableEncryption ? esc(net.encryptionAlgo.toUpperCase()) : 'Disabled'}</span></div>
                <div class="m-row"><span class="m-row-title">${zh ? '数据压缩' : 'Compression'}</span><span class="m-row-right mono">${esc(net.compressAlgo.toUpperCase())}</span></div>
                <div class="m-row"><span class="m-row-title">Noise Secure Mode</span><span class="m-row-right">${net.secureMode ? (zh ? '已开启' : 'Enabled') : (zh ? '关闭' : 'Off')}</span></div>
              </div>
            </section>
          </div>
        `
      };
    }

    if (entry.page === 'peerDetail') {
      const peer = state.peers.find(p => p.id === entry.peerId) || state.peers[1];
      return {
        backLabel: zh ? '节点' : 'Peers',
        title: peer.hostname,
        rightHtml: `<span class="phone-bar-spacer"></span>`,
        body: `
          <div style="display:flex;flex-direction:column;gap:16px;">
            <section class="m-section">
              <div class="m-group">
                <button type="button" class="m-row" data-act="copy" data-val="${esc(peer.ipv4)}" data-label="Peer IP">
                  <span class="m-row-title">Virtual IPv4</span><span class="m-row-right mono">${esc(maskIp(peer.ipv4))}</span>
                </button>
                <div class="m-row"><span class="m-row-title">${zh ? '路径与延迟' : 'Path & RTT'}</span><span class="m-row-right mono">${peer.pathType === 'p2p' ? 'P2P' : peer.pathType === 'relay' ? `Relay(${peer.cost})` : 'Local'} · ${peer.latencyMs} ms</span></div>
                <div class="m-row"><span class="m-row-title">${zh ? '延迟优先备选' : 'Latency-First Alt'}</span><span class="m-row-right mono" style="font-size:12px;">${esc(peer.altHop)}</span></div>
                <div class="m-row"><span class="m-row-title">${zh ? '认证等级' : 'Auth'}</span><span class="m-row-right" style="font-size:12.5px;">${esc(peer.authLevel)}</span></div>
                <div class="m-row"><span class="m-row-title">NAT / Ver</span><span class="m-row-right mono">${esc(peer.nat)} · ${esc(peer.version)}</span></div>
              </div>
            </section>
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '活跃连接与 FEC' : 'CONNECTIONS & FEC'}</span></div>
              <div class="m-group">
                ${peer.conns.map(c => `
                  <div class="m-row">
                    <div class="m-row-text">
                      <div class="m-row-title mono" style="font-size:13px;">${esc(c.proto)} (${esc(c.dir)}) · ${esc(c.rtt)}</div>
                      <div class="m-row-sub mono">${esc(maskIp(c.remoteAddr))}</div>
                      <div class="m-row-sub mono">FEC: ${esc(c.fec)}</div>
                    </div>
                  </div>
                `).join('')}
              </div>
            </section>
            <section class="m-section">
              <div class="m-group">
                <button type="button" class="m-row" data-act="probe-peer" data-host="${esc(peer.hostname)}" data-ip="${esc(peer.ipv4)}">
                  <span class="m-row-title" style="color:var(--accent-ink);">${t('probePeer')}</span>
                  <span class="m-row-right">${window.etIcon('zap', 15)}</span>
                </button>
                <button type="button" class="m-row" data-act="filter-logs-peer" data-host="${esc(peer.hostname)}">
                  <span class="m-row-title" style="color:var(--accent-ink);">${t('filterPeerLogs')}</span>
                  <span class="m-row-right">${window.etIcon('terminal', 15)}</span>
                </button>
              </div>
            </section>
          </div>
        `
      };
    }

    if (entry.page === 'connectorsAcl') {
      const conns = state.connectors || [];
      const aclRules = (net && net.aclEnabled && net.aclRules) ? net.aclRules : [];
      return {
        backLabel: zh ? '节点' : 'Peers',
        title: zh ? '连接器与 ACL' : 'Connectors & ACL',
        rightHtml: `<span class="phone-bar-spacer"></span>`,
        body: `
          <div style="display:flex;flex-direction:column;gap:16px;">
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '初始节点连接器' : 'CONNECTORS'}</span></div>
              <div class="m-group">
                ${conns.length === 0 ? `<div class="m-row"><span class="m-row-sub">${zh ? '暂无活跃连接器' : 'No active connectors'}</span></div>` : conns.map(cn => `
                  <div class="m-row">
                    <div class="m-row-text"><div class="m-row-title mono" style="font-size:12.5px;">${esc(cn.url)}</div><div class="m-row-sub mono">${esc(cn.rtt)}</div></div>
                    <span class="pill ${cn.state === 'connected' ? 'pill-connected' : 'pill-info'}">${cn.state}</span>
                  </div>
                `).join('')}
              </div>
            </section>
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? 'ACL 规则命中统计' : 'ACL HIT COUNTERS'}</span></div>
              ${aclRules.length === 0 ? window.ET_V2.renderEmptyPanel({
                icon: 'shield', muted: true,
                title: esc(t('emptyAclTitle')),
                desc: esc(t('emptyAclDesc')),
                actionsHtml: net ? `<button type="button" class="btn btn-sm" data-act="open-editor" data-id="${net.id}">${window.etIcon('shield', 13)}<span>${esc(t('emptyAclCta'))}</span></button>` : ''
              }) : `
              <div class="m-group">
                ${aclRules.map(r => `
                  <div class="m-row">
                    <div class="m-row-text">
                      <div class="m-row-title mono" style="font-size:13px;">#${r.priority} ${r.action} · ${esc(r.proto)}</div>
                      <div class="m-row-sub mono">${esc(r.src)} → ${esc(r.dst)}</div>
                    </div>
                    <span class="m-row-right mono" style="font-size:12px;">${(r.hits || 0).toLocaleString()}</span>
                  </div>
                `).join('')}
              </div>`}
            </section>
          </div>
        `
      };
    }

    if (entry.page === 'editorRoot') {
      if (!state.editorDraft) state.editorDraft = deepClone(net);
      const d = state.editorDraft;
      const ro = !!d.readOnlyEnv;
      const isRunning = !state.editorIsNew && ['connected', 'degraded', 'reconnecting', 'stale'].includes(d.status);
      return {
        backLabel: t('cancel'),
        isCancel: true,
        title: state.editorIsNew ? (zh ? '新建网络' : 'New Network') : (zh ? '编辑配置' : 'Edit Config'),
        rightHtml: ro
          ? `<button type="button" class="phone-bar-btn bold" data-act="clone-net" data-id="${d.id}">${zh ? '复制' : 'Clone'}</button>`
          : `<button type="button" class="phone-bar-btn bold" data-act="${isRunning ? 'open-phone-save' : 'save-editor'}" data-reconnect="0">${zh ? '保存' : 'Save'}</button>`,
        body: `
          <div style="display:flex;flex-direction:column;gap:16px;">
            ${ro ? `<div class="et-banner banner-warn"><div class="banner-left">${window.etIcon('lock', 14)}<span>${t('roEnvBanner')}</span></div></div>` : ''}
            ${state.editorDirty && !ro ? `<div class="et-banner banner-warn" style="padding:7px 11px;"><div class="banner-left"><span class="status-dot dot-reconnecting"></span><span style="font-size:12.5px;">${zh ? '有未保存的更改 · 点击右上角“保存”生效' : 'Unsaved draft changes · Tap Save in top bar to apply'}</span></div></div>` : ''}

            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '网络身份' : 'NETWORK IDENTITY'}</span></div>
              <div class="m-group">
                <div class="m-row-input">
                  <label class="field-label">${zh ? '网络名称' : 'Network Name'}</label>
                  <input class="et-input mono" data-ed-field="name" value="${esc(d.name)}" ${ro ? 'disabled' : ''}>
                </div>
                <div class="m-row-input">
                  <label class="field-label">${zh ? '共享密钥' : 'Network Secret'}</label>
                  <div style="display:flex;gap:8px;align-items:center;">
                    <input class="et-input mono" type="${state.showSecretInEditor && !state.privacyVault ? 'text' : 'password'}" data-ed-field="secret" value="${esc(d.secret)}" ${ro ? 'disabled' : ''}>
                    <button type="button" class="btn btn-icon btn-ghost" data-act="toggle-ed-secret" aria-label="Reveal">${window.etIcon(state.showSecretInEditor ? 'eyeOff' : 'eye', 16)}</button>
                  </div>
                </div>
                <div class="m-row tappable" data-row-ed-bool="secureMode" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}">
                  <span class="m-row-title">${zh ? 'Noise 安全握手模式' : 'Noise Secure Mode'}</span>
                  ${renderSwitch({ checked: d.secureMode, disabled: ro, label: zh ? 'Noise 安全握手模式' : 'Noise Secure Mode', attrs: 'data-ed-bool="secureMode"' })}
                </div>
              </div>
              <div class="m-section-footer">${zh ? '基于 Noise 协议认证握手，防止仅凭共享密钥的中间人伪造。' : 'Noise-authenticated handshake prevents MITM spoofing beyond shared secrets.'}</div>
            </section>

            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '虚拟地址' : 'VIRTUAL ADDRESS'}</span></div>
              <div class="m-group">
                <div class="m-row tappable" data-row-ed-bool="dhcp" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}">
                  <span class="m-row-title">${zh ? 'DHCP 自动分配 IP' : 'Auto IP via DHCP'}</span>
                  ${renderSwitch({ checked: d.dhcp, disabled: ro, label: zh ? 'DHCP 自动分配 IP' : 'Auto IP via DHCP', attrs: 'data-ed-bool="dhcp"' })}
                </div>
                ${!d.dhcp ? `
                  <div class="m-row-input">
                    <label class="field-label">${zh ? '静态虚拟 IPv4' : 'Static IPv4'}</label>
                    <input class="et-input mono" data-ed-field="ipv4" value="${esc(state.privacyVault ? maskIp(d.ipv4) : d.ipv4)}" ${ro ? 'disabled' : ''}>
                  </div>
                ` : ''}
                <div class="m-row-input">
                  <label class="field-label">${zh ? '本机主机名' : 'Device Hostname'}</label>
                  <input class="et-input mono" data-ed-field="hostname" value="${esc(d.hostname)}" ${ro ? 'disabled' : ''}>
                </div>
              </div>
              <div class="m-section-footer">${zh ? '开启 DHCP 后组网自动协调唯一虚拟 IPv4，避免多设备冲突。' : 'DHCP automatically negotiates a conflict-free IPv4 across mesh devices.'}</div>
            </section>

            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '初始节点与高级配置' : 'NODES & ADVANCED'}</span></div>
              <div class="m-group">
                <button type="button" class="m-row" data-act="phone-push" data-page="editorNodes">
                  <span class="m-row-title">${zh ? '初始节点' : 'Initial Nodes'}</span>
                  <span class="m-row-right mono">${d.peers.length} ${zh ? '个' : ''}${window.etIcon('chevronRight', 15)}</span>
                </button>
                <button type="button" class="m-row" data-act="phone-push" data-page="editorRouting">
                  <span class="m-row-title">${zh ? '网络与子网路由' : 'IPv6, DNS & Subnet Routes'}</span>
                  <span class="m-row-right">${window.etIcon('chevronRight', 15)}</span>
                </button>
                <button type="button" class="m-row" data-act="phone-push" data-page="editorTransport">
                  <span class="m-row-title">${zh ? '传输与加密' : 'Encryption & Transport'}</span>
                  <span class="m-row-right mono" style="font-size:12px;">${d.enableEncryption ? esc(d.encryptionAlgo) : 'Off'}${window.etIcon('chevronRight', 15)}</span>
                </button>
                <button type="button" class="m-row" data-act="phone-push" data-page="editorAcl">
                  <span class="m-row-title">${zh ? '端口转发、VPN 入口与 ACL' : 'Forwards, Portal & ACL'}</span>
                  <span class="m-row-right">${window.etIcon('chevronRight', 15)}</span>
                </button>
                <button type="button" class="m-row" data-act="phone-push" data-page="editorToml">
                  <span class="m-row-title">${zh ? 'TOML 源码预览' : 'Raw TOML Source'}</span>
                  <span class="m-row-right">${window.etIcon('chevronRight', 15)}</span>
                </button>
              </div>
            </section>

            ${!state.editorIsNew && !ro ? `
              <section class="m-section">
                <div class="m-group">
                  <button type="button" class="m-row m-row-destructive" data-act="open-delete-confirm" data-id="${d.id}">
                    ${zh ? '删除此网络配置' : 'Delete Network Profile'}
                  </button>
                </div>
              </section>
            ` : ''}
          </div>
        `
      };
    }

    if (entry.page === 'editorNodes') {
      const d = state.editorDraft;
      const ro = !!d.readOnlyEnv;
      return {
        backLabel: zh ? '配置' : 'Config',
        title: zh ? '初始节点' : 'Initial Nodes',
        rightHtml: ro ? `<span class="phone-bar-spacer"></span>` : `<button type="button" class="phone-bar-btn" data-act="add-draft-peer">${zh ? '添加' : 'Add'}</button>`,
        body: `
          <div style="display:flex;flex-direction:column;gap:16px;">
            <section class="m-section">
              <div class="m-group">
                ${d.peers.map((p, idx) => `
                  <div class="m-row-input">
                    <div style="display:flex;gap:8px;align-items:center;">
                      <input class="et-input mono" data-ed-peer="${idx}" value="${esc(p.url)}" ${ro ? 'disabled' : ''}>
                      <button type="button" class="btn btn-icon btn-ghost" data-act="rm-draft-peer" data-idx="${idx}" ${ro ? 'disabled' : ''}>${window.etIcon('trash', 15)}</button>
                    </div>
                  </div>
                `).join('')}
              </div>
              <div class="m-section-footer">${zh ? '留空则为纯本地独立模式 (Standalone)，或点击下方一键选用社区公共节点。' : 'Leave empty for Standalone mode, or pick a community public node below.'}</div>
            </section>
            <button type="button" class="btn" style="width:100%;" data-act="open-new-import-public" ${ro ? 'disabled' : ''}>${window.etIcon('globe', 14)}<span>${zh ? '从社区公共节点选择' : 'Pick Community Public Node'}</span></button>
          </div>
        `
      };
    }

    if (entry.page === 'editorRouting') {
      const d = state.editorDraft;
      const ro = !!d.readOnlyEnv;
      const dhcpv6Dis = ro || !d.enableIpv6;
      return {
        backLabel: zh ? '配置' : 'Config',
        title: zh ? '网络与子网路由' : 'Routing & DNS',
        rightHtml: `<span class="phone-bar-spacer"></span>`,
        body: `
          <div style="display:flex;flex-direction:column;gap:16px;">
            <section class="m-section">
              <div class="m-section-head"><span>IPv6 & MAGIC DNS</span></div>
              <div class="m-group">
                <div class="m-row tappable" data-row-ed-bool="enableIpv6" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用 IPv6 传输与地址' : 'Enable IPv6'}</span>${renderSwitch({ checked: d.enableIpv6, disabled: ro, label: zh ? '启用 IPv6 传输与地址' : 'Enable IPv6', attrs: 'data-ed-bool="enableIpv6"' })}</div>
                <div class="m-row tappable" data-row-ed-bool="dhcpv6" ${dhcpv6Dis ? 'aria-disabled="true"' : ''} style="${dhcpv6Dis ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用 DHCPv6 自动分配' : 'Enable DHCPv6'}</span>${renderSwitch({ checked: d.dhcpv6, disabled: dhcpv6Dis, label: zh ? '启用 DHCPv6 自动分配' : 'Enable DHCPv6', attrs: 'data-ed-bool="dhcpv6"' })}</div>
                <div class="m-row tappable" data-row-ed-bool="magicDns" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用 Magic DNS 解析' : 'Enable Magic DNS'}</span>${renderSwitch({ checked: d.magicDns, disabled: ro, label: zh ? '启用 Magic DNS 解析' : 'Enable Magic DNS', attrs: 'data-ed-bool="magicDns"' })}</div>
                <div class="m-row-input"><label class="field-label">${zh ? 'DNS 后缀域' : 'DNS Domain'}</label><input class="et-input mono" data-ed-field="dnsDomain" value="${esc(d.dnsDomain)}" ${ro || !d.magicDns ? 'disabled' : ''}></div>
              </div>
              <div class="m-section-footer">${zh ? 'Magic DNS 通过 100.100.100.101 自动解析组网内主机名。' : 'Magic DNS resolves peer hostnames through 100.100.100.101.'}</div>
            </section>
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '手动路由与代理' : 'ROUTES & PROXY'}</span></div>
              <div class="m-group">
                <div class="m-row tappable" data-row-ed-bool="manualRoutesEnabled" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '手动覆盖路由表' : 'Manual Routes Override'}</span>${renderSwitch({ checked: d.manualRoutesEnabled, disabled: ro, label: zh ? '手动覆盖路由表' : 'Manual Routes Override', attrs: 'data-ed-bool="manualRoutesEnabled"' })}</div>
                <div class="m-row tappable" data-row-ed-bool="vpnPortalEnabled" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用 WireGuard VPN 入口' : 'WireGuard VPN Portal'}</span>${renderSwitch({ checked: d.vpnPortalEnabled, disabled: ro, label: zh ? '启用 WireGuard VPN 入口' : 'WireGuard VPN Portal', attrs: 'data-ed-bool="vpnPortalEnabled"' })}</div>
                <div class="m-row tappable" data-row-ed-bool="socks5Enabled" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用本地 SOCKS5' : 'Local SOCKS5 Proxy'}</span>${renderSwitch({ checked: d.socks5Enabled, disabled: ro, label: zh ? '启用本地 SOCKS5' : 'Local SOCKS5 Proxy', attrs: 'data-ed-bool="socks5Enabled"' })}</div>
              </div>
              <div class="m-section-footer">${zh ? '开启手动路由覆盖将忽略对端自动广播的子网代理。' : 'Manual routes override auto-propagated subnet proxy CIDRs.'}</div>
            </section>
          </div>
        `
      };
    }

    if (entry.page === 'editorTransport') {
      const d = state.editorDraft;
      const ro = !!d.readOnlyEnv;
      const cipherDis = !d.enableEncryption || ro;
      return {
        backLabel: zh ? '配置' : 'Config',
        title: zh ? '传输与加密' : 'Transport & Cipher',
        rightHtml: `<span class="phone-bar-spacer"></span>`,
        body: `
          <div style="display:flex;flex-direction:column;gap:16px;">
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '加密与压缩' : 'ENCRYPTION & COMPRESSION'}</span></div>
              <div class="m-group">
                <div class="m-row tappable" data-row-ed-bool="enableEncryption" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用端到端流量加密' : 'Enable Traffic Encryption'}</span>${renderSwitch({ checked: d.enableEncryption, disabled: ro, label: zh ? '启用端到端流量加密' : 'Enable Traffic Encryption', attrs: 'data-ed-bool="enableEncryption"' })}</div>
                <button type="button" class="m-row" data-act="open-picker" data-kind="cipher" ${cipherDis ? 'disabled aria-disabled="true"' : ''}>
                  <span class="m-row-title">${zh ? '加密算法' : 'Cipher'}</span>
                  <span class="m-row-right mono">${esc(d.encryptionAlgo)}${window.etIcon('chevronRight', 15)}</span>
                </button>
                <button type="button" class="m-row" data-act="open-picker" data-kind="compress" ${ro ? 'disabled aria-disabled="true"' : ''}>
                  <span class="m-row-title">${zh ? '数据压缩' : 'Compression'}</span>
                  <span class="m-row-right mono">${esc(d.compressAlgo)}${window.etIcon('chevronRight', 15)}</span>
                </button>
              </div>
              <div class="m-section-footer">${zh ? '加密组网内所有流量；ARM 移动设备推荐 ChaCha20 或 AES-256-GCM。' : 'Encrypts all mesh traffic; ChaCha20 or AES-256-GCM recommended on ARM.'}</div>
            </section>
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '打洞与弱网加速' : 'P2P & ACCELERATION'}</span></div>
              <div class="m-group">
                <div class="m-row tappable" data-row-ed-bool="latencyFirst" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '延迟优先路由' : 'Latency-First Routing'}</span>${renderSwitch({ checked: d.latencyFirst, disabled: ro, label: zh ? '延迟优先路由' : 'Latency-First Routing', attrs: 'data-ed-bool="latencyFirst"' })}</div>
                <div class="m-row tappable" data-row-ed-bool="enableP2p" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '允许直连 P2P 打洞' : 'Enable P2P Hole-Punch'}</span>${renderSwitch({ checked: d.enableP2p, disabled: ro, label: zh ? '允许直连 P2P 打洞' : 'Enable P2P Hole-Punch', attrs: 'data-ed-bool="enableP2p"' })}</div>
                <div class="m-row tappable" data-row-ed-bool="enableKcpProxy" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用 KCP 传输代理' : 'Enable KCP Proxy'}</span>${renderSwitch({ checked: d.enableKcpProxy, disabled: ro, label: zh ? '启用 KCP 传输代理' : 'Enable KCP Proxy', attrs: 'data-ed-bool="enableKcpProxy"' })}</div>
                <div class="m-row tappable" data-row-ed-bool="enableUdpFec" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用 UDP FEC 纠错' : 'Enable UDP FEC'}</span>${renderSwitch({ checked: d.enableUdpFec, disabled: ro, label: zh ? '启用 UDP FEC 纠错' : 'Enable UDP FEC', attrs: 'data-ed-bool="enableUdpFec"' })}</div>
              </div>
              <div class="m-section-footer">${state.platform === 'harmonyos' ? (zh ? 'HarmonyOS 沙箱不支持 FakeTCP 与 raw ICMP，推荐使用 WG / QUIC / UDP / WSS。' : 'HarmonyOS sandbox disables FakeTCP and raw ICMP; use WG, QUIC, UDP, or WSS.') : (zh ? 'KCP 与 UDP FEC 可显著改善高丢包弱网下的连接稳定性。' : 'KCP and UDP FEC improve stability over lossy links.')}</div>
            </section>
          </div>
        `
      };
    }

    if (entry.page === 'editorAcl') {
      const d = state.editorDraft;
      const ro = !!d.readOnlyEnv;
      return {
        backLabel: zh ? '配置' : 'Config',
        title: zh ? '端口转发与 ACL' : 'Forwards & ACL',
        rightHtml: `<span class="phone-bar-spacer"></span>`,
        body: `
          <div style="display:flex;flex-direction:column;gap:16px;">
            <section class="m-section">
              <div class="m-section-head"><span>${zh ? '端口转发' : 'PORT FORWARDS'}</span><span class="mono">${d.portForwards.length}</span></div>
              <div class="m-group">
                ${d.portForwards.length === 0 ? `<div class="m-row"><span class="m-row-sub">${zh ? '暂无规则' : 'No port forwards'}</span></div>` : d.portForwards.map(pf => `
                  <div class="m-row"><div class="m-row-text"><div class="m-row-title mono" style="font-size:12.5px;">${esc(pf.proto.toUpperCase())} ${esc(pf.bind)}</div><div class="m-row-sub mono">→ ${esc(maskIp(pf.dst))}</div></div></div>
                `).join('')}
              </div>
            </section>
            <section class="m-section">
              <div class="m-section-head"><span>ACL</span></div>
              <div class="m-group">
                <div class="m-row tappable" data-row-ed-bool="aclEnabled" ${ro ? 'aria-disabled="true"' : ''} style="${ro ? '' : 'cursor:pointer;'}"><span class="m-row-title">${zh ? '启用访问控制策略' : 'Enable ACL Policy'}</span>${renderSwitch({ checked: d.aclEnabled, disabled: ro, label: zh ? '启用访问控制策略' : 'Enable ACL Policy', attrs: 'data-ed-bool="aclEnabled"' })}</div>
                ${d.aclEnabled ? `
                  <div class="m-row"><span class="m-row-title">${zh ? 'Inbound 默认动作' : 'Inbound Default'}</span><span class="m-row-right mono">${esc((d.aclDefaultInbound || 'allow').toUpperCase())}</span></div>
                  <div class="m-row"><span class="m-row-title">${zh ? '已配置规则' : 'Configured Rules'}</span><span class="m-row-right mono">${(d.aclRules && d.aclRules.length) || 3} ${zh ? '条' : 'rules'}</span></div>
                ` : ''}
              </div>
            </section>
          </div>
        `
      };
    }

    if (entry.page === 'editorToml') {
      const d = state.editorDraft;
      const tomlText = window.etBuildToml(d, { maskSecrets: state.privacyVault });
      return {
        backLabel: zh ? '配置' : 'Config',
        title: 'TOML',
        rightHtml: `<button type="button" class="phone-bar-btn" data-act="copy" data-val="${esc(tomlText)}" data-label="TOML">${zh ? '复制' : 'Copy'}</button>`,
        body: `<div class="toml-viewer">${window.etHighlightToml(tomlText)}</div>`
      };
    }

    if (entry.page === 'splitTunneling') {
      return {
        backLabel: t('navSettings'),
        title: zh ? '应用分流' : 'Split Tunneling',
        rightHtml: `<span class="phone-bar-spacer"></span>`,
        body: `
          <section class="m-section">
            <div class="m-section-head"><span>${zh ? '开启走组网 VPN · 关闭直连绕过' : 'ON = ROUTE VIA MESH · OFF = BYPASS'}</span></div>
            <div class="m-group">
              ${state.splitTunnelApps.map(a => `
                <div class="m-row tappable" data-row-act="toggle-split-app" data-row-id="${a.id}" style="cursor:pointer;">
                  <span class="m-row-title">${esc(zh ? a.nameZh : a.nameEn)}</span>
                  ${renderSwitch({ checked: a.mode === 'proxy', label: zh ? a.nameZh : a.nameEn, attrs: `data-act="toggle-split-app" data-id="${a.id}"` })}
                </div>
              `).join('')}
            </div>
            <div class="m-section-footer">${zh ? '基于 HarmonyOS VpnConfig blockedApplications / trustedApplications 分流列表生效。' : 'Applied via HarmonyOS VpnConfig app filter lists.'}</div>
          </section>
        `
      };
    }

    return {
      backLabel: t('navSettings'),
      title: t('settingsAbout'),
      rightHtml: `<span class="phone-bar-spacer"></span>`,
      body: `
        <div style="display:flex;flex-direction:column;gap:16px;">
          <section class="m-section">
            <div class="m-group">
              <div class="m-row"><span class="m-row-title">EasyTier Core</span><span class="m-row-right mono">v2.7.2</span></div>
              <div class="m-row"><span class="m-row-title">License</span><span class="m-row-right mono">LGPL-3.0 / Apache-2.0</span></div>
            </div>
          </section>
          <button type="button" class="btn" style="width:100%;" data-act="toast-msg" data-msg="${zh ? '已是最新版本 (v2.7.2)' : 'Up to date (v2.7.2)'}">${zh ? '检查增量更新' : 'Check for Updates'}</button>
        </div>
      `
    };
  }

  /* ------------------------------------------------------------------------
   * Desktop Right Inspector
   * ------------------------------------------------------------------------ */
  function renderDesktopInspector() {
    if (state.device !== 'desktop') return '';

    if (state.selectedPeerId) {
      const peer = state.peers.find(p => p.id === state.selectedPeerId);
      if (peer) {
        return `
          <aside class="desktop-inspector" aria-label="Peer Detail Inspector">
            <div class="inspector-header">
              <div class="inspector-title">${window.etIcon('peers', 14)}<span>${t('peerInspector')}</span></div>
              <button type="button" class="btn btn-ghost btn-icon btn-sm" data-act="close-inspector" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
            </div>
            <div class="inspector-body">${renderPeerInspectorContent(peer)}</div>
          </aside>
        `;
      }
    }
    return '';
  }

  /* ------------------------------------------------------------------------
   * Floating Overlays (Tablet Right Sheet, Phone Bottom Sheets, Modals, Cmd+K, Tray)
   * ------------------------------------------------------------------------ */
  function renderOverlays() {
    const zh = state.lang === 'zh';
    let html = '';

    // Tablet 360pt Right Slide-Over Sheet for Peer Inspector
    if (state.selectedPeerId && state.device === 'tablet') {
      const peer = state.peers.find(p => p.id === state.selectedPeerId);
      if (peer) {
        html += `
          <div class="overlay-scrim" data-act="close-inspector-scrim">
            <div class="sheet-right" role="dialog" aria-label="${t('peerInspector')}">
              <div class="inspector-header">
                <div class="inspector-title">${window.etIcon('peers', 14)}<span>${t('peerInspector')}</span></div>
                <button type="button" class="btn btn-ghost btn-icon" data-act="close-inspector">${window.etIcon('close', 15)}</button>
              </div>
              <div class="inspector-body">${renderPeerInspectorContent(peer)}</div>
            </div>
          </div>`;
      }
    }

    // HarmonyOS Live View Expanded Card
    if (state.liveViewExpanded && state.platform === 'harmonyos' && (getActiveNetworks()[0] || getSelectedNet())) {
      const active = getActiveNetworks()[0] || getSelectedNet();
      html += `
        <div class="liveview-expanded" role="dialog" aria-label="HarmonyOS Live View">
          <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:10px;">
            <div style="display:flex;align-items:center;gap:8px;">
              <span class="status-dot dot-connected"></span>
              <div>
                <div style="font-weight:600;font-size:13px;">${t('liveViewTitle')} · ${esc(active.name)}</div>
                <div style="font-size:11px;color:var(--muted-foreground);">${t('liveViewSub')}</div>
              </div>
            </div>
            <button type="button" class="btn btn-xs btn-ghost btn-icon" data-act="toggle-liveview-card">${window.etIcon('close', 13)}</button>
          </div>
          <div class="et-card-inset mono" style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px;font-size:12px;">
            <span style="color:var(--traffic-rx);font-weight:600;">↓ ${formatRate(active.rxMbps)}</span>
            <span style="color:var(--traffic-tx);font-weight:600;">↑ ${formatRate(active.txMbps)}</span>
            <span style="color:var(--muted-foreground);">${active.peerCount} Peers</span>
          </div>
          <div style="display:flex;gap:8px;justify-content:flex-end;">
            <button type="button" class="btn btn-xs btn-danger" data-act="stop-net" data-id="${active.id}">${t('disconnect')}</button>
            <button type="button" class="btn btn-xs" data-act="toggle-liveview-card">${zh ? '收起' : 'Collapse'}</button>
          </div>
        </div>
      `;
    }

    // Desktop System Tray Popover
    if (state.trayOpen && state.device === 'desktop') {
      const actNets = getActiveNetworks();
      const sumRx = actNets.reduce((s, n) => s + (n.rxMbps || 0), 0);
      const sumTx = actNets.reduce((s, n) => s + (n.txMbps || 0), 0);
      const sel = getSelectedNet();
      html += `
        <div class="et-tray-popover" role="dialog" aria-label="${t('trayTitle')}">
          <div style="padding:8px 10px;border-bottom:1px solid var(--surface-line);display:flex;align-items:center;justify-content:space-between;">
            <div style="display:flex;align-items:center;gap:7px;">
              <span class="status-dot ${actNets.length ? 'dot-connected' : 'dot-disconnected'}"></span>
              <strong style="font-size:12.5px;">EasyTier · ${actNets.length} ${t('activeNetworks')}</strong>
            </div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="toggle-tray" aria-label="${t('close')}">${window.etIcon('close', 13)}</button>
          </div>
          <div style="padding:7px 10px;background:var(--surface-inset);border-bottom:1px solid var(--surface-line);display:flex;justify-content:space-between;font-size:11.5px;" class="mono">
            <span style="color:var(--traffic-rx);font-weight:600;">↓ ${formatRate(sumRx)}</span>
            <span style="color:var(--traffic-tx);font-weight:600;">↑ ${formatRate(sumTx)}</span>
            <span style="color:var(--muted-foreground);">${state.platform === 'harmonyos' ? '2in1 Tray' : 'Menu Bar'}</span>
          </div>
          <div style="padding:4px;display:flex;flex-direction:column;gap:2px;">
            ${state.networks.length === 0 ? `<div style="padding:10px;font-size:12px;color:var(--muted-foreground);text-align:center;">${esc(t('emptySidebarText'))}</div>` : state.networks.map(n => {
              const on = isNetRunning(n);
              const busy = isNetBusy(n);
              return `
                <div class="et-tray-row">
                  <button type="button" class="et-tray-row-btn" data-act="select-net-nav" data-id="${n.id}">
                    <div style="font-size:12.5px;font-weight:500;display:flex;align-items:center;gap:6px;"><span class="status-dot dot-${n.status}"></span><span>${esc(n.name)}</span></div>
                    <div class="mono" style="font-size:11px;color:var(--muted-foreground);">${esc(maskIp(n.ipv4))}</div>
                  </button>
                  ${renderSwitch({ checked: on, busy, cls: 'sm', label: `Toggle ${n.name}`, attrs: `data-act="tray-toggle-net" data-id="${n.id}"` })}
                </div>
              `;
            }).join('')}
          </div>
          <div style="padding:4px;border-top:1px solid var(--surface-line);display:flex;justify-content:space-between;gap:4px;">
            ${sel ? `<button type="button" class="et-tray-foot-btn" data-act="copy" data-val="${esc(sel.ipv4)}" data-label="Virtual IP">${window.etIcon('copy', 13)}<span>${t('copyIp')}</span></button>` : `<button type="button" class="et-tray-foot-btn" data-act="open-new-import">${window.etIcon('plus', 13)}<span>${t('newImport')}</span></button>`}
            <button type="button" class="et-tray-foot-btn" data-act="toggle-tray">${window.etIcon('external', 13)}<span>${t('trayOpen')}</span></button>
          </div>
        </div>
      `;
    }

    // Command Palette
    if (state.cmdOpen) {
      const items = getCommandItems();
      if (state.cmdActiveIdx >= items.length) state.cmdActiveIdx = 0;
      let lastGroup = '';
      const listHtml = items.length === 0
        ? `<div style="padding:18px;text-align:center;color:var(--muted-foreground);">${zh ? '无匹配命令' : 'No matching commands'}</div>`
        : items.map((it, idx) => {
            const head = it.group !== lastGroup
              ? `<div class="cmd-group-head">${esc(it.groupLabel)}</div>`
              : '';
            lastGroup = it.group;
            return `${head}
              <button type="button" class="cmd-item ${idx === state.cmdActiveIdx ? 'active' : ''}" role="option" aria-selected="${idx === state.cmdActiveIdx ? 'true' : 'false'}" data-act="run-cmd" data-idx="${idx}">
                <span class="cmd-item-left">${window.etIcon(it.icon, 14)}<span>${esc(it.label)}</span></span>
                <span class="mono" style="font-size:11px;color:var(--text-faint);">${esc(it.hint || '')}</span>
              </button>
            `;
          }).join('');
      html += `
        <div class="overlay-scrim" data-act="close-cmd-scrim">
          <div class="et-cmd-palette" role="dialog" aria-modal="true" aria-label="${zh ? '命令面板' : 'Command Palette'}">
            <div class="cmd-input-row">
              ${window.etIcon('search', 15)}
              <input type="text" class="cmd-input" id="cmd-palette-input" value="${esc(state.cmdQuery)}" placeholder="${t('searchCmd')}" autofocus>
              <span class="kbd">ESC</span>
            </div>
            <div class="cmd-list" role="listbox" aria-label="${zh ? '命令列表' : 'Commands'}">
              ${listHtml}
            </div>
            <div class="cmd-footer">
              <span>${zh ? '↑↓ 选择 · ↵ 执行 · Esc 关闭' : '↑↓ Navigate · ↵ Run · Esc Close'}</span>
              <span class="mono">${items.length} ${zh ? '项' : 'items'}</span>
            </div>
          </div>
        </div>
      `;
    }

    if (state.device === 'desktop' && state.preferencesOpen) {
      html += window.ET_V2.renderDesktopSettingsV2(getV2Ctx());
    }

    if (state.activeModal) {
      html += `<div class="overlay-scrim" data-act="close-modal-scrim">${renderModalInner()}</div>`;
    }

    html += `<div class="toast-stack" id="toast-stack" role="status" aria-live="polite">${renderToastsHtml()}</div>`;
    return html;
  }

  function renderModalInner() {
    const zh = state.lang === 'zh';
    const net = getSelectedNet();

    // Phone Bottom Action Sheet (Network ⋯ actions — Native Action Sheet, zero × header)
    if (state.activeModal === 'phoneNetActions') {
      if (!net) return '';
      return `
        <div class="sheet-bottom" role="dialog" aria-modal="true" aria-labelledby="sheet-title-phone-actions">
          <div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>
          <div class="action-sheet-list">
            <div class="action-sheet-title" id="sheet-title-phone-actions">${esc(net.name)}</div>
            <div class="m-group">
              <button type="button" class="m-row m-action-row" data-act="open-editor" data-id="${net.id}">
                <span class="m-row-left">${window.etIcon('edit', 17)}<span class="m-row-title">${t('editConfig')}</span></span>
              </button>
              <button type="button" class="m-row m-action-row" data-act="open-share" data-id="${net.id}">
                <span class="m-row-left">${window.etIcon('qr', 17)}<span class="m-row-title">${zh ? '分享二维码 / URI / TOML' : 'Share QR / URI / TOML'}</span></span>
              </button>
              <button type="button" class="m-row m-action-row" data-act="goto" data-view="peers" data-sub="portal">
                <span class="m-row-left">${window.etIcon('key', 17)}<span class="m-row-title">${t('vpnPortal')}</span></span>
              </button>
              <button type="button" class="m-row m-action-row" data-act="clone-net" data-id="${net.id}">
                <span class="m-row-left">${window.etIcon('copy', 17)}<span class="m-row-title">${t('clone')}</span></span>
              </button>
              ${!net.readOnlyEnv ? `
                <button type="button" class="m-row m-action-row m-row-destructive" data-act="open-delete-confirm" data-id="${net.id}">
                  <span class="m-row-left">${window.etIcon('trash', 17)}<span class="m-row-title" style="color:var(--status-error);">${t('deleteProfile')}</span></span>
                </button>
              ` : ''}
            </div>
            <div class="m-group">
              <button type="button" class="m-row m-action-cancel" data-act="close-modal">
                ${t('cancel')}
              </button>
            </div>
          </div>
        </div>
      `;
    }

    // Phone Bottom Save Running Sheet
    if (state.activeModal === 'phoneSaveRunning') {
      return `
        <div class="sheet-bottom" role="dialog" aria-modal="true" aria-labelledby="sheet-title-phone-save">
          <div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>
          <div class="dialog-head" style="padding-top:4px;">
            <div class="dialog-title-wrap"><strong class="dialog-title" id="sheet-title-phone-save">${zh ? '网络正在运行中' : 'Network is Currently Active'}</strong></div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-modal" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
          </div>
          <div class="action-sheet-list">
            <div style="font-size:13px;color:var(--muted-foreground);padding:0 2px;">${zh ? '选择保存配置并立即软重连使新参数生效，或仅保存留待下次重连。' : 'Choose to apply immediately via soft reconnect or save for next reconnect.'}</div>
            <button type="button" class="btn btn-lg btn-primary" style="width:100%;" data-act="save-editor" data-reconnect="1">${t('saveReconnect')}</button>
            <button type="button" class="btn btn-lg" style="width:100%;" data-act="save-editor" data-reconnect="0">${t('saveLater')}</button>
          </div>
        </div>
      `;
    }

    // Phone Bottom Sheet Picker (Theme / Language / Density / Cipher / Compression / Log Source)
    if (state.activeModal === 'picker') {
      const configs = {
        theme: { title: t('themeLabel'), cur: state.theme, act: 'pick-theme', opts: [{ v: 'light', l: t('light') }, { v: 'dark', l: t('dark') }] },
        lang: { title: t('langLabel'), cur: state.lang, act: 'pick-lang', opts: [{ v: 'zh', l: '简体中文' }, { v: 'en', l: 'English' }] },
        density: { title: t('densityLabel'), cur: state.density, act: 'pick-density', opts: [{ v: 'compact', l: t('densityCompact') }, { v: 'standard', l: t('densityStandard') }, { v: 'comfortable', l: t('densityComfortable') }] },
        cipher: { title: zh ? '加密算法' : 'Encryption Algorithm', cur: state.editorDraft ? state.editorDraft.encryptionAlgo : 'aes-256-gcm', act: 'pick-cipher', opts: [{ v: 'aes-256-gcm', l: 'AES-256-GCM' }, { v: 'chacha20', l: 'ChaCha20-Poly1305' }, { v: 'aes-gcm', l: 'AES-128-GCM' }, { v: 'xor', l: 'XOR' }] },
        compress: { title: zh ? '数据压缩' : 'Data Compression', cur: state.editorDraft ? state.editorDraft.compressAlgo : 'zstd', act: 'pick-compress', opts: [{ v: 'zstd', l: 'Zstd' }, { v: 'lzo', l: 'LZO' }, { v: 'none', l: 'None' }] },
        logSource: { title: zh ? '日志来源' : 'Log Source', cur: state.logSource, act: 'pick-log-src', opts: [{ v: 'All', l: 'All' }, { v: 'Core', l: 'Core' }, { v: 'Extension', l: 'Extension' }, { v: 'App', l: 'App' }] }
      };
      const cfg = configs[state.pickerKind] || configs.theme;
      return `
        <div class="sheet-bottom" role="dialog" aria-modal="true" aria-labelledby="sheet-title-picker">
          <div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>
          <div class="dialog-head" style="padding-top:4px;">
            <div class="dialog-title-wrap"><strong class="dialog-title" id="sheet-title-picker">${esc(cfg.title)}</strong></div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-modal" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
          </div>
          <div class="action-sheet-list">
            <div class="m-group">
              ${cfg.opts.map(o => `
                <button type="button" class="m-row" data-act="${cfg.act}" data-val="${esc(o.v)}">
                  <span class="m-row-title">${esc(o.l)}</span>
                  <span class="m-row-right" style="color:var(--accent-ink);">${cfg.cur === o.v ? window.etIcon('check', 17) : ''}</span>
                </button>
              `).join('')}
            </div>
          </div>
        </div>
      `;
    }

    // Phone WireGuard Client QR Bottom Sheet
    if (state.activeModal === 'phoneWgQr') {
      if (!net || state.portalClients.length === 0) return '';
      const selClient = state.portalClients.find(c => c.id === state.selectedWgClientId) || state.portalClients[0];
      const conf = window.etBuildWgConf(selClient, net, state.privacyVault);
      return `
        <div class="sheet-bottom" role="dialog" aria-modal="true" aria-labelledby="sheet-title-wg-qr">
          <div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>
          <div class="dialog-head" style="padding-top:4px;">
            <div class="dialog-title-wrap"><strong class="dialog-title" id="sheet-title-wg-qr">${esc(selClient.name)} · WireGuard</strong></div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-modal" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
          </div>
          <div class="dialog-body">
            <div class="qr-preview-box">
              ${window.etGenerateQrSvg(`wg:${selClient.id}:${selClient.tunnelIp}:${net.name}`, 152)}
              <div class="mono" style="font-size:12px;color:var(--muted-foreground);">${esc(maskIp(selClient.tunnelIp))}</div>
            </div>
            <pre class="code-block" style="max-height:130px;">${esc(conf)}</pre>
            <div style="display:flex;gap:8px;">
              <button type="button" class="btn btn-primary" style="flex:1;" data-act="copy" data-val="${esc(conf)}" data-label="WireGuard .conf">${window.etIcon('copy', 14)}<span>${zh ? '复制 .conf' : 'Copy .conf'}</span></button>
              <button type="button" class="btn btn-danger" data-act="delete-wg" data-id="${selClient.id}">${window.etIcon('trash', 14)}</button>
            </div>
          </div>
        </div>
      `;
    }

    // Destructive Delete Confirmation (Tiered Compact Dialog 392px; Solid Destructive inside confirmation only!)
    if (state.activeModal === 'deleteConfirm') {
      const target = state.networks.find(n => n.id === state.deletePendingNetId) || net;
      if (!target) return '';
      return `
        <div class="et-dialog et-dialog-sm" role="dialog" aria-modal="true" aria-labelledby="dialog-title-delete">
          ${state.device === 'phone' ? '<div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>' : ''}
          <div class="dialog-head">
            <div class="dialog-title-wrap"><strong class="dialog-title" id="dialog-title-delete">${zh ? `删除网络配置 “${esc(target.name)}”？` : `Delete profile "${esc(target.name)}"?`}</strong></div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-modal" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
          </div>
          <div class="dialog-body">
            <div style="font-size:13px;color:var(--muted-foreground);">${zh ? '删除后将移除本地配置与密钥且无法撤销。如正在运行会先断开隧道。' : 'This permanently removes the local profile and secret. Active tunnels will disconnect first.'}</div>
          </div>
          <div class="dialog-foot">
            <button type="button" class="btn" data-act="close-modal">${t('cancel')}</button>
            <button type="button" class="btn btn-destructive" data-act="confirm-delete-net">${zh ? '删除' : 'Delete'}</button>
          </div>
        </div>
      `;
    }

    if (state.activeModal === 'newImport') {
      const tabs = [
        { id: 'public', label: zh ? '社区公共节点' : 'Public Nodes' },
        { id: 'clipboard', label: zh ? '剪贴板识别' : 'Clipboard' },
        { id: 'blank', label: zh ? '空白草稿' : 'Blank' },
        { id: 'more', label: zh ? '更多' : 'More' }
      ];
      let body = '';
      if (state.newImportTab === 'public') {
        body = `
          <div class="field-hint">${zh ? '一键选用高可用社区公共节点创建草稿（取消不会残留空白配置）：' : 'Pick a community public node to pre-fill a draft (canceling leaves zero clutter):'}</div>
          <div style="display:flex;flex-direction:column;gap:7px;">
            ${window.ET_PUBLIC_NODES.map((nd, i) => `
              <div class="et-card-inset" style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;">
                <div style="min-width:0;flex:1;">
                  <div style="font-weight:600;font-size:13px;display:flex;align-items:center;gap:6px;flex-wrap:wrap;">
                    <span>${esc(nd.name)}</span>
                    <span class="pill ${nd.relay ? 'pill-connected' : 'pill-warn'}">${nd.relay ? (zh ? '允许中继' : 'Relay OK') : (zh ? '仅打洞' : 'No Relay')}</span>
                  </div>
                  <div class="mono" style="font-size:11.5px;color:var(--muted-foreground);margin-top:2px;">${esc(nd.url)} · ${nd.version}</div>
                </div>
                <div style="display:flex;align-items:center;gap:9px;">
                  <div>
                    <div class="mono" style="font-size:10px;color:var(--text-faint);text-align:right;">${zh ? '负载' : 'Load'} ${nd.load}%</div>
                    <div class="load-bar"><div class="load-fill" style="width:${nd.load}%;background:${nd.load > 75 ? 'var(--status-warn)' : 'var(--status-connected)'};"></div></div>
                  </div>
                  <button type="button" class="btn btn-sm" data-act="pick-public-node" data-idx="${i}">${zh ? '选用' : 'Use'}</button>
                </div>
              </div>
            `).join('')}
          </div>
        `;
      } else if (state.newImportTab === 'clipboard') {
        const txt = state.clipboardText;
        const detected = txt.startsWith('easytier://') ? 'easytier:// URI' : txt.includes('easytier-core') ? 'CLI Arguments' : 'TOML Config';
        body = `
          <div class="field-group">
            <label class="field-label">${zh ? '粘贴 TOML / easytier:// URI / CLI 参数' : 'Paste TOML, easytier:// URI, or CLI Args'}</label>
            <textarea class="et-input mono" id="clipboard-import-ta" style="height:88px;padding:8px 10px;resize:vertical;">${esc(txt)}</textarea>
          </div>
          <div class="et-banner banner-connected"><div class="banner-left">${window.etIcon('sparkles', 14)}<span>${zh ? `自动识别：${detected} · 导入自动剥离本机 hostname/IP` : `Auto-detected: ${detected} · Device-local fields stripped`}</span></div></div>
          <div style="display:flex;justify-content:flex-end;">
            <button type="button" class="btn btn-primary" data-act="import-from-clipboard">${zh ? '解析并进入草稿' : 'Parse into Draft'}</button>
          </div>
        `;
      } else if (state.newImportTab === 'blank') {
        body = `
          <div class="et-card-inset" style="display:flex;flex-direction:column;gap:6px;">
            <strong>${zh ? '新建空白网络配置' : 'Create Blank Network'}</strong>
            <div style="font-size:12.5px;color:var(--muted-foreground);">${zh ? '自定义网络名称、密钥与初始节点；点击保存后才会加入网络列表。' : 'Customize network identity, secret, and bootstrap peers before saving.'}</div>
          </div>
          <div style="display:flex;justify-content:flex-end;">
            <button type="button" class="btn btn-primary" data-act="create-blank-draft">${zh ? '新建配置' : 'New Configuration'}</button>
          </div>
        `;
      } else {
        body = `
          <div class="m-group">
            <button type="button" class="m-row" data-act="toast-msg" data-msg="${zh ? '已调用原生相机扫码导入' : 'Launched native QR scanner'}"><span class="m-row-left">${window.etIcon('qr', 16)}<span class="m-row-title">${zh ? '扫描二维码导入' : 'Scan QR Code'}</span></span><span class="m-row-right">${window.etIcon('chevronRight', 15)}</span></button>
            <button type="button" class="m-row" data-act="toast-msg" data-msg="${zh ? '已打开系统文件选择器导入 .toml' : 'Opened FileDialog for .toml'}"><span class="m-row-left">${window.etIcon('upload', 16)}<span class="m-row-title">${zh ? '导入 .toml 文件' : 'Import .toml File'}</span></span><span class="m-row-right">${window.etIcon('chevronRight', 15)}</span></button>
            <button type="button" class="m-row" data-act="create-temp-cred-draft"><span class="m-row-left">${window.etIcon('key', 16)}<span class="m-row-title">${zh ? '临时凭证加入' : 'Temporary Credential'}</span></span><span class="m-row-right">${window.etIcon('chevronRight', 15)}</span></button>
            <button type="button" class="m-row" data-act="goto" data-view="settings"><span class="m-row-left">${window.etIcon('server', 16)}<span class="m-row-title">${zh ? '配置服务器同步' : 'Config Server'}</span></span><span class="m-row-right">${window.etIcon('chevronRight', 15)}</span></button>
          </div>
        `;
      }

      return `
        <div class="et-dialog et-dialog-md" role="dialog" aria-modal="true" aria-labelledby="dialog-title-new-import">
          ${state.device === 'phone' ? '<div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>' : ''}
          <div class="dialog-head">
            <div class="dialog-title-wrap"><strong class="dialog-title" id="dialog-title-new-import">${t('newImport')}</strong></div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-modal" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
          </div>
          <div class="dialog-body">
            <div class="et-tabs ${state.device === 'phone' ? 'm-full' : ''}">${tabs.map(tb => `<button type="button" class="et-tab ${state.newImportTab === tb.id ? 'active' : ''}" data-act="set-new-tab" data-val="${tb.id}">${tb.label}</button>`).join('')}</div>
            ${body}
          </div>
        </div>
      `;
    }

    if (state.activeModal === 'share') {
      if (!net) return '';
      const uri = window.etBuildShareUri(net, state.shareStripLocal, state.privacyVault);
      const toml = window.etBuildToml(net, { stripLocal: state.shareStripLocal, maskSecrets: state.privacyVault });
      const cli = window.etBuildCliCommand(net, state.shareStripLocal, state.privacyVault);
      const payload = state.shareTab === 'uri' ? uri : state.shareTab === 'toml' ? toml : cli;
      return `
        <div class="et-dialog et-dialog-md" role="dialog" aria-modal="true" aria-labelledby="dialog-title-share">
          ${state.device === 'phone' ? '<div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>' : ''}
          <div class="dialog-head">
            <div class="dialog-title-wrap"><strong class="dialog-title" id="dialog-title-share">${t('share')} · ${esc(net.name)}</strong></div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-modal" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
          </div>
          <div class="dialog-body">
            <div class="et-card-inset" style="padding:4px 11px;">
              <div class="et-toggle-row" data-row-act="toggle-share-strip" style="border:none;padding:4px 6px;cursor:pointer;">
                <div class="switch-row-info"><div class="switch-row-title">${t('stripLocalFields')}</div><div class="switch-row-desc">${t('stripLocalDesc')}</div></div>
                ${renderSwitch({ checked: state.shareStripLocal, label: t('stripLocalFields'), attrs: 'data-act="toggle-share-strip"' })}
              </div>
            </div>
            <div class="qr-preview-box">
              ${window.etGenerateQrSvg(uri, 146)}
              ${state.platform === 'harmonyos' ? `
                <div style="display:flex;gap:8px;flex-wrap:wrap;justify-content:center;">
                  <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '碰一碰分享就绪' : 'Knock-to-Share ready'}">${window.etIcon('sparkles', 12)}<span>${zh ? '碰一碰分享' : 'Knock-to-Share'}</span></button>
                  <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '已拉起系统分享面板' : 'Opened System Share'}">${window.etIcon('share', 12)}<span>${zh ? '系统分享' : 'System Share'}</span></button>
                </div>
              ` : ''}
            </div>
            <div class="et-tabs ${state.device === 'phone' ? 'm-full' : ''}">
              <button type="button" class="et-tab ${state.shareTab === 'uri' ? 'active' : ''}" data-act="set-share-tab" data-val="uri">easytier://</button>
              <button type="button" class="et-tab ${state.shareTab === 'toml' ? 'active' : ''}" data-act="set-share-tab" data-val="toml">.toml</button>
              <button type="button" class="et-tab ${state.shareTab === 'cli' ? 'active' : ''}" data-act="set-share-tab" data-val="cli">CLI</button>
            </div>
            <pre class="code-block" style="max-height:130px;">${esc(payload)}</pre>
          </div>
          <div class="dialog-foot">
            <button type="button" class="btn" data-act="close-modal">${t('close')}</button>
            <button type="button" class="btn btn-primary" data-act="copy" data-val="${esc(payload)}" data-label="${state.shareTab.toUpperCase()}">${window.etIcon('copy', 13)}<span>${zh ? '复制内容' : 'Copy'}</span></button>
          </div>
        </div>
      `;
    }

    if (state.activeModal === 'addWgClient') {
      const suggestedIp = `10.14.14.${state.portalClients.length + 2}/32`;
      return `
        <div class="et-dialog et-dialog-sm" role="dialog" aria-modal="true" aria-labelledby="dialog-title-add-wg">
          ${state.device === 'phone' ? '<div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>' : ''}
          <div class="dialog-head">
            <div class="dialog-title-wrap"><strong class="dialog-title" id="dialog-title-add-wg">${t('addClient')} (WireGuard)</strong></div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-modal" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
          </div>
          <div class="dialog-body">
            <div class="field-group"><label class="field-label">${zh ? '设备名称' : 'Client Name'}</label><input class="et-input" id="wg-new-name" value="${esc(state.newWgName)}" placeholder="e.g. SteamDeck-OLED"></div>
            <div class="editor-grid-2">
              <div class="field-group"><label class="field-label">${zh ? '自动分配 IP' : 'Auto IP'}</label><input class="et-input mono" value="${suggestedIp}" readonly></div>
              <div class="field-group"><label class="field-label">${zh ? 'ACL 分组' : 'ACL Group'}</label><select class="et-select" id="wg-new-group"><option value="office">office</option><option value="mobile">mobile</option><option value="guest">guest</option></select></div>
            </div>
          </div>
          <div class="dialog-foot">
            <button type="button" class="btn" data-act="close-modal">${t('cancel')}</button>
            <button type="button" class="btn btn-primary" data-act="confirm-add-wg">${window.etIcon('plus', 13)}<span>${zh ? '创建并生成 QR' : 'Create & Generate QR'}</span></button>
          </div>
        </div>
      `;
    }

    if (state.activeModal === 'switchConfirm') {
      const target = state.networks.find(n => n.id === state.switchPendingNetId);
      const current = getActiveNetworks()[0];
      return `
        <div class="et-dialog et-dialog-sm" role="dialog" aria-modal="true" aria-labelledby="dialog-title-switch">
          ${state.device === 'phone' ? '<div class="sheet-grabber-wrap"><span class="sheet-grabber"></span></div>' : ''}
          <div class="dialog-head">
            <div class="dialog-title-wrap"><strong class="dialog-title" id="dialog-title-switch">${zh ? '切换 HarmonyOS 单隧道槽位？' : 'Switch HarmonyOS Single VPN Tunnel?'}</strong></div>
            <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-modal" aria-label="${t('close')}">${window.etIcon('close', 14)}</button>
          </div>
          <div class="dialog-body">
            <div class="et-banner banner-warn">
              <div class="banner-left">
                ${window.etIcon('alert', 15)}
                <span>${zh
                  ? `当前活跃网络 <b>${esc(current ? current.name : '')}</b> 开启了 VPN Portal / 端口转发。切换至 <b>${esc(target ? target.name : '')}</b> 将优雅停止旧隧道并启动新隧道。`
                  : `Active network <b>${esc(current ? current.name : '')}</b> has active VPN Portal / Forwards. Switching to <b>${esc(target ? target.name : '')}</b> will stop it cleanly first.`}</span>
              </div>
            </div>
          </div>
          <div class="dialog-foot">
            <button type="button" class="btn" data-act="close-modal">${t('cancel')}</button>
            <button type="button" class="btn btn-primary" data-act="confirm-switch-net">${zh ? '切换隧道' : 'Switch Tunnel'}</button>
          </div>
        </div>
      `;
    }
    return '';
  }

  function renderToastsHtml() {
    return state.toasts.map(ts => {
      const iconName = ts.tone === 'connected' ? 'check' : ts.tone === 'warn' ? 'alert' : 'info';
      const iconCls = ts.tone === 'connected' ? 'toast-ico-connected' : ts.tone === 'warn' ? 'toast-ico-warn' : 'toast-ico-info';
      return `
        <div class="et-toast">
          ${window.etIcon(iconName, 14, iconCls)}
          <span>${esc(ts.msg)}</span>
        </div>
      `;
    }).join('');
  }

  function renderToasts() {
    const el = document.getElementById('toast-stack');
    if (el) el.innerHTML = renderToastsHtml();
  }

  function getCommandItems() {
    const zh = state.lang === 'zh';
    const mk = modKey();
    const grpNet = zh ? '网络' : 'Networks';
    const grpPeer = zh ? '节点' : 'Peers';
    const grpAct = zh ? '操作' : 'Actions';
    const all = [
      ...state.networks.map(n => ({
        group: 'networks',
        groupLabel: grpNet,
        icon: 'network',
        label: `${['connected', 'degraded', 'reconnecting', 'stale'].includes(n.status) ? (zh ? '断开' : 'Disconnect') : (zh ? '连接' : 'Connect')} ${n.name}`,
        hint: maskIp(n.ipv4),
        keywords: `network connect disconnect switch ${n.name} ${n.labelZh} ${n.labelEn}`,
        run: () => { state.selectedNetId = n.id; toggleNetwork(n.id); }
      })),
      ...state.peers.slice(1).map(p => ({
        group: 'peers',
        groupLabel: grpPeer,
        icon: 'peers',
        label: `${zh ? '查看节点' : 'Inspect Peer'}: ${p.hostname}`,
        hint: `${p.pathType.toUpperCase()} · ${p.latencyMs}ms`,
        keywords: `peer node inspect 节点 ${p.hostname} ${p.ipv4} ${p.protocol}`,
        run: () => { state.view = 'peers'; state.peersSubtab = 'peers'; state.selectedPeerId = p.id; }
      })),
      { group: 'actions', groupLabel: grpAct, icon: 'plus', label: t('newImport'), hint: `${mk}N`, keywords: 'new import create profile toml qr 新建 导入', run: () => { openModal('newImport', '[data-act="open-cmd"]'); } },
      { group: 'actions', groupLabel: grpAct, icon: 'eyeOff', label: `${t('privacyVault')} (${state.privacyVault ? 'ON' : 'OFF'})`, hint: 'Privacy', keywords: 'privacy vault mask antipeep 隐私 防窥', run: () => { state.privacyVault = !state.privacyVault; } },
      { group: 'actions', groupLabel: grpAct, icon: 'sun', label: `${zh ? '切换浅色/深色主题' : 'Toggle Light / Dark Theme'}`, hint: state.theme, keywords: 'theme light dark mode 主题 浅色 深色', run: () => { state.theme = state.theme === 'light' ? 'dark' : 'light'; } },
      { group: 'actions', groupLabel: grpAct, icon: 'diagnostics', label: `${zh ? '前往运行日志' : 'Go to Live Logs'}`, hint: `${mk}3`, keywords: 'logs diagnostics events tools 日志 诊断', run: () => { state.view = 'diagnostics'; state.diagSubtab = 'logs'; } },
      { group: 'actions', groupLabel: grpAct, icon: 'settings', label: `${zh ? '打开设置' : 'Open Settings'}`, hint: `${mk},`, keywords: 'settings preferences engine harmonyos 设置', run: () => { if (state.device === 'desktop') state.preferencesOpen = true; else state.view = 'settings'; } }
    ];
    const q = state.cmdQuery.trim().toLowerCase();
    return q ? all.filter(i => i.label.toLowerCase().includes(q) || (i.hint || '').toLowerCase().includes(q) || (i.keywords || '').toLowerCase().includes(q)) : all;
  }

  /* ------------------------------------------------------------------------
   * 3-Device Shells
   * ------------------------------------------------------------------------ */
  function renderMobileStatusBar(isPhone) {
    const active = getActiveNetworks()[0];
    const showLivePill = state.platform === 'harmonyos' && state.liveViewEnabled && active;
    return `
      <div class="os-statusbar">
        <div class="os-statusbar-left">
          <span class="tnum">9:41</span>
          ${active ? `<span class="os-vpn-badge">VPN</span>` : ''}
        </div>
        ${isPhone && !showLivePill ? `<div class="phone-cutout" aria-hidden="true"></div>` : ''}
        ${showLivePill ? `
          <button type="button" class="liveview-pill" data-act="toggle-liveview-card" title="HarmonyOS Live View">
            <span class="liveview-dot"></span>
            <span class="mono">↓ ${formatRate(active.rxMbps)}</span>
          </button>
        ` : ''}
        <div class="os-statusbar-right">
          <span style="font-size:10.5px;font-weight:700;">5G</span>
          ${window.etIcon('wifi', 13)}
          ${window.etIcon('battery', 16)}
        </div>
      </div>
    `;
  }

  function renderDesktopActiveView() {
    if (state.view === 'networks') return renderNetworksView();
    if (state.view === 'peers') return renderPeersView();
    if (state.view === 'editor') return renderEditorView();
    if (state.view === 'diagnostics') return renderDiagnosticsView();
    return renderSettingsView();
  }

  function renderDesktopShell() {
    const zh = state.lang === 'zh';
    const actCount = getActiveNetworks().length;
    const hasDiagError = state.networks.some(n => n.status === 'error');
    const navItems = [
      { id: 'networks', icon: 'network', label: t('navNetworks') },
      { id: 'peers', icon: 'peers', label: t('navPeers') },
      { id: 'diagnostics', icon: 'diagnostics', label: t('navDiagnostics'), errDot: hasDiagError }
    ];
    const viewTitles = { networks: t('navNetworks'), peers: t('navPeers'), editor: t('navEditor'), diagnostics: t('navDiagnostics') };
    const isFlush = ['editor', 'peers', 'diagnostics'].includes(state.view);

    let dragBarLeft = `<span class="desktop-page-title">${esc(viewTitles[state.view] || t('navNetworks'))}</span>`;
    let dragBarRight = '';

    if (state.view === 'editor' && state.editorDraft) {
      const d = state.editorDraft;
      const ro = !!d.readOnlyEnv;
      const isRunning = !state.editorIsNew && ['connected', 'degraded', 'reconnecting', 'stale'].includes(d.status);
      dragBarLeft = `
        <button type="button" class="btn btn-sm btn-ghost" data-act="cancel-editor">
          ${window.etIcon('chevronLeft', 14)}<span>${esc(t('back'))}</span>
        </button>
        <span class="desktop-page-title">${state.editorIsNew ? (zh ? '新建网络配置' : 'New Network') : esc(d.name)}</span>
        ${state.editorDirty ? `<span class="nsh-dirty-badge"><span class="nsh-dirty-dot"></span><span>${esc(t('unsavedChanges'))}</span></span>` : ''}
        ${ro ? `<span class="pill pill-outline mono" style="height:20px;font-size:10px;">${window.etIcon('lock', 10)} RO</span>` : ''}
      `;
      dragBarRight = `
        ${state.editorTab !== 'toml' ? `
          <button type="button" class="btn btn-sm ${state.editorTomlSplit ? 'selected' : ''}" data-act="toggle-editor-toml" aria-pressed="${state.editorTomlSplit ? 'true' : 'false'}">
            ${window.etIcon('panelRight', 13)}<span>${esc(t('liveTomlTitle'))}</span>
          </button>
        ` : ''}
        ${ro ? `
          <button type="button" class="btn btn-sm btn-primary" data-act="clone-net" data-id="${d.id}">
            ${window.etIcon('copy', 12)}<span>${zh ? '另存为可编辑副本' : 'Clone Editable Copy'}</span>
          </button>
        ` : isRunning ? `
          <button type="button" class="btn btn-sm" data-act="save-editor" data-reconnect="0">${esc(t('saveLater'))}</button>
          <button type="button" class="btn btn-sm btn-primary" data-act="save-editor" data-reconnect="1">${window.etIcon('refresh', 12)}<span>${esc(t('saveReconnect'))}</span></button>
        ` : `
          <button type="button" class="btn btn-sm" data-act="cancel-editor">${esc(t('cancel'))}</button>
          <button type="button" class="btn btn-sm btn-primary" data-act="save-editor" data-reconnect="0">${window.etIcon('check', 12)}<span>${esc(t('saveApply'))}</span></button>
        `}
      `;
    } else {
      const showNewAction = (state.view === 'networks' && state.networks.length > 0) || state.view === 'peers';
      dragBarRight = `
        ${state.privacyVault ? `
          <button type="button" class="pill pill-warn" data-act="toggle-privacy" title="${t('privacyVault')}" aria-label="${t('privacyVault')}" style="border:none;cursor:pointer;height:22px;padding:0 8px;">
            ${window.etIcon('eyeOff', 12)}
            <span>${zh ? '防窥' : 'Masked'}</span>
          </button>
        ` : ''}
        ${showNewAction ? `
          <button type="button" class="btn btn-sm" data-act="open-new-import">
            ${window.etIcon('plus', 13)}<span>${zh ? '新建' : 'New'}</span>
          </button>
        ` : ''}
      `;
    }

    if (state.platform === 'harmonyos') {
      dragBarRight += `<div class="ohos-win-controls" aria-hidden="true"><span class="ohos-win-btn">—</span><span class="ohos-win-btn">□</span><span class="ohos-win-btn">×</span></div>`;
    }

    return `
      <div class="desktop-v3-layout">
        <aside class="desktop-sidebar ${state.sidebarCollapsed ? 'collapsed' : ''}">
          <div class="sidebar-top-bar">
            <div class="sidebar-brand-inline">
              ${state.platform === 'desktop' ? `<div class="traffic-lights" aria-hidden="true" style="padding:0 4px 0 0;"><span class="tl-dot tl-close"></span><span class="tl-dot tl-min"></span><span class="tl-dot tl-max"></span></div>` : ''}
              <span class="sidebar-brand-icon" aria-hidden="true">${window.etIcon('mesh', 13)}</span>
              <span class="sidebar-brand-title">EasyTier</span>
            </div>
            <button type="button" class="btn btn-ghost btn-icon btn-sm" data-act="toggle-sidebar" title="${zh ? '折叠侧栏' : 'Toggle Sidebar'}" aria-label="${zh ? '折叠侧栏' : 'Toggle Sidebar'}">${window.etIcon('sidebar', 14)}</button>
          </div>

          <div class="sidebar-search-wrap">
            <button type="button" class="sidebar-cmd-btn" data-act="open-cmd">
              <span style="display:inline-flex;align-items:center;gap:6px;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">
                ${window.etIcon('search', 12)}
                <span>${zh ? '搜索…' : 'Search…'}</span>
              </span>
              <span class="kbd">${modKey()}K</span>
            </button>
          </div>

          <nav class="sidebar-nav" aria-label="Primary Navigation">
            ${navItems.map(it => `
              <button type="button" class="nav-item ${state.view === it.id || (state.view === 'editor' && it.id === 'networks') ? 'active' : ''}" data-act="goto" data-view="${it.id}">
                ${window.etIcon(it.icon, 15)}
                <span class="nav-label">${it.label}</span>
                ${it.errDot ? `<span class="nav-err-dot" aria-hidden="true"></span>` : ''}
              </button>
            `).join('')}
          </nav>

          <div class="sidebar-divider"></div>

          <div class="sidebar-profiles">
            <div class="sidebar-section-head">
              <span>${t('profilesTitle')}</span>
              <span style="font-size:10px;color:${state.platform === 'harmonyos' ? 'var(--accent-ink)' : 'var(--text-faint)'};">${state.platform === 'harmonyos' ? t('singleTunBadge') : `${actCount}/${state.networks.length}`}</span>
            </div>
            ${state.networks.length === 0 ? `
              <div class="et-sidebar-empty" style="padding:10px 6px;">
                <span>${esc(t('emptySidebarText'))}</span>
              </div>
            ` : state.networks.map(n => `
              <div class="sidebar-net-row ${n.id === state.selectedNetId ? 'selected' : ''}">
                <button type="button" class="sidebar-net-btn" data-act="select-net-nav" data-id="${n.id}">
                  <span class="status-dot dot-${n.status}"></span>
                  <div class="sidebar-net-meta">
                    <div class="sidebar-net-name">${esc(n.name)}</div>
                    <div class="sidebar-net-ip mono">${esc(maskIp(n.ipv4))}</div>
                  </div>
                </button>
                ${renderQuickNetBtn(n)}
              </div>
            `).join('')}
          </div>

          <div class="sidebar-footer-v3">
            <button type="button" class="nav-item ${state.preferencesOpen ? 'active' : ''}" data-act="open-preferences">
              ${window.etIcon('settings', 15)}
              <span class="nav-label">${t('navSettings')}</span>
              <span class="sidebar-settings-shortcut">${modKey()},</span>
            </button>
            <button type="button" class="sidebar-engine-btn" data-act="open-preferences" data-tab="engine" title="${zh ? '引擎与服务状态' : 'Engine & Service Status'}">
              <span class="status-dot ${actCount ? 'dot-connected' : 'dot-disconnected'}"></span>
              <span class="sidebar-footer-text mono">${state.platform === 'harmonyos' ? 'VpnExt · HarmonyOS' : `${state.desktopEngineMode.toUpperCase()} · v2.7.2`}</span>
            </button>
          </div>
        </aside>

        <div class="desktop-right-pane">
          <div class="desktop-drag-bar ${isFlush ? 'has-hairline' : ''}" id="desktop-drag-bar">
            <div class="desktop-drag-left">${dragBarLeft}</div>
            <div class="desktop-drag-right">${dragBarRight}</div>
          </div>

          <div class="workspace-main">
            <div class="workspace-scroll ${isFlush ? 'is-flush' : ''}">${renderDesktopActiveView()}</div>
          </div>
        </div>

        ${renderDesktopInspector()}
      </div>
      ${renderOverlays()}
    `;
  }

  function renderTabletShell() {
    const navItems = [
      { id: 'networks', icon: 'network', label: t('navNetworks') },
      { id: 'peers', icon: 'peers', label: state.lang === 'zh' ? '节点' : 'Peers' },
      { id: 'diagnostics', icon: 'diagnostics', label: state.lang === 'zh' ? '诊断' : 'Logs' },
      { id: 'settings', icon: 'settings', label: t('navSettings') }
    ];
    const showFold = state.showCrease && state.tabletOrientation === 'landscape';

    return `
      ${renderMobileStatusBar(false)}
      <div class="app-body ${showFold ? 'fold-crease-active' : ''}">
        <aside class="tablet-rail ${state.railExpanded ? 'expanded' : ''}">
          <button type="button" class="rail-btn" data-act="toggle-rail" style="min-height:40px;">
            ${window.etIcon('sidebar', 17)}
            ${state.railExpanded ? `<span>EasyTier</span>` : ''}
          </button>
          ${navItems.map(it => `
            <button type="button" class="rail-btn ${state.view === it.id || (state.view === 'editor' && it.id === 'networks') ? 'active' : ''}" data-act="goto" data-view="${it.id}">
              ${window.etIcon(it.icon, 18)}
              <span>${it.label}</span>
            </button>
          `).join('')}
          <div class="rail-spacer"></div>
          ${state.privacyVault ? `
            <button type="button" class="rail-btn active" data-act="toggle-privacy" title="${t('privacyVault')}" aria-label="${t('privacyVault')}">
              ${window.etIcon('eyeOff', 17)}
              <span>${state.lang === 'zh' ? '防窥' : 'Mask'}</span>
            </button>
          ` : ''}
          <button type="button" class="rail-btn" data-act="open-new-import">
            ${window.etIcon('plus', 18)}
            <span>${state.lang === 'zh' ? '新建' : 'New'}</span>
          </button>
        </aside>

        <div class="workspace-main" style="position:relative;">
          ${showFold ? `<div class="fold-crease-overlay" aria-label="NSH reserved_regions Fold Crease"><span class="fold-crease-badge">NSH reserved_regions() Division</span></div>` : ''}
          <div class="workspace-scroll">${renderDesktopActiveView()}</div>
        </div>
      </div>
      ${renderOverlays()}
    `;
  }

  function renderPhoneShell() {
    const topPushed = state.phoneStack.length > 0 ? state.phoneStack[state.phoneStack.length - 1] : null;
    const navTitles = { networks: t('navNetworks'), peers: t('navPeers'), diagnostics: t('navDiagnostics'), settings: t('navSettings') };
    const tabs = [
      { id: 'networks', icon: 'network', label: t('navNetworks') },
      { id: 'peers', icon: 'peers', label: state.lang === 'zh' ? '节点' : 'Peers' },
      { id: 'diagnostics', icon: 'diagnostics', label: state.lang === 'zh' ? '诊断' : 'Logs' },
      { id: 'settings', icon: 'settings', label: t('navSettings') }
    ];

    if (topPushed) {
      const page = renderPhonePushedPage(topPushed);
      return `
        ${renderMobileStatusBar(true)}
        <div class="phone-nav-header pushed">
          <button type="button" class="phone-bar-btn ${page.isCancel ? 'muted' : ''}" data-act="phone-pop">
            ${page.isCancel ? '' : window.etIcon('chevronLeft', 18)}
            <span>${esc(page.backLabel)}</span>
          </button>
          <div class="phone-pushed-title">${esc(page.title)}</div>
          ${page.rightHtml}
        </div>
        <div class="app-body">
          <div class="workspace-main">
            <div class="workspace-scroll" style="padding-top:12px;">${page.body}</div>
          </div>
        </div>
        <div class="home-indicator-bar on-bg"><span class="home-indicator-pill"></span></div>
        ${renderOverlays()}
      `;
    }

    let rootBody = '';
    if (state.view === 'networks') rootBody = renderPhoneNetworksHome();
    else if (state.view === 'peers') rootBody = renderPhonePeersRoot();
    else if (state.view === 'diagnostics') rootBody = renderPhoneDiagnosticsRoot();
    else rootBody = renderPhoneSettingsRoot();

    return `
      ${renderMobileStatusBar(true)}
      <div class="phone-nav-header">
        <div class="phone-root-title">${navTitles[state.view] || t('navNetworks')}</div>
        <div style="display:flex;align-items:center;gap:6px;">
          ${state.view === 'networks' ? `
            <button type="button" class="phone-circle-btn" data-act="open-new-import" aria-label="${t('newImport')}">${window.etIcon('plus', 18)}</button>
          ` : state.view === 'peers' && state.peersSubtab === 'portal' ? `
            <button type="button" class="phone-circle-btn" data-act="open-add-wg" aria-label="${t('addClient')}">${window.etIcon('plus', 18)}</button>
          ` : ''}
        </div>
      </div>

      <div class="app-body">
        <div class="workspace-main">
          <div class="workspace-scroll">${rootBody}</div>
        </div>
      </div>

      <nav class="phone-tabbar" aria-label="Mobile Navigation">
        ${tabs.map(tb => `
          <button type="button" class="phone-tab-btn ${state.view === tb.id ? 'active' : ''}" data-act="goto" data-view="${tb.id}">
            <span class="tab-icon-pill">${window.etIcon(tb.icon, 20)}</span>
            <span>${tb.label}</span>
          </button>
        `).join('')}
      </nav>
      <div class="home-indicator-bar"><span class="home-indicator-pill"></span></div>
      ${renderOverlays()}
    `;
  }

  /* ------------------------------------------------------------------------
   * Overlay Focus Restoration, Clone Helper & Anchored Hero Menu Controller
   * ------------------------------------------------------------------------ */
  function selectorForEl(el) {
    if (!el || !(el instanceof Element)) return '';
    if (el.id) return `#${el.id}`;
    if (el.dataset && el.dataset.act) {
      let sel = `[data-act="${el.dataset.act}"]`;
      if (el.dataset.id) sel += `[data-id="${el.dataset.id}"]`;
      if (el.dataset.kind) sel += `[data-kind="${el.dataset.kind}"]`;
      if (el.dataset.val) sel += `[data-val="${el.dataset.val}"]`;
      return sel;
    }
    return '';
  }

  function captureOverlayTrigger(triggerElOrSel) {
    if (typeof triggerElOrSel === 'string' && triggerElOrSel) {
      lastOverlayTriggerSel = triggerElOrSel;
      return;
    }
    const sel = selectorForEl(triggerElOrSel) || selectorForEl(document.activeElement);
    if (sel) lastOverlayTriggerSel = sel;
  }

  function restoreOverlayFocus() {
    if (!lastOverlayTriggerSel) return;
    const sel = lastOverlayTriggerSel;
    lastOverlayTriggerSel = '';
    const target = document.querySelector(sel);
    if (target && !target.disabled && typeof target.focus === 'function') {
      target.focus();
    }
  }

  function openModal(modalName, triggerElOrSel = null) {
    closeHeroMenu(false);
    closeHelpPopover();
    if (!state.activeModal || typeof triggerElOrSel === 'string') {
      captureOverlayTrigger(triggerElOrSel);
    }
    state.activeModal = modalName;
    renderAll();
  }

  function closeModal(restoreFocus = true) {
    state.activeModal = null;
    renderAll();
    if (restoreFocus) restoreOverlayFocus();
  }

  function openCmd(triggerElOrSel = null) {
    closeHeroMenu(false);
    closeHelpPopover();
    captureOverlayTrigger(triggerElOrSel || '[data-act="open-cmd"]');
    state.cmdOpen = true;
    state.cmdQuery = '';
    state.cmdActiveIdx = 0;
    renderAll();
  }

  function closeCmd(restoreFocus = true) {
    state.cmdOpen = false;
    renderAll();
    if (restoreFocus) restoreOverlayFocus();
  }

  function cloneNetworkProfile(netId) {
    const src = state.networks.find(n => n.id === netId) || getSelectedNet();
    const copy = deepClone(src);
    copy.id = `net-copy-${Date.now()}`;
    copy.name = `${src.name}-copy`;
    copy.readOnlyEnv = false;
    copy.status = 'disconnected';
    openEditorFor(copy.id, true, copy);
    showToast(state.lang === 'zh' ? '已创建可编辑副本草稿' : 'Created editable draft copy', 'info');
  }

  function getHeroMenuItems(net) {
    const zh = state.lang === 'zh';
    const mk = modKey();
    const items = [
      {
        id: 'edit',
        icon: 'edit',
        label: t('editConfig'),
        shortcut: state.device === 'desktop' ? `${mk}E` : '',
        run: () => openEditorFor(net.id, false)
      },
      {
        id: 'share',
        icon: 'qr',
        label: zh ? '分享二维码 / URI / TOML' : 'Share QR / URI / TOML',
        shortcut: '',
        run: () => openModal('share', '#hero-more-btn')
      },
      {
        id: 'clone',
        icon: 'copy',
        label: t('clone'),
        shortcut: '',
        run: () => cloneNetworkProfile(net.id)
      },
      {
        id: 'portal',
        icon: 'key',
        label: t('vpnPortal'),
        shortcut: '',
        run: () => {
          state.view = 'peers';
          state.peersSubtab = 'portal';
          state.phoneStack = [];
          renderAll();
        }
      }
    ];
    if (!net.readOnlyEnv) {
      items.push({ sep: true });
      items.push({
        id: 'delete',
        icon: 'trash',
        label: t('deleteProfile'),
        destructive: true,
        shortcut: '',
        run: () => {
          state.deletePendingNetId = net.id;
          openModal('deleteConfirm', '#hero-more-btn');
        }
      });
    }
    return items;
  }

  function closeHeroMenu(restoreFocus = false) {
    const wasOpen = state.heroMenuOpen;
    state.heroMenuOpen = false;
    const portal = document.getElementById('hero-menu-portal');
    if (portal) {
      portal.hidden = true;
      portal.style.display = 'none';
      portal.innerHTML = '';
    }
    const btn = document.getElementById('hero-more-btn');
    if (btn) {
      btn.classList.remove('selected');
      btn.setAttribute('aria-expanded', 'false');
      if (wasOpen && restoreFocus) btn.focus();
    }
  }

  function renderHeroMenuPortal(focusActive = false) {
    const portal = document.getElementById('hero-menu-portal');
    if (!portal) return;
    const btn = document.getElementById('hero-more-btn');
    if (!state.heroMenuOpen || !btn || state.device === 'phone') {
      state.heroMenuOpen = false;
      portal.hidden = true;
      portal.style.display = 'none';
      portal.innerHTML = '';
      if (btn) {
        btn.classList.remove('selected');
        btn.setAttribute('aria-expanded', 'false');
      }
      return;
    }

    const net = getSelectedNet();
    if (!net) {
      state.heroMenuOpen = false;
      portal.hidden = true;
      portal.style.display = 'none';
      return;
    }
    const items = getHeroMenuItems(net);
    const actionItems = items.filter(it => !it.sep);
    if (state.heroMenuActiveIdx < 0 || state.heroMenuActiveIdx >= actionItems.length) {
      state.heroMenuActiveIdx = 0;
    }

    let actionIdx = 0;
    portal.setAttribute('aria-label', state.lang === 'zh' ? '网络操作菜单' : 'Network Actions');
    portal.innerHTML = items.map(it => {
      if (it.sep) return '<div class="et-menu-sep" role="separator"></div>';
      const idx = actionIdx++;
      return `
        <button type="button" class="et-menu-item ${it.destructive ? 'destructive' : ''} ${idx === state.heroMenuActiveIdx ? 'active' : ''}" role="menuitem" data-act="run-hero-menu-item" data-idx="${idx}">
          <span class="et-menu-item-left">${window.etIcon(it.icon, 14)}<span>${esc(it.label)}</span></span>
          ${it.shortcut ? `<span class="et-menu-shortcut">${esc(it.shortcut)}</span>` : ''}
        </button>
      `;
    }).join('');

    portal.hidden = false;
    portal.style.display = 'flex';
    btn.classList.add('selected');
    btn.setAttribute('aria-expanded', 'true');

    const btnRect = btn.getBoundingClientRect();
    const menuW = portal.offsetWidth || 212;
    const menuH = portal.offsetHeight || 168;
    const frame = document.getElementById('device-frame');
    const frameRect = frame ? frame.getBoundingClientRect() : null;
    const minX = Math.max(8, frameRect ? frameRect.left + 8 : 8);
    const maxX = Math.min(window.innerWidth - 8, frameRect ? frameRect.right - 8 : window.innerWidth - 8);
    const minY = Math.max(8, frameRect ? frameRect.top + 8 : 8);
    const maxY = Math.min(window.innerHeight - 8, frameRect ? frameRect.bottom - 8 : window.innerHeight - 8);

    let left = btnRect.right - menuW;
    left = Math.max(minX, Math.min(maxX - menuW, left));
    let top = btnRect.bottom + 6;
    if (top + menuH > maxY) {
      top = Math.max(minY, btnRect.top - menuH - 6);
    }
    top = Math.max(minY, Math.min(maxY - menuH, top));

    portal.style.left = `${Math.round(left)}px`;
    portal.style.top = `${Math.round(top)}px`;

    if (focusActive) {
      const activeEl = portal.querySelector(`.et-menu-item[data-idx="${state.heroMenuActiveIdx}"]`);
      if (activeEl) activeEl.focus();
    }
  }

  /* ------------------------------------------------------------------------
   * Master Render
   * ------------------------------------------------------------------------ */
  function renderAll() {
    renderStudioToolbar();
    const frame = document.getElementById('device-frame');
    const prevScroll = frame.querySelector('.workspace-scroll') ? frame.querySelector('.workspace-scroll').scrollTop : 0;
    const prevCmdScroll = frame.querySelector('.cmd-list') ? frame.querySelector('.cmd-list').scrollTop : 0;

    let frameCls = 'device-desktop';
    if (state.device === 'tablet') {
      frameCls = state.tabletOrientation === 'landscape' ? 'device-tablet-landscape' : 'device-tablet-portrait';
    } else if (state.device === 'phone') {
      frameCls = 'device-phone';
    }
    frame.className = `device-frame ${frameCls}`;

    if (state.device === 'desktop') frame.innerHTML = renderDesktopShell();
    else if (state.device === 'tablet') frame.innerHTML = renderTabletShell();
    else frame.innerHTML = renderPhoneShell();

    const newScroll = frame.querySelector('.workspace-scroll');
    if (newScroll && prevScroll > 0) newScroll.scrollTop = prevScroll;

    if (state.cmdOpen) {
      const cmdList = frame.querySelector('.cmd-list');
      if (cmdList && prevCmdScroll > 0) cmdList.scrollTop = prevCmdScroll;
      const inp = document.getElementById('cmd-palette-input');
      if (inp) { inp.focus(); inp.setSelectionRange(inp.value.length, inp.value.length); }
      const activeCmd = frame.querySelector('.cmd-list .cmd-item.active');
      if (activeCmd && typeof activeCmd.scrollIntoView === 'function') {
        activeCmd.scrollIntoView({ block: 'nearest' });
      }
    }

    renderHeroMenuPortal(false);
  }

  /* ------------------------------------------------------------------------
   * Tap-Accessible Help Popover (Desktop & Tablet)
   * ------------------------------------------------------------------------ */
  function closeHelpPopover() {
    const pop = document.getElementById('help-popover-portal');
    pop.hidden = true;
    document.querySelectorAll('.help-btn.active').forEach(b => b.classList.remove('active'));
  }

  function openHelpPopover(btn, key) {
    const copy = window.ET_HELP_COPY[key];
    if (!copy) return;
    const pop = document.getElementById('help-popover-portal');
    const alreadyOpen = !pop.hidden && btn.classList.contains('active');
    closeHelpPopover();
    if (alreadyOpen) return;

    btn.classList.add('active');
    pop.innerHTML = `
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:5px;">
        <strong style="font-size:12px;color:var(--accent-ink);">${state.lang === 'zh' ? '参数说明' : 'Parameter Help'}</strong>
        <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-help" aria-label="${t('close')}">${window.etIcon('close', 12)}</button>
      </div>
      <div>${esc(copy[state.lang] || copy.zh)}</div>
    `;
    pop.hidden = false;
    const rect = btn.getBoundingClientRect();
    const frame = document.getElementById('device-frame');
    const frameRect = frame ? frame.getBoundingClientRect() : null;
    const popW = 260;
    const popH = pop.offsetHeight || 116;
    const minX = Math.max(12, frameRect ? frameRect.left + 12 : 12);
    const maxX = Math.min(window.innerWidth - 12, frameRect ? frameRect.right - 12 : window.innerWidth - 12);
    const minY = Math.max(12, frameRect ? frameRect.top + 12 : 12);
    const maxY = Math.min(window.innerHeight - 12, frameRect ? frameRect.bottom - 12 : window.innerHeight - 12);
    const left = Math.max(minX, Math.min(maxX - popW, rect.left - Math.round(popW / 2) + Math.round(rect.width / 2)));
    let top = rect.bottom + 8;
    if (top + popH > maxY) {
      top = Math.max(minY, rect.top - popH - 8);
    }
    top = Math.max(minY, Math.min(maxY - popH, top));
    pop.style.left = `${Math.round(left)}px`;
    pop.style.top = `${Math.round(top)}px`;
  }

  /* ------------------------------------------------------------------------
   * Event Delegation
   * ------------------------------------------------------------------------ */
  document.addEventListener('click', (e) => {
    const helpTrigger = e.target.closest('.help-btn[data-help]');
    if (helpTrigger) { e.stopPropagation(); closeHeroMenu(false); openHelpPopover(helpTrigger, helpTrigger.dataset.help); return; }
    if (!e.target.closest('#help-popover-portal')) closeHelpPopover();
    if (state.heroMenuOpen && !e.target.closest('#hero-menu-portal') && !e.target.closest('#hero-more-btn')) {
      closeHeroMenu(false);
    }

    if (e.target.closest('#accent-toggle')) { state.accent = state.accent === 'grass' ? 'neutral' : 'grass'; renderAll(); return; }
    if (e.target.closest('#theme-toggle')) { state.theme = state.theme === 'light' ? 'dark' : 'light'; renderAll(); return; }
    if (e.target.closest('#lang-toggle')) { state.lang = state.lang === 'zh' ? 'en' : 'zh'; renderAll(); return; }

    const edBool = e.target.closest('[data-ed-bool]');
    if (edBool && state.editorDraft && !edBool.disabled && edBool.getAttribute('aria-disabled') !== 'true') {
      state.editorDraft[edBool.dataset.edBool] = !state.editorDraft[edBool.dataset.edBool];
      state.editorDirty = true;
      renderAll();
      return;
    }

    // Full-row click for Config Editor checkboxes / switches (excludes .help-btn & inputs)
    const rowEdBool = e.target.closest('[data-row-ed-bool]');
    if (rowEdBool && state.editorDraft && !e.target.closest('input, select, textarea, a, .help-btn')) {
      if (rowEdBool.getAttribute('aria-disabled') === 'true') return;
      const fld = rowEdBool.dataset.rowEdBool;
      state.editorDraft[fld] = !state.editorDraft[fld];
      state.editorDirty = true;
      renderAll();
      return;
    }

    const el = e.target.closest('[data-act]');
    if (!el) {
      // Full-row click for immediate-effect Switch rows (Settings, Share, Split-Tunneling)
      const rowAct = e.target.closest('[data-row-act]');
      if (rowAct && !e.target.closest('input, select, textarea, a, .help-btn')) {
        if (rowAct.getAttribute('aria-disabled') === 'true') return;
        const rAct = rowAct.dataset.rowAct;
        if (rAct === 'toggle-setting') { state[rowAct.dataset.rowKey] = !state[rowAct.dataset.rowKey]; renderAll(); return; }
        if (rAct === 'toggle-privacy') {
          state.privacyVault = !state.privacyVault;
          showToast(state.privacyVault
            ? (state.lang === 'zh' ? '隐私防窥遮罩已开启：所有密钥与 IP 已脱敏' : 'Privacy Vault ON: secrets & IPs masked')
            : (state.lang === 'zh' ? '隐私防窥遮罩已关闭' : 'Privacy Vault OFF'), 'info');
          renderAll();
          return;
        }
        if (rAct === 'toggle-split-app') {
          const a = state.splitTunnelApps.find(x => x.id === rowAct.dataset.rowId);
          if (a) a.mode = a.mode === 'proxy' ? 'bypass' : 'proxy';
          renderAll();
          return;
        }
        if (rAct === 'toggle-share-strip') { state.shareStripLocal = !state.shareStripLocal; renderAll(); return; }
      }
      return;
    }
    if (el.disabled || el.getAttribute('aria-disabled') === 'true') return;
    const act = el.dataset.act;

    if (act === 'close-help') { closeHelpPopover(); return; }
    if (act === 'toggle-hero-details') { state.heroDetailsExpanded = !state.heroDetailsExpanded; renderAll(); return; }
    if (act === 'toggle-hero-menu') {
      e.stopPropagation();
      closeHelpPopover();
      if (state.trayOpen) { state.trayOpen = false; renderAll(); }
      if (state.heroMenuOpen) {
        closeHeroMenu(true);
      } else {
        state.heroMenuOpen = true;
        state.heroMenuActiveIdx = 0;
        renderHeroMenuPortal(true);
      }
      return;
    }
    if (act === 'run-hero-menu-item') {
      const actionItems = getHeroMenuItems(getSelectedNet()).filter(it => !it.sep);
      const chosen = actionItems[Number(el.dataset.idx)];
      closeHeroMenu(false);
      if (chosen && chosen.run) chosen.run();
      return;
    }
    if (act === 'set-device') {
      closeHeroMenu(false);
      const nextDev = el.dataset.val;
      if (state.device === 'desktop' && state.preferencesOpen && nextDev !== 'desktop') {
        state.preferencesOpen = false;
        state.view = 'settings';
      } else if (nextDev === 'desktop' && state.view === 'settings') {
        state.view = 'networks';
        state.preferencesOpen = true;
      }
      state.device = nextDev;
      state.trayOpen = false;
      state.phoneStack = [];
      if (state.device === 'phone' && state.view === 'editor') {
        state.view = 'networks';
        state.phoneStack = [{ page: 'editorRoot' }];
      }
      syncPlatformHostnames();
      renderAll();
      return;
    }
    if (act === 'set-tablet-ori') { state.tabletOrientation = el.dataset.val; renderAll(); return; }
    if (act === 'toggle-crease') { state.showCrease = !state.showCrease; renderAll(); return; }
    if (act === 'set-platform') {
      state.platform = el.dataset.val;
      syncPlatformHostnames();
      if (state.platform === 'harmonyos') {
        enforceHarmonySingleTun(state.selectedNetId);
        showToast(state.lang === 'zh' ? '已切换至 HarmonyOS 单隧道 + 实况窗行为模拟' : 'Switched to HarmonyOS Single-TUN + Live View simulation', 'info');
      } else {
        showToast(state.lang === 'zh' ? '已切换至 Desktop 多网络并行行为模拟' : 'Switched to Desktop Multi-Instance simulation', 'info');
      }
      renderAll();
      return;
    }
    if (act === 'set-theme') { state.theme = el.dataset.val; renderAll(); return; }
    if (act === 'set-lang') { state.lang = el.dataset.val; renderAll(); return; }
    if (act === 'set-density') { state.density = el.dataset.val; renderAll(); return; }
    if (act === 'toggle-sidebar') { state.sidebarCollapsed = !state.sidebarCollapsed; renderAll(); return; }
    if (act === 'toggle-rail') { state.railExpanded = !state.railExpanded; renderAll(); return; }
    if (act === 'toggle-privacy') {
      state.privacyVault = !state.privacyVault;
      showToast(state.privacyVault
        ? (state.lang === 'zh' ? '隐私防窥遮罩已开启：所有密钥与 IP 已脱敏' : 'Privacy Vault ON: secrets & IPs masked')
        : (state.lang === 'zh' ? '隐私防窥遮罩已关闭' : 'Privacy Vault OFF'), 'info');
      renderAll();
      return;
    }
    if (act === 'toggle-tray') { closeHeroMenu(false); state.trayOpen = !state.trayOpen; renderAll(); return; }
    if (act === 'toggle-liveview-card') { state.liveViewExpanded = !state.liveViewExpanded; renderAll(); return; }

    // Phone NavStack & Bottom Sheets
    if (act === 'phone-push') { pushPhone(el.dataset.page); return; }
    if (act === 'phone-push-peer') { pushPhone('peerDetail', { peerId: el.dataset.id }); return; }
    if (act === 'phone-pop') { popPhone(); return; }
    if (act === 'open-phone-actions') { openModal('phoneNetActions', el); return; }
    if (act === 'open-phone-save') { openModal('phoneSaveRunning', el); return; }
    if (act === 'open-phone-wg-qr') { state.selectedWgClientId = el.dataset.id; openModal('phoneWgQr', el); return; }
    if (act === 'open-picker') { state.pickerKind = el.dataset.kind; openModal('picker', el); return; }
    if (act === 'pick-theme') { state.theme = el.dataset.val; closeModal(true); return; }
    if (act === 'pick-lang') { state.lang = el.dataset.val; closeModal(true); return; }
    if (act === 'pick-density') { state.density = el.dataset.val; closeModal(true); return; }
    if (act === 'pick-cipher' && state.editorDraft) { state.editorDraft.encryptionAlgo = el.dataset.val; state.editorDirty = true; closeModal(true); return; }
    if (act === 'pick-compress' && state.editorDraft) { state.editorDraft.compressAlgo = el.dataset.val; state.editorDirty = true; closeModal(true); return; }
    if (act === 'pick-log-src') { state.logSource = el.dataset.val; closeModal(true); return; }
    if (act === 'open-delete-confirm') { state.deletePendingNetId = el.dataset.id; openModal('deleteConfirm', el); return; }
    if (act === 'confirm-delete-net') {
      const id = state.deletePendingNetId;
      state.activeModal = null;
      clearNetTimers(id);
      state.networks = state.networks.filter(n => n.id !== id);
      if (state.networks.length === 0) {
        state.selectedNetId = null;
        state.dataMode = 'empty';
        state.peers = [];
        state.subnetRoutes = [];
        state.connectors = [];
        state.events = [];
        state.logs = [];
        state.selectedPeerId = null;
        state.editorDraft = null;
        state.editorDirty = false;
      } else if (state.selectedNetId === id) {
        state.selectedNetId = state.networks[0].id;
      }
      state.phoneStack = [];
      state.view = 'networks';
      showToast(state.lang === 'zh' ? '已删除网络配置' : 'Profile deleted', 'info');
      renderAll();
      return;
    }

    if (act === 'open-preferences') {
      closeHeroMenu(false);
      if (el.dataset.tab) state.settingsTab = el.dataset.tab;
      state.preferencesOpen = true;
      renderAll();
      return;
    }
    if (act === 'close-preferences') {
      state.preferencesOpen = false;
      renderAll();
      return;
    }
    if (act === 'close-prefs-scrim' && e.target === el) {
      state.preferencesOpen = false;
      renderAll();
      return;
    }
    if (act === 'set-settings-tab') { state.settingsTab = el.dataset.val; renderAll(); return; }
    if (act === 'toggle-editor-toml') { state.editorTomlSplit = !state.editorTomlSplit; renderAll(); return; }
    if (act === 'set-ed-auth' && state.editorDraft) {
      state.editorDraft.useTempCredential = el.dataset.val === 'temp';
      state.editorDirty = true;
      renderAll();
      return;
    }
    if (act === 'set-ed-dhcp' && state.editorDraft) {
      state.editorDraft.dhcp = el.dataset.val === '1';
      state.editorDirty = true;
      renderAll();
      return;
    }
    if (act === 'set-ed-acl-default' && state.editorDraft) {
      state.editorDraft.aclDefaultInbound = el.dataset.val;
      state.editorDirty = true;
      renderAll();
      return;
    }
    if (act === 'add-draft-acl' && state.editorDraft) {
      if (!state.editorDraft.aclRules) state.editorDraft.aclRules = [];
      state.editorDraft.aclRules.push({
        id: `r-${Date.now()}`,
        chain: 'Inbound',
        priority: 100 + state.editorDraft.aclRules.length * 20,
        action: 'Allow',
        proto: 'TCP',
        src: 'group:office',
        dst: '10.126.126.0/24:443',
        hits: 0,
        bytes: '0 B'
      });
      state.editorDirty = true;
      renderAll();
      return;
    }
    if (act === 'rm-draft-acl' && state.editorDraft && state.editorDraft.aclRules) {
      state.editorDraft.aclRules.splice(Number(el.dataset.idx), 1);
      state.editorDirty = true;
      renderAll();
      return;
    }
    if (act === 'open-new-import-tab') {
      state.newImportTab = el.dataset.tab || 'public';
      openModal('newImport', el);
      return;
    }
    if (act === 'run-preflight') {
      runPreflight(el.dataset.id);
      return;
    }
    if (act === 'clear-peer-filters') {
      state.peerSearch = '';
      state.peerFilter = 'all';
      renderAll();
      return;
    }
    if (act === 'clear-log-filters') {
      state.logSearch = '';
      state.logSource = 'All';
      state.logLevels = { ERROR: true, WARN: true, INFO: true, DEBUG: true, TRACE: true };
      renderAll();
      return;
    }
    if (act === 'clear-all-logs') {
      state.logs = [];
      showToast(state.lang === 'zh' ? '已清除本地运行日志缓存' : 'Cleared local runtime logs', 'info');
      renderAll();
      return;
    }

    if (act === 'goto') {
      closeHeroMenu(false);
      if (el.dataset.view === 'settings' && state.device === 'desktop') {
        state.preferencesOpen = true;
        state.activeModal = null;
        state.trayOpen = false;
        renderAll();
        return;
      }
      state.preferencesOpen = false;
      state.view = el.dataset.view;
      state.phoneStack = [];
      if (el.dataset.sub) {
        if (state.view === 'peers') state.peersSubtab = el.dataset.sub;
        if (state.view === 'diagnostics') state.diagSubtab = el.dataset.sub;
      }
      state.activeModal = null;
      state.trayOpen = false;
      renderAll();
      return;
    }

    if (act === 'select-net' || act === 'select-net-nav') {
      state.selectedNetId = el.dataset.id;
      if (act === 'select-net-nav' && state.view === 'editor') state.view = 'networks';
      renderAll();
      return;
    }
    if (act === 'phone-select-net') {
      const target = state.networks.find(n => n.id === el.dataset.id);
      if (!target || isNetBusy(target)) return;
      if (state.platform === 'harmonyos') {
        if (target.id === state.selectedNetId) return;
        const activeOther = state.networks.find(n => n.id !== target.id && isNetRunning(n));
        if (!activeOther || isNetRunning(target)) {
          state.selectedNetId = target.id;
          renderAll();
          return;
        }
        if (activeOther.vpnPortalEnabled || activeOther.exitNodeEnabled || (activeOther.portForwards && activeOther.portForwards.length > 0)) {
          state.switchPendingNetId = target.id;
          openModal('switchConfirm', el);
          return;
        }
        state.selectedNetId = target.id;
        startNetwork(target.id, true);
        return;
      }
      state.selectedNetId = target.id;
      renderAll();
      return;
    }
    if (act === 'quick-toggle-net' || act === 'tray-toggle-net') {
      e.stopPropagation();
      toggleNetwork(el.dataset.id);
      return;
    }
    if (act === 'master-toggle-net' || act === 'toggle-net') { toggleNetwork(el.dataset.id); return; }
    if (act === 'start-net') { startNetwork(el.dataset.id); return; }
    if (act === 'stop-net') { stopNetwork(el.dataset.id); return; }
    if (act === 'soft-reconnect') {
      const n = state.networks.find(x => x.id === el.dataset.id);
      if (n) {
        n.status = 'reconnecting';
        renderAll();
        setTimeout(() => { n.status = 'connected'; showToast(state.lang === 'zh' ? '软重连成功，心跳已恢复' : 'Soft reconnect succeeded', 'connected'); renderAll(); }, 650);
      }
      return;
    }
    if (act === 'set-sim-state') { const cur = getSelectedNet(); if (cur) cur.status = el.dataset.val; renderAll(); return; }
    if (act === 'copy') { copyText(el.dataset.val, el.dataset.label || ''); return; }
    if (act === 'toast-msg') { showToast(el.dataset.msg, 'connected'); return; }

    if (act === 'open-editor') { openEditorFor(el.dataset.id, false); return; }
    if (act === 'open-editor-tab') { state.editorTab = el.dataset.tab; openEditorFor(state.selectedNetId, false); return; }
    if (act === 'cancel-editor') { state.view = 'networks'; state.phoneStack = []; state.editorDirty = false; renderAll(); return; }
    if (act === 'save-editor') { saveEditorDraft(el.dataset.reconnect === '1'); return; }
    if (act === 'set-editor-tab') { state.editorTab = el.dataset.val; renderAll(); return; }
    if (act === 'toggle-ed-secret') { state.showSecretInEditor = !state.showSecretInEditor; renderAll(); return; }
    if (act === 'toggle-temp-cred' && state.editorDraft) { state.editorDraft.useTempCredential = !state.editorDraft.useTempCredential; state.editorDirty = true; renderAll(); return; }
    if (act === 'add-draft-peer' && state.editorDraft) { state.editorDraft.peers.push({ url: 'tcp://public.easytier.cn:11010', pubkey: '' }); state.editorDirty = true; renderAll(); return; }
    if (act === 'rm-draft-peer' && state.editorDraft) { state.editorDraft.peers.splice(Number(el.dataset.idx), 1); state.editorDirty = true; renderAll(); return; }
    if (act === 'add-draft-cidr' && state.editorDraft) { state.editorDraft.proxyCidrs.push({ real: '192.168.100.0/24', mapped: '' }); state.editorDirty = true; renderAll(); return; }
    if (act === 'rm-draft-cidr' && state.editorDraft) { state.editorDraft.proxyCidrs.splice(Number(el.dataset.idx), 1); state.editorDirty = true; renderAll(); return; }
    if (act === 'add-draft-pf' && state.editorDraft) { state.editorDraft.portForwards.push({ proto: 'tcp', bind: '127.0.0.1:9000', dst: '10.126.126.20:9000', comment: 'New Forward' }); state.editorDirty = true; renderAll(); return; }
    if (act === 'rm-draft-pf' && state.editorDraft) { state.editorDraft.portForwards.splice(Number(el.dataset.idx), 1); state.editorDirty = true; renderAll(); return; }

    if (act === 'clone-net') { cloneNetworkProfile(el.dataset.id); return; }

    if (act === 'set-peers-subtab') { state.peersSubtab = el.dataset.val; renderAll(); return; }
    if (act === 'set-peer-filter') { state.peerFilter = el.dataset.val; renderAll(); return; }
    if (act === 'select-peer') { state.selectedPeerId = el.dataset.id; renderAll(); return; }
    if (act === 'close-inspector') { state.selectedPeerId = null; renderAll(); return; }
    if (act === 'close-inspector-scrim' && e.target === el) { state.selectedPeerId = null; renderAll(); return; }
    if (act === 'probe-peer') {
      state.view = 'diagnostics';
      state.diagSubtab = 'tools';
      state.phoneStack = [];
      state.probeTarget = `${el.dataset.host} (${el.dataset.ip})`;
      state.toolResults.conn = `TCP/HTTP 204 → ${el.dataset.host} (${maskIp(el.dataset.ip)}): 204 OK · 12.1 ms · 0% loss`;
      state.selectedPeerId = null;
      renderAll();
      return;
    }
    if (act === 'filter-logs-peer') {
      state.view = 'diagnostics';
      state.diagSubtab = 'logs';
      state.phoneStack = [];
      state.logSearch = el.dataset.host;
      state.selectedPeerId = null;
      renderAll();
      return;
    }

    if (act === 'select-wg') { state.selectedWgClientId = el.dataset.id; renderAll(); return; }
    if (act === 'open-add-wg') { state.newWgName = ''; openModal('addWgClient', el); return; }
    if (act === 'confirm-add-wg') {
      const nameEl = document.getElementById('wg-new-name');
      const grpEl = document.getElementById('wg-new-group');
      const nm = (nameEl && nameEl.value.trim()) || `Client-${state.portalClients.length + 1}`;
      const ip = `10.14.14.${state.portalClients.length + 2}/32`;
      const id = `wg-${Date.now()}`;
      state.portalClients.push({
        id, name: nm, tunnelIp: ip, status: 'offline', endpoint: '—',
        lastHandshake: 'just created', groups: [grpEl ? grpEl.value : 'office'],
        rx: '0 B', tx: '0 B', privKey: 'rN1i2yA5pT4qU7sO0vW3zB6cD9fH2kM5nP8xE1gI4jK='
      });
      state.selectedWgClientId = id;
      showToast(state.lang === 'zh' ? `已添加 WireGuard 客户端 ${nm} (${ip})` : `Added WireGuard client ${nm} (${ip})`, 'connected');
      closeModal(true);
      return;
    }
    if (act === 'delete-wg') {
      e.stopPropagation();
      state.portalClients = state.portalClients.filter(c => c.id !== el.dataset.id);
      state.selectedWgClientId = state.portalClients[0] ? state.portalClients[0].id : null;
      if (state.activeModal === 'phoneWgQr') state.activeModal = null;
      renderAll();
      return;
    }

    if (act === 'set-diag-subtab') { state.diagSubtab = el.dataset.val; renderAll(); return; }
    if (act === 'toggle-ev-json') { state.expandedEvents[el.dataset.id] = !state.expandedEvents[el.dataset.id]; renderAll(); return; }
    if (act === 'toggle-log-lvl') { state.logLevels[el.dataset.val] = !state.logLevels[el.dataset.val]; renderAll(); return; }
    if (act === 'toggle-log-pause') { state.logsPaused = !state.logsPaused; renderAll(); return; }
    if (act === 'run-dns') {
      const q = (document.getElementById('dns-query-input') || {}).value || 'sz-nas-pve.et.net';
      state.dnsQueryInput = q;
      state.toolResults.dns = `${q} → 10.126.126.20 · via 100.100.100.101 · ${(2.4 + Math.random() * 2).toFixed(1)} ms (A, TTL 60s)`;
      renderAll();
      return;
    }
    if (act === 'run-conn') {
      const tgt = (document.getElementById('probe-target-select') || {}).value || state.probeTarget;
      state.probeTarget = tgt;
      state.toolResults.conn = `${state.platform === 'harmonyos' ? 'HTTP 204' : 'TCP/ICMP'} → ${tgt}: Reachable · ${(10.5 + Math.random() * 18).toFixed(1)} ms · 0.0% loss`;
      renderAll();
      return;
    }
    if (act === 'run-stun') {
      state.toolResults.stun = `STUN OK (${(18 + Math.random() * 10).toFixed(0)}ms) · UDP: PortRestricted · TCP: OpenInternet · ${maskIp('114.242.19.88:41902')}`;
      renderAll();
      return;
    }

    if (act === 'toggle-setting') { state[el.dataset.key] = !state[el.dataset.key]; renderAll(); return; }
    if (act === 'set-engine-mode') { state.desktopEngineMode = el.dataset.val; renderAll(); return; }
    if (act === 'toggle-split-app') {
      const a = state.splitTunnelApps.find(x => x.id === el.dataset.id);
      if (a) a.mode = a.mode === 'proxy' ? 'bypass' : 'proxy';
      renderAll();
      return;
    }

    if (act === 'open-new-import' || act === 'open-new-import-public') {
      state.newImportTab = 'public';
      openModal('newImport', el);
      return;
    }
    if (act === 'set-new-tab') { state.newImportTab = el.dataset.val; renderAll(); return; }
    if (act === 'pick-public-node') {
      const nd = window.ET_PUBLIC_NODES[Number(el.dataset.idx)];
      const draft = deepClone(window.ET_INITIAL_NETWORKS[0]);
      draft.id = `net-${Date.now()}`;
      draft.name = `mesh-${nd.region.toLowerCase()}`;
      draft.labelZh = `基于 ${nd.name}`;
      draft.labelEn = `via ${nd.name}`;
      draft.status = 'disconnected';
      draft.peers = [{ url: nd.url, pubkey: '' }];
      draft.portForwards = [];
      draft.aclRules = [];
      state.activeModal = null;
      openEditorFor(draft.id, true, draft);
      return;
    }
    if (act === 'import-from-clipboard') {
      const draft = deepClone(window.ET_INITIAL_NETWORKS[0]);
      draft.id = `net-imp-${Date.now()}`;
      draft.name = 'dev-sandbox';
      draft.labelZh = '从剪贴板导入（已剥离设备字段）';
      draft.labelEn = 'Imported from clipboard (device-local stripped)';
      draft.dhcp = true;
      draft.hostname = '';
      draft.status = 'disconnected';
      state.activeModal = null;
      openEditorFor(draft.id, true, draft);
      return;
    }
    if (act === 'create-blank-draft' || act === 'create-temp-cred-draft') {
      const draft = deepClone(window.ET_INITIAL_NETWORKS[2]);
      draft.id = `net-new-${Date.now()}`;
      draft.name = act === 'create-temp-cred-draft' ? 'corp-temp-join' : 'my-new-mesh';
      draft.useTempCredential = act === 'create-temp-cred-draft';
      draft.tempCredential = act === 'create-temp-cred-draft' ? 'et_tmp_9a8b7c6d' : '';
      draft.status = 'disconnected';
      state.activeModal = null;
      openEditorFor(draft.id, true, draft);
      return;
    }

    if (act === 'open-share') { openModal('share', el); return; }
    if (act === 'set-share-tab') { state.shareTab = el.dataset.val; renderAll(); return; }
    if (act === 'toggle-share-strip') { state.shareStripLocal = !state.shareStripLocal; renderAll(); return; }
    if (act === 'confirm-switch-net') {
      const targetId = state.switchPendingNetId;
      state.activeModal = null;
      state.switchPendingNetId = null;
      if (targetId) {
        state.selectedNetId = targetId;
        startNetwork(targetId, true);
      }
      return;
    }
    if (act === 'close-modal') { closeModal(true); return; }
    if (act === 'close-modal-scrim' && e.target === el) { closeModal(true); return; }

    if (act === 'open-cmd') { openCmd(el); return; }
    if (act === 'close-cmd-scrim' && e.target === el) { closeCmd(true); return; }
    if (act === 'run-cmd') {
      const items = getCommandItems();
      const it = items[Number(el.dataset.idx)];
      state.cmdOpen = false;
      if (it && it.run) it.run();
      renderAll();
      return;
    }
  });

  document.addEventListener('input', (e) => {
    const tEl = e.target;
    if (tEl.id === 'peer-search-input') {
      state.peerSearch = tEl.value;
      renderAll();
      const inp = document.getElementById('peer-search-input');
      if (inp) { inp.focus(); inp.setSelectionRange(inp.value.length, inp.value.length); }
      return;
    }
    if (tEl.id === 'log-search-input') {
      state.logSearch = tEl.value;
      renderAll();
      const inp = document.getElementById('log-search-input');
      if (inp) { inp.focus(); inp.setSelectionRange(inp.value.length, inp.value.length); }
      return;
    }
    if (tEl.id === 'cmd-palette-input') { state.cmdQuery = tEl.value; state.cmdActiveIdx = 0; renderAll(); return; }
    if (tEl.id === 'clipboard-import-ta') { state.clipboardText = tEl.value; return; }
    if (state.editorDraft) {
      let touched = false;
      if (tEl.dataset.edField) { state.editorDraft[tEl.dataset.edField] = tEl.value; touched = true; }
      else if (tEl.dataset.edPeer !== undefined) { state.editorDraft.peers[Number(tEl.dataset.edPeer)].url = tEl.value; touched = true; }
      else if (tEl.dataset.edCidrReal !== undefined) { state.editorDraft.proxyCidrs[Number(tEl.dataset.edCidrReal)].real = tEl.value; touched = true; }
      else if (tEl.dataset.edCidrMap !== undefined) { state.editorDraft.proxyCidrs[Number(tEl.dataset.edCidrMap)].mapped = tEl.value; touched = true; }
      if (touched) {
        state.editorDirty = true;
        const liveBox = document.getElementById('live-toml-box');
        if (liveBox) liveBox.innerHTML = window.etHighlightToml(window.etBuildToml(state.editorDraft, { maskSecrets: state.privacyVault }));
      }
    }
  });

  document.addEventListener('change', (e) => {
    const tEl = e.target;
    if (tEl.id === 'data-mode-select') {
      setDataMode(tEl.value);
      renderAll();
      return;
    }
    if (tEl.id === 'settings-lang-select') {
      state.lang = tEl.value;
      renderAll();
      return;
    }
    if (tEl.id === 'settings-close-select') {
      state.closeToTray = tEl.value === 'tray';
      renderAll();
      return;
    }
    if (tEl.id === 'state-sim-select') {
      const net = getSelectedNet();
      if (!net) return;
      net.status = tEl.value;
      if (net.status === 'connected' && !net.rxMbps) { net.rxMbps = 4.25; net.txMbps = 1.18; }
      renderAll();
      return;
    }
    if (tEl.id === 'log-source-select') { state.logSource = tEl.value; renderAll(); return; }
    if (tEl.dataset.edField && state.editorDraft) {
      state.editorDraft[tEl.dataset.edField] = tEl.value;
      state.editorDirty = true;
      renderAll();
    }
  });

  document.addEventListener('keydown', (e) => {
    const mod = e.metaKey || e.ctrlKey;
    if (mod && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      if (state.cmdOpen) closeCmd(true);
      else openCmd(document.activeElement);
      return;
    }
    if (mod && e.key === ',') {
      e.preventDefault();
      closeHeroMenu(false);
      if (state.device === 'desktop') {
        state.preferencesOpen = !state.preferencesOpen;
      } else {
        state.view = 'settings';
        state.phoneStack = [];
      }
      renderAll();
      return;
    }
    if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); openModal('newImport', document.activeElement); return; }
    if (mod && e.key.toLowerCase() === 'e') { e.preventDefault(); closeHeroMenu(false); if (getSelectedNet()) openEditorFor(state.selectedNetId, false); return; }
    if (mod && ['1', '2', '3', '4'].includes(e.key)) {
      e.preventDefault();
      closeHeroMenu(false);
      if (e.key === '4' && state.device === 'desktop') {
        state.preferencesOpen = true;
      } else {
        state.preferencesOpen = false;
        state.view = ['networks', 'peers', 'diagnostics', 'settings'][Number(e.key) - 1];
        state.phoneStack = [];
      }
      renderAll();
      return;
    }

    // Anchored Hero Menu keyboard navigation (↑ ↓ Home End Enter Space Esc)
    if (state.heroMenuOpen) {
      const actionItems = getHeroMenuItems(getSelectedNet()).filter(it => !it.sep);
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        state.heroMenuActiveIdx = (state.heroMenuActiveIdx + 1) % Math.max(actionItems.length, 1);
        renderHeroMenuPortal(true);
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        state.heroMenuActiveIdx = (state.heroMenuActiveIdx - 1 + Math.max(actionItems.length, 1)) % Math.max(actionItems.length, 1);
        renderHeroMenuPortal(true);
        return;
      }
      if (e.key === 'Home') {
        e.preventDefault();
        state.heroMenuActiveIdx = 0;
        renderHeroMenuPortal(true);
        return;
      }
      if (e.key === 'End') {
        e.preventDefault();
        state.heroMenuActiveIdx = Math.max(actionItems.length - 1, 0);
        renderHeroMenuPortal(true);
        return;
      }
      if ((e.key === 'Enter' || e.key === ' ') && actionItems[state.heroMenuActiveIdx]) {
        e.preventDefault();
        const chosen = actionItems[state.heroMenuActiveIdx];
        closeHeroMenu(false);
        if (chosen.run) chosen.run();
        return;
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        closeHeroMenu(true);
        return;
      }
    }

    // Accessible Space/Enter activation without page scroll for switch, checkbox, radio
    const activeEl = document.activeElement;
    if (activeEl && !['INPUT', 'TEXTAREA', 'SELECT'].includes(activeEl.tagName)) {
      const role = activeEl.getAttribute('role');
      if ((role === 'switch' || role === 'checkbox' || role === 'radio') && (e.key === ' ' || e.key === 'Enter')) {
        e.preventDefault();
        if (!activeEl.disabled && activeEl.getAttribute('aria-disabled') !== 'true') {
          let refocusSel = '';
          if (activeEl.dataset.edBool) refocusSel = `[data-ed-bool="${activeEl.dataset.edBool}"]`;
          else if (activeEl.dataset.act && activeEl.dataset.key) refocusSel = `[data-act="${activeEl.dataset.act}"][data-key="${activeEl.dataset.key}"]`;
          else if (activeEl.dataset.act && activeEl.dataset.id) refocusSel = `[data-act="${activeEl.dataset.act}"][data-id="${activeEl.dataset.id}"]`;
          else if (activeEl.dataset.act) refocusSel = `[data-act="${activeEl.dataset.act}"]`;
          activeEl.click();
          if (refocusSel) {
            const restored = document.querySelector(refocusSel);
            if (restored && !restored.disabled) restored.focus();
          }
        }
        return;
      }
      if (role === 'radio' && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
        const grp = activeEl.closest('[role="radiogroup"]');
        if (grp) {
          const radios = Array.from(grp.querySelectorAll('[role="radio"]:not(:disabled)'));
          const idx = radios.indexOf(activeEl);
          if (idx > -1 && radios.length > 1) {
            e.preventDefault();
            const next = radios[(idx + (e.key === 'ArrowDown' ? 1 : -1) + radios.length) % radios.length];
            const nextId = next.dataset.id;
            const nextAct = next.dataset.act;
            next.click();
            if (nextAct && nextId) {
              const restored = document.querySelector(`[data-act="${nextAct}"][data-id="${nextId}"]`);
              if (restored) restored.focus();
            }
            return;
          }
        }
      }
    }
    if (state.cmdOpen) {
      const items = getCommandItems();
      if (e.key === 'ArrowDown') { e.preventDefault(); state.cmdActiveIdx = (state.cmdActiveIdx + 1) % Math.max(items.length, 1); renderAll(); return; }
      if (e.key === 'ArrowUp') { e.preventDefault(); state.cmdActiveIdx = (state.cmdActiveIdx - 1 + Math.max(items.length, 1)) % Math.max(items.length, 1); renderAll(); return; }
      if (e.key === 'Enter' && items[state.cmdActiveIdx]) { e.preventDefault(); const it = items[state.cmdActiveIdx]; state.cmdOpen = false; it.run(); renderAll(); return; }
    }
    if (e.key === 'Escape') {
      closeHelpPopover();
      if (state.heroMenuOpen) { closeHeroMenu(true); return; }
      if (state.cmdOpen) { closeCmd(true); return; }
      if (state.activeModal) { closeModal(true); return; }
      if (state.preferencesOpen) { state.preferencesOpen = false; renderAll(); return; }
      if (state.trayOpen) { state.trayOpen = false; renderAll(); return; }
      if (state.liveViewExpanded) { state.liveViewExpanded = false; renderAll(); return; }
      if (state.selectedPeerId) { state.selectedPeerId = null; renderAll(); return; }
      if (state.device === 'phone' && state.phoneStack.length > 0) { popPhone(); return; }
    }
  });

  window.addEventListener('resize', () => {
    if (state.heroMenuOpen) renderHeroMenuPortal(false);
    closeHelpPopover();
  });

  document.addEventListener('scroll', (e) => {
    const tEl = e.target;
    if (tEl && tEl.classList && tEl.classList.contains('workspace-scroll')) {
      const bar = document.getElementById('desktop-drag-bar');
      if (bar && !bar.classList.contains('has-hairline')) {
        bar.classList.toggle('is-scrolled', tEl.scrollTop > 4);
      }
    }
  }, true);

  /* ------------------------------------------------------------------------
   * Subtle Live Telemetry Tick (in-place SVG + counter update)
   * ------------------------------------------------------------------------ */
  setInterval(() => {
    let anyActive = false;
    state.networks.forEach(n => {
      if (n.status === 'connected') {
        anyActive = true;
        n.uptimeSec += 2;
        const nextRx = Math.max(0.4, Number((n.rxMbps + (Math.random() - 0.48) * 0.7).toFixed(2)));
        const nextTx = Math.max(0.15, Number((n.txMbps + (Math.random() - 0.49) * 0.28).toFixed(2)));
        n.rxMbps = Math.min(9.8, nextRx);
        n.txMbps = Math.min(4.2, nextTx);
        n.rxSeries = [...n.rxSeries.slice(1), n.rxMbps];
        n.txSeries = [...n.txSeries.slice(1), n.txMbps];
      }
    });
    if (!anyActive) return;

    const sel = getSelectedNet();
    if (sel && sel.status === 'connected' && state.view === 'networks' && state.phoneStack.length === 0) {
      const rxEl = document.querySelector('[data-live="rx"]');
      const txEl = document.querySelector('[data-live="tx"]');
      const upEl = document.querySelector('[data-live="uptime"]');
      if (rxEl) rxEl.textContent = formatRate(sel.rxMbps);
      if (txEl) txEl.textContent = formatRate(sel.txMbps);
      if (upEl) upEl.textContent = formatUptime(sel.uptimeSec);

      const lineRx = document.querySelector('[data-chart-line="rx"]');
      const lineTx = document.querySelector('[data-chart-line="tx"]');
      const areaRx = document.querySelector('[data-chart-area="rx"]');
      const areaTx = document.querySelector('[data-chart-area="tx"]');
      if (lineRx && lineTx && areaRx && areaTx) {
        const slim = state.device === 'phone';
        const W = 440, H = slim ? 44 : 104, padT = slim ? 4 : 8, padB = slim ? 4 : 10;
        const maxVal = Math.max(2.0, ...sel.rxSeries, ...sel.txSeries) * 1.15;
        const n = sel.rxSeries.length;
        const pts = (arr) => arr.map((v, i) => `${((i / (n - 1)) * W).toFixed(1)},${(H - padB - ((v / maxVal) * (H - padT - padB))).toFixed(1)}`).join(' ');
        const rP = pts(sel.rxSeries), tP = pts(sel.txSeries);
        lineRx.setAttribute('points', rP);
        lineTx.setAttribute('points', tP);
        areaRx.setAttribute('points', `0,${H - padB} ${rP} ${W},${H - padB}`);
        areaTx.setAttribute('points', `0,${H - padB} ${tP} ${W},${H - padB}`);
      }
    }
  }, 1800);

  applyUrlParams();
  renderAll();
  if (initialOpenMenu) {
    initialOpenMenu = false;
    if (state.device === 'phone') {
      openModal('phoneNetActions', '[data-act="open-phone-actions"]');
    } else {
      state.heroMenuOpen = true;
      state.heroMenuActiveIdx = 0;
      renderHeroMenuPortal(false);
      if (typeof requestAnimationFrame === 'function') {
        requestAnimationFrame(() => {
          if (state.heroMenuOpen) renderHeroMenuPortal(false);
        });
      }
    }
  }
})();
