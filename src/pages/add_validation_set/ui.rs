use crate::components::render_button;
use crate::components::rule_preview::render_rule_preview_panel;
use crate::components::{Pane, PaneGroup, PaneLayoutContext, PaneSpec};
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation_set::state::{
    ADD_VALIDATION_SET_PREVIEW_SECTION, ADD_VALIDATION_SET_SETS_SECTION,
    AddValidationSetDraftRuleEntry, AddValidationSetLibraryEntryKind, AddValidationSetPageState,
    is_add_validation_set_library_picker, library_entry_from_picker_visible_index,
    selected_library_entry_from_picker,
};
use crate::picker::PickerData;
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
};
use tui_pages::canvas::{render_canvas, render_canvas_without_cursor};

pub fn render_add_validation_set(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationSetPageState,
    picker: Option<&mut PickerData>,
    pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    state.sync_from_focus_query(focus_query);

    let main_block = Block::default()
        .title(format!(" {} ", crate::tr!("validation-rules-title")))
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
    let work_focused = focus_query.is_on_canvas()
        || section_has_focus(focus_query, ADD_VALIDATION_SET_PREVIEW_SECTION);
    pane_layout.activate(
        "main",
        match (wide, work_focused) {
            (true, true) => "wide.work",
            (true, false) => "wide.library",
            (false, true) => "compact.work",
            (false, false) => "compact.library",
        },
    );
    let middle_chunks = if wide {
        PaneGroup::horizontal([
            PaneSpec::new("wide.library", 34).min_size(28),
            PaneSpec::new("wide.work", 66).min_size(40),
        ])
        .split(main_chunks[1], pane_layout, "main")
    } else {
        PaneGroup::vertical([
            PaneSpec::new("compact.library", 18).min_size(10),
            PaneSpec::new("compact.work", 18).min_size(10),
        ])
        .split(main_chunks[1], pane_layout, "main")
    };

    render_library(f, middle_chunks[0], theme, state, picker, focus_query);
    let suggestions_anchor =
        render_work_area(f, middle_chunks[1], theme, state, pane_layout, focus_query);
    render_buttons(f, main_chunks[2], theme, state, focus_query);

    suggestions_anchor
}

pub fn render_add_validation_set_picker_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    picker: &PickerData,
) {
    let Some(entry) = selected_library_entry_from_picker(picker) else {
        render_preview_message(
            f,
            area,
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("validation-set-no-rule-selected"),
        );
        return;
    };

    if state
        .rule_items_for_library_entry(entry)
        .is_some_and(|rule_items| rule_items.len() > 1)
    {
        render_picker_set_preview(f, area, theme, state, entry);
        return;
    }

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

fn render_picker_set_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    entry: crate::pages::add_validation_set::state::AddValidationSetLibraryEntry,
) {
    let Some(rule_items) = state.rule_items_for_library_entry(entry) else {
        return;
    };
    let max_list_height = rule_items.len().min(6) as u16 + 2;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(max_list_height), Constraint::Min(10)])
        .split(area);

    let pane_title = format!(" {} ", crate::tr!("validation-set-set-rules-pane"));
    let block = Pane::new(pane_title).block(theme);
    let inner = block.inner(chunks[0]);
    f.render_widget(block, chunks[0]);

    let selected_index = state
        .preview_rule_list_state
        .selected()
        .filter(|index| *index < rule_items.len())
        .unwrap_or(0);
    let items = rule_items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let style = list_item_style(theme, index == selected_index);
            let name = item
                .name
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| crate::tr!("common-unnamed"));
            ListItem::new(Line::from(Span::styled(name.to_string(), style)))
        })
        .collect::<Vec<_>>();

    state
        .picker_preview_rule_list_state
        .select(Some(selected_index));
    f.render_stateful_widget(
        List::new(items).highlight_symbol(""),
        inner,
        &mut state.picker_preview_rule_list_state,
    );

    match state.preview_data_for_library_entry(entry) {
        Ok(Some(preview)) => {
            render_rule_preview_panel(f, chunks[1], theme, preview.template, &preview.draft, false);
        }
        Ok(None) => render_preview_message(
            f,
            chunks[1],
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("validation-set-no-rules-preview"),
        ),
        Err(error) => render_preview_message(
            f,
            chunks[1],
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("validation-set-preview-unavailable", "error" => error.to_string()),
        ),
    }
}

fn render_header(f: &mut Frame, area: Rect, theme: &Theme, state: &AddValidationSetPageState) {
    let draft = state.editor.data_provider();
    let selected_set = state.selected_set_name().unwrap_or("new draft");
    let selected_count = state.selected_library_entry_count();

    let profile_text = Paragraph::new(vec![
        Line::from(Span::styled(
            "Profile: global",
            theme.text,
        )),
        Line::from(Span::styled(
            format!("Set: {}", draft.set_name_input.trim()),
            theme.text,
        )),
        Line::from(Span::styled(
            format!(
                "Selected set: {}  Seed selections: {}  Sets: {}  Global rules: {}  Draft items: {}",
                selected_set,
                selected_count,
                draft.validation_set_names.len(),
                draft.reusable_rule_names.len(),
                draft.rule_items.len()
            ),
            theme.text,
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(theme.app_bg),
    );
    f.render_widget(profile_text, area);
}

fn render_library(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    picker: Option<&mut PickerData>,
    focus_query: &FocusQuery,
) {
    let section_focused = section_has_focus(focus_query, ADD_VALIDATION_SET_SETS_SECTION);

    if state.new_set_draft_active {
        render_draft_rules(f, area, theme, state, section_focused);
        return;
    }

    if let Some(picker) = picker {
        let search_active = is_add_validation_set_library_picker(picker);
        render_library_items(
            f,
            area,
            theme,
            state,
            Some(&mut *picker),
            section_focused || search_active,
            None,
        );
    } else {
        render_library_items(
            f,
            area,
            theme,
            state,
            None,
            section_focused,
            section_item_focus(focus_query, ADD_VALIDATION_SET_SETS_SECTION),
        );
    }
}

fn render_draft_rules(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focused: bool,
) {
    let pane_title = format!(" {} ", crate::tr!("validation-set-global-rules-pane"));
    let block = Pane::new(pane_title).focused(focused).block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let entries = state.draft_rule_entries();
    let items = if entries.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            crate::tr!("validation-set-no-private-global-loaded"),
            theme.muted,
        )))]
    } else {
        entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let focused_row = state.draft_rule_list_state.selected() == Some(index);
                let style = if focused_row {
                    theme.selection
                } else {
                    theme.text
                };
                match entry {
                    AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index } => {
                        let item = &state.state().rule_items[*rule_item_index];
                        let name = item
                            .name
                            .as_deref()
                            .filter(|value| !value.trim().is_empty())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| crate::tr!("common-unnamed"));
                        let description = item
                            .description
                            .as_deref()
                            .filter(|description| !description.trim().is_empty())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| crate::tr!("validation-set-no-description-inline"));
                        let checkbox = if state.is_private_rule_selected(*rule_item_index) {
                            "[*] "
                        } else {
                            "[ ] "
                        };

                        ListItem::new(Line::from(vec![
                            Span::styled(checkbox, style),
                            Span::styled(
                                format!("{} ", crate::tr!("validation-set-private-tag")),
                                style,
                            ),
                            Span::styled(name.to_string(), style),
                            Span::styled(format!("  {}", description), style),
                        ]))
                    }
                    AddValidationSetDraftRuleEntry::GlobalRule(entry) => {
                        let checkbox = if state.is_global_rule_entry_in_draft(*entry) {
                            "[*] "
                        } else {
                            "[ ] "
                        };
                        let rule = &state.state().reusable_rules[entry.index];
                        let description = rule
                            .description
                            .as_deref()
                            .filter(|description| !description.trim().is_empty())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| crate::tr!("validation-set-no-description-inline"));

                        ListItem::new(Line::from(vec![
                            Span::styled(checkbox, style),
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
        &mut state.draft_rule_list_state,
    );
}

fn render_library_items(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    picker: Option<&mut PickerData>,
    focused: bool,
    cursor_item: Option<usize>,
) {
    let pane_title = format!(" {} ", crate::tr!("validation-set-library-pane"));
    let block = Pane::new(pane_title).focused(focused).block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    if let Some(picker) = picker {
        state.sync_library_picker(picker);
        let items = if picker.filtered_len() == 0 {
            vec![ListItem::new(Line::from(Span::styled(
                crate::tr!("picker-no-sets-or-rules"),
                theme.muted,
            )))]
        } else {
            picker
                .visible_entries()
                .map(|(filtered_index, entry)| {
                    let selected = picker.rows.selected_visible_index() == Some(filtered_index);
                    let style = if selected {
                        theme.selection
                    } else {
                        theme.text
                    };
                    let is_seeded = library_entry_from_picker_visible_index(picker, filtered_index)
                        .is_some_and(|entry| state.is_library_entry_selected(entry));
                    let kind_label = entry
                        .fields
                        .iter()
                        .find(|field| field.key == "kind_label")
                        .map(|field| field.value.as_str())
                        .unwrap_or("item")
                        .to_uppercase();
                    let detail = entry
                        .fields
                        .iter()
                        .find(|field| field.key == "details" || field.key == "description")
                        .map(|field| field.value.as_str())
                        .filter(|value| !value.trim().is_empty())
                        .unwrap_or("");

                    let mut spans = vec![
                        Span::styled(if is_seeded { "[*] " } else { "[ ] " }, style),
                        Span::styled(format!("[{}] ", kind_label), style),
                        Span::styled(entry.label.clone(), style),
                    ];
                    if !detail.is_empty() {
                        spans.push(Span::styled(format!("  {}", detail), style));
                    }

                    ListItem::new(Line::from(spans))
                })
                .collect()
        };
        state
            .library_picker_list_state
            .select(picker.rows.selected_visible_index());
        f.render_stateful_widget(
            List::new(items).highlight_symbol(""),
            inner,
            &mut state.library_picker_list_state,
        );
        return;
    }

    let entries = state.library_entries();
    let items = if entries.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            crate::tr!("validation-set-no-sets-or-rules-loaded"),
            theme.muted,
        )))]
    } else {
        entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let selected = cursor_item == Some(index);
                let style = if selected {
                    theme.selection
                } else {
                    theme.text
                };
                let checkbox = if state.is_library_entry_selected(*entry) {
                    "[*] "
                } else {
                    "[ ] "
                };
                match entry.kind {
                    AddValidationSetLibraryEntryKind::ValidationSet => {
                        let set = &state.state().validation_sets[entry.index];
                        ListItem::new(Line::from(vec![
                            Span::styled(checkbox, style),
                            Span::styled("[SET] ", style),
                            Span::styled(set.name.clone(), style),
                            Span::styled(format!("  {} rules", set.rule_items.len()), style),
                        ]))
                    }
                    AddValidationSetLibraryEntryKind::GlobalRule => {
                        let rule = &state.state().reusable_rules[entry.index];
                        let description = rule
                            .description
                            .as_deref()
                            .filter(|description| !description.trim().is_empty())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| crate::tr!("validation-set-no-description-inline"));
                        ListItem::new(Line::from(vec![
                            Span::styled(checkbox, style),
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

fn render_work_area(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    if state.new_set_draft_active {
        if focus_query.is_on_canvas() {
            pane_layout.activate("work", "work.details");
        } else if section_has_focus(focus_query, ADD_VALIDATION_SET_PREVIEW_SECTION) {
            pane_layout.activate("work", "work.preview");
        }
        let work_chunks = PaneGroup::vertical([
            PaneSpec::new("work.details", 6).min_size(4),
            PaneSpec::new("work.preview", 10).min_size(8),
        ])
        .split(area, pane_layout, "work");
        let suggestions_anchor =
            render_set_details_form(f, work_chunks[0], theme, state, focus_query);
        render_preview(f, work_chunks[1], theme, state, focus_query);
        return suggestions_anchor;
    }

    render_preview(f, area, theme, state, focus_query);
    None
}

fn render_set_details_form(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let editor_focused = matches!(focus_query.current, Some(FocusTarget::Component(_)));
    let active_field_rect = if editor_focused {
        render_canvas(f, area, &state.editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, area, &state.editor, &theme.styles)
    };
    if state.editor.mode() == tui_pages::canvas::AppMode::Ins && editor_focused {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}

fn render_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) {
    if state.new_set_draft_active {
        render_draft_rule_preview(f, area, theme, state);
        return;
    }

    if state.selected_preview_rule_items().is_some() {
        render_existing_set_preview(f, area, theme, state, focus_query);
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
        &format!(" {} ", crate::tr!("validation-set-preview-pane")),
        &crate::tr!("validation-set-select-library-preview"),
    );
}

fn render_existing_set_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) {
    let Some(rule_items) = state.selected_preview_rule_items() else {
        return;
    };
    let section_focused = section_has_focus(focus_query, ADD_VALIDATION_SET_PREVIEW_SECTION);
    let max_list_height = rule_items.len().min(6) as u16 + 2;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(max_list_height), Constraint::Min(10)])
        .split(area);

    let pane_title = format!(" {} ", crate::tr!("validation-set-set-rules-pane"));
    let block = Pane::new(pane_title).focused(section_focused).block(theme);
    let inner = block.inner(chunks[0]);
    f.render_widget(block, chunks[0]);

    let items = rule_items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let selected = state.preview_rule_list_state.selected().or(Some(0)) == Some(index);
            let style = list_item_style(theme, selected);
            let name = item
                .name
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| crate::tr!("common-unnamed"));
            ListItem::new(Line::from(Span::styled(name.to_string(), style)))
        })
        .collect::<Vec<_>>();

    if state.preview_rule_list_state.selected().is_none() && !items.is_empty() {
        state.preview_rule_list_state.select(Some(0));
    }
    f.render_stateful_widget(
        List::new(items).highlight_symbol(" > "),
        inner,
        &mut state.preview_rule_list_state,
    );

    match state.existing_selection_preview_data() {
        Ok(Some(preview)) => {
            render_rule_preview_panel(f, chunks[1], theme, preview.template, &preview.draft, false);
        }
        Ok(None) => render_preview_message(
            f,
            chunks[1],
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("validation-set-no-rules-preview"),
        ),
        Err(error) => render_preview_message(
            f,
            chunks[1],
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("validation-set-preview-unavailable", "error" => error.to_string()),
        ),
    }
}

fn render_draft_rule_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationSetPageState,
) {
    match state.selected_rule_preview_data() {
        Ok(Some(preview)) => {
            render_rule_preview_panel(f, area, theme, preview.template, &preview.draft, false);
        }
        Ok(None) => render_preview_message(
            f,
            area,
            theme,
            &format!(" {} ", crate::tr!("validation-set-preview-pane")),
            &crate::tr!("preview-select-rule"),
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

fn render_buttons(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationSetPageState,
    focus_query: &FocusQuery,
) {
    let visible_buttons = state.visible_buttons();
    let mut constraints = visible_buttons
        .iter()
        .map(|button| {
            Constraint::Length(
                AddValidationSetPageState::button_label(*button, state.new_set_draft_active).len()
                    as u16
                    + 4,
            )
        })
        .collect::<Vec<_>>();
    constraints.push(Constraint::Min(0));

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    for (index, button) in visible_buttons.iter().enumerate() {
        render_button(
            f,
            button_chunks[index],
            &AddValidationSetPageState::button_label(*button, state.new_set_draft_active),
            focus_query.is_focused(&FocusTarget::Button((*button).into())),
            theme,
        );
    }
}

fn section_has_focus(focus_query: &FocusQuery, section_id: tui_pages::SectionId) -> bool {
    focus_query.is_focused(&FocusTarget::Section(section_id))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem { section, .. }) if section == section_id
        )
}

fn section_item_focus(focus_query: &FocusQuery, section_id: tui_pages::SectionId) -> Option<usize> {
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
