crate::define_protocol! {
    ServerBoundConfigurationPackets,
    [
        (ClientInformation, crate::packets::common::PacketClientInformation, 0x00),
        (CookieResponse, crate::packets::common::PacketCookieResponse, 0x01),
        (CustomPayload, crate::packets::common::PacketCustomPayload, 0x02),
        (FinishConfiguration, crate::packets::configuration::PacketFinishConfiguration, 0x03),
        (KeepAlive, crate::packets::common::PacketKeepAlive, 0x04),
        (Pong, crate::packets::common::PacketPong, 0x05),
        (ResourcePack, crate::packets::common::PacketResourcePack, 0x06),
        (SelectKnownPacks, crate::packets::configuration::PacketSelectKnownPacks, 0x07),
        (CustomClickAction, crate::packets::common::PacketCustomClickAction, 0x08),
        (AcceptCodeOfConduct, crate::packets::configuration::PacketAcceptCodeOfConduct, 0x09)
    ]
}

crate::define_protocol! {
    ClientBoundConfigurationPackets,
    [
        (CookieRequest, crate::packets::common::PacketCookieRequest, 0x00),
        (CustomPayload, crate::packets::common::PacketCustomPayload, 0x01),
        (Disconnect, crate::packets::common::PacketDisconnect, 0x02),
        (FinishConfiguration, crate::packets::configuration::PacketFinishConfiguration, 0x03),
        (KeepAlive, crate::packets::common::PacketKeepAlive, 0x04),
        (Ping, crate::packets::common::PacketPing, 0x05),
        (ResetChat, crate::packets::configuration::PacketResetChat, 0x06),
        (RegistryData, crate::packets::configuration::PacketRegistryData, 0x07),
        (ResourcePackPop, crate::packets::common::PacketResourcePackPop, 0x08),
        (ResourcePackPush, crate::packets::common::PacketResourcePackPush, 0x09),
        (StoreCookie, crate::packets::common::PacketStoreCookie, 0x0A),
        (Transfer, crate::packets::common::PacketTransfer, 0x0B),
        (UpdateEnabledFeatures, crate::packets::configuration::PacketUpdateEnabledFeatures, 0x0C),
        (UpdateTags, crate::packets::common::PacketUpdateTags, 0x0D),
        (SelectKnownPacks, crate::packets::configuration::PacketSelectKnownPacks, 0x0E),
        (CustomReportDetails, crate::packets::common::PacketCustomReportDetails, 0x0F),
        (ServerLinks, crate::packets::common::PacketServerLinks, 0x10),
        (ClearDialog, crate::packets::common::PacketClearDialog, 0x11),
        (ShowDialog, crate::packets::common::PacketShowDialog, 0x12),
        (CodeOfConduct, crate::packets::configuration::PacketCodeOfConduct, 0x13)
    ]
}
