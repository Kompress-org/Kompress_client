use crate::components::render_button;
use crate::components::rule_preview::render_rule_preview_panel;
use crate::components::{Pane, PaneGroup, PaneLayoutContext, PaneSpec};
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation::logic::build_rule_preview_data_for_stored_validation;
use crate::pages::add_validation::state::{
    ADD_VALIDATION_COLUMNS_SECTION, ADD_VALIDATION_LIBRARY_SECTION, ADD_VALIDATION_PREVIEW_SECTION,
    AddValidationButton, AddValidationLibraryEntryKind, AddValidationPageState,
    selected_library_entry_from_picker,
};
use crate::picker::PickerData;
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
};

pub fn render_add_validation(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationPageState,
    pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    state.sync_from_focus_query(focus_query);

    let main_block = Block::default()
        .title(format!(" {} ", crate::tr!("add-validation-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg)
        .style(theme.app_bg);
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(14),
            Constraint::Length(3),
        ])
        .split(inner_area);

    render_header(f, main_chunks[0], theme, state);

    let wide = main_chunks[1].width >= 110;
    let preview_focused = section_has_focus(focus_query, ADD_VALIDATION_PREVIEW_SECTION);
    let active_pane = if wide {
        if preview_focused {
            "wide.preview"
        } else {
            "wide.sidebar"
        }
    } else if section_has_focus(focus_query, ADD_VALIDATION_LIBRARY_SECTION) {
        "compact.library"
    } else if preview_focused {
        "compact.preview"
    } else {
        "compact.columns"
    };
    pane_layout.activate("main", active_pane);
    let middle_chunks = if wide {
        PaneGroup::horizontal([
            PaneSpec::new("wide.sidebar", 34).min_size(28),
            PaneSpec::new("wide.preview", 66).min_size(40),
        ])
        .split(main_chunks[1], pane_layout, "main")
    } else {
        PaneGroup::vertical([
            PaneSpec::new("compact.columns", 12).min_size(8),
            PaneSpec::new("compact.library", 18).min_size(10),
            PaneSpec::new("compact.preview", 18).min_size(10),
        ])
        .split(main_chunks[1], pane_layout, "main")
    };

    if middle_chunks.len() == 2 {
        render_left_sidebar(f, middle_chunks[0], theme, state, pane_layout, focus_query);
        render_preview(f, middle_chunks[1], theme, state, focus_query);
    } else {
        render_columns(f, middle_chunks[0], theme, state, focus_query);
        render_library(f, middle_chunks[1], theme, state, focus_query);
        render_preview(f, middle_chunks[2], theme, state, focus_query);
    }

    render_buttons(f, main_chunks[2], theme, focus_query);
    None
}

pub fn render_add_validation_picker_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationPageState,
    picker: &PickerData,
) {
    let Some(entry) = selected_library_entry_from_picker(picker) else {
        render_preview_message(
            f,
            area,
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("validation-select-set-or-rule"),
        );
        return;
    };

    match state.preview_data_for_library_entry(entry) {
        Ok(Some(preview)) => {
            render_rule_preview_panel(f, area, theme, preview.template, &preview.draft, false);
        }
        Ok(None) => render_preview_message(
            f,
            area,
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("validation-set-no-rules-preview"),
        ),
        Err(error) => render_preview_message(
            f,
            area,
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("validation-set-preview-unavailable", "error" => error.to_string()),
        ),
    }
}

fn render_header(f: &mut Frame, area: Rect, theme: &Theme, state: &AddValidationPageState) {
    let table_label = if let Some(name) = &state.state.selected_table_name {
        name.clone()
    } else if let Some(id) = state.state.selected_table_id {
        crate::tr!("validation-table-id", "id" => id)
    } else {
        crate::tr!("validation-not-selected")
    };

    let selected_source = state
        .selected_column_assignment()
        .and_then(|assignment| assignment.pending_source.as_ref())
        .map(|source| source.label())
        .unwrap_or_else(|| crate::tr!("validation-no-pending"));

    let header = Paragraph::new(vec![
        Line::from(Span::styled(
            crate::tr!("validation-header-profile", "profile" => state.state.profile_name.clone()),
            theme.text,
        )),
        Line::from(Span::styled(
            crate::tr!("validation-header-table", "table" => table_label.clone()),
            theme.text,
        )),
        Line::from(Span::styled(
            crate::tr!(
                "validation-header-column",
                "column" => state.state.target_column.clone(),
                "assignment" => selected_source.clone()
            ),
            theme.text,
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(theme.app_bg),
    );
    f.render_widget(header, area);
}

fn render_left_sidebar(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &FocusQuery,
) {
    if section_has_focus(focus_query, ADD_VALIDATION_LIBRARY_SECTION) {
        pane_layout.activate("sidebar", "sidebar.library");
    } else if section_has_focus(focus_query, ADD_VALIDATION_COLUMNS_SECTION) {
        pane_layout.activate("sidebar", "sidebar.columns");
    }
    let chunks = PaneGroup::vertical([
        PaneSpec::new("sidebar.columns", 10).min_size(6),
        PaneSpec::new("sidebar.library", 12).min_size(8),
    ])
    .split(area, pane_layout, "sidebar");

    render_columns(f, chunks[0], theme, state, focus_query);
    render_library(f, chunks[1], theme, state, focus_query);
}

fn render_columns(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let has_focus = section_has_focus(focus_query, ADD_VALIDATION_COLUMNS_SECTION);
    let cursor_item = section_item_focus(focus_query, ADD_VALIDATION_COLUMNS_SECTION);
    let block = Pane::new("Columns").focused(has_focus).block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = if state.state.table_columns.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No columns loaded.",
            theme.muted,
        )))]
    } else {
        state
            .state
            .table_columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let is_target = state.state.target_column == *column;
                let has_validation = state
                    .state
                    .table_validations
                    .iter()
                    .any(|validation| validation.data_key == *column);
                let assignment = state.column_assignment(column);
                let marker = if is_target {
                    "[*] "
                } else if assignment.is_some_and(|assignment| assignment.dirty) {
                    "[+] "
                } else if has_validation {
                    "[v] "
                } else {
                    "[ ] "
                };
                let style = column_item_style(theme, cursor_item == Some(index));
                let mut spans = vec![
                    Span::styled(marker, style),
                    Span::styled(column.clone(), style),
                ];
                if let Some(source) =
                    assignment.and_then(|assignment| assignment.pending_source.as_ref())
                {
                    spans.push(Span::styled(format!("  {}", source.label()), style));
                } else if let Some(label) = state.stored_validation_label_for_column(column) {
                    spans.push(Span::styled(format!("  {}", label), style));
                }
                ListItem::new(Line::from(spans))
            })
            .collect()
    };

    f.render_stateful_widget(
        List::new(items).highlight_symbol(""),
        inner,
        &mut state.column_list_state,
    );
}

fn column_item_style(theme: &Theme, selected: bool) -> Style {
    if selected {
        theme.selection
    } else {
        theme.text
    }
}

fn render_library(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let section_focused = section_has_focus(focus_query, ADD_VALIDATION_LIBRARY_SECTION);
    render_library_items(
        f,
        area,
        theme,
        state,
        section_focused,
        section_item_focus(focus_query, ADD_VALIDATION_LIBRARY_SECTION),
    );
}

fn render_library_items(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    focused: bool,
    cursor_item: Option<usize>,
) {
    let block = Pane::new("Library").focused(focused).block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let entries = state.library_entries();
    let items = if entries.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No sets or global rules loaded.",
            theme.muted,
        )))]
    } else {
        entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let focused_row = cursor_item == Some(index);
                let style = if focused_row {
                    theme.selection
                } else {
                    theme.text
                };
                let marker = if state.applied_library_entry() == Some(*entry) {
                    "[*] "
                } else {
                    "[ ] "
                };
                match entry.kind {
                    AddValidationLibraryEntryKind::ValidationSet => {
                        let set = &state.state.validation_sets[entry.index];
                        ListItem::new(Line::from(vec![
                            Span::styled(marker, style),
                            Span::styled("[SET] ", style),
                            Span::styled(set.name.clone(), style),
                            Span::styled(format!("  {} rules", set.rule_items.len()), style),
                        ]))
                    }
                    AddValidationLibraryEntryKind::GlobalRule => {
                        let rule = &state.state.validation_rules[entry.index];
                        let description = rule
                            .description
                            .as_deref()
                            .filter(|description| !description.trim().is_empty())
                            .unwrap_or("no description");
                        ListItem::new(Line::from(vec![
                            Span::styled(marker, style),
                            Span::styled("[RULE] ", style),
                            Span::styled(rule.name.clone(), style),
                            Span::styled(format!("  {}", description), style),
                        ]))
                    }
                }
            })
            .collect()
    };

    f.render_stateful_widget(
        List::new(items).highlight_symbol(""),
        inner,
        &mut state.library_list_state,
    );
}

fn render_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationPageState,
    focus_query: &FocusQuery,
) {
    if let Some(validation) = state.selected_column_validation() {
        if let Some(entry) =
            state.stored_validation_library_entry_for_column(&state.state.target_column)
        {
            if let Some(rule_items) = state.rule_items_for_library_entry(entry) {
                render_existing_set_preview(
                    f,
                    area,
                    theme,
                    state,
                    focus_query,
                    rule_items,
                    state.preview_data_for_library_entry(entry),
                );
                return;
            }

            match state.preview_data_for_library_entry(entry) {
                Ok(Some(preview)) => {
                    render_rule_preview_panel(
                        f,
                        area,
                        theme,
                        preview.template,
                        &preview.draft,
                        false,
                    );
                }
                Ok(None) => {
                    render_preview_message(f, area, theme, " Preview ", "No rules to preview.")
                }
                Err(error) => render_preview_message(
                    f,
                    area,
                    theme,
                    " Preview ",
                    &format!("Preview unavailable: {}", error),
                ),
            }
            return;
        }

        match build_rule_preview_data_for_stored_validation(&state.state.profile_name, validation) {
            Ok(preview) => {
                render_rule_preview_panel(f, area, theme, preview.template, &preview.draft, false);
            }
            Err(error) => render_preview_message(
                f,
                area,
                theme,
                " Preview ",
                &format!("Preview unavailable: {}", error),
            ),
        }
        return;
    }

    if let Some(rule_items) = state.selected_preview_rule_items() {
        render_existing_set_preview(
            f,
            area,
            theme,
            state,
            focus_query,
            rule_items,
            state.existing_selection_preview_data(),
        );
        return;
    }

    if let Ok(Some(preview)) = state.existing_selection_preview_data() {
        render_rule_preview_panel(f, area, theme, preview.template, &preview.draft, false);
        return;
    }

    render_preview_message(
        f,
        area,
        theme,
        " Preview ",
        "Select a set or global rule in Library to preview it.",
    );
}

fn render_existing_set_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationPageState,
    focus_query: &FocusQuery,
    rule_items: &[common::proto::komp_ac::table_validation::ValidationSetRuleItem],
    preview_data: anyhow::Result<
        Option<crate::pages::add_validation::logic::AssignmentRulePreviewData>,
    >,
) {
    let section_focused = section_has_focus(focus_query, ADD_VALIDATION_PREVIEW_SECTION);
    let max_list_height = rule_items.len().min(6) as u16 + 2;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(max_list_height), Constraint::Min(10)])
        .split(area);

    let block = Pane::new("Set Rules").focused(section_focused).block(theme);
    let inner = block.inner(chunks[0]);
    f.render_widget(block, chunks[0]);

    let items = rule_items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let selected =
                section_item_focus(focus_query, ADD_VALIDATION_PREVIEW_SECTION) == Some(index);
            let style = list_item_style(theme, selected);
            let name = item
                .name
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("(unnamed)");
            ListItem::new(Line::from(Span::styled(name.to_string(), style)))
        })
        .collect::<Vec<_>>();

    let mut list_state = state.preview_rule_list_state.clone();
    if list_state.selected().is_none() && !rule_items.is_empty() {
        list_state.select(Some(0));
    }
    f.render_stateful_widget(
        List::new(items).highlight_symbol(""),
        inner,
        &mut list_state,
    );

    match preview_data {
        Ok(Some(preview)) => {
            render_rule_preview_panel(f, chunks[1], theme, preview.template, &preview.draft, false);
        }
        Ok(None) => {
            render_preview_message(f, chunks[1], theme, " Preview ", "No rules to preview.")
        }
        Err(error) => render_preview_message(
            f,
            chunks[1],
            theme,
            " Preview ",
            &format!("Preview unavailable: {}", error),
        ),
    }
}

fn render_preview_message(f: &mut Frame, area: Rect, theme: &Theme, title: &str, message: &str) {
    let block = Pane::new(title).block(theme);
    f.render_widget(
        Paragraph::new(message)
            .style(theme.muted)
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn render_buttons(f: &mut Frame, area: Rect, theme: &Theme, focus_query: &FocusQuery) {
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Min(0),
        ])
        .split(area);

    render_button(
        f,
        button_chunks[0],
        &crate::tr!("common-save"),
        focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((AddValidationButton::Save).into()))),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        &crate::tr!("common-remove"),
        focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((AddValidationButton::Remove).into()))),
        theme,
    );
    render_button(
        f,
        button_chunks[2],
        &crate::tr!("common-cancel"),
        focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((AddValidationButton::Cancel).into()))),
        theme,
    );
}

fn section_has_focus(focus_query: &FocusQuery, section_id: usize) -> bool {
    focus_query.is_focused(&FocusTarget::Section(section_id))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem { section, .. }) if section == section_id
        )
}

fn section_item_focus(focus_query: &FocusQuery, section_id: usize) -> Option<usize> {
    match focus_query.current {
        Some(FocusTarget::SectionItem { section, item }) if section == section_id => Some(item),
        _ => None,
    }
}

fn list_item_style(theme: &Theme, selected: bool) -> Style {
    if selected {
        theme.selection
    } else {
        theme.text
    }
}
