use super::state::{Key, PageState};
use crate::config::colors::themes::Theme;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    widgets::Paragraph,
};
use tui_pages::canvas::{
    CanvasDisplayOptions, DataProvider, render_canvas_with_options,
    render_canvas_with_options_without_cursor,
};

pub fn render(
    frame: &mut Frame,
    area: Rect,
    key: &Key,
    page: &PageState,
    theme: &Theme,
    focused: bool,
    focus: Option<&crate::focus_manager::FocusTarget>,
) {
    let height = (page.editor.data_provider().field_count() as u16)
        .saturating_mul(2)
        .saturating_add(2)
        .min(area.height / 2);
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(height),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .split(area);
    frame.render_widget(
        Paragraph::new(format!("{} / {}", key.0, page.description.raw.name)).style(theme.text),
        chunks[0],
    );
    let options = CanvasDisplayOptions {
        max_input_width: None,
        wrap_active_field: true,
        ..Default::default()
    };
    if focused {
        render_canvas_with_options(frame, chunks[1], &page.editor, &theme.styles, options);
    } else {
        render_canvas_with_options_without_cursor(
            frame,
            chunks[1],
            &page.editor,
            &theme.styles,
            options,
        );
    }
    let status = if page.preview.is_none() {
        crate::tr!("posting-template-missing-preview")
    } else if page.fresh(&page.request(key)) {
        crate::tr!("posting-template-save-again")
    } else {
        crate::tr!("posting-template-stale")
    };
    frame.render_widget(Paragraph::new(status).style(theme.muted), chunks[2]);
    if let Some((_, preview)) = &page.preview {
        preview.document.render_table_from(
            frame,
            chunks[3],
            theme,
            super::widgets::preview_row(focus),
        );
    }
}

pub fn render_list(
    frame: &mut Frame,
    area: Rect,
    profile: &str,
    list: &mut super::state::ListState,
    theme: &Theme,
    focus: &crate::focus_manager::FocusQuery,
) {
    if let Some(crate::focus_manager::FocusTarget::SectionItem { section, item }) = focus.current
        && section == super::state::LIST_SECTION
    {
        list.item = item;
    }
    list.table.select(list.template_id(list.item).map(|_| list.item));
    let [title, rows] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    frame.render_widget(Paragraph::new(profile).style(theme.text), title);
    if list.rows.is_empty() {
        frame.render_widget(Paragraph::new(crate::tr!("posting-template-none")).style(theme.muted), rows);
    } else {
        let table = ratatui::widgets::Table::new(
            list.rows.iter().map(|(_, name)| ratatui::widgets::Row::new(vec![name.as_str()])),
            [Constraint::Min(0)],
        ).style(theme.text).row_highlight_style(theme.selection);
        frame.render_stateful_widget(table, rows, &mut list.table);
    }
}
