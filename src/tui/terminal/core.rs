// src/tui/terminal/core.rs

use anyhow::Result;
use canvas::integration::crossterm_input::{CrosstermInputOptions, CrosstermInputSession};
use crossterm::ExecutableCommand;
use crossterm::{
    cursor::{EnableBlinking, Hide, MoveTo, SetCursorStyle, Show},
    execute,
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::{self, stdout, Write};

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

    /// Move the cursor to a specific (x, y) position on screen.
    pub fn set_cursor_position(&mut self, x: u16, y: u16) -> io::Result<()> {
        self.terminal.backend_mut().execute(MoveTo(x, y))?;
        Ok(())
    }
}

impl Drop for TerminalCore {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}
