use tui_pages::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusIntent, FocusQuery, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::pages::add_validation_rule_picker::data::AddValidationRulePickerState;

pub const RULE_MENU_SECTION: usize = 0;

define_buttons!(AddValidationRulePickerButton { Back });

#[derive(Debug, Default)]
pub struct AddValidationRulePickerPageState {
    pub state: AddValidationRulePickerState,
    pub pane_layout: crate::components::PaneGroupState,
}

impl AddValidationRulePickerPageState {
    pub fn new(profile_name: String) -> Self {
        Self {
            state: AddValidationRulePickerState::new(profile_name),
            pane_layout: crate::components::PaneGroupState::default(),
        }
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        let Some(FocusTarget::SectionItem { section, item }) = &focus_query.current else {
            return;
        };

        if *section == RULE_MENU_SECTION {
            self.state.select_rule(*item);
        }
    }
}

impl ActionHandler for AddValidationRulePickerPageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Revert) => Ok(PageActionResult::app(
                AppAction::Navigate(crate::buffer::AppView::AddValidationSet {
                    profile_name: self.state.profile_name.clone(),
                }),
            )),
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)) => {
                if matches!(focus, FocusTarget::Section(section) if *section == RULE_MENU_SECTION)
                    && self.state.rule_count() > 0
                {
                    return Ok(PageActionResult::focus(FocusIntent::EnterSection {
                        item_count: self.state.rule_count(),
                    }));
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddValidationRulePickerButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddValidationRulePickerButton::Back => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::AddValidationSet {
                    profile_name: self.state.profile_name.clone(),
                },
            ))),
        }
    }
}

impl Focusable for AddValidationRulePickerPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(RULE_MENU_SECTION)
            .button(AddValidationRulePickerButton::Back.index())
            .build()
    }
}
