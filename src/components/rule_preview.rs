use crate::components::Pane;
use crate::config::colors::themes::Theme;
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_rule_picker::data::{RuleTemplate, RuleVisualKind};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

pub fn render_rule_preview_panel(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    rule: &RuleTemplate,
    draft: &AddValidationRuleState,
    show_placeholders: bool,
) {
    let block = Pane::new(crate::tr!("validation-preview-title")).block(theme);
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
            theme.active_item.add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(rule.summary, theme.text)),
        Line::from(""),
    ];
    lines.extend(rule.details.iter().map(|detail| {
        Line::from(vec![
            Span::styled("- ", theme.muted),
            Span::styled(*detail, theme.text),
        ])
    }));

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), chunks[0]);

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
    let border_style = theme.muted;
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

    let (width, rows) = match visual_kind {
        RuleVisualKind::Required => required_graphic(
            draft,
            mask_style,
            input_bar_style,
            mask_bar_style,
            show_placeholders,
        ),
        RuleVisualKind::Length => {
            length_graphic(draft, input_bar_style, error_bar_style, show_placeholders)
        }
        RuleVisualKind::Character => character_graphic(
            draft,
            input_style,
            mask_style,
            error_style,
            show_placeholders,
        ),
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

    if matches!(visual_kind, RuleVisualKind::Character) {
        let label = if show_placeholders {
            "alphanumeric".to_string()
        } else {
            let rule = draft.validation.character_rule_input.trim();
            if rule.is_empty() {
                "alphanumeric".to_string()
            } else {
                rule.to_string()
            }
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
    show_placeholders: bool,
) -> (usize, Vec<Vec<GraphicPiece>>) {
    let required = if show_placeholders {
        true
    } else {
        yesish(&draft.validation.required_input)
    };
    let label = if required { " REQUIRED " } else { " OPTIONAL " };

    (
        30,
        vec![
            vec![
                piece("░", mask_bar_style),
                piece(label, mask_style),
                piece("░", mask_bar_style),
            ],
            vec![piece("████████████████████████████", input_bar_style)],
        ],
    )
}

fn length_graphic(
    draft: &AddValidationRuleState,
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

    let row = if min.is_none() && max.is_none() {
        vec![piece("████████████████████████████", safe_bar_style)]
    } else {
        length_range_bar(min, max, safe_bar_style, error_bar_style)
    };

    (30, vec![row])
}

fn character_graphic(
    draft: &AddValidationRuleState,
    input_style: Style,
    _mask_style: Style,
    error_style: Style,
    show_placeholders: bool,
) -> (usize, Vec<Vec<GraphicPiece>>) {
    if !show_placeholders && draft.validation.character_rule_input.is_empty() {
        return (30, vec![Vec::new()]);
    }

    let rule = draft.validation.character_rule_input.trim();
    let label = if rule.is_empty() {
        "alphanumeric".to_string()
    } else {
        rule.to_string()
    };
    let width = 30.max(label.len() + 4);

    (
        width,
        vec![vec![
            piece("1", input_style),
            piece("2", input_style),
            piece("3", input_style),
            piece("4", input_style),
            piece("5", input_style),
            piece("6", input_style),
            piece("A", error_style),
            piece("B", error_style),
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
    let label_style = theme.active_item;
    let input_style = theme.text;
    let arrow_style = theme.muted;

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
            let mut result = vec![(
                crate::tr!("rp-empty"),
                "<empty>".to_string(),
                if yesish(&draft.validation.required_input) {
                    crate::tr!("rp-blocked-required")
                } else {
                    crate::tr!("rp-passes")
                },
            )];
            if let Some(min) = min {
                result.push((
                    crate::tr!("rp-at-min"),
                    sample_text(min),
                    crate::tr!("rp-passes"),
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
                    crate::tr!("rp-too-short"),
                    sample_text(fail_len),
                    crate::tr!("rp-fails-below", "limit" => min.to_string(), "unit" => unit.to_string()),
                ));
                result.push((
                    crate::tr!("rp-at-min"),
                    sample_text(min),
                    crate::tr!("rp-passes"),
                ));
                result.push((
                    crate::tr!("rp-above-min"),
                    sample_text(min.saturating_add(1)),
                    crate::tr!("rp-passes"),
                ));
            }
            if let Some(max) = max {
                if Some(max) != min {
                    result.push((
                        crate::tr!("rp-at-max"),
                        sample_text(max),
                        crate::tr!("rp-passes"),
                    ));
                }
                result.push((
                    crate::tr!("rp-too-long"),
                    sample_text(max.saturating_add(1)),
                    crate::tr!("rp-fails-above", "limit" => max.to_string(), "unit" => unit.to_string()),
                ));
            }

            result
        }
        RuleVisualKind::Character => {
            let Some(rule) = display_or_optional(
                &draft.validation.character_rule_input,
                show_placeholders,
                "none",
            ) else {
                return Vec::new();
            };
            let scope = display_or_optional(
                &draft.validation.rule_scope_input,
                show_placeholders,
                "all_chars",
            )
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
                .map(|value| {
                    (
                        crate::tr!("rp-allowed"),
                        value.clone(),
                        crate::tr!("rp-passes"),
                    )
                })
                .collect::<Vec<_>>();
            result.push((
                crate::tr!("rp-other"),
                "other".to_string(),
                crate::tr!("rp-blocked-not-allowed"),
            ));
            if yesish(&draft.validation.allow_empty_input) {
                result.push((
                    crate::tr!("rp-empty"),
                    "<empty>".to_string(),
                    crate::tr!("rp-passes"),
                ));
            } else {
                result.push((
                    crate::tr!("rp-empty"),
                    "<empty>".to_string(),
                    crate::tr!("rp-blocked"),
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
                (
                    crate::tr!("rp-mask"),
                    pattern,
                    crate::tr!("rp-slot", "char" => input_char.to_string()),
                ),
                (crate::tr!("rp-fits"), sample, rendered),
                (
                    crate::tr!("rp-short"),
                    short,
                    crate::tr!("rp-incomplete-display"),
                ),
                (
                    crate::tr!("rp-overflow"),
                    overflow,
                    crate::tr!("rp-extra-input-ignored"),
                ),
            ]
        }
        RuleVisualKind::External => {
            if !show_placeholders && draft.validation.external_validation_input.trim().is_empty() {
                return Vec::new();
            }
            let enabled = yesish(&draft.validation.external_validation_input);
            let mut result = vec![
                (
                    crate::tr!("rp-check"),
                    "SK1234567890".to_string(),
                    if enabled {
                        crate::tr!("rp-pending-external")
                    } else {
                        crate::tr!("rp-external-disabled")
                    },
                ),
                (
                    crate::tr!("rp-result"),
                    "service response".to_string(),
                    crate::tr!("rp-updates-field"),
                ),
            ];
            if enabled {
                result.push((
                    crate::tr!("rp-unavailable"),
                    "network timeout".to_string(),
                    crate::tr!("rp-stays-pending"),
                ));
                result.push((
                    crate::tr!("rp-rejected"),
                    "service error".to_string(),
                    crate::tr!("rp-blocked"),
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
        Paragraph::new(Line::from(Span::styled(line, theme.muted))),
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

fn boxed_lines(
    width: usize,
    rows: Vec<Vec<GraphicPiece>>,
    border_style: Style,
) -> Vec<Line<'static>> {
    let border_line = "─".repeat(width);
    let mut lines = vec![Line::from(Span::styled(
        format!("╭{}╮", border_line),
        border_style,
    ))];

    for row in rows {
        let mut spans = vec![Span::styled("│", border_style)];
        let row_width = row
            .iter()
            .map(|piece| piece.text.chars().count())
            .sum::<usize>();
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
        let row_width = row
            .iter()
            .map(|piece| piece.text.chars().count())
            .sum::<usize>();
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
    value
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|limit| *limit > 0)
}

fn length_range_bar(
    min: Option<usize>,
    max: Option<usize>,
    safe_bar_style: Style,
    error_bar_style: Style,
) -> Vec<GraphicPiece> {
    const WIDTH: usize = 30;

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
            (
                crate::tr!("rp-pass"),
                "12345".to_string(),
                crate::tr!("rp-all-digits"),
            ),
            (
                crate::tr!("rp-fail"),
                "123A5".to_string(),
                crate::tr!("rp-a-blocked"),
            ),
        ],
        "alphabetic" => vec![
            (
                crate::tr!("rp-pass"),
                "Invoice".to_string(),
                crate::tr!("rp-letters-only"),
            ),
            (
                crate::tr!("rp-fail"),
                "Invoice7".to_string(),
                crate::tr!("rp-7-blocked"),
            ),
        ],
        "alphanumeric" => vec![
            (
                crate::tr!("rp-pass"),
                "A123".to_string(),
                crate::tr!("rp-letters-digits"),
            ),
            (
                crate::tr!("rp-fail"),
                "A-123".to_string(),
                crate::tr!("rp-dash-blocked"),
            ),
        ],
        "exact" => {
            let exact = value.chars().next().unwrap_or('X');
            vec![
                (
                    crate::tr!("rp-pass"),
                    exact.to_string(),
                    crate::tr!("rp-exact-match"),
                ),
                (
                    crate::tr!("rp-fail"),
                    "A".to_string(),
                    crate::tr!("rp-needs", "char" => exact.to_string()),
                ),
            ]
        }
        "one_of" => {
            let allowed = value
                .split(',')
                .map(str::trim)
                .find(|item| !item.is_empty())
                .unwrap_or("A");
            vec![
                (
                    crate::tr!("rp-pass"),
                    allowed.to_string(),
                    crate::tr!("rp-listed-value"),
                ),
                (
                    crate::tr!("rp-fail"),
                    "Z".to_string(),
                    crate::tr!("rp-not-listed"),
                ),
            ]
        }
        "regex" => {
            let pattern = if value.is_empty() { "^[A-Z]+$" } else { value };
            vec![
                (
                    crate::tr!("rp-pass"),
                    "ABC".to_string(),
                    crate::tr!("rp-matches", "pattern" => pattern.to_string()),
                ),
                (
                    crate::tr!("rp-fail"),
                    "abc".to_string(),
                    crate::tr!("rp-outside-pattern"),
                ),
            ]
        }
        _ => vec![
            (
                crate::tr!("rp-pass"),
                "12345".to_string(),
                crate::tr!("rp-checked-at", "scope" => scope.to_string()),
            ),
            (
                crate::tr!("rp-fail"),
                "12A45".to_string(),
                crate::tr!("rp-outside-rule"),
            ),
        ],
    }
}
