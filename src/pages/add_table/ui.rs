use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_table::state::{AddTableButton, AddTablePageState, AddTableSection};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use canvas::render_canvas;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table},
    Frame,
};

pub fn render_add_table(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddTablePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    const NARROW_LAYOUT_THRESHOLD: u16 = 120;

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

    if area.width < NARROW_LAYOUT_THRESHOLD && is_inside_columns {
        let column_rows: Vec<Row<'_>> = state
            .state
            .columns
            .iter()
            .map(|column| {
                Row::new(vec![
                    Cell::from(if column.selected { "[*]" } else { "[ ]" }),
                    Cell::from(column.name.clone()),
                    Cell::from(column.data_type.clone()),
                ])
                .style(Style::default().fg(theme.fg))
            })
            .collect();
        let header = Row::new(
            ["Sel", "Name", "Type"]
                .into_iter()
                .map(|label| Cell::from(label).style(Style::default().fg(theme.accent))),
        )
        .height(1)
        .bottom_margin(1);
        let columns_table = Table::new(
            column_rows,
            [
                Constraint::Length(5),
                Constraint::Percentage(50),
                Constraint::Percentage(45),
            ],
        )
        .header(header)
        .block(
            Block::default()
                .title(Span::styled(" Columns (Fullscreen) ", theme.fg))
                .title_alignment(Alignment::Center)
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme.highlight)),
        )
        .row_highlight_style(
            Style::default()
                .add_modifier(Modifier::REVERSED)
                .fg(theme.highlight),
        )
        .highlight_symbol(" > ");
        f.render_stateful_widget(
            columns_table,
            inner_area,
            &mut state.state.column_table_state,
        );
        return None;
    }

    if is_inside_indexes {
        let index_rows: Vec<Row<'_>> = state
            .state
            .indexes
            .iter()
            .map(|index| {
                Row::new(vec![
                    Cell::from(if index.selected { "[*]" } else { "[ ]" }),
                    Cell::from(index.name.clone()),
                ])
                .style(Style::default().fg(theme.fg))
            })
            .collect();
        let header = Row::new(
            ["Sel", "Column Name"]
                .into_iter()
                .map(|label| Cell::from(label).style(Style::default().fg(theme.accent))),
        )
        .height(1)
        .bottom_margin(1);
        let indexes_table = Table::new(
            index_rows,
            [Constraint::Length(5), Constraint::Percentage(95)],
        )
        .header(header)
        .block(
            Block::default()
                .title(Span::styled(" Indexes (Fullscreen) ", theme.fg))
                .title_alignment(Alignment::Center)
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme.highlight)),
        )
        .row_highlight_style(
            Style::default()
                .add_modifier(Modifier::REVERSED)
                .fg(theme.highlight),
        )
        .highlight_symbol(" > ");
        f.render_stateful_widget(
            indexes_table,
            inner_area,
            &mut state.state.index_table_state,
        );
        return None;
    }

    if is_inside_links {
        let link_rows: Vec<Row<'_>> = state
            .state
            .links
            .iter()
            .map(|link| {
                Row::new(vec![
                    Cell::from(if link.selected { "[*]" } else { "[ ]" }),
                    Cell::from(link.linked_table_name.clone()),
                ])
                .style(Style::default().fg(theme.fg))
            })
            .collect();
        let header = Row::new(
            ["Sel", "Available Table"]
                .into_iter()
                .map(|label| Cell::from(label).style(Style::default().fg(theme.accent))),
        )
        .height(1)
        .bottom_margin(1);
        let links_table = Table::new(
            link_rows,
            [Constraint::Length(5), Constraint::Percentage(95)],
        )
        .header(header)
        .block(
            Block::default()
                .title(Span::styled(" Links (Fullscreen) ", theme.fg))
                .title_alignment(Alignment::Center)
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme.highlight)),
        )
        .row_highlight_style(
            Style::default()
                .add_modifier(Modifier::REVERSED)
                .fg(theme.highlight),
        )
        .highlight_symbol(" > ");
        f.render_stateful_widget(links_table, inner_area, &mut state.state.link_table_state);
        return None;
    }

    let top_info_area;
    let columns_area;
    let canvas_area;
    let add_button_area;
    let indexes_area;
    let links_area;
    let bottom_buttons_area;
    let editor_data = state.editor.data_provider();
    let profile_display = if editor_data.creating_new_profile {
        let profile_name = editor_data.profile_name_input.trim();
        if profile_name.is_empty() {
            "<new profile>"
        } else {
            profile_name
        }
    } else {
        editor_data.profile_name.as_str()
    };

    if area.width >= NARROW_LAYOUT_THRESHOLD {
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

        let top_info = Paragraph::new(vec![
            Line::from(Span::styled(
                format!("Profile: {}", profile_display),
                theme.fg,
            )),
            Line::from(Span::styled(
                format!("Table name: {}", state.state.table_name),
                theme.fg,
            )),
        ])
        .block(
            Block::default()
                .borders(Borders::BOTTOM)
                .border_style(Style::default().fg(theme.secondary)),
        );
        f.render_widget(top_info, top_info_area);
    } else {
        let main_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(5),
                Constraint::Length(3),
                Constraint::Min(5),
                Constraint::Min(5),
                Constraint::Length(3),
            ])
            .split(inner_area);

        top_info_area = main_chunks[0];
        canvas_area = main_chunks[1];
        add_button_area = main_chunks[2];
        columns_area = main_chunks[3];
        let indexes_links_area = main_chunks[4];
        bottom_buttons_area = main_chunks[5];

        let indexes_links_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(indexes_links_area);
        indexes_area = indexes_links_chunks[0];
        links_area = indexes_links_chunks[1];

        let top_info_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(top_info_area);

        f.render_widget(
            Paragraph::new(Span::styled(
                format!("Profile: {}", profile_display),
                theme.fg,
            ))
            .alignment(Alignment::Left),
            top_info_chunks[0],
        );

        f.render_widget(
            Paragraph::new(Span::styled(
                format!("Table: {}", state.state.table_name),
                theme.fg,
            ))
            .alignment(Alignment::Left),
            top_info_chunks[1],
        );
    }

    let columns_focused = matches!(
        focus_query.current,
        Some(FocusTarget::Section(section)) if section == AddTableSection::Columns as usize
    ) || is_inside_columns;
    let column_rows: Vec<Row<'_>> = state
        .state
        .columns
        .iter()
        .map(|column| {
            Row::new(vec![
                Cell::from(if column.selected { "[*]" } else { "[ ]" }),
                Cell::from(column.name.clone()),
                Cell::from(column.data_type.clone()),
            ])
            .style(Style::default().fg(theme.fg))
        })
        .collect();
    let columns_header = Row::new(
        ["Sel", "Name", "Type"]
            .into_iter()
            .map(|label| Cell::from(label).style(Style::default().fg(theme.accent))),
    )
    .height(1)
    .bottom_margin(1);
    let columns_table = Table::new(
        column_rows,
        [
            Constraint::Length(5),
            Constraint::Percentage(60),
            Constraint::Percentage(35),
        ],
    )
    .header(columns_header)
    .block(
        Block::default()
            .title(Span::styled(" Columns ", theme.fg))
            .title_alignment(Alignment::Center)
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(if columns_focused {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.secondary)
            }),
    )
    .row_highlight_style(
        Style::default()
            .add_modifier(Modifier::REVERSED)
            .fg(theme.highlight),
    )
    .highlight_symbol(" > ");
    f.render_stateful_widget(
        columns_table,
        columns_area,
        &mut state.state.column_table_state,
    );

    let active_field_rect = render_canvas(f, canvas_area, &state.editor, theme);

    let suggestions_anchor = if state.editor.mode() == canvas::AppMode::Edit {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    };

    let button_style = |focused: bool| {
        if focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.secondary)
        }
    };

    let button_border_style = |focused: bool| {
        if focused {
            Style::default().fg(theme.highlight)
        } else {
            Style::default().fg(theme.secondary)
        }
    };

    let add_column_focused =
        focus_query.is_focused(&FocusTarget::Button(AddTableButton::AddColumn.index()));
    let add_button = Paragraph::new(" Add ")
        .style(button_style(add_column_focused))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(button_border_style(add_column_focused)),
        );
    f.render_widget(add_button, add_button_area);

    let indexes_focused = matches!(
        focus_query.current,
        Some(FocusTarget::Section(section)) if section == AddTableSection::Indexes as usize
    ) || is_inside_indexes;
    let index_rows: Vec<Row<'_>> = state
        .state
        .indexes
        .iter()
        .map(|index| {
            Row::new(vec![
                Cell::from(if index.selected { "[*]" } else { "[ ]" }),
                Cell::from(index.name.clone()),
            ])
            .style(Style::default().fg(theme.fg))
        })
        .collect();
    let indexes_header = Row::new(
        ["Sel", "Column Name"]
            .into_iter()
            .map(|label| Cell::from(label).style(Style::default().fg(theme.accent))),
    )
    .height(1)
    .bottom_margin(1);
    let indexes_table = Table::new(
        index_rows,
        [Constraint::Length(5), Constraint::Percentage(95)],
    )
    .header(indexes_header)
    .block(
        Block::default()
            .title(Span::styled(" Indexes ", theme.fg))
            .title_alignment(Alignment::Center)
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(if indexes_focused {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.secondary)
            }),
    )
    .row_highlight_style(
        Style::default()
            .add_modifier(Modifier::REVERSED)
            .fg(theme.highlight),
    )
    .highlight_symbol(" > ");
    f.render_stateful_widget(
        indexes_table,
        indexes_area,
        &mut state.state.index_table_state,
    );

    let links_focused = matches!(
        focus_query.current,
        Some(FocusTarget::Section(section)) if section == AddTableSection::Links as usize
    ) || is_inside_links;
    let link_rows: Vec<Row<'_>> = state
        .state
        .links
        .iter()
        .map(|link| {
            Row::new(vec![
                Cell::from(if link.selected { "[*]" } else { "[ ]" }),
                Cell::from(link.linked_table_name.clone()),
            ])
            .style(Style::default().fg(theme.fg))
        })
        .collect();
    let links_header = Row::new(
        ["Sel", "Available Table"]
            .into_iter()
            .map(|label| Cell::from(label).style(Style::default().fg(theme.accent))),
    )
    .height(1)
    .bottom_margin(1);
    let links_table = Table::new(
        link_rows,
        [Constraint::Length(5), Constraint::Percentage(95)],
    )
    .header(links_header)
    .block(
        Block::default()
            .title(Span::styled(" Links ", theme.fg))
            .title_alignment(Alignment::Center)
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(if links_focused {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.secondary)
            }),
    )
    .row_highlight_style(
        Style::default()
            .add_modifier(Modifier::REVERSED)
            .fg(theme.highlight),
    )
    .highlight_symbol(" > ");
    f.render_stateful_widget(links_table, links_area, &mut state.state.link_table_state);

    let bottom_button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(bottom_buttons_area);

    let save_focused = focus_query.is_focused(&FocusTarget::Button(AddTableButton::Save.index()));
    let save_button = Paragraph::new(" Save table ")
        .style(button_style(save_focused))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(button_border_style(save_focused)),
        );
    f.render_widget(save_button, bottom_button_chunks[0]);

    let delete_focused =
        focus_query.is_focused(&FocusTarget::Button(AddTableButton::DeleteSelected.index()));
    let delete_button = Paragraph::new(" Delete Selected ")
        .style(button_style(delete_focused))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(button_border_style(delete_focused)),
        );
    f.render_widget(delete_button, bottom_button_chunks[1]);

    let cancel_focused =
        focus_query.is_focused(&FocusTarget::Button(AddTableButton::Cancel.index()));
    let cancel_button = Paragraph::new(" Cancel ")
        .style(button_style(cancel_focused))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(button_border_style(cancel_focused)),
        );
    f.render_widget(cancel_button, bottom_button_chunks[2]);

    suggestions_anchor
}
