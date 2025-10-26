use clap::Parser;
use tokio::net::TcpListener;
use tracing::info;

use crate::connection::handle_connection;

mod connection;
mod networkdata;
mod packet_inspector;
mod packets;

#[derive(Debug, clap::Parser)]
#[clap(
    name = "jones",
    version = "0.0.1",
    author = "Jonastar",
    about = "A minecraft server implementation in Rust"
)]
struct Config {
    /// Port to listen on
    #[clap(short, long, default_value = "25565")]
    port: u16,
}

fn main() {
    tracing_subscriber::fmt::init();

    let config = Config::parse();

    info!("Starting jones server...");
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(listen_for_connections(&config));
}

async fn listen_for_connections(config: &Config) {
    info!("Beginning to listen on port {}", config.port);

    let packets_debug_tx = packet_inspector::PacketInspectorServer::new_run();

    let listener = TcpListener::bind(format!("127.0.0.1:{}", config.port))
        .await
        .unwrap();

    let mut i = 0u32;
    loop {
        let (socket, _) = listener.accept().await.unwrap();
        tokio::spawn(handle_connection(i, socket, packets_debug_tx.clone()));
        i += 1;
    }
}
