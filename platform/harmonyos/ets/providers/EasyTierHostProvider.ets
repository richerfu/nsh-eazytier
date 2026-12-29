/**
 * HarmonyOS / OpenHarmony `NshSurface` host bridge for EasyTier (`platform/harmonyos/ets/providers/EasyTierHostProvider.ets`).
 *
 * Bridges every Rust `host_post` / `on_host_event` contract defined in
 * `src/platform/harmonyos.rs` and `src/state/store.rs` to HarmonyOS Stage-Model kits:
 * - `easytier.vpnStart`      -> `vpnExtension.startVpnExtensionAbility` (`EasyTierVpnExtensionAbility`)
 * - `easytier.vpnStop`       -> `vpnExtension.stopVpnExtensionAbility` + `VpnContinuousTask.stop()`
 * - `easytier.vpnReconnect`  -> re-dispatches updated config to `:vpn`
 * - `easytier.vpnClearFence` -> Residual extension teardown (no-op when a VPN session is active/starting)
 * - `easytier.liveView`      -> updates live network title/rates for `VpnContinuousTask` (and starts/stops
 *                               `dataTransfer` continuous task cleanly for `no_tun` userspace mode too)
 * - `easytier.qrScan`        -> `@kit.ScanKit` (`scanBarcode.startScanForResult`) -> emits `easytier.qrScanResult`
 * - `easytier.knockShare`    -> `@kit.ShareKit` (`systemShare` / `harmonyShare` knockShare)
 * - `easytier.antiPeep`      <- `dlpAntiPeep` onlooker sensor observer (pushes `{ active: boolean }`)
 * - `easytier.vpnConnecting` <- `:vpn` entered DHCP/TUN setup (`Authorizing -> Connecting`)
 * - `easytier.vpnReady`      <- `:vpn` confirmed `tunFd > 0` + `protectProcessNet()` + native attach -> starts
 *                               `Paws`-aligned `VpnContinuousTask` (`startBackgroundRunning(['dataTransfer'])` +
 *                               `NOTIFICATION_CONTENT_SYSTEM_LIVE_VIEW` `typeCode: 8` + `downloadTemplate` + `30s` refresh)
 * - `easytier.vpnTelemetry`  <- 1Hz `RunningInstanceInfo` JSON telemetry from `:vpn` (also feeds real cumulative
 *                               byte counters & speeds into `VpnContinuousTask`)
 * - `easytier.vpnStopped`    <- Explicit `:vpn` extension teardown -> stops `VpnContinuousTask`
 * - `easytier.vpnError`      <- Explicit denial (`VpnObserver` API 26+), extension failure, or timeout -> stops `VpnContinuousTask`
 * - `easytier.importConfig`  <- Incoming `easytier://v1/...?autoconnect=1` or shared TOML payload
 */

import { AbilityLifecycleCallback, bundleManager, common, UIAbility, Want } from '@kit.AbilityKit';
import { backgroundTaskManager } from '@kit.BackgroundTasksKit';
import { BusinessError, commonEventManager, deviceInfo } from '@kit.BasicServicesKit';
import { vpnExtension } from '@kit.NetworkKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { scanBarcode, scanCore } from '@kit.ScanKit';
import { harmonyShare, systemShare } from '@kit.ShareKit';
import { uniformTypeDescriptor as utd } from '@kit.ArkData';
import { window, promptAction } from '@kit.ArkUI';
import { NshHostReply, NshSurface } from '@nsh/harmonyos';
import { EasyTierTrafficSnapshot, vpnContinuousTask } from '../vpnability/VpnContinuousTask';

const LOG_DOMAIN: number = 0x9527;
const LOG_TAG: string = 'EasyTierHostBridge';
const VPN_ABILITY_NAME: string = 'EasyTierVpnExtensionAbility';
const VPN_STATE_COMMON_EVENT: string = 'com.eazytier.eazytier.event.VPN_STATE';

interface PairPawsRequest { offer: string; }

interface VpnStartPayload {
  instanceId: string;
  attemptId: string;
  generation: number;
  timeoutSecs?: number;
  networkName?: string;
  splitMode?: 'off' | 'blacklist' | 'whitelist';
  splitApps?: string[];
  tomlConfig?: string;
  dhcp?: boolean;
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
  kind: 'connecting' | 'ready' | 'telemetry' | 'error' | 'stopped';
  instanceId: string;
  attemptId: string;
  generation: number;
  tunFd: number;
  engineMode?: string;
  mtu?: number;
  virtualIpv4?: string;
  message?: string;
  telemetryJson?: string;
}

interface TelemetryPeerBytes {
  rx_bytes?: number;
  tx_bytes?: number;
}

interface TelemetryTrafficProbe {
  rx_bps?: number;
  tx_bps?: number;
  peers?: TelemetryPeerBytes[];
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
  dhcp: boolean;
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
  restricted: boolean;
  reason?: string;
}

interface HostAntiPeepEvent {
  active: boolean;
}

interface HostImportConfigEvent {
  uri?: string;
  toml?: string;
  autoconnect: boolean;
}

interface HostVpnConnectingEvent {
  instanceId: string;
  attemptId: string;
  generation: number;
}

interface HostVpnReadyEvent {
  instanceId: string;
  attemptId: string;
  generation: number;
  tunFd: number;
  engineMode: string;
  virtualIpv4?: string;
  telemetryJson?: string;
}

interface HostVpnTelemetryEvent {
  instanceId: string;
  attemptId: string;
  generation: number;
  engineMode: string;
  telemetryJson: string;
}

interface HostVpnStoppedEvent {
  instanceId: string;
  attemptId: string;
  generation: number;
  message: string;
}

interface HostVpnErrorEvent {
  instanceId: string;
  attemptId: string;
  generation: number;
  message: string;
}

class HostAbilityLifecycleCallback extends AbilityLifecycleCallback {
  private readonly onForegroundCb: () => void;
  private readonly onBackgroundCb: () => void;

  constructor(onForegroundCb: () => void, onBackgroundCb: () => void) {
    super();
    this.onForegroundCb = onForegroundCb;
    this.onBackgroundCb = onBackgroundCb;
  }

  public onAbilityCreate(_ability: UIAbility): void {}
  public onWindowStageCreate(_ability: UIAbility, _windowStage: window.WindowStage): void {}
  public onWindowStageActive(_ability: UIAbility, _windowStage: window.WindowStage): void {}
  public onWindowStageInactive(_ability: UIAbility, _windowStage: window.WindowStage): void {}
  public onWindowStageDestroy(_ability: UIAbility, _windowStage: window.WindowStage): void {}
  public onAbilityDestroy(_ability: UIAbility): void {}
  public onAbilityContinue(_ability: UIAbility): void {}

  public onAbilityForeground(_ability: UIAbility): void {
    this.onForegroundCb();
  }

  public onAbilityBackground(_ability: UIAbility): void {
    this.onBackgroundCb();
  }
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

/**
 * Stateful HarmonyOS host provider bridging `NshSurface` events to native HarmonyOS kits,
 * coordinating cross-process `:vpn` EasyTier lifecycle & 1Hz telemetry with
 * `EasyTierVpnExtensionAbility`, and managing the `Paws`-aligned `VpnContinuousTask`.
 */
export class EasyTierHostProvider {
  private readonly surface: NshSurface;
  private readonly context: common.UIAbilityContext;
  private activeGeneration: number = 0;
  private knockSharePayload: string = '';
  private knockShareRegistered: boolean = false;
  private disposed: boolean = false;
  private isForeground: boolean = true;
  private vpnSessionActive: boolean = false;
  private connectedVpnInstanceId: string = '';
  private liveViewActiveNonTun: boolean = false;
  private lifecycleCallbackId: number = -1;
  private pendingStart?: PendingVpnStartAttempt;
  private vpnStateSubscriber?: commonEventManager.CommonEventSubscriber;
  private vpnObserver?: vpnExtension.VpnObserver;
  private cachedTraffic: EasyTierTrafficSnapshot = {
    downloadBytes: 0,
    uploadBytes: 0,
    downloadSpeed: 0,
    uploadSpeed: 0,
    networkTitle: 'EasyTier',
  };
  private lastTrafficSampleAtMs: number = 0;

  private readonly onVpnAuthResult = (authorized: boolean): void => {
    if (this.disposed || authorized) {
      return;
    }
    const pending = this.pendingStart;
    if (pending !== undefined) {
      this.clearPendingStart();
      this.vpnSessionActive = false;
      this.connectedVpnInstanceId = '';
      const errEvent: HostVpnErrorEvent = {
        instanceId: pending.instanceId,
        attemptId: pending.attemptId,
        generation: pending.generation,
        message: 'User denied system VPN authorization',
      };
      logWarn(`VpnObserver reported authorization denied attempt=${pending.attemptId}`);
      this.surface.send('easytier.vpnError', errEvent);
      this.stopContinuousTaskProtection();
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
    this.isForeground = true;
    this.subscribeVpnStateEvents();
    this.attachVpnObserverIfSupported();
    this.registerAbilityLifecycle();

    this.surface.handle('easytier.pairPaws', (data: string | number | boolean | object | null, reply: NshHostReply): void => {
      const request = data as PairPawsRequest;
      const want: Want = {
        bundleName: 'com.richerfu.paws', abilityName: 'EntryAbility',
        parameters: { pawsMeshOffer: request.offer }
      };
      this.context.startAbility(want).then((): void => {
        const ok: HostOkReply = { ok: true };
        reply.resolve(ok);
      }).catch((): void => {
        promptAction.showToast({ message: '请先安装或更新 Paws' });
        reply.reject('Unable to open Paws');
      });
    });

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

    this.surface.handle('easytier.vpnReconnect', (data: string | number | boolean | object | null, reply: NshHostReply): void => {
      const payload = (data ?? {}) as VpnStartPayload;
      this.handleVpnStart(payload)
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
          const res: HostAppsReply = {
            apps,
            restricted: true,
            reason: 'harmonyos_sandbox',
          };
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
    this.vpnSessionActive = false;
    this.connectedVpnInstanceId = '';
    this.liveViewActiveNonTun = false;
    this.clearPendingStart();
    this.unsubscribeVpnStateEvents();
    this.detachVpnObserver();
    this.unregisterAbilityLifecycle();

    const names: string[] = [
      'easytier.pairPaws',
      'easytier.vpnStart',
      'easytier.vpnStop',
      'easytier.vpnReconnect',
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
    this.stopContinuousTaskProtection();
    logInfo('EasyTierHostProvider detached');
  }

  public pushAntiPeepStatus(active: boolean): void {
    if (!this.disposed) {
      const ev: HostAntiPeepEvent = { active };
      this.surface.send('easytier.antiPeep', ev);
    }
  }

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

  private registerAbilityLifecycle(): void {
    try {
      const cb = new HostAbilityLifecycleCallback(
        (): void => {
          this.isForeground = true;
          if (!this.disposed && this.hasEstablishedTunnel() && !vpnContinuousTask.isActive()) {
            logInfo('EntryAbility returned to foreground with active VPN; restoring continuous task protection');
            this.startContinuousTaskProtection();
          }
        },
        (): void => {
          this.isForeground = false;
        },
      );
      this.lifecycleCallbackId = this.context.getApplicationContext().on('abilityLifecycle', cb);
    } catch (err) {
      logWarn(`abilityLifecycle registration unavailable: ${describeError(err as Error)}`);
    }
  }

  private unregisterAbilityLifecycle(): void {
    if (this.lifecycleCallbackId >= 0) {
      const id = this.lifecycleCallbackId;
      this.lifecycleCallbackId = -1;
      try {
        this.context.getApplicationContext().off('abilityLifecycle', id);
      } catch {}
    }
  }

  private hasEstablishedTunnel(): boolean {
    return this.connectedVpnInstanceId.length > 0 || this.liveViewActiveNonTun;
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

  private updateTrafficFromTelemetryJson(rawJson: string): void {
    try {
      const probe = JSON.parse(rawJson) as TelemetryTrafficProbe;
      const rxSpeed = typeof probe.rx_bps === 'number' && Number.isFinite(probe.rx_bps)
        ? Math.max(0, probe.rx_bps)
        : this.cachedTraffic.downloadSpeed;
      const txSpeed = typeof probe.tx_bps === 'number' && Number.isFinite(probe.tx_bps)
        ? Math.max(0, probe.tx_bps)
        : this.cachedTraffic.uploadSpeed;

      let peerRxBytes = 0;
      let peerTxBytes = 0;
      if (probe.peers && Array.isArray(probe.peers)) {
        for (let i = 0; i < probe.peers.length; i++) {
          const p = probe.peers[i];
          if (typeof p.rx_bytes === 'number' && Number.isFinite(p.rx_bytes)) {
            peerRxBytes += Math.max(0, p.rx_bytes);
          }
          if (typeof p.tx_bytes === 'number' && Number.isFinite(p.tx_bytes)) {
            peerTxBytes += Math.max(0, p.tx_bytes);
          }
        }
      }

      const nowMs = Date.now();
      const dtSecs = this.lastTrafficSampleAtMs > 0
        ? Math.max(0, Math.min(10, (nowMs - this.lastTrafficSampleAtMs) / 1000))
        : 0;
      this.lastTrafficSampleAtMs = nowMs;

      this.cachedTraffic = {
        downloadBytes: Math.max(
          this.cachedTraffic.downloadBytes + Math.round(rxSpeed * dtSecs),
          peerRxBytes,
        ),
        uploadBytes: Math.max(
          this.cachedTraffic.uploadBytes + Math.round(txSpeed * dtSecs),
          peerTxBytes,
        ),
        downloadSpeed: rxSpeed,
        uploadSpeed: txSpeed,
        networkTitle: this.cachedTraffic.networkTitle,
      };
    } catch {}
  }

  private resetTrafficCounters(networkTitle?: string): void {
    this.lastTrafficSampleAtMs = 0;
    this.cachedTraffic = {
      downloadBytes: 0,
      uploadBytes: 0,
      downloadSpeed: 0,
      uploadSpeed: 0,
      networkTitle: (networkTitle && networkTitle.trim().length > 0)
        ? networkTitle.trim()
        : this.cachedTraffic.networkTitle,
    };
  }

  private startContinuousTaskProtection(): void {
    if (this.disposed || !this.hasEstablishedTunnel()) {
      return;
    }
    vpnContinuousTask
      .start(
        this.context,
        (): EasyTierTrafficSnapshot => this.cachedTraffic,
        (info: backgroundTaskManager.ContinuousTaskCancelInfo): void => {
          // Align 1:1 with Paws (`VpnPlugin.ets:1001-1018`):
          // DATA_TRANSFER is scheduler protection, NOT the owner of the system VPN.
          // HarmonyOS can cancel it for 10-minute low throughput while `:vpn` and `vpn-tun`
          // stay healthy — keep the tunnel alive and re-acquire cleanly when appropriate!
          hilog.warn(
            LOG_DOMAIN,
            LOG_TAG,
            'continuous task protection ended; VPN remains active reason=%{public}d detail=%{public}s',
            info.reason,
            info.detailedReason === undefined ? '' : info.detailedReason.toString(),
          );
          if (!this.disposed && this.hasEstablishedTunnel() && this.isForeground) {
            setTimeout((): void => {
              if (!this.disposed && this.hasEstablishedTunnel() && this.isForeground) {
                this.startContinuousTaskProtection();
              }
            }, 250);
          }
        },
      )
      .catch((err: Error): void => {
        logError(`continuous VPN task start failed: ${describeError(err)}`);
      });
  }

  private stopContinuousTaskProtection(): void {
    vpnContinuousTask.stop().catch((err: Error): void => {
      logWarn(`continuous VPN task stop warning: ${describeError(err)}`);
    });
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

    if (ev.kind === 'connecting') {
      this.vpnSessionActive = true;
      logInfo(`extension entered connecting phase instance=${ev.instanceId} gen=${ev.generation}`);
      const connEv: HostVpnConnectingEvent = {
        instanceId: ev.instanceId,
        attemptId: ev.attemptId,
        generation: ev.generation,
      };
      this.surface.send('easytier.vpnConnecting', connEv);
      return;
    }

    if (ev.kind === 'ready') {
      this.vpnSessionActive = true;
      this.connectedVpnInstanceId = ev.instanceId;
      this.clearPendingStart();
      if (ev.telemetryJson && ev.telemetryJson.length > 2) {
        this.updateTrafficFromTelemetryJson(ev.telemetryJson);
      }
      logInfo(
        `extension confirmed TUN ready instance=${ev.instanceId} attempt=${ev.attemptId} fd=${ev.tunFd} ip=${ev.virtualIpv4 ?? ''} mode=${ev.engineMode ?? 'extension-embedded'}`,
      );
      const readyEv: HostVpnReadyEvent = {
        instanceId: ev.instanceId,
        attemptId: ev.attemptId,
        generation: ev.generation,
        tunFd: ev.tunFd,
        engineMode: ev.engineMode ?? 'extension-embedded',
        virtualIpv4: ev.virtualIpv4,
        telemetryJson: ev.telemetryJson,
      };
      this.surface.send('easytier.vpnReady', readyEv);
      // Start Paws-aligned `dataTransfer` continuous task ONLY once `:vpn` confirms tunnel ready!
      this.startContinuousTaskProtection();
      return;
    }

    if (ev.kind === 'telemetry') {
      if (ev.telemetryJson && ev.telemetryJson.length > 2) {
        this.updateTrafficFromTelemetryJson(ev.telemetryJson);
        const telemetryEv: HostVpnTelemetryEvent = {
          instanceId: ev.instanceId,
          attemptId: ev.attemptId,
          generation: ev.generation,
          engineMode: ev.engineMode ?? 'extension-embedded',
          telemetryJson: ev.telemetryJson,
        };
        this.surface.send('easytier.vpnTelemetry', telemetryEv);
      }
      return;
    }

    if (ev.kind === 'error') {
      this.vpnSessionActive = false;
      this.connectedVpnInstanceId = '';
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
      this.stopContinuousTaskProtection();
      return;
    }

    if (ev.kind === 'stopped') {
      this.vpnSessionActive = false;
      this.connectedVpnInstanceId = '';
      this.clearPendingStart();
      const reason = ev.message ?? 'stopped';
      logInfo(`extension confirmed VPN stopped instance=${ev.instanceId} (${reason})`);
      const stoppedEv: HostVpnStoppedEvent = {
        instanceId: ev.instanceId,
        attemptId: ev.attemptId,
        generation: ev.generation,
        message: reason,
      };
      this.surface.send('easytier.vpnStopped', stoppedEv);
      this.stopContinuousTaskProtection();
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
    const timeoutMs = Math.max(15000, (payload.timeoutSecs ?? 60) * 1000);
    this.resetTrafficCounters(payload.networkName);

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

    // Preserve empty `virtualIpv4` for DHCP profiles so `:vpn` negotiates the real DHCP IP
    // before creating `vpn-tun` (never substitute a fake static IP!).
    const rawV4 = (payload.virtualIpv4 ?? '').trim();
    const isDhcp = payload.dhcp === true || rawV4.length === 0;

    const tunRequest: TunRequestPayload = {
      instanceId: payload.instanceId,
      attemptId,
      generation: this.activeGeneration,
      dhcp: isDhcp,
      virtualIpv4: isDhcp ? '' : rawV4,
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
    // NEVER treat `startVpnExtensionAbility()` resolution as tunnel readiness, and
    // NEVER start `VpnContinuousTask` until `:vpn` confirms `kind === 'ready'`.
    const capturedGen = this.activeGeneration;
    const timer = setTimeout((): void => {
      const pending = this.pendingStart;
      if (pending !== undefined && pending.generation === capturedGen && !this.disposed) {
        this.pendingStart = undefined;
        this.vpnSessionActive = false;
        this.connectedVpnInstanceId = '';
        logWarn(`VPN extension did not confirm TUN within ${timeoutMs}ms (attempt=${attemptId})`);
        const errEv: HostVpnErrorEvent = {
          instanceId: payload.instanceId,
          attemptId,
          generation: capturedGen,
          message: 'System VPN authorization or TUN creation timed out',
        };
        this.surface.send('easytier.vpnError', errEv);
        this.stopContinuousTaskProtection();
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
        `startVpnExtensionAbility dispatched instance=${payload.instanceId} attempt=${attemptId} gen=${capturedGen} dhcp=${isDhcp}; awaiting TUN ready from :vpn`,
      );
    } catch (err) {
      const pending = this.pendingStart;
      if (pending !== undefined && pending.generation === capturedGen) {
        this.clearPendingStart();
      }
      this.vpnSessionActive = false;
      this.connectedVpnInstanceId = '';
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
      this.stopContinuousTaskProtection();
      throw new Error(msg);
    }
  }

  private async handleVpnStop(payload: VpnStopPayload): Promise<void> {
    this.vpnSessionActive = false;
    this.connectedVpnInstanceId = '';
    this.liveViewActiveNonTun = false;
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
    await vpnContinuousTask.stop().catch((err: Error): void => {
      logWarn(`continuous VPN task stop warning: ${describeError(err)}`);
    });
  }

  private async handleClearFence(): Promise<void> {
    if (this.vpnSessionActive || this.pendingStart !== undefined || this.connectedVpnInstanceId.length > 0) {
      logWarn('ignoring easytier.vpnClearFence while an active/starting VPN session is live');
      return;
    }
    this.clearPendingStart();
    try {
      await vpnExtension.stopVpnExtensionAbility(this.buildVpnWant());
    } catch (err) {
      logWarn(`vpnClearFence stop warning: ${describeError(err as Error)}`);
    }
    await vpnContinuousTask.stop().catch((): void => {});
  }

  private async handleLiveView(payload: LiveViewPayload): Promise<void> {
    if (!payload.active) {
      this.liveViewActiveNonTun = false;
      await vpnContinuousTask.stop().catch((err: Error): void => {
        logWarn(`continuous VPN task stop on liveView=false warning: ${describeError(err)}`);
      });
      return;
    }

    const title = (payload.title && payload.title.trim().length > 0)
      ? payload.title.trim()
      : this.cachedTraffic.networkTitle;
    const rxSpeed = typeof payload.rxBps === 'number' && Number.isFinite(payload.rxBps)
      ? Math.max(0, payload.rxBps)
      : this.cachedTraffic.downloadSpeed;
    const txSpeed = typeof payload.txBps === 'number' && Number.isFinite(payload.txBps)
      ? Math.max(0, payload.txBps)
      : this.cachedTraffic.uploadSpeed;

    // Update cached network title & instantaneous rates for `VpnContinuousTask`'s SYSTEM_LIVE_VIEW.
    const nowMs = Date.now();
    const dtSecs = this.lastTrafficSampleAtMs > 0
      ? Math.max(0, Math.min(30, (nowMs - this.lastTrafficSampleAtMs) / 1000))
      : 0;
    if (this.connectedVpnInstanceId.length === 0) {
      // Userspace `no_tun` mode: accumulate estimated bytes from liveView rate samples.
      this.lastTrafficSampleAtMs = nowMs;
      this.cachedTraffic = {
        downloadBytes: this.cachedTraffic.downloadBytes + Math.round(rxSpeed * dtSecs),
        uploadBytes: this.cachedTraffic.uploadBytes + Math.round(txSpeed * dtSecs),
        downloadSpeed: rxSpeed,
        uploadSpeed: txSpeed,
        networkTitle: title,
      };
      this.liveViewActiveNonTun = true;
      if (!vpnContinuousTask.isActive()) {
        this.startContinuousTaskProtection();
      } else {
        vpnContinuousTask.refreshProgress();
      }
      return;
    }

    this.cachedTraffic = {
      downloadBytes: this.cachedTraffic.downloadBytes,
      uploadBytes: this.cachedTraffic.uploadBytes,
      downloadSpeed: rxSpeed > 0 ? rxSpeed : this.cachedTraffic.downloadSpeed,
      uploadSpeed: txSpeed > 0 ? txSpeed : this.cachedTraffic.uploadSpeed,
      networkTitle: title,
    };
    if (!vpnContinuousTask.isActive()) {
      this.startContinuousTaskProtection();
    } else {
      vpnContinuousTask.refreshProgress();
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
