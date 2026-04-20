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
    app_state: &AppState,
    state: &mut NonAdminState,
    focus_query: &crate::focus_manager::FocusQuery,
) {
    let content_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(area);

    // Sync list selection based on FocusManager's current focus state
    sync_from_focus_query(state, focus_query);

    let profiles_section_focused = matches!(
        focus_query.current,
        Some(crate::focus_manager::FocusTarget::Section(0))
            | Some(crate::focus_manager::FocusTarget::SectionItem { section: 0, .. })
    );
    let profiles_section_item = match &focus_query.current {
        Some(crate::focus_manager::FocusTarget::SectionItem { section: 0, item }) => Some(*item),
        _ => None,
    };

    let items: Vec<ListItem> = state
        .profiles
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let is_persistently_selected = state.selected_profile_index == Some(idx);
            let is_nav_highlighted = profiles_section_item == Some(idx);

            let (prefix, item_style) = if is_nav_highlighted && is_persistently_selected {
                (
                    "[*] ",
                    Style::default()
                        .bg(theme.highlight)
                        .fg(theme.accent)
                        .add_modifier(ratatui::style::Modifier::REVERSED),
                )
            } else if is_nav_highlighted {
                ("> ", Style::default().bg(theme.highlight).fg(theme.bg))
            } else if is_persistently_selected {
                ("[*] ", Style::default().fg(theme.accent))
            } else {
                ("[ ] ", Style::default().fg(theme.fg))
            };

            ListItem::new(Line::from(vec![
                Span::styled(prefix, item_style),
                Span::styled(p, item_style),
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
        .highlight_style(Style::default())
        .highlight_symbol("");

    f.render_stateful_widget(list, content_chunks[0], &mut state.profile_list_state);

    // Show profile details based on current selection
    let details_index = state.get_selected_index().or(state.selected_profile_index);
    let details_text = if let Some(idx) = details_index {
        if idx < state.profiles.len() {
            let profile_name = &state.profiles[idx];
            build_profile_details_text(theme, &app_state.profile_tree, profile_name)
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

fn build_profile_details_text(
    theme: &Theme,
    profile_tree: &ProfileTreeResponse,
    profile_name: &str,
) -> Text<'static> {
    let Some(profile) = profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
    else {
        return Text::from(vec![
            Line::from(vec![
                Span::styled("Profile: ", Style::default().fg(theme.accent)),
                Span::styled(
                    profile_name.to_string(),
                    Style::default().fg(theme.highlight),
                ),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                "No profile structure available.",
                Style::default().fg(theme.secondary),
            )),
        ]);
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Profile: ", Style::default().fg(theme.accent)),
            Span::styled(profile.name.clone(), Style::default().fg(theme.highlight)),
        ]),
        Line::from(""),
        Line::from(Span::styled("Tables", Style::default().fg(theme.accent))),
    ];

    if profile.tables.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No tables available.",
            Style::default().fg(theme.secondary),
        )));
    } else {
        for table in &profile.tables {
            lines.push(Line::from(vec![
                Span::styled("  > ", Style::default().fg(theme.highlight)),
                Span::styled(table.name.clone(), Style::default().fg(theme.fg)),
            ]));

            if table.depends_on.is_empty() {
                lines.push(Line::from(Span::styled(
                    "     depends on: none",
                    Style::default().fg(theme.secondary),
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    format!("     depends on: {}", table.depends_on.join(", ")),
                    Style::default().fg(theme.secondary),
                )));
            }
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Press Enter to select or deselect this profile.",
        Style::default().fg(theme.secondary),
    )));

    Text::from(lines)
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
