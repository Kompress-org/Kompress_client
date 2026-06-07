// src/tui/terminal/core.rs

use anyhow::Result;
use tui_pages::canvas::{CrosstermInputOptions, CrosstermInputSession};
use crossterm::{
    cursor::{EnableBlinking, Hide, MoveTo, SetCursorStyle, Show},
    event::Event,
    execute,
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::{self, stdout, Write};
use std::time::Duration;

pub struct TerminalCore {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
    input_session: CrosstermInputSession,
}

impl TerminalCore {
    pub fn new() -> Result<Self> {
        let input_session = CrosstermInputSession::install_with_options(
            CrosstermInputOptions::default().with_alternate_screen(true),
        )?;
        let mut stdout = stdout();
        execute!(stdout, SetCursorStyle::SteadyBlock, EnableBlinking)?;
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
        self.terminal.draw(f)?;
        Ok(())
    }

    pub fn poll_event(&self, timeout: Duration) -> Result<bool> {
        Ok(self.input_session.poll_event(timeout)?)
    }

    pub fn read_event(&self) -> Result<Event> {
        Ok(self.input_session.read_event()?)
    }

    pub fn cleanup(&mut self) -> Result<()> {
        let backend = self.terminal.backend_mut();
        execute!(backend, Show, SetCursorStyle::DefaultUserShape)?;
        backend.flush()?;
        self.input_session.uninstall()?;
        execute!(
            stdout(),
            crossterm::terminal::Clear(crossterm::terminal::ClearType::All),
            MoveTo(0, 0)
        )?;
        Ok(())
    }

    pub fn set_cursor_style(&mut self, style: SetCursorStyle) -> Result<()> {
        execute!(self.terminal.backend_mut(), style, EnableBlinking,)?;
        Ok(())
    }

    pub fn show_cursor(&mut self) -> Result<()> {
        execute!(self.terminal.backend_mut(), Show)?;
        Ok(())
    }

    pub fn hide_cursor(&mut self) -> Result<()> {
        execute!(self.terminal.backend_mut(), Hide)?;
        Ok(())
    }

}

impl Drop for TerminalCore {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}
