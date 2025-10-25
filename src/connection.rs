use std::io::Cursor;

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tracing::{Instrument, error, info};

use crate::{
    networkdata::{NetworkData, VarInt},
    packet_inspector::{PacketInspectorEvent, PacketInspectorEventData, PacketInspectorPacket},
    packets::{
        AnyPacket, HandshakePacket,
        status::{
            self, StatusJson,
            client_bound::{PingResponse, StatusClientBoundPackets, StatusResponse},
            server_bound::StatusServerBoundPackets,
        },
    },
};

pub async fn handle_connection(
    id: u32,
    connection: TcpStream,
    packets_debug_tx: tokio::sync::mpsc::Sender<PacketInspectorEvent>,
) {
    // read the handshake packet to determine the next state
    let span = tracing::info_span!(
        "conn",
        id = id,
        addr = %connection
            .peer_addr()
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "unknown".to_string())
    );

    let mut connection = Connection::new(id, connection, packets_debug_tx);
    async {
        if let Err(err) = connection.run().await {
            error!("Error handling connection: {:?}", err);
        }

        connection
            .send_packet_inspector_event(PacketInspectorEventData::Disconnected(id))
            .await;

        info!("Connection closed");
    }
    .instrument(span)
    .await
}

struct Connection {
    id: u32,
    stream: TcpStream,
    packets_debug_tx: tokio::sync::mpsc::Sender<PacketInspectorEvent>,
}

impl Connection {
    pub fn new(
        id: u32,
        stream: TcpStream,
        packets_debug_tx: tokio::sync::mpsc::Sender<PacketInspectorEvent>,
    ) -> Self {
        Self {
            id,
            stream,
            packets_debug_tx,
        }
    }

    pub async fn run(&mut self) -> Result<(), anyhow::Error> {
        self.send_packet_inspector_event(PacketInspectorEventData::Connected(self.id))
            .await;

        let handshake: HandshakePacket = self.read_packet().await?;

        info!(
            "Received handshake: protocol_version={}, server_address={}, server_port={}, \
             next_state={}",
            handshake.protocol_version.0,
            handshake.server_address.0,
            handshake.server_port,
            handshake.next_state.0
        );

        match handshake.next_state.0 {
            1 => {
                // Status
                self.handle_status_state().await?;
            }
            2 => {
                // Login
                info!("Client switched to Login state");
            }
            other => {
                return Err(anyhow::anyhow!(
                    "Unknown next state in handshake: {}",
                    other
                ));
            }
        }

        Ok(())
    }

    async fn handle_status_state(&mut self) -> Result<(), anyhow::Error> {
        loop {
            let status_packet: StatusServerBoundPackets = self.read_packet().await?;

            info!(
                "Received status packet with ID: {}",
                status_packet.get_packet_id()
            );

            match status_packet {
                StatusServerBoundPackets::StatusRequest(_) => {
                    info!("Received status request");
                    let status_json = StatusJson {
                        description: "Sample".to_string(),
                        enforces_secure_chat: false,
                        favicon: "".to_string(),
                        players: status::StatusPlayers {
                            max: 100,
                            online: 5,
                            sample: vec![],
                        },
                        version: status::StatusVersion {
                            name: "1.21.10".to_string(),
                            protocol: 773,
                        },
                    };

                    let packet = StatusClientBoundPackets::StatusResponse(StatusResponse {
                        json_response: serde_json::to_string(&status_json)?,
                    });

                    self.send_packet(AnyPacket::StatusClientBound(packet))
                        .await?;
                }
                StatusServerBoundPackets::PingRequest(ping_request) => {
                    info!("Received ping request: {:?}", ping_request);

                    self.send_packet(AnyPacket::StatusClientBound(
                        StatusClientBoundPackets::PingResponse(PingResponse {
                            payload: ping_request.payload,
                        }),
                    ))
                    .await?;
                }
            }
        }

        Ok(())
    }

    async fn send_packet(&mut self, packet: AnyPacket) -> Result<(), anyhow::Error> {
        let mut buf = Vec::new();
        packet.write_to_buffer(&mut buf)?;
        // Add the length prefix
        let len = buf.len() as i32;
        VarInt(len).write_to_buffer(&mut buf)?;
        // rotate the length to the beginning
        let to_rotate = buf.len() - (len as usize);
        buf.rotate_right(to_rotate);

        self.stream.write_all(&buf).await?;

        // Send to packet inspector
        let inspector_packet = PacketInspectorPacket {
            packet_id: packet.get_packet_id(), // TODO: actual packet ID
            state: packet.get_state().to_string(),
            is_clientbound: true,
            data: packet.clone(),
            wire_data: buf,
            name: packet.get_name().to_string(),
        };

        self.send_packet_inspector_event(PacketInspectorEventData::Packet(inspector_packet))
            .await;

        Ok(())
    }

    async fn read_packet<T: NetworkData + Into<AnyPacket> + Clone>(
        &mut self,
    ) -> Result<T, anyhow::Error> {
        let (length, _) = read_varint(&mut self.stream).await?;
        if length > 10_000_000 {
            // Limit to max 10MB packets
            return Err(anyhow::anyhow!("Packet length too large: {}", length));
        }

        let mut buffer = vec![0u8; length as usize];
        self.stream.read_exact(&mut buffer).await?;

        let mut cursor = Cursor::new(buffer);
        let packet = T::read_from_buffer(&mut cursor)?;

        let any_packet: AnyPacket = packet.clone().into();

        // send to packet inspector
        let inspector_packet = PacketInspectorPacket {
            packet_id: any_packet.get_packet_id(),
            state: any_packet.get_state().to_string(),
            is_clientbound: false,
            data: packet.clone().into(),
            wire_data: cursor.into_inner(),
            name: any_packet.get_name().to_string(),
        };

        self.send_packet_inspector_event(PacketInspectorEventData::Packet(inspector_packet))
            .await;

        Ok(packet)
    }

    async fn send_packet_inspector_event(&self, event: PacketInspectorEventData) {
        self.packets_debug_tx
            .send(PacketInspectorEvent {
                unix_millis: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as u64,
                connection_id: self.id,
                event_data: event,
            })
            .await
            .unwrap();
    }
}

async fn read_varint<R: tokio::io::AsyncReadExt + Unpin>(
    reader: &mut R,
) -> Result<(i32, u16), anyhow::Error> {
    let mut num_read = 0;
    let mut result = 0;
    loop {
        let mut read_byte = [0u8; 1];

        reader.read_exact(&mut read_byte).await?;
        let value = (read_byte[0] & 0b01111111) as i32;
        result |= value << (7 * num_read);

        num_read += 1;
        if num_read > 5 {
            return Err(anyhow::anyhow!("VarInt is too big"));
        }

        if (read_byte[0] & 0b10000000) == 0 {
            break;
        }
    }

    Ok((result, num_read))
}
