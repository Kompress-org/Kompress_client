// src/ui/handlers/render.rs

use crate::bottom_panel::layout::{bottom_panel_constraints, render_bottom_panel};
use crate::buffer::render_buffer_list;
use crate::buffer::state::BufferState;
use crate::components::render_background;
use crate::config::colors::themes::Theme;
use crate::dialog::render_dialog;
use crate::focus_manager::FocusManager;
use crate::modes::general::command_navigation::{NavigationState, TableDependencyGraph};
use crate::navigation::{Page, Router};
use crate::pages::add_validation::ui::render_add_validation;
use crate::pages::add_logic::ui::render_add_logic;
use crate::pages::add_table::ui::render_add_table;
use crate::pages::forms::render_form_page;
use crate::pages::intro::render_intro;
use crate::pages::login::render_login;
use crate::pages::register::render_register;
use crate::picker::{centered_picker_area, render_picker};
use crate::sidebar::{calculate_sidebar_layout, render_sidebar};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use crate::ui::overlay::CanvasSuggestionsOverlayTarget;
use canvas::{render_suggestions_dropdown, DefaultCanvasTheme};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    Frame,
};

fn form_title_path(app_state: &AppState, path: &str) -> String {
    let Some((profile_name, table_name)) = path.split_once('/') else {
        return path.to_string();
    };

    let Some(profile) = app_state
        .profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
    else {
        return table_name.to_string();
    };

    let mut scoped_tree = app_state.profile_tree.clone();
    scoped_tree.profiles = vec![profile.clone()];

    let graph = TableDependencyGraph::from_profile_tree(&scoped_tree);
    let suffix = format!("/{}", table_name);

    graph
        .get_reachable_paths("")
        .into_iter()
        .find(|candidate| candidate == table_name || candidate.ends_with(&suffix))
        .unwrap_or_else(|| table_name.to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn render_ui(
    f: &mut Frame,
    router: &mut Router,
    buffer_state: &BufferState,
    theme: &Theme,
    focus_manager: &mut FocusManager,
    navigation_state: &mut NavigationState,
    current_dir: &str,
    current_fps: f64,
    app_state: &mut AppState,
) {
    render_background(f, f.area(), theme);

    // Layout: optional buffer list + main content + bottom panel
    let mut main_layout_constraints = vec![Constraint::Min(1)];
    if app_state.ui.show_buffer_list {
        main_layout_constraints.insert(0, Constraint::Length(1));
    }
    main_layout_constraints.extend(bottom_panel_constraints(
        app_state,
        navigation_state,
        focus_manager,
    ));

    let root_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(main_layout_constraints)
        .split(f.area());

    let mut chunk_idx = 0;
    let buffer_list_area = if app_state.ui.show_buffer_list {
        let area = Some(root_chunks[chunk_idx]);
        chunk_idx += 1;
        area
    } else {
        None
    };

    let main_content_area = root_chunks[chunk_idx];
    chunk_idx += 1;

    let canvas_suggestions_anchor = match &mut router.current {
        Page::Intro(state) => {
            render_intro(f, state, main_content_area, theme, &focus_manager.query());
            None
        }
        Page::Login(page) => render_login(
            f,
            main_content_area,
            theme,
            page,
            app_state,
            &focus_manager.query(),
        ),
        Page::Register(state) => render_register(
            f,
            main_content_area,
            theme,
            state,
            app_state,
            &focus_manager.query(),
        ),
        Page::Admin(state) => {
            crate::pages::admin::admin::ui::render_admin_panel_admin(
                f,
                main_content_area,
                app_state,
                state,
                theme,
                &focus_manager.query(),
            );
            None
        }
        Page::NonAdmin(state) => {
            crate::pages::admin::main::ui::render_non_admin_panel(
                f,
                main_content_area,
                theme,
                app_state,
                state,
                &focus_manager.query(),
            );
            None
        }
        Page::AddValidation(state) => render_add_validation(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            &focus_manager.query(),
        ),
        Page::AddLogic(state) => render_add_logic(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            &focus_manager.query(),
        ),
        Page::AddTable(state) => render_add_table(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            &focus_manager.query(),
        ),
        Page::Form(path) => {
            let (sidebar_area, form_actual_area) =
                calculate_sidebar_layout(app_state.ui.show_sidebar, main_content_area);
            if let Some(sidebar_rect) = sidebar_area {
                render_sidebar(
                    f,
                    sidebar_rect,
                    theme,
                    &app_state.profile_tree,
                    &app_state.selected_profile,
                );
            }
            let available_width = form_actual_area.width;
            let form_render_area = if available_width >= 80 {
                Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Min(0),
                        Constraint::Length(80),
                        Constraint::Min(0),
                    ])
                    .split(form_actual_area)[1]
            } else {
                Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Min(0),
                        Constraint::Length(available_width),
                        Constraint::Min(0),
                    ])
                    .split(form_actual_area)[1]
            };

            if let Some(editor) = app_state.editor_for_path_ref(path) {
                let (total_count, current_position) =
                    if let Some(fs) = app_state.form_state_for_path_ref(path) {
                        (fs.total_count, fs.current_position)
                    } else {
                        (0, 1)
                    };
                let table_name = form_title_path(app_state, path);

                render_form_page(
                    f,
                    form_render_area,
                    editor,
                    &table_name,
                    theme,
                    total_count,
                    current_position,
                )
            } else {
                None
            }
        }
    };

    render_canvas_suggestions_overlay(f, router, app_state, canvas_suggestions_anchor);

    // Global overlays (not tied to a page)
    if let Some(area) = buffer_list_area {
        render_buffer_list(f, area, theme, buffer_state, app_state);
    }

    if let Some(picker_data) = focus_manager.get_picker_data_mut() {
        render_picker(f, centered_picker_area(f.area()), theme, picker_data, true);
    } else if let Some(dialog_data) = focus_manager.get_dialog_data() {
        let focus_query = focus_manager.query();
        render_dialog(f, f.area(), theme, &dialog_data, &focus_query);
    }

    render_bottom_panel(
        f,
        &root_chunks,
        &mut chunk_idx,
        current_dir,
        theme,
        current_fps,
        app_state,
        router,
        navigation_state,
        focus_manager,
    );
}

fn render_canvas_suggestions_overlay(
    f: &mut Frame,
    router: &Router,
    app_state: &AppState,
    anchor: Option<CanvasSuggestionsOverlayAnchor>,
) {
    let Some(anchor) = anchor else {
        return;
    };

    match &router.current {
        Page::Login(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &DefaultCanvasTheme,
                &page.editor,
            );
        }
        Page::Register(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &DefaultCanvasTheme,
                &page.editor,
            );
        }
        Page::AddTable(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &DefaultCanvasTheme,
                &page.editor,
            );
        }
        Page::AddValidation(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &DefaultCanvasTheme,
                &page.editor,
            );
        }
        Page::AddLogic(page) => match anchor.target {
            CanvasSuggestionsOverlayTarget::PrimaryEditor => {
                render_suggestions_dropdown(
                    f,
                    anchor.frame_area,
                    anchor.input_rect,
                    &DefaultCanvasTheme,
                    &page.editor,
                );
            }
            CanvasSuggestionsOverlayTarget::AddLogicScriptEditor => {
                render_suggestions_dropdown(
                    f,
                    anchor.frame_area,
                    anchor.input_rect,
                    &DefaultCanvasTheme,
                    &page.script_editor,
                );
            }
        },
        Page::Form(path) => {
            if let Some(editor) = app_state.editor_for_path_ref(path) {
                render_suggestions_dropdown(
                    f,
                    anchor.frame_area,
                    anchor.input_rect,
                    &DefaultCanvasTheme,
                    editor,
                );
            }
        }
        _ => {}
    }
}
