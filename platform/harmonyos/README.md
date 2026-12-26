# HarmonyOS / OpenHarmony Platform Integration (`platform/harmonyos/`)

Supports **Phone, Tablet, Foldable, and HarmonyOS 2-in-1 PC** (`arm64-v8a`, API 20+ / HarmonyOS 6.x–7.0).

## Embedded EasyTier `v2.7.2` Architecture (Zero External `.har` Required)
`libnsh_platform_harmonyos.so` directly links `easytier-gui-core` with upstream **EasyTier `v2.7.2`** (`EmbeddedEasyTierDriver` + exported C-ABI symbols `easytier_gui_attach_tun_fd`, `easytier_gui_start_instance`, `easytier_gui_stop_instance`, `easytier_gui_register_socket_protector`, `easytier_gui_last_error`). No external `easytier-ohrs.har` is required:
- **Userspace `smoltcp` (`no_tun = true`) mode**: Runs 100% in-process inside `EntryAbility` with full AES-GCM peer mesh, DHCP virtual IP assignment, TCP/UDP port-forwarding, and RFC 1928 SOCKS5 proxy immediately out of the box.
- **System VPN TUN (`enable_tun = true`) mode**: `EasyTierVpnExtensionAbility` creates the HarmonyOS `vpn-tun` interface via `vpnExtension.createVpnConnection(context).create(vpnConfig)`, applies `protectProcessNet()` + per-socket `protect(fd)`, and publishes the live `tunFd` over the bundle-scoped `commonEventManager` channel (`com.eazytier.eazytier.event.VPN_STATE`, restricted to `com.eazytier.eazytier`) to `EasyTierHostProvider`, which emits `easytier.vpnReady` (`{ instanceId, attemptId, generation, tunFd, engineMode }`) into Rust `src/platform/harmonyos.rs` -> `EmbeddedEasyTierDriver::attach_tun_fd()`.

## Files
- `ets/vpnability/EasyTierVpnExtensionAbility.ets` — Self-contained Stage-Model `VpnExtensionAbility` staged automatically via `nsh.json` -> `harmonyos.extensionAbilities[].srcFile`. Implements API 24+ `myParams` unwrap, descriptor-free bootstrap Want, per-socket `protect(fd)` + fail-stop + API 22+ `protectProcessNet()`, Magic DNS (`100.100.100.101/32`), API 22+ split-tunnel `''` quirk, `500ms` route debounce, TUN-preserving `beginKernelRestart`/`completeKernelRestart`, 3-retry rollback, and bundle-scoped `EASYTIER_VPN_STATE_EVENT` readiness/error/stop publication (never reporting ready before `tunFd > 0`).
- `ets/providers/EasyTierHostProvider.ets` — `NshSurface` host channel provider (`attachEasyTierHostBridge(surface, context)`) bridging `easytier.vpnStart`/`Stop`/`ClearFence`, bundle-scoped `VPN_STATE` `tunFd` handoff, API 26 `VpnObserver` denial detection, `NotificationKit` `SlotType.LIVE_VIEW` + `BackgroundMode.DATA_TRANSFER`, `@kit.ScanKit`, `@kit.ShareKit` (`knockShare`), `dlpAntiPeep`, `easytier.importConfig`, and `bundleManager.getAllBundleInfo`.
- `libs/` — Optional drop-in location if a consumer explicitly wants to override the built-in `EmbeddedEasyTierDriver` with an external `easytier-ohrs.har` via `registerEasyTierNativeBridge` / `registerEasyTierOhrsBridge`.

## Build, Package & Live Run (`nsh 0.11.0`)
```sh
# 1. Package DevEco project & unsigned debug HAP (arm64-v8a)
nsh package . --target harmonyos --debug -o /tmp/et-e2e-ohos

# 2. DevEco HarmonyOS Simulator (accepts unsigned debug HAP directly)
hdc -t 127.0.0.1:5555 install /tmp/et-e2e-ohos/entry/build/default/outputs/default/entry-default-unsigned.hap
hdc -t 127.0.0.1:5555 shell aa start -a EntryAbility -b com.eazytier.eazytier -U "easytier://v1/<payload>?autoconnect=1"

# 3. Physical Huawei HarmonyOS Device (requires Huawei AGC debug profile for com.eazytier.eazytier + device UDID)
#    Open the generated project once in DevEco Studio -> File -> Project Structure -> Signing Configs
#    (nsh preserves signingConfigs across rebuilds), then:
hdc -t <device_id> install /tmp/et-e2e-ohos/entry/build/default/outputs/default/entry-default-signed.hap
hdc -t <device_id> shell aa start -a EntryAbility -b com.eazytier.eazytier
```
