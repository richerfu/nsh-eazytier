//! Live EasyTier `v2.7.2` Peer Hub & Virtual Mesh TCP/HTTP Responder for Cross-Platform E2E Runs.
//!
//! Spins up a real in-process EasyTier `v2.7.2` hub node (`10.188.88.1/24`, `no_tun = true`,
//! `use_smoltcp = true`) listening on `0.0.0.0:<tcp_port>` and `0.0.0.0:<udp_port>`, hosts a real
//! TCP/HTTP responder on `127.0.0.1:<http_port>` reachable over the encrypted EasyTier mesh at
//! `10.188.88.1:<http_port>` (returning `"EASYTIER_MESH_PONG_..."`), and prints ready-to-open
//! `easytier://v1/<payload>?autoconnect=1` deep-link URIs for macOS, iOS/iPadOS Simulators,
//! Android Emulator (`10.0.2.2`), Linux Containers (`host.docker.internal`), and LAN devices.

use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::Result;
use easytier_gui_core::{
    DhcpMode, EmbeddedEasyTierDriver, EngineDriver, NetworkConfig, PeerConfig, PortForwardConfig,
    PortForwardProto, ShareOptions, detect_local_subnets, encode_easytier_uri, generate_toml,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use uuid::Uuid;

fn parse_arg_u16(args: &[String], flag: &str, default: u16) -> u16 {
    args.windows(2)
        .find(|w| w[0] == flag)
        .and_then(|w| w[1].parse::<u16>().ok())
        .unwrap_or(default)
}

fn parse_arg_str(args: &[String], flag: &str, default: &str) -> String {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
        .unwrap_or_else(|| default.to_string())
}

struct ClientUriSpec<'a> {
    network_name: &'a str,
    network_secret: &'a str,
    display_name: &'a str,
    hostname: &'a str,
    peer_host: &'a str,
    peer_tcp_port: u16,
    local_pf_port: u16,
    local_socks_port: u16,
    hub_http_port: u16,
    enable_tun: bool,
}

fn build_client_autoconnect_uri(spec: ClientUriSpec<'_>) -> Result<String> {
    let mut cfg = NetworkConfig::new_blank(spec.network_name);
    cfg.instance_name = spec.network_name.to_string();
    cfg.display_name = Some(spec.display_name.to_string());
    cfg.hostname = Some(spec.hostname.to_string());
    cfg.network_name = spec.network_name.to_string();
    cfg.network_secret = Some(spec.network_secret.to_string());
    cfg.dhcp = DhcpMode::Enabled;
    cfg.ipv4 = None;
    cfg.peers = vec![PeerConfig::new(format!(
        "tcp://{}:{}",
        spec.peer_host, spec.peer_tcp_port
    ))];
    cfg.listeners = Some(Vec::new());
    cfg.flags.enable_tun = spec.enable_tun;
    cfg.flags.use_smoltcp = true;
    cfg.flags.enable_ipv6 = false;
    cfg.flags.enable_upnp = false;
    cfg.port_forwards = vec![PortForwardConfig {
        proto: PortForwardProto::Tcp,
        bind_ip: "127.0.0.1".to_string(),
        bind_port: spec.local_pf_port,
        dst_ip: "10.188.88.1".to_string(),
        dst_port: spec.hub_http_port,
        comment: Some("e2e-mesh-http-responder".to_string()),
    }];
    cfg.socks5_proxy = Some(format!("socks5://127.0.0.1:{}", spec.local_socks_port));

    let base_uri = encode_easytier_uri(
        &cfg,
        ShareOptions {
            strip_device_local: false,
            include_secrets: true,
        },
    )?;
    Ok(format!("{base_uri}?autoconnect=1"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let tcp_port = parse_arg_u16(&args, "--port", 21010);
    let udp_port = parse_arg_u16(&args, "--udp-port", tcp_port);
    let http_port = parse_arg_u16(&args, "--http-port", 18080);
    let network_name = parse_arg_str(&args, "--network-name", "eazytier-live");
    let network_secret = parse_arg_str(&args, "--network-secret", "eazytier-e2e-2026");

    // 1. Start local TCP/HTTP payload responder on 0.0.0.0:<http_port> (exposed into the
    //    virtual mesh as 10.188.88.1:<http_port> by EasyTier's userspace smoltcp proxy engine!).
    let http_listener = TcpListener::bind(("0.0.0.0", http_port)).await?;
    let bound_http_port = http_listener.local_addr()?.port();
    let pong_seq = Arc::new(AtomicU64::new(0));
    let pong_seq_server = pong_seq.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, peer_addr)) = http_listener.accept().await else {
                continue;
            };
            let seq_ref = pong_seq_server.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let n = tokio::time::timeout(Duration::from_secs(3), stream.read(&mut buf))
                    .await
                    .ok()
                    .and_then(|r| r.ok())
                    .unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("").trim();
                let seq = seq_ref.fetch_add(1, Ordering::Relaxed) + 1;
                let body = format!(
                    "EASYTIER_MESH_PONG_seq={seq}_from={peer_addr}_req={first_line}\n"
                );
                let is_http = first_line.starts_with("GET ")
                    || first_line.starts_with("POST ")
                    || first_line.starts_with("HEAD ");
                if is_http {
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                } else {
                    let _ = stream.write_all(body.as_bytes()).await;
                }
                let _ = stream.shutdown().await;
                println!("[mesh_hub] Served PONG #{seq} to {peer_addr} (req={first_line:?})");
            });
        }
    });

    // 2. Spin up real EasyTier v2.7.2 Hub Node (`10.188.88.1/24`, `no_tun = true`, `use_smoltcp = true`).
    let runtime_dir = env::temp_dir().join(format!("easytier-mesh-hub-{}", Uuid::new_v4()));
    let driver = EmbeddedEasyTierDriver::new(runtime_dir, "127.0.0.1:0".to_string(), None, false);

    let mut hub_cfg = NetworkConfig::new_blank(&network_name);
    hub_cfg.instance_name = "eazytier-live-hub".to_string();
    hub_cfg.display_name = Some("EasyTier Live Hub".to_string());
    hub_cfg.hostname = Some("macos-e2e-hub".to_string());
    hub_cfg.network_name = network_name.clone();
    hub_cfg.network_secret = Some(network_secret.clone());
    hub_cfg.dhcp = DhcpMode::Disabled;
    hub_cfg.ipv4 = Some("10.188.88.1/24".to_string());
    hub_cfg.peers = Vec::new();
    hub_cfg.listeners = Some(vec![
        format!("tcp://0.0.0.0:{tcp_port}"),
        format!("udp://0.0.0.0:{udp_port}"),
    ]);
    hub_cfg.flags.enable_tun = false;
    hub_cfg.flags.use_smoltcp = true;
    hub_cfg.flags.enable_ipv6 = false;
    hub_cfg.flags.enable_upnp = false;

    let hub_toml = generate_toml(&hub_cfg, false);
    driver.start_instance(&hub_cfg, &hub_toml, None).await?;

    // Resolve actual bound TCP port if `--port 0` was passed.
    let mut actual_tcp_port = tcp_port;
    for _ in 0..30 {
        let map = driver.collect_info(&[hub_cfg.instance_id]).await?;
        if let Some(info) = map.get(&hub_cfg.instance_id)
            && let Some(tcp_url) = info
                .node_info
                .listeners
                .iter()
                .find(|u| u.starts_with("tcp://"))
            && let Ok(parsed) = url::Url::parse(tcp_url)
            && let Some(p) = parsed.port()
        {
            actual_tcp_port = p;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    let lan_ip = args
        .windows(2)
        .find(|w| w[0] == "--lan-ip")
        .map(|w| w[1].clone())
        .or_else(|| {
            let candidates = detect_local_subnets();
            candidates
                .iter()
                .find(|c| {
                    c.local_ip.starts_with("192.168.")
                        && !c.label.starts_with("bridge")
                        && !c.label.starts_with("vmenet")
                })
                .or_else(|| {
                    candidates.iter().find(|c| {
                        !c.local_ip.starts_with("127.") && !c.local_ip.starts_with("169.254.")
                    })
                })
                .map(|c| c.local_ip.clone())
        })
        .unwrap_or_else(|| "192.168.1.2".to_string());

    println!("========================================================================");
    println!("EasyTier v2.7.2 Live Mesh Hub READY");
    println!("  Network      : {network_name} (secret={network_secret})");
    println!("  Hub Virt IP  : 10.188.88.1/24 (hostname=macos-e2e-hub)");
    println!("  TCP Listener : tcp://0.0.0.0:{actual_tcp_port}");
    println!("  UDP Listener : udp://0.0.0.0:{udp_port}");
    println!("  Mesh Target  : http://10.188.88.1:{bound_http_port}/");
    println!("------------------------------------------------------------------------");
    for (key, display_name, hostname, peer_host, pf_port, socks_port, enable_tun) in [
        (
            "URI_MACOS",
            "EasyTier 实网联调 (macOS)",
            "macos-gui-node",
            "127.0.0.1",
            28081u16,
            29081u16,
            false,
        ),
        (
            "URI_IPHONE_SIM",
            "EasyTier 实网联调 (iPhone)",
            "iphone-sim-node",
            "127.0.0.1",
            28082,
            29082,
            false,
        ),
        (
            "URI_IPAD_SIM",
            "EasyTier 实网联调 (iPad)",
            "ipad-sim-node",
            "127.0.0.1",
            28083,
            29083,
            false,
        ),
        (
            "URI_ANDROID_EMU",
            "EasyTier 实网联调 (Android)",
            "android-emu-node",
            "10.0.2.2",
            28084,
            29084,
            false,
        ),
        (
            "URI_LINUX_TUN",
            "EasyTier 实网联调 (Linux TUN)",
            "linux-tun-node",
            "host.docker.internal",
            28085,
            29085,
            true,
        ),
        (
            "URI_LAN_DEVICE",
            "EasyTier 实网联调 (LAN)",
            "harmonyos-device-node",
            lan_ip.as_str(),
            28086,
            29086,
            true,
        ),
        (
            "URI_HARMONYOS_PHONE_TUN",
            "EasyTier 鸿蒙真机组网 (Phone)",
            "harmonyos-aln-al00",
            lan_ip.as_str(),
            28086,
            29086,
            true,
        ),
        (
            "URI_HARMONYOS_2IN1_TUN",
            "EasyTier 鸿蒙真机组网 (2-in-1)",
            "harmonyos-had-w24",
            lan_ip.as_str(),
            28088,
            29088,
            true,
        ),
        (
            "URI_HARMONYOS_2IN1_NOTUN",
            "EasyTier 鸿蒙用户态组网 (2-in-1)",
            "harmonyos-had-w24",
            lan_ip.as_str(),
            28089,
            29089,
            false,
        ),
    ] {
        println!(
            "{key}={}",
            build_client_autoconnect_uri(ClientUriSpec {
                network_name: &network_name,
                network_secret: &network_secret,
                display_name,
                hostname,
                peer_host,
                peer_tcp_port: actual_tcp_port,
                local_pf_port: pf_port,
                local_socks_port: socks_port,
                hub_http_port: bound_http_port,
                enable_tun,
            })?
        );
    }
    println!("========================================================================");

    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if let Ok(map) = driver.collect_info(&[hub_cfg.instance_id]).await
            && let Some(info) = map.get(&hub_cfg.instance_id)
        {
            let remote_peers: Vec<String> = info
                .peers
                .iter()
                .filter(|p| p.peer_id != info.node_info.peer_id)
                .map(|p| {
                    format!(
                        "{}({} lat={:.1}ms rx={}B tx={}B)",
                        p.hostname,
                        p.virtual_ipv4.as_deref().unwrap_or("pending-ip"),
                        p.path_latency_ms,
                        p.rx_bytes,
                        p.tx_bytes
                    )
                })
                .collect();
            if !remote_peers.is_empty() {
                println!(
                    "[mesh_hub] peers={} pongs={} | {}",
                    remote_peers.len(),
                    pong_seq.load(Ordering::Relaxed),
                    remote_peers.join(", ")
                );
            }
        }
    }
}
