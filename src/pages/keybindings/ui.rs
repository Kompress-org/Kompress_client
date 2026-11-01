// src/pages/keybindings/ui.rs

use super::KeybindingsPageState;
use super::report::{Entry, KeybindingsReport, Row as ReportRow, Status};
use super::state::{HelpAction, Input, KEYBINDINGS_SECTION, KeysAction, ModeFilter, Toggle};
use crate::components::Pane;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn render_keybindings(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    report: &KeybindingsReport,
    state: &mut KeybindingsPageState,
    focus: &FocusQuery,
) {
    if let Some(FocusTarget::SectionItem { section, item }) = focus.current
        && section == KEYBINDINGS_SECTION
    {
        state.item = item;
    }
    state.clamp(report, None);
    if area.height == 0 {
        return;
    }

    let help_area = Rect::new(area.x, area.y + area.height - 1, area.width, 1);
    render_help(f, help_area, theme, report, state);

    let body = Rect::new(area.x, area.y, area.width, area.height - 1);
    let title = crate::tr!("keybindings-page-title-preset", "preset" => report.preset);
    let block = Pane::new(title).focused(true).block(theme);
    let inner = block.inner(body);
    f.render_widget(block, body);
    if inner.height == 0 {
        return;
    }

    let summary_area = Rect::new(inner.x, inner.y, inner.width, 1);
    let list_area = Rect::new(inner.x, inner.y + 1, inner.width, inner.height - 1);
    render_summary(f, summary_area, theme, report, state);
    if matches!(state.input, Input::Press(_)) {
        render_lookup(f, list_area, theme, report, state);
    } else {
        render_list(f, list_area, theme, report, state);
    }
}

fn render_summary(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    report: &KeybindingsReport,
    state: &KeybindingsPageState,
) {
    let searching = state.input == Input::Search;
    let has_query = searching || !state.query.is_empty();
    let mut left = if has_query {
        let cursor = if searching { "▏" } else { "" };
        crate::tr!("keybindings-page-query", "query" => format!("{}{cursor}", state.query))
    } else {
        let search_key = report
            .hints
            .iter()
            .find(|(action, _)| *action == HelpAction::Page(KeysAction::Search))
            .map_or("", |(_, key)| key.as_str());
        crate::tr!("keybindings-page-search-hint", "key" => search_key)
    };
    let filters = active_filters(state);
    if !filters.is_empty() {
        left.push_str(&format!("  {}", filters.join(" · ")));
    }

    let mut right = crate::tr!(
        "keybindings-page-count",
        "shown" => state.shown(report),
        "total" => report.rows.len()
    );
    if report.problems > 0 {
        let problems = crate::tr!("keybindings-page-problem-count", "count" => report.problems);
        right.push_str(&format!(" · {problems}"));
    }

    let width = area.width as usize;
    let right_limit = if width < 60 { width / 2 } else { width };
    let right = truncate(&right, right_limit);
    let left = truncate(&left, width.saturating_sub(right.width() + 1));
    let padding = width.saturating_sub(left.width() + right.width());
    let left_style = if has_query { theme.text } else { theme.muted };
    let line = Line::from(vec![
        Span::styled(left, left_style),
        Span::raw(" ".repeat(padding)),
        Span::styled(right, theme.text),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn active_filters(state: &KeybindingsPageState) -> Vec<String> {
    let mut filters = Vec::new();
    if state.problems == Toggle::On {
        filters.push(crate::tr!("keybindings-page-help-problems"));
    }
    if state.config == Toggle::On {
        filters.push(crate::tr!("keybindings-page-help-config"));
    }
    if let ModeFilter::Mode(mode) = &state.mode {
        filters.push(mode.to_string());
    }
    filters
}

fn render_lookup(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    report: &KeybindingsReport,
    state: &KeybindingsPageState,
) {
    let Input::Press(sequence) = &state.input else {
        return;
    };
    let keys = super::report::format_sequence(sequence);
    let mut lines = vec![crate::tr!("keybindings-page-lookup", "keys" => keys)];
    let matches = state.lookup(report);
    if matches.is_empty() {
        lines.push(crate::tr!("keybindings-page-empty"));
    }
    for (row, prefix) in matches {
        let prefix = if prefix { crate::tr!("keybindings-page-prefix") } else { String::new() };
        lines.push(crate::tr!(
            "keybindings-page-lookup-row",
            "mode" => row.mode.to_string(),
            "action" => row.name.clone(),
            "keys" => row.keys(),
            "source" => row.source_text(),
            "prefix" => prefix
        ));
    }
    let text = wrap_text(&lines.join("\n"), area.width as usize).join("\n");
    f.render_widget(Paragraph::new(text).style(theme.text), area);
}

fn render_list(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    report: &KeybindingsReport,
    state: &mut KeybindingsPageState,
) {
    let entries = state.visible(report);
    let selected = match entries.get(state.item) {
        Some(Entry::Row(index)) => report.rows.get(*index),
        _ => None,
    };
    let details = selected.map(|row| row.details(report)).unwrap_or_default();
    let wrapped = wrap_text(&details, area.width.saturating_sub(2) as usize);
    let detail_height = if details.is_empty() {
        0
    } else {
        (wrapped.len().saturating_add(2) as u16).min(area.height.saturating_sub(2))
    };
    let table_height = area.height.saturating_sub(detail_height);
    let table_area = Rect::new(area.x, area.y, area.width, table_height);

    if entries.is_empty() {
        let empty = Paragraph::new(crate::tr!("keybindings-page-empty")).style(theme.muted);
        f.render_widget(empty, table_area);
    } else {
        render_table(f, table_area, theme, report, state, &entries);
    }

    if let (Some(row), true) = (selected, detail_height > 0) {
        let detail_area = Rect::new(area.x, table_area.bottom(), area.width, detail_height);
        let widget = Paragraph::new(wrapped.join("\n"))
            .style(theme.text)
            .block(Pane::new(detail_title(row)).block(theme));
        f.render_widget(widget, detail_area);
    }
}

fn render_table(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    report: &KeybindingsReport,
    state: &mut KeybindingsPageState,
    entries: &[Entry],
) {
    state.table.select(Some(state.item));
    // Keep the group's heading on screen when moving onto its first row.
    if state.item > 0 && matches!(entries.get(state.item - 1), Some(Entry::Heading { .. })) {
        *state.table.offset_mut() = state.item - 1;
    }
    let rows = entries.iter().map(|entry| match entry {
        Entry::Heading { group, count } => {
            let open = state.active() || !state.folded.contains(group);
            let marker = if open { "▾" } else { "▸" };
            let heading = format!("{marker} {} ({count})", group.title());
            Row::new(vec![Cell::from(heading).style(theme.text.add_modifier(Modifier::BOLD))])
        }
        Entry::Row(index) => binding_row(theme, &report.rows[*index]),
    });
    let widths = [
        Constraint::Percentage(34),
        Constraint::Percentage(27),
        Constraint::Percentage(18),
        Constraint::Percentage(21),
    ];
    let table = Table::new(rows, widths)
        .column_spacing(1)
        .row_highlight_style(theme.selection)
        .highlight_symbol("> ");
    f.render_stateful_widget(table, area, &mut state.table);
}

fn binding_row<'a>(theme: &Theme, row: &ReportRow) -> Row<'a> {
    let status = if row.invalid {
        crate::tr!("keybindings-page-invalid-status")
    } else {
        match row.status {
            Status::Ok => String::new(),
            Status::Conflict => crate::tr!("keybindings-page-conflict"),
            Status::Shadowed => crate::tr!("keybindings-page-shadowed"),
        }
    };
    let status_style = if row.problem().is_some() { theme.error } else { theme.warning };
    Row::new(vec![
        Cell::from(format!("  {}", row.name)),
        Cell::from(row.keys()),
        Cell::from(row.source_text()).style(theme.muted),
        Cell::from(status).style(status_style),
    ])
}

/// The section and line for a key in the config. A key that is not in the
/// config must not claim a section.
fn detail_title(row: &ReportRow) -> String {
    match &row.location {
        Some(location) => crate::tr!(
            "keybindings-page-location",
            "section" => location.section.clone(),
            "line" => location.line
        ),
        None if row.invalid => crate::tr!("keybindings-page-invalid-group"),
        None => row.source_text(),
    }
}

fn render_help(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    report: &KeybindingsReport,
    state: &KeybindingsPageState,
) {
    let help = match state.input {
        Input::Press(_) => crate::tr!("keybindings-page-press-help"),
        Input::Search => crate::tr!("keybindings-page-search-help"),
        Input::List => {
            let separator = if area.width < 90 { " " } else { "  " };
            report
                .hints
                .iter()
                .filter(|(action, _)| *action != HelpAction::Page(KeysAction::Clear) || state.active())
                .map(|(action, key)| format!("{key} {}", action.label()))
                .collect::<Vec<_>>()
                .join(separator)
        }
    };
    f.render_widget(Paragraph::new(help).style(theme.muted), area);
}

fn truncate(text: &str, width: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= width
        })
        .collect()
}

fn wrap_text(text: &str, width: usize) -> Vec<String> {
    if width == 0 || text.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut used = 0;
        for word in paragraph.split_whitespace() {
            if used > 0 && used + 1 + word.width() > width {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            if used > 0 {
                line.push(' ');
                used += 1;
            }
            for c in word.chars() {
                let size = c.width().unwrap_or(0);
                if used + size > width && !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    used = 0;
                }
                line.push(c);
                used += size;
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn draw(terminal: &mut Terminal<TestBackend>, report: &KeybindingsReport, state: &mut KeybindingsPageState) {
        terminal
            .draw(|frame| {
                let focus = FocusQuery { current: None };
                render_keybindings(frame, frame.area(), &Theme::default(), report, state, &focus);
            })
            .unwrap();
    }

    #[test]
    fn renders_small_terminals_and_preserves_the_help_line() {
        let source = "[keybindings.common]\nsave=['ctrl+y']\nquit=['ctrl+y']";
        let report = KeybindingsReport::build(&toml::from_str(source).unwrap(), source, "");
        for (width, height) in [(0, 0), (1, 1), (12, 3), (25, 8), (80, 24)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut state = KeybindingsPageState::default();
            state.query = "save".into();
            state.item = state
                .visible(&report)
                .iter()
                .position(|entry| matches!(entry, Entry::Row(_)))
                .unwrap();
            draw(&mut terminal, &report, &mut state);
            if width == 80 {
                let buffer = terminal.backend().buffer();
                let footer: String = (0..width).map(|x| buffer[(x, height - 1)].symbol()).collect();
                assert!(footer.contains("search"));
                assert!(footer.contains("clear"));
            }
            state.input = Input::Press(tui_pages::parse_binding("space"));
            draw(&mut terminal, &report, &mut state);
        }
    }

    #[test]
    fn a_key_outside_the_config_claims_no_section() {
        let report = KeybindingsReport::build(&toml::from_str("").unwrap(), "", "");
        let row = report.rows.iter().find(|row| !row.invalid).unwrap();
        assert_eq!(detail_title(row), row.source_text());
        assert!(!detail_title(row).contains("keybindings"));
    }

    #[test]
    fn wrapping_handles_long_words_and_unicode_without_losing_text() {
        let text = "A long sentence with averylongword and žluťoučký kůň.";
        let lines = wrap_text(text, 10);
        assert!(lines.iter().all(|line| line.width() <= 10));
        assert_eq!(lines.concat().replace(' ', ""), text.replace(' ', ""));
    }
}
