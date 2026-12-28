//! A child process on a pseudo-terminal, with its screen kept by an emulator.
#![allow(dead_code)]
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Generous, because the machine may be busy.
const LIMIT: Duration = Duration::from_secs(20);

pub struct Pty {
    pub child: Child,
    master: std::fs::File,
    output: Receiver<Vec<u8>>,
    pub screen: vt100::Parser,
    pub raw: Vec<u8>,
    _slave: OwnedFd,
}

fn winsize(cols: u16, rows: u16) -> libc::winsize {
    libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

/// Forks. The parent leads the session until the child ends, and the child takes the terminal in a
/// group of its own and returns.
///
/// # Safety
///
/// Only for a process that has forked from a threaded one: it makes async-signal-safe calls only.
unsafe fn become_job() -> std::io::Result<()> {
    // SAFETY: every call takes plain numbers or a pointer to a live local.
    unsafe {
        match libc::fork() {
            -1 => Err(std::io::Error::last_os_error()),
            0 => {
                // A background group that takes the terminal is stopped unless it ignores this.
                libc::signal(libc::SIGTTOU, libc::SIG_IGN);
                libc::setpgid(0, 0);
                let taken = libc::tcsetpgrp(0, libc::getpid());
                libc::signal(libc::SIGTTOU, libc::SIG_DFL);
                if taken == 0 {
                    Ok(())
                } else {
                    Err(std::io::Error::last_os_error())
                }
            }
            job => {
                // `Command::spawn` waits until its pipe is closed here too.
                for fd in 3..1024 {
                    libc::close(fd);
                }
                let mut status = 0;
                while libc::waitpid(job, &mut status, 0) == -1 && *errno_location() == libc::EINTR {
                }
                libc::_exit(if libc::WIFEXITED(status) {
                    libc::WEXITSTATUS(status)
                } else {
                    128 + libc::WTERMSIG(status)
                });
            }
        }
    }
}

fn errno_location() -> *mut i32 {
    // SAFETY: the function only returns the address of this thread's errno.
    unsafe {
        #[cfg(target_os = "macos")]
        return libc::__error();
        #[cfg(not(target_os = "macos"))]
        return libc::__errno_location();
    }
}

impl Pty {
    pub fn spawn(cmd: Command, cols: u16, rows: u16) -> Pty {
        Pty::start(cmd, cols, rows, false)
    }

    /// Like `spawn`, but runs the program as a shell with job control would: in a process group
    /// of its own, below a session leader that stays. The system does not stop an orphaned group.
    /// `child` is the leader, which ends with the status of the program.
    pub fn spawn_job(cmd: Command, cols: u16, rows: u16) -> Pty {
        Pty::start(cmd, cols, rows, true)
    }

    fn start(mut cmd: Command, cols: u16, rows: u16, as_job: bool) -> Pty {
        let (mut master, mut slave) = (0, 0);
        let mut ws = winsize(cols, rows);
        // SAFETY: every pointer is valid or null as openpty allows, and both descriptors are
        // owned from here on.
        let (master, slave) = unsafe {
            let (name, termios) = (std::ptr::null_mut(), std::ptr::null_mut());
            let r = libc::openpty(&mut master, &mut slave, name, termios, &raw mut ws);
            assert_eq!(r, 0, "openpty: {}", std::io::Error::last_os_error());
            libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);
            (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave))
        };
        // Open as long as the `Pty`: macOS can drop what is unread when the last copy closes.
        let keep = slave.try_clone().unwrap();
        cmd.stdin(slave.try_clone().unwrap())
            .stdout(slave.try_clone().unwrap())
            .stderr(slave)
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env_remove("NO_COLOR")
            .env_remove("TMUX")
            .env_remove("STY");
        // SAFETY: these calls are async-signal-safe and touch only the new processes.
        unsafe {
            cmd.pre_exec(move || {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                plain_actions();
                if as_job {
                    become_job()?;
                }
                Ok(())
            });
        }
        let child = cmd.spawn().unwrap();
        drop(cmd);
        let master = std::fs::File::from(master);
        let mut reader = master.try_clone().unwrap();
        let (tx, output) = channel();
        std::thread::spawn(move || {
            let mut buf = [0; 65536];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        Pty {
            child,
            master,
            _slave: keep,
            output,
            screen: vt100::Parser::new(rows, cols, 0),
            raw: vec![],
        }
    }

    /// Feeds whatever arrives before `until`. Returns false once the output has ended.
    fn pump(&mut self, until: Instant) -> bool {
        match self
            .output
            .recv_timeout(until.saturating_duration_since(Instant::now()))
        {
            Ok(b) => {
                self.screen.process(&b);
                self.raw.extend(b);
                true
            }
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => false,
        }
    }

    /// The screen without trailing blanks.
    pub fn text(&self) -> String {
        // Not `contents()`: it joins a row with the next where text once wrapped, and a wide frame
        // cut off by a resize wraps rows that the next frame then overwrites.
        let screen = self.screen.screen();
        let rows = screen.rows(0, screen.size().1);
        let all: Vec<String> = rows.map(|row| row.trim_end().to_string()).collect();
        all.join("\n").trim_end_matches('\n').to_string()
    }

    /// Waits until the screen satisfies `ok`.
    pub fn wait(&mut self, what: &str, ok: impl Fn(&str) -> bool) -> String {
        let end = Instant::now() + LIMIT;
        while !ok(&self.text()) {
            let alive = self.pump(end);
            assert!(
                alive && Instant::now() < end,
                "waiting for {what}, but the screen is:\n{}",
                self.text()
            );
        }
        self.text()
    }

    /// Waits until the screen contains `s`.
    pub fn see(&mut self, s: &str) -> String {
        self.wait(s, |t| t.contains(s))
    }

    /// The screen once nothing has changed for a while.
    pub fn settled(&mut self) -> String {
        let end = Instant::now() + LIMIT;
        loop {
            let before = self.raw.len();
            let pause = Instant::now() + Duration::from_millis(250);
            while Instant::now() < pause && self.pump(pause) {}
            // A program that has not written anything yet is still starting.
            if before > 0 && self.raw.len() == before || Instant::now() > end {
                return self.text();
            }
        }
    }

    /// Reads output for `ms` milliseconds.
    pub fn run_for(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end && self.pump(end) {}
    }

    pub fn send(&mut self, keys: &str) {
        self.master.write_all(keys.as_bytes()).unwrap();
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let ws = winsize(cols, rows);
        // SAFETY: `ws` is valid for the duration of the call.
        unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &ws) };
        self.screen.screen_mut().set_size(rows, cols);
    }

    /// Whether the terminal turns input into lines, as it does outside a full-screen program.
    pub fn line_mode(&self) -> bool {
        // SAFETY: `t` is plain data that tcgetattr fills.
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            libc::tcgetattr(self.master.as_raw_fd(), &mut t);
            t.c_lflag & libc::ICANON != 0
        }
    }

    /// Signals the child, which is this test's own process.
    pub fn kill(&self, sig: i32) {
        // SAFETY: the child has not been waited for, so its pid cannot have been reused.
        unsafe { libc::kill(self.child.id() as i32, sig) };
    }

    pub fn exit(&mut self) -> ExitStatus {
        let end = Instant::now() + LIMIT;
        loop {
            self.pump(Instant::now() + Duration::from_millis(5));
            if let Some(s) = self.child.try_wait().unwrap() {
                // Collect what was written just before the exit.
                while !self
                    .output
                    .recv_timeout(Duration::from_millis(50))
                    .map_or(true, |b| {
                        self.screen.process(&b);
                        self.raw.extend(b);
                        false
                    })
                {}
                return s;
            }
            assert!(Instant::now() < end, "still running:\n{}", self.text());
        }
    }

    /// The process group that has the terminal.
    pub fn foreground(&self) -> i32 {
        // SAFETY: tcgetpgrp takes no pointers.
        unsafe { libc::tcgetpgrp(self.master.as_raw_fd()) }
    }

    /// Checks that the program left the terminal as it found it.
    pub fn assert_restored(&self) {
        assert!(!self.screen.screen().alternate_screen(), "alternate screen");
        assert!(!self.screen.screen().hide_cursor(), "hidden cursor");
        assert!(self.line_mode(), "raw mode");
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Makes each default action a plain one, as it is under a shell. nextest handles some signals with `SA_SIGINFO`, and macOS keeps that
/// flag when the action becomes the default one again at `exec`. Blood takes a signal with the flag for one that somebody else looks
/// after, and leaves the terminal as it is when it comes; so do the programs here.
fn plain_actions() {
    for signal in 1..32 {
        // SAFETY: both calls get a valid `sigaction`, zeroes are one, and the default action needs no function.
        unsafe {
            let mut now: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(signal, std::ptr::null(), &mut now) == 0
                && now.sa_sigaction == libc::SIG_DFL
                && now.sa_flags != 0
            {
                now.sa_flags = 0;
                libc::sigaction(signal, &now, std::ptr::null_mut());
            }
        }
    }
}

/// Waits until both screens look the same, and returns both once they do or time runs out.
pub fn agree<T: PartialEq>(a: &mut Pty, b: &mut Pty, look: impl Fn(&Pty) -> T) -> (T, T) {
    let end = Instant::now() + LIMIT / 2;
    loop {
        // Long enough for a key to take effect, so that two stale screens rarely pass.
        a.run_for(40);
        b.run_for(40);
        let both = (look(a), look(b));
        if both.0 == both.1 || Instant::now() > end {
            return both;
        }
    }
}

pub fn signal_of(s: ExitStatus) -> Option<i32> {
    s.signal()
}
