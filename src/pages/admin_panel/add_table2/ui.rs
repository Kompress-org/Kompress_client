// src/pages/admin_panel/add_table2/ui.rs
use crate::config::colors::themes::Theme;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::FocusTarget;
use crate::pages::admin_panel::add_table2::state::AddTable2State;
use crate::state::app::state::AppState;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};

pub fn render_add_table2(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    app_state: &AppState,
    state: &mut AddTable2State,
    focus_query: &FocusQuery,
) {
    let main_block = Block::default()
        .title(" Add New Table ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let top_info_area;
    let columns_area;
    let canvas_area;
    let add_button_area;
    let indexes_area;
    let links_area;
    let bottom_buttons_area;

    // Wide Layout
    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(inner_area);

    top_info_area = main_chunks[0];
    let middle_area = main_chunks[1];
    bottom_buttons_area = main_chunks[2];

    let middle_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(middle_area);

    columns_area = middle_chunks[0];
    let right_pane_area = middle_chunks[1];

    let right_pane_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(3),
            Constraint::Min(5),
        ])
        .split(right_pane_area);

    canvas_area = right_pane_chunks[0];
    add_button_area = right_pane_chunks[1];
    let indexes_links_area = right_pane_chunks[2];

    let indexes_links_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(indexes_links_area);
    indexes_area = indexes_links_chunks[0];
    links_area = indexes_links_chunks[1];

    // Top Info
    let profile_text = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", state.profile_name),
            theme.fg,
        )),
        Line::from(Span::styled(
            format!("Table name: {}", state.table_name),
            theme.fg,
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(profile_text, top_info_area);

    // Columns Table (button 0)
    let columns_focused = focus_query.is_focused(&FocusTarget::Button(0));
    let columns_border_style = if columns_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let columns_block = Block::default()
        .title(Span::styled(" Columns ", theme.fg))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(columns_border_style);
    f.render_widget(columns_block, columns_area);

    // Canvas Area (button 1)
    let canvas_focused = focus_query.is_focused(&FocusTarget::Button(1));
    let canvas_border_style = if canvas_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let canvas_block = Block::default()
        .title(Span::styled(" Column Definition ", theme.fg))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(canvas_border_style);
    f.render_widget(canvas_block, canvas_area);

    // Add Column Button (button 2)
    let add_column_focused = focus_query.is_focused(&FocusTarget::Button(2));
    let add_button_style = if add_column_focused {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.secondary)
    };
    let add_button_border_style = if add_column_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let add_button = Paragraph::new(" Add Column ")
        .style(add_button_style)
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(add_button_border_style),
        );
    f.render_widget(add_button, add_button_area);

    // Indexes Table (button 3)
    let indexes_focused = focus_query.is_focused(&FocusTarget::Button(3));
    let indexes_border_style = if indexes_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let indexes_block = Block::default()
        .title(Span::styled(" Indexes ", theme.fg))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(indexes_border_style);
    f.render_widget(indexes_block, indexes_area);

    // Links Table (button 4)
    let links_focused = focus_query.is_focused(&FocusTarget::Button(4));
    let links_border_style = if links_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let links_block = Block::default()
        .title(Span::styled(" Links ", theme.fg))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(links_border_style);
    f.render_widget(links_block, links_area);

    // Bottom Buttons: Save (5) | Delete Selected (6) | Cancel (7)
    let bottom_button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(bottom_buttons_area);

    let save_focused = focus_query.is_focused(&FocusTarget::Button(5));
    let save_button = Paragraph::new(" Save table ")
        .style(if save_focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.secondary)
        })
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(if save_focused {
                    Style::default().fg(theme.highlight)
                } else {
                    Style::default().fg(theme.secondary)
                }),
        );
    f.render_widget(save_button, bottom_button_chunks[0]);

    let delete_focused = focus_query.is_focused(&FocusTarget::Button(6));
    let delete_button = Paragraph::new(" Delete Selected ")
        .style(if delete_focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.secondary)
        })
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(if delete_focused {
                    Style::default().fg(theme.highlight)
                } else {
                    Style::default().fg(theme.secondary)
                }),
        );
    f.render_widget(delete_button, bottom_button_chunks[1]);

    let cancel_focused = focus_query.is_focused(&FocusTarget::Button(7));
    let cancel_button = Paragraph::new(" Cancel ")
        .style(if cancel_focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.secondary)
        })
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(if cancel_focused {
                    Style::default().fg(theme.highlight)
                } else {
                    Style::default().fg(theme.secondary)
                }),
        );
    f.render_widget(cancel_button, bottom_button_chunks[2]);
}
