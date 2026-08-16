use super::{PreviewProvider, PreviewSource, PreviewTarget, PreviewViewState, provider};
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
    /// The kind the user asked for by hand. It outranks the automatic preview
    /// and, like it, is re-resolved against whatever row the form is on, so a
    /// manual preview follows the cursor instead of freezing on one row.
    pinned: Option<String>,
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

    /// Ask for `kind` beside the form, from now until the preview is closed or
    /// promoted to a pane of its own.
    pub fn pin_kind(&mut self, kind: impl Into<String>) {
        self.pinned = Some(kind.into());
    }

    pub fn pinned_kind(&self) -> Option<&str> {
        self.pinned.as_deref()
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
        // The view now owns a pane of its own; nothing left to keep beside the
        // form.
        self.pinned = None;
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
                // Built from the form by `refresh_visible_local`; there is
                // nothing here to ask the server for.
                Some(PreviewProvider::Local(_)) => continue,
                Some(PreviewProvider::Remote(remote)) => {
                    match remote.load(grpc_client, &target).await {
                        Ok(document) => PreviewViewState::Loaded(document),
                        Err(error) => PreviewViewState::Error(error),
                    }
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn form_buffer() -> BufferState {
        let mut buffer = BufferState::default();
        buffer.update_history(AppView::Form("profile.table".to_string()));
        buffer
    }

    fn source() -> PreviewSource {
        PreviewSource {
            profile_name: "profile".to_string(),
            table_name: "table".to_string(),
            row_id: 1,
        }
    }

    fn target() -> PreviewTarget {
        PreviewTarget::new("carry", "profile", "profile.table")
    }

    #[test]
    fn a_requested_preview_splits_beside_the_form_it_came_from() {
        let mut buffer = form_buffer();
        let mut runtime = PreviewRuntime::default();

        runtime.request_row_target(source(), Some(target()));
        assert!(runtime.apply_pending(&mut buffer));

        assert_eq!(buffer.panes().len(), 2, "the form pane was replaced");
        assert_eq!(
            buffer.active_pane_view(),
            Some(&AppView::Form("profile.table".to_string())),
            "focus left the form"
        );
        assert!(
            buffer
                .panes()
                .iter()
                .any(|pane| matches!(&pane.view, AppView::Preview { target } if target.kind == "carry")),
            "no preview pane"
        );
    }

    #[test]
    fn a_pinned_kind_survives_the_preview_being_suspended() {
        let mut buffer = form_buffer();
        let mut runtime = PreviewRuntime::default();
        runtime.pin_kind("carry");
        runtime.request_row_target(source(), Some(target()));
        runtime.apply_pending(&mut buffer);

        runtime.suspend();
        runtime.apply_pending(&mut buffer);

        assert_eq!(buffer.panes().len(), 1);
        assert_eq!(runtime.pinned_kind(), Some("carry"));
    }

    #[test]
    fn promoting_the_preview_to_its_own_pane_drops_the_pin() {
        let mut buffer = form_buffer();
        let mut runtime = PreviewRuntime::default();
        runtime.pin_kind("carry");
        runtime.request_row_target(source(), Some(target()));
        runtime.apply_pending(&mut buffer);

        let view = AppView::Preview { target: target() };
        assert!(runtime.promote_matching(&mut buffer, &view));
        assert_eq!(runtime.pinned_kind(), None);
        assert_eq!(buffer.active_pane_view(), Some(&view));
    }
}
