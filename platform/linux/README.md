# Linux Platform Integration (`platform/linux/`)

Supports Linux desktop (`x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu`, GTK 4.14+) with Linux-specific `socket_mark` (`SO_MARK`) and `netns` controls, XDG `easytier://` deep-link handler, and `systemd` service daemon.

## Files
- `easytier-gui.service.template` — `systemd` unit granting `CAP_NET_ADMIN` / `CAP_NET_RAW` / `CAP_NET_BIND_SERVICE` so `EngineMode::Service` manages TUN interfaces cleanly without root GUI execution.
- `com.eazytier.eazytier.desktop` — XDG `.desktop` entry registering `x-scheme-handler/easytier` so clicking `easytier://v1/...` links launches and imports into EasyTier GUI.

## Build & Package (`nsh 0.11.0` on Linux GTK 4 host)
```sh
cargo check --lib --target aarch64-unknown-linux-gnu
nsh package . --target linux
```
