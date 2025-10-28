use crate::networkdata::{
    BlockPosition, Either, Identifier, PrefixedArray, PrefixedOption, PrefixedString,
    TextComponent, UUID, VarInt, define_network_object, define_network_unit_type,
};

define_network_unit_type!(ClientboundCustomPayloadPacket);

define_network_object!(PacketDisconnect, {
    text_component: TextComponent,
});

define_network_object!(PacketKeepAlive, {
    id: i64,
});

define_network_object!(PacketResourcePackPop,{
    id: PrefixedOption<UUID>,
});

define_network_object!(PacketResourcePackPush, {
    id: UUID,
    url: PrefixedString<32767>,
    hash: PrefixedString<40>,
    forced: bool,
    prompt_message: PrefixedOption<PrefixedString>, // Json text component
});

define_network_unit_type!(PacketStoreCookie);
define_network_unit_type!(PacketTransfer);
define_network_unit_type!(PacketUpdateTags);
define_network_unit_type!(PacketCustomReportDetails);
define_network_unit_type!(PacketServerLinks);
define_network_unit_type!(PacketClearDialog);
define_network_unit_type!(PacketShowDialog);
define_network_unit_type!(PacketClientInformation);
define_network_unit_type!(PacketServerboundCustomPayload);
define_network_unit_type!(PacketServerboundKeepAlive);

define_network_object!(PacketResourcePack, {
    id: UUID,
    action: VarInt,
});

define_network_object!(PacketCustomClickAction, {
    id: Identifier,
    // NBT TODO
});

define_network_object!(GameProfile, {
    id: UUID,
    name: PrefixedString<16>,
    properties: PrefixedArray<GameProfileProperty, 16>,
});

define_network_object!(GameProfileProperty, {
    name: PrefixedString<64>,
    value: PrefixedString<32767>,
    signature: PrefixedOption<PrefixedString<256>>,
});

define_network_object!(Tags, {
    registry: Identifier,
    entries: PrefixedArray<Tag>,
});

define_network_object!(Tag, {
    name: Identifier,
    values: PrefixedArray<VarInt>,
});

define_network_object!(KnownPack, {
    namespace: PrefixedString<32767>,
    id: PrefixedString<32767>,
    version: PrefixedString<32767>,
});

define_network_object!(CustomReportDetail, {
    title: PrefixedString<128>,
    description: PrefixedString<4096>,
});

define_network_object!(ServerLink, {
    label: Either<VarInt, TextComponent>,
    description: PrefixedString<4096>,
});

define_network_object!(DeathLocationInfo, {
    death_dimension_name: Identifier,
    death_location: BlockPosition,
});

define_network_unit_type!(PacketCookieRequest);
define_network_unit_type!(PacketCookieResponse);
define_network_unit_type!(PacketCustomPayload);

// Yes you're seeing this right, 2 different types of ping/pongs!
// one with i64 payloads, one with i32 ids
// The minecraft developers are truly special people
define_network_object!(PacketPingRequest, {
    payload: i64,
});

define_network_object!(PacketPongResponse, {
    payload: i64,
});

define_network_object!(PacketPing, {
    id: i32,
});

define_network_object!(PacketPong, {
    id: i32,
});
