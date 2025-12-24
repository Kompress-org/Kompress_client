// src/executor/logic.rs
use crate::action_engine::action_decider::handler::{ActionResolution, PageIdentifier};
use crate::state::app::state::AppState;
use crate::services::grpc_client::GrpcClient;
use crate::services::auth::AuthClient; // We need this for the actual call
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::pages::Router;
use crate::buffer::BufferState;
use crate::tui::terminal::core::TerminalCore;

pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(
        resolution: ActionResolution,
        state: &mut AppState,
        grpc: &mut GrpcClient,
        router: &mut Router,
        buffer: &mut BufferState,
        terminal: &mut TerminalCore,
    ) {
        let mut intents = Vec::new();

        // 1. Get the "Screams" from the page (Registry borrow starts and ends here)
        if let ActionResolution::PageLogic { page_id, action, .. } = &resolution {
            let result = match page_id {
                PageIdentifier::Login => state.registry.login.handle_action(action),
                _ => Ok(vec![]),
            };
            if let Ok(actions) = result { intents = actions; }
        }

        // 2. Perform the Side-Effects
        for intent in intents {
            match intent {
                AppAction::ShowDialog { title, message, buttons, purpose } => {
                    state.ui.dialog.show(&title, &message, buttons, purpose);
                }
                AppAction::ShowLoading { title, message } => {
                    state.ui.dialog.show_loading(&title, &message);
                }
                AppAction::TriggerLogin { username, password } => {
                    state.ui.dialog.show_loading("Logging in", "Please wait...");

                    let channel = grpc.channel();
                    let sender = state.interaction.login_result_sender.clone();
                    
                    tokio::spawn(async move {
                        // Correctly await the async construction of the client
                        if let Ok(mut auth_client) = AuthClient::with_channel(channel).await {
                            let res = auth_client.login(username, password).await;
                            
                            // Map gRPC Result to Application LoginResult
                            let outcome = match res {
                                Ok(resp) => crate::pages::login::logic::LoginResult::Success(resp),
                                Err(e) => crate::pages::login::logic::LoginResult::Failure(e.to_string()),
                            };
                            let _ = sender.send(outcome).await;
                        }
                    });
                }
                AppAction::SetCommandMessage(msg) => {
                    state.interaction.command_message = msg;
                }
                AppAction::HideDialog => state.ui.dialog.hide(),
                AppAction::Navigate(view) => {
                    // Handle navigation logic here
                }
                _ => {}
            }
        }

        // 3. Global logic (Toggle sidebar, etc)
        if let ActionResolution::GlobalLogic(action) = resolution {
            match action.as_str() {
                "toggle_sidebar" => state.ui.show_sidebar = !state.ui.show_sidebar,
                "force_quit" => { let _ = terminal.cleanup(); std::process::exit(0); }
                _ => {}
            }
        }
    }
}
