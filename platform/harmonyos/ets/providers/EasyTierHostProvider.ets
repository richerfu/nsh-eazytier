/**
 * HarmonyOS / OpenHarmony `NshSurface` host bridge for EasyTier (`platform/harmonyos/ets/providers/EasyTierHostProvider.ets`).
 *
 * Bridges every Rust `host_post` / `on_host_event` contract defined in
 * `src/platform/harmonyos.rs` and `src/state/store.rs` to HarmonyOS Stage-Model kits:
 * - `easytier.vpnStart`      -> `vpnExtension.startVpnExtensionAbility` (`EasyTierVpnExtensionAbility`)
 * - `easytier.vpnStop`       -> `vpnExtension.stopVpnExtensionAbility` + Live View teardown
 * - `easytier.vpnClearFence` -> Residual extension teardown + orphan recovery cleanup
 * - `easytier.liveView`      -> `NotificationKit` `SlotType.LIVE_VIEW` capsule + `dataTransfer` continuous task
 * - `easytier.qrScan`        -> `@kit.ScanKit` (`scanBarcode.startScanForResult`) -> emits `easytier.qrScanResult`
 * - `easytier.knockShare`    -> `@kit.ShareKit` (`systemShare` / `harmonyShare` knockShare)
 * - `easytier.antiPeep`      <- `dlpAntiPeep` onlooker sensor observer (pushes `{ active: boolean }`)
 * - `easytier.vpnReady`      <- Bundle-scoped `EASYTIER_VPN_STATE_EVENT` ONLY after `VpnConnection.create()`
 *                               returns a real `tunFd > 0` (or confirmed `noTun` userspace mode), forwarding
 *                               `{ instanceId, attemptId, generation, tunFd, engineMode }` to Rust
 *                               `EmbeddedEasyTierDriver::attach_tun_fd()`!
 * - `easytier.vpnError`      <- Explicit denial (`VpnObserver` API 26+), extension failure, or consent timeout
 * - `easytier.importConfig`  <- Incoming `easytier://v1/...?autoconnect=1` or shared TOML payload
 *
 * Usage inside an embedded HarmonyOS host `Index.ets` (`@nsh/harmonyos` `0.11.0`):
 * ```ts
 * import { attachEasyTierHostBridge } from '../providers/EasyTierHostProvider';
 * // Inside aboutToAppear():
 * this.detachEasyTier = attachEasyTierHostBridge(this.surface, hostContext);
 * // Inside aboutToDisappear():
 * this.detachEasyTier?.();
 * ```
 */

import { bundleManager, common, Want, wantAgent } from '@kit.AbilityKit';
import { backgroundTaskManager } from '@kit.BackgroundTasksKit';
import { BusinessError, commonEventManager, deviceInfo } from '@kit.BasicServicesKit';
import { vpnExtension } from '@kit.NetworkKit';
import { notificationManager } from '@kit.NotificationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { scanBarcode, scanCore } from '@kit.ScanKit';
import { harmonyShare, systemShare } from '@kit.ShareKit';
import { uniformTypeDescriptor as utd } from '@kit.ArkData';
import { NshHostReply, NshSurface } from '@nsh/harmonyos';

const LOG_DOMAIN: number = 0x9527;
const LOG_TAG: string = 'EasyTierHostBridge';
const VPN_ABILITY_NAME: string = 'EasyTierVpnExtensionAbility';
const VPN_STATE_COMMON_EVENT: string = 'com.eazytier.eazytier.event.VPN_STATE';
const LIVE_VIEW_NOTIFICATION_ID: number = 27201;

interface VpnStartPayload {
  instanceId: string;
  attemptId: string;
  generation: number;
  timeoutSecs?: number;
  splitMode?: 'off' | 'blacklist' | 'whitelist';
  splitApps?: string[];
  tomlConfig?: string;
  virtualIpv4?: string;
  ipv4Prefix?: number;
  virtualIpv6?: string;
  ipv6Prefix?: number;
  mtu?: number;
  magicDns?: boolean;
  enableExitNode?: boolean;
  forceGlobal?: boolean;
  noTun?: boolean;
  routes?: string[];
  excludedRoutes?: string[];
}

interface VpnStopPayload {
  instanceId: string;
  generation: number;
}

interface LiveViewPayload {
  active: boolean;
  title?: string;
  virtualIp?: string;
  rxBps?: number;
  txBps?: number;
  degraded?: boolean;
  reconnecting?: boolean;
}

interface KnockSharePayload {
  payload: string;
  mimeType?: string;
}

interface InstalledAppInfo {
  bundleName: string;
  label: string;
}

interface ExtensionVpnStatePayload {
  kind: 'ready' | 'error' | 'stopped';
  instanceId: string;
  attemptId: string;
  generation: number;
  tunFd: number;
  engineMode?: string;
  mtu?: number;
  virtualIpv4?: string;
  message?: string;
}

interface PendingVpnStartAttempt {
  instanceId: string;
  attemptId: string;
  generation: number;
  timer: number;
}

interface TunRequestPayload {
  instanceId: string;
  attemptId: string;
  generation: number;
  virtualIpv4: string;
  ipv4Prefix: number;
  virtualIpv6?: string;
  ipv6Prefix?: number;
  mtu: number;
  magicDns: boolean;
  enableExitNode: boolean;
  forceGlobal: boolean;
  noTun: boolean;
  routes: string[];
  excludedRoutes: string[];
  splitMode: 'off' | 'blacklist' | 'whitelist';
  splitApps: string[];
  tomlConfig: string;
}

interface HostOkReply {
  ok: boolean;
}

interface HostTextReply {
  text: string;
}

interface HostAppsReply {
  apps: InstalledAppInfo[];
}

interface HostAntiPeepEvent {
  active: boolean;
}

interface HostImportConfigEvent {
  uri?: string;
  toml?: string;
  autoconnect: boolean;
}

interface HostVpnReadyEvent {
  instanceId: string;
  attemptId: string;
  generation: number;
  tunFd: number;
  engineMode: string;
}

interface HostVpnErrorEvent {
  instanceId: string;
  attemptId: string;
  generation: number;
  message: string;
}

function logInfo(msg: string): void {
  hilog.info(LOG_DOMAIN, LOG_TAG, '%{public}s', msg);
}

function logWarn(msg: string): void {
  hilog.warn(LOG_DOMAIN, LOG_TAG, '%{public}s', msg);
}

function logError(msg: string): void {
  hilog.error(LOG_DOMAIN, LOG_TAG, '%{public}s', msg);
}

function describeError(err: Error | BusinessError | Object | string | null | undefined): string {
  if (err instanceof Error) {
    return `${err.name}: ${err.message}`;
  }
  if (typeof err === 'string') {
    return err;
  }
  if (!err) {
    return 'unknown error';
  }
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}

function formatRateBps(bps: number): string {
  if (!Number.isFinite(bps) || bps <= 0) {
    return '0 B/s';
  }
  if (bps >= 1024 * 1024) {
    return `${(bps / (1024 * 1024)).toFixed(2)} MB/s`;
  }
  if (bps >= 1024) {
    return `${(bps / 1024).toFixed(1)} KB/s`;
  }
  return `${Math.round(bps)} B/s`;
}

/**
 * Stateful HarmonyOS host provider bridging `NshSurface` events to native HarmonyOS kits
 * and coordinating cross-process `tunFd` handoff with `EasyTierVpnExtensionAbility`.
 */
export class EasyTierHostProvider {
  private readonly surface: NshSurface;
  private readonly context: common.UIAbilityContext;
  private activeGeneration: number = 0;
  private backgroundRunning: boolean = false;
  private knockSharePayload: string = '';
  private knockShareRegistered: boolean = false;
  private disposed: boolean = false;
  private pendingStart?: PendingVpnStartAttempt;
  private vpnStateSubscriber?: commonEventManager.CommonEventSubscriber;
  private vpnObserver?: vpnExtension.VpnObserver;

  private readonly onVpnAuthResult = (authorized: boolean): void => {
    if (this.disposed || authorized) {
      return;
    }
    const pending = this.pendingStart;
    if (pending !== undefined) {
      this.clearPendingStart();
      const errEvent: HostVpnErrorEvent = {
        instanceId: pending.instanceId,
        attemptId: pending.attemptId,
        generation: pending.generation,
        message: 'User denied system VPN authorization',
      };
      logWarn(`VpnObserver reported authorization denied attempt=${pending.attemptId}`);
      this.surface.send('easytier.vpnError', errEvent);
    }
  };

  private readonly onKnockShare = (sharableTarget: harmonyShare.SharableTarget): void => {
    if (this.knockSharePayload.length === 0) {
      return;
    }
    try {
      const record: systemShare.SharedRecord = {
        utd: utd.UniformDataType.PLAIN_TEXT,
        content: this.knockSharePayload,
        title: 'EasyTier Network Config',
      };
      const sharedData = new systemShare.SharedData(record);
      sharableTarget.share(sharedData);
    } catch (err) {
      logWarn(`knockShare send failed: ${describeError(err as Error)}`);
    }
  };

  constructor(surface: NshSurface, context: common.UIAbilityContext) {
    this.surface = surface;
    this.context = context;
  }

  public attach(): void {
    this.disposed = false;
    this.subscribeVpnStateEvents();
    this.attachVpnObserverIfSupported();

    this.surface.handle('easytier.vpnStart', (data: string | number | boolean | object | null, reply: NshHostReply): void => {
      const payload = (data ?? {}) as VpnStartPayload;
      this.handleVpnStart(payload)
        .then((): void => {
          const ok: HostOkReply = { ok: true };
          reply.resolve(ok);
        })
        .catch((err: Error): void => reply.reject(describeError(err)));
    });

    this.surface.handle('easytier.vpnStop', (data: string | number | boolean | object | null, reply: NshHostReply): void => {
      const payload = (data ?? {}) as VpnStopPayload;
      this.handleVpnStop(payload)
        .then((): void => {
          const ok: HostOkReply = { ok: true };
          reply.resolve(ok);
        })
        .catch((err: Error): void => reply.reject(describeError(err)));
    });

    this.surface.handle('easytier.vpnClearFence', (_data: string | number | boolean | object | null, reply: NshHostReply): void => {
      this.handleClearFence()
        .then((): void => {
          const ok: HostOkReply = { ok: true };
          reply.resolve(ok);
        })
        .catch((err: Error): void => reply.reject(describeError(err)));
    });

    this.surface.handle('easytier.liveView', (data: string | number | boolean | object | null, reply: NshHostReply): void => {
      const fallback: LiveViewPayload = { active: false };
      const payload = (data ?? fallback) as LiveViewPayload;
      this.handleLiveView(payload)
        .then((): void => {
          const ok: HostOkReply = { ok: true };
          reply.resolve(ok);
        })
        .catch((err: Error): void => reply.reject(describeError(err)));
    });

    this.surface.handle('easytier.qrScan', (_data: string | number | boolean | object | null, reply: NshHostReply): void => {
      this.handleQrScan()
        .then((scanned: string): void => {
          const res: HostTextReply = { text: scanned };
          reply.resolve(res);
        })
        .catch((err: Error): void => reply.reject(describeError(err)));
    });

    this.surface.handle('easytier.knockShare', (data: string | number | boolean | object | null, reply: NshHostReply): void => {
      const fallback: KnockSharePayload = { payload: '' };
      const payload = (data ?? fallback) as KnockSharePayload;
      this.handleKnockShare(payload)
        .then((): void => {
          const ok: HostOkReply = { ok: true };
          reply.resolve(ok);
        })
        .catch((err: Error): void => reply.reject(describeError(err)));
    });

    this.surface.handle('easytier.listInstalledApps', (_data: string | number | boolean | object | null, reply: NshHostReply): void => {
      this.listInstalledApps()
        .then((apps: InstalledAppInfo[]): void => {
          const res: HostAppsReply = { apps };
          reply.resolve(res);
        })
        .catch((err: Error): void => reply.reject(describeError(err)));
    });

    logInfo('EasyTierHostProvider attached to NshSurface');
  }

  public detach(): void {
    if (this.disposed) {
      return;
    }
    this.disposed = true;
    this.clearPendingStart();
    this.unsubscribeVpnStateEvents();
    this.detachVpnObserver();

    const names: string[] = [
      'easytier.vpnStart',
      'easytier.vpnStop',
      'easytier.vpnClearFence',
      'easytier.liveView',
      'easytier.qrScan',
      'easytier.knockShare',
      'easytier.listInstalledApps',
    ];
    for (let i = 0; i < names.length; i++) {
      this.surface.handle(names[i], null);
    }
    this.unregisterKnockShare();
    this.stopLiveViewAndBackground().catch((): void => {});
    logInfo('EasyTierHostProvider detached');
  }

  /**
   * Forward HarmonyOS `dlpAntiPeep` onlooker-status updates directly into the Rust UI store.
   */
  public pushAntiPeepStatus(active: boolean): void {
    if (!this.disposed) {
      const ev: HostAntiPeepEvent = { active };
      this.surface.send('easytier.antiPeep', ev);
    }
  }

  /**
   * Push an incoming `easytier://v1/...` deep-link URI or raw TOML config into the Rust store
   * (`easytier.importConfig`), optionally triggering immediate connection.
   */
  public pushIncomingConfig(uriOrToml: string, autoconnect: boolean = false): void {
    const trimmed = uriOrToml.trim();
    if (this.disposed || trimmed.length === 0) {
      return;
    }
    const ev: HostImportConfigEvent = trimmed.startsWith('easytier://')
      ? { uri: trimmed, autoconnect }
      : { toml: trimmed, autoconnect };
    this.surface.send('easytier.importConfig', ev);
  }

  private attachVpnObserverIfSupported(): void {
    if (deviceInfo.sdkApiVersion < 26) {
      return;
    }
    try {
      const observer: vpnExtension.VpnObserver = vpnExtension.createVpnObserver();
      observer.onAuthorizationResult(this.onVpnAuthResult);
      this.vpnObserver = observer;
      logInfo('attached API 26 VpnObserver authorization listener');
    } catch (err) {
      logWarn(`VpnObserver unavailable: ${describeError(err as Error)}`);
    }
  }

  private detachVpnObserver(): void {
    if (this.vpnObserver !== undefined) {
      try {
        this.vpnObserver.offAuthorizationResult(this.onVpnAuthResult);
      } catch {}
      this.vpnObserver = undefined;
    }
  }

  private subscribeVpnStateEvents(): void {
    try {
      const subscribeInfo: commonEventManager.CommonEventSubscribeInfo = {
        events: [VPN_STATE_COMMON_EVENT],
        publisherBundleName: this.context.applicationInfo.name,
      };
      const subscriber = commonEventManager.createSubscriberSync(subscribeInfo);
      this.vpnStateSubscriber = subscriber;
      commonEventManager.subscribe(
        subscriber,
        (err: BusinessError, data: commonEventManager.CommonEventData): void => {
          if (err) {
            logWarn(`VPN state commonEvent callback error: ${describeError(err)}`);
            return;
          }
          this.handleExtensionStateEvent(data);
        },
      );
      logInfo(`subscribed to bundle-scoped ${VPN_STATE_COMMON_EVENT}`);
    } catch (err) {
      logWarn(`failed to subscribe to ${VPN_STATE_COMMON_EVENT}: ${describeError(err as Error)}`);
    }
  }

  private unsubscribeVpnStateEvents(): void {
    if (this.vpnStateSubscriber !== undefined) {
      const sub = this.vpnStateSubscriber;
      this.vpnStateSubscriber = undefined;
      try {
        commonEventManager.unsubscribe(sub);
      } catch {}
    }
  }

  private handleExtensionStateEvent(data: commonEventManager.CommonEventData): void {
    if (this.disposed || !data.data) {
      return;
    }
    let ev: ExtensionVpnStatePayload;
    try {
      ev = JSON.parse(data.data) as ExtensionVpnStatePayload;
    } catch (err) {
      logWarn(`invalid VPN state event JSON: ${describeError(err as Error)}`);
      return;
    }

    if (ev.generation < this.activeGeneration) {
      logWarn(`ignoring stale VPN state event kind=${ev.kind} gen=${ev.generation} < ${this.activeGeneration}`);
      return;
    }

    if (ev.kind === 'ready') {
      this.clearPendingStart();
      logInfo(
        `extension confirmed TUN ready instance=${ev.instanceId} attempt=${ev.attemptId} fd=${ev.tunFd} mode=${ev.engineMode ?? 'host-handoff'}`,
      );
      const readyEv: HostVpnReadyEvent = {
        instanceId: ev.instanceId,
        attemptId: ev.attemptId,
        generation: ev.generation,
        tunFd: ev.tunFd,
        engineMode: ev.engineMode ?? 'host-handoff',
      };
      this.surface.send('easytier.vpnReady', readyEv);
      return;
    }

    if (ev.kind === 'error') {
      this.clearPendingStart();
      const message = ev.message && ev.message.length > 0
        ? ev.message
        : 'HarmonyOS VPN extension failed to establish TUN';
      logError(`extension reported VPN error instance=${ev.instanceId}: ${message}`);
      const errEv: HostVpnErrorEvent = {
        instanceId: ev.instanceId,
        attemptId: ev.attemptId,
        generation: ev.generation,
        message,
      };
      this.surface.send('easytier.vpnError', errEv);
      return;
    }

    if (ev.kind === 'stopped') {
      this.clearPendingStart();
      logInfo(`extension confirmed VPN stopped instance=${ev.instanceId} (${ev.message ?? ''})`);
    }
  }

  private clearPendingStart(): void {
    if (this.pendingStart !== undefined) {
      clearTimeout(this.pendingStart.timer);
      this.pendingStart = undefined;
    }
  }

  private buildVpnWant(parameters?: Record<string, Object>): Want {
    const want: Want = {
      bundleName: this.context.applicationInfo.name,
      abilityName: VPN_ABILITY_NAME,
    };
    if (parameters !== undefined) {
      want.parameters = parameters;
    }
    return want;
  }

  private async handleVpnStart(payload: VpnStartPayload): Promise<void> {
    if (!payload.instanceId) {
      throw new Error('missing instanceId in easytier.vpnStart');
    }
    this.clearPendingStart();
    this.activeGeneration = payload.generation ?? (this.activeGeneration + 1);
    const attemptId = payload.attemptId ?? `att-${this.activeGeneration}`;
    const timeoutMs = Math.max(5000, (payload.timeoutSecs ?? 15) * 1000);

    // Userspace smoltcp (`no_tun = true`) bypasses kernel VPN extension creation cleanly.
    if (payload.noTun === true) {
      if (!this.disposed) {
        const readyEv: HostVpnReadyEvent = {
          instanceId: payload.instanceId,
          attemptId,
          generation: this.activeGeneration,
          tunFd: -1,
          engineMode: 'userspace-smoltcp',
        };
        this.surface.send('easytier.vpnReady', readyEv);
      }
      return;
    }

    // Construct typed EasyTierTunRequest matching `EasyTierVpnExtensionAbility.ets`.
    const tunRequest: TunRequestPayload = {
      instanceId: payload.instanceId,
      attemptId,
      generation: this.activeGeneration,
      virtualIpv4: payload.virtualIpv4 ?? '10.126.126.14',
      ipv4Prefix: payload.ipv4Prefix ?? 24,
      virtualIpv6: payload.virtualIpv6 && payload.virtualIpv6.length > 0 ? payload.virtualIpv6 : undefined,
      ipv6Prefix: payload.virtualIpv6 && payload.virtualIpv6.length > 0 ? (payload.ipv6Prefix ?? 64) : undefined,
      mtu: payload.mtu ?? 1380,
      magicDns: payload.magicDns ?? true,
      enableExitNode: payload.enableExitNode ?? false,
      forceGlobal: payload.forceGlobal ?? false,
      noTun: false,
      routes: payload.routes ?? [],
      excludedRoutes: payload.excludedRoutes ?? [],
      splitMode: payload.splitMode ?? 'off',
      splitApps: payload.splitApps ?? [],
      tomlConfig: payload.tomlConfig ?? '',
    };

    const wantParams: Record<string, Object> = {};
    wantParams['action'] = 'start';
    wantParams['instanceId'] = payload.instanceId;
    wantParams['attemptId'] = attemptId;
    wantParams['generation'] = this.activeGeneration;
    wantParams['optionsJson'] = JSON.stringify(tunRequest);
    const want = this.buildVpnWant(wantParams);

    // Honor HarmonyOS API 24–26 first-use Pending-Promise consent invariants:
    // NEVER treat `startVpnExtensionAbility()` resolution as tunnel readiness.
    // Readiness (`easytier.vpnReady` with live `tunFd`) is emitted ONLY when
    // `EasyTierVpnExtensionAbility` publishes `kind === 'ready'` after `VpnConnection.create()`
    // returns `tunFd > 0` and socket/process protection succeeds.
    const capturedGen = this.activeGeneration;
    const timer = setTimeout((): void => {
      const pending = this.pendingStart;
      if (pending !== undefined && pending.generation === capturedGen && !this.disposed) {
        this.pendingStart = undefined;
        logWarn(`VPN extension did not confirm TUN within ${timeoutMs}ms (attempt=${attemptId})`);
        const errEv: HostVpnErrorEvent = {
          instanceId: payload.instanceId,
          attemptId,
          generation: capturedGen,
          message: 'System VPN authorization or TUN creation timed out',
        };
        this.surface.send('easytier.vpnError', errEv);
      }
    }, timeoutMs);

    this.pendingStart = {
      instanceId: payload.instanceId,
      attemptId,
      generation: capturedGen,
      timer,
    };

    try {
      await vpnExtension.startVpnExtensionAbility(want);
      logInfo(
        `startVpnExtensionAbility dispatched instance=${payload.instanceId} attempt=${attemptId} gen=${capturedGen}; awaiting TUN fd from extension`,
      );
    } catch (err) {
      const pending = this.pendingStart;
      if (pending !== undefined && pending.generation === capturedGen) {
        this.clearPendingStart();
      }
      const msg = describeError(err as Error);
      logError(`startVpnExtensionAbility failed: ${msg}`);
      if (!this.disposed) {
        const errEv: HostVpnErrorEvent = {
          instanceId: payload.instanceId,
          attemptId,
          generation: capturedGen,
          message: msg,
        };
        this.surface.send('easytier.vpnError', errEv);
      }
      throw new Error(msg);
    }
  }

  private async handleVpnStop(payload: VpnStopPayload): Promise<void> {
    this.clearPendingStart();
    this.activeGeneration = Math.max(this.activeGeneration + 1, payload.generation ?? 0);
    const stopParams: Record<string, Object> = {};
    stopParams['action'] = 'stop';
    stopParams['generation'] = this.activeGeneration;
    const stopWant = this.buildVpnWant(stopParams);
    try {
      await vpnExtension.stopVpnExtensionAbility(stopWant);
    } catch (err) {
      logWarn(`stopVpnExtensionAbility warning: ${describeError(err as Error)}`);
    }
    await this.stopLiveViewAndBackground();
  }

  private async handleClearFence(): Promise<void> {
    this.clearPendingStart();
    try {
      await vpnExtension.stopVpnExtensionAbility(this.buildVpnWant());
    } catch (err) {
      logWarn(`vpnClearFence stop warning: ${describeError(err as Error)}`);
    }
    await this.stopLiveViewAndBackground();
  }

  private async handleLiveView(payload: LiveViewPayload): Promise<void> {
    if (!payload.active) {
      await this.stopLiveViewAndBackground();
      return;
    }

    await this.ensureBackgroundRunning();

    const title = payload.title && payload.title.length > 0 ? payload.title : 'EasyTier';
    const ipPart = payload.virtualIp ? `${payload.virtualIp} · ` : '';
    const ratePart = `↓ ${formatRateBps(payload.rxBps ?? 0)}  ↑ ${formatRateBps(payload.txBps ?? 0)}`;
    const statusText = payload.reconnecting
      ? '重连中…'
      : (payload.degraded ? `${ipPart}降级 · ${ratePart}` : `${ipPart}${ratePart}`);

    try {
      const req: notificationManager.NotificationRequest = {
        id: LIVE_VIEW_NOTIFICATION_ID,
        notificationSlotType: notificationManager.SlotType.LIVE_VIEW,
        isOngoing: true,
        isUnremovable: false,
        content: {
          notificationContentType: notificationManager.ContentType.NOTIFICATION_CONTENT_BASIC_TEXT,
          normal: {
            title: `EasyTier · ${title}`,
            text: statusText,
          },
        },
      };
      await notificationManager.publish(req);
    } catch (err) {
      logWarn(`LiveView notification publish failed: ${describeError(err as Error)}`);
    }
  }

  private async ensureBackgroundRunning(): Promise<void> {
    if (this.backgroundRunning) {
      return;
    }
    try {
      const info: wantAgent.WantAgentInfo = {
        wants: [
          {
            bundleName: this.context.applicationInfo.name,
            abilityName: 'EntryAbility',
          },
        ],
        actionType: wantAgent.OperationType.START_ABILITY,
        requestCode: 0,
        actionFlags: [wantAgent.WantAgentFlags.UPDATE_PRESENT_FLAG],
      };
      const agent = await wantAgent.getWantAgent(info);
      await backgroundTaskManager.startBackgroundRunning(
        this.context,
        backgroundTaskManager.BackgroundMode.DATA_TRANSFER,
        agent,
      );
      this.backgroundRunning = true;
    } catch (err) {
      logWarn(`startBackgroundRunning(DATA_TRANSFER) skipped: ${describeError(err as Error)}`);
    }
  }

  private async stopLiveViewAndBackground(): Promise<void> {
    try {
      await notificationManager.cancel(LIVE_VIEW_NOTIFICATION_ID);
    } catch {}
    if (this.backgroundRunning) {
      try {
        await backgroundTaskManager.stopBackgroundRunning(this.context);
      } catch {}
      this.backgroundRunning = false;
    }
  }

  private async handleQrScan(): Promise<string> {
    const options: scanBarcode.ScanOptions = {
      scanTypes: [scanCore.ScanType.QR_CODE],
      enableMultiMode: false,
      enableAlbum: true,
    };
    const result = await scanBarcode.startScanForResult(this.context, options);
    const scanned = (result?.originalValue ?? '').trim();
    if (scanned.length > 0 && !this.disposed) {
      const ev: HostTextReply = { text: scanned };
      this.surface.send('easytier.qrScanResult', ev);
    }
    return scanned;
  }

  private async handleKnockShare(payload: KnockSharePayload): Promise<void> {
    const text = (payload.payload ?? '').trim();
    if (text.length === 0) {
      throw new Error('empty knockShare payload');
    }
    this.knockSharePayload = text;
    if (!this.knockShareRegistered) {
      try {
        harmonyShare.on('knockShare', this.onKnockShare);
        this.knockShareRegistered = true;
      } catch (err) {
        logWarn(`harmonyShare.on('knockShare') unavailable, opening systemShare sheet: ${describeError(err as Error)}`);
      }
    }
    try {
      const sharedData = new systemShare.SharedData({
        utd: utd.UniformDataType.PLAIN_TEXT,
        content: text,
        title: 'EasyTier Config',
      });
      const controller = new systemShare.ShareController(sharedData);
      await controller.show(this.context, {
        previewMode: systemShare.SharePreviewMode.DEFAULT,
        selectionMode: systemShare.SelectionMode.SINGLE,
      });
    } catch (err) {
      logWarn(`systemShare controller.show warning: ${describeError(err as Error)}`);
    }
  }

  private unregisterKnockShare(): void {
    if (this.knockShareRegistered) {
      try {
        harmonyShare.off('knockShare', this.onKnockShare);
      } catch {}
      this.knockShareRegistered = false;
    }
    this.knockSharePayload = '';
  }

  private async listInstalledApps(): Promise<InstalledAppInfo[]> {
    // Public HarmonyOS SDK restricts enumerating third-party installed bundles; verify
    // self bundle visibility and let the Rust UI fall back to curated/manual bundle IDs.
    try {
      const selfInfo: bundleManager.BundleInfo = await bundleManager.getBundleInfoForSelf(
        bundleManager.BundleFlag.GET_BUNDLE_INFO_WITH_APPLICATION,
      );
      logInfo(`bundleManager self bundle verified: ${selfInfo.name}`);
    } catch (err) {
      logWarn(`bundleManager.getBundleInfoForSelf warning: ${describeError(err as Error)}`);
    }
    return [];
  }
}

/**
 * Convenience helper attaching all EasyTier host handlers to an `NshSurface`.
 * Returns a cleanup callback to invoke from `aboutToDisappear()`.
 */
export function attachEasyTierHostBridge(
  surface: NshSurface,
  context: common.UIAbilityContext,
): () => void {
  const provider = new EasyTierHostProvider(surface, context);
  provider.attach();
  return (): void => {
    provider.detach();
  };
}
