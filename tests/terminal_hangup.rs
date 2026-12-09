#![cfg(target_os = "linux")]

//! A client whose terminal goes away must exit, not keep running unseen.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const ENTER_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049h";
const STARTUP_LIMIT: Duration = Duration::from_secs(60);
const SETTLE: Duration = Duration::from_secs(1);
const EXIT_LIMIT: Duration = Duration::from_secs(45);

struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open_pty() -> (File, OwnedFd) {
    let (mut master, mut slave) = (-1, -1);
    let size = libc::winsize {
        ws_row: 40,
        ws_col: 120,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: every pointer is valid for the call; name and termios may be null.
    let result = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            &size,
        )
    };
    assert_eq!(result, 0, "openpty: {}", std::io::Error::last_os_error());
    // openpty leaves these inheritable. A client holding its own master would
    // keep the terminal alive after this test closes it.
    for fd in [master, slave] {
        // SAFETY: openpty just opened this descriptor.
        let result = unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        assert_ne!(result, -1, "fcntl: {}", std::io::Error::last_os_error());
    }
    // SAFETY: openpty succeeded, so both descriptors are open and owned here.
    unsafe { (File::from(OwnedFd::from_raw_fd(master)), OwnedFd::from_raw_fd(slave)) }
}

fn set_nonblocking(file: &File) {
    // SAFETY: the descriptor stays open for the duration of both calls.
    let result = unsafe {
        let flags = libc::fcntl(file.as_raw_fd(), libc::F_GETFL);
        libc::fcntl(file.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK)
    };
    assert_ne!(result, -1, "fcntl: {}", std::io::Error::last_os_error());
}

/// Runs the client on a pty the way a terminal would, with SIGHUP blocked as
/// some launchers leave it, so the only way out is noticing the hangup.
fn spawn_client(slave: &OwnedFd, home: &std::path::Path) -> KillOnDrop {
    let stdio = || Stdio::from(slave.try_clone().unwrap());
    let mut command = Command::new(env!("CARGO_BIN_EXE_client"));
    command
        .current_dir(home)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("TERM", "xterm-256color")
        .stdin(stdio())
        .stdout(stdio())
        .stderr(stdio());
    // SAFETY: the closure only makes async-signal-safe libc calls.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 || libc::ioctl(0, libc::TIOCSCTTY, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            let mut blocked = std::mem::zeroed::<libc::sigset_t>();
            libc::sigemptyset(&mut blocked);
            libc::sigaddset(&mut blocked, libc::SIGHUP);
            libc::pthread_sigmask(libc::SIG_BLOCK, &blocked, std::ptr::null_mut());
            Ok(())
        });
    }
    KillOnDrop(command.spawn().unwrap())
}

/// Reads client output until it has entered the TUI and had time to go idle.
fn wait_for_tui(master: &mut File, client: &mut Child) {
    set_nonblocking(master);
    let started = Instant::now();
    let mut output = Vec::new();
    let mut entered_at = None;
    let mut buffer = [0; 4096];
    loop {
        match master.read(&mut buffer) {
            Ok(count) => output.extend_from_slice(&buffer[..count]),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!(
                "pty closed before the TUI started ({error}): {}",
                String::from_utf8_lossy(&output)
            ),
        }
        if entered_at.is_none()
            && output
                .windows(ENTER_ALTERNATE_SCREEN.len())
                .any(|window| window == ENTER_ALTERNATE_SCREEN)
        {
            entered_at = Some(Instant::now());
        }
        if entered_at.is_some_and(|at| at.elapsed() >= SETTLE) {
            return;
        }
        if let Some(status) = client.try_wait().unwrap() {
            panic!(
                "client exited with {status} before the TUI settled: {}",
                String::from_utf8_lossy(&output)
            );
        }
        assert!(
            started.elapsed() < STARTUP_LIMIT,
            "client did not start its TUI: {}",
            String::from_utf8_lossy(&output)
        );
    }
}

#[test]
fn client_exits_when_its_terminal_goes_away() {
    let home = RemoveOnDrop(std::env::temp_dir().join(format!(
        "kompress_terminal_hangup_{}",
        std::process::id()
    )));
    fs::create_dir_all(&home.0).unwrap();

    let (mut master, slave) = open_pty();
    let mut client = spawn_client(&slave, &home.0);
    drop(slave);
    wait_for_tui(&mut master, &mut client.0);

    drop(master);

    let closed_at = Instant::now();
    while closed_at.elapsed() < EXIT_LIMIT {
        if client.0.try_wait().unwrap().is_some() {
            eprintln!("client exited {:?} after its terminal went away", closed_at.elapsed());
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("client still running {EXIT_LIMIT:?} after its terminal went away");
}
