// src/components/form/form.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect, Margin, Alignment},
    style::Style,
    Frame,
};
use crate::config::colors::themes::Theme;
use crate::state::pages::canvas_state::CanvasState;
use crate::state::app::highlight::HighlightState;
use crate::components::handlers::canvas::render_canvas;

pub fn render_form(
    f: &mut Frame,
    area: Rect,
    form_state_param: &impl CanvasState,
    fields: &[&str],
    current_field_idx: &usize,
    inputs: &[&String],
    theme: &Theme,
    is_edit_mode: bool,
    highlight_state: &HighlightState,
    total_count: u64,
    current_position: u64,
) {
    // Create Adresar card
    let adresar_card = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(" Adresar ")
        .style(Style::default().bg(theme.bg).fg(theme.fg));

    f.render_widget(adresar_card, area);

    // Define inner area
    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    // Create main layout
    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(inner_area);

    // Render count/position
    let count_position_text = if total_count == 0 && current_position == 1 {
        "Total: 0 | New Entry".to_string()
    } else if current_position > total_count && total_count > 0 {
        format!("Total: {} | New Entry ({})", total_count, current_position)
    } else if total_count == 0 && current_position > 1 { // Should not happen if logic is correct
        format!("Total: 0 | New Entry ({})", current_position)
    }
    else {
        format!("Total: {} | Position: {}/{}", total_count, current_position, total_count)
    };
    let count_para = Paragraph::new(count_position_text)
        .style(Style::default().fg(theme.fg))
        .alignment(Alignment::Left);
    f.render_widget(count_para, main_layout[0]);

    // Delegate input handling to canvas
    render_canvas(
        f,
        main_layout[1],
        form_state_param,
        fields,
        current_field_idx,
        inputs,
        theme,
        is_edit_mode,
        highlight_state,
    );
}
