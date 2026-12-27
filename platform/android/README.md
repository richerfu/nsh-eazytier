# Android Platform Integration (`platform/android/`)

Supports Android API 26–35 (`aarch64-linux-android`, Phone, Tablet, Foldable).

## Files
- `EasyTierVpnService.kt` — Implements:
  - `EasyTierVpnService`: multi-TUN `VpnService.Builder` requiring a real configured or pre-TUN DHCP-leased `virtualIpv4` (zero hardcoded fallback IPs), explicit masked IPv4 subnet route (`computeIpv4NetworkBase`), advertised proxy routes (`real->mapped` aware), Magic DNS (`100.100.100.101`) + custom `dns` + fallback DNS (`223.5.5.5`, `8.8.8.8`), `addDisallowedApplication`/`addAllowedApplication` Split Tunneling, Android 14/15 `ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE`, and `easytier.vpnStopped` lifecycle notifications on stop/revoke.
  - `EasyTierQuickTileService`: Quick Settings Tile synced with `easytier.androidQuickTile`.
  - `EasyTierAndroidHostBridge`: exports `EASYTIER_DATA_DIR` to `context.filesDir/easytier-gui` via `android.system.Os.setenv` for writable sandbox persistence and binds `src/platform/mobile.rs` host events.
- `AndroidManifest.snippet.xml` — Ready-to-merge permissions (`FOREGROUND_SERVICE_SPECIAL_USE`), `PROPERTY_SPECIAL_USE_FGS_SUBTYPE`, `Theme.EasyTier.Starting` SplashScreen binding, `easytier://` deep-link intent filter, `VpnService`, and `TileService` declarations.
- `res/values/themes.xml` & `res/values-night/themes.xml` — Seamless Android 12+ SplashScreen themes (`#F2F2F7` Light / `#0C0E12` OLED Dark matching `theme::mobile_background`) referencing `@drawable/splash_icon` (`assets/icon/splash-icon.png`, transparent-background rounded squircle emblem — zero stiff 90° square launch flash).

## Build & Package (`nsh 0.11.0`)
```sh
# Copy `assets/icon/splash-icon.png` -> `res/drawable-nodpi/splash_icon.png` when staging APK
# Rust cross-compile check (Android NDK 27+)
cargo check --lib --target aarch64-linux-android

# Package APK/AAB (requires `nsh component add android` + Android SDK/NDK)
nsh package . --target android
```
