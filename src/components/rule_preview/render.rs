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
            theme.text.add_modifier(Modifier::BOLD),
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
    let text_style = theme.app_bg.patch(theme.text);
    let border_style = theme.muted;
    let input_style = text_style
        .patch(theme.raw.try_get("diff.plus").unwrap_or(theme.success))
        .add_modifier(Modifier::BOLD);
    let mask_style = text_style
        .patch(theme.styles.info)
        .add_modifier(Modifier::BOLD);
    let warning_style = text_style
        .patch(theme.warning)
        .add_modifier(Modifier::BOLD);
    let error_style = text_style
        .patch(theme.error)
        .add_modifier(Modifier::BOLD);
    let input_bar_style = input_style.bg(input_style.fg.unwrap_or(Color::Reset));
    let mask_bar_style = mask_style.bg(mask_style.fg.unwrap_or(Color::Reset));
    let warn_bar_style = warning_style.bg(warning_style.fg.unwrap_or(Color::Reset));
    let error_bar_style = error_style.bg(error_style.fg.unwrap_or(Color::Reset));
    let filled_style = |style: Style| {
        let mut filled = Style::default().add_modifier(Modifier::BOLD);
        filled.fg = style.bg;
        filled.bg = style.fg;
        filled
    };
    let input_style = filled_style(input_style);
    let mask_style = filled_style(mask_style);
    let error_style = filled_style(error_style);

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
