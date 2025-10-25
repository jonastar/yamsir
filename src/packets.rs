use std::{
    fmt::Display,
    io::{Read, Write},
};

use serde::{Deserialize, Serialize};

use crate::networkdata::{LimitedString, NetworkData, VarInt};

macro_rules! define_packets {
    ($name:ident, $connection_state:expr, [$(($variant:ident, $id:expr, { $($field:ident: $type:ty),* $(,)? }) ),*])  => {
        // ignore unused import warning
        #[allow(unused_imports)]
        use crate::networkdata::*;

        #[derive(Debug, Clone, ::serde::Serialize, ::serde::Deserialize)]
        pub enum $name {
            $( $variant($variant), )*
        }

        impl $name {

            pub fn from_buffer<R: ::std::io::Read>(packet_id: $crate::networkdata::VarInt, buffer: &mut R) -> anyhow::Result<Self> {
                use $crate::networkdata::NetworkData;

                match packet_id.0 {
                    $($id => {
                        let data = $variant::read_from_buffer(buffer)?;
                        Ok($name::$variant(data))
                    },)*
                    _ => Err(anyhow::anyhow!("Unknown packet ID: {}", packet_id.0)),
                }
            }

            pub fn get_packet_id(&self) -> i32 {
                match self {
                    $( $name::$variant(_) => $id, )*
                }
            }

            pub fn name(&self) -> &'static str {
                match self {
                    $( $name::$variant(_) => stringify!($variant), )*
                }
            }
        }

        impl $crate::networkdata::NetworkData for $name {
            fn read_from_buffer<R: ::std::io::Read>(buffer: &mut R) -> anyhow::Result<Self> {
                let packet_id = $crate::networkdata::VarInt::read_from_buffer(buffer)?;
                Self::from_buffer(packet_id, buffer)
            }

            fn write_to_buffer<W: ::std::io::Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
                let packet_id = self.get_packet_id();
                VarInt(packet_id).write_to_buffer(buffer)?;
                match self {
                    $( $name::$variant(data) => {
                        data.write_to_buffer(buffer)
                    }, )*
                }
            }
        }

        // Define the structs for each packet
        $(
            define_packets!(@type_def $variant, $id, { $($field: $type),* } );
        )*
    };

    (@type_def $variant:ident, $id:expr, { $($field:ident: $type:ty),+ $(,)? })  => {
        #[derive(Debug, Clone, ::serde::Serialize, ::serde::Deserialize)]
        pub struct $variant {
            $( pub $field: $type, )*
        }

        impl $crate::networkdata::NetworkData for $variant {
            fn read_from_buffer<R: ::std::io::Read>(buffer: &mut R) -> anyhow::Result<Self> {
                Ok($variant {
                    $( $field: <$type as $crate::networkdata::NetworkData>::read_from_buffer(buffer)?, )*
                })
            }

            fn write_to_buffer<W: ::std::io::Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
                $( self.$field.write_to_buffer(buffer)?; )*
                Ok(())
            }
        }
    };

    (@type_def $variant:ident, $id:expr, { })  => {
        #[derive(Debug, Clone, Copy, ::serde::Serialize, ::serde::Deserialize)]
        pub struct $variant;

        impl $crate::networkdata::NetworkData for $variant {
            fn read_from_buffer<R: ::std::io::Read>(_buffer: &mut R) -> anyhow::Result<Self> {
                Ok($variant)
            }

            fn write_to_buffer<W: ::std::io::Write>(&self, _buffer: &mut W) -> anyhow::Result<()> {
                Ok(())
            }
        }
    };
}

struct Description1 {
    text: String,
}
struct Sample1 {
    id: String,
    name: String,
}

pub mod status {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize)]
    pub struct StatusJson {
        pub description: String, // Text component json actually, but string is valid
        #[serde(rename = "enforcesSecureChat")]
        pub enforces_secure_chat: bool,
        pub favicon: String,
        pub players: StatusPlayers,
        pub version: StatusVersion,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct StatusVersion {
        pub name: String,
        pub protocol: i64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct StatusPlayers {
        pub max: i64,
        pub online: i64,
        pub sample: Vec<StatusPlayersSample>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct StatusPlayersSample {
        pub id: String, // UUID as string
        pub name: String,
    }

    pub mod client_bound {
        define_packets!(StatusClientBoundPackets, ConnectionState::Status, [
            (StatusResponse, 0x00, { json_response: String }),
            (PingResponse, 0x01, { payload: i64 })
        ]);
    }

    pub mod server_bound {
        define_packets!(StatusServerBoundPackets, ConnectionState::Status, [
            (StatusRequest, 0x00, { }),
            (PingRequest, 0x01, { payload: i64 })
        ]);
    }
}

pub mod login {

    pub mod client_bound {
        define_packets!(
            LoginClientBoundPackets, ConnectionState::Login,
            [
                (DisconnectLogin, 0x00, { reason: String }),
                (EncryptionRequest, 0x01, {
                    server_id: LimitedString<20>,
                    public_key: Vec<u8>,
                    verify_token: Vec<u8>,
                    should_authenticate: bool
                }),
                (LoginSuccess, 0x02, {
                    profile: GameProfile
                }),
                (SetCompression, 0x03, { threshold: VarInt }),
                (PluginRequest, 0x04, {
                    message_id: VarInt,
                    channel: Identifier,
                    // This is not length prefixed, so TODO for now
                    // could just parse as the rest of the buffer?
                    // data: LimitedVec<u8, 1048576>
                }),
                (CookieRequest, 0x05, {
                    key: Identifier,
                })
            ]
        );
    }

    pub mod server_bound {
        define_packets!(
            LoginServerBoundPackets, ConnectionState::Login,
            [
                (LoginStart, 0x00, {
                    name: LimitedString<16>,
                    player_uuid: UUID
                }),
                (EncryptionResponse, 0x01, {
                    shared_secret: Vec<u8>,
                    verify_token: Vec<u8>
                }),
                (PluginResponse, 0x02, {
                    message_id: VarInt,
                    accepted: bool,
                    // This is not length prefixed, so TODO for now
                    // could just parse as the rest of the buffer?
                    // data: LimitedVec<u8, 1048576>
                }),
                (LoginAcknowledged, 0x03, { }),
                (CookieResponse, 0x04, {
                    key: Identifier,
                    value: Option<LimitedVec<u8, 5120>>,
                })
            ]
        );
    }
}

pub mod configuration {

    pub mod server_bound {
        define_packets!(
                ConfigurationServerBoundPackets, ConnectionState::Configuration,
                [
                    (ClientInformation, 0x00, {}),
                    (CookieResponse, 0x01, {}),
                    (PluginMessage, 0x02, { }),
                    (AckFinishConfiguration, 0x03, {}),
                    (KeepAlive, 0x04, { keep_alive_id: i64 }),
                    (Pong, 0x05, { payload: i64 }),
                    (ResourcePackResponse, 0x06, {  }), // TODO
                    (KnownPacks, 0x07, {  }), // TODO
                    (CustomClickAction, 0x08, {  }) // TODO
                ]
        );
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum AnyPacket {
    Handshake(HandshakePacket),
    StatusClientBound(status::client_bound::StatusClientBoundPackets),
    StatusServerBound(status::server_bound::StatusServerBoundPackets),
    LoginClientBound(login::client_bound::LoginClientBoundPackets),
    LoginServerBound(login::server_bound::LoginServerBoundPackets),
    ConfigurationServerBound(configuration::server_bound::ConfigurationServerBoundPackets),
}

impl AnyPacket {
    pub fn get_packet_id(&self) -> i32 {
        match self {
            AnyPacket::Handshake(_) => 0x00,
            AnyPacket::StatusClientBound(pkt) => pkt.get_packet_id(),
            AnyPacket::StatusServerBound(pkt) => pkt.get_packet_id(),
            AnyPacket::LoginClientBound(pkt) => pkt.get_packet_id(),
            AnyPacket::LoginServerBound(pkt) => pkt.get_packet_id(),
            AnyPacket::ConfigurationServerBound(pkt) => pkt.get_packet_id(),
        }
    }

    pub fn is_client_bound(&self) -> bool {
        match self {
            AnyPacket::StatusClientBound(_) => true,
            AnyPacket::LoginClientBound(_) => true,
            _ => false,
        }
    }

    pub fn get_state(&self) -> ConnectionState {
        match self {
            AnyPacket::Handshake(_) => ConnectionState::Handshaking,
            AnyPacket::StatusClientBound(_) => ConnectionState::Status,
            AnyPacket::StatusServerBound(_) => ConnectionState::Status,
            AnyPacket::LoginClientBound(_) => ConnectionState::Login,
            AnyPacket::LoginServerBound(_) => ConnectionState::Login,
            AnyPacket::ConfigurationServerBound(_) => ConnectionState::Configuration,
        }
    }

    pub fn get_name(&self) -> &'static str {
        match self {
            AnyPacket::Handshake(_) => "Handshake",
            AnyPacket::StatusClientBound(pkt) => pkt.name(),
            AnyPacket::StatusServerBound(pkt) => pkt.name(),
            AnyPacket::LoginClientBound(pkt) => pkt.name(),
            AnyPacket::LoginServerBound(pkt) => pkt.name(),
            AnyPacket::ConfigurationServerBound(pkt) => pkt.name(),
        }
    }

    pub fn write_to_buffer<W: ::std::io::Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        match self {
            AnyPacket::Handshake(pkt) => pkt.write_to_buffer(buffer),
            AnyPacket::StatusClientBound(pkt) => pkt.write_to_buffer(buffer),
            AnyPacket::StatusServerBound(pkt) => pkt.write_to_buffer(buffer),
            AnyPacket::LoginClientBound(pkt) => pkt.write_to_buffer(buffer),
            AnyPacket::LoginServerBound(pkt) => pkt.write_to_buffer(buffer),
            AnyPacket::ConfigurationServerBound(pkt) => pkt.write_to_buffer(buffer),
        }
    }
}

impl From<HandshakePacket> for AnyPacket {
    fn from(pkt: HandshakePacket) -> Self {
        AnyPacket::Handshake(pkt)
    }
}

impl From<status::client_bound::StatusClientBoundPackets> for AnyPacket {
    fn from(pkt: status::client_bound::StatusClientBoundPackets) -> Self {
        AnyPacket::StatusClientBound(pkt)
    }
}
impl From<status::server_bound::StatusServerBoundPackets> for AnyPacket {
    fn from(pkt: status::server_bound::StatusServerBoundPackets) -> Self {
        AnyPacket::StatusServerBound(pkt)
    }
}
impl From<login::client_bound::LoginClientBoundPackets> for AnyPacket {
    fn from(pkt: login::client_bound::LoginClientBoundPackets) -> Self {
        AnyPacket::LoginClientBound(pkt)
    }
}

impl From<login::server_bound::LoginServerBoundPackets> for AnyPacket {
    fn from(pkt: login::server_bound::LoginServerBoundPackets) -> Self {
        AnyPacket::LoginServerBound(pkt)
    }
}

pub enum ConnectionState {
    Handshaking,
    Status,
    Login,
    Configuration,
    Play,
}

impl Display for ConnectionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectionState::Handshaking => write!(f, "Handshaking"),
            ConnectionState::Status => write!(f, "Status"),
            ConnectionState::Login => write!(f, "Login"),
            ConnectionState::Configuration => write!(f, "Configuration"),
            ConnectionState::Play => write!(f, "Play"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandshakePacket {
    pub protocol_version: VarInt,
    pub server_address: LimitedString<255>,
    pub server_port: u16,
    pub next_state: VarInt,
}

impl NetworkData for HandshakePacket {
    fn read_from_buffer<R: Read>(buffer: &mut R) -> anyhow::Result<Self> {
        VarInt::read_from_buffer(buffer)?; // Packet ID 0x00
        Ok(HandshakePacket {
            protocol_version: NetworkData::read_from_buffer(buffer)?,
            server_address: NetworkData::read_from_buffer(buffer)?,
            server_port: NetworkData::read_from_buffer(buffer)?,
            next_state: NetworkData::read_from_buffer(buffer)?,
        })
    }

    fn write_to_buffer<W: Write>(&self, buffer: &mut W) -> anyhow::Result<()> {
        self.protocol_version.write_to_buffer(buffer)?;
        self.server_address.write_to_buffer(buffer)?;
        self.server_port.write_to_buffer(buffer)?;
        self.next_state.write_to_buffer(buffer)?;
        Ok(())
    }
}
