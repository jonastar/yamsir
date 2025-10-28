crate::define_protocol! {
    ServerBoundHandshakePackets,
    [
        (Intention, crate::packets::handshake::PacketIntention, 0x00)
    ]
}
