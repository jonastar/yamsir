crate::define_protocol! {
    ServerBoundStatusPackets,
    [
        (StatusRequest, crate::packets::status::PacketStatusRequest, 0x00),
        (PingRequest, crate::packets::common::PacketPingRequest, 0x01)
    ]
}

crate::define_protocol! {
    ClientBoundStatusPackets,
    [
        (StatusResponse, crate::packets::status::PacketStatusResponse, 0x00),
        (PongResponse, crate::packets::common::PacketPongResponse, 0x01)
    ]
}
