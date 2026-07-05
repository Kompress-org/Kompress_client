use crate::config::colors::themes::Theme;
use crate::pages::print::PrintState;
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, Paragraph},
};

pub fn render_print_page(f: &mut Frame, area: Rect, theme: &Theme, state: &PrintState) {
    let block = Block::default()
        .title(format!(" {} ", crate::tr!("print-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg);

    let text = match state.context.as_ref() {
        Some(context) => Text::from(vec![
            Line::from(vec![
                Span::styled("Profile: ", theme.active_item),
                Span::styled(context.profile_name.clone(), theme.text),
            ]),
            Line::from(vec![
                Span::styled("Table: ", theme.active_item),
                Span::styled(context.table_name.clone(), theme.text),
            ]),
            Line::from(vec![
                Span::styled("Row ID: ", theme.active_item),
                Span::styled(context.row_id.to_string(), theme.text),
            ]),
            Line::from(vec![
                Span::styled("Position: ", theme.active_item),
                Span::styled(context.position.to_string(), theme.text),
            ]),
        ]),
        None => Text::from(""),
    };

    f.render_widget(Paragraph::new(text).block(block), area);
}
