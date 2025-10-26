use std::{any, io::Cursor};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tracing::{Instrument, error, info};

use crate::{
    networkdata::{
        GameProfile, Identifier, KnownPack, NetworkData, PrefixedArray, PrefixedOption,
        PrefixedString, UUID, VarInt,
    },
    packet_inspector::{PacketInspectorEvent, PacketInspectorEventData, PacketInspectorPacket},
    packets::{
        AnyPacket, HandshakePacket,
        configuration::{
            self, client_bound::ConfigurationClientBoundPackets,
            server_bound::ConfigurationServerBoundPackets,
        },
        login::{self, client_bound::LoginSuccess, server_bound::LoginServerBoundPackets},
        play::{
            client_bound::{Login, PlayClientBoundPackets},
            server_bound::PlayServerBoundPackets,
        },
        status::{
            self, StatusJson,
            client_bound::{PingResponse, StatusClientBoundPackets, StatusResponse},
            server_bound::StatusServerBoundPackets,
        },
    },
};

macro_rules! expect_packet {
    ($self:ident, $p:path) => {
        match $self.read_packet().await? {
            $p(packet) => packet,

            other => {
                return Err(anyhow::anyhow!(
                    "Expected {} packet, got {:?}",
                    stringify!($p),
                    other
                ));
            }
        }
    };
}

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
            .send_packet_inspector_event(PacketInspectorEventData::ChangeState(
                "Disconnected".to_string(),
            ))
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
        self.send_packet_inspector_event(PacketInspectorEventData::ChangeState(
            "Handshaking".to_string(),
        ))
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
                self.send_packet_inspector_event(PacketInspectorEventData::ChangeState(
                    "Status".to_string(),
                ))
                .await;
                self.handle_status_state().await?;
            }
            2 => {
                // Login
                self.send_packet_inspector_event(PacketInspectorEventData::ChangeState(
                    "Login".to_string(),
                ))
                .await;
                self.login().await?;

                self.send_packet_inspector_event(PacketInspectorEventData::ChangeState(
                    "Configure".to_string(),
                ))
                .await;
                self.configure().await?;

                self.send_packet_inspector_event(PacketInspectorEventData::ChangeState(
                    "Play".to_string(),
                ))
                .await;
                self.play().await?;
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
                        json_response: PrefixedString(serde_json::to_string(&status_json)?),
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

    async fn login(&mut self) -> Result<(), anyhow::Error> {
        let login_start = expect_packet!(self, LoginServerBoundPackets::LoginStart);

        self.send_packet(AnyPacket::LoginClientBound(
            login::client_bound::LoginClientBoundPackets::LoginSuccess(LoginSuccess {
                profile: GameProfile {
                    id: UUID(0x00),
                    name: login_start.name.clone(),
                    properties: PrefixedArray(vec![]),
                },
            }),
        ))
        .await?;

        expect_packet!(self, LoginServerBoundPackets::LoginAcknowledged);

        Ok(())
    }

    async fn configure(&mut self) -> Result<(), anyhow::Error> {
        let known_pack = KnownPack {
            namespace: PrefixedString("minecraft".to_string()),
            id: PrefixedString("core".to_string()),
            version: PrefixedString("1.21.10".to_string()),
        };

        self.send_packet(AnyPacket::ConfigurationClientBound(
            configuration::client_bound::ConfigurationClientBoundPackets::KnownPacks(
                configuration::client_bound::KnownPacks {
                    packs: PrefixedArray(vec![known_pack]),
                },
            ),
        ))
        .await?;

        loop {
            match self
                .read_packet::<ConfigurationServerBoundPackets>()
                .await?
            {
                ConfigurationServerBoundPackets::ClientInformation(client_information) => {
                    info!(
                        "Received client information: locale={}, view_distance={}, \
                         chat_mode={:?}, chat_colors={}, displayed_skin_parts={:08b}, \
                         main_hand={:?}",
                        client_information.locale.0,
                        client_information.view_distance,
                        client_information.chat_mode,
                        client_information.chat_colors,
                        client_information.displayed_skin_parts,
                        client_information.main_hand,
                    );
                }
                ConfigurationServerBoundPackets::CookieResponse(_) => todo!(),
                ConfigurationServerBoundPackets::PluginMessage(_) => {
                    // ignore
                }
                ConfigurationServerBoundPackets::AckFinishConfiguration(_) => {
                    info!("Received ack finish configuration");

                    break;
                }
                ConfigurationServerBoundPackets::KeepAlive(_) => todo!(),
                ConfigurationServerBoundPackets::Pong(_) => todo!(),
                ConfigurationServerBoundPackets::ResourcePackResponse(_) => {
                    todo!()
                }
                ConfigurationServerBoundPackets::KnownPacks(known_packs) => {
                    info!(
                        "Received known packs from client: {:?}",
                        known_packs.packs.0
                    );

                    if known_packs.packs.0.iter().any(|pack| pack.id.0 == "core") {
                        info!("Client has core pack, finishing configuration");

                        self.send_packet(ConfigurationClientBoundPackets::FinishConfiguration(
                            configuration::client_bound::FinishConfiguration,
                        ))
                        .await?;
                    } else {
                        error!("Client does not have core pack, disconnecting");
                        return Err(anyhow::anyhow!("Client does not have required core pack"));
                    }

                    // Finish the configuration?
                }
                ConfigurationServerBoundPackets::CustomClickAction(custom_click_action) => todo!(),
            }
        }

        Ok(())
    }

    async fn play(&mut self) -> Result<(), anyhow::Error> {
        self.send_packet(PlayClientBoundPackets::Login(Login {
            entity_id: 1,
            is_hardcore: false,
            dimension_names: PrefixedArray(vec![Identifier::from_string("overworld")]),
            max_players: VarInt(8008),
            view_distance: VarInt(100),
            simulation_distance: VarInt(100),
            reduced_debug_info: false,
            enable_respawn_screen: true,
            is_limited_crafting: false,
            dimension_type: Identifier::from_string("minecraft:overworld"),
            dimension_name: Identifier::from_string("overworld"),
            hashed_seed: 8005,
            game_mode: 0,
            previous_game_mode: -1,
            is_debug: false,
            is_flat: false,
            death_location_info: PrefixedOption(None),
            portal_cooldown: VarInt(0),
            sea_level: VarInt(64),
            enforces_secure_chat: false,
        }))
        .await?;

        loop {
            match self.read_packet::<PlayServerBoundPackets>().await? {
                event => {
                    info!("Received play packet: {:?}", event);
                }
            }
        }

        Ok(())
    }

    async fn send_packet(&mut self, packet: impl Into<AnyPacket>) -> Result<(), anyhow::Error> {
        let mut buf = Vec::new();
        let packet: AnyPacket = packet.into();
        packet.write_to_buffer(&mut buf)?;

        // Add the length prefix
        let len = buf.len() as i32;
        VarInt(len).write_to_buffer(&mut buf)?;

        // rotate the length to the beginning of the buffer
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
