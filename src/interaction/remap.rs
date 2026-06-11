//! Runtime keybinding remap engine.
//!
//! A remap is a user override on top of the layered defaults
//! (tui-canvas preset → tui-pages defaults → config.toml). This module owns the
//! layer-agnostic core: validate the requested keys, edit the in-memory
//! [`Config`], and persist it back to `config.toml` so the remap survives a
//! restart. Which engine a binding belongs to (the global keymap vs. the canvas
//! modal engine) only matters for applying it *live* — see [`remap_layer_for`].

use crate::config::binds::config::Config;
use crate::interaction::input_registry::config_name_to_canvas_key_action;
use anyhow::{bail, Result};
use std::collections::HashMap;
use tui_pages::parse_binding;

/// Which input engine owns a binding once applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemapLayer {
    /// The global keymap ([`crate::interaction::input_registry`] / the pipeline).
    Keymap,
    /// The canvas modal engine (per-widget `CanvasKeyBindings`).
    Canvas,
}

/// The layer that owns `action_name` in `mode`. Canvas modal actions in the
/// `nor`/`ins`/`sel` modes go to the canvas engine; everything else (and any
/// action in the other modes) is a keymap binding.
pub fn remap_layer_for(mode: &str, action_name: &str) -> RemapLayer {
    let is_canvas_mode = matches!(mode, "nor" | "ins" | "sel");
    if is_canvas_mode && config_name_to_canvas_key_action(action_name).is_some() {
        RemapLayer::Canvas
    } else {
        RemapLayer::Keymap
    }
}

/// Every config mode section that can be remapped, in config order.
pub const REMAPPABLE_MODES: &[&str] = &[
    "general", "nor", "ins", "sel", "command", "picker", "common", "global",
];

fn mode_map_mut<'a>(
    config: &'a mut Config,
    mode: &str,
) -> Option<&'a mut HashMap<String, Vec<String>>> {
    let kb = &mut config.keybindings;
    Some(match mode {
        "general" => &mut kb.general,
        "nor" => &mut kb.nor,
        "ins" => &mut kb.ins,
        "sel" => &mut kb.sel,
        "command" => &mut kb.command,
        "picker" => &mut kb.picker,
        "common" => &mut kb.common,
        "global" => &mut kb.global,
        _ => return None,
    })
}

/// Ensure every key string parses to a non-empty chord sequence.
pub fn validate_keys(keys: &[String]) -> Result<()> {
    for key in keys {
        if parse_binding(key).is_empty() {
            bail!("invalid key binding: {:?}", key);
        }
    }
    Ok(())
}

/// Set (or, with an empty `keys`, clear) the binding for `action_name` in
/// `mode`, validate the keys, and persist the config to `config.toml`.
///
/// Returns the [`RemapLayer`] the binding belongs to, so the caller can apply it
/// live to the right engine (rebuild the pipeline for `Keymap`; refresh canvas
/// widget keybindings for `Canvas`).
pub fn remap_in_config(
    config: &mut Config,
    mode: &str,
    action_name: &str,
    keys: Vec<String>,
) -> Result<RemapLayer> {
    validate_keys(&keys)?;
    let layer = remap_layer_for(mode, action_name);

    let Some(map) = mode_map_mut(config, mode) else {
        bail!("unknown keybinding mode: {:?}", mode);
    };
    if keys.is_empty() {
        map.remove(action_name);
    } else {
        map.insert(action_name.to_string(), keys);
    }

    config.save()?;
    Ok(layer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_from(source: &str) -> Config {
        toml::from_str(source).unwrap()
    }

    #[test]
    fn layer_routing_splits_canvas_and_keymap() {
        assert_eq!(remap_layer_for("nor", "undo"), RemapLayer::Canvas);
        assert_eq!(remap_layer_for("ins", "suggestion_down"), RemapLayer::Canvas);
        // Non-canvas action in a canvas mode stays in the keymap.
        assert_eq!(remap_layer_for("nor", "force_quit"), RemapLayer::Keymap);
        // Canvas action name in a non-canvas mode is a keymap binding.
        assert_eq!(remap_layer_for("global", "undo"), RemapLayer::Keymap);
        assert_eq!(remap_layer_for("command", "command_execute"), RemapLayer::Keymap);
    }

    #[test]
    fn rejects_unparsable_keys() {
        assert!(validate_keys(&["ctrl+notakey".to_string()]).is_err());
        assert!(validate_keys(&["ctrl+s".to_string(), "tab".to_string()]).is_ok());
    }

    #[test]
    fn remap_edits_the_right_mode_and_reports_layer() {
        let mut config = config_from("[keybindings]\n");
        // Note: this does NOT persist in tests beyond editing the struct, since
        // `remap_in_config` calls save(); we instead exercise the editing via a
        // mode map directly to avoid touching the real file.
        let layer = remap_layer_for("nor", "undo");
        assert_eq!(layer, RemapLayer::Canvas);
        let map = mode_map_mut(&mut config, "nor").unwrap();
        map.insert("undo".to_string(), vec!["x".to_string()]);
        assert_eq!(config.keybindings.nor.get("undo"), Some(&vec!["x".to_string()]));
    }
}
