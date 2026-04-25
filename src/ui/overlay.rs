use ratatui::layout::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasSuggestionsOverlayTarget {
    PrimaryEditor,
    AddLogicScriptEditor,
}

#[derive(Debug, Clone, Copy)]
pub struct CanvasSuggestionsOverlayAnchor {
    pub frame_area: Rect,
    pub input_rect: Rect,
    pub target: CanvasSuggestionsOverlayTarget,
}
