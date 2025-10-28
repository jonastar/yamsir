use std::{path::Path, rc::Rc};

use serde::Serialize;

use crate::{
    java_parsers::JavaPath,
    protocol_mapping::{Mapping, extract_packet_mappings},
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
        "generate_protocol_enums" => {
            generate_protocol_enums(&server_path);
        }
        "generate_packet_mappings_json" => {
            generate_packet_definitions(&server_path);
        }
        "generate_packets" => {
            generate_packet_definitions(&server_path);
        }
        _ => {
            eprintln!("Unknown action command: {}", action_command);
        }
    }
}

fn protocol_paths() -> Vec<JavaPath> {
    vec![
        JavaPath("net.minecraft.network.protocol.status.StatusProtocols".to_string()),
        JavaPath("net.minecraft.network.protocol.game.GameProtocols".to_string()),
        JavaPath("net.minecraft.network.protocol.login.LoginProtocols".to_string()),
        JavaPath("net.minecraft.network.protocol.handshake.HandshakeProtocols".to_string()),
        JavaPath("net.minecraft.network.protocol.configuration.ConfigurationProtocols".to_string()),
    ]
}

fn generate_protocol_enums(server_path: &str) {
    let helper = Rc::new(helper::Helper::new(server_path.to_string()));

    /*
      define_packets!(
                PlayClientBoundPackets,
                ConnectionState::Play,
                [
                    (BundleDelimiter, 0x00, {}),

    */

    let mappings = generate_packet_mappings(server_path);
    for collection in &mappings {
        let mut client_bound = Vec::new();
        let mut server_bound = Vec::new();

        for mapping in &collection.mappings {
            match mapping.direction {
                protocol_mapping::PacketDirection::Clientbound => {
                    client_bound.push(mapping);
                }
                protocol_mapping::PacketDirection::Serverbound => {
                    server_bound.push(mapping);
                }
            }
        }

        let client_bound_output = if client_bound.is_empty() {
            String::new()
        } else {
            generate_enum_protocol(collection.name.clone(), client_bound, true)
        };

        let server_bound_output =
            generate_enum_protocol(collection.name.clone(), server_bound, false);

        let full_output = format!("{}\n\n{}", client_bound_output, server_bound_output);

        let stripped_name = collection.name.replace("Protocols", "");

        let output_path_str = format!(
            "../../protocol/src/protocols/{}.rs",
            stripped_name.to_lowercase()
        );
        std::fs::write(&output_path_str, full_output).expect("Failed to write enum to file");
        println!("Wrote protocol enum to {}", output_path_str);
    }

    // write mod.rs
    let mut mod_rs_output = String::new();
    for collection in &mappings {
        let stripped_name = collection.name.replace("Protocols", "");
        mod_rs_output.push_str(&format!("pub mod {};\n", stripped_name.to_lowercase()));
    }

    let mod_rs_path = Path::new("../../protocol/src/protocols/mod.rs");
    std::fs::write(mod_rs_path, mod_rs_output).expect("Failed to write mod.rs file");
    println!("Wrote mod.rs to {}", mod_rs_path.display());
}

fn generate_enum_protocol(name: String, mappings: Vec<&Mapping>, is_client_bound: bool) -> String {
    //   define_packets!(
    //             PlayClientBoundPackets,
    //             [
    //                 (BundleDelimiter, 0x00),

    let name = if is_client_bound {
        format!("ClientBound{}", name)
    } else {
        format!("ServerBound{}", name)
    };

    let mut buf = String::new();
    buf.push_str(&format!("crate::define_protocol! {{\n    {},\n    [", name));
    for (i, mapping) in mappings.iter().enumerate() {
        let module = mapping
            .category
            .strip_suffix("PacketTypes")
            .unwrap()
            .to_lowercase();

        println!("Mapping: id: {:02X}: {:?}", mapping.index, mapping);
        let class_name = mapping.class_name.clone();
        let class_name = class_name.replace(".", "");
        buf.push_str(&format!(
            "\n        ({}, crate::packets::{}::{}, 0x{:02x})",
            class_name, module, class_name, mapping.index
        ));

        if i != mappings.len() - 1 {
            buf.push_str(",");
        }
    }
    buf.push_str("\n    ]\n}");
    buf
}

fn generate_packet_mappings_json(server_path: &str) {
    let helper = Rc::new(helper::Helper::new(server_path.to_string()));

    let protocol_paths = protocol_paths();

    let mut mappings = generate_packet_mappings(server_path);

    // write types to a file
    let output_path = Path::new("packet_types.json");
    let json = serde_json::to_string_pretty(&mappings).expect("Failed to serialize types to JSON");
    std::fs::write(output_path, json).expect("Failed to write types to file");
    println!("Wrote packet types to {}", output_path.display());
}

#[derive(Debug, Serialize)]
struct MappingCollection {
    name: String,
    mappings: Vec<Mapping>,
}

fn generate_packet_mappings(server_path: &str) -> Vec<MappingCollection> {
    let helper = Rc::new(helper::Helper::new(server_path.to_string()));

    let protocol_paths = protocol_paths();

    let mut collections: Vec<MappingCollection> = Vec::new();
    for path in protocol_paths {
        println!("Processing: {}", path);

        let context = helper.get_class(&path);

        let mappings = extract_packet_mappings(&context);

        collections.push(MappingCollection {
            name: path.class_name().to_owned(),
            mappings,
        });
    }

    collections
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
