/* ============================================================================
 * EasyTier GUI (NSH 0.11.0) — V2 Modular Renderers
 * - 3-Device First-Launch Empty States (Desktop / Tablet Fold-Safe / Phone)
 * - Idle Configuration Ready Summary & Interactive Pre-Flight Probe
 * - Sub-View Empty States (ZERO orphaned table headers across all 3 devices)
 * - Authentic NSH Desktop 2-Pane Preferences (Settings)
 * - Authentic NSH Desktop 2-Pane Connection Config Editor (w/ opt-in TOML Split)
 * - Flush Integrated Toolbar + Full-Bleed Desktop Peers & Diagnostics
 * ============================================================================ */

(function () {
  'use strict';

  function qsItems(t) {
    return [
      { id: 'public', icon: 'globe', title: t('qsSharedTitle'), desc: t('qsSharedDesc') },
      { id: 'clipboard', icon: 'clipboard', title: t('qsImportTitle'), desc: t('qsImportDesc') },
      { id: 'more', icon: 'cloud', title: t('qsWebTitle'), desc: t('qsWebDesc') }
    ];
  }

  /* ==========================================================================
   * 1. First-Launch Empty States (0 Profiles — Desktop / Tablet / Phone)
   * ========================================================================== */
  function renderEmptyNetworksView(ctx) {
    const { state, t, esc, isFoldCreaseSplit } = ctx;
    const zh = state.lang === 'zh';
    const items = qsItems(t);

    if (isFoldCreaseSplit()) {
      return `
        <div class="crease-split-grid crease-empty-split">
          <div class="crease-left-col crease-empty-hero">
            <span class="et-empty-emblem is-aura">${window.etIcon('mesh', 24)}</span>
            <h2 class="et-empty-title">${esc(t('emptyNetTitle'))}</h2>
            <p class="et-empty-desc">${esc(t('emptyNetDesc'))}</p>
            <div class="et-empty-actions">
              <button type="button" class="btn btn-primary" data-act="create-blank-draft">
                ${window.etIcon('plus', 14)}<span>${esc(t('emptyNetCtaDesktop'))}</span>
              </button>
              <button type="button" class="btn" data-act="open-new-import-tab" data-tab="clipboard">
                ${window.etIcon('upload', 14)}<span>${esc(t('emptyImportBtn'))}</span>
              </button>
            </div>
          </div>
          <div class="crease-right-col crease-empty-cards">
            <div class="nsh-group-title" style="padding:0 2px;">${esc(t('quickStartTitle'))}</div>
            ${items.map(it => `
              <button type="button" class="et-qs-card et-qs-card-row" data-act="open-new-import-tab" data-tab="${it.id}">
                <span class="et-qs-icon">${window.etIcon(it.icon, 15)}</span>
                <span style="display:flex;flex-direction:column;gap:2px;flex:1;min-width:0;">
                  <span class="et-qs-title">${esc(it.title)}</span>
                  <span class="et-qs-desc">${esc(it.desc)}</span>
                </span>
                <span style="color:var(--text-faint);display:inline-flex;">${window.etIcon('chevronRight', 15)}</span>
              </button>
            `).join('')}
          </div>
        </div>
      `;
    }

    const hasClip = !!(state.clipboardText && state.clipboardText.trim());
    return `
      <div class="et-empty-stage">
        <section class="et-empty-canvas is-v3" aria-label="${esc(t('emptyNetTitle'))}">
          <span class="et-empty-emblem is-aura">${window.etIcon('mesh', 24)}</span>
          <h2 class="et-empty-title">${esc(t('emptyNetTitle'))}</h2>
          <p class="et-empty-desc">${esc(t('emptyNetDesc'))}</p>
          <div class="et-empty-actions">
            <button type="button" class="btn btn-primary btn-lg" data-act="create-blank-draft">
              ${window.etIcon('plus', 14)}<span>${esc(t('emptyNetCtaDesktop'))}</span>
            </button>
            <button type="button" class="btn btn-lg" data-act="open-new-import-tab" data-tab="clipboard">
              ${window.etIcon('upload', 14)}<span>${esc(t('emptyImportBtn'))}</span>
            </button>
          </div>

          <div class="et-qs-grouped">
            <div class="nsh-section-label" style="padding:0 4px 2px;">
              <span>${esc(t('quickStartTitle'))}</span>
            </div>
            <div class="et-qs-list-card">
              ${items.map(it => `
                <button type="button" class="et-qs-list-row" data-act="open-new-import-tab" data-tab="${it.id}">
                  <span style="display:flex;align-items:center;gap:12px;min-width:0;flex:1;">
                    <span class="et-qs-icon">${window.etIcon(it.icon, 15)}</span>
                    <span style="display:flex;flex-direction:column;gap:2px;min-width:0;flex:1;">
                      <span class="et-qs-title">${esc(it.title)}</span>
                      <span class="et-qs-desc">${esc(it.desc)}</span>
                    </span>
                  </span>
                  <span style="display:inline-flex;align-items:center;gap:8px;flex-shrink:0;">
                    ${it.id === 'clipboard' && hasClip ? `<span class="pill pill-connected" style="height:20px;font-size:10.5px;">${zh ? '剪贴板就绪' : 'Clipboard'}</span>` : ''}
                    <span style="color:var(--text-faint);display:inline-flex;">${window.etIcon('chevronRight', 15)}</span>
                  </span>
                </button>
              `).join('')}
            </div>
          </div>
        </section>
      </div>
    `;
  }

  function renderPhoneEmptyNetworks(ctx) {
    const { t, esc } = ctx;
    const items = qsItems(t);
    return `
      <div style="display:flex;flex-direction:column;gap:20px;">
        <section class="m-empty-hero" aria-label="${esc(t('emptyNetTitle'))}">
          <span class="et-empty-emblem">${window.etIcon('mesh', 28)}</span>
          <h2 class="et-empty-title">${esc(t('emptyNetTitle'))}</h2>
          <p class="et-empty-desc">${esc(t('emptyNetDesc'))}</p>
        </section>

        <button type="button" class="btn btn-primary m-empty-cta" data-act="open-new-import">
          ${window.etIcon('plus', 16)}<span>${esc(t('emptyNetCtaPhone'))}</span>
        </button>

        <section class="m-section">
          <div class="m-section-head"><span>${esc(t('quickStartTitle'))}</span></div>
          <div class="m-group">
            ${items.map(it => `
              <button type="button" class="m-row has-icon" data-act="open-new-import-tab" data-tab="${it.id}">
                <span class="m-row-left">
                  <span class="et-qs-icon">${window.etIcon(it.icon, 15)}</span>
                  <span class="m-row-text">
                    <span class="m-row-title">${esc(it.title)}</span>
                    <span class="m-row-sub">${esc(it.desc)}</span>
                  </span>
                </span>
                <span class="m-row-right">${window.etIcon('chevronRight', 15)}</span>
              </button>
            `).join('')}
          </div>
        </section>
      </div>
    `;
  }

  /* ==========================================================================
   * 1B. Expressive C-Side Desktop Connection Hero (NO 5-Col B2B KPI Grid!)
   * ========================================================================== */
  function renderDesktopHeroV3(ctx, net) {
    const { state, t, esc, maskIp, isNetRunning, isNetBusy, formatUptime, formatRate, renderMasterSwitchCluster, renderStatusBanner, renderThroughputSvg } = ctx;
    const zh = state.lang === 'zh';
    const isRunning = isNetRunning(net);
    const isBusy = isNetBusy(net);
    const displayV4 = isBusy ? 'waiting…' : `${maskIp(net.ipv4)}/${net.prefix}`;
    const displayV6 = net.enableIpv6 && net.ipv6 ? `${maskIp(net.ipv6)}/${net.ipv6Prefix}` : (zh ? '未启用' : 'Disabled');
    const peakRx = Math.max(...(net.rxSeries || [0]));
    const activeRoutesCnt = (state.subnetRoutes || []).filter(r => r.tunStatus === 'active').length;

    return `
      <section class="et-card hero-card ${isRunning ? 'is-connected' : ''}" aria-label="Active Network Overview">
        <div class="cside-hero-head">
          <div class="hero-identity">
            <div class="hero-name-row">
              <span class="cside-hero-title">${esc(net.name)}</span>
              ${net.readOnlyEnv ? `<span class="pill pill-outline mono" style="height:18px;font-size:10px;">${window.etIcon('lock', 10)} RO</span>` : ''}
            </div>
            <div class="cside-hero-meta">
              <span>${esc(zh ? net.labelZh : net.labelEn)}</span>
              <span>·</span>
              <span class="mono tnum" data-live="uptime">${isRunning ? formatUptime(net.uptimeSec) : (zh ? '未运行' : 'Idle')}</span>
            </div>
          </div>

          <div class="hero-header-controls">
            ${renderMasterSwitchCluster(net, true)}
            <span class="hero-ctrl-divider" aria-hidden="true"></span>
            <button type="button" class="btn btn-sm" data-act="open-editor" data-id="${net.id}">${window.etIcon('edit', 12)}<span>${zh ? '编辑' : 'Edit'}</span></button>
            <button type="button" class="btn btn-sm btn-ghost btn-icon ${state.heroMenuOpen ? 'selected' : ''}" id="hero-more-btn" data-act="toggle-hero-menu" aria-haspopup="menu" aria-expanded="${state.heroMenuOpen ? 'true' : 'false'}" aria-label="${zh ? '更多网络操作' : 'More network actions'}" title="${zh ? '更多操作' : 'More'}">
              ${window.etIcon('more', 15)}
            </button>
          </div>
        </div>

        ${renderStatusBanner(net) ? `<div class="hero-banner-slot">${renderStatusBanner(net)}</div>` : ''}

        <!-- Airy C-Side Telemetry Bar: Tap-to-Copy IP Pill + Inline Rates + Contextual Links -->
        <div class="cside-hero-telemetry">
          <div class="cside-telemetry-left">
            <button type="button" class="cside-ip-pill mono" data-act="copy" data-val="${esc(net.ipv4)}" data-label="Virtual IPv4" title="${zh ? '点击复制虚拟 IPv4' : 'Click to copy Virtual IPv4'}">
              <span>${esc(displayV4)}</span>
              ${window.etIcon('copy', 13)}
            </button>

            <div class="cside-rate-inline mono tnum">
              <span class="cside-rate-item" title="${t('rxLabel')}">
                <span class="chart-swatch" style="background:var(--traffic-rx)"></span>
                <span>↓</span>
                <span data-live="rx">${isRunning ? formatRate(net.rxMbps) : '0.00 MB/s'}</span>
              </span>
              <span class="cside-rate-item" title="${t('txLabel')}">
                <span class="chart-swatch" style="background:var(--traffic-tx)"></span>
                <span>↑</span>
                <span data-live="tx">${isRunning ? formatRate(net.txMbps) : '0.00 MB/s'}</span>
              </span>
            </div>
          </div>

          <div class="cside-quick-links">
            <button type="button" class="cside-link-btn" data-act="goto" data-view="peers" data-sub="peers">
              <span>${isRunning ? `${net.peerCount} ${zh ? '个节点' : 'peers'}` : `0 ${zh ? '节点' : 'peers'}`}</span>
              ${window.etIcon('chevronRight', 13)}
            </button>
            <button type="button" class="cside-link-btn" data-act="goto" data-view="peers" data-sub="routes">
              <span>${isRunning ? `${activeRoutesCnt} ${zh ? '条路由' : 'routes'}` : `0 ${zh ? '路由' : 'routes'}`}</span>
              ${window.etIcon('chevronRight', 13)}
            </button>
          </div>
        </div>

        <!-- Sleek Frameless Live Wave Chart -->
        <div class="hero-chart-band">
          <div class="chart-head">
            <span style="font-size:11.5px;font-weight:500;color:var(--muted-foreground);">${t('throughput')}</span>
            <span class="mono" style="font-size:11px;color:var(--text-faint);">${t('peakLabel')} ${formatRate(isRunning ? peakRx : 0)}</span>
          </div>
          ${renderThroughputSvg(net, false)}
        </div>

        <!-- Collapsed Progressive Disclosure: Connection Details -->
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

  /* ==========================================================================
   * 2. Idle Configuration Ready Summary & Pre-Flight Readiness Card
   * ========================================================================== */
  function buildReadyFields(ctx, net) {
    const { state, maskIp } = ctx;
    const zh = state.lang === 'zh';
    const ipVal = net.dhcp ? (zh ? 'DHCP 自动分配' : 'Auto (DHCP)') : `${maskIp(net.ipv4)}/${net.prefix}`;
    let peerVal = zh ? '独立模式 (0 节点)' : 'Standalone (0 peers)';
    if (net.peers && net.peers.length > 0) {
      const host = net.peers[0].url.replace(/^[a-z0-9]+:\/\//i, '').split('/')[0];
      peerVal = net.peers.length === 1
        ? host
        : (zh ? `${net.peers.length} 个 · ${host}` : `${net.peers.length} · ${host}`);
    }
    const cryptoVal = `${net.enableEncryption ? (net.encryptionAlgo || 'aes-256-gcm').toUpperCase() : (zh ? '不加密' : 'Plain')} · ${(net.compressAlgo || 'none').toUpperCase()}`;
    const routeParts = [net.latencyFirst ? (zh ? '延迟优先' : 'Latency-First') : (zh ? 'P2P 优先' : 'Direct P2P')];
    if (net.proxyCidrs && net.proxyCidrs.length) {
      routeParts.push(zh ? `${net.proxyCidrs.length} 子网` : `${net.proxyCidrs.length} subnets`);
    } else if (net.exitNodeEnabled) {
      routeParts.push(zh ? '出口节点' : 'Exit Node');
    }
    return [
      { k: zh ? '虚拟 IP' : 'Virtual IP', v: ipVal, mono: !net.dhcp },
      { k: zh ? '初始节点' : 'Bootstrap Peers', v: peerVal, mono: !!(net.peers && net.peers.length) },
      { k: zh ? '加密与压缩' : 'Cipher & Compress', v: cryptoVal, mono: true },
      { k: zh ? '路由策略' : 'Routing Policy', v: routeParts.join(' · '), mono: false }
    ];
  }

  function renderIdleHeroCard(ctx, net) {
    const { state, t, esc, renderMasterSwitchCluster, renderStatusBanner, isNetBusy } = ctx;
    const zh = state.lang === 'zh';
    const fields = buildReadyFields(ctx, net);
    const showEditBtn = state.device === 'desktop';
    const transitioning = isNetBusy(net);

    return `
      <section class="et-card hero-card" aria-label="Network Ready Overview">
        <div class="hero-header-bar">
          <div class="hero-identity">
            <div class="hero-name-row">
              <span class="hero-name">${esc(net.name)}</span>
              ${net.readOnlyEnv ? `<span class="pill pill-outline mono" style="height:18px;font-size:10px;">${window.etIcon('lock', 10)} RO</span>` : ''}
            </div>
            <div class="hero-subline">
              <span>${esc(zh ? net.labelZh : net.labelEn)}</span>
              <span>·</span>
              <span class="mono">${transitioning ? (zh ? '正在接入…' : 'Connecting…') : (zh ? '未运行' : 'Idle')}</span>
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

        <div class="hero-ready-strip ${transitioning ? 'is-transitioning' : ''}">
          ${fields.map(f => `
            <div class="hero-ready-cell">
              <span class="hero-metric-label">${esc(f.k)}</span>
              <span class="hero-ready-val ${f.mono ? 'mono' : ''}" title="${esc(f.v)}">${esc(f.v)}</span>
            </div>
          `).join('')}
        </div>

        <div class="hero-ready-hint">
          <span>${esc(t('idleReadyHint'))}</span>
          <span class="mono" style="font-size:11px;color:var(--text-faint);">
            ${[
              net.secureMode ? 'Noise Auth' : '',
              net.magicDns ? `Magic DNS (.${net.dnsDomain || 'et.net'})` : '',
              net.vpnPortalEnabled ? 'WG Portal' : ''
            ].filter(Boolean).slice(0, 2).join(' · ')}
          </span>
        </div>
      </section>
    `;
  }

  function renderIdlePreflightCard(ctx, net) {
    const { state, t, esc } = ctx;
    const zh = state.lang === 'zh';
    const testing = state.preflightStatus === 'testing' && state.preflightNetId === net.id;
    const results = state.preflightNetId === net.id ? (state.preflightResults || []) : [];

    return `
      <section class="et-card preflight-card" aria-label="${esc(t('idlePreflightTitle'))}">
        <div class="preflight-head">
          <div class="preflight-info">
            <span class="et-empty-emblem sm">${window.etIcon('wifi', 18)}</span>
            <div style="min-width:0;">
              <div style="font-size:14px;font-weight:600;color:var(--foreground);">${esc(t('idlePreflightTitle'))}</div>
              <div style="font-size:12.5px;color:var(--muted-foreground);margin-top:2px;">${esc(t('idlePreflightDesc'))}</div>
            </div>
          </div>
          <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
            <button type="button" class="btn btn-sm" data-act="run-preflight" data-id="${net.id}" ${testing ? 'disabled aria-busy="true"' : ''}>
              ${window.etIcon(testing ? 'refresh' : 'zap', 13, testing ? 'spin' : '')}
              <span>${testing ? esc(t('idleTestingPeers')) : esc(t('idleTestPeersBtn'))}</span>
            </button>
            <button type="button" class="btn btn-sm" data-act="open-editor" data-id="${net.id}">
              ${window.etIcon('edit', 13)}<span>${esc(t('editConfig'))}</span>
            </button>
          </div>
        </div>

        ${results.length > 0 ? `
          <div class="preflight-results">
            ${results.map(r => `
              <div class="preflight-row">
                <span class="mono" style="color:var(--foreground);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(r.url)}</span>
                <span style="display:inline-flex;align-items:center;gap:8px;flex-shrink:0;">
                  <span class="mono" style="color:var(--muted-foreground);">${esc(r.rtt)}</span>
                  <span class="pill ${r.ok ? 'pill-connected' : 'pill-warn'}" style="height:20px;font-size:10.5px;">
                    <span class="status-dot ${r.ok ? 'dot-connected' : 'dot-reconnecting'}"></span>
                    ${esc(r.ok ? (zh ? '可达' : 'Reachable') : (zh ? '超时' : 'Timeout'))}
                  </span>
                </span>
              </div>
            `).join('')}
          </div>
        ` : ''}
      </section>
    `;
  }

  function renderPhoneIdleHero(ctx, net) {
    const { state, t, esc, renderMasterSwitchCluster, renderStatusBanner, stateLabel, isNetBusy } = ctx;
    const zh = state.lang === 'zh';
    const fields = buildReadyFields(ctx, net);
    const busy = isNetBusy(net);
    const stateTxt = net.status === 'authorizing' ? (zh ? '授权中…' : 'Authorizing…')
      : net.status === 'connecting' ? (zh ? '连接中…' : 'Connecting…')
      : net.status === 'disconnecting' ? (zh ? '断开中…' : 'Disconnecting…')
      : stateLabel(net.status);

    return `
      <section class="m-hero-card" aria-label="Idle Network">
        <div class="m-hero-body">
          <div class="m-hero-head">
            <div class="m-hero-title-col">
              <div class="m-hero-name-row">
                <span class="m-hero-name">${esc(net.name)}</span>
                ${net.readOnlyEnv ? '<span class="pill pill-outline mono" style="height:17px;font-size:9.5px;">RO</span>' : ''}
              </div>
              <div class="m-hero-substate">
                ${busy ? window.etIcon('refresh', 11, 'spin') : `<span class="status-dot dot-${net.status}"></span>`}
                <span>${esc(stateTxt)}</span>
              </div>
            </div>
            ${renderMasterSwitchCluster(net, false)}
          </div>

          ${renderStatusBanner(net)}

          <div class="m-idle-grid">
            ${fields.map(f => `
              <div class="m-idle-item">
                <span class="m-idle-k">${esc(f.k)}</span>
                <span class="m-idle-v ${f.mono ? 'mono' : ''}">${esc(f.v)}</span>
              </div>
            `).join('')}
          </div>
          <div style="font-size:11.5px;color:var(--muted-foreground);">${esc(t('idleReadyHint'))}</div>
        </div>

        <div class="m-hero-footer-bar">
          <button type="button" class="m-hero-disclosure" data-act="phone-push" data-page="connDetail">
            <span style="font-weight:500;">${zh ? '连接详情 · 配置就绪' : 'Details · Ready'}</span>
            <span style="color:var(--text-faint);display:inline-flex;">${window.etIcon('chevronRight', 15)}</span>
          </button>
          <button type="button" class="m-hero-more-btn" data-act="open-phone-actions" aria-label="${zh ? '更多网络操作' : 'More network actions'}">
            ${window.etIcon('more', 17)}
          </button>
        </div>
      </section>
    `;
  }

  /* ==========================================================================
   * 3. Reusable Sub-View Empty Panel (ZERO Orphaned Table Headers!)
   * ========================================================================== */
  function renderEmptyPanel({ icon = 'network', muted = false, flush = false, title, desc, actionsHtml = '' }) {
    return `
      <div class="et-empty-panel ${flush ? 'flush' : ''}">
        <span class="et-empty-emblem sm ${muted ? 'muted' : ''}">${window.etIcon(icon, 19)}</span>
        <div class="et-empty-title">${title}</div>
        <div class="et-empty-desc">${desc}</div>
        ${actionsHtml ? `<div class="et-empty-actions">${actionsHtml}</div>` : ''}
      </div>
    `;
  }

  function renderLocalNodeBar(ctx, net, flush = false) {
    const { state, esc, maskIp } = ctx;
    const zh = state.lang === 'zh';
    return `
      <div class="et-local-node-bar ${flush ? 'flush' : ''}">
        <div style="display:flex;align-items:center;gap:8px;min-width:0;flex-wrap:wrap;">
          <span class="status-dot dot-connected"></span>
          <strong style="font-size:13px;">${esc(net.hostname || 'local')}</strong>
          <span class="pill pill-info" style="height:19px;font-size:10.5px;">${zh ? '本机' : 'Local'}</span>
          <span class="mono" style="font-size:12px;color:var(--muted-foreground);">${esc(maskIp(net.ipv4))}/${net.prefix}</span>
        </div>
        <span class="mono" style="font-size:11.5px;color:var(--text-faint);">TUN ${esc(net.devName || 'et0')} · MTU ${net.mtu}</span>
      </div>
    `;
  }

  /* ==========================================================================
   * 4. Flush Desktop Peers & Routes View (Zero Card-in-Card + All Empty States)
   * ========================================================================== */
  function renderDesktopPeersFlush(ctx) {
    const { state, t, esc, maskIp, getSelectedNet, isNetRunning } = ctx;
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

    let rightTool = '';
    if (state.peersSubtab === 'portal' && net && net.vpnPortalEnabled) {
      rightTool = `<button type="button" class="btn btn-sm" data-act="open-add-wg">${window.etIcon('plus', 13)}<span>${t('addClient')}</span></button>`;
    } else if (state.peersSubtab === 'connectors' && net) {
      rightTool = `<button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="acl">${window.etIcon('shield', 13)}<span>${zh ? '编辑策略' : 'Edit ACL'}</span></button>`;
    }

    const topBar = `
      <div class="nsh-flush-toolbar">
        <div class="et-tabs" role="tablist">
          ${subtabs.map(st => `
            <button type="button" role="tab" aria-selected="${state.peersSubtab === st.id}" class="et-tab ${state.peersSubtab === st.id ? 'active' : ''}" data-act="set-peers-subtab" data-val="${st.id}">${st.label}</button>
          `).join('')}
        </div>
        <div style="display:flex;align-items:center;gap:8px;">${rightTool}</div>
      </div>
    `;

    // No profile at all
    if (!net) {
      return `${topBar}<div class="nsh-flush-body">${renderEmptyPanel({
        icon: 'mesh',
        flush: true,
        title: esc(t('emptyNetTitle')),
        desc: esc(t('emptyNetDesc')),
        actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="create-blank-draft">${window.etIcon('plus', 13)}<span>${esc(t('emptyNetCtaDesktop'))}</span></button>`
      })}</div>`;
    }

    // Tab 1: Peers
    if (state.peersSubtab === 'peers') {
      if (!isRunning) {
        return `${topBar}<div class="nsh-flush-body">${renderEmptyPanel({
          icon: 'peers',
          muted: true,
          flush: true,
          title: esc(t('emptyPeersStoppedTitle')),
          desc: esc(t('emptyPeersStoppedDesc')),
          actionsHtml: `
            <button type="button" class="btn btn-primary btn-sm" data-act="start-net" data-id="${net.id}">${window.etIcon('play', 12)}<span>${zh ? `连接 ${esc(net.name)}` : `Connect ${esc(net.name)}`}</span></button>
            <button type="button" class="btn btn-sm" data-act="open-editor" data-id="${net.id}">${window.etIcon('edit', 12)}<span>${esc(t('editConfig'))}</span></button>
          `
        })}</div>`;
      }

      const remotePeers = state.peers.filter(p => p.pathType !== 'local');
      if (remotePeers.length === 0) {
        return `
          ${topBar}
          ${renderLocalNodeBar(ctx, net, true)}
          <div class="nsh-flush-body">
            ${renderEmptyPanel({
              icon: 'peers',
              flush: true,
              title: esc(t('emptyPeersNoneTitle')),
              desc: esc(t('emptyPeersNoneDesc')),
              actionsHtml: `
                <button type="button" class="btn btn-primary btn-sm" data-act="open-share" data-id="${net.id}">${window.etIcon('qr', 13)}<span>${esc(t('emptyShareQrBtn'))}</span></button>
                <button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="basic">${window.etIcon('edit', 13)}<span>${esc(t('emptyEditPeersBtn'))}</span></button>
              `
            })}
          </div>
        `;
      }

      const q = state.peerSearch.trim().toLowerCase();
      const list = state.peers.filter(p => {
        if (state.peerFilter === 'p2p' && p.pathType !== 'p2p') return false;
        if (state.peerFilter === 'relay' && p.pathType !== 'relay') return false;
        if (q && !(p.hostname.toLowerCase().includes(q) || p.ipv4.includes(q) || p.protocol.toLowerCase().includes(q))) return false;
        return true;
      });
      const p2pCnt = state.peers.filter(p => p.pathType === 'p2p').length;
      const relayCnt = state.peers.filter(p => p.pathType === 'relay').length;
      const pathPill = (p) => {
        if (p.pathType === 'local') return `<span class="pill pill-info">Local</span>`;
        if (p.pathType === 'p2p') return `<span class="pill pill-connected"><span class="status-dot dot-connected"></span>P2P</span>`;
        return `<span class="pill pill-relay"><span class="status-dot dot-reconnecting"></span>Relay(${p.cost})</span>`;
      };

      const filterBar = `
        <div class="nsh-flush-subtoolbar">
          <div class="search-box" style="max-width:300px;">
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

      if (list.length === 0) {
        return `${topBar}${filterBar}<div class="nsh-flush-body">${renderEmptyPanel({
          icon: 'search',
          muted: true,
          flush: true,
          title: esc(t('emptyNoMatchPeersTitle')),
          desc: esc(t('emptyNoMatchPeersDesc')),
          actionsHtml: `<button type="button" class="btn btn-sm" data-act="clear-peer-filters">${window.etIcon('close', 12)}<span>${esc(t('emptyClearFilters'))}</span></button>`
        })}</div>`;
      }

      return `
        ${topBar}
        ${filterBar}
        <div class="nsh-flush-table-wrap">
          <table class="et-table">
            <thead>
              <tr>
                <th>${zh ? '主机名' : 'Hostname'}</th>
                <th>${zh ? '虚拟 IP' : 'Virtual IP'}</th>
                <th>${zh ? '路径' : 'Path'}</th>
                <th>${zh ? '协议' : 'Proto'}</th>
                <th>${zh ? '延迟' : 'Latency'}</th>
                <th>${zh ? '下行 / 上行' : 'RX / TX'}</th>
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
                  <td class="mono" style="font-size:12px;color:var(--muted-foreground);">↓ ${p.rxBytes} · ↑ ${p.txBytes}</td>
                </tr>
              `).join('')}
            </tbody>
          </table>
        </div>
        <div class="nsh-flush-footer mono">
          <span>${list.length} / ${state.peers.length} ${zh ? '节点' : 'peers'} · ${p2pCnt} P2P · ${relayCnt} Relay</span>
          <span>${zh ? '点击任意节点行打开右侧详情面板' : 'Click any peer row to inspect'}</span>
        </div>
      `;
    }

    // Tab 2: Subnet Routes
    if (state.peersSubtab === 'routes') {
      if (!isRunning || routes.length === 0) {
        return `${topBar}<div class="nsh-flush-body">${renderEmptyPanel({
          icon: 'route',
          muted: !isRunning,
          flush: true,
          title: esc(t('emptyRoutesTitle')),
          desc: esc(t('emptyRoutesDesc')),
          actionsHtml: `
            <button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="routing">${window.etIcon('route', 13)}<span>${esc(t('emptyRoutesCta'))}</span></button>
            ${!isRunning ? `<button type="button" class="btn btn-primary btn-sm" data-act="start-net" data-id="${net.id}">${window.etIcon('play', 12)}<span>${zh ? `连接 ${esc(net.name)}` : `Connect ${esc(net.name)}`}</span></button>` : ''}
          `
        })}</div>`;
      }
      const isOhos = state.platform === 'harmonyos';
      const activeCnt = routes.filter(r => r.tunStatus === 'active').length;
      return `
        ${topBar}
        <div class="nsh-flush-subtoolbar">
          <span style="font-size:12px;color:var(--muted-foreground);">${esc(t('subnetRoutesDesc'))}</span>
          <span class="pill pill-connected mono">${activeCnt} Active · ${routes.length - activeCnt} Skipped</span>
        </div>
        <div class="nsh-flush-table-wrap">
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
              ${routes.map(r => `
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
      `;
    }

    // Tab 3: WireGuard VPN Portal
    if (state.peersSubtab === 'portal') {
      if (!net.vpnPortalEnabled) {
        return `${topBar}<div class="nsh-flush-body">${renderEmptyPanel({
          icon: 'key',
          muted: true,
          flush: true,
          title: esc(t('emptyPortalDisabledTitle')),
          desc: esc(t('emptyPortalDisabledDesc')),
          actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="open-editor-tab" data-tab="routing">${window.etIcon('sliders', 13)}<span>${esc(t('emptyPortalEnableCta'))}</span></button>`
        })}</div>`;
      }

      const listenSummary = `
        <div class="nsh-flush-subtoolbar">
          <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
            <span class="pill ${isRunning ? 'pill-connected' : 'pill-muted'}">${isRunning ? 'Running' : 'Standby'}</span>
            <span class="mono" style="font-size:12px;color:var(--muted-foreground);">Listen: ${esc(net.vpnPortalListen)} · Subnet: ${esc(net.vpnPortalCidr)}</span>
          </div>
          <span class="mono" style="font-size:11.5px;color:var(--text-faint);">${state.portalClients.length} / 64 ${zh ? '客户端' : 'clients'}</span>
        </div>
      `;

      if (state.portalClients.length === 0) {
        return `${topBar}${listenSummary}<div class="nsh-flush-body">${renderEmptyPanel({
          icon: 'qr',
          flush: true,
          title: esc(t('emptyPortalNoClientsTitle')),
          desc: esc(t('emptyPortalNoClientsDesc')),
          actionsHtml: `<button type="button" class="btn btn-primary btn-sm" data-act="open-add-wg">${window.etIcon('plus', 13)}<span>${esc(t('emptyPortalAddFirstCta'))}</span></button>`
        })}</div>`;
      }

      const selClient = state.portalClients.find(c => c.id === state.selectedWgClientId) || state.portalClients[0];
      const conf = window.etBuildWgConf(selClient, net, state.privacyVault);
      return `
        ${topBar}
        ${listenSummary}
        <div class="nsh-flush-body padded">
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

    // Tab 4: Connectors & ACL
    const aclRules = (net.aclEnabled && net.aclRules) ? net.aclRules : [];
    return `
      ${topBar}
      <div class="nsh-flush-body padded">
        ${isRunning && connectors.length > 0 ? `
          <div class="et-card">
            <div class="card-title-row">
              <span class="card-title">${window.etIcon('server', 14)} ${zh ? '初始节点连接器' : 'Initial Node Connectors'}</span>
              <span class="pill pill-connected mono">${connectors.filter(c => c.state === 'connected').length} / ${connectors.length} Connected</span>
            </div>
            <div class="kv-list">
              ${connectors.map(cn => `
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
        ` : `
          <div class="et-card">
            <div class="card-title-row">
              <span class="card-title">${window.etIcon('server', 14)} ${zh ? '初始节点连接器' : 'Initial Node Connectors'}</span>
              <span class="pill pill-muted">${zh ? '未连接' : 'Idle'}</span>
            </div>
            <div style="font-size:12.5px;color:var(--muted-foreground);">
              ${zh ? `已配置 ${net.peers.length} 个初始节点。连接网络后展示实时握手与重连状态。` : `${net.peers.length} bootstrap peer(s) configured. Connect to inspect live handshake state.`}
            </div>
          </div>
        `}

        ${aclRules.length > 0 ? `
          <div class="et-card">
            <div class="card-title-row">
              <span class="card-title">${window.etIcon('shieldCheck', 14)} ${zh ? 'ACL 规则命中统计' : 'ACL Rule Hit Counters'}</span>
              <span class="pill pill-info mono">${zh ? '默认' : 'Default'}: ${esc((net.aclDefaultInbound || 'allow').toUpperCase())}</span>
            </div>
            <div class="kv-list">
              ${aclRules.map(r => `
                <div class="kv-row" style="flex-wrap:wrap;">
                  <div style="display:flex;align-items:center;gap:7px;">
                    <span class="pill ${r.action === 'Allow' ? 'pill-connected' : 'pill-error'}">${r.action}</span>
                    <span class="mono" style="font-weight:600;">#${r.priority} ${esc(r.proto)}</span>
                    <span class="mono" style="color:var(--muted-foreground);">${esc(r.src)} → ${esc(r.dst)}</span>
                  </div>
                  <span class="mono" style="font-weight:600;">${(r.hits || 0).toLocaleString()} pkts · ${esc(r.bytes || '0 B')}</span>
                </div>
              `).join('')}
            </div>
          </div>
        ` : renderEmptyPanel({
          icon: 'shield',
          muted: true,
          title: esc(t('emptyAclTitle')),
          desc: esc(t('emptyAclDesc')),
          actionsHtml: `<button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="acl">${window.etIcon('shield', 13)}<span>${esc(t('emptyAclCta'))}</span></button>`
        })}
      </div>
    `;
  }

  /* ==========================================================================
   * 5. Flush Desktop Diagnostics & Logs (Zero Card-in-Card + All Empty States)
   * ========================================================================== */
  function renderDesktopDiagnosticsFlush(ctx) {
    const { state, t, esc, maskIp, getSelectedNet, isNetRunning } = ctx;
    const zh = state.lang === 'zh';
    const net = getSelectedNet();
    const isRunning = isNetRunning(net);

    const tabs = [
      { id: 'events', label: `${t('eventsTab')} (${state.events.length})` },
      { id: 'logs', label: `${t('logsTab')} (${state.logs.length})` },
      { id: 'tools', label: t('toolsTab') }
    ];

    const topBar = `
      <div class="nsh-flush-toolbar">
        <div class="et-tabs" role="tablist">
          ${tabs.map(tb => `
            <button type="button" role="tab" aria-selected="${state.diagSubtab === tb.id}" class="et-tab ${state.diagSubtab === tb.id ? 'active' : ''}" data-act="set-diag-subtab" data-val="${tb.id}">${tb.label}</button>
          `).join('')}
        </div>
        <div style="display:flex;align-items:center;gap:6px;">
          ${state.diagSubtab === 'logs' ? `
            <button type="button" class="btn btn-sm ${state.logsPaused ? 'selected' : ''}" data-act="toggle-log-pause" ${state.logs.length === 0 ? 'disabled' : ''}>
              ${window.etIcon(state.logsPaused ? 'play' : 'pause', 12)}<span>${state.logsPaused ? t('followLogs') : t('pauseLogs')}</span>
            </button>
          ` : ''}
          <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '已导出脱敏诊断包 easytier-diag.zip' : 'Exported diagnostic bundle easytier-diag.zip'}">
            ${window.etIcon('download', 12)}<span>${t('exportDiag')}</span>
          </button>
        </div>
      </div>
    `;

    // Tab 1: Events
    if (state.diagSubtab === 'events') {
      if (state.events.length === 0) {
        const cta = !net
          ? `<button type="button" class="btn btn-primary btn-sm" data-act="create-blank-draft">${window.etIcon('plus', 13)}<span>${esc(t('emptyNetCtaDesktop'))}</span></button>`
          : !isRunning
            ? `<button type="button" class="btn btn-primary btn-sm" data-act="start-net" data-id="${net.id}">${window.etIcon('play', 12)}<span>${zh ? `连接 ${esc(net.name)}` : `Connect ${esc(net.name)}`}</span></button>`
            : `<button type="button" class="btn btn-sm" data-act="set-diag-subtab" data-val="tools">${window.etIcon('zap', 12)}<span>${esc(t('emptyRunProbeCta'))}</span></button>`;
        return `${topBar}<div class="nsh-flush-body">${renderEmptyPanel({
          icon: 'diagnostics',
          muted: true,
          flush: true,
          title: esc(t('emptyEventsTitle')),
          desc: esc(t('emptyEventsDesc')),
          actionsHtml: cta
        })}</div>`;
      }

      return `
        ${topBar}
        <div class="nsh-flush-body padded">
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
          </div>
        </div>
      `;
    }

    // Tab 2: Live Logs
    if (state.diagSubtab === 'logs') {
      if (state.logs.length === 0) {
        return `${topBar}<div class="nsh-flush-body">${renderEmptyPanel({
          icon: 'terminal',
          muted: true,
          flush: true,
          title: esc(t('emptyLogsTitle')),
          desc: esc(t('emptyLogsDesc')),
          actionsHtml: `
            <button type="button" class="btn btn-sm" data-act="set-diag-subtab" data-val="tools">${window.etIcon('zap', 12)}<span>${esc(t('emptyRunProbeCta'))}</span></button>
            ${net && !isRunning ? `<button type="button" class="btn btn-primary btn-sm" data-act="start-net" data-id="${net.id}">${window.etIcon('play', 12)}<span>${zh ? `连接 ${esc(net.name)}` : `Connect ${esc(net.name)}`}</span></button>` : ''}
          `
        })}</div>`;
      }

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

      const filterBar = `
        <div class="nsh-flush-subtoolbar">
          <div style="display:flex;align-items:center;gap:8px;flex:1;min-width:220px;">
            <div class="search-box" style="max-width:260px;">
              ${window.etIcon('search', 13)}
              <input type="text" class="et-input" id="log-search-input" value="${esc(state.logSearch)}" placeholder="${t('searchLogs')}">
            </div>
            <select class="et-select" id="log-source-select" style="width:108px;font-size:12px;">
              ${['All', 'Core', 'Extension', 'App'].map(s => `<option value="${s}" ${state.logSource === s ? 'selected' : ''}>${s}</option>`).join('')}
            </select>
          </div>
          <div class="chip-row">
            ${levels.map(lv => `<button type="button" class="filter-chip mono ${state.logLevels[lv] ? 'active' : ''}" data-act="toggle-log-lvl" data-val="${lv}">${lv} (${state.logs.filter(l => l.level === lv).length})</button>`).join('')}
          </div>
        </div>
      `;

      if (filtered.length === 0) {
        return `${topBar}${filterBar}<div class="nsh-flush-body">${renderEmptyPanel({
          icon: 'search',
          muted: true,
          flush: true,
          title: esc(t('emptyLogsNoMatchTitle')),
          desc: esc(t('emptyLogsNoMatchDesc')),
          actionsHtml: `<button type="button" class="btn btn-sm" data-act="clear-log-filters">${window.etIcon('close', 12)}<span>${esc(t('emptyClearFilters'))}</span></button>`
        })}</div>`;
      }

      return `
        ${topBar}
        ${filterBar}
        <div class="nsh-flush-logs">
          ${filtered.map(l => `
            <div class="log-line">
              <span class="log-ts">${l.ts}</span>
              <span class="log-lvl lvl-${l.level}">${l.level}</span>
              <span class="log-src">${l.src}</span>
              <span class="log-msg">${highlightMsg(l.msg)}</span>
            </div>
          `).join('')}
        </div>
        <div class="nsh-flush-footer mono">
          <span>${filtered.length} / ${state.logs.length} ${zh ? '条日志' : 'entries'}</span>
          <span>${state.logsPaused ? (zh ? '已暂停跟随' : 'Paused') : (zh ? '实时跟随中' : 'Following live')}</span>
        </div>
      `;
    }

    // Tab 3: Network Tools
    return `
      ${topBar}
      <div class="nsh-flush-body padded">
        <div class="tools-grid">
          <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
            <div class="card-title">${window.etIcon('globe', 14)} Magic DNS ${zh ? '解析测试' : 'Lookup'}</div>
            <div style="display:flex;gap:6px;">
              <input class="et-input mono" id="dns-query-input" value="${esc(state.dnsQueryInput)}">
              <button type="button" class="btn btn-primary btn-sm" data-act="run-dns">${zh ? '解析' : 'Query'}</button>
            </div>
            <div class="et-card-inset mono" style="font-size:12px;">${state.toolResults.dns ? esc(state.privacyVault ? state.toolResults.dns.replace(/\d+\.\d+\.\d+\.\d+/g, m => maskIp(m)) : state.toolResults.dns) : (zh ? '点击解析查询组网内主机名' : 'Run a query against 100.100.100.101')}</div>
          </div>

          <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
            <div class="card-title">${window.etIcon('zap', 14)} ${zh ? '节点连通性探测' : 'Connectivity Probe'}</div>
            ${state.platform === 'harmonyos' ? `<div class="field-hint" style="color:var(--status-warn);">${zh ? 'HarmonyOS 沙箱限制 raw ICMP，已自动使用 TCP/HTTP 204 探测' : 'HarmonyOS sandbox uses TCP/HTTP 204 probes'}</div>` : ''}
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
            <div class="et-card-inset mono" style="font-size:12px;">${state.toolResults.stun ? esc(state.toolResults.stun) : `UDP: PortRestricted · TCP: OpenInternet · ${maskIp('114.242.19.88:41902')}`}</div>
          </div>

          <div class="et-card" style="display:flex;flex-direction:column;gap:9px;">
            <div class="card-title">${window.etIcon('fileCode', 14)} ${zh ? '生效配置快照' : 'Effective Runtime TOML'}</div>
            <div class="field-hint">${zh ? '查看当前网络正在使用的完整 TOML 配置' : 'Inspect the effective TOML configuration'}</div>
            <div>
              <button type="button" class="btn btn-sm" data-act="open-editor-tab" data-tab="toml" ${!net ? 'disabled' : ''}>${zh ? '查看生效 TOML' : 'Inspect TOML'}</button>
            </div>
          </div>
        </div>
      </div>
    `;
  }

  /* ==========================================================================
   * 6. Authentic NSH Desktop 2-Pane Preferences (Settings)
   *    Left 168px quiet category nav + Right max-w 660px Horizontal Grouped Rows
   * ========================================================================== */
  function renderDesktopSettingsV2(ctx) {
    const { state, t, esc, renderSwitch } = ctx;
    const zh = state.lang === 'zh';
    const isOhos = state.platform === 'harmonyos';
    const cur = state.settingsTab || 'general';

    const cats = [
      { id: 'general', icon: 'sliders', label: t('settingsGeneral') },
      { id: 'engine', icon: 'server', label: t('settingsEngine') },
      { id: 'privacy', icon: 'shield', label: t('settingsPrivacy') },
      { id: 'about', icon: 'info', label: t('settingsAbout') }
    ];

    let paneHtml = '';
    if (cur === 'general') {
      paneHtml = `
        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${esc(t('settingsAppearance'))}</span></div>
          <div class="nsh-group-card">
            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${esc(t('themeLabel'))}</span>
                <span class="nsh-hrow-sub">${zh ? '切换浅色或深色界面外观' : 'Switch between light and dark appearance'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <div class="et-tabs" role="radiogroup" aria-label="${esc(t('themeLabel'))}">
                  <button type="button" class="et-tab ${state.theme === 'light' ? 'active' : ''}" data-act="set-theme" data-val="light">${esc(t('light'))}</button>
                  <button type="button" class="et-tab ${state.theme === 'dark' ? 'active' : ''}" data-act="set-theme" data-val="dark">${esc(t('dark'))}</button>
                </div>
              </div>
            </div>

            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${esc(t('langLabel'))}</span>
                <span class="nsh-hrow-sub">${zh ? '界面显示语言，切换后立即生效' : 'Display language applied immediately'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <select class="et-select input-w-sel" id="settings-lang-select" aria-label="${esc(t('langLabel'))}">
                  <option value="zh" ${state.lang === 'zh' ? 'selected' : ''}>简体中文</option>
                  <option value="en" ${state.lang === 'en' ? 'selected' : ''}>English</option>
                </select>
              </div>
            </div>

            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${esc(t('densityLabel'))}</span>
                <span class="nsh-hrow-sub">${zh ? '调整表格行高与工作区留白密度' : 'Adjusts table row height and workspace spacing'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <div class="et-tabs" role="radiogroup" aria-label="${esc(t('densityLabel'))}">
                  ${['compact', 'standard', 'comfortable'].map(dn => `
                    <button type="button" class="et-tab ${state.density === dn ? 'active' : ''}" data-act="set-density" data-val="${dn}">
                      ${esc(dn === 'compact' ? t('densityCompact') : dn === 'standard' ? t('densityStandard') : t('densityComfortable'))}
                    </button>
                  `).join('')}
                </div>
              </div>
            </div>
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '窗口与系统行为' : 'Window & Startup'}</span></div>
          <div class="nsh-group-card">
            <div class="nsh-hrow interactive" data-row-act="toggle-setting" data-row-key="launchAtLogin">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '开机自动启动' : 'Launch at Login'}</span>
                <span class="nsh-hrow-sub">${zh ? '登录系统后自动在后台启动 EasyTier' : 'Start EasyTier automatically when signing in'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                ${renderSwitch({ checked: state.launchAtLogin, label: zh ? '开机自动启动' : 'Launch at Login', attrs: 'data-act="toggle-setting" data-key="launchAtLogin"' })}
              </div>
            </div>

            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '关闭主窗口时' : 'When Closing Window'}</span>
                <span class="nsh-hrow-sub">${zh ? '选择保持后台组网运行或退出应用' : 'Keep mesh tunnels alive in tray or quit app'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <select class="et-select input-w-sel" id="settings-close-select" aria-label="${zh ? '关闭主窗口时' : 'When Closing Window'}">
                  <option value="tray" ${state.closeToTray ? 'selected' : ''}>${zh ? '最小化到系统托盘' : 'Minimize to Tray'}</option>
                  <option value="quit" ${!state.closeToTray ? 'selected' : ''}>${zh ? '直接退出应用' : 'Quit Application'}</option>
                </select>
              </div>
            </div>

            <div class="nsh-hrow interactive" data-row-act="toggle-setting" data-row-key="hideDock">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '隐藏 Dock 图标（仅菜单栏驻留）' : 'Hide Dock Icon (Menu Bar Only)'}</span>
                <span class="nsh-hrow-sub">${zh ? '减少程序坞占用，通过系统托盘随时呼出' : 'Keep EasyTier accessible solely from the menu bar'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                ${renderSwitch({ checked: state.hideDock, label: zh ? '隐藏 Dock 图标' : 'Hide Dock Icon', attrs: 'data-act="toggle-setting" data-key="hideDock"' })}
              </div>
            </div>
          </div>
        </div>
      `;
    } else if (cur === 'engine') {
      if (isOhos) {
        paneHtml = `
          <div class="nsh-group-block">
            <div class="nsh-group-head">
              <span class="nsh-group-title">${zh ? 'HarmonyOS 隧道运行态' : 'HarmonyOS Tunnel Runtime'}</span>
              <span class="pill pill-connected mono">VpnExtensionAbility · API 23</span>
            </div>
            <div class="nsh-group-card">
              <div class="nsh-hrow interactive" data-row-act="toggle-setting" data-row-key="liveViewEnabled">
                <div class="nsh-hrow-label">
                  <span class="nsh-hrow-title">${zh ? '实况窗实时速率' : 'Live View Capsule'}</span>
                  <span class="nsh-hrow-sub">${zh ? '在顶部状态栏实况胶囊中展示实时吞吐率与快捷断开' : 'Show live RX/TX throughput and quick disconnect in status capsule'}</span>
                </div>
                <div class="nsh-hrow-ctrl">
                  ${renderSwitch({ checked: state.liveViewEnabled, label: zh ? '实况窗实时速率' : 'Live View Capsule', attrs: 'data-act="toggle-setting" data-key="liveViewEnabled"' })}
                </div>
              </div>

              <div class="nsh-hrow interactive" data-row-act="toggle-setting" data-row-key="autoReconnect">
                <div class="nsh-hrow-label">
                  <span class="nsh-hrow-title">${zh ? 'Wi-Fi ↔ 5G 无感软重连' : 'Seamless Roam Auto-Reconnect'}</span>
                  <span class="nsh-hrow-sub">${zh ? '切换物理网络时保留 TUN 描述符并自动平滑恢复' : 'Preserves TUN fd on network roam with smooth recovery'}</span>
                </div>
                <div class="nsh-hrow-ctrl">
                  ${renderSwitch({ checked: state.autoReconnect, label: zh ? '无感软重连' : 'Seamless Roam', attrs: 'data-act="toggle-setting" data-key="autoReconnect"' })}
                </div>
              </div>

              <div class="nsh-hrow">
                <div class="nsh-hrow-label">
                  <span class="nsh-hrow-title">${zh ? '应用分流策略' : 'App Split Tunneling'}</span>
                  <span class="nsh-hrow-sub">${zh ? '点击应用切换走组网 VPN 或直连绕过' : 'Click an app to toggle VPN routing vs direct bypass'}</span>
                </div>
                <div class="nsh-hrow-ctrl" style="flex-wrap:wrap;justify-content:flex-end;max-width:340px;">
                  ${state.splitTunnelApps.map(a => `
                    <button type="button" class="filter-chip ${a.mode === 'proxy' ? 'active' : ''}" data-act="toggle-split-app" data-id="${a.id}">
                      <span>${esc(zh ? a.nameZh : a.nameEn)}</span>
                      <span class="mono" style="font-size:10px;opacity:0.8;">${a.mode === 'proxy' ? 'VPN' : 'Bypass'}</span>
                    </button>
                  `).join('')}
                </div>
              </div>
            </div>
          </div>
        `;
      } else {
        paneHtml = `
          <div class="nsh-group-block">
            <div class="nsh-group-head">
              <span class="nsh-group-title">${zh ? '核心引擎与后台服务' : 'Core Engine & Background Service'}</span>
              <span class="pill pill-connected mono">${state.desktopEngineMode.toUpperCase()} · v2.7.2</span>
            </div>
            <div class="nsh-group-card">
              <div class="nsh-hrow">
                <div class="nsh-hrow-label">
                  <span class="nsh-hrow-title">${zh ? '运行模式' : 'Engine Mode'}</span>
                  <span class="nsh-hrow-sub">${zh ? '推荐 Service 系统服务模式，后台常驻且免重复提权确认' : 'Service mode runs persistently without repeated elevation prompts'}</span>
                </div>
                <div class="nsh-hrow-ctrl">
                  <div class="et-tabs" role="radiogroup" aria-label="${zh ? '运行模式' : 'Engine Mode'}">
                    ${['normal', 'service', 'remote'].map(m => `
                      <button type="button" class="et-tab ${state.desktopEngineMode === m ? 'active' : ''}" data-act="set-engine-mode" data-val="${m}">
                        ${m === 'normal' ? 'Normal' : m === 'service' ? 'Service' : 'Remote RPC'}
                      </button>
                    `).join('')}
                  </div>
                </div>
              </div>

              <div class="nsh-hrow">
                <div class="nsh-hrow-label">
                  <span class="nsh-hrow-title">${zh ? '系统守护服务状态' : 'Daemon Service Status'}</span>
                  <span class="nsh-hrow-sub mono">easytier-daemon · PID 4821</span>
                </div>
                <div class="nsh-hrow-ctrl">
                  <span class="pill pill-connected">${zh ? '运行中' : 'Running'}</span>
                  <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '已平滑重启后台守护服务' : 'Restarted background daemon'}">${zh ? '重启服务' : 'Restart'}</button>
                </div>
              </div>
            </div>
          </div>

          <div class="nsh-group-block">
            <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '集中托管与远程控制' : 'Config Server & Remote RPC'}</span></div>
            <div class="nsh-group-card">
              <div class="nsh-hrow">
                <div class="nsh-hrow-label">
                  <span class="nsh-hrow-title">${state.desktopEngineMode === 'remote' ? (zh ? 'Remote RPC 地址' : 'Remote RPC Address') : (zh ? 'Web 控制台配置服务器' : 'Config Server URL')}</span>
                  <span class="nsh-hrow-sub">${zh ? '用于拉取团队集中下发的网络配置' : 'Sync managed mesh profiles from a config server'}</span>
                </div>
                <div class="nsh-hrow-ctrl">
                  <input class="et-input mono input-w-url" value="${esc(state.desktopEngineMode === 'remote' ? state.remoteRpcAddr : state.configServerUrl)}" readonly>
                </div>
              </div>
            </div>
          </div>
        `;
      }
    } else if (cur === 'privacy') {
      paneHtml = `
        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '隐私防窥保护' : 'Privacy Masking'}</span></div>
          <div class="nsh-group-card">
            <div class="nsh-hrow interactive" data-row-act="toggle-privacy">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${esc(t('privacyVault'))} ${state.privacyVault ? `<span class="pill pill-warn" style="height:18px;font-size:10px;">ON</span>` : ''}</span>
                <span class="nsh-hrow-sub">${esc(t('privacyVaultDesc'))}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                ${renderSwitch({ checked: state.privacyVault, label: t('privacyVault'), attrs: 'data-act="toggle-privacy"' })}
              </div>
            </div>
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '配置备份与数据清理' : 'Backup & Local Data'}</span></div>
          <div class="nsh-group-card">
            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '导出全部网络配置' : 'Export All Network Profiles'}</span>
                <span class="nsh-hrow-sub">${zh ? `打包当前 ${state.networks.length} 个配置为加密备份档案` : `Archive all ${state.networks.length} profiles into a backup bundle`}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '已导出全部网络配置备份' : 'Exported profile backup'}" ${state.networks.length === 0 ? 'disabled' : ''}>
                  ${window.etIcon('download', 13)}<span>${zh ? '导出备份' : 'Export'}</span>
                </button>
              </div>
            </div>

            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '从备份文件恢复' : 'Restore from Backup'}</span>
                <span class="nsh-hrow-sub">${zh ? '支持导入 .toml 或 EasyTier 备份压缩包' : 'Import .toml or EasyTier archive bundles'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <button type="button" class="btn btn-sm" data-act="open-new-import-tab" data-tab="clipboard">
                  ${window.etIcon('upload', 13)}<span>${zh ? '导入备份' : 'Import'}</span>
                </button>
              </div>
            </div>

            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '清除运行日志缓存' : 'Clear Runtime Log Cache'}</span>
                <span class="nsh-hrow-sub">${zh ? '仅清理本地诊断日志，不影响网络配置' : 'Clears local diagnostic logs without touching profiles'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <button type="button" class="btn btn-sm btn-danger" data-act="clear-all-logs" ${state.logs.length === 0 ? 'disabled' : ''}>
                  ${zh ? '清除日志' : 'Clear Logs'}
                </button>
              </div>
            </div>
          </div>
        </div>
      `;
    } else {
      paneHtml = `
        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '版本与更新' : 'Version & Updates'}</span></div>
          <div class="nsh-group-card">
            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">EasyTier</span>
                <span class="nsh-hrow-sub mono">v2.7.2 · Build 08f0c3f8</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <button type="button" class="btn btn-sm" data-act="toast-msg" data-msg="${zh ? '当前已是最新版本 v2.7.2' : 'EasyTier v2.7.2 is up to date'}">
                  ${window.etIcon('refresh', 12)}<span>${zh ? '检查更新' : 'Check Updates'}</span>
                </button>
              </div>
            </div>

            <div class="nsh-hrow compact">
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? '核心引擎版本' : 'Core Engine'}</span></div>
              <div class="nsh-hrow-ctrl mono" style="font-size:12.5px;color:var(--muted-foreground);">easytier-core v2.7.2</div>
            </div>

            <div class="nsh-hrow compact">
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? '开源许可' : 'License'}</span></div>
              <div class="nsh-hrow-ctrl mono" style="font-size:12.5px;color:var(--muted-foreground);">LGPL-3.0 / Apache-2.0</div>
            </div>

            <div class="nsh-hrow compact">
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? '项目主页' : 'Website'}</span></div>
              <div class="nsh-hrow-ctrl">
                <button type="button" class="btn btn-xs btn-ghost" data-act="copy" data-val="https://easytier.cn" data-label="URL">
                  <span class="mono">easytier.cn</span>${window.etIcon('external', 11)}
                </button>
              </div>
            </div>
          </div>
        </div>
      `;
    }

    const activeCat = cats.find(c => c.id === cur) || cats[0];
    return `
      <div class="nsh-prefs-backdrop" data-act="close-prefs-scrim">
        <div class="nsh-prefs-window" role="dialog" aria-modal="true" aria-label="${esc(t('navSettings'))}">
          <aside class="nsh-prefs-sidebar">
            <div class="nsh-prefs-winbar">
              <div class="traffic-lights" style="padding:0 2px;">
                <button type="button" class="tl-close-btn" data-act="close-preferences" aria-label="${esc(t('close'))}" title="${esc(t('close'))}"></button>
                <span class="tl-dot tl-min" aria-hidden="true"></span>
                <span class="tl-dot tl-max" aria-hidden="true"></span>
              </div>
              <span style="font-size:13px;font-weight:600;color:var(--foreground);">${esc(t('navSettings'))}</span>
            </div>
            <nav style="display:flex;flex-direction:column;gap:2px;" aria-label="${esc(t('navSettings'))}">
              ${cats.map(c => `
                <button type="button" class="nsh-subnav-item ${cur === c.id ? 'active' : ''}" data-act="set-settings-tab" data-val="${c.id}">
                  ${window.etIcon(c.icon, 14)}
                  <span>${esc(c.label)}</span>
                </button>
              `).join('')}
            </nav>
          </aside>

          <div class="nsh-prefs-main">
            <div class="nsh-prefs-main-head">
              <span class="nsh-prefs-main-title">${esc(activeCat.label)}</span>
              <button type="button" class="btn btn-sm btn-ghost btn-icon" data-act="close-preferences" aria-label="${esc(t('close'))}">
                ${window.etIcon('close', 14)}
              </button>
            </div>
            <div class="nsh-prefs-main-scroll">
              <div class="nsh-prefs-inner">
                ${paneHtml}
              </div>
            </div>
          </div>
        </div>
      </div>
    `;
  }

  /* ==========================================================================
   * 7. Authentic NSH Desktop 2-Pane Connection Config Editor
   *    Sticky 44px Header + Left 164px 5-Section Nav + Max-W 680px Horizontal
   *    Grouped Rows + Content-Sized Inputs + 32px Inset Tables + Opt-In TOML Split
   * ========================================================================== */
  function renderEditorCheckboxRow(ctx, field, title, desc, checked, { helpKey = '', disabled = false } = {}) {
    const { esc, renderCheckbox, helpBtn } = ctx;
    return `
      <div class="nsh-hrow interactive" data-row-ed-bool="${field}" ${disabled ? 'aria-disabled="true"' : ''}>
        <div class="nsh-hrow-label">
          <span class="nsh-hrow-title">${esc(title)} ${helpKey ? helpBtn(helpKey) : ''}</span>
          ${desc ? `<span class="nsh-hrow-sub">${esc(desc)}</span>` : ''}
        </div>
        <div class="nsh-hrow-ctrl">
          ${renderCheckbox({ checked, disabled, label: title, attrs: `data-ed-bool="${field}"` })}
        </div>
      </div>
    `;
  }

  function renderDesktopEditorV2(ctx) {
    const { state, t, esc, maskIp, helpBtn } = ctx;
    const d = state.editorDraft;
    if (!d) return '';
    const zh = state.lang === 'zh';
    const ro = !!d.readOnlyEnv;
    const isRunning = !state.editorIsNew && ['connected', 'degraded', 'reconnecting', 'stale'].includes(d.status);
    const tomlText = window.etBuildToml(d, { maskSecrets: state.privacyVault });

    const navSections = [
      { id: 'basic', icon: 'network', label: t('editorBasic') },
      { id: 'routing', icon: 'route', label: t('editorRouting') },
      { id: 'transport', icon: 'lock', label: t('editorTransport') },
      { id: 'acl', icon: 'shield', label: t('editorAcl') },
      { id: 'toml', icon: 'fileCode', label: t('editorToml') }
    ];

    let bodyHtml = '';
    if (state.editorTab === 'basic') {
      bodyHtml = `
        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '网络身份与认证' : 'Network Identity & Authentication'}</span></div>
          <div class="nsh-group-card">
            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '网络名称' : 'Network Name'}</span>
                <span class="nsh-hrow-sub">${zh ? '同组网内所有设备需使用一致的网络名称' : 'Must match across all peers in the mesh'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <input class="et-input mono input-w-md" data-ed-field="name" value="${esc(d.name)}" ${ro ? 'disabled' : ''}>
              </div>
            </div>

            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '本机主机名' : 'Device Hostname'}</span>
                <span class="nsh-hrow-sub">${zh ? '留空将自动使用当前操作系统主机名' : 'Leave blank to use OS hostname'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <input class="et-input mono input-w-md" data-ed-field="hostname" value="${esc(d.hostname)}" placeholder="Auto" ${ro ? 'disabled' : ''}>
              </div>
            </div>

            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '认证方式' : 'Auth Method'}</span>
                <span class="nsh-hrow-sub">${zh ? '选择共享密钥或管理员签发的临时凭证' : 'Authenticate via shared secret or temporary credential'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <div class="et-tabs" role="radiogroup" aria-label="${zh ? '认证方式' : 'Auth Method'}">
                  <button type="button" class="et-tab ${!d.useTempCredential ? 'active' : ''}" data-act="set-ed-auth" data-val="secret" ${ro ? 'disabled' : ''}>${zh ? '共享密钥' : 'Shared Secret'}</button>
                  <button type="button" class="et-tab ${d.useTempCredential ? 'active' : ''}" data-act="set-ed-auth" data-val="temp" ${ro ? 'disabled' : ''}>${zh ? '临时凭证' : 'Temp Credential'}</button>
                </div>
              </div>
            </div>

            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${d.useTempCredential ? (zh ? '临时凭证密钥' : 'Temporary Credential') : (zh ? '共享密钥' : 'Network Secret')}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <input class="et-input mono input-w-url" type="${state.showSecretInEditor && !state.privacyVault ? 'text' : 'password'}" data-ed-field="${d.useTempCredential ? 'tempCredential' : 'secret'}" value="${esc(d.useTempCredential ? d.tempCredential : d.secret)}" ${ro ? 'disabled' : ''}>
                <button type="button" class="btn btn-sm btn-icon" data-act="toggle-ed-secret" title="${zh ? '显示或隐藏' : 'Toggle visibility'}">${window.etIcon(state.showSecretInEditor ? 'eyeOff' : 'eye', 13)}</button>
              </div>
            </div>

            ${renderEditorCheckboxRow(ctx, 'secureMode', zh ? 'Noise 安全握手模式' : 'Noise Secure Handshake', zh ? '基于 Noise 协议校验对端身份，防止共享密钥泄露伪造' : 'Authenticates peer handshakes with Noise protocol', d.secureMode, { helpKey: 'secureMode', disabled: ro })}
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '虚拟 IPv4 地址分配' : 'Virtual IPv4 Addressing'}</span></div>
          <div class="nsh-group-card">
            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '分配模式' : 'Address Assignment'}</span>
                <span class="nsh-hrow-sub">${zh ? 'DHCP 模式自动协商无冲突的组网虚拟地址' : 'DHCP automatically negotiates a conflict-free IPv4'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <div class="et-tabs" role="radiogroup" aria-label="${zh ? '分配模式' : 'Address Assignment'}">
                  <button type="button" class="et-tab ${d.dhcp ? 'active' : ''}" data-act="set-ed-dhcp" data-val="1" ${ro ? 'disabled' : ''}>${zh ? 'DHCP 自动' : 'Auto DHCP'}</button>
                  <button type="button" class="et-tab ${!d.dhcp ? 'active' : ''}" data-act="set-ed-dhcp" data-val="0" ${ro ? 'disabled' : ''}>${zh ? '静态指定' : 'Static IP'}</button>
                </div>
              </div>
            </div>

            ${!d.dhcp ? `
              <div class="nsh-hrow">
                <div class="nsh-hrow-label">
                  <span class="nsh-hrow-title">${zh ? '静态虚拟 IPv4 与掩码' : 'Static IPv4 / Prefix'}</span>
                </div>
                <div class="nsh-hrow-ctrl">
                  <input class="et-input mono input-w-md" data-ed-field="ipv4" value="${esc(state.privacyVault ? maskIp(d.ipv4) : d.ipv4)}" ${ro ? 'disabled' : ''}>
                  <span class="mono" style="color:var(--muted-foreground);">/</span>
                  <input class="et-input mono input-w-sm" type="number" min="8" max="32" data-ed-field="prefix" value="${esc(d.prefix)}" ${ro ? 'disabled' : ''}>
                </div>
              </div>
            ` : ''}
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head">
            <span class="nsh-group-title">${zh ? '初始节点列表' : 'Initial Bootstrap Peers'}</span>
            <span class="mono" style="font-size:11.5px;color:var(--text-faint);">${d.peers.length} ${zh ? '个' : 'nodes'}</span>
          </div>
          <div class="nsh-group-card">
            ${d.peers.length > 0 ? `
              <div class="nsh-inset-table-head">
                <span style="flex:1;">${zh ? '节点地址 (URI)' : 'Peer URI'}</span>
                <span style="width:92px;">${zh ? '公钥校验' : 'Pubkey'}</span>
                <span style="width:28px;"></span>
              </div>
              ${d.peers.map((p, idx) => `
                <div class="nsh-inset-row">
                  <input class="et-input mono" style="flex:1;" data-ed-peer="${idx}" value="${esc(p.url)}" ${ro ? 'disabled' : ''}>
                  <span style="width:92px;display:inline-flex;align-items:center;">
                    ${p.pubkey ? `<span class="pill pill-connected mono" style="height:20px;font-size:10px;">Pinned</span>` : `<span class="mono" style="font-size:11px;color:var(--text-faint);">—</span>`}
                  </span>
                  <button type="button" class="btn btn-xs btn-ghost btn-icon nsh-inset-del" data-act="rm-draft-peer" data-idx="${idx}" ${ro ? 'disabled' : ''} aria-label="${zh ? '删除节点' : 'Remove peer'}">${window.etIcon('trash', 13)}</button>
                </div>
              `).join('')}
            ` : `
              <div class="nsh-hrow compact">
                <span class="nsh-hrow-sub">${zh ? '未添加初始节点（将以纯本地独立模式启动）' : 'No bootstrap peers (starts in standalone mode)'}</span>
              </div>
            `}
            <div class="nsh-inset-add-row">
              <button type="button" class="btn btn-xs" data-act="add-draft-peer" ${ro ? 'disabled' : ''}>${window.etIcon('plus', 12)}<span>${zh ? '添加初始节点' : 'Add Peer'}</span></button>
              <button type="button" class="btn btn-xs btn-ghost" data-act="open-new-import-tab" data-tab="public" ${ro ? 'disabled' : ''}>${window.etIcon('globe', 12)}<span>${zh ? '选用社区共享节点' : 'Community Nodes'}</span></button>
            </div>
          </div>
        </div>
      `;
    } else if (state.editorTab === 'routing') {
      bodyHtml = `
        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? 'IPv6 与 Magic DNS' : 'IPv6 & Magic DNS'}</span></div>
          <div class="nsh-group-card">
            ${renderEditorCheckboxRow(ctx, 'enableIpv6', zh ? '启用 IPv6 传输与虚拟地址' : 'Enable IPv6 Underlay & Virtual IP', zh ? '同时支持 IPv6 物理打洞与虚拟 IPv6 分配' : 'Enables IPv6 hole-punching and virtual IPv6 addressing', d.enableIpv6, { helpKey: 'ipv6', disabled: ro })}
            ${renderEditorCheckboxRow(ctx, 'dhcpv6', zh ? '启用 DHCPv6 自动分配' : 'Enable DHCPv6 Auto-Assign', '', d.dhcpv6, { disabled: ro || !d.enableIpv6 })}
            ${renderEditorCheckboxRow(ctx, 'magicDns', zh ? '启用 Magic DNS 内网解析' : 'Enable Magic DNS', zh ? '通过 100.100.100.101 解析组网内主机名' : 'Resolves mesh hostnames via 100.100.100.101', d.magicDns, { disabled: ro })}
            <div class="nsh-hrow" ${ro || !d.magicDns ? 'aria-disabled="true"' : ''}>
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? 'DNS 后缀域' : 'DNS Domain'}</span></div>
              <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-md" data-ed-field="dnsDomain" value="${esc(d.dnsDomain)}" ${ro || !d.magicDns ? 'disabled' : ''}></div>
            </div>
            <div class="nsh-hrow">
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? '上游 DNS 地址' : 'Upstream DNS'}</span></div>
              <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-cidr" data-ed-field="customDns" value="${esc(d.customDns)}" ${ro ? 'disabled' : ''}></div>
            </div>
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head">
            <span class="nsh-group-title">${zh ? '子网代理与 CIDR 映射' : 'Subnet Proxy & CIDR Remapping'}</span>
            <span class="mono" style="font-size:11.5px;color:var(--text-faint);">${d.proxyCidrs.length}</span>
          </div>
          <div class="nsh-group-card">
            ${d.proxyCidrs.length > 0 ? `
              <div class="nsh-inset-table-head">
                <span style="width:180px;">${zh ? '本地真实网段' : 'Local CIDR'}</span>
                <span style="width:20px;"></span>
                <span style="flex:1;">${zh ? '映射目标 CIDR（可选）' : 'Mapped CIDR (Optional)'}</span>
                <span style="width:28px;"></span>
              </div>
              ${d.proxyCidrs.map((c, idx) => `
                <div class="nsh-inset-row">
                  <input class="et-input mono input-w-cidr" placeholder="192.168.10.0/24" data-ed-cidr-real="${idx}" value="${esc(c.real)}" ${ro ? 'disabled' : ''}>
                  <span class="route-arrow">→</span>
                  <input class="et-input mono input-w-cidr" style="flex:1;" placeholder="${zh ? '留空不映射' : 'Unmapped'}" data-ed-cidr-map="${idx}" value="${esc(c.mapped || '')}" ${ro ? 'disabled' : ''}>
                  <button type="button" class="btn btn-xs btn-ghost btn-icon nsh-inset-del" data-act="rm-draft-cidr" data-idx="${idx}" ${ro ? 'disabled' : ''}>${window.etIcon('trash', 13)}</button>
                </div>
              `).join('')}
            ` : `
              <div class="nsh-hrow compact"><span class="nsh-hrow-sub">${zh ? '未配置本机对外广播的子网代理网段' : 'No local subnet proxy CIDRs advertised'}</span></div>
            `}
            <div class="nsh-inset-add-row">
              <button type="button" class="btn btn-xs" data-act="add-draft-cidr" ${ro ? 'disabled' : ''}>${window.etIcon('plus', 12)}<span>${zh ? '添加子网网段' : 'Add Subnet CIDR'}</span></button>
              <span style="font-size:11px;color:var(--text-faint);">${zh ? '支持 CIDR 冲突重映射' : 'Supports CIDR overlap remapping'}</span>
            </div>
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '路由覆盖、VPN 入口与代理' : 'Routes, VPN Portal & Proxy'}</span></div>
          <div class="nsh-group-card">
            ${renderEditorCheckboxRow(ctx, 'manualRoutesEnabled', zh ? '手动覆盖路由表' : 'Manual Routes Override', zh ? '忽略对端自动广播的子网路由，仅使用手动 CIDR' : 'Overrides auto-propagated subnet and WireGuard routes', d.manualRoutesEnabled, { helpKey: 'manualRoutes', disabled: ro })}
            ${renderEditorCheckboxRow(ctx, 'vpnPortalEnabled', zh ? '启用 WireGuard VPN 入口' : 'Enable WireGuard VPN Portal', zh ? '允许标准 WireGuard 客户端扫码或导出 .conf 接入' : 'Allow standard WireGuard clients to join via QR or .conf', d.vpnPortalEnabled, { disabled: ro })}
            ${d.vpnPortalEnabled ? `
              <div class="nsh-hrow">
                <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? '入口监听地址' : 'Portal Listen Address'}</span></div>
                <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-md" data-ed-field="vpnPortalListen" value="${esc(d.vpnPortalListen)}" ${ro ? 'disabled' : ''}></div>
              </div>
              <div class="nsh-hrow">
                <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? '客户端虚拟子网' : 'Client Subnet CIDR'}</span></div>
                <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-cidr" data-ed-field="vpnPortalCidr" value="${esc(d.vpnPortalCidr)}" ${ro ? 'disabled' : ''}></div>
              </div>
            ` : ''}
            ${renderEditorCheckboxRow(ctx, 'socks5Enabled', zh ? '启用本地 SOCKS5 代理' : 'Enable Local SOCKS5 Proxy', `socks5://127.0.0.1:${d.socks5Port}`, d.socks5Enabled, { disabled: ro })}
            ${d.socks5Enabled ? `
              <div class="nsh-hrow">
                <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? 'SOCKS5 监听端口' : 'SOCKS5 Port'}</span></div>
                <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-sm" type="number" min="1" max="65535" data-ed-field="socks5Port" value="${esc(d.socks5Port)}" ${ro ? 'disabled' : ''}></div>
              </div>
            ` : ''}
          </div>
        </div>
      `;
    } else if (state.editorTab === 'transport') {
      bodyHtml = `
        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '加密与压缩' : 'Encryption & Compression'}</span></div>
          <div class="nsh-group-card">
            ${renderEditorCheckboxRow(ctx, 'enableEncryption', zh ? '启用端到端流量加密' : 'Enable Traffic Encryption', zh ? '加密所有对等节点间传输的数据报文' : 'Encrypts all traffic exchanged between mesh peers', d.enableEncryption, { helpKey: 'encryption', disabled: ro })}
            <div class="nsh-hrow" ${!d.enableEncryption || ro ? 'aria-disabled="true"' : ''}>
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '加密算法' : 'Encryption Algorithm'}</span>
                <span class="nsh-hrow-sub">${zh ? '桌面推荐 AES-256-GCM，ARM 设备推荐 ChaCha20' : 'AES-256-GCM for x86/Apple Silicon, ChaCha20 for ARM'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <select class="et-select mono input-w-sel" data-ed-field="encryptionAlgo" ${!d.enableEncryption || ro ? 'disabled' : ''}>
                  <option value="aes-256-gcm" ${d.encryptionAlgo === 'aes-256-gcm' ? 'selected' : ''}>AES-256-GCM</option>
                  <option value="chacha20" ${d.encryptionAlgo === 'chacha20' ? 'selected' : ''}>ChaCha20-Poly1305</option>
                  <option value="aes-gcm" ${d.encryptionAlgo === 'aes-gcm' ? 'selected' : ''}>AES-128-GCM</option>
                  <option value="xor" ${d.encryptionAlgo === 'xor' ? 'selected' : ''}>XOR</option>
                </select>
              </div>
            </div>
            <div class="nsh-hrow">
              <div class="nsh-hrow-label">
                <span class="nsh-hrow-title">${zh ? '数据压缩' : 'Data Compression'} ${helpBtn('compress')}</span>
                <span class="nsh-hrow-sub">${zh ? '按流量类型选择 Zstd、LZO 或关闭压缩' : 'Choose Zstd, LZO, or None based on workload'}</span>
              </div>
              <div class="nsh-hrow-ctrl">
                <select class="et-select mono input-w-sel" data-ed-field="compressAlgo" ${ro ? 'disabled' : ''}>
                  <option value="zstd" ${d.compressAlgo === 'zstd' ? 'selected' : ''}>Zstd</option>
                  <option value="lzo" ${d.compressAlgo === 'lzo' ? 'selected' : ''}>LZO</option>
                  <option value="none" ${d.compressAlgo === 'none' ? 'selected' : ''}>None</option>
                </select>
              </div>
            </div>
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '打洞、路由与传输加速' : 'P2P Traversal & Acceleration'}</span></div>
          <div class="nsh-group-card">
            ${renderEditorCheckboxRow(ctx, 'latencyFirst', zh ? '延迟优先路由' : 'Latency-First Routing', zh ? '弱网环境下优先选择最低 RTT 路径（含高速中继）' : 'Prefers the lowest-RTT path over direct hop count', d.latencyFirst, { helpKey: 'latencyFirst', disabled: ro })}
            ${renderEditorCheckboxRow(ctx, 'enableP2p', zh ? '允许直连 P2P 打洞' : 'Enable Direct P2P Hole-Punching', zh ? '自动尝试 UDP / TCP 与对称 NAT 穿透' : 'Attempts UDP, TCP, and Symmetric NAT traversal', d.enableP2p, { disabled: ro })}
            ${renderEditorCheckboxRow(ctx, 'enableKcpProxy', zh ? '启用 KCP 传输代理' : 'Enable KCP Proxy', zh ? '改善跨海或高丢包链路下的 TCP 传输吞吐' : 'Accelerates internal TCP flows over lossy links', d.enableKcpProxy, { helpKey: 'kcpProxy', disabled: ro })}
            ${renderEditorCheckboxRow(ctx, 'enableQuicProxy', zh ? '启用 QUIC 传输代理' : 'Enable QUIC Proxy', zh ? '通过 QUIC 多路复用组网内 TCP 连接' : 'Multiplexes internal TCP streams over QUIC', d.enableQuicProxy, { disabled: ro })}
            ${renderEditorCheckboxRow(ctx, 'enableUdpFec', zh ? '启用 UDP FEC 前向纠错' : 'Enable UDP FEC', zh ? '以少量冗余带宽换取弱网零重传卡顿' : 'Recovers 1–5% packet loss on wireless links', d.enableUdpFec, { helpKey: 'udpFec', disabled: ro })}
            ${renderEditorCheckboxRow(ctx, 'enableRelayData', zh ? '允许中继转发流量' : 'Allow Relayed Data Forwarding', zh ? '直连受限时自动经中继节点互通' : 'Falls back to relay nodes when NAT blocks P2P', d.enableRelayData, { disabled: ro })}
            ${renderEditorCheckboxRow(ctx, 'enableTun', zh ? '创建系统虚拟网卡 (TUN)' : 'Create OS TUN Interface', zh ? '关闭则仅运行用户态 SOCKS5 与端口转发' : 'Disable for userspace-only proxy and port forwards', d.enableTun, { disabled: ro })}
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '接口与底层参数' : 'Interface & Low-Level Tuning'}</span></div>
          <div class="nsh-group-card">
            <div class="nsh-hrow">
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">MTU (400–1380)</span></div>
              <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-sm" type="number" min="400" max="1380" data-ed-field="mtu" value="${esc(d.mtu)}" ${ro ? 'disabled' : ''}></div>
            </div>
            <div class="nsh-hrow">
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? '虚拟网卡名' : 'TUN Device Name'}</span></div>
              <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-cidr" data-ed-field="devName" value="${esc(d.devName)}" placeholder="Auto" ${ro ? 'disabled' : ''}></div>
            </div>
            <div class="nsh-hrow">
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">${zh ? '自定义 STUN 服务器' : 'Custom STUN Server'}</span></div>
              <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-url" data-ed-field="stunServers" value="${esc(d.stunServers)}" ${ro ? 'disabled' : ''}></div>
            </div>
            <div class="nsh-hrow">
              <div class="nsh-hrow-label"><span class="nsh-hrow-title">Socket Mark (SO_MARK)</span></div>
              <div class="nsh-hrow-ctrl"><input class="et-input mono input-w-sm" data-ed-field="socketMark" value="${esc(d.socketMark)}" placeholder="0x1a4" ${ro ? 'disabled' : ''}></div>
            </div>
          </div>
        </div>
      `;
    } else if (state.editorTab === 'acl') {
      const aclRules = d.aclRules || [];
      bodyHtml = `
        <div class="nsh-group-block">
          <div class="nsh-group-head">
            <span class="nsh-group-title">${zh ? '端口转发规则' : 'Port Forwards'}</span>
            <span class="mono" style="font-size:11.5px;color:var(--text-faint);">${d.portForwards.length}</span>
          </div>
          <div class="nsh-group-card">
            ${d.portForwards.length > 0 ? `
              <div class="nsh-inset-table-head">
                <span style="width:60px;">${zh ? '协议' : 'Proto'}</span>
                <span style="flex:1;">${zh ? '本地监听' : 'Local Bind'}</span>
                <span style="width:18px;"></span>
                <span style="flex:1;">${zh ? '目标地址' : 'Destination'}</span>
                <span style="width:28px;"></span>
              </div>
              ${d.portForwards.map((pf, idx) => `
                <div class="nsh-inset-row mono" style="font-size:12px;">
                  <span style="width:60px;"><span class="pill pill-info" style="height:20px;font-size:10px;">${esc(pf.proto.toUpperCase())}</span></span>
                  <span style="flex:1;font-weight:600;overflow:hidden;text-overflow:ellipsis;">${esc(pf.bind)}</span>
                  <span class="route-arrow">→</span>
                  <span style="flex:1;color:var(--muted-foreground);overflow:hidden;text-overflow:ellipsis;">${esc(maskIp(pf.dst))}</span>
                  <button type="button" class="btn btn-xs btn-ghost btn-icon nsh-inset-del" data-act="rm-draft-pf" data-idx="${idx}" ${ro ? 'disabled' : ''}>${window.etIcon('trash', 13)}</button>
                </div>
              `).join('')}
            ` : `
              <div class="nsh-hrow compact"><span class="nsh-hrow-sub">${zh ? '暂无端口转发规则' : 'No port forward mappings configured'}</span></div>
            `}
            <div class="nsh-inset-add-row">
              <button type="button" class="btn btn-xs" data-act="add-draft-pf" ${ro ? 'disabled' : ''}>${window.etIcon('plus', 12)}<span>${zh ? '新增转发规则' : 'Add Forward'}</span></button>
            </div>
          </div>
        </div>

        <div class="nsh-group-block">
          <div class="nsh-group-head"><span class="nsh-group-title">${zh ? '访问控制策略 (ACL)' : 'Access Control Policy (ACL)'}</span></div>
          <div class="nsh-group-card">
            ${renderEditorCheckboxRow(ctx, 'aclEnabled', zh ? '启用 ACL 访问控制' : 'Enable ACL Policy', zh ? '按分组、端口与协议限制节点间互访' : 'Restrict peer traffic by group, port, and protocol', d.aclEnabled, { disabled: ro })}
            ${d.aclEnabled ? `
              <div class="nsh-hrow">
                <div class="nsh-hrow-label">
                  <span class="nsh-hrow-title">${zh ? '入站默认动作' : 'Inbound Default Action'}</span>
                  <span class="nsh-hrow-sub">${zh ? '未命中任何规则时的默认处理方式' : 'Fallback action for unmatched inbound traffic'}</span>
                </div>
                <div class="nsh-hrow-ctrl">
                  <div class="et-tabs" role="radiogroup" aria-label="${zh ? '入站默认动作' : 'Inbound Default Action'}">
                    <button type="button" class="et-tab ${(d.aclDefaultInbound || 'allow') === 'allow' ? 'active' : ''}" data-act="set-ed-acl-default" data-val="allow" ${ro ? 'disabled' : ''}>Allow</button>
                    <button type="button" class="et-tab ${d.aclDefaultInbound === 'drop' ? 'active' : ''}" data-act="set-ed-acl-default" data-val="drop" ${ro ? 'disabled' : ''}>Drop</button>
                  </div>
                </div>
              </div>
              ${aclRules.length > 0 ? `
                <div class="nsh-inset-table-head">
                  <span style="width:70px;">${zh ? '动作' : 'Action'}</span>
                  <span style="width:110px;">${zh ? '优先级 / 协议' : 'Priority / Proto'}</span>
                  <span style="flex:1;">${zh ? '源 → 目标' : 'Source → Destination'}</span>
                  <span style="width:28px;"></span>
                </div>
                ${aclRules.map((r, idx) => `
                  <div class="nsh-inset-row mono" style="font-size:12px;">
                    <span style="width:70px;"><span class="pill ${r.action === 'Allow' ? 'pill-connected' : 'pill-error'}" style="height:20px;font-size:10px;">${esc(r.action)}</span></span>
                    <span style="width:110px;font-weight:600;">P${r.priority} · ${esc(r.proto)}</span>
                    <span style="flex:1;color:var(--muted-foreground);overflow:hidden;text-overflow:ellipsis;">${esc(r.src)} → ${esc(r.dst)}</span>
                    <button type="button" class="btn btn-xs btn-ghost btn-icon nsh-inset-del" data-act="rm-draft-acl" data-idx="${idx}" ${ro ? 'disabled' : ''}>${window.etIcon('trash', 13)}</button>
                  </div>
                `).join('')}
              ` : `
                <div class="nsh-hrow compact"><span class="nsh-hrow-sub">${zh ? '尚未添加具体 ACL 规则' : 'No ACL rules added yet'}</span></div>
              `}
              <div class="nsh-inset-add-row">
                <button type="button" class="btn btn-xs" data-act="add-draft-acl" ${ro ? 'disabled' : ''}>${window.etIcon('plus', 12)}<span>${zh ? '添加 ACL 规则' : 'Add ACL Rule'}</span></button>
              </div>
            ` : ''}
          </div>
        </div>
      `;
    } else {
      bodyHtml = `
        <div class="nsh-group-block">
          <div class="nsh-group-head">
            <span class="pill pill-connected">${window.etIcon('check', 12)} ${esc(t('liveTomlValid'))}</span>
            <div style="display:flex;gap:6px;">
              <button type="button" class="btn btn-xs" data-act="copy" data-val="${esc(tomlText)}" data-label="TOML">${window.etIcon('copy', 12)}<span>${zh ? '复制 TOML' : 'Copy TOML'}</span></button>
              <button type="button" class="btn btn-xs" data-act="toast-msg" data-msg="${zh ? `已导出 ${d.name}.toml` : `Exported ${d.name}.toml`}">${window.etIcon('download', 12)}<span>.toml</span></button>
            </div>
          </div>
          <div class="toml-viewer" id="live-toml-box">${window.etHighlightToml(tomlText)}</div>
        </div>
      `;
    }

    const showSplit = state.editorTomlSplit && state.editorTab !== 'toml';
    const shortLabels = {
      basic: zh ? '基础' : 'Basic',
      routing: zh ? '路由' : 'Routing',
      transport: zh ? '传输' : 'Transport',
      acl: zh ? '转发与 ACL' : 'Forwards & ACL',
      toml: 'TOML'
    };

    return `
      <div class="nsh-editor-v3-body">
        <div class="nsh-pane-scroll">
          <div class="nsh-editor-inner">
            <div class="nsh-editor-tabs-wrap">
              <div class="et-tabs" role="tablist" aria-label="${esc(t('navEditor'))}">
                ${navSections.map(s => `
                  <button type="button" role="tab" aria-selected="${state.editorTab === s.id}" class="et-tab ${state.editorTab === s.id ? 'active' : ''}" data-act="set-editor-tab" data-val="${s.id}">
                    ${esc(shortLabels[s.id] || s.label)}
                  </button>
                `).join('')}
              </div>
            </div>
            ${ro ? `<div class="et-banner banner-warn"><div class="banner-left">${window.etIcon('lock', 14)}<span>${esc(t('roEnvBanner'))}</span></div></div>` : ''}
            ${bodyHtml}
          </div>
        </div>

        ${showSplit ? `
          <aside class="nsh-editor-toml-pane" aria-label="${esc(t('liveTomlTitle'))}">
            <div class="inspector-header">
              <div class="inspector-title">${window.etIcon('fileCode', 14)}<span>${esc(t('liveTomlTitle'))}</span></div>
              <div style="display:flex;align-items:center;gap:4px;">
                <button type="button" class="btn btn-xs" data-act="copy" data-val="${esc(tomlText)}" data-label="TOML">${window.etIcon('copy', 12)}<span>${zh ? '复制' : 'Copy'}</span></button>
                <button type="button" class="btn btn-xs btn-ghost btn-icon" data-act="toggle-editor-toml" aria-label="${esc(t('close'))}">${window.etIcon('close', 13)}</button>
              </div>
            </div>
            <div class="inspector-body" style="padding:12px;">
              <span class="pill pill-connected" style="align-self:flex-start;">${window.etIcon('check', 12)} ${esc(t('liveTomlValid'))}</span>
              <div class="toml-viewer" id="live-toml-box" style="flex:1;">${window.etHighlightToml(tomlText)}</div>
            </div>
          </aside>
        ` : ''}
      </div>
    `;
  }

  window.ET_V2 = {
    renderEmptyNetworksView,
    renderPhoneEmptyNetworks,
    renderDesktopHeroV3,
    renderIdleHeroCard,
    renderIdlePreflightCard,
    renderPhoneIdleHero,
    renderEmptyPanel,
    renderLocalNodeBar,
    renderDesktopPeersFlush,
    renderDesktopDiagnosticsFlush,
    renderDesktopSettingsV2,
    renderDesktopEditorV2
  };
})();
