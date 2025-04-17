// src/components/admin/add_table.rs
use crate::config::colors::themes::Theme;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};
use crate::state::app::state::AppState;
use crate::state::app::highlight::HighlightState;
use crate::state::pages::canvas_state::CanvasState;
use crate::components::handlers::canvas::render_canvas;
use crate::state::pages::add_table::AddTableState;

/// Renders a placeholder page for adding tables.
pub fn render_add_table(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    add_table_state: &mut AddTableState,
    is_edit_mode: bool,
    highlight_state: &HighlightState,
) {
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
            Constraint::Length(1), // Separator
            Constraint::Min(3),    // Indexes section (expandable)
            Constraint::Length(1), // Separator
            Constraint::Min(3),    // Links section (expandable)
        ].as_ref())
        .split(left_pane);

    // Profile & Table Name section
    let profile_text = Paragraph::new(vec![
        Line::from(Span::styled("profile: default", theme.fg)), // Placeholder
        Line::from(Span::styled("table name: [tablename]", theme.fg)), // Placeholder
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(profile_text, left_vertical_chunks[0]);

    // Columns section
    let columns_text = Paragraph::new(vec![
        Line::from(Span::styled("Name                  Type", theme.accent)), // Header
    ])
    .block(Block::default().title(Span::styled(" Columns ", theme.fg)));
    f.render_widget(columns_text, left_vertical_chunks[1]);

    // Indexes section
    let indexes_text = Paragraph::new(vec![
        Line::from(Span::styled("Column name", theme.accent)), // Header
    ])
    .block(
        Block::default()
            .title(Span::styled(" Indexes ", theme.fg))
            .borders(Borders::TOP) // Separator from Columns
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(indexes_text, left_vertical_chunks[3]);

    // Links section
    let links_text = Paragraph::new(vec![
        Line::from(Span::styled("Linked table          Required", theme.accent)), // Header
    ])
    .block(
        Block::default()
            .title(Span::styled(" Links ", theme.fg))
            .borders(Borders::TOP) // Separator from Indexes
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(links_text, left_vertical_chunks[5]);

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
    let _active_field_rect = render_canvas(
        f,
        canvas_area,
        add_table_state,
        &[
            "Table name",
            "Name",
            "Type",
        ],
        &add_table_state.current_field(),
        &add_table_state.inputs().iter().map(|s| *s).collect::<Vec<&String>>(),
        theme,
        is_edit_mode,
        highlight_state,
    );

    // Add Button (Placeholder)
    let add_button = Paragraph::new(" Add ")
        .style(Style::default().fg(theme.secondary))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme.secondary)),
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

    // Save Button (Placeholder)
    let save_button = Paragraph::new(" Save table ")
        .style(Style::default().fg(theme.secondary))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme.secondary)),
        );
    f.render_widget(save_button, bottom_button_chunks[0]);

    // Cancel Button (Placeholder)
    let cancel_button = Paragraph::new(" Cancel ")
        .style(Style::default().fg(theme.secondary))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme.secondary)),
        );
    f.render_widget(cancel_button, bottom_button_chunks[1]);
}
