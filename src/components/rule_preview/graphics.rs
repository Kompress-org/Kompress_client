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
