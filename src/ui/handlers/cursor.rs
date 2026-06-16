use crate::focus_manager::{FocusManagerExt, FocusTarget};
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::{Page, Router};
use crate::state::app::state::AppState;
use crate::tui::terminal::TerminalCore;
use anyhow::Result;
use crossterm::cursor::SetCursorStyle;
use tui_pages::canvas::CursorManager;

pub fn update_cursor(
    orchestrator: &InputOrchestrator<'_>,
    router: &Router,
    app_state: &mut AppState,
    navigation_state: &NavigationState,
    terminal: &mut TerminalCore,
) -> Result<()> {
    let focus = orchestrator.focus_manager.current_target();

    match focus {
        Some(FocusTarget::CommandBar)
        | Some(FocusTarget::FindFilePalette)
        | Some(FocusTarget::Picker) => {
            match focus {
                Some(FocusTarget::CommandBar) => {
                    app_state
                        .interaction
                        .command_input
                        .input()
                        .update_cursor_style()?;
                }
                Some(FocusTarget::FindFilePalette) => {
                    navigation_state.input().update_cursor_style()?;
                }
                Some(FocusTarget::Picker) => {
                    if let Some(result) = orchestrator
                        .focus_manager
                        .with_picker(|picker| picker.input_ref().update_cursor_style())
                    {
                        result?;
                    } else {
                        return Ok(());
                    }
                }
                _ => {}
            }
            terminal.show_cursor()?;
        }
        Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)) => {
            match &router.current {
                Page::Form(path) => {
                    if let Some(editor) = app_state.editor_for_path(path) {
                        let mode = editor.mode();
                        let _ = CursorManager::update_for_mode(mode);
                        terminal.show_cursor()?;
                    } else {
                        tracing::debug!("No editor for path: {}", path);
                    }
                }
                Page::Login(p) => {
                    let _ = CursorManager::update_for_mode(p.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::Register(p) => {
                    let _ = CursorManager::update_for_mode(p.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::AddTable(page) => {
                    let _ = CursorManager::update_for_mode(page.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::AddValidation(page) => {
                    let _ = CursorManager::update_for_mode(page.mode());
                    terminal.show_cursor()?;
                }
                Page::AddValidationSet(page) => {
                    let _ = CursorManager::update_for_mode(page.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::AddValidationRule(page) => {
                    let _ = CursorManager::update_for_mode(page.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::AddLogic(p) => {
                    if p.is_script_editor_focus(focus.as_ref()) {
                        let _ = CursorManager::update_for_mode(p.script_editor.mode());
                        terminal.show_cursor()?;
                    } else {
                        let _ = CursorManager::update_for_mode(p.editor.mode());
                        terminal.show_cursor()?;
                    }
                }
                _ => {}
            }
        }
        _ => {
            if matches!(
                router.current,
                Page::AddLogic(_)
                    | Page::AddValidation(_)
                    | Page::AddValidationSet(_)
                    | Page::AddValidationRule(_)
                    | Page::AddValidationRulePicker(_)
            ) {
                terminal.hide_cursor()?;
            } else {
                terminal.set_cursor_style(SetCursorStyle::SteadyUnderScore)?;
                terminal.show_cursor()?;
            }
        }
    }
    Ok(())
}
