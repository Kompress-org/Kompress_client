// client/src/lib.rs

#![allow(clippy::uninlined_format_args)]
pub mod bottom_panel;
pub mod buffer;
pub mod command_palette;
pub mod components;
pub mod config;
pub mod connection_management;
pub mod dialog;
pub mod editor_instance;
pub mod executor;
pub mod focus_manager;
pub mod fullscreen_pane;
pub mod i18n;
pub mod interaction;
pub mod key_menu;
pub mod link_display;
pub mod modes;
pub mod navigation;
pub mod pages;
pub mod picker;
pub mod security;
pub mod services;
pub mod sidebar;
pub mod ssh_auth;
pub mod state;
pub mod steel;
pub mod table_scope;
#[cfg(feature = "text-template")]
pub mod text_template;
pub mod tui;
pub mod ui;
pub mod ui_guide;
#[cfg(test)]
mod ui_guide_conformance;
pub mod utils;

pub use ui::run_ui;
