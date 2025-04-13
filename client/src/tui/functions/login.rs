// src/tui/functions/login.rs

pub async fn handle_action(action: &str,) -> Result<String, Box<dyn std::error::Error>> {
    match action {
        "previous_entry" => {
            Ok("Previous entry at tui/functions/login.rs not implemented".into())
        }
        "next_entry" => {
            Ok("Next entry at tui/functions/login.rs not implemented".into())
        }
        _ => Err("Unknown login action".into())
    }
}
