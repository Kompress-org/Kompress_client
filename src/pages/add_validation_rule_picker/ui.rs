use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation_rule_picker::data::{RuleVisualKind, rule_templates};
use crate::pages::add_validation_rule_picker::state::{
    AddValidationRulePickerButton, AddValidationRulePickerPageState, RULE_MENU_SECTION,
};
use crate::state::app::state::AppState;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
};

pub fn render_add_validation_rule_picker(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationRulePickerPageState,
    focus_query: &FocusQuery,
) {
    state.sync_from_focus_query(focus_query);

    let main_block = Block::default()
        .title(" Add Rule ")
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
            Constraint::Length(2),
            Constraint::Min(12),
            Constraint::Length(3),
        ])
        .split(inner_area);

    let header = Paragraph::new(Line::from(Span::styled(
        format!("Selected rule: {}", state.state.selected_rule().name),
        Style::default().fg(theme.fg),
    )))
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(header, main_chunks[0]);

    let middle_chunks = if main_chunks[1].width >= 100 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(32), Constraint::Percentage(68)])
            .split(main_chunks[1])
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(10), Constraint::Min(10)])
            .split(main_chunks[1])
    };

    render_rule_menu(f, middle_chunks[0], theme, state, focus_query);
    render_live_form(f, middle_chunks[1], theme, state);
    render_bottom_button(f, main_chunks[2], theme, focus_query);
}

fn render_rule_menu(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationRulePickerPageState,
    focus_query: &FocusQuery,
) {
    let menu_has_focus = focus_query.is_focused(&FocusTarget::Section(RULE_MENU_SECTION))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem {
                section: RULE_MENU_SECTION,
                ..
            })
        );
    let block = Block::default()
        .title(" Rules ")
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
            let selected = index == state.state.selected_rule_index;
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
        &mut state.state.rule_list_state,
    );
}

fn render_live_form(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationRulePickerPageState,
) {
    let rule = state.state.selected_rule();
    let block = Block::default()
        .title(" Live Form ")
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

    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), chunks[0]);

    render_graphic_preview(f, chunks[1], theme, rule.visual_kind);

    let mask_pink = Color::Rgb(255, 105, 180);

    let example_lines = rule
        .examples
        .iter()
        .map(|example| {
            Line::from(vec![
                Span::styled(
                    format!("{}  ", example.label),
                    Style::default().fg(theme.accent),
                ),
                Span::styled(example.input, Style::default().fg(theme.fg)),
                Span::styled(" -> ", Style::default().fg(theme.secondary)),
                Span::styled(example.result, Style::default().fg(mask_pink)),
            ])
        })
        .collect::<Vec<_>>();

    let examples = Paragraph::new(example_lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title(" Examples ")
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme.secondary)),
        );

    f.render_widget(examples, chunks[2]);
}

#[derive(Clone)]
struct GraphicPiece {
    text: String,
    style: Style,
}

fn render_graphic_preview(f: &mut Frame, area: Rect, theme: &Theme, visual_kind: RuleVisualKind) {
    let block = Block::default()
        .title(" Preview ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.secondary));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let pink = Color::Rgb(255, 105, 180);
    let green = Color::Rgb(46, 204, 113);
    let yellow = Color::Rgb(245, 205, 80);
    let red = Color::Rgb(235, 95, 95);
    let border_style = Style::default().fg(theme.secondary);
    let input_style = Style::default().fg(green).add_modifier(Modifier::BOLD);
    let mask_style = Style::default().fg(pink).add_modifier(Modifier::BOLD);
    let warn_style = Style::default().fg(yellow).add_modifier(Modifier::BOLD);
    let error_style = Style::default().fg(red).add_modifier(Modifier::BOLD);
    let text_style = Style::default().fg(theme.fg);

    let (width, rows) = match visual_kind {
        RuleVisualKind::Required => (
            18,
            vec![
                vec![
                    piece("░", mask_style),
                    piece(" REQUIRED ", mask_style),
                    piece("░", mask_style),
                ],
                vec![
                    piece("███", input_style),
                    piece(" value present", text_style),
                ],
            ],
        ),
        RuleVisualKind::Length => (
            18,
            vec![vec![
                piece("▒▒", warn_style),
                piece("██████████", input_style),
                piece("▓▓", error_style),
            ]],
        ),
        RuleVisualKind::Character => (
            18,
            vec![vec![
                piece("123", input_style),
                piece("░", mask_style),
                piece("A", error_style),
                piece("░", mask_style),
                piece("456", input_style),
            ]],
        ),
        RuleVisualKind::AllowedValues => (
            22,
            vec![vec![
                piece("[paid]", input_style),
                piece(" [sent]", input_style),
                piece(" ░draft░", mask_style),
            ]],
        ),
        RuleVisualKind::Mask => (
            14,
            vec![mask_graphic_pieces(
                "(###) ###-####",
                '#',
                input_style,
                mask_style,
            )],
        ),
        RuleVisualKind::External => (
            18,
            vec![vec![
                piece("███", input_style),
                piece(" ░checking░ ", mask_style),
                piece("▓", warn_style),
            ]],
        ),
    };

    let graphic = Paragraph::new(boxed_lines(width, rows, border_style))
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: false });
    f.render_widget(graphic, inner);
}

fn piece(text: &str, style: Style) -> GraphicPiece {
    GraphicPiece {
        text: text.to_string(),
        style,
    }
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

fn mask_graphic_pieces(
    mask_pattern: &str,
    input_char: char,
    slot_style: Style,
    mask_style: Style,
) -> Vec<GraphicPiece> {
    mask_pattern
        .chars()
        .map(|pattern_char| {
            let (symbol, style) = if pattern_char == input_char {
                ("█".to_string(), slot_style)
            } else if pattern_char == ' ' {
                ("░".to_string(), mask_style)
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

fn render_bottom_button(f: &mut Frame, area: Rect, theme: &Theme, focus_query: &FocusQuery) {
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(12), Constraint::Min(0)])
        .split(area);

    let focused = focus_query.is_focused(&FocusTarget::Button(
        AddValidationRulePickerButton::Back.index(),
    ));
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
        Paragraph::new("Back")
            .alignment(Alignment::Center)
            .style(text_style)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(border_style),
            ),
        button_chunks[0],
    );
}
