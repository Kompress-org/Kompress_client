// src/pages/admin/main/state.rs
use tui_pages::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::state::app::state::AppState;
use ratatui::widgets::ListState;
use crate::components::PaneGroupState;

define_buttons!(NonAdminButton { Print, Return });

/// Section IDs for the non-admin panel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonAdminSection {
    Profiles,
}

/// State for non-admin users (simple profile browser)
#[derive(Default, Clone, Debug)]
pub struct NonAdminState {
    pub profiles: Vec<String>,                 // profile names
    pub profile_list_state: ListState,         // highlight state
    pub selected_profile_index: Option<usize>, // persistent selection
    pub pane_layout: PaneGroupState,
}

impl NonAdminState {
    pub fn get_selected_index(&self) -> Option<usize> {
        self.profile_list_state.selected()
    }

    pub fn set_profiles(&mut self, new_profiles: Vec<String>) {
        let current_selection_index = self.profile_list_state.selected();
        self.profiles = new_profiles;

        if self.profiles.is_empty() {
            self.profile_list_state.select(None);
        } else {
            let new_selection = match current_selection_index {
                Some(index) => Some(index.min(self.profiles.len() - 1)),
                None => Some(0),
            };
            self.profile_list_state.select(new_selection);
        }
    }

    pub fn next(&mut self) {
        if self.profiles.is_empty() {
            self.profile_list_state.select(None);
            return;
        }
        let i = match self.profile_list_state.selected() {
            Some(i) => {
                if i >= self.profiles.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.profile_list_state.select(Some(i));
    }

    pub fn previous(&mut self) {
        if self.profiles.is_empty() {
            self.profile_list_state.select(None);
            return;
        }
        let i = match self.profile_list_state.selected() {
            Some(i) => {
                if i == 0 {
                    self.profiles.len() - 1
                } else {
                    i - 1
                }
            }
            None => self.profiles.len() - 1,
        };
        self.profile_list_state.select(Some(i));
    }
}

impl Focusable for NonAdminState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(NonAdminSection::Profiles as usize)
            .button(NonAdminButton::Print.index())
            .button(NonAdminButton::Return.index())
            .build()
    }
}

impl ActionHandler for NonAdminState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        #[allow(clippy::collapsible_match)]
        match action {
            ResolvedAction::Keybind(KeybindAction::Navigation(nav)) => match nav {
                KeybindDefaults::Select => match focus {
                    FocusTarget::Section(0) => {
                        let item_count = self.profiles.len();
                        if item_count == 0 {
                            return Ok(PageActionResult::none());
                        }
                        Ok(PageActionResult::focus(FocusIntent::EnterSection {
                            item_count,
                        }))
                    }
                    FocusTarget::SectionItem { section: 0, .. } => {
                        let item_to_select = self.profile_list_state.selected();
                        let profile_name = if let Some(idx) = item_to_select {
                            if self.selected_profile_index == Some(idx) {
                                self.selected_profile_index = None;
                                None
                            } else {
                                self.selected_profile_index = Some(idx);
                                self.profiles.get(idx).cloned()
                            }
                        } else {
                            None
                        };
                        Ok(PageActionResult::app(AppAction::SetSelectedProfile {
                            profile_name,
                        }))
                    }
                    _ => Ok(PageActionResult::none()),
                },
                _ => Ok(PageActionResult::none()),
            },
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let button = match NonAdminButton::from_index(index) {
            Some(b) => b,
            None => return Ok(PageActionResult::none()),
        };

        match button {
            NonAdminButton::Print => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Print { context: None },
            ))),
            NonAdminButton::Return => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Intro,
            ))),
        }
    }
}
