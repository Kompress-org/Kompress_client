use super::{LedgerKey, LedgerViewState};
use crate::buffer::{AppView, BufferState, TemporaryPaneReplacement};
use crate::services::grpc_client::GrpcClient;
use std::collections::HashMap;
use tui_pages::PaneSplit;

#[derive(Debug, Clone)]
enum PreviewRequest {
    Show(LedgerKey),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PreviewSource {
    profile_name: String,
    table_name: String,
    row_id: i64,
}

#[derive(Debug, Clone, Default)]
// TODO(preview-generalization): Extract the transient lifecycle, promotion, visible-resource
// discovery, and cache invalidation into a preview runtime that is independent of LedgerKey and
// LedgerViewState. Each preview kind should provide its source-to-resource resolver and async
// loader, while retaining the shared TemporaryPaneReplacement behavior.
pub struct LedgerPreviewRuntime {
    views: HashMap<LedgerKey, LedgerViewState>,
    lease: Option<TemporaryPaneReplacement>,
    source: Option<PreviewSource>,
    desired: Option<LedgerKey>,
    pending: Option<PreviewRequest>,
}

impl LedgerPreviewRuntime {
    pub fn invalidate_server_state(
        &mut self,
        profile_name: impl Into<String>,
        journal_id: Option<i64>,
    ) {
        if let Some(journal_id) = journal_id {
            self.views
                .remove(&LedgerKey::new(profile_name, journal_id));
        }
    }

    pub fn request_row_state(
        &mut self,
        profile_name: impl Into<String>,
        table_name: impl Into<String>,
        row_id: i64,
        journal_id: Option<i64>,
    ) {
        let profile_name = profile_name.into();
        let source = PreviewSource {
            profile_name: profile_name.clone(),
            table_name: table_name.into(),
            row_id,
        };
        let desired = journal_id.map(|journal_id| LedgerKey::new(profile_name, journal_id));
        if self.source.as_ref() == Some(&source) && self.desired == desired {
            return;
        }
        self.source = Some(source);
        self.desired = desired.clone();
        self.pending = match desired {
            Some(key) => {
                self.views.remove(&key);
                Some(PreviewRequest::Show(key))
            }
            None => Some(PreviewRequest::Close),
        };
    }

    pub fn view(&self, key: &LedgerKey) -> Option<&LedgerViewState> {
        self.views.get(key)
    }

    pub fn suspend(&mut self) {
        if self.desired.is_none() && self.lease.is_none() {
            return;
        }
        self.desired = None;
        self.pending = Some(PreviewRequest::Close);
    }

    pub fn promote_matching(
        &mut self,
        buffer: &mut BufferState,
        target: &AppView,
    ) -> bool {
        let Some(lease) = self.lease.as_ref() else {
            return false;
        };
        if buffer.transient_pane_view(lease) != Some(target) {
            return false;
        }
        if !buffer.promote_transient_view(lease) {
            return false;
        }

        self.lease = None;
        self.source = None;
        self.desired = None;
        self.pending = None;
        true
    }

    pub fn apply_pending(&mut self, buffer: &mut BufferState) -> bool {
        let Some(request) = self.pending.take() else {
            return false;
        };
        match request {
            PreviewRequest::Show(key) => self.show(buffer, key),
            PreviewRequest::Close => self.close(buffer),
        }
    }

    pub async fn sync_visible(
        &mut self,
        grpc_client: &mut GrpcClient,
        buffer: &BufferState,
    ) -> bool {
        let ledger_keys = buffer
            .panes()
            .iter()
            .filter_map(|pane| match &pane.view {
                AppView::Ledger {
                    profile_name,
                    journal_id,
                } if *journal_id > 0 => Some(LedgerKey::new(profile_name.clone(), *journal_id)),
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut changed = false;

        for key in ledger_keys {
            if self.views.contains_key(&key) {
                continue;
            }
            let state = match grpc_client
                .get_journal(key.profile_name.clone(), key.journal_id)
                .await
            {
                Ok(journal) => LedgerViewState::Loaded(journal),
                Err(error) => LedgerViewState::Error(format!(
                    "Failed to load ledger #{}: {:#}",
                    key.journal_id, error
                )),
            };
            self.views.insert(key, state);
            changed = true;
        }

        changed
    }

    fn show(&mut self, buffer: &mut BufferState, key: LedgerKey) -> bool {
        let target = AppView::Ledger {
            profile_name: key.profile_name,
            journal_id: key.journal_id,
        };
        if let Some(lease) = &self.lease
            && buffer.transient_pane_view(lease) == Some(&target)
        {
            return false;
        }

        let changed = self.close(buffer);
        if buffer.contains_view(&target) {
            return changed;
        }

        self.lease = Some(buffer.open_transient_view(target, PaneSplit::Vertical));
        true
    }

    fn close(&mut self, buffer: &mut BufferState) -> bool {
        let Some(lease) = self.lease.take() else {
            return false;
        };
        if buffer
            .transient_pane_view(&lease)
            .is_some_and(AppView::is_ledger)
        {
            buffer.close_transient_view(lease)
        } else {
            false
        }
    }
}
