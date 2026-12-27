# macOS Platform Integration (`platform/macos/`)

Supports Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`) macOS desktop builds with native AppKit hidden-titlebar window, menu bar tray (macOS `#2918` no-tooltip guard), dedicated `760×560pt` Preferences window, Apple HIG continuous-squircle Dock icon (`assets/icon/icon-macos.png`), and optional `launchd` System Service daemon.

## Files
- `build-icns.sh` — Builds `AppIcon.icns` from the Apple HIG `824×824`-inside-`1024×1024` transparent-margin continuous squircle master (`assets/icon/icon-macos.png`), matching `src/main.rs` (`options.icon = resolve_app_icon_path()`) and eliminating stiff 90° full-bleed square Dock icons.
- `EasyTier.entitlements` — Hardened Runtime network client/server entitlements (Note: creating kernel `utun` interfaces requires running outside App Sandbox with root or the `launchd` daemon; unprivileged normal mode automatically supports `no_tun` / SOCKS5 or connects via RPC).
- `com.eazytier.eazytier.daemon.plist.template` — Template for `/Library/LaunchDaemons/com.eazytier.eazytier.daemon.plist` so `EngineMode::Service` persists tunnels across GUI restarts without repeated password prompts.

## Build & Package (`nsh 0.11.0`)
```sh
bash platform/macos/build-icns.sh assets/icon/icon-macos.png target/AppIcon.icns
nsh package . --target macos --sign -
open .nsh/out/macos/EasyTier.app
```
