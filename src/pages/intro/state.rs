// src/state/pages/intro.rs
use crate::buffer::AppView;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::FocusTarget;
use crate::interaction::action::ResolvedAction;
use crate::state::app::state::AppState;
use tui_pages::define_buttons;

define_buttons!(IntroButton {
    Continue,
    Admin,
    Auth,
    DocumentArchive,
    PostingTemplates,
    Keybindings
});

#[derive(Default, Clone, Debug)]
pub struct IntroState {
    pub table_number_input: String,
}

impl IntroState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_table_number_digit(&mut self, digit: char) {
        if digit.is_ascii_digit() && self.table_number_input.len() < 6 {
            self.table_number_input.push(digit);
        }
    }

    pub fn pop_table_number_digit(&mut self) {
        self.table_number_input.pop();
    }

    pub fn has_table_number_input(&self) -> bool {
        !self.table_number_input.is_empty()
    }

    pub fn take_table_number(&mut self) -> Option<usize> {
        if self.table_number_input.is_empty() {
            return None;
        }
        let number = self.table_number_input.parse().ok();
        self.table_number_input.clear();
        number
    }
}

impl ActionHandler for IntroState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        _action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        // Intro does not process keybinds directly
        Ok(PageOutcome::continue_routing())
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::Intro(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        let action = match button {
            IntroButton::Continue => AppAction::ContinueSelectedProfile,
            IntroButton::Admin => AppAction::Navigate(AppView::Admin),
            IntroButton::Auth => AppAction::Navigate(AppView::Auth),
            IntroButton::DocumentArchive => AppAction::OpenDocumentArchive,
            IntroButton::PostingTemplates => AppAction::OpenPostingTemplates,
            IntroButton::Keybindings => AppAction::Navigate(AppView::Keybindings),
        };
        Ok(crate::executor::handler::app(action))
    }
}

impl IntroState {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        crate::focus_manager::ClientPageSpec::new()
            .button(
                IntroButton::Continue.into(),
                ResolvedAction::Activate(IntroButton::Continue.into()),
            )
            .button(
                IntroButton::Admin.into(),
                ResolvedAction::Activate(IntroButton::Admin.into()),
            )
            .button(
                IntroButton::Auth.into(),
                ResolvedAction::Activate(IntroButton::Auth.into()),
            )
            .button(
                IntroButton::DocumentArchive.into(),
                ResolvedAction::Activate(IntroButton::DocumentArchive.into()),
            )
            .button(
                IntroButton::PostingTemplates.into(),
                ResolvedAction::Activate(IntroButton::PostingTemplates.into()),
            )
            .button(
                IntroButton::Keybindings.into(),
                ResolvedAction::Activate(IntroButton::Keybindings.into()),
            )
    }
}
