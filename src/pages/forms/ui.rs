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

    let is_search = editor.data_provider().is_search;
    let position_text = if is_search { "Space+p: search · Ctrl+g: cancel".to_string() }
        else { form_position_text(total_count, current_position) };

    let table_title = if is_search {
        format!("{}:search", table_name)
    } else if editor.data_provider().active_filter.is_some() {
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
    if is_search {
        use ratatui::style::Color;
        let background = theme.styles.background.bg.or(theme.app_bg.bg).unwrap_or(Color::Reset);
        let shifted = match background {
            Color::Rgb(r, g, b) => {
                let dark = u16::from(r) + u16::from(g) + u16::from(b) < 384;
                let shift = |channel: u8| if dark { channel.saturating_add(10) } else { channel.saturating_sub(10) };
                Color::Rgb(shift(r), shift(g), shift(b))
            }
            _ => theme.styles.cursorline.bg.unwrap_or(Color::DarkGray),
        };
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let cell = &mut f.buffer_mut()[(x, y)];
                if cell.bg == background || cell.bg == Color::Reset { cell.set_bg(shifted); }
            }
        }
    }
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

fn form_position_text(total_count: u64, current_position: u64) -> String {
    if total_count == 0 && current_position == 1 {
        "New Entry".to_string()
    } else if current_position > total_count && total_count > 0 {
        format!("New Entry ({})", current_position)
    } else if total_count == 0 && current_position > 1 {
        format!("New Entry ({})", current_position)
    } else {
        format!("{}/{}", current_position, total_count)
    }
}

#[cfg(test)]
mod tests {
    use super::form_position_text;

    #[test]
    fn existing_rows_always_render_current_over_total() {
        assert_eq!(form_position_text(10, 4), "4/10");
        assert_eq!(form_position_text(4, 2), "2/4");
    }

    #[test]
    fn new_row_slots_remain_distinct_from_saved_rows() {
        assert_eq!(form_position_text(0, 1), "New Entry");
        assert_eq!(form_position_text(10, 11), "New Entry (11)");
    }
}
