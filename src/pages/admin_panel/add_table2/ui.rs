// src/pages/admin_panel/add_table2/ui.rs
use crate::config::colors::themes::Theme;
use crate::focus_manager::FocusQuery;
use crate::pages::admin_panel::add_table2::state::{AddTable2Focus, AddTable2State};
use crate::state::app::state::AppState;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};

pub fn render_add_table2(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddTable2State,
    _focus_query: &FocusQuery,
) {
    let main_block = Block::default()
        .title(" Add New Table 2 ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(inner_area);

    let panes_area = main_chunks[0];
    let buttons_area = main_chunks[1];

    let panes_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(panes_area);

    let profiles_pane_area = panes_chunks[0];
    let tables_pane_area = panes_chunks[1];

    let profiles_focused = state.current_focus == AddTable2Focus::ProfilesPane;
    let tables_focused = state.current_focus == AddTable2Focus::TablesPane;

    let get_pane_border_style = |focused: bool| {
        if focused {
            Style::default().fg(theme.highlight)
        } else {
            Style::default().fg(theme.secondary)
        }
    };

    let profiles_block = Block::default()
        .title(" Profiles ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(get_pane_border_style(profiles_focused));
    f.render_widget(profiles_block, profiles_pane_area);

    let tables_block = Block::default()
        .title(" Tables ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(get_pane_border_style(tables_focused));
    f.render_widget(tables_block, tables_pane_area);

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(buttons_area);

    let submit_focused = state.current_focus == AddTable2Focus::SubmitButton;
    let cancel_focused = state.current_focus == AddTable2Focus::CancelButton;

    let submit_button = Paragraph::new(" Submit ")
        .style(
            if submit_focused {
                Style::default()
                    .fg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.secondary)
            },
        )
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(get_pane_border_style(submit_focused)),
        );
    f.render_widget(submit_button, button_chunks[0]);

    let cancel_button = Paragraph::new(" Cancel ")
        .style(
            if cancel_focused {
                Style::default()
                    .fg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.secondary)
            },
        )
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(get_pane_border_style(cancel_focused)),
        );
    f.render_widget(cancel_button, button_chunks[1]);
}