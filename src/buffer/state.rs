// src/buffer/state/buffer.rs

use crate::editor_instance::EditorInstanceId;
use crate::pages::preview::PreviewTarget;
use crate::state::pages::auth::{UserRole, normalize_view_for_role};
use common::proto::kompress::document_data::{DocumentTemplateRevision, SourceRecord};
use tui_pages::{PaneId, PaneSession, PaneSplit};

pub type WorkspacePane = PaneSession<AppView>;
pub type BufferState = tui_pages::BufferState<AppView>;

include!("state/print.rs");
include!("state/view.rs");

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaneEditors {
    instances: std::collections::HashMap<PaneId, EditorInstanceId>,
}

impl PaneEditors {
    fn set(&mut self, pane_id: PaneId, instance: Option<EditorInstanceId>) {
        if let Some(instance) = instance {
            self.instances.insert(pane_id, instance);
        } else {
            self.instances.remove(&pane_id);
        }
    }
}

#[derive(Debug, Clone)]
pub struct TemporaryPaneReplacement {
    pane_id: PaneId,
    transient_view: AppView,
    displaced: Option<(AppView, Option<EditorInstanceId>)>,
}

impl PaneEditors {
    pub fn reset_to(&mut self, buffer: &mut BufferState, view: AppView) {
        *buffer = BufferState::new(view);
        self.instances.clear();
    }

    pub fn navigate_to(&mut self, buffer: &mut BufferState, view: AppView) {
        self.ensure_workspace_pane(buffer);
        let editor_instance = self.active(buffer).cloned();
        let previous = active_pane_view(buffer).cloned();
        let existing = existing_position_for_view(buffer, &view);
        let target = match existing {
            Some(pos) => {
                if !matches!(
                    (&buffer.history[pos], &view),
                    (AppView::FormBuffer { .. }, AppView::Form(_))
                ) {
                    buffer.history[pos] = view;
                }
                buffer.history[pos].clone()
            }
            None => view,
        };
        buffer.update_history(target);
        if let Some(index) = existing {
            buffer.active_index = index;
            buffer.sync_active_pane_to_active_buffer();
        }
        let pane = &mut buffer.workspace.panes[buffer.workspace.active_pane];
        let instance = if matches!(
            (previous.as_ref(), &pane.view),
            (Some(AppView::FormBuffer { .. }), AppView::Form(_))
        ) {
            None
        } else {
            editor_instance
        };
        self.set(pane.pane_id, instance);
        self.sync(pane);
    }

    pub fn split_editor_pane(&mut self, buffer: &mut BufferState, split: PaneSplit) -> bool {
        self.ensure_workspace_pane(buffer);
        let previous_history = (buffer.history.len(), buffer.active_index);
        if !buffer.split_active_pane(split) {
            return false;
        }
        let pane = &mut buffer.workspace.panes[buffer.workspace.active_pane];
        let instance = pane
            .view
            .form_path()
            .map(|path| EditorInstanceId::for_pane(path, pane.pane_id));
        self.set(pane.pane_id, instance);
        let target = pane.view.clone();
        // Reapply client path/run reuse from the selection before the framework split.
        buffer.history.truncate(previous_history.0);
        buffer.active_index = previous_history.1;
        self.navigate_to(buffer, target);
        true
    }

    pub fn promote_transient_view(
        &mut self,
        buffer: &mut BufferState,
        replacement: &TemporaryPaneReplacement,
    ) -> bool {
        let Some(pane_index) = buffer
            .workspace
            .panes
            .iter()
            .position(|pane| pane.pane_id == replacement.pane_id)
        else {
            return false;
        };
        if buffer.workspace.panes[pane_index].view != replacement.transient_view {
            return false;
        }

        buffer.workspace.active_pane = pane_index;
        self.navigate_to(buffer, replacement.transient_view.clone());
        true
    }

    pub fn focus_pane_containing(&mut self, buffer: &mut BufferState, target: &AppView) -> bool {
        let Some(pane_index) = buffer
            .workspace
            .panes
            .iter()
            .position(|pane| &pane.view == target)
        else {
            return false;
        };
        buffer.workspace.active_pane = pane_index;
        self.navigate_to(buffer, target.clone());
        true
    }

    pub fn open_transient_view(
        &mut self,
        buffer: &mut BufferState,
        view: AppView,
        split: PaneSplit,
    ) -> TemporaryPaneReplacement {
        self.ensure_workspace_pane(buffer);
        let active_pane = buffer.workspace.active_pane;
        if let Some(pane) = buffer
            .workspace
            .panes
            .iter_mut()
            .enumerate()
            .find(|(index, _)| *index != active_pane)
            .map(|(_, pane)| pane)
        {
            let displaced_view = std::mem::replace(&mut pane.view, view.clone());
            let displaced_editor = self.instances.remove(&pane.pane_id);
            return TemporaryPaneReplacement {
                pane_id: pane.pane_id,
                transient_view: view,
                displaced: Some((displaced_view, displaced_editor)),
            };
        }

        let source_index = buffer.workspace.active_pane;
        let pane_id = PaneId(buffer.workspace.next_pane_id);
        buffer.workspace.next_pane_id += 1;
        buffer.workspace.panes.insert(
            source_index + 1,
            WorkspacePane {
                pane_id,
                view: view.clone(),
                state: (),
            },
        );
        buffer.workspace.split = Some(split);
        TemporaryPaneReplacement {
            pane_id,
            transient_view: view,
            displaced: None,
        }
    }

    pub fn close_transient_view(
        &mut self,
        buffer: &mut BufferState,
        lease: TemporaryPaneReplacement,
    ) -> bool {
        let TemporaryPaneReplacement {
            pane_id,
            transient_view,
            displaced,
        } = lease;
        let Some(pane_index) = buffer
            .workspace
            .panes
            .iter()
            .position(|pane| pane.pane_id == pane_id)
        else {
            return false;
        };
        if buffer.workspace.panes[pane_index].view != transient_view {
            return false;
        }

        if let Some((view, editor)) = displaced {
            let pane = &mut buffer.workspace.panes[pane_index];
            pane.view = view;
            self.set(pane_id, editor);
        } else {
            if buffer.workspace.panes.len() <= 1 {
                return false;
            }
            buffer.workspace.panes.remove(pane_index);
            self.instances.remove(&pane_id);
            if pane_index < buffer.workspace.active_pane {
                buffer.workspace.active_pane -= 1;
            } else if buffer.workspace.active_pane >= buffer.workspace.panes.len() {
                buffer.workspace.active_pane = buffer.workspace.panes.len().saturating_sub(1);
            }
            if buffer.workspace.panes.len() == 1 {
                buffer.workspace.split = None;
            }
        }

        if !buffer
            .workspace
            .panes
            .iter()
            .any(|pane| pane.view == transient_view)
            && let Some(history_index) = buffer
                .history
                .iter()
                .position(|view| view == &transient_view)
        {
            buffer.history.remove(history_index);
            if history_index < buffer.active_index {
                buffer.active_index -= 1;
            } else if buffer.active_index >= buffer.history.len() {
                buffer.active_index = buffer.history.len().saturating_sub(1);
            }
        }
        self.sync_active_history_to_active_pane(buffer);
        true
    }

    pub fn close_editor_pane(&mut self, buffer: &mut BufferState) -> bool {
        let len = buffer.workspace.panes.len();
        if len <= 1 {
            return false;
        }
        let active = buffer.workspace.active_pane;
        let next = if active + 1 < len {
            active + 1
        } else {
            active - 1
        };
        let view = buffer.workspace.panes[next].view.clone();
        let previous_history = (buffer.history.len(), buffer.active_index);
        let closed_pane = buffer.workspace.panes[active].pane_id;
        if !buffer.close_active_pane() {
            return false;
        }
        buffer.workspace.panes[buffer.workspace.active_pane].view = view.clone();
        buffer.history.truncate(previous_history.0);
        buffer.active_index = previous_history.1;
        self.instances.remove(&closed_pane);
        self.navigate_to(buffer, view);
        true
    }

    pub fn next_editor_pane(&mut self, buffer: &mut BufferState) -> bool {
        self.cycle_editor_pane(buffer, true)
    }

    pub fn previous_editor_pane(&mut self, buffer: &mut BufferState) -> bool {
        self.cycle_editor_pane(buffer, false)
    }

    pub fn sync_editor_pane(&mut self, buffer: &mut BufferState) {
        self.ensure_workspace_pane(buffer);
        let Some(view) = buffer.get_active_view().cloned() else {
            return;
        };
        if let Some(pane) = buffer.workspace.panes.get_mut(buffer.workspace.active_pane) {
            if matches!(
                (&pane.view, &view),
                (AppView::FormBuffer { .. }, AppView::Form(_))
            ) {
                self.instances.remove(&pane.pane_id);
            }
            pane.view = view;
            self.sync(pane);
        }
    }

    pub fn replace_client_view(&mut self, buffer: &mut BufferState, from: &AppView, to: AppView) {
        self.ensure_workspace_pane(buffer);
        for pane in &mut buffer.workspace.panes {
            if &pane.view == from {
                if matches!(
                    (&pane.view, &to),
                    (AppView::FormBuffer { .. }, AppView::Form(_))
                ) {
                    self.instances.remove(&pane.pane_id);
                }
                pane.view = to.clone();
                self.sync(pane);
            }
        }
    }

    pub fn active(&self, buffer: &BufferState) -> Option<&EditorInstanceId> {
        buffer
            .workspace
            .panes
            .get(buffer.workspace.active_pane)
            .and_then(|pane| self.instances.get(&pane.pane_id))
    }

    pub fn open_form_buffer(
        &mut self,
        buffer: &mut BufferState,
        path: String,
    ) -> (AppView, EditorInstanceId) {
        self.ensure_workspace_pane(buffer);
        let key = buffer.workspace.next_pane_id;
        buffer.workspace.next_pane_id += 1;
        let pane_id = PaneId(key);
        let view = AppView::FormBuffer {
            path: path.clone(),
            key,
        };
        let editor_instance = EditorInstanceId::for_pane(path, pane_id);
        buffer.history.push(view.clone());
        buffer.active_index = buffer.history.len() - 1;
        if let Some(pane) = buffer.workspace.panes.get_mut(buffer.workspace.active_pane) {
            pane.view = view.clone();
            self.set(pane.pane_id, Some(editor_instance.clone()));
        }
        (view, editor_instance)
    }

    pub fn for_pane(&self, pane: &WorkspacePane) -> Option<&EditorInstanceId> {
        self.instances.get(&pane.pane_id)
    }

    pub fn sanitize_for_role(&mut self, buffer: &mut BufferState, role: Option<&UserRole>) -> bool {
        let old_history = buffer.history.clone();
        let old_active_index = buffer.active_index;
        let old_workspace = buffer.workspace.clone();
        let old_editors = self.clone();
        let active_view = buffer.get_active_view().cloned().unwrap_or(AppView::Intro);

        let mut sanitized_history: Vec<AppView> = Vec::new();
        for view in &buffer.history {
            let normalized = normalize_view_for_role(view, role);
            if !sanitized_history.iter().any(|view| view == &normalized) {
                sanitized_history.push(normalized);
            }
        }

        if sanitized_history.is_empty() {
            sanitized_history.push(normalize_view_for_role(&AppView::Intro, role));
        }

        let sanitized_active = normalize_view_for_role(&active_view, role);
        let new_active_index = sanitized_history
            .iter()
            .position(|view| view == &sanitized_active)
            .unwrap_or(0);

        buffer.history = sanitized_history;
        buffer.active_index = new_active_index;
        for pane in &mut buffer.workspace.panes {
            pane.view = normalize_view_for_role(&pane.view, role);
            self.sync(pane);
        }
        self.sync_active_history_to_active_pane(buffer);
        buffer.history != old_history
            || buffer.active_index != old_active_index
            || buffer.workspace != old_workspace
            || *self != old_editors
    }

    pub fn close_client_buffer(&mut self, buffer: &mut BufferState) -> bool {
        let previous = buffer
            .workspace
            .panes
            .get(buffer.workspace.active_pane)
            .map(|pane| pane.view.clone());
        let closed = buffer.close_active_buffer(AppView::Intro);
        if let (Some(pane), Some(previous)) = (
            buffer.workspace.panes.get_mut(buffer.workspace.active_pane),
            previous,
        ) {
            pane.view = previous;
        }
        if let Some(closed_view) = closed.as_ref() {
            let replacement = buffer.get_active_view().cloned().unwrap_or(AppView::Intro);
            self.replace_client_view(buffer, closed_view, replacement);
        }
        self.sync_editor_pane(buffer);
        closed.is_some()
    }

    pub fn close_buffer_with_intro_fallback(
        &mut self,
        buffer: &mut BufferState,
        current_table_name: Option<&str>,
    ) -> String {
        let current_view_cloned = buffer.get_active_view().cloned();

        if let Some(AppView::Intro) = current_view_cloned {
            if buffer.history.len() == 1 {
                self.close_client_buffer(buffer);
                return crate::tr!("status-intro-buffer-reset");
            }
        }

        let closed_name = current_view_cloned
            .as_ref()
            .map(|v| v.display_name_with_context(current_table_name))
            .unwrap_or_else(|| crate::tr!("common-unknown"));

        if self.close_client_buffer(buffer) {
            if buffer.history.len() == 1 && matches!(buffer.get_active_view(), Some(AppView::Intro))
            {
                crate::tr!("status-closed-returned-intro", "name" => closed_name)
            } else {
                crate::tr!("status-closed-buffer", "name" => closed_name)
            }
        } else {
            crate::tr!("status-buffer-close-failed", "name" => closed_name)
        }
    }

    fn ensure_workspace_pane(&mut self, buffer: &mut BufferState) {
        if buffer.workspace.panes.is_empty() {
            let view = buffer.get_active_view().cloned().unwrap_or(AppView::Intro);
            let pane_id = PaneId(0);
            let editor_instance = match &view {
                AppView::Form(path) => Some(EditorInstanceId::canonical(path.clone())),
                AppView::FormBuffer { path, key } => {
                    Some(EditorInstanceId::for_pane(path.clone(), PaneId(*key)))
                }
                _ => None,
            };
            buffer.workspace.panes.push(WorkspacePane {
                pane_id,
                view,
                state: (),
            });
            self.instances.clear();
            self.set(pane_id, editor_instance);
            buffer.workspace.active_pane = 0;
            buffer.workspace.split = None;
        } else if buffer.workspace.active_pane >= buffer.workspace.panes.len() {
            buffer.workspace.active_pane = buffer.workspace.panes.len().saturating_sub(1);
        }
    }

    fn cycle_editor_pane(&mut self, buffer: &mut BufferState, forward: bool) -> bool {
        self.ensure_workspace_pane(buffer);
        let len = buffer.workspace.panes.len();
        if len <= 1 {
            return false;
        }
        let wrap = tui_pages::FocusWrap::Wrap;
        let next = wrap.step(buffer.workspace.active_pane, len, forward);
        let view = buffer.workspace.panes[next].view.clone();
        let previous_history = (buffer.history.len(), buffer.active_index);
        if forward {
            buffer.focus_next_pane(wrap);
        } else {
            buffer.focus_previous_pane(wrap);
        }
        buffer.workspace.panes[buffer.workspace.active_pane].view = view.clone();
        buffer.history.truncate(previous_history.0);
        buffer.active_index = previous_history.1;
        self.navigate_to(buffer, view);
        true
    }

    fn sync_active_history_to_active_pane(&mut self, buffer: &mut BufferState) {
        self.ensure_workspace_pane(buffer);
        let Some(view) = buffer
            .workspace
            .panes
            .get(buffer.workspace.active_pane)
            .map(|pane| pane.view.clone())
        else {
            return;
        };

        if let Some(pos) = buffer
            .history
            .iter()
            .position(|candidate| candidate == &view)
        {
            buffer.active_index = pos;
        } else {
            buffer.history.push(view);
            buffer.active_index = buffer.history.len() - 1;
        }
    }
}

fn existing_position_for_view(buffer: &BufferState, view: &AppView) -> Option<usize> {
    if buffer.get_active_view() == Some(view) {
        return Some(buffer.active_index);
    }

    if let Some(document_run_id) = view.print_preview_document_run_id() {
        if buffer
            .get_active_view()
            .and_then(AppView::print_preview_document_run_id)
            .is_some_and(|active_document_run_id| active_document_run_id == document_run_id)
        {
            return Some(buffer.active_index);
        }
    }

    if let Some(path) = view.form_path() {
        if buffer
            .get_active_view()
            .and_then(AppView::form_path)
            .is_some_and(|active_path| active_path == path)
        {
            return Some(buffer.active_index);
        }
    }

    buffer
        .history
        .iter()
        .position(|candidate| candidate == view)
        .or_else(|| {
            let Some(document_run_id) = view.print_preview_document_run_id() else {
                return None;
            };
            buffer.history.iter().rposition(|candidate| {
                candidate.print_preview_document_run_id() == Some(document_run_id)
            })
        })
        .or_else(|| {
            let Some(path) = view.form_path() else {
                return None;
            };
            buffer
                .history
                .iter()
                .rposition(|candidate| candidate.form_path() == Some(path))
        })
}

pub fn contains_view(buffer: &BufferState, target: &AppView) -> bool {
    buffer
        .workspace
        .panes
        .iter()
        .any(|pane| &pane.view == target)
}

pub fn pane_view(buffer: &BufferState, pane_id: PaneId) -> Option<&AppView> {
    buffer
        .workspace
        .panes
        .iter()
        .find(|pane| pane.pane_id == pane_id)
        .map(|pane| &pane.view)
}

pub fn transient_pane_view<'a>(
    buffer: &'a BufferState,
    lease: &TemporaryPaneReplacement,
) -> Option<&'a AppView> {
    pane_view(buffer, lease.pane_id)
}

pub fn active_pane_view(buffer: &BufferState) -> Option<&AppView> {
    buffer
        .workspace
        .panes
        .get(buffer.workspace.active_pane)
        .map(|pane| &pane.view)
}

impl PaneEditors {
    fn sync(&mut self, pane: &WorkspacePane) {
        let current = self.instances.get(&pane.pane_id);
        let instance = match &pane.view {
            AppView::FormBuffer { path, key } => {
                Some(EditorInstanceId::for_pane(path.clone(), PaneId(*key)))
            }
            AppView::Form(path) => Some(match current {
                Some(instance) if instance.path() == path => instance.clone(),
                _ => EditorInstanceId::canonical(path.clone()),
            }),
            AppView::Print {
                context: Some(context),
            }
            | AppView::PrintPreview {
                data:
                    PrintPreviewData {
                        context: Some(context),
                        ..
                    },
            } => Some(match current {
                Some(instance) if instance.path() == context.path => instance.clone(),
                _ => EditorInstanceId::canonical(context.path.clone()),
            }),
            _ => None,
        };
        self.set(pane.pane_id, instance);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_panes_keep_independent_editors_when_switching_and_closing() {
        let view = AppView::Form("profile/table".into());
        let mut buffer = BufferState::new(view.clone());
        let mut pane_editors = PaneEditors::default();
        pane_editors.sync_editor_pane(&mut buffer);
        let original = pane_editors.active(&buffer).cloned().unwrap();
        assert!(pane_editors.split_editor_pane(&mut buffer, PaneSplit::Vertical));
        let split = pane_editors.active(&buffer).cloned().unwrap();
        assert_ne!(original, split);
        assert_eq!(buffer.history.len(), 1);
        assert_eq!(buffer.history, vec![view.clone()]);

        assert!(pane_editors.previous_editor_pane(&mut buffer));
        assert_eq!(pane_editors.active(&buffer), Some(&original));
        assert!(pane_editors.next_editor_pane(&mut buffer));
        assert_eq!(pane_editors.active(&buffer), Some(&split));
        assert!(pane_editors.close_editor_pane(&mut buffer));
        assert_eq!(pane_editors.active(&buffer), Some(&original));
        assert_eq!(buffer.get_active_view(), Some(&view));
        assert_eq!(buffer.history.len(), 1);
        assert!(!pane_editors.close_editor_pane(&mut buffer));
    }

    #[test]
    fn preview_restores_the_displaced_editor_without_changing_the_source() {
        let mut buffer = BufferState::new(AppView::Form("profile/table".into()));
        let mut pane_editors = PaneEditors::default();
        pane_editors.sync_editor_pane(&mut buffer);
        pane_editors.split_editor_pane(&mut buffer, PaneSplit::Vertical);
        let displaced = pane_editors.active(&buffer).cloned();
        pane_editors.previous_editor_pane(&mut buffer);
        let source = pane_editors.active(&buffer).cloned();
        let preview = AppView::Preview {
            target: PreviewTarget::new("ledger", "profile", "profile/table"),
        };
        let replacement =
            pane_editors.open_transient_view(&mut buffer, preview.clone(), PaneSplit::Vertical);
        assert_eq!(pane_editors.active(&buffer), source.as_ref());
        assert_eq!(buffer.panes().len(), 2);
        assert!(pane_editors.promote_transient_view(&mut buffer, &replacement));
        assert_eq!(buffer.get_active_view(), Some(&preview));
        assert!(pane_editors.close_transient_view(&mut buffer, replacement));
        assert_eq!(pane_editors.active(&buffer), displaced.as_ref());
        assert_eq!(
            crate::buffer::active_pane_view(&buffer),
            Some(&AppView::Form("profile/table".into()))
        );
        assert!(!buffer.history.iter().any(|view| view == &preview));
    }

    #[test]
    fn closing_a_stale_preview_does_not_replace_new_navigation() {
        let mut buffer = BufferState::new(AppView::Form("profile/table".into()));
        let mut pane_editors = PaneEditors::default();
        pane_editors.sync_editor_pane(&mut buffer);
        let replacement = pane_editors.open_transient_view(
            &mut buffer,
            AppView::Preview {
                target: PreviewTarget::new("ledger", "profile", "profile/table"),
            },
            PaneSplit::Vertical,
        );
        pane_editors.next_editor_pane(&mut buffer);
        pane_editors.navigate_to(&mut buffer, AppView::Auth);
        assert!(!pane_editors.close_transient_view(&mut buffer, replacement));
        assert_eq!(buffer.get_active_view(), Some(&AppView::Auth));
        assert_eq!(
            crate::buffer::active_pane_view(&buffer),
            Some(&AppView::Auth)
        );
    }

    #[test]
    fn opening_a_form_path_reuses_its_explicit_editor_buffer() {
        let mut buffer = BufferState::new(AppView::Intro);
        let mut pane_editors = PaneEditors::default();
        pane_editors.sync_editor_pane(&mut buffer);
        let (view, editor) = pane_editors.open_form_buffer(&mut buffer, "profile/table".into());
        pane_editors.navigate_to(&mut buffer, AppView::Auth);
        pane_editors.navigate_to(&mut buffer, AppView::Form("profile/table".into()));
        assert_eq!(buffer.get_active_view(), Some(&view));
        assert_eq!(pane_editors.active(&buffer), Some(&editor));
        assert_eq!(buffer.history.len(), 3);
    }

    #[test]
    fn print_navigation_keeps_the_originating_split_editor() {
        let mut buffer = BufferState::new(AppView::Form("profile/table".into()));
        let mut pane_editors = PaneEditors::default();
        pane_editors.sync_editor_pane(&mut buffer);
        pane_editors.split_editor_pane(&mut buffer, PaneSplit::Vertical);
        let editor = pane_editors.active(&buffer).cloned();
        let context = PrintContext {
            path: "profile/table".into(),
            profile_name: "profile".into(),
            table_name: "table".into(),
            row_id: 1,
            position: 1,
            enabled_document_templates: Vec::new(),
        };
        pane_editors.navigate_to(
            &mut buffer,
            AppView::Print {
                context: Some(context),
            },
        );
        assert_eq!(pane_editors.active(&buffer), editor.as_ref());
        assert!(pane_editors.close_client_buffer(&mut buffer));
        assert_eq!(
            buffer.get_active_view(),
            Some(&AppView::Form("profile/table".into()))
        );
        assert_eq!(pane_editors.active(&buffer), editor.as_ref());
    }

    #[test]
    fn permissions_sanitize_every_pane_and_history_entry() {
        let mut buffer = BufferState::new(AppView::Admin);
        let mut pane_editors = PaneEditors::default();
        pane_editors.sync_editor_pane(&mut buffer);
        pane_editors.navigate_to(&mut buffer, AppView::Form("profile/table".into()));
        pane_editors.split_editor_pane(&mut buffer, PaneSplit::Horizontal);
        assert!(pane_editors.sanitize_for_role(&mut buffer, None));
        assert_eq!(buffer.history.len(), 1);
        assert_eq!(buffer.get_active_view(), Some(&AppView::Login));
        assert!(
            buffer.panes().iter().all(|pane| {
                pane.view == AppView::Login && pane_editors.for_pane(pane).is_none()
            })
        );
        assert!(!pane_editors.sanitize_for_role(&mut buffer, None));
    }

    #[test]
    fn explicit_form_buffer_split_keeps_its_keyed_editor() {
        let mut buffer = BufferState::new(AppView::Intro);
        let mut pane_editors = PaneEditors::default();
        let (view, editor) = pane_editors.open_form_buffer(&mut buffer, "profile/table".into());
        assert!(pane_editors.split_editor_pane(&mut buffer, PaneSplit::Vertical));
        assert_eq!(buffer.get_active_view(), Some(&view));
        assert_eq!(pane_editors.active(&buffer), Some(&editor));
        assert_eq!(buffer.history, vec![AppView::Intro, view]);
        assert!(pane_editors.previous_editor_pane(&mut buffer));
        assert_eq!(pane_editors.active(&buffer), Some(&editor));
    }

    #[test]
    fn switching_from_explicit_buffer_to_plain_form_restores_canonical_editor() {
        let view = AppView::Form("profile/table".into());
        let mut buffer = BufferState::new(view.clone());
        let mut pane_editors = PaneEditors::default();
        pane_editors.open_form_buffer(&mut buffer, "profile/table".into());
        buffer.active_index = 0;
        pane_editors.sync_editor_pane(&mut buffer);
        assert_eq!(buffer.get_active_view(), Some(&view));
        assert_eq!(
            pane_editors.active(&buffer),
            Some(&EditorInstanceId::canonical("profile/table"))
        );
    }

    #[test]
    fn closing_and_resetting_remove_pane_editor_associations() {
        let mut buffer = BufferState::new(AppView::Intro);
        let mut pane_editors = PaneEditors::default();
        pane_editors.navigate_to(&mut buffer, AppView::Form("profile/table".into()));
        pane_editors.split_editor_pane(&mut buffer, PaneSplit::Vertical);
        let closed_id = buffer.panes()[buffer.active_pane_index()].pane_id;
        assert!(pane_editors.close_editor_pane(&mut buffer));
        assert!(!pane_editors.instances.contains_key(&closed_id));
        assert_eq!(pane_editors.instances.len(), 1);
        pane_editors.reset_to(&mut buffer, AppView::Intro);
        assert!(pane_editors.instances.is_empty());
        assert_eq!(buffer.history, vec![AppView::Intro]);
        assert_eq!(buffer.panes().len(), 1);
    }

    #[test]
    fn sanitizing_reports_editor_changes_even_when_views_are_unchanged() {
        let mut buffer = BufferState::new(AppView::Form("profile/table".into()));
        let original_workspace = buffer.clone();
        let mut pane_editors = PaneEditors::default();
        assert!(pane_editors.sanitize_for_role(&mut buffer, Some(&UserRole::Admin)));
        assert_eq!(buffer, original_workspace);
        assert_eq!(
            pane_editors.active(&buffer),
            Some(&EditorInstanceId::canonical("profile/table"))
        );
        assert!(!pane_editors.sanitize_for_role(&mut buffer, Some(&UserRole::Admin)));
    }
}
