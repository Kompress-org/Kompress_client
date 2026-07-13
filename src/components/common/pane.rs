use std::collections::BTreeMap;

use ratatui::{
    layout::{Alignment, Direction, Rect},
    style::Style,
    widgets::{Block, BorderType, Borders},
};

use crate::config::colors::themes::Theme;
use serde::{Deserialize, Serialize};

pub trait PaneLayoutOwner {
    fn pane_layout_owner(&self) -> Option<&'static str>;
}

/// Programmatic pane-geometry operations.
///
/// These actions are intentionally not registered with the client's input or
/// keybinding systems. Pane geometry is currently fixed from the user's point
/// of view; callers may use this API if interactive resizing is introduced in
/// the future.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneLayoutAction {
    GrowHorizontal,
    ShrinkHorizontal,
    GrowVertical,
    ShrinkVertical,
    Reset,
    Equalize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneGroupState {
    #[serde(default)]
    weights: BTreeMap<String, u32>,
    #[serde(skip)]
    last_sizes: BTreeMap<String, u16>,
    #[serde(skip)]
    last_order: Vec<String>,
    #[serde(skip)]
    last_direction: Option<Direction>,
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
        self.last_order.clear();
        self.last_direction = None;
    }

    /// Resize a pane and its nearest neighbor by an exact cell delta.
    ///
    /// This is a programmatic API only and is not wired to user input.
    pub fn resize(&mut self, id: &str, delta: i16) -> bool {
        let Some(current) = self.last_sizes.get(id).copied() else {
            return false;
        };
        let Some(index) = self.last_order.iter().position(|pane_id| pane_id == id) else {
            return false;
        };
        let neighbor_index = if index + 1 < self.last_order.len() {
            index + 1
        } else if index > 0 {
            index - 1
        } else {
            return false;
        };
        let neighbor_id = &self.last_order[neighbor_index];
        let Some(neighbor) = self.last_sizes.get(neighbor_id).copied() else {
            return false;
        };
        let requested = i32::from(delta);
        let minimum_delta = 1_i32 - i32::from(current);
        let maximum_delta = i32::from(neighbor) - 1;
        let applied = requested.clamp(minimum_delta, maximum_delta);
        if applied == 0 {
            return false;
        }
        for (pane_id, size) in &self.last_sizes {
            self.weights.insert(pane_id.clone(), u32::from(*size).max(1));
        }
        self.weights
            .insert(id.to_string(), (i32::from(current) + applied) as u32);
        self.weights.insert(
            neighbor_id.clone(),
            (i32::from(neighbor) - applied) as u32,
        );
        true
    }

    pub fn equalize(&mut self) -> bool {
        if self.last_order.is_empty() {
            return false;
        }
        for id in &self.last_order {
            self.weights.insert(id.clone(), 1);
        }
        true
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneLayoutStore {
    #[serde(default)]
    layouts: BTreeMap<String, BTreeMap<String, PaneGroupState>>,
    #[serde(skip)]
    active: BTreeMap<String, ActivePane>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ActivePane {
    group: String,
    pane: String,
}

impl PaneLayoutStore {
    pub fn context<'a>(&'a mut self, owner: &'static str) -> PaneLayoutContext<'a> {
        PaneLayoutContext { owner, store: self }
    }

    /// Apply a programmatic geometry action to the most recently active group.
    ///
    /// No keybinding or event handler calls this method at present. Rendering
    /// only records active panes and reads the resulting layout state.
    pub fn apply(
        &mut self,
        owner: &str,
        action: PaneLayoutAction,
        resize_step: u16,
    ) -> bool {
        let Some(active) = self.active.get(owner).cloned() else {
            return false;
        };
        let Some(state) = self
            .layouts
            .get_mut(owner)
            .and_then(|groups| groups.get_mut(&active.group))
        else {
            return false;
        };
        match action {
            PaneLayoutAction::GrowHorizontal
                if state.last_direction == Some(Direction::Horizontal) =>
            {
                state.resize(&active.pane, resize_step.min(i16::MAX as u16) as i16)
            }
            PaneLayoutAction::ShrinkHorizontal
                if state.last_direction == Some(Direction::Horizontal) =>
            {
                state.resize(&active.pane, -(resize_step.min(i16::MAX as u16) as i16))
            }
            PaneLayoutAction::GrowVertical
                if state.last_direction == Some(Direction::Vertical) =>
            {
                state.resize(&active.pane, resize_step.min(i16::MAX as u16) as i16)
            }
            PaneLayoutAction::ShrinkVertical
                if state.last_direction == Some(Direction::Vertical) =>
            {
                state.resize(&active.pane, -(resize_step.min(i16::MAX as u16) as i16))
            }
            PaneLayoutAction::Reset => {
                state.reset();
                true
            }
            PaneLayoutAction::Equalize => state.equalize(),
            _ => false,
        }
    }

    pub fn state(&self, owner: &str, group: &str) -> Option<&PaneGroupState> {
        self.layouts.get(owner).and_then(|groups| groups.get(group))
    }
}

pub struct PaneLayoutContext<'a> {
    owner: &'static str,
    store: &'a mut PaneLayoutStore,
}

impl PaneLayoutContext<'_> {
    pub fn activate(&mut self, group: &str, pane: &str) {
        self.store.active.insert(
            self.owner.to_string(),
            ActivePane {
                group: group.to_string(),
                pane: pane.to_string(),
            },
        );
    }

    fn state_mut(&mut self, group: &str) -> &mut PaneGroupState {
        self.store
            .layouts
            .entry(self.owner.to_string())
            .or_default()
            .entry(group.to_string())
            .or_default()
    }

    fn ensure_active(&mut self, group: &str, pane: &str) {
        self.store
            .active
            .entry(self.owner.to_string())
            .or_insert_with(|| ActivePane {
                group: group.to_string(),
                pane: pane.to_string(),
            });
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

    pub fn split(
        &self,
        area: Rect,
        context: &mut PaneLayoutContext<'_>,
        group: &str,
    ) -> Vec<Rect> {
        if self.panes.is_empty() {
            return Vec::new();
        }
        context.ensure_active(group, self.panes[0].id);

        let full_size = match self.direction {
            Direction::Horizontal => area.width,
            Direction::Vertical => area.height,
        };
        let gap_total = self
            .gap
            .saturating_mul(self.panes.len().saturating_sub(1) as u16);
        let available = full_size.saturating_sub(gap_total);
        let state = context.state_mut(group);
        state.last_sizes.clear();
        state.last_order = self.panes.iter().map(|pane| pane.id.to_string()).collect();
        state.last_direction = Some(self.direction);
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
        let mut store = PaneLayoutStore::default();
        let mut context = store.context("test");
        let group = PaneGroup::horizontal([
            PaneSpec::new("left", 1),
            PaneSpec::new("middle", 2),
            PaneSpec::new("right", 1),
        ]);

        let first = group.split(Rect::new(0, 0, 80, 10), &mut context, "main");
        let second = group.split(Rect::new(0, 0, 120, 10), &mut context, "main");

        assert_eq!(first.iter().map(|rect| rect.width).sum::<u16>(), 80);
        assert_eq!(second.iter().map(|rect| rect.width).sum::<u16>(), 120);
        assert_eq!(second[1].width, 60);
    }

    #[test]
    fn stable_ids_remember_resized_panes() {
        let mut store = PaneLayoutStore::default();
        let group = PaneGroup::horizontal([
            PaneSpec::new("left", 1),
            PaneSpec::new("right", 1),
        ]);
        group.split(
            Rect::new(0, 0, 40, 10),
            &mut store.context("test"),
            "main",
        );

        assert!(store.apply("test", PaneLayoutAction::GrowHorizontal, 10));
        let resized = group.split(
            Rect::new(0, 0, 40, 10),
            &mut store.context("test"),
            "main",
        );

        assert!(resized[0].width > resized[1].width);
        assert_eq!(resized[0].width, 30);
    }

    #[test]
    fn minimum_sizes_are_honored_when_they_fit() {
        let mut store = PaneLayoutStore::default();
        let group = PaneGroup::vertical([
            PaneSpec::new("top", 1).min_size(8),
            PaneSpec::new("bottom", 1).min_size(4),
        ]);

        let areas = group.split(
            Rect::new(0, 0, 20, 20),
            &mut store.context("test"),
            "main",
        );

        assert!(areas[0].height >= 8);
        assert!(areas[1].height >= 4);
    }

    #[test]
    fn store_serializes_layouts_but_not_transient_focus() {
        let mut store = PaneLayoutStore::default();
        let group = PaneGroup::horizontal([
            PaneSpec::new("left", 1),
            PaneSpec::new("right", 1),
        ]);
        group.split(
            Rect::new(0, 0, 40, 10),
            &mut store.context("test"),
            "main",
        );
        assert!(store.apply("test", PaneLayoutAction::GrowHorizontal, 4));

        let encoded = serde_json::to_string(&store).unwrap();
        let restored: PaneLayoutStore = serde_json::from_str(&encoded).unwrap();

        assert_eq!(restored.state("test", "main").unwrap().weight("left"), Some(24));
        assert!(restored.active.is_empty());
    }

    #[test]
    fn equalize_and_reset_apply_to_the_active_group() {
        let mut store = PaneLayoutStore::default();
        let group = PaneGroup::horizontal([
            PaneSpec::new("left", 1),
            PaneSpec::new("right", 3),
        ]);
        group.split(
            Rect::new(0, 0, 40, 10),
            &mut store.context("test"),
            "main",
        );

        assert!(store.apply("test", PaneLayoutAction::Equalize, 2));
        let equal = group.split(
            Rect::new(0, 0, 40, 10),
            &mut store.context("test"),
            "main",
        );
        assert_eq!([equal[0].width, equal[1].width], [20, 20]);

        assert!(store.apply("test", PaneLayoutAction::Reset, 2));
        let reset = group.split(
            Rect::new(0, 0, 40, 10),
            &mut store.context("test"),
            "main",
        );
        assert_eq!([reset[0].width, reset[1].width], [10, 30]);
    }

    #[test]
    fn resize_actions_only_apply_to_matching_orientation() {
        let mut store = PaneLayoutStore::default();
        PaneGroup::vertical([
            PaneSpec::new("top", 1),
            PaneSpec::new("bottom", 1),
        ])
        .split(
            Rect::new(0, 0, 20, 20),
            &mut store.context("test"),
            "main",
        );

        assert!(!store.apply("test", PaneLayoutAction::GrowHorizontal, 2));
        assert!(store.apply("test", PaneLayoutAction::GrowVertical, 2));
    }
}
