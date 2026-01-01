// src/navigation/mod.rs

pub mod router;
pub mod coordinator;

pub use router::{Page, Router};
pub use coordinator::{NavigationCoordinator, NavigationEvent, NavigationResult};
