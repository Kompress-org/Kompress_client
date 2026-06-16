// src/bottom_panel/find_file_palette.rs

use crate::config::colors::themes::Theme;
use crate::modes::general::command_navigation::NavigationState;
use crate::modes::general::command_navigation::TableDependencyGraph;
use crate::state::app::state::AppState;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    widgets::{Block, List, ListItem, Paragraph},
};
use tracing::debug;
use tui_pages::canvas::TextInput;
use unicode_width::UnicodeWidthStr;

const PALETTE_MAX_VISIBLE_OPTIONS: usize = 15;
const PADDING_CHAR: &str = " ";

pub fn activate_find_file(state: &AppState, navigation_state: &mut NavigationState) {
    if let Some(selected_profile) = state.selected_profile.as_ref() {
        if let Some(profile) = state
            .profile_tree
            .profiles
            .iter()
            .find(|profile| &profile.name == selected_profile)
        {
            let mut scoped_tree = state.profile_tree.clone();
            scoped_tree.profiles = vec![profile.clone()];

            let graph = TableDependencyGraph::from_profile_tree(&scoped_tree);
            debug!(
                "FindFilePalette: activating table tree for profile '{}'",
                selected_profile
            );
            navigation_state.activate_table_tree(graph);
            return;
        }
    }

    let all_table_paths: Vec<String> = state
        .profile_tree
        .profiles
        .iter()
        .flat_map(|profile| {
            profile
                .tables
                .iter()
                .map(move |table| format!("{}/{}", profile.name, table.name))
        })
        .collect();

    debug!(
        "FindFilePalette: activating with {} paths",
        all_table_paths.len()
    );
    navigation_state.activate_find_file(all_table_paths);
}

pub fn render_find_file_palette(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    navigation_state: &mut NavigationState,
    message: &str,
) {
    let num_total_filtered = navigation_state.filtered_options.len();
    let current_selected_list_idx = navigation_state.selected_index;

    let mut display_start_offset = 0;
    if num_total_filtered > PALETTE_MAX_VISIBLE_OPTIONS {
        if let Some(sel_idx) = current_selected_list_idx {
            if sel_idx >= display_start_offset + PALETTE_MAX_VISIBLE_OPTIONS {
                display_start_offset = sel_idx - PALETTE_MAX_VISIBLE_OPTIONS + 1;
            } else if sel_idx < display_start_offset {
                display_start_offset = sel_idx;
            }
            display_start_offset = display_start_offset
                .min(num_total_filtered.saturating_sub(PALETTE_MAX_VISIBLE_OPTIONS));
        }
    }

    let display_end_offset =
        (display_start_offset + PALETTE_MAX_VISIBLE_OPTIONS).min(num_total_filtered);

    let visible_options_slice: Vec<String> = if num_total_filtered > 0 {
        navigation_state.filtered_options[display_start_offset..display_end_offset]
            .iter()
            .map(|(_, opt_str)| opt_str.clone())
            .collect()
    } else {
        Vec::new()
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(area);

    let list_area_height = chunks[1].height.min(PALETTE_MAX_VISIBLE_OPTIONS as u16);
    let final_list_area = Rect::new(chunks[1].x, chunks[1].y, chunks[1].width, list_area_height);
    let input_area = chunks[0];

    let prompt_prefix = match navigation_state.navigation_type {
        crate::modes::general::command_navigation::NavigationType::FindFile => "Find File: ",
        crate::modes::general::command_navigation::NavigationType::TableTree => "Table Path: ",
    };
    let path_prefix = navigation_state.path_prefix();
    let message_text = if message.is_empty() {
        String::new()
    } else {
        format!(" | {message}")
    };

    let prompt_width = UnicodeWidthStr::width(prompt_prefix) as u16;
    let path_width = UnicodeWidthStr::width(path_prefix.as_str()) as u16;
    let message_width = UnicodeWidthStr::width(message_text.as_str()) as u16;
    let reserved_tail = message_width;
    let consumed_head = prompt_width.saturating_add(path_width);
    let input_width = input_area
        .width
        .saturating_sub(consumed_head.saturating_add(reserved_tail))
        .max(1);

    let input_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(prompt_width),
            Constraint::Length(path_width),
            Constraint::Length(input_width),
            Constraint::Length(message_width),
        ])
        .split(input_area);

    f.render_widget(
        Paragraph::new(prompt_prefix).style(Style::default().fg(theme.accent).bg(theme.bg)),
        input_chunks[0],
    );

    if path_width > 0 {
        f.render_widget(
            Paragraph::new(path_prefix.clone())
                .style(Style::default().fg(theme.accent).bg(theme.bg)),
            input_chunks[1],
        );
    }

    let input_widget = TextInput::default()
        .block(Block::default())
        .suggestion_style(Style::default().fg(theme.secondary).bg(theme.bg))
        .style(Style::default().fg(theme.accent).bg(theme.bg));
    f.render_stateful_widget(input_widget, input_chunks[2], navigation_state.input_mut());
    let (cx, cy) = navigation_state.input().cursor(input_chunks[2], None);
    f.set_cursor_position((cx, cy));

    if message_width > 0 {
        f.render_widget(
            Paragraph::new(message_text).style(Style::default().fg(theme.secondary).bg(theme.bg)),
            input_chunks[3],
        );
    }

    let mut display_list_items: Vec<ListItem> = Vec::with_capacity(PALETTE_MAX_VISIBLE_OPTIONS);

    for (idx_in_visible_slice, opt_str) in visible_options_slice.iter().enumerate() {
        let original_filtered_idx = display_start_offset + idx_in_visible_slice;
        let is_selected = current_selected_list_idx == Some(original_filtered_idx);

        let style = if is_selected {
            Style::default().fg(theme.bg).bg(theme.accent)
        } else {
            Style::default().fg(theme.fg).bg(theme.bg)
        };

        let display_option = navigation_state.get_display_option(opt_str);
        let opt_width = display_option.width() as u16;
        let list_item_width = final_list_area.width;
        let padding_amount = list_item_width.saturating_sub(opt_width);
        let padded_opt_str = format!(
            "{}{}",
            display_option,
            PADDING_CHAR.repeat(padding_amount as usize)
        );
        display_list_items.push(ListItem::new(padded_opt_str).style(style));
    }

    let num_rendered_options = display_list_items.len();
    if num_rendered_options < PALETTE_MAX_VISIBLE_OPTIONS
        && (final_list_area.height as usize) > num_rendered_options
    {
        for _ in num_rendered_options..(final_list_area.height as usize) {
            let empty_padded_str = PADDING_CHAR.repeat(final_list_area.width as usize);
            display_list_items.push(
                ListItem::new(empty_padded_str).style(Style::default().fg(theme.bg).bg(theme.bg)),
            );
        }
    }

    let options_list_widget =
        List::new(display_list_items).block(Block::default().style(Style::default().bg(theme.bg)));
    f.render_widget(options_list_widget, final_list_area);
}
