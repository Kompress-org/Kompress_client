use crate::buffer::PrintContext;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusTarget, Focusable};
use crate::interaction::action::ResolvedAction;
use crate::state::app::state::AppState;

#[derive(Default, Clone, Debug)]
pub struct PrintState {
    pub context: Option<PrintContext>,
}

impl PrintState {
    pub fn new(context: Option<PrintContext>) -> Self {
        Self { context }
    }
}

impl Focusable for PrintState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        Vec::new()
    }
}

impl ActionHandler for PrintState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        _action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        Ok(PageActionResult::none())
    }

    fn handle_button(&mut self, _index: usize) -> anyhow::Result<PageActionResult> {
        Ok(PageActionResult::none())
    }
}
