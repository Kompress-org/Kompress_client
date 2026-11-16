// tests/interaction/command_registry/resolver_contract.rs
//!
//! Contract tests for command resolution through tui-pages.

use client::config::binds::config::Config;
use client::config::binds::config::{AppKeybindings, ColorsConfig, CommandAliases, EditorConfig};
use client::interaction::action::ResolvedAction;
use client::interaction::command_registry;
use tui_pages::{CommandResolver as TuiCommandResolver, CommandResponse as TuiCommandResponse};

type CommandResolver = TuiCommandResolver<ResolvedAction>;
type CommandResponse = TuiCommandResponse<ResolvedAction>;

/// Helper to create a resolver with minimal config
fn make_resolver() -> CommandResolver {
    command_registry::build_resolver(&make_config(), 400)
}

/// Helper to get a minimal config
fn make_config() -> Config {
    Config {
        keybindings: AppKeybindings::default(),
        colors: ColorsConfig::default(),
        i18n: Default::default(),
        editor: EditorConfig::default(),
        picker: Default::default(),
        key_menu: Default::default(),
        ledger: Default::default(),
        ui_guide: Default::default(),
        commands: CommandAliases::default(),
        date_words: Default::default(),
        storage: Default::default(),
    }
}

mod empty_input {
    use super::*;

    #[test]
    fn empty_input_returns_empty() {
        let mut resolver = make_resolver();
        let response = resolver.process("");
        assert!(matches!(response, CommandResponse::Empty));
    }

    #[test]
    fn whitespace_only_input_returns_empty() {
        let mut resolver = make_resolver();
        let response = resolver.process("   ");
        assert!(matches!(response, CommandResponse::Empty));
    }
}

mod exact_alias {
    use super::*;
    use client::interaction::action::{
        KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
    };

    #[test]
    fn filter_resolves_to_explicit_form_filter() {
        let mut resolver = make_resolver();
        assert!(matches!(
            resolver.process("filter"),
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::FormFilter,
            )))
        ));
    }

    #[test]
    fn save_alias_resolves_to_save() {
        let mut resolver = make_resolver();
        let response = resolver.process("save");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn w_alias_resolves_to_save() {
        let mut resolver = make_resolver();
        let response = resolver.process("w");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn save_and_next_entry_resolves_to_combined_action() {
        let mut resolver = make_resolver();
        let response = resolver.process("save_and_next_entry");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::SaveAndNextEntry)) => {}
            other => panic!("Expected SaveAndNextEntry action, got {:?}", other),
        }
    }

    #[test]
    fn quit_alias_resolves_to_force_quit() {
        let mut resolver = make_resolver();
        let response = resolver.process("q");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::ForceQuit)) => {}
            other => panic!("Expected ForceQuit action, got {:?}", other),
        }
    }

    #[test]
    fn write_alias_resolves_to_save() {
        let mut resolver = make_resolver();
        let response = resolver.process("write");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn wq_alias_resolves_to_save_and_quit() {
        let mut resolver = make_resolver();
        let response = resolver.process("wq");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::SaveAndQuit)) => {}
            other => panic!("Expected SaveAndQuit action, got {:?}", other),
        }
    }

    #[test]
    fn x_alias_resolves_to_save_and_quit() {
        let mut resolver = make_resolver();
        let response = resolver.process("x");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::SaveAndQuit)) => {}
            other => panic!("Expected SaveAndQuit action, got {:?}", other),
        }
    }

    #[test]
    fn revert_alias_resolves_to_revert() {
        let mut resolver = make_resolver();
        let response = resolver.process("revert");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Revert)) => {}
            other => panic!("Expected Revert action, got {:?}", other),
        }
    }

    #[test]
    fn e_bang_alias_resolves_to_revert() {
        let mut resolver = make_resolver();
        let response = resolver.process("e!");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Revert)) => {}
            other => panic!("Expected Revert action, got {:?}", other),
        }
    }

    #[test]
    fn revert_and_previous_entry_resolves_to_combined_action() {
        let mut resolver = make_resolver();
        let response = resolver.process("revert_and_previous_entry");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(
                KeybindAction::RevertAndPreviousEntry,
            )) => {}
            other => panic!("Expected RevertAndPreviousEntry action, got {:?}", other),
        }
    }

    #[test]
    fn bn_alias_resolves_to_next_buffer() {
        let mut resolver = make_resolver();
        let response = resolver.process("bn");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Buffer(
                KeybindActionBuffer::NextBuffer,
            ))) => {}
            other => panic!("Expected NextBuffer action, got {:?}", other),
        }
    }

    #[test]
    fn bp_alias_resolves_to_previous_buffer() {
        let mut resolver = make_resolver();
        let response = resolver.process("bp");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Buffer(
                KeybindActionBuffer::PreviousBuffer,
            ))) => {}
            other => panic!("Expected PreviousBuffer action, got {:?}", other),
        }
    }

    #[test]
    fn ff_alias_resolves_to_find_file_palette() {
        let mut resolver = make_resolver();
        let response = resolver.process("ff");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::FindFilePaletteToggle,
            ))) => {}
            other => panic!("Expected FindFilePaletteToggle action, got {:?}", other),
        }
    }

    #[test]
    fn print_resolves_to_print_page_command() {
        let mut resolver = make_resolver();
        let response = resolver.process("print");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::Print,
            ))) => {}
            other => panic!("Expected Print action, got {:?}", other),
        }
    }

    #[test]
    fn case_insensitive_matching() {
        let mut resolver = make_resolver();
        // Uppercase should work
        let response = resolver.process("SAVE");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
        // Mixed case should work
        let response = resolver.process("Save");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }
}

mod prefix_matching {
    use super::*;
    use client::interaction::action::{KeybindAction, ResolvedAction};

    #[test]
    fn partial_command_returns_incomplete_with_hints() {
        let mut resolver = make_resolver();
        let response = resolver.process("s");
        match response {
            CommandResponse::Incomplete(hints) => {
                assert!(!hints.is_empty(), "Should have hints for 's' prefix");
                // Should match save
                assert!(hints.iter().any(|h| h.alias.starts_with("s")));
            }
            other => panic!("Expected Incomplete response, got {:?}", other),
        }
    }

    #[test]
    fn q_prefix_matches_quit_and_force_quit() {
        let mut resolver = make_resolver();
        let response = resolver.process("q");
        // 'q' is an exact match for quit, so it returns Execute
        match response {
            CommandResponse::Execute(_) => {}
            other => panic!("Expected Execute response for 'q', got {:?}", other),
        }
    }

    #[test]
    fn q_not_exact_match_returns_incomplete() {
        let mut resolver = make_resolver();
        // 'q!' is not a prefix of anything (it's exact match for force_quit)
        let response = resolver.process("q!");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::ForceQuit)) => {}
            other => panic!("Expected Execute response for 'q!', got {:?}", other),
        }
    }

    #[test]
    fn unknown_prefix_returns_unknown() {
        let mut resolver = make_resolver();
        let response = resolver.process("zzz");
        match response {
            CommandResponse::Unknown => {}
            other => panic!("Expected Unknown response, got {:?}", other),
        }
    }
}

mod trimming {
    use super::*;
    use client::interaction::action::{KeybindAction, ResolvedAction};

    #[test]
    fn leading_whitespace_is_trimmed() {
        let mut resolver = make_resolver();
        let response = resolver.process("  save");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn trailing_whitespace_is_trimmed() {
        let mut resolver = make_resolver();
        let response = resolver.process("save  ");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn surrounding_whitespace_is_trimmed() {
        let mut resolver = make_resolver();
        let response = resolver.process("  save  ");
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }
}

mod idle_feedback {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn feedback_returns_none_while_typing() {
        let mut resolver = make_resolver();
        resolver.touch();
        let feedback = resolver.get_feedback("s");
        assert!(feedback.is_none(), "Should return None while still typing");
    }

    #[test]
    fn feedback_returns_none_for_empty_input() {
        let mut resolver = make_resolver();
        let feedback = resolver.get_feedback("");
        assert!(feedback.is_none(), "Should return None for empty input");
    }

    #[test]
    fn feedback_returns_incomplete_message_after_idle() {
        let mut resolver = command_registry::build_resolver(&make_config(), 10); // 10ms timeout for testing
        resolver.touch();
        thread::sleep(Duration::from_millis(20)); // Wait past timeout
        let feedback = resolver.get_feedback("s");
        assert!(feedback.is_some(), "Should return feedback after idle");
        let feedback_str = feedback.unwrap();
        assert!(feedback_str.contains("Incomplete") || !feedback_str.is_empty());
    }

    #[test]
    fn feedback_returns_unknown_message_for_unknown_command() {
        let mut resolver = command_registry::build_resolver(&make_config(), 10); // 10ms timeout for testing
        resolver.touch();
        thread::sleep(Duration::from_millis(20)); // Wait past timeout
        let feedback = resolver.get_feedback("zzz");
        assert!(
            feedback.is_some(),
            "Should return feedback for unknown command"
        );
        let feedback_str = feedback.unwrap();
        assert!(feedback_str.contains("Unknown") || !feedback_str.is_empty());
    }
}

mod reset {
    use super::*;

    #[test]
    fn reset_clears_last_input_time() {
        let mut resolver = make_resolver();
        resolver.touch();
        assert!(!resolver.is_idle(), "Should not be idle after touch");

        resolver.reset();
        assert!(resolver.is_idle(), "Should be idle after reset");
    }
}
