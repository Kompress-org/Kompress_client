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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidebarTableTarget {
    pub profile_name: String,
    pub table_name: String,
    pub global: bool,
}

pub fn sidebar_table_targets(
    profile_tree: &ProfileTreeResponse,
    selected_profile: Option<&str>,
) -> Vec<SidebarTableTarget> {
    let active_profile_name = selected_profile
        .filter(|profile| !profile.is_empty())
        .unwrap_or(&profile_tree.shared_profile_name);
    let active_profile = profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == active_profile_name);
    let mut targets = Vec::new();

    if active_profile_name != profile_tree.shared_profile_name
        && let Some(profile) = active_profile
    {
        targets.extend(
            profile
                .tables
                .iter()
                .filter(|table| !table.global)
                .map(|table| SidebarTableTarget {
                    profile_name: active_profile_name.to_string(),
                    table_name: table.name.clone(),
                    global: false,
                }),
        );
    }

    let mut seen_global_tables = BTreeSet::new();
    targets.extend(
        active_profile
            .into_iter()
            .flat_map(|profile| profile.tables.iter())
            .chain(
                profile_tree
                    .profiles
                    .iter()
                    .flat_map(|profile| profile.tables.iter()),
            )
            .filter(|table| table.global)
            .filter(|table| {
                seen_global_tables.insert((table.profile_name.as_str(), table.name.as_str()))
            })
            .map(|table| SidebarTableTarget {
                profile_name: active_profile_name.to_string(),
                table_name: table.name.clone(),
                global: true,
            }),
    );

    targets
}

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
    show_table_numbers: bool,
) {
    let sidebar_block = Block::default().style(theme.app_bg);
    let mut items = Vec::new();
    let profile_name_available_width = (SIDEBAR_WIDTH as usize).saturating_sub(3);
    let table_name_available_width = (SIDEBAR_WIDTH as usize).saturating_sub(5);
    let active_profile_name = selected_profile
        .as_deref()
        .filter(|profile| !profile.is_empty())
        .unwrap_or(&profile_tree.shared_profile_name);
    let targets = sidebar_table_targets(profile_tree, selected_profile.as_deref());
    let workspace_tables = targets
        .iter()
        .enumerate()
        .filter(|(_, target)| !target.global)
        .collect::<Vec<_>>();
    let global_tables = targets
        .iter()
        .enumerate()
        .filter(|(_, target)| target.global)
        .collect::<Vec<_>>();

    let mut render_section = |profile_name: &str, tables: &[(usize, &SidebarTableTarget)]| {
        items.push(ListItem::new(Line::from(vec![
            Span::styled(format!("{} ", ICON_PROFILE), theme.border_active),
            Span::styled(
                truncate_string(profile_name, profile_name_available_width),
                theme.active_item,
            ),
        ])));

        for (index, target) in tables {
            let display_name = if target.table_name.starts_with("2025_") {
                &target.table_name[5..]
            } else {
                &target.table_name
            };
            items.push(ListItem::new(Line::from(vec![
                Span::styled(
                    if show_table_numbers {
                        format!("{:>2} ", *index + 1)
                    } else {
                        format!("  {} ", ICON_TABLE)
                    },
                    theme.muted,
                ),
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
    };

    if active_profile_name != profile_tree.shared_profile_name {
        render_section(active_profile_name, &workspace_tables);
    }
    render_section(&profile_tree.shared_profile_name, &global_tables);

    let list = List::new(items)
        .block(sidebar_block)
        .highlight_style(theme.active_item)
        .highlight_symbol(">");

    f.render_widget(list, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::table_definition::profile_tree_response::{Profile, Table};

    fn profile_tree() -> ProfileTreeResponse {
        let global = Table {
            name: "customers".to_string(),
            profile_name: "shared".to_string(),
            global: true,
            ..Table::default()
        };
        ProfileTreeResponse {
            shared_profile_name: "shared".to_string(),
            profiles: vec![
                Profile {
                    name: "shared".to_string(),
                    tables: vec![global.clone()],
                },
                Profile {
                    name: "books".to_string(),
                    tables: vec![
                        Table {
                            name: "invoices".to_string(),
                            profile_name: "books".to_string(),
                            ..Table::default()
                        },
                        global.clone(),
                    ],
                },
                Profile {
                    name: "warehouse".to_string(),
                    tables: vec![global],
                },
            ],
        }
    }

    #[test]
    fn global_tables_open_in_the_selected_profile_and_keep_their_section() {
        let tree = profile_tree();
        let targets = sidebar_table_targets(&tree, Some("books"));

        assert_eq!(targets, vec![
            SidebarTableTarget {
                profile_name: "books".to_string(),
                table_name: "invoices".to_string(),
                global: false,
            },
            SidebarTableTarget {
                profile_name: "books".to_string(),
                table_name: "customers".to_string(),
                global: true,
            },
        ]);

        let switched = sidebar_table_targets(&tree, Some("warehouse"));
        assert_eq!(switched.len(), 1);
        assert_eq!(switched[0].profile_name, "warehouse");
        assert_eq!(switched[0].table_name, "customers");
        assert!(switched[0].global);
    }

    #[test]
    fn no_selected_profile_opens_only_shared_tables() {
        let tree = profile_tree();
        let targets = sidebar_table_targets(&tree, None);

        assert_eq!(targets, vec![SidebarTableTarget {
            profile_name: "shared".to_string(),
            table_name: "customers".to_string(),
            global: true,
        }]);
        assert_eq!(sidebar_table_targets(&tree, Some("shared")), targets);
    }
}
