// src/pages/admin/admin/ui.rs

use crate::config::colors::themes::Theme;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::FocusTarget;
use crate::pages::admin::admin::state::AdminSection;
use crate::pages::admin::{AdminFocus, AdminState};
use crate::state::app::state::AppState;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph},
    Frame,
};

pub fn render_admin_panel_admin(
    f: &mut Frame,
    area: Rect,
    app_state: &AppState,
    admin_state: &mut AdminState,
    theme: &Theme,
    focus_query: &FocusQuery,
) {
    // Sync list selection based on FocusManager's current focus state
    admin_state.sync_from_focus_query(app_state, focus_query);

    let main_block = Block::default()
        .title(" Admin Panel ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let is_in_profiles_section = matches!(
        focus_query.current,
        Some(FocusTarget::SectionItem { section: 0, .. })
    );

    let is_in_tables_section = matches!(
        focus_query.current,
        Some(FocusTarget::SectionItem { section: 1, .. })
    );

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)].as_ref())
        .split(inner_area);
    let panes_area = main_chunks[0];
    let buttons_area = main_chunks[1];

    let pane_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(
            [
                Constraint::Percentage(25), // Profiles
                Constraint::Percentage(40), // Tables
                Constraint::Percentage(35), // Dependencies
            ]
            .as_ref(),
        )
        .split(panes_area);

    let profiles_pane = pane_chunks[0];
    let tables_pane = pane_chunks[1];
    let deps_pane = pane_chunks[2];

    // --- Profiles Pane (Left) ---
    let profile_pane_has_focus =
        focus_query.is_focused(&FocusTarget::Section(AdminSection::Profiles as usize));
    let profile_border_style = if profile_pane_has_focus {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.border)
    };
    let profiles_block = Block::default()
        .title(" Profiles ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(profile_border_style);
    let profiles_inner_area = profiles_block.inner(profiles_pane);
    f.render_widget(profiles_block, profiles_pane);
    // Determine if we're inside the profiles section and which item is focused
    let profiles_section_item = match &focus_query.current {
        Some(FocusTarget::SectionItem { section: 0, item }) => Some(*item),
        _ => None,
    };
    let profiles_is_nav_highlighted = profiles_section_item.is_some();

    let profile_list_items: Vec<ListItem> = app_state
        .profile_tree
        .profiles
        .iter()
        .enumerate()
        .map(|(idx, profile)| {
            let is_persistently_selected = admin_state.selected_profile_index == Some(idx);
            let is_nav_highlighted = profiles_section_item == Some(idx);

            // Unified logic: cursor-highlighted takes REVERSED, selected takes [*]
            let prefix = if is_persistently_selected {
                "[*] "
            } else {
                "[ ] "
            };

            let item_style = if is_nav_highlighted && is_persistently_selected {
                // Both cursor AND selected: REVERSED with accent text
                Style::default()
                    .bg(theme.highlight)
                    .fg(theme.accent)
                    .add_modifier(ratatui::style::Modifier::REVERSED)
            } else if is_nav_highlighted {
                // Only cursor-highlighted: REVERSED with normal bg/fg
                Style::default()
                    .bg(theme.highlight)
                    .fg(theme.bg)
            } else if is_persistently_selected {
                // Only selected (not cursor): accent color, no cursor
                Style::default().fg(theme.accent)
            } else {
                // Normal: no effects
                Style::default().fg(theme.fg)
            };

            ListItem::new(Line::from(vec![
                Span::styled(prefix, item_style),
                Span::styled(&profile.name, item_style),
            ]))
        })
        .collect();
    let profile_list = List::new(profile_list_items)
        .highlight_style(if profiles_is_nav_highlighted {
            // Only apply REVERSED to the cursor-highlighted item
            Style::default().add_modifier(ratatui::style::Modifier::REVERSED)
        } else {
            Style::default()
        })
        .highlight_symbol("");
    f.render_stateful_widget(
        profile_list,
        profiles_inner_area,
        &mut admin_state.profile_list_state,
    );

    // --- Tables Pane (Middle) ---
    let table_pane_has_focus =
        focus_query.is_focused(&FocusTarget::Section(AdminSection::Tables as usize));
    let table_border_style = if table_pane_has_focus {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.border)
    };

    // Determine if we're inside the tables section and which item is focused
    let tables_section_item = match &focus_query.current {
        Some(FocusTarget::SectionItem { section: 1, item }) => Some(*item),
        _ => None,
    };
    let tables_is_nav_highlighted = tables_section_item.is_some();

    // Only use selected_profile_index, not the cursor position when navigating
    let selected_profile_idx = admin_state.selected_profile_index;
    let tables_pane_title_profile_name = selected_profile_idx
        .and_then(|idx| app_state.profile_tree.profiles.get(idx))
        .map_or("All Profiles".to_string(), |p| p.name.clone());
    let tables_block = Block::default()
        .title(format!(
            " Tables (Profile: {}) ",
            tables_pane_title_profile_name
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(table_border_style);
    let tables_inner_area = tables_block.inner(tables_pane);
    f.render_widget(tables_block, tables_pane);



    // Build table list items - only show table names, no prefixes
    #[derive(Clone)]
    struct TableDisplayItem {
        profile_idx: usize,
        table_idx: usize,
        display_name: String,
    }

    let table_items: Vec<TableDisplayItem> = if let Some(profile_idx) = selected_profile_idx {
        // Show only tables for the selected profile
        if let Some(profile) = app_state.profile_tree.profiles.get(profile_idx) {
            profile
                .tables
                .iter()
                .enumerate()
                .map(|(idx, table)| TableDisplayItem {
                    profile_idx,
                    table_idx: idx,
                    display_name: table.name.clone(),
                })
                .collect()
        } else {
            vec![]
        }
    } else {
        // Show all tables from all profiles - just table names
        let mut items = vec![];
        for (p_idx, profile) in app_state.profile_tree.profiles.iter().enumerate() {
            for (t_idx, table) in profile.tables.iter().enumerate() {
                items.push(TableDisplayItem {
                    profile_idx: p_idx,
                    table_idx: t_idx,
                    display_name: table.name.clone(),
                });
            }
        }
        items
    };

    let table_list_items_for_display: Vec<ListItem> = table_items
        .iter()
        .map(|item| {
            // Only consider persistently selected if profile is actually selected
            // When no profile selected, table selection is invalid
            let is_table_persistently_selected =
                selected_profile_idx.is_some()
                    && admin_state.selected_table_index == Some(item.table_idx)
                    && selected_profile_idx == admin_state.selected_profile_index;
            let is_table_nav_highlighted = tables_section_item == Some(item.table_idx);

            // Unified logic: cursor-highlighted takes REVERSED, selected takes [*]
            let prefix = if is_table_persistently_selected {
                "[*] "
            } else {
                "[ ] "
            };

            let item_style = if is_table_nav_highlighted && is_table_persistently_selected {
                // Both cursor AND selected: REVERSED with accent text
                Style::default()
                    .bg(theme.highlight)
                    .fg(theme.accent)
                    .add_modifier(ratatui::style::Modifier::REVERSED)
            } else if is_table_nav_highlighted {
                // Only cursor-highlighted: REVERSED with normal bg/fg
                Style::default()
                    .bg(theme.highlight)
                    .fg(theme.bg)
            } else if is_table_persistently_selected {
                // Only selected (not cursor): accent color, no cursor
                Style::default().fg(theme.accent)
            } else {
                // Normal: no effects
                Style::default().fg(theme.fg)
            };

            ListItem::new(Line::from(vec![
                Span::styled(prefix, item_style),
                Span::styled(&item.display_name, item_style),
            ]))
        })
        .collect();
    let table_list = List::new(table_list_items_for_display)
        .highlight_style(if tables_is_nav_highlighted {
            // Only apply REVERSED to the cursor-highlighted item
            Style::default().add_modifier(ratatui::style::Modifier::REVERSED)
        } else {
            Style::default()
        })
        .highlight_symbol("");

    f.render_stateful_widget(
        table_list,
        tables_inner_area,
        &mut admin_state.table_list_state,
    );

    // --- Dependencies Pane (Right) ---
    let mut deps_pane_title_table_name = "N/A".to_string();
    let dependencies_to_display: Vec<String>;

    let mut calc_deps = || -> Vec<String> {
        if admin_state.current_focus == AdminFocus::InsideTablesList {
            // If navigating tables, show dependencies for the '>' highlighted table.
            let table_nav_idx = admin_state.table_list_state.selected();

            if table_nav_idx.is_none() {
                return Vec::new();
            } else if let Some(p_idx) = selected_profile_idx {
                // Profile is selected - use table_idx directly
                if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                    if let Some(table) = profile.tables.get(table_nav_idx.unwrap()) {
                        deps_pane_title_table_name = table.name.clone();
                        return table.depends_on.clone();
                    }
                }
                return Vec::new();
            } else {
                // No profile selected - find table in flattened list
                let mut flat_idx = table_nav_idx.unwrap();
                for profile in app_state.profile_tree.profiles.iter() {
                    if flat_idx < profile.tables.len() {
                        if let Some(table) = profile.tables.get(flat_idx) {
                            deps_pane_title_table_name = table.name.clone();
                            return table.depends_on.clone();
                        }
                        return Vec::new();
                    }
                    flat_idx -= profile.tables.len();
                }
                return Vec::new();
            }
        } else {
            // Show dependencies for the '[*]' persistently selected table & profile.
            if let Some(p_idx) = admin_state.selected_profile_index {
                if let Some(t_idx) = admin_state.selected_table_index {
                    if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                        if let Some(table) = profile.tables.get(t_idx) {
                            deps_pane_title_table_name = table.name.clone();
                            return table.depends_on.clone();
                        }
                    }
                }
            }
            return Vec::new();
        }
    };
    let dependencies_to_display = calc_deps();

    let deps_block = Block::default()
        .title(format!(
            " Dependencies (Table: {}) ",
            deps_pane_title_table_name
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border));
    let deps_inner_area = deps_block.inner(deps_pane);
    f.render_widget(deps_block, deps_pane);

    let mut deps_content = Text::default();
    deps_content.lines.push(Line::from(Span::styled(
        "Depends On:",
        Style::default().fg(theme.accent),
    )));

    if !dependencies_to_display.is_empty() {
        for dep in dependencies_to_display {
            deps_content
                .lines
                .push(Line::from(Span::styled(format!("- {}", dep), theme.fg)));
        }
    } else {
        deps_content
            .lines
            .push(Line::from(Span::styled("  None", theme.secondary)));
    }
    let deps_paragraph = Paragraph::new(deps_content);
    f.render_widget(deps_paragraph, deps_inner_area);

    // --- Buttons Row ---
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(
            [
                Constraint::Percentage(25),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
            ]
            .as_ref(),
        )
        .split(buttons_area);
    let btn_base_style = Style::default().fg(theme.secondary);
    let is_on_button = matches!(
        admin_state.current_focus,
        AdminFocus::Button1 | AdminFocus::Button2 | AdminFocus::Button3 | AdminFocus::Button4
    );
    let get_btn_style = |btn_focus: AdminFocus, btn_index: usize| {
        if is_on_button && focus_query.is_focused(&FocusTarget::Button(btn_index)) {
            btn_base_style.add_modifier(ratatui::style::Modifier::REVERSED)
        } else {
            btn_base_style
        }
    };
    let btn1 = Paragraph::new("Add Profile")
        .style(get_btn_style(AdminFocus::Button1, 0))
        .alignment(Alignment::Center);
    let btn2 = Paragraph::new("Add Logic")
        .style(get_btn_style(AdminFocus::Button2, 1))
        .alignment(Alignment::Center);
    let btn3 = Paragraph::new("Add Table")
        .style(get_btn_style(AdminFocus::Button3, 2))
        .alignment(Alignment::Center);
    let btn4 = Paragraph::new("Cancel")
        .style(get_btn_style(AdminFocus::Button4, 3))
        .alignment(Alignment::Center);
    f.render_widget(btn1, button_chunks[0]);
    f.render_widget(btn2, button_chunks[1]);
    f.render_widget(btn3, button_chunks[2]);
    f.render_widget(btn4, button_chunks[3]);
}
