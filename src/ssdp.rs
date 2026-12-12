//! Simple Service Discovery Protocol (SSPD)
//! <https://en.wikipedia.org/wiki/Simple_Service_Discovery_Protocol>
//!
//! SSDP is a UDP based protocol that lets devices automatically advertise
//! and discover network services, commonly as part of UPnP in home and
//! small office networks.
use crate::{AppState, CONTENT_DIRECTORY, HTTP_PORT, MEDIA_SERVER};
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    borrow::Cow,
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::net::UdpSocket;

/// Port for SSDP socket.
const SSDP_PORT: u16 = 1900;

/// Multicast IP.
static SSDP_ADDR: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);

/// Advertise our media service on the local area network.
pub async fn ssdp(state: Arc<AppState>) -> std::io::Result<()> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, SSDP_PORT)).into())?;
    socket.join_multicast_v4(&SSDP_ADDR, &state.ip)?;
    socket.set_nonblocking(true)?;
    let udp_socket = UdpSocket::from_std(socket.into())?;

    let location = format!("http://{}:{HTTP_PORT}/desc.xml", state.ip);
    let targets: [Cow<_>; 4] = [
        "upnp:rootdevice".into(),
        format!("uuid:{}", state.uuid).into(),
        MEDIA_SERVER.into(),
        CONTENT_DIRECTORY.into(),
    ];

    let mut tick = tokio::time::interval(Duration::from_secs(30));
    let mut buf = [0u8; 2048];

    // TODO: for update messages.
    let bootid: u32 = 1;

    loop {
        tokio::select! {
            // Advertise presence.
            _ = tick.tick() => {
                for target in &targets {
                    let msg = format!(
                        "NOTIFY * HTTP/1.1\r\n\
                         HOST: 239.255.255.250:1900\r\n\
                         CACHE-CONTROL: max-age=1800\r\n\
                         LOCATION: {location}\r\n\
                         NT: {target}\r\n\
                         NTS: ssdp:alive\r\n\
                         SERVER: Linux UPnP/1.0 dlna-media-server/0.1\r\n\
                         USN: {}\r\n\
                         BOOTID.UPNP.ORG: {bootid}\r\n\
                         CONFIGID.UPNP.ORG: 1\r\n\r\n", usn(target, &state));
                    let _ = udp_socket.send_to(msg.as_bytes(), (SSDP_ADDR, SSDP_PORT)).await;
                }
            }
            // Respond to control point search.
            Ok((n, from)) = udp_socket.recv_from(&mut buf) => {
                let bytes = &buf[..n];
                if !bytes.starts_with(b"M-SEARCH") { continue; }
                let req = String::from_utf8_lossy(bytes);
                let Some(search_target) = header_val(&req, "ST") else { continue };
                for target in targets.iter().filter(|&target| search_target == "ssdp:all" || search_target == *target) {
                    let msg = format!(
                        "HTTP/1.1 200 OK\r\n\
                         CACHE-CONTROL: max-age=1800\r\n\
                         EXT:\r\n\
                         LOCATION: {location}\r\n\
                         SERVER: Linux UPnP/1.0 dlna-media-server/0.1\r\n\
                         ST: {target}\r\n\
                         USN: {}\r\n\
                         BOOTID.UPNP.ORG: {bootid}\r\n\
                         CONFIGID.UPNP.ORG: 1\r\n\r\n", usn(target, &state));
                    let _ = udp_socket.send_to(msg.as_bytes(), from).await;
                }
            }
        }
    }
}

fn header_val<'a>(req: &'a str, name: &str) -> Option<&'a str> {
    req.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

fn usn<'a>(target: &'a str, state: &Arc<AppState>) -> Cow<'a, str> {
    if target.starts_with("uuid:") {
        target.into()
    } else {
        format!("uuid:{}::{target}", state.uuid).into()
    }
}
