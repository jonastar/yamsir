use std::collections::HashMap;

const PACKETS_FILE_PATH: &str = "../../data_dump/generated/reports/packets.json";

#[derive(Debug, serde::Deserialize)]
pub struct Packets {
    #[serde(rename = "clientbound", default)]
    client_bound: Option<HashMap<String, PacketItem>>,
    #[serde(rename = "serverbound")]
    server_bound: HashMap<String, PacketItem>,
}

impl Packets {
    pub fn has_packet(&self, name: &str) -> bool {
        if let Some(client_packets) = &self.client_bound {
            if client_packets.contains_key(name) {
                return true;
            }
        }

        self.server_bound.contains_key(name)
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct PacketItem {
    protocol_id: u32,
}

pub fn generate_packets_enum() {
    let map = load_packets();

    for (category, packets) in &map {
        let mut output = generate_protocol(&map, false, &category, &packets.server_bound);

        if let Some(client_packets) = &packets.client_bound {
            let client_bound_protocol_def =
                generate_protocol(&map, true, &category, client_packets);
            output.push_str("\n");
            output.push_str(&client_bound_protocol_def);
        }

        let out_path = format!(
            "../../protocol/src/protocols/{}.rs",
            category.to_lowercase()
        );
        std::fs::write(&out_path, output).expect("Failed to write protocol file");
        println!("Generated protocol file: {}", out_path);
    }
}

struct VecPacket {
    name: String,
    id: u32,
}

fn generate_protocol(
    all_packets: &HashMap<String, Packets>,
    is_client_bound: bool,
    category: &String,
    packets: &HashMap<String, PacketItem>,
) -> String {
    let mut vec_packets: Vec<VecPacket> = packets
        .iter()
        .map(|(name, item)| VecPacket {
            name: name.replace("/", "_"),
            id: item.protocol_id,
        })
        .collect();

    vec_packets.sort_by_key(|p| p.id);

    let mut protocol_name = if is_client_bound {
        "ClientBound".to_owned()
    } else {
        "ServerBound".to_owned()
    };
    protocol_name.push_str(&to_camel_case(&category));

    let mut buf = String::new();
    buf.push_str("crate::define_protocol! {\n");
    buf.push_str(&format!("    {}Packets,\n", protocol_name));
    buf.push_str("    [\n");
    for (i, packet) in vec_packets.iter().enumerate() {
        let is_common = is_common_packet(&category, all_packets, &packet.name);
        let name_camel = to_camel_case(&packet.name.strip_prefix("minecraft:").unwrap());

        let module = if is_common {
            "common".to_string()
        } else {
            category.to_lowercase()
        };

        buf.push_str(&format!(
            "        ({}, crate::packets::{}::Packet{}, 0x{:02X})",
            name_camel, module, name_camel, packet.id
        ));

        if i != vec_packets.len() - 1 {
            buf.push_str(",\n");
        } else {
            buf.push_str("\n");
        }
    }
    buf.push_str("    ]\n");
    buf.push_str("}\n");

    buf
}

fn is_common_packet(
    skip_category: &str,
    all_packets: &HashMap<String, Packets>,
    packet_name: &str,
) -> bool {
    for (category, packets) in all_packets {
        if category == skip_category {
            continue;
        }

        if packets.has_packet(packet_name) {
            return true;
        }
    }

    false
}

fn to_camel_case(s: &str) -> String {
    s.split('_')
        .map(|word| {
            let mut c = word.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        })
        .collect()
}

fn load_packets() -> HashMap<String, Packets> {
    let file_content =
        std::fs::read_to_string(PACKETS_FILE_PATH).expect("Failed to read packets file");
    serde_json::from_str(&file_content).expect("Failed to parse packets JSON")
}
