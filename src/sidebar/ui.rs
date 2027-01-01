// src/sidebar/ui.rs
use crate::components::utils::text::truncate_string;
use crate::config::colors::themes::Theme;
use common::proto::kompress::table_definition::ProfileTreeResponse;
use ratatui::style::{Color, Modifier};
use ratatui::text::{Line, Span};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Paragraph},
};
use std::collections::BTreeSet;

// Sidebar width
const SIDEBAR_WIDTH: u16 = 26;

// Icons
const CONNECTION_COLORS: [Color; 4] = [Color::Cyan, Color::Yellow, Color::Magenta, Color::Green];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidebarTableTarget {
    pub profile_name: String,
    pub table_name: String,
    pub global: bool,
}

pub fn sidebar_table_targets(
    profile_tree: &ProfileTreeResponse,
    selected_profile: Option<&str>,
    show_system_tables: bool,
) -> Vec<SidebarTableTarget> {
    let active_profile_name = selected_profile
        .filter(|profile| !profile.is_empty())
        .unwrap_or(&profile_tree.global_profile_name);
    let active_profile = profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == active_profile_name);
    let mut targets = Vec::new();

    if active_profile_name != profile_tree.global_profile_name
        && let Some(profile) = active_profile
    {
        targets.extend(
            profile
                .tables
                .iter()
                .filter(|table| !table.global)
                .filter(|table| {
                    show_system_tables || !crate::table_scope::is_locked_system_table(table)
                })
                .map(|table| {
                    (
                        crate::table_scope::is_system_table(table),
                        SidebarTableTarget {
                            profile_name: active_profile_name.to_string(),
                            table_name: table.name.clone(),
                            global: false,
                        },
                    )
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
                show_system_tables || !crate::table_scope::is_locked_system_table(table)
            })
            .filter(|table| {
                seen_global_tables.insert((table.profile_name.as_str(), table.name.as_str()))
            })
            .map(|table| {
                (
                    crate::table_scope::is_system_table(table),
                    SidebarTableTarget {
                        profile_name: active_profile_name.to_string(),
                        table_name: table.name.clone(),
                        global: true,
                    },
                )
            }),
    );

    // Stable, so each group keeps its order; system tables go last.
    targets.sort_by_key(|(system, _)| *system);
    targets.into_iter().map(|(_, target)| target).collect()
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

fn sidebar_connections(
    profile_tree: &ProfileTreeResponse,
    targets: &[SidebarTableTarget],
    current: usize,
) -> Vec<(usize, usize)> {
    let mut connections = Vec::new();
    for (source, target) in targets.iter().enumerate() {
        let table = profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == target.profile_name)
            .and_then(|profile| {
                profile
                    .tables
                    .iter()
                    .find(|table| table.name == target.table_name && table.global == target.global)
            })
            .or_else(|| {
                profile_tree
                    .profiles
                    .iter()
                    .flat_map(|profile| &profile.tables)
                    .find(|table| target.global && table.global && table.name == target.table_name)
            });
        let Some(table) = table else {
            continue;
        };
        for dependency in &table.depends_on {
            if let Some(destination) = targets.iter().position(|candidate| {
                candidate.table_name == dependency.table_name
                    && (candidate.global || candidate.profile_name == target.profile_name)
            }) {
                if source != destination && (source == current || destination == current) {
                    connections.push((source, destination));
                }
            }
        }
    }
    connections
}

pub fn render_sidebar(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    profile_tree: &ProfileTreeResponse,
    selected_profile: &Option<String>,
    show_table_numbers: bool,
    current_table: Option<&SidebarTableTarget>,
    show_system_tables: bool,
) {
    f.render_widget(Block::default().style(theme.app_bg), area);
    if area.width < 2 || area.height == 0 {
        return;
    }
    let active_profile_name = selected_profile
        .as_deref()
        .filter(|profile| !profile.is_empty())
        .unwrap_or(&profile_tree.global_profile_name);
    let targets = sidebar_table_targets(
        profile_tree,
        selected_profile.as_deref(),
        show_system_tables,
    );
    let current = current_table.and_then(|current| {
        targets.iter().position(|target| {
            target.table_name == current.table_name
                && target.global == current.global
                && (target.global || target.profile_name == current.profile_name)
        })
    });
    let mut rows: Vec<(String, Option<usize>)> = Vec::new();
    for (name, global) in [
        (active_profile_name, false),
        (profile_tree.global_profile_name.as_str(), true),
    ] {
        if !global && active_profile_name == profile_tree.global_profile_name {
            continue;
        }
        if !rows.is_empty() {
            rows.push((String::new(), None));
        }
        rows.push((name.to_string(), None));
        let section_start = rows.len();
        for (index, target) in targets
            .iter()
            .enumerate()
            .filter(|(_, target)| target.global == global)
        {
            let label = if show_table_numbers {
                format!("{:>2} {}", index + 1, target.table_name)
            } else {
                target.table_name.clone()
            };
            rows.push((label, Some(index)));
        }
        if rows.len() == section_start {
            rows.push((crate::tr!("admin-no-tables"), None));
        }
    }
    let row_for = |index| {
        rows.iter()
            .position(|(_, target)| *target == Some(index))
    };
    let connections = current
        .map(|current| sidebar_connections(profile_tree, &targets, current))
        .unwrap_or_default();
    let visible = connections
        .iter()
        .filter_map(|(source, destination)| Some((row_for(*source)?, row_for(*destination)?)))
        .filter(|(source, destination)| {
            *source < area.height as usize && *destination < area.height as usize
        })
        .collect::<Vec<_>>();
    let draw_count = if area.width >= 12 {
        visible.len().min(CONNECTION_COLORS.len())
    } else {
        0
    };
    let hidden = connections.len() - draw_count;
    let gutter = if draw_count > 0 { 3 } else { 1 };
    let text_width = area.width.saturating_sub(gutter * 2 + 1);
    let mut label_ends = Vec::new();
    for (row, (label, target)) in rows.iter().take(area.height as usize).enumerate() {
        let active = target.is_some() && *target == current;
        let style = if active {
            theme.text.add_modifier(Modifier::BOLD)
        } else if target.is_some() {
            theme.text
        } else {
            theme.muted
        };
        let suffix = if active && hidden > 0 {
            format!(" +{}", hidden)
        } else {
            String::new()
        };
        let label_width = (text_width as usize).saturating_sub(suffix.len());
        let label = if label_width == 0 {
            String::new()
        } else {
            truncate_string(label, label_width)
        };
        let line = Line::from(vec![
            Span::styled(label, style),
            Span::styled(suffix, theme.muted),
        ]);
        label_ends.push(area.x + gutter + line.width().min(text_width as usize) as u16);
        f.render_widget(
            Paragraph::new(line),
            Rect::new(area.x + gutter, area.y + row as u16, text_width, 1),
        );
    }
    let mut put = |x, y, symbol: &str, style| {
        f.render_widget(
            Paragraph::new(Span::styled(symbol.to_string(), style)),
            Rect::new(x, y, 1, 1),
        );
    };
    for y in area.y..area.bottom() {
        put(area.right() - 1, y, "│", theme.border);
    }
    for side in 0..2 {
        let side_connections = visible
            .iter()
            .take(draw_count)
            .enumerate()
            .filter(|(index, _)| index % 2 == side)
            .map(|(_, connection)| connection)
            .collect::<Vec<_>>();
        let Some(top) = side_connections
            .iter()
            .map(|(source, destination)| (*source).min(*destination))
            .min()
        else {
            continue;
        };
        let Some(bottom) = side_connections
            .iter()
            .map(|(source, destination)| (*source).max(*destination))
            .max()
        else {
            continue;
        };
        let right = side == 1;
        let lane = if right { area.right() - 2 } else { area.x };
        for row in top..=bottom {
            let endpoint = side_connections.iter().any(|(source, destination)| {
                *source == row || *destination == row
            });
            let symbol = if row == top {
                if right { "┐" } else { "┌" }
            } else if row == bottom {
                if right { "┘" } else { "└" }
            } else if endpoint {
                if right { "┤" } else { "├" }
            } else {
                "│"
            };
            put(lane, area.y + row as u16, symbol, theme.muted);
            if endpoint {
                if right {
                    for x in label_ends[row]..lane - 2 {
                        put(x, area.y + row as u16, "─", theme.muted);
                    }
                }
                for offset in 1..=2 {
                    put(
                        if right { lane - offset } else { lane + offset },
                        area.y + row as u16,
                        "─",
                        theme.muted,
                    );
                }
            }
        }
    }
    for (index, (source, destination)) in visible.iter().take(draw_count).enumerate() {
        let right = index % 2 == 1;
        let endpoint = |table| {
            let slot = visible
                .iter()
                .take(index)
                .enumerate()
                .filter(|(previous, (source, destination))| {
                    previous % 2 == index % 2 && (*source == table || *destination == table)
                })
                .count() as u16;
            if right {
                label_ends[table] + slot
            } else {
                area.x + gutter - 1 - slot
            }
        };
        let source_y = area.y + *source as u16;
        let destination_y = area.y + *destination as u16;
        let style = theme
            .text
            .fg(CONNECTION_COLORS[index])
            .add_modifier(Modifier::BOLD);
        put(endpoint(*source), source_y, "─", style);
        put(
            endpoint(*destination),
            destination_y,
            if right { "◀" } else { "▶" },
            style,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::kompress::table_definition::profile_tree_response::{Profile, Table};

    fn profile_tree() -> ProfileTreeResponse {
        let global = Table {
            name: "customers".to_string(),
            profile_name: "server-owned-global".to_string(),
            global: true,
            ..Table::default()
        };
        ProfileTreeResponse {
            global_profile_name: "server-owned-global".to_string(),
            enabled_modules: Default::default(),
            profiles: vec![
                Profile {
                    name: "server-owned-global".to_string(),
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
        let targets = sidebar_table_targets(&tree, Some("books"), true);

        assert_eq!(
            targets,
            vec![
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
            ]
        );

        let switched = sidebar_table_targets(&tree, Some("warehouse"), true);
        assert_eq!(switched.len(), 1);
        assert_eq!(switched[0].profile_name, "warehouse");
        assert_eq!(switched[0].table_name, "customers");
        assert!(switched[0].global);
    }

    #[test]
    fn no_selected_profile_opens_only_global_tables() {
        let tree = profile_tree();
        let targets = sidebar_table_targets(&tree, None, true);

        assert_eq!(
            targets,
            vec![SidebarTableTarget {
                profile_name: "server-owned-global".to_string(),
                table_name: "customers".to_string(),
                global: true,
            }]
        );
        assert_eq!(sidebar_table_targets(&tree, Some("server-owned-global"), true), targets);
    }

    fn connected_tree(count: usize) -> ProfileTreeResponse {
        let mut tree = profile_tree();
        let invoice = &mut tree.profiles[1].tables[0];
        invoice.depends_on = (0..count)
            .map(|index| {
                common::proto::kompress::table_definition::profile_tree_response::Dependency {
                    table_name: "customers".to_string(),
                    column_name: format!("customer_{}", index),
                }
            })
            .collect();
        tree
    }

    fn render_connections(count: usize, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let tree = connected_tree(count);
        let targets = sidebar_table_targets(&tree, Some("books"), true);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| {
                render_sidebar(
                    frame,
                    frame.area(),
                    &Theme::default(),
                    &tree,
                    &Some("books".to_string()),
                    false,
                    Some(&targets[1]),
                    true,
                );
            })
            .unwrap();
        terminal.backend().buffer().clone()
    }

    #[test]
    fn sidebar_connections_preserve_multiple_fks_and_scope_to_visible_tables() {
        let tree = connected_tree(2);
        let targets = sidebar_table_targets(&tree, Some("books"), true);
        assert_eq!(
            sidebar_connections(&tree, &targets, 1),
            vec![(0, 1), (0, 1)]
        );
        assert_eq!(
            sidebar_connections(&tree, &targets, 0),
            vec![(0, 1), (0, 1)]
        );
        let targets = sidebar_table_targets(&tree, Some("warehouse"), true);
        assert!(sidebar_connections(&tree, &targets, 0).is_empty());
    }

    #[test]
    fn sidebar_connections_color_both_ends_and_bold_the_current_table() {
        let buffer = render_connections(2, 20, 8);
        assert_eq!(buffer[(2, 1)].symbol(), "─");
        assert_eq!(buffer[(2, 4)].symbol(), "▶");
        assert_eq!(buffer[(11, 1)].symbol(), "─");
        assert_eq!(buffer[(12, 4)].symbol(), "◀");
        assert_eq!(buffer[(10, 1)].symbol(), "s");
        assert_eq!(buffer[(11, 4)].symbol(), "s");
        assert_eq!(buffer[(2, 1)].fg, buffer[(2, 4)].fg);
        assert_eq!(buffer[(11, 1)].fg, buffer[(12, 4)].fg);
        assert_ne!(buffer[(2, 4)].fg, buffer[(12, 4)].fg);
        assert_eq!(buffer[(3, 4)].symbol(), "c");
        assert!(buffer[(3, 4)].modifier.contains(Modifier::BOLD));
        assert!(!buffer[(3, 1)].modifier.contains(Modifier::BOLD));
        assert_eq!(buffer[(0, 1)].symbol(), "┌");
        assert_eq!(buffer[(0, 4)].symbol(), "└");
    }

    #[test]
    fn sidebar_connections_keep_overlapping_endpoints_distinct_and_bound_overflow() {
        let buffer = render_connections(5, 20, 8);
        for (index, (source_x, destination_x)) in
            [(2, 2), (11, 15), (1, 1), (12, 16)].into_iter().enumerate()
        {
            assert_eq!(buffer[(destination_x, 4)].fg, CONNECTION_COLORS[index]);
            assert_eq!(buffer[(source_x, 1)].fg, CONNECTION_COLORS[index]);
            assert_eq!(
                buffer[(destination_x, 4)].symbol(),
                if index % 2 == 0 { "▶" } else { "◀" }
            );
        }
        let row = (0..20).map(|x| buffer[(x, 4)].symbol()).collect::<String>();
        assert!(row.contains("customers +1"));
        assert_eq!(buffer[(19, 4)].symbol(), "│");
    }

    #[test]
    fn sidebar_connections_do_not_draw_dangling_arrows_in_small_areas() {
        for (width, height) in [(20, 3), (10, 8), (2, 8), (1, 1)] {
            let buffer = render_connections(2, width, height);
            assert!(
                buffer
                    .content
                    .iter()
                    .all(|cell| cell.symbol() != "▶" && cell.symbol() != "◀")
            );
        }
    }
}
