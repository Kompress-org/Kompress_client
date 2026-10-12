use super::state::{Mode, SshPage};
use crate::{
    components::render_button,
    config::colors::themes::Theme,
    focus_manager::{FocusQuery, FocusTarget},
    ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget},
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use tui_pages::canvas::{render_canvas, render_canvas_without_cursor};

pub fn render(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    page: &SshPage,
    focus: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let title = if page.mode() == Mode::Login {
        "SSH-agent sign-in"
    } else {
        "Account / SSH keys"
    };
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .style(theme.app_bg);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let buttons = page.buttons();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(6),
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Length(3 * buttons.len().div_ceil(3) as u16),
        ])
        .split(inner);
    let rect = if focus.is_on_canvas() && page.pending.is_none() {
        render_canvas(f, rows[0], &page.editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, rows[0], &page.editor, &theme.styles)
    };
    let help = if page.mode() == Mode::Login {
        "Load agent keys, then choose an Agent key from the field suggestions. Approve signing in your agent if prompted."
    } else {
        "Load keys, then choose them from field suggestions. Registration uses your account; account ID selects whose keys to list/remove. Removal revokes that key's sessions."
    };
    f.render_widget(
        Paragraph::new(help)
            .wrap(Wrap { trim: true })
            .style(theme.muted),
        rows[1],
    );
    f.render_widget(
        Paragraph::new(page.message.as_str())
            .wrap(Wrap { trim: true })
            .style(theme.text),
        rows[2],
    );
    let button_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(3); buttons.len().div_ceil(3)])
        .split(rows[3]);
    for (row, group) in buttons.chunks(3).enumerate() {
        let columns = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(vec![Constraint::Ratio(1, group.len() as u32); group.len()])
            .split(button_rows[row]);
        for (column, (button, label)) in group.iter().enumerate() {
            render_button(
                f,
                columns[column],
                label,
                focus.is_focused(&FocusTarget::Button((*button).into())),
                theme,
            );
        }
    }
    if page.pending.is_some() || !focus.is_on_canvas() {
        return None;
    }
    rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
        frame_area: area,
        input_rect,
        target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
    })
}
