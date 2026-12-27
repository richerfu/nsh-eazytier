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
 * Architecture — Extension-Embedded EasyTier v2.7.2 (`:vpn` process):
 * - On HarmonyOS, `EasyTierVpnExtensionAbility` runs in a separate OS process
 *   (`com.eazytier.eazytier:vpn`), isolated from `EntryAbility`.
 * - `VpnConnection.create(vpnConfig)` returns a kernel `tunFd` and `protectProcessNet()` /
 *   `protect(fd)` ONLY apply to sockets opened inside `:vpn`.
 * - This ability dynamically loads `libeasytier_vpn_napi.so` (our pure-C11 N-API shim in
 *   `platform/harmonyos/cpp/`, which `dlopen`s `libnsh_platform_harmonyos.so`) and runs real
 *   upstream **EasyTier v2.7.2** (`EmbeddedEasyTierDriver`) directly inside `:vpn`:
 *   1. **Static IPv4**: builds a HarmonyOS API 26 `VpnConfig` (`addresses`, non-empty `routes`,
 *      `dnsAddresses`, `searchDomains`, `trustedApplications`, `blockedApplications`), creates
 *      `vpn-tun` (`fd > 0`), calls `protectProcessNet()`, and starts EasyTier with `tunFd`.
 *   2. **DHCP (`dhcp = true` / empty `virtualIpv4`)**: starts EasyTier inside `:vpn` first on
 *      physical Wi-Fi/5G (protected via `protect(fd)`), polls `collectInfoJson()` until EasyTier
 *      receives its real DHCP virtual IPv4 (e.g. `10.188.88.2/24`, up to 6s), builds `VpnConfig`
 *      with that exact DHCP IP + `/prefix` subnet route + peer subnet routes, creates `vpn-tun`,
 *      calls `protectProcessNet()`, and attaches `tunFd` via `attachTunFd(id, fd)`.
 *   3. Publishes bundle-scoped `EASYTIER_VPN_STATE_EVENT` (`kind: 'ready', engineMode: 'extension-embedded'`)
 *      and 1Hz `kind: 'telemetry', telemetryJson` snapshots to `EasyTierHostProvider` in `EntryAbility`.
 *   4. Watches live telemetry for late DHCP lease assignment or peer subnet-route updates and
 *      rebuilds `vpn-tun` seamlessly (500ms debounced) without restarting the EasyTier instance.
 */

import { Want } from '@kit.AbilityKit';
import { BusinessError, commonEventManager, deviceInfo } from '@kit.BasicServicesKit';
import { vpnExtension, VpnExtensionAbility } from '@kit.NetworkKit';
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
const FALLBACK_DNS_PRIMARY: string = '223.5.5.5';
const FALLBACK_DNS_SECONDARY: string = '119.29.29.29';
const FALLBACK_DHCP_IPV4: string = '10.126.126.2';
const DEFAULT_IPV4_PREFIX: number = 24;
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
const DHCP_POLL_INTERVAL_MS: number = 250;
const DHCP_POLL_MAX_MS: number = 6000;
const TELEMETRY_INTERVAL_MS: number = 1000;
const MAX_TELEMETRY_JSON_BYTES: number = 48000;
const SYSTEM_PARAMS_NESTED_KEY: string = 'myParams';
const NAPI_MODULE_NAME: string = 'libeasytier_vpn_napi.so';

export type SplitTunnelMode = 'off' | 'blacklist' | 'whitelist';
export type EasyTierEngineMode =
  | 'extension-embedded'
  | 'embedded-native'
  | 'ohrs-har'
  | 'host-handoff'
  | 'userspace-smoltcp';

export interface EasyTierTunRequest {
  instanceId: string;
  attemptId: string;
  generation: number;
  dhcp?: boolean;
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
  effectiveIpv4: string;
  effectivePrefix: number;
}

export interface EasyTierVpnStateEvent {
  kind: 'connecting' | 'ready' | 'telemetry' | 'error' | 'stopped';
  instanceId: string;
  attemptId: string;
  generation: number;
  tunFd: number;
  engineMode: EasyTierEngineMode;
  mtu?: number;
  virtualIpv4?: string;
  message?: string;
  telemetryJson?: string;
}

/**
 * In-process native EasyTier bridge contract satisfied automatically by
 * `libeasytier_vpn_napi.so` (`platform/harmonyos/cpp/`) inside `:vpn`, or by an
 * explicitly registered override (`registerEasyTierNativeBridge`).
 */
export interface EasyTierNativeBridge {
  initConfigStore?: (configRootDir: string) => boolean;
  startInstance?: (instanceId: string, tomlConfig: string, tunFd?: number) => Promise<boolean> | boolean;
  stopInstance?: (instanceId: string) => Promise<boolean> | boolean;
  setTunFd?: (instanceId: string, fd: number) => Promise<boolean> | boolean;
  attachTunFd?: (instanceId: string, fd: number) => Promise<boolean> | boolean;
  collectInfoJson?: (instanceId: string) => Promise<string>;
  registerProtectCallback?: (cb: (fd: number) => Promise<void>) => boolean | void;
  clearProtectCallback?: () => void;
  lastError?: () => string;
  isAvailable?: () => boolean;
  drainLogLines?: () => string[];
  bridgeKind?: 'extension-embedded' | 'embedded-native' | 'ohrs-har';
}

/** Backwards-compatible alias for optional `easytier-ohrs` HAR consumers. */
export interface EasyTierOhrsBridge extends EasyTierNativeBridge {}

interface EasyTierVpnNapiModule {
  startInstance?: (instanceId: string, tomlConfig: string, tunFd?: number) => Promise<boolean>;
  stopInstance?: (instanceId: string) => Promise<boolean>;
  attachTunFd?: (instanceId: string, tunFd: number) => Promise<boolean>;
  collectInfoJson?: (instanceId: string) => Promise<string>;
  registerProtectCallback?: (cb: (fd: number) => Promise<void>) => boolean;
  clearProtectCallback?: () => void;
  lastError?: () => string;
  isAvailable?: () => boolean;
}

interface TelemetryNodeInfo {
  virtual_ipv4?: string;
  virtual_ipv6?: string;
}

interface TelemetrySubnetRoute {
  cidr?: string;
  mapped_cidr?: string;
}

interface TelemetryPeer {
  proxy_cidrs?: string[];
}

interface TelemetrySnapshotProbe {
  node_info?: TelemetryNodeInfo;
  subnet_routes?: TelemetrySubnetRoute[];
  peers?: TelemetryPeer[];
  events?: Object[];
  effective_toml?: string;
}

interface DhcpResolvedInfo {
  virtualIpv4: string;
  ipv4Prefix: number;
  virtualIpv6?: string;
  ipv6Prefix?: number;
  discoveredRoutes: string[];
  fromLease: boolean;
}

interface ProcessProtectVpnConnection {
  protectProcessNet?: () => Promise<void>;
}

/**
 * Explicit HarmonyOS `VpnConfig` classes matching `h-openconnect` / `h-strongswan`
 * proven API 26 `NETMANAGER_EXT` JS parser contract:
 * - Every array property (`addresses`, `routes`, `dnsAddresses`, `searchDomains`,
 *   `trustedApplications`, `blockedApplications`) is ALWAYS a real JS Array (never `undefined`).
 * - `routes` is ALWAYS non-empty (contains at least the virtual subnet CIDR).
 */
export class EasyTierNetAddress {
  public address: string;
  public family: number;
  public port: number;

  constructor(address: string, family: number, port: number = 0) {
    this.address = address;
    this.family = family;
    this.port = port;
  }
}

export class EasyTierLinkAddress {
  public address: EasyTierNetAddress;
  public prefixLength: number;

  constructor(address: EasyTierNetAddress, prefixLength: number) {
    this.address = address;
    this.prefixLength = prefixLength;
  }
}

export class EasyTierRouteInfo {
  public interface: string;
  public destination: EasyTierLinkAddress;
  public gateway: EasyTierNetAddress;
  public hasGateway: boolean;
  public isDefaultRoute: boolean;
  public isExcludedRoute: boolean;

  constructor(destination: EasyTierLinkAddress, isExcludedRoute: boolean = false) {
    this.interface = TUN_IFACE_NAME;
    this.destination = destination;
    this.gateway = new EasyTierNetAddress(
      destination.address.family === IPV6_FAMILY ? '::' : '0.0.0.0',
      destination.address.family,
    );
    this.hasGateway = false;
    this.isDefaultRoute = destination.prefixLength === 0 && !isExcludedRoute;
    this.isExcludedRoute = isExcludedRoute;
  }
}

export class EasyTierVpnConfig {
  public addresses: EasyTierLinkAddress[];
  public routes: EasyTierRouteInfo[];
  public dnsAddresses: string[];
  public searchDomains: string[];
  public mtu: number;
  public isIPv4Accepted: boolean;
  public isIPv6Accepted: boolean;
  public isBlocking: boolean;
  public trustedApplications: string[];
  public blockedApplications: string[];

  constructor(
    addresses: EasyTierLinkAddress[],
    routes: EasyTierRouteInfo[],
    dnsAddresses: string[],
    mtu: number,
    trustedApplications: string[],
    blockedApplications: string[],
  ) {
    this.addresses = addresses;
    this.routes = routes;
    this.dnsAddresses = dnsAddresses;
    this.searchDomains = [];
    this.mtu = mtu;
    this.isIPv4Accepted =
      addresses.some((a: EasyTierLinkAddress): boolean => a.address.family === IPV4_FAMILY) ||
      routes.some((r: EasyTierRouteInfo): boolean => r.destination.address.family === IPV4_FAMILY);
    this.isIPv6Accepted =
      addresses.some((a: EasyTierLinkAddress): boolean => a.address.family === IPV6_FAMILY) ||
      routes.some((r: EasyTierRouteInfo): boolean => r.destination.address.family === IPV6_FAMILY);
    this.isBlocking = false;
    this.trustedApplications = trustedApplications;
    this.blockedApplications = blockedApplications;
  }
}

let registeredNativeBridge: EasyTierNativeBridge | undefined = undefined;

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

function sleepMs(ms: number): Promise<void> {
  return new Promise<void>((resolve: () => void): void => {
    setTimeout(resolve, ms);
  });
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

function isValidIpv4(ip: string): boolean {
  const octets = ip.trim().split('.');
  if (octets.length !== 4) {
    return false;
  }
  for (let i = 0; i < 4; i++) {
    if (!/^[0-9]{1,3}$/.test(octets[i])) {
      return false;
    }
    const n = Number.parseInt(octets[i], 10);
    if (!Number.isInteger(n) || n < 0 || n > 255) {
      return false;
    }
  }
  return true;
}

function isValidIpv6(ip: string): boolean {
  const trimmed = ip.trim();
  if (!trimmed.includes(':') || !/^[0-9a-fA-F:]+$/.test(trimmed)) {
    return false;
  }
  if (trimmed.includes(':::') || trimmed.indexOf('::') !== trimmed.lastIndexOf('::')) {
    return false;
  }
  return true;
}

/**
 * Computes the canonical IPv4 network CIDR (zeroing host bits) for `ip/prefix`.
 * Example: `10.188.88.2`, `24` -> `10.188.88.0/24`.
 */
function maskIpv4NetworkCidr(ip: string, prefix: number): string | undefined {
  if (!isValidIpv4(ip)) {
    return undefined;
  }
  const p = Math.max(0, Math.min(32, Math.trunc(prefix)));
  if (p === 0) {
    return '0.0.0.0/0';
  }
  const parts = ip.trim().split('.');
  const raw =
    (((Number.parseInt(parts[0], 10) & 0xff) << 24) |
      ((Number.parseInt(parts[1], 10) & 0xff) << 16) |
      ((Number.parseInt(parts[2], 10) & 0xff) << 8) |
      (Number.parseInt(parts[3], 10) & 0xff)) >>> 0;
  const mask = p === 32 ? 0xffffffff : ((0xffffffff << (32 - p)) >>> 0);
  const net = (raw & mask) >>> 0;
  const a = (net >>> 24) & 0xff;
  const b = (net >>> 16) & 0xff;
  const c = (net >>> 8) & 0xff;
  const d = net & 0xff;
  return `${a}.${b}.${c}.${d}/${p}`;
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
  if (isV6) {
    if (!isValidIpv6(address)) {
      return undefined;
    }
  } else if (!isValidIpv4(address)) {
    return undefined;
  }
  const family = isV6 ? IPV6_FAMILY : IPV4_FAMILY;
  const maxPrefix = isV6 ? 128 : 32;
  const parsedPrefix = parts.length > 1 ? Number.parseInt(parts[1].trim(), 10) : maxPrefix;
  if (!Number.isFinite(parsedPrefix) || parsedPrefix < 0 || parsedPrefix > maxPrefix) {
    return undefined;
  }
  if (!isV6) {
    const masked = maskIpv4NetworkCidr(address, parsedPrefix);
    if (masked !== undefined) {
      const mParts = masked.split('/');
      return { address: mParts[0], prefix: parsedPrefix, family: IPV4_FAMILY };
    }
  }
  return { address, prefix: parsedPrefix, family };
}

function parseIpAndPrefix(raw: string, fallbackPrefix: number): ParsedCidr | undefined {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return undefined;
  }
  const parts = trimmed.split('/');
  const addr = parts[0].trim();
  const isV6 = addr.includes(':');
  if (isV6 ? !isValidIpv6(addr) : !isValidIpv4(addr)) {
    return undefined;
  }
  const maxPrefix = isV6 ? 128 : 32;
  let prefix = fallbackPrefix;
  if (parts.length > 1) {
    const p = Number.parseInt(parts[1].trim(), 10);
    if (Number.isInteger(p) && p >= 0 && p <= maxPrefix) {
      prefix = p;
    }
  }
  return {
    address: addr,
    prefix,
    family: isV6 ? IPV6_FAMILY : IPV4_FAMILY,
  };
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

function mergeUniqueStrings(a: string[], b: string[]): string[] {
  const seen: Set<string> = new Set<string>();
  const out: string[] = [];
  for (let i = 0; i < a.length; i++) {
    const item = a[i].trim();
    if (item.length > 0 && !seen.has(item)) {
      seen.add(item);
      out.push(item);
    }
  }
  for (let i = 0; i < b.length; i++) {
    const item = b[i].trim();
    if (item.length > 0 && !seen.has(item)) {
      seen.add(item);
      out.push(item);
    }
  }
  return out;
}

function isDhcpRequest(request: EasyTierTunRequest): boolean {
  if (request.dhcp === true) {
    return true;
  }
  const ip = (request.virtualIpv4 ?? '').trim();
  if (ip.length === 0 || !isValidIpv4(ip)) {
    return true;
  }
  return false;
}

/**
 * Builds mutually exclusive `blockedApplications` / `trustedApplications` arrays
 * compatible with HarmonyOS API 20–26 `NETMANAGER_EXT`:
 * - `off`: both arrays are `[]` (matching `HOpenVpnConfig` & `StrongSwanVpnConfig`;
 *   self-bypass is enforced via `protectProcessNet()` + per-socket `protect(fd)`).
 * - `whitelist`: `trustedApplications = cleaned`, `blockedApplications = []`.
 * - `blacklist`: `blockedApplications = cleaned` (plus `selfBundleName` only on API < 22),
 *   `trustedApplications = []`.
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
  if (splitMode === 'off') {
    if (sdkApiVersion < 22 && selfBundleName.trim().length > 0) {
      return [[selfBundleName.trim()], []];
    }
    return [[], []];
  }
  if (splitMode === 'whitelist') {
    return [[], cleaned];
  }
  const blocked: string[] = [];
  if (sdkApiVersion < 22 && selfBundleName.trim().length > 0) {
    blocked.push(selfBundleName.trim());
  }
  for (let i = 0; i < cleaned.length; i++) {
    if (sdkApiVersion >= 22 && cleaned[i] === selfBundleName) {
      continue;
    }
    if (!blocked.includes(cleaned[i])) {
      blocked.push(cleaned[i]);
    }
  }
  return [blocked, []];
}

/**
 * Pure `TunConfigBuilder` producing a proven HarmonyOS API 26 `vpnExtension.VpnConfig`:
 * - ALWAYS supplies a non-empty `routes: EasyTierRouteInfo[]` array (includes the masked
 *   virtual IPv4 subnet CIDR so `NETMANAGER_EXT` NEVER sees `routes: undefined` or empty).
 * - ALWAYS supplies concrete JS Arrays for `addresses`, `routes`, `dnsAddresses`,
 *   `searchDomains`, `trustedApplications`, `blockedApplications`.
 */
export function buildEasyTierVpnConfig(
  request: EasyTierTunRequest,
  selfBundleName: string,
  sdkApiVersion: number = deviceInfo.sdkApiVersion,
): TunBuildResult {
  const parsedV4 = parseIpAndPrefix(
    request.virtualIpv4 && isValidIpv4(request.virtualIpv4.split('/')[0])
      ? request.virtualIpv4
      : FALLBACK_DHCP_IPV4,
    request.ipv4Prefix > 0 && request.ipv4Prefix <= 32 ? request.ipv4Prefix : DEFAULT_IPV4_PREFIX,
  );
  const effectiveIpv4 = parsedV4 ? parsedV4.address : FALLBACK_DHCP_IPV4;
  const effectivePrefix = parsedV4 ? parsedV4.prefix : DEFAULT_IPV4_PREFIX;

  const addresses: EasyTierLinkAddress[] = [
    new EasyTierLinkAddress(
      new EasyTierNetAddress(effectiveIpv4, IPV4_FAMILY),
      effectivePrefix,
    ),
  ];

  const rawIncludeRoutes: string[] = [];
  const virtualSubnetCidr = maskIpv4NetworkCidr(effectiveIpv4, effectivePrefix);
  if (virtualSubnetCidr !== undefined) {
    rawIncludeRoutes.push(virtualSubnetCidr);
  }

  if (request.virtualIpv6 && request.virtualIpv6.trim().length > 0) {
    const parsedV6 = parseIpAndPrefix(request.virtualIpv6, request.ipv6Prefix ?? 64);
    if (parsedV6 !== undefined && parsedV6.family === IPV6_FAMILY) {
      addresses.push(
        new EasyTierLinkAddress(
          new EasyTierNetAddress(parsedV6.address, IPV6_FAMILY),
          parsedV6.prefix,
        ),
      );
      rawIncludeRoutes.push(`${parsedV6.address}/${parsedV6.prefix}`);
    }
  }

  for (let i = 0; i < request.routes.length; i++) {
    rawIncludeRoutes.push(request.routes[i]);
  }
  if (request.magicDns) {
    rawIncludeRoutes.push(`${MAGIC_DNS_ADDRESS}/32`);
  }
  if (request.enableExitNode && request.forceGlobal) {
    rawIncludeRoutes.push('0.0.0.0/0');
  }

  const normalizedRoutes = normalizeRouteStrings(rawIncludeRoutes);
  const normalizedExcluded = normalizeRouteStrings(request.excludedRoutes ?? []);
  const routes: EasyTierRouteInfo[] = [];

  for (let i = 0; i < normalizedRoutes.length; i++) {
    const cidr = parseCidr(normalizedRoutes[i]);
    if (!cidr) {
      continue;
    }
    routes.push(
      new EasyTierRouteInfo(
        new EasyTierLinkAddress(
          new EasyTierNetAddress(cidr.address, cidr.family),
          cidr.prefix,
        ),
        false,
      ),
    );
  }

  for (let i = 0; i < normalizedExcluded.length; i++) {
    const cidr = parseCidr(normalizedExcluded[i]);
    if (!cidr) {
      continue;
    }
    routes.push(
      new EasyTierRouteInfo(
        new EasyTierLinkAddress(
          new EasyTierNetAddress(cidr.address, cidr.family),
          cidr.prefix,
        ),
        true,
      ),
    );
  }

  if (routes.length === 0) {
    // Hard safety net: `NETMANAGER_EXT` requires a non-empty RouteInfo[].
    routes.push(
      new EasyTierRouteInfo(
        new EasyTierLinkAddress(
          new EasyTierNetAddress('10.126.126.0', IPV4_FAMILY),
          DEFAULT_IPV4_PREFIX,
        ),
        false,
      ),
    );
  }

  let mtu = request.mtu ?? DEFAULT_TUN_MTU;
  if (!Number.isFinite(mtu) || mtu < MIN_TUN_MTU) {
    mtu = MIN_TUN_MTU;
  } else if (mtu > MAX_TUN_MTU) {
    mtu = MAX_TUN_MTU;
  } else {
    mtu = Math.trunc(mtu);
  }

  const dnsAddresses: string[] = [];
  if (request.magicDns) {
    dnsAddresses.push(MAGIC_DNS_ADDRESS);
  }
  if (request.dnsAddresses && request.dnsAddresses.length > 0) {
    for (let i = 0; i < request.dnsAddresses.length; i++) {
      const dns = request.dnsAddresses[i].trim();
      if ((isValidIpv4(dns) || isValidIpv6(dns)) && !dnsAddresses.includes(dns)) {
        dnsAddresses.push(dns);
      }
    }
  }
  // Ensure HarmonyOS NetManager always has rock-solid fallback DNS servers while vpn-tun is active.
  if (dnsAddresses.length === 0) {
    dnsAddresses.push(FALLBACK_DNS_PRIMARY);
    dnsAddresses.push(FALLBACK_DNS_SECONDARY);
  } else if (request.magicDns && dnsAddresses.length === 1) {
    dnsAddresses.push(FALLBACK_DNS_PRIMARY);
    dnsAddresses.push(FALLBACK_DNS_SECONDARY);
  }

  const splitLists = buildSplitTunnelAppLists(
    request.splitMode,
    request.splitApps,
    selfBundleName,
    sdkApiVersion,
  );
  const blockedApplications = splitLists[0];
  const trustedApplications = splitLists[1];

  const cfgObj = new EasyTierVpnConfig(
    addresses,
    routes,
    dnsAddresses,
    mtu,
    trustedApplications,
    blockedApplications,
  );
  const vpnConfig = cfgObj as Object as vpnExtension.VpnConfig;

  const routeSig = JSON.stringify({
    routes: normalizedRoutes,
    excluded: normalizedExcluded,
    magicDns: request.magicDns,
    exit: request.enableExitNode && request.forceGlobal,
  });
  const configSig = JSON.stringify({
    ip: `${effectiveIpv4}/${effectivePrefix}`,
    ip6: request.virtualIpv6 ?? '',
    mtu,
    routeSig,
    dnsAddresses,
    splitMode: request.splitMode,
    blockedApplications,
    trustedApplications,
  });

  return {
    vpnConfig,
    routeSignature: routeSig,
    configSignature: configSig,
    effectiveIpv4,
    effectivePrefix,
  };
}

function extractRoutesFromTelemetry(probe: TelemetrySnapshotProbe): string[] {
  const routes: string[] = [];
  if (probe.subnet_routes && Array.isArray(probe.subnet_routes)) {
    for (let i = 0; i < probe.subnet_routes.length; i++) {
      const entry = probe.subnet_routes[i];
      const cidr = (entry.mapped_cidr && entry.mapped_cidr.trim().length > 0)
        ? entry.mapped_cidr.trim()
        : (entry.cidr ?? '').trim();
      if (cidr.length > 0) {
        routes.push(cidr);
      }
    }
  }
  if (probe.peers && Array.isArray(probe.peers)) {
    for (let i = 0; i < probe.peers.length; i++) {
      const peer = probe.peers[i];
      if (peer.proxy_cidrs && Array.isArray(peer.proxy_cidrs)) {
        for (let j = 0; j < peer.proxy_cidrs.length; j++) {
          const c = peer.proxy_cidrs[j].trim();
          if (c.length > 0) {
            routes.push(c);
          }
        }
      }
    }
  }
  return normalizeRouteStrings(routes);
}

function clampTelemetryJsonForCommonEvent(rawJson: string): string {
  if (rawJson.length <= MAX_TELEMETRY_JSON_BYTES) {
    return rawJson;
  }
  try {
    const parsed = JSON.parse(rawJson) as TelemetrySnapshotProbe;
    if (parsed.events && Array.isArray(parsed.events) && parsed.events.length > 24) {
      parsed.events = parsed.events.slice(0, 24);
    }
    if (parsed.effective_toml && parsed.effective_toml.length > 4096) {
      parsed.effective_toml = parsed.effective_toml.slice(0, 4096);
    }
    const compact = JSON.stringify(parsed);
    if (compact.length <= MAX_TELEMETRY_JSON_BYTES) {
      return compact;
    }
    parsed.events = [];
    parsed.effective_toml = '';
    return JSON.stringify(parsed);
  } catch {
    return '';
  }
}

export default class EasyTierVpnExtensionAbility extends VpnExtensionAbility {
  private vpnConnection?: vpnExtension.VpnConnection;
  private bridge?: EasyTierNativeBridge;
  private nativeLoadAttempted: boolean = false;
  private runningNativeInstanceId: string = '';
  private currentTunFd: number = -1;
  private currentInstanceId: string = '';
  private activeAttemptId: string = '';
  private activeGeneration: number = 0;
  private currentConfigSignature: string = '';
  private currentRouteSignature: string = '';
  private lastSuccessfulRequest?: EasyTierTunRequest;
  private lastRequestedBase?: EasyTierTunRequest;
  private lastEnqueuedWantKey: string = '';
  private usingFallbackDhcpIp: boolean = false;

  private pendingSetup?: EasyTierTunRequest;
  private stableDebounceTimer: number = -1;
  private retryTimer: number = -1;
  private telemetryTimer: number = -1;
  private telemetryInFlight: boolean = false;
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
      const code = event.kind === 'ready'
        ? 0
        : (event.kind === 'telemetry'
          ? 2
          : (event.kind === 'connecting' ? 3 : (event.kind === 'stopped' ? 1 : -1)));
      const options: commonEventManager.CommonEventPublishData = {
        bundleName: this.context.applicationInfo.name,
        code,
        data: JSON.stringify(event),
      };
      commonEventManager.publish(EASYTIER_VPN_STATE_EVENT, options, (err: BusinessError): void => {
        if (err) {
          logWarn(`publish ${EASYTIER_VPN_STATE_EVENT} (${event.kind}) failed: ${describeError(err)}`);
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
        engineMode: this.resolveEngineMode(),
        message: msg,
      });
      return;
    }

    const wantKey = `${request.instanceId}|${request.attemptId}|${request.generation}|${optionsJson.length}`;
    if (wantKey === this.lastEnqueuedWantKey) {
      logInfo(`skipping duplicate VPN Want delivery (onCreate+onRequest) attempt=${request.attemptId} gen=${request.generation}`);
      return;
    }
    this.lastEnqueuedWantKey = wantKey;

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
        logInfo(`native EasyTier bridge attached (${this.bridge.bridgeKind ?? 'extension-embedded'})`);
        return this.bridge;
      } catch (err) {
        logWarn(`registered EasyTier bridge initConfigStore failed: ${describeError(err as Error)}`);
        return undefined;
      }
    }
    if (this.nativeLoadAttempted) {
      return undefined;
    }
    this.nativeLoadAttempted = true;
    try {
      const rawObj: Object = loadNativeModule(NAPI_MODULE_NAME);
      const mod = rawObj as EasyTierVpnNapiModule;
      if (mod !== undefined && mod.startInstance !== undefined && mod.attachTunFd !== undefined) {
        const avail = mod.isAvailable !== undefined ? mod.isAvailable() : true;
        if (avail) {
          const loaded: EasyTierNativeBridge = {
            startInstance: mod.startInstance,
            stopInstance: mod.stopInstance,
            attachTunFd: mod.attachTunFd,
            collectInfoJson: mod.collectInfoJson,
            registerProtectCallback: mod.registerProtectCallback,
            clearProtectCallback: mod.clearProtectCallback,
            lastError: mod.lastError,
            isAvailable: mod.isAvailable,
            bridgeKind: 'extension-embedded',
          };
          this.bridge = loaded;
          logInfo(`loaded in-process ${NAPI_MODULE_NAME} (extension-embedded EasyTier v2.7.2)`);
          return this.bridge;
        }
        const dlErr = mod.lastError ? mod.lastError() : 'core .so unavailable';
        logError(`${NAPI_MODULE_NAME} loaded but core .so failed: ${dlErr}`);
      } else {
        logWarn(`${NAPI_MODULE_NAME} exported unexpected module shape`);
      }
    } catch (err) {
      logWarn(`loadNativeModule(${NAPI_MODULE_NAME}) unavailable: ${describeError(err as Error)}`);
    }
    return undefined;
  }

  private async attachFdToBridge(
    bridge: EasyTierNativeBridge,
    instanceId: string,
    fd: number,
  ): Promise<boolean> {
    if (bridge.attachTunFd !== undefined) {
      return await Promise.resolve(bridge.attachTunFd(instanceId, fd));
    }
    if (bridge.setTunFd !== undefined) {
      return await Promise.resolve(bridge.setTunFd(instanceId, fd));
    }
    return true;
  }

  private resolveEngineMode(): EasyTierEngineMode {
    if (this.bridge !== undefined) {
      return this.bridge.bridgeKind ?? 'extension-embedded';
    }
    return 'host-handoff';
  }

  private async handleStartOrUpdateRequest(request: EasyTierTunRequest): Promise<void> {
    if (this.destroyed) {
      return;
    }
    if (request.generation < this.activeGeneration) {
      logWarn(`dropping stale VPN request attempt=${request.attemptId} gen=${request.generation} < ${this.activeGeneration}`);
      return;
    }

    // Userspace smoltcp (`no_tun = true`) mode does not require a kernel TUN interface.
    if (request.noTun === true) {
      if (this.currentTunFd > 0 || this.runningNativeInstanceId.length > 0) {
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
    this.lastRequestedBase = request;

    if (this.kernelRestartActive) {
      this.restartDeferredRequest = request;
      await this.reattachCurrentTunIfAlive(request.instanceId);
      return;
    }

    if (!isDhcpRequest(request)) {
      const built = buildEasyTierVpnConfig(request, this.context.applicationInfo.name);
      if (
        this.currentTunFd > 0 &&
        this.runningNativeInstanceId === request.instanceId &&
        built.configSignature === this.currentConfigSignature
      ) {
        this.clearStableDebounceTimer();
        await this.reattachCurrentTunIfAlive(request.instanceId);
        this.publishStateEvent({
          kind: 'ready',
          instanceId: request.instanceId,
          attemptId: request.attemptId,
          generation: request.generation,
          tunFd: this.currentTunFd,
          engineMode: this.resolveEngineMode(),
          mtu: built.vpnConfig.mtu ?? DEFAULT_TUN_MTU,
          virtualIpv4: built.effectiveIpv4,
        });
        return;
      }
    }

    this.pendingSetup = request;
    if (this.currentTunFd <= 0) {
      // Initial TUN bring-up runs immediately without waiting 500ms.
      this.clearStableDebounceTimer();
      await this.applyPendingSetup();
      return;
    }

    // Existing TUN present: coalesce rapid route/DHCP updates inside a 500ms stability window.
    this.clearStableDebounceTimer();
    this.stableDebounceTimer = setTimeout((): void => {
      this.stableDebounceTimer = -1;
      this.enqueueOperation(async (): Promise<void> => {
        await this.applyPendingSetup();
      });
    }, TUN_STABILITY_DEBOUNCE_MS);
    logInfo(`queued 500ms route-stability debounce for instance=${request.instanceId}`);
  }

  private async pollForDhcpAddress(
    bridge: EasyTierNativeBridge,
    instanceId: string,
    generation: number,
  ): Promise<DhcpResolvedInfo> {
    const deadline = Date.now() + DHCP_POLL_MAX_MS;
    let lastRoutes: string[] = [];
    while (!this.destroyed && generation >= this.activeGeneration && Date.now() < deadline) {
      if (bridge.collectInfoJson !== undefined) {
        try {
          const raw = await bridge.collectInfoJson(instanceId);
          if (raw && raw.length > 2) {
            const probe = JSON.parse(raw) as TelemetrySnapshotProbe;
            lastRoutes = extractRoutesFromTelemetry(probe);
            const rawV4 = probe.node_info?.virtual_ipv4?.trim() ?? '';
            const parsedV4 = parseIpAndPrefix(rawV4, DEFAULT_IPV4_PREFIX);
            if (parsedV4 !== undefined && parsedV4.family === IPV4_FAMILY) {
              const rawV6 = probe.node_info?.virtual_ipv6?.trim() ?? '';
              const parsedV6 = rawV6.length > 0 ? parseIpAndPrefix(rawV6, 64) : undefined;
              logInfo(
                `DHCP lease acquired before TUN create: ${parsedV4.address}/${parsedV4.prefix} routes=${lastRoutes.length}`,
              );
              return {
                virtualIpv4: parsedV4.address,
                ipv4Prefix: parsedV4.prefix,
                virtualIpv6: parsedV6?.address,
                ipv6Prefix: parsedV6?.prefix,
                discoveredRoutes: lastRoutes,
                fromLease: true,
              };
            }
          }
        } catch (err) {
          logWarn(`DHCP poll collectInfoJson warning: ${describeError(err as Error)}`);
        }
      }
      await sleepMs(DHCP_POLL_INTERVAL_MS);
    }

    logWarn(
      `DHCP lease not yet assigned within ${DHCP_POLL_MAX_MS}ms; bootstrapping TUN with ${FALLBACK_DHCP_IPV4}/${DEFAULT_IPV4_PREFIX} and watching telemetry`,
    );
    return {
      virtualIpv4: FALLBACK_DHCP_IPV4,
      ipv4Prefix: DEFAULT_IPV4_PREFIX,
      discoveredRoutes: lastRoutes,
      fromLease: false,
    };
  }

  private async createTunWithOrphanRecovery(
    conn: vpnExtension.VpnConnection,
    vpnConfig: vpnExtension.VpnConfig,
  ): Promise<number> {
    try {
      return await withTimeout<number>(
        conn.create(vpnConfig),
        PLATFORM_OP_TIMEOUT_MS,
        'VpnConnection.create',
      );
    } catch (err) {
      const msg = describeError(err as Error);
      if (msg.includes('2203002')) {
        // Residual VPN from a prior crashed extension: destroy and retry once cleanly.
        logWarn('VpnConnection.create hit 2203002 (existing VPN); destroying residual tunnel and retrying once');
        await withTimeout<void>(conn.destroy(), PLATFORM_OP_TIMEOUT_MS, 'VpnConnection.destroy(residual)')
          .catch((): void => {});
        return await withTimeout<number>(
          conn.create(vpnConfig),
          PLATFORM_OP_TIMEOUT_MS,
          'VpnConnection.create(retry)',
        );
      }
      throw err as Error;
    }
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

    const bridge = this.ensureBridgeLoaded();
    try {
      this.publishStateEvent({
        kind: 'connecting',
        instanceId: request.instanceId,
        attemptId: request.attemptId,
        generation: request.generation,
        tunFd: this.currentTunFd,
        engineMode: this.resolveEngineMode(),
      });
      if (this.vpnConnection === undefined) {
        this.vpnConnection = vpnExtension.createVpnConnection(this.context);
      }
      const conn = this.vpnConnection;

      // Register per-socket protect(fd) BEFORE starting EasyTier or creating TUN.
      if (bridge !== undefined && bridge.registerProtectCallback !== undefined) {
        bridge.registerProtectCallback(async (fd: number): Promise<void> => {
          if (fd < 0 || this.vpnConnection !== conn) {
            throw new Error('VpnConnection unavailable for protect(fd)');
          }
          try {
            await conn.protect(fd);
          } catch (err) {
            const msg = describeError(err as Error);
            if (this.currentTunFd <= 0) {
              // Before vpn-tun exists, outbound sockets naturally traverse physical Wi-Fi/5G.
              logWarn(`pre-TUN protect(fd=${fd}) skipped (${msg})`);
              return;
            }
            logError(`protect(fd=${fd}) failed while TUN active: ${msg}`);
            throw err as Error;
          }
        });
      }

      let effectiveRequest: EasyTierTunRequest = request;
      const dhcpMode = isDhcpRequest(request);
      this.usingFallbackDhcpIp = false;

      // DHCP self-consistency: start EasyTier inside :vpn on physical Wi-Fi/5G first so it
      // shakes hands with peers and acquires its REAL DHCP virtual IPv4 before VpnConnection.create().
      if (
        dhcpMode &&
        bridge !== undefined &&
        bridge.startInstance !== undefined &&
        request.tomlConfig &&
        request.tomlConfig.trim().length > 0
      ) {
        if (this.runningNativeInstanceId !== request.instanceId) {
          logInfo(`starting in-extension EasyTier (DHCP bootstrap) instance=${request.instanceId}`);
          const started = await withTimeout<boolean>(
            Promise.resolve(bridge.startInstance(request.instanceId, request.tomlConfig, -1)),
            PLATFORM_OP_TIMEOUT_MS,
            'EasyTier.startInstance(dhcp)',
          );
          if (!started) {
            const detail = bridge.lastError ? bridge.lastError() : 'startInstance returned false';
            throw new Error(`native EasyTier startInstance(dhcp) failed: ${detail}`);
          }
          this.runningNativeInstanceId = request.instanceId;
        }

        if (this.destroyed || request.generation < this.activeGeneration) {
          return;
        }

        const dhcpInfo = await this.pollForDhcpAddress(bridge, request.instanceId, request.generation);
        if (this.destroyed || request.generation < this.activeGeneration) {
          return;
        }
        this.usingFallbackDhcpIp = !dhcpInfo.fromLease;
        effectiveRequest = {
          instanceId: request.instanceId,
          attemptId: request.attemptId,
          generation: request.generation,
          dhcp: false,
          virtualIpv4: dhcpInfo.virtualIpv4,
          ipv4Prefix: dhcpInfo.ipv4Prefix,
          virtualIpv6: dhcpInfo.virtualIpv6 ?? request.virtualIpv6,
          ipv6Prefix: dhcpInfo.ipv6Prefix ?? request.ipv6Prefix,
          mtu: request.mtu,
          magicDns: request.magicDns,
          enableExitNode: request.enableExitNode,
          forceGlobal: request.forceGlobal,
          noTun: false,
          routes: mergeUniqueStrings(request.routes, dhcpInfo.discoveredRoutes),
          excludedRoutes: request.excludedRoutes,
          dnsAddresses: request.dnsAddresses,
          splitMode: request.splitMode,
          splitApps: request.splitApps,
          tomlConfig: request.tomlConfig,
        };
      }

      const built = buildEasyTierVpnConfig(effectiveRequest, this.context.applicationInfo.name);
      if (
        this.currentTunFd > 0 &&
        this.runningNativeInstanceId === effectiveRequest.instanceId &&
        built.configSignature === this.currentConfigSignature
      ) {
        await this.reattachCurrentTunIfAlive(effectiveRequest.instanceId);
        this.publishStateEvent({
          kind: 'ready',
          instanceId: effectiveRequest.instanceId,
          attemptId: effectiveRequest.attemptId,
          generation: effectiveRequest.generation,
          tunFd: this.currentTunFd,
          engineMode: this.resolveEngineMode(),
          mtu: built.vpnConfig.mtu ?? DEFAULT_TUN_MTU,
          virtualIpv4: built.effectiveIpv4,
        });
        return;
      }

      if (this.currentTunFd > 0) {
        await withTimeout<void>(conn.destroy(), PLATFORM_OP_TIMEOUT_MS, 'VpnConnection.destroy');
        this.currentTunFd = -1;
        this.currentConfigSignature = '';
        this.currentRouteSignature = '';
      }

      if (this.destroyed || request.generation < this.activeGeneration) {
        return;
      }

      const routeCount = built.vpnConfig.routes ? built.vpnConfig.routes.length : 0;
      const addrCount = built.vpnConfig.addresses ? built.vpnConfig.addresses.length : 0;
      logInfo(
        `creating VpnConnection ip=${built.effectiveIpv4}/${built.effectivePrefix} mtu=${built.vpnConfig.mtu ?? DEFAULT_TUN_MTU} addrs=${addrCount} routes=${routeCount}`,
      );

      const fd = await this.createTunWithOrphanRecovery(conn, built.vpnConfig);
      if (fd <= 0 || this.destroyed || request.generation < this.activeGeneration) {
        await conn.destroy().catch((): void => {});
        if (!this.destroyed && request.generation >= this.activeGeneration) {
          throw new Error(`VpnConnection.create returned invalid tunFd=${fd}`);
        }
        return;
      }

      // Process-wide socket protection (API 22+): protects ALL sockets in `:vpn` so EasyTier
      // physical TCP/UDP/STUN/DNS sockets never loop into `vpn-tun`.
      const extConn = conn as Object as ProcessProtectVpnConnection;
      if (extConn.protectProcessNet !== undefined) {
        await withTimeout<void>(
          extConn.protectProcessNet(),
          PLATFORM_OP_TIMEOUT_MS,
          'VpnConnection.protectProcessNet',
        );
        logInfo('VpnConnection.protectProcessNet() succeeded in :vpn process');
      }

      if (bridge !== undefined) {
        if (this.runningNativeInstanceId === effectiveRequest.instanceId) {
          // Instance already running (DHCP bootstrap or dynamic route/IP update): attach fresh fd.
          const attached = await withTimeout<boolean>(
            this.attachFdToBridge(bridge, effectiveRequest.instanceId, fd),
            PLATFORM_OP_TIMEOUT_MS,
            'EasyTier.attachTunFd',
          );
          if (!attached) {
            await conn.destroy().catch((): void => {});
            const detail = bridge.lastError ? bridge.lastError() : `attachTunFd rejected fd=${fd}`;
            throw new Error(`native EasyTier attachTunFd failed: ${detail}`);
          }
        } else if (
          effectiveRequest.tomlConfig &&
          effectiveRequest.tomlConfig.trim().length > 0 &&
          bridge.startInstance !== undefined
        ) {
          // Static IPv4: start EasyTier inside :vpn and attach `fd` atomically.
          const started = await withTimeout<boolean>(
            Promise.resolve(
              bridge.startInstance(effectiveRequest.instanceId, effectiveRequest.tomlConfig, fd),
            ),
            PLATFORM_OP_TIMEOUT_MS,
            'EasyTier.startInstance(static)',
          );
          if (!started) {
            await conn.destroy().catch((): void => {});
            const detail = bridge.lastError ? bridge.lastError() : 'startInstance returned false';
            throw new Error(`native EasyTier startInstance(static) failed: ${detail}`);
          }
          this.runningNativeInstanceId = effectiveRequest.instanceId;
        } else {
          const attached = await withTimeout<boolean>(
            this.attachFdToBridge(bridge, effectiveRequest.instanceId, fd),
            PLATFORM_OP_TIMEOUT_MS,
            'EasyTier.attachTunFd',
          );
          if (!attached) {
            await conn.destroy().catch((): void => {});
            throw new Error(`native EasyTier attachTunFd rejected fd=${fd}`);
          }
        }
      }

      this.currentTunFd = fd;
      this.currentInstanceId = effectiveRequest.instanceId;
      this.currentConfigSignature = built.configSignature;
      this.currentRouteSignature = built.routeSignature;
      this.lastSuccessfulRequest = effectiveRequest;
      this.retryCount = 0;

      const engineMode = this.resolveEngineMode();
      logInfo(
        `TUN ready instance=${effectiveRequest.instanceId} attempt=${effectiveRequest.attemptId} fd=${fd} ip=${built.effectiveIpv4}/${built.effectivePrefix} mtu=${built.vpnConfig.mtu ?? DEFAULT_TUN_MTU} mode=${engineMode}`,
      );

      // Publish readiness ONLY AFTER real TUN fd creation + protectProcessNet + native attach succeed.
      let initialTelemetry: string | undefined = undefined;
      if (bridge !== undefined && bridge.collectInfoJson !== undefined) {
        try {
          const snap = await bridge.collectInfoJson(effectiveRequest.instanceId);
          if (snap && snap.length > 2) {
            const safeSnap = clampTelemetryJsonForCommonEvent(snap);
            if (safeSnap.length > 2) {
              initialTelemetry = safeSnap;
            }
          }
        } catch {}
      }
      this.publishStateEvent({
        kind: 'ready',
        instanceId: effectiveRequest.instanceId,
        attemptId: effectiveRequest.attemptId,
        generation: effectiveRequest.generation,
        tunFd: fd,
        engineMode,
        mtu: built.vpnConfig.mtu ?? DEFAULT_TUN_MTU,
        virtualIpv4: `${built.effectiveIpv4}/${built.effectivePrefix}`,
        telemetryJson: initialTelemetry,
      });

      if (bridge !== undefined && bridge.collectInfoJson !== undefined) {
        this.startTelemetryLoop(
          effectiveRequest.instanceId,
          effectiveRequest.attemptId,
          effectiveRequest.generation,
        );
      }
    } catch (err) {
      const msg = describeError(err as Error);
      logError(`TUN setup failed instance=${request.instanceId}: ${msg}`);
      this.scheduleRetryOrRollback(request, msg);
    }
  }

  private startTelemetryLoop(instanceId: string, attemptId: string, generation: number): void {
    this.clearTelemetryTimer();
    const tick = (): void => {
      if (
        this.destroyed ||
        this.telemetryInFlight ||
        generation < this.activeGeneration ||
        this.currentInstanceId !== instanceId ||
        this.bridge === undefined ||
        this.bridge.collectInfoJson === undefined
      ) {
        return;
      }
      const collectFn = this.bridge?.collectInfoJson;
      if (collectFn === undefined) {
        return;
      }
      this.telemetryInFlight = true;
      collectFn(instanceId)
        .then((rawJson: string): void => {
          if (
            this.destroyed ||
            generation < this.activeGeneration ||
            this.currentInstanceId !== instanceId ||
            !rawJson ||
            rawJson.length <= 2
          ) {
            return;
          }
          this.checkDynamicDhcpOrRouteUpdate(rawJson, instanceId, attemptId, generation);
          const safeJson = clampTelemetryJsonForCommonEvent(rawJson);
          if (safeJson.length > 2) {
            this.publishStateEvent({
              kind: 'telemetry',
              instanceId,
              attemptId,
              generation,
              tunFd: this.currentTunFd,
              engineMode: this.resolveEngineMode(),
              virtualIpv4: this.lastSuccessfulRequest?.virtualIpv4,
              telemetryJson: safeJson,
            });
          }
        })
        .catch((err: Error): void => {
          logWarn(`telemetry collectInfoJson warning: ${describeError(err)}`);
        })
        .finally((): void => {
          this.telemetryInFlight = false;
        });
    };

    // Fire an immediate first telemetry frame at 200ms, then 1Hz.
    setTimeout(tick, 200);
    this.telemetryTimer = setInterval(tick, TELEMETRY_INTERVAL_MS);
  }

  /**
   * Watches live EasyTier telemetry inside `:vpn` for late DHCP IP assignment or newly
   * advertised peer subnet proxy CIDRs, rebuilding `vpn-tun` cleanly when needed.
   */
  private checkDynamicDhcpOrRouteUpdate(
    rawJson: string,
    instanceId: string,
    attemptId: string,
    generation: number,
  ): void {
    const current = this.lastSuccessfulRequest;
    const base = this.lastRequestedBase;
    if (!current || !base || current.instanceId !== instanceId) {
      return;
    }
    let probe: TelemetrySnapshotProbe;
    try {
      probe = JSON.parse(rawJson) as TelemetrySnapshotProbe;
    } catch {
      return;
    }

    let nextIpv4 = current.virtualIpv4;
    let nextPrefix = current.ipv4Prefix;
    let ipChanged = false;

    const reportedV4 = probe.node_info?.virtual_ipv4?.trim() ?? '';
    if (reportedV4.length > 0) {
      const parsed = parseIpAndPrefix(reportedV4, DEFAULT_IPV4_PREFIX);
      if (
        parsed !== undefined &&
        parsed.family === IPV4_FAMILY &&
        (parsed.address !== current.virtualIpv4 || parsed.prefix !== current.ipv4Prefix || this.usingFallbackDhcpIp)
      ) {
        nextIpv4 = parsed.address;
        nextPrefix = parsed.prefix;
        ipChanged = parsed.address !== current.virtualIpv4 || parsed.prefix !== current.ipv4Prefix;
        this.usingFallbackDhcpIp = false;
      }
    }

    const discoveredRoutes = extractRoutesFromTelemetry(probe);
    const mergedRoutes = mergeUniqueStrings(base.routes, discoveredRoutes);
    const prevNorm = normalizeRouteStrings(current.routes);
    const nextNorm = normalizeRouteStrings(mergedRoutes);
    const routesChanged = JSON.stringify(prevNorm) !== JSON.stringify(nextNorm);

    if (!ipChanged && !routesChanged) {
      return;
    }

    logInfo(
      `detected dynamic EasyTier TUN update ipChanged=${ipChanged} (${current.virtualIpv4}/${current.ipv4Prefix} -> ${nextIpv4}/${nextPrefix}) routesChanged=${routesChanged} (count=${nextNorm.length})`,
    );

    const updated: EasyTierTunRequest = {
      instanceId,
      attemptId,
      generation,
      dhcp: false,
      virtualIpv4: nextIpv4,
      ipv4Prefix: nextPrefix,
      virtualIpv6: current.virtualIpv6,
      ipv6Prefix: current.ipv6Prefix,
      mtu: current.mtu,
      magicDns: current.magicDns,
      enableExitNode: current.enableExitNode,
      forceGlobal: current.forceGlobal,
      noTun: false,
      routes: mergedRoutes,
      excludedRoutes: current.excludedRoutes,
      dnsAddresses: current.dnsAddresses,
      splitMode: current.splitMode,
      splitApps: current.splitApps,
      tomlConfig: current.tomlConfig,
    };

    this.enqueueOperation(async (): Promise<void> => {
      await this.handleStartOrUpdateRequest(updated);
    });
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
    this.clearStableDebounceTimer();
    this.clearRetryTimer();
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
        await this.reattachCurrentTunIfAlive(this.lastSuccessfulRequest.instanceId);
      }
      return;
    }
    if (!deferred) {
      if (this.lastSuccessfulRequest) {
        await this.reattachCurrentTunIfAlive(this.lastSuccessfulRequest.instanceId);
      }
      return;
    }
    const nextBuilt = buildEasyTierVpnConfig(deferred, this.context.applicationInfo.name);
    if (this.currentTunFd > 0 && nextBuilt.routeSignature === this.currentRouteSignature) {
      await this.reattachCurrentTunIfAlive(deferred.instanceId);
      logInfo(`kernel restart reused existing TUN fd=${this.currentTunFd} (routes unchanged)`);
      return;
    }
    await this.handleStartOrUpdateRequest(deferred);
  }

  private async reattachCurrentTunIfAlive(instanceId: string): Promise<boolean> {
    if (this.currentTunFd <= 0) {
      return false;
    }
    if (this.bridge === undefined) {
      return true;
    }
    try {
      return await this.attachFdToBridge(this.bridge, instanceId, this.currentTunFd);
    } catch (err) {
      logWarn(`reattachCurrentTunIfAlive failed: ${describeError(err as Error)}`);
      return false;
    }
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
        this.enqueueOperation(async (): Promise<void> => {
          await this.stopNativeIfRunning(failed.instanceId, 'tun_setup_exhausted');
        });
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

  private async stopNativeIfRunning(instanceId: string, reason: string): Promise<void> {
    const targetId = this.runningNativeInstanceId.length > 0 ? this.runningNativeInstanceId : instanceId;
    this.runningNativeInstanceId = '';
    this.bridge?.clearProtectCallback?.();
    if (targetId.length > 0 && this.bridge?.stopInstance !== undefined) {
      try {
        await withTimeout<boolean>(
          Promise.resolve(this.bridge.stopInstance(targetId)),
          PLATFORM_OP_TIMEOUT_MS,
          'EasyTier.stopInstance',
        );
        logInfo(`native EasyTier stopped instance=${targetId} (${reason})`);
      } catch (err) {
        logError(`native EasyTier stopInstance failed (${reason}): ${describeError(err as Error)}`);
      }
    }
  }

  private async teardownCurrentTunnel(reason: string): Promise<void> {
    this.clearTimers();
    this.pendingSetup = undefined;
    this.kernelRestartActive = false;
    this.restartDeferredRequest = undefined;
    this.retryCount = 0;
    this.usingFallbackDhcpIp = false;

    const stoppingId = this.currentInstanceId.length > 0
      ? this.currentInstanceId
      : this.runningNativeInstanceId;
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
    this.lastRequestedBase = undefined;
    this.lastEnqueuedWantKey = '';

    await this.stopNativeIfRunning(stoppingId, reason);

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

  private clearRetryTimer(): void {
    if (this.retryTimer >= 0) {
      clearTimeout(this.retryTimer);
      this.retryTimer = -1;
    }
  }

  private clearTelemetryTimer(): void {
    if (this.telemetryTimer >= 0) {
      clearInterval(this.telemetryTimer);
      this.telemetryTimer = -1;
    }
    this.telemetryInFlight = false;
  }

  private clearTimers(): void {
    this.clearStableDebounceTimer();
    this.clearRetryTimer();
    this.clearTelemetryTimer();
  }
}
