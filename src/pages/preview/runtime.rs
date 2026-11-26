use super::{PreviewProvider, PreviewSource, PreviewTarget, PreviewViewState, provider};
use crate::buffer::{AppView, BufferState, PaneEditors, TemporaryPaneReplacement};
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
    pub fn invalidate_accounting(&mut self) {
        self.views.retain(|target, _| {
            !matches!(
                provider(&target.kind),
                Some(PreviewProvider::Remote(super::RemotePreview::Accounting(_)))
            )
        });
    }

    /// The runtime is the only owner of a loaded document, so it can change it.
    // TODO: Store `Box<dyn PreviewDocument>` instead of `Arc<dyn PreviewDocument>`
    // so sole ownership is enforced at compile time; if anything ever clones the
    // `Arc`, `Arc::get_mut` will silently return `None` and drop scroll actions.
    pub fn handle_action(
        &mut self,
        target: &PreviewTarget,
        action: &crate::interaction::action::ResolvedAction,
    ) -> bool {
        match self.views.get_mut(target) {
            Some(PreviewViewState::Loaded(document)) => std::sync::Arc::get_mut(document)
                .is_some_and(|document| document.handle_action(action)),
            _ => false,
        }
    }

    pub fn invalidate(&mut self, target: Option<PreviewTarget>) {
        if let Some(target) = target {
            self.views.remove(&target);
        }
    }

    pub fn request_row_target(&mut self, source: PreviewSource, desired: Option<PreviewTarget>) {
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
        pane_editors: &mut PaneEditors,
        target: &AppView,
    ) -> bool {
        let Some(replacement) = self.replacement.as_ref() else {
            return false;
        };
        if crate::buffer::transient_pane_view(buffer, replacement) != Some(target) {
            return false;
        }
        if !pane_editors.promote_transient_view(buffer, replacement) {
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

    pub fn apply_pending(
        &mut self,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
    ) -> bool {
        let Some(request) = self.pending.take() else {
            return false;
        };
        match request {
            PreviewRequest::Show(target) => self.show(buffer, pane_editors, target),
            PreviewRequest::Close => self.close(buffer, pane_editors),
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

    fn show(
        &mut self,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        target: PreviewTarget,
    ) -> bool {
        let target = AppView::Preview { target };
        if let Some(replacement) = &self.replacement
            && crate::buffer::transient_pane_view(buffer, replacement) == Some(&target)
        {
            return false;
        }

        let changed = self.close(buffer, pane_editors);
        if crate::buffer::contains_view(buffer, &target) {
            return changed;
        }

        self.replacement =
            Some(pane_editors.open_transient_view(buffer, target, PaneSplit::Vertical));
        true
    }

    fn close(&mut self, buffer: &mut BufferState, pane_editors: &mut PaneEditors) -> bool {
        let Some(replacement) = self.replacement.take() else {
            return false;
        };
        if crate::buffer::transient_pane_view(buffer, &replacement).is_some_and(AppView::is_preview)
        {
            pane_editors.close_transient_view(buffer, replacement)
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form_buffer() -> (crate::buffer::BufferState, crate::buffer::PaneEditors) {
        let mut buffer = crate::buffer::BufferState::new(AppView::Intro);
        let mut editors = crate::buffer::PaneEditors::default();
        editors.navigate_to(&mut buffer, AppView::Form("profile.table".to_string()));
        (buffer, editors)
    }

    fn source() -> PreviewSource {
        PreviewSource {
            profile_name: "profile".to_string(),
            table_name: "table".to_string(),
            row_id: 1,
        }
    }

    fn target() -> PreviewTarget {
        PreviewTarget::new("ledger", "profile", "profile.table")
    }

    #[test]
    fn a_requested_preview_splits_beside_the_form_it_came_from() {
        let (mut buffer, mut pane_editors) = form_buffer();
        let mut runtime = PreviewRuntime::default();

        runtime.request_row_target(source(), Some(target()));
        assert!(runtime.apply_pending(&mut buffer, &mut pane_editors));

        assert_eq!(buffer.panes().len(), 2, "the form pane was replaced");
        assert_eq!(
            crate::buffer::active_pane_view(&buffer),
            Some(&AppView::Form("profile.table".to_string())),
            "focus left the form"
        );
        assert!(
            buffer.panes().iter().any(
                |pane| matches!(&pane.view, AppView::Preview { target } if target.kind == "ledger")
            ),
            "no preview pane"
        );
    }

    #[test]
    fn a_pinned_kind_survives_the_preview_being_suspended() {
        let (mut buffer, mut pane_editors) = form_buffer();
        let mut runtime = PreviewRuntime::default();
        runtime.pin_kind("ledger");
        runtime.request_row_target(source(), Some(target()));
        runtime.apply_pending(&mut buffer, &mut pane_editors);

        runtime.suspend();
        runtime.apply_pending(&mut buffer, &mut pane_editors);

        assert_eq!(buffer.panes().len(), 1);
        assert_eq!(runtime.pinned_kind(), Some("ledger"));
    }

    #[test]
    fn promoting_the_preview_to_its_own_pane_drops_the_pin() {
        let (mut buffer, mut pane_editors) = form_buffer();
        let mut runtime = PreviewRuntime::default();
        runtime.pin_kind("ledger");
        runtime.request_row_target(source(), Some(target()));
        runtime.apply_pending(&mut buffer, &mut pane_editors);

        let view = AppView::Preview { target: target() };
        assert!(runtime.promote_matching(&mut buffer, &mut pane_editors, &view));
        assert_eq!(runtime.pinned_kind(), None);
        assert_eq!(crate::buffer::active_pane_view(&buffer), Some(&view));
    }
}
