//! Terminal presentation for the shared SSH-agent feature.
use anyhow::{Context, Result, bail, ensure};
use komp_app::{ssh_auth::{self, AgentKey, AgentOptions}, connection_management::runtime::VerifiedConnection};
use common::proto::komp_ac::connection_management::ClientKind;
use std::io::{self, IsTerminal, Write};
use uuid::Uuid;

pub fn choose_key(keys: &[AgentKey], selected: Option<&str>) -> Result<String> {
    if let Some(selected) = selected {
        ensure!(keys.iter().any(|key| key.fingerprint == selected), "Selected key is not available in the SSH agent");
        return Ok(selected.to_owned());
    }
    match keys {
        [key] => Ok(key.fingerprint.clone()),
        [] => bail!("No supported keys available. Unlock your SSH agent and load an Ed25519, ECDSA, or RSA key"),
        _ => bail!("Several keys are available. Restart with --ssh-key FINGERPRINT. List them with: ssh-auth agent-keys [SOCKET]"),
    }
}

pub fn handle_login(username: String, state: &mut crate::state::app::state::AppState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager) {
    use crate::focus_manager::FocusManagerExt;
    use crate::pages::login::logic::LoginResult;
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        "SSH-agent sign-in", "Approve the signing request in your SSH agent if prompted."));
    let sender = state.interaction.login_result_sender.clone();
    tokio::spawn(async move {
        let outcome = match crate::connection_management::ssh_login(username).await {
            Ok(response) => LoginResult::Success(response), Err(error) => LoginResult::Failure(error.to_string()),
        };
        let _ = sender.send(outcome).await;
    });
}

fn prompt(label: &str) -> Result<String> {
    ensure!(io::stdin().is_terminal(), "Run SSH key management in an interactive terminal");
    print!("{label}: "); io::stdout().flush()?;
    let mut value = String::new(); io::stdin().read_line(&mut value)?;
    Ok(value.trim().into())
}
fn password() -> Result<String> {
    use crossterm::{terminal, event::{self, Event, KeyCode, KeyEventKind, KeyModifiers}};
    ensure!(io::stdin().is_terminal(), "A terminal is required to enter your password securely");
    print!("Current ERP password: "); io::stdout().flush()?;
    terminal::enable_raw_mode()?;
    struct Restore;
    impl Drop for Restore { fn drop(&mut self) { let _ = crossterm::terminal::disable_raw_mode(); } }
    let _restore = Restore;
    let mut value = String::new();
    loop {
        let Event::Key(key) = event::read()? else { continue; };
        if key.kind == KeyEventKind::Release { continue; }
        match key.code {
            KeyCode::Enter => { print!("\r\n"); io::stdout().flush()?; return Ok(value); },
            KeyCode::Esc => bail!("Cancelled"),
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => bail!("Cancelled"),
            KeyCode::Backspace => { value.pop(); },
            KeyCode::Char(c) if !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) && !c.is_control() => {
                ensure!(value.len() + c.len_utf8() <= 1024, "Password is too long"); value.push(c);
            },
            _ => {},
        }
    }
}

pub async fn manage(args: &[String]) -> Result<()> {
    let value = |index| args.get(index).map(String::as_str).context("Missing argument; use ssh-auth help");
    let command = args.first().map(String::as_str).unwrap_or("help");
    if command == "help" {
        println!("ssh-auth agent-keys [SOCKET]\nssh-auth register CONNECTION_ID FINGERPRINT LABEL [SOCKET]\nssh-auth list CONNECTION_ID [USER_ID]\nssh-auth remove CONNECTION_ID KEY_ID [USER_ID]\nPasswords are prompted securely. Exit the TUI before running these commands.\nUI sign-in: --connection ID [--ssh-key FINGERPRINT] [--ssh-agent SOCKET] [--remember], then choose SSH key.");
        return Ok(());
    }
    if command == "agent-keys" {
        for key in ssh_auth::agent::keys(&AgentOptions { socket: args.get(1).cloned() }).await? { println!("{}", key.fingerprint); }
        return Ok(());
    }
    ensure!(matches!(command, "register" | "list" | "remove"), "Unknown command; use ssh-auth help");
    let id = Uuid::parse_str(value(1)?)?;
    let store = crate::connection_management::store()?;
    let restored = VerifiedConnection::open(store.clone(), id).await?.restore().await?;
    let temporary = restored.is_none();
    let session = if let Some(session) = restored { session } else {
        let username = prompt("ERP username or email")?;
        let secret = password()?;
        VerifiedConnection::open(store, id).await?.login(username, secret, ClientKind::Tui,
            "Terminal key management".into(), env!("CARGO_PKG_VERSION").into(), false).await?
    };
    let result: Result<()> = async {
        match command {
            "register" => {
                ssh_auth::register(&session, &AgentOptions { socket: args.get(4).cloned() }, value(2)?, value(3)?.into(), password()?).await?;
                println!("SSH key registered. Use its fingerprint to sign in.");
            },
            "list" => for key in ssh_auth::list(&session, args.get(2).cloned().unwrap_or_default()).await? {
                println!("{}  {}  {}", key.id, key.fingerprint, key.label);
            },
            "remove" => {
                let ended = ssh_auth::remove(&session, value(2)?.into(), args.get(3).cloned().unwrap_or_default(), password()?).await?;
                println!("Key removed and its sessions revoked.{}", if ended { " This session has ended." } else { "" });
            },
            _ => unreachable!(),
        }
        Ok(())
    }.await;
    let cleanup = if temporary && session.failure().is_none() { session.logout().await } else { Ok(()) };
    session.close().await;
    result?;
    cleanup
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_selection_never_silently_picks_between_multiple_keys() {
        let keys = vec![AgentKey { fingerprint: "first".into(), public_key: String::new() }, AgentKey { fingerprint: "second".into(), public_key: String::new() }];
        assert!(choose_key(&keys, None).is_err());
        assert_eq!(choose_key(&keys, Some("second")).unwrap(), "second");
        assert!(choose_key(&keys, Some("missing")).is_err());
        assert_eq!(choose_key(&keys[..1], None).unwrap(), "first");
        assert!(choose_key(&[], None).is_err());
    }
}
