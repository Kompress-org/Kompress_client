// src/tui/terminal/core.rs

use anyhow::Result;
use crossterm::{event::Event, execute};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, Write, stdout};
use std::time::Duration;
use tui_pages::canvas::{CrosstermInputOptions, CrosstermInputSession};

#[cfg(unix)]
const HANGUP_CHECK_INTERVAL: Duration = Duration::from_secs(30);

pub struct TerminalCore {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
    input_session: CrosstermInputSession,
    cleaned_up: bool,
}

impl TerminalCore {
    pub fn new() -> Result<Self> {
        let input_session = CrosstermInputSession::install_with_options(
            CrosstermInputOptions::default().with_alternate_screen(true),
        )?;
        let stdout = stdout();
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        #[cfg(unix)]
        spawn_hangup_watchdog();
        Ok(Self {
            terminal,
            input_session,
            cleaned_up: false,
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
        if self.cleaned_up {
            return Ok(());
        }
        self.cleaned_up = true;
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
            cleaned_up: false,
        })
    }
}

impl Drop for TerminalCore {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}

/// Workaround for crossterm-rs/crossterm#793: crossterm 0.29 retries a read that
/// returns 0 forever, so `poll_event` never returns once the terminal is gone and
/// the UI loop cannot notice. SIGHUP is no help when the launcher blocked it.
/// Exits the process instead. Remove once crossterm reports the hangup.
#[cfg(unix)]
fn spawn_hangup_watchdog() {
    use std::io::IsTerminal;
    use std::os::fd::AsRawFd;

    let stdin = io::stdin();
    if !stdin.is_terminal() {
        return;
    }
    let fd = stdin.as_raw_fd();
    std::thread::spawn(move || {
        while !is_hung_up(fd) {
            std::thread::sleep(HANGUP_CHECK_INTERVAL);
        }
        std::process::exit(1);
    });
}

#[cfg(unix)]
fn is_hung_up(fd: std::os::fd::RawFd) -> bool {
    let mut pollfd = libc::pollfd {
        fd,
        events: 0,
        revents: 0,
    };
    // SAFETY: `pollfd` is a valid array of one entry for the duration of the call.
    let ready = unsafe { libc::poll(&mut pollfd, 1, 0) };
    ready > 0 && pollfd.revents & libc::POLLHUP != 0
}

#[cfg(all(test, unix))]
mod tests {
    use super::is_hung_up;
    use std::os::fd::AsRawFd;

    #[test]
    fn hangup_is_seen_only_after_the_other_end_closes() {
        let (reader, writer) = std::io::pipe().unwrap();
        assert!(!is_hung_up(reader.as_raw_fd()));
        drop(writer);
        assert!(is_hung_up(reader.as_raw_fd()));
    }
}
