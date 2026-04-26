// client/src/lib.rs

#![allow(clippy::uninlined_format_args)]
pub mod action_engine;
pub mod action_handlers;
pub mod bottom_panel;
pub mod buffer;
pub mod command_pipeline;
pub mod components;
pub mod config;
pub mod dialog;
pub mod executor;
pub mod focus_manager;
pub mod fullscreen_pane;
pub mod input_pipeline;
pub mod modes;
pub mod movement;
pub mod navigation;
pub mod pages;
pub mod picker;
pub mod search;
pub mod services;
pub mod sidebar;
pub mod state;
pub mod steel;
pub mod tui;
pub mod ui;
pub mod utils;

pub use ui::run_ui;
