pub mod runtime;

use crate::config::binds::Config;
use crate::config::colors::themes::Theme;
use crate::pages::accounting::{report, state::ReportKind};
use crate::pages::forms::FormState;
use crate::pages::ledger::preview as ledger;
use crate::services::grpc_client::GrpcClient;
use ratatui::{
    Frame,
    layout::Rect,
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use std::fmt::Debug;
use std::sync::Arc;

pub use runtime::PreviewRuntime;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PreviewTarget {
    pub kind: String,
    pub profile_name: String,
    pub resource_id: String,
}

impl PreviewTarget {
    pub fn new(
        kind: impl Into<String>,
        profile_name: impl Into<String>,
        resource_id: impl Into<String>,
    ) -> Self {
        Self {
            kind: kind.into(),
            profile_name: profile_name.into(),
            resource_id: resource_id.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewSource {
    pub profile_name: String,
    pub table_name: String,
    pub row_id: i64,
}

impl PreviewSource {
    pub fn from_form(form: &FormState) -> Self {
        Self {
            profile_name: form.profile_name.clone(),
            table_name: form.table_name.clone(),
            row_id: form.id,
        }
    }
}

pub trait PreviewDocument: Debug + Send + Sync {
    fn handle_action(&mut self, _: &crate::interaction::action::ResolvedAction) -> bool {
        false
    }
    fn title(&self) -> String;
    fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme);
}

#[derive(Debug, Clone)]
pub enum PreviewViewState {
    Loaded(Arc<dyn PreviewDocument>),
    Error(String),
}

/// Every preview the client knows how to show. The list is closed, so adding
/// one is a compiler error everywhere it has to be handled rather than a
/// surprise at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewProvider {
    /// Fetched from the server.
    Remote(RemotePreview),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemotePreview {
    Ledger,
    Accounting(ReportKind),
}

pub const PROVIDERS: [PreviewProvider; 5] = [
    PreviewProvider::Remote(RemotePreview::Ledger),
    PreviewProvider::Remote(RemotePreview::Accounting(ReportKind::Trial)),
    PreviewProvider::Remote(RemotePreview::Accounting(ReportKind::Book)),
    PreviewProvider::Remote(RemotePreview::Accounting(ReportKind::Denomination)),
    PreviewProvider::Remote(RemotePreview::Accounting(ReportKind::Opening)),
];

impl PreviewProvider {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Remote(RemotePreview::Ledger) => ledger::LEDGER_PREVIEW_KIND,
            Self::Remote(RemotePreview::Accounting(kind)) => kind.name(),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Remote(RemotePreview::Ledger) => ledger::DESCRIPTION,
            Self::Remote(RemotePreview::Accounting(_)) => {
                "Open the selected accounting period report"
            }
        }
    }

    /// Whether this preview opens by itself as the user moves between rows.
    pub fn automatic_enabled(self, config: &Config) -> bool {
        match self {
            Self::Remote(RemotePreview::Ledger) => config.ledger.automatic_preview,
            Self::Remote(RemotePreview::Accounting(_)) => false,
        }
    }

    /// What this preview would show for the given form, if anything.
    pub fn resolve_form(self, form: &FormState) -> Option<PreviewTarget> {
        match self {
            Self::Remote(RemotePreview::Ledger) => ledger::resolve_form(form),
            Self::Remote(RemotePreview::Accounting(_)) => None,
        }
    }

    /// The pane's title before its contents exist.
    pub fn pending_title(self, target: &PreviewTarget) -> String {
        match self {
            Self::Remote(RemotePreview::Ledger) => ledger::pending_title(target),
            Self::Remote(RemotePreview::Accounting(kind)) => format!(
                "{} / {} / #{}",
                target.profile_name,
                kind.name(),
                target.resource_id
            ),
        }
    }
}

impl RemotePreview {
    pub async fn load(
        self,
        grpc_client: &mut GrpcClient,
        target: &PreviewTarget,
    ) -> Result<Arc<dyn PreviewDocument>, String> {
        match self {
            Self::Ledger => ledger::load(grpc_client, target).await,
            Self::Accounting(kind) => report::load(grpc_client, target, kind).await,
        }
    }
}

pub fn providers() -> &'static [PreviewProvider] {
    &PROVIDERS
}

pub fn provider(kind: &str) -> Option<PreviewProvider> {
    providers()
        .iter()
        .copied()
        .find(|provider| provider.kind() == kind)
}

pub fn resolve_form(kind: &str, form: &FormState) -> Option<PreviewTarget> {
    provider(kind)?.resolve_form(form)
}

pub fn resolve_automatic_form(config: &Config, form: &FormState) -> Option<PreviewTarget> {
    providers()
        .iter()
        .filter(|provider| provider.automatic_enabled(config))
        .find_map(|provider| provider.resolve_form(form))
}

pub fn render_preview(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    target: &PreviewTarget,
    state: Option<&PreviewViewState>,
    _focused: bool,
) {
    let title = match state {
        Some(PreviewViewState::Loaded(document)) => document.title(),
        _ => provider(&target.kind)
            .map(|provider| provider.pending_title(target))
            .unwrap_or_else(|| format!("{} preview", target.kind)),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.border)
        .title(format!(" {title} "))
        .style(theme.app_bg);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    match state {
        Some(PreviewViewState::Loaded(document)) => document.render(frame, inner, theme),
        Some(PreviewViewState::Error(error)) => frame.render_widget(
            Paragraph::new(error.as_str())
                .style(theme.error)
                .wrap(Wrap { trim: false }),
            inner,
        ),
        None => frame.render_widget(
            Paragraph::new(format!("Loading {}…", target.kind)).style(theme.muted),
            inner,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carry_preview_is_not_registered() {
        assert!(provider("carry").is_none());
        assert!(provider("ledger").is_some());
    }
}
