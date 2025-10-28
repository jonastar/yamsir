mod protocols;

pub enum Actions {
    Packets,
}

fn main() {
    // Read action arg
    let action = std::env::args().nth(1).unwrap_or_default();

    let action = match action.as_str().to_lowercase().as_str() {
        "packets" => Actions::Packets,
        _ => {
            eprintln!("Unknown action: {}", action);
            std::process::exit(1);
        }
    };

    match action {
        Actions::Packets => protocols::generate_packets_enum(),
    }
}
