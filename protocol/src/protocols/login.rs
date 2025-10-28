crate::define_protocol! {
    ServerBoundLoginPackets,
    [
        (Hello, crate::packets::login::PacketHello, 0x00),
        (Key, crate::packets::login::PacketKey, 0x01),
        (CustomQueryAnswer, crate::packets::login::PacketCustomQueryAnswer, 0x02),
        (LoginAcknowledged, crate::packets::login::PacketLoginAcknowledged, 0x03),
        (CookieResponse, crate::packets::common::PacketCookieResponse, 0x04)
    ]
}

crate::define_protocol! {
    ClientBoundLoginPackets,
    [
        (LoginDisconnect, crate::packets::login::PacketLoginDisconnect, 0x00),
        (Hello, crate::packets::login::PacketHello, 0x01),
        (LoginFinished, crate::packets::login::PacketLoginFinished, 0x02),
        (LoginCompression, crate::packets::login::PacketLoginCompression, 0x03),
        (CustomQuery, crate::packets::login::PacketCustomQuery, 0x04),
        (CookieRequest, crate::packets::common::PacketCookieRequest, 0x05)
    ]
}
