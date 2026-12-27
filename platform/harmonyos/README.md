# HarmonyOS / OpenHarmony Platform Integration (`platform/harmonyos/`)

Supports **Phone, Tablet, Foldable, and HarmonyOS 2-in-1 PC** (`arm64-v8a`, API 20+ / HarmonyOS 6.x–7.0).

## Extension-Embedded EasyTier `v2.7.2` Architecture (Zero External `.har` Required)
`libnsh_platform_harmonyos.so` directly links `easytier-gui-core` with upstream **EasyTier `v2.7.2`** (`EmbeddedEasyTierDriver` + exported C-ABI symbols `easytier_gui_attach_tun_fd`, `easytier_gui_start_instance`, `easytier_gui_stop_instance`, `easytier_gui_collect_info_json`, `easytier_gui_register_socket_protector`, `easytier_gui_last_error`).

Because HarmonyOS runs `EasyTierVpnExtensionAbility` in a separate **`:vpn` OS process** (`com.eazytier.eazytier:vpn`), kernel `tunFd` and `VpnConnection.protectProcessNet()` / `protect(fd)` only exist inside `:vpn`:
- **System VPN TUN (`enable_tun = true`) mode**: `EasyTierVpnExtensionAbility` dynamically loads `libeasytier_vpn_napi.so` (`platform/harmonyos/cpp/easytier_vpn_napi.c`, pure C11 — zero `libc++_shared.so` dependency), which `dlopen`s `libnsh_platform_harmonyos.so` inside `:vpn` and runs `EmbeddedEasyTierDriver` directly inside `:vpn`:
  - **Static IPv4**: builds an API 26 `VpnConfig` (concrete arrays for `addresses`, non-empty `routes` including the virtual subnet CIDR, `dnsAddresses`, `searchDomains`, `trustedApplications`, `blockedApplications`), creates `vpn-tun`, calls `protectProcessNet()`, and calls `startInstance(id, toml, tunFd)`.
  - **DHCP (`dhcp = true` / empty `virtualIpv4`)**: starts `startInstance(id, toml, -1)` inside `:vpn` on physical Wi-Fi/5G (protected via `protect(fd)`), polls `collectInfoJson(id)` for the real DHCP virtual IPv4 lease + peer subnet routes, creates `vpn-tun` with that exact DHCP IP & subnet CIDR, calls `protectProcessNet()`, and calls `attachTunFd(id, tunFd)`.
  - Publishes bundle-scoped `com.eazytier.eazytier.event.VPN_STATE` (`kind: 'ready', engineMode: 'extension-embedded'`, 1Hz `kind: 'telemetry', telemetryJson`, `kind: 'stopped'`, `kind: 'error'`) back to `EasyTierHostProvider` in `EntryAbility`.
- **Userspace `smoltcp` (`no_tun = true`) mode**: Runs 100% in-process inside `EntryAbility` with full AES-GCM peer mesh, DHCP virtual IP assignment, TCP/UDP port-forwarding, and RFC 1928 SOCKS5 proxy without invoking `VpnExtensionAbility`.

## Files
- `cpp/easytier_vpn_napi.c`, `cpp/CMakeLists.txt`, `cpp/types/libeasytier_vpn_napi/` — Pure-C11 HarmonyOS N-API shim (`libeasytier_vpn_napi.so`) exposing async deadlock-free `startInstance`, `stopInstance`, `attachTunFd`, `collectInfoJson`, `registerProtectCallback`, `clearProtectCallback`, `lastError`, `isAvailable` inside `:vpn`.
- `ets/vpnability/EasyTierVpnExtensionAbility.ets` — Self-contained Stage-Model `VpnExtensionAbility` staged automatically via `nsh.json` -> `harmonyos.extensionAbilities[].srcFile`. Implements API 26 `EasyTierVpnConfig` (always non-empty `routes`), static + DHCP `:vpn` in-process EasyTier startup, dynamic DHCP/peer-route TUN refresh, per-socket `protect(fd)` + API 22+ `protectProcessNet()`, Magic DNS (`100.100.100.101/32`), 1Hz telemetry publication, `500ms` route debounce, TUN-preserving `beginKernelRestart`/`completeKernelRestart`, and 3-retry rollback.
- `ets/vpnability/VpnContinuousTask.ets` — `Paws`-aligned `dataTransfer` continuous background task manager using `startBackgroundRunning(context, ['dataTransfer'], agent)`, binding updates directly to `task.notificationId` with `NOTIFICATION_CONTENT_SYSTEM_LIVE_VIEW` (`typeCode: 8`) + `downloadTemplate` + `30s` real tunnel byte-counter refresh + `continuousTaskCancel` listener (preserving healthy `:vpn` tunnels on 10-minute idle cancellation and restoring on foreground return).
- `ets/providers/EasyTierHostProvider.ets` — `NshSurface` host channel provider (`attachEasyTierHostBridge(surface, context)`) bridging `easytier.vpnStart`/`Stop`/`Reconnect`/`ClearFence`, bundle-scoped `VPN_STATE` (`easytier.vpnConnecting`, `easytier.vpnReady`, `easytier.vpnTelemetry`, `easytier.vpnStopped`, `easytier.vpnError`), API 26 `VpnObserver` denial detection, `VpnContinuousTask` lifecycle + `AbilityLifecycleCallback` foreground restoration, `@kit.ScanKit`, `@kit.ShareKit` (`knockShare`), `dlpAntiPeep`, and `easytier.importConfig`.
- `resources/{base,dark}/element/color.json` & `scripts/wire_ohos_stage.sh` — Light (`#F2F2F7`) & Dark (`#0C0E12`) `start_window_background` splash resources plus automated staging of `assets/icon/splash-icon.png` as `$media:start_window_icon` (transparent-background sculpted rounded emblem — zero stiff 90° square flash on launch) and compilation of `libeasytier_vpn_napi.so`.
- `libs/` — Optional drop-in location if a consumer explicitly overrides the built-in `:vpn` N-API bridge via `registerEasyTierNativeBridge`.

## Build, Package & Live Run (`nsh 0.11.0`)
```sh
# 1. Package DevEco project (arm64-v8a)
nsh package . --target harmonyos --debug -o /tmp/eazytier-ohos-device

# 2. Compile pure-C11 `libeasytier_vpn_napi.so` into `entry/libs/arm64-v8a/` and wire `entry/oh-package.json5` + `entry/build-profile.json5`
#    (plus `attachEasyTierHostBridge` in `entry/src/main/ets/pages/Index.ets`), then run `hvigorw assembleHap`.

# 3. Physical Huawei HarmonyOS Device (preserve signing config & install in-place without uninstalling so granted VPN consent persists):
hdc -t <device_id> install /tmp/eazytier-ohos-device/entry/build/default/outputs/default/entry-default-signed.hap
hdc -t <device_id> shell aa start -a EntryAbility -b com.eazytier.eazytier
```
