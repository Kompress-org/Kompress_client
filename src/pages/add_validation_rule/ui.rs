use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_rule::state::{
    AddValidationRulePageState, ADD_RULE_GUIDE_SECTION,
};
use crate::pages::add_validation_rule_picker::data::{rule_templates, RuleVisualKind};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use canvas::render_canvas;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn render_add_validation_rule(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationRulePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    state.sync_from_focus_query(focus_query);

    let draft = state.editor.data_provider();
    let title = if draft.set_local {
        " Add Rule - Private To Set "
    } else {
        " Add Rule - Global "
    };
    let main_block = Block::default()
        .title(title)
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(14),
            Constraint::Length(3),
        ])
        .split(inner_area);

    render_header(f, main_chunks[0], theme, draft);

    let middle_chunks = if main_chunks[1].width >= 110 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
            .split(main_chunks[1])
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(14), Constraint::Length(18)])
            .split(main_chunks[1])
    };

    let suggestions_anchor = if state.rule_type_confirmed {
        render_rule_editor(f, middle_chunks[0], theme, state, focus_query)
    } else {
        render_rule_menu(f, middle_chunks[0], theme, state, focus_query);
        None
    };
    render_preview(f, middle_chunks[1], theme, state);
    render_buttons(f, main_chunks[2], theme, state, focus_query);

    suggestions_anchor
}

fn render_header(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    draft: &crate::pages::add_validation_rule::data::AddValidationRuleState,
) {
    let header = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", draft.profile_name),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!(
                "Target: {}",
                if draft.set_local {
                    "inline/private set rule or global reusable rule"
                } else {
                    "global reusable rule"
                }
            ),
            Style::default().fg(theme.fg),
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(header, area);
}

fn render_rule_menu(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationRulePageState,
    focus_query: &FocusQuery,
) {
    let menu_has_focus = focus_query.is_focused(&FocusTarget::Section(ADD_RULE_GUIDE_SECTION))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem {
                section: ADD_RULE_GUIDE_SECTION,
                ..
            })
        );
    let block = Block::default()
        .title(" Rule Type ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(if menu_has_focus {
            Style::default().fg(theme.highlight)
        } else {
            Style::default().fg(theme.secondary)
        });
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = rule_templates()
        .iter()
        .enumerate()
        .map(|(index, rule)| {
            let selected = index == state.guide.selected_rule_index;
            let style = if selected {
                Style::default()
                    .fg(theme.bg)
                    .bg(theme.highlight)
                    .add_modifier(Modifier::REVERSED)
            } else {
                Style::default().fg(theme.fg)
            };

            ListItem::new(Line::from(vec![
                Span::styled(rule.name, style),
                Span::styled(format!(" - {}", rule.menu_hint), style),
            ]))
        })
        .collect::<Vec<_>>();

    f.render_stateful_widget(
        List::new(items).highlight_symbol(" > "),
        inner,
        &mut state.guide.rule_list_state,
    );
}

fn render_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationRulePageState,
) {
    let rule = state.guide.selected_rule();
    let draft = state.editor.data_provider();
    let block = Block::default()
        .title(" Preview ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.secondary));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length((rule.details.len() as u16).saturating_add(4)),
            Constraint::Length(5),
            Constraint::Length(1),
            Constraint::Min(2),
        ])
        .split(inner);

    let mut lines = vec![
        Line::from(Span::styled(
            rule.name,
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(rule.summary, Style::default().fg(theme.fg))),
        Line::from(""),
    ];
    lines.extend(rule.details.iter().map(|detail| {
        Line::from(vec![
            Span::styled("- ", Style::default().fg(theme.secondary)),
            Span::styled(*detail, Style::default().fg(theme.fg)),
        ])
    }));

    f.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }),
        chunks[0],
    );

    let show_placeholders = !state.rule_type_confirmed;
    render_graphic_preview(
        f,
        chunks[1],
        theme,
        rule.visual_kind,
        draft,
        show_placeholders,
    );
    render_separator(f, chunks[2], theme);

    let example_lines = dynamic_example_lines(theme, rule.visual_kind, draft, show_placeholders);

    let examples = Paragraph::new(example_lines).wrap(Wrap { trim: false });
    f.render_widget(examples, chunks[3]);
}

fn render_rule_editor(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationRulePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let editor_focused = matches!(focus_query.current, Some(FocusTarget::CanvasField(_)));
    let active_field_rect = render_canvas(f, area, &state.editor, theme);
    let suggestions_anchor = if state.editor.mode() == canvas::AppMode::Edit && editor_focused {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    };

    suggestions_anchor
}

#[derive(Clone)]
struct GraphicPiece {
    text: String,
    style: Style,
}

fn render_graphic_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    visual_kind: RuleVisualKind,
    draft: &AddValidationRuleState,
    show_placeholders: bool,
) {
    let pink = Color::Rgb(255, 105, 180);
    let green = Color::Rgb(46, 204, 113);
    let yellow = Color::Rgb(245, 205, 80);
    let red = Color::Rgb(235, 95, 95);
    let border_style = Style::default().fg(theme.secondary);
    let input_style = Style::default()
        .fg(Color::White)
        .bg(green)
        .add_modifier(Modifier::BOLD);
    let input_bar_style = Style::default()
        .fg(green)
        .bg(green)
        .add_modifier(Modifier::BOLD);
    let mask_bar_style = Style::default()
        .fg(pink)
        .bg(pink)
        .add_modifier(Modifier::BOLD);
    let warn_bar_style = Style::default()
        .fg(yellow)
        .bg(yellow)
        .add_modifier(Modifier::BOLD);
    let error_bar_style = Style::default()
        .fg(red)
        .bg(red)
        .add_modifier(Modifier::BOLD);
    let mask_style = Style::default()
        .fg(Color::White)
        .bg(pink)
        .add_modifier(Modifier::BOLD);
    let error_style = Style::default()
        .fg(Color::White)
        .bg(red)
        .add_modifier(Modifier::BOLD);
    let text_style = Style::default().fg(theme.fg);

    let (width, rows) = match visual_kind {
        RuleVisualKind::Required => required_graphic(
            draft,
            mask_style,
            input_bar_style,
            mask_bar_style,
            text_style,
            show_placeholders,
        ),
        RuleVisualKind::Length => length_graphic(
            draft,
            input_style,
            error_style,
            input_bar_style,
            error_bar_style,
            show_placeholders,
        ),
        RuleVisualKind::Character => {
            character_graphic(draft, input_style, mask_style, error_style, show_placeholders)
        }
        RuleVisualKind::AllowedValues => {
            allowed_values_graphic(draft, input_style, mask_style, show_placeholders)
        }
        RuleVisualKind::Mask => (
            mask_pattern(draft, show_placeholders).chars().count(),
            vec![mask_graphic_pieces(
                &mask_pattern(draft, show_placeholders),
                mask_input_char(draft, show_placeholders),
                input_bar_style,
                mask_bar_style,
                mask_style,
            )],
        ),
        RuleVisualKind::Formatter => formatter_graphic(
            draft,
            input_style,
            mask_style,
            mask_bar_style,
            show_placeholders,
        ),
        RuleVisualKind::External => external_graphic(
            draft,
            input_bar_style,
            mask_style,
            mask_bar_style,
            warn_bar_style,
            show_placeholders,
        ),
    };
    let width = width.max(pieces_width(&rows));

    // Special handling for Character rule: add label in top border
    if matches!(visual_kind, RuleVisualKind::Character) {
        let label = if show_placeholders {
            "alphanumeric".to_string()
        } else {
            let rule = draft.validation.character_rule_input.trim();
            if rule.is_empty() { "alphanumeric".to_string() } else { rule.to_string() }
        };
        let graphic = Paragraph::new(boxed_lines_with_title(width, rows, border_style, &label))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: false });
        f.render_widget(graphic, area);
    } else {
        let graphic = Paragraph::new(boxed_lines(width, rows, border_style))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: false });
        f.render_widget(graphic, area);
    }
}

fn required_graphic(
    draft: &AddValidationRuleState,
    mask_style: Style,
    input_bar_style: Style,
    mask_bar_style: Style,
    text_style: Style,
    show_placeholders: bool,
) -> (usize, Vec<Vec<GraphicPiece>>) {
    let required = if show_placeholders {
        true
    } else {
        yesish(&draft.validation.required_input)
    };
    let label = if required {
        " REQUIRED "
    } else {
        " OPTIONAL "
    };
    let min_length = if show_placeholders {
        "1"
    } else {
        draft.validation.min_length_input.trim()
    };
    let value_line = if min_length.is_empty() {
        " value present".to_string()
    } else {
        format!(" min {}", min_length)
    };

    (
        18,
        vec![
            vec![
                piece("░", mask_bar_style),
                piece(label, mask_style),
                piece("░", mask_bar_style),
            ],
            vec![piece("███", input_bar_style), piece(&value_line, text_style)],
        ],
    )
}

fn length_graphic(
    draft: &AddValidationRuleState,
    input_style: Style,
    error_style: Style,
    safe_bar_style: Style,
    error_bar_style: Style,
    show_placeholders: bool,
) -> (usize, Vec<Vec<GraphicPiece>>) {
    let min = if show_placeholders {
        Some(1)
    } else {
        parse_limit(&draft.validation.min_length_input)
    };
    let max = if show_placeholders {
        Some(10)
    } else {
        parse_limit(&draft.validation.max_length_input)
    };
    let unit = count_mode_suffix(&draft.validation.count_mode_input);

    let row = if min.is_none() && max.is_none() {
        vec![piece("████████████████", safe_bar_style)]
    } else {
        length_range_bar(min, max, safe_bar_style, error_bar_style)
    };
    let mut labels = Vec::new();
    if let Some(min) = min {
        labels.push(piece(&format!("min {}{}", min, unit), error_style));
    }
    if let Some(max) = max {
        if !labels.is_empty() {
            labels.push(piece(" ", input_style));
        }
        labels.push(piece(&format!("max {}{}", max, unit), error_style));
    }

    let rows = if labels.is_empty() {
        vec![row]
    } else {
        vec![row, labels]
    };

    (18, rows)
}

fn character_graphic(
    draft: &AddValidationRuleState,
    input_style: Style,
    _mask_style: Style,
    error_style: Style,
    show_placeholders: bool,
) -> (usize, Vec<Vec<GraphicPiece>>) {
    if !show_placeholders && draft.validation.character_rule_input.is_empty() {
        return (18, vec![Vec::new()]);
    }

    let rule = draft.validation.character_rule_input.trim();
    let label = if rule.is_empty() { "alphanumeric".to_string() } else { rule.to_string() };
    let width = 14.max(label.len() + 4);

    (
        width,
        vec![vec![
            piece("1", input_style),
            piece("2", input_style),
            piece("3", input_style),
            piece("A", error_style),
        ]],
    )
}

fn allowed_values_graphic(
    draft: &AddValidationRuleState,
    input_style: Style,
    mask_style: Style,
    show_placeholders: bool,
) -> (usize, Vec<Vec<GraphicPiece>>) {
    let mut row = Vec::new();
    for value in allowed_values(draft, show_placeholders).iter().take(3) {
        row.push(piece(&format!("[{}] ", value), input_style));
    }
    if !row.is_empty() || show_placeholders {
        row.push(piece("░other░", mask_style));
    }

    (22, vec![row])
}

fn formatter_graphic(
    draft: &AddValidationRuleState,
    input_style: Style,
    mask_style: Style,
    mask_bar_style: Style,
    show_placeholders: bool,
) -> (usize, Vec<Vec<GraphicPiece>>) {
    let formatter = display_or_optional(&draft.validation.formatter_type_input, show_placeholders, "none");
    let mut row = vec![piece("5551234567", input_style)];
    if let Some(formatter) = formatter {
        row.push(piece(" ", mask_style));
        row.push(piece("░", mask_bar_style));
        row.push(piece(&formatter, mask_style));
        row.push(piece("░", mask_bar_style));
    }

    (
        22,
        vec![row],
    )
}

fn external_graphic(
    draft: &AddValidationRuleState,
    input_bar_style: Style,
    mask_style: Style,
    mask_bar_style: Style,
    warn_bar_style: Style,
    show_placeholders: bool,
) -> (usize, Vec<Vec<GraphicPiece>>) {
    let enabled = if show_placeholders || yesish(&draft.validation.external_validation_input) {
        "checking"
    } else {
        "local only"
    };

    (
        18,
        vec![vec![
            piece("███", input_bar_style),
            piece(" ", mask_style),
            piece("░", mask_bar_style),
            piece(enabled, mask_style),
            piece("░", mask_bar_style),
            piece(" ", mask_style),
            piece("▓", warn_bar_style),
        ]],
    )
}

fn dynamic_example_lines(
    theme: &Theme,
    visual_kind: RuleVisualKind,
    draft: &AddValidationRuleState,
    show_placeholders: bool,
) -> Vec<Line<'static>> {
    let result_style = Style::default().fg(Color::Rgb(255, 105, 180));
    let label_style = Style::default().fg(theme.accent);
    let input_style = Style::default().fg(theme.fg);
    let arrow_style = Style::default().fg(theme.secondary);

    dynamic_examples(visual_kind, draft, show_placeholders)
        .into_iter()
        .map(|(label, input, result)| {
            Line::from(vec![
                Span::styled(format!("{}  ", label), label_style),
                Span::styled(input, input_style),
                Span::styled(" -> ", arrow_style),
                Span::styled(result, result_style),
            ])
        })
        .collect()
}

fn dynamic_examples(
    visual_kind: RuleVisualKind,
    draft: &AddValidationRuleState,
    show_placeholders: bool,
) -> Vec<(String, String, String)> {
    match visual_kind {
        RuleVisualKind::Required => {
            let min = if show_placeholders {
                Some(1)
            } else {
                parse_limit(&draft.validation.min_length_input)
            };
            if !show_placeholders
                && draft.validation.required_input.trim().is_empty()
                && min.is_none()
            {
                return Vec::new();
            }
            let mut result = vec![
                (
                    "Empty".to_string(),
                    "<empty>".to_string(),
                    if yesish(&draft.validation.required_input) {
                        "blocked: required".to_string()
                    } else {
                        "passes".to_string()
                    },
                ),
            ];
            if let Some(min) = min {
                result.push((
                    "At min".to_string(),
                    sample_text(min),
                    "passes".to_string(),
                ));
            }
            result
        }
        RuleVisualKind::Length => {
            let min = if show_placeholders {
                Some(1)
            } else {
                parse_limit(&draft.validation.min_length_input)
            };
            let max = if show_placeholders {
                Some(10)
            } else {
                parse_limit(&draft.validation.max_length_input)
            };
            let unit = count_mode_suffix(&draft.validation.count_mode_input);
            let mut result = Vec::new();

            if let Some(min) = min {
                let fail_len = min.saturating_sub(1);
                result.push((
                    "Too short".to_string(),
                    sample_text(fail_len),
                    format!("fails below {}{}", min, unit),
                ));
                result.push((
                    "At min".to_string(),
                    sample_text(min),
                    "passes".to_string(),
                ));
                result.push((
                    "Above min".to_string(),
                    sample_text(min.saturating_add(1)),
                    "passes".to_string(),
                ));
            }
            if let Some(max) = max {
                if Some(max) != min {
                    result.push((
                        "At max".to_string(),
                        sample_text(max),
                        "passes".to_string(),
                    ));
                }
                result.push((
                    "Too long".to_string(),
                    sample_text(max.saturating_add(1)),
                    format!("fails above {}{}", max, unit),
                ));
            }

            result
        }
        RuleVisualKind::Character => {
            let Some(rule) =
                display_or_optional(&draft.validation.character_rule_input, show_placeholders, "none")
            else {
                return Vec::new();
            };
            let scope =
                display_or_optional(&draft.validation.rule_scope_input, show_placeholders, "all_chars")
                    .unwrap_or_default();
            character_examples(&rule, &scope, &draft.validation.rule_value_input)
        }
        RuleVisualKind::AllowedValues => {
            let values = allowed_values(draft, show_placeholders);
            if values.is_empty() {
                return Vec::new();
            }
            let mut result = values
                .iter()
                .take(4)
                .map(|value| ("Allowed".to_string(), value.clone(), "passes".to_string()))
                .collect::<Vec<_>>();
            result.push((
                "Other".to_string(),
                "other".to_string(),
                "blocked: not allowed".to_string(),
            ));
            if yesish(&draft.validation.allow_empty_input) {
                result.push(("Empty".to_string(), "<empty>".to_string(), "passes".to_string()));
            } else {
                result.push((
                    "Empty".to_string(),
                    "<empty>".to_string(),
                    "blocked".to_string(),
                ));
            }
            result
        }
        RuleVisualKind::Mask => {
            let pattern = mask_pattern(draft, show_placeholders);
            if pattern.is_empty() {
                return Vec::new();
            }
            let input_char = mask_input_char(draft, show_placeholders);
            let sample = sample_for_mask(&pattern, input_char);
            let rendered = apply_mask(&pattern, input_char, &sample);
            let short = sample
                .chars()
                .take(sample.chars().count().saturating_sub(1))
                .collect::<String>();
            let overflow = format!("{}9", sample);
            vec![
                ("Mask".to_string(), pattern, format!("slot '{}'", input_char)),
                ("Fits".to_string(), sample, rendered),
                ("Short".to_string(), short, "incomplete display".to_string()),
                ("Overflow".to_string(), overflow, "extra input ignored".to_string()),
            ]
        }
        RuleVisualKind::Formatter => {
            let Some(formatter) =
                display_or_optional(&draft.validation.formatter_type_input, show_placeholders, "none")
            else {
                return Vec::new();
            };
            let options = draft.validation.formatter_options_input.trim();
            let mut result = formatter_examples(&formatter);
            result.push((
                "Options".to_string(),
                if options.is_empty() {
                    "{}".to_string()
                } else {
                    options.to_string()
                },
                "passed to formatter".to_string(),
            ));
            result
        }
        RuleVisualKind::External => {
            if !show_placeholders && draft.validation.external_validation_input.trim().is_empty() {
                return Vec::new();
            }
            let enabled = yesish(&draft.validation.external_validation_input);
            let mut result = vec![
                (
                    "Check".to_string(),
                    "SK1234567890".to_string(),
                    if enabled {
                        "pending external check".to_string()
                    } else {
                        "external check disabled".to_string()
                    },
                ),
                (
                    "Result".to_string(),
                    "service response".to_string(),
                    "updates field state".to_string(),
                ),
            ];
            if enabled {
                result.push((
                    "Unavailable".to_string(),
                    "network timeout".to_string(),
                    "stays pending".to_string(),
                ));
                result.push((
                    "Rejected".to_string(),
                    "service error".to_string(),
                    "blocked".to_string(),
                ));
            }
            result
        }
    }
}

fn render_separator(f: &mut Frame, area: Rect, theme: &Theme) {
    if area.width == 0 {
        return;
    }

    let label = "──Examples";
    let label_width = label.chars().count();
    let line = if area.width as usize <= label_width {
        label.chars().take(area.width as usize).collect::<String>()
    } else {
        format!("{}{}", label, "─".repeat(area.width as usize - label_width))
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            line,
            Style::default().fg(theme.secondary),
        ))),
        area,
    );
}

fn piece(text: &str, style: Style) -> GraphicPiece {
    GraphicPiece {
        text: text.to_string(),
        style,
    }
}

fn pieces_width(rows: &[Vec<GraphicPiece>]) -> usize {
    rows.iter()
        .map(|row| row.iter().map(|piece| piece.text.chars().count()).sum())
        .max()
        .unwrap_or(0)
}

fn boxed_lines(width: usize, rows: Vec<Vec<GraphicPiece>>, border_style: Style) -> Vec<Line<'static>> {
    let border_line = "─".repeat(width);
    let mut lines = vec![Line::from(Span::styled(
        format!("╭{}╮", border_line),
        border_style,
    ))];

    for row in rows {
        let mut spans = vec![Span::styled("│", border_style)];
        let row_width = row.iter().map(|piece| piece.text.chars().count()).sum::<usize>();
        spans.extend(
            row.into_iter()
                .map(|piece| Span::styled(piece.text, piece.style)),
        );
        if row_width < width {
            spans.push(Span::styled(" ".repeat(width - row_width), border_style));
        }
        spans.push(Span::styled("│", border_style));
        lines.push(Line::from(spans));
    }

    lines.push(Line::from(Span::styled(
        format!("╰{}╯", border_line),
        border_style,
    )));
    lines
}

fn boxed_lines_with_title(
    width: usize,
    rows: Vec<Vec<GraphicPiece>>,
    border_style: Style,
    title: &str,
) -> Vec<Line<'static>> {
    let content_width = width.saturating_sub(title.len() + 2);
    let left_dashes = "─".repeat(content_width / 2);
    let right_dashes = "─".repeat(width - title.len() - 2 - content_width / 2);

    let mut lines = vec![Line::from(vec![
        Span::styled("╭", border_style),
        Span::styled(left_dashes, border_style),
        Span::styled(format!(" {} ", title), border_style),
        Span::styled(right_dashes, border_style),
        Span::styled("╮", border_style),
    ])];

    for row in rows {
        let mut spans = vec![Span::styled("│", border_style)];
        let row_width = row.iter().map(|piece| piece.text.chars().count()).sum::<usize>();
        spans.extend(
            row.into_iter()
                .map(|piece| Span::styled(piece.text, piece.style)),
        );
        if row_width < width {
            spans.push(Span::styled(" ".repeat(width - row_width), border_style));
        }
        spans.push(Span::styled("│", border_style));
        lines.push(Line::from(spans));
    }

    lines.push(Line::from(Span::styled(
        format!("╰{}╯", "─".repeat(width)),
        border_style,
    )));
    lines
}

fn mask_graphic_pieces(
    mask_pattern: &str,
    input_char: char,
    slot_bar_style: Style,
    mask_bar_style: Style,
    mask_style: Style,
) -> Vec<GraphicPiece> {
    mask_pattern
        .chars()
        .map(|pattern_char| {
            let (symbol, style) = if pattern_char == input_char {
                ("█".to_string(), slot_bar_style)
            } else if pattern_char == ' ' {
                ("░".to_string(), mask_bar_style)
            } else {
                (pattern_char.to_string(), mask_style)
            };
            GraphicPiece {
                text: symbol,
                style,
            }
        })
        .collect()
}

fn display_or_optional(value: &str, show_placeholder: bool, fallback: &str) -> Option<String> {
    let trimmed = value.trim();
    if !trimmed.is_empty() {
        Some(trimmed.to_string())
    } else if show_placeholder {
        Some(fallback.to_string())
    } else {
        None
    }
}

fn yesish(value: &str) -> bool {
    matches!(
        value.trim().to_lowercase().as_str(),
        "yes" | "true" | "1" | "y"
    )
}

fn count_mode_suffix(value: &str) -> String {
    match value.trim() {
        "bytes" => " bytes".to_string(),
        "display_width" => " wide".to_string(),
        _ => String::new(),
    }
}

fn parse_limit(value: &str) -> Option<usize> {
    value.trim().parse::<usize>().ok().filter(|limit| *limit > 0)
}

fn length_range_bar(
    min: Option<usize>,
    max: Option<usize>,
    safe_bar_style: Style,
    error_bar_style: Style,
) -> Vec<GraphicPiece> {
    const WIDTH: usize = 16;

    let red_start = max.unwrap_or(WIDTH).min(WIDTH);
    let min_count = min.unwrap_or(0).min(red_start);
    let valid_count = red_start.saturating_sub(min_count);
    let overflow_count = if max.is_some() {
        WIDTH.saturating_sub(red_start)
    } else {
        0
    };
    let tail_count = WIDTH.saturating_sub(min_count + valid_count + overflow_count);

    let mut row = Vec::new();
    if min_count > 0 {
        row.push(piece(&"█".repeat(min_count), error_bar_style));
    }
    if valid_count > 0 {
        row.push(piece(&"█".repeat(valid_count), safe_bar_style));
    }
    if overflow_count > 0 {
        row.push(piece(&"█".repeat(overflow_count), error_bar_style));
    }
    if tail_count > 0 {
        row.push(piece(&"█".repeat(tail_count), safe_bar_style));
    }

    row
}

fn allowed_values(draft: &AddValidationRuleState, show_placeholders: bool) -> Vec<String> {
    let values = draft
        .validation
        .allowed_values_input
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToString::to_string)
        .collect::<Vec<_>>();

    if values.is_empty() && show_placeholders {
        vec!["value_a".to_string(), "value_b".to_string()]
    } else {
        values
    }
}

fn mask_pattern(draft: &AddValidationRuleState, show_placeholders: bool) -> String {
    display_or_optional(
        &draft.validation.mask_pattern_input,
        show_placeholders,
        "(###) ###-####",
    )
    .unwrap_or_default()
}

fn mask_input_char(draft: &AddValidationRuleState, show_placeholders: bool) -> char {
    let fallback = if show_placeholders { '#' } else { '\0' };
    draft
        .validation
        .mask_input_char_input
        .trim()
        .chars()
        .next()
        .unwrap_or(fallback)
}

fn sample_for_mask(pattern: &str, input_char: char) -> String {
    let slots = pattern.chars().filter(|ch| *ch == input_char).count();
    "1234567890".chars().cycle().take(slots).collect()
}

fn apply_mask(pattern: &str, input_char: char, sample: &str) -> String {
    let mut input = sample.chars();
    pattern
        .chars()
        .map(|ch| {
            if ch == input_char {
                input.next().unwrap_or(input_char)
            } else {
                ch
            }
        })
        .collect()
}

fn sample_text(len: usize) -> String {
    if len == 0 {
        return "<empty>".to_string();
    }

    "abcdefghij".chars().cycle().take(len.min(18)).collect()
}

fn character_examples(rule: &str, scope: &str, value: &str) -> Vec<(String, String, String)> {
    let value = value.trim();
    match rule {
        "numeric" => vec![
            ("Pass".to_string(), "12345".to_string(), "all digits".to_string()),
            ("Fail".to_string(), "123A5".to_string(), "A is blocked".to_string()),
        ],
        "alphabetic" => vec![
            ("Pass".to_string(), "Invoice".to_string(), "letters only".to_string()),
            ("Fail".to_string(), "Invoice7".to_string(), "7 is blocked".to_string()),
        ],
        "alphanumeric" => vec![
            ("Pass".to_string(), "A123".to_string(), "letters and digits".to_string()),
            ("Fail".to_string(), "A-123".to_string(), "- is blocked".to_string()),
        ],
        "exact" => {
            let exact = value.chars().next().unwrap_or('X');
            vec![
                ("Pass".to_string(), exact.to_string(), "exact match".to_string()),
                ("Fail".to_string(), "A".to_string(), format!("needs {}", exact)),
            ]
        }
        "one_of" => {
            let allowed = value
                .split(',')
                .map(str::trim)
                .find(|item| !item.is_empty())
                .unwrap_or("A");
            vec![
                ("Pass".to_string(), allowed.to_string(), "listed value".to_string()),
                ("Fail".to_string(), "Z".to_string(), "not listed".to_string()),
            ]
        }
        "regex" => {
            let pattern = if value.is_empty() { "^[A-Z]+$" } else { value };
            vec![
                ("Pass".to_string(), "ABC".to_string(), format!("matches {}", pattern)),
                ("Fail".to_string(), "abc".to_string(), "outside pattern".to_string()),
            ]
        }
        _ => vec![
            ("Pass".to_string(), "12345".to_string(), format!("checked at {}", scope)),
            ("Fail".to_string(), "12A45".to_string(), "outside rule".to_string()),
        ],
    }
}

fn formatter_examples(formatter: &str) -> Vec<(String, String, String)> {
    match formatter {
        "PhoneFormatter" => vec![
            ("Raw".to_string(), "5551234567".to_string(), "(555) 123-4567".to_string()),
            ("Short".to_string(), "555123".to_string(), "partial phone".to_string()),
            ("Extra".to_string(), "555123456789".to_string(), "keeps extra input".to_string()),
        ],
        "DateFormatter" => vec![
            ("Raw".to_string(), "20260508".to_string(), "2026/05/08".to_string()),
            ("Short".to_string(), "202605".to_string(), "partial date".to_string()),
            ("Bad".to_string(), "2026AA08".to_string(), "not formatted".to_string()),
        ],
        "CreditCardFormatter" => vec![
            ("Raw".to_string(), "4242424242424242".to_string(), "4242 4242 4242 4242".to_string()),
            ("Short".to_string(), "42424242".to_string(), "4242 4242".to_string()),
            ("Extra".to_string(), "424242424242424299".to_string(), "keeps extra input".to_string()),
        ],
        "PSCFormatter" => vec![
            ("Raw".to_string(), "12345".to_string(), "123 45".to_string()),
            ("Short".to_string(), "1234".to_string(), "partial PSC".to_string()),
            ("Extra".to_string(), "123456".to_string(), "keeps extra input".to_string()),
        ],
        _ => vec![(
            "Formatter".to_string(),
            formatter.to_string(),
            "applied on display".to_string(),
        )],
    }
}

fn render_buttons(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationRulePageState,
    focus_query: &FocusQuery,
) {
    let buttons = state.visible_buttons();
    let mut constraints = Vec::with_capacity(buttons.len() + 1);
    for button in &buttons {
        let width = AddValidationRulePageState::button_label(*button).len() as u16 + 4;
        constraints.push(Constraint::Length(width.max(12)));
    }
    constraints.push(Constraint::Min(0));

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    for (index, button) in buttons.iter().enumerate() {
        render_button(
            f,
            button_chunks[index],
            AddValidationRulePageState::button_label(*button),
            focus_query.is_focused(&FocusTarget::Button(button.index())),
            theme,
        );
    }
}

fn render_button(f: &mut Frame, area: Rect, label: &str, focused: bool, theme: &Theme) {
    let border_style = if focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let text_style = if focused {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.secondary)
    };

    f.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .style(text_style)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(border_style),
            ),
        area,
    );
}
