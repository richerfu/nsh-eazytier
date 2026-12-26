# Android Platform Integration (`platform/android/`)

Supports Android API 26–35 (`aarch64-linux-android`, Phone, Tablet, Foldable).

## Files
- `EasyTierVpnService.kt` — Implements `EasyTierVpnService` (multi-TUN `VpnService.Builder`, Magic DNS `100.100.100.101`, `addDisallowedApplication`/`addAllowedApplication` Split Tunneling, foreground notification), `EasyTierQuickTileService`, and `EasyTierAndroidHostBridge` matching `src/platform/mobile.rs`.
- `AndroidManifest.snippet.xml` — Ready-to-merge permissions, `easytier://` deep-link intent filter, `VpnService`, and `TileService` declarations.

## Build & Package (`nsh 0.11.0`)
```sh
# Rust cross-compile check (Android NDK 27+)
cargo check --lib --target aarch64-linux-android

# Package APK/AAB (requires `nsh component add android` + Android SDK/NDK)
nsh package . --target android
```
