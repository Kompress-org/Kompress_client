// src/navigation/mod.rs

pub mod router;
// pub mod event;
pub mod coordinator;

pub use coordinator::{NavigationCoordinator, NavigationEvent, NavigationResult};
pub use router::{Page, Router};
// pub use event::AppEvent;
