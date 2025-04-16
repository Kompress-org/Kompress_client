// src/components/admin/admin_panel_admin.rs

use crate::config::colors::themes::Theme;
use crate::state::pages::admin::{AdminFocus, AdminState};
use crate::state::app::state::AppState;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph},
    Frame,
};

/// Renders the view specific to admin users.
pub fn render_admin_panel_admin(f: &mut Frame, content_chunks: &[Rect], theme: &Theme) {
    // Admin-specific view placeholder
    let admin_message = Paragraph::new("Admin-specific view. Profile selection not applicable.")
        .style(Style::default().fg(theme.fg))
        .alignment(Alignment::Center);
    // Render only in the right pane for now, leaving left empty
    f.render_widget(admin_message, content_chunks[1]);
}
