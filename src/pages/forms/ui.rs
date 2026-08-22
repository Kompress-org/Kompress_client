// src/pages/forms/ui.rs
use crate::config::colors::themes::Theme;
use crate::pages::forms::FormState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    widgets::Paragraph,
};
use tui_pages::canvas::{
    CanvasDisplayOptions, FormEditor, render_canvas_with_options,
    render_canvas_with_options_without_cursor,
};

pub fn render_form_page(
    f: &mut Frame,
    area: Rect,
    editor: &FormEditor<FormState>,
    table_name: &str,
    theme: &Theme,
    total_count: u64,
    current_position: u64,
    focused: bool,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(area);

    let position_text = if editor.data_provider().active_filter.is_none() {
        if editor.data_provider().id > 0 {
            format!("Record #{}", editor.data_provider().id)
        } else {
            "New Entry".to_string()
        }
    } else if total_count == 0 && current_position == 1 {
        "New Entry".to_string()
    } else if current_position > total_count && total_count > 0 {
        format!("New Entry ({})", current_position)
    } else if total_count == 0 && current_position > 1 {
        format!("New Entry ({})", current_position)
    } else {
        format!("{}/{}", current_position, total_count)
    };

    let table_title = if editor.data_provider().active_filter.is_some() {
        format!("{} [filtered]", table_name)
    } else {
        table_name.to_string()
    };
    let name_para = Paragraph::new(table_title)
        .style(theme.text)
        .alignment(Alignment::Left);
    f.render_widget(name_para, main_layout[0]);

    let position_para = Paragraph::new(position_text)
        .style(theme.text)
        .alignment(Alignment::Right);
    f.render_widget(position_para, main_layout[0]);

    // --- FORM RENDERING (Using persistent FormEditor) ---
    let canvas_options = CanvasDisplayOptions {
        max_input_width: None,
        wrap_active_field: true,
        ..Default::default()
    };
    let active_field_rect = if focused {
        render_canvas_with_options(f, main_layout[1], editor, &theme.styles, canvas_options)
    } else {
        render_canvas_with_options_without_cursor(
            f,
            main_layout[1],
            editor,
            &theme.styles,
            canvas_options,
        )
    };
    if editor.mode() == tui_pages::canvas::AppMode::Ins {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: main_layout[1],
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}
