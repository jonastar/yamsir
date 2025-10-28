use crate::networkdata::{PrefixedString, VarInt, define_network_object};

define_network_object!(PacketIntention, {
    protocol_version: VarInt,
    server_address: PrefixedString<255>,
    server_port: u16,
    next_state: VarInt,
});
