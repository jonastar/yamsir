use std::rc::Rc;

use crate::{
    NetworkType, TypeData, has_custom_override,
    helper::{ClassContext, Helper},
    java_parsers::{
        Call, Statement, extract_assignment_call, extract_block_content, extract_method_block,
        extract_parens_content, extract_statements,
    },
    protocol_mapping::Mapping,
};

pub fn extract_types(helper: Rc<Helper>, mappings: Vec<Mapping>) -> Vec<NetworkType> {
    let mut types = Vec::new();

    for mapping in mappings {
        println!("================");
        println!(
            "Processing packet mapping: {:02X} - {}",
            mapping.index, mapping.class_path
        );

        if has_custom_override(&mapping.class_path.0) {
            println!(
                "Skipping custom override packet type: {}",
                mapping.class_path.0
            );
            continue;
        }

        let class_context = helper.get_class(&mapping.class_path);
        let type_def = process_class(&class_context);
        types.push(type_def);
    }

    println!("======\nExtracted {} types", types.len());
    types
}

fn process_class(ctx: &ClassContext) -> NetworkType {
    let content_view = &ctx.block;
    let Some(stream_codec_loc) = content_view.find(" STREAM_CODEC =") else {
        panic!("No STREAM_CODEC found in file: {}", ctx.path);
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
        println!("STREAM_CODEC.unit found of {}", ctx.path);
        // No fields
        return NetworkType::new(ctx.path.0.clone(), TypeData::Unit);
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
            ctx.path.0.clone(),
            TypeData::Composite(collect_fields_from_packet_codec_write_method(
                inner_view, split[1],
            )),
        );
    } else if assignment_call.right.caller_components == ["StreamCodec", "composite"] {
        // let block = extract_block_content(&assignment_call.right.arguments[0]).0;
        // let fields = extract_types_from_friendly_byte_buf_write_block(&block);
        // panic!(
        //     "StreamCodec.composite not implemented: {:?} - {:?}",
        //     assignment_call.right.caller_components, assignment_call.right.arguments
        // );

        // A composite call has decoders and encoders, alternating
        let mut fields = Vec::new();
        let mut value = None;
        for (i, arg) in assignment_call.right.arguments.iter().enumerate() {
            if i == assignment_call.right.arguments.len() - 1 {
                // skip last argument, that's the accumulator
                break;
            }

            println!("Argument: {}", arg);
            if value.is_none() {
                value = Some(get_stream_codec_type(ctx, arg));
            } else {
                let field_name = arg.split_once("::").unwrap().1;
                println!("collected argument field: {}: {:?}", field_name, value);
                fields.push(NetworkType::new(
                    field_name.to_string(),
                    value.take().unwrap(),
                ));
            }
        }

        return NetworkType::new(ctx.path.0.clone(), TypeData::Composite(fields));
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
    return NetworkType::new(
        ctx.path.0.clone(),
        TypeData::Custom(format!(
            "UNKNOWN_STREAM_CODEC {}",
            assignment_call.right.caller_components.join(".")
        )),
    );
}

fn collect_fields_from_packet_codec_write_method(view: &str, method: &str) -> Vec<NetworkType> {
    let block = extract_method_block(view, method);

    println!("Extracted method block for {}: {}", method, block);

    let fields = extract_types_from_friendly_byte_buf_write_block(block);

    fields
}

fn extract_types_from_friendly_byte_buf_write_block(block: &str) -> Vec<NetworkType> {
    let statements = extract_statements(&block);
    let mut fields = Vec::new();
    for statement in statements {
        match statement {
            Statement::Call(call) => {
                extract_types_from_friendly_byte_buf_write_call(&mut fields, call)
            }
            Statement::Assignment(_) => {}
            Statement::Control(c) => {
                if c.contains("write") || c.contains("encode") {
                    let block = extract_block_content(&c).0;
                    let mut inner_fields = extract_types_from_friendly_byte_buf_write_block(&block);
                    for mut field in inner_fields.drain(..) {
                        field.optional = true;
                        field.optional_comment = Some(extract_parens_content(&c).0.to_owned());
                        fields.push(field);
                    }
                }
            }
            Statement::Other(_) => {}
        }
    }
    fields
}

fn extract_types_from_friendly_byte_buf_write_call(fields: &mut Vec<NetworkType>, call: Call) {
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
                let inner_fields = extract_types_from_friendly_byte_buf_write_block(&block);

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

fn get_stream_codec_type(ctx: &ClassContext, input: &str) -> TypeData {
    if let Some(known) = check_known_types(input) {
        return known;
    }

    let components = input.split(".").collect::<Vec<&str>>();
    assert!(components.len() == 2, "Unexpected type format: {}", input);

    let type_name = components[0];
    let imported = ctx.imports.lookup(type_name);
    println!("Type name: {}, imported: {:?}", type_name, imported);

    panic!("Unknown type: {}", input);
}

fn check_known_types(input: &str) -> Option<TypeData> {
    if input.starts_with("ByteBufCodecs.lenientJson") {
        return Some(TypeData::PrefixedString);
    } else if input.starts_with("ByteBufCodecs.varIntArray") {
        return Some(TypeData::PrefixedArray(Box::new(NetworkType::new(
            "",
            TypeData::VarInt,
        ))));
    } else if input.starts_with("ByteBufCodecs.varLongArray") {
        return Some(TypeData::PrefixedArray(Box::new(NetworkType::new(
            "",
            TypeData::VarLong,
        ))));
    }

    None
}
