# EasyTier GUI — Per-Platform Native Integration (`platform/`)

Each target OS maintains its own native host extensions, entitlements, service definitions, and packaging instructions under `platform/<os>/`, cleanly decoupled from the shared Pure-Rust `nsh 0.11.0` UI (`src/`) and EasyTier core (`crates/easytier-gui-core/`).

## Directory Index

| Platform | Directory | Native Assets & Responsibilities | Rust Adapter |
|---|---|---|---|
| **HarmonyOS / OpenHarmony** | [`platform/harmonyos/`](./harmonyos/README.md) | `VpnExtensionAbility` (`EasyTierVpnExtensionAbility.ets`), `NshSurface` host bridge (`EasyTierHostProvider.ets`), optional `libs/easytier-ohrs.har` | `src/platform/harmonyos.rs` |
| **Android** | [`platform/android/`](./android/README.md) | `EasyTierVpnService.kt` (`VpnService`, `EasyTierQuickTileService`, host bridge), `AndroidManifest.snippet.xml` | `src/platform/mobile.rs` (`AndroidBridge`) |
| **iOS / iPadOS** | [`platform/ios/`](./ios/README.md) | `EasyTierPacketTunnelProvider.swift` (`NEPacketTunnelProvider` + 50 MB memory watchdog + host bridge), `PacketTunnel.entitlements` | `src/platform/mobile.rs` (`IosBridge`) |
| **macOS** | [`platform/macos/`](./macos/README.md) | `EasyTier.entitlements`, `com.eazytier.eazytier.daemon.plist.template` (`launchd` system daemon) | `src/platform/desktop.rs` (`DesktopBridge`) |
| **Windows** | [`platform/windows/`](./windows/README.md) | `install-service.ps1` (`EasyTierGuiService` install/start/stop/uninstall PowerShell helper) | `src/platform/desktop.rs` (`DesktopBridge`) |
| **Linux** | [`platform/linux/`](./linux/README.md) | `easytier-gui.service.template` (`systemd` daemon unit), `com.eazytier.eazytier.desktop` (XDG desktop + `easytier://` URI handler) | `src/platform/desktop.rs` (`DesktopBridge`) |

## Shared Rust ↔ Native Host Event Contract (`host_post` / `on_host_event`)

| Event Name | Direction | Platforms | Purpose |
|---|---|---|---|
| `easytier.vpnStart` / `easytier.androidVpnStart` / `easytier.iosTunnelStart` | Rust → Host | HarmonyOS, Android, iOS | Initiate OS VPN consent & establish TUN interface with routes, Magic DNS (`100.100.100.101`), and Split Tunnel lists |
| `easytier.vpnStop` / `easytier.androidVpnStop` / `easytier.iosTunnelStop` | Rust → Host | HarmonyOS, Android, iOS | Tear down active TUN generation cleanly |
| `easytier.vpnClearFence` | Rust → Host | HarmonyOS | Clean residual orphan VPN session on cold-start recovery |
| `easytier.vpnReady` / `easytier.vpnError` | Host → Rust | HarmonyOS, Android, iOS | Confirm TUN readiness (never fake-connected on pending consent Promise) or report fatal error |
| `easytier.liveView` / `easytier.androidQuickTile` | Rust → Host | HarmonyOS, Android | Throttled live connection status sync (`5s` min / `30s` heartbeat on HarmonyOS `LIVE_VIEW`) |
| `easytier.antiPeep` | Host → Rust | HarmonyOS | Forward `dlpAntiPeep` onlooker masking flag (`{ active: boolean }`) |
| `easytier.qrScan` → `easytier.qrScanResult` | Rust ↔ Host | HarmonyOS, Android, iOS | Invoke native camera QR scanner and return scanned `easytier://` URI or TOML text |
| `easytier.knockShare` | Rust → Host | HarmonyOS | Trigger HarmonyOS Knock-to-Share / System Share sheet |
