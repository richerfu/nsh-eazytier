# nsh-eazytier

<p align="center">
  <img src="assets/icon/icon.svg" alt="EasyTier App Icon" width="108" height="108" />
</p>

<p align="center">
  <strong>Pure-Rust cross-platform EasyTier <code>v2.7.2</code> Mesh VPN GUI</strong><br />
  Built on <a href="https://github.com/longbridge/nsh">Native Shell (<code>nsh 0.11.0</code>)</a> with an adaptive NSH Grass-Green (<code>#c6ef6a</code>) native UI across<br />
  <strong>macOS · Windows · Linux · Android · iOS / iPadOS · HarmonyOS</strong> (Phone · Pad / Foldable · Desktop)
</p>

`nsh-eazytier` embeds the official upstream [`EasyTier/EasyTier`](https://github.com/EasyTier/EasyTier) `v2.7.2` Rust core directly in-process (`EmbeddedEasyTierDriver` + 7 exported C-ABI FFI symbols for out-of-process OS VPN extensions) while supporting `Service` and `Remote` RPC modes on Desktop — unified under bundle/package ID `com.eazytier.eazytier` with zero WebView overhead.

## Screenshots

### Desktop (macOS / Windows / Linux / HarmonyOS 2-in-1)

<p align="center">
  <img src="docs/screenshots/desktop-overview.png" alt="Desktop Overview — Connected Mesh with Frosted Sidebar, Hero Card, Live Throughput Chart, and Active Peers" width="100%" /><br />
  <sub><strong>Networks Overview</strong> — Full-height frosted sidebar, hidden titlebar, Grass-Green Hero card with in-switch connecting spinner, live throughput chart, and active P2P peers.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/desktop-peers-drawer.png" alt="Desktop Peers & Routes — Zero-Squeeze Right Slide-Over Peer Inspector Drawer" width="100%" /><br />
  <sub><strong>Peers &amp; Routes + Overlay Inspector</strong> — Zero-squeeze right slide-over Peer Inspector drawer with single close control, NAT/latency metrics, and protocol inspection.</sub>
</p>

### Pad & Foldable (iPadOS / Android Tablet / HarmonyOS Tablet)

<p align="center">
  <img src="docs/screenshots/pad-overview.png" alt="Pad Landscape — Adaptive 3-Pane Master-Detail Layout Connected to 3 Mesh Peers" width="100%" /><br />
  <sub><strong>Adaptive Pad &amp; Foldable Shell</strong> — Responsive rail and master-detail layout with foldable crease awareness, segmented Settings tabs, and overlay inspector sheets.</sub>
</p>

### Mobile Phone (HarmonyOS / iOS / Android)

<table>
  <tr>
    <td align="center" width="24%">
      <img src="docs/screenshots/mobile-home-connected.png" alt="Mobile Connected Home" width="100%" /><br />
      <sub><strong>Connected Home</strong><br />Virtual IP, capability chips, 72pt sparkline &amp; live peers</sub>
    </td>
    <td align="center" width="24%">
      <img src="docs/screenshots/mobile-home-idle.png" alt="Mobile Idle Home" width="100%" /><br />
      <sub><strong>Idle Home</strong><br />2×2 inset summary tiles, quick actions &amp; saved networks</sub>
    </td>
    <td align="center" width="24%">
      <img src="docs/screenshots/mobile-tools.png" alt="Mobile Network Tools" width="100%" /><br />
      <sub><strong>Network Tools</strong><br />TCP / HTTP / TLS / DNS / STUN probes &amp; log jump</sub>
    </td>
    <td align="center" width="24%">
      <img src="docs/screenshots/mobile-settings.png" alt="Mobile Inset-Grouped Settings" width="100%" /><br />
      <sub><strong>L1 → L2 Settings</strong><br />Inset-grouped navigation, logs &amp; diagnostics, backup</sub>
    </td>
  </tr>
</table>

## Highlights

- **Official Embedded EasyTier `v2.7.2` Runtime**: Links upstream `EasyTier/EasyTier` (`v2.7.2`) in-process via `EmbeddedEasyTierDriver` (`TomlConfigLoader`, `NativeInstanceManager`, QUIC / WebSocket / WireGuard / Zstd / DERP / AES-GCM / DHCP / Magic DNS / SOCKS5 / Port Forwarding / VPN Portal / ACL / `smoltcp` & kernel TUN + mobile `tunFd` injection via NSH host events and C-ABI FFI), alongside `ProcessCliDriver` for `Service` / `Remote` RPC modes.
- **Full EasyTier `v2.7.2` Schema Parity**: Lossless TOML round-trip editing (`toml_edit` preserving comments and unknown keys), complete `NetworkConfig` & `NetworkFlags` coverage, ACL chains & `[acl.group]` CRUD, `[dns.zones]`, port forwards, subnet proxy, WireGuard portal clients, QR / `easytier://v1/...` URI / CLI / DERP sharing, and async TCP / HTTP / TLS / DNS / STUN diagnostic probes.
- **3 Adaptive Device Shells**:
  - **Desktop** (macOS AppKit, Windows Win32/Direct2D, Linux GTK 4, HarmonyOS 2-in-1): Full-height frosted sidebar, hidden titlebar with OS caption-inset safety, Command Palette (`⌘K` / `Ctrl+K`), native system tray & close-to-tray, dedicated Preferences child window (`⌘,`), zero-squeeze overlay right drawers (Peer Inspector & live TOML Preview), and inline switch connecting spinner.
  - **Pad & Foldable** (iPadOS, Android Tablet, HarmonyOS Tablet/Foldable): Adaptive rail / master-detail layout with foldable crease awareness, segmented Settings category bar, and overlay inspector sheets.
  - **Mobile Phone** (HarmonyOS, iOS, Android): Borderless enriched Home (connected capability chips, `72pt` live sparkline, live peers; idle `2×2` summary tiles & Quick Actions), dedicated pure `工具` (Network Tools) tab with `设置 → 日志与诊断`, `nsh-music`-style L1 → L2 inset-grouped Settings on native `NavStack`, Bottom Sheet modals, predictive back handling, and `Paws`-aligned HarmonyOS `DATA_TRANSFER` continuous task & `LIVE_VIEW` notification capsule.
- **Unified Package / Bundle Identifier**: `com.eazytier.eazytier` across `nsh.json`, `src/lib.rs`, and all 6 platform integrations under `platform/`.

## Using EasyTier with Paws on HarmonyOS

Enable VPN coexistence in the network editor, bind SOCKS5 to `127.0.0.1`,
save and connect. Wait for DHCP to assign the virtual address and prefix.
Copy the Clash or sing-box rules, then open **Settings → Overrides → Mesh**
in Paws for the desired subscription. Import, check the port and subnets,
preview and apply in rule mode. Paws manages the system VPN. EasyTier runs
without a TUN device and handles TCP to the selected private IPv4 networks.

For IPv4 UDP, ping and Magic DNS, enable **UDP, ping and Magic DNS** on
the service in Paws. Older saved services keep their TCP-only behavior
until enabled. The HarmonyOS companion uses UDP on the same loopback port
number as the unauthenticated TCP listener. It forwards unfragmented UDP,
relays ICMPv4 Echo and looks up peer IPv4 addresses from the live route
table. Standard SOCKS5 exports remain TCP-only.

Check the local listeners in Paws, then test a known service by both IP
and hostname, for example `http://laptop.et.net:8080`. Peer lookups require
UDP DNS through the system VPN and a matching subnet in Paws. A listener
check alone cannot confirm that a peer is online. Update Paws if the port
or prefix changes.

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
├── Cargo.toml                   # Workspace manifest (default: desktop-runner, highlight, embedded-easytier)
├── nsh.json                     # NSH 0.11.0 app manifest (id: com.eazytier.eazytier, icon, capabilities, 6-OS config)
├── assets/icon/                 # Master SVG/PNG, macOS squircle, transparent splash emblem, tray template, .ico
├── crates/easytier-gui-core/    # Core domain model, lossless TOML/URI/WG codecs, probes, EmbeddedEasyTierDriver, C-ABI FFI, mesh_hub example
├── src/
│   ├── lib.rs                   # NSH native_module entry (`App`, deep links, open files, shared text, desktop tray)
│   ├── main.rs                  # Standalone desktop binary (`easytier-gui`)
│   ├── pages/                   # Networks, Peers/Routes/Portal, Editor, Tools/Diagnostics, Settings, Modals
│   ├── platform/                # Desktop, Mobile (iOS/Android), and HarmonyOS host event bridges
│   ├── shell/                   # Adaptive Device, Desktop, Pad/Foldable, and Phone shells
│   ├── state/                   # Reactive AppStore, i18n (zh-CN / en-US), telemetry & stale guards
│   └── ui/                      # Grass-Green theme tokens, charts, controls, icons, overlays, QR
├── platform/                    # Per-platform native VPN extensions, C11 N-API shim, host bridges, service units & READMEs
├── docs/
│   ├── screenshots/             # 3-device privacy-clean product screenshots
│   └── platform-build-guide.md  # Detailed 6-platform cross-compilation & packaging guide
├── design/                      # 3-device design specifications, theme.json tokens & interactive HTML prototype
└── tests/app_flows.rs           # Headless 3-viewport NSH E2E UI & layout-bounds test suite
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
