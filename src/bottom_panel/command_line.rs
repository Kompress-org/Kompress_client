use crate::config::colors::themes::Theme;
use crate::state::app::state::CommandBarState;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    text::Line,
    widgets::{Block, Paragraph},
};
use tui_pages::canvas::TextInput;
use tui_pages::{
    CompletionDescriptionTheme, CompletionMenuTheme, completion_description_height,
    completion_menu_height, render_completion_description, render_completion_menu,
};
use unicode_width::UnicodeWidthStr;

pub const COMMAND_COMPLETION_MAX_ROWS: u16 = 10;

pub fn render_command_line(
    f: &mut Frame,
    area: Rect,
    completion_overlay_area: Rect,
    input: &mut CommandBarState,
    active: bool,
    theme: &Theme,
    message: &str,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    if !active {
        let paragraph = Paragraph::new(message.to_string())
            .block(Block::default().style(theme.app_bg))
            .style(theme.text);
        f.render_widget(paragraph, area);
        return;
    }

    let completion_height =
        completion_menu_height(input.completions(), COMMAND_COMPLETION_MAX_ROWS)
            .min(completion_overlay_area.height);
    let description_height = completion_description_height(input.completions()).min(
        completion_overlay_area
            .height
            .saturating_sub(completion_height),
    );
    let overlay_height = description_height.saturating_add(completion_height);
    let completion_overlay_area = Rect::new(
        completion_overlay_area.x,
        completion_overlay_area
            .bottom()
            .saturating_sub(overlay_height),
        completion_overlay_area.width,
        overlay_height,
    );
    let vertical_sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(description_height),
            Constraint::Length(completion_height),
        ])
        .split(completion_overlay_area);
    if description_height > 0 {
        render_completion_description(
            f,
            vertical_sections[0],
            input.completions(),
            &CompletionDescriptionTheme::from_theme_styles(&theme.styles),
        );
    }
    if completion_height > 0 {
        render_completion_menu(
            f,
            vertical_sections[1],
            input.completions(),
            &CompletionMenuTheme::from_theme_styles(&theme.styles),
        );
    }
    let message_text = if message.is_empty() {
        None
    } else {
        Some(format!("| {message}"))
    };
    let message_width = message_text
        .as_deref()
        .map(UnicodeWidthStr::width)
        .unwrap_or(0)
        .min((area.width as usize) / 2);

    let sections = if message_width > 0 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(1), Constraint::Length(message_width as u16)])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(1)])
            .split(area)
    };

    let input_section = sections[0];
    let prompt_and_input = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(input_section);

    f.render_widget(
        Paragraph::new(Line::from(":")).style(theme.text.patch(theme.app_bg)),
        prompt_and_input[0],
    );

    if prompt_and_input[1].width > 0 {
        let widget = TextInput::default()
            .block(Block::default())
            .style(theme.text.patch(theme.app_bg))
            .cursor_styles(
                theme.styles.cursor_normal,
                theme.styles.cursor_insert,
                theme.styles.cursor_select,
            );
        f.render_stateful_widget(widget, prompt_and_input[1], input.input_mut());
    }

    if let Some(message_text) = message_text {
        let paragraph = Paragraph::new(message_text)
            .block(Block::default().style(theme.app_bg))
            .style(theme.text);
        f.render_widget(paragraph, sections[1]);
    }
}
