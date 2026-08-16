use super::render_journal;
use crate::config::colors::themes::Theme;
use crate::config::binds::Config;
use crate::pages::forms::FormState;
use crate::pages::preview::{
    PreviewContent, PreviewDocument, PreviewProvider, PreviewTarget, RemotePreviewLoader,
};
use crate::services::grpc_client::GrpcClient;
use async_trait::async_trait;
use common::proto::komp_ac::accounting::Journal;
use ratatui::{Frame, layout::Rect};
use std::sync::Arc;

pub const LEDGER_PREVIEW_KIND: &str = "ledger";

pub struct LedgerPreviewProvider;

pub static LEDGER_PREVIEW_PROVIDER: LedgerPreviewProvider = LedgerPreviewProvider;

pub fn target(profile_name: impl Into<String>, journal_id: i64) -> PreviewTarget {
    PreviewTarget::new(
        LEDGER_PREVIEW_KIND,
        profile_name,
        journal_id.to_string(),
    )
}

fn journal_id(target: &PreviewTarget) -> Result<i64, String> {
    target
        .resource_id
        .parse::<i64>()
        .map_err(|_| format!("Invalid ledger resource id '{}'.", target.resource_id))
}

impl PreviewProvider for LedgerPreviewProvider {
    fn kind(&self) -> &'static str {
        LEDGER_PREVIEW_KIND
    }

    fn content(&self) -> PreviewContent<'_> {
        PreviewContent::Remote(self)
    }

    fn description(&self) -> &'static str {
        "Open the current row's ledger as a read-only buffer"
    }

    fn automatic_enabled(&self, config: &Config) -> bool {
        config.ledger.automatic_preview
    }

    fn resolve_form(&self, form: &FormState) -> Option<PreviewTarget> {
        form.journal_id
            .map(|journal_id| target(form.profile_name.clone(), journal_id))
    }

    fn pending_title(&self, target: &PreviewTarget) -> String {
        journal_id(target)
            .map(|journal_id| format!("Ledger #{journal_id}"))
            .unwrap_or_else(|_| "Ledger preview".to_string())
    }
}

#[async_trait]
impl RemotePreviewLoader for LedgerPreviewProvider {
    async fn load(
        &self,
        grpc_client: &mut GrpcClient,
        target: &PreviewTarget,
    ) -> Result<Arc<dyn PreviewDocument>, String> {
        let journal_id = journal_id(target)?;
        grpc_client
            .get_journal(target.profile_name.clone(), journal_id)
            .await
            .map(|journal| Arc::new(LedgerDocument { journal }) as Arc<dyn PreviewDocument>)
            .map_err(|error| format!("Failed to load ledger #{journal_id}: {error:#}"))
    }
}

#[derive(Debug)]
struct LedgerDocument {
    journal: Journal,
}

impl PreviewDocument for LedgerDocument {
    fn title(&self) -> String {
        format!("{} · #{}", self.journal.journal_name, self.journal.id)
    }

    fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        render_journal(frame, area, theme, &self.journal);
    }
}
