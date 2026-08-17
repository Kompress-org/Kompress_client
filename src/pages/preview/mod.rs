pub mod runtime;

use crate::config::binds::Config;
use crate::config::colors::themes::Theme;
use crate::pages::forms::FormState;
use crate::pages::forms::carry_preview as carry;
use crate::pages::ledger::preview as ledger;
use crate::services::grpc_client::GrpcClient;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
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
    /// Built here, from state the client already holds.
    Local(LocalPreview),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemotePreview {
    Ledger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalPreview {
    Carry,
}

pub const PROVIDERS: [PreviewProvider; 2] = [
    PreviewProvider::Remote(RemotePreview::Ledger),
    PreviewProvider::Local(LocalPreview::Carry),
];

impl PreviewProvider {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Remote(RemotePreview::Ledger) => ledger::LEDGER_PREVIEW_KIND,
            Self::Local(LocalPreview::Carry) => carry::CARRY_PREVIEW_KIND,
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Remote(RemotePreview::Ledger) => ledger::DESCRIPTION,
            Self::Local(LocalPreview::Carry) => carry::DESCRIPTION,
        }
    }

    /// Whether this preview opens by itself as the user moves between rows.
    pub fn automatic_enabled(self, config: &Config) -> bool {
        match self {
            Self::Remote(RemotePreview::Ledger) => config.ledger.automatic_preview,
            Self::Local(LocalPreview::Carry) => config.carry.automatic_preview,
        }
    }

    /// What this preview would show for the given form, if anything.
    pub fn resolve_form(self, form: &FormState) -> Option<PreviewTarget> {
        match self {
            Self::Remote(RemotePreview::Ledger) => ledger::resolve_form(form),
            Self::Local(LocalPreview::Carry) => Some(carry::target(form)),
        }
    }

    /// The pane's title before its contents exist.
    pub fn pending_title(self, target: &PreviewTarget) -> String {
        match self {
            Self::Remote(RemotePreview::Ledger) => ledger::pending_title(target),
            Self::Local(LocalPreview::Carry) => carry::pending_title(target),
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
        }
    }
}

impl LocalPreview {
    /// The form this preview is built from. A visible preview finds its form
    /// through here, so the runtime never has to know how a target is spelled.
    pub fn form_path(self, target: &PreviewTarget) -> String {
        match self {
            Self::Carry => carry::form_path(target),
        }
    }

    /// Whether the form would still produce the same document. Cheap, so it can
    /// be asked every frame the preview is on screen.
    pub fn fingerprint(self, form: &FormState, session: &carry::CarryPreviewSession) -> u64 {
        match self {
            Self::Carry => carry::fingerprint(form, session.draft()),
        }
    }

    pub fn build(
        self,
        form: &FormState,
        session: &carry::CarryPreviewSession,
    ) -> Arc<dyn PreviewDocument> {
        match self {
            Self::Carry => carry::build(form, session.draft()),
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

/// What would open by itself for this form, if anything.
///
/// The carry preview is only automatic once the user has opened carry on this
/// form: unlike the ledger, carry rules live on ordinary forms everywhere, and
/// a pane appearing on all of them would be noise. Once it is open it comes
/// first, including on an accounting form that would otherwise show its ledger:
/// the user asked for carry, and the automatic one did not.
pub fn resolve_automatic_form(
    config: &Config,
    form: &FormState,
    carry_session: &carry::CarryPreviewSession,
) -> Option<PreviewTarget> {
    let carry = PreviewProvider::Local(LocalPreview::Carry);
    if carry.automatic_enabled(config) && carry_session.is_armed_for(&carry::path_of(form)) {
        return Some(carry::target(form));
    }
    providers()
        .iter()
        .filter(|provider| provider.automatic_enabled(config) && **provider != carry)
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
    let border_style = Style {
        bg: None,
        ..theme.border_active
    };
    let title = match state {
        Some(PreviewViewState::Loaded(document)) => document.title(),
        _ => provider(&target.kind)
            .map(|provider| provider.pending_title(target))
            .unwrap_or_else(|| format!("{} preview", target.kind)),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::forms::state::FieldDefinition;

    fn field(data_key: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_key.to_string(),
            display_name: data_key.to_string(),
            data_key: data_key.to_string(),
            data_type: "text".to_string(),
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    fn form() -> FormState {
        FormState::new(
            "sales".to_string(),
            "invoice_lines".to_string(),
            vec![field("document_number")],
        )
    }

    #[test]
    fn carry_stays_shut_on_a_form_the_user_has_not_opened_it_on() {
        let session = carry::CarryPreviewSession::default();

        assert_eq!(
            resolve_automatic_form(&Config::default(), &form(), &session),
            None
        );
    }

    #[test]
    fn carry_opens_by_itself_once_the_user_has_opened_it_on_this_form() {
        let mut session = carry::CarryPreviewSession::default();
        session.arm_committed("sales/invoice_lines");

        let target = resolve_automatic_form(&Config::default(), &form(), &session).unwrap();

        assert_eq!(target.kind, carry::CARRY_PREVIEW_KIND);
        assert_eq!(target.resource_id, "invoice_lines");
    }

    #[test]
    fn arming_carry_on_one_form_leaves_the_others_alone() {
        let mut session = carry::CarryPreviewSession::default();
        session.arm_committed("sales/invoices");

        assert_eq!(
            resolve_automatic_form(&Config::default(), &form(), &session),
            None
        );
    }

    #[test]
    fn turning_the_automatic_carry_preview_off_keeps_it_shut() {
        let mut config = Config::default();
        config.carry.automatic_preview = false;
        let mut session = carry::CarryPreviewSession::default();
        session.arm_committed("sales/invoice_lines");

        assert_eq!(resolve_automatic_form(&config, &form(), &session), None);
    }
}
