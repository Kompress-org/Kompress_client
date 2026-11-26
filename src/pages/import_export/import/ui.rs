use crate::components::{Pane, render_button};
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::import_export::import::state::{ImportButton, ImportPageState};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table, Wrap},
};
use tui_pages::canvas::{render_canvas, render_canvas_without_cursor};

pub fn render_import(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    page: &mut ImportPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let block = Block::default()
        .title(format!(" {} ", crate::tr!("import-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg)
        .style(theme.app_bg);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(if page.can_export_head() {
            vec![
                Constraint::Length(2),
                Constraint::Length(4),
                Constraint::Min(8),
                Constraint::Length(5),
                Constraint::Length(3),
            ]
        } else {
            vec![
                Constraint::Length(8),
                Constraint::Min(8),
                Constraint::Length(5),
                Constraint::Length(3),
            ]
        })
        .split(inner);

    let (input_area, preview_area, progress_area, buttons_area) = if page.can_export_head() {
        render_target_summary(f, chunks[0], theme, page);
        (chunks[1], chunks[2], chunks[3], chunks[4])
    } else {
        (chunks[0], chunks[1], chunks[2], chunks[3])
    };

    let input_rect = if focus_query.is_on_canvas() {
        render_canvas(f, input_area, &page.editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, input_area, &page.editor, &theme.styles)
    };
    render_preview(f, preview_area, theme, page);
    render_progress(f, progress_area, theme, page);
    render_buttons(f, buttons_area, theme, focus_query, page.can_export_head());

    if page.editor.mode() == tui_pages::canvas::AppMode::Ins {
        input_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}

fn render_target_summary(f: &mut Frame, area: Rect, theme: &Theme, page: &ImportPageState) {
    let state = page.state();
    let mut spans = vec![
        Span::styled("Profile: ", theme.muted),
        Span::styled(&state.target_profile, theme.text),
    ];
    if !state.target_table.trim().is_empty() {
        spans.push(Span::raw("  "));
        spans.push(Span::styled("Tables: ", theme.muted));
        spans.push(Span::styled(&state.target_table, theme.text));
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).wrap(Wrap { trim: true }),
        area,
    );
}

fn render_preview(f: &mut Frame, area: Rect, theme: &Theme, page: &ImportPageState) {
    let preview = &page.state().preview;
    let block = Pane::new(crate::tr!("import-csv-header-title")).block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    if preview.headers.is_empty()
        && preview.table_headers.is_empty()
        && preview.profile_header.is_empty()
    {
        f.render_widget(
            Paragraph::new(crate::tr!("import-no-header"))
                .style(theme.muted)
                .alignment(Alignment::Center),
            inner,
        );
        return;
    }

    let mut rows = Vec::new();
    if !preview.profile_header.is_empty() {
        rows.push(Row::new(
            preview
                .profile_header
                .iter()
                .map(|header| Cell::from(header.clone()))
                .collect::<Vec<_>>(),
        ));
    }
    if !preview.table_headers.is_empty() {
        rows.push(Row::new(
            preview
                .table_headers
                .iter()
                .map(|header| Cell::from(header.clone()))
                .collect::<Vec<_>>(),
        ));
    }
    rows.push(Row::new(
        preview
            .headers
            .iter()
            .map(|header| Cell::from(header.clone()))
            .collect::<Vec<_>>(),
    ));
    for row in &preview.rows {
        rows.push(Row::new(
            row.iter()
                .map(|value| Cell::from(value.clone()))
                .collect::<Vec<_>>(),
        ));
    }

    let column_count = preview
        .headers
        .len()
        .max(preview.table_headers.len())
        .max(preview.profile_header.len());
    let widths = std::iter::repeat_n(Constraint::Min(12), column_count).collect::<Vec<_>>();
    let table = Table::new(rows, widths)
        .style(theme.text)
        .header(Row::new(vec![Cell::from(crate::tr!(
            "import-csv-headers-row"
        ))]));
    f.render_widget(table, inner);
}

fn render_progress(f: &mut Frame, area: Rect, theme: &Theme, page: &ImportPageState) {
    let state = page.state();
    let progress = &state.progress;
    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                format!("{} ", crate::tr!("import-progress-status")),
                theme.muted,
            ),
            Span::styled(state.status_message.lines().next().unwrap_or_default(), theme.text),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{} ", crate::tr!("import-progress-rows")),
                theme.muted,
            ),
            Span::styled(progress.rows_imported.to_string(), theme.text),
            Span::raw("  "),
            Span::styled(
                format!("{} ", crate::tr!("import-progress-inserted")),
                theme.muted,
            ),
            Span::styled(progress.inserted_ids_count.to_string(), theme.text),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{} ", crate::tr!("import-progress-last-id")),
                theme.muted,
            ),
            Span::styled(&progress.last_source_primary_key, theme.text),
        ]),
    ];
    if !progress.last_error.is_empty() {
        lines.push(Line::from(Span::styled(
            crate::tr!("import-progress-last-error"), theme.muted,
        )));
        lines.extend(progress.last_error.lines().map(|line| {
            Line::from(Span::styled(line, theme.text))
        }));
    }
    let status = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(Pane::new(crate::tr!("import-progress-title")).block(theme));
    f.render_widget(status, area);
}

fn render_buttons(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    focus_query: &FocusQuery,
    can_export_head: bool,
) {
    let mut buttons = vec![(ImportButton::Preview, crate::tr!("common-preview"))];
    if can_export_head {
        buttons.push((ImportButton::ExportHead, crate::tr!("button-export-head")));
    }
    buttons.push((ImportButton::Import, crate::tr!("common-import")));
    buttons.push((ImportButton::Cancel, crate::tr!("common-cancel")));
    let button_count = buttons.len();
    let constraints = std::iter::repeat_n(
        Constraint::Percentage((100 / button_count) as u16),
        button_count,
    )
    .collect::<Vec<_>>();
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    for (index, (button, label)) in buttons.iter().enumerate() {
        let focused = focus_query.is_focused(&FocusTarget::Button((*button).into()));
        render_button(f, chunks[index], label, focused, theme);
    }
}
