// src/executor/logic.rs

use crate::buffer::BufferNavigation;
use crate::bottom_panel::handler;
use crate::bottom_panel::handler::CommandHandler;
use crate::buffer::{AppView, BufferState, PrintContext, PrintPreviewData, get_view_layer};
use crate::config::binds::Config;
use crate::dialog::DialogResult;
use crate::dialog::state::DialogData;
use crate::editor_instance::EditorInstanceId;
use crate::executor::action::AppAction;
use crate::executor::global_handlers;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::executor::overlay_input;
use crate::focus_manager::{ClientFocusManager, FocusIntent, FocusManagerExt, FocusTarget};
use crate::interaction::action::KeybindDefaults;
use crate::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, KeybindActionPane, ResolvedAction,
};
use crate::interaction::routing::handler::ActionResolution;
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::NavigationCoordinator;
use crate::navigation::NavigationEvent;
use crate::navigation::{Page, Router};
use crate::pages::widgets::{PageCanvasOutcome, PageCanvasWidgets};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::normalize_view_for_role;
use crate::tui::terminal::core::TerminalCore;
use anyhow::{Context, Result, bail};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use tracing::debug;
use tui_pages::PaneSplit;
use tui_pages::canvas::CanvasAction;
use tui_pages::{ActionRouting, CommandResolver, KeyChord, RoutingOutcome};

/// Only routes to handlers, contains no business logic
pub struct ActionExecutor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientActionLayer {
    Canvas,
    CommandBar,
    FindFile,
    Picker,
    Page,
    Intro,
    Focus,
    Application,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ExpandedBufferTarget {
    Real {
        index: usize,
    },
    FormDraft {
        index: usize,
        path: String,
        position: u64,
    },
}

include!("logic/layers.rs");
include!("logic/application.rs");
include!("logic/page.rs");
include!("logic/global.rs");
include!("logic/picker.rs");
include!("logic/app_actions.rs");
