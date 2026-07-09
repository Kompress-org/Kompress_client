// src/pages/forms/ui.rs
use crate::config::colors::themes::Theme;
use crate::pages::forms::FormState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    widgets::{Block, Borders, Paragraph},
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
    let card_title = format!(" {} ", table_name);
    let border_style = theme.app_bg;

    let adresar_card = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(card_title)
        .style(theme.app_bg.patch(theme.text));

    f.render_widget(adresar_card, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner_area);

    let count_position_text = if total_count == 0 && current_position == 1 {
        "Total: 0 | New Entry".to_string()
    } else if current_position > total_count && total_count > 0 {
        format!("Total: {} | New Entry ({})", total_count, current_position)
    } else if total_count == 0 && current_position > 1 {
        format!("Total: 0 | New Entry ({})", current_position)
    } else {
        format!(
            "Total: {} | Position: {}/{}",
            total_count, current_position, total_count
        )
    };

    let count_para = Paragraph::new(count_position_text)
        .style(theme.text)
        .alignment(Alignment::Left);
    f.render_widget(count_para, main_layout[0]);

    // --- FORM RENDERING (Using persistent FormEditor) ---
    let canvas_options = CanvasDisplayOptions {
        max_input_width: None,
        wrap_active_field: !cfg!(feature = "validation-diagnostics"),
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
