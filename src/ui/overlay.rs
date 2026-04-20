use ratatui::layout::Rect;

#[derive(Debug, Clone, Copy)]
pub struct CanvasSuggestionsOverlayAnchor {
    pub frame_area: Rect,
    pub input_rect: Rect,
}
