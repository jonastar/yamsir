use serde::Serialize;

use crate::{
    helper::ClassContext,
    java_parsers::{JavaPath, extract_arguments},
};

#[derive(Debug, Clone, Serialize)]
pub enum PacketDirection {
    Clientbound,
    Serverbound,
}

#[derive(Debug, Clone, Serialize)]
pub struct Mapping {
    pub index: i32,
    pub direction: PacketDirection,
    pub proto_name: String,
    pub category: String,
    pub class_name: String,
    pub class_path: JavaPath,
}

pub fn extract_packet_mappings(ctx: &ClassContext) -> Vec<Mapping> {
    let mut mappings = Vec::new();

    let mut clientbound_index = 0;
    let mut serverbound_index = 0;

    for line in ctx.block.lines() {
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
                direction: PacketDirection::Clientbound,
                proto_name: rest.to_string(),
                category: type_split[0].to_string(),
                class_path: ctx.imports.to_absolute_path(&packet_class),
                class_name: packet_class,
            }
        } else if let Some(rest) = protocol_name.strip_prefix("SERVERBOUND_") {
            serverbound_index += 1;
            Mapping {
                index: serverbound_index - 1,
                direction: PacketDirection::Serverbound,
                proto_name: rest.to_string(),
                category: type_split[0].to_string(),
                class_path: ctx.imports.to_absolute_path(&packet_class),
                class_name: packet_class,
            }
        } else if protocol_name == "CLIENT_INTENTION" {
            serverbound_index += 1;
            Mapping {
                index: serverbound_index - 1,
                direction: PacketDirection::Serverbound,
                proto_name: protocol_name.to_string(),
                category: type_split[0].to_string(),
                class_path: ctx.imports.to_absolute_path(&packet_class),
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

        let class_name = args[1][..args[1].rfind(".").unwrap()].to_string();
        // let class_name = args[1].rsplit(".").skip(1).next().unwrap();

        // let class_name = args[1].strip_suffix(".STREAM_CODEC").unwrap_or_else(|| {
        //     // Try GAMEPLAY_STREAM_CODEC
        //     let Some(class_name) = args[1].strip_suffix(".GAMEPLAY_STREAM_CODEC") else {
        //         // try CONFIG_STREAM_CODEC

        //         panic!("No stream codec {}", input);
        //     };
        //     class_name
        // });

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
