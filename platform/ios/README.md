# iOS / iPadOS Platform Integration (`platform/ios/`)

Supports iPhone & iPad (`aarch64-apple-ios`, `aarch64-apple-ios-sim`), enforcing iOS Single-TUN exclusivity and the 50 MB `NEPacketTunnelProvider` memory ceiling.

## Files
- `EasyTierPacketTunnelProvider.swift` — Implements `NEPacketTunnelProvider` (IPv4/IPv6 + Subnet Proxy routes + Magic DNS `100.100.100.101` + 50 MB `os_proc_available_memory()` watchdog) and `EasyTierIosHostBridge` matching `src/platform/mobile.rs`.
- `PacketTunnel.entitlements` — NetworkExtension (`packet-tunnel-provider`) + App Group (`group.com.eazytier.eazytier`) entitlements for the `com.eazytier.eazytier.packet-tunnel` extension target.

## Build & Package (`nsh 0.11.0`)
```sh
# Build iOS Simulator .app (universal iPhone + iPad)
nsh package . --target ios-simulator

# Install & launch on booted Simulator
xcrun simctl install booted .nsh/out/ios-simulator/EasyTier.app
xcrun simctl launch booted com.eazytier.eazytier

# Build signed device IPA (requires Apple Developer provisioning profile w/ PacketTunnel entitlement)
nsh package . --target ios
```
