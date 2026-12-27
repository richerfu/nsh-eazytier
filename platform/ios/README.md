# iOS / iPadOS Platform Integration (`platform/ios/`)

Supports iPhone & iPad (`aarch64-apple-ios`, `aarch64-apple-ios-sim`), enforcing iOS Single-TUN exclusivity and the 50 MB `NEPacketTunnelProvider` memory ceiling.

## Files
- `EasyTierPacketTunnelProvider.swift` — Implements:
  - `EasyTierPacketTunnelProvider`: links all 7 exported C-ABI symbols from `crates/easytier-gui-core/src/ffi.rs` (`easytier_gui_start_instance`, `easytier_gui_get_mobile_tun_config_json`, `easytier_gui_attach_tun_fd`, `easytier_gui_collect_info_json`, `easytier_gui_stop_instance`, `easytier_gui_register_socket_protector`, `easytier_gui_last_error`), polls real DHCP leases up to `5s` (zero hardcoded fallback IPs), installs the explicit masked IPv4 subnet route + advertised routes + Magic DNS / custom / fallback DNS (`223.5.5.5`, `1.1.1.1`), attaches the live kernel `utun` fd, guards the 50 MB `os_proc_available_memory()` budget, and serves real `RunningInstanceInfo` JSON via `handleAppMessage`.
  - `EasyTierIosHostBridge`: observes `.NEVPNStatusDidChange` so `easytier.vpnReady` emits exclusively on `.connected`, emits `easytier.vpnStopped` on `.disconnected`, and polls `sendProviderMessage` every `1s` for `easytier.vpnTelemetry` matching `src/platform/mobile.rs`.
- `PacketTunnel.entitlements` — NetworkExtension (`packet-tunnel-provider`) + App Group (`group.com.eazytier.eazytier`) entitlements for the `com.eazytier.eazytier.packet-tunnel` extension target.
- `LaunchScreen.storyboard` — Adaptive Light/Dark launch screen (`systemGroupedBackgroundColor`, `#F2F2F7` Light / Dark OLED grouped canvas) centering `SplashIcon` (`assets/icon/splash-icon.png` transparent continuous-squircle emblem — zero stiff 90° square launch image).

## Build & Package (`nsh 0.11.0`)
```sh
# Typecheck Swift PacketTunnel & HostBridge against iOS SDK
xcrun --sdk iphoneos swiftc -typecheck -target arm64-apple-ios15.0 platform/ios/EasyTierPacketTunnelProvider.swift

# Build iOS Simulator .app (universal iPhone + iPad)
nsh package . --target ios-simulator

# Install & launch on booted Simulator
xcrun simctl install booted .nsh/out/ios-simulator/EasyTier.app
xcrun simctl launch booted com.eazytier.eazytier

# Build signed device IPA (requires Apple Developer provisioning profile w/ PacketTunnel entitlement)
nsh package . --target ios
```
