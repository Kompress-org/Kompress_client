use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusIntent, FocusQuery, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::add_validation_rule_picker::data::AddValidationRulePickerState;
use tui_pages::define_buttons;

pub const RULE_MENU_SECTION: usize = 0;

define_buttons!(AddValidationRulePickerButton { Back });

#[derive(Debug, Default)]
pub struct AddValidationRulePickerPageState {
    pub state: AddValidationRulePickerState,
}

impl AddValidationRulePickerPageState {
    pub fn new(profile_name: String) -> Self {
        Self {
            state: AddValidationRulePickerState::new(profile_name),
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
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::AddValidationSet {
                    profile_name: self.state.profile_name.clone(),
                }),
            )),
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if matches!(focus, FocusTarget::Section(section) if *section == RULE_MENU_SECTION)
                    && self.state.rule_count() > 0
                {
                    return Ok(PageActionResult::focus(FocusIntent::EnterSection {
                        item_count: self.state.rule_count(),
                    }));
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::unhandled()),
        }
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageActionResult> {
        let crate::focus_manager::PageButton::AddValidationRulePicker(button) = button else {
            return Ok(PageActionResult::unhandled());
        };

        match button {
            AddValidationRulePickerButton::Back => Ok(PageActionResult::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::AddValidationSet {
                    profile_name: self.state.profile_name.clone(),
                }),
            )),
        }
    }
}

impl Focusable for AddValidationRulePickerPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(RULE_MENU_SECTION)
            .button(AddValidationRulePickerButton::Back.into())
            .build()
    }
}
