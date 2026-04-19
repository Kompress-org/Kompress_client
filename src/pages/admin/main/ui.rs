// src/pages/admin/main/ui.rs

use crate::config::colors::themes::Theme;
use crate::pages::admin::main::NonAdminState;
use crate::state::app::state::AppState;
use common::proto::komp_ac::table_definition::ProfileTreeResponse;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span, Text},
    widgets::{Block, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn render_non_admin_panel(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut NonAdminState,
    focus_query: &crate::focus_manager::FocusQuery,
) {
    let content_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(area);

    // Sync list selection based on FocusManager's current focus state
    sync_from_focus_query(state, focus_query);

    let profiles_section_focused = focus_query.is_focused(&crate::focus_manager::FocusTarget::Section(0));

    let items: Vec<ListItem> = state
        .profiles
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let is_selected = Some(idx) == state.profile_list_state.selected();
            let prefix = if is_selected {
                "> "
            } else {
                "  "
            };
            ListItem::new(Line::from(vec![
                Span::styled(prefix, Style::default().fg(theme.fg)),
                Span::styled(p, Style::default().fg(theme.fg)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .title("Profiles")
                .title_style(if profiles_section_focused {
                    Style::default().fg(theme.highlight)
                } else {
                    Style::default().fg(theme.fg)
                }),
        )
        .highlight_style(Style::default().bg(theme.highlight).fg(theme.bg));

    f.render_stateful_widget(list, content_chunks[0], &mut state.profile_list_state);

    // Show profile details based on current selection
    let details_text = if let Some(idx) = state.get_selected_index() {
        if idx < state.profiles.len() {
            let profile_name = &state.profiles[idx];
            Text::from(vec![
                Line::from(vec![
                    Span::styled("Profile: ", Style::default().fg(theme.accent)),
                    Span::styled(profile_name, Style::default().fg(theme.highlight)),
                ]),
                Line::from(""),
                Line::from(Span::styled("Tables: (select a profile)", Style::default().fg(theme.secondary))),
            ])
        } else {
            Text::from("Select a profile")
        }
    } else {
        Text::from("Select a profile")
    };

    let details_widget = Paragraph::new(details_text)
        .block(Block::default().title("Details"))
        .wrap(Wrap { trim: true });
    f.render_widget(details_widget, content_chunks[1]);
}

/// Sync list selection based on FocusManager's current focus state.
fn sync_from_focus_query(
    state: &mut NonAdminState,
    focus_query: &crate::focus_manager::FocusQuery,
) {
    use crate::focus_manager::FocusTarget;

    match &focus_query.current {
        Some(FocusTarget::SectionItem { section: 0, item }) => {
            // Inside Profiles section
            if *item < state.profiles.len() {
                state.profile_list_state.select(Some(*item));
            } else {
                state.profile_list_state.select(None);
            }
        }
        Some(FocusTarget::Section(0)) => {
            // FocusManager is on Profiles section (pane focused, not inside list)
            // Don't change list selection - pane focus doesn't select an item
        }
        Some(FocusTarget::Button(0)) => {
            // Return button focused
        }
        _ => {
            // Not inside a section - list selection stays as is
        }
    }
}
