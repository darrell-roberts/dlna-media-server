//! Minimal UPnP/DLNA MediaServer: SSDP discovery + ContentDirectory (Browse) + HTTP file serving.
//! Digital Living Network Alliance (DLNA)
//! Simple Service Discovery Protocol (SSPD)
//!
//! Run as a systemd user service using the sample `dlna-media-server.service` config.
//!
//! See <https://upnp.org/specs/arch/UPnP-arch-DeviceArchitecture-v1.1.pdf>
//! See <https://upnp.org/resources/documents/UPnP_AV_tutorial_July2014.pdf>
//! See <https://github.com/upnpforum/uca-devices/tree/master>
use std::{
    net::Ipv4Addr,
    path::PathBuf,
    sync::{Arc, RwLock},
};

use anyhow::{Context, bail};
use axum::{
    Router,
    http::StatusCode,
    routing::{get, post},
};
use gethostname::gethostname;
use ssdp::ssdp;
use tower_http::compression::CompressionLayer;
use uuid::Uuid;

use media_scan::{scan, watch};
use routes::{control, device_desc, media, scpd};
use types::NodeStore;

mod error;
mod media_scan;
mod routes;
mod ssdp;
mod types;
mod util;

const HTTP_PORT: u16 = 8200;
const MEDIA_SERVER: &str = "urn:schemas-upnp-org:device:MediaServer:1";
const CONTENT_DIRECTORY: &str = "urn:schemas-upnp-org:service:ContentDirectory:1";

/// Application state which holds the media files
/// and folders to serve from the http server.
struct AppState {
    /// Media directory listing.
    nodes: RwLock<NodeStore>,
    /// IP Address of the HTTP server.
    ip: Ipv4Addr,
    /// UUID for the SSPD presence announcement.
    uuid: String,
    /// Hostname of the HTTP server for identification only.
    hostname: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));

    let state = Arc::new(AppState {
        nodes: RwLock::new(scan(&root)),
        ip: local_ip().context("Could not determine local ip address")?,
        hostname: gethostname().to_string_lossy().to_string(),
        uuid: Uuid::new_v4().to_string(),
    });

    // hold on to watcher guard for file updates.
    let _watcher = watch(root.clone(), state.clone())?;
    println!(
        "Serving {} items from {}",
        state.nodes.read().unwrap().len(),
        root.canonicalize()?.display()
    );
    println!("local ip {}, hostname {}", state.ip, state.hostname);

    // Run the discovery broadcast in the background.
    tokio::spawn(ssdp(state.clone()));

    let ip = state.ip;
    let app = Router::new()
        .route("/desc.xml", get(device_desc))
        .route("/cd.xml", get(scpd))
        .route("/cd/control", post(control))
        .route("/cd/event", axum::routing::any(|| async { StatusCode::OK }))
        .route("/media/{id}", get(media))
        .layer(CompressionLayer::new())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind((ip, HTTP_PORT)).await?;
    println!("HTTP on http://{ip}:{HTTP_PORT}");
    axum::serve(listener, app)
        .await
        .context("Failed to start axum http server")
}

/// Find the LAN IP by "connecting" a UDP socket without sending data.
fn local_ip() -> anyhow::Result<Ipv4Addr> {
    let socket = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.connect("9.9.9.9:80")?;
    let address = socket.local_addr()?;
    match address.ip() {
        std::net::IpAddr::V4(ipv4_addr) => Ok(ipv4_addr),
        std::net::IpAddr::V6(_) => {
            bail!("Not an IPv4 address");
        }
    }
}
