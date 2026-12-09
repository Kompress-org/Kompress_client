use anyhow::{Context, Result};
use kompress_app::connection_management::{
    Connection, Registry, model::ServerIdentityChanged, runtime::VerifiedConnection,
};
use uuid::Uuid;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    #[default]
    Initial,
    Checking,
    Ready,
    Choose,
    Unavailable,
    IdentityChanged,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CheckIntent {
    Startup,
    Retry,
}

#[derive(Default)]
pub(crate) struct LoginConnection {
    pub connection: Option<Connection>,
    pub status: Status,
    pub error: String,
    identity_change: Option<ServerIdentityChanged>,
    confirmation_pending: bool,
    task: Option<tokio::task::JoinHandle<Result<Option<VerifiedConnection>>>>,
}

impl std::fmt::Debug for LoginConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginConnection")
            .field("status", &self.status)
            .field("checking", &self.task.is_some())
            .finish_non_exhaustive()
    }
}

impl Drop for LoginConnection {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

fn select_server(
    registry: &Registry,
    requested: Option<Uuid>,
    intent: CheckIntent,
) -> Result<Option<Connection>> {
    if let Some(id) = requested {
        return registry.get(id).cloned().map(Some);
    }
    if intent == CheckIntent::Startup {
        return registry
            .select_startup()
            .map(|connection| connection.cloned());
    }
    let recent = registry
        .connections
        .iter()
        .filter(|connection| connection.last_connected_at.is_some())
        .max_by_key(|connection| connection.last_connected_at);
    Ok(recent
        .or_else(|| {
            registry
                .default_connection
                .and_then(|id| registry.get(id).ok())
        })
        .or_else(|| (registry.connections.len() == 1).then(|| &registry.connections[0]))
        .cloned())
}

impl LoginConnection {
    pub fn ready(&self) -> bool {
        self.status == Status::Ready
    }

    pub fn retry(&mut self) {
        if self.status == Status::Checking {
            return;
        }
        if let Err(error) = self.start(CheckIntent::Retry) {
            self.fail(error);
        }
    }

    fn fail(&mut self, error: anyhow::Error) {
        tracing::warn!("Connection failed: {error:#}");
        self.status = Status::Unavailable;
        self.error = error.to_string();
        self.identity_change = None;
        self.confirmation_pending = false;
        if let Some(changed) = error.downcast_ref::<ServerIdentityChanged>() {
            self.status = Status::IdentityChanged;
            if self
                .connection
                .as_ref()
                .is_some_and(|connection| !connection.managed)
            {
                self.identity_change = Some(ServerIdentityChanged {
                    expected: changed.expected,
                    actual: changed.actual,
                    endpoint: changed.endpoint.clone(),
                });
                self.confirmation_pending = true;
            } else {
                self.error = "Contact your administrator or choose another server.".into();
            }
        }
    }

    pub fn take_identity_confirmation(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.confirmation_pending) {
            return None;
        }
        let changed = self.identity_change.as_ref()?;
        Some(format!(
            "This server has a different identity from your last connection. Continue only if you expected it to be reset or replaced. Your previous saved sign-in will be forgotten.\n\nServer address: {}\nPrevious server ID: {}\nCurrent server ID: {}",
            changed.endpoint, changed.expected, changed.actual,
        ))
    }

    pub fn trust_identity(&mut self) {
        if self.status != Status::IdentityChanged {
            return;
        }
        let Some(changed) = self.identity_change.take() else {
            return;
        };
        let Some(id) = self.connection.as_ref().map(|connection| connection.id) else {
            return;
        };
        self.confirmation_pending = false;
        self.error.clear();
        self.status = Status::Checking;
        self.task = Some(tokio::spawn(async move {
            anyhow::ensure!(
                super::session().is_err(),
                "Disconnect before trusting a different server"
            );
            let store = super::store()?;
            kompress_app::connection_management::runtime::trust_server_identity(
                &store,
                id,
                changed.expected,
                changed.actual,
                changed.endpoint,
            )
            .await?;
            VerifiedConnection::open_detected(store, id).await.map(Some)
        }));
    }

    fn start(&mut self, intent: CheckIntent) -> Result<()> {
        self.error.clear();
        self.identity_change = None;
        self.confirmation_pending = false;
        let store = super::store()?;
        let registry = store.load()?;
        let active = super::selected_id().ok();
        let startup_request = super::startup_request()?;
        let requested = self
            .connection
            .as_ref()
            .map(|connection| connection.id)
            .or(active)
            .or_else(|| startup_request.and_then(|request| request.selected_id));
        self.connection = select_server(&registry, requested, intent)?;
        let current = self.connection.as_ref().is_some_and(|connection| {
            active == Some(connection.id)
                && super::endpoint().ok().as_deref() == Some(connection.endpoint.as_str())
        });
        if intent == CheckIntent::Startup && current {
            self.status = Status::Ready;
            return Ok(());
        }
        let selected = self.connection.as_ref().map(|connection| connection.id);
        if selected.is_none() && !registry.connections.is_empty() {
            self.status = Status::Choose;
            return Ok(());
        }
        let endpoint = if selected.is_none() {
            Some(super::configured_endpoint()?)
        } else {
            None
        };
        self.status = Status::Checking;
        let connection = self.connection.clone();
        self.task = Some(tokio::spawn(async move {
            if current {
                kompress_app::connection_management::runtime::probe(
                    connection.as_ref().context("Selected server is unavailable")?,
                )
                .await?;
                return Ok(None);
            }
            match selected {
                Some(id) => VerifiedConnection::open_detected(store, id).await.map(Some),
                None => VerifiedConnection::discover(
                    store,
                    endpoint.as_deref().context("Discovery address is unavailable")?,
                )
                .await
                .map(Some),
            }
        }));
        Ok(())
    }

    pub async fn poll(&mut self) -> Option<VerifiedConnection> {
        if self.status == Status::Initial {
            if let Err(error) = self.start(CheckIntent::Startup) {
                self.fail(error);
            }
        }
        if self.task.as_ref().is_some_and(|task| task.is_finished()) {
            let Some(task) = self.task.take() else {
                return None;
            };
            let result = task
                .await
                .context("Connection worker stopped")
                .and_then(|result| result);
            match result {
                Ok(Some(verified)) => {
                    self.connection = Some(verified.connection.clone());
                    self.status = Status::Ready;
                    return Some(verified);
                }
                Ok(None) => self.status = Status::Ready,
                Err(error) => self.fail(error),
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kompress_app::connection_management::Startup;

    #[test]
    fn changed_identity_requests_confirmation_without_trusting_it() {
        let mut saved = Connection::new("Office".into(), "https://office.example").unwrap();
        let expected = Uuid::new_v4();
        let actual = Uuid::new_v4();
        saved.server_id = Some(expected);
        let mut connection = LoginConnection::default();
        connection.connection = Some(saved.clone());
        connection.fail(
            anyhow::Error::new(ServerIdentityChanged {
                expected,
                actual,
                endpoint: saved.endpoint.clone(),
            })
            .context("Connection check failed"),
        );
        assert_eq!(connection.status, Status::IdentityChanged);
        assert!(!connection.ready());
        let message = connection.take_identity_confirmation().unwrap();
        assert!(message.contains(&saved.endpoint));
        assert!(message.contains(&expected.to_string()));
        assert!(message.contains(&actual.to_string()));
        assert!(connection.take_identity_confirmation().is_none());
        assert_eq!(
            connection.connection.as_ref().unwrap().server_id,
            Some(expected)
        );
        assert!(connection.task.is_none());
        connection.fail(anyhow::anyhow!("Server unreachable"));
        assert!(connection.identity_change.is_none());
        assert!(connection.take_identity_confirmation().is_none());
    }

    #[test]
    fn managed_identity_changes_cannot_be_accepted_in_the_client() {
        let mut saved = Connection::new("Office".into(), "https://office.example").unwrap();
        saved.managed = true;
        let mut connection = LoginConnection::default();
        connection.connection = Some(saved.clone());
        connection.fail(
            ServerIdentityChanged {
                expected: Uuid::new_v4(),
                actual: Uuid::new_v4(),
                endpoint: saved.endpoint,
            }
            .into(),
        );
        assert_eq!(connection.status, Status::IdentityChanged);
        assert!(connection.take_identity_confirmation().is_none());
        connection.trust_identity();
        assert!(connection.task.is_none());
        assert!(!connection.ready());
    }

    #[test]
    fn startup_asks_on_login_and_retry_can_reopen_the_last_server() {
        let mut office = Connection::new("Office".into(), "https://office.example").unwrap();
        office.last_connected_at = Some(jiff::Timestamp::from_second(100).unwrap());
        let registry = Registry {
            startup: Startup::Ask,
            connections: vec![office.clone()],
            ..Default::default()
        };
        assert!(
            select_server(&registry, None, CheckIntent::Startup)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            select_server(&registry, None, CheckIntent::Retry)
                .unwrap()
                .unwrap()
                .id,
            office.id
        );
        assert_eq!(
            select_server(&registry, Some(office.id), CheckIntent::Startup)
                .unwrap()
                .unwrap()
                .id,
            office.id
        );
    }

    #[test]
    fn startup_uses_shared_default_and_does_not_guess_between_servers() {
        let office = Connection::new("Office".into(), "https://office.example").unwrap();
        let home = Connection::new("Home".into(), "https://home.example").unwrap();
        let mut registry = Registry {
            connections: vec![office.clone(), home],
            ..Default::default()
        };
        assert!(
            select_server(&registry, None, CheckIntent::Startup)
                .unwrap()
                .is_none()
        );
        assert!(
            select_server(&registry, None, CheckIntent::Retry)
                .unwrap()
                .is_none()
        );
        registry.default_connection = Some(office.id);
        assert_eq!(
            select_server(&registry, None, CheckIntent::Startup)
                .unwrap()
                .unwrap()
                .id,
            office.id
        );
        assert!(select_server(&registry, Some(Uuid::new_v4()), CheckIntent::Startup).is_err());
    }

    #[test]
    fn failed_check_keeps_server_details_and_blocks_sign_in() {
        let office = Connection::new("Office".into(), "https://office.example").unwrap();
        let mut connection = LoginConnection::default();
        connection.connection = Some(office.clone());
        connection.status = Status::Checking;
        connection.fail(anyhow::anyhow!("Server unavailable"));
        assert_eq!(connection.status, Status::Unavailable);
        assert_eq!(connection.connection.as_ref().unwrap().id, office.id);
        assert!(!connection.ready());
        assert_eq!(connection.error, "Server unavailable");
    }
}
