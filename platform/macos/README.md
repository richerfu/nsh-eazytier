# macOS Platform Integration (`platform/macos/`)

Supports Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`) macOS desktop builds with native AppKit hidden-titlebar window, menu bar tray (macOS `#2918` no-tooltip guard), dedicated `760×560pt` Preferences window, and optional `launchd` System Service daemon.

## Files
- `EasyTier.entitlements` — Hardened Runtime network client/server entitlements (Note: creating kernel `utun` interfaces requires running outside App Sandbox with root or the `launchd` daemon; unprivileged normal mode automatically supports `no_tun` / SOCKS5 or connects via RPC).
- `com.eazytier.eazytier.daemon.plist.template` — Template for `/Library/LaunchDaemons/com.eazytier.eazytier.daemon.plist` so `EngineMode::Service` persists tunnels across GUI restarts without repeated password prompts.

## Build & Package (`nsh 0.11.0`)
```sh
nsh package . --target macos --sign -
open .nsh/out/macos/EasyTier.app
```
