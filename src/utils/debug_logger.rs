// client/src/utils/debug_logger.rs
use lazy_static::lazy_static;
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

lazy_static! {
    static ref UI_DEBUG_BUFFER: Arc<Mutex<VecDeque<(String, bool)>>> = Arc::new(Mutex::new(
        VecDeque::from([(String::from("Logger initialized..."), false)])
    ));
}

#[derive(Clone)]
pub struct UiDebugWriter;

impl Default for UiDebugWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl UiDebugWriter {
    pub fn new() -> Self {
        Self
    }
}

impl io::Write for UiDebugWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut buffer = UI_DEBUG_BUFFER.lock().map_err(|_| io::Error::other("UI debug buffer lock poisoned"))?;
        let message = String::from_utf8_lossy(buf).trim().to_string();
        let is_error = message.starts_with("ERROR");

        // Keep in memory for UI
        buffer.push_back((message.clone(), is_error));

        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// A public function to pop the next message from the front of the queue.
pub fn pop_next_debug_message() -> io::Result<Option<(String, bool)>> {
    Ok(UI_DEBUG_BUFFER.lock().map_err(|_| io::Error::other("UI debug buffer lock poisoned"))?.pop_front())
}

/// spawn a background thread that keeps draining UI_DEBUG_BUFFER
/// and writes messages into ui_debug.log continuously
pub fn spawn_file_logger(log_path: PathBuf) {
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::File::create(&log_path);
    thread::spawn(move || {
        loop {
            // pop one message if present
            match pop_next_debug_message() {
                Ok(Some((msg, _))) => {
                    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
                        let _ = writeln!(file, "{msg}");
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    eprintln!("UI debug logger stopped: {error}");
                    break;
                }
            }
            // small sleep to avoid burning CPU
            thread::sleep(Duration::from_millis(50));
        }
    });
}
