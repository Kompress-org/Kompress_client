// src/pages/admin_panel/add_table2/ui.rs
use crate::config::colors::themes::Theme;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::FocusTarget;
use crate::pages::admin_panel::add_table2::state::AddTable2Section;
use crate::pages::admin_panel::add_table2::state::AddTable2State;
use crate::state::app::state::AppState;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph},
    Frame,
};

pub fn render_add_table2(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    app_state: &AppState,
    state: &mut AddTable2State,
    focus_query: &FocusQuery,
) {
    // Sync list selection based on FocusManager's current focus state
    state.sync_from_focus_query(focus_query);

    let main_block = Block::default()
        .title(" Add New Table ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    // Check if we're inside a section for fullscreen rendering
    let is_inside_columns = matches!(
        focus_query.current,
        Some(FocusTarget::SectionItem { section: 0, .. })
    );
    let is_inside_indexes = matches!(
        focus_query.current,
        Some(FocusTarget::SectionItem { section: 1, .. })
    );
    let is_inside_links = matches!(
        focus_query.current,
        Some(FocusTarget::SectionItem { section: 2, .. })
    );

    // Fullscreen Columns Section
    if is_inside_columns {
        let columns_border_style = Style::default().fg(theme.highlight);
        let column_items: Vec<ListItem> = state
            .columns
            .iter()
            .enumerate()
            .map(|(idx, col)| {
                let prefix = if Some(idx) == state.column_list_state.selected() {
                    "> "
                } else {
                    "  "
                };
                ListItem::new(Line::from(vec![
                    Span::raw(prefix),
                    Span::styled(col, theme.fg),
                ]))
            })
            .collect();
        let columns_list = List::new(column_items)
            .block(
                Block::default()
                    .title(Span::styled(" Columns (Fullscreen) ", theme.fg))
                    .title_alignment(Alignment::Center)
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(columns_border_style),
            )
            .style(Style::default().fg(theme.fg));
        f.render_stateful_widget(columns_list, inner_area, &mut state.column_list_state);
        return;
    }

    // Fullscreen Indexes Section
    if is_inside_indexes {
        let indexes_border_style = Style::default().fg(theme.highlight);
        let index_items: Vec<ListItem> = state
            .indexes
            .iter()
            .enumerate()
            .map(|(idx, index)| {
                let prefix = if Some(idx) == state.index_list_state.selected() {
                    "> "
                } else {
                    "  "
                };
                ListItem::new(Line::from(vec![
                    Span::raw(prefix),
                    Span::styled(index, theme.fg),
                ]))
            })
            .collect();
        let indexes_list = List::new(index_items)
            .block(
                Block::default()
                    .title(Span::styled(" Indexes (Fullscreen) ", theme.fg))
                    .title_alignment(Alignment::Center)
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(indexes_border_style),
            )
            .style(Style::default().fg(theme.fg));
        f.render_stateful_widget(indexes_list, inner_area, &mut state.index_list_state);
        return;
    }

    // Fullscreen Links Section
    if is_inside_links {
        let links_border_style = Style::default().fg(theme.highlight);
        let link_items: Vec<ListItem> = state
            .links
            .iter()
            .enumerate()
            .map(|(idx, link)| {
                let prefix = if Some(idx) == state.link_list_state.selected() {
                    "> "
                } else {
                    "  "
                };
                ListItem::new(Line::from(vec![
                    Span::raw(prefix),
                    Span::styled(link, theme.fg),
                ]))
            })
            .collect();
        let links_list = List::new(link_items)
            .block(
                Block::default()
                    .title(Span::styled(" Links (Fullscreen) ", theme.fg))
                    .title_alignment(Alignment::Center)
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(links_border_style),
            )
            .style(Style::default().fg(theme.fg));
        f.render_stateful_widget(links_list, inner_area, &mut state.link_list_state);
        return;
    }

    // Normal split layout
    let top_info_area;
    let columns_area;
    let canvas_area;
    let add_button_area;
    let indexes_area;
    let links_area;
    let bottom_buttons_area;

    // Wide Layout
    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(inner_area);

    top_info_area = main_chunks[0];
    let middle_area = main_chunks[1];
    bottom_buttons_area = main_chunks[2];

    let middle_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(middle_area);

    columns_area = middle_chunks[0];
    let right_pane_area = middle_chunks[1];

    let right_pane_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(3),
            Constraint::Min(5),
        ])
        .split(right_pane_area);

    canvas_area = right_pane_chunks[0];
    add_button_area = right_pane_chunks[1];
    let indexes_links_area = right_pane_chunks[2];

    let indexes_links_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(indexes_links_area);
    indexes_area = indexes_links_chunks[0];
    links_area = indexes_links_chunks[1];

    // Top Info
    let profile_text = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", state.profile_name),
            theme.fg,
        )),
        Line::from(Span::styled(
            format!("Table name: {}", state.table_name),
            theme.fg,
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(profile_text, top_info_area);

    // Columns Section (section 0)
    let columns_focused =
        focus_query.is_focused(&FocusTarget::Section(AddTable2Section::Columns as usize));
    let columns_border_style = if columns_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let columns_block = Block::default()
        .title(Span::styled(" Columns ", theme.fg))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(columns_border_style);
    let columns_inner = columns_block.inner(columns_area);
    f.render_widget(columns_block, columns_area);

    // Render columns list inside section
    let column_items: Vec<ListItem> = state
        .columns
        .iter()
        .enumerate()
        .map(|(idx, col)| {
            let prefix = if Some(idx) == state.column_list_state.selected() {
                "> "
            } else {
                "  "
            };
            ListItem::new(Line::from(vec![
                Span::raw(prefix),
                Span::styled(col, theme.fg),
            ]))
        })
        .collect();
    let columns_list = List::new(column_items)
        .style(Style::default().fg(theme.fg))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    f.render_stateful_widget(columns_list, columns_inner, &mut state.column_list_state);

    // Canvas (button 0)
    let canvas_focused = focus_query.is_focused(&FocusTarget::Button(0));
    let canvas_border_style = if canvas_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let canvas_block = Block::default()
        .title(Span::styled(" Column Definition ", theme.fg))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(canvas_border_style);
    f.render_widget(canvas_block, canvas_area);

    // Add Column (button 1)
    let add_column_focused = focus_query.is_focused(&FocusTarget::Button(1));
    let add_button_style = if add_column_focused {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.secondary)
    };
    let add_button_border_style = if add_column_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let add_button = Paragraph::new(" Add Column ")
        .style(add_button_style)
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(add_button_border_style),
        );
    f.render_widget(add_button, add_button_area);

    // Indexes Section (section 1)
    let indexes_focused =
        focus_query.is_focused(&FocusTarget::Section(AddTable2Section::Indexes as usize));
    let indexes_border_style = if indexes_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let indexes_block = Block::default()
        .title(Span::styled(" Indexes ", theme.fg))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(indexes_border_style);
    let indexes_inner = indexes_block.inner(indexes_area);
    f.render_widget(indexes_block, indexes_area);

    // Render indexes list inside section
    let index_items: Vec<ListItem> = state
        .indexes
        .iter()
        .enumerate()
        .map(|(idx, index)| {
            let prefix = if Some(idx) == state.index_list_state.selected() {
                "> "
            } else {
                "  "
            };
            ListItem::new(Line::from(vec![
                Span::raw(prefix),
                Span::styled(index, theme.fg),
            ]))
        })
        .collect();
    let indexes_list = List::new(index_items)
        .style(Style::default().fg(theme.fg))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    f.render_stateful_widget(indexes_list, indexes_inner, &mut state.index_list_state);

    // Links Section (section 2)
    let links_focused =
        focus_query.is_focused(&FocusTarget::Section(AddTable2Section::Links as usize));
    let links_border_style = if links_focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let links_block = Block::default()
        .title(Span::styled(" Links ", theme.fg))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(links_border_style);
    let links_inner = links_block.inner(links_area);
    f.render_widget(links_block, links_area);

    // Render links list inside section
    let link_items: Vec<ListItem> = state
        .links
        .iter()
        .enumerate()
        .map(|(idx, link)| {
            let prefix = if Some(idx) == state.link_list_state.selected() {
                "> "
            } else {
                "  "
            };
            ListItem::new(Line::from(vec![
                Span::raw(prefix),
                Span::styled(link, theme.fg),
            ]))
        })
        .collect();
    let links_list = List::new(link_items)
        .style(Style::default().fg(theme.fg))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    f.render_stateful_widget(links_list, links_inner, &mut state.link_list_state);

    // Bottom Buttons: Save (2) | Delete Selected (3) | Cancel (4)
    let bottom_button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(bottom_buttons_area);

    let save_focused = focus_query.is_focused(&FocusTarget::Button(2));
    let save_button = Paragraph::new(" Save table ")
        .style(if save_focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.secondary)
        })
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(if save_focused {
                    Style::default().fg(theme.highlight)
                } else {
                    Style::default().fg(theme.secondary)
                }),
        );
    f.render_widget(save_button, bottom_button_chunks[0]);

    let delete_focused = focus_query.is_focused(&FocusTarget::Button(3));
    let delete_button = Paragraph::new(" Delete Selected ")
        .style(if delete_focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.secondary)
        })
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(if delete_focused {
                    Style::default().fg(theme.highlight)
                } else {
                    Style::default().fg(theme.secondary)
                }),
        );
    f.render_widget(delete_button, bottom_button_chunks[1]);

    let cancel_focused = focus_query.is_focused(&FocusTarget::Button(4));
    let cancel_button = Paragraph::new(" Cancel ")
        .style(if cancel_focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.secondary)
        })
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(if cancel_focused {
                    Style::default().fg(theme.highlight)
                } else {
                    Style::default().fg(theme.secondary)
                }),
        );
    f.render_widget(cancel_button, bottom_button_chunks[2]);
}
