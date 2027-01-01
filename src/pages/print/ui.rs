use crate::components::{Pane, PaneGroup, PaneLayoutContext, PaneSpec, render_button};
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::print::state::{
    PrintButton, PrintPreviewButton, PrintPreviewState, PrintSection,
    PrintState, PrintTemplateKind,
};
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
    pane_layout: &mut PaneLayoutContext<'_>,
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
        .constraints([
            Constraint::Min(0),
            Constraint::Length(7),
            Constraint::Length(3),
        ])
        .split(inner_area);

    let active_pane = match focus_query.current {
        Some(
            FocusTarget::Section(tui_pages::SectionId(0))
            | FocusTarget::SectionItem {
                section: tui_pages::SectionId(0),
                ..
            },
        ) => "templates",
        Some(
            FocusTarget::Section(tui_pages::SectionId(1))
            | FocusTarget::SectionItem {
                section: tui_pages::SectionId(1),
                ..
            },
        ) => "targets",
        Some(
            FocusTarget::Section(tui_pages::SectionId(2))
            | FocusTarget::SectionItem {
                section: tui_pages::SectionId(2),
                ..
            },
        ) => "sources",
        _ => "templates",
    };
    pane_layout.activate("main", active_pane);
    let panes = PaneGroup::horizontal([
        PaneSpec::new("templates", 24).min_size(16),
        PaneSpec::new("targets", 38).min_size(20),
        PaneSpec::new("sources", 38).min_size(20),
    ])
    .split(rows[0], pane_layout, "main");

    render_templates(f, panes[0], theme, state, focus_query);
    render_targets(f, panes[1], theme, state, focus_query);
    render_sources(f, panes[2], theme, state, focus_query);
    render_context_and_mapping(f, rows[1], theme, state);
    render_buttons(f, rows[2], theme, focus_query);
}

fn render_templates(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut PrintState,
    focus_query: &FocusQuery,
) {
    let focused = section_has_focus(focus_query, PrintSection::Templates);
    let block = Pane::new(crate::tr!("print-templates-title"))
        .focused(focused)
        .block(theme);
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
                let target_source = match template.kind {
                    PrintTemplateKind::Typst => {
                        format!("{} fields", template.field_paths.len())
                    }
                    PrintTemplateKind::Text => "{{ ... }} placeholders".to_string(),
                };
                ListItem::new(vec![
                    Line::from(Span::styled(template.name.clone(), style)),
                    Line::from(Span::styled(
                        format!("  {} / {target_source}", template.kind.label()),
                        theme.muted,
                    )),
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
    let block = Pane::new(title).focused(focused).block(theme);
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
                let mapped = state.mappings.get(&target.path);
                let marker = if target.mappable { " " } else { "+" };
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
                    line.push(Span::styled(" <- ", theme.text));
                    line.push(Span::styled(source.label(), theme.text));
                } else if let Some(note) = state.mapping_notes.get(&target.path) {
                    line.push(Span::styled("  ", theme.muted));
                    line.push(Span::styled(note.clone(), theme.muted));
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
    let block = Pane::new(crate::tr!("print-sources-title"))
        .focused(focused)
        .block(theme);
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
    let block = Pane::new(crate::tr!("print-selection-title")).block(theme);

    let mut lines = Vec::new();
    match state.context.as_ref() {
        Some(context) => {
            lines.extend([
                Line::from(vec![
                    Span::styled("Profile: ", theme.text),
                    Span::styled(context.profile_name.clone(), theme.text),
                    Span::styled("  Table: ", theme.text),
                    Span::styled(context.table_name.clone(), theme.text),
                    Span::styled("  Row ID: ", theme.text),
                    Span::styled(context.row_id.to_string(), theme.text),
                    Span::styled("  Position: ", theme.text),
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
            Span::styled("Target: ", theme.text),
            Span::styled(target.path.clone(), theme.text),
        ]));
        if let Some(source) = state.mappings.get(&target.path) {
            lines.push(Line::from(vec![
                Span::styled("Mapped to: ", theme.text),
                Span::styled(source.label(), theme.text),
            ]));
        } else if target.mappable {
            lines.push(Line::from(Span::styled(
                crate::tr!("print-select-source-hint"),
                theme.muted,
            )));
        }
    }

    if !state.selected_array_rows.is_empty() {
        let mut arrays = state.selected_array_rows.iter().collect::<Vec<_>>();
        arrays.sort_by(|left, right| left.0.cmp(right.0));
        for (array_path, rows) in arrays {
            let row_labels = rows
                .iter()
                .map(|row| format!("{}:{}", row.table_name, row.record_id))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(Line::from(vec![
                Span::styled(format!("{array_path}: "), theme.text),
                Span::styled(format!("{} rows", rows.len()), theme.text),
                Span::styled("  ", theme.muted),
                Span::styled(row_labels, theme.muted),
            ]));
        }
    }

    f.render_widget(
        Paragraph::new(Text::from(lines))
            .block(block)
            .wrap(Wrap { trim: true }),
        area,
    );
}

fn render_buttons(f: &mut Frame, area: Rect, theme: &Theme, focus_query: &FocusQuery) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);
    let buttons = [
        (PrintButton::Export, crate::tr!("common-export")),
        (PrintButton::Cancel, crate::tr!("common-cancel")),
    ];

    for (index, (button, label)) in buttons.iter().enumerate() {
        let focused = focus_query.is_focused(&FocusTarget::Button((*button).into()));
        render_button(f, chunks[index], label, focused, theme);
    }
}

pub fn render_print_preview_page(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut PrintPreviewState,
    _pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &FocusQuery,
) {
    let mut page_block = Block::default()
        .title(" Documents ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg);
    if let Some(title) = document_metadata_title(state) {
        page_block = page_block.title_top(title);
    }
    let inner_area = page_block.inner(area);
    f.render_widget(page_block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(inner_area);

    let output_title = state
        .data
        .output_path
        .as_ref()
        .map(|path| format!("Generated Output: {path}"))
        .unwrap_or_else(|| "Document data".to_string());
    f.render_widget(
        Paragraph::new(state.data.rendered_output.as_str())
            .block(Pane::new(output_title).block(theme))
            .wrap(Wrap { trim: false }),
        rows[0],
    );
    let close = PrintPreviewButton::Close;
    let focused = focus_query.is_focused(&FocusTarget::Button(close.into()));
    render_button(f, rows[1], &crate::tr!("common-close"), focused, theme);
}

fn document_metadata_title(state: &PrintPreviewState) -> Option<Line<'static>> {
    if state.is_documents_index() {
        return None;
    }

    let category = state
        .data
        .template_name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("(no category)");
    let status = match state.data.draft_revision {
        Some(_) => "Draft".to_string(),
        None => format!("v{}", state.data.document_version),
    };
    Some(Line::from(format!(" {category} · {status} ")).right_aligned())
}

fn section_has_focus(focus_query: &FocusQuery, section: PrintSection) -> bool {
    let section = section.id();
    section_index_has_focus(focus_query, section)
}

fn section_index_has_focus(focus_query: &FocusQuery, section: tui_pages::SectionId) -> bool {
    focus_query.is_focused(&FocusTarget::Section(section))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem { section: focused, .. }) if focused == section
        )
}

fn sync_from_focus_query(state: &mut PrintState, focus_query: &FocusQuery) {
    match focus_query.current {
        Some(FocusTarget::SectionItem { section, item })
            if section == PrintSection::Templates.id() =>
        {
            state.template_list_state.select(Some(item));
        }
        Some(FocusTarget::SectionItem { section, item })
            if section == PrintSection::Targets.id() =>
        {
            state.target_list_state.select(Some(item));
        }
        Some(FocusTarget::SectionItem { section, item })
            if section == PrintSection::Sources.id() =>
        {
            state.source_list_state.select(Some(item));
        }
        _ => {}
    }
}
