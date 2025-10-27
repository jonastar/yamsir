use std::{path::Path, rc::Rc};

use serde::Serialize;

use crate::{
    java_parsers::JavaPath, protocol_mapping::extract_packet_mappings,
    type_extraction::extract_types,
};

mod helper;
mod java_parsers;
mod protocol_mapping;
mod type_extraction;

fn main() {
    //  Take in path to decompiled mc server and action command
    let server_path = std::env::args().nth(1).expect("No server path provided");
    let action_command = std::env::args().nth(2).expect("No action command provided");

    match action_command.as_str() {
        "generate_packets" => {
            generate_packet_definitions(&server_path);
        }
        _ => {
            eprintln!("Unknown action command: {}", action_command);
        }
    }
}

fn generate_packet_definitions(server_path: &str) {
    let helper = Rc::new(helper::Helper::new(server_path.to_string()));

    let protocol_paths = vec![
        JavaPath("net.minecraft.network.protocol.status.StatusProtocols".to_string()),
        JavaPath("net.minecraft.network.protocol.game.GameProtocols".to_string()),
        JavaPath("net.minecraft.network.protocol.login.LoginProtocols".to_string()),
        JavaPath("net.minecraft.network.protocol.handshake.HandshakeProtocols".to_string()),
    ];

    let mut types: Vec<NetworkType> = Vec::new();
    for path in protocol_paths {
        println!("Processing: {}", path);

        let context = helper.get_class(&path);

        let mappings = extract_packet_mappings(&context);
        let output = extract_types(helper.clone(), mappings);
        types.extend(output);
    }

    // write types to a file
    let output_path = Path::new("packet_types.json");
    let json = serde_json::to_string_pretty(&types).expect("Failed to serialize types to JSON");
    std::fs::write(output_path, json).expect("Failed to write types to file");
    println!("Wrote packet types to {}", output_path.display());
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkType {
    name: String,
    data: TypeData,
    optional: bool,
    optional_comment: Option<String>,
}

impl NetworkType {
    pub fn new(name: impl Into<String>, data: TypeData) -> Self {
        NetworkType {
            name: name.into(),
            data,
            optional: false,
            optional_comment: None,
        }
    }

    pub fn with_optional(mut self, optional: bool, comment: Option<String>) -> Self {
        self.optional = optional;
        self.optional_comment = comment;
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub enum TypeData {
    Unit,
    Composite(Vec<NetworkType>),
    PrefixedArray(Box<NetworkType>),
    Custom(String),
    VarInt,
    Boolean,
    PrefixedString,
    VarLong,
    PrefixOptional(Box<NetworkType>),
    Float,
    Double,
    Byte,
    I64,
    I32,
    I16,
    UUID,
    BlockHitResult,
    RegistryReference, // Varint
    LpVec3,
}

fn has_custom_override(java_path: &str) -> bool {
    match java_path {
        "net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket" => true,
        "net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket" => true,
        // "net.minecraft.network.protocol.game.ServerboundMovePlayerPacket.Pos" => true,
        // "net.minecraft.network.protocol.game.ServerboundMovePlayerPacket.Rot" => true,
        // "net.minecraft.network.protocol.game.ServerboundMovePlayerPacket.PosRot" => true,
        // "net.minecraft.network.protocol.game.ServerboundMovePlayerPacket.StatusOnly" => true,
        // "net.minecraft.network.protocol.game.ClientboundMoveEntityPacket.Pos" => true,
        // "net.minecraft.network.protocol.game.ClientboundMoveEntityPacket.PosRot" => true,
        // "net.minecraft.network.protocol.game.ClientboundMoveEntityPacket.Rot" => true,
        "net.minecraft.network.protocol.game.ClientboundBundlePacket" => true,
        _ => false,
    }
}
