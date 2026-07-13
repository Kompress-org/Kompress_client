use std::collections::BTreeMap;

use ratatui::{
    layout::{Alignment, Direction, Rect},
    style::Style,
    widgets::{Block, BorderType, Borders},
};

use crate::config::colors::themes::Theme;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaneGroupState {
    weights: BTreeMap<String, u32>,
    last_sizes: BTreeMap<String, u16>,
}

impl PaneGroupState {
    pub fn weight(&self, id: &str) -> Option<u32> {
        self.weights.get(id).copied()
    }

    pub fn set_weight(&mut self, id: impl Into<String>, weight: u32) {
        self.weights.insert(id.into(), weight.max(1));
    }

    pub fn reset(&mut self) {
        self.weights.clear();
        self.last_sizes.clear();
    }

    pub fn resize(&mut self, id: &str, delta: i16) -> bool {
        let Some(current) = self.last_sizes.get(id).copied() else {
            return false;
        };
        for (pane_id, size) in &self.last_sizes {
            self.weights.insert(pane_id.clone(), u32::from(*size).max(1));
        }
        let next = (i32::from(current) + i32::from(delta)).max(1) as u32;
        self.weights.insert(id.to_string(), next);
        true
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PaneSpec<'a> {
    pub id: &'a str,
    pub default_weight: u32,
    pub min_size: u16,
}

impl<'a> PaneSpec<'a> {
    pub const fn new(id: &'a str, default_weight: u32) -> Self {
        Self {
            id,
            default_weight,
            min_size: 0,
        }
    }

    pub const fn min_size(mut self, min_size: u16) -> Self {
        self.min_size = min_size;
        self
    }
}

pub struct PaneGroup<'a> {
    direction: Direction,
    panes: Vec<PaneSpec<'a>>,
    gap: u16,
}

impl<'a> PaneGroup<'a> {
    pub fn horizontal(panes: impl IntoIterator<Item = PaneSpec<'a>>) -> Self {
        Self {
            direction: Direction::Horizontal,
            panes: panes.into_iter().collect(),
            gap: 0,
        }
    }

    pub fn vertical(panes: impl IntoIterator<Item = PaneSpec<'a>>) -> Self {
        Self {
            direction: Direction::Vertical,
            panes: panes.into_iter().collect(),
            gap: 0,
        }
    }

    pub fn gap(mut self, gap: u16) -> Self {
        self.gap = gap;
        self
    }

    pub fn split(&self, area: Rect, state: &mut PaneGroupState) -> Vec<Rect> {
        if self.panes.is_empty() {
            return Vec::new();
        }

        let full_size = match self.direction {
            Direction::Horizontal => area.width,
            Direction::Vertical => area.height,
        };
        let gap_total = self
            .gap
            .saturating_mul(self.panes.len().saturating_sub(1) as u16);
        let available = full_size.saturating_sub(gap_total);
        let sizes = allocate_sizes(available, &self.panes, state);
        let mut offset = 0;
        self.panes
            .iter()
            .zip(sizes)
            .map(|(pane, size)| {
                state.last_sizes.insert(pane.id.to_string(), size);
                let rect = match self.direction {
                    Direction::Horizontal => Rect::new(area.x + offset, area.y, size, area.height),
                    Direction::Vertical => Rect::new(area.x, area.y + offset, area.width, size),
                };
                offset = offset.saturating_add(size).saturating_add(self.gap);
                rect
            })
            .collect()
    }
}

fn allocate_sizes(
    available: u16,
    panes: &[PaneSpec<'_>],
    state: &mut PaneGroupState,
) -> Vec<u16> {
    let minimum_total = panes
        .iter()
        .map(|pane| pane.min_size)
        .fold(0_u16, u16::saturating_add);
    let use_minimums = minimum_total <= available;
    let reserved = if use_minimums { minimum_total } else { 0 };
    let distributable = available.saturating_sub(reserved);
    let weights = panes
        .iter()
        .map(|pane| {
            *state
                .weights
                .entry(pane.id.to_string())
                .or_insert(pane.default_weight.max(1))
        })
        .collect::<Vec<_>>();
    let total_weight = weights.iter().copied().sum::<u32>().max(1);
    let mut used = 0_u16;

    panes
        .iter()
        .zip(weights)
        .enumerate()
        .map(|(index, (pane, weight))| {
            let size = if index + 1 == panes.len() {
                available.saturating_sub(used)
            } else {
                let share = (u32::from(distributable) * weight / total_weight) as u16;
                if use_minimums {
                    pane.min_size.saturating_add(share)
                } else {
                    share
                }
            };
            used = used.saturating_add(size);
            size
        })
        .collect()
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_preserves_weights_when_area_changes() {
        let mut state = PaneGroupState::default();
        let group = PaneGroup::horizontal([
            PaneSpec::new("left", 1),
            PaneSpec::new("middle", 2),
            PaneSpec::new("right", 1),
        ]);

        let first = group.split(Rect::new(0, 0, 80, 10), &mut state);
        let second = group.split(Rect::new(0, 0, 120, 10), &mut state);

        assert_eq!(first.iter().map(|rect| rect.width).sum::<u16>(), 80);
        assert_eq!(second.iter().map(|rect| rect.width).sum::<u16>(), 120);
        assert_eq!(second[1].width, 60);
    }

    #[test]
    fn stable_ids_remember_resized_panes() {
        let mut state = PaneGroupState::default();
        let group = PaneGroup::horizontal([
            PaneSpec::new("left", 1),
            PaneSpec::new("right", 1),
        ]);
        group.split(Rect::new(0, 0, 40, 10), &mut state);

        assert!(state.resize("left", 20));
        let resized = group.split(Rect::new(0, 0, 40, 10), &mut state);

        assert!(resized[0].width > resized[1].width);
    }

    #[test]
    fn minimum_sizes_are_honored_when_they_fit() {
        let mut state = PaneGroupState::default();
        let group = PaneGroup::vertical([
            PaneSpec::new("top", 1).min_size(8),
            PaneSpec::new("bottom", 1).min_size(4),
        ]);

        let areas = group.split(Rect::new(0, 0, 20, 20), &mut state);

        assert!(areas[0].height >= 8);
        assert!(areas[1].height >= 4);
    }
}
