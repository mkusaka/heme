//! `host_tests.blood`, `tty_tests.blood`, `exit_signal_r7_tests.blood`, and the tests of the host
//! in `torture_tests.blood` and `r11_tests.blood`.
//!
//! A host uses descriptors that the test sets for its thread. What ends or stops a process runs in
//! a forked child, which like a program has one thread, so that signals interrupt what it does.
use super::caps_encoder::{caps, runtime};
use super::screen::*;
use super::support::*;
use crate::exit;
use crate::host::{ENTER as STEPS, Host, Input, KITTY, Modes, PIXELS, PROBES, THEME, UNICODE};
use crate::input::stream::{Decoder, Mode};
use crate::input::*;
use std::fs::File;
use std::io::{PipeReader, PipeWriter, Read as _, Write as _};
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd, RawFd};
use std::os::unix::fs::OpenOptionsExt as _;
use std::os::unix::process::ExitStatusExt as _;
use std::process::ExitStatus;
use std::time::{Duration, Instant};

const MS: u64 = 1_000_000;

fn check(r: i32) -> i32 {
    assert!(r >= 0, "{}", std::io::Error::last_os_error());
    r
}

/// A pseudo-terminal.
struct Pty {
    master: File,
    slave: OwnedFd,
}

impl Pty {
    fn new(cols: u16, rows: u16, width: u16, height: u16) -> Pty {
        let mut size = winsize(cols, rows, width, height);
        let (mut master, mut slave) = (0, 0);
        // SAFETY: every pointer is valid or null as openpty allows, and both descriptors are
        // owned from here on.
        unsafe {
            let (name, attrs) = (std::ptr::null_mut(), std::ptr::null_mut());
            check(libc::openpty(
                &mut master,
                &mut slave,
                name,
                attrs,
                &raw mut size,
            ));
            for fd in [master, slave] {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
            Pty {
                master: File::from_raw_fd(master),
                slave: OwnedFd::from_raw_fd(slave),
            }
        }
    }

    fn fd(&self) -> RawFd {
        self.slave.as_raw_fd()
    }

    /// Reads until there is nothing for a moment.
    fn take(&mut self) -> Vec<u8> {
        let mut all = vec![];
        let mut b = [0; 4096];
        while is_readable(self.master.as_raw_fd(), 100) {
            match self.master.read(&mut b) {
                Ok(n) if n > 0 => all.extend(&b[..n]),
                _ => break,
            }
        }
        all
    }

    /// Reads exactly what is expected.
    fn expect(&mut self, want: &[u8]) {
        let mut all = vec![];
        let mut b = [0; 4096];
        while all.len() < want.len() && is_readable(self.master.as_raw_fd(), 5000) {
            let n = self.master.read(&mut b).unwrap();
            all.extend(&b[..n]);
        }
        let show = |b: &[u8]| String::from_utf8_lossy(b).replace('\x1b', "~");
        assert_eq!(show(&all), show(want));
    }
}

fn winsize(cols: u16, rows: u16, width: u16, height: u16) -> libc::winsize {
    libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: width,
        ws_ypixel: height,
    }
}

fn poll(fd: RawFd, events: i16, ms: i32) -> bool {
    let revents = 0;
    let mut p = libc::pollfd {
        fd,
        events,
        revents,
    };
    // SAFETY: `p` is one valid pollfd.
    unsafe { libc::poll(&mut p, 1, ms) > 0 }
}

fn is_readable(fd: RawFd, ms: i32) -> bool {
    poll(fd, libc::POLLIN, ms)
}

fn attrs(fd: RawFd) -> libc::termios {
    // SAFETY: a zeroed termios is valid, and the call only fills it.
    unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        check(libc::tcgetattr(fd, &mut t));
        t
    }
}

fn is_raw(fd: RawFd) -> bool {
    let t = attrs(fd);
    t.c_lflag & (libc::ISIG | libc::ICANON | libc::ECHO | libc::IEXTEN) == 0
        && t.c_oflag & libc::OPOST == 0
}

/// The settings that a program can change.
fn settings(fd: RawFd) -> (u64, u64, u64, u64) {
    let t = attrs(fd);
    // macOS sets PENDIN by itself on the way back from raw mode.
    let local = t.c_lflag & !libc::PENDIN;
    (t.c_iflag as _, t.c_oflag as _, t.c_cflag as _, local as _)
}

fn flags(fd: RawFd) -> i32 {
    // SAFETY: fcntl without pointers.
    let flags = check(unsafe { libc::fcntl(fd, libc::F_GETFL) });
    // macOS adds a flag of its own after the first write.
    flags & !0x10000
}

fn set_nonblocking(fd: RawFd, on: bool) {
    let old = flags(fd) & !libc::O_NONBLOCK;
    let new = if on { old | libc::O_NONBLOCK } else { old };
    // SAFETY: fcntl without pointers.
    check(unsafe { libc::fcntl(fd, libc::F_SETFL, new) });
}

/// Writes until nothing more fits, and leaves the descriptor as it was.
fn fill(fd: RawFd) {
    let before = flags(fd);
    set_nonblocking(fd, true);
    let mut full = 0;
    while full < 3 {
        let mut wrote = false;
        for size in [1024, 1] {
            // SAFETY: the buffer is longer than what is written.
            while unsafe { libc::write(fd, [b'X'; 1024].as_ptr().cast(), size) } > 0 {
                wrote = true;
            }
        }
        // The terminal may still be moving bytes on.
        full = if wrote { 0 } else { full + 1 };
        std::thread::sleep(Duration::from_millis(5));
    }
    // SAFETY: fcntl without pointers.
    check(unsafe { libc::fcntl(fd, libc::F_SETFL, before) });
}

fn open_on(input: RawFd, output: RawFd) -> Result<Host, i32> {
    exit::FDS.set((input, output));
    Host::open()
}

fn piped() -> (Host, PipeWriter, PipeReader) {
    let (r, w) = std::io::pipe().unwrap();
    (Host::over(r.as_raw_fd(), -1), w, r)
}

fn read(h: &mut Host, deadline: u64) -> (Input, Vec<u8>) {
    let mut b = [0; 64];
    let input = h.read(deadline, &mut b);
    let n = match input {
        Input::Bytes(n) | Input::Report(n) => n,
        _ => 0,
    };
    (input, b[..n].to_vec())
}

fn on() -> Vec<u8> {
    STEPS.iter().flat_map(|s| s.0.to_vec()).collect()
}

fn off() -> Vec<u8> {
    STEPS.iter().rev().flat_map(|s| s.1.to_vec()).collect()
}

/// A child of this test.
struct Job {
    pid: i32,
    told: PipeReader,
}

/// Forks a child that runs `run` on the terminal. The child gets a function that tells the parent
/// something.
fn fork(pty: &Pty, run: impl FnOnce(&dyn Fn(u8))) -> Job {
    let (told, tell) = std::io::pipe().unwrap();
    // SAFETY: the child has only this thread. It allocates, which the allocators of the supported
    // systems allow after a fork, and takes no lock that another thread may hold.
    let pid = check(unsafe { libc::fork() });
    if pid == 0 {
        // SAFETY: these calls only concern the child itself.
        unsafe {
            // A group of its own below this process is not orphaned, so it can be stopped.
            libc::setpgid(0, 0);
            libc::alarm(20);
        }
        exit::FDS.set((pty.fd(), pty.fd()));
        // SAFETY: the buffer is one live byte.
        run(&|c| unsafe { assert_eq!(libc::write(tell.as_raw_fd(), [c].as_ptr().cast(), 1), 1) });
        // SAFETY: _exit ends only the child.
        unsafe { libc::_exit(99) };
    }
    Job { pid, told }
}

impl Job {
    fn wait_told(&mut self, want: u8) {
        let mut b = [0];
        while b[0] != want {
            assert_eq!(self.told.read(&mut b).unwrap(), 1, "the child ended");
        }
    }

    fn kill(&self, sig: i32) {
        // SAFETY: the child is this test's own and not yet reaped.
        check(unsafe { libc::kill(self.pid, sig) });
    }

    fn wait(&self) -> ExitStatus {
        let mut status = 0;
        // SAFETY: `status` is live, and the child is this test's own.
        let pid = unsafe { libc::waitpid(self.pid, &mut status, libc::WUNTRACED) };
        assert_eq!(pid, self.pid);
        ExitStatus::from_raw(status)
    }
}

fn exit_child(code: i32) -> ! {
    // SAFETY: _exit ends only the child that calls this.
    unsafe { libc::_exit(code) }
}

impl Host {
    fn fd(&self) -> RawFd {
        exit::FDS.get().0
    }
}

fn until(mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn an_interrupted_host_read_is_retried_not_read_as_the_terminal_closing() {
    let _turn = Turn::take();
    extern "C" fn nothing(_: i32) {}
    let (mut h, mut w, _r) = piped();
    // SAFETY: the handler does nothing, and the action is fully initialized. Without SA_RESTART
    // it interrupts the call that runs.
    let me = unsafe {
        let mut act: libc::sigaction = std::mem::zeroed();
        act.sa_sigaction = nothing as extern "C" fn(i32) as libc::sighandler_t;
        check(libc::sigaction(libc::SIGUSR1, &act, std::ptr::null_mut()));
        libc::pthread_self() as usize
    };
    let other = std::thread::spawn(move || {
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(10));
            // SAFETY: the thread waits for this one below, so it is still there.
            unsafe { libc::pthread_kill(me as libc::pthread_t, libc::SIGUSR1) };
        }
        w.write_all(b"abc").unwrap();
        w
    });
    assert_eq!(read(&mut h, 0), (Input::Bytes(3), b"abc".to_vec()));
    drop(other.join().unwrap());
    // The end of the input is the end of the host.
    assert_eq!(read(&mut h, 0).0, Input::Closed);
}

#[test]
fn host_read_caps_infinite_wait_to_pending_lone_esc_and_preserves_split_csi_on_a_real_pipe() {
    let _turn = Turn::take();
    let (mut h, mut w, _r) = piped();
    let mut s = InputStream::new();
    let mut rx = vec![];
    w.write_all(b"\x1b").unwrap();
    let (input, b) = read(&mut h, s.wait_deadline(0));
    assert_eq!(input, Input::Bytes(1));
    rx.extend(b);
    assert_eq!(s.decode(&rx, h.now(), false), None);
    let start = h.now();
    let due = s.wait_deadline(0);
    assert!(due != 0);
    assert_eq!(read(&mut h, due).0, Input::Timeout);
    let end = h.now();
    assert_eq!(s.decode(&rx, end, false), k(KEY_ESCAPE, 0));
    let waited = end - start;
    assert!((20 * MS..500 * MS).contains(&waited), "{waited}");
    s.compact(&mut rx);

    for part in [&b"\x1b"[..], b"[A"] {
        w.write_all(part).unwrap();
        let (input, b) = read(&mut h, s.wait_deadline(0));
        assert_eq!(input, Input::Bytes(part.len()));
        rx.extend(b);
        let e = s.decode(&rx, start + 1000 * MS, false);
        assert_eq!(e, (part.len() == 2).then(|| k(KEY_UP, 0)));
    }
    assert_eq!(s.deadline, 0);
}

#[test]
fn r1_paste_split_at_cap_pixel_mode_order_and_paste_resize_deferral() {
    let _turn = Turn::take();
    let end = b"\x1b[201~";
    let whole = [&b"\x1b[200~"[..], &vec![b'a'; MAX_PASTE]].concat();
    for cut in 1..6 {
        let mut b = [&whole[..], &end[..cut]].concat();
        let mut d = Decoder::new();
        assert_eq!(d.next(&b, false, 0, false), None);
        assert!(!d.overflow);
        b.extend(&end[cut..]);
        assert_eq!(d.next(&b, false, 0, false), pasted(6, MAX_PASTE));
    }
    let mut d = Decoder::new();
    assert_eq!(
        d.next(&[&whole[..], b"a\x1b"].concat(), false, 0, false),
        None
    );
    assert!(d.overflow);

    // The size of a cell may come after the answer about the mode.
    let mut m = Modes::new(31);
    m.hear(mode(1016, 2), Form::default());
    assert_eq!(m.want, 0);
    m.hear(size(800, 480), cell());
    assert_eq!(m.want, PIXELS);

    let mut h = Host::over(-1, -1);
    h.resized = true;
    assert!(matches!(read(&mut h, 0), (Input::Report(_), b) if b.starts_with(b"\x1b[=4")));
    assert!(!h.resized);
    let in_paste = |h: &Host| matches!(h.frames.decoder.mode, Mode::Paste { .. });
    for (b, inside) in [
        (&b"\x1b[200~abc\x1b[=48;1;2;0;0t"[..], true),
        (b"def\x1b[201~", false),
        (b"\x1b[200~xy", true),
        (b"\x03", true),
        (b"tail\x1b[201~", false),
    ] {
        h.note_input(b, 1);
        assert_eq!(in_paste(&h), inside, "{b:?}");
    }
}

fn cell() -> Form {
    Form {
        cell: (10, 20),
        ..Form::default()
    }
}

fn size(width: u32, height: u32) -> Event {
    Event::Resize {
        cols: 80,
        rows: 24,
        width,
        height,
        inband: true,
    }
}

#[test]
fn a_ready_pipe_survives_a_refused_host_entry_and_an_unwatched_sigwinch() {
    // Also the refused entry in `r4 Host.from_fds isolates ...`.
    let _turn = Turn::take();
    let (r, mut w) = std::io::pipe().unwrap();
    let out = w.try_clone().unwrap();
    assert_eq!(
        open_on(r.as_raw_fd(), out.as_raw_fd()).err(),
        Some(libc::ENOTTY)
    );
    let ready = |until| exit::wait(until).unwrap().input;
    assert!(!ready(1));
    // SAFETY: the signal goes to this process, which ignores it unless a test handles it.
    check(unsafe { libc::kill(libc::getpid(), libc::SIGWINCH) });
    assert!(!ready(1));
    w.write_all(b"x").unwrap();
    assert!(ready(exit::now() + 1000 * MS));
    let mut b = [0; 8];
    assert_eq!(exit::read(&mut b), Ok(1));
    assert!(!ready(1));
}

#[test]
fn r5_paste_timeout_expiry_delivers_a_deferred_resize_and_reports_keep_a_split_opener() {
    let _turn = Turn::take();
    let in_paste = |h: &Host| matches!(h.frames.decoder.mode, Mode::Paste { .. });
    let mut h = Host::over(-1, -1);
    h.note_input(b"\x1b[200~", 100);
    assert!(in_paste(&h));
    assert_eq!(h.frames.deadline, 100 + PASTE_TIMEOUT);
    h.expire(99 + PASTE_TIMEOUT);
    assert!(in_paste(&h));
    h.expire(100 + PASTE_TIMEOUT);
    assert!(!in_paste(&h) && h.frames.deadline == 0);
    let now = h.now();
    h.note_input(b"\x1b[2", now);
    assert!(!in_paste(&h) && h.is_inside());
    assert_eq!(h.pending.len() - h.frames.decoder.at, 3);
    h.note_input(b"00~", now);
    assert!(in_paste(&h));

    let (mut h, mut w, _r) = piped();
    w.write_all(b"\x1b[200~").unwrap();
    let start = h.now();
    assert_eq!(read(&mut h, start + 1000 * MS).0, Input::Bytes(6));
    assert!(in_paste(&h) && h.frames.deadline >= start + PASTE_TIMEOUT);
    h.resized = true;
    let soon = h.now() + 2 * MS;
    assert_eq!(read(&mut h, soon).0, Input::Timeout);
    assert!(in_paste(&h) && h.resized);
    h.frames.deadline = 1;
    *h.frames.decoder.mode.deadline_mut().unwrap() = 1;
    let later = h.now() + 1000 * MS;
    assert!(matches!(read(&mut h, later), (Input::Report(_), b) if b.starts_with(b"\x1b[=48;")));
    assert!(!in_paste(&h) && !h.resized);
}

#[test]
fn r5_apply_tracks_only_successful_mode_writes_and_hear_preserves_preexisting_modes() {
    let _turn = Turn::take();
    let mut pty = Pty::new(80, 24, 0, 0);
    // Without a session nothing could undo the mode, so it is not turned on.
    let mut h = Host::over(pty.fd(), pty.fd());
    let mut m = Modes::new(31);
    m.hear(mode(2031, 2), cell());
    assert!(!m.apply(&mut h));
    assert_eq!((m.on, m.tried, m.want), (0, THEME, 0));
    m.hear(mode(2031, 2), cell());
    assert_eq!(m.want, 0);

    let mut h = open_on(pty.fd(), pty.fd()).unwrap();
    pty.expect(&[on(), PROBES.to_vec()].concat());
    let mut m = Modes::new(31);
    m.hear(mode(2031, 1), cell());
    m.hear(mode(1016, 1), cell());
    assert_eq!((m.want, m.on, m.preexisting), (0, 0, THEME | PIXELS));
    assert!(m.apply(&mut h));
    assert_eq!((m.on, m.tried), (0, 0));
    h.close();
    // What was on before stays on.
    pty.expect(&off());
}

#[test]
fn r6_size_and_reports_normalize_partial_cell_dimensions_while_keeping_pixels() {
    let _turn = Turn::take();
    for (cols, rows, want) in [
        (120, 0, (120, 24)),
        (0, 40, (80, 40)),
        (0, 0, (80, 24)),
        (132, 43, (132, 43)),
    ] {
        let pty = Pty::new(cols, rows, 960, 480);
        let mut h = Host::over(pty.fd(), pty.fd());
        assert_eq!(h.size(), (want.0, want.1, 960, 480));
        for (resumed, code) in [(false, 48), (true, 49)] {
            (h.resized, h.resumed) = (true, resumed);
            let (_, b) = read(&mut h, 0);
            let want = format!("\x1b[={code};{};{};480;960t", want.1, want.0);
            assert_eq!(b, want.as_bytes());
        }
    }
    let h = Host::over(-1, -1);
    assert_eq!(h.size(), (80, 24, 0, 0));

    let mut rt = runtime(&[], 80, 24);
    rt.grid.put_str(0, 0, 9, "hi", default_style());
    assert!(!rt.frame().is_empty() && rt.frame().is_empty());
    let hear = |rt: &mut crate::runtime::Runtime, b: &[u8], now| {
        for e in rt.decode(b, true, now) {
            rt.route(e);
        }
        (rt.grid.cols, rt.grid.rows)
    };
    assert_eq!(hear(&mut rt, b"\x1b[=48;24;120;0;0t", 10), (120, 24));
    assert!(!rt.frame().is_empty() && rt.frame().is_empty());
    // A report without a size after a stop only asks for another frame.
    assert_eq!(hear(&mut rt, b"\x1b[=49;0;0;0;0t", 20), (120, 24));
    assert!(rt.dirty && !rt.frame().is_empty());
}

#[test]
fn r6_hear_cancels_a_queued_enable_on_a_later_answer_and_apply_excludes_preexisting() {
    let _turn = Turn::take();
    let all = THEME | UNICODE | PIXELS;
    let queued = || {
        let mut m = Modes::new(31);
        for id in [2031, 2027, 1016] {
            m.hear(mode(id, 2), cell());
        }
        assert_eq!(m.want, all);
        m
    };
    let mut kept = queued();
    for value in [1, 3] {
        let mut m = queued();
        for id in [2031, 2027, 1016] {
            m.hear(mode(id, value), cell());
        }
        assert_eq!((m.want, m.pixels_ok, m.preexisting), (0, false, all));
        m.hear(size(800, 480), cell());
        assert_eq!(m.want, 0);
        kept = m;
    }
    let mut m = queued();
    for (id, value) in [(2031, 0), (2027, 4), (1016, 4)] {
        m.hear(mode(id, value), cell());
    }
    assert_eq!((m.want, m.pixels_ok, m.preexisting), (0, false, 0));

    // Without the size of a cell, pixels are of no use until it is known again.
    let mut m = Modes::new(31);
    m.hear(mode(1016, 2), cell());
    m.hear(size(0, 0), Form::default());
    assert!(m.want == 0 && m.pixels_ok);
    m.hear(size(800, 480), cell());
    assert_eq!(m.want, PIXELS);

    let mut pty = Pty::new(80, 24, 0, 0);
    let mut h = open_on(pty.fd(), pty.fd()).unwrap();
    pty.expect(&[on(), PROBES.to_vec()].concat());
    assert!(kept.apply(&mut h));
    let mut direct = Modes::new(31);
    (direct.want, direct.preexisting) = (all, all);
    assert!(direct.apply(&mut h));
    for m in [kept, direct] {
        assert_eq!((m.want, m.on, m.tried), (0, 0, 0));
    }
    h.close();
    pty.expect(&off());
}

#[test]
fn host_read_and_write_stop_on_a_real_error() {
    let _turn = Turn::take();
    // Blood keeps the errno as the status of the host. Here only the end is reported.
    let (r, w) = std::io::pipe().unwrap();
    let closed = |mut h: Host| read(&mut h, 1).0 == Input::Closed && !h.active;
    let dir = File::open("/").unwrap();
    assert!(closed(Host::over(dir.as_raw_fd(), -1)));
    drop(w);
    assert!(closed(Host::over(r.as_raw_fd(), -1)));
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    for fd in [w.as_raw_fd(), -1] {
        let mut h = Host::over(-1, fd);
        assert!(!h.write(b"ping") && !h.active);
    }
}

#[test]
fn r10_questions_to_a_full_terminal_are_bounded_and_leave_it_blocking() {
    let _turn = Turn::take();
    let (_r, w) = std::io::pipe().unwrap();
    let fd = w.as_raw_fd();
    exit::FDS.set((-1, fd));
    fill(fd);
    let start = Instant::now();
    assert!(!exit::write_bounded(PROBES));
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(flags(fd) & libc::O_NONBLOCK, 0);
}

#[test]
fn r11_a_bounded_write_is_tried_once_when_it_has_no_time() {
    let _turn = Turn::take();
    let (mut r, w) = std::io::pipe().unwrap();
    exit::FDS.set((-1, w.as_raw_fd()));
    assert_eq!(exit::write_within(b"Z", 0), 0);
    let mut b = [0; 8];
    assert_eq!(r.read(&mut b).unwrap(), 1);
    fill(w.as_raw_fd());
    assert_eq!(exit::write_within(b"Z", 0), libc::ETIMEDOUT);
}

#[test]
fn r11_note_size_syncs_pixel_geometry_clamps_tall_rows_and_respects_the_in_band_source() {
    let _turn = Turn::take();
    let note = |s: &mut InputStream, size| {
        let e = size_event(size);
        s.note_size(e);
        (e, s.decoder.form.cell, s.decoder.cell_from_host)
    };
    let host = |cols, rows, width, height| Event::Resize {
        cols,
        rows,
        width,
        height,
        inband: false,
    };
    let mut s = InputStream::new();
    let got = note(&mut s, (80, 24, 800, 480));
    assert_eq!(got, (host(80, 24, 800, 480), (10, 20), true));
    let tall = MAX_ROWS as u16 + 100;
    let got = note(&mut s, (10, tall, 100, tall * 20));
    let want = host(10, MAX_ROWS, 100, MAX_ROWS as u32 * 20);
    assert_eq!(got, (want, (10, 20), true));
    assert_eq!(note(&mut s, (10, tall, 0, 0)).1, (0, 0));

    let mut s = InputStream::new();
    assert_eq!(
        s.decode(b"\x1b[48;24;80;480;800t", 0, false),
        size(800, 480)
    );
    assert_eq!(
        (s.decoder.form.cell, s.decoder.cell_from_host),
        ((10, 20), false)
    );
    let got = note(&mut s, (80, 24, 0, 0));
    assert_eq!((got.1, got.2), ((10, 20), false));

    let mut s = InputStream::new();
    note(&mut s, (80, 24, 800, 480));
    for size in [
        (0, 24, 800, 480),
        (80, 0, 800, 480),
        (0, 24, 0, 0),
        (80, 0, 0, 0),
    ] {
        let got = note(&mut s, size);
        assert_eq!((got.1, got.2), ((10, 20), true));
    }
}

#[test]
fn r11_apply_returns_false_when_inactive_with_want() {
    let _turn = Turn::take();
    let mut h = Host::over(-1, -1);
    h.active = false;
    let mut m = Modes::new(31);
    assert!(m.apply(&mut h));
    m.want = THEME;
    assert!(!m.apply(&mut h));
    assert_eq!((m.want, m.on), (0, 0));
}

#[test]
fn r11_untrusted_size_reports_decode_as_unknown_unless_they_come_from_the_host() {
    let _turn = Turn::take();
    let (r48, r49) = (b"\x1b[=48;30;100;0;0t", b"\x1b[=49;30;100;0;0t");
    let want = Event::Resize {
        cols: 100,
        rows: 30,
        width: 0,
        height: 0,
        inband: false,
    };
    for b in [r48, r49] {
        let mut d = Decoder::new();
        assert!(is_unknown(d.next(b, true, 10, false)));
        assert!(!d.resumed);
        assert!(is_unknown(InputStream::new().decode(b, 10, false)));
    }
    let mut s = InputStream::new();
    assert_eq!(s.decode(r49, 10, true), want);
    assert!(s.decoder.resumed);
    let mut rt = runtime(&[], 80, 24);
    for (host, size) in [(false, (80, 24)), (true, (100, 30))] {
        for e in rt.decode(r48, host, 10) {
            rt.route(e);
        }
        assert_eq!((rt.grid.cols, rt.grid.rows), size);
    }
}

#[test]
fn r11_caps_honor_the_variables_that_force_a_width() {
    let _turn = Turn::take();
    use crate::text::WidthMethod::*;
    for (name, want) in [("NOZWJ", NoZwj), ("UNICODE", Unicode), ("WCWIDTH", Wcwidth)] {
        let mut c = caps(&[(&format!("BLOOD_TERM_{name}"), "1")]);
        assert_eq!(c.width_method, want);
        c.hear(mode(2027, 0));
        assert_eq!(c.width_method, want);
    }
}

#[test]
fn r11_normal_close_on_a_full_terminal_times_out_bounded() {
    let _turn = Turn::take();
    let pty = Pty::new(80, 24, 0, 0);
    let before = settings(pty.fd());
    let mut h = open_on(pty.fd(), pty.fd()).unwrap();
    fill(pty.fd());
    let start = Instant::now();
    h.close();
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(settings(pty.fd()), before);
}

#[test]
fn r11_input_that_vanished_before_the_read_expires_overdue_framing_and_does_not_spin() {
    let _turn = Turn::take();
    // Another reader may take what a poll announced; then the read finds nothing.
    let (mut h, _w, _r) = piped();
    for (deadline, now, on) in [(100, 99, false), (100, 100, false), (100, 150, false)] {
        assert_eq!(h.goes_on(deadline, false, now), on);
    }
    h.resized = true;
    h.note_input(b"\x1b", 10);
    let due = h.frames.deadline;
    assert!(h.is_inside() && due > 10);
    assert!(h.goes_on(0, true, due) && !h.is_inside());
    h.note_input(b"\x1b", due + 10);
    let due = h.frames.deadline;
    assert!(h.goes_on(due + MS, true, due) && !h.is_inside());
}

#[test]
fn a_real_pty_restores_modes_flags_and_raw_settings_wakes_on_sigwinch_and_rolls_back() {
    let _turn = Turn::take();
    let mut pty = Pty::new(80, 24, 0, 0);
    let fd = pty.fd();
    let before = (settings(fd), flags(fd));
    let mut h = open_on(fd, fd).unwrap();
    assert!(is_raw(fd));
    pty.expect(&[on(), PROBES.to_vec()].concat());
    // SAFETY: the ioctl reads a live winsize, and the signal goes to this process, which
    // handles it.
    unsafe {
        let new = winsize(132, 43, 0, 0);
        check(libc::ioctl(
            pty.master.as_raw_fd(),
            libc::TIOCSWINSZ,
            &raw const new,
        ));
        check(libc::kill(libc::getpid(), libc::SIGWINCH));
    }
    assert_eq!(h.size(), (132, 43, 0, 0));
    let later = h.now() + 2000 * MS;
    let (input, b) = read(&mut h, later);
    assert!(matches!(input, Input::Report(_)));
    assert_eq!(b, b"\x1b[=48;43;132;0;0t");
    // The size is reported once.
    let soon = h.now() + MS;
    assert_eq!(read(&mut h, soon).0, Input::Timeout);
    // Without the keyboard protocol it is not asked for.
    let mut m = Modes::new(0);
    m.want = KITTY;
    assert!(m.apply(&mut h));
    assert_eq!((m.on, m.want), (0, 0));
    let mut m = Modes::new(31);
    m.want = KITTY | PIXELS | THEME;
    assert!(m.apply(&mut h));
    pty.expect(b"\x1b[>31u\x1b[?u\x1b[?1016h\x1b[?1016$p\x1b[?2031h");
    h.close();
    pty.expect(&[&b"\x1b[?2031l\x1b[?1016l\x1b[<u"[..], &off()].concat());
    assert_eq!((settings(fd), flags(fd)), before);

    // A terminal that cannot be written is a terminal, but refuses the first mode.
    // SAFETY: the name is a string that lasts until the next call, and is copied before that.
    let path = unsafe { std::ffi::CStr::from_ptr(libc::ttyname(fd)) }.to_owned();
    let only = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOCTTY)
        .open(path.to_str().unwrap())
        .unwrap();
    assert_eq!(open_on(fd, only.as_raw_fd()).err(), Some(libc::EBADF));
    assert_eq!((settings(fd), flags(fd)), before);
    let mut h = open_on(fd, fd).unwrap();
    pty.expect(&[on(), PROBES.to_vec()].concat());
    h.close();
    pty.expect(&off());
}

#[test]
fn steady_state_input_diff_flush_batch_allocates_zero_heap() {
    let _turn = Turn::take();
    let (mut r, w) = std::io::pipe().unwrap();
    let mut h = Host::over(r.as_raw_fd(), w.as_raw_fd());
    let mut g = Grid::new(120, 40);
    let mut e = Encoder::new(true);
    let mut tx = Vec::with_capacity(frame_capacity(120, 40));
    diff(&mut g, &mut e, &mut tx);
    tx.clear();
    let mut s = InputStream::new();
    let mut rx = Vec::with_capacity(4096);
    h.pending.reserve(4096);
    (&w).write_all(b"abc\x1b[<0;12;5M").unwrap();
    let decoded = no_allocs(|| {
        let mut b = [0; 4096];
        let Input::Bytes(n) = h.read(h.now() + 1000 * MS, &mut b) else {
            return 0;
        };
        rx.extend_from_slice(&b[..n]);
        let (mut count, mut x) = (0, 0);
        while let Some(event) = s.decode(&rx, 1, false) {
            match event {
                Event::Key { code, .. } => {
                    put_char(&mut g, x, 0, ch(code), default_style());
                    x += 1;
                }
                Event::Mouse { col, row, .. } => {
                    put_char(&mut g, col as usize, row as usize, 'X', default_style());
                }
                _ => {}
            }
            count += 1;
        }
        s.compact(&mut rx);
        diff(&mut g, &mut e, &mut tx);
        assert!(h.write(&tx));
        count
    });
    assert!(decoded == 4 && tx.len() > 16 && rx.is_empty());
    let mut got = vec![0; tx.len()];
    r.read_exact(&mut got).unwrap();
    assert_eq!(got, tx);
    let shown = [(0, 0), (1, 0), (2, 0), (11, 4)].map(|(x, y)| glyph(front_cell(&g, x, y).0));
    assert_eq!(shown, ['a', 'b', 'c', 'X'].map(u32::from));
}

#[test]
fn host_write_resumes_short_nonblocking_writes_without_losing_or_repeating_a_byte() {
    let _turn = Turn::take();
    let (mut r, w) = std::io::pipe().unwrap();
    set_nonblocking(w.as_raw_fd(), true);
    let bytes: Vec<u8> = (0..4 * 65536 + 1).map(|i| (i % 251) as u8).collect();
    let reader = std::thread::spawn(move || {
        let mut all: Vec<u8> = vec![];
        let mut b = [0; 1024];
        while let Ok(n @ 1..) = r.read(&mut b) {
            all.extend(&b[..n]);
        }
        all
    });
    let mut h = Host::over(-1, w.as_raw_fd());
    assert!(h.write(&bytes));
    drop(w);
    assert!(reader.join().unwrap() == bytes);
}

#[test]
fn r7_a_session_preserves_undo_steps_larger_than_8192_bytes() {
    let _turn = Turn::take();
    // Blood also replaces and clears its registration, which has no counterpart here.
    let mut pty = Pty::new(80, 24, 0, 0);
    let mut h = open_on(pty.fd(), pty.fd()).unwrap();
    pty.expect(&[on(), PROBES.to_vec()].concat());
    assert!(exit::step(b"", &[b'A'; 9000]) && exit::step(b"ON", &[b'B'; 3000]));
    pty.expect(b"ON");
    let want = [&[b'B'; 3000][..], &[b'A'; 9000], &off()].concat();
    let reader = std::thread::spawn(move || {
        pty.expect(&want);
        pty
    });
    h.close();
    let mut pty = reader.join().unwrap();
    let mut h = open_on(pty.fd(), pty.fd()).unwrap();
    pty.expect(&[on(), PROBES.to_vec()].concat());
    h.close();
    pty.expect(&off());
}

#[test]
fn r7_sigterm_and_sigint_interrupting_a_close_blocked_on_the_terminal_restore_everything() {
    let _turn = Turn::take();
    let run = |tell: &dyn Fn(u8)| {
        let Ok(mut h) = Host::open() else {
            exit_child(20);
        };
        tell(b'E');
        // The parent has read what came before when it puts a byte into the input.
        if h.read(0, &mut [0; 64]) != Input::Bytes(1) {
            exit_child(21);
        }
        fill(h.fd());
        tell(b'C');
        h.close();
        exit_child(30);
    };
    for sig in [libc::SIGTERM, libc::SIGINT] {
        for drain in [true, false] {
            let mut pty = Pty::new(80, 24, 0, 0);
            let fd = pty.fd();
            let before = (settings(fd), flags(fd));
            let mut child = fork(&pty, run);
            child.wait_told(b'E');
            pty.expect(&[on(), PROBES.to_vec()].concat());
            assert!(is_raw(fd));
            pty.master.write_all(b"g").unwrap();
            child.wait_told(b'C');
            // The close turns blocking off for as long as it writes.
            until(|| flags(fd) & libc::O_NONBLOCK != 0);
            child.kill(libc::SIGSTOP);
            assert_eq!(child.wait().stopped_signal(), Some(libc::SIGSTOP));
            assert!(is_raw(fd) && flags(fd) & libc::O_NONBLOCK != 0);
            child.kill(sig);
            let mut tail = if drain { pty.take() } else { vec![] };
            child.kill(libc::SIGCONT);
            // Nothing reads the terminal until the child is gone.
            assert_eq!(child.wait().signal(), Some(sig));
            assert!(!is_raw(fd));
            assert_eq!(settings(fd), before.0);
            tail.extend(pty.take());
            tail.retain(|b| *b != b'X');
            let want = [&b"\x1b]8;;\x1b\\"[..], &off()].concat();
            if drain {
                assert!(tail == want || tail == off(), "{tail:?}");
            } else {
                assert!(
                    want.starts_with(&tail) || off().starts_with(&tail),
                    "{tail:?}"
                );
            }
        }
    }
}

#[test]
fn r9_a_crash_delivers_more_than_8192_bytes_of_undo_steps() {
    let _turn = Turn::take();
    for sig in [libc::SIGSEGV, libc::SIGABRT] {
        let mut pty = Pty::new(80, 24, 0, 0);
        let fd = pty.fd();
        let before = settings(fd);
        // The steps go to a file, which takes all of them at once.
        let path = std::env::temp_dir().join(format!("heme-terminal-{}-{sig}", std::process::id()));
        let mut file = File::create_new(&path).unwrap();
        let mut written = File::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let child = fork(&pty, |_| {
            let _h = Host::open().unwrap_or_else(|_| exit_child(20));
            exit::FDS.set((fd, file.as_raw_fd()));
            if exit::step(b"", &[b'A'; 9000]) && exit::step(b"ON", &[b'B'; 3000]) {
                // SAFETY: the signal ends only the child.
                unsafe { libc::raise(sig) };
            }
        });
        assert_eq!(child.wait().signal(), Some(sig));
        assert_eq!(settings(fd), before);
        pty.expect(&[on(), PROBES.to_vec()].concat());
        file.flush().unwrap();
        let mut got = vec![];
        written.read_to_end(&mut got).unwrap();
        let undo = [&[b'B'; 3000][..], &[b'A'; 9000], &off()].concat();
        assert!(got == [b"ON\x1b]8;;\x1b\\", &undo[..]].concat());
    }
}

#[test]
fn r11_resume_failure_under_backpressure_ends_the_host_and_closes_bounded() {
    let _turn = Turn::take();
    let mut pty = Pty::new(80, 24, 0, 0);
    let fd = pty.fd();
    let before = (settings(fd), flags(fd));
    let mut child = fork(&pty, |tell| {
        let Ok(mut h) = Host::open() else {
            exit_child(20);
        };
        tell(b'E');
        let input = h.read(h.now() + 10_000 * MS, &mut [0; 64]);
        exit_child(match input {
            Input::Closed if h.write(b"z") => 21,
            Input::Closed if exit::write_bounded(b"x") => 22,
            Input::Closed if is_raw(h.fd()) => 23,
            Input::Closed => 0,
            _ => 24,
        });
    });
    child.wait_told(b'E');
    pty.expect(&[on(), PROBES.to_vec()].concat());
    child.kill(libc::SIGTSTP);
    assert_eq!(child.wait().stopped_signal(), Some(libc::SIGTSTP));
    assert!(!is_raw(fd));
    pty.take();
    // Cooked mode keeps some room free, so the terminal is filled in raw mode.
    let cooked = attrs(fd);
    let mut raw = cooked;
    // SAFETY: both settings came from this terminal.
    unsafe {
        libc::cfmakeraw(&mut raw);
        check(libc::tcsetattr(fd, libc::TCSANOW, &raw));
        fill(fd);
        check(libc::tcsetattr(fd, libc::TCSANOW, &cooked));
    }
    child.kill(libc::SIGCONT);
    assert_eq!(child.wait().code(), Some(0));
    assert_eq!((settings(fd), flags(fd)), before);
}
