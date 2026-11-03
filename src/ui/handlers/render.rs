// src/ui/handlers/render.rs

use crate::bottom_panel::layout::{bottom_panel_constraints, render_bottom_panel};
use crate::buffer::render_buffer_list;
use crate::buffer::state::{AppView, BufferState, PaneEditors};
use crate::components::{PaneLayoutOwner, render_background};
use crate::config::colors::themes::Theme;
use crate::dialog::render_dialog;
use crate::editor_instance::EditorInstanceId;
use crate::focus_manager::{Control, FocusManagerExt, OverlayPayload};
use crate::modes::general::command_navigation::{NavigationState, TableDependencyGraph};
use crate::navigation::{Page, Router};
use crate::pages::add_logic::ui::render_add_logic;
use crate::pages::add_table::ui::render_add_table;
use crate::pages::add_validation::state::is_add_validation_library_picker;
use crate::pages::add_validation::ui::{
    render_add_validation, render_add_validation_picker_preview,
};
use crate::pages::add_validation_rule::ui::render_add_validation_rule;
use crate::pages::add_validation_rule_picker::ui::render_add_validation_rule_picker;
use crate::pages::add_validation_set::state::is_add_validation_set_library_picker;
use crate::pages::add_validation_set::ui::{
    render_add_validation_set, render_add_validation_set_picker_preview,
};
use crate::pages::auth::render_auth;
use crate::pages::change_password::render_change_password;
use crate::pages::forms::grid::render_form_grid;
use crate::pages::forms::render_form_page;
use crate::pages::intro::render_intro;
use crate::pages::login::render_login;
use crate::pages::register::render_register;
use crate::picker::{centered_picker_area, render_picker, render_picker_with_custom_preview};
use crate::sidebar::{calculate_sidebar_layout, render_sidebar};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use crate::ui::overlay::CanvasSuggestionsOverlayTarget;
use tui_pages::PaneSplit;

use crate::buffer::WorkspacePane;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Margin, Rect},
    widgets::{Block, Borders, Paragraph},
};
use tui_pages::canvas::render_suggestions_dropdown;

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
    pane_editors: &PaneEditors,
    theme: &Theme,
    focus_manager: &mut tui_pages::FocusManager<Control, OverlayPayload>,
    navigation_state: &mut NavigationState,
    current_dir: &str,
    current_fps: f64,
    app_state: &mut AppState,
) {
    render_background(f, f.area(), theme);
    let focus_query = focus_manager.query_target();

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

    let (current_page, pane_layout_store) = router.page_and_pane_layouts_mut();
    let pane_owner = current_page.pane_layout_owner();
    let mut pane_layout = pane_owner.map(|owner| pane_layout_store.context(owner));
    let canvas_suggestions_anchor = match current_page {
        Page::Welcome(page) => {
            page.render(f, main_content_area, theme, &focus_query);
            None
        }
        Page::Connections(page) => {
            page.render_client(f, main_content_area, theme, &focus_query);
            None
        }
        Page::Intro(state) => {
            let (sidebar_area, intro_actual_area) =
                calculate_sidebar_layout(app_state.ui.show_sidebar, main_content_area);
            if let Some(sidebar_rect) = sidebar_area {
                render_sidebar(
                    f,
                    sidebar_rect,
                    theme,
                    &app_state.profile_tree,
                    &app_state.selected_profile,
                    true,
                    None,
                    app_state.ui.show_system_tables,
                );
            }
            render_intro(f, state, intro_actual_area, theme, app_state, &focus_query);
            None
        }
        Page::Auth(state) => {
            render_auth(f, state, main_content_area, theme, app_state, &focus_query);
            None
        }
        Page::SshAuth(page) => {
            crate::ssh_auth::ui::render(f, main_content_area, theme, page, &focus_query)
        }
        Page::Security(page) => {
            crate::security::render(f, main_content_area, theme, page, &focus_query)
        }
        Page::Login(page) => {
            render_login(f, main_content_area, theme, page, app_state, &focus_query)
        }
        Page::Register(state) => {
            render_register(f, main_content_area, theme, state, app_state, &focus_query)
        }
        Page::ChangePassword(state) => {
            render_change_password(f, main_content_area, theme, state, app_state, &focus_query)
        }
        Page::Admin(state) => {
            crate::pages::admin::admin::ui::render_admin_panel_admin(
                f,
                main_content_area,
                app_state,
                state,
                theme,
                pane_layout.as_mut().expect("admin has a pane layout owner"),
                &focus_query,
            );
            None
        }
        Page::PostingTemplates(profile) => {
            if let Some(list) = app_state.posting_templates.lists.get_mut(profile) {
                crate::pages::posting_templates::ui::render_list(f, main_content_area, profile, list, theme, &focus_query);
            }
            None
        }
        Page::Keybindings(state) => {
            crate::pages::keybindings::render_keybindings(
                f,
                main_content_area,
                theme,
                &app_state.keybindings,
                state,
                &focus_query,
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
                pane_layout
                    .as_mut()
                    .expect("non-admin has a pane layout owner"),
                &focus_query,
            );
            None
        }
        Page::Print(state) => {
            crate::pages::print::render_print_page(
                f,
                main_content_area,
                theme,
                app_state,
                state,
                pane_layout.as_mut().expect("print has a pane layout owner"),
                &focus_query,
            );
            None
        }
        Page::PrintPreview(state) => {
            crate::pages::print::render_print_preview_page(
                f,
                main_content_area,
                theme,
                state,
                pane_layout
                    .as_mut()
                    .expect("print preview has a pane layout owner"),
                &focus_query,
            );
            None
        }
        Page::AddValidation(state) => render_add_validation(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            pane_layout
                .as_mut()
                .expect("add validation has a pane layout owner"),
            &focus_query,
        ),
        Page::AddValidationSet(state) => render_add_validation_set(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            None,
            pane_layout
                .as_mut()
                .expect("validation set has a pane layout owner"),
            &focus_query,
        ),
        Page::AddValidationRule(state) => render_add_validation_rule(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            pane_layout
                .as_mut()
                .expect("validation rule has a pane layout owner"),
            &focus_query,
        ),
        Page::AddValidationRulePicker(state) => {
            render_add_validation_rule_picker(
                f,
                main_content_area,
                theme,
                app_state,
                state,
                pane_layout
                    .as_mut()
                    .expect("rule picker has a pane layout owner"),
                &focus_query,
            );
            None
        }
        Page::AddLogic(state) => {
            render_add_logic(f, main_content_area, theme, app_state, state, &focus_query)
        }
        Page::AddTable(state) => render_add_table(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            pane_layout
                .as_mut()
                .expect("add table has a pane layout owner"),
            &focus_query,
        ),
        Page::Import(state) => crate::pages::import_export::import::ui::render_import(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            &focus_query,
        ),
        Page::Export(state) => crate::pages::import_export::export::ui::render_export(
            f,
            main_content_area,
            theme,
            app_state,
            state,
            &focus_query,
        ),
        Page::Form(_) | Page::Preview(_) | Page::Accounting(_) | Page::PostingTemplate(_) | Page::RateChoice(_) => {
            let (sidebar_area, form_actual_area) =
                calculate_sidebar_layout(app_state.ui.show_sidebar, main_content_area);
            if let Some(sidebar_rect) = sidebar_area {
                let current_table = crate::buffer::active_pane_view(buffer_state)
                    .and_then(AppView::form_path)
                    .and_then(|path| {
                        pane_editors
                            .active(buffer_state)
                            .and_then(|instance| app_state.form_state_for_instance_ref(instance))
                            .or_else(|| app_state.form_state_for_path_ref(path))
                    })
                    .map(|form| crate::sidebar::ui::SidebarTableTarget {
                        profile_name: form.profile_name.clone(),
                        table_name: form.table_name.clone(),
                        global: form.is_global,
                    });
                render_sidebar(
                    f,
                    sidebar_rect,
                    theme,
                    &app_state.profile_tree,
                    &app_state.selected_profile,
                    false,
                    current_table.as_ref(),
                    app_state.ui.show_system_tables,
                );
            }

            if buffer_state.is_split() {
                let direction = match buffer_state
                    .split_direction()
                    .unwrap_or(PaneSplit::Vertical)
                {
                    PaneSplit::Vertical => Direction::Horizontal,
                    PaneSplit::Horizontal => Direction::Vertical,
                };
                let mut constraints = Vec::new();
                for index in 0..buffer_state.panes().len() {
                    if index > 0 && matches!(direction, Direction::Horizontal) {
                        constraints.push(Constraint::Length(1));
                    }
                    constraints.push(Constraint::Ratio(1, buffer_state.panes().len() as u32));
                }
                let pane_areas = Layout::default()
                    .direction(direction)
                    .constraints(constraints)
                    .split(form_actual_area);
                let mut active_anchor = None;

                for index in 1..buffer_state.panes().len() {
                    if matches!(direction, Direction::Horizontal) {
                        let area_index = split_pane_area_index(direction, index);
                        render_vertical_split_separator(f, pane_areas[area_index - 1], theme);
                    }
                }

                for (index, pane) in buffer_state.panes().iter().enumerate() {
                    if index == buffer_state.active_pane_index() {
                        continue;
                    }
                    let area_index = split_pane_area_index(direction, index);
                    render_split_pane(
                        f,
                        pane_areas[area_index],
                        app_state,
                        theme,
                        pane,
                        pane_editors.for_pane(pane),
                        false,
                        false,
                    );
                }

                if let Some(pane) = buffer_state.panes().get(buffer_state.active_pane_index()) {
                    let area_index =
                        split_pane_area_index(direction, buffer_state.active_pane_index());
                    active_anchor = render_split_pane(
                        f,
                        pane_areas[area_index],
                        app_state,
                        theme,
                        pane,
                        pane_editors.for_pane(pane),
                        true,
                        focus_query.is_on_canvas(),
                    );
                }

                active_anchor
            } else {
                buffer_state
                    .panes()
                    .get(buffer_state.active_pane_index())
                    .and_then(|pane| {
                        render_split_pane(
                            f,
                            form_actual_area,
                            app_state,
                            theme,
                            pane,
                            pane_editors.for_pane(pane),
                            true,
                            focus_query.is_on_canvas(),
                        )
                    })
            }
        }
    };

    render_canvas_suggestions_overlay(f, router, app_state, theme, canvas_suggestions_anchor);

    // Global overlays (not tied to a page)
    if let Some(area) = buffer_list_area {
        render_buffer_list(f, area, theme, buffer_state, app_state);
    }

    let picker_rendered = focus_manager
        .with_picker_mut(|picker_data| {
            if crate::pages::forms::carry_picker::is_carry(picker_data) {
                if let Some(picker) = app_state.carry_picker.as_mut() {
                    crate::pages::forms::carry_picker::render(f, theme, picker, picker_data);
                }
            } else if let Some(target) =
                crate::pages::accounting::picker::journal_target(picker_data)
            {
                render_picker_with_custom_preview(
                    f,
                    centered_picker_area(f.area()),
                    theme,
                    picker_data,
                    true,
                    |f, area, _| match app_state.accounting.journal_previews.get(&target) {
                        Some(Ok(journal)) => {
                            crate::pages::ledger::render_journal(f, area, theme, journal)
                        }
                        Some(Err(error)) => {
                            f.render_widget(Paragraph::new(error.as_str()).style(theme.error), area)
                        }
                        None => f.render_widget(
                            Paragraph::new("Loading journal…").style(theme.muted),
                            area,
                        ),
                    },
                );
            } else if let Some(editor) =
                crate::pages::forms::picker::form_picker_preview(app_state, picker_data)
            {
                render_picker_with_custom_preview(
                    f,
                    centered_picker_area(f.area()),
                    theme,
                    picker_data,
                    true,
                    |f, area, _| {
                        let block = Block::default()
                            .borders(Borders::ALL)
                            .border_style(theme.border);
                        let inner = block.inner(area);
                        f.render_widget(block, area);
                        let form = editor.data_provider();
                        render_form_page(
                            f,
                            inner,
                            &editor,
                            &form.table_name,
                            theme,
                            form.total_count,
                            form.current_position,
                            false,
                        );
                    },
                );
            } else if let Page::AddValidation(page) = &router.current {
                if is_add_validation_library_picker(picker_data) {
                    render_picker_with_custom_preview(
                        f,
                        centered_picker_area(f.area()),
                        theme,
                        picker_data,
                        true,
                        |f, area, picker| {
                            render_add_validation_picker_preview(f, area, theme, page, picker);
                        },
                    );
                } else {
                    render_picker(f, centered_picker_area(f.area()), theme, picker_data, true);
                }
            } else if let Page::AddValidationSet(page) = &router.current {
                if is_add_validation_set_library_picker(picker_data) {
                    render_picker_with_custom_preview(
                        f,
                        centered_picker_area(f.area()),
                        theme,
                        picker_data,
                        true,
                        |f, area, picker| {
                            render_add_validation_set_picker_preview(f, area, theme, page, picker);
                        },
                    );
                } else {
                    render_picker(f, centered_picker_area(f.area()), theme, picker_data, true);
                }
            } else {
                render_picker(f, centered_picker_area(f.area()), theme, picker_data, true);
            }
        })
        .is_some();
    if !picker_rendered {
        if let Some(dialog_data) = focus_manager.get_dialog_data() {
            if dialog_data.purpose
                == Some(crate::ui::handlers::context::DialogPurpose::DiscardCarryRules)
            {
                if let Some(picker) = app_state.carry_picker.as_mut() {
                    crate::pages::forms::carry_picker::render_behind_confirmation(f, theme, picker);
                }
            }
            render_dialog(f, f.area(), theme, &dialog_data, &focus_query);
        }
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

    let key_menu_theme =
        tui_pages::KeyMenuTheme::from_theme_styles(app_state.theme_manager.styles());
    if !app_state.interaction.data_menu.is_empty() {
        tui_pages::render_key_menu(
            f,
            f.area(),
            app_state.interaction.data_menu.as_key_menu(),
            &key_menu_theme,
        );
    }
    if let Some(keybinding_menu) = app_state.interaction.keybinding_menu.as_ref() {
        // Render last so keybinding hints always win in the overlapping area.
        tui_pages::render_key_menu(f, f.area(), keybinding_menu, &key_menu_theme);
    }
    if crate::pages::forms::search::active(app_state) {
        use ratatui::style::Color;
        let background = theme
            .styles
            .background
            .bg
            .or(theme.app_bg.bg)
            .unwrap_or(Color::Reset);
        let (r, g, b) = search_background_rgb(background);
        let dark = u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 < 128_000;
        let shift = |channel: u8| {
            let channel = u16::from(channel);
            let channel = if dark {
                channel + (255 - channel) * 12 / 100
            } else {
                channel * 88 / 100
            };
            channel as u8
        };
        let shifted = Color::Rgb(shift(r), shift(g), shift(b));
        let area = f.area();
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let cell = &mut f.buffer_mut()[(x, y)];
                if (cell.bg == background || cell.bg == Color::Reset)
                    && !cell.modifier.contains(ratatui::style::Modifier::REVERSED)
                {
                    let foreground = search_text_color(cell.fg, shifted, theme.text.fg);
                    cell.set_bg(shifted).set_fg(foreground);
                }
            }
        }
    }
}

fn search_background_rgb(color: ratatui::style::Color) -> (u8, u8, u8) {
    use ratatui::style::Color;
    let index = match color {
        Color::Rgb(r, g, b) => return (r, g, b),
        Color::Reset | Color::Black => 0,
        Color::Red => 1,
        Color::Green => 2,
        Color::Yellow => 3,
        Color::Blue => 4,
        Color::Magenta => 5,
        Color::Cyan => 6,
        Color::Gray => 7,
        Color::DarkGray => 8,
        Color::LightRed => 9,
        Color::LightGreen => 10,
        Color::LightYellow => 11,
        Color::LightBlue => 12,
        Color::LightMagenta => 13,
        Color::LightCyan => 14,
        Color::White => 15,
        Color::Indexed(index) => index,
    };
    match index {
        0..=15 => [
            (0, 0, 0),
            (128, 0, 0),
            (0, 128, 0),
            (128, 128, 0),
            (0, 0, 128),
            (128, 0, 128),
            (0, 128, 128),
            (192, 192, 192),
            (128, 128, 128),
            (255, 0, 0),
            (0, 255, 0),
            (255, 255, 0),
            (0, 0, 255),
            (255, 0, 255),
            (0, 255, 255),
            (255, 255, 255),
        ][usize::from(index)],
        16..=231 => {
            let index = index - 16;
            let levels = [0, 95, 135, 175, 215, 255];
            (
                levels[usize::from(index / 36)],
                levels[usize::from(index / 6 % 6)],
                levels[usize::from(index % 6)],
            )
        }
        _ => {
            let gray = 8 + (index - 232) * 10;
            (gray, gray, gray)
        }
    }
}

fn search_text_color(
    foreground: ratatui::style::Color,
    background: ratatui::style::Color,
    theme_foreground: Option<ratatui::style::Color>,
) -> ratatui::style::Color {
    use ratatui::style::Color;
    let luminance = |color| {
        let (r, g, b) = search_background_rgb(color);
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        linear(r) * 0.2126 + linear(g) * 0.7152 + linear(b) * 0.0722
    };
    let background = luminance(background);
    for color in [Some(foreground), theme_foreground].into_iter().flatten() {
        if color == Color::Reset {
            continue;
        }
        let text = luminance(color);
        if (text.max(background) + 0.05) / (text.min(background) + 0.05) >= 4.5 {
            return color;
        }
    }
    if background > 0.179 {
        Color::Rgb(0, 0, 0)
    } else {
        Color::Rgb(255, 255, 255)
    }
}

#[cfg(test)]
mod search_color_tests {
    use super::search_text_color;
    use ratatui::style::Color;

    #[test]
    fn normal_text_has_explicit_contrast_on_search_backgrounds() {
        let text = Color::Rgb(92, 97, 102);
        let light = Color::Rgb(220, 220, 220);
        assert_eq!(search_text_color(Color::Reset, light, Some(text)), text);
        assert_eq!(search_text_color(light, light, Some(text)), text);
        assert_eq!(
            search_text_color(Color::Reset, light, None),
            Color::Rgb(0, 0, 0)
        );
        assert_eq!(
            search_text_color(Color::Rgb(30, 30, 30), Color::Rgb(30, 30, 30), None),
            Color::Rgb(255, 255, 255)
        );
    }
}

fn split_pane_area_index(direction: Direction, pane_index: usize) -> usize {
    if matches!(direction, Direction::Horizontal) {
        pane_index * 2
    } else {
        pane_index
    }
}

fn render_split_pane(
    f: &mut Frame,
    area: Rect,
    app_state: &AppState,
    theme: &Theme,
    pane: &WorkspacePane,
    editor_instance: Option<&EditorInstanceId>,
    focused: bool,
    draw_cursor: bool,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    match &pane.view {
        AppView::Form(path) | AppView::FormBuffer { path, .. } => render_form_buffer(
            f,
            area,
            app_state,
            path,
            editor_instance,
            theme,
            focused,
            draw_cursor,
        ),
        AppView::RateChoice { form_path } => {
            if let Some(page) = app_state.rate_choices.pages.get(form_path) {
                crate::pages::rates::ui::render(f, area, page, theme, draw_cursor);
            }
            None
        }
        AppView::PostingTemplate { profile_name, template_id } => {
            let key = (profile_name.clone(), *template_id);
            if let Some(page) = app_state.posting_templates.pages.get(&key) {
                crate::pages::posting_templates::ui::render(f, area, &key, page, theme, draw_cursor);
            }
            None
        }
        AppView::Accounting { profile_name } => {
            if let Some(page) = app_state.accounting.pages.get(profile_name) {
                crate::pages::accounting::ui::render(f, area, page, theme, draw_cursor);
            }
            None
        }
        AppView::Preview { target } => {
            crate::pages::preview::render_preview(
                f,
                area,
                theme,
                target,
                app_state.preview.view(target),
                focused,
            );
            None
        }
        view => {
            render_unsupported_split_pane(
                f,
                area,
                theme,
                &view.display_name_with_context(app_state.current_view_table_name.as_deref()),
                focused,
            );
            None
        }
    }
}

fn render_vertical_split_separator(f: &mut Frame, area: Rect, theme: &Theme) {
    let separator = std::iter::repeat("│")
        .take(area.height as usize)
        .collect::<Vec<_>>()
        .join("\n");
    f.render_widget(Paragraph::new(separator).style(theme.border), area);
}

fn centered_form_area(area: Rect) -> Rect {
    let available_width = area.width;
    if available_width >= 80 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Min(0),
                Constraint::Length(80),
                Constraint::Min(0),
            ])
            .split(area)[1]
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Min(0),
                Constraint::Length(available_width),
                Constraint::Min(0),
            ])
            .split(area)[1]
    }
}

fn render_form_buffer(
    f: &mut Frame,
    area: Rect,
    app_state: &AppState,
    path: &str,
    editor_instance: Option<&EditorInstanceId>,
    theme: &Theme,
    focused: bool,
    draw_cursor: bool,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let editor = editor_instance
        .and_then(|instance| app_state.editor_for_instance_ref(instance))
        .or_else(|| app_state.editor_for_path_ref(path));
    let Some(editor) = editor else {
        return None;
    };
    let form_state = editor_instance
        .and_then(|instance| app_state.form_state_for_instance_ref(instance))
        .or_else(|| app_state.form_state_for_path_ref(path));
    let (total_count, current_position) = if let Some(fs) = form_state {
        (fs.total_count, fs.current_position)
    } else {
        (0, 1)
    };
    let table_name = form_title_path(app_state, path);

    let grid = match editor_instance {
        Some(instance) => app_state.form_grid_for_instance_ref(instance),
        None => app_state.form_grid_for_path_ref(path),
    };
    if let Some(grid) = grid {
        render_form_grid(f, area, grid, &table_name, theme, focused);
        return None;
    }

    let form_render_area = centered_form_area(area);

    render_form_page(
        f,
        form_render_area,
        editor,
        &table_name,
        theme,
        total_count,
        current_position,
        focused && draw_cursor,
    )
}

fn render_unsupported_split_pane(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    name: &str,
    focused: bool,
) {
    let border_style = if focused {
        theme.border_active
    } else {
        theme.border
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(format!(" {} ", name))
        .style(theme.app_bg);
    let inner = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });
    f.render_widget(block, area);
    f.render_widget(Paragraph::new(crate::tr!("pane-form-buffers-only")), inner);
}

fn render_canvas_suggestions_overlay(
    f: &mut Frame,
    router: &Router,
    app_state: &AppState,
    theme: &Theme,
    anchor: Option<CanvasSuggestionsOverlayAnchor>,
) {
    let Some(anchor) = anchor else {
        return;
    };

    match &router.current {
        Page::SshAuth(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &theme.styles,
                &page.editor,
            );
        }
        Page::Login(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &theme.styles,
                &page.editor,
            );
        }
        Page::Register(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &theme.styles,
                &page.editor,
            );
        }
        Page::ChangePassword(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &theme.styles,
                &page.editor,
            );
        }
        Page::AddTable(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &theme.styles,
                &page.editor,
            );
        }
        Page::AddValidation(_) => {}
        Page::AddValidationSet(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &theme.styles,
                &page.editor,
            );
        }
        Page::AddValidationRule(page) => {
            render_suggestions_dropdown(
                f,
                anchor.frame_area,
                anchor.input_rect,
                &theme.styles,
                &page.editor,
            );
        }
        Page::AddLogic(page) => match anchor.target {
            CanvasSuggestionsOverlayTarget::PrimaryEditor => {
                render_suggestions_dropdown(
                    f,
                    anchor.frame_area,
                    anchor.input_rect,
                    &theme.styles,
                    &page.editor,
                );
            }
            CanvasSuggestionsOverlayTarget::AddLogicScriptEditor => {
                render_suggestions_dropdown(
                    f,
                    anchor.frame_area,
                    anchor.input_rect,
                    &theme.styles,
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
                    &theme.styles,
                    editor,
                );
            }
        }
        _ => {}
    }
}
