pub mod runtime;

use crate::config::colors::themes::Theme;
use crate::config::binds::Config;
use crate::pages::forms::FormState;
use crate::services::grpc_client::GrpcClient;
use async_trait::async_trait;
use ratatui::{
    Frame,
    layout::Rect,
    widgets::{Block, Borders, Paragraph, Wrap},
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
    fn title(&self) -> String;
    fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme);
}

#[derive(Debug, Clone)]
pub enum PreviewViewState {
    Loaded(Arc<dyn PreviewDocument>),
    Error(String),
}

/// Where a preview's content comes from. A provider says this once, and the
/// answer decides whether it must supply a loader at all — so a preview built
/// from state the client already holds has no unreachable fetch to write.
pub enum PreviewContent<'a> {
    /// Fetched from the server by this loader.
    Remote(&'a dyn RemotePreviewLoader),
    /// Built by whoever holds the state it is made from, and handed to the
    /// runtime through [`PreviewRuntime::seed_local_view`].
    Local,
}

impl PreviewContent<'_> {
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local)
    }
}

#[async_trait]
pub trait RemotePreviewLoader: Sync {
    async fn load(
        &self,
        grpc_client: &mut GrpcClient,
        target: &PreviewTarget,
    ) -> Result<Arc<dyn PreviewDocument>, String>;
}

pub trait PreviewProvider: Sync {
    fn kind(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn automatic_enabled(&self, _config: &Config) -> bool {
        false
    }
    fn content(&self) -> PreviewContent<'_>;
    fn resolve_form(&self, form: &FormState) -> Option<PreviewTarget>;
    fn pending_title(&self, target: &PreviewTarget) -> String;
}

static PROVIDERS: [&dyn PreviewProvider; 2] = [
    &crate::pages::ledger::preview::LEDGER_PREVIEW_PROVIDER,
    &crate::pages::forms::carry_preview::CARRY_PREVIEW_PROVIDER,
];

pub fn providers() -> &'static [&'static dyn PreviewProvider] {
    &PROVIDERS
}

pub fn provider(kind: &str) -> Option<&'static dyn PreviewProvider> {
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
    focused: bool,
) {
    let border_style = if focused {
        theme.border_active
    } else {
        theme.border
    };
    let title = match state {
        Some(PreviewViewState::Loaded(document)) => document.title(),
        _ => provider(&target.kind)
            .map(|provider| provider.pending_title(target))
            .unwrap_or_else(|| format!("{} preview", target.kind)),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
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
