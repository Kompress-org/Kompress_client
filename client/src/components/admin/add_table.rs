// src/components/admin/add_table.rs
use crate::config::colors::themes::Theme;
use crate::state::app::highlight::HighlightState;
use crate::state::app::state::AppState;
use crate::state::pages::add_table::{AddTableFocus, AddTableState};
use crate::state::pages::canvas_state::CanvasState;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Cell, Row, Table},
    Frame,
};
// Assuming render_canvas exists and works like in register.rs
use crate::components::handlers::canvas::render_canvas;

/// Renders the Add New Table page layout.
pub fn render_add_table(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    app_state: &AppState,
    add_table_state: &mut AddTableState,
    is_edit_mode: bool,
    highlight_state: &HighlightState,
) {
    // Determine if focus is on canvas inputs vs other elements based on AddTableState
    let focus_on_canvas_inputs = matches!(
        add_table_state.current_focus,
        AddTableFocus::InputTableName
            | AddTableFocus::InputColumnName
            | AddTableFocus::InputColumnType
    );

    // Main block for the whole page
    let main_block = Block::default()
        .title(" Add New Table ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    // Split the inner area horizontally: Left info pane | Right input/action pane
    let horizontal_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50), // Left Pane
            Constraint::Percentage(50), // Right Pane
        ].as_ref())
        .split(inner_area);

    let left_pane = horizontal_chunks[0];
    let right_pane = horizontal_chunks[1];

    // --- Left Pane ---
    let left_vertical_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Profile & Table Name header
            Constraint::Min(5),    // Columns section (expandable)
            Constraint::Length(1), // Separator (placeholder for now)
            Constraint::Min(3),    // Indexes section (expandable)
            Constraint::Length(1), // Separator (placeholder for now)
            Constraint::Min(3),    // Links section (expandable)
        ].as_ref())
        .split(left_pane);

    // --- Left Pane Rendering ---
    // Profile & Table Name section (Displays current state)
    let profile_text = Paragraph::new(vec![
        Line::from(Span::styled(
                format!("profile: {}", add_table_state.profile_name), // Use actual profile
                theme.fg,
        )),
        Line::from(Span::styled(
                format!("table name: {}", add_table_state.table_name), // Use actual table name (from input)
                theme.fg,
        ))
    ])
        .block(
            Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
        );
    f.render_widget(profile_text, left_vertical_chunks[0]);

    // --- Columns Table ---
    let columns_focused =
        add_table_state.current_focus == AddTableFocus::ColumnsTable;
    let columns_border_style = if columns_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    // --- Create Table Rows from State ---
    let column_rows: Vec<Row> = add_table_state
        .columns
        .iter()
        .map(|col_def| {
            Row::new(vec![
                Cell::from(col_def.name.clone()),
                Cell::from(col_def.data_type.clone()),
            ])
            .style(Style::default().fg(theme.fg))
        })
        .collect();

    // --- Define Table Header ---
    let header_cells = ["Name", "Type"]
        .iter()
        .map(|h| Cell::from(*h).style(Style::default().fg(theme.accent)));
    let header = Row::new(header_cells).height(1).bottom_margin(1);

    // --- Create the Table Widget ---
    let columns_table = Table::new(column_rows, [Constraint::Percentage(50), Constraint::Percentage(50)])
        .header(header)
        .block(
        Block::default()
            .title(Span::styled(" Columns ", theme.fg))
            .borders(Borders::TOP) // Separator from Profile/Name
            .border_style(columns_border_style),
        )
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED).fg(theme.highlight)) // Style for selected row
        .highlight_symbol(" > "); // Symbol for selected row

    // --- Render the Table ---
    f.render_stateful_widget(
        columns_table,
        left_vertical_chunks[1],
        &mut add_table_state.column_table_state,
    );

    // --- Indexes Table ---
    let indexes_focused =
        add_table_state.current_focus == AddTableFocus::IndexesTable;
    let indexes_border_style = if indexes_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    // TODO: Replace this Paragraph with a Table/List widget for add_table_state.indexes
    let indexes_content = Paragraph::new(vec![
        Line::from(Span::styled("Column name", theme.accent)), // Header
        Line::from("... Index list placeholder ..."),
    ])
    .block(
        Block::default()
            .title(Span::styled(" Indexes ", theme.fg))
            .borders(Borders::TOP) // Separator from Columns
            .border_style(indexes_border_style), // Indicate focus
    );
    f.render_widget(indexes_content, left_vertical_chunks[3]);

    // --- Links Table ---
    let links_focused = add_table_state.current_focus == AddTableFocus::LinksTable;
    let links_border_style = if links_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    // TODO: Replace this Paragraph with a Table widget for add_table_state.links
    let links_content = Paragraph::new(vec![
        Line::from(Span::styled("Linked table          Required", theme.accent)), // Header
        Line::from("... Link list placeholder ..."),
    ])
    .block(
        Block::default()
            .title(Span::styled(" Links ", theme.fg))
            .borders(Borders::TOP) // Separator from Indexes
            .border_style(links_border_style), // Indicate focus
    );
    f.render_widget(links_content, left_vertical_chunks[5]);

    // --- Right Pane ---
    let right_vertical_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // Area for render_canvas (3 fields + 2 border)
            Constraint::Length(3), // Add Button Area
            Constraint::Min(1),    // Spacer
            Constraint::Length(3), // Save/Cancel buttons area
        ].as_ref())
        .split(right_pane);

    let canvas_area = right_vertical_chunks[0];
    let add_button_area = right_vertical_chunks[1];
    let bottom_buttons_area = right_vertical_chunks[3];

    // --- Use render_canvas for Inputs ---
    // Pass is_edit_mode determined by the main loop based on AppMode
    // Only show edit styling if AppMode is Edit AND focus is on one of the canvas inputs
    let _active_field_rect = render_canvas(
        f,
        canvas_area,
        add_table_state, // Implements CanvasState
        &add_table_state.fields(), // Get field names from state
        &add_table_state.current_field(),
        &add_table_state.inputs(), // Get inputs from state
        theme,
        is_edit_mode && focus_on_canvas_inputs, // Only truly edit mode if focus is on canvas
        highlight_state,
    );

    // --- Buttons ---
    // Helper to get style based on focus
    let get_button_style = |button_focus: AddTableFocus| {
        let is_focused = add_table_state.current_focus == button_focus;
        // Base style: secondary color, unless focused then highlight color
        let mut style = Style::default().fg(if is_focused {
            theme.highlight
        } else {
            theme.secondary
        });
        // Apply bold and reverse if focused
        if is_focused {
            style = style
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED);
        }
        style
    };
    // Helper to get border style based on focus
    let get_button_border_style = |button_focus: AddTableFocus| {
        if add_table_state.current_focus == button_focus {
            Style::default().fg(theme.highlight) // Highlight border when focused
        } else {
            Style::default().fg(theme.secondary) // Dim border otherwise
        }
    };

    // Add Button
    let add_button = Paragraph::new(" Add ")
        .style(get_button_style(AddTableFocus::AddColumnButton))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(get_button_border_style(
                    AddTableFocus::AddColumnButton,
                )),
        );
    f.render_widget(add_button, add_button_area);

    // Bottom Buttons Area (Save, Cancel)
    let bottom_button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50), // Save Button
            Constraint::Percentage(50), // Cancel Button
        ].as_ref())
        .split(bottom_buttons_area);

    // Save Button
    let save_button = Paragraph::new(" Save table ")
        .style(get_button_style(AddTableFocus::SaveButton))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(get_button_border_style(AddTableFocus::SaveButton)),
        );
    f.render_widget(save_button, bottom_button_chunks[0]);

    // Cancel Button
    let cancel_button = Paragraph::new(" Cancel ")
        .style(get_button_style(AddTableFocus::CancelButton))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(get_button_border_style(
                    AddTableFocus::CancelButton,
                )),
        );
    f.render_widget(cancel_button, bottom_button_chunks[1]);
}

