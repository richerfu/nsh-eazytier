# nsh-eazytier

Cross-platform **EasyTier `v2.7.2`** GUI written in pure Rust on top of **[Native Shell (`nsh 0.11.0`)](https://github.com/longbridge/nsh)** with an adaptive consumer-grade **NSH Grass-Green (`#c6ef6a`)** interface across **Windows, macOS, Linux, Android, iOS/iPadOS, and HarmonyOS**.

<p align="center">
  <img src="assets/icon/icon.svg" alt="EasyTier App Icon" width="112" height="112" />
</p>

## Highlights

- **Real Embedded EasyTier `v2.7.2` Runtime**: Links upstream `EasyTier/EasyTier` (`v2.7.2`) in-process via `EmbeddedEasyTierDriver` (`TomlConfigLoader`, `NativeInstanceManager`, QUIC / WebSocket / WireGuard / Zstd / DERP / AES-GCM / DHCP / Magic DNS / SOCKS5 / Port Forwarding / VPN Portal / ACL / `smoltcp` & kernel TUN + mobile `tunFd` injection via NSH host events and 7 exported C-ABI FFI symbols), alongside `ProcessCliDriver` for `Service` / `Remote` RPC modes.
- **Full EasyTier `v2.7.2` Schema Parity**: Lossless TOML round-trip editing (`toml_edit` preserving comments and unknown keys), all `NetworkConfig` & `NetworkFlags` fields, ACL chains & `[acl.group]` CRUD, `[dns.zones]`, port forwards, subnet proxy, WireGuard portal clients, QR / `easytier://v1/...` URI / CLI / DERP sharing, and built-in async TCP / HTTP / TLS / DNS / STUN diagnostics.
- **3 Adaptive Device Shells**:
  - **Desktop** (macOS AppKit, Windows Win32/Direct2D, Linux GTK 4, HarmonyOS 2-in-1): Full-height frosted sidebar, hidden titlebar, Command Palette (`⌘K` / `Ctrl+K`), native system tray & close-to-tray, dedicated Preferences child window (`⌘,`).
  - **Pad & Foldable** (iPadOS, Android Tablet, HarmonyOS Tablet/Foldable): Adaptive rail / master-detail layout with foldable crease awareness and responsive inspector sheets.
  - **Mobile-Native Phone** (iOS, Android, HarmonyOS Phone): Borderless Large-Title home, translucent glass 4-tab bar with WCAG-AA contrast (`#3f7306` Light / `#c6ef6a` Dark), native `NavStack` sub-pages, Bottom Sheet modals, predictive back handling, and HarmonyOS `LIVE_VIEW` notification capsule.
- **Unified Package / Bundle Identifier**: `com.eazytier.eazytier` across `nsh.json`, `src/lib.rs`, and all 6 platform implementations under `platform/`.

## Supported Platforms (`platform/`)

| Platform | Native UI Backend | Native Host / Tunnel Integration |
|---|---|---|
| **macOS** | AppKit, Core Animation, CoreText (`nsh-platform-macos`) | [`platform/macos/`](platform/macos/) — Apple HIG continuous-squircle `.icns` builder, entitlements & `launchd` daemon plist |
| **Windows** | Win32, Direct2D, DirectWrite (`nsh-platform-windows`) | [`platform/windows/`](platform/windows/) — Windows Service install/uninstall script & multi-size `.ico` |
| **Linux** | GTK 4.14+, Pango (`nsh-platform-linux`) | [`platform/linux/`](platform/linux/) — `systemd` unit & XDG `.desktop` (`easytier://` handler) |
| **Android** | Android Views (`nsh-platform-android`) | [`platform/android/`](platform/android/) — `EasyTierVpnService.kt` (pre-TUN DHCP IP, explicit subnet route, API 34+ `specialUse` FGS, sandbox `EASYTIER_DATA_DIR`), Quick Tile, SplashScreen themes & manifest snippet |
| **iOS / iPadOS** | UIKit, CoreText (`nsh-platform-ios`) | [`platform/ios/`](platform/ios/) — `EasyTierPacketTunnelProvider.swift` (C-ABI FFI, DHCP lease poll, `utun` attach, `.NEVPNStatusDidChange` lifecycle, `1s` telemetry, 50 MB memory guard), adaptive `LaunchScreen.storyboard` & entitlements |
| **HarmonyOS** | ArkUI (`nsh-platform-harmonyos 0.11.0`) | [`platform/harmonyos/`](platform/harmonyos/) — strict ArkTS `:vpn` `EasyTierVpnExtensionAbility.ets`, `VpnContinuousTask.ets`, `EasyTierHostProvider.ets`, pure-C11 `libeasytier_vpn_napi.so` FFI shim & staging script |

## Workspace Layout

```text
.
├── Cargo.toml                 # Workspace manifest (default: desktop-runner, highlight, embedded-easytier)
├── nsh.json                   # NSH 0.11.0 app manifest (id: com.eazytier.eazytier, icon, capabilities, 6-OS config)
├── assets/icon/               # Master SVG/PNG, macOS squircle, transparent splash emblem, tray template, .ico
├── crates/easytier-gui-core/  # Core domain model, lossless TOML/URI/WG codecs, probes, EmbeddedEasyTierDriver, C-ABI FFI, mesh_hub example
├── src/
│   ├── lib.rs                 # NSH native_module entry (`App`, deep links, open files, shared text, desktop tray)
│   ├── main.rs                # Standalone desktop binary (`easytier-gui`)
│   ├── pages/                 # Networks, Peers/Routes/Portal, Editor, Diagnostics, Settings, Modals
│   ├── platform/              # Desktop, Mobile (iOS/Android), and HarmonyOS host event bridges
│   ├── shell/                 # Adaptive Device, Desktop, Pad/Foldable, and Phone shells
│   ├── state/                 # Reactive AppStore, i18n (zh-CN / en-US), telemetry & stale guards
│   └── ui/                    # Grass-Green theme tokens, charts, controls, icons, overlays, QR
├── platform/                  # Per-platform native VPN extensions, C11 N-API shim, host bridges, service units & READMEs
├── design/                    # 3-device design specifications, theme.json tokens & interactive HTML prototype
├── docs/platform-build-guide.md # Detailed 6-platform cross-compilation & packaging guide
└── tests/app_flows.rs         # Headless 3-viewport NSH E2E UI & layout-bounds test suite
```

## Quick Start

### Prerequisites

- **Rust** (stable toolchain supporting Edition 2024 / `nsh 0.11.0`)
- **[`nsh 0.11.0` CLI](https://nsh.dev/docs/installation)** for cross-platform validation and packaging
- Platform SDKs for your target OS (Xcode for macOS/iOS, Android SDK/NDK r27+ for Android, DevEco Studio / OpenHarmony NDK API 20+ + `nsh-platform-harmonyos 0.11.0` for HarmonyOS, MSVC Build Tools for Windows, GTK 4.14+ for Linux)

### Run & Test Locally

```sh
# Run standalone desktop app (macOS / Windows / Linux)
cargo run --bin easytier-gui

# Run full workspace tests (unit + real 2-node encrypted EasyTier v2.7.2 mesh + 3-viewport UI E2E)
cargo test --workspace

# Strict lint check
cargo clippy --workspace --all-targets -- -D warnings

# Validate nsh.json manifest & Rust native module
nsh check . --format json
```

### Live Local Mesh Hub (E2E Testing)

```sh
# Spins up a real EasyTier v2.7.2 hub (10.188.88.1/24) + HTTP responder (10.188.88.1:18080)
# and prints ready-to-open `easytier://v1/...?autoconnect=1` URIs for all platforms
cargo run -p easytier-gui-core --example mesh_hub
```

### Package for Target Platforms

```sh
# macOS (.app bundle, ad-hoc signed)
nsh package . --target macos --sign - -o dist/macos

# iOS Simulator (universal iPhone + iPad .app)
nsh package . --target ios-simulator -o dist/ios-sim

# Android (.apk, arm64-v8a / armeabi-v7a)
nsh package . --target android --abi arm64-v8a -o dist/android

# HarmonyOS (DevEco Studio project + .hap; requires nsh-platform-harmonyos 0.11.0 on PATH)
nsh package . --target harmonyos -o dist/harmonyos

# Windows (run on Windows with MSVC Build Tools)
nsh package . --target windows -o dist/windows

# Linux (run on Linux with GTK 4.14+)
nsh package . --target linux -o dist/linux
```

See [docs/platform-build-guide.md](docs/platform-build-guide.md) for full 6-platform cross-compilation commands, Cargo feature gates (`--no-default-features` pure-Rust cross-checks, optional `kcp-proxy`), signing instructions, and native VPN bridge integration details.

## License

Licensed under [LGPL-3.0](Cargo.toml) (aligned with upstream EasyTier GUI licensing).
