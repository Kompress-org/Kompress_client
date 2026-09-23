//! Terminal presentation for the passkey feature; protocol logic lives in komp-app.
use std::io::{self, IsTerminal, Write};
use anyhow::{Context, Result, bail, ensure};
use common::proto::komp_ac::connection_management::ClientKind;
use komp_app::{connection_management::runtime::VerifiedConnection, passkeys};
use uuid::Uuid;

pub fn handle_login(username: String, state: &mut crate::state::app::state::AppState, orchestrator: &mut crate::focus_manager::ClientFocusManager) {
    use crate::focus_manager::FocusManagerExt;
    use crate::pages::login::logic::LoginResult;
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        "Passkey sign-in", "Complete the passkey prompt in your browser.",
    ));
    let sender = state.interaction.login_result_sender.clone();
    tokio::spawn(async move {
        let result = match crate::connection_management::passkey_login(username).await {
            Ok(response) => LoginResult::Success(response),
            Err(error) => LoginResult::Failure(error.to_string()),
        };
        let _ = sender.send(result).await;
    });
}

pub async fn manage(args: &[String]) -> Result<()> {
    let id = Uuid::parse_str(args.first().context("Use: connections passkeys ID list|add NAME|remove KEY_ID")?)?;
    let command = args.get(1).map(String::as_str).unwrap_or("list");
    ensure!(["list", "add", "remove"].contains(&command), "Use list, add NAME, or remove KEY_ID");
    if command != "list" { ensure!(args.get(2).is_some(), "Passkey name or ID is required"); }
    let store = crate::connection_management::store()?;
    let saved = VerifiedConnection::open(store.clone(), id).await?.restore().await?;
    let transient = saved.is_none();
    let session = if let Some(session) = saved { session } else {
        print!("Username or email: "); io::stdout().flush()?;
        let mut username = String::new(); io::stdin().read_line(&mut username)?;
        let password = password("Password: ")?;
        VerifiedConnection::open(store, id).await?.login(username.trim().into(), password,
            ClientKind::Tui, "Passkey management".into(), env!("CARGO_PKG_VERSION").into(), false).await?
    };
    let result = async {
        match command {
            "list" => for key in passkeys::list(session.channel.clone(), &session.handle).await? {
                println!("{}  {}", key.id, key.label);
            },
            "add" => {
                let keys = passkeys::list(session.channel.clone(), &session.handle).await?;
                let password = if keys.is_empty() { password("Current password to authorize first passkey: ")? } else { String::new() };
                println!("Complete the passkey prompt in your browser.");
                passkeys::register(session.channel.clone(), &session.handle, args[2].clone(), password).await?;
                println!("Passkey registered.");
            }
            "remove" => {
                println!("Removal signs out all your devices. Confirm with a passkey in your browser.");
                passkeys::remove(session.channel.clone(), &session.handle, args[2].clone()).await?;
                session.forget().await?;
                println!("Passkey removed. Sign in again.");
            }
            _ => bail!("Invalid passkey command"),
        }
        Ok::<(), anyhow::Error>(())
    }.await;
    if transient { let _ = session.logout().await; }
    session.close().await;
    result
}

fn password(prompt: &str) -> Result<String> {
    use crossterm::{event::{self, Event, KeyCode, KeyEventKind, KeyModifiers}, terminal};
    ensure!(io::stdin().is_terminal(), "Enter passwords interactively in a terminal");
    ensure!(!terminal::is_raw_mode_enabled()?, "Passkey management must run before opening the TUI");
    print!("{prompt}"); io::stdout().flush()?;
    terminal::enable_raw_mode()?;
    struct RestoreTerminal;
    impl Drop for RestoreTerminal { fn drop(&mut self) { let _ = crossterm::terminal::disable_raw_mode(); } }
    let restore = RestoreTerminal;
    let mut value = String::new();
    loop {
        let Event::Key(key) = event::read()? else { continue; };
        if key.kind == KeyEventKind::Release { continue; }
        match key.code {
            KeyCode::Enter => break,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => bail!("Cancelled"),
            KeyCode::Backspace => { value.pop(); }
            KeyCode::Char(c) if !c.is_control() && !key.modifiers.contains(KeyModifiers::CONTROL) => {
                if value.len() + c.len_utf8() <= 1024 { value.push(c); }
            }
            _ => {}
        }
    }
    drop(restore);
    println!();
    Ok(value)
}
