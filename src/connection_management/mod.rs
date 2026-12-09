pub(crate) mod login;
pub(crate) mod picker;
pub(crate) mod welcome;

use anyhow::{Context, Result, bail, ensure};
use common::proto::kompress::{auth::LoginResponse, connection_management::ClientKind};
use kompress_app::connection_management::{
    Connection, ManagedSession, Startup, Store, runtime::VerifiedConnection,
};
use std::{
    io::{self, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use uuid::Uuid;

struct Selection {
    id: Uuid,
    remember: bool,
    device_label: String,
    endpoint: String,
}
static SELECTION: Mutex<Option<Selection>> = Mutex::new(None);
static SWITCH_REQUESTED: AtomicBool = AtomicBool::new(false);
static STARTUP_REQUEST: Mutex<Option<StartupRequest>> = Mutex::new(None);
#[derive(Clone)]
pub(crate) struct StartupRequest {
    pub selected_id: Option<Uuid>,
    pub remember: bool,
    pub device_label: String,
    pub manual: bool,
}
pub(crate) fn startup_request() -> Result<Option<StartupRequest>> {
    Ok(STARTUP_REQUEST.lock().map_err(|_| anyhow::anyhow!("Startup request state lock poisoned"))?.clone())
}
pub(crate) fn startup_view() -> Result<crate::buffer::AppView> {
    if startup_request()?.is_some_and(|request| request.manual) {
        Ok(crate::buffer::AppView::Connections)
    } else {
        Ok(crate::buffer::AppView::Welcome)
    }
}
pub(crate) fn login_options() -> Result<(bool, String)> {
    if let Some(request) = startup_request()? {
        return Ok((request.remember, request.device_label));
    }
    Ok(SELECTION.lock().map_err(|_| anyhow::anyhow!("Connection selection lock poisoned"))?
        .as_ref()
        .map(|selection| (selection.remember, selection.device_label.clone()))
        .unwrap_or_else(|| (false, "Terminal".into())))
}
static PREPARED: tokio::sync::Mutex<Option<VerifiedConnection>> =
    tokio::sync::Mutex::const_new(None);
static SESSION: Mutex<Option<Arc<ManagedSession>>> = Mutex::new(None);
static PENDING_LOGIN: tokio::sync::Mutex<
    Option<kompress_app::connection_management::runtime::PendingLogin>,
> = tokio::sync::Mutex::const_new(None);
static PROFILE: Mutex<Option<String>> = Mutex::new(None);
static LOCKED_ACCOUNT: Mutex<Option<String>> = Mutex::new(None);
pub fn locked_account() -> Result<Option<String>> {
    Ok(LOCKED_ACCOUNT.lock().map_err(|_| anyhow::anyhow!("Locked account state is poisoned"))?.clone())
}
pub fn preserve_account(user: String) -> Result<()> {
    *LOCKED_ACCOUNT.lock().map_err(|_| anyhow::anyhow!("Locked account state is poisoned"))? = Some(user);
    Ok(())
}
pub fn resumed_account() -> Result<()> {
    *LOCKED_ACCOUNT.lock().map_err(|_| anyhow::anyhow!("Locked account state is poisoned"))? = None;
    Ok(())
}
pub fn session_failure() -> Result<Option<String>> {
    let session = SESSION.lock().map_err(|_| anyhow::anyhow!("Session state lock poisoned"))?.clone();
    Ok(session.context("Authenticated session is unavailable")?.failure())
}
pub fn store() -> Result<Store> {
    Ok(Store::new(
        crate::config::storage::ClientPaths::discover()?
            .config_dir()
            .join("connection_management"),
    ))
}
pub fn default_remember() -> bool {
    match login_options() {
        Ok((remember, _)) => remember,
        Err(error) => { tracing::error!("Could not read login options: {error:#}"); false }
    }
}
pub fn remember_choice(value: &str) -> Result<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => bail!("Keep signed in must be yes or no"),
    }
}
pub fn endpoint() -> Result<String> {
    Ok(SELECTION
        .lock()
        .map_err(|_| anyhow::anyhow!("Connection selection lock poisoned"))?
        .as_ref()
        .context("Choose a connection before opening the TUI")?
        .endpoint
        .clone())
}
fn selected() -> Result<Uuid> {
    Ok(SELECTION
        .lock()
        .map_err(|_| anyhow::anyhow!("Connection selection lock poisoned"))?
        .as_ref()
        .context("Choose a connection before opening the TUI")?
        .id)
}
pub(crate) fn selected_id() -> Result<Uuid> {
    selected()
}
pub fn take_switch_requested() -> bool {
    SWITCH_REQUESTED.swap(false, Ordering::SeqCst)
}
pub(crate) async fn switch_to(verified: VerifiedConnection, remember: bool, device_label: String) -> Result<()> {
    cancel_verification().await;
    let previous = SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))?.take();
    if let Some(previous) = previous {
        previous.close().await;
    }
    *PROFILE.lock().map_err(|_| anyhow::anyhow!("PROFILE state lock poisoned"))? = None;
    *LOCKED_ACCOUNT.lock().map_err(|_| anyhow::anyhow!("LOCKED_ACCOUNT state lock poisoned"))? = None;
    *SELECTION.lock().map_err(|_| anyhow::anyhow!("SELECTION state lock poisoned"))? = Some(Selection {
        id: verified.connection.id,
        endpoint: verified.connection.endpoint.clone(),
        remember,
        device_label,
    });
    *PREPARED.lock().await = Some(verified);
    *STARTUP_REQUEST.lock().map_err(|_| anyhow::anyhow!("STARTUP_REQUEST state lock poisoned"))? = None;
    SWITCH_REQUESTED.store(true, Ordering::SeqCst);
    Ok(())
}
pub(crate) fn session() -> Result<Arc<ManagedSession>> {
    SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))?.clone().context("Sign in first")
}
pub(crate) async fn channel() -> Result<tonic::transport::Channel> {
    if let Some(verified) = PREPARED.lock().await.as_ref() {
        return Ok(verified.channel.clone());
    }
    let current = SESSION.lock().map_err(|_| anyhow::anyhow!("Session state lock poisoned"))?.clone();
    if let Some(session) = current {
        return Ok(session.channel.clone());
    }
    kompress_app::transport::connect_channel(&endpoint()?).await
}

/// Parse connection commands before starting the client page runtime. The
/// connection page verifies a server before the application opens a session.
pub async fn prepare() -> Result<bool> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let choose_manually = args.len() == 1 && args[0] == "connections";
    if !choose_manually && args.first().is_some_and(|s| s == "connections") {
        manage(&args[1..]).await?;
        return Ok(false);
    }
    let mut selected_id = None;
    let mut remember = false;
    let mut device_label = "Terminal".to_string();
    let mut iter = args.iter().skip(if choose_manually { 1 } else { 0 });
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--connection" => {
                selected_id = Some(Uuid::parse_str(
                    iter.next()
                        .context("--connection requires a saved connection ID")?,
                )?)
            }
            "--remember" => remember = true,
            "--device-label" => {
                device_label = iter
                    .next()
                    .context("--device-label requires a name")?
                    .clone()
            }
            _ => bail!("Use --connection ID [--remember], or connections help"),
        }
    }
    *STARTUP_REQUEST.lock().map_err(|_| anyhow::anyhow!("STARTUP_REQUEST state lock poisoned"))? = Some(StartupRequest {
        selected_id,
        remember,
        device_label,
        manual: choose_manually,
    });
    Ok(true)
}
fn configured_endpoint() -> Result<String> {
    if let Ok(endpoint) = std::env::var("GRPC_ENDPOINT") {
        return kompress_app::connection_management::model::normalize_endpoint(&endpoint);
    }
    let path = crate::config::storage::ClientPaths::discover()?.config_file();
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(kompress_app::transport::DEFAULT_GRPC_ENDPOINT.into());
        }
        Err(error) => return Err(error.into()),
    };
    let config: toml::Value = toml::from_str(&source).context("Invalid client configuration")?;
    let endpoint = config
        .get("connection")
        .and_then(|value| value.get("grpc_endpoint"));
    match endpoint {
        Some(value) => kompress_app::connection_management::model::normalize_endpoint(
            value
                .as_str()
                .context("connection.grpc_endpoint must be a server address")?,
        ),
        None => Ok(kompress_app::transport::DEFAULT_GRPC_ENDPOINT.into()),
    }
}

async fn manage(args: &[String]) -> Result<()> {
    let store = store()?;
    let value = |n: usize| {
        args.get(n)
            .map(String::as_str)
            .context("Missing argument; run connections help")
    };
    match args.first().map(String::as_str).unwrap_or("list") {
        "help" => println!(
            "connections (interactive server picker)\nconnections list\nconnections add NAME ENDPOINT\nconnections edit ID NAME ENDPOINT\nconnections remove ID\nconnections default ID\nconnections startup ask|default\nconnections import FILE\nconnections export FILE\nconnections sessions ID [USER_ID]\nconnections revoke ID SESSION_ID\nconnections revoke-all ID\nconnections logout ID\nRun UI: --connection ID [--remember] [--device-label NAME]. Exit the UI before switching; unsaved editors stay in their current process."
        ),
        "list" => {
            let r = store.load()?;
            for c in r.connections {
                println!(
                    "{}  {}  {}{}",
                    c.id,
                    c.name,
                    c.endpoint,
                    if r.default_connection == Some(c.id) {
                        " (default)"
                    } else {
                        ""
                    }
                );
            }
        }
        "add" => {
            ensure!(args.len() == 3, "Use connections add NAME ENDPOINT");
            let c = Connection::new(value(1)?.into(), value(2)?)?;
            println!("{}", c.id);
            store.update(|r| {
                r.connections.push(c);
                Ok(())
            })?;
        }
        "edit" => {
            let id = Uuid::parse_str(value(1)?)?;
            store.update(|r| {
                let c = r
                    .connections
                    .iter_mut()
                    .find(|c| c.id == id)
                    .context("Connection not found")?;
                ensure!(!c.managed, "Administrator-managed connection");
                c.name = value(2)?.into();
                c.endpoint = kompress_app::connection_management::model::normalize_endpoint(value(3)?)?;
                Ok(())
            })?;
        }
        "remove" => {
            let id = Uuid::parse_str(value(1)?)?;
            let c = store.load()?.get(id)?.clone();
            ensure!(!c.managed, "Administrator-managed connection");
            let _lease = store.exclusive_lease(id)?;
            if let Some(server) = c.server_id {
                kompress_app::connection_management::credentials::forget_all(&store, id, server)?;
            }
            store.update(|r| r.remove(id))?;
        }
        "default" => {
            let id = Uuid::parse_str(value(1)?)?;
            store.update(|r| {
                r.get(id)?;
                r.default_connection = Some(id);
                Ok(())
            })?;
        }
        "startup" => {
            let startup = match value(1)? {
                "ask" => Startup::Ask,
                "default" => Startup::DefaultConnection,
                _ => bail!("Use ask or default"),
            };
            store.update(|r| {
                r.startup = startup;
                Ok(())
            })?;
        }
        "import" => {
            store.import(&std::fs::read_to_string(value(1)?)?)?;
        }
        "export" => {
            let mut output = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(value(1)?)?;
            output.write_all(store.export()?.as_bytes())?;
        }
        command @ ("sessions" | "revoke" | "revoke-all" | "logout") => {
            let id = Uuid::parse_str(value(1)?)?;
            let session = VerifiedConnection::open_detected(store, id)
                .await?
                .restore()
                .await?
                .context("No remembered sign-in; sign in using --remember first")?;
            match command {
                "sessions" => {
                    for s in session
                        .list_sessions(args.get(2).cloned().unwrap_or_default())
                        .await?
                    {
                        println!(
                            "{}  {}  {}  last activity={} expires={}{}",
                            s.id,
                            s.device_label,
                            if s.revoked { "ended" } else { "active" },
                            s.last_activity_at,
                            s.expires_at,
                            if s.current { " (this session)" } else { "" }
                        );
                    }
                }
                "revoke" => session.revoke(value(2)?.into()).await?,
                "revoke-all" => session.revoke_all().await?,
                _ => session.logout().await?,
            }
        }
        _ => bail!("Unknown connection command; run connections help"),
    }
    Ok(())
}
fn ensure_selection_unchanged() -> Result<()> {
    ensure!(
        store()?.load()?.get(selected()?)?.endpoint == endpoint()?,
        "Connection settings changed; restart the TUI to select the new address"
    );
    Ok(())
}
pub async fn restore() -> Result<()> {
    ensure_selection_unchanged()?;
    let verified = match PREPARED.lock().await.take() {
        Some(verified) => verified,
        None => VerifiedConnection::open(store()?, selected()?).await?,
    };
    let restored = verified.restore().await?;
    if let Some(session) = &restored {
        let view = session.view()?;
        let path = store()?.root().join(format!(
            "profile-{}-{}.json",
            session.server,
            Uuid::parse_str(&view.user_id)?
        ));
        *PROFILE.lock().map_err(|_| anyhow::anyhow!("PROFILE state lock poisoned"))? = match std::fs::read(path) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).context("Saved company selection is invalid")?
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
    }
    *SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))? = restored;
    Ok(())
}
pub async fn login(username: String, password: String, remember: bool) -> Result<LoginResponse> {
    cancel_verification().await;
    ensure_selection_unchanged()?;
    let device_label = SELECTION
        .lock()
        .map_err(|_| anyhow::anyhow!("Connection selection lock poisoned"))?
        .as_ref()
        .map(|s| s.device_label.clone())
        .unwrap_or_else(|| "Terminal".into());
    let previous = SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))?.take();
    if let Some(previous) = previous {
        previous.close().await;
    }
    let session = VerifiedConnection::open(store()?, selected()?)
        .await?
        .login(
            username,
            password,
            ClientKind::Tui,
            device_label,
            env!("CARGO_PKG_VERSION").into(),
            remember,
        )
        .await?;
    accept_login(session).await
}
pub async fn ssh_login(
    username: String,
    fingerprint: String,
    agent: kompress_app::ssh_auth::AgentOptions,
    remember: bool,
) -> Result<LoginResponse> {
    cancel_verification().await;
    ensure_selection_unchanged()?;
    let device_label = SELECTION
        .lock()
        .map_err(|_| anyhow::anyhow!("Connection selection lock poisoned"))?
        .as_ref()
        .context("Choose a connection first")?
        .device_label
        .clone();
    let previous = SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))?.take();
    if let Some(previous) = previous {
        previous.close().await;
    }
    let attempt = VerifiedConnection::open(store()?, selected()?)
        .await?
        .ssh_login(
            username,
            fingerprint,
            agent,
            ClientKind::Tui,
            device_label,
            env!("CARGO_PKG_VERSION").into(),
            remember,
        )
        .await?;
    accept_login(attempt).await
}
async fn accept_login(
    attempt: kompress_app::connection_management::runtime::LoginAttempt,
) -> Result<LoginResponse> {
    use kompress_app::connection_management::runtime::LoginAttempt;
    match attempt {
        LoginAttempt::Complete(session) => finish_login(session).await,
        LoginAttempt::SecondFactor(pending) => {
            let response = LoginResponse {
                second_factor: Some(pending.challenge().clone()),
                ..Default::default()
            };
            *PENDING_LOGIN.lock().await = Some(pending);
            Ok(response)
        }
    }
}
pub async fn complete_verification(
    proof: common::proto::kompress::auth::SecondFactorProof,
) -> Result<LoginResponse> {
    let mut pending = PENDING_LOGIN.lock().await;
    let session = pending
        .as_mut()
        .context("Sign in again to start verification")?
        .complete(proof)
        .await?;
    *pending = None;
    finish_login(session).await
}
pub fn abandon_verification() {
    if let Ok(mut pending) = PENDING_LOGIN.try_lock() {
        if let Some(pending) = pending.take() {
            tokio::spawn(async move {
                let _ = pending.cancel().await;
            });
        }
    }
}
pub async fn cancel_verification() {
    if let Some(pending) = PENDING_LOGIN.lock().await.take() {
        let _ = pending.cancel().await;
    }
}
pub(crate) async fn finish_login(session: Arc<ManagedSession>) -> Result<LoginResponse> {
    let view = session.view()?;
    if locked_account()?.is_some_and(|user| user != view.user_id) {
        let _ = session.logout().await;
        session.close().await;
        bail!(
            "Sign in with the account that owns the preserved work. Restart the TUI to use a different account."
        );
    }
    let mut auth = kompress_app::auth::AuthClient::with_channel(session.channel.clone()).await?;
    let authorization = auth.get_authorization(&session.handle).await?;
    let result = LoginResponse {
        requires_security_setup: view.requires_security_setup,
        access_token: session.handle.clone(),
        user_id: view.user_id,
        role: view.role,
        username: view.username,
        timezone: view.timezone,
        phone_country: view.phone_country,
        authorization: Some(authorization),
        ..Default::default()
    };
    *SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))? = Some(session);
    Ok(result)
}
pub fn stored_auth() -> Result<Option<kompress_app::session::StoredAuthData>> {
    let Some(session) = SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))?.clone() else {
        return Ok(None);
    };
    let v = session.view()?;
    Ok(Some(kompress_app::session::StoredAuthData {
        access_token: session.handle.clone(),
        user_id: v.user_id,
        role: v.role,
        username: v.username,
        timezone: v.timezone,
        phone_country: v.phone_country,
        selected_profile: PROFILE.lock().map_err(|_| anyhow::anyhow!("PROFILE state lock poisoned"))?.clone(),
    }))
}
pub fn selected_profile(profile: Option<String>) -> Result<()> {
    let session = session()?;
    let view = session.view()?;
    let store = store()?;
    let path = store.root().join(format!(
        "profile-{}-{}.json",
        session.server,
        Uuid::parse_str(&view.user_id)?
    ));
    let temporary = store.root().join(format!("profile-{}.tmp", Uuid::new_v4()));
    let write = (|| -> Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(&serde_json::to_vec(&profile)?)?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)?;
        Ok(())
    })();
    if write.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    write?;
    *PROFILE.lock().map_err(|_| anyhow::anyhow!("PROFILE state lock poisoned"))? = profile;
    Ok(())
}
pub async fn forget() -> Result<()> {
    let current = SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))?.take();
    if let Some(session) = current {
        let result = session.forget().await;
        session.close().await;
        *PROFILE.lock().map_err(|_| anyhow::anyhow!("PROFILE state lock poisoned"))? = None;
        result?;
    }
    Ok(())
}
pub fn activity() {
    match session() {
        Ok(session) => {
            tokio::spawn(async move {
                let _ = session.touch().await;
            });
        }
        Err(error) => tracing::error!("Could not record session activity: {error:#}"),
    }
}

pub async fn logout() -> Result<()> {
    let current = SESSION.lock().map_err(|_| anyhow::anyhow!("SESSION state lock poisoned"))?.take();
    if let Some(session) = current {
        let result = session.logout().await;
        session.close().await;
        *PROFILE.lock().map_err(|_| anyhow::anyhow!("PROFILE state lock poisoned"))? = None;
        result?;
    }
    Ok(())
}
