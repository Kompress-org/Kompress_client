use super::state::RatePage;
use crate::config::colors::themes::Theme;
use ratatui::{Frame, layout::Rect};
use tui_pages::canvas::{CanvasDisplayOptions, render_canvas_with_options_without_cursor};

pub fn render(frame: &mut Frame, area: Rect, page: &RatePage, theme: &Theme, focused: bool) {
    let options = CanvasDisplayOptions {
        max_input_width: None,
        wrap_active_field: true,
        ..Default::default()
    };
    if focused {
        tui_pages::render_canvas_with_suggestions_with_options(
            frame, area, area, &page.editor, &theme.styles, options,
        );
    } else {
        render_canvas_with_options_without_cursor(
            frame,
            area,
            &page.editor,
            &theme.styles,
            options,
        );
    }
}
