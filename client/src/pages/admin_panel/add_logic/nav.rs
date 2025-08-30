// src/pages/admin_panel/add_logic/nav.rs

use anyhow::Result;
use tokio::sync::mpsc;

pub type SaveLogicResultSender = mpsc::Sender<Result<String>>;
