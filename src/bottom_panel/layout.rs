// src/bottom_panel/layout.rs

use crate::bottom_panel::find_file_palette;
use crate::bottom_panel::{
    command_line::{COMMAND_COMPLETION_MAX_ROWS, render_command_line},
    status_line::render_status_line,
};
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusManagerExt, FocusTarget, OverlayKind, OverlayPayload};
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::Router;
use crate::state::app::state::AppState;
use ratatui::{Frame, layout::Constraint, layout::Rect};

/// Calculate the layout constraints for the bottom panel (status line + command line/palette).
pub fn bottom_panel_constraints(
    app_state: &AppState,
    navigation_state: &NavigationState,
    focus_manager: &tui_pages::FocusManager<OverlayKind, OverlayPayload>,
) -> Vec<Constraint> {
    #[cfg(feature = "ui-debug")]
    let mut status_line_height = 1;
    #[cfg(not(feature = "ui-debug"))]
    let status_line_height = 1;
    #[cfg(feature = "ui-debug")]
    {
        if let Some(debug_state) = &_app_state.debug_state {
            if debug_state.is_error {
                status_line_height = 4;
            }
        }
    }

    const PALETTE_OPTIONS_HEIGHT_FOR_LAYOUT: u16 = 15;
    let command_palette_area_height = if navigation_state.active {
        1 + PALETTE_OPTIONS_HEIGHT_FOR_LAYOUT
    } else if matches!(
        focus_manager.current_target(),
        Some(FocusTarget::CommandBar)
    ) {
        let completions = app_state.interaction.command_input.completions();
        1 + tui_pages::completion_description_height(completions)
            + tui_pages::completion_menu_height(completions, COMMAND_COMPLETION_MAX_ROWS)
    } else {
        0
    };

    let mut constraints = vec![Constraint::Length(status_line_height)];
    if command_palette_area_height > 0 {
        constraints.push(Constraint::Length(command_palette_area_height));
    }
    constraints
}

/// Render the bottom panel (status line + command line/palette).
#[allow(clippy::too_many_arguments)]
pub fn render_bottom_panel(
    f: &mut Frame,
    root_chunks: &[Rect],
    chunk_idx: &mut usize,
    current_dir: &str,
    theme: &Theme,
    current_fps: f64,
    app_state: &mut AppState,
    router: &Router,
    navigation_state: &mut NavigationState,
    focus_manager: &tui_pages::FocusManager<OverlayKind, OverlayPayload>,
) {
    // Status line area
    let status_line_area = root_chunks[*chunk_idx];
    *chunk_idx += 1;
    let dialog_is_loading = focus_manager
        .get_dialog_data()
        .map(|dialog| dialog.is_loading)
        .unwrap_or(false);

    // Command line / palette area
    let command_render_area = if root_chunks.len() > *chunk_idx {
        Some(root_chunks[*chunk_idx])
    } else {
        None
    };
    if command_render_area.is_some() {
        *chunk_idx += 1;
    }

    render_status_line(
        f,
        status_line_area,
        current_dir,
        theme,
        current_fps,
        app_state,
        router,
        dialog_is_loading,
    );

    // Render command line or palette
    if let Some(area) = command_render_area {
        if navigation_state.active {
            find_file_palette::render_find_file_palette(
                f,
                area,
                theme,
                navigation_state,
                &app_state.interaction.command_message,
            );
        } else if matches!(
            focus_manager.current_target(),
            Some(FocusTarget::CommandBar)
        ) {
            render_command_line(
                f,
                area,
                &mut app_state.interaction.command_input,
                true,
                theme,
                &app_state.interaction.command_message,
            );
        }
    }
}
