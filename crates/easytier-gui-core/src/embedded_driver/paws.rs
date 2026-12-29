//! HarmonyOS coexistence companion. The UDP socket shares the *number* of
//! the loopback TCP listener. It is not SOCKS5 UDP ASSOCIATE.
//! PM1 + opcode + opaque 64-bit flow ID + remote IPv4 + remote port + payload.
//! No raw inbound packet from the client is ever submitted to the mesh.
use easytier::{
    common::global_ctx::GlobalCtxEvent,
    instance::factory::{NativeCoreInstance, subscribe_native_instance_event},
};
use easytier_core::{gateway::magic_dns::MagicDnsRouteSource, host::packet::HostPacket};
use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
    os::fd::AsRawFd,
    sync::Arc,
    time::Duration,
};
use tokio::{
    net::{UdpSocket, UnixDatagram},
    sync::mpsc,
    task::{JoinHandle, JoinSet},
    time::Instant,
};

const HEADER: usize = 18;
const MAX_FLOWS: usize = 256;
type Header = [u8; HEADER];
type EchoKey = (Ipv4Addr, [u8; 4]);

pub(super) struct Bridge {
    task: JoinHandle<()>,
    // The mobile driver borrows the fd until the instance has stopped.
    _receiver: Arc<UnixDatagram>,
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(super) fn port(raw: &str) -> Option<u16> {
    let raw = raw.trim().strip_prefix("socks5://").unwrap_or(raw.trim());
    raw.strip_prefix("127.0.0.1:")?
        .trim_end_matches('/')
        .parse()
        .ok()
        .filter(|p| *p >= 1024)
}

fn allowed(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])
}

impl Bridge {
    pub(super) async fn start(
        instance: Arc<NativeCoreInstance>,
        port: u16,
    ) -> anyhow::Result<Self> {
        let listener = Arc::new(UdpSocket::bind((Ipv4Addr::LOCALHOST, port)).await?);
        let (receiver, replies) = UnixDatagram::pair()?;
        let receiver = Arc::new(receiver);
        let task = tokio::spawn(serve(instance, listener, receiver.clone(), replies));
        Ok(Self {
            task,
            _receiver: receiver,
        })
    }
}

async fn attach_receiver(instance: &NativeCoreInstance, fd: i32) -> bool {
    let Some(mut events) = subscribe_native_instance_event(instance) else {
        return false;
    };
    if instance.attach_tun_fd(fd).is_err() {
        return false;
    }
    tokio::time::timeout(Duration::from_millis(750), async {
        while let Ok(event) = events.recv().await {
            match event {
                GlobalCtxEvent::TunDeviceReady(_) => return true,
                GlobalCtxEvent::TunDeviceError(_) => return false,
                _ => {}
            }
        }
        false
    })
    .await
    .unwrap_or(false)
}

async fn serve(
    instance: Arc<NativeCoreInstance>,
    listener: Arc<UdpSocket>,
    receiver: Arc<UnixDatagram>,
    replies: UnixDatagram,
) {
    // The mobile runtime drains its packet receiver on a DHCP change.
    // Attach only after a lease exists, and renew on address changes.
    let mut attached = None;
    let mut requests = vec![0; 65535];
    let mut packets = vec![0; 65535];
    let mut flows = HashMap::<(SocketAddr, Header), mpsc::Sender<Vec<u8>>>::new();
    let mut tasks = JoinSet::new();
    let mut pending = HashMap::<EchoKey, (Instant, SocketAddr, Header)>::new();
    let mut gc = tokio::time::interval(Duration::from_secs(5));
    let plane = instance.packet_plane();
    loop {
        let recv = tokio::select! {
            _ = gc.tick() => {
                pending.retain(|_,(at,_,_)| at.elapsed()<Duration::from_secs(10));
                flows.retain(|_,tx| !tx.is_closed());
                continue;
            }
            _ = tasks.join_next(), if !tasks.is_empty() => continue,
            reply = replies.recv(&mut packets) => {
                let Ok(n) = reply else {break};
                if let Some((key,payload)) = echo_reply(&packets[..n])
                    && let Some((_,client,header)) = pending.remove(&key) {
                    respond(&listener,client,&header,payload).await;
                }
                continue;
            }
            recv = listener.recv_from(&mut requests) => recv,
        };
        let Ok((len, client)) = recv else { break };
        if !client.ip().is_loopback() || len < HEADER || &requests[..3] != b"PM1" {
            continue;
        }
        let header: Header = requests[..HEADER].try_into().unwrap();
        let payload = &requests[HEADER..len];
        let addr = Ipv4Addr::new(header[12], header[13], header[14], header[15]);
        let port = u16::from_be_bytes([header[16], header[17]]);
        match header[3] {
            b'?' if payload.is_empty() => respond(&listener, client, &header, b"OK").await,
            b'D' if (1..=253).contains(&payload.len()) => {
                let Ok(host) = std::str::from_utf8(payload) else {
                    continue;
                };
                let answer = plane
                    .snapshot()
                    .await
                    .routes
                    .into_iter()
                    .filter(|r| r.hostname.eq_ignore_ascii_case(host))
                    .filter_map(|r| r.ipv4_addr?.address.map(Ipv4Addr::from))
                    .filter(|ip| allowed(*ip))
                    .take(16)
                    .flat_map(|ip| ip.octets())
                    .collect::<Vec<_>>();
                respond(&listener, client, &header, &answer).await;
            }
            b'U' if allowed(addr) && port != 0 => {
                let key = (client, header);
                if flows.get(&key).is_none_or(|tx| tx.is_closed()) {
                    if tasks.len() >= MAX_FLOWS {
                        continue;
                    }
                    let (tx, rx) = mpsc::channel(16);
                    flows.insert(key, tx);
                    tasks.spawn(udp_flow(
                        instance.clone(),
                        listener.clone(),
                        client,
                        header,
                        SocketAddr::from((addr, port)),
                        rx,
                    ));
                }
                let _ = flows[&key].try_send(payload.to_vec());
            }
            b'I' if allowed(addr) && pending.len() < MAX_FLOWS => {
                if !(8..=8192).contains(&payload.len())
                    || payload[..2] != [8, 0]
                    || checksum(payload) != 0
                {
                    continue;
                }
                let Some(local) = instance.node_snapshot().await.ipv4_addr else {
                    continue;
                };
                if attached != Some(local) {
                    if !attach_receiver(&instance, receiver.as_raw_fd()).await {
                        continue;
                    }
                    attached = Some(local);
                }
                let key = (addr, payload[4..8].try_into().unwrap());
                let packet = echo_packet(local.address(), addr, payload);
                if plane
                    .send_local_ip_packet(HostPacket::copy_from_payload(&packet))
                    .await
                    .is_ok()
                {
                    pending.insert(key, (Instant::now(), client, header));
                }
            }
            _ => {}
        }
    }
}

async fn udp_flow(
    instance: Arc<NativeCoreInstance>,
    listener: Arc<UdpSocket>,
    client: SocketAddr,
    header: Header,
    destination: SocketAddr,
    mut rx: mpsc::Receiver<Vec<u8>>,
) {
    let Ok(udp) = instance
        .data_plane_udp_bind(0, Duration::from_secs(3))
        .await
    else {
        return;
    };
    let mut response = vec![0; 65535];
    loop {
        tokio::select! {
            _=tokio::time::sleep(Duration::from_secs(90))=>break,
            request=rx.recv()=>{
                let Some(data)=request else {break};
                if udp.send_to(&data,destination).await.is_err(){break}
            }
            packet=udp.recv_from(&mut response)=>{
                let Ok((n,source))=packet else {break};
                if source==destination {respond(&listener,client,&header,&response[..n]).await;}
            }
        }
    }
}

async fn respond(socket: &UdpSocket, client: SocketAddr, header: &Header, data: &[u8]) {
    let mut frame = Vec::with_capacity(HEADER + data.len());
    frame.extend_from_slice(header);
    frame.extend_from_slice(data);
    let _ = socket.send_to(&frame, client).await;
}

fn checksum(bytes: &[u8]) -> u16 {
    let mut sum = bytes
        .chunks(2)
        .map(|pair| u16::from_be_bytes([pair[0], *pair.get(1).unwrap_or(&0)]) as u32)
        .sum::<u32>();
    while sum > 65535 {
        sum = (sum & 65535) + (sum >> 16)
    }
    !(sum as u16)
}
fn echo_packet(src: Ipv4Addr, dst: Ipv4Addr, body: &[u8]) -> Vec<u8> {
    let mut ip = vec![0; 20];
    ip[0] = 0x45;
    ip[2..4].copy_from_slice(&((20 + body.len()) as u16).to_be_bytes());
    ip[8] = 64;
    ip[9] = 1;
    ip[12..16].copy_from_slice(&src.octets());
    ip[16..20].copy_from_slice(&dst.octets());
    let sum = checksum(&ip);
    ip[10..12].copy_from_slice(&sum.to_be_bytes());
    ip.extend_from_slice(body);
    ip
}
fn echo_reply(ip: &[u8]) -> Option<(EchoKey, &[u8])> {
    if ip.len() < 28
        || ip[0] != 0x45
        || ip[9] != 1
        || ip[20..22] != [0, 0]
        || checksum(&ip[20..]) != 0
    {
        return None;
    }
    Some((
        (
            Ipv4Addr::new(ip[12], ip[13], ip[14], ip[15]),
            ip[24..28].try_into().ok()?,
        ),
        &ip[20..],
    ))
}

#[cfg(test)]
pub(super) async fn check_datagrams(port: u16) {
    let client = connect_for_test(port).await;
    let peer = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let mut header = [0; HEADER];
    header[..4].copy_from_slice(b"PM1D");
    let mut buf = [0; 256];
    let request = [&header[..], b"E2E-HUB-A"].concat();
    client.send(&request).await.unwrap();
    let n = tokio::time::timeout(Duration::from_secs(3), client.recv(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&buf[..n], [&header[..], &[10, 188, 88, 1]].concat());
    header[3] = b'U';
    header[12..16].copy_from_slice(&[10, 188, 88, 1]);
    header[16..18].copy_from_slice(&peer.local_addr().unwrap().port().to_be_bytes());
    for data in [b"one".as_slice(), b"second datagram"] {
        let frame = [&header[..], data].concat();
        client.send(&frame).await.unwrap();
        let (n, src) = tokio::time::timeout(Duration::from_secs(3), peer.recv_from(&mut buf))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(&buf[..n], data);
        peer.send_to(b"peer reply", src).await.unwrap();
        let n = tokio::time::timeout(Duration::from_secs(3), client.recv(&mut buf))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(&buf[..n], [&header[..], b"peer reply"].concat());
    }
}
#[cfg(test)]
async fn connect_for_test(port: u16) -> UdpSocket {
    let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    client.connect((Ipv4Addr::LOCALHOST, port)).await.unwrap();
    client
}

#[test]
fn excludes_wildcards_credentials_and_non_private_addresses() {
    assert_eq!(port("socks5://127.0.0.1:10852"), Some(10852));
    for raw in [
        "0.0.0.0:10852",
        "socks5://user@127.0.0.1:1234",
        "127.0.0.1:0",
        "127.0.0.1:53",
    ] {
        assert_eq!(port(raw), None);
    }
    assert!(!allowed(Ipv4Addr::LOCALHOST));
    assert!(!allowed(Ipv4Addr::new(8, 8, 8, 8)));
    assert!(allowed(Ipv4Addr::new(100, 64, 0, 1)));
}
#[test]
fn only_accepts_intact_icmp_replies() {
    let src = Ipv4Addr::new(10, 42, 0, 1);
    let mut body = [0, 0, 0, 0, 0, 5, 0, 6, 7];
    let check = checksum(&body);
    body[2..4].copy_from_slice(&check.to_be_bytes());
    let mut ip = echo_packet(src, Ipv4Addr::new(10, 42, 0, 2), &body);
    assert_eq!(echo_reply(&ip).unwrap().0, (src, [0, 5, 0, 6]));
    ip[28] ^= 1;
    assert!(echo_reply(&ip).is_none());
    assert!(echo_reply(&[]).is_none());
}
