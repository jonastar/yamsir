use core::panic;
use std::{collections::HashMap, ops::ControlFlow, path::Path};

use serde::Serialize;

use crate::{
    helper::ImportLookup,
    java_parsers::{
        Call, extract_arguments, extract_assignment_call, extract_block_content, extract_call,
        extract_parens_content, extract_statements,
    },
};

mod helper;
mod java_parsers;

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
    let helper = helper::Helper::new(server_path.to_string());

    let protocol_path = helper.get_file_path("net/minecraft/network/protocol");

    let protocol_files = vec![
        format!("{}/status/StatusProtocols.java", protocol_path),
        format!("{}/game/GameProtocols.java", protocol_path),
        format!("{}/login/LoginProtocols.java", protocol_path),
        format!("{}/handshake/HandshakeProtocols.java", protocol_path),
    ];
    let mut types = Vec::new();
    for file in protocol_files {
        println!("Processing file: {}", file);

        let mappings = extract_packet_mappings(&file);

        for mapping in mappings {
            if has_custom_override(&mapping.class_path) {
                println!(
                    "Skipping custom override packet type: {}",
                    mapping.class_path
                );
                continue;
            }

            let (parent_class, sub_class) =
                split_sub_class_path(&mapping.class_path).unwrap_or_default();

            let path = if parent_class.is_empty() {
                helper.get_java_file_path(&mapping.class_path)
            } else {
                helper.get_java_file_path(parent_class)
            };

            println!(
                "Reading type from packet_id: 0x{:02X}, java: {}, file: {}",
                mapping.index, mapping.class_path, path
            );
            let type_def = read_type_from_file(&path, &mapping.class_name, &sub_class);
            types.push(type_def);
        }
    }

    // write types to a file
    let output_path = Path::new("packet_types.json");
    let json = serde_json::to_string_pretty(&types).expect("Failed to serialize types to JSON");
    std::fs::write(output_path, json).expect("Failed to write types to file");
    println!("Wrote packet types to {}", output_path.display());
}

#[derive(Debug, Clone)]
enum Direction {
    Clientbound,
    Serverbound,
}

#[derive(Debug, Clone)]
struct Mapping {
    index: i32,
    direction: Direction,
    proto_name: String,
    category: String,
    class_name: String,
    class_path: String,
}

fn extract_packet_mappings(file: &str) -> Vec<Mapping> {
    let content = std::fs::read_to_string(file).expect("Failed to read protocol file");
    let mut mappings = Vec::new();

    let mut clientbound_index = 0;
    let mut serverbound_index = 0;

    let imports = ImportLookup::from_str(&content);

    for line in content.lines() {
        let Some((packet_type, packet_class)) = extract_packet_line(line) else {
            continue;
        };

        let type_split = packet_type.split('.').collect::<Vec<&str>>();
        if type_split.len() != 2 {
            panic!("Unexpected packet type format: {}", packet_type);
        }

        let protocol_name = type_split[1];
        let mapping = if let Some(rest) = protocol_name.strip_prefix("CLIENTBOUND_") {
            clientbound_index += 1;
            Mapping {
                index: clientbound_index - 1,
                direction: Direction::Clientbound,
                proto_name: rest.to_string(),
                category: type_split[0].to_string(),
                class_path: imports.to_absolute_path(&packet_class),
                class_name: packet_class,
            }
        } else if let Some(rest) = protocol_name.strip_prefix("SERVERBOUND_") {
            serverbound_index += 1;
            Mapping {
                index: serverbound_index - 1,
                direction: Direction::Serverbound,
                proto_name: rest.to_string(),
                category: type_split[0].to_string(),
                class_path: imports.to_absolute_path(&packet_class),
                class_name: packet_class,
            }
        } else if protocol_name == "CLIENT_INTENTION" {
            serverbound_index += 1;
            Mapping {
                index: serverbound_index - 1,
                direction: Direction::Serverbound,
                proto_name: protocol_name.to_string(),
                category: type_split[0].to_string(),
                class_path: imports.to_absolute_path(&packet_class),
                class_name: packet_class,
            }
        } else {
            panic!(
                "Unexpected protocol name: {}, line: {}",
                protocol_name, line
            );
        };

        println!("Mapping: id: {:02X}: {}", mapping.index, mapping.class_name);
        mappings.push(mapping);
    }

    mappings
}

fn extract_packet_line(input: &str) -> Option<(String, String)> {
    let split = input.split(".addPacket").collect::<Vec<&str>>();
    if split.len() > 1 {
        let args = extract_arguments(split[1]);
        if args.len() < 2 {
            panic!(
                "Unexpected number of arguments in addPacket: {}, input: {}",
                args.len(),
                input
            );
        }

        let class_name = args[1].strip_suffix(".STREAM_CODEC").unwrap_or_else(|| {
            // Try GAMEPLAY_STREAM_CODEC
            let Some(class_name) = args[1].strip_suffix(".GAMEPLAY_STREAM_CODEC") else {
                panic!("No stream codec {}", input);
            };

            class_name
        });

        return Some((args[0].clone(), class_name.to_owned()));
    }

    let split = input.split(".withBundlePacket").collect::<Vec<&str>>();
    if split.len() > 1 {
        let args = extract_arguments(split[1]);
        if args.len() != 3 {
            panic!(
                "Unexpected number of arguments in withBundlePacket: {}, input: {}",
                args.len(),
                input
            );
        }

        let class_name = args[1]
            .strip_suffix("::new")
            .unwrap_or(&args[1])
            .to_string();

        return Some((args[0].clone(), class_name));
    }

    None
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

fn read_type_from_file(path: &str, class_name: &str, sub_class_name: &str) -> NetworkType {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            panic!("Failed to read type file {}: {}", path, e);
        }
    };

    let mut content_view = content.as_str();

    if !sub_class_name.is_empty() {
        // Seek to sub class
        let class_boundary = find_next_class_boundary(content_view, sub_class_name);
        if let Some(pos) = class_boundary {
            content_view = &content_view[pos..];
        } else {
            panic!(
                "Failed to find sub class {} in file {}",
                sub_class_name, path
            );
        }
    } else {
        // only look at the first class definition in the file
        let class_boundary = find_next_class_boundary(content_view, "");
        if let Some(pos) = class_boundary {
            content_view = &content_view[pos..];
        } else {
            panic!("Failed to find class in file {}", path);
        }
    }

    // Find the next class
    let next_class_boundary = find_next_class_boundary(&content_view[10..], "");
    if let Some(pos) = next_class_boundary {
        content_view = &content_view[..pos + 10];
    }

    let Some(stream_codec_loc) = content_view.find(" STREAM_CODEC =") else {
        panic!("No STREAM_CODEC found in file: {}", path);
    };

    let inner_view = &content_view[stream_codec_loc..].trim_start();

    let assignment_call = extract_assignment_call(inner_view);

    if assignment_call.right.caller_components.len() < 2 {
        panic!(
            "Unexpected STREAM_CODEC assignment call format: {:?}",
            assignment_call
        );
    }

    if assignment_call.right.caller_components == ["StreamCodec", "unit"] {
        println!("STREAM_CODEC.unit found of {}", path);
        // No fields
        return NetworkType::new(class_name, TypeData::Unit);
    } else if assignment_call.right.caller_components == ["Packet", "codec"] {
        let split = assignment_call.right.arguments[0]
            .split("::")
            .collect::<Vec<&str>>();
        if split.len() != 2 {
            panic!(
                "Unexpected Packet.codec caller format: {:?}",
                assignment_call.right.arguments
            );
        }

        return NetworkType::new(
            class_name,
            TypeData::Composite(collect_fields_from_method(inner_view, split[1])),
        );
    }

    // if inner_view.starts_with("StreamCodec.unit") {
    //     println!("STREAM_CODEC.unit");
    // } else if inner_view.starts_with("Packet.codec(") {
    //     println!("Packet.codec in file");
    //     // TODO
    // } else if inner_view.starts_with("StreamCodec.composite") {
    //     println!("StreamCodec.composite in file");
    //     // TODO
    // } else {
    //     let next_punctuation = inner_view.find(|c: char| c == '.').unwrap();
    //     if next_punctuation > 10 {
    //         println!(
    //             "Next punctuation at {}, inner_view: {}",
    //             next_punctuation, inner_view
    //         );
    //     }
    //     let parens = inner_view.find("(").unwrap();

    //     let variable = &inner_view[..next_punctuation];
    //     let operation = &inner_view[next_punctuation + 1..parens].trim();

    //     println!("Found variable: {}, operation: {}", variable, operation);
    // }

    // TODO
    return NetworkType::new(path, TypeData::Unit);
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

const CLASS_ACCESSORS: [&str; 3] = ["public ", "private ", "protected "];
const CLASS_MODIFIERS: [&str; 4] = ["", "static ", "final ", "abstract "];
const CLASS_TYPES: [&str; 2] = ["class", "record"];

// Really hacky way of only checking a single class per file, ignoring sub classes and such
fn find_next_class_boundary(input: &str, name: &str) -> Option<usize> {
    let name_search_str = if name.is_empty() {
        "".to_string()
    } else {
        format!(" {}", name)
    };

    let mut closest = None;
    for accessor in &CLASS_ACCESSORS {
        for modifier in &CLASS_MODIFIERS {
            for class_type in &CLASS_TYPES {
                let search_str =
                    format!("{}{}{}{}", accessor, modifier, class_type, name_search_str);

                if let Some(pos) = input.find(&search_str) {
                    if closest.is_none() || pos < closest.unwrap() {
                        closest = Some(pos);
                    }
                }
            }
        }
    }

    closest
}

fn split_sub_class_path(java_path: &str) -> Option<(&str, &str)> {
    let mut split = java_path.rsplit('.');
    let sub_class = split.next()?;
    let parent_class = split.next()?;

    if !parent_class.chars().next().unwrap().is_uppercase() {
        // Not a class, probably a package, so this is not a sub class!
        // really hacky i know, but simple
        return None;
    }

    // We want to return the full path to the parent, and just the child class name
    let parent_class = &java_path[..java_path.len() - sub_class.len() - 1];

    println!("Found sub class: {}.{}", parent_class, sub_class);
    Some((parent_class, sub_class))
}

fn collect_fields_from_method(view: &str, method: &str) -> Vec<NetworkType> {
    let Some(start) = view.find(&format!("void {}(", method)) else {
        println!("unable to find method {}", method);
        return Vec::new();
    };

    let (block, _, _) = extract_block_content(&view[start..]);

    println!("Extracted method block for {}: {}", method, block);

    let fields = extract_types_from_block(block);

    fields
}

fn extract_types_from_block(block: &str) -> Vec<NetworkType> {
    let newline = block.find("\n").unwrap();

    let statements = extract_statements(&block[newline..]);
    let mut fields = Vec::new();
    for statement in statements {
        match statement {
            java_parsers::Statement::Call(call) => extract_types_from_call(&mut fields, call),
            java_parsers::Statement::Assignment(_) => {}
            java_parsers::Statement::Control(c) => {
                if c.contains("write") || c.contains("encode") {
                    let block = extract_block_content(&c).0;
                    let mut inner_fields = extract_types_from_block(&block);
                    for mut field in inner_fields.drain(..) {
                        field.optional = true;
                        field.optional_comment = Some(extract_parens_content(&c).0.to_owned());
                        fields.push(field);
                    }
                }
            }
            java_parsers::Statement::Other(_) => {}
        }
    }
    fields
}

fn extract_types_from_call(fields: &mut Vec<NetworkType>, call: Call) {
    if call.caller_components.len() < 2 {
        println!("unable to parse call {:?}", call);
        return;
    }

    if call.caller_components[0].starts_with("$$0") {
        let field = extract_field_from_friendly_byte_buf_call(&call);
        fields.push(field);
        return;
    }

    let last_component = call
        .caller_components
        .last()
        .expect("Call has no caller components");
    if last_component == "encode" {
        // The big thing to do here would be to recursively parse the encode calls
        // for now just set placeholders
        if call.caller_components == ["ByteBufCodecs", "registry", "", "encode"] {
            let field = call.arguments[2].strip_prefix("this.").unwrap();
            fields.push(NetworkType::new(
                field.to_string(),
                TypeData::RegistryReference,
            ));
        } else if call.caller_components == ["ItemStack", "OPTIONAL_STREAM_CODEC", "encode"]
            || call.caller_components == ["MerchantOffers", "STREAM_CODEC", "encode"]
            || call.caller_components == ["ChatType", "Bound", "STREAM_CODEC", "encode"]
            || call.caller_components == ["SectionPos", "STREAM_CODEC", "encode"]
            || call.caller_components
                == ["ComponentSerialization", "TRUSTED_STREAM_CODEC", "encode"]
            || call.caller_components == ["SoundEvent", "STREAM_CODEC", "encode"]
            || call.caller_components == ["PAYLOAD_STREAM_CODEC", "encode"]
            || call.caller_components == ["AdvancementHolder", "LIST_STREAM_CODEC", "encode"]
            || call.caller_components == ["MobEffect", "STREAM_CODEC", "encode"]
        {
            // Custom types with their own stream codec
            let field = call.arguments[1].strip_prefix("this.").unwrap();
            fields.push(NetworkType::new(
                field.to_string(),
                TypeData::Custom(call.caller_components[0].to_string()),
            ));
        } else if call.caller_components == ["DamageType", "STREAM_CODEC", "encode"]
            || call.caller_components == ["ParticleTypes", "STREAM_CODEC", "encode"]
            || call.caller_components == ["NumberFormatTypes", "OPTIONAL_STREAM_CODEC", "encode"]
        {
            let field = call.arguments[1].strip_prefix("this.").unwrap();
            fields.push(NetworkType::new(
                field.to_string(),
                TypeData::RegistryReference,
            ));
        } else {
            panic!("Found unknown encode call: {:?}", call);
        }

        return;
    }

    if last_component == "write" {
        assert!(
            call.caller_components.len() > 1,
            "Unexpected caller components args: {:?}",
            call
        );

        let mut field_index = 0;
        if call.caller_components[0] == "this" {
            field_index = 1;
        }

        let field_name = call.caller_components[field_index].clone();
        let kind = TypeData::Custom("TODO".to_string()); // Lookup the field type

        fields.push(NetworkType::new(field_name, kind));

        return;
    }
}

fn extract_field_from_friendly_byte_buf_call(call: &Call) -> NetworkType {
    let kind = match call.caller_components[1].as_str() {
        "writeVarInt" => TypeData::VarInt,
        "writeBoolean" => TypeData::Boolean,
        "writeLong" | "writeChunkPos" => TypeData::I64,
        "writeUtf" | "writeResourceLocation" => TypeData::PrefixedString,
        "writeInstant" => TypeData::Custom("Instant".to_string()),
        "writeBlockPos" => TypeData::Custom("BlockPos".to_string()),
        "writeFloat" => TypeData::Float,
        "writeEnum" => TypeData::VarInt, // TODO enum mapping
        "writeContainerId" => TypeData::VarInt,
        "writeDouble" => TypeData::Double,
        "writeByte" => TypeData::Byte,
        "writeInt" => TypeData::I32,
        "writeShort" => TypeData::I16,
        "writeUUID" => TypeData::Custom("UUID".to_string()),
        "writeVarLong" => TypeData::VarLong,
        "writeBlockHitResult" => TypeData::BlockHitResult,
        "writeLpVec3" => TypeData::LpVec3,
        "writeLongArray" => TypeData::PrefixedArray(Box::new(NetworkType::new("", TypeData::I64))),
        "writeEnumSet" => TypeData::Byte, // TODO enum set mapping, only used in one place, need to look up the enum set and decide the size from that, for now byte is big enough (barely)
        "writeById" => TypeData::VarInt,  // such a weird type..-
        "writeVarIntArray" => {
            TypeData::PrefixedArray(Box::new(NetworkType::new("", TypeData::VarInt)))
        }
        "writeIntIdList" => {
            TypeData::PrefixedArray(Box::new(NetworkType::new("", TypeData::VarInt)))
        }
        "writeNbt" => TypeData::Custom(format!("TODO")), // NBT type
        "writeMap" => TypeData::Custom(format!("TODO")),
        "writeByteArray" => TypeData::PrefixedArray(Box::new(NetworkType::new("", TypeData::Byte))),
        "writeCollection" => {
            assert!(
                call.arguments.len() == 2,
                "Unexpected number of arguments for writeCollection: {:?}",
                call
            );
            let field = &call.arguments[0].strip_prefix("this.").unwrap();
            TypeData::PrefixedArray(Box::new(NetworkType::new(
                field.to_string(),
                TypeData::Custom("TODO".to_string()), // Read the field to determine the type?
            )))
        }
        "writeOptional" => {
            if call.arguments[1].contains("->") {
                let block = extract_block_content(&call.arguments[1]).0;
                println!("Found optional field: {}", block);
                let inner_fields = extract_types_from_block(&block);

                TypeData::PrefixOptional(Box::new(NetworkType::new(
                    "",
                    TypeData::Composite(inner_fields.clone()),
                )))
            } else {
                TypeData::PrefixOptional(Box::new(NetworkType::new(
                    String::new(),
                    TypeData::Custom("TODO".to_string()), // Read the field to determine the type?
                )))
            }
        }
        "writeNullable" => {
            println!("Found nullable field: {:?}", call);
            assert!(
                call.arguments.len() == 2,
                "Unexpected number of arguments for writeNullable: {:?}",
                call
            );

            let second_arg = &call.arguments[1];

            let type_name = match second_arg.split_once("::") {
                Some((type_name, _)) => type_name,
                None => second_arg.split_once(".").unwrap().0,
            };
            TypeData::PrefixOptional(Box::new(NetworkType::new(
                String::new(),
                TypeData::Custom(type_name.to_string()),
            )))
        }
        other => panic!("Unknown $$0 call: {}", other),
    };

    let field = call.arguments[0]
        .split('.')
        .last()
        .map(|s| s.to_string())
        .unwrap();

    println!("FIELD: {}: {:?}", field, kind);

    NetworkType::new(field, kind)
}
