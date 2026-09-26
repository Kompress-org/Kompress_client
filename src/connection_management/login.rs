use anyhow::{Context, Result};
use komp_app::connection_management::{Connection, Registry, runtime::VerifiedConnection};
use uuid::Uuid;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    #[default]
    Initial,
    Checking,
    Ready,
    Choose,
    Unavailable,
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
        self.status = Status::Unavailable;
        self.error = format!("{error:#}");
    }

    fn start(&mut self, intent: CheckIntent) -> Result<()> {
        self.error.clear();
        let store = super::store()?;
        let registry = store.load()?;
        let active = super::selected_id().ok();
        let requested = self
            .connection
            .as_ref()
            .map(|connection| connection.id)
            .or(active)
            .or_else(|| super::startup_request().and_then(|request| request.selected_id));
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
                komp_app::connection_management::runtime::probe(
                    connection.as_ref().expect("selected server"),
                )
                .await?;
                return Ok(None);
            }
            match selected {
                Some(id) => VerifiedConnection::open_detected(store, id).await.map(Some),
                None => VerifiedConnection::discover(
                    store,
                    endpoint.as_deref().expect("discovery address"),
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
            let result = self
                .task
                .take()
                .expect("completed connection task")
                .await
                .context("Connection worker stopped")
                .and_then(|result| result);
            match result {
                Ok(Some(verified)) => {
                    self.connection = Some(verified.connection.clone());
                    self.status = Status::Ready;
                    if super::selected_id().ok() != Some(verified.connection.id)
                        || super::endpoint().ok().as_deref()
                            != Some(verified.connection.endpoint.as_str())
                    {
                        return Some(verified);
                    }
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
    use komp_app::connection_management::Startup;

    #[test]
    fn startup_asks_on_login_and_retry_can_reopen_the_last_server() {
        let mut office = Connection::new("Office".into(), "https://office.example").unwrap();
        office.last_connected_at = Some(100);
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
