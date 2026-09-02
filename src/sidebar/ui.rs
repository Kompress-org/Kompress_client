// src/sidebar/ui.rs
use crate::components::utils::text::truncate_string;
use crate::config::colors::themes::Theme;
use common::proto::komp_ac::table_definition::ProfileTreeResponse;
use ratatui::text::{Line, Span};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, List, ListItem},
};
use std::collections::BTreeSet;

// Reduced sidebar width
const SIDEBAR_WIDTH: u16 = 20;

// --- Icons ---
const ICON_PROFILE: &str = "📁";
const ICON_TABLE: &str = "📄";

pub fn calculate_sidebar_layout(
    show_sidebar: bool,
    main_content_area: Rect,
) -> (Option<Rect>, Rect) {
    if show_sidebar {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(SIDEBAR_WIDTH), Constraint::Min(0)])
            .split(main_content_area);
        (Some(chunks[0]), chunks[1])
    } else {
        (None, main_content_area)
    }
}

pub fn render_sidebar(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    profile_tree: &ProfileTreeResponse,
    selected_profile: &Option<String>,
) {
    let sidebar_block = Block::default().style(theme.app_bg);
    let mut items = Vec::new();
    let profile_name_available_width = (SIDEBAR_WIDTH as usize).saturating_sub(3);
    let table_name_available_width = (SIDEBAR_WIDTH as usize).saturating_sub(5);
    let active_profile_name = selected_profile
        .as_deref()
        .filter(|profile| !profile.is_empty())
        .unwrap_or(&profile_tree.shared_profile_name);

    items.push(ListItem::new(Line::from(vec![
        Span::styled(format!("{} ", ICON_PROFILE), theme.border_active),
        Span::styled(
            truncate_string(active_profile_name, profile_name_available_width),
            theme.active_item,
        ),
    ])));

    let tables = if active_profile_name == profile_tree.shared_profile_name {
        let mut seen = BTreeSet::new();
        profile_tree
            .profiles
            .iter()
            .flat_map(|profile| profile.tables.iter())
            .filter(|table| table.global)
            .filter(|table| seen.insert((table.profile_name.as_str(), table.name.as_str())))
            .collect::<Vec<_>>()
    } else {
        profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == active_profile_name)
            .map(|profile| profile.tables.iter().collect::<Vec<_>>())
            .unwrap_or_default()
    };

    for table in &tables {
        let display_name = if table.name.starts_with("2025_") {
            &table.name[5..]
        } else {
            &table.name
        };
        items.push(ListItem::new(Line::from(vec![
            Span::raw("  "),
            Span::styled(format!("{} ", ICON_TABLE), theme.muted),
            Span::styled(
                truncate_string(display_name, table_name_available_width),
                theme.text,
            ),
        ])));
    }

    if tables.is_empty() {
        items.push(ListItem::new(Span::styled(
            crate::tr!("admin-no-tables"),
            theme.muted,
        )));
    }

    let list = List::new(items)
        .block(sidebar_block)
        .highlight_style(theme.active_item)
        .highlight_symbol(">");

    f.render_widget(list, area);
}
