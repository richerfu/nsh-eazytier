/* ============================================================================
 * EasyTier GUI (NSH 0.11.0) — Prototype Data, i18n, SVG Icons, QR & TOML Engine
 * Zero external CDN dependencies; works offline via file://
 * ============================================================================ */

window.ET_ICONS = {
  network: '<path d="M12 2a10 10 0 1 0 10 10A10 10 0 0 0 12 2Z"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10Z"/>',
  peers: '<circle cx="12" cy="5" r="2.5"/><circle cx="5" cy="18" r="2.5"/><circle cx="19" cy="18" r="2.5"/><path d="M10.7 7.1 6.3 15.9"/><path d="M13.3 7.1 17.7 15.9"/><path d="M7.5 18h9"/>',
  diagnostics: '<path d="M3 12h4l2.5-6 4 12 2.5-6H21"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/>',
  monitor: '<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>',
  tablet: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16" stroke-dasharray="2 2"/>',
  phone: '<rect x="6" y="2" width="12" height="20" rx="2.5"/><path d="M10 5h4"/><path d="M11 19h2"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
  moon: '<path d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79Z"/>',
  plus: '<path d="M12 5v14"/><path d="M5 12h14"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>',
  check: '<path d="m5 12.5 4.2 4.2L19 7"/>',
  edit: '<path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/>',
  share: '<circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><path d="m8.6 13.5 6.8 4"/><path d="m15.4 6.5-6.8 4"/>',
  qr: '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><path d="M14 14h3v3h-3z"/><path d="M19 14h2v2"/><path d="M14 19h2v2"/><path d="M19 19h2v2"/>',
  shield: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z"/>',
  shieldCheck: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z"/><path d="m9 12 2 2 4-4"/>',
  eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/>',
  eyeOff: '<path d="M9.88 9.88a3 3 0 1 0 4.24 4.24"/><path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c6.5 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68"/><path d="M6.61 6.61A13.53 13.53 0 0 0 2 12s3.5 7 10 7a9.74 9.74 0 0 0 5.39-1.61"/><path d="M2 2l20 20"/>',
  power: '<path d="M12 2v10"/><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/>',
  play: '<polygon points="6 4 20 12 6 20 6 4"/>',
  square: '<rect x="5" y="5" width="14" height="14" rx="2"/>',
  refresh: '<path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/>',
  sidebar: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M9 4v16"/>',
  command: '<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3Z"/>',
  tray: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8"/><path d="M12 16v4"/><circle cx="16.5" cy="8.5" r="1.5" fill="currentColor" stroke="none"/>',
  help: '<circle cx="12" cy="12" r="9"/><path d="M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.7.35-1 .85-1 1.7"/><circle cx="12" cy="16.5" r="0.6" fill="currentColor"/>',
  close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
  chevronLeft: '<path d="m15 18-6-6 6-6"/>',
  chevronRight: '<path d="m9 18 6-6-6-6"/>',
  chevronDown: '<path d="m6 9 6 6 6-6"/>',
  arrowLeft: '<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>',
  arrowUp: '<path d="m12 5 5 5"/><path d="m12 5-5 5"/><path d="M12 5v14"/>',
  arrowDown: '<path d="m12 19 5-5"/><path d="m12 19-5-5"/><path d="M12 5v14"/>',
  route: '<circle cx="6" cy="19" r="3"/><path d="M9 19h8.5a3.5 3.5 0 0 0 0-7h-11a3.5 3.5 0 0 1 0-7H15"/><circle cx="18" cy="5" r="3"/>',
  key: '<circle cx="7.5" cy="15.5" r="4.5"/><path d="m11 12 9-9"/><path d="m16 7 3 3"/><path d="m18 5 3 3"/>',
  terminal: '<path d="m4 17 6-6-6-6"/><path d="M12 19h8"/>',
  fileCode: '<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="m10 13-2 2 2 2"/><path d="m14 17 2-2-2-2"/>',
  download: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/>',
  upload: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m17 8-5-5-5 5"/><path d="M12 3v12"/>',
  trash: '<path d="M3 6h18"/><path d="M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>',
  alert: '<path d="m10.29 3.86-8.48 14.7A2 2 0 0 0 3.53 21.5h16.94a2 2 0 0 0 1.72-2.94l-8.48-14.7a2 2 0 0 0-3.42 0Z"/><path d="M12 9v4"/><circle cx="12" cy="17" r="0.6" fill="currentColor"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 16v-4"/><circle cx="12" cy="8" r="0.6" fill="currentColor"/>',
  lock: '<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>',
  server: '<rect x="3" y="4" width="18" height="6" rx="1.5"/><rect x="3" y="14" width="18" height="6" rx="1.5"/><circle cx="7" cy="7" r="0.8" fill="currentColor"/><circle cx="7" cy="17" r="0.8" fill="currentColor"/>',
  wifi: '<path d="M5 12.55a11 11 0 0 1 14.08 0"/><path d="M1.42 9a16 16 0 0 1 21.16 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><circle cx="12" cy="19.5" r="0.8" fill="currentColor"/>',
  battery: '<rect x="2" y="7" width="18" height="10" rx="2"/><path d="M22 10.5v3"/><rect x="4.5" y="9.5" width="12" height="5" rx="1" fill="currentColor" stroke="none"/>',
  more: '<circle cx="12" cy="5" r="1.2" fill="currentColor"/><circle cx="12" cy="12" r="1.2" fill="currentColor"/><circle cx="12" cy="19" r="1.2" fill="currentColor"/>',
  layers: '<polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 12 12 17 22 12"/><polyline points="2 17 12 22 22 17"/>',
  sparkles: '<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3Z"/>',
  fold: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16"/><path d="M9 10l-2 2 2 2"/><path d="M15 10l2 2-2 2"/>',
  clipboard: '<rect x="8" y="2" width="8" height="4" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/>',
  pause: '<rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/>',
  sliders: '<line x1="4" y1="6" x2="20" y2="6"/><circle cx="9" cy="6" r="2"/><line x1="4" y1="12" x2="20" y2="12"/><circle cx="15" cy="12" r="2"/><line x1="4" y1="18" x2="20" y2="18"/><circle cx="10" cy="18" r="2"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3.6 9h16.8"/><path d="M3.6 15h16.8"/><path d="M11.5 3a17 17 0 0 0 0 18"/><path d="M12.5 3a17 17 0 0 1 0 18"/>',
  zap: '<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>',
  external: '<path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/>',
  mesh: '<circle cx="12" cy="5.5" r="2.3"/><circle cx="5.5" cy="17.5" r="2.3"/><circle cx="18.5" cy="17.5" r="2.3"/><path d="M10.8 7.5 6.7 15.5"/><path d="M13.2 7.5l4.1 8"/><path d="M7.8 17.5h8.4"/>',
  cloud: '<path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/>',
  panelRight: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M15 4v16"/>'
};

window.etIcon = function (name, size = 16, cls = '') {
  const path = window.ET_ICONS[name] || window.ET_ICONS.network;
  return `<svg class="et-icon ${cls}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${path}</svg>`;
};

/* ============================================================================
 * Bilingual UI Copy (简体中文 / English)
 * ============================================================================ */
window.ET_I18N = {
  zh: {
    brandSub: '交互原型',
    desktop: '桌面',
    tablet: '平板·折叠屏',
    phone: '手机',
    unfolded: '展开横屏 1024×768',
    portrait: '竖屏 820×1024',
    foldCrease: '折叠折痕',
    light: '浅色',
    dark: '深色',
    system: '跟随系统',
    dataLabel: '数据',
    dataPopulated: '有数据',
    dataIdle: '未连接',
    dataEmpty: '无数据',
    platDesktop: 'Desktop 多网络并行',
    platHarmony: 'HarmonyOS 单隧道+实况窗',
    stateSim: '状态',
    navNetworks: '网络',
    navPeers: '节点与路由',
    navDiagnostics: '诊断与日志',
    navSettings: '设置',
    navEditor: '配置编辑器',
    newImport: '新建 / 导入',
    searchCmd: '搜索网络、节点、命令…',
    profilesTitle: '网络实例',
    singleTunBadge: '单隧道槽位',
    multiTunBadge: '多网络并行',
    activeNetworks: '运行中',
    connect: '连接网络',
    disconnect: '断开连接',
    switchToNet: '切换到此网络',
    reconnectingBtn: '正在重连…',
    connectingBtn: '正在连接…',
    authorizingBtn: '等待系统授权…',
    disconnectingBtn: '正在断开…',
    editConfig: '编辑配置',
    vpnPortal: 'VPN 入口',
    share: '分享',
    clone: '复制配置',
    exportToml: '导出 TOML',
    deleteProfile: '删除配置',
    virtualIpv4: '虚拟 IPv4',
    virtualIpv6: '虚拟 IPv6',
    uptime: '运行时长',
    throughput: '实时吞吐率',
    rxLabel: '下行 RX',
    txLabel: '上行 TX',
    peakLabel: '峰值',
    peersTab: '节点',
    routesTab: '子网路由',
    portalTab: 'VPN 入口',
    connectorsTab: '连接器与 ACL',
    filterAll: '全部',
    filterP2P: '直连 P2P',
    filterRelay: '中继 Relay',
    searchPeers: '搜索主机名、虚拟 IP、协议…',
    peerInspector: '节点详情',
    close: '关闭',
    copyIp: '复制 IP',
    probePeer: '探测连通性',
    filterPeerLogs: '查看节点日志',
    addClient: '添加客户端',
    subnetRoutesDesc: '展示对等节点通告的子网代理、CIDR 映射与系统 TUN 路由表安装状态',
    portalDesc: '内置 WireGuard 接入点，支持标准 WireGuard 客户端扫码接入组网',
    connectorsDesc: '初始节点连接器、映射监听器与 ACL 访问控制命中统计',
    editorBasic: '基础连接',
    editorRouting: '路由与入口',
    editorTransport: '传输与加密',
    editorAcl: '转发与策略',
    editorToml: 'TOML 源码',
    liveTomlTitle: 'TOML 预览',
    liveTomlValid: '语法校验通过',
    unsavedChanges: '未保存',
    saveApply: '保存',
    saveReconnect: '保存并重连',
    saveLater: '仅保存',
    cancel: '取消',
    back: '返回',
    eventsTab: '事件流',
    logsTab: '运行日志',
    toolsTab: '网络工具',
    searchLogs: '筛选日志关键字…',
    pauseLogs: '暂停',
    followLogs: '跟随',
    exportDiag: '导出诊断包',
    rawJson: '原始 JSON',
    settingsGeneral: '通用',
    settingsAppearance: '外观与语言',
    settingsEngine: '引擎与服务',
    settingsHarmony: '鸿蒙运行时',
    settingsPrivacy: '隐私与备份',
    settingsAbout: '关于',
    privacyVault: '隐私防窥模式',
    privacyVaultDesc: '遮罩所有网络密钥、虚拟 IP、公网出口与节点端点地址',
    themeLabel: '外观主题',
    langLabel: '界面语言',
    densityLabel: '信息密度',
    densityCompact: '紧凑',
    densityStandard: '标准',
    densityComfortable: '舒适',
    trayTitle: '系统托盘',
    trayOpen: '打开主窗口',
    trayQuit: '退出 EasyTier',
    liveViewTitle: 'HarmonyOS 实况窗',
    liveViewSub: 'VpnExtensionAbility 独立进程运行中',
    stripLocalFields: '剥离本机专有字段 (主机名 / 静态 IP)',
    stripLocalDesc: '避免其他设备导入后发生虚拟 IP 或主机名冲突',
    roEnvBanner: '此配置文件包含环境变量或由远程控制台托管，当前为只读模式。',
    // Empty & Idle Copy
    emptyNetTitle: '尚未配置 EasyTier 网络',
    emptyNetDesc: '创建一个去中心化虚拟网络，或导入其他设备的配置与社区节点快速加入。',
    emptyNetCtaDesktop: '新建网络',
    emptyNetCtaPhone: '新建或加入网络',
    emptyImportBtn: '导入配置',
    emptySharedBtn: '社区共享节点',
    emptySidebarText: '暂无网络配置',
    quickStartTitle: '快速开始',
    qsSharedTitle: '使用社区共享节点',
    qsSharedDesc: '免费公益节点，开箱即用',
    qsImportTitle: '从剪贴板或 TOML 导入',
    qsImportDesc: '支持链接、TOML 与扫码导入',
    qsWebTitle: '连接 Web 控制台或临时凭证',
    qsWebDesc: '通过临时凭证或配置服务器接入',
    idleReadyHint: '配置已就绪 · 拨动右上角开关即可接入虚拟网络',
    idlePreflightTitle: '未连接 · 准备就绪',
    idlePreflightDesc: '开启开关后将实时展示对等节点、P2P 延迟与吞吐率。',
    idleTestPeersBtn: '测试初始节点',
    idleTestingPeers: '正在检测初始节点连通性…',
    emptyPeersStoppedTitle: '当前网络未连接',
    emptyPeersStoppedDesc: '连接网络后即可实时查看在线对等节点、直连与中继延迟。',
    emptyPeersNoneTitle: '暂无其他在线节点',
    emptyPeersNoneDesc: '本机已接入虚拟网，分享配置给其他设备或检查初始节点即可互联。',
    emptyShareQrBtn: '分享配置 / 二维码',
    emptyEditPeersBtn: '编辑初始节点',
    emptyNoMatchPeersTitle: '未找到匹配的对等节点',
    emptyNoMatchPeersDesc: '当前搜索关键词或筛选条件下没有符合的节点。',
    emptyClearFilters: '清除筛选条件',
    emptyRoutesTitle: '未配置或未收到子网代理路由',
    emptyRoutesDesc: '在配置中添加本地网段以向网络广播，或等待其他节点宣布子网与出口路由。',
    emptyRoutesCta: '前往配置子网代理',
    emptyPortalDisabledTitle: 'WireGuard VPN 入口未启用',
    emptyPortalDisabledDesc: '启用后，手机或电脑可通过标准 WireGuard 客户端扫码直连当前虚拟网。',
    emptyPortalEnableCta: '在配置中启用 VPN 入口',
    emptyPortalNoClientsTitle: '尚未添加 WireGuard 客户端',
    emptyPortalNoClientsDesc: '为需要接入的设备分配虚拟 IP 与密钥，支持导出 .conf 与二维码扫码。',
    emptyPortalAddFirstCta: '添加首个客户端',
    emptyAclTitle: '未启用访问控制策略（默认放行）',
    emptyAclDesc: '当前允许所有已认证节点互通；可按端口、分组或速率限制配置访问策略。',
    emptyAclCta: '配置 ACL 规则',
    emptyEventsTitle: '暂无运行事件',
    emptyEventsDesc: '连接网络后将自动记录隧道握手、IP 分配与路由变化事件。',
    emptyLogsTitle: '暂无运行日志',
    emptyLogsDesc: '尚未采集到运行日志。连接网络或运行网络探测后将在此输出。',
    emptyLogsNoMatchTitle: '没有符合当前筛选条件的日志记录',
    emptyLogsNoMatchDesc: '调整搜索关键词、日志来源或日志级别以查看记录。',
    emptyRunProbeCta: '运行连通性测试',
    stateLabels: {
      connected: '已连接',
      degraded: '降级运行',
      authorizing: '等待授权',
      connecting: '连接中',
      reconnecting: '软重连中',
      stale: '状态待确认',
      disconnecting: '断开中',
      error: '连接异常',
      disconnected: '未连接'
    }
  },
  en: {
    brandSub: 'Interactive Prototype',
    desktop: 'Desktop',
    tablet: 'Tablet · Fold',
    phone: 'Phone',
    unfolded: 'Unfolded 1024×768',
    portrait: 'Portrait 820×1024',
    foldCrease: 'Fold Crease',
    light: 'Light',
    dark: 'Dark',
    system: 'System',
    dataLabel: 'Data',
    dataPopulated: 'Populated',
    dataIdle: 'Idle',
    dataEmpty: 'Empty',
    platDesktop: 'Desktop (Multi-TUN)',
    platHarmony: 'HarmonyOS (Single TUN + Live View)',
    stateSim: 'State',
    navNetworks: 'Networks',
    navPeers: 'Peers & Routes',
    navDiagnostics: 'Diagnostics',
    navSettings: 'Settings',
    navEditor: 'Config Editor',
    newImport: 'New / Import',
    searchCmd: 'Search networks, peers, commands…',
    profilesTitle: 'NETWORKS',
    singleTunBadge: 'Single TUN Slot',
    multiTunBadge: 'Multi-Instance',
    activeNetworks: 'Active',
    connect: 'Connect',
    disconnect: 'Disconnect',
    switchToNet: 'Switch to Network',
    reconnectingBtn: 'Reconnecting…',
    connectingBtn: 'Connecting…',
    authorizingBtn: 'Authorizing VPN…',
    disconnectingBtn: 'Disconnecting…',
    editConfig: 'Edit Config',
    vpnPortal: 'VPN Portal',
    share: 'Share',
    clone: 'Duplicate',
    exportToml: 'Export TOML',
    deleteProfile: 'Delete Profile',
    virtualIpv4: 'Virtual IPv4',
    virtualIpv6: 'Virtual IPv6',
    uptime: 'Uptime',
    throughput: 'Live Throughput',
    rxLabel: 'RX Down',
    txLabel: 'TX Up',
    peakLabel: 'Peak',
    peersTab: 'Peers',
    routesTab: 'Subnet Routes',
    portalTab: 'VPN Portal',
    connectorsTab: 'Connectors & ACL',
    filterAll: 'All',
    filterP2P: 'P2P',
    filterRelay: 'Relay',
    searchPeers: 'Filter hostname, virtual IP, protocol…',
    peerInspector: 'Peer Inspector',
    close: 'Close',
    copyIp: 'Copy IP',
    probePeer: 'Run Probe',
    filterPeerLogs: 'Filter Logs',
    addClient: 'Add Client',
    subnetRoutesDesc: 'Advertised subnet proxies, CIDR remapping, and OS TUN install status',
    portalDesc: 'Embedded WireGuard gateway allowing standard WireGuard clients to join via QR or .conf',
    connectorsDesc: 'Initial node connectors, mapped listeners, and ACL rule hit counters',
    editorBasic: 'Basic',
    editorRouting: 'Routing & Portal',
    editorTransport: 'Transport & Crypto',
    editorAcl: 'Forwards & ACL',
    editorToml: 'TOML Source',
    liveTomlTitle: 'TOML Preview',
    liveTomlValid: 'Valid TOML',
    unsavedChanges: 'Unsaved',
    saveApply: 'Save',
    saveReconnect: 'Save & Reconnect',
    saveLater: 'Save Only',
    cancel: 'Cancel',
    back: 'Back',
    eventsTab: 'Events',
    logsTab: 'Live Logs',
    toolsTab: 'Network Tools',
    searchLogs: 'Search logs…',
    pauseLogs: 'Pause',
    followLogs: 'Follow',
    exportDiag: 'Export Bundle',
    rawJson: 'Raw JSON',
    settingsGeneral: 'General',
    settingsAppearance: 'Appearance & Language',
    settingsEngine: 'Engine & Service',
    settingsHarmony: 'HarmonyOS Runtime',
    settingsPrivacy: 'Privacy & Backup',
    settingsAbout: 'About',
    privacyVault: 'Privacy Vault',
    privacyVaultDesc: 'Masks network secrets, virtual IPs, public endpoints, and peer addresses',
    themeLabel: 'Appearance',
    langLabel: 'Language',
    densityLabel: 'Density',
    densityCompact: 'Compact',
    densityStandard: 'Standard',
    densityComfortable: 'Comfortable',
    trayTitle: 'System Tray',
    trayOpen: 'Open Main Window',
    trayQuit: 'Quit EasyTier',
    liveViewTitle: 'HarmonyOS Live View',
    liveViewSub: 'VpnExtensionAbility isolated tunnel active',
    stripLocalFields: 'Strip device-local fields (Hostname / Static IP)',
    stripLocalDesc: 'Prevents virtual IP or hostname collisions when importing on another device',
    roEnvBanner: 'This profile uses environment variables or is remotely managed (read-only).',
    // Empty & Idle Copy
    emptyNetTitle: 'No EasyTier networks yet',
    emptyNetDesc: 'Create a decentralized mesh network or import a config from another device to join.',
    emptyNetCtaDesktop: 'New Network',
    emptyNetCtaPhone: 'Create or Join Network',
    emptyImportBtn: 'Import Config',
    emptySharedBtn: 'Shared Nodes',
    emptySidebarText: 'No networks yet',
    quickStartTitle: 'Quick Start',
    qsSharedTitle: 'Use Community Shared Nodes',
    qsSharedDesc: 'Free public nodes, ready to join',
    qsImportTitle: 'Import from Clipboard or TOML',
    qsImportDesc: 'Paste URI, TOML, or scan QR',
    qsWebTitle: 'Web Console or Temp Credential',
    qsWebDesc: 'Join via temp credential or server',
    idleReadyHint: 'Ready to connect · Flip the top-right switch to join this mesh',
    idlePreflightTitle: 'Disconnected · Ready',
    idlePreflightDesc: 'Turn on the switch to view live peers, P2P latency, and throughput.',
    idleTestPeersBtn: 'Test Bootstrap Peers',
    idleTestingPeers: 'Testing bootstrap peer reachability…',
    emptyPeersStoppedTitle: 'Network is disconnected',
    emptyPeersStoppedDesc: 'Connect this network to inspect live peers, P2P/relay latency, and throughput.',
    emptyPeersNoneTitle: 'No other peers online yet',
    emptyPeersNoneDesc: 'This device is online. Share this config with another device or check bootstrap peers.',
    emptyShareQrBtn: 'Share Config / QR',
    emptyEditPeersBtn: 'Edit Bootstrap Peers',
    emptyNoMatchPeersTitle: 'No matching peers found',
    emptyNoMatchPeersDesc: 'No peers match the current search query or filter.',
    emptyClearFilters: 'Clear Filters',
    emptyRoutesTitle: 'No subnet proxy routes',
    emptyRoutesDesc: 'Advertise local subnets in configuration or wait for peer subnet routes.',
    emptyRoutesCta: 'Configure Subnet Proxy',
    emptyPortalDisabledTitle: 'WireGuard VPN Portal is disabled',
    emptyPortalDisabledDesc: 'Allow standard WireGuard clients to join this EasyTier mesh directly.',
    emptyPortalEnableCta: 'Enable VPN Portal',
    emptyPortalNoClientsTitle: 'No WireGuard clients yet',
    emptyPortalNoClientsDesc: 'Assign virtual IPs and keys for WireGuard devices via QR or .conf export.',
    emptyPortalAddFirstCta: 'Add First Client',
    emptyAclTitle: 'No ACL rules configured (allow all)',
    emptyAclDesc: 'All authenticated peers can communicate freely until access rules are added.',
    emptyAclCta: 'Configure ACL Rules',
    emptyEventsTitle: 'No runtime events yet',
    emptyEventsDesc: 'Tunnel handshakes, IP assignments, and route updates appear here once connected.',
    emptyLogsTitle: 'No runtime logs yet',
    emptyLogsDesc: 'Connect a network or run a connectivity probe to collect runtime logs.',
    emptyLogsNoMatchTitle: 'No matching log entries',
    emptyLogsNoMatchDesc: 'Adjust search terms, log sources, or severity filters to view logs.',
    emptyRunProbeCta: 'Run Connectivity Probe',
    stateLabels: {
      connected: 'Connected',
      degraded: 'Degraded',
      authorizing: 'Authorizing',
      connecting: 'Connecting',
      reconnecting: 'Reconnecting',
      stale: 'Stale',
      disconnecting: 'Disconnecting',
      error: 'Error',
      disconnected: 'Disconnected'
    }
  }
};

/* ============================================================================
 * Realistic EasyTier v2.7.2 Preloaded State & Domain Datasets
 * ============================================================================ */
window.ET_INITIAL_NETWORKS = [
  {
    id: 'net-prod-hq',
    name: 'prod-mesh-hq',
    labelZh: '工作区核心组网',
    labelEn: 'Workspace Core Mesh',
    secret: 'et_sk_9f4a8c2e71b04d39',
    secureMode: true,
    useTempCredential: false,
    tempCredential: '',
    dhcp: true,
    ipv4: '10.126.126.14',
    prefix: 24,
    ipv6: 'fd00:e457:126::14',
    ipv6Prefix: 64,
    enableIpv6: true,
    dhcpv6: true,
    hostname: 'macbook-m4-pro',
    devName: 'et0',
    mtu: 1360,
    status: 'connected', // connected | authorizing | connecting | reconnecting | stale | error | disconnected
    uptimeSec: 16095,
    udpNat: 'PortRestricted',
    tcpNat: 'OpenInternet',
    stunMs: 24,
    publicIp: '114.242.19.88:41902',
    peerCount: 6,
    p2pCount: 3,
    relayCount: 2,
    rxMbps: 4.82,
    txMbps: 1.36,
    rxSeries: [2.1, 2.8, 3.4, 2.9, 4.1, 5.2, 4.6, 3.9, 4.8, 6.1, 5.4, 4.7, 3.8, 4.5, 5.9, 6.4, 5.1, 4.6, 4.9, 4.82],
    txSeries: [0.6, 0.9, 1.1, 0.8, 1.4, 1.9, 1.5, 1.2, 1.6, 2.1, 1.8, 1.4, 1.1, 1.3, 1.7, 2.0, 1.5, 1.2, 1.4, 1.36],
    peers: [
      { url: 'tcp://public.easytier.cn:11010', pubkey: '' },
      { url: 'wss://relay.acme.io:11012/et', pubkey: 'pk_ed25519_a9c18f02' },
      { url: 'udp://198.51.100.9:11010', pubkey: '' }
    ],
    listeners: ['tcp://0.0.0.0:11010', 'udp://0.0.0.0:11010', 'wg://0.0.0.0:11011'],
    mappedListeners: ['udp://203.0.113.42:11010'],
    proxyCidrs: [
      { real: '192.168.10.0/24', mapped: '10.20.10.0/24' },
      { real: '192.168.50.0/24', mapped: '' }
    ],
    manualRoutesEnabled: false,
    manualRoutes: ['10.20.0.0/16'],
    exitNodeEnabled: false,
    exitNodes: ['10.126.126.2'],
    magicDns: true,
    dnsDomain: 'et.net',
    customDns: '100.100.100.101',
    vpnPortalEnabled: true,
    vpnPortalListen: '0.0.0.0:22022',
    vpnPortalCidr: '10.14.14.0/24',
    socks5Enabled: false,
    socks5Port: 1080,
    // Positive-framed switches (ZERO double negatives!)
    enableEncryption: true,
    encryptionAlgo: 'aes-256-gcm',
    compressAlgo: 'zstd',
    latencyFirst: false,
    enableP2p: true,
    udpHolePunch: true,
    tcpHolePunch: true,
    symHolePunch: true,
    enableKcpProxy: true,
    enableQuicProxy: false,
    enableUdpFec: false,
    enableRelayData: true,
    preferPeerRelay: false,
    relayWhitelistEnabled: false,
    relayWhitelist: '*',
    enableTun: true,
    multiThread: true,
    bindDevice: true,
    recvBpsLimit: '',
    socketMark: '',
    stunServers: 'stun.easytier.cn:3478',
    readOnlyEnv: false,
    portForwards: [
      { proto: 'tcp', bind: '127.0.0.1:5432', dst: '10.126.126.20:5432', comment: 'Postgres Staging' },
      { proto: 'tcp', bind: '127.0.0.1:8080', dst: '10.126.126.2:8080', comment: 'Office CI Runner' }
    ],
    aclEnabled: true,
    aclDefaultInbound: 'allow',
    aclRules: [
      { id: 'r1', chain: 'Inbound', priority: 100, action: 'Allow', proto: 'TCP', src: 'group:office', dst: '10.126.126.20:5432', hits: 14820, bytes: '192.4 MB' },
      { id: 'r2', chain: 'Inbound', priority: 120, action: 'Allow', proto: 'UDP/ICMP', src: 'any', dst: '100.100.100.101:53', hits: 2310, bytes: '1.8 MB' },
      { id: 'r3', chain: 'Inbound', priority: 200, action: 'Drop', proto: 'Any', src: 'group:guest', dst: '10.126.126.20/32', hits: 47, bytes: '14.2 KB' }
    ]
  },
  {
    id: 'net-home-lab',
    name: 'home-lab-nas',
    labelZh: '家庭 NAS 与路由',
    labelEn: 'Home Lab & NAS',
    secret: 'home_nas_mesh_2026_x7',
    secureMode: true,
    useTempCredential: false,
    tempCredential: '',
    dhcp: false,
    ipv4: '10.144.0.8',
    prefix: 24,
    ipv6: 'fd00:e457:144::8',
    ipv6Prefix: 64,
    enableIpv6: true,
    dhcpv6: false,
    hostname: 'macbook-m4-pro',
    devName: 'et1',
    mtu: 1360,
    status: 'connected',
    uptimeSec: 7420,
    udpNat: 'FullCone',
    tcpNat: 'FullCone',
    stunMs: 16,
    publicIp: '114.242.19.88:52140',
    peerCount: 3,
    p2pCount: 3,
    relayCount: 0,
    rxMbps: 1.94,
    txMbps: 0.48,
    rxSeries: [0.8, 1.1, 1.4, 1.2, 1.9, 2.3, 1.7, 1.6, 2.1, 1.8, 1.5, 1.9, 2.4, 2.0, 1.7, 1.8, 2.2, 1.9, 2.0, 1.94],
    txSeries: [0.2, 0.3, 0.4, 0.3, 0.5, 0.6, 0.4, 0.5, 0.6, 0.4, 0.4, 0.5, 0.7, 0.5, 0.4, 0.4, 0.5, 0.4, 0.5, 0.48],
    peers: [{ url: 'udp://home.southorange.dev:11010', pubkey: '' }],
    listeners: ['udp://0.0.0.0:11020'],
    mappedListeners: [],
    proxyCidrs: [{ real: '192.168.1.0/24', mapped: '' }],
    manualRoutesEnabled: false,
    manualRoutes: [],
    exitNodeEnabled: true,
    exitNodes: ['10.144.0.1'],
    magicDns: true,
    dnsDomain: 'home.et',
    customDns: '100.100.100.101',
    vpnPortalEnabled: false,
    vpnPortalListen: '0.0.0.0:22023',
    vpnPortalCidr: '10.14.15.0/24',
    socks5Enabled: true,
    socks5Port: 1080,
    enableEncryption: true,
    encryptionAlgo: 'chacha20',
    compressAlgo: 'zstd',
    latencyFirst: false,
    enableP2p: true,
    udpHolePunch: true,
    tcpHolePunch: true,
    symHolePunch: false,
    enableKcpProxy: false,
    enableQuicProxy: true,
    enableUdpFec: false,
    enableRelayData: true,
    preferPeerRelay: false,
    relayWhitelistEnabled: false,
    relayWhitelist: '*',
    enableTun: true,
    multiThread: true,
    bindDevice: true,
    recvBpsLimit: '',
    socketMark: '',
    stunServers: 'stun.easytier.cn:3478',
    readOnlyEnv: false,
    portForwards: [],
    aclEnabled: false,
    aclDefaultInbound: 'allow',
    aclRules: []
  },
  {
    id: 'net-gaming-edge',
    name: 'cn-edge-gaming',
    labelZh: '低延迟游戏加速',
    labelEn: 'Low-Latency Edge Mesh',
    secret: 'edge_fast_kcp_8812',
    secureMode: false,
    useTempCredential: false,
    tempCredential: '',
    dhcp: true,
    ipv4: '10.200.1.5',
    prefix: 24,
    ipv6: '',
    ipv6Prefix: 64,
    enableIpv6: false,
    dhcpv6: false,
    hostname: 'macbook-m4-pro',
    devName: '',
    mtu: 1380,
    status: 'disconnected',
    uptimeSec: 0,
    udpNat: 'PortRestricted',
    tcpNat: 'Unknown',
    stunMs: 0,
    publicIp: '—',
    peerCount: 4,
    p2pCount: 0,
    relayCount: 0,
    rxMbps: 0,
    txMbps: 0,
    rxSeries: [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
    txSeries: [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
    peers: [
      { url: 'quic://hk-game.easytier.cn:11012', pubkey: '' },
      { url: 'udp://jp-edge.easytier.cn:11010', pubkey: '' }
    ],
    listeners: ['udp://0.0.0.0:11010'],
    mappedListeners: [],
    proxyCidrs: [],
    manualRoutesEnabled: false,
    manualRoutes: [],
    exitNodeEnabled: false,
    exitNodes: [],
    magicDns: false,
    dnsDomain: 'et.net',
    customDns: '',
    vpnPortalEnabled: false,
    vpnPortalListen: '0.0.0.0:22024',
    vpnPortalCidr: '10.14.16.0/24',
    socks5Enabled: false,
    socks5Port: 1080,
    enableEncryption: true,
    encryptionAlgo: 'aes-gcm',
    compressAlgo: 'none',
    latencyFirst: true,
    enableP2p: true,
    udpHolePunch: true,
    tcpHolePunch: true,
    symHolePunch: true,
    enableKcpProxy: true,
    enableQuicProxy: true,
    enableUdpFec: true,
    enableRelayData: true,
    preferPeerRelay: true,
    relayWhitelistEnabled: false,
    relayWhitelist: '*',
    enableTun: true,
    multiThread: true,
    bindDevice: true,
    recvBpsLimit: '',
    socketMark: '',
    stunServers: 'stun.easytier.cn:3478',
    readOnlyEnv: false,
    portForwards: [],
    aclEnabled: false,
    aclDefaultInbound: 'allow',
    aclRules: []
  },
  {
    id: 'net-corp-ro',
    name: 'corp-staging-ro',
    labelZh: '公司预发环境 (${ENV})',
    labelEn: 'Corp Staging (${ENV})',
    secret: '${ET_CORP_STAGING_SECRET}',
    secureMode: true,
    useTempCredential: false,
    tempCredential: '',
    dhcp: true,
    ipv4: '10.88.10.22',
    prefix: 24,
    ipv6: 'fd00:corp::22',
    ipv6Prefix: 64,
    enableIpv6: true,
    dhcpv6: true,
    hostname: 'macbook-m4-pro',
    devName: '',
    mtu: 1360,
    status: 'disconnected',
    uptimeSec: 0,
    udpNat: 'Unknown',
    tcpNat: 'Unknown',
    stunMs: 0,
    publicIp: '—',
    peerCount: 12,
    p2pCount: 0,
    relayCount: 0,
    rxMbps: 0,
    txMbps: 0,
    rxSeries: [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
    txSeries: [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
    peers: [{ url: 'wss://gateway.corp.internal:11012/mesh', pubkey: 'pk_ed25519_corp_root' }],
    listeners: [],
    mappedListeners: [],
    proxyCidrs: [{ real: '172.24.0.0/16', mapped: '' }],
    manualRoutesEnabled: false,
    manualRoutes: [],
    exitNodeEnabled: false,
    exitNodes: [],
    magicDns: true,
    dnsDomain: 'staging.corp',
    customDns: '100.100.100.101',
    vpnPortalEnabled: false,
    vpnPortalListen: '0.0.0.0:22025',
    vpnPortalCidr: '10.14.17.0/24',
    socks5Enabled: false,
    socks5Port: 1080,
    enableEncryption: true,
    encryptionAlgo: 'aes-256-gcm',
    compressAlgo: 'zstd',
    latencyFirst: false,
    enableP2p: true,
    udpHolePunch: true,
    tcpHolePunch: true,
    symHolePunch: false,
    enableKcpProxy: false,
    enableQuicProxy: false,
    enableUdpFec: false,
    enableRelayData: false,
    preferPeerRelay: false,
    relayWhitelistEnabled: true,
    relayWhitelist: 'corp-*',
    enableTun: true,
    multiThread: true,
    bindDevice: true,
    recvBpsLimit: '',
    socketMark: '0x1a4',
    stunServers: 'stun.corp.internal:3478',
    readOnlyEnv: true,
    portForwards: [],
    aclEnabled: true,
    aclDefaultInbound: 'drop',
    aclRules: []
  }
];

window.ET_PEERS = [
  {
    id: 'p-local',
    peerId: '3849102411',
    hostname: 'macbook-m4-pro',
    ipv4: '10.126.126.14',
    ipv6: 'fd00:e457:126::14',
    cost: 0,
    pathType: 'local',
    protocol: 'TUN',
    latencyMs: 0,
    lossPct: 0.0,
    rxBytes: '1.92 GB',
    txBytes: '225.0 MB',
    nat: 'PortRestricted',
    version: 'v2.7.2',
    tags: ['Local'],
    authLevel: 'Noise XX Verified',
    nextHop: '—',
    altHop: '—',
    proxyCidrs: [],
    conns: [
      { dir: 'local', localAddr: 'et0 (MTU 1360)', remoteAddr: '10.126.126.14/24', proto: 'TUN', rtt: '0.0 ms', fec: '0 recovered' }
    ]
  },
  {
    id: 'p-bj-gw',
    peerId: '2019488102',
    hostname: 'bj-office-gw',
    ipv4: '10.126.126.2',
    ipv6: 'fd00:e457:126::2',
    cost: 1,
    pathType: 'p2p',
    protocol: 'WG',
    latencyMs: 11.4,
    lossPct: 0.0,
    rxBytes: '142.6 MB',
    txBytes: '18.4 MB',
    nat: 'FullCone',
    version: 'v2.7.2',
    tags: ['Subnet Proxy'],
    authLevel: 'Noise XX + Pubkey Pin',
    nextHop: 'Direct P2P',
    altHop: 'via hk-edge-01 (39.1 ms)',
    proxyCidrs: ['192.168.10.0/24 → 10.20.10.0/24'],
    conns: [
      { dir: 'outbound', localAddr: '192.168.31.14:51822', remoteAddr: '123.118.44.91:11011', proto: 'WG', rtt: '11.4 ms', fec: '0 recovered' },
      { dir: 'inbound', localAddr: '0.0.0.0:11010', remoteAddr: '123.118.44.91:53091', proto: 'TCP', rtt: '13.2 ms', fec: 'N/A' }
    ]
  },
  {
    id: 'p-hk-edge',
    peerId: '1092347781',
    hostname: 'hk-edge-01',
    ipv4: '10.126.126.1',
    ipv6: 'fd00:e457:126::1',
    cost: 1,
    pathType: 'p2p',
    protocol: 'QUIC',
    latencyMs: 34.2,
    lossPct: 0.1,
    rxBytes: '310.8 MB',
    txBytes: '64.2 MB',
    nat: 'OpenInternet',
    version: 'v2.7.2',
    tags: ['Server', 'Exit Node'],
    authLevel: 'Noise XX Verified',
    nextHop: 'Direct P2P',
    altHop: 'Direct (optimal)',
    proxyCidrs: ['0.0.0.0/0 (Exit Node)'],
    conns: [
      { dir: 'outbound', localAddr: '192.168.31.14:60214', remoteAddr: '203.0.113.42:11012', proto: 'QUIC', rtt: '34.2 ms', fec: '12 recovered' }
    ]
  },
  {
    id: 'p-mate70',
    peerId: '4109283741',
    hostname: 'mate70-pro-ohos',
    ipv4: '10.126.126.18',
    ipv6: 'fd00:e457:126::18',
    cost: 1,
    pathType: 'p2p',
    protocol: 'UDP',
    latencyMs: 18.6,
    lossPct: 0.0,
    rxBytes: '22.9 MB',
    txBytes: '5.1 MB',
    nat: 'Restricted',
    version: 'v2.7.2',
    tags: ['HarmonyOS'],
    authLevel: 'Noise XX Verified',
    nextHop: 'Direct P2P',
    altHop: 'via bj-office-gw (24.5 ms)',
    proxyCidrs: [],
    conns: [
      { dir: 'inbound', localAddr: '192.168.31.14:11010', remoteAddr: '223.104.88.17:44109', proto: 'UDP', rtt: '18.6 ms', fec: '0 recovered' }
    ]
  },
  {
    id: 'p-sz-nas',
    peerId: '3091827456',
    hostname: 'sz-nas-pve',
    ipv4: '10.126.126.20',
    ipv6: 'fd00:e457:126::20',
    cost: 2,
    pathType: 'relay',
    protocol: 'TCP',
    latencyMs: 49.8,
    lossPct: 0.4,
    rxBytes: '1.42 GB',
    txBytes: '128.0 MB',
    nat: 'Symmetric',
    version: 'v2.7.2',
    tags: ['Subnet Proxy'],
    authLevel: 'Noise XX Verified',
    nextHop: 'via hk-edge-01 (Relay 2)',
    altHop: 'via bj-office-gw (54.1 ms)',
    proxyCidrs: ['192.168.50.0/24'],
    conns: [
      { dir: 'relayed', localAddr: '10.126.126.14', remoteAddr: 'relay://hk-edge-01 → 10.126.126.20', proto: 'TCP/KCP', rtt: '49.8 ms', fec: '38 recovered' }
    ]
  },
  {
    id: 'p-win11',
    peerId: '2991045128',
    hostname: 'win11-workstation',
    ipv4: '10.126.126.31',
    ipv6: 'fd00:e457:126::31',
    cost: 2,
    pathType: 'relay',
    protocol: 'WSS',
    latencyMs: 62.3,
    lossPct: 1.2,
    rxBytes: '44.7 MB',
    txBytes: '9.3 MB',
    nat: 'SymEasyInc',
    version: 'v2.6.4',
    tags: [],
    authLevel: 'Legacy Shared Secret',
    nextHop: 'via bj-office-gw (Relay 2)',
    altHop: 'via hk-edge-01 (71.0 ms)',
    proxyCidrs: ['172.16.88.0/24'],
    conns: [
      { dir: 'relayed', localAddr: '10.126.126.14', remoteAddr: 'relay://bj-office-gw → 10.126.126.31', proto: 'WSS', rtt: '62.3 ms', fec: '104 recovered' }
    ]
  }
];

window.ET_SUBNET_ROUTES = [
  {
    id: 'rt-1',
    advertisedCidr: '192.168.10.0/24',
    mappedCidr: '10.20.10.0/24',
    viaPeer: 'bj-office-gw',
    viaIp: '10.126.126.2',
    kind: 'remapped',
    tunStatus: 'active',
    tunNoteZh: '已写入系统 TUN 路由表',
    tunNoteEn: 'Installed in OS TUN table',
    ohosNoteZh: '已下发至 VpnConfig.routes',
    ohosNoteEn: 'Bound in VpnConfig.routes'
  },
  {
    id: 'rt-2',
    advertisedCidr: '192.168.50.0/24',
    mappedCidr: null,
    viaPeer: 'sz-nas-pve',
    viaIp: '10.126.126.20',
    kind: 'subnet',
    tunStatus: 'active',
    tunNoteZh: '已写入系统 TUN 路由表',
    tunNoteEn: 'Installed in OS TUN table',
    ohosNoteZh: '已下发至 VpnConfig.routes',
    ohosNoteEn: 'Bound in VpnConfig.routes'
  },
  {
    id: 'rt-3',
    advertisedCidr: '0.0.0.0/0',
    mappedCidr: null,
    viaPeer: 'hk-edge-01',
    viaIp: '10.126.126.1',
    kind: 'exit',
    tunStatus: 'skipped',
    tunNoteZh: '已跳过 · 未启用全局出口节点',
    tunNoteEn: 'Skipped · Exit node disabled',
    ohosNoteZh: '已跳过 · 未开启 force_global',
    ohosNoteEn: 'Skipped · force_global off'
  },
  {
    id: 'rt-4',
    advertisedCidr: '172.16.88.0/24',
    mappedCidr: null,
    viaPeer: 'win11-workstation',
    viaIp: '10.126.126.31',
    kind: 'subnet',
    tunStatus: 'skipped',
    tunNoteZh: '已跳过 · 与本地网卡网段冲突',
    tunNoteEn: 'Skipped · Local subnet overlap',
    ohosNoteZh: '已跳过 · 本地路由保护排除',
    ohosNoteEn: 'Skipped · Local LAN protection'
  }
];

window.ET_PORTAL_CLIENTS = [
  {
    id: 'wg-1',
    name: 'iPhone-16-Pro',
    tunnelIp: '10.14.14.2/32',
    status: 'online',
    endpoint: '117.136.38.104:51820',
    lastHandshake: '18s ago',
    groups: ['office', 'mobile'],
    rx: '68.4 MB',
    tx: '12.1 MB',
    privKey: 'oK8f9vX2mQ1nR4pL7sT0wY3zA6cE9hJ2kM5uB8dF1gH='
  },
  {
    id: 'wg-2',
    name: 'iPad-Pro-M4',
    tunnelIp: '10.14.14.3/32',
    status: 'connecting',
    endpoint: '223.104.88.17:61402',
    lastHandshake: 'connecting…',
    groups: ['office'],
    rx: '4.2 MB',
    tx: '890 KB',
    privKey: 'pL9g0wY3nR2oS5qM8tU1xZ4aB7dF0iK3lN6vC9eG2hI='
  },
  {
    id: 'wg-3',
    name: 'Travel-Router-GL',
    tunnelIp: '10.14.14.4/32',
    status: 'offline',
    endpoint: '—',
    lastHandshake: '3h ago',
    groups: ['guest'],
    rx: '512.0 MB',
    tx: '94.6 MB',
    privKey: 'qM0h1xZ4oS3pT6rN9uV2yA5bC8eG1jL4mO7wD0fH3iJ='
  }
];

window.ET_CONNECTORS = [
  { url: 'tcp://public.easytier.cn:11010', state: 'connected', rtt: '22.4 ms', peer: 'public-sh-02', retries: 0 },
  { url: 'wss://relay.acme.io:11012/et', state: 'connected', rtt: '34.2 ms', peer: 'hk-edge-01', retries: 0 },
  { url: 'udp://198.51.100.9:11010', state: 'connecting', rtt: '—', peer: '—', retries: 2 }
];

window.ET_PUBLIC_NODES = [
  { name: 'EasyTier Official · Shanghai', url: 'tcp://public.easytier.cn:11010', region: 'CN-East', load: 28, relay: true, proto: 'TCP/UDP', version: 'v2.7.2' },
  { name: 'Community Edge · Hong Kong', url: 'wss://hk.public.easytier.top:11012/et', region: 'HK', load: 61, relay: true, proto: 'WSS/QUIC', version: 'v2.7.2' },
  { name: 'Community Fast · Tokyo', url: 'quic://jp.et-relay.org:11012', region: 'JP-East', load: 42, relay: false, proto: 'QUIC (Hole-Punch Only)', version: 'v2.7.2' },
  { name: 'Community EU · Frankfurt', url: 'tcp://eu-fra.easytier.net:11010', region: 'EU-Central', load: 84, relay: true, proto: 'TCP/WG', version: 'v2.7.1' }
];

window.ET_EVENTS = [
  {
    id: 'ev-1',
    time: '19:42:18',
    relZh: '12 秒前',
    relEn: '12s ago',
    type: 'PeerConnAdded',
    severity: 'success',
    titleZh: '与 bj-office-gw 建立直连 WG 通道',
    titleEn: 'Direct WG peer connection established with bj-office-gw',
    detailZh: '经由 UDP 打洞升级为 P2P 直连，往返延迟 11.4 ms',
    detailEn: 'Upgraded to direct P2P via UDP hole punching (11.4 ms RTT)',
    raw: { event: 'PeerConnAdded', peer_id: 2019488102, conn_id: 'c8f1a2', proto: 'wg', is_client: true, remote_addr: '123.118.44.91:11011', rtt_ms: 11.4 }
  },
  {
    id: 'ev-2',
    time: '19:41:55',
    relZh: '35 秒前',
    relEn: '35s ago',
    type: 'ProxyCidrsUpdated',
    severity: 'info',
    titleZh: '已同步 2 条子网代理路由至系统 TUN',
    titleEn: 'Synced 2 subnet proxy routes to OS TUN table',
    detailZh: '包含 CIDR 映射 192.168.10.0/24 → 10.20.10.0/24 (bj-office-gw)',
    detailEn: 'Includes CIDR remap 192.168.10.0/24 → 10.20.10.0/24 (bj-office-gw)',
    raw: { event: 'ProxyCidrsUpdated', added: ['10.20.10.0/24', '192.168.50.0/24'], skipped: ['0.0.0.0/0', '172.16.88.0/24'] }
  },
  {
    id: 'ev-3',
    time: '19:38:04',
    relZh: '4 分钟前',
    relEn: '4m ago',
    type: 'NetworkChangeWatchdog',
    severity: 'warn',
    titleZh: '检测到默认网络切换 (Wi-Fi → 5G)，已执行无感软重连',
    titleEn: 'Default network changed (Wi-Fi → 5G); TUN-preserving soft restart completed',
    detailZh: '保留原 TUN fd (et0)，500ms 防抖后路由签名未变化，零会话中断',
    detailEn: 'Preserved existing TUN fd (et0) after 500ms settle window with zero session drop',
    raw: { event: 'NetworkChangeWatchdog', prev_net_id: 102, next_net_id: 108, tun_preserved: true, settle_ms: 500 }
  },
  {
    id: 'ev-4',
    time: '19:35:10',
    relZh: '7 分钟前',
    relEn: '7m ago',
    type: 'ConnectError',
    severity: 'error',
    titleZh: '初始节点 udp://198.51.100.9:11010 握手超时',
    titleEn: 'Handshake timeout for udp://198.51.100.9:11010',
    detailZh: '将在 15 秒后指数退避重试（当前已有 2 个健康连接器）',
    detailEn: 'Retrying with exponential backoff in 15s (2 other healthy connectors active)',
    raw: { event: 'ConnectError', url: 'udp://198.51.100.9:11010', err: 'IoError(TimedOut)', attempt: 2 }
  },
  {
    id: 'ev-5',
    time: '15:14:03',
    relZh: '4 小时前',
    relEn: '4h ago',
    type: 'VpnPortalStarted',
    severity: 'success',
    titleZh: 'WireGuard VPN 入口已启动 (0.0.0.0:22022)',
    titleEn: 'WireGuard VPN Portal started on 0.0.0.0:22022',
    detailZh: '客户端子网 10.14.14.0/24，已加载 3 个预配置客户端',
    detailEn: 'Client subnet 10.14.14.0/24 with 3 configured clients',
    raw: { event: 'VpnPortalStarted', listen: '0.0.0.0:22022', subnet: '10.14.14.0/24', clients: 3 }
  },
  {
    id: 'ev-6',
    time: '15:14:01',
    relZh: '4 小时前',
    relEn: '4h ago',
    type: 'TunDeviceReady',
    severity: 'success',
    titleZh: '虚拟网卡 et0 就绪，已分配 10.126.126.14/24',
    titleEn: 'TUN device et0 ready with 10.126.126.14/24',
    detailZh: 'MTU 1360 · AES-256-GCM · Zstd 压缩 · Magic DNS 100.100.100.101',
    detailEn: 'MTU 1360 · AES-256-GCM · Zstd compression · Magic DNS 100.100.100.101',
    raw: { event: 'TunDeviceReady', dev_name: 'et0', ipv4: '10.126.126.14/24', ipv6: 'fd00:e457:126::14/64', mtu: 1360 }
  }
];

window.ET_LOGS = [
  { id: 1, ts: '19:42:18.402', level: 'INFO', src: 'Core', msg: 'peer_manager: direct wg conn added peer=bj-office-gw(2019488102) rtt=11.4ms cipher=aes-256-gcm' },
  { id: 2, ts: '19:42:16.118', level: 'DEBUG', src: 'Core', msg: 'hole_punch: udp punch succeeded for 123.118.44.91:11011 in 2 rounds (nat=FullCone)' },
  { id: 3, ts: '19:41:55.004', level: 'INFO', src: 'Extension', msg: 'tun_route_sync: applied 2 routes [10.20.10.0/24, 192.168.50.0/24], skipped 2 (exit/conflict)' },
  { id: 4, ts: '19:40:12.889', level: 'WARN', src: 'Core', msg: 'peer_conn: sz-nas-pve symmetric NAT detected, falling back to relay via hk-edge-01 (cost=2)' },
  { id: 5, ts: '19:38:04.512', level: 'WARN', src: 'Extension', msg: 'NetworkChangeWatchdog: netId 102->108 settled after 500ms; preserving vpn-tun fd=41' },
  { id: 6, ts: '19:35:10.091', level: 'ERROR', src: 'Core', msg: 'connector: dial udp://198.51.100.9:11010 failed: handshake timed out after 5000ms (retry #2)' },
  { id: 7, ts: '19:34:41.730', level: 'INFO', src: 'App', msg: 'live_view: updated throughput snapshot rx=4.82MB/s tx=1.36MB/s peers=6' },
  { id: 8, ts: '19:32:09.224', level: 'TRACE', src: 'Core', msg: 'kcp_proxy: flush window=128 srtt=49ms fec_recovered=38 peer=sz-nas-pve' },
  { id: 9, ts: '19:30:01.015', level: 'DEBUG', src: 'Core', msg: 'magic_dns: query A sz-nas-pve.et.net -> 10.126.126.20 (ttl=60s)' },
  { id: 10, ts: '19:28:44.611', level: 'INFO', src: 'Extension', msg: 'socket_protect: protected fd=58 for wss://relay.acme.io:11012/et (ack=true)' },
  { id: 11, ts: '19:25:19.302', level: 'WARN', src: 'Core', msg: 'peer_conn: win11-workstation running legacy v2.6.4 (loss=1.2%, consider upgrading to v2.7.2)' },
  { id: 12, ts: '19:21:03.918', level: 'TRACE', src: 'App', msg: 'rpc_heartbeat: snapshot age=142ms status=healthy instance=net-prod-hq' }
];

window.ET_HELP_COPY = {
  encryption: {
    zh: '加密节点间传输的所有数据流量。开启后可选择 AES-256-GCM、ChaCha20-Poly1305 或 AES-GCM；关闭仅建议在可信内网测速时使用。',
    en: 'Encrypts all data traffic between mesh peers. Choose AES-256-GCM, ChaCha20-Poly1305, or AES-GCM.'
  },
  compress: {
    zh: 'Zstd 在文本/数据库流量下压缩率高且 CPU 开销低；LZO 适合极低延迟嵌入式路由器；游戏或已加密视频流可选择关闭 (None)。',
    en: 'Zstd offers strong compression with low CPU cost; LZO favors low-power routers; choose None for pre-compressed media.'
  },
  latencyFirst: {
    zh: '优先选择延迟最低的路径，即使需要通过高速中继节点转发（多跳），而不仅追求直连 P2P。适合跨运营商弱网场景。',
    en: 'Routes packets via the lowest-RTT path even if relayed over a fast intermediate node instead of direct P2P.'
  },
  kcpProxy: {
    zh: '将组网内的 TCP 连接自动转换为 KCP（基于 UDP 的可靠传输），显著改善跨海或高丢包链路下的 SSH/SMB 吞吐。',
    en: 'Proxies internal TCP flows over KCP/UDP to boost throughput across high-loss or long-haul links.'
  },
  manualRoutes: {
    zh: '开启后将忽略所有节点自动通告的子网代理与 WireGuard 路由，仅安装下方手动指定的 CIDR 列表。',
    en: 'Overrides all auto-propagated subnet proxy and WireGuard routes with the explicit CIDR list below.'
  },
  secureMode: {
    zh: '基于 Noise 协议的认证握手，防止仅凭共享密钥的中间人伪造。建议所有生产组网保持开启。',
    en: 'Noise-authenticated handshake preventing MITM spoofing beyond plain shared secrets. Recommended for production.'
  },
  udpFec: {
    zh: '前向纠错 (Forward Error Correction) 会在 UDP/KCP 通道中增加冗余校验包，减少 1%~5% 丢包时的卡顿，但略增带宽开销。',
    en: 'Adds redundancy packets over UDP/KCP to recover from 1–5% packet loss without waiting for retransmissions.'
  },
  ipv6: {
    zh: '允许同时使用 IPv6 物理链路打洞并分配虚拟 IPv6 地址（fd00::/64），双栈环境下显著提升 P2P 直连率。',
    en: 'Enables IPv6 underlay hole-punching and virtual IPv6 addressing (fd00::/64), boosting P2P success.'
  }
};

/* ============================================================================
 * Privacy Vault Masking Helper
 * ============================================================================ */
window.etMaskIp = function (val, privacyOn) {
  if (!privacyOn || !val || val === '—') return val || '—';
  // IPv4 with optional /prefix or :port
  if (/^\d+\.\d+\.\d+\.\d+/.test(val)) {
    return val.replace(/^(\d+)\.(\d+)\.(\d+)\.(\d+)/, '$1.•••.•••.$4');
  }
  // IPv6
  if (val.includes(':')) {
    const parts = val.split(':');
    return `${parts[0]}:••••::${parts[parts.length - 1]}`;
  }
  return '••••••••';
};

window.etMaskSecret = function (val, privacyOn) {
  if (!val) return '';
  if (privacyOn) return '••••••••••••••••';
  return val;
};

/* ============================================================================
 * Deterministic Crisp Inline SVG QR Code Generator (25×25 finder-authentic)
 * ============================================================================ */
window.etGenerateQrSvg = function (seedText, size = 164) {
  const N = 25;
  const grid = Array.from({ length: N }, () => Array(N).fill(0));
  const reserved = Array.from({ length: N }, () => Array(N).fill(false));

  function drawFinder(r0, c0) {
    for (let r = -1; r <= 7; r++) {
      for (let c = -1; c <= 7; c++) {
        const rr = r0 + r, cc = c0 + c;
        if (rr < 0 || rr >= N || cc < 0 || cc >= N) continue;
        reserved[rr][cc] = true;
        if (r === -1 || r === 7 || c === -1 || c === 7) {
          grid[rr][cc] = 0;
        } else if (r === 0 || r === 6 || c === 0 || c === 6 || (r >= 2 && r <= 4 && c >= 2 && c <= 4)) {
          grid[rr][cc] = 1;
        } else {
          grid[rr][cc] = 0;
        }
      }
    }
  }
  drawFinder(0, 0);
  drawFinder(0, N - 7);
  drawFinder(N - 7, 0);

  // Alignment pattern at (16, 16)
  for (let r = 16; r <= 20; r++) {
    for (let c = 16; c <= 20; c++) {
      reserved[r][c] = true;
      const dr = Math.abs(r - 18), dc = Math.abs(c - 18);
      grid[r][c] = (dr === 2 || dc === 2 || (dr === 0 && dc === 0)) ? 1 : 0;
    }
  }

  // Timing patterns
  for (let i = 8; i < N - 8; i++) {
    reserved[6][i] = true;
    reserved[i][6] = true;
    grid[6][i] = i % 2 === 0 ? 1 : 0;
    grid[i][6] = i % 2 === 0 ? 1 : 0;
  }

  // Hash seedText deterministically
  let h = 2166136261;
  for (let i = 0; i < seedText.length; i++) {
    h ^= seedText.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  function nextBit() {
    h ^= h << 13;
    h ^= h >>> 17;
    h ^= h << 5;
    return (h >>> 0) % 2;
  }

  for (let r = 0; r < N; r++) {
    for (let c = 0; c < N; c++) {
      if (!reserved[r][c]) {
        grid[r][c] = nextBit();
      }
    }
  }

  const quiet = 2;
  const total = N + quiet * 2;
  let rects = '';
  for (let r = 0; r < N; r++) {
    for (let c = 0; c < N; c++) {
      if (grid[r][c]) {
        rects += `<rect x="${c + quiet}" y="${r + quiet}" width="1.02" height="1.02" rx="0.16"/>`;
      }
    }
  }
  return `<svg class="et-qr-svg" width="${size}" height="${size}" viewBox="0 0 ${total} ${total}" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="QR Code"><rect width="${total}" height="${total}" rx="2" fill="#ffffff"/><g fill="#11141c">${rects}</g></svg>`;
};

/* ============================================================================
 * Live TOML Serializer + Syntax Highlighter (NSH 8-key syntax palette)
 * ============================================================================ */
window.etBuildToml = function (net, opts = {}) {
  const stripLocal = !!opts.stripLocal;
  const maskSecrets = !!opts.maskSecrets;
  const lines = [];
  lines.push(`# EasyTier v2.7.2 Network Configuration`);
  lines.push(`instance_name = "${net.name}"`);
  if (!stripLocal && net.hostname) {
    lines.push(`hostname = "${net.hostname}"`);
  }
  if (!stripLocal) {
    lines.push(`dhcp = ${net.dhcp}`);
    if (!net.dhcp && net.ipv4) {
      lines.push(`ipv4 = "${maskSecrets ? window.etMaskIp(net.ipv4, true) : net.ipv4}/${net.prefix || 24}"`);
    }
    if (net.enableIpv6 && !net.dhcpv6 && net.ipv6) {
      lines.push(`ipv6 = "${maskSecrets ? window.etMaskIp(net.ipv6, true) : net.ipv6}/${net.ipv6Prefix || 64}"`);
    }
  } else {
    lines.push(`dhcp = true # device-local hostname & static IP stripped`);
  }
  if (net.devName && !stripLocal) {
    lines.push(`dev_name = "${net.devName}"`);
  }
  if (net.listeners && net.listeners.length) {
    lines.push(`listeners = [${net.listeners.map(l => `"${l}"`).join(', ')}]`);
  }
  if (net.mappedListeners && net.mappedListeners.length) {
    lines.push(`mapped_listeners = [${net.mappedListeners.map(l => `"${l}"`).join(', ')}]`);
  }
  if (net.manualRoutesEnabled && net.manualRoutes.length) {
    lines.push(`routes = [${net.manualRoutes.map(r => `"${r}"`).join(', ')}]`);
  }
  if (net.exitNodeEnabled && net.exitNodes.length) {
    lines.push(`exit_nodes = [${net.exitNodes.map(e => `"${e}"`).join(', ')}]`);
  }

  lines.push('');
  lines.push(`[network_identity]`);
  lines.push(`network_name = "${net.name}"`);
  if (net.useTempCredential) {
    lines.push(`credential_secret = "${maskSecrets ? '••••••••••••••••' : (net.tempCredential || 'et_tmp_...')}"`);
  } else {
    lines.push(`network_secret = "${maskSecrets ? '••••••••••••••••' : net.secret}"`);
  }
  if (net.secureMode) {
    lines.push(`secure_mode = { enabled = true }`);
  }

  if (net.peers && net.peers.length) {
    net.peers.forEach(p => {
      lines.push('');
      lines.push(`[[peer]]`);
      lines.push(`uri = "${p.url}"`);
      if (p.pubkey) lines.push(`peer_public_key = "${p.pubkey}"`);
    });
  }

  if (net.proxyCidrs && net.proxyCidrs.length) {
    net.proxyCidrs.forEach(c => {
      lines.push('');
      lines.push(`[[proxy_network]]`);
      lines.push(`cidr = "${c.real}"`);
      if (c.mapped) lines.push(`mapped_cidr = "${c.mapped}"`);
    });
  }

  if (net.vpnPortalEnabled) {
    lines.push('');
    lines.push(`[vpn_portal_config]`);
    lines.push(`client_cidr = "${net.vpnPortalCidr || '10.14.14.0/24'}"`);
    lines.push(`wireguard_listen = "${net.vpnPortalListen || '0.0.0.0:22022'}"`);
  }

  if (net.portForwards && net.portForwards.length) {
    net.portForwards.forEach(pf => {
      lines.push('');
      lines.push(`[[port_forward]]`);
      lines.push(`proto = "${pf.proto}"`);
      lines.push(`bind_addr = "${pf.bind}"`);
      lines.push(`dst_addr = "${pf.dst}"`);
    });
  }

  if (net.magicDns) {
    lines.push('');
    lines.push(`[dns]`);
    lines.push(`domain = "${net.dnsDomain || 'et.net'}"`);
  }

  lines.push('');
  lines.push(`[flags]`);
  lines.push(`enable_encryption = ${net.enableEncryption}`);
  if (net.enableEncryption) lines.push(`encryption_algorithm = "${net.encryptionAlgo || 'aes-256-gcm'}"`);
  lines.push(`data_compress_algo = "${net.compressAlgo || 'none'}"`);
  lines.push(`enable_ipv6 = ${net.enableIpv6}`);
  lines.push(`accept_dns = ${net.magicDns}`);
  lines.push(`latency_first = ${net.latencyFirst}`);
  lines.push(`disable_p2p = ${!net.enableP2p}`);
  lines.push(`enable_kcp_proxy = ${net.enableKcpProxy}`);
  lines.push(`enable_quic_proxy = ${net.enableQuicProxy}`);
  lines.push(`enable_udp_fec = ${net.enableUdpFec}`);
  lines.push(`disable_relay_data = ${!net.enableRelayData}`);
  lines.push(`no_tun = ${!net.enableTun}`);
  lines.push(`mtu = ${Number(net.mtu) || 1360}`);
  lines.push(`multi_thread = ${net.multiThread}`);
  lines.push(`bind_device = ${net.bindDevice}`);
  if (net.socketMark) lines.push(`socket_mark = "${net.socketMark}"`);
  if (net.stunServers) lines.push(`stun_servers = ["${net.stunServers}"]`);

  return lines.join('\n');
};

window.etHighlightToml = function (tomlText) {
  function esc(s) {
    return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  }
  return tomlText.split('\n').map((line, idx) => {
    const num = `<span class="toml-ln">${String(idx + 1).padStart(2, ' ')}</span>`;
    const trimmed = line.trim();
    if (!trimmed) return `<div class="toml-row">${num}<span class="toml-code">&nbsp;</span></div>`;
    if (trimmed.startsWith('#')) {
      return `<div class="toml-row">${num}<span class="toml-code syn-comment">${esc(line)}</span></div>`;
    }
    if (trimmed.startsWith('[')) {
      return `<div class="toml-row">${num}<span class="toml-code syn-title">${esc(line)}</span></div>`;
    }
    const eq = line.indexOf('=');
    if (eq > 0) {
      const k = esc(line.slice(0, eq).trimEnd());
      let rest = line.slice(eq + 1);
      // Split inline comment outside quotes
      let commentPart = '';
      const hashIdx = rest.indexOf(' #');
      if (hashIdx > -1) {
        commentPart = `<span class="syn-comment">${esc(rest.slice(hashIdx))}</span>`;
        rest = rest.slice(0, hashIdx);
      }
      let valHtml = esc(rest)
        .replace(/"([^"]*)"/g, '<span class="syn-string">"$1"</span>')
        .replace(/\b(true|false)\b/g, '<span class="syn-keyword">$1</span>')
        .replace(/\b(\d+)\b/g, '<span class="syn-number">$1</span>');
      return `<div class="toml-row">${num}<span class="toml-code"><span class="syn-attr">${k}</span> <span class="syn-op">=</span>${valHtml}${commentPart}</span></div>`;
    }
    return `<div class="toml-row">${num}<span class="toml-code">${esc(line)}</span></div>`;
  }).join('');
};

window.etBuildShareUri = function (net, stripLocal, maskSecrets) {
  const params = new URLSearchParams();
  params.set('name', net.name);
  params.set('secret', maskSecrets ? '***' : net.secret);
  if (net.secureMode) params.set('secure', '1');
  if (net.peers[0]) params.set('peer', net.peers[0].url);
  params.set('algo', net.encryptionAlgo);
  if (!stripLocal && !net.dhcp) params.set('ipv4', `${net.ipv4}/${net.prefix}`);
  if (!stripLocal && net.hostname) params.set('host', net.hostname);
  return `easytier://join?${params.toString()}`;
};

window.etBuildCliCommand = function (net, stripLocal, maskSecrets) {
  const parts = ['easytier-core'];
  parts.push(`--network-name "${net.name}"`);
  parts.push(`--network-secret "${maskSecrets ? '••••••' : net.secret}"`);
  if (stripLocal || net.dhcp) parts.push('-d');
  else parts.push(`-i ${net.ipv4}/${net.prefix}`);
  if (!stripLocal && net.hostname) parts.push(`--hostname "${net.hostname}"`);
  (net.peers || []).forEach(p => parts.push(`-p ${p.url}`));
  if (net.enableEncryption) parts.push(`--encryption-algorithm ${net.encryptionAlgo}`);
  if (net.compressAlgo && net.compressAlgo !== 'none') parts.push(`--compression ${net.compressAlgo}`);
  if (net.enableKcpProxy) parts.push('--enable-kcp-proxy');
  if (net.magicDns) parts.push('--accept-dns true');
  return parts.join(' \\\n  ');
};

window.etBuildWgConf = function (client, net, privacyOn) {
  const endpointHost = privacyOn ? '203.•••.•••.42' : '203.0.113.42';
  const port = (net.vpnPortalListen || '0.0.0.0:22022').split(':').pop();
  const priv = privacyOn ? '••••••••••••••••••••••••••••••••••••••••••••' : client.privKey;
  return `[Interface]
# EasyTier VPN Portal Client: ${client.name}
PrivateKey = ${priv}
Address = ${client.tunnelIp}
DNS = ${net.customDns || '100.100.100.101'}
MTU = 1360

[Peer]
PublicKey = x8F2pL9mN4qR7sT0vW3yZ6aC9eG2iK5mP8rU1wX4zB0=
Endpoint = ${endpointHost}:${port}
AllowedIPs = 10.126.126.0/24, 10.20.10.0/24, 192.168.50.0/24
PersistentKeepalive = 25`;
};
