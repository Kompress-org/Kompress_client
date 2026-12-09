// src/pages/admin/main/ui.rs

use crate::components::{Pane, PaneGroup, PaneLayoutContext, PaneSpec, render_button};
use crate::config::colors::themes::Theme;
use crate::focus_manager::FocusTarget;
use crate::pages::admin::main::NonAdminState;
use crate::pages::admin::main::state::NonAdminButton;
use crate::state::app::state::AppState;
use common::proto::kompress::table_definition::ProfileTreeResponse;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
};

pub fn render_non_admin_panel(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    app_state: &AppState,
    state: &mut NonAdminState,
    pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &crate::focus_manager::FocusQuery,
) {
    let main_block = Block::default()
        .title(format!(" {} ", crate::tr!("admin-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg);
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(inner_area);

    pane_layout.activate("main", "profiles");
    let content_chunks = PaneGroup::horizontal([
        PaneSpec::new("profiles", 30).min_size(18),
        PaneSpec::new("details", 70).min_size(24),
    ])
    .split(main_chunks[0], pane_layout, "main");

    // Sync list selection based on FocusManager's current focus state
    sync_from_focus_query(state, focus_query);

    let profiles_section_focused = matches!(
        focus_query.current,
        Some(crate::focus_manager::FocusTarget::Section(
            tui_pages::SectionId(0)
        )) | Some(crate::focus_manager::FocusTarget::SectionItem {
            section: tui_pages::SectionId(0),
            ..
        })
    );
    let profiles_section_item = match &focus_query.current {
        Some(crate::focus_manager::FocusTarget::SectionItem {
            section: tui_pages::SectionId(0),
            item,
        }) => Some(*item),
        _ => None,
    };

    let text_style = theme.app_bg.patch(theme.text);
    let items: Vec<ListItem> = state
        .profiles
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let is_persistently_selected =
                app_state.selected_profile.as_deref() == Some(p.as_str());
            let is_nav_highlighted = profiles_section_item == Some(idx);

            let (prefix, item_style) = if is_nav_highlighted && is_persistently_selected {
                ("[*] ", theme.focused_item.add_modifier(Modifier::BOLD))
            } else if is_nav_highlighted {
                ("> ", theme.focused_item)
            } else if is_persistently_selected {
                ("[*] ", text_style.add_modifier(Modifier::BOLD))
            } else {
                ("[ ] ", text_style)
            };

            ListItem::new(Line::from(vec![
                Span::styled(prefix, item_style),
                Span::styled(p, item_style),
            ]))
        })
        .collect();

    let profiles_block = Pane::new(crate::tr!("admin-profiles-title"))
        .focused(profiles_section_focused)
        .block(theme);
    let profiles_inner_area = profiles_block.inner(content_chunks[0]);
    f.render_widget(profiles_block, content_chunks[0]);

    let list = List::new(items)
        .style(text_style)
        .highlight_style(Style::default())
        .highlight_symbol("");

    f.render_stateful_widget(list, profiles_inner_area, &mut state.profile_list_state);

    // Show profile details based on current selection
    let details_index = state.get_selected_index().or_else(|| {
        app_state.selected_profile.as_ref().and_then(|selected| {
            state
                .profiles
                .iter()
                .position(|profile| profile == selected)
        })
    });
    let details_text = if let Some(idx) = details_index {
        if idx < state.profiles.len() {
            let profile_name = &state.profiles[idx];
            build_profile_details_text(theme, &app_state.profile_tree, profile_name)
        } else {
            Text::from(crate::tr!("admin-select-profile"))
        }
    } else {
        Text::from(crate::tr!("admin-select-profile"))
    };

    let details_widget = Paragraph::new(details_text)
        .block(Pane::new(crate::tr!("admin-details-title")).block(theme))
        .wrap(Wrap { trim: true });
    f.render_widget(details_widget, content_chunks[1]);

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Ratio(1, 2); 2])
        .split(main_chunks[1]);
    let buttons = [
        (NonAdminButton::Print, crate::tr!("common-print")),
        (NonAdminButton::Return, crate::tr!("common-cancel")),
    ];

    for (idx, (button_index, label)) in buttons.into_iter().enumerate() {
        render_button(
            f,
            button_chunks[idx],
            &label,
            focus_query.is_focused(&FocusTarget::Button((button_index).into())),
            theme,
        );
    }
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
                Span::styled("Profile: ", theme.active_item),
                Span::styled(profile_name.to_string(), theme.text),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                crate::tr!("admin-no-profile-structure"),
                theme.muted,
            )),
        ]);
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                format!("{} ", crate::tr!("admin-profile-label")),
                theme.active_item,
            ),
            Span::styled(profile.name.clone(), theme.text),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            crate::tr!("admin-tables-heading"),
            theme.active_item,
        )),
    ];

    if profile.tables.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  {}", crate::tr!("admin-no-tables")),
            theme.muted,
        )));
    } else {
        for table in &profile.tables {
            lines.push(Line::from(vec![
                Span::styled("  > ", theme.text),
                Span::styled(table.name.clone(), theme.text),
            ]));

            if table.depends_on.is_empty() {
                lines.push(Line::from(Span::styled(
                    format!("     {}", crate::tr!("admin-depends-none")),
                    theme.muted,
                )));
            } else {
                lines.push(Line::from(Span::styled(
                    format!(
                        "     {}",
                        crate::tr!("admin-depends-on", "deps" => table
                            .depends_on
                            .iter()
                            .map(|dependency| {
                                format!("{} ({})", dependency.table_name, dependency.column_name)
                            })
                            .collect::<Vec<_>>()
                            .join(", "))
                    ),
                    theme.muted,
                )));
            }
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        crate::tr!("admin-press-enter-profile"),
        theme.muted,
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
        Some(FocusTarget::SectionItem {
            section: tui_pages::SectionId(0),
            item,
        }) => {
            // Inside Profiles section
            if *item < state.profiles.len() {
                state.profile_list_state.select(Some(*item));
            } else {
                state.profile_list_state.select(None);
            }
        }
        Some(FocusTarget::Section(tui_pages::SectionId(0))) => {
            // FocusManager is on Profiles section (pane focused, not inside list)
            // Don't change list selection - pane focus doesn't select an item
        }
        Some(FocusTarget::Button(crate::focus_manager::Control::Button(_))) => {}
        _ => {
            // Not inside a section - list selection stays as is
        }
    }
}
