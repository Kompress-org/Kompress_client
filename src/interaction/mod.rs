//! User interaction pipeline built around tui-pages.
//!
//! This module owns app-specific actions, routing policy, orchestration, and
//! config-to-registry builders. Generic input, command, focus, and dialog
//! primitives come from tui-pages.

pub mod action;
pub mod actions;
pub mod command_registry;
pub mod input_context;
pub mod orchestrator;
pub mod routing;
