// src/components/form/form.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect, Margin, Alignment},
    style::Style,
    Frame,
};
use crate::config::colors::themes::Theme;
use crate::state::canvas_state::CanvasState;
use crate::components::handlers::canvas::render_canvas;

// Original form renderer (keep for backward compatibility)
pub fn render_form(
    f: &mut Frame,
    area: Rect,
    form_state: &impl CanvasState,
    fields: &[&str],
    current_field: &usize,
    inputs: &[&String],
    theme: &Theme,
    is_edit_mode: bool,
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
    let count_position_text = format!("Total: {} | Position: {}", total_count, current_position);
    let count_para = Paragraph::new(count_position_text)
        .style(Style::default().fg(theme.fg))
        .alignment(Alignment::Left);
    f.render_widget(count_para, main_layout[0]);

    // Delegate input handling to canvas
    render_canvas(
        f,
        main_layout[1],
        form_state,
        fields,
        current_field,
        inputs,
        theme,
        is_edit_mode,
    );
}

// New generic form renderer
pub fn render_generic_form(
    f: &mut Frame,
    area: Rect,
    title: &str,
    state: &impl CanvasState,
    fields: &[&str],
    theme: &Theme,
    is_edit_mode: bool,
) {
    // Create form card
    let form_card = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(format!(" {} ", title))
        .style(Style::default().bg(theme.bg).fg(theme.fg));

    f.render_widget(form_card, area);

    // Define inner area
    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    // Create main layout
    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1)])
        .split(inner_area);

    // Delegate to render_canvas
    render_canvas(
        f,
        main_layout[0],
        state,
        fields,
        &state.current_field(),
        &state.inputs(),
        theme,
        is_edit_mode,
    );
}
