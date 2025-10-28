use crate::{
    networkdata::{
        Identifier, PrefixedArray, PrefixedString, define_network_object, define_network_unit_type,
    },
    packets::common::KnownPack,
};

define_network_unit_type!(PacketFinishConfiguration);

define_network_unit_type!(PacketResetChat);

define_network_unit_type!(PacketRegistryData); // TODO!

define_network_object!(PacketUpdateEnabledFeatures,{
    features: PrefixedArray<Identifier>,
});

define_network_object!(PacketSelectKnownPacks, {
    known_packs: PrefixedArray<KnownPack>,
});

define_network_object!(PacketCodeOfConduct, {
    code_of_conduct: PrefixedString,
});

define_network_unit_type!(PacketAcceptCodeOfConduct);
