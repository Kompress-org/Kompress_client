// src/orchestrator/context.rs

use crate::action_decider::handler::PageIdentifier;

pub struct CurrentContext {
    pub focus: PageIdentifier,
    pub mode_stack: Vec<String>,
}
