// src/buffer/state/buffer.rs

use crate::editor_instance::EditorInstanceId;
use crate::pages::preview::PreviewTarget;
use crate::state::pages::auth::{UserRole, normalize_view_for_role};
use common::proto::komp_ac::document_data::{SourceRecord, DocumentTemplateVersion};
use tui_pages::{PaneId, PaneSession, PaneSplit};

pub type WorkspacePane = PaneSession<WorkspaceView>;
pub type BufferState = tui_pages::BufferState<WorkspaceView>;

include!("state/print.rs");
include!("state/view.rs");

#[derive(Debug, Clone, Eq)]
pub struct WorkspaceView {
    pub target: AppView,
    pub editor_instance: Option<EditorInstanceId>,
}

impl PartialEq for WorkspaceView {
    fn eq(&self, other: &Self) -> bool {
        // Buffer identity is the target; separate panes may edit it independently.
        self.target == other.target
    }
}

impl From<AppView> for WorkspaceView {
    fn from(target: AppView) -> Self {
        let mut view = Self { target, editor_instance: None };
        view.sync_editor_instance();
        view
    }
}

impl std::ops::Deref for WorkspaceView {
    type Target = AppView;

    fn deref(&self) -> &AppView {
        &self.target
    }
}

impl PartialEq<AppView> for WorkspaceView {
    fn eq(&self, other: &AppView) -> bool {
        self.target == *other
    }
}

#[derive(Debug, Clone)]
pub struct TemporaryPaneReplacement {
    pane_id: PaneId,
    transient_view: AppView,
    displaced: Option<WorkspaceView>,
}

pub trait BufferNavigation {
    fn with_initial_view(initial_view: AppView) -> Self;
    fn reset_to(&mut self, view: AppView);
    fn navigate_to(&mut self, view: AppView);
    fn existing_position_for_view(&self, view: &AppView) -> Option<usize>;
    fn active_view(&self) -> Option<&AppView>;
    fn split_editor_pane(&mut self, split: PaneSplit) -> bool;
    fn contains_view(&self, target: &AppView) -> bool;
    fn pane_view(&self, pane_id: PaneId) -> Option<&AppView>;
    fn transient_pane_view(&self, lease: &TemporaryPaneReplacement) -> Option<&AppView>;
    fn promote_transient_view(&mut self, replacement: &TemporaryPaneReplacement) -> bool;
    fn focus_pane_containing(&mut self, target: &AppView) -> bool;
    fn active_pane_view(&self) -> Option<&AppView>;
    fn open_transient_view(
        &mut self,
        view: AppView,
        split: PaneSplit,
    ) -> TemporaryPaneReplacement;
    fn close_transient_view(&mut self, lease: TemporaryPaneReplacement) -> bool;
    fn close_editor_pane(&mut self) -> bool;
    fn next_editor_pane(&mut self) -> bool;
    fn previous_editor_pane(&mut self) -> bool;
    fn sync_editor_pane(&mut self);
    fn replace_client_view(&mut self, from: &AppView, to: AppView);
    fn active_editor_instance(&self) -> Option<&EditorInstanceId>;
    fn open_form_buffer(&mut self, path: String) -> (AppView, EditorInstanceId);
    fn editor_instance_for_pane<'a>(
        &self,
        pane: &'a WorkspacePane,
    ) -> Option<&'a EditorInstanceId>;
    fn sanitize_for_role(&mut self, role: Option<&UserRole>) -> bool;
    fn close_client_buffer(&mut self) -> bool;
    fn close_buffer_with_intro_fallback(&mut self, current_table_name: Option<&str>) -> String;
    fn ensure_workspace_pane(&mut self);
    fn cycle_editor_pane(&mut self, forward: bool) -> bool;
    fn sync_active_history_to_active_pane(&mut self);
}

impl BufferNavigation for BufferState {
    fn with_initial_view(initial_view: AppView) -> Self {
        Self::new(initial_view.into())
    }

    fn reset_to(&mut self, view: AppView) {
        *self = Self::with_initial_view(view);
    }

    fn navigate_to(&mut self, view: AppView) {
        self.ensure_workspace_pane();
        let editor_instance = self.active_editor_instance().cloned();
        let previous = self.active_pane_view().cloned();
        let existing = self.existing_position_for_view(&view);
        let target = match existing {
            Some(pos) => {
                if !matches!(
                    (&self.history[pos].target, &view),
                    (AppView::FormBuffer { .. }, AppView::Form(_))
                ) {
                    self.history[pos].target = view;
                }
                self.history[pos].clone()
            }
            None => view.into(),
        };
        self.update_history(target);
        if let Some(index) = existing {
            self.active_index = index;
            self.sync_active_pane_to_active_buffer();
        }
        let pane = &mut self.workspace.panes[self.workspace.active_pane];
        pane.view.editor_instance = if matches!(
            (previous.as_ref(), &pane.view.target),
            (Some(AppView::FormBuffer { .. }), AppView::Form(_))
        ) {
            None
        } else {
            editor_instance
        };
        pane.view.sync_editor_instance();
        self.history[self.active_index] = pane.view.clone();
    }

    fn existing_position_for_view(&self, view: &AppView) -> Option<usize> {
        if self.active_view() == Some(view) {
            return Some(self.active_index);
        }

        if let Some(document_run_id) = view.print_preview_document_run_id() {
            if self
                .active_view()
                .and_then(AppView::print_preview_document_run_id)
                .is_some_and(|active_document_run_id| active_document_run_id == document_run_id)
            {
                return Some(self.active_index);
            }
        }

        if let Some(path) = view.form_path() {
            if self
                .active_view()
                .and_then(AppView::form_path)
                .is_some_and(|active_path| active_path == path)
            {
                return Some(self.active_index);
            }
        }

        self.history
            .iter()
            .position(|candidate| candidate == view)
            .or_else(|| {
                let Some(document_run_id) = view.print_preview_document_run_id() else {
                    return None;
                };
                self.history.iter().rposition(|candidate| {
                    candidate.print_preview_document_run_id() == Some(document_run_id)
                })
            })
            .or_else(|| {
                let Some(path) = view.form_path() else {
                    return None;
                };
                self.history
                    .iter()
                    .rposition(|candidate| candidate.form_path() == Some(path))
            })
    }

    fn active_view(&self) -> Option<&AppView> {
        self.history.get(self.active_index).map(|view| &view.target)
    }

    fn split_editor_pane(&mut self, split: PaneSplit) -> bool {
        self.ensure_workspace_pane();
        let previous_history = (self.history.len(), self.active_index);
        if !self.split_active_pane(split) {
            return false;
        }
        let pane = &mut self.workspace.panes[self.workspace.active_pane];
        pane.view.editor_instance = pane.view.form_path()
            .map(|path| EditorInstanceId::for_pane(path, pane.pane_id));
        let target = pane.view.target.clone();
        self.history.truncate(previous_history.0);
        self.active_index = previous_history.1;
        self.navigate_to(target);
        true
    }

    fn contains_view(&self, target: &AppView) -> bool {
        self.workspace.panes.iter().any(|pane| &pane.view.target == target)
    }

    fn pane_view(&self, pane_id: PaneId) -> Option<&AppView> {
        self.workspace
            .panes
            .iter()
            .find(|pane| pane.pane_id == pane_id)
            .map(|pane| &pane.view.target)
    }

    fn transient_pane_view(&self, lease: &TemporaryPaneReplacement) -> Option<&AppView> {
        self.pane_view(lease.pane_id)
    }

    fn promote_transient_view(&mut self, replacement: &TemporaryPaneReplacement) -> bool {
        let Some(pane_index) = self
            .workspace
            .panes
            .iter()
            .position(|pane| pane.pane_id == replacement.pane_id)
        else {
            return false;
        };
        if self.workspace.panes[pane_index].view != replacement.transient_view {
            return false;
        }

        self.workspace.active_pane = pane_index;
        self.navigate_to(replacement.transient_view.clone());
        true
    }

    fn focus_pane_containing(&mut self, target: &AppView) -> bool {
        let Some(pane_index) = self
            .workspace
            .panes
            .iter()
            .position(|pane| &pane.view.target == target)
        else {
            return false;
        };
        self.workspace.active_pane = pane_index;
        self.navigate_to(target.clone());
        true
    }

    fn active_pane_view(&self) -> Option<&AppView> {
        self.workspace
            .panes
            .get(self.workspace.active_pane)
            .map(|pane| &pane.view.target)
    }

    fn open_transient_view(
        &mut self,
        view: AppView,
        split: PaneSplit,
    ) -> TemporaryPaneReplacement {
        self.ensure_workspace_pane();
        let active_pane = self.workspace.active_pane;
        if let Some(pane) = self
            .workspace
            .panes
            .iter_mut()
            .enumerate()
            .find(|(index, _)| *index != active_pane)
            .map(|(_, pane)| pane)
        {
            let displaced_view = std::mem::replace(&mut pane.view, view.clone().into());
            return TemporaryPaneReplacement {
                pane_id: pane.pane_id,
                transient_view: view,
                displaced: Some(displaced_view),
            };
        }

        let source_index = self.workspace.active_pane;
        let pane_id = PaneId(self.workspace.next_pane_id);
        self.workspace.next_pane_id += 1;
        self.workspace.panes.insert(
            source_index + 1,
            WorkspacePane {
                pane_id,
                view: view.clone().into(),
                state: (),
            },
        );
        self.workspace.split = Some(split);
        TemporaryPaneReplacement {
            pane_id,
            transient_view: view,
            displaced: None,
        }
    }

    fn close_transient_view(&mut self, lease: TemporaryPaneReplacement) -> bool {
        let TemporaryPaneReplacement {
            pane_id,
            transient_view,
            displaced,
        } = lease;
        let Some(pane_index) = self
            .workspace
            .panes
            .iter()
            .position(|pane| pane.pane_id == pane_id)
        else {
            return false;
        };
        if self.workspace.panes[pane_index].view != transient_view {
            return false;
        }

        if let Some(view) = displaced {
            let pane = &mut self.workspace.panes[pane_index];
            pane.view = view;
        } else {
            if self.workspace.panes.len() <= 1 {
                return false;
            }
            self.workspace.panes.remove(pane_index);
            if pane_index < self.workspace.active_pane {
                self.workspace.active_pane -= 1;
            } else if self.workspace.active_pane >= self.workspace.panes.len() {
                self.workspace.active_pane = self.workspace.panes.len().saturating_sub(1);
            }
            if self.workspace.panes.len() == 1 {
                self.workspace.split = None;
            }
        }

        if !self
            .workspace
            .panes
            .iter()
            .any(|pane| pane.view == transient_view)
            && let Some(history_index) = self
                .history
                .iter()
                .position(|view| view == &transient_view)
        {
            self.history.remove(history_index);
            if history_index < self.active_index {
                self.active_index -= 1;
            } else if self.active_index >= self.history.len() {
                self.active_index = self.history.len().saturating_sub(1);
            }
        }
        self.sync_active_history_to_active_pane();
        true
    }

    fn close_editor_pane(&mut self) -> bool {
        let len = self.workspace.panes.len();
        if len <= 1 {
            return false;
        }
        let active = self.workspace.active_pane;
        let next = if active + 1 < len { active + 1 } else { active - 1 };
        let view = self.workspace.panes[next].view.clone();
        let previous_history = (self.history.len(), self.active_index);
        if !self.close_active_pane() {
            return false;
        }
        self.workspace.panes[self.workspace.active_pane].view = view.clone();
        self.history.truncate(previous_history.0);
        self.active_index = previous_history.1;
        self.navigate_to(view.target);
        true
    }

    fn next_editor_pane(&mut self) -> bool {
        self.cycle_editor_pane(true)
    }

    fn previous_editor_pane(&mut self) -> bool {
        self.cycle_editor_pane(false)
    }

    fn sync_editor_pane(&mut self) {
        self.ensure_workspace_pane();
        let Some(view) = self.active_view().cloned() else {
            return;
        };
        if let Some(pane) = self.workspace.panes.get_mut(self.workspace.active_pane) {
            if matches!((&pane.view.target, &view), (AppView::FormBuffer { .. }, AppView::Form(_))) {
                pane.view.editor_instance = None;
            }
            pane.view.target = view;
            pane.view.sync_editor_instance();
            self.history[self.active_index] = pane.view.clone();
        }
    }

    fn replace_client_view(&mut self, from: &AppView, to: AppView) {
        self.ensure_workspace_pane();
        for pane in &mut self.workspace.panes {
            if &pane.view.target == from {
                if matches!((&pane.view.target, &to), (AppView::FormBuffer { .. }, AppView::Form(_))) {
                    pane.view.editor_instance = None;
                }
                pane.view.target = to.clone();
                pane.view.sync_editor_instance();
            }
        }
    }

    fn active_editor_instance(&self) -> Option<&EditorInstanceId> {
        self.workspace
            .panes
            .get(self.workspace.active_pane)
            .and_then(|pane| pane.view.editor_instance.as_ref())
    }

    fn open_form_buffer(&mut self, path: String) -> (AppView, EditorInstanceId) {
        self.ensure_workspace_pane();
        let key = self.workspace.next_pane_id;
        self.workspace.next_pane_id += 1;
        let pane_id = PaneId(key);
        let view = AppView::FormBuffer {
            path: path.clone(),
            key,
        };
        let editor_instance = EditorInstanceId::for_pane(path, pane_id);
        self.history.push(view.clone().into());
        self.active_index = self.history.len() - 1;
        if let Some(pane) = self.workspace.panes.get_mut(self.workspace.active_pane) {
            pane.view.target = view.clone();
            pane.view.editor_instance = Some(editor_instance.clone());
        }
        (view, editor_instance)
    }

    fn editor_instance_for_pane<'a>(
        &self,
        pane: &'a WorkspacePane,
    ) -> Option<&'a EditorInstanceId> {
        pane.view.editor_instance.as_ref()
    }

    fn sanitize_for_role(&mut self, role: Option<&UserRole>) -> bool {
        let old_history = self.history.clone();
        let old_active_index = self.active_index;
        let old_workspace = self.workspace.clone();
        let active_view = self.active_view().cloned().unwrap_or(AppView::Intro);

        let mut sanitized_history: Vec<WorkspaceView> = Vec::new();
        for view in &self.history {
            let normalized = normalize_view_for_role(view, role);
            if !sanitized_history.iter().any(|view| view == &normalized) {
                sanitized_history.push(normalized.into());
            }
        }

        if sanitized_history.is_empty() {
            sanitized_history.push(normalize_view_for_role(&AppView::Intro, role).into());
        }

        let sanitized_active = normalize_view_for_role(&active_view, role);
        let new_active_index = sanitized_history
            .iter()
            .position(|view| view == &sanitized_active)
            .unwrap_or(0);

        self.history = sanitized_history;
        self.active_index = new_active_index;
        for pane in &mut self.workspace.panes {
            pane.view.target = normalize_view_for_role(&pane.view, role);
            pane.view.sync_editor_instance();
        }
        self.sync_active_history_to_active_pane();
        self.history != old_history
            || self.active_index != old_active_index
            || self.workspace != old_workspace
    }

    fn close_client_buffer(&mut self) -> bool {
        let previous = self.workspace.panes.get(self.workspace.active_pane)
            .map(|pane| pane.view.clone());
        let closed = self.close_active_buffer(AppView::Intro.into());
        if let (Some(pane), Some(previous)) = (
            self.workspace.panes.get_mut(self.workspace.active_pane), previous,
        ) {
            pane.view = previous;
        }
        if let Some(closed_view) = closed.as_ref() {
            let replacement = self.active_view().cloned().unwrap_or(AppView::Intro);
            self.replace_client_view(closed_view, replacement);
        }
        self.sync_editor_pane();
        closed.is_some()
    }

    fn close_buffer_with_intro_fallback(&mut self, current_table_name: Option<&str>) -> String {
        let current_view_cloned = self.active_view().cloned();

        if let Some(AppView::Intro) = current_view_cloned {
            if self.history.len() == 1 {
                self.close_client_buffer();
                return crate::tr!("status-intro-buffer-reset");
            }
        }

        let closed_name = current_view_cloned
            .as_ref()
            .map(|v| v.display_name_with_context(current_table_name))
            .unwrap_or_else(|| crate::tr!("common-unknown"));

        if self.close_client_buffer() {
            if self.history.len() == 1 && matches!(self.active_view(), Some(AppView::Intro)) {
                crate::tr!("status-closed-returned-intro", "name" => closed_name)
            } else {
                crate::tr!("status-closed-buffer", "name" => closed_name)
            }
        } else {
            crate::tr!("status-buffer-close-failed", "name" => closed_name)
        }
    }

    fn ensure_workspace_pane(&mut self) {
        if self.workspace.panes.is_empty() {
            let view = self.active_view().cloned().unwrap_or(AppView::Intro);
            let pane_id = PaneId(0);
            let editor_instance = match &view {
                AppView::Form(path) => Some(EditorInstanceId::canonical(path.clone())),
                AppView::FormBuffer { path, key } => {
                    Some(EditorInstanceId::for_pane(path.clone(), PaneId(*key)))
                }
                _ => None,
            };
            self.workspace.panes.push(WorkspacePane {
                pane_id,
                view: WorkspaceView { target: view, editor_instance },
                state: (),
            });
            self.workspace.active_pane = 0;
            self.workspace.split = None;
        } else if self.workspace.active_pane >= self.workspace.panes.len() {
            self.workspace.active_pane = self.workspace.panes.len().saturating_sub(1);
        }
    }

    fn cycle_editor_pane(&mut self, forward: bool) -> bool {
        self.ensure_workspace_pane();
        let len = self.workspace.panes.len();
        if len <= 1 {
            return false;
        }
        let wrap = tui_pages::FocusWrap::Wrap;
        let next = wrap.step(self.workspace.active_pane, len, forward);
        let view = self.workspace.panes[next].view.clone();
        let previous_history = (self.history.len(), self.active_index);
        if forward {
            self.focus_next_pane(wrap);
        } else {
            self.focus_previous_pane(wrap);
        }
        self.workspace.panes[self.workspace.active_pane].view = view.clone();
        self.history.truncate(previous_history.0);
        self.active_index = previous_history.1;
        self.navigate_to(view.target);
        true
    }

    fn sync_active_history_to_active_pane(&mut self) {
        self.ensure_workspace_pane();
        let Some(view) = self
            .workspace
            .panes
            .get(self.workspace.active_pane)
            .map(|pane| pane.view.clone())
        else {
            return;
        };

        if let Some(pos) = self.history.iter().position(|candidate| candidate == &view) {
            self.active_index = pos;
            self.history[pos] = view;
        } else {
            self.history.push(view);
            self.active_index = self.history.len() - 1;
        }
    }

}

impl WorkspaceView {
    fn sync_editor_instance(&mut self) {
        match &self.target {
            AppView::Form(path) => {
                let instance_matches_path = self
                    .editor_instance
                    .as_ref()
                    .map(|instance| instance.path() == path)
                    .unwrap_or(false);
                if !instance_matches_path {
                    self.editor_instance = Some(EditorInstanceId::canonical(path.clone()));
                }
            }
            AppView::FormBuffer { path, key } => {
                let expected = EditorInstanceId::for_pane(path.clone(), PaneId(*key));
                if self.editor_instance.as_ref() != Some(&expected) {
                    self.editor_instance = Some(expected);
                }
            }
            AppView::Print {
                context: Some(context),
            } => {
                let instance_matches_path = self
                    .editor_instance
                    .as_ref()
                    .map(|instance| instance.path() == context.path)
                    .unwrap_or(false);
                if !instance_matches_path {
                    self.editor_instance = Some(EditorInstanceId::canonical(context.path.clone()));
                }
            }
            AppView::PrintPreview {
                data:
                    PrintPreviewData {
                        context: Some(context),
                        ..
                    },
            } => {
                let instance_matches_path = self
                    .editor_instance
                    .as_ref()
                    .map(|instance| instance.path() == context.path)
                    .unwrap_or(false);
                if !instance_matches_path {
                    self.editor_instance = Some(EditorInstanceId::canonical(context.path.clone()));
                }
            }
            _ => {
                self.editor_instance = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_panes_keep_independent_editors_when_switching_and_closing() {
        let view = AppView::Form("profile/table".into());
        let mut buffer = BufferState::with_initial_view(view.clone());
        let original = buffer.active_editor_instance().cloned().unwrap();
        assert!(buffer.split_editor_pane(PaneSplit::Vertical));
        let split = buffer.active_editor_instance().cloned().unwrap();
        assert_ne!(original, split);
        assert_eq!(buffer.history.len(), 1);
        assert_eq!(buffer.get_active_view().unwrap().editor_instance.as_ref(), Some(&split));

        assert!(buffer.previous_editor_pane());
        assert_eq!(buffer.active_editor_instance(), Some(&original));
        assert!(buffer.next_editor_pane());
        assert_eq!(buffer.active_editor_instance(), Some(&split));
        assert!(buffer.close_editor_pane());
        assert_eq!(buffer.active_editor_instance(), Some(&original));
        assert_eq!(buffer.active_view(), Some(&view));
        assert_eq!(buffer.history.len(), 1);
        assert!(!buffer.close_editor_pane());
    }

    #[test]
    fn preview_restores_the_displaced_editor_without_changing_the_source() {
        let mut buffer = BufferState::with_initial_view(AppView::Form("profile/table".into()));
        buffer.split_editor_pane(PaneSplit::Vertical);
        let displaced = buffer.active_editor_instance().cloned();
        buffer.previous_editor_pane();
        let source = buffer.active_editor_instance().cloned();
        let preview = AppView::Preview {
            target: PreviewTarget::new("ledger", "profile", "profile/table"),
        };
        let replacement = buffer.open_transient_view(preview.clone(), PaneSplit::Vertical);
        assert_eq!(buffer.active_editor_instance(), source.as_ref());
        assert_eq!(buffer.panes().len(), 2);
        assert!(buffer.promote_transient_view(&replacement));
        assert_eq!(buffer.active_view(), Some(&preview));
        assert!(buffer.close_transient_view(replacement));
        assert_eq!(buffer.active_editor_instance(), displaced.as_ref());
        assert_eq!(buffer.get_active_view().unwrap().editor_instance, displaced);
        assert!(!buffer.history.iter().any(|view| view == &preview));
    }

    #[test]
    fn closing_a_stale_preview_does_not_replace_new_navigation() {
        let mut buffer = BufferState::with_initial_view(AppView::Form("profile/table".into()));
        let replacement = buffer.open_transient_view(
            AppView::Preview { target: PreviewTarget::new("ledger", "profile", "profile/table") },
            PaneSplit::Vertical,
        );
        buffer.next_editor_pane();
        buffer.navigate_to(AppView::Auth);
        assert!(!buffer.close_transient_view(replacement));
        assert_eq!(buffer.active_view(), Some(&AppView::Auth));
        assert_eq!(buffer.active_pane_view(), Some(&AppView::Auth));
    }

    #[test]
    fn opening_a_form_path_reuses_its_explicit_editor_buffer() {
        let mut buffer = BufferState::with_initial_view(AppView::Intro);
        let (view, editor) = buffer.open_form_buffer("profile/table".into());
        buffer.navigate_to(AppView::Auth);
        buffer.navigate_to(AppView::Form("profile/table".into()));
        assert_eq!(buffer.active_view(), Some(&view));
        assert_eq!(buffer.active_editor_instance(), Some(&editor));
        assert_eq!(buffer.history.len(), 3);
    }

    #[test]
    fn print_navigation_keeps_the_originating_split_editor() {
        let mut buffer = BufferState::with_initial_view(AppView::Form("profile/table".into()));
        buffer.split_editor_pane(PaneSplit::Vertical);
        let editor = buffer.active_editor_instance().cloned();
        let context = PrintContext {
            path: "profile/table".into(),
            profile_name: "profile".into(),
            table_name: "table".into(),
            row_id: 1,
            position: 1,
            enabled_document_templates: Vec::new(),
        };
        buffer.navigate_to(AppView::Print { context: Some(context) });
        assert_eq!(buffer.active_editor_instance(), editor.as_ref());
        assert!(buffer.close_client_buffer());
        assert_eq!(buffer.active_view(), Some(&AppView::Form("profile/table".into())));
        assert_eq!(buffer.active_editor_instance(), editor.as_ref());
    }

    #[test]
    fn permissions_sanitize_every_pane_and_history_entry() {
        let mut buffer = BufferState::with_initial_view(AppView::Admin);
        buffer.navigate_to(AppView::Form("profile/table".into()));
        buffer.split_editor_pane(PaneSplit::Horizontal);
        assert!(buffer.sanitize_for_role(None));
        assert_eq!(buffer.history.len(), 1);
        assert_eq!(buffer.active_view(), Some(&AppView::Login));
        assert!(buffer.panes().iter().all(|pane| {
            pane.view.target == AppView::Login && pane.view.editor_instance.is_none()
        }));
        assert!(!buffer.sanitize_for_role(None));
    }
}
