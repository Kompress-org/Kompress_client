use ratatui::{
    layout::Alignment,
    style::Style,
    widgets::{Block, BorderType, Borders},
};

use crate::config::colors::themes::Theme;

pub use tui_pages::{
    PaneGroup, PaneGroupState, PaneLayoutAction, PaneLayoutContext, PaneLayoutOwner,
    PaneLayoutStore, PaneSpec,
};

pub struct Pane {
    title: String,
    focused: bool,
    selected: bool,
    title_alignment: Alignment,
    border_style: Option<Style>,
}

impl Pane {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            focused: false,
            selected: false,
            title_alignment: Alignment::Left,
            border_style: None,
        }
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn title_alignment(mut self, alignment: Alignment) -> Self {
        self.title_alignment = alignment;
        self
    }

    pub fn border_style(mut self, style: Style) -> Self {
        self.border_style = Some(style);
        self
    }

    pub fn block(self, theme: &Theme) -> Block<'static> {
        let title_style = if self.selected {
            theme.active_item
        } else if self.focused {
            theme.border_active
        } else {
            theme.border
        };
        Block::default()
            .title(format!(" {} ", self.title.trim()))
            .title_style(title_style)
            .title_alignment(self.title_alignment)
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(self.border_style.unwrap_or(theme.app_bg))
    }
}
