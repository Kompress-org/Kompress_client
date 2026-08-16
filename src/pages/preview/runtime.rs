use super::{PreviewContent, PreviewSource, PreviewTarget, PreviewViewState, provider};
use crate::buffer::{AppView, BufferState, TemporaryPaneReplacement};
use crate::services::grpc_client::GrpcClient;
use std::collections::HashMap;
use tui_pages::PaneSplit;

#[derive(Debug, Clone)]
enum PreviewRequest {
    Show(PreviewTarget),
    Close,
}

#[derive(Debug, Clone, Default)]
pub struct PreviewRuntime {
    views: HashMap<PreviewTarget, PreviewViewState>,
    /// What each locally built view was made from, so it is rebuilt when its
    /// inputs move and left alone when they do not.
    local: HashMap<PreviewTarget, u64>,
    replacement: Option<TemporaryPaneReplacement>,
    source: Option<PreviewSource>,
    desired: Option<PreviewTarget>,
    pending: Option<PreviewRequest>,
}

impl PreviewRuntime {
    pub fn invalidate(&mut self, target: Option<PreviewTarget>) {
        if let Some(target) = target {
            self.views.remove(&target);
            self.local.remove(&target);
        }
    }

    /// Whether a locally built view is missing or was built from inputs that
    /// have since moved. Asked before building the document, so an unchanged
    /// form costs a hash rather than a rebuild.
    pub fn needs_local_view(&self, target: &PreviewTarget, fingerprint: u64) -> bool {
        self.local.get(target) != Some(&fingerprint) || !self.views.contains_key(target)
    }

    /// Install a view built from state the client already holds.
    pub fn seed_local_view(
        &mut self,
        target: PreviewTarget,
        fingerprint: u64,
        document: std::sync::Arc<dyn super::PreviewDocument>,
    ) {
        self.local.insert(target.clone(), fingerprint);
        self.views
            .insert(target, PreviewViewState::Loaded(document));
    }

    pub fn request_row_target(
        &mut self,
        source: PreviewSource,
        desired: Option<PreviewTarget>,
    ) {
        if self.source.as_ref() == Some(&source) && self.desired == desired {
            return;
        }
        self.source = Some(source);
        self.desired = desired.clone();
        self.pending = match desired {
            Some(target) => {
                self.views.remove(&target);
                Some(PreviewRequest::Show(target))
            }
            None => Some(PreviewRequest::Close),
        };
    }

    pub fn view(&self, target: &PreviewTarget) -> Option<&PreviewViewState> {
        self.views.get(target)
    }

    pub fn suspend(&mut self) {
        if self.desired.is_none() && self.replacement.is_none() {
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
        let Some(replacement) = self.replacement.as_ref() else {
            return false;
        };
        if buffer.transient_pane_view(replacement) != Some(target) {
            return false;
        }
        if !buffer.promote_transient_view(replacement) {
            return false;
        }

        self.replacement = None;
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
            PreviewRequest::Show(target) => self.show(buffer, target),
            PreviewRequest::Close => self.close(buffer),
        }
    }

    pub async fn sync_visible(
        &mut self,
        grpc_client: &mut GrpcClient,
        buffer: &BufferState,
    ) -> bool {
        let targets = buffer
            .panes()
            .iter()
            .filter_map(|pane| match &pane.view {
                AppView::Preview { target } => Some(target.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut changed = false;

        for target in targets {
            if self.views.contains_key(&target) {
                continue;
            }
            let state = match provider(&target.kind) {
                Some(provider) => match provider.content() {
                    // Seeded by whoever holds the state it is built from; there
                    // is nothing here to ask the server for.
                    PreviewContent::Local => continue,
                    PreviewContent::Remote(loader) => {
                        match loader.load(grpc_client, &target).await {
                            Ok(document) => PreviewViewState::Loaded(document),
                            Err(error) => PreviewViewState::Error(error),
                        }
                    }
                },
                None => PreviewViewState::Error(format!(
                    "Preview provider '{}' is not available",
                    target.kind
                )),
            };
            self.views.insert(target, state);
            changed = true;
        }

        changed
    }

    fn show(&mut self, buffer: &mut BufferState, target: PreviewTarget) -> bool {
        let target = AppView::Preview { target };
        if let Some(replacement) = &self.replacement
            && buffer.transient_pane_view(replacement) == Some(&target)
        {
            return false;
        }

        let changed = self.close(buffer);
        if buffer.contains_view(&target) {
            return changed;
        }

        self.replacement = Some(buffer.open_transient_view(target, PaneSplit::Vertical));
        true
    }

    fn close(&mut self, buffer: &mut BufferState) -> bool {
        let Some(replacement) = self.replacement.take() else {
            return false;
        };
        if buffer
            .transient_pane_view(&replacement)
            .is_some_and(AppView::is_preview)
        {
            buffer.close_transient_view(replacement)
        } else {
            false
        }
    }
}
