// src/executor/logic.rs
use crate::action_engine::action_decider::handler::{
    ActionResolution, PageIdentifier,
};
use crate::action_engine::orchestrator::context::ActionContext;
use crate::executor::handler::ActionHandler;
use tracing::warn;

pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(resolution: ActionResolution, ctx: &mut ActionContext) {
        match resolution {
            ActionResolution::PageLogic {
                page_id, action, ..
            } => {
                let result = match page_id {
                    PageIdentifier::Login => {
                        ctx.state.registry.login.handle_action(&action, ctx)
                    }
                    // PageIdentifier::Register => {
                    //     ctx.state.registry.register.handle_action(&action, ctx)
                    // }
                    // PageIdentifier::Admin => {
                    //     ctx.state.registry.admin.handle_action(&action, ctx)
                    // }
                    // PageIdentifier::AddLogic => {
                    //     ctx.state.registry.add_logic.handle_action(&action, ctx)
                    // }
                    // PageIdentifier::AddTable => {
                    //     ctx.state.registry.add_table.handle_action(&action, ctx)
                    // }
                    // PageIdentifier::Form(path) => {
                    //     if let Some(editor) = ctx.state.form_editor.get_mut(&path)
                    //     {
                    //         editor.data_provider_mut().handle_action(&action, ctx)
                    //     } else {
                    //         Ok(format!("Form not found: {}", path))
                    //     }
                    // }
                    // PageIdentifier::Intro => {
                    //     ctx.state.registry.intro.handle_action(&action, ctx)
                    // }
                    _ => Ok(format!("Logic for {:?} not implemented in new system", page_id)),
                };

                match result {
                    Ok(msg) => {
                        if !msg.is_empty() {
                            ctx.state.interaction.command_message = msg;
                        }
                    }
                    Err(e) => {
                        ctx.state.interaction.command_message =
                            format!("Action Error: {}", e);
                    }
                }
            }
            ActionResolution::GlobalLogic(action) => {
                Self::execute_global(ctx, &action);
            }
            ActionResolution::Type(chord) => {
                // If focus is a page with an editor, the decider would
                // likely have resolved this to PageLogic("input") or similar.
                // Otherwise, handle raw typing here if necessary.
            }
            ActionResolution::Wait(hints) => {
                ctx.state.interaction.input_hints = hints;
            }
            ActionResolution::Unresolved => {
                ctx.state.interaction.input_hints.clear();
            }
        }
    }

    fn execute_global(ctx: &mut ActionContext, action: &str) {
        match action {
            "toggle_sidebar" => {
                ctx.state.ui.show_sidebar = !ctx.state.ui.show_sidebar
            }
            "toggle_buffer_list" => {
                ctx.state.ui.show_buffer_list = !ctx.state.ui.show_buffer_list
            }
            "force_quit" => {
                let _ = ctx.terminal.cleanup();
                std::process::exit(0);
            }
            _ => warn!("Global action '{}' not implemented", action),
        }
    }
}
