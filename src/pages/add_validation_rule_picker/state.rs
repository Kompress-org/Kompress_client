use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::{ClientPageSpec, FocusQuery, FocusTarget};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::add_validation_rule_picker::data::AddValidationRulePickerState;
use tui_pages::define_buttons;

pub const RULE_MENU_SECTION: tui_pages::SectionId = tui_pages::SectionId(0);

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
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Revert) => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::AddValidationSet {
                    profile_name: self.state.profile_name.clone(),
                }),
            )),
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if matches!(focus, FocusTarget::Section(section) if *section == RULE_MENU_SECTION) {
                    return Ok(PageOutcome::continue_routing());
                }
                Ok(PageOutcome::none())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::AddValidationRulePicker(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AddValidationRulePickerButton::Back => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::AddValidationSet {
                    profile_name: self.state.profile_name.clone(),
                }),
            )),
        }
    }
}

impl AddValidationRulePickerPageState {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        ClientPageSpec::new()
            .section(RULE_MENU_SECTION, self.state.rule_count())
            .button(
                AddValidationRulePickerButton::Back.into(),
                ResolvedAction::Activate(AddValidationRulePickerButton::Back.into()),
            )
    }
}
