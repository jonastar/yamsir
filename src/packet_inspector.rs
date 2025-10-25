use futures_util::SinkExt;
use serde::Serialize;
use tokio::sync::mpsc::{Receiver, Sender};
use tracing::info;

use crate::packets::AnyPacket;

// Simple WebSocket server to inspect packets
// Connect over websockets and it will stream all packets in JSON format for easy inspection
pub struct PacketInspectorServer {
    pub hashmap: std::collections::HashMap<u32, Vec<PacketInspectorEvent>>,
    incoming: Receiver<PacketInspectorEvent>,
    ws_streams: Vec<tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>>,
}

impl PacketInspectorServer {
    pub fn new_run() -> Sender<PacketInspectorEvent> {
        let (tx, rx) = tokio::sync::mpsc::channel(100);
        let mut server = PacketInspectorServer {
            hashmap: std::collections::HashMap::new(),
            incoming: rx,
            ws_streams: Vec::new(),
        };

        tokio::spawn(async move {
            server.run_inspector().await;
        });

        tx
    }

    pub async fn run_inspector(&mut self) {
        info!("Starting Packet Inspector Server on ws://127.0.0.1:8080");

        let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
            .await
            .unwrap();

        loop {
            tokio::select! {
                Some(packet) = self.incoming.recv() => {
                    self.handle_packet(packet).await;
                }
                Ok((socket, _)) = listener.accept() => {
                    self.accept_ws_connections(socket).await;
                }
            }
        }
    }

    async fn handle_packet(&mut self, packet: PacketInspectorEvent) {
        let entry = self
            .hashmap
            .entry(packet.connection_id)
            .or_insert_with(Vec::new);
        entry.push(packet.clone());

        let json_packet = serde_json::to_string(&packet).unwrap();

        // broadcast it to all clients
        for ws_stream in &mut self.ws_streams {
            if let Err(e) = ws_stream
                .send(tokio_tungstenite::tungstenite::Message::text(
                    json_packet.clone(),
                ))
                .await
            {
                eprintln!("Error sending message to WebSocket client: {}", e);
            }
        }
    }

    async fn accept_ws_connections(&mut self, socket: tokio::net::TcpStream) {
        let mut ws_stream = tokio_tungstenite::accept_async(socket).await.unwrap();

        // Send all events that have already happened
        for events in self.hashmap.values() {
            for event in events {
                let json_packet = serde_json::to_string(event).unwrap();
                if let Err(e) = ws_stream
                    .send(tokio_tungstenite::tungstenite::Message::text(
                        json_packet.clone(),
                    ))
                    .await
                {
                    eprintln!("Error sending message to WebSocket client: {}", e);
                    ws_stream.close(None).await.unwrap();
                    return;
                }
            }
        }

        self.ws_streams.push(ws_stream);
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct PacketInspectorEvent {
    pub unix_millis: u64,
    pub connection_id: u32,
    pub event_data: PacketInspectorEventData,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "type", content = "data")]
pub enum PacketInspectorEventData {
    Connected(u32),
    Packet(PacketInspectorPacket),
    Disconnected(u32),
}

#[derive(Debug, Clone, Serialize)]
pub struct PacketInspectorPacket {
    pub name: String,
    pub packet_id: i32,
    pub state: String,
    pub is_clientbound: bool,
    pub data: AnyPacket,
    pub wire_data: Vec<u8>,
}
