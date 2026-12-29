//! Paws owns the system VPN. Only explicitly paired networks can attach a
//! private mobile NIC to the authenticated loopback connection.
mod link;
use super::{
    NativeInstanceManager, NetworkConfig, build_subnet_routes, map_node_info, map_peer_route_pair,
};
use easytier::instance::factory::NativeCoreInstance;
use link::Link;
use serde_json::json;
use std::{io, net::Ipv4Addr, os::fd::AsRawFd, path::Path, sync::Arc, time::Duration};
use tokio::{
    net::{TcpListener, UnixDatagram},
    sync::{Semaphore, watch},
    task::{JoinHandle, JoinSet},
    time::{interval, timeout},
};

pub(super) struct Bridge {
    task: JoinHandle<()>,
    // The mobile adapter borrows this fd until the instance is stopped.
    _nic: Arc<UnixDatagram>,
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(super) fn grant(dir: &Path, cfg: &NetworkConfig) -> Option<(u16, [u8; 32])> {
    if cfg.flags.enable_tun || !crate::coexistence::is_vpn_coexistence_mode(cfg) {
        return None;
    }
    let text =
        std::fs::read_to_string(dir.join(format!("paws-{}", cfg.instance_id.simple()))).ok()?;
    let (port, secret) = text.split_once('.')?;
    if !secret.is_ascii() || secret.len() != 64 {
        return None;
    }
    let mut key = [0; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&secret[2 * i..2 * i + 2], 16).ok()?;
    }
    Some((port.parse().ok().filter(|p| *p >= 1024)?, key))
}

async fn snapshot(
    manager: &NativeInstanceManager,
    instance: &NativeCoreInstance,
    cfg: &NetworkConfig,
) -> Option<Vec<u8>> {
    let raw = manager.network_info(cfg.instance_id).await?;
    let node = map_node_info(&raw, instance.peer_id(), &[], None, true);
    let pairs = raw
        .peer_route_pairs
        .iter()
        .filter_map(|p| map_peer_route_pair(p, node.peer_id))
        .collect::<Vec<_>>();
    let routes = build_subnet_routes(Some(cfg), &node, &pairs);
    let mut nets = vec![];
    if cfg.enable_manual_routes {
        nets.extend(cfg.routes.clone())
    } else {
        for route in &routes {
            if !route.is_exit_node && !route.is_local_advertised {
                nets.push(route.mapped_cidr.as_ref().unwrap_or(&route.cidr).clone());
            }
        }
    }
    let peers = pairs
        .iter()
        .filter(|p| p.peer_id != node.peer_id)
        .map(|p| {
            json!({
               "name":p.hostname,"v4":p.virtual_ipv4,"v6":p.virtual_ipv6,"hops":p.cost.max(1),
               "latency":p.path_latency_ms.round() as u64,"rx":p.rx_bytes,"tx":p.tx_bytes
            })
        })
        .collect::<Vec<_>>();
    // Project a minimal allowlist. The engine's TOML, peer URIs and credentials
    // must never cross this boundary.
    let data=serde_json::to_vec(&json!({
    "id":cfg.instance_id.simple().to_string(),"name":cfg.label(),"host":node.hostname,
    "v4":node.virtual_ipv4,"v6":node.virtual_ipv6,"nets":nets,"peers":peers,
    "dns":cfg.dns,"exit":!cfg.exit_nodes.is_empty(),"broadcast":cfg.flags.enable_udp_broadcast_relay,
    "forwards":cfg.port_forwards.len(),"portal":cfg.vpn_portal.enabled
 })).ok()?;
    (data.len() <= link::MAX).then_some(data)
}

impl Bridge {
    pub(super) async fn start(
        manager: Arc<NativeInstanceManager>,
        instance: Arc<NativeCoreInstance>,
        cfg: NetworkConfig,
        port: u16,
        key: [u8; 32],
    ) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
        let (nic, packets) = UnixDatagram::pair()?;
        let nic = Arc::new(nic);
        let receiver = nic.clone();
        let packets = Arc::new(packets);
        let exclusive = Arc::new(Semaphore::new(1));
        let task = tokio::spawn(async move {
            let (tx, rx) = watch::channel(Arc::new(Vec::new()));
            let mut work = JoinSet::new();
            let mut tick = interval(Duration::from_secs(2));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut attached = None;
            loop {
                tokio::select! {
                 _=tick.tick()=>{
                   let node=instance.node_snapshot().await;
                   let lease=(node.ipv4_addr,node.ipv6_addr);
                   if lease==(None,None){attached=None;}
                   else if attached!=Some(lease) && instance.attach_tun_fd(receiver.as_raw_fd()).is_ok(){attached=Some(lease);}
                   if let Some(data)=snapshot(&manager,&instance,&cfg).await {tx.send_replace(Arc::new(data));}
                 }
                 _=work.join_next(),if !work.is_empty()=>{}
                 connection=listener.accept(),if work.len()<12=>{
                   let Ok((socket,peer))=connection else {break};
                   if !peer.ip().is_loopback(){continue}
                   let mut status=rx.clone();
                   let packets=packets.clone();
                   let exclusive=exclusive.clone();
                   work.spawn(async move {
                     let Ok(Ok((mut channel,data)))=timeout(Duration::from_secs(2),Link::open(socket,&key,None)).await else{return};
                     let _lease = if data {
                        let Ok(permit) = exclusive.try_acquire() else { return };
                        Some(permit)
                     } else { None };
                     if send_status(&mut channel,&mut status).await.is_err() || !data{return}
                     let mut inbound=vec![0;65535];
                     let mut outbound=vec![0;65535];
                     loop {
                        tokio::select! {
                           _=status.changed()=>{if send_status(&mut channel,&mut status).await.is_err(){return}}
                           result=packets.recv(&mut outbound)=>{
                             let Ok(n)=result else{return};
                             if n>link::MAX {continue}
                             if !matches!(timeout(Duration::from_secs(5),channel.send(&outbound[..n])).await,Ok(Ok(()))){return}
                           }
                           result=channel.recv(&mut inbound)=>{
                             let Ok(n)=result else{return};
                             if matches!(inbound[0]>>4,4|6) {if !matches!(timeout(Duration::from_secs(3), packets.send(&inbound[..n])).await,Ok(Ok(_))){return}}
                           }
                        }
                     }
                   });
                 }
                }
            }
        });
        Ok(Self { task, _nic: nic })
    }
}

async fn send_status(
    channel: &mut Link,
    status: &mut watch::Receiver<Arc<Vec<u8>>>,
) -> io::Result<()> {
    let state = status.borrow_and_update().clone();
    if state.is_empty() {
        return Err(io::ErrorKind::NotConnected.into());
    }
    timeout(Duration::from_secs(3), channel.send(&state)).await?
}

#[cfg(test)]
mod tests {
    use super::super::{EmbeddedEasyTierDriver, EngineDriver, tests::make_isolated_test_profile};
    use super::*;
    use crate::{storage::ProfileStorage, toml_codec::generate_toml};
    use std::fs;
    use tokio::net::TcpStream;

    #[tokio::test]
    async fn paired_instance_exposes_only_network_status_and_drops_access_on_delete() {
        let mut cfg = make_isolated_test_profile("paired", "office", "10.90.0.1/24", vec![]);
        cfg.socks5_proxy = Some("socks5://127.0.0.1:0".into());
        let id = cfg.instance_id;
        let root = std::env::temp_dir().join(format!("et-pair-{id}"));
        let storage = ProfileStorage::new(&root);
        storage.save_profile(&cfg).unwrap();
        let dir = root.join("runtime");
        fs::create_dir_all(&dir).unwrap();
        assert!(grant(&dir, &cfg).is_none());
        let port = TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let file = dir.join(format!("paws-{}", id.simple()));
        fs::write(&file, format!("{port}.{}", "33".repeat(32))).unwrap();
        let (_, key) = grant(&dir, &cfg).unwrap();
        let driver = EmbeddedEasyTierDriver::new(dir.clone(), "127.0.0.1:0".into(), None, true);
        driver
            .start_instance(&cfg, &generate_toml(&cfg, false), None)
            .await
            .unwrap();
        let mut buf = vec![0u8; 65535];
        let status = timeout(Duration::from_secs(10), async {
            loop {
                let stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                let (mut link, _) = Link::open(stream, &key, Some(false)).await.unwrap();
                if let Ok(n) = link.recv(&mut buf).await {
                    let row: serde_json::Value = serde_json::from_slice(&buf[..n]).unwrap();
                    if row["v4"] == "10.90.0.1/24" {
                        break row;
                    }
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(status["id"], id.simple().to_string());
        assert!(
            !status
                .to_string()
                .contains(cfg.network_secret.as_deref().unwrap())
        );
        assert!(status.get("network_secret").is_none());
        driver.stop_instance(id).await.unwrap();
        storage.delete_profile(id).unwrap();
        assert!(grant(&dir, &cfg).is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
