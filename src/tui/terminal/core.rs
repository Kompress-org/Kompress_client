// src/tui/terminal/core.rs

use anyhow::Result;
use crossterm::{event::Event, execute};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, Write, stdout};
use std::time::Duration;
use tui_pages::canvas::{CrosstermInputOptions, CrosstermInputSession};

pub struct TerminalCore {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
    input_session: CrosstermInputSession,
}

impl TerminalCore {
    pub fn new() -> Result<Self> {
        let input_session = CrosstermInputSession::install_with_options(
            CrosstermInputOptions::default().with_alternate_screen(true),
        )?;
        let stdout = stdout();
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self {
            terminal,
            input_session,
        })
    }

    pub fn draw<F>(&mut self, f: F) -> Result<()>
    where
        F: FnOnce(&mut ratatui::Frame),
    {
        execute!(
            self.terminal.backend_mut(),
            crossterm::terminal::BeginSynchronizedUpdate
        )?;
        let draw_result = self.terminal.draw(f).map(|_| ());
        let end_result = execute!(
            self.terminal.backend_mut(),
            crossterm::terminal::EndSynchronizedUpdate
        );
        draw_result?;
        end_result?;
        Ok(())
    }

    pub fn poll_event(&self, timeout: Duration) -> Result<bool> {
        Ok(self.input_session.poll_event(timeout)?)
    }

    pub fn read_event(&self) -> Result<Event> {
        Ok(self.input_session.read_event()?)
    }

    pub fn cleanup(&mut self) -> Result<()> {
        self.terminal.backend_mut().flush()?;
        self.input_session.uninstall()?;
        execute!(
            stdout(),
            crossterm::terminal::Clear(crossterm::terminal::ClearType::All)
        )?;
        Ok(())
    }
}

#[cfg(test)]
impl TerminalCore {
    /// No terminal is touched, so tests can drive the real key handling.
    pub(crate) fn headless() -> Result<Self> {
        let input_session = CrosstermInputSession::install_with_options(
            CrosstermInputOptions::default()
                .with_raw_mode(false)
                .with_bracketed_paste(false),
        )?;
        let terminal = Terminal::with_options(
            CrosstermBackend::new(stdout()),
            ratatui::TerminalOptions {
                viewport: ratatui::Viewport::Fixed(ratatui::layout::Rect::new(0, 0, 80, 24)),
            },
        )?;
        Ok(Self {
            terminal,
            input_session,
        })
    }
}

impl Drop for TerminalCore {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}
