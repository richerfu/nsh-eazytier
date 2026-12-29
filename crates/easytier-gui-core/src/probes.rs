//! Real cross-platform async network diagnostic probes (TCP, HTTP/HTTPS, DNS, RFC 5389 UDP STUN,
//! and local LAN subnet discovery) with zero OS-specific C dependencies.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};

use rand::RngCore;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket, lookup_host};
use tokio::time::timeout;
use url::Url;
use x25519_dalek::{PublicKey, StaticSecret};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TcpProbeResult {
    pub target: String,
    pub reachable: bool,
    pub rtt_ms: Option<f64>,
    pub resolved_addr: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HttpProbeResult {
    pub url: String,
    pub reachable: bool,
    pub status_code: Option<u16>,
    pub rtt_ms: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DnsProbeResult {
    pub query: String,
    pub addresses: Vec<String>,
    pub rtt_ms: f64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StunProbeResult {
    pub server: String,
    pub success: bool,
    pub mapped_addr: Option<String>,
    pub rtt_ms: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalSubnetCandidate {
    pub cidr: String,
    pub local_ip: String,
    pub label: String,
}

/// Real async TCP handshake connectivity & RTT probe (works on all 6 platforms incl. HarmonyOS).
pub async fn probe_tcp(host: &str, port: u16, timeout_ms: u64) -> TcpProbeResult {
    let target = format!("{host}:{port}");
    let start = Instant::now();
    let dur = Duration::from_millis(timeout_ms.clamp(200, 30_000));

    match timeout(dur, TcpStream::connect((host, port))).await {
        Ok(Ok(stream)) => {
            let rtt = start.elapsed().as_secs_f64() * 1000.0;
            let resolved = stream.peer_addr().ok().map(|a| a.to_string());
            TcpProbeResult {
                target,
                reachable: true,
                rtt_ms: Some((rtt * 10.0).round() / 10.0),
                resolved_addr: resolved,
                error: None,
            }
        }
        Ok(Err(err)) => TcpProbeResult {
            target,
            reachable: false,
            rtt_ms: None,
            resolved_addr: None,
            error: Some(err.to_string()),
        },
        Err(_) => TcpProbeResult {
            target,
            reachable: false,
            rtt_ms: None,
            resolved_addr: None,
            error: Some(format!("TCP connect timed out after {timeout_ms}ms")),
        },
    }
}

/// Real 100% pure-Rust async HTTP/HTTPS connectivity & RTT probe with zero C/ASM dependencies
/// (`ring`/`openssl`-free so all 6 cross-compile targets build out of the box).
///
/// - `http://`: opens a `TcpStream`, sends a minimal HTTP/1.1 `GET` request, and parses the
///   response status code (e.g., `204` for connectivity probes or `200`/`301` for endpoints).
/// - `https://`: opens a `TcpStream`, sends a standards-compliant TLS 1.2/1.3 `ClientHello`
///   (with SNI and X25519 `key_share`), and verifies a valid TLS `ServerHello` record header.
pub async fn probe_http(url: &str, timeout_ms: u64) -> HttpProbeResult {
    let raw = url.trim();
    if raw.is_empty() {
        return HttpProbeResult {
            url: url.to_string(),
            reachable: false,
            status_code: None,
            rtt_ms: None,
            error: Some("Empty URL".into()),
        };
    }

    let normalized = if raw.contains("://") {
        raw.to_string()
    } else {
        format!("http://{raw}")
    };

    let parsed = match Url::parse(&normalized) {
        Ok(u) => u,
        Err(err) => {
            return HttpProbeResult {
                url: url.to_string(),
                reachable: false,
                status_code: None,
                rtt_ms: None,
                error: Some(format!("Invalid URL: {err}")),
            };
        }
    };

    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return HttpProbeResult {
            url: url.to_string(),
            reachable: false,
            status_code: None,
            rtt_ms: None,
            error: Some(format!("Unsupported URL scheme: {scheme}")),
        };
    }

    let Some(host_raw) = parsed.host_str() else {
        return HttpProbeResult {
            url: url.to_string(),
            reachable: false,
            status_code: None,
            rtt_ms: None,
            error: Some("URL is missing host".into()),
        };
    };

    let default_port = if scheme == "https" { 443 } else { 80 };
    let port = parsed.port().unwrap_or(default_port);
    let connect_host = host_raw.trim_start_matches('[').trim_end_matches(']');
    let host_header = if port == default_port {
        host_raw.to_string()
    } else {
        format!("{host_raw}:{port}")
    };

    let mut path_and_query = if parsed.path().is_empty() {
        "/".to_string()
    } else {
        parsed.path().to_string()
    };
    if let Some(q) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }

    let dur = Duration::from_millis(timeout_ms.clamp(200, 30_000));
    let start = Instant::now();

    let res = if scheme == "http" {
        timeout(
            dur,
            probe_http_plain(connect_host, port, &host_header, &path_and_query),
        )
        .await
    } else {
        timeout(dur, probe_https_tls_reachability(connect_host, port)).await
    };

    match res {
        Ok(Ok(status_code)) => {
            let rtt = (start.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
            HttpProbeResult {
                url: url.to_string(),
                reachable: true,
                status_code,
                rtt_ms: Some(rtt),
                error: None,
            }
        }
        Ok(Err(err)) => HttpProbeResult {
            url: url.to_string(),
            reachable: false,
            status_code: None,
            rtt_ms: None,
            error: Some(err),
        },
        Err(_) => HttpProbeResult {
            url: url.to_string(),
            reachable: false,
            status_code: None,
            rtt_ms: None,
            error: Some(format!("HTTP probe timed out after {timeout_ms}ms")),
        },
    }
}

async fn probe_http_plain(
    connect_host: &str,
    port: u16,
    host_header: &str,
    path_and_query: &str,
) -> Result<Option<u16>, String> {
    let mut stream = TcpStream::connect((connect_host, port))
        .await
        .map_err(|e| e.to_string())?;

    let req = format!(
        "GET {path_and_query} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: EasyTier-GUI/0.1\r\nAccept: */*\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    stream.flush().await.map_err(|e| e.to_string())?;

    let mut head = Vec::with_capacity(512);
    let mut chunk = [0u8; 512];
    while head.len() < 4096 {
        let n = stream.read(&mut chunk).await.map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        head.extend_from_slice(&chunk[..n]);
        if head.contains(&b'\n') {
            break;
        }
    }

    let status = parse_http_status_line(&head)
        .ok_or_else(|| "Invalid HTTP response status line".to_string())?;
    Ok(Some(status))
}

async fn probe_https_tls_reachability(
    connect_host: &str,
    port: u16,
) -> Result<Option<u16>, String> {
    let mut stream = TcpStream::connect((connect_host, port))
        .await
        .map_err(|e| e.to_string())?;

    let sni = if connect_host.parse::<IpAddr>().is_ok() {
        None
    } else {
        Some(connect_host)
    };
    let client_hello = build_tls_client_hello(sni);
    stream
        .write_all(&client_hello)
        .await
        .map_err(|e| e.to_string())?;
    stream.flush().await.map_err(|e| e.to_string())?;

    let mut record_hdr = [0u8; 5];
    stream
        .read_exact(&mut record_hdr)
        .await
        .map_err(|e| format!("TLS handshake read failed: {e}"))?;

    match (record_hdr[0], record_hdr[1]) {
        // 0x16 = Handshake (ServerHello), 0x03 = TLS 1.x major version
        (0x16, 0x03) => Ok(None),
        // 0x15 = TLS Alert
        (0x15, 0x03) => {
            let mut alert = [0u8; 2];
            if stream.read_exact(&mut alert).await.is_ok() {
                Err(format!(
                    "TLS alert received (level={}, desc={})",
                    alert[0], alert[1]
                ))
            } else {
                Err("TLS alert received from endpoint".into())
            }
        }
        (ct, maj) => Err(format!(
            "Non-TLS response from HTTPS endpoint (0x{ct:02x} 0x{maj:02x})"
        )),
    }
}

/// Parses the HTTP status code from the first response line (e.g. `HTTP/1.1 204 No Content`).
pub(crate) fn parse_http_status_line(raw: &[u8]) -> Option<u16> {
    let line_end = raw.iter().position(|&b| b == b'\n').unwrap_or(raw.len());
    let line = std::str::from_utf8(&raw[..line_end])
        .ok()?
        .trim_end_matches('\r')
        .trim();
    let mut parts = line.split_whitespace();
    let version = parts.next()?;
    if !version.starts_with("HTTP/") {
        return None;
    }
    let code: u16 = parts.next()?.parse().ok()?;
    (100..=599).contains(&code).then_some(code)
}

/// Builds a pure-Rust RFC 5246 / RFC 8446 TLS 1.2/1.3 `ClientHello` record (with optional SNI
/// and ephemeral X25519 `key_share`) to probe HTTPS endpoint reachability without C crypto libs.
pub(crate) fn build_tls_client_hello(sni_host: Option<&str>) -> Vec<u8> {
    let mut extensions = Vec::with_capacity(128);

    // 0x0000: server_name (SNI) for DNS hostnames
    if let Some(host) = sni_host
        && !host.is_empty()
        && host.len() <= 255
    {
        let hb = host.as_bytes();
        let list_len = (hb.len() + 3) as u16;
        let ext_len = (hb.len() + 5) as u16;
        extensions.extend_from_slice(&0x0000u16.to_be_bytes());
        extensions.extend_from_slice(&ext_len.to_be_bytes());
        extensions.extend_from_slice(&list_len.to_be_bytes());
        extensions.push(0x00); // host_name
        extensions.extend_from_slice(&(hb.len() as u16).to_be_bytes());
        extensions.extend_from_slice(hb);
    }

    // 0x000a: supported_groups (x25519, secp256r1)
    extensions.extend_from_slice(&[0x00, 0x0a, 0x00, 0x06, 0x00, 0x04, 0x00, 0x1d, 0x00, 0x17]);

    // 0x000b: ec_point_formats (uncompressed)
    extensions.extend_from_slice(&[0x00, 0x0b, 0x00, 0x02, 0x01, 0x00]);

    // 0x000d: signature_algorithms
    extensions.extend_from_slice(&[
        0x00, 0x0d, 0x00, 0x0e, 0x00, 0x0c, 0x04, 0x03, 0x08, 0x04, 0x04, 0x01, 0x05, 0x03, 0x08,
        0x05, 0x05, 0x01,
    ]);

    // 0x002b: supported_versions (TLS 1.3, TLS 1.2)
    extensions.extend_from_slice(&[0x00, 0x2b, 0x00, 0x05, 0x04, 0x03, 0x04, 0x03, 0x03]);

    // 0x0033: key_share (ephemeral X25519 public key)
    let secret = StaticSecret::random_from_rng(rand::rngs::OsRng);
    let pubkey = PublicKey::from(&secret).to_bytes();
    extensions.extend_from_slice(&[0x00, 0x33, 0x00, 0x26, 0x00, 0x24, 0x00, 0x1d, 0x00, 0x20]);
    extensions.extend_from_slice(&pubkey);

    let mut body = Vec::with_capacity(96 + extensions.len());
    // legacy_version = TLS 1.2 (0x0303)
    body.extend_from_slice(&[0x03, 0x03]);
    // 32-byte client random
    let mut random = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut random);
    body.extend_from_slice(&random);
    // 32-byte legacy_session_id for TLS 1.3 middlebox compatibility
    let mut session_id = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut session_id);
    body.push(32);
    body.extend_from_slice(&session_id);
    // cipher_suites (9 modern TLS 1.3 + TLS 1.2 suites)
    const CIPHERS: &[u8] = &[
        0x13, 0x01, // TLS_AES_128_GCM_SHA256
        0x13, 0x02, // TLS_AES_256_GCM_SHA384
        0x13, 0x03, // TLS_CHACHA20_POLY1305_SHA256
        0xc0, 0x2b, // TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256
        0xc0, 0x2f, // TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256
        0xc0, 0x2c, // TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384
        0xc0, 0x30, // TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384
        0xcc, 0xa9, // TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256
        0xcc, 0xa8, // TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256
    ];
    body.extend_from_slice(&(CIPHERS.len() as u16).to_be_bytes());
    body.extend_from_slice(CIPHERS);
    // legacy_compression_methods (null)
    body.extend_from_slice(&[0x01, 0x00]);
    // extensions
    body.extend_from_slice(&(extensions.len() as u16).to_be_bytes());
    body.extend_from_slice(&extensions);

    let hs_len = body.len() as u32;
    let record_len = (4 + body.len()) as u16;
    let mut record = Vec::with_capacity(5 + 4 + body.len());
    // TLS Plaintext record: Handshake (0x16), legacy TLS 1.0 (0x0301)
    record.extend_from_slice(&[0x16, 0x03, 0x01]);
    record.extend_from_slice(&record_len.to_be_bytes());
    // Handshake message: ClientHello (0x01), 24-bit length
    record.push(0x01);
    record.push(((hs_len >> 16) & 0xff) as u8);
    record.push(((hs_len >> 8) & 0xff) as u8);
    record.push((hs_len & 0xff) as u8);
    record.extend_from_slice(&body);
    record
}

/// Real async DNS / Magic DNS lookup via OS resolver (`tokio::net::lookup_host`).
pub async fn probe_dns(query: &str, timeout_ms: u64) -> DnsProbeResult {
    let dur = Duration::from_millis(timeout_ms.clamp(200, 30_000));
    let host_port = if query.contains(':') {
        query.to_string()
    } else {
        format!("{query}:80")
    };
    let start = Instant::now();
    match timeout(dur, lookup_host(&host_port)).await {
        Ok(Ok(addrs)) => {
            let rtt = (start.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
            let mut ips = Vec::new();
            for sa in addrs {
                let s = sa.ip().to_string();
                if !ips.contains(&s) {
                    ips.push(s);
                }
            }
            DnsProbeResult {
                query: query.to_string(),
                addresses: ips,
                rtt_ms: rtt,
                error: None,
            }
        }
        Ok(Err(err)) => DnsProbeResult {
            query: query.to_string(),
            addresses: Vec::new(),
            rtt_ms: (start.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
            error: Some(err.to_string()),
        },
        Err(_) => DnsProbeResult {
            query: query.to_string(),
            addresses: Vec::new(),
            rtt_ms: timeout_ms as f64,
            error: Some(format!("DNS lookup timed out after {timeout_ms}ms")),
        },
    }
}

/// Pure-Rust RFC 5389 UDP STUN Binding Request probe returning public mapped `ip:port` + RTT.
pub async fn probe_stun_udp(server: &str, timeout_ms: u64) -> StunProbeResult {
    let server_addr = if server.contains(':') {
        server.to_string()
    } else {
        format!("{server}:3478")
    };
    let dur = Duration::from_millis(timeout_ms.clamp(300, 15_000));
    let start = Instant::now();

    let resolved: SocketAddr = match timeout(dur, lookup_host(&server_addr)).await {
        Ok(Ok(mut iter)) => match iter.find(|a| a.is_ipv4()).or_else(|| iter.next()) {
            Some(sa) => sa,
            None => {
                return StunProbeResult {
                    server: server.to_string(),
                    success: false,
                    mapped_addr: None,
                    rtt_ms: None,
                    error: Some("STUN server resolved to no addresses".into()),
                };
            }
        },
        Ok(Err(err)) => {
            return StunProbeResult {
                server: server.to_string(),
                success: false,
                mapped_addr: None,
                rtt_ms: None,
                error: Some(err.to_string()),
            };
        }
        Err(_) => {
            return StunProbeResult {
                server: server.to_string(),
                success: false,
                mapped_addr: None,
                rtt_ms: None,
                error: Some("STUN DNS lookup timed out".into()),
            };
        }
    };

    let bind_addr = if resolved.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let sock = match UdpSocket::bind(bind_addr).await {
        Ok(s) => s,
        Err(err) => {
            return StunProbeResult {
                server: server.to_string(),
                success: false,
                mapped_addr: None,
                rtt_ms: None,
                error: Some(err.to_string()),
            };
        }
    };

    // Build 20-byte RFC 5389 STUN Binding Request (Type 0x0001, Magic Cookie 0x2112A442)
    let mut req = [0u8; 20];
    req[0] = 0x00;
    req[1] = 0x01;
    req[2] = 0x00;
    req[3] = 0x00;
    req[4..8].copy_from_slice(&0x2112_A442u32.to_be_bytes());
    let mut tx_id = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut tx_id);
    req[8..20].copy_from_slice(&tx_id);

    if let Err(err) = sock.send_to(&req, resolved).await {
        return StunProbeResult {
            server: server.to_string(),
            success: false,
            mapped_addr: None,
            rtt_ms: None,
            error: Some(err.to_string()),
        };
    }

    let mut buf = [0u8; 512];
    match timeout(dur, sock.recv_from(&mut buf)).await {
        Ok(Ok((n, _))) => {
            let rtt = (start.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
            match parse_stun_binding_response(&buf[..n], &tx_id) {
                Some(mapped) => StunProbeResult {
                    server: server.to_string(),
                    success: true,
                    mapped_addr: Some(mapped.to_string()),
                    rtt_ms: Some(rtt),
                    error: None,
                },
                None => StunProbeResult {
                    server: server.to_string(),
                    success: false,
                    mapped_addr: None,
                    rtt_ms: Some(rtt),
                    error: Some("STUN response missing XOR-MAPPED-ADDRESS / MAPPED-ADDRESS".into()),
                },
            }
        }
        Ok(Err(err)) => StunProbeResult {
            server: server.to_string(),
            success: false,
            mapped_addr: None,
            rtt_ms: None,
            error: Some(err.to_string()),
        },
        Err(_) => StunProbeResult {
            server: server.to_string(),
            success: false,
            mapped_addr: None,
            rtt_ms: None,
            error: Some(format!("STUN request timed out after {timeout_ms}ms")),
        },
    }
}

/// Parses RFC 5389 STUN Binding Success Response (`0x0101`) extracting `XOR-MAPPED-ADDRESS`
/// (`0x0020`) or fallback `MAPPED-ADDRESS` (`0x0001`).
pub(crate) fn parse_stun_binding_response(packet: &[u8], expected_tx_id: &[u8; 12]) -> Option<SocketAddr> {
    if packet.len() < 20 {
        return None;
    }
    let msg_type = u16::from_be_bytes([packet[0], packet[1]]);
    let msg_len = u16::from_be_bytes([packet[2], packet[3]]) as usize;
    let cookie = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    if msg_type != 0x0101 || cookie != 0x2112_A442 || &packet[8..20] != expected_tx_id {
        return None;
    }
    let end = (20 + msg_len).min(packet.len());
    let mut offset = 20;
    let mut fallback_mapped = None;

    while offset + 4 <= end {
        let attr_type = u16::from_be_bytes([packet[offset], packet[offset + 1]]);
        let attr_len = u16::from_be_bytes([packet[offset + 2], packet[offset + 3]]) as usize;
        offset += 4;
        if offset + attr_len > end {
            break;
        }
        let val = &packet[offset..offset + attr_len];
        if attr_type == 0x0020 && val.len() >= 8 {
            let family = val[1];
            let xport = u16::from_be_bytes([val[2], val[3]]) ^ 0x2112;
            if family == 0x01 {
                let xip = u32::from_be_bytes([val[4], val[5], val[6], val[7]]) ^ 0x2112_A442;
                return Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(xip)), xport));
            } else if family == 0x02 && val.len() >= 20 {
                let mut xor_mask = [0u8; 16];
                xor_mask[0..4].copy_from_slice(&0x2112_A442u32.to_be_bytes());
                xor_mask[4..16].copy_from_slice(expected_tx_id);
                let mut ip_bytes = [0u8; 16];
                for i in 0..16 {
                    ip_bytes[i] = val[4 + i] ^ xor_mask[i];
                }
                return Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(ip_bytes)), xport));
            }
        } else if attr_type == 0x0001 && val.len() >= 8 && val[1] == 0x01 {
            let port = u16::from_be_bytes([val[2], val[3]]);
            let ip = Ipv4Addr::new(val[4], val[5], val[6], val[7]);
            fallback_mapped = Some(SocketAddr::new(IpAddr::V4(ip), port));
        }
        // STUN attributes are padded to 4-byte boundaries
        let padded = (attr_len + 3) & !3;
        offset += padded;
    }

    fallback_mapped
}

/// Detects local non-loopback LAN IPv4 `/24` candidate subnets for 1-click Subnet Proxy chips
/// using pure-Rust UDP route resolution (works on all 6 OS targets without native C bindings).
pub fn detect_local_subnets() -> Vec<LocalSubnetCandidate> {
    let mut out = Vec::new();
    let probe_targets = ["1.1.1.1:80", "192.168.1.1:80", "10.0.0.1:80", "172.16.0.1:80"];
    for target in probe_targets {
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0")
            && sock.connect(target).is_ok()
            && let Ok(SocketAddr::V4(v4)) = sock.local_addr()
        {
            let ip = *v4.ip();
            if ip.is_loopback() || ip.is_unspecified() {
                continue;
            }
            let oct = ip.octets();
            let cidr = format!("{}.{}.{}.0/24", oct[0], oct[1], oct[2]);
            if !out.iter().any(|c: &LocalSubnetCandidate| c.cidr == cidr) {
                out.push(LocalSubnetCandidate {
                    cidr: cidr.clone(),
                    local_ip: ip.to_string(),
                    label: format!("Local LAN ({cidr})"),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn parses_valid_http_status_lines() {
        assert_eq!(
            parse_http_status_line(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n"),
            Some(204)
        );
        assert_eq!(parse_http_status_line(b"HTTP/1.0 200 OK\r\n"), Some(200));
        assert_eq!(parse_http_status_line(b"HTTP/2 301\n"), Some(301));
        assert_eq!(parse_http_status_line(b"NOT_HTTP 200 OK\r\n"), None);
        assert_eq!(parse_http_status_line(b"HTTP/1.1 999 Invalid\r\n"), None);
    }

    #[test]
    fn builds_well_formed_tls_client_hello() {
        let packet = build_tls_client_hello(Some("easytier.cn"));
        assert_eq!(&packet[0..3], &[0x16, 0x03, 0x01]);
        let record_len = u16::from_be_bytes([packet[3], packet[4]]) as usize;
        assert_eq!(record_len, packet.len() - 5);
        assert_eq!(packet[5], 0x01); // ClientHello
        let hs_len =
            ((packet[6] as usize) << 16) | ((packet[7] as usize) << 8) | (packet[8] as usize);
        assert_eq!(hs_len, record_len - 4);
        assert!(packet.windows(b"easytier.cn".len()).any(|w| w == b"easytier.cn"));
    }

    #[tokio::test]
    async fn probe_http_parses_204_and_200_responses() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut req_buf = [0u8; 512];
            let n = sock.read(&mut req_buf).await.unwrap();
            let req = std::str::from_utf8(&req_buf[..n]).unwrap();
            assert!(req.starts_with("GET /generate_204?x=1 HTTP/1.1\r\n"));
            assert!(req.contains(&format!("Host: 127.0.0.1:{}\r\n", addr.port())));
            sock.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
        });

        let url = format!("http://127.0.0.1:{}/generate_204?x=1", addr.port());
        let res = probe_http(&url, 2000).await;
        server.await.unwrap();

        assert!(res.reachable, "expected reachable: {res:?}");
        assert_eq!(res.status_code, Some(204));
        assert!(res.rtt_ms.is_some());
        assert!(res.error.is_none());
    }

    #[tokio::test]
    async fn probe_https_verifies_tls_server_hello_record() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut hdr = [0u8; 6];
            sock.read_exact(&mut hdr).await.unwrap();
            assert_eq!(&hdr[0..3], &[0x16, 0x03, 0x01]);
            assert_eq!(hdr[5], 0x01); // ClientHello
            // Drain the rest of the local test request before closing. macOS
            // otherwise resets the connection with unread bytes in the socket.
            let size = u16::from_be_bytes([hdr[3], hdr[4]]) as usize;
            sock.read_exact(&mut vec![0; size - 1]).await.unwrap();
            // Minimal TLS 1.2 Handshake record header (ServerHello)
            sock.write_all(&[0x16, 0x03, 0x03, 0x00, 0x04, 0x02, 0x00, 0x00, 0x00])
                .await
                .unwrap();
        });

        let url = format!("https://127.0.0.1:{}/", addr.port());
        let res = probe_http(&url, 2000).await;
        server.await.unwrap();

        assert!(res.reachable, "expected reachable HTTPS: {res:?}");
        assert_eq!(res.status_code, None);
        assert!(res.rtt_ms.is_some());
        assert!(res.error.is_none());
    }

    #[tokio::test]
    async fn probe_http_rejects_unsupported_scheme() {
        let res = probe_http("ftp://example.com/file", 1000).await;
        assert!(!res.reachable);
        assert!(res.error.as_deref().unwrap_or("").contains("Unsupported"));
    }
}
