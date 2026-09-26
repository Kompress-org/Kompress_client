// src/pages/admin/main/state.rs
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::interaction::action::ResolvedAction;
use crate::state::app::state::AppState;
use ratatui::widgets::ListState;
use tui_pages::define_buttons;

define_buttons!(NonAdminButton { Print, Return });

/// Section IDs for the non-admin panel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonAdminSection {
    Profiles,
}

/// State for non-admin users (simple profile browser)
#[derive(Default, Clone, Debug)]
pub struct NonAdminState {
    pub profiles: Vec<String>,         // profile names
    pub profile_list_state: ListState, // highlight state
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
    fn section_item_count(&self, _app_state: &crate::state::app::state::AppState, section: usize) -> usize {
        match section {
            0 => self.profiles.len(),
            _ => 0,
        }
    }

    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(NonAdminSection::Profiles as usize)
            .button(NonAdminButton::Print.into())
            .button(NonAdminButton::Return.into())
            .build()
    }
}

impl ActionHandler for NonAdminState {
    fn handle_action(
        &mut self,
        app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => match focus {
                    FocusTarget::Section(0) => {
                        let item_count = self.profiles.len();
                        if item_count == 0 {
                            return Ok(PageOutcome::continue_routing());
                        }
                        Ok(crate::executor::handler::focus(FocusIntent::EnterSection {
                            item_count,
                        }))
                    }
                    FocusTarget::SectionItem { section: 0, .. } => {
                        let item_to_select = self.profile_list_state.selected();
                        let profile_name = item_to_select
                            .and_then(|idx| self.profiles.get(idx))
                            .filter(|profile| {
                                app_state.selected_profile.as_deref() != Some(profile.as_str())
                            })
                            .cloned();
                        Ok(crate::executor::handler::app(AppAction::SetSelectedProfile {
                            profile_name,
                        }))
                    }
                _ => Ok(PageOutcome::continue_routing()),
            },
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::NonAdmin(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            NonAdminButton::Print => Ok(crate::executor::handler::app(AppAction::Navigate(
                crate::buffer::AppView::Print { context: None },
            ))),
            NonAdminButton::Return => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::Intro),
            )),
        }
    }
}
