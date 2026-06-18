// src/pages/admin/admin/ui.rs

use crate::config::colors::themes::Theme;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::FocusTarget;
use crate::pages::admin::admin::state::AdminSection;
use crate::pages::admin::{AdminFocus, AdminState};
use crate::state::app::state::AppState;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph},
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

    // Always use two rows of buttons.
    let button_area_height = 2;

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(button_area_height)].as_ref())
        .split(inner_area);
    let panes_area = main_chunks[0];
    let buttons_area = main_chunks[1];

    let pane_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(
            [
                Constraint::Percentage(25), // Profiles
                Constraint::Percentage(40), // Tables
                Constraint::Percentage(35), // Columns
            ]
            .as_ref(),
        )
        .split(panes_area);

    let profiles_pane = pane_chunks[0];
    let tables_pane = pane_chunks[1];
    let columns_pane = pane_chunks[2];

    // --- Profiles Pane (Left) ---
    let profile_pane_has_focus =
        admin_section_has_focus(focus_query, AdminSection::Profiles as usize);
    let profile_pane_is_selected =
        admin_section_is_selected(focus_query, AdminSection::Profiles as usize);
    let profile_border_style = pane_style(theme, profile_pane_has_focus, profile_pane_is_selected);
    let profile_title_style = if profile_pane_is_selected {
        Style::default().fg(theme.accent)
    } else if profile_pane_has_focus {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.border)
    };
    let profiles_block = Block::default()
        .title(" Profiles ")
        .title_style(profile_title_style)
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
    let profile_list_items: Vec<ListItem> = app_state
        .profile_tree
        .profiles
        .iter()
        .enumerate()
        .map(|(idx, profile)| {
            let is_persistently_selected = admin_state.selected_profile_index == Some(idx);
            let is_nav_highlighted = profiles_section_item == Some(idx);

            let prefix = if is_persistently_selected {
                "[*] "
            } else {
                "[ ] "
            };

            let item_style = if is_nav_highlighted {
                Style::default().bg(theme.highlight).fg(theme.bg)
            } else {
                Style::default().fg(theme.fg)
            };

            ListItem::new(Line::from(vec![
                Span::styled(prefix, item_style),
                Span::styled(&profile.name, item_style),
            ]))
        })
        .collect();
    let profile_list = List::new(profile_list_items)
        .highlight_style(Style::default())
        .highlight_symbol("");
    f.render_stateful_widget(
        profile_list,
        profiles_inner_area,
        &mut admin_state.profile_list_state,
    );

    // --- Tables Pane (Middle) ---
    let table_pane_has_focus = admin_section_has_focus(focus_query, AdminSection::Tables as usize);
    let table_pane_is_selected =
        admin_section_is_selected(focus_query, AdminSection::Tables as usize);
    let table_border_style = pane_style(theme, table_pane_has_focus, table_pane_is_selected);
    let table_title_style = if table_pane_is_selected {
        Style::default().fg(theme.accent)
    } else if table_pane_has_focus {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.border)
    };

    // Determine if we're inside the tables section and which item is focused
    let tables_section_item = match &focus_query.current {
        Some(FocusTarget::SectionItem { section: 1, item }) => Some(*item),
        _ => None,
    };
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
        .title_style(table_title_style)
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
        .enumerate()
        .map(|(flat_idx, item)| {
            // Table selection must match BOTH profile_idx and table_idx
            // since table_idx values repeat across different profiles
            let is_table_persistently_selected = admin_state.selected_profile_index
                == Some(item.profile_idx)
                && (admin_state.selected_table_indices.contains(&item.table_idx)
                    || (admin_state.selected_table_indices.is_empty()
                        && admin_state.selected_table_index == Some(item.table_idx)));
            let is_table_nav_highlighted = tables_section_item == Some(flat_idx);

            let prefix = if is_table_persistently_selected {
                "[*] "
            } else {
                "[ ] "
            };

            let item_style = if is_table_nav_highlighted {
                Style::default().bg(theme.highlight).fg(theme.bg)
            } else {
                Style::default().fg(theme.fg)
            };

            ListItem::new(Line::from(vec![
                Span::styled(prefix, item_style),
                Span::styled(&item.display_name, item_style),
            ]))
        })
        .collect();
    let table_list = List::new(table_list_items_for_display)
        .highlight_style(Style::default())
        .highlight_symbol("");

    f.render_stateful_widget(
        table_list,
        tables_inner_area,
        &mut admin_state.table_list_state,
    );

    // --- Columns Pane (Right) ---
    let columns_pane_has_focus =
        admin_section_has_focus(focus_query, AdminSection::Columns as usize);
    let columns_pane_is_selected =
        admin_section_is_selected(focus_query, AdminSection::Columns as usize);
    let columns_border_style = pane_style(theme, columns_pane_has_focus, columns_pane_is_selected);
    let columns_title_style = if columns_pane_is_selected {
        Style::default().fg(theme.accent)
    } else if columns_pane_has_focus {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.border)
    };
    let columns_section_item = match &focus_query.current {
        Some(FocusTarget::SectionItem { section: 2, item }) => Some(*item),
        _ => None,
    };
    let columns_table_name = admin_state
        .selected_table_index
        .and_then(|idx| admin_state.current_tables.get(idx))
        .map(|table| table.name.clone())
        .unwrap_or_else(|| "N/A".to_string());

    let columns_block = Block::default()
        .title(format!(" Columns (Table: {}) ", columns_table_name))
        .title_style(columns_title_style)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(columns_border_style);
    let columns_inner_area = columns_block.inner(columns_pane);
    f.render_widget(columns_block, columns_pane);

    let columns_list_items: Vec<ListItem> = if admin_state.selected_table_index.is_none() {
        vec![ListItem::new(Line::from(Span::styled(
            "Select a table first.",
            Style::default().fg(theme.secondary),
        )))]
    } else if admin_state.current_columns.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No available user columns.",
            Style::default().fg(theme.secondary),
        )))]
    } else {
        admin_state
            .current_columns
            .iter()
            .enumerate()
            .map(|(idx, column_name)| {
                let is_persistently_selected = admin_state.selected_column_index == Some(idx);
                let is_nav_highlighted = columns_section_item == Some(idx);

                let prefix = if is_persistently_selected {
                    "[*] "
                } else {
                    "[ ] "
                };

                let item_style = if is_nav_highlighted {
                    Style::default().bg(theme.highlight).fg(theme.bg)
                } else {
                    Style::default().fg(theme.fg)
                };

                ListItem::new(Line::from(vec![
                    Span::styled(prefix, item_style),
                    Span::styled(column_name, item_style),
                ]))
            })
            .collect()
    };
    let columns_list = List::new(columns_list_items)
        .highlight_style(Style::default())
        .highlight_symbol("");
    f.render_stateful_widget(
        columns_list,
        columns_inner_area,
        &mut admin_state.column_list_state,
    );

    // --- Buttons ---
    let btn_base_style = Style::default().fg(theme.secondary);
    let is_on_button = matches!(
        admin_state.current_focus,
        AdminFocus::Button1
            | AdminFocus::Button2
            | AdminFocus::Button3
            | AdminFocus::Button4
            | AdminFocus::Button5
            | AdminFocus::Button6
            | AdminFocus::Button7
    );
    let get_btn_style = |btn_index: usize| {
        if is_on_button && focus_query.is_focused(&FocusTarget::Button(btn_index)) {
            btn_base_style.add_modifier(Modifier::REVERSED)
        } else {
            btn_base_style
        }
    };

    // Two rows: the "Add" actions on top, the data/exit actions below.
    let button_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)].as_ref())
        .split(buttons_area);

    let render_row = |f: &mut Frame, area: Rect, buttons: &[(usize, &str)]| {
        let percentage = (100 / buttons.len()) as u16;
        let constraints = buttons
            .iter()
            .map(|_| Constraint::Percentage(percentage))
            .collect::<Vec<_>>();
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(constraints)
            .split(area);
        let slot_width = (area.width / buttons.len() as u16) as usize;
        for (slot, (btn_index, label)) in buttons.iter().enumerate() {
            let paragraph = Paragraph::new(Line::from(Span::styled(
                padded_button_label(label, slot_width),
                get_btn_style(*btn_index),
            )))
            .alignment(Alignment::Center);
            f.render_widget(paragraph, chunks[slot]);
        }
    };

    // Row 1: Add Logic, Add Validation, Add Rules, Add Table
    render_row(
        f,
        button_rows[0],
        &[
            (0, "Add Logic"),
            (1, "Add Validation"),
            (2, "Add Rules"),
            (3, "Add Table"),
        ],
    );
    // Row 2: Import, Export, Cancel
    render_row(
        f,
        button_rows[1],
        &[(4, "Import"), (5, "Export"), (6, "Cancel")],
    );
}

// something for making admin buttons have a proper padding/size
fn padded_button_label(label: &str, available_width: usize) -> String {
    let min_padded = label.len() + 2; // at least 1 space each side

    // Narrow view + long word: no padding to save space
    if available_width < min_padded && label.len() >= 15 {
        return label.to_string();
    }

    // Ensure at least 1 space padding each side (within available width),
    // but allow buttons to grow up to 14 chars if space permits.
    let desired = min_padded.max(14);
    let target = desired.min(available_width);
    let padding = target.saturating_sub(label.len());
    let left = padding / 2;
    let right = padding - left;

    format!("{}{}{}", " ".repeat(left), label, " ".repeat(right))
}

fn admin_section_has_focus(focus_query: &FocusQuery, section_id: usize) -> bool {
    focus_query.is_focused(&FocusTarget::Section(section_id))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem { section, .. }) if section == section_id
        )
}

fn admin_section_is_selected(focus_query: &FocusQuery, section_id: usize) -> bool {
    matches!(
        focus_query.current,
        Some(FocusTarget::SectionItem { section, .. }) if section == section_id
    )
}

fn pane_style(theme: &Theme, focused: bool, selected: bool) -> Style {
    if selected {
        Style::default().fg(theme.accent)
    } else if focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.border)
    }
}
