# Windows Platform Integration (`platform/windows/`)

Supports Windows 10/11 (`x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc`) with `CREATE_NO_WINDOW` (`0x08000000`) child-process protection, Windows-only `enable_udp_broadcast_relay`, system tray close-to-tray, and `EasyTierGuiService` background daemon.

## Files
- `install-service.ps1` — Elevated PowerShell helper for installing/starting/stopping/uninstalling `EasyTierGuiService` with WinTUN privileges.

## Build & Package (`nsh 0.11.0` on Windows MSVC host)
```powershell
cargo check --lib --target x86_64-pc-windows-msvc
nsh package . --target windows
```
Windows multi-size icon is pre-generated at `assets/icon/icon.ico` (`16/32/48/64/128/256`).
