use crate::interaction::command_registry::{PROFILE_COMMAND, THEME_COMMAND};
use crate::navigation::Page;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinCommandResult {
    NotHandled,
    Incomplete,
    Handled,
}

pub fn execute_builtin_command(
    command: &str,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    current_page: &Page,
) -> BuiltinCommandResult {
    if command == THEME_COMMAND || command == PROFILE_COMMAND {
        return BuiltinCommandResult::Incomplete;
    }

    if let Some(theme_ref) = parse_argument(command, THEME_COMMAND) {
        if let Err(error) = state.load_theme(theme_ref) {
            state.interaction.pending_theme_message = Some(format!("[Theme Error: {error}]"));
        }
        return BuiltinCommandResult::Handled;
    }

    if let Some(profile_name) = parse_argument(command, PROFILE_COMMAND) {
        select_profile(state, profile_name);
        return BuiltinCommandResult::Handled;
    }

    if execute_form_row_command(command, state, grpc, current_page) {
        return BuiltinCommandResult::Handled;
    }

    BuiltinCommandResult::NotHandled
}

fn select_profile(state: &mut AppState, profile_name: &str) {
    if state
        .profile_tree
        .profiles
        .iter()
        .any(|profile| profile.name == profile_name)
    {
        if let Err(error) = state.set_selected_profile(Some(profile_name.to_string())) {
            tracing::error!("Failed to persist selected profile: {}", error);
        }
        state.interaction.pending_command_message =
            Some(format!("Selected profile: {profile_name}"));
    } else {
        state.interaction.pending_command_message =
            Some(format!("Profile not found: {profile_name}"));
    }
}

fn execute_form_row_command(
    command: &str,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    current_page: &Page,
) -> bool {
    let Some(record_id) = crate::pages::forms::picker::parse_form_row_command(command, true) else {
        return false;
    };
    let Page::Form(path) = current_page else {
        return false;
    };

    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            crate::pages::forms::picker::load_selected_record(state, grpc, path, record_id),
        )
    });
    state.interaction.pending_command_message = Some(match result {
        Ok(message) => message,
        Err(error) => format!("Failed to load row {}: {}", record_id, error),
    });
    true
}

fn parse_argument<'a>(command: &'a str, name: &str) -> Option<&'a str> {
    let mut parts = command.split_whitespace();
    if parts.next() != Some(name) {
        return None;
    }
    let argument = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    Some(argument)
}

#[cfg(test)]
mod tests {
    use super::parse_argument;

    #[test]
    fn command_argument_accepts_one_value() {
        assert_eq!(parse_argument("profile finance", "profile"), Some("finance"));
        assert_eq!(parse_argument("theme gruvbox", "theme"), Some("gruvbox"));
    }

    #[test]
    fn command_argument_rejects_missing_or_extra_values() {
        assert_eq!(parse_argument("profile", "profile"), None);
        assert_eq!(parse_argument("profile finance extra", "profile"), None);
    }
}
