// client/src/lib.rs
pub mod ui;
pub mod tui;
pub mod config;
pub mod state;
pub mod components;
pub mod modes;
pub mod services;
pub mod utils;
pub mod buffer;
pub mod sidebar;
pub mod dialog;
pub mod search;
pub mod bottom_panel;
pub mod pages;
pub mod movement;
pub mod input_pipeline;
pub mod action_engine;
pub mod executor;
pub mod focus_manager;
pub mod action_handlers;
pub mod command_pipeline;
pub mod events;
pub mod navigation;

pub use ui::run_ui;

