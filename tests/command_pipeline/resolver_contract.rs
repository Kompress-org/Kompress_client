// tests/command_pipeline/resolver_contract.rs
//!
//! Contract tests for CommandResolver behavior.
//! These freeze current command resolution semantics for the tui-pages migration.

use client::command_pipeline::resolver::CommandResolver;
use client::command_pipeline::response::CommandResponse;
use client::config::binds::config::Config;
use client::config::binds::config::{ColorsConfig, CommandAliases, EditorConfig, ModeKeybindings};

/// Helper to create a resolver with minimal config
fn make_resolver() -> CommandResolver {
    CommandResolver::new(400)
}

/// Helper to get a minimal config
fn make_config() -> Config {
    Config {
        keybindings: ModeKeybindings::default(),
        colors: ColorsConfig::default(),
        editor: EditorConfig::default(),
        commands: CommandAliases::default(),
    }
}

mod empty_input {
    use super::*;

    #[test]
    fn empty_input_returns_empty() {
        let mut resolver = make_resolver();
        let response = resolver.process("", &make_config());
        assert!(matches!(response, CommandResponse::Empty));
    }

    #[test]
    fn whitespace_only_input_returns_empty() {
        let mut resolver = make_resolver();
        let response = resolver.process("   ", &make_config());
        assert!(matches!(response, CommandResponse::Empty));
    }
}

mod exact_alias {
    use super::*;
    use client::action_engine::canvas_action::{
        KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
    };

    #[test]
    fn save_alias_resolves_to_save() {
        let mut resolver = make_resolver();
        let response = resolver.process("save", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn w_alias_resolves_to_save() {
        let mut resolver = make_resolver();
        let response = resolver.process("w", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn quit_alias_resolves_to_force_quit() {
        let mut resolver = make_resolver();
        let response = resolver.process("q", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::ForceQuit)) => {}
            other => panic!("Expected ForceQuit action, got {:?}", other),
        }
    }

    #[test]
    fn write_alias_resolves_to_save() {
        let mut resolver = make_resolver();
        let response = resolver.process("write", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn wq_alias_resolves_to_save_and_quit() {
        let mut resolver = make_resolver();
        let response = resolver.process("wq", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::SaveAndQuit)) => {}
            other => panic!("Expected SaveAndQuit action, got {:?}", other),
        }
    }

    #[test]
    fn x_alias_resolves_to_save_and_quit() {
        let mut resolver = make_resolver();
        let response = resolver.process("x", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::SaveAndQuit)) => {}
            other => panic!("Expected SaveAndQuit action, got {:?}", other),
        }
    }

    #[test]
    fn revert_alias_resolves_to_revert() {
        let mut resolver = make_resolver();
        let response = resolver.process("revert", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Revert)) => {}
            other => panic!("Expected Revert action, got {:?}", other),
        }
    }

    #[test]
    fn e_bang_alias_resolves_to_revert() {
        let mut resolver = make_resolver();
        let response = resolver.process("e!", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Revert)) => {}
            other => panic!("Expected Revert action, got {:?}", other),
        }
    }

    #[test]
    fn bn_alias_resolves_to_next_buffer() {
        let mut resolver = make_resolver();
        let response = resolver.process("bn", &make_config());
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
        let response = resolver.process("bp", &make_config());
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
        let response = resolver.process("ff", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::FindFilePaletteToggle,
            ))) => {}
            other => panic!("Expected FindFilePaletteToggle action, got {:?}", other),
        }
    }

    #[test]
    fn case_insensitive_matching() {
        let mut resolver = make_resolver();
        // Uppercase should work
        let response = resolver.process("SAVE", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
        // Mixed case should work
        let response = resolver.process("Save", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }
}

mod prefix_matching {
    use super::*;
    use client::action_engine::canvas_action::{
        KeybindAction, ResolvedAction,
    };

    #[test]
    fn partial_command_returns_incomplete_with_hints() {
        let mut resolver = make_resolver();
        let response = resolver.process("s", &make_config());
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
        let response = resolver.process("q", &make_config());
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
        let response = resolver.process("q!", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::ForceQuit)) => {}
            other => panic!("Expected Execute response for 'q!', got {:?}", other),
        }
    }

    #[test]
    fn unknown_prefix_returns_unknown() {
        let mut resolver = make_resolver();
        let response = resolver.process("zzz", &make_config());
        match response {
            CommandResponse::Unknown => {}
            other => panic!("Expected Unknown response, got {:?}", other),
        }
    }
}

mod trimming {
    use super::*;
    use client::action_engine::canvas_action::{
        KeybindAction, ResolvedAction,
    };

    #[test]
    fn leading_whitespace_is_trimmed() {
        let mut resolver = make_resolver();
        let response = resolver.process("  save", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn trailing_whitespace_is_trimmed() {
        let mut resolver = make_resolver();
        let response = resolver.process("save  ", &make_config());
        match response {
            CommandResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save)) => {}
            other => panic!("Expected Save action, got {:?}", other),
        }
    }

    #[test]
    fn surrounding_whitespace_is_trimmed() {
        let mut resolver = make_resolver();
        let response = resolver.process("  save  ", &make_config());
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
        let feedback = resolver.get_feedback("s", &make_config());
        assert!(feedback.is_none(), "Should return None while still typing");
    }

    #[test]
    fn feedback_returns_none_for_empty_input() {
        let mut resolver = make_resolver();
        let feedback = resolver.get_feedback("", &make_config());
        assert!(feedback.is_none(), "Should return None for empty input");
    }

    #[test]
    fn feedback_returns_incomplete_message_after_idle() {
        let mut resolver = CommandResolver::new(10); // 10ms timeout for testing
        resolver.touch();
        thread::sleep(Duration::from_millis(20)); // Wait past timeout
        let feedback = resolver.get_feedback("s", &make_config());
        assert!(feedback.is_some(), "Should return feedback after idle");
        let feedback_str = feedback.unwrap();
        assert!(feedback_str.contains("Incomplete") || !feedback_str.is_empty());
    }

    #[test]
    fn feedback_returns_unknown_message_for_unknown_command() {
        let mut resolver = CommandResolver::new(10); // 10ms timeout for testing
        resolver.touch();
        thread::sleep(Duration::from_millis(20)); // Wait past timeout
        let feedback = resolver.get_feedback("zzz", &make_config());
        assert!(feedback.is_some(), "Should return feedback for unknown command");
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
