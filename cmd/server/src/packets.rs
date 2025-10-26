use std::{
    fmt::Display,
    io::{Read, Write},
};

use serde::{Deserialize, Serialize};

use crate::networkdata::{NetworkData, PrefixedString, VarInt};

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
            (StatusResponse, 0x00, { json_response: PrefixedString }),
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
                (DisconnectLogin, 0x00, { reason: PrefixedString }), // Json text component
                (EncryptionRequest, 0x01, {
                    server_id: PrefixedString<20>,
                    public_key: PrefixedArray<u8>,
                    verify_token: PrefixedArray<u8>,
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
                    name: PrefixedString<16>,
                    player_uuid: UUID
                }),
                (EncryptionResponse, 0x01, {
                    shared_secret: PrefixedArray<u8>,
                    verify_token: PrefixedArray<u8>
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
                    value: PrefixedOption<PrefixedArray<u8, 5120>>,
                })
            ]
        );
    }
}

pub mod configuration {

    pub mod client_bound {
        define_packets!(
            ConfigurationClientBoundPackets,
            ConnectionState::Configuration,
            [
                (CookieRequest, 0x00, { key: Identifier }),
                (PluginMessage, 0x01, {
                    channel: Identifier,
                    // This is not length prefixed, so TODO for now
                    // data: LimitedVec<u8, 1048576>
                }),
                (Disconnect, 0x02, { reason: PrefixedString }), // Json text component
                (FinishConfiguration, 0x03, { }),
                (KeepAlive, 0x04, { keep_alive_id: i64 }),
                (Ping, 0x05, { payload: i32 }),
                (ResetChat, 0x06, {  }),
                (RegistryData, 0x07, {  }), // TODO
                (RemoveResourcePack, 0x08, { id: UUID }),
                (AddResourcePack, 0x09, {
                    id: UUID,
                    url: PrefixedString<32767>,
                    hash: PrefixedString<40>,
                    forced: bool,
                    prompt_message: PrefixedOption<PrefixedString>, // Json text component
                }),
                (StoreCookie, 0x0A, {
                    key: Identifier,
                    value: PrefixedArray<u8, 5120>,
                }),
                (Transfer, 0x0B, {
                    host: PrefixedString<32767>,
                    port: VarInt,
                }),
                (FeatureFlags, 0x0C, {
                    feature_flags: PrefixedArray<Identifier>,
                }),
                (UpdateTags, 0x0D, {
                    tags: PrefixedArray<Tags>,
                 }),
                 (KnownPacks, 0x0E, {
                    packs: PrefixedArray<KnownPack>,
                 }),
                 (CustomReportDetails, 0x0F, {
                    details: PrefixedArray<CustomReportDetail>,
                 }),
                 (ServerLinks, 0x10, {
                    links: PrefixedArray<ServerLink>,
                 }),
                 (ClearDialog, 0x11, {  }),
                 (ShowDialog, 0x12, {
                    // dialog: NBT<Dialog>, // TODO
                 })
            ]
        );
    }

    pub mod server_bound {
        define_packets!(
                ConfigurationServerBoundPackets, ConnectionState::Configuration,
                [
                    (ClientInformation, 0x00, {
                        locale: PrefixedString<16>,
                        view_distance: u8,
                        chat_mode: VarInt, //  0: enabled, 1: commands only, 2: hidden
                        chat_colors: bool,
                        displayed_skin_parts: u8,
                        main_hand: VarInt, // 0: left, 1: right
                        enable_text_filtering: bool,
                        allow_server_listings: bool,
                        particle_status: VarInt // 0: all, 1: decreased, 2: minimal
                    }),
                    (CookieResponse, 0x01, {
                        key: Identifier,
                        value: PrefixedOption<PrefixedArray<u8, 5120>>,
                    }),
                    (PluginMessage, 0x02, {
                        channel: Identifier,
                        // This is not length prefixed, so TODO for now
                        // data: LimitedVec<u8, 1048576>
                     }),
                    (AckFinishConfiguration, 0x03, {}),
                    (KeepAlive, 0x04, { keep_alive_id: i64 }),
                    (Pong, 0x05, { payload: i32 }),
                    (ResourcePackResponse, 0x06, {
                        uuid: UUID,
                        result: VarInt // 0: downloaded, 1: declined, 2: failed, 3: accepted, 4: downloaded, 5: invalid url, 6: failed to reload, 7: discarded
                     }),
                    (KnownPacks, 0x07, {
                        packs: PrefixedArray<KnownPack>,
                    }),
                    (CustomClickAction, 0x08, {
                        action_id: VarInt,
                        // data: Any NBT,
                     })
                ]
        );
    }
}

pub mod play {
    pub mod client_bound {
        define_packets!(
            PlayClientBoundPackets,
            ConnectionState::Play,
            [
                (BundleDelimiter, 0x00, {}),
                (AddEntity, 0x01, {}),
                (Animate, 0x02, {}),
                (AwardStats, 0x03, {}),
                (BlockChangedAck, 0x04, {}),
                (BlockDestruction, 0x05, {}),
                (BlockEntityData, 0x06, {}),
                (BlockEvent, 0x07, {}),
                (BlockUpdate, 0x08, {}),
                (BossEvent, 0x09, {}),
                (ChangeDifficulty, 0x0A, {}),
                (ChunkBatchFinished, 0x0B, {}),
                (ChunkBatchStart, 0x0C, {}),
                (ChunksBiomes, 0x0D, {}),
                (ClearTitles, 0x0E, {}),
                (CommandSuggestions, 0x0F, {}),
                (Commands, 0x10, {}),
                (ContainerClose, 0x11, {}),
                (ContainerSetContent, 0x12, {}),
                (ContainerSetData, 0x13, {}),
                (ContainerSetSlot, 0x14, {}),
                (CookieRequest, 0x15, {}),
                (Cooldown, 0x16, {}),
                (CustomChatCompletions, 0x17, {}),
                (CustomPayload, 0x18, {}),
                (DamageEvent, 0x19, {}),
                (DebugSample, 0x1A, {}),
                (DeleteChat, 0x1B, {}),
                (Disconnect, 0x1C, {}),
                (DisguisedChat, 0x1D, {}),
                (EntityEvent, 0x1E, {}),
                (EntityPositionSync, 0x1F, {}),
                (Explode, 0x20, {}),
                (ForgetLevelChunk, 0x21, {}),
                (GameEvent, 0x22, {}),
                (HorseScreenOpen, 0x23, {}),
                (HurtAnimation, 0x24, {}),
                (InitializeBorder, 0x25, {}),
                (KeepAlive, 0x26, {}),
                (LevelChunkWithLight, 0x27, {}),
                (LevelEvent, 0x28, {}),
                (LevelParticles, 0x29, {}),
                (LightUpdate, 0x2A, {}),
                (Login, 0x30, {
                    entity_id: i32,
                    is_hardcore: bool,
                    dimension_names: PrefixedArray<Identifier>,
                    max_players: VarInt,
                    view_distance: VarInt,
                    simulation_distance: VarInt,
                    reduced_debug_info: bool,
                    enable_respawn_screen: bool,
                    is_limited_crafting: bool,
                    dimension_type: Identifier,
                    dimension_name: Identifier,
                    hashed_seed: i64,
                    game_mode: u8, // 0: survival, 1: creative, 2: adventure, 3: spectator
                    previous_game_mode: i8, // -1: none, 0: survival, 1: creative, 2: adventure, 3: spectator
                    is_debug: bool,
                    is_flat: bool,
                    death_location_info: PrefixedOption<DeathLocationInfo>,
                    portal_cooldown: VarInt,
                    sea_level: VarInt,
                    enforces_secure_chat: bool,
                }),
                (MapItemData, 0x2C, {}),
                (MerchantOffers, 0x2D, {}),
                (MoveEntityPos, 0x2E, {}),
                (MoveEntityPosRot, 0x2F, {}),
                (MoveMinecartAlongTrack, 0x30, {}),
                (MoveEntityRot, 0x31, {}),
                (MoveVehicle, 0x32, {}),
                (OpenBook, 0x33, {}),
                (OpenScreen, 0x34, {}),
                (OpenSignEditor, 0x35, {}),
                (Ping, 0x36, {}),
                (PongResponse, 0x37, {}),
                (PlaceGhostRecipe, 0x38, {}),
                (PlayerAbilities, 0x39, {}),
                (PlayerChat, 0x3A, {}),
                (PlayerCombatEnd, 0x3B, {}),
                (PlayerCombatEnter, 0x3C, {}),
                (PlayerCombatKill, 0x3D, {}),
                (PlayerInfoRemove, 0x3E, {}),
                (PlayerInfoUpdate, 0x3F, {}),
                (PlayerLookAt, 0x40, {}),
                (PlayerPosition, 0x41, {}),
                (PlayerRotation, 0x42, {}),
                (RecipeBookAdd, 0x43, {}),
                (RecipeBookRemove, 0x44, {}),
                (RecipeBookSettings, 0x45, {}),
                (RemoveEntities, 0x46, {}),
                (RemoveMobEffect, 0x47, {}),
                (ResetScore, 0x48, {}),
                (ResourcePackPop, 0x49, {}),
                (ResourcePackPush, 0x4A, {}),
                (Respawn, 0x4B, {}),
                (RotateHead, 0x4C, {}),
                (SectionBlocksUpdate, 0x4D, {}),
                (SelectAdvancementsTab, 0x4E, {}),
                (ServerData, 0x4F, {}),
                (SetActionBarText, 0x50, {}),
                (SetBorderCenter, 0x51, {}),
                (SetBorderLerpSize, 0x52, {}),
                (SetBorderSize, 0x53, {}),
                (SetBorderWarningDelay, 0x54, {}),
                (SetBorderWarningDistance, 0x55, {}),
                (SetCamera, 0x56, {}),
                (SetChunkCacheCenter, 0x57, {}),
                (SetChunkCacheRadius, 0x58, {}),
                (SetCursorItem, 0x59, {}),
                (SetDefaultSpawnPosition, 0x5A, {}),
                (SetDisplayObjective, 0x5B, {}),
                (SetEntityData, 0x5C, {}),
                (SetEntityLink, 0x5D, {}),
                (SetEntityMotion, 0x5E, {}),
                (SetEquipment, 0x5F, {}),
                (SetExperience, 0x60, {}),
                (SetHealth, 0x61, {}),
                (SetHeldSlot, 0x62, {}),
                (SetObjective, 0x63, {}),
                (SetPassengers, 0x64, {}),
                (SetPlayerInventory, 0x65, {}),
                (SetPlayerTeam, 0x66, {}),
                (SetScore, 0x67, {}),
                (SetSimulationDistance, 0x68, {}),
                (SetSubtitleText, 0x69, {}),
                (SetTime, 0x6A, {}),
                (SetTitleText, 0x6B, {}),
                (SetTitlesAnimation, 0x6C, {}),
                (SoundEntity, 0x6D, {}),
                (Sound, 0x6E, {}),
                (StartConfiguration, 0x6F, {}),
                (StopSound, 0x70, {}),
                (StoreCookie, 0x71, {}),
                (SystemChat, 0x72, {}),
                (TabList, 0x73, {}),
                (TagQuery, 0x74, {}),
                (TakeItemEntity, 0x75, {}),
                (TeleportEntity, 0x76, {}),
                (TestInstanceBlockStatus, 0x77, {}),
                (TickingState, 0x78, {}),
                (TickingStep, 0x79, {}),
                (Transfer, 0x7A, {}),
                (UpdateAdvancements, 0x7B, {}),
                (UpdateAttributes, 0x7C, {}),
                (UpdateMobEffect, 0x7D, {}),
                (UpdateRecipes, 0x7E, {}),
                (UpdateTags, 0x7F, {}),
                (ProjectilePower, 0x80, {}),
                (CustomReportDetails, 0x81, {}),
                (ServerLinks, 0x82, {}),
                (Waypoint, 0x83, {}),
                (ClearDialog, 0x84, {}),
                (ShowDialog, 0x85, {})
            ]
        );
    }

    pub mod server_bound {
        define_packets!(
            PlayServerBoundPackets,
            ConnectionState::Play,
            [
                (AcceptTeleportation, 0x00, {}),       // TODO
                (BlockEntityTagQuery, 0x01, {}),       // TODO
                (BundleItemSelected, 0x02, {}),        // TODO
                (ChangeDifficulty, 0x03, {}),          // TODO
                (ChangeGameMode, 0x04, {}),            // TODO
                (ChatAck, 0x05, {}),                   // TODO
                (ChatCommand, 0x06, {}),               // TODO
                (ChatCommandSigned, 0x07, {}),         // TODO
                (Chat, 0x08, {}),                      // TODO
                (ChatSessionUpdate, 0x09, {}),         // TODO
                (ChunkBatchReceived, 0x0A, {}),        // TODO
                (ClientCommand, 0x0B, {}),             // TODO
                (ClientTickEnd, 0x0C, {}),             // TODO
                (ClientInformation, 0x0D, {}),         // TODO
                (CommandSuggestion, 0x0E, {}),         // TODO
                (ConfigurationAcknowledged, 0x0F, {}), // TODO
                (ContainerButtonClick, 0x10, {}),      // TODO
                (ContainerClick, 0x11, {}),            // TODO
                (ContainerClose, 0x12, {}),            // TODO
                (ContainerSlotStateChanged, 0x13, {}), // TODO
                (CookieResponse, 0x14, {}),            // TODO
                (CustomPayload, 0x15, {}),             // TODO
                (DebugSampleSubscription, 0x16, {}),   // TODO
                (EditBook, 0x17, {}),                  // TODO
                (EntityTagQuery, 0x18, {}),            // TODO
                (Interact, 0x19, {}),                  // TODO
                (JigsawGenerate, 0x1A, {}),            // TODO
                (KeepAlive, 0x1B, {}),                 // TODO
                (LockDifficulty, 0x1C, {}),            // TODO
                (MovePlayerPos, 0x1D, {}),             // TODO
                (MovePlayerPosRot, 0x1E, {}),          // TODO
                (MovePlayerRot, 0x1F, {}),             // TODO
                (MovePlayerStatusOnly, 0x20, {}),      // TODO
                (MoveVehicle, 0x21, {}),               // TODO
                (PaddleBoat, 0x22, {}),                // TODO
                (PickItemFromBlock, 0x23, {}),         // TODO
                (PickItemFromEntity, 0x24, {}),        // TODO
                (PingRequest, 0x25, {}),               // TODO
                (PlaceRecipe, 0x26, {}),               // TODO
                (PlayerAbilities, 0x27, {}),           // TODO
                (PlayerAction, 0x28, {}),              // TODO
                (PlayerCommand, 0x29, {}),             // TODO
                (PlayerInput, 0x2A, {}),               // TODO
                (PlayerLoaded, 0x2B, {}),              // TODO
                (Pong, 0x2C, {}),                      // TODO
                (RecipeBookChangeSettings, 0x2D, {}),  // TODO
                (RecipeBookSeenRecipe, 0x2E, {}),      // TODO
                (RenameItem, 0x2F, {}),                // TODO
                (ResourcePack, 0x30, {}),              // TODO
                (SeenAdvancements, 0x31, {}),          // TODO
                (SelectTrade, 0x32, {}),               // TODO
                (SetBeacon, 0x33, {}),                 // TODO
                (SetCarriedItem, 0x34, {}),            // TODO
                (SetCommandBlock, 0x35, {}),           // TODO
                (SetCommandMinecart, 0x36, {}),        // TODO
                (SetCreativeModeSlot, 0x37, {}),       // TODO
                (SetJigsawBlock, 0x38, {}),            // TODO
                (SetStructureBlock, 0x39, {}),         // TODO
                (SetTestBlock, 0x3A, {}),              // TODO
                (SignUpdate, 0x3B, {}),                // TODO
                (Swing, 0x3C, {}),                     // TODO
                (TeleportToEntity, 0x3D, {}),          // TODO
                (TestInstanceBlockAction, 0x3E, {}),   // TODO
                (UseItemOn, 0x3F, {}),                 // TODO
                (UseItem, 0x40, {}),                   // TODO
                (CustomClickAction, 0x41, {})          // TODO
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
    ConfigurationClientBound(configuration::client_bound::ConfigurationClientBoundPackets),
    PlayClientBound(play::client_bound::PlayClientBoundPackets),
    PlayServerBound(play::server_bound::PlayServerBoundPackets),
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
            AnyPacket::ConfigurationClientBound(pkt) => pkt.get_packet_id(),
            AnyPacket::PlayClientBound(pkt) => pkt.get_packet_id(),
            AnyPacket::PlayServerBound(pkt) => pkt.get_packet_id(),
        }
    }

    pub fn is_client_bound(&self) -> bool {
        match self {
            AnyPacket::StatusClientBound(_) => true,
            AnyPacket::LoginClientBound(_) => true,
            AnyPacket::ConfigurationClientBound(_) => true,
            AnyPacket::PlayClientBound(_) => true,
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
            AnyPacket::ConfigurationClientBound(_) => ConnectionState::Configuration,
            AnyPacket::PlayClientBound(_) => ConnectionState::Play,
            AnyPacket::PlayServerBound(_) => ConnectionState::Play,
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
            AnyPacket::ConfigurationClientBound(pkt) => pkt.name(),
            AnyPacket::PlayClientBound(pkt) => pkt.name(),
            AnyPacket::PlayServerBound(pkt) => pkt.name(),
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
            AnyPacket::ConfigurationClientBound(pkt) => pkt.write_to_buffer(buffer),
            AnyPacket::PlayClientBound(pkt) => pkt.write_to_buffer(buffer),
            AnyPacket::PlayServerBound(pkt) => pkt.write_to_buffer(buffer),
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

impl From<configuration::server_bound::ConfigurationServerBoundPackets> for AnyPacket {
    fn from(pkt: configuration::server_bound::ConfigurationServerBoundPackets) -> Self {
        AnyPacket::ConfigurationServerBound(pkt)
    }
}

impl From<configuration::client_bound::ConfigurationClientBoundPackets> for AnyPacket {
    fn from(pkt: configuration::client_bound::ConfigurationClientBoundPackets) -> Self {
        AnyPacket::ConfigurationClientBound(pkt)
    }
}

impl From<play::client_bound::PlayClientBoundPackets> for AnyPacket {
    fn from(pkt: play::client_bound::PlayClientBoundPackets) -> Self {
        AnyPacket::PlayClientBound(pkt)
    }
}

impl From<play::server_bound::PlayServerBoundPackets> for AnyPacket {
    fn from(pkt: play::server_bound::PlayServerBoundPackets) -> Self {
        AnyPacket::PlayServerBound(pkt)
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
    pub server_address: PrefixedString<255>,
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
