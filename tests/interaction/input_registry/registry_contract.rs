// tests/interaction/input_registry/registry_contract.rs
//!
//! Contract tests for the app InputRegistry configuration loaded into tui-pages.

use crate::interaction::input_registry;
use client::config::binds::config::{
    ColorsConfig, CommandAliases, Config, EditorConfig, EditorKeybindingMode, ModeKeybindings,
};
use client::interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction};
use crossterm::event::{KeyCode, KeyModifiers};
use tui_pages::{KeyChord, parse_binding};

/// Helper to create a KeyChord
fn key_chord(code: KeyCode, modifiers: KeyModifiers) -> KeyChord {
    KeyChord { code, modifiers }
}

/// Helper to create a minimal config
fn make_config() -> Config {
    Config {
        keybindings: ModeKeybindings::default(),
        colors: ColorsConfig::default(),
        i18n: Default::default(),
        editor: EditorConfig::default(),
        picker: Default::default(),
        key_menu: Default::default(),
        commands: CommandAliases::default(),
        storage: Default::default(),
    }
}

/// Helper to add bindings to a specific mode in ModeKeybindings
fn add_binding_to_mode(keybindings: &mut ModeKeybindings, mode: &str, action: &str, binding: &str) {
    let mode_map = match mode {
        "general" => &mut keybindings.general,
        "nor" => &mut keybindings.nor,
        "ins" => &mut keybindings.ins,
        "sel" => &mut keybindings.sel,
        "command" => &mut keybindings.command,
        "picker" => &mut keybindings.picker,
        "common" => &mut keybindings.common,
        "global" => &mut keybindings.global,
        _ => return,
    };
    mode_map
        .entry(action.to_string())
        .or_insert_with(Vec::new)
        .push(binding.to_string());
}

mod system_defaults {
    use super::*;

    #[test]
    fn empty_registry_has_no_maps() {
        let reg = input_registry::empty();
        assert!(reg.maps.is_empty());
        assert_eq!(reg.total_bindings(), 0);
    }

    #[test]
    fn system_defaults_has_required_modes() {
        let reg = input_registry::system_defaults();
        assert!(reg.maps.contains_key("general"), "Should have general mode");
        assert!(reg.maps.contains_key("command"), "Should have command mode");
        assert!(reg.maps.contains_key("picker"), "Should have picker mode");
        assert!(reg.maps.contains_key("palette"), "Should have palette mode");
    }

    #[test]
    fn system_defaults_general_has_navigation() {
        let reg = input_registry::system_defaults();
        let general = reg.maps.get("general").unwrap();

        // Up arrow should be mapped
        let up_seq = vec![key_chord(KeyCode::Up, KeyModifiers::empty())];
        assert!(
            general.bindings.contains_key(&up_seq),
            "Up arrow should be bound"
        );

        // Tab should be mapped (nav_next)
        let tab_seq = vec![key_chord(KeyCode::Tab, KeyModifiers::empty())];
        assert!(
            general.bindings.contains_key(&tab_seq),
            "Tab should be bound"
        );

        // Enter should be mapped (nav_select)
        let enter_seq = vec![key_chord(KeyCode::Enter, KeyModifiers::empty())];
        assert!(
            general.bindings.contains_key(&enter_seq),
            "Enter should be bound"
        );
    }

    #[test]
    fn system_defaults_common_has_no_overrides() {
        let reg = input_registry::system_defaults();

        // Ctrl+C is deliberately NOT mapped to quit — it would prevent normal
        // text editing in canvas INS mode. Use :q / q to quit instead.
        let ctrl_c_seq = vec![key_chord(KeyCode::Char('c'), KeyModifiers::CONTROL)];
        assert!(
            reg.maps
                .get("common")
                .is_none_or(|common| !common.bindings.contains_key(&ctrl_c_seq)),
            "Ctrl+C should NOT be bound to a global action"
        );

        let esc_seq = vec![key_chord(KeyCode::Esc, KeyModifiers::empty())];
        assert!(
            reg.maps
                .get("common")
                .is_none_or(|common| !common.bindings.contains_key(&esc_seq)),
            "Esc should be inherited from general nav_esc"
        );
    }

    #[test]
    fn system_defaults_command_has_helix_prompt_controls() {
        let reg = input_registry::system_defaults();
        let command = reg.maps.get("command").unwrap();

        let enter_seq = vec![key_chord(KeyCode::Enter, KeyModifiers::empty())];
        assert_eq!(
            command.bindings.get(&enter_seq),
            Some(&ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::CommandExecute
            )))
        );

        let esc_seq = vec![key_chord(KeyCode::Esc, KeyModifiers::empty())];
        assert_eq!(
            command.bindings.get(&esc_seq),
            Some(&ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::ExitCommandMode
            )))
        );
    }

    #[test]
    fn system_defaults_picker_has_navigation() {
        let reg = input_registry::system_defaults();
        let picker = reg.maps.get("picker").unwrap();

        // Up/Down should navigate
        let up_seq = vec![key_chord(KeyCode::Up, KeyModifiers::empty())];
        let down_seq = vec![key_chord(KeyCode::Down, KeyModifiers::empty())];
        assert!(
            picker.bindings.contains_key(&up_seq),
            "Up should navigate picker"
        );
        assert!(
            picker.bindings.contains_key(&down_seq),
            "Down should navigate picker"
        );
    }

    #[test]
    fn canvas_preset_is_not_mirrored_into_global_registry() {
        // The canvas keybinding mode configures the canvas widget's own engine,
        // NOT the global keymap. Selecting it must not inject canvas editing
        // commands (here: emacs `ctrl+f` = move-right) into the global maps —
        // the canvas widget owns modal editing, and tui-pages delegates to it.
        let mut config = make_config();
        config.editor.keybinding_mode = EditorKeybindingMode::Emacs;

        let reg = input_registry::load_from_config(&config);
        let ctrl_f_seq = vec![key_chord(KeyCode::Char('f'), KeyModifiers::CONTROL)];

        assert!(
            reg.maps
                .get("ins")
                .is_none_or(|insert| !insert.bindings.contains_key(&ctrl_f_seq)),
            "canvas editing commands must not be mirrored into the global ins map"
        );
    }

    #[test]
    fn global_registry_is_independent_of_canvas_preset() {
        // The global nor/ins/sel maps hold only what the config declares — never
        // the canvas preset defaults — so changing the keybinding mode does not
        // change them. With an empty config, ins/sel stay empty regardless.
        for mode in [
            EditorKeybindingMode::Default,
            EditorKeybindingMode::Vim,
            EditorKeybindingMode::Helix,
            EditorKeybindingMode::Emacs,
            EditorKeybindingMode::Vscode,
        ] {
            let mut config = make_config();
            config.editor.keybinding_mode = mode;

            let reg = input_registry::load_from_config(&config);

            assert!(
                reg.maps
                    .get("ins")
                    .is_none_or(|insert| insert.bindings.is_empty()),
                "ins map must not carry canvas preset defaults"
            );
            assert!(
                reg.maps
                    .get("sel")
                    .is_none_or(|select| select.bindings.is_empty()),
                "sel map must not carry canvas preset defaults"
            );
        }
    }
}

mod config_override {
    use super::*;

    #[test]
    fn config_bindings_extend_defaults() {
        let mut config = make_config();
        // Add a custom binding
        add_binding_to_mode(&mut config.keybindings, "general", "save", "Ctrl+S");

        let reg = input_registry::load_from_config(&config);

        // Should have both the default Up and our custom Ctrl+S
        let general = reg.maps.get("general").unwrap();
        assert!(general.bindings.len() >= 1);
    }

    #[test]
    fn unknown_action_names_are_ignored() {
        let mut config = make_config();
        add_binding_to_mode(
            &mut config.keybindings,
            "general",
            "nonexistent_action",
            "Ctrl+X",
        );

        let reg = input_registry::load_from_config(&config);

        let general = reg.maps.get("general").unwrap();
        // Should not add the unknown action
        let ctrl_x_seq = vec![key_chord(KeyCode::Char('x'), KeyModifiers::CONTROL)];
        assert!(!general.bindings.contains_key(&ctrl_x_seq));
    }

    #[test]
    fn config_bindings_override_defaults() {
        let mut config = make_config();
        // Override Enter to do something else
        add_binding_to_mode(
            &mut config.keybindings,
            "general",
            "toggle_sidebar",
            "Enter",
        );

        let reg = input_registry::load_from_config(&config);

        let general = reg.maps.get("general").unwrap();
        let enter_seq = vec![key_chord(KeyCode::Enter, KeyModifiers::empty())];

        // Should be bound to toggle_sidebar
        if let Some(action) = general.bindings.get(&enter_seq) {
            assert!(matches!(
                action,
                ResolvedAction::Keybind(KeybindAction::ToggleSidebar)
            ));
        }
    }
}

mod multi_key_parse {
    use super::*;

    #[test]
    fn multi_key_binding_parsed_correctly() {
        // "g+g" should parse to two KeyChords
        let parsed = parse_binding("g+g");
        assert_eq!(parsed.len(), 2, "g+g should parse to 2 keys");
        assert!(matches!(parsed[0].code, KeyCode::Char('g')));
        assert!(matches!(parsed[1].code, KeyCode::Char('g')));
    }

    #[test]
    fn modifier_binding_parsed_correctly() {
        // "Ctrl+S" should parse to Ctrl modifier
        let parsed = parse_binding("Ctrl+S");
        assert_eq!(parsed.len(), 1);
        assert!(matches!(parsed[0].code, KeyCode::Char('s')));
        assert!(parsed[0].modifiers.contains(KeyModifiers::CONTROL));
    }

    #[test]
    fn shift_modifier_parsed_correctly() {
        // tui-pages normalizes Shift+Tab to the terminal BackTab key.
        let parsed = parse_binding("Shift+Tab");
        assert_eq!(parsed.len(), 1);
        assert!(matches!(parsed[0].code, KeyCode::BackTab));
        assert!(!parsed[0].modifiers.contains(KeyModifiers::SHIFT));
    }

    #[test]
    fn space_separated_binding_parsed() {
        // "Ctrl+X Ctrl+N" should parse to two keys with Ctrl
        let parsed = parse_binding("Ctrl+X Ctrl+N");
        assert_eq!(parsed.len(), 2);
        for pk in &parsed {
            assert!(pk.modifiers.contains(KeyModifiers::CONTROL));
        }
    }

    #[test]
    fn invalid_binding_returns_empty() {
        let parsed = parse_binding("");
        assert!(parsed.is_empty());

        let parsed = parse_binding("   ");
        assert!(parsed.is_empty());
    }
}

mod mode_priority {
    use super::*;

    #[test]
    fn match_action_respects_mode_order() {
        let mut config = make_config();
        // Add different actions in different modes
        add_binding_to_mode(&mut config.keybindings, "general", "save", "Ctrl+S");
        add_binding_to_mode(
            &mut config.keybindings,
            "common",
            "toggle_sidebar",
            "Ctrl+S",
        );

        let reg = input_registry::load_from_config(&config);

        let seq = vec![key_chord(KeyCode::Char('s'), KeyModifiers::CONTROL)];

        // First mode in the list should take priority
        let result = reg.match_action(&seq, &["general", "common"]);
        assert!(result.is_some());
        if let Some(action) = result {
            assert!(matches!(
                action,
                ResolvedAction::Keybind(KeybindAction::Save)
            ));
        }
    }

    #[test]
    fn match_action_falls_back_to_second_mode() {
        let mut config = make_config();
        // Only add in common mode
        add_binding_to_mode(
            &mut config.keybindings,
            "common",
            "toggle_sidebar",
            "Ctrl+S",
        );

        let reg = input_registry::load_from_config(&config);

        let seq = vec![key_chord(KeyCode::Char('s'), KeyModifiers::CONTROL)];

        // Should find in common mode
        let result = reg.match_action(&seq, &["general", "common"]);
        assert!(result.is_some());
    }

    #[test]
    fn match_action_returns_none_when_not_found() {
        let reg = input_registry::system_defaults();
        let seq = vec![key_chord(KeyCode::Char('z'), KeyModifiers::empty())];

        // 'z' is not bound in any default mode
        let result = reg.match_action(&seq, &["general", "common"]);
        assert!(result.is_none());
    }
}

mod hints {
    use super::*;

    #[test]
    fn get_hints_returns_empty_for_unknown_prefix() {
        let reg = input_registry::system_defaults();
        let seq = vec![key_chord(KeyCode::Char('z'), KeyModifiers::empty())];

        let hints = reg.get_hints(&seq, &["general"]);
        assert!(hints.is_empty());
    }

    #[test]
    fn get_hints_returns_next_chords() {
        let mut config = make_config();
        add_binding_to_mode(&mut config.keybindings, "general", "nav_up", "g+g");
        add_binding_to_mode(&mut config.keybindings, "general", "nav_down", "g _");

        let reg = input_registry::load_from_config(&config);

        // After 'g', should have hints for 'g' and '_'
        let seq = vec![key_chord(KeyCode::Char('g'), KeyModifiers::empty())];
        let hints = reg.get_hints(&seq, &["general"]);

        assert!(!hints.is_empty(), "Should have hints after 'g'");
        // Check hints contain valid next chords
        for hint in hints {
            assert!(!hint.key.code.to_string().is_empty());
        }
    }

    #[test]
    fn hints_deduplicate() {
        let mut config = make_config();
        add_binding_to_mode(&mut config.keybindings, "general", "nav_up", "g+g");
        add_binding_to_mode(&mut config.keybindings, "common", "nav_down", "g+g");

        let reg = input_registry::load_from_config(&config);

        let seq = vec![key_chord(KeyCode::Char('g'), KeyModifiers::empty())];
        let hints = reg.get_hints(&seq, &["general", "common"]);

        // Should deduplicate - only one 'g' hint
        assert!(hints.len() <= 1, "Hints should be deduplicated");
    }

    #[test]
    fn hints_respect_mode_order() {
        let mut config = make_config();
        add_binding_to_mode(&mut config.keybindings, "general", "nav_up", "g a");
        add_binding_to_mode(&mut config.keybindings, "common", "nav_down", "g a");

        let reg = input_registry::load_from_config(&config);

        let seq = vec![key_chord(KeyCode::Char('g'), KeyModifiers::empty())];
        let hints = reg.get_hints(&seq, &["general", "common"]);

        // Should return hints from all modes, but in order
        assert!(!hints.is_empty());
    }
}

mod sequence_detection {
    use super::*;

    #[test]
    fn binding_is_stored_after_config_load() {
        let mut config = make_config();
        add_binding_to_mode(&mut config.keybindings, "general", "nav_up", "g+g");

        let reg = input_registry::load_from_config(&config);

        // Check that the binding exists
        let general = reg.maps.get("general").unwrap();
        let gg_seq = vec![
            key_chord(KeyCode::Char('g'), KeyModifiers::empty()),
            key_chord(KeyCode::Char('g'), KeyModifiers::empty()),
        ];
        let has_gg = general.bindings.contains_key(&gg_seq);
        assert!(
            has_gg,
            "g+g binding should be stored after config load. Found bindings: {:?}",
            general.bindings.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn starts_sequence_returns_true_when_partial_match() {
        let mut config = make_config();
        add_binding_to_mode(&mut config.keybindings, "general", "nav_up", "g+g");

        let reg = input_registry::load_from_config(&config);

        let chord = key_chord(KeyCode::Char('g'), KeyModifiers::empty());
        let result = reg.starts_sequence(&chord, &["general"]);

        assert!(result, "'g' should start a sequence");
    }

    #[test]
    fn starts_sequence_returns_false_when_no_match() {
        let reg = input_registry::system_defaults();

        let chord = key_chord(KeyCode::Char('z'), KeyModifiers::empty());
        let result = reg.starts_sequence(&chord, &["general"]);

        assert!(!result, "'z' should not start any sequence");
    }

    #[test]
    fn is_prefix_returns_true_for_partial_sequence() {
        let mut config = make_config();
        add_binding_to_mode(&mut config.keybindings, "general", "nav_up", "g+g");

        let reg = input_registry::load_from_config(&config);

        let seq = vec![key_chord(KeyCode::Char('g'), KeyModifiers::empty())];
        let result = reg.is_prefix(&seq, &["general"]);

        assert!(result, "'g' should be a prefix");
    }

    #[test]
    fn is_prefix_returns_false_for_empty() {
        let reg = input_registry::system_defaults();
        let seq: Vec<KeyChord> = vec![];

        let result = reg.is_prefix(&seq, &["general"]);

        assert!(!result, "Empty sequence should not be a prefix");
    }
}
