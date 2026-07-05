use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::print::state::{PrintSection, PrintState};
use crate::state::app::state::AppState;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Modifier,
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
};

pub fn render_print_page(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    app_state: &AppState,
    state: &mut PrintState,
    focus_query: &FocusQuery,
) {
    state.refresh_sources(app_state);
    sync_from_focus_query(state, focus_query);

    let page_block = Block::default()
        .title(format!(" {} ", crate::tr!("print-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg);
    let inner_area = page_block.inner(area);
    f.render_widget(page_block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(7)])
        .split(inner_area);

    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(24),
            Constraint::Percentage(38),
            Constraint::Percentage(38),
        ])
        .split(rows[0]);

    render_templates(f, panes[0], theme, state, focus_query);
    render_targets(f, panes[1], theme, state, focus_query);
    render_sources(f, panes[2], theme, state, focus_query);
    render_context_and_mapping(f, rows[1], theme, state);
}

fn render_templates(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut PrintState,
    focus_query: &FocusQuery,
) {
    let focused = section_has_focus(focus_query, PrintSection::Templates);
    let block = pane_block(crate::tr!("print-templates-title"), focused, theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = if state.templates.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            crate::tr!("print-no-templates"),
            theme.muted,
        )))]
    } else {
        state
            .templates
            .iter()
            .enumerate()
            .map(|(idx, template)| {
                let selected = state.selected_template_index == Some(idx);
                let style = if selected {
                    theme.active_item.add_modifier(Modifier::BOLD)
                } else {
                    theme.text
                };
                let sample = template
                    .sample_json_path
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .and_then(|name| name.to_str())
                    .unwrap_or("no sample json");
                ListItem::new(vec![
                    Line::from(Span::styled(template.name.clone(), style)),
                    Line::from(Span::styled(format!("  {sample}"), theme.muted)),
                ])
            })
            .collect()
    };

    let list = List::new(items)
        .highlight_style(theme.selection)
        .highlight_symbol("> ");
    f.render_stateful_widget(list, inner, &mut state.template_list_state);
}

fn render_targets(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut PrintState,
    focus_query: &FocusQuery,
) {
    let focused = section_has_focus(focus_query, PrintSection::Targets);
    let title = state
        .selected_template()
        .map(|template| format!("{}: {}", crate::tr!("print-targets-title"), template.name))
        .unwrap_or_else(|| crate::tr!("print-targets-title"));
    let block = pane_block(title, focused, theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = if state.target_entries.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            crate::tr!("print-no-targets"),
            theme.muted,
        )))]
    } else {
        state
            .target_entries
            .iter()
            .enumerate()
            .map(|(idx, target)| {
                let indent = "  ".repeat(target.depth);
                let marker = if target.mappable { " " } else { "+" };
                let mapped = state.mappings.get(&target.path);
                let style = if state.selected_target_index == Some(idx) {
                    theme.active_item
                } else if target.mappable {
                    theme.text
                } else {
                    theme.muted
                };
                let mut line = vec![
                    Span::styled(format!("{indent}{marker} "), style),
                    Span::styled(target.path.clone(), style),
                    Span::styled(format!(" : {}", target.value_type), theme.muted),
                ];
                if let Some(source) = mapped {
                    line.push(Span::styled(" <- ", theme.active_item));
                    line.push(Span::styled(source.label(), theme.text));
                }
                ListItem::new(Line::from(line))
            })
            .collect()
    };

    let list = List::new(items)
        .highlight_style(theme.selection)
        .highlight_symbol("> ");
    f.render_stateful_widget(list, inner, &mut state.target_list_state);
}

fn render_sources(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut PrintState,
    focus_query: &FocusQuery,
) {
    let focused = section_has_focus(focus_query, PrintSection::Sources);
    let block = pane_block(crate::tr!("print-sources-title"), focused, theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = state
        .source_options
        .iter()
        .map(|source| ListItem::new(Line::from(Span::styled(source.label.clone(), theme.text))))
        .collect::<Vec<_>>();

    let list = List::new(items)
        .highlight_style(theme.selection)
        .highlight_symbol("> ");
    f.render_stateful_widget(list, inner, &mut state.source_list_state);
}

fn render_context_and_mapping(f: &mut Frame, area: Rect, theme: &Theme, state: &PrintState) {
    let block = Block::default()
        .title(format!(" {} ", crate::tr!("print-selection-title")))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg);

    let mut lines = Vec::new();
    match state.context.as_ref() {
        Some(context) => {
            lines.extend([
                Line::from(vec![
                    Span::styled("Profile: ", theme.active_item),
                    Span::styled(context.profile_name.clone(), theme.text),
                    Span::styled("  Table: ", theme.active_item),
                    Span::styled(context.table_name.clone(), theme.text),
                    Span::styled("  Row ID: ", theme.active_item),
                    Span::styled(context.row_id.to_string(), theme.text),
                    Span::styled("  Position: ", theme.active_item),
                    Span::styled(context.position.to_string(), theme.text),
                ]),
                Line::from(""),
            ]);
        }
        None => {
            lines.push(Line::from(Span::styled(
                crate::tr!("print-no-form-context"),
                theme.muted,
            )));
            lines.push(Line::from(""));
        }
    }

    if let Some(target) = state.selected_target() {
        lines.push(Line::from(vec![
            Span::styled("Target: ", theme.active_item),
            Span::styled(target.path.clone(), theme.text),
        ]));
        if let Some(source) = state.mappings.get(&target.path) {
            lines.push(Line::from(vec![
                Span::styled("Mapped to: ", theme.active_item),
                Span::styled(source.label(), theme.text),
            ]));
        } else if target.mappable {
            lines.push(Line::from(Span::styled(
                crate::tr!("print-select-source-hint"),
                theme.muted,
            )));
        }
    }

    f.render_widget(Paragraph::new(Text::from(lines)).block(block).wrap(Wrap { trim: true }), area);
}

fn pane_block(title: String, focused: bool, theme: &Theme) -> Block<'static> {
    let title_style = if focused {
        theme.active_item
    } else {
        theme.border
    };
    Block::default()
        .title(format!(" {title} "))
        .title_style(title_style)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg)
}

fn section_has_focus(focus_query: &FocusQuery, section: PrintSection) -> bool {
    let section = section as usize;
    focus_query.is_focused(&FocusTarget::Section(section))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem { section: focused, .. }) if focused == section
        )
}

fn sync_from_focus_query(state: &mut PrintState, focus_query: &FocusQuery) {
    match focus_query.current {
        Some(FocusTarget::SectionItem { section, item })
            if section == PrintSection::Templates as usize =>
        {
            state.template_list_state.select(Some(item));
        }
        Some(FocusTarget::SectionItem { section, item })
            if section == PrintSection::Targets as usize =>
        {
            state.target_list_state.select(Some(item));
            state.selected_target_index = Some(item);
        }
        Some(FocusTarget::SectionItem { section, item })
            if section == PrintSection::Sources as usize =>
        {
            state.source_list_state.select(Some(item));
        }
        _ => {}
    }
}
