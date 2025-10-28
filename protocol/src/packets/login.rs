use crate::{
    networkdata::{
        Identifier, PrefixedArray, PrefixedString, UUID, VarInt, define_network_object,
        define_network_unit_type,
    },
    packets::common::GameProfile,
};

define_network_object!(PacketLoginDisconnect, {
    json_text: PrefixedString, // Text component json actually, but string is valid
});

define_network_object!(PacketHello, {
    server_id: PrefixedString<20>,
    public_key: PrefixedArray<u8>,
    verify_token: PrefixedArray<u8>,
    should_authenticate: bool,
});

define_network_object!(PacketLoginFinished, {
    game_profile: GameProfile,
});

define_network_object!(PacketLoginCompression, {
    threshold: VarInt,
});

define_network_object!(PacketCustomQuery, {
     message_id: VarInt,
    channel: Identifier,
});

define_network_object!(ServerboundHelloPacket, {
    name: PrefixedString<16>,
    uuid: UUID,
});

define_network_object!(PacketKey, {
    shared_secret: PrefixedArray<u8>,
    verify_token: PrefixedArray<u8>,
});

define_network_object!(PacketCustomQueryAnswer, {
    id: VarInt,
    accepted: bool,
    // There's more data
});

define_network_unit_type!(PacketLoginAcknowledged);
