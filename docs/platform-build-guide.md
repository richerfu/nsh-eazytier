# EasyTier GUI — 6-Platform Build & Integration Guide (`NSH 0.11.0`)

This repository is a pure-Rust cross-platform EasyTier GUI built on **Native Shell (`nsh 0.11.0`)** with full adaptive shells and native VPN/host bridges for **macOS, Windows, Linux, Android, iOS, and HarmonyOS**.

## 1. Cargo Architecture & Feature Gates

- **Unified Bundle / Package ID**: `com.eazytier.eazytier` (aligned across `nsh.json`, `src/lib.rs`, `platform/{macos,windows,linux,android,ios,harmonyos}/`, and all packaged manifests).
- **App Icons (`assets/icon/`)**: Spec-compliant NSH Grass-Green (`#c6ef6a`) 3-Node Mesh Prism on Obsidian Graphite (`#14161b`), centered within the 66% adaptive safe circle:
  - `assets/icon/icon.png` (`1024×1024` opaque RGB — referenced by `nsh.json` `"icon"` for macOS `AppIcon.icns`, iOS `AppIcon`, Android, Windows, Linux, and HarmonyOS `$media:layered_image`)
  - `assets/icon/adaptive-foreground.png` & `assets/icon/adaptive-background.png` (`1024×1024` adaptive/layered icon assets)
  - `assets/icon/tray-template.{svg,png}` (`44×44` `@2x` monochrome status bar template) and `assets/icon/icon.ico` (Windows multi-size)
- **`crates/easytier-gui-core`**:
  - `default = ["embedded-easytier", "full-transports"]`: Links the **real upstream EasyTier `v2.7.2` Rust API** in-process (`EmbeddedEasyTierDriver`, `TomlConfigLoader`, `NativeInstanceManager`, `CoreInstance`, `GlobalCtxEvent`, QUIC, WebSocket/TLS, WireGuard, Zstd, DERP endpoint discovery, Ring crypto, TUN/smoltcp, SOCKS5, DHCP, ACL, VPN Portal) with zero `bindgen`/`libclang` cross-compile blockers across macOS, iOS, iOS Simulator, Android, HarmonyOS, Windows, and Linux.
  - Optional `kcp-proxy` feature (`easytier/kcp` via `kcp-sys`/`bindgen`): opt-in when target C stdlib headers are configured in `BINDGEN_EXTRA_CLANG_ARGS`.
  - `--no-default-features`: 100% pure-Rust core (TOML v2.7.2 parser/lossless merger, validator, storage, WireGuard keygen, pure-Rust TCP/HTTP/TLS/DNS/STUN probes, `ProcessCliDriver` & `SimulatedDriver`) with **zero C/ASM/`ring`/`cc` dependencies**.
- **Root `easytier-gui`** (`Cargo.toml`):
  - `default = ["desktop-runner", "highlight", "embedded-easytier"]`: Enables standalone desktop binary (`src/main.rs`), TOML syntax highlighting (`nsh-base/highlight`), and in-process EasyTier `v2.7.2` runtime (`EmbeddedEasyTierDriver` as default primary engine; `ProcessCliDriver` for `Service`/`Remote` RPC; `SimulatedDriver` strictly for deterministic headless UI tests).
  - `--no-default-features --lib`: Pure-Rust library build with **zero `cc` / `onig_sys` / `ring` dependencies**, allowing cross-target verification on **all 6 Rust target triples** from any host without native C/C++ sysroots.
  - `nsh.json` (`"rust": "."`, `"root": "App"`): Links `easytier-gui` as a native Rust app (`#[native_module("easytier-gui/native")]`) into each platform's `nsh 0.11.0` runner.
- **Per-Platform Native Implementations (`platform/`)**:
  - `platform/macos/`: `EasyTier.entitlements`, `com.eazytier.eazytier.daemon.plist.template`, `README.md`
  - `platform/windows/`: `install-service.ps1`, `README.md`
  - `platform/linux/`: `easytier-gui.service.template`, `com.eazytier.eazytier.desktop`, `README.md`
  - `platform/android/`: `EasyTierVpnService.kt`, `AndroidManifest.snippet.xml`, `README.md`
  - `platform/ios/`: `EasyTierPacketTunnelProvider.swift`, `PacketTunnel.entitlements`, `README.md`
  - `platform/harmonyos/`: `ets/vpnability/EasyTierVpnExtensionAbility.ets`, `ets/providers/EasyTierHostProvider.ets`, `libs/`, `README.md`

## 2. 6-Platform Cross-Compilation Verification Commands

### Pure-Rust 6-Target Matrix (runs on any host, no cross-C sysroots needed)

```sh
for triple in \
  aarch64-apple-darwin \
  x86_64-pc-windows-msvc \
  aarch64-unknown-linux-gnu \
  aarch64-linux-android \
  aarch64-apple-ios \
  aarch64-unknown-linux-ohos
do
  cargo check -p easytier-gui-core --lib --target "$triple"
  cargo check --no-default-features --lib --target "$triple"
done
```

### Full-Feature (`desktop-runner` + `highlight`) Per-Target Requirements

| Platform | Target Triple | Required Toolchain / SDK | Verified Command |
|---|---|---|---|
| **macOS** | `aarch64-apple-darwin` | Xcode (macOS 14+ SDK) | `cargo check --all-targets` / `cargo build --bin easytier-gui` |
| **iOS** | `aarch64-apple-ios` | Xcode (iOS 15+ SDK) | `cargo check --lib --target aarch64-apple-ios` |
| **Android** | `aarch64-linux-android` | Android NDK r27+ (`ANDROID_NDK_HOME`) | `CC_aarch64_linux_android=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android26-clang AR_aarch64_linux_android=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64/bin/llvm-ar cargo check --lib --target aarch64-linux-android` |
| **HarmonyOS** | `aarch64-unknown-linux-ohos` | DevEco Studio / OpenHarmony NDK API 20+ (`OHOS_NDK_HOME`) | `CC_aarch64_unknown_linux_ohos=$OHOS_NDK_HOME/native/llvm/bin/clang AR_aarch64_unknown_linux_ohos=$OHOS_NDK_HOME/native/llvm/bin/llvm-ar CFLAGS_aarch64_unknown_linux_ohos="--target=aarch64-linux-ohos --sysroot=$OHOS_NDK_HOME/native/sysroot" cargo check --lib --target aarch64-unknown-linux-ohos` |
| **Windows** | `x86_64-pc-windows-msvc` | Windows 10 1809+ with MSVC C++ Build Tools (`cl.exe` for `nsh-platform-windows` `cxx_guard.cpp` & `onig_sys`) | `cargo check --all-targets` / `cargo build --release --bin easytier-gui` (on Windows host) |
| **Linux** | `aarch64-unknown-linux-gnu` / `x86_64-unknown-linux-gnu` | GTK 4.14+ (`libgtk-4-dev`, `pkg-config`) + C compiler (`gcc`/`clang`) | `cargo check --all-targets` / `cargo build --release --bin easytier-gui` (on Linux host) |

## 3. Packaging & Running with `nsh 0.11.0`

### Validate Manifest & Rust Crate

```sh
nsh check . --format json
nsh build .
```

> **Note on `nsh check` warning**: Upstream `nsh 0.11.0` core CLI logs a non-fatal `nsh-unknown-key` warning for the `"harmonyos"` section because HarmonyOS is handled by the external `nsh-platform-harmonyos` platform nshm. All core, macOS, iOS, and Android manifest keys validate with **0 errors and 0 warnings**.

### macOS (AppKit)

- **Prerequisites**: macOS 14+, Xcode Command Line Tools.
- **Package**:
  ```sh
  # Ad-hoc signed local bundle (produces EasyTier.app + EasyTier.entitlements)
  nsh package . --target macos --sign - -o dist/macos
  # Release signing (Developer ID)
  nsh package . --target macos --sign "Developer ID Application: <Team>" -o dist/macos
  ```
- **Standalone Rust runner**: `cargo run --bin easytier-gui`

### iOS / iPadOS (UIKit + `NEPacketTunnelProvider`)

- **Prerequisites**: macOS + Xcode (iOS 15+ SDK; ensure the installed iOS Simulator Runtime matches your Xcode SDK version via `xcodebuild -downloadPlatform iOS` so `actool` compiles `Assets.car` cleanly for `--target ios-simulator`).
- **Package**:
  ```sh
  # iOS Simulator universal bundle (iPhone + iPad)
  nsh package . --target ios-simulator -o dist/ios-sim
  # Device .ipa (requires Apple Development/Distribution signing identity + provisioning profiles)
  nsh package . --target ios --sign "Apple Development: <Team>" --profile app.mobileprovision --profile tunnel.mobileprovision -o dist/ios
  ```
- **Native VPN Bridge**: Embed [EasyTierPacketTunnelProvider.swift](../platform/ios/EasyTierPacketTunnelProvider.swift) + [PacketTunnel.entitlements](../platform/ios/PacketTunnel.entitlements) in the NetworkExtension target (`com.eazytier.eazytier.packet-tunnel`, `com.apple.developer.networking.networkextension`: `["packet-tunnel-provider"]`) and attach `EasyTierIosHostBridge` to `NshAppView`.

### HarmonyOS / OpenHarmony (ArkUI + `VpnExtensionAbility`)

- **Prerequisites**: DevEco Studio (OpenHarmony NDK API 20+, `ohpm`, `hvigorw`, `hdc`) and `nsh-platform-harmonyos 0.11.0` on `PATH` (or installed via `nsh add --path ../nsh-platform-harmonyos`; once `0.11.0` is published on crates.io, `nsh add nsh-platform-harmonyos`).
- **Package DevEco Studio Project & HAP**:
  ```sh
  export PATH="/path/to/nsh-platform-harmonyos/target/release:$PATH"
  # Release HAP (default arm64-v8a; use --debug for faster local iteration or --no-hap for project-only output)
  nsh package . --target harmonyos -o dist/harmonyos
  ```
- **Signing & Run**: Open `dist/harmonyos` (or `.nsh/harmonyos/project` for `nsh run . --target harmonyos`) in DevEco Studio → **File → Project Structure → Signing Configs** to configure debug/release signing (`nsh` preserves signing configs across rebuilds). For OpenHarmony devices/emulators, pass `--runtime-os openharmony`.
- **Native Bridges**:
  - [EasyTierVpnExtensionAbility.ets](../platform/harmonyos/ets/vpnability/EasyTierVpnExtensionAbility.ets) is auto-staged by `nsh.json` `"harmonyos.extensionAbilities"` into `entry/src/main/ets/vpnability/` and compiled into the HAP (`ets/modules.abc`).
  - [EasyTierHostProvider.ets](../platform/harmonyos/ets/providers/EasyTierHostProvider.ets) attaches custom `host_post` / `on_host_event` handlers (`easytier.vpnStart`, `vpnStop`, `vpnClearFence`, `liveView`, `qrScan`, `knockShare`, `antiPeep`) via `attachEasyTierHostBridge(surface, context)` on `NshSurface`.

### Android (Android Views + `VpnService`)

- **Prerequisites**: Android SDK (API 35) + Android NDK r27+ (`ANDROID_HOME`, `ANDROID_NDK_HOME`), Java 17+, and `nsh component add android`.
- **Package**:
  ```sh
  nsh component add android
  nsh package . --target android --abi arm64-v8a,armeabi-v7a -o dist/android
  ```
- **Native VPN Bridge**: Integrate [EasyTierVpnService.kt](../platform/android/EasyTierVpnService.kt) (`package com.eazytier.eazytier`: `EasyTierVpnService`, `EasyTierQuickTileService`, `EasyTierAndroidHostBridge`) and [AndroidManifest.snippet.xml](../platform/android/AndroidManifest.snippet.xml) into the Android host project alongside `NshView`.

### Windows (Win32 + Direct2D / DirectWrite)

- **Prerequisites**: Windows 10 1809+, Visual Studio / MSVC Build Tools (C++ workload), Rust `x86_64-pc-windows-msvc`, `nsh 0.11.0`.
- **Run / Package**:
  ```powershell
  cargo run --bin easytier-gui
  nsh package . --target windows -o dist\windows
  # Optional MSIX store package:
  nsh package . --target windows --format msix --sign cert.pfx -o dist\windows
  ```

### Linux (GTK 4 + Pango)

- **Prerequisites**: Linux with GTK 4.14+ (`libgtk-4-dev`, `pkg-config`), C compiler, Rust `x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu`, `nsh 0.11.0`.
- **Run / Package**:
  ```sh
  cargo run --bin easytier-gui
  nsh package . --target linux -o dist/linux
  # Optional distribution formats: --format appimage | deb | rpm | flatpak
  ```
