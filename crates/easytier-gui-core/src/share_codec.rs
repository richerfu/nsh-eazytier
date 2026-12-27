//! 7-way import, 4-way share (`easytier://` URI, QR SVG, TOML, CLI args), DERP map expansion,
//! real X25519 keygen, and WireGuard `.conf` generation.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::Ipv4Addr;

use anyhow::{Context, Result, bail};
use base64::{Engine as _, engine::general_purpose::{STANDARD as BASE64_STD, URL_SAFE_NO_PAD as BASE64_URL}};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use qrcode::{QrCode, render::svg};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::config::{
    CompressionAlgo, DhcpMode, EncryptionAlgorithm, NetworkConfig, P2pMode, PeerConfig,
    PortForwardConfig, PortForwardProto, ProxyNetworkConfig, VpnPortalClientConfig,
    parse_ipv4_inet,
};
use crate::toml_codec::{generate_toml, parse_toml};

const URI_PREFIX: &str = "easytier://v1/";

/// Options governing config sharing/export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareOptions {
    /// Default ON: strips `hostname` and static `ipv4`/`ipv6`, resetting `dhcp = true` to avoid IP conflicts.
    pub strip_device_local: bool,
    pub include_secrets: bool,
}

impl Default for ShareOptions {
    fn default() -> Self {
        Self {
            strip_device_local: true,
            include_secrets: true,
        }
    }
}

/// All 4 share formats ready for immediate rendering & copy/export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareArtifacts {
    pub uri: String,
    pub qr_svg: String,
    pub toml: String,
    pub cli_command: String,
}

/// Source format auto-detected by `smart_import_text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportedSourceKind {
    EasytierUri,
    Toml,
    CliArgs,
    DerpMapJson,
}

/// Optional query-parameter directives extracted from `easytier://v1/<payload>?...` deep links.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EasytierUriOptions {
    /// `?autoconnect=1` / `?autoconnect=true` / `?connect=1`: import AND immediately start tunnel.
    pub auto_connect: bool,
    /// Optional `?name=<label>` override for display/instance name.
    pub display_name: Option<String>,
    /// Optional `?hostname=<host>` override.
    pub hostname: Option<String>,
    /// Optional `?no_tun=1` (`Some(false)`) or `?tun=1` (`Some(true)`) override for `enable_tun`.
    pub enable_tun: Option<bool>,
    /// Optional `?peer=<uri>` overrides (replaces `cfg.peers` when non-empty).
    pub peer_uris: Vec<String>,
    /// Optional `?pf=<bind_port>:<dst_ip>:<dst_port>` TCP port-forward additions.
    pub port_forwards: Vec<PortForwardConfig>,
    /// Optional `?socks5=<port>` local SOCKS5 proxy bind port override.
    pub socks5_port: Option<u16>,
}

/// Result of `smart_import_text` (handles full configs as well as DERP peer lists).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedPayload {
    pub source_kind: ImportedSourceKind,
    pub config: Option<NetworkConfig>,
    pub derp_uris: Vec<String>,
    pub summary: String,
    #[serde(default)]
    pub auto_connect: bool,
}

/// Base64-encoded X25519 keypair (compatible with EasyTier `secure_mode` & WireGuard).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyPairBase64 {
    pub private_key: String,
    pub public_key: String,
}

/// Generates a cryptographically strong X25519 keypair using `x25519-dalek`.
pub fn generate_x25519_keypair() -> KeyPairBase64 {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let secret = StaticSecret::from(bytes);
    let public = PublicKey::from(&secret);
    KeyPairBase64 {
        private_key: BASE64_STD.encode(secret.to_bytes()),
        public_key: BASE64_STD.encode(public.as_bytes()),
    }
}

/// Derives a Base64 X25519 public key from a Base64 private key.
pub fn derive_x25519_public_key(private_key_b64: &str) -> Result<String> {
    let raw = BASE64_STD
        .decode(private_key_b64.trim())
        .context("invalid base64 private key")?;
    if raw.len() != 32 {
        bail!("X25519 private key must be 32 bytes (got {})", raw.len());
    }
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(&raw);
    let secret = StaticSecret::from(bytes);
    let public = PublicKey::from(&secret);
    Ok(BASE64_STD.encode(public.as_bytes()))
}

/// Generates a URL-safe high-entropy random network secret.
pub fn generate_random_secret(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len.clamp(12, 48)];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    BASE64_URL.encode(buf)
}

/// Encodes a `NetworkConfig` into a compact `easytier://v1/<base64url(gzip(toml))>` URI.
pub fn encode_easytier_uri(cfg: &NetworkConfig, opts: ShareOptions) -> Result<String> {
    let prepared = if opts.strip_device_local {
        cfg.stripped_for_sharing()
    } else {
        cfg.clone()
    };
    let toml_str = generate_toml(&prepared, !opts.include_secrets);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(toml_str.as_bytes())?;
    let gz = encoder.finish()?;
    Ok(format!("{URI_PREFIX}{}", BASE64_URL.encode(gz)))
}

/// Decodes an `easytier://v1/...` (or legacy `easytier://...`) URI into a `NetworkConfig`,
/// honoring optional query overrides (`?autoconnect=1`, `&name=...`, `&hostname=...`,
/// `&no_tun=1`, `&tun=1`, `&peer=...`, `&pf=28080:10.188.88.1:18080`, `&socks5=10808`).
pub fn decode_easytier_uri_with_options(uri: &str) -> Result<(NetworkConfig, EasytierUriOptions)> {
    let trimmed = uri.trim();
    let rest = trimmed
        .strip_prefix(URI_PREFIX)
        .or_else(|| trimmed.strip_prefix("easytier://"))
        .context("not an easytier:// URI")?;

    let without_fragment = rest.split('#').next().unwrap_or(rest);
    let (raw_payload, query_opt) = match without_fragment.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (without_fragment, None),
    };
    let clean_payload = percent_decode_str(raw_payload.trim().trim_end_matches('/'));
    let opts = query_opt.map(parse_easytier_uri_query).unwrap_or_default();

    let compressed = BASE64_URL
        .decode(clean_payload.trim_end_matches('='))
        .or_else(|_| BASE64_URL.decode(&clean_payload))
        .or_else(|_| BASE64_STD.decode(&clean_payload))
        .context("invalid base64 payload in easytier:// URI")?;

    // Try gzip first; fall back to plain UTF-8 TOML or JSON.
    let decoded_str = if compressed.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = GzDecoder::new(&compressed[..]);
        let mut out = String::new();
        decoder
            .read_to_string(&mut out)
            .context("failed to decompress gzip payload")?;
        out
    } else {
        String::from_utf8(compressed).context("invalid utf-8 payload in easytier:// URI")?
    };

    let mut cfg = if decoded_str.trim_start().starts_with('{') {
        serde_json::from_str::<NetworkConfig>(&decoded_str)
            .context("invalid JSON config inside URI")?
    } else {
        let (parsed, _) = parse_toml(&decoded_str)?;
        parsed
    };

    apply_uri_options(&mut cfg, &opts);
    Ok((cfg, opts))
}

/// Decodes an `easytier://v1/...` (or legacy `easytier://...`) URI into a `NetworkConfig`.
pub fn decode_easytier_uri(uri: &str) -> Result<NetworkConfig> {
    decode_easytier_uri_with_options(uri).map(|(cfg, _)| cfg)
}

fn parse_bool_param(val: &str) -> Option<bool> {
    match val.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn percent_decode_str(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            out.push(((hi << 4) | lo) as u8);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

fn parse_easytier_uri_query(query: &str) -> EasytierUriOptions {
    let mut opts = EasytierUriOptions::default();
    for pair in query.split('&') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        let (raw_k, raw_v) = pair.split_once('=').unwrap_or((pair, "1"));
        let key = percent_decode_str(raw_k).trim().to_ascii_lowercase();
        let val = percent_decode_str(raw_v);
        let val_trimmed = val.trim();
        match key.as_str() {
            "autoconnect" | "auto_connect" | "connect" => {
                if let Some(b) = parse_bool_param(val_trimmed) {
                    opts.auto_connect = b;
                }
            }
            "name" | "display_name" => {
                if !val_trimmed.is_empty() {
                    opts.display_name = Some(val_trimmed.to_string());
                }
            }
            "hostname" | "host" => {
                if !val_trimmed.is_empty() {
                    opts.hostname = Some(val_trimmed.to_string());
                }
            }
            "no_tun" | "notun" => {
                if let Some(no_tun) = parse_bool_param(val_trimmed) {
                    opts.enable_tun = Some(!no_tun);
                }
            }
            "tun" | "enable_tun" => {
                if let Some(en) = parse_bool_param(val_trimmed) {
                    opts.enable_tun = Some(en);
                }
            }
            "peer" => {
                if !val_trimmed.is_empty() {
                    opts.peer_uris.push(val_trimmed.to_string());
                }
            }
            "pf" | "port_forward" => {
                // Supports `28080:10.188.88.1:18080` or `127.0.0.1:28080->10.188.88.1:18080`
                if let Some(pf) = parse_port_forward_cli(val_trimmed) {
                    opts.port_forwards.push(pf);
                } else {
                    let parts: Vec<&str> = val_trimmed.split(':').collect();
                    if parts.len() == 3
                        && let (Ok(bp), Ok(dp)) = (parts[0].parse::<u16>(), parts[2].parse::<u16>())
                    {
                        opts.port_forwards.push(PortForwardConfig {
                            proto: PortForwardProto::Tcp,
                            bind_ip: "127.0.0.1".to_string(),
                            bind_port: bp,
                            dst_ip: parts[1].to_string(),
                            dst_port: dp,
                            comment: None,
                        });
                    }
                }
            }
            "socks5" => {
                if let Ok(port) = val_trimmed.parse::<u16>() {
                    opts.socks5_port = Some(port);
                }
            }
            _ => {}
        }
    }
    opts
}

fn apply_uri_options(cfg: &mut NetworkConfig, opts: &EasytierUriOptions) {
    let mut mutated = false;
    if let Some(ref name) = opts.display_name {
        cfg.display_name = Some(name.clone());
        cfg.instance_name = name.clone();
        mutated = true;
    }
    if let Some(ref host) = opts.hostname {
        cfg.hostname = Some(host.clone());
        mutated = true;
    }
    if let Some(enable_tun) = opts.enable_tun {
        cfg.flags.enable_tun = enable_tun;
        if !enable_tun {
            cfg.flags.use_smoltcp = true;
        }
        mutated = true;
    }
    if !opts.peer_uris.is_empty() {
        cfg.peers = opts.peer_uris.iter().map(PeerConfig::new).collect();
        mutated = true;
    }
    if !opts.port_forwards.is_empty() {
        for pf in &opts.port_forwards {
            if !cfg.port_forwards.contains(pf) {
                cfg.port_forwards.push(pf.clone());
            }
        }
        cfg.flags.use_smoltcp = true;
        mutated = true;
    }
    if let Some(port) = opts.socks5_port {
        cfg.socks5_proxy = Some(format!("socks5://127.0.0.1:{port}"));
        cfg.flags.use_smoltcp = true;
        mutated = true;
    }
    if mutated {
        // Clear cached raw TOML so `generate_toml` reflects query overrides cleanly.
        cfg.raw_toml_source = None;
    }
}

/// Renders crisp vector SVG QR code (with white quiet zone so it scans cleanly in Dark Mode!).
pub fn render_qr_svg(content: &str, size_px: u32) -> Result<String> {
    let code = QrCode::new(content.as_bytes()).context("QR payload exceeds capacity")?;
    let svg_str = code
        .render::<svg::Color>()
        .min_dimensions(size_px, size_px)
        .dark_color(svg::Color("#101319"))
        .light_color(svg::Color("#ffffff"))
        .quiet_zone(true)
        .build();
    Ok(svg_str)
}

/// Builds all 4 share representations (URI, SVG QR, TOML, CLI) with consistent `ShareOptions`.
pub fn build_share_artifacts(cfg: &NetworkConfig, opts: ShareOptions) -> Result<ShareArtifacts> {
    let prepared = if opts.strip_device_local {
        cfg.stripped_for_sharing()
    } else {
        cfg.clone()
    };
    let toml = generate_toml(&prepared, !opts.include_secrets);
    let uri = encode_easytier_uri(&prepared, ShareOptions { strip_device_local: false, include_secrets: opts.include_secrets })?;
    let qr_svg = render_qr_svg(&uri, 240)?;
    let cli_command = export_cli_args(&prepared, !opts.include_secrets);
    Ok(ShareArtifacts {
        uri,
        qr_svg,
        toml,
        cli_command,
    })
}

/// Exports an equivalent `easytier-core` CLI invocation for all major `v2.7.2` options.
pub fn export_cli_args(cfg: &NetworkConfig, redact_secrets: bool) -> String {
    let mut parts = vec!["easytier-core".to_string()];

    if !cfg.network_name.is_empty() {
        parts.push("--network-name".into());
        parts.push(shell_quote(&cfg.network_name));
    }
    if let Some(ref sec) = cfg.network_secret
        && !sec.is_empty()
    {
        parts.push("--network-secret".into());
        parts.push(shell_quote(if redact_secrets { "<redacted>" } else { sec }));
    }
    match &cfg.dhcp {
        DhcpMode::Enabled => parts.push("-d".into()),
        DhcpMode::BootstrapCidr(cidr) => {
            parts.push("-d".into());
            parts.push(shell_quote(cidr));
        }
        DhcpMode::Disabled => {
            if let Some(ref ip) = cfg.ipv4
                && !ip.is_empty()
            {
                parts.push("-i".into());
                parts.push(shell_quote(ip));
            }
        }
    }
    if let Some(ref h) = cfg.hostname
        && !h.is_empty()
    {
        parts.push("--hostname".into());
        parts.push(shell_quote(h));
    }
    for p in &cfg.peers {
        parts.push("-p".into());
        parts.push(shell_quote(&p.uri));
    }
    if let Some(ref listeners) = cfg.listeners {
        for l in listeners {
            parts.push("-l".into());
            parts.push(shell_quote(l));
        }
    }
    for ml in &cfg.mapped_listeners {
        parts.push("--mapped-listeners".into());
        parts.push(shell_quote(ml));
    }
    for pn in &cfg.proxy_networks {
        parts.push("-n".into());
        if let Some(ref mapped) = pn.mapped_cidr
            && !mapped.is_empty()
        {
            parts.push(shell_quote(&format!("{}->{}", pn.cidr, mapped)));
        } else {
            parts.push(shell_quote(&pn.cidr));
        }
    }
    for r in &cfg.routes {
        parts.push("--manual-routes".into());
        parts.push(shell_quote(r));
    }
    for ex in &cfg.exit_nodes {
        parts.push("--exit-nodes".into());
        parts.push(shell_quote(ex));
    }
    if let Some(ref s5) = cfg.socks5_proxy
        && !s5.is_empty()
    {
        parts.push("--socks5".into());
        parts.push(shell_quote(s5));
    }
    for pf in &cfg.port_forwards {
        parts.push("--port-forward".into());
        parts.push(shell_quote(&format!(
            "{}://{}:{}->{}:{}",
            pf.proto.as_str(),
            pf.bind_ip,
            pf.bind_port,
            pf.dst_ip,
            pf.dst_port
        )));
    }
    let f = &cfg.flags;
    if !f.enable_encryption {
        parts.push("--disable-encryption".into());
    } else if f.encryption_algorithm != EncryptionAlgorithm::AesGcm {
        parts.push("--encryption-algorithm".into());
        parts.push(f.encryption_algorithm.as_str().into());
    }
    if f.data_compress_algo != CompressionAlgo::None {
        parts.push("--compression".into());
        parts.push(f.data_compress_algo.as_toml_str().into());
    }
    if !f.enable_ipv6 {
        parts.push("--disable-ipv6".into());
    }
    if f.latency_first {
        parts.push("--latency-first".into());
    }
    if f.private_mode {
        parts.push("--private-mode".into());
    }
    if f.accept_dns {
        parts.push("--accept-dns".into());
    }
    if f.enable_exit_node {
        parts.push("--enable-exit-node".into());
    }
    if !f.enable_tun {
        parts.push("--no-tun".into());
    }
    if f.use_smoltcp {
        parts.push("--use-smoltcp".into());
    }
    if f.enable_kcp_proxy {
        parts.push("--enable-kcp-proxy".into());
    }
    if f.enable_quic_proxy {
        parts.push("--enable-quic-proxy".into());
    }
    match f.p2p_mode {
        P2pMode::Disabled => parts.push("--disable-p2p".into()),
        P2pMode::Lazy => parts.push("--lazy-p2p".into()),
        P2pMode::P2pOnly => parts.push("--p2p-only".into()),
        P2pMode::Auto => {}
    }
    if f.mtu != 1380 {
        parts.push("--mtu".into());
        parts.push(f.mtu.to_string());
    }
    if !f.dev_name.is_empty() {
        parts.push("--dev-name".into());
        parts.push(shell_quote(&f.dev_name));
    }
    if !f.multi_thread {
        parts.push("--multi-thread=false".into());
    } else if f.multi_thread_count != 2 {
        parts.push("--multi-thread-count".into());
        parts.push(f.multi_thread_count.to_string());
    }

    parts.join(" ")
}

/// Parses an `easytier-core ...` CLI command line into a `NetworkConfig`.
pub fn parse_cli_args(cmdline: &str) -> Result<NetworkConfig> {
    let tokens = split_shell_words(cmdline)?;
    if tokens.is_empty() {
        bail!("empty CLI arguments");
    }

    let mut cfg = NetworkConfig::new_blank("");
    cfg.peers.clear();
    cfg.listeners = None;
    cfg.dhcp = DhcpMode::Disabled;

    let mut listeners = Vec::new();
    let mut i = 0;
    if tokens[0].ends_with("easytier-core") || tokens[0].ends_with("easytier-core.exe") {
        i = 1;
    }

    let mut disable_p2p = false;
    let mut lazy_p2p = false;
    let mut p2p_only = false;

    while i < tokens.len() {
        let tok = &tokens[i];
        let (flag, inline_val) = match tok.split_once('=') {
            Some((k, v)) if k.starts_with('-') => (k, Some(v)),
            _ => (tok.as_str(), None),
        };
        let next_val = |idx: &mut usize| -> Result<String> {
            if let Some(v) = inline_val {
                Ok(v.to_string())
            } else {
                *idx += 1;
                tokens
                    .get(*idx)
                    .cloned()
                    .with_context(|| format!("missing value for CLI flag {flag}"))
            }
        };

        match flag {
            "--network-name" => cfg.network_name = next_val(&mut i)?,
            "--network-secret" => cfg.network_secret = Some(next_val(&mut i)?),
            "-i" | "--ipv4" => {
                cfg.ipv4 = Some(next_val(&mut i)?);
                cfg.dhcp = DhcpMode::Disabled;
            }
            "-d" | "--dhcp" => {
                if let Some(v) = inline_val {
                    cfg.dhcp = if v == "true" {
                        DhcpMode::Enabled
                    } else if v == "false" {
                        DhcpMode::Disabled
                    } else {
                        DhcpMode::BootstrapCidr(v.to_string())
                    };
                } else if let Some(peek) = tokens.get(i + 1)
                    && !peek.starts_with('-')
                    && peek.contains('/')
                {
                    i += 1;
                    cfg.dhcp = DhcpMode::BootstrapCidr(peek.clone());
                } else {
                    cfg.dhcp = DhcpMode::Enabled;
                }
            }
            "--hostname" => cfg.hostname = Some(next_val(&mut i)?),
            "-p" | "--peers" | "-e" | "--external-node" => {
                for uri in next_val(&mut i)?.split(',') {
                    let trimmed = uri.trim();
                    if !trimmed.is_empty() && !cfg.peers.iter().any(|p| p.uri == trimmed) {
                        cfg.peers.push(PeerConfig::new(trimmed));
                    }
                }
            }
            "-l" | "--listeners" => {
                for l in next_val(&mut i)?.split(',') {
                    if !l.trim().is_empty() {
                        listeners.push(l.trim().to_string());
                    }
                }
            }
            "--mapped-listeners" => cfg.mapped_listeners.push(next_val(&mut i)?),
            "-n" | "--proxy-networks" => {
                let raw = next_val(&mut i)?;
                if let Some((real, mapped)) = raw.split_once("->") {
                    cfg.proxy_networks.push(ProxyNetworkConfig {
                        cidr: real.trim().to_string(),
                        mapped_cidr: Some(mapped.trim().to_string()),
                        allow: Vec::new(),
                    });
                } else {
                    cfg.proxy_networks.push(ProxyNetworkConfig {
                        cidr: raw.trim().to_string(),
                        mapped_cidr: None,
                        allow: Vec::new(),
                    });
                }
            }
            "--manual-routes" => {
                cfg.enable_manual_routes = true;
                cfg.routes.push(next_val(&mut i)?);
            }
            "--exit-nodes" => cfg.exit_nodes.push(next_val(&mut i)?),
            "--socks5" => cfg.socks5_proxy = Some(next_val(&mut i)?),
            "--port-forward" => {
                let raw = next_val(&mut i)?;
                if let Some(pf) = parse_port_forward_cli(&raw) {
                    cfg.port_forwards.push(pf);
                }
            }
            "--disable-encryption" => cfg.flags.enable_encryption = false,
            "--encryption-algorithm" => {
                if let Ok(a) = next_val(&mut i)?.parse() {
                    cfg.flags.encryption_algorithm = a;
                }
            }
            "--compression" => {
                if let Ok(c) = next_val(&mut i)?.parse() {
                    cfg.flags.data_compress_algo = c;
                }
            }
            "--disable-ipv6" => cfg.flags.enable_ipv6 = false,
            "--latency-first" => cfg.flags.latency_first = true,
            "--private-mode" => cfg.flags.private_mode = true,
            "--accept-dns" | "--enable-magic-dns" => cfg.flags.accept_dns = true,
            "--enable-exit-node" => cfg.flags.enable_exit_node = true,
            "--no-tun" => cfg.flags.enable_tun = false,
            "--use-smoltcp" => cfg.flags.use_smoltcp = true,
            "--enable-kcp-proxy" => cfg.flags.enable_kcp_proxy = true,
            "--disable-kcp-input" => cfg.flags.enable_kcp_input = false,
            "--enable-quic-proxy" => cfg.flags.enable_quic_proxy = true,
            "--disable-quic-input" => cfg.flags.enable_quic_input = false,
            "--disable-p2p" => disable_p2p = true,
            "--lazy-p2p" => lazy_p2p = true,
            "--p2p-only" => p2p_only = true,
            "--disable-udp-hole-punching" => cfg.flags.enable_udp_hole_punching = false,
            "--disable-tcp-hole-punching" => cfg.flags.enable_tcp_hole_punching = false,
            "--disable-sym-hole-punching" => cfg.flags.enable_sym_hole_punching = false,
            "--disable-upnp" => cfg.flags.enable_upnp = false,
            "--mtu" => {
                if let Ok(m) = next_val(&mut i)?.parse::<u32>() {
                    cfg.flags.mtu = m;
                }
            }
            "--dev-name" => cfg.flags.dev_name = next_val(&mut i)?,
            "--multi-thread" => {
                cfg.flags.multi_thread = inline_val.map(|v| v != "false").unwrap_or(true);
            }
            "--multi-thread-count" => {
                if let Ok(c) = next_val(&mut i)?.parse::<u32>() {
                    cfg.flags.multi_thread_count = c.max(1);
                }
            }
            "--rpc-portal-whitelist" => cfg.rpc_portal_whitelist.push(next_val(&mut i)?),
            "--relay-network-whitelist" => cfg.flags.relay_network_whitelist = next_val(&mut i)?,
            _ => {}
        }
        i += 1;
    }

    cfg.flags.p2p_mode = P2pMode::from_raw_flags(disable_p2p, lazy_p2p, p2p_only);
    if !listeners.is_empty() {
        cfg.listeners = Some(listeners);
    }
    if cfg.ipv4.is_none() && !cfg.dhcp.is_enabled() {
        cfg.dhcp = DhcpMode::Enabled;
    }
    if !cfg.network_name.is_empty() {
        cfg.instance_name = cfg.network_name.clone();
    }
    Ok(cfg)
}

/// Parses Tailscale/EasyTier DERP map JSON into `derp://` peer URIs.
pub fn parse_derp_map_json(raw_json: &str) -> Result<Vec<String>> {
    let val: serde_json::Value =
        serde_json::from_str(raw_json).context("invalid DERP map JSON")?;
    let regions = val
        .get("Regions")
        .or_else(|| val.get("regions"))
        .and_then(|v| v.as_object())
        .context("DERP map JSON missing 'Regions' object")?;

    let mut uris = Vec::new();
    for (_id, region) in regions {
        let Some(nodes) = region
            .get("Nodes")
            .or_else(|| region.get("nodes"))
            .and_then(|v| v.as_array())
        else {
            continue;
        };
        for node in nodes {
            let host = node
                .get("HostName")
                .or_else(|| node.get("hostName"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if host.is_empty() {
                continue;
            }
            let port = node
                .get("DERPPort")
                .or_else(|| node.get("derpPort"))
                .and_then(|v| v.as_u64())
                .unwrap_or(443);
            let uri = if port == 443 {
                format!("derp://{host}")
            } else {
                format!("derp://{host}:{port}")
            };
            if !uris.contains(&uri) {
                uris.push(uri);
            }
        }
    }
    if uris.is_empty() {
        bail!("no DERP nodes found in DERP map JSON");
    }
    Ok(uris)
}

/// Smart clipboard/text sniffer handling `easytier://` URI, DERP JSON, CLI args, and raw TOML.
pub fn smart_import_text(raw: &str) -> Result<ImportedPayload> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("clipboard or input text is empty");
    }

    if trimmed.starts_with("easytier://") {
        let (cfg, opts) = decode_easytier_uri_with_options(trimmed)?;
        let summary = format!("URI · {}", cfg.label());
        return Ok(ImportedPayload {
            source_kind: ImportedSourceKind::EasytierUri,
            config: Some(cfg),
            derp_uris: Vec::new(),
            summary,
            auto_connect: opts.auto_connect,
        });
    }

    if trimmed.starts_with('{')
        && let Ok(uris) = parse_derp_map_json(trimmed)
    {
        return Ok(ImportedPayload {
            source_kind: ImportedSourceKind::DerpMapJson,
            config: None,
            summary: format!("DERP Map · {} nodes", uris.len()),
            derp_uris: uris,
            auto_connect: false,
        });
    }

    if trimmed.starts_with("easytier-core")
        || trimmed.contains("--network-name")
        || trimmed.contains(" -p ")
        || trimmed.contains(" -e ")
        || trimmed.contains("--external-node")
    {
        let cfg = parse_cli_args(trimmed)?;
        let summary = format!("CLI · {}", cfg.label());
        return Ok(ImportedPayload {
            source_kind: ImportedSourceKind::CliArgs,
            config: Some(cfg),
            derp_uris: Vec::new(),
            summary,
            auto_connect: false,
        });
    }

    let (cfg, _) = parse_toml(trimmed)?;
    let summary = format!("TOML · {}", cfg.label());
    Ok(ImportedPayload {
        source_kind: ImportedSourceKind::Toml,
        config: Some(cfg),
        derp_uris: Vec::new(),
        summary,
        auto_connect: false,
    })
}

/// Suggests the next non-conflicting virtual IPv4 CIDR for a new WireGuard Portal client.
pub fn allocate_next_wg_client_ip(
    local_virtual_ipv4: Option<&str>,
    peer_ips: &[String],
    existing_clients: &[VpnPortalClientConfig],
) -> String {
    let (base_ip, prefix) = local_virtual_ipv4
        .and_then(|s| parse_ipv4_inet(s).ok())
        .unwrap_or((Ipv4Addr::new(10, 126, 126, 1), 24));

    let mut used = HashSet::new();
    used.insert(base_ip);
    for ip in peer_ips {
        if let Ok((a, _)) = parse_ipv4_inet(ip) {
            used.insert(a);
        }
    }
    for c in existing_clients {
        if let Ok((a, _)) = parse_ipv4_inet(&c.virtual_ip) {
            used.insert(a);
        }
    }

    let octets = base_ip.octets();
    for host in 100u8..=250 {
        let candidate = Ipv4Addr::new(octets[0], octets[1], octets[2], host);
        if !used.contains(&candidate) {
            return format!("{candidate}/{prefix}");
        }
    }
    for host in 2u8..=99 {
        let candidate = Ipv4Addr::new(octets[0], octets[1], octets[2], host);
        if !used.contains(&candidate) {
            return format!("{candidate}/{prefix}");
        }
    }
    format!("{}.{}.{}.251/{prefix}", octets[0], octets[1], octets[2])
}

/// Generates a standards-compliant WireGuard `.conf` for a VPN Portal client.
pub fn generate_wireguard_client_conf(
    server_private_key_b64: &str,
    client_private_key_b64: &str,
    client: &VpnPortalClientConfig,
    endpoint: &str,
    allowed_cidrs: &[String],
    dns: Option<&str>,
    mtu: u32,
) -> Result<String> {
    let server_pub = derive_x25519_public_key(server_private_key_b64)?;
    let allowed = if allowed_cidrs.is_empty() {
        let (addr, prefix) = parse_ipv4_inet(&client.virtual_ip)
            .unwrap_or((Ipv4Addr::new(10, 126, 126, 100), 24));
        let oct = addr.octets();
        format!("{}.{}.{}.0/{prefix}", oct[0], oct[1], oct[2])
    } else {
        allowed_cidrs.join(", ")
    };

    let mut conf = String::new();
    conf.push_str(&format!("# EasyTier WireGuard Portal Client: {}\n", client.name));
    conf.push_str("[Interface]\n");
    conf.push_str(&format!("PrivateKey = {client_private_key_b64}\n"));
    conf.push_str(&format!("Address = {}\n", client.virtual_ip));
    if let Some(d) = dns
        && !d.trim().is_empty()
    {
        conf.push_str(&format!("DNS = {d}\n"));
    }
    conf.push_str(&format!("MTU = {}\n\n", mtu.clamp(1280, 1420)));
    conf.push_str("[Peer]\n");
    conf.push_str(&format!("PublicKey = {server_pub}\n"));
    conf.push_str(&format!("AllowedIPs = {allowed}\n"));
    conf.push_str(&format!("Endpoint = {endpoint}\n"));
    conf.push_str("PersistentKeepalive = 25\n");
    Ok(conf)
}

fn parse_port_forward_cli(raw: &str) -> Option<PortForwardConfig> {
    let (proto_str, rest) = raw.split_once("://").unwrap_or(("tcp", raw));
    let (bind, dst) = rest.split_once("->")?;
    let (bind_ip, bind_port) = bind.rsplit_once(':')?;
    let (dst_ip, dst_port) = dst.rsplit_once(':')?;
    Some(PortForwardConfig {
        proto: if proto_str.eq_ignore_ascii_case("udp") {
            PortForwardProto::Udp
        } else {
            PortForwardProto::Tcp
        },
        bind_ip: bind_ip.trim_matches(&['[', ']'][..]).to_string(),
        bind_port: bind_port.parse().ok()?,
        dst_ip: dst_ip.trim_matches(&['[', ']'][..]).to_string(),
        dst_port: dst_port.parse().ok()?,
        comment: None,
    })
}

fn shell_quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | '@' | '*'))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

fn split_shell_words(input: &str) -> Result<Vec<String>> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escape = false;

    for ch in input.chars() {
        if escape {
            current.push(ch);
            escape = false;
            continue;
        }
        if ch == '\\' && !in_single {
            escape = true;
            continue;
        }
        if ch == '\'' && !in_double {
            in_single = !in_single;
            continue;
        }
        if ch == '"' && !in_single {
            in_double = !in_double;
            continue;
        }
        if ch.is_whitespace() && !in_single && !in_double {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }
        current.push(ch);
    }
    if in_single || in_double {
        bail!("unterminated quote in CLI command");
    }
    if !current.is_empty() {
        words.push(current);
    }
    Ok(words)
}
