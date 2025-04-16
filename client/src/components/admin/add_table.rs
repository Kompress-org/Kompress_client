// src/components/admin/add_table.rs
use crate::config::colors::themes::Theme;
use crate::state::{
    app::state::AppState,
    pages::add_table::{AddTableFocus, AddTableState},
};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Cell, Paragraph, Row, Table, TableState,
    },
    Frame,
};

/// Renders the detailed page for adding a new table.
pub fn render_add_table(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    app_state: &AppState,
    add_table_state: &mut AddTableState,
) {
    let focused_style = Style::default().fg(theme.highlight);
    let unfocused_style = Style::default().fg(theme.border);
    let base_style = Style::default().fg(theme.fg);
    let header_style = Style::default().fg(theme.secondary);
    let selected_row_style = Style::default().bg(theme.highlight).fg(theme.bg);

    // --- Main Block ---
    let main_block = Block::default()
        .title(" Create New Table ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.accent))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    // --- Layout ---
    let constraints = [
        Constraint::Length(1), // Profile line
        Constraint::Length(1), // Table Name line
        Constraint::Length(1), // Spacer
        Constraint::Length(1), // Columns Header
        Constraint::Min(3),    // Columns Table (at least 3 rows visible)
        Constraint::Length(1), // Spacer
        Constraint::Length(1), // Indexes Header
        Constraint::Min(2),    // Indexes Table
        Constraint::Length(1), // Spacer
        Constraint::Length(1), // Links Header
        Constraint::Min(3),    // Links Table
        Constraint::Length(1), // Spacer
        Constraint::Length(1), // Action Buttons
    ];
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .margin(1) // Add margin inside the main block
        .split(inner_area);

    // --- Helper: Get Border Style based on Focus ---
    let get_border_style = |focus: AddTableFocus| {
        if add_table_state.current_focus == focus {
            focused_style
        } else {
            unfocused_style
        }
    };

    // --- 1. Profile Line ---
    // TODO: Fetch actual selected profile if needed, using app_state.selected_profile or admin_state
    let profile_text = format!("Profile: {}", add_table_state.profile_name);
    f.render_widget(Paragraph::new(profile_text).style(base_style), chunks[0]);

    // --- 2. Table Name Line ---
    let table_name_block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(get_border_style(AddTableFocus::TableName));
    // Basic rendering for now, cursor needs event handling logic
    let table_name_text = format!("Table Name: [ {} ]", add_table_state.table_name);
    let table_name_paragraph = Paragraph::new(table_name_text)
        .style(base_style)
        .block(table_name_block);
    f.render_widget(table_name_paragraph, chunks[1]);

    // --- 4. Columns Header ---
    let columns_header = Paragraph::new(Line::from(vec![
        Span::styled(" Name         ", header_style),
        Span::raw("| "),
        Span::styled("Type        ", header_style),
        Span::raw("| "),
        Span::styled(" <- Add Column (Ctrl+A)", header_style.add_modifier(Modifier::ITALIC)),
    ]));
    f.render_widget(columns_header, chunks[3]);

    // --- 5. Columns Table ---
    let columns_block = Block::default()
        .borders(Borders::TOP | Borders::BOTTOM) // Only top/bottom for visual separation
        .border_style(get_border_style(AddTableFocus::Columns));
    let columns_table_area = columns_block.inner(chunks[4]);
    f.render_widget(columns_block, chunks[4]);

    let column_rows = add_table_state.columns.iter().map(|col| {
        Row::new(vec![
            Cell::from(col.name.as_str()),
            Cell::from(col.data_type.as_str()),
        ])
        .style(base_style)
    });
    let column_widths = [Constraint::Percentage(50), Constraint::Percentage(50)];
    let columns_table = Table::new(column_rows, column_widths)
        .highlight_style(selected_row_style)
        .highlight_symbol("* "); // Indicate selection
    f.render_stateful_widget(
        columns_table,
        columns_table_area,
        &mut add_table_state.column_table_state,
    );

    // --- 7. Indexes Header ---
    let indexes_header = Paragraph::new(Line::from(vec![
        Span::styled(" Column Name  ", header_style),
        Span::raw("| "),
        Span::styled(" <- Add Index (Ctrl+I), Remove (Ctrl+X)", header_style.add_modifier(Modifier::ITALIC)),
    ]));
    f.render_widget(indexes_header, chunks[6]);

    // --- 8. Indexes Table ---
    let indexes_block = Block::default()
        .borders(Borders::TOP | Borders::BOTTOM)
        .border_style(get_border_style(AddTableFocus::Indexes));
    let indexes_table_area = indexes_block.inner(chunks[7]);
    f.render_widget(indexes_block, chunks[7]);

    let index_rows = add_table_state.indexes.iter().map(|idx_col_name| {
        Row::new(vec![Cell::from(idx_col_name.as_str())]).style(base_style)
    });
    let index_widths = [Constraint::Percentage(100)];
    let indexes_table = Table::new(index_rows, index_widths)
        .highlight_style(selected_row_style)
        .highlight_symbol("* ");
    f.render_stateful_widget(
        indexes_table,
        indexes_table_area,
        &mut add_table_state.index_table_state,
    );

    // --- 10. Links Header ---
    let links_header = Paragraph::new(Line::from(vec![
        Span::styled(" Linked Table           ", header_style),
        Span::raw("| "),
        Span::styled("Required? ", header_style),
        Span::raw("| "),
        Span::styled(" <- Toggle Required (Space)", header_style.add_modifier(Modifier::ITALIC)),
    ]));
    f.render_widget(links_header, chunks[9]);

    // --- 11. Links Table ---
    let links_block = Block::default()
        .borders(Borders::TOP | Borders::BOTTOM)
        .border_style(get_border_style(AddTableFocus::Links));
    let links_table_area = links_block.inner(chunks[10]);
    f.render_widget(links_block, chunks[10]);

    let link_rows = add_table_state.links.iter().map(|link| {
        let required_text = if link.is_required { "[X] Yes" } else { "[ ] No " }; // Pad No for alignment
        Row::new(vec![
            Cell::from(link.linked_table_name.as_str()),
            Cell::from(required_text),
        ])
        .style(base_style)
    });
    let link_widths = [Constraint::Percentage(70), Constraint::Percentage(30)];
    let links_table = Table::new(link_rows, link_widths)
        .highlight_style(selected_row_style)
        .highlight_symbol("* ");
    f.render_stateful_widget(
        links_table,
        links_table_area,
        &mut add_table_state.link_table_state,
    );

    // --- 13. Action Buttons ---
    let button_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[12]);

    let save_button = Paragraph::new("[ Save Table ]")
        .alignment(Alignment::Center)
        .style(if add_table_state.current_focus == AddTableFocus::SaveButton {
            selected_row_style // Use selected style for focused button
        } else {
            base_style
        });
    let cancel_button = Paragraph::new("[ Cancel ]")
        .alignment(Alignment::Center)
        .style(if add_table_state.current_focus == AddTableFocus::CancelButton {
            selected_row_style
        } else {
            base_style
        });

    f.render_widget(save_button, button_layout[0]);
    f.render_widget(cancel_button, button_layout[1]);
}

