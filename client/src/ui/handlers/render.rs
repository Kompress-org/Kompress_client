// src/ui/handlers/render.rs

use crate::components::{
    render_background,
    render_buffer_list,
    render_command_line, // For the normal command line
    render_status_line,
    intro::intro::render_intro,
    handlers::sidebar::{self, calculate_sidebar_layout},
    form::form::render_form,
    admin::render_add_table,
    admin::add_logic::render_add_logic,
    auth::{login::render_login, register::render_register},
    common::find_file_palette, // Add this import
};
use crate::config::colors::themes::Theme;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    Frame,
};
use crate::state::pages::canvas_state::CanvasState;
use crate::state::pages::form::FormState;
use crate::state::pages::auth::AuthState;
use crate::state::pages::auth::LoginState;
use crate::state::pages::auth::RegisterState;
use crate::state::pages::intro::IntroState;
use crate::state::app::buffer::BufferState;
use crate::state::app::state::AppState;
use crate::state::pages::admin::AdminState;
use crate::state::app::highlight::HighlightState;
use crate::modes::general::command_navigation::NavigationState;

#[allow(clippy::too_many_arguments)]
pub fn render_ui(
    f: &mut Frame,
    form_state: &mut FormState,
    auth_state: &mut AuthState,
    login_state: &LoginState,
    register_state: &RegisterState,
    intro_state: &IntroState,
    admin_state: &mut AdminState,
    buffer_state: &BufferState,
    theme: &Theme,
    is_event_handler_edit_mode: bool,
    highlight_state: &HighlightState,
    event_handler_command_input: &str,
    event_handler_command_mode_active: bool,
    event_handler_command_message: &str,
    navigation_state: &NavigationState,
    total_count: u64,
    current_position: u64,
    current_dir: &str,
    current_fps: f64,
    app_state: &AppState,
) {
    render_background(f, f.area(), theme);

    const PALETTE_OPTIONS_HEIGHT_FOR_LAYOUT: u16 = 15; // Matches component's internal const

    let mut bottom_area_constraints: Vec<Constraint> = vec![Constraint::Length(1)];

    let command_palette_area_height = if navigation_state.active {
        1 + PALETTE_OPTIONS_HEIGHT_FOR_LAYOUT // Input line + fixed height for options
    } else if event_handler_command_mode_active {
        1
    } else {
        0
    };

    if command_palette_area_height > 0 {
        bottom_area_constraints.push(Constraint::Length(command_palette_area_height));
    }

    let mut main_layout_constraints = vec![Constraint::Min(1)];
    if app_state.ui.show_buffer_list {
        main_layout_constraints.insert(0, Constraint::Length(1));
    }
    main_layout_constraints.extend(bottom_area_constraints);

    let root_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(main_layout_constraints)
        .split(f.area());

    let mut chunk_idx = 0;
    let buffer_list_area = if app_state.ui.show_buffer_list {
        chunk_idx += 1;
        Some(root_chunks[0])
    } else {
        None
    };

    let main_content_area = root_chunks[chunk_idx];
    chunk_idx += 1;

    let status_line_area = root_chunks[chunk_idx];
    chunk_idx += 1;

    let mut command_render_area = None;
    if command_palette_area_height > 0 {
        if root_chunks.len() > chunk_idx {
             command_render_area = Some(root_chunks[chunk_idx]);
        }
    }

    // --- Render main content views ---
    if app_state.ui.show_intro {
        render_intro(f, intro_state, main_content_area, theme);
    } else if app_state.ui.show_register {
        render_register(
            f, main_content_area, theme, register_state, app_state,
            register_state.current_field() < 4,
            highlight_state,
        );
    } else if app_state.ui.show_add_table {
        render_add_table(
            f, main_content_area, theme, app_state, &mut admin_state.add_table_state,
            is_event_handler_edit_mode,
            highlight_state,
        );
    } else if app_state.ui.show_add_logic {
        render_add_logic(
            f, main_content_area, theme, app_state, &mut admin_state.add_logic_state,
            is_event_handler_edit_mode, highlight_state,
        );
    } else if app_state.ui.show_login {
        render_login(
            f, main_content_area, theme, login_state, app_state,
            login_state.current_field() < 2,
            highlight_state,
        );
    } else if app_state.ui.show_admin {
        crate::components::admin::admin_panel::render_admin_panel(
            f, app_state, auth_state, admin_state, main_content_area, theme,
            &app_state.profile_tree, &app_state.selected_profile,
        );
    } else if app_state.ui.show_form {
        let (sidebar_area, form_actual_area) = calculate_sidebar_layout(
            app_state.ui.show_sidebar, main_content_area
        );
        if let Some(sidebar_rect) = sidebar_area {
            sidebar::render_sidebar(
                f, sidebar_rect, theme, &app_state.profile_tree, &app_state.selected_profile
            );
        }
        let available_width = form_actual_area.width;
        let form_render_area = if available_width >= 80 {
            Layout::default().direction(Direction::Horizontal)
                .constraints([Constraint::Min(0), Constraint::Length(80), Constraint::Min(0)])
                .split(main_content_area)[1]
        } else {
            Layout::default().direction(Direction::Horizontal)
                .constraints([Constraint::Min(0), Constraint::Length(available_width.min(80)), Constraint::Min(0)])
                .split(form_actual_area)[1]
        };
        let fields_vec: Vec<&str> = form_state.fields.iter().map(AsRef::as_ref).collect();
        let values_vec: Vec<&String> = form_state.values.iter().collect();
        render_form(
            f, form_render_area, form_state, &fields_vec, &form_state.current_field,
            &values_vec, theme, is_event_handler_edit_mode, highlight_state,
            total_count, current_position,
        );
    }

    if let Some(area) = buffer_list_area {
        if app_state.ui.show_buffer_list {
            render_buffer_list(f, area, theme, buffer_state, app_state);
        }
    }

    render_status_line(f, status_line_area, current_dir, theme, is_event_handler_edit_mode, current_fps);

    if let Some(area) = command_render_area {
        if navigation_state.active {
            // Call the new component
            find_file_palette::render_find_file_palette(
                f,
                area,
                theme,
                &navigation_state.input,
                &navigation_state.filtered_options.iter().map(|(_, opt)| opt.clone()).collect::<Vec<_>>(),
                navigation_state.selected_index,
            );
        } else if event_handler_command_mode_active {
            render_command_line(
                f,
                area,
                event_handler_command_input,
                true,
                theme,
                event_handler_command_message,
            );
        }
    }
}
