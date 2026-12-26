/**
 * HarmonyOS / OpenHarmony Stage-Model VpnExtensionAbility host for EasyTier (`com.eazytier.eazytier`).
 *
 * Staged automatically by `nsh-platform-harmonyos 0.11.0` via `nsh.json`:
 *   "harmonyos": {
 *     "extensionAbilities": [{
 *       "name": "EasyTierVpnExtensionAbility",
 *       "srcEntry": "./ets/vpnability/EasyTierVpnExtensionAbility.ets",
 *       "srcFile": "platform/harmonyos/ets/vpnability/EasyTierVpnExtensionAbility.ets",
 *       "type": "vpn",
 *       "exported": false
 *     }]
 *   }
 *
 * Self-contained single-file ArkTS module (no relative sibling imports) so
 * `nsh package --target harmonyos` stages it cleanly into `entry/src/main/ets/`.
 *
 * Architecture — Zero External `.har` Required:
 * - `libnsh_platform_harmonyos.so` already links `easytier-gui-core` with real
 *   upstream **EasyTier `v2.7.2`** (`EmbeddedEasyTierDriver` + exported C-ABI symbols
 *   `easytier_gui_attach_tun_fd`, `easytier_gui_start_instance`, `easytier_gui_stop_instance`,
 *   `easytier_gui_register_socket_protector`).
 * - Once `VpnConnection.create(vpnConfig)` returns the live HarmonyOS `tunFd: number` and
 *   `VpnConnection.protectProcessNet()` / per-socket `protect(fd)` succeeds:
 *   1. If an in-process native bridge (`registerEasyTierNativeBridge` / `registerEasyTierOhrsBridge`)
 *      is registered in the extension process, it attaches `tunFd` and starts EasyTier directly.
 *   2. It ALWAYS publishes a bundle-scoped `commonEventManager` event (`EASYTIER_VPN_STATE_EVENT`)
 *      carrying `{ kind: 'ready', instanceId, attemptId, generation, tunFd, engineMode, mtu, virtualIpv4 }`
 *      to `EasyTierHostProvider` in `EntryAbility`, which emits `easytier.vpnReady` into Rust
 *      `src/platform/harmonyos.rs` -> `EmbeddedEasyTierDriver::attach_tun_fd(id, tunFd)`.
 *
 * Engineering invariants preserved from `EasyTier-ArkTS`, `h-openconnect`, and `harmonyos-simulator-vpn`:
 * 1. Descriptor-free VPN bootstrap Want & API 24+ `myParams` wrapper support.
 * 2. Pending-Promise guard: NEVER publish `ready` before `VpnConnection.create()` returns a
 *    valid `tunFd > 0` (or `noTun` userspace smoltcp mode is explicitly requested) and
 *    socket/process protection completes.
 * 3. Per-socket `VpnConnection.protect(fd)` loop prevention + fail-stop + API 22+ `protectProcessNet()`.
 * 4. Magic DNS (`100.100.100.101/32`) route injection + API 22+ app split-tunnel
 *    (`blockedApplications` / `trustedApplications`) compatibility quirk.
 * 5. Serialized FIFO command queue + monotonic `generation` + 500ms route stability
 *    debounce + TUN-preserving soft-restart + 3-retry rollback.
 */

import { Want } from '@kit.AbilityKit';
import { BusinessError, commonEventManager, deviceInfo } from '@kit.BasicServicesKit';
import { connection, vpnExtension, VpnExtensionAbility } from '@kit.NetworkKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const LOG_DOMAIN: number = 0x9527;
const LOG_TAG: string = 'EasyTierVpnExt';

/**
 * Bundle-scoped HarmonyOS CommonEvent emitted by `EasyTierVpnExtensionAbility`
 * (`:vpn` extension process) to `EasyTierHostProvider` (`EntryAbility` UI process).
 * Restricted to `this.context.applicationInfo.name` (`com.eazytier.eazytier`) on both
 * publish and subscribe sides.
 */
export const EASYTIER_VPN_STATE_EVENT: string = 'com.eazytier.eazytier.event.VPN_STATE';

const MAGIC_DNS_ADDRESS: string = '100.100.100.101';
const DEFAULT_DNS_ADDRESS: string = '223.5.5.5';
const DEFAULT_TUN_MTU: number = 1380;
const MIN_TUN_MTU: number = 576;
const MAX_TUN_MTU: number = 1500;
const IPV4_FAMILY: number = 1;
const IPV6_FAMILY: number = 2;
const TUN_IFACE_NAME: string = 'vpn-tun';

const TUN_STABILITY_DEBOUNCE_MS: number = 500;
const TUN_RETRY_LIMIT: number = 3;
const TUN_RETRY_BASE_MS: number = 1000;
const PLATFORM_OP_TIMEOUT_MS: number = 30000;
const SYSTEM_PARAMS_NESTED_KEY: string = 'myParams';

export type SplitTunnelMode = 'off' | 'blacklist' | 'whitelist';
export type EasyTierEngineMode = 'embedded-native' | 'ohrs-har' | 'host-handoff' | 'userspace-smoltcp';

export interface EasyTierTunRequest {
  instanceId: string;
  attemptId: string;
  generation: number;
  virtualIpv4: string;
  ipv4Prefix: number;
  virtualIpv6?: string;
  ipv6Prefix?: number;
  mtu?: number;
  magicDns: boolean;
  enableExitNode: boolean;
  forceGlobal: boolean;
  noTun?: boolean;
  routes: string[];
  excludedRoutes?: string[];
  dnsAddresses?: string[];
  splitMode: SplitTunnelMode;
  splitApps: string[];
  tomlConfig?: string;
}

export interface ParsedCidr {
  address: string;
  prefix: number;
  family: number;
}

export interface TunBuildResult {
  vpnConfig: vpnExtension.VpnConfig;
  routeSignature: string;
  configSignature: string;
}

export interface EasyTierVpnStateEvent {
  kind: 'ready' | 'error' | 'stopped';
  instanceId: string;
  attemptId: string;
  generation: number;
  tunFd: number;
  engineMode: EasyTierEngineMode;
  mtu?: number;
  virtualIpv4?: string;
  message?: string;
}

/**
 * In-process native EasyTier bridge contract satisfied either by our built-in
 * `libnsh_platform_harmonyos.so` (`EmbeddedEasyTierDriver` / `easytier_gui_*` FFI)
 * or an optional external `easytier-ohrs` HAR.
 */
export interface EasyTierNativeBridge {
  initConfigStore?: (configRootDir: string) => boolean;
  startInstance?: (instanceId: string, tomlConfig: string) => Promise<boolean> | boolean;
  stopInstance?: (instanceId: string) => Promise<boolean> | boolean;
  setTunFd?: (instanceId: string, fd: number) => boolean;
  attachTunFd?: (instanceId: string, fd: number) => boolean;
  registerProtectCallback?: (cb: (fd: number) => Promise<void>) => void;
  clearProtectCallback?: () => void;
  drainLogLines?: () => string[];
  bridgeKind?: 'embedded-native' | 'ohrs-har';
}

/** Backwards-compatible alias for optional `easytier-ohrs` HAR consumers. */
export interface EasyTierOhrsBridge extends EasyTierNativeBridge {}

interface ProcessProtectVpnConnection {
  protectProcessNet?: () => Promise<void>;
}

let registeredNativeBridge: EasyTierNativeBridge | undefined = undefined;

/**
 * Registers an in-process native EasyTier bridge (`libnsh_platform_harmonyos.so` NAPI
 * wrapper or optional `easytier-ohrs` HAR) for direct extension-side TUN ownership.
 * When omitted, `EasyTierVpnExtensionAbility` hands the live `tunFd` cleanly back to
 * `EasyTierHostProvider` -> Rust `EmbeddedEasyTierDriver::attach_tun_fd()` via
 * `EASYTIER_VPN_STATE_EVENT` with zero external `.har` dependency.
 */
export function registerEasyTierNativeBridge(bridge: EasyTierNativeBridge): void {
  registeredNativeBridge = bridge;
}

export function clearEasyTierNativeBridge(): void {
  registeredNativeBridge = undefined;
}

export function registerEasyTierOhrsBridge(bridge: EasyTierOhrsBridge): void {
  registeredNativeBridge = bridge;
}

export function clearEasyTierOhrsBridge(): void {
  registeredNativeBridge = undefined;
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

function describeError(err: Error | BusinessError | Object | string | number | boolean | null | undefined): string {
  if (err instanceof Error) {
    return `${err.name}: ${err.message}`;
  }
  if (typeof err === 'string') {
    return err;
  }
  if (typeof err === 'number' || typeof err === 'boolean') {
    return err.toString();
  }
  if (!err) {
    return 'unknown error';
  }
  try {
    const json = JSON.stringify(err);
    return json && json !== '{}' ? json : err.toString();
  } catch {
    return String(err);
  }
}

function withTimeout<T>(operation: Promise<T>, timeoutMs: number, label: string): Promise<T> {
  return new Promise<T>((resolve: (value: T) => void, reject: (reason?: Object | string) => void): void => {
    let settled: boolean = false;
    const timer: number = setTimeout((): void => {
      if (!settled) {
        settled = true;
        reject(new Error(`${label} timed out after ${timeoutMs}ms`));
      }
    }, timeoutMs);
    operation.then((value: T): void => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        resolve(value);
      }
    }).catch((err: Error): void => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        reject(err);
      }
    });
  });
}

/**
 * Unwraps HarmonyOS API 24+ first-use VPN authorization `myParams` nesting
 * while remaining compatible with direct `want.parameters` delivery.
 */
function unwrapWantParameters(want?: Want): Record<string, Object> | undefined {
  const params = want?.parameters as Record<string, Object> | undefined;
  if (!params) {
    return undefined;
  }
  if (typeof params['attemptId'] === 'string' || typeof params['optionsJson'] === 'string') {
    return params;
  }
  const nested = params[SYSTEM_PARAMS_NESTED_KEY];
  if (typeof nested === 'object' && nested !== null && !Array.isArray(nested)) {
    return nested as Record<string, Object>;
  }
  return params;
}

function parseCidr(raw: string): ParsedCidr | undefined {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return undefined;
  }
  // Support EasyTier remapped notation `real->mapped` by taking the mapped target.
  const target = trimmed.includes('->') ? trimmed.split('->')[1].trim() : trimmed;
  const parts = target.split('/');
  const address = parts[0].trim();
  if (address.length === 0) {
    return undefined;
  }
  const isV6 = address.includes(':');
  const family = isV6 ? IPV6_FAMILY : IPV4_FAMILY;
  const maxPrefix = isV6 ? 128 : 32;
  const parsedPrefix = parts.length > 1 ? Number.parseInt(parts[1].trim(), 10) : maxPrefix;
  if (!Number.isFinite(parsedPrefix) || parsedPrefix < 0 || parsedPrefix > maxPrefix) {
    return undefined;
  }
  return { address, prefix: parsedPrefix, family };
}

function normalizeRouteStrings(rawRoutes: string[]): string[] {
  const unique: Set<string> = new Set<string>();
  for (let i = 0; i < rawRoutes.length; i++) {
    const parsed = parseCidr(rawRoutes[i]);
    if (parsed !== undefined) {
      unique.add(`${parsed.address}/${parsed.prefix}`);
    }
  }
  const sorted: string[] = [];
  unique.forEach((entry: string): void => {
    sorted.push(entry);
  });
  sorted.sort();
  return sorted;
}

/**
 * HarmonyOS API 22+ split-tunnel quirk (verified in `EasyTier-ArkTS` `TunConfigBuilder.ets`):
 * - On API < 22, explicitly include the app's own bundleName in blacklist so EasyTier's
 *   physical sockets bypass `vpn-tun` cleanly.
 * - On API >= 22, NetManager rejects or loops self-bundle entries; prepend `''` sentinel
 *   when building the list and rely on `VpnConnection.protect(fd)` + `protectProcessNet()`.
 */
export function buildSplitTunnelAppLists(
  splitMode: SplitTunnelMode,
  splitApps: string[],
  selfBundleName: string,
  sdkApiVersion: number = deviceInfo.sdkApiVersion,
): [string[], string[]] {
  const cleaned: string[] = [];
  const seen: Set<string> = new Set<string>();
  for (let i = 0; i < splitApps.length; i++) {
    const pkg = splitApps[i].trim();
    if (pkg.length > 0 && !seen.has(pkg)) {
      seen.add(pkg);
      cleaned.push(pkg);
    }
  }
  if (splitMode === 'whitelist') {
    return [[], cleaned];
  }
  const selfEntry = sdkApiVersion >= 22 ? '' : selfBundleName;
  const blocked: string[] = selfEntry.length > 0 ? [selfEntry] : [''];
  for (let i = 0; i < cleaned.length; i++) {
    if (cleaned[i] !== selfEntry) {
      blocked.push(cleaned[i]);
    }
  }
  return [blocked, []];
}

/**
 * Pure `TunConfigBuilder` producing classic `vpn-tun` `vpnExtension.VpnConfig`
 * with Magic DNS `100.100.100.101/32` route injection, exit-node gating,
 * MTU clamping, and API 22+ app split-tunnel lists.
 */
export function buildEasyTierVpnConfig(
  request: EasyTierTunRequest,
  selfBundleName: string,
  sdkApiVersion: number = deviceInfo.sdkApiVersion,
): TunBuildResult {
  const normalizedRoutes = normalizeRouteStrings(request.routes);
  const normalizedExcluded = normalizeRouteStrings(request.excludedRoutes ?? []);
  const routes: connection.RouteInfo[] = [];

  for (let i = 0; i < normalizedRoutes.length; i++) {
    const cidr = parseCidr(normalizedRoutes[i]);
    if (!cidr) {
      continue;
    }
    routes.push({
      interface: TUN_IFACE_NAME,
      destination: {
        address: { address: cidr.address, family: cidr.family },
        prefixLength: cidr.prefix,
      },
      gateway: {
        address: cidr.family === IPV6_FAMILY ? (request.virtualIpv6 ?? '::') : request.virtualIpv4,
        family: cidr.family,
      },
      hasGateway: true,
      isDefaultRoute: cidr.prefix === 0,
    });
  }

  for (let i = 0; i < normalizedExcluded.length; i++) {
    const cidr = parseCidr(normalizedExcluded[i]);
    if (!cidr) {
      continue;
    }
    routes.push({
      interface: TUN_IFACE_NAME,
      destination: {
        address: { address: cidr.address, family: cidr.family },
        prefixLength: cidr.prefix,
      },
      gateway: {
        address: cidr.family === IPV6_FAMILY ? '::' : '0.0.0.0',
        family: cidr.family,
      },
      hasGateway: false,
      isDefaultRoute: false,
    });
  }

  if (request.magicDns) {
    routes.push({
      interface: TUN_IFACE_NAME,
      destination: {
        address: { address: MAGIC_DNS_ADDRESS, family: IPV4_FAMILY },
        prefixLength: 32,
      },
      gateway: { address: request.virtualIpv4, family: IPV4_FAMILY },
      hasGateway: true,
      isDefaultRoute: false,
    });
  }

  if (request.enableExitNode && request.forceGlobal) {
    routes.push({
      interface: TUN_IFACE_NAME,
      destination: {
        address: { address: '0.0.0.0', family: IPV4_FAMILY },
        prefixLength: 0,
      },
      gateway: { address: request.virtualIpv4, family: IPV4_FAMILY },
      hasGateway: true,
      isDefaultRoute: true,
    });
  }

  const addresses: connection.LinkAddress[] = [
    {
      address: { address: request.virtualIpv4, family: IPV4_FAMILY },
      prefixLength: request.ipv4Prefix,
    },
  ];
  if (request.virtualIpv6 && request.virtualIpv6.trim().length > 0) {
    addresses.push({
      address: { address: request.virtualIpv6.trim(), family: IPV6_FAMILY },
      prefixLength: request.ipv6Prefix ?? 64,
    });
  }

  let mtu = request.mtu ?? DEFAULT_TUN_MTU;
  if (mtu < MIN_TUN_MTU) {
    mtu = MIN_TUN_MTU;
  } else if (mtu > MAX_TUN_MTU) {
    mtu = MAX_TUN_MTU;
  }

  const dnsAddresses: string[] | undefined = request.magicDns
    ? [MAGIC_DNS_ADDRESS]
    : (request.dnsAddresses && request.dnsAddresses.length > 0
      ? request.dnsAddresses
      : [DEFAULT_DNS_ADDRESS]);

  const splitLists = buildSplitTunnelAppLists(
    request.splitMode,
    request.splitApps,
    selfBundleName,
    sdkApiVersion,
  );
  const blockedApplications = splitLists[0];
  const trustedApplications = splitLists[1];

  const vpnConfig: vpnExtension.VpnConfig = {
    addresses,
    routes: routes.length > 0 ? routes : undefined,
    dnsAddresses,
    mtu,
    blockedApplications,
    trustedApplications,
  };

  const routeSig = JSON.stringify({
    routes: normalizedRoutes,
    excluded: normalizedExcluded,
    magicDns: request.magicDns,
    exit: request.enableExitNode && request.forceGlobal,
  });
  const configSig = JSON.stringify({
    ip: `${request.virtualIpv4}/${request.ipv4Prefix}`,
    ip6: request.virtualIpv6 ?? '',
    mtu,
    routeSig,
    splitMode: request.splitMode,
    blockedApplications,
    trustedApplications,
  });

  return {
    vpnConfig,
    routeSignature: routeSig,
    configSignature: configSig,
  };
}

export default class EasyTierVpnExtensionAbility extends VpnExtensionAbility {
  private vpnConnection?: vpnExtension.VpnConnection;
  private bridge?: EasyTierNativeBridge;
  private currentTunFd: number = -1;
  private currentInstanceId: string = '';
  private activeAttemptId: string = '';
  private activeGeneration: number = 0;
  private currentConfigSignature: string = '';
  private currentRouteSignature: string = '';
  private lastSuccessfulRequest?: EasyTierTunRequest;

  private pendingSetup?: EasyTierTunRequest;
  private stableDebounceTimer: number = -1;
  private retryTimer: number = -1;
  private retryCount: number = 0;
  private kernelRestartActive: boolean = false;
  private restartDeferredRequest?: EasyTierTunRequest;
  private destroyed: boolean = false;
  private operationQueue: Promise<void> = Promise.resolve();

  public onCreate(want: Want): void {
    super.onCreate(want);
    this.destroyed = false;
    logInfo('EasyTierVpnExtensionAbility onCreate');
    this.enqueueWant(want);
  }

  public onRequest(want: Want, startId: number): void {
    logInfo(`EasyTierVpnExtensionAbility onRequest startId=${startId}`);
    this.enqueueWant(want);
  }

  public onDestroy(): void {
    logInfo('EasyTierVpnExtensionAbility onDestroy');
    this.destroyed = true;
    this.activeGeneration += 1;
    this.clearTimers();
    this.enqueueOperation(async (): Promise<void> => {
      await this.teardownCurrentTunnel('extension_destroyed');
    });
  }

  private enqueueOperation(task: () => Promise<void>): void {
    this.operationQueue = this.operationQueue
      .catch((): void => {})
      .then(task)
      .catch((err: Error): void => {
        logError(`serialized VPN op failed: ${describeError(err)}`);
      });
  }

  private publishStateEvent(event: EasyTierVpnStateEvent): void {
    try {
      const options: commonEventManager.CommonEventPublishData = {
        bundleName: this.context.applicationInfo.name,
        code: event.kind === 'ready' ? 0 : (event.kind === 'stopped' ? 1 : -1),
        data: JSON.stringify(event),
      };
      commonEventManager.publish(EASYTIER_VPN_STATE_EVENT, options, (err: BusinessError): void => {
        if (err) {
          logWarn(`publish ${EASYTIER_VPN_STATE_EVENT} failed: ${describeError(err)}`);
        }
      });
    } catch (err) {
      logWarn(`publish ${EASYTIER_VPN_STATE_EVENT} threw: ${describeError(err as Error)}`);
    }
  }

  private enqueueWant(want: Want): void {
    const params = unwrapWantParameters(want);
    if (!params) {
      logWarn('received VPN Want without parameters');
      return;
    }
    const action = typeof params['action'] === 'string' ? (params['action'] as string) : 'start';
    if (action === 'stop') {
      const generation = typeof params['generation'] === 'number'
        ? (params['generation'] as number)
        : this.activeGeneration + 1;
      this.enqueueOperation(async (): Promise<void> => {
        if (generation >= this.activeGeneration) {
          this.activeGeneration = generation;
          await this.teardownCurrentTunnel('user_stop');
        }
      });
      return;
    }

    const optionsJson = typeof params['optionsJson'] === 'string'
      ? (params['optionsJson'] as string)
      : '';
    if (optionsJson.length === 0) {
      // Descriptor-free bootstrap Want: extension is now alive and ready to
      // receive configuration once the host completes the one-time handoff.
      const attemptId = typeof params['attemptId'] === 'string'
        ? (params['attemptId'] as string)
        : '';
      logInfo(`descriptor-free VPN bootstrap accepted attempt=${attemptId}`);
      return;
    }

    let request: EasyTierTunRequest;
    try {
      request = JSON.parse(optionsJson) as EasyTierTunRequest;
    } catch (err) {
      const msg = `invalid EasyTierTunRequest JSON: ${describeError(err as Error)}`;
      logError(msg);
      this.publishStateEvent({
        kind: 'error',
        instanceId: typeof params['instanceId'] === 'string' ? (params['instanceId'] as string) : '',
        attemptId: typeof params['attemptId'] === 'string' ? (params['attemptId'] as string) : '',
        generation: typeof params['generation'] === 'number' ? (params['generation'] as number) : this.activeGeneration,
        tunFd: -1,
        engineMode: 'host-handoff',
        message: msg,
      });
      return;
    }

    this.enqueueOperation(async (): Promise<void> => {
      await this.handleStartOrUpdateRequest(request);
    });
  }

  private ensureBridgeLoaded(): EasyTierNativeBridge | undefined {
    if (this.bridge !== undefined) {
      return this.bridge;
    }
    if (registeredNativeBridge !== undefined) {
      try {
        registeredNativeBridge.initConfigStore?.(this.context.filesDir);
        this.bridge = registeredNativeBridge;
        logInfo(`native EasyTier bridge attached (${this.bridge.bridgeKind ?? 'embedded-native'})`);
        return this.bridge;
      } catch (err) {
        logWarn(`native EasyTier bridge initConfigStore failed: ${describeError(err as Error)}`);
        return undefined;
      }
    }
    logInfo('no extension-side native bridge registered; using in-process Rust EmbeddedEasyTierDriver host handoff');
    return undefined;
  }

  private attachFdToBridge(bridge: EasyTierNativeBridge, instanceId: string, fd: number): boolean {
    if (bridge.attachTunFd !== undefined) {
      return bridge.attachTunFd(instanceId, fd);
    }
    if (bridge.setTunFd !== undefined) {
      return bridge.setTunFd(instanceId, fd);
    }
    return true;
  }

  private async handleStartOrUpdateRequest(request: EasyTierTunRequest): Promise<void> {
    if (this.destroyed) {
      return;
    }
    if (request.generation < this.activeGeneration) {
      logWarn(`dropping stale VPN request attempt=${request.attemptId} gen=${request.generation} < ${this.activeGeneration}`);
      return;
    }

    // Userspace smoltcp (`no_tun = true`) mode does not require a kernel TUN interface:
    // confirm readiness directly so the in-process Rust `EmbeddedEasyTierDriver` runs immediately.
    if (request.noTun === true) {
      if (this.currentTunFd > 0) {
        await this.teardownCurrentTunnel('switch_to_no_tun');
      }
      this.activeGeneration = request.generation;
      this.activeAttemptId = request.attemptId;
      this.currentInstanceId = request.instanceId;
      this.publishStateEvent({
        kind: 'ready',
        instanceId: request.instanceId,
        attemptId: request.attemptId,
        generation: request.generation,
        tunFd: -1,
        engineMode: 'userspace-smoltcp',
        mtu: request.mtu ?? DEFAULT_TUN_MTU,
        virtualIpv4: request.virtualIpv4,
      });
      logInfo(`noTun userspace smoltcp mode confirmed instance=${request.instanceId}`);
      return;
    }

    // Switching to another instance tears down the previous single-TUN tunnel first.
    if (this.currentInstanceId.length > 0 && this.currentInstanceId !== request.instanceId) {
      await this.teardownCurrentTunnel('switch_profile');
    }

    this.activeGeneration = request.generation;
    this.activeAttemptId = request.attemptId;

    if (this.kernelRestartActive) {
      this.restartDeferredRequest = request;
      this.reattachCurrentTunIfAlive(request.instanceId);
      return;
    }

    const built = buildEasyTierVpnConfig(request, this.context.applicationInfo.name);
    if (this.currentTunFd > 0 && built.configSignature === this.currentConfigSignature) {
      this.clearStableDebounceTimer();
      this.reattachCurrentTunIfAlive(request.instanceId);
      this.publishStateEvent({
        kind: 'ready',
        instanceId: request.instanceId,
        attemptId: request.attemptId,
        generation: request.generation,
        tunFd: this.currentTunFd,
        engineMode: this.resolveEngineMode(),
        mtu: built.vpnConfig.mtu ?? DEFAULT_TUN_MTU,
        virtualIpv4: request.virtualIpv4,
      });
      return;
    }

    this.pendingSetup = request;
    if (this.currentTunFd <= 0) {
      // Initial TUN bring-up runs immediately without waiting 500ms.
      this.clearStableDebounceTimer();
      await this.applyPendingSetup();
      return;
    }

    // Existing TUN present: coalesce rapid route updates inside a 500ms stability window.
    this.clearStableDebounceTimer();
    this.stableDebounceTimer = setTimeout((): void => {
      this.stableDebounceTimer = -1;
      this.enqueueOperation(async (): Promise<void> => {
        await this.applyPendingSetup();
      });
    }, TUN_STABILITY_DEBOUNCE_MS);
    logInfo(`queued 500ms route-stability debounce for instance=${request.instanceId}`);
  }

  private resolveEngineMode(): EasyTierEngineMode {
    if (this.bridge !== undefined) {
      return this.bridge.bridgeKind ?? 'embedded-native';
    }
    return 'host-handoff';
  }

  private async applyPendingSetup(): Promise<void> {
    if (this.destroyed || this.kernelRestartActive || this.pendingSetup === undefined) {
      return;
    }
    const request = this.pendingSetup;
    this.pendingSetup = undefined;
    if (request.generation < this.activeGeneration) {
      return;
    }

    const built = buildEasyTierVpnConfig(request, this.context.applicationInfo.name);
    if (this.currentTunFd > 0 && built.configSignature === this.currentConfigSignature) {
      this.reattachCurrentTunIfAlive(request.instanceId);
      this.publishStateEvent({
        kind: 'ready',
        instanceId: request.instanceId,
        attemptId: request.attemptId,
        generation: request.generation,
        tunFd: this.currentTunFd,
        engineMode: this.resolveEngineMode(),
        mtu: built.vpnConfig.mtu ?? DEFAULT_TUN_MTU,
        virtualIpv4: request.virtualIpv4,
      });
      return;
    }

    const bridge = this.ensureBridgeLoaded();
    try {
      if (this.vpnConnection === undefined) {
        this.vpnConnection = vpnExtension.createVpnConnection(this.context);
      }
      const conn = this.vpnConnection;

      // Register per-socket protect(fd) BEFORE creating TUN so control sockets never loop.
      bridge?.registerProtectCallback?.(async (fd: number): Promise<void> => {
        if (fd < 0 || this.vpnConnection !== conn) {
          throw new Error('VpnConnection unavailable for protect(fd)');
        }
        try {
          await conn.protect(fd);
        } catch (err) {
          const msg = `protect(fd=${fd}) fatal failure: ${describeError(err as Error)}`;
          logError(msg);
          this.publishStateEvent({
            kind: 'error',
            instanceId: request.instanceId,
            attemptId: request.attemptId,
            generation: request.generation,
            tunFd: -1,
            engineMode: this.resolveEngineMode(),
            message: msg,
          });
          this.enqueueOperation(async (): Promise<void> => {
            await this.teardownCurrentTunnel('socket_protection_failed');
          });
          throw err as Error;
        }
      });

      if (this.currentTunFd > 0) {
        await withTimeout<void>(conn.destroy(), PLATFORM_OP_TIMEOUT_MS, 'VpnConnection.destroy');
        this.currentTunFd = -1;
        this.currentConfigSignature = '';
        this.currentRouteSignature = '';
      }

      if (this.destroyed || request.generation < this.activeGeneration) {
        return;
      }

      const fd = await withTimeout<number>(
        conn.create(built.vpnConfig),
        PLATFORM_OP_TIMEOUT_MS,
        'VpnConnection.create',
      );
      if (fd <= 0 || this.destroyed || request.generation < this.activeGeneration) {
        await conn.destroy().catch((): void => {});
        if (!this.destroyed && request.generation >= this.activeGeneration) {
          throw new Error(`VpnConnection.create returned invalid tunFd=${fd}`);
        }
        return;
      }

      // Process-wide socket protection (API 22+) prevents physical peer sockets from looping into vpn-tun.
      const extConn = conn as Object as ProcessProtectVpnConnection;
      if (extConn.protectProcessNet !== undefined) {
        await withTimeout<void>(
          extConn.protectProcessNet(),
          PLATFORM_OP_TIMEOUT_MS,
          'VpnConnection.protectProcessNet',
        );
      }

      if (bridge !== undefined) {
        if (request.tomlConfig && bridge.startInstance !== undefined) {
          const started = await bridge.startInstance(request.instanceId, request.tomlConfig);
          if (!started) {
            await conn.destroy().catch((): void => {});
            throw new Error(`native EasyTier startInstance rejected id=${request.instanceId}`);
          }
        }
        if (!this.attachFdToBridge(bridge, request.instanceId, fd)) {
          await conn.destroy().catch((): void => {});
          throw new Error(`native EasyTier attachTunFd rejected fd=${fd}`);
        }
      }

      this.currentTunFd = fd;
      this.currentInstanceId = request.instanceId;
      this.currentConfigSignature = built.configSignature;
      this.currentRouteSignature = built.routeSignature;
      this.lastSuccessfulRequest = request;
      this.retryCount = 0;

      const engineMode = this.resolveEngineMode();
      logInfo(
        `TUN ready instance=${request.instanceId} attempt=${request.attemptId} fd=${fd} mtu=${built.vpnConfig.mtu ?? DEFAULT_TUN_MTU} mode=${engineMode}`,
      );

      // Publish readiness ONLY AFTER real TUN fd creation + protection + native attach succeed.
      this.publishStateEvent({
        kind: 'ready',
        instanceId: request.instanceId,
        attemptId: request.attemptId,
        generation: request.generation,
        tunFd: fd,
        engineMode,
        mtu: built.vpnConfig.mtu ?? DEFAULT_TUN_MTU,
        virtualIpv4: request.virtualIpv4,
      });
    } catch (err) {
      const msg = describeError(err as Error);
      logError(`TUN setup failed instance=${request.instanceId}: ${msg}`);
      this.scheduleRetryOrRollback(request, msg);
    }
  }

  /**
   * Freezes TUN teardown during Wi-Fi <-> 5G physical network handoff so the
   * system VPN badge does not flicker when routes stay unchanged.
   */
  public beginKernelRestart(): boolean {
    if (this.destroyed || this.kernelRestartActive) {
      return false;
    }
    this.kernelRestartActive = true;
    this.restartDeferredRequest = this.pendingSetup;
    this.pendingSetup = undefined;
    this.clearTimers();
    logInfo(`beginKernelRestart fd=${this.currentTunFd} routeSig=${this.currentRouteSignature}`);
    return true;
  }

  public async completeKernelRestart(kernelStarted: boolean, oldStopped: boolean): Promise<void> {
    if (!this.kernelRestartActive) {
      return;
    }
    const deferred = this.restartDeferredRequest;
    this.kernelRestartActive = false;
    this.restartDeferredRequest = undefined;

    if (this.destroyed) {
      return;
    }
    if (!kernelStarted) {
      if (oldStopped) {
        await this.teardownCurrentTunnel('kernel_restart_failed');
      } else if (this.lastSuccessfulRequest) {
        this.reattachCurrentTunIfAlive(this.lastSuccessfulRequest.instanceId);
      }
      return;
    }
    if (!deferred) {
      if (this.lastSuccessfulRequest) {
        this.reattachCurrentTunIfAlive(this.lastSuccessfulRequest.instanceId);
      }
      return;
    }
    const nextBuilt = buildEasyTierVpnConfig(deferred, this.context.applicationInfo.name);
    if (this.currentTunFd > 0 && nextBuilt.routeSignature === this.currentRouteSignature) {
      this.reattachCurrentTunIfAlive(deferred.instanceId);
      logInfo(`kernel restart reused existing TUN fd=${this.currentTunFd} (routes unchanged)`);
      return;
    }
    await this.handleStartOrUpdateRequest(deferred);
  }

  private reattachCurrentTunIfAlive(instanceId: string): boolean {
    if (this.currentTunFd <= 0) {
      return false;
    }
    if (this.bridge === undefined) {
      return true;
    }
    return this.attachFdToBridge(this.bridge, instanceId, this.currentTunFd);
  }

  private scheduleRetryOrRollback(failed: EasyTierTunRequest, errorMessage: string): void {
    if (this.destroyed || this.kernelRestartActive) {
      return;
    }
    this.retryCount += 1;
    if (this.retryCount > TUN_RETRY_LIMIT) {
      logError(`TUN retry limit (${TUN_RETRY_LIMIT}) exhausted for instance=${failed.instanceId}`);
      this.retryCount = 0;
      const rollback = this.lastSuccessfulRequest;
      if (rollback && rollback.instanceId === failed.instanceId) {
        logWarn(`rolling back TUN config to last successful snapshot instance=${rollback.instanceId}`);
        this.pendingSetup = rollback;
        this.enqueueOperation(async (): Promise<void> => {
          await this.applyPendingSetup();
        });
      } else {
        this.publishStateEvent({
          kind: 'error',
          instanceId: failed.instanceId,
          attemptId: failed.attemptId,
          generation: failed.generation,
          tunFd: -1,
          engineMode: this.resolveEngineMode(),
          message: errorMessage,
        });
      }
      return;
    }
    const delayMs = TUN_RETRY_BASE_MS * this.retryCount;
    this.pendingSetup = failed;
    logWarn(`scheduling TUN retry ${this.retryCount}/${TUN_RETRY_LIMIT} in ${delayMs}ms`);
    this.retryTimer = setTimeout((): void => {
      this.retryTimer = -1;
      this.enqueueOperation(async (): Promise<void> => {
        await this.applyPendingSetup();
      });
    }, delayMs);
  }

  private async teardownCurrentTunnel(reason: string): Promise<void> {
    this.clearTimers();
    this.pendingSetup = undefined;
    this.kernelRestartActive = false;
    this.restartDeferredRequest = undefined;
    this.retryCount = 0;

    const stoppingId = this.currentInstanceId;
    const stoppingAttempt = this.activeAttemptId;
    const stoppingGen = this.activeGeneration;
    const conn = this.vpnConnection;
    this.vpnConnection = undefined;
    this.currentTunFd = -1;
    this.currentInstanceId = '';
    this.activeAttemptId = '';
    this.currentConfigSignature = '';
    this.currentRouteSignature = '';
    this.lastSuccessfulRequest = undefined;

    this.bridge?.clearProtectCallback?.();
    if (stoppingId.length > 0 && this.bridge?.stopInstance !== undefined) {
      try {
        await this.bridge.stopInstance(stoppingId);
      } catch (err) {
        logError(`native EasyTier stopInstance failed (${reason}): ${describeError(err as Error)}`);
      }
    }
    if (conn !== undefined) {
      try {
        await withTimeout<void>(conn.destroy(), PLATFORM_OP_TIMEOUT_MS, 'VpnConnection.destroy');
        logInfo(`VpnConnection destroyed (${reason})`);
      } catch (err) {
        logError(`VpnConnection.destroy failed (${reason}): ${describeError(err as Error)}`);
      }
    }
    if (stoppingId.length > 0) {
      this.publishStateEvent({
        kind: 'stopped',
        instanceId: stoppingId,
        attemptId: stoppingAttempt,
        generation: stoppingGen,
        tunFd: -1,
        engineMode: this.resolveEngineMode(),
        message: reason,
      });
    }
  }

  private clearStableDebounceTimer(): void {
    if (this.stableDebounceTimer >= 0) {
      clearTimeout(this.stableDebounceTimer);
      this.stableDebounceTimer = -1;
    }
  }

  private clearTimers(): void {
    this.clearStableDebounceTimer();
    if (this.retryTimer >= 0) {
      clearTimeout(this.retryTimer);
      this.retryTimer = -1;
    }
  }
}
