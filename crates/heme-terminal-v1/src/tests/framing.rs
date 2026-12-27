//! `r7_tests.blood`: what the host does with a new size while something else is arriving, and
//! that it stays in step with the decoder of the program.
use super::caps_encoder::runtime;
use super::screen::*;
use super::support::*;
use crate::host::{Host, Input, MIN_READ};
use crate::input::stream::{Decoder, Mode};
use crate::input::*;
use crate::runtime::Runtime;
use std::io::Write as _;
use std::os::fd::AsRawFd as _;

const MS: u64 = 1_000_000;
const T25: u64 = ESC_TIMEOUT;
const T250: u64 = REPLY_TIMEOUT;
const T275: u64 = T25 + T250;
const REPORT: &[u8] = b"\x1b[=48;30;100;0;0t";
const RESUME: &[u8] = b"\x1b[=49;30;100;0;0t";
const SIZE: Event = Event::Resize {
    cols: 100,
    rows: 30,
    width: 0,
    height: 0,
    inband: false,
};

fn esc() -> Event {
    k(KEY_ESCAPE, 0)
}

/// Input as a program reads it, by the stream and by the runtime at once.
struct Keys {
    s: InputStream,
    b: Vec<u8>,
    rt: Runtime,
}

impl Keys {
    fn new() -> Keys {
        Keys {
            s: InputStream::new(),
            b: vec![],
            rt: runtime(&[("TERM", "xterm-256color")], 80, 24),
        }
    }

    fn feed(&mut self, b: &[u8], report: bool, now: u64) -> Vec<Event> {
        let mut events = vec![];
        self.b.extend_from_slice(b);
        while let Some(e) = self.s.decode(&self.b, now, report) {
            // Ranges count from different starts in the two.
            events.push(match e {
                Event::Paste { len, .. } => pasted(0, len),
                Event::Unknown { .. } => unk(0, 0),
                e => e,
            });
        }
        let other: Vec<Event> = (self.rt.decode(b, report, now).into_iter())
            .map(|e| match e {
                Event::Paste { len, .. } => pasted(0, len),
                Event::Unknown { .. } => unk(0, 0),
                e => e,
            })
            .collect();
        assert_eq!(other, events, "the runtime");
        assert_eq!(self.rt.deadline(), self.s.deadline);
        assert_eq!(mode_name(&self.rt.keys.decoder), mode_name(&self.s.decoder));
        events
    }

    fn raw(&mut self, b: &[u8], now: u64) -> Vec<Event> {
        self.feed(b, false, now)
    }

    fn report(&mut self, b: &[u8], now: u64) -> Vec<Event> {
        self.feed(b, true, now)
    }

    fn mode(&self) -> &'static str {
        mode_name(&self.s.decoder)
    }

    fn is_done(&self) -> bool {
        self.mode() == "key" && self.s.deadline == 0 && self.s.decoder.saved.is_empty()
    }
}

fn mode_name(d: &Decoder) -> &'static str {
    match d.mode {
        Mode::Key => "key",
        Mode::Paste { .. } => "paste",
        Mode::String { .. } => "string",
        Mode::Drain { .. } => "drain",
    }
}

/// A host without a terminal, whose input is given with its time.
fn host() -> Host {
    Host::over(-1, -1)
}

impl Host {
    fn mode(&self) -> &'static str {
        mode_name(&self.frames.decoder)
    }

    fn is_idle(&self) -> bool {
        self.mode() == "key" && self.pending.is_empty() && self.frames.decoder.saved.is_empty()
    }

    fn reset_frames(&mut self) {
        self.frames = InputStream::new();
        self.pending.clear();
    }

    fn set_deadline(&mut self, due: u64) {
        self.frames.deadline = due;
        if let Some(d) = self.frames.decoder.mode.deadline_mut() {
            *d = due;
        }
    }
}

/// A host that reads from a pipe, and the end to write to.
fn piped() -> (Host, std::io::PipeWriter, std::io::PipeReader) {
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

/// Writes `b` and reads it back as it is.
fn pass(h: &mut Host, w: &mut std::io::PipeWriter, b: &[u8]) {
    w.write_all(b).unwrap();
    let deadline = h.now() + 1000 * MS;
    assert_eq!(read(h, deadline), (Input::Bytes(b.len()), b.to_vec()));
}

/// Reads a report of the default size with the given code.
fn read_report(h: &mut Host, deadline: u64, code: u8) -> Vec<u8> {
    let (input, b) = read(h, deadline);
    assert!(matches!(input, Input::Report(_)), "{input:?} {b:?}");
    assert_eq!(b, format!("\x1b[={code};24;80;0;0t").as_bytes());
    b
}

#[test]
fn r7_key_before_split_paste_string_or_drain_updates_the_deadline_without_extending_the_esc_timer()
{
    let first = |rest: &[u8]| {
        let mut s = InputStream::new();
        let b = [b"a", rest].concat();
        assert_eq!(s.decode(&b, 100, false), k(b'a', 0));
        assert_eq!(s.wait_deadline(0), 100 + T25);
        (s, b)
    };
    let (mut s, mut b) = first(b"\x1b[200~abc");
    assert_eq!(s.decode(&b, 100, false), None);
    assert_eq!(s.wait_deadline(0), 100 + PASTE_TIMEOUT);
    assert_eq!(s.decode(&b, 100 + T25, false), None);
    assert_eq!(mode_name(&s.decoder), "paste");
    assert_eq!(s.wait_deadline(0), 100 + PASTE_TIMEOUT);
    b.extend(b"def\x1b[201~");
    assert_eq!(s.decode(&b, 100 + T25 + 5 * MS, false), pasted(7, 6));
    assert_eq!((mode_name(&s.decoder), s.deadline), ("key", 0));

    let (mut s, b) = first(b"\x1b]11;rgb:aa/");
    for now in [100, 100 + T25] {
        assert_eq!(s.decode(&b, now, false), None);
        assert_eq!(mode_name(&s.decoder), "string");
        assert_eq!(s.wait_deadline(0), 100 + T250);
    }

    let (mut s, b) = first(&[&b"\x1b["[..], &[b'9'; 260]].concat());
    assert_eq!(s.decode(&b, 100, false), None);
    assert_eq!(mode_name(&s.decoder), "drain");
    assert_eq!(s.wait_deadline(0), 100 + T250);

    let (mut s, b) = first(b"\x1b[1;5");
    assert_eq!(s.decode(&b, 10 * MS + 100, false), None);
    assert_eq!(mode_name(&s.decoder), "key");
    assert_eq!(s.wait_deadline(0), 100 + T25);
}

#[test]
fn r7_kitty_associated_text_preserves_all_scalars_without_truncating_at_32() {
    for (n, tail, len) in [(34, "u", 107), (83, "uz", 255)] {
        let b = format!("\x1b[0;;{}{tail}", vec!["97"; n].join(":"));
        assert_eq!(b.len(), len);
        let mut d = Decoder::new();
        let next = || d.next(b.as_bytes(), false, 10, false);
        let events: Vec<Event> = std::iter::from_fn(next).collect();
        assert!(events[..n].iter().all(|e| types(e, 'a' as u32)));
        let rest: Vec<Event> = tail[1..].chars().map(|c| k(c, 0)).collect();
        assert_eq!(events[n..], rest);
    }
}

#[test]
fn r7_invalid_linux_f_key_suffix_leaves_control_esc_and_del_unread() {
    let read = |b: &[u8]| {
        let mut d = Decoder::new();
        [d.next(b, false, 1, false), d.next(b, false, 1, false)].map(Option::unwrap)
    };
    assert_eq!(read(b"\x1b[[\x03x"), [unk(0, 3), k(b'c', MOD_CTRL)]);
    assert_eq!(read(b"\x1b[[\x1b[A"), [unk(0, 3), k(KEY_UP, 0)]);
    assert_eq!(read(b"\x1b[[\x7f"), [unk(0, 3), k(KEY_BACKSPACE, 0)]);
    assert_eq!(read(b"\x1b[[Fz"), [unk(0, 4), k(b'z', 0)]);
    assert_eq!(read(b"\x1b[[A\x1b[[E"), [k(KEY_F1, 0), k(KEY_F1 + 4, 0)]);
}

#[test]
fn r7_malformed_short_utf8_prefix_rejects_only_lead_byte_without_swallowing_ctrl_c_or_esc() {
    let read = |b: &[u8], last| {
        let mut d = Decoder::new();
        let next = || d.next(b, last, 1, false);
        std::iter::from_fn(next).collect::<Vec<_>>()
    };
    for last in [false, true] {
        assert_eq!(read(b"\xe2\x03", last), [unk(0, 1), k(b'c', MOD_CTRL)]);
    }
    assert_eq!(read(b"\xe2\x1b", true), [unk(0, 1), k(KEY_ESCAPE, 0)]);
    for b in [b"\xe0\x80", b"\xed\xa0", b"\xf0\x8f", b"\xf4\x90"] {
        assert_eq!(read(b, false)[0], unk(0, 1));
    }
    let want = [unk(0, 1), unk(1, 1), k(b'c', MOD_CTRL)];
    let got = read(b"\xf0\x9f\x03", true);
    assert_eq!((got[0], got.last()), (want[0], Some(&want[2])));
    let mut d = Decoder::new();
    assert_eq!(d.next(b"\xe6\x9d", false, 1, false), None);
    assert_eq!(d.next(b"\xe6\x9d", true, 1, false), unk(0, 2));
}

#[test]
fn r7_host_defers_resize_and_resume_during_open_strings_and_drains_until_close_or_timeout() {
    let mut h = host();
    h.note_input(b"\x1b]11;rgb:aa/", 100);
    assert!(h.is_inside() && h.mode() != "paste");
    assert_eq!(h.effective_deadline(0), 0);
    h.resized = true;
    assert_eq!(h.effective_deadline(0), 100 + T250);
    assert_eq!(h.effective_deadline(50), 50);
    (h.resized, h.resumed) = (false, true);
    assert_eq!(h.effective_deadline(0), 100 + T250);
    h.resumed = false;
    // The start of a paste means nothing within a string.
    h.note_input(b"\x1b[200~", 105);
    assert!(h.mode() == "string" && h.is_inside());
    h.note_input(b"bb/cc\x1b\\", 110);
    assert!(!h.is_inside());
    for (open, close) in [
        (&b"\x1b]0;title"[..], &b"\x07"[..]),
        (b"\x1b]11;rgb:aa/", b"\x03"),
        (b"\x1bP>|foo\x07", b"\x1b\\"),
        (b"\x1b_Gok", b"\x1b\\"),
        (b"\x1b^pm", b"\x1b\\"),
        (b"\x1bXsos", b"\x1b\\"),
    ] {
        h.note_input(open, 200);
        assert!(h.is_inside(), "{open:?}");
        h.note_input(close, 205);
        assert!(!h.is_inside(), "{open:?}");
    }
    h.note_input(b"\x1b]11;rgb:aa/", 400);
    h.expire(400 + T250 - 1);
    assert!(h.is_inside());
    h.expire(400 + T250);
    assert!(!h.is_inside());

    h.note_input(b"\x1b]", 600);
    assert!(h.is_inside());
    h.expire(600 + T25);
    assert!(!h.is_inside());
    h.note_input(b"\x1b]\x1b\\", 700);
    assert!(!h.is_inside());
    h.note_input(b"\x1b]\x1b[200~", 800);
    assert!(h.mode() == "paste" && h.is_inside());
    h.note_input(b"\x1b[201~", 801);
    assert!(h.mode() == "key" && !h.is_inside());

    let csi = [&b"\x1b["[..], &[b'9'; 254]].concat();
    h.note_input(&csi, 900);
    assert!(h.is_inside());
    assert_eq!((h.mode(), h.frames.deadline), ("key", 900 + T25));
    h.note_input(b"9", 900);
    assert!(h.is_inside() && h.mode() == "drain");
    h.note_input(b"m", 901);
    assert!(!h.is_inside());
    h.note_input(&csi, 1000);
    h.note_input(b"9\x1b]11;rgb:aa/", 1000);
    assert!(h.is_inside());
    h.note_input(b"\x07", 1001);
    assert!(!h.is_inside());

    let (mut h, mut w, _r) = piped();
    pass(&mut h, &mut w, b"\x1b]11;rgb:aa/");
    h.resumed = true;
    let soon = h.now() + 2 * MS;
    assert_eq!(read(&mut h, soon).0, Input::Timeout);
    assert!(h.is_inside() && h.resumed);
    pass(&mut h, &mut w, b"bb/cc\x1b\\");
    assert!(!h.is_inside());
    let later = h.now() + 1000 * MS;
    read_report(&mut h, later, 49);
    assert!(!h.resumed);
    // A string whose time is over lets the size through.
    pass(&mut h, &mut w, b"\x1b]11;rgb:cc/");
    h.resized = true;
    h.set_deadline(1);
    read_report(&mut h, later, 48);
    assert!(!h.resized && !h.is_inside());
}

#[test]
fn r7_cell_lane_masks_omit_reserved_sgr_bits_4_and_6() {
    assert_eq!((POOLED | 0x1234_5678) & !POOLED, 0x1234_5678);
    // Blood keeps bits 4 and 6 free; nothing is written for them.
    let mut out = vec![];
    Encoder::new(false).style(cell('A' as u32, 0x50, 1), 0, &mut out);
    assert_eq!(out, b"\x1b[0m");
    let on_blank = UNDERLINE | REVERSE | STRIKE | UNDERCURL;
    for bit in (0..9).map(|b| 1 << b) {
        assert_eq!(is_blank(cell(32, bit, 1)), on_blank & bit == 0, "{bit}");
    }
}

#[test]
fn r7_host_aligns_osc_and_dcs_string_timeout_with_the_completed_prefix() {
    let due = 15 * MS + T250;
    for (head, tail) in [(&b"\x1b]1"[..], &b"1;"[..]), (b"\x1bP1+r524", b"742")] {
        let mut h = host();
        h.note_input(head, 0);
        assert!(h.is_inside() && h.mode() == "key" && h.is_committed());
        assert_eq!(h.frames.deadline, T25);
        h.note_input(tail, 15 * MS);
        assert!(h.is_inside() && h.mode() == "string");
        assert_eq!(h.frames.deadline, due);
        h.resized = true;
        h.expire(255 * MS);
        assert!(h.is_inside());
        assert_eq!(h.effective_deadline(0), due);
        h.expire(due - 1);
        assert!(h.is_inside());
        h.expire(due);
        assert!(!h.is_inside());
    }
    let mut keys = Keys::new();
    assert!(keys.raw(b"\x1b]1", 0).is_empty());
    assert_eq!(keys.s.wait_deadline(0), T25);
    assert!(keys.raw(b"1;", 15 * MS).is_empty());
    assert_eq!((keys.mode(), keys.s.wait_deadline(0)), ("string", due));
    assert!(keys.raw(b"", 255 * MS).is_empty());
    assert_eq!(keys.mode(), "string");

    // Another prefix is an unknown string from the byte that shows it.
    let mut h = host();
    h.note_input(b"\x1b]1", 0);
    h.note_input(b"x", 15 * MS);
    h.expire(255 * MS);
    assert!(h.is_inside());
    h.expire(due);
    assert!(!h.is_inside());
    // A prefix that goes no further is taken for a string once.
    h.note_input(b"\x1b]1", 0);
    h.expire(T25);
    assert!(h.is_inside() && h.mode() == "string");
    assert_eq!(h.frames.deadline, T275);
    h.expire(255 * MS);
    assert!(h.is_inside());
    h.expire(T275);
    assert!(!h.is_inside());
    for closed in [&b"\x1b]1\x07"[..], b"\x1b]1\x03", b"\x1bP1+r\x1b\\"] {
        h.note_input(closed, 0);
        assert!(!h.is_inside(), "{closed:?}");
    }
}

#[test]
fn r7_host_tracks_ss3_drain_and_forgets_an_expired_partial_paste_opener() {
    let mut h = host();
    let state = |h: &Host| (h.is_inside(), h.mode(), h.frames.deadline);
    h.note_input(b"\x1bO", 100);
    assert_eq!(state(&h), (true, "key", 100 + T25));
    h.note_input(b":", 100);
    assert_eq!(state(&h), (true, "drain", 100 + T250));
    h.note_input(b"A", 101);
    assert!(!h.is_inside());

    h.note_input(b"\x1bO123456789012345", 200);
    assert_eq!(state(&h), (true, "key", 200 + T25));
    h.note_input(b"6", 200);
    assert_eq!(state(&h), (true, "drain", 200 + T250));
    h.note_input(b"\x1b[200~", 201);
    assert!(h.mode() == "paste" && h.is_inside());
    h.note_input(b"\x1b[201~", 202);
    assert!(h.mode() == "key" && !h.is_inside());
    h.note_input(b"\x1bO1;2", 300);
    assert_eq!(state(&h), (true, "key", 300 + T25));
    h.note_input(b"P", 300);
    assert!(!h.is_inside());
    h.note_input(b"\x1bO1;2;", 301);
    assert!(h.is_inside() && h.mode() == "drain");
    h.note_input(b"P", 302);
    h.note_input(b"\x1bO123456789012345;", 303);
    assert!(h.is_inside() && h.mode() == "drain");
    h.expire(303 + T250);
    assert!(!h.is_inside());

    // `ESC [ 20` that ran out of time does not open a paste with what follows.
    let mut at = 1000;
    h.note_input(b"\x1b[20", at);
    assert!(h.pending.len() == 4 && h.mode() == "key" && h.is_inside());
    h.expire(at + T25);
    assert!(h.pending.is_empty() && !h.is_inside());
    h.note_input(b"0~", at + T25);
    assert!(h.mode() == "key" && !h.is_inside() && h.frames.deadline == 0);
    // Without a look at the time in between, what follows still belongs to it.
    at = 50 * MS;
    let late = at + T25;
    h.note_input(b"\x1b[20", at);
    h.note_input(b"0~", late);
    assert_eq!(state(&h), (true, "paste", late + PASTE_TIMEOUT));
    h.note_input(b"\x1b[201~", late + MS);
    h.note_input(b"\x1b[20", 100 * MS);
    h.note_input(b"0~", 110 * MS);
    assert!(h.mode() == "paste" && h.is_inside());
}

#[test]
fn r7_input_stream_delayed_second_decode_enters_paste_without_prematurely_flushing() {
    let t2 = 100 + T25;
    let first = |rest: &[u8]| {
        let mut s = InputStream::new();
        let b = [b"a", rest].concat();
        assert_eq!(s.decode(&b, 100, false), k(b'a', 0));
        assert_eq!(s.wait_deadline(0), t2);
        (s, b)
    };
    let (mut s, mut b) = first(b"\x1b[200~abc");
    assert_eq!(s.decode(&b, t2, false), None);
    assert_eq!(
        (mode_name(&s.decoder), s.wait_deadline(0)),
        ("paste", t2 + PASTE_TIMEOUT)
    );
    b.extend(b"def\x1b[201~");
    assert_eq!(s.decode(&b, t2 + 5 * MS, false), pasted(7, 6));
    assert_eq!((mode_name(&s.decoder), s.deadline), ("key", 0));

    let (mut s, b) = first(b"\x1b[200~abc");
    let t3 = t2 + 10 * MS;
    assert_eq!(s.decode(&b, t3, false), None);
    assert_eq!(
        (mode_name(&s.decoder), s.wait_deadline(0)),
        ("paste", t3 + PASTE_TIMEOUT)
    );
    assert_eq!(s.decode(&b, t3 + PASTE_TIMEOUT - 1, false), None);
    assert_eq!(mode_name(&s.decoder), "paste");
    assert_eq!(s.decode(&b, t3 + PASTE_TIMEOUT, false), None);
    assert_eq!((mode_name(&s.decoder), s.deadline), ("key", 0));

    let (mut s, b) = first(b"\x1b");
    assert_eq!(s.decode(&b, t2, false), esc());
    assert_eq!(s.deadline, 0);
    let mut s = InputStream::new();
    assert_eq!(s.decode(b"\x1b", 100, false), None);
    assert_eq!(s.decode(b"\x1b", t2, false), esc());
    assert_eq!(s.deadline, 0);

    let (mut s, b) = first(&[&b"\x1b["[..], &[b'9'; 260]].concat());
    assert_eq!(s.decode(&b, t2, false), None);
    assert_eq!(
        (mode_name(&s.decoder), s.wait_deadline(0)),
        ("drain", t2 + T250)
    );
}

#[test]
fn r7_host_sync_deadline_extends_the_active_deadline_for_a_delayed_decode() {
    let mut s = InputStream::new();
    assert_eq!(s.decode(b"a\x1b]11;", 0, false), k(b'a', 0));
    assert_eq!(s.deadline, T25);
    assert_eq!(s.decode(b"a\x1b]11;", T25, false), None);
    assert_eq!((mode_name(&s.decoder), s.deadline), ("string", T275));

    let mut h = host();
    h.sync_deadline(999 * MS);
    assert!(!h.is_inside() && h.frames.deadline == 0 && h.mode() == "key");
    h.note_input(b"\x1b", 0);
    h.resized = true;
    for (due, want) in [(0, T25), (10 * MS, T25), (45 * MS, 45 * MS)] {
        h.sync_deadline(due);
        assert_eq!(h.frames.deadline, want);
    }
    assert!(h.is_inside());
    assert_eq!(h.effective_deadline(0), 45 * MS);
    h.expire(T25);
    assert!(h.mode() == "key" && h.pending.len() == 1 && h.is_inside());
    h.expire(45 * MS);
    assert!(h.is_idle() && h.frames.deadline == 0);

    h.note_input(b"a\x1b]11;", 0);
    assert_eq!(h.frames.deadline, T250);
    for (due, want) in [
        (0, T250),
        (100 * MS, T250),
        (T275, T275),
        (0, T275),
        (260 * MS, T275),
    ] {
        h.sync_deadline(due);
        assert_eq!(h.frames.deadline, want);
        assert_eq!(h.effective_deadline(0), want);
    }
    for now in [255 * MS, T275 - 1] {
        h.expire(now);
        assert!(h.is_inside() && h.resized);
    }
    h.expire(T275);
    assert!(!h.is_inside() && h.frames.deadline == 0);
    read_report(&mut h, 0, 48);
    assert!(!h.resized);

    h.note_input(b"a\x1b[200~hi", 0);
    let longer = T25 + PASTE_TIMEOUT;
    for (due, want) in [
        (0, PASTE_TIMEOUT),
        (PASTE_TIMEOUT - 1, PASTE_TIMEOUT),
        (longer, longer),
    ] {
        h.sync_deadline(due);
        assert_eq!(
            (h.mode(), h.frames.decoder.mode.deadline()),
            ("paste", want)
        );
    }
    h.expire(PASTE_TIMEOUT + 5 * MS);
    assert!(h.mode() == "paste" && h.is_inside());
    h.expire(longer);
    assert!(h.mode() == "key" && !h.is_inside());

    h.note_input(b"a\x1bO:", 0);
    h.sync_deadline(T275);
    h.expire(255 * MS);
    assert!(h.mode() == "drain" && h.is_inside());
    h.expire(T275);
    assert!(!h.is_inside());

    let (mut h, _w, _r) = piped();
    let now = h.now();
    h.note_input(b"a\x1b]11;", now);
    h.resized = true;
    h.set_deadline(1);
    h.sync_deadline(now + 5000 * MS);
    assert_eq!(read(&mut h, now + 2 * MS).0, Input::Timeout);
    assert!(h.resized && h.is_inside());
    h.set_deadline(1);
    let later = h.now() + 1000 * MS;
    read_report(&mut h, later, 48);
    assert!(!h.resized);
}

#[test]
fn r7_host_defers_reports_across_incomplete_prefixes_and_keeps_the_decoder_in_step() {
    let (t20, t23, t30, t46) = (20 * MS, 23 * MS, 30 * MS, 46 * MS);
    let mut h = host();

    // A paste opener that comes in two parts.
    let mut keys = Keys::new();
    h.note_input(b"\x1b[20", 0);
    assert!(keys.raw(b"\x1b[20", 0).is_empty());
    assert_eq!(keys.s.wait_deadline(0), T25);
    h.resized = true;
    h.expire(t20);
    assert!(h.is_inside() && h.mode() == "key");
    assert_eq!((h.frames.deadline, h.effective_deadline(0)), (T25, T25));
    assert!(!h.goes_on(t20, true, t20) && h.resized);
    h.expire(T25 - 1);
    assert!(h.is_inside() && h.mode() == "key");
    h.note_input(b"0~", t23);
    assert!(keys.raw(b"0~", t23).is_empty());
    assert!(keys.mode() == "paste" && keys.s.decoder.saved.is_empty());
    assert!(h.mode() == "paste" && h.is_inside());
    assert_eq!(h.frames.deadline, t23 + PASTE_TIMEOUT);
    h.expire(t30);
    assert!(h.mode() == "paste" && h.is_inside() && h.resized);
    h.note_input(b"payload\x1b[201~", 40 * MS);
    assert_eq!(keys.raw(b"payload\x1b[201~", 40 * MS), [pasted(0, 7)]);
    assert!(h.mode() == "key" && !h.is_inside() && h.resized);
    assert_eq!(keys.report(REPORT, 40 * MS), [SIZE]);

    // The second part is late, but nobody looked at the time in between.
    let mut keys = Keys::new();
    h.note_input(b"\x1b[20", 0);
    keys.raw(b"\x1b[20", 0);
    h.note_input(b"0~", t46);
    assert!(h.mode() == "paste" && h.is_inside());
    assert_eq!(h.frames.deadline, t46 + PASTE_TIMEOUT);
    assert!(keys.raw(b"0~", t46).is_empty());
    assert_eq!(
        (keys.mode(), keys.s.wait_deadline(0)),
        ("paste", t46 + PASTE_TIMEOUT)
    );
    // A paste runs out of time before the bytes that come then are read.
    let over = t46 + PASTE_TIMEOUT;
    h.note_input(b"\x1b]11;rgb:aa/", over);
    keys.raw(b"\x1b]11;rgb:aa/", over);
    assert_eq!(
        (h.mode(), h.frames.deadline, keys.mode()),
        ("string", over + T250, "string")
    );
    h.note_input(b"\x07", over + 1);

    // The first part ran out of time, so the second is text.
    let mut keys = Keys::new();
    h.note_input(b"\x1b[20", 0);
    keys.raw(b"\x1b[20", 0);
    assert!(h.goes_on(0, true, t30) && !h.is_inside() && h.is_idle());
    assert_eq!(keys.report(REPORT, t30), [unk(0, 0), SIZE]);
    assert!(keys.is_done());
    h.note_input(b"0~", 35 * MS);
    assert_eq!(keys.raw(b"0~", 35 * MS), [k(b'0', 0), k(b'~', 0)]);
    assert!(h.mode() == "key" && !h.is_inside());

    // An escape that turns out to start a string.
    let mut keys = Keys::new();
    h.note_input(b"\x1b", 0);
    keys.raw(b"\x1b", 0);
    h.expire(t20);
    assert!(h.is_inside() && h.mode() == "key");
    h.note_input(b"]x\x1b[200~", t23);
    assert!(h.is_inside() && h.mode() == "string");
    h.note_input(b"\x07", t23);
    assert!(!h.is_inside() && h.mode() == "key" && h.resized);
    assert_eq!(keys.raw(b"]x\x1b[200~\x07", t23), [unk(0, 0)]);
    assert!(keys.is_done());

    // Sizes that keep coming do not postpone the end of a lone escape.
    let mut keys = Keys::new();
    h.note_input(b"\x1b", 0);
    keys.raw(b"\x1b", 0);
    assert!(h.mode() == "key" && h.pending.len() == 1 && h.is_inside());
    assert_eq!((h.frames.deadline, h.report_deadline()), (T25, T25));
    assert!(!h.goes_on(0, true, t20) && h.frames.deadline == T25);
    assert!(h.goes_on(0, true, T25) && h.is_idle() && !h.is_inside());
    assert_eq!(keys.report(REPORT, T25), [esc(), SIZE]);
    assert!(keys.is_done());
    for now in [45 * MS, 65 * MS] {
        assert_eq!(keys.report(REPORT, now), [SIZE]);
        assert!(keys.is_done());
    }

    h.note_input(b"\x1bO1", 0);
    assert!(h.is_inside() && h.effective_deadline(0) == T25);
    h.note_input(b";", 0);
    assert!(h.is_inside() && h.mode() == "key" && h.effective_deadline(0) == T25);
    h.note_input(b"P", 0);
    assert!(!h.is_inside());

    // The start of a string is taken for one, and then that runs out of time too.
    let mut keys = Keys::new();
    h.note_input(b"\x1b]1", 0);
    keys.raw(b"\x1b]1", 0);
    assert!(h.goes_on(0, true, T25) && h.mode() == "string" && h.is_inside());
    assert_eq!(h.effective_deadline(0), T275);
    assert!(h.goes_on(0, true, T275) && h.is_idle() && !h.is_inside());
    assert_eq!(keys.report(REPORT, T275), [SIZE]);
    assert!(keys.is_done());
    assert_eq!(keys.raw(b"k", T275 + 1), [k(b'k', 0)]);

    let mut s = InputStream::new();
    let mut b = b"\x1bP1".to_vec();
    s.decode(&b, 0, false);
    b.extend(RESUME);
    assert_eq!(s.decode(&b, 280 * MS, true), SIZE);
    assert!(s.decoder.resumed && s.decoder.mode == Mode::Key);

    // What came before a report is read before it, even after a compaction in between.
    let mut s = InputStream::new();
    let mut b = b"ab\x1b".to_vec();
    assert_eq!(s.decode(&b, 0, false), k(b'a', 0));
    b.extend(REPORT);
    assert_eq!(s.decode(&b, 50 * MS, true), k(b'b', 0));
    s.compact(&mut b);
    assert_eq!(s.decode(&b, 50 * MS, true), esc());
    assert_eq!(s.decode(&b, 50 * MS, true), SIZE);
    assert_eq!(s.deadline, 0);
    let mut s = InputStream::new();
    let mut b = b"a\x1b]1".to_vec();
    s.decode(&b, 0, false);
    b.extend(REPORT);
    assert_eq!(s.decode(&b, 280 * MS, true), SIZE);
    assert!(s.decoder.mode == Mode::Key);

    // The same over a pipe.
    let (mut h, mut w, _r) = piped();
    pass(&mut h, &mut w, b"\x1b[20");
    let far = h.now() + 5000 * MS;
    h.set_deadline(far);
    h.resized = true;
    let soon = h.now() + MS;
    assert_eq!(read(&mut h, soon).0, Input::Timeout);
    assert!(h.mode() == "key" && h.is_inside() && h.resized);
    // Its time is over, but the rest is already there.
    h.set_deadline(1);
    w.write_all(b"0~").unwrap();
    assert_eq!(read(&mut h, 0), (Input::Bytes(2), b"0~".to_vec()));
    assert!(h.mode() == "paste" && h.resized);
    pass(&mut h, &mut w, b"hi\x1b[201~");
    assert!(h.mode() == "key");
    read_report(&mut h, 0, 48);
    assert!(!h.resized);

    for (start, want) in [(&b"\x1b"[..], vec![esc()]), (b"\x1b]1", vec![])] {
        pass(&mut h, &mut w, start);
        let mut keys = Keys::new();
        let now = h.now();
        assert!(keys.raw(start, now).is_empty());
        h.sync_deadline(keys.s.wait_deadline(0));
        h.resized = true;
        let got = read_report(&mut h, 0, 48);
        let now = h.now();
        let events = keys.report(&got, now);
        assert_eq!(events[..events.len() - 1], want);
        assert!(matches!(events.last(), Some(Event::Resize { .. })));
        assert!(keys.is_done());
        assert_eq!(keys.raw(b"k", now + 1), [k(b'k', 0)]);
    }
}

#[test]
fn r7_host_read_continues_waiting_when_a_prefix_becomes_a_string_on_the_internal_cap() {
    let mut h = host();
    // `ESC ] 1` at 0 with a size waiting.
    let start = |h: &mut Host| {
        h.reset_frames();
        h.note_input(b"\x1b]1", 0);
        h.resized = true;
    };
    start(&mut h);
    assert_eq!(h.effective_deadline(0), T25);
    assert!(h.goes_on(0, true, T25));
    assert!(h.mode() == "string" && h.is_inside() && h.resized);
    assert_eq!((h.frames.deadline, h.effective_deadline(0)), (T275, T275));
    assert!(!h.goes_on(0, true, 100 * MS));
    assert!(h.goes_on(0, true, T275));
    assert!(h.is_idle() && !h.is_inside() && h.resized);

    start(&mut h);
    assert!(h.goes_on(0, true, T25));
    h.note_input(b"\x07", 100 * MS);
    assert!(h.is_idle() && !h.is_inside() && h.resized);

    let mid = 100 * MS;
    start(&mut h);
    assert_eq!(h.effective_deadline(mid), T25);
    assert!(h.goes_on(mid, true, T25));
    assert_eq!(h.effective_deadline(mid), mid);
    assert!(!h.goes_on(mid, true, mid));
    assert!(h.mode() == "string" && h.resized);

    let far = 300 * MS;
    start(&mut h);
    assert!(h.goes_on(far, true, T25));
    assert_eq!(h.effective_deadline(far), T275);
    assert!(h.goes_on(far, true, T275) && h.is_idle() && !h.is_inside());

    for (deadline, mode) in [(T25, "string"), (26 * MS, "string"), (20 * MS, "key")] {
        start(&mut h);
        assert!(!h.goes_on(deadline, true, deadline));
        assert_eq!(h.mode(), mode);
        assert!(h.is_committed());
    }

    start(&mut h);
    assert!(h.goes_on(0, true, T275) && h.is_idle() && !h.is_inside());
    h.resized = false;
    h.note_input(b"\x1bP1", 0);
    h.resumed = true;
    assert!(h.goes_on(0, true, T25) && h.mode() == "string");
    assert_eq!((h.frames.deadline, h.effective_deadline(0)), (T275, T275));
    assert!(h.goes_on(0, true, T275) && h.is_idle());
    h.resumed = false;
    h.note_input(b"\x1b]1", 0);
    assert!(h.goes_on(0, false, T25) && h.mode() == "string");
    assert!(!h.goes_on(0, false, T275) && h.is_idle());
    h.note_input(b"\x1b]", 0);
    h.resized = true;
    assert!(h.goes_on(0, true, T25) && h.is_idle() && !h.is_inside());

    let (mut h, mut w, _r) = piped();
    let t0 = h.now();
    h.note_input(b"\x1b]1", t0);
    h.set_deadline(t0 + 5 * MS);
    h.resized = true;
    assert_eq!(read(&mut h, t0 + 25 * MS).0, Input::Timeout);
    assert!(h.now() >= t0 + 25 * MS);
    assert!(h.mode() == "string" && h.resized);
    assert_eq!(h.frames.deadline, t0 + 5 * MS + T250);
    w.write_all(b"\x07").unwrap();
    assert_eq!(read(&mut h, 0), (Input::Bytes(1), vec![7]));
    read_report(&mut h, 0, 48);
    assert!(!h.resized && !h.is_inside());

    let t1 = h.now();
    h.note_input(b"\x1b]1", t1);
    h.set_deadline(t1 + 5 * MS);
    h.resized = true;
    read_report(&mut h, 0, 48);
    assert!(!h.resized && !h.is_inside());
    assert!(h.now() >= t1 + 5 * MS + T250);
}

#[test]
fn r7_promoted_string_aligns_its_deadline_with_the_decoder_and_expires_on_a_host_report() {
    let (t10, t35, t100, t280) = (10 * MS, 35 * MS, 100 * MS, 280 * MS);
    let mut h = host();
    let open = b"\x1b[200~";

    // The decoder did not look at the time at 25 ms, but counts from there.
    let mut keys = Keys::new();
    h.note_input(b"\x1b]1", 0);
    keys.raw(b"\x1b]1", 0);
    h.resized = true;
    assert!(h.goes_on(0, true, 30 * MS) && h.mode() == "string");
    assert!(h.frames.deadline == T275 && h.frames.decoder.saved.is_empty());
    for (b, now) in [(&open[..], t100), (b"x", 200 * MS)] {
        h.note_input(b, now);
        assert!(keys.raw(b, now).is_empty());
        assert_eq!((keys.mode(), keys.s.wait_deadline(0)), ("string", T275));
        assert_eq!((h.mode(), h.frames.deadline), ("string", T275));
        assert_eq!((h.report_deadline(), h.effective_deadline(0)), (T275, T275));
    }
    assert!(!h.goes_on(0, true, T275 - 1) && h.is_inside());
    assert!(h.goes_on(0, true, T275) && h.is_idle() && !h.is_inside());
    assert_eq!(keys.report(REPORT, T275), [SIZE]);
    assert!(keys.is_done());
    assert_eq!(keys.raw(b"a", T275), [k(b'a', 0)]);
    assert_eq!(keys.s.deadline, 0);

    h.note_input(b"\x1b]1", 0);
    h.note_input(open, t100);
    assert_eq!((h.mode(), h.frames.deadline), ("string", T275));
    h.reset_frames();
    let mut keys = Keys::new();
    h.note_input(b"\x1b]1", 0);
    keys.raw(b"\x1b]1", 0);
    h.note_input(open, 300 * MS);
    keys.raw(open, 300 * MS);
    let due = 300 * MS + PASTE_TIMEOUT;
    assert_eq!((h.mode(), h.frames.deadline), ("paste", due));
    assert_eq!((keys.mode(), keys.s.wait_deadline(0)), ("paste", due));
    h.reset_frames();

    let mut keys = Keys::new();
    h.note_input(b"\x1bP1", 0);
    keys.raw(b"\x1bP1", 0);
    assert!(h.goes_on(0, true, T25) && h.mode() == "string" && h.frames.deadline == T275);
    h.note_input(open, t100);
    assert!(keys.raw(open, t100).is_empty());
    assert_eq!(keys.s.wait_deadline(0), T275);
    assert_eq!((h.mode(), h.frames.deadline), ("string", T275));
    assert!(h.goes_on(0, true, T275) && !h.is_inside());
    assert_eq!(keys.report(REPORT, T275), [SIZE]);
    assert_eq!(keys.mode(), "key");

    // A string that was known from the start keeps its time.
    let mut keys = Keys::new();
    for (b, now) in [(&b"\x1b]11;rgb:aa/"[..], 0), (open, t100)] {
        h.note_input(b, now);
        keys.raw(b, now);
        assert_eq!((h.mode(), h.frames.deadline), ("string", T250));
        assert_eq!((keys.mode(), keys.s.wait_deadline(0)), ("string", T250));
    }
    h.reset_frames();

    let mut keys = Keys::new();
    h.note_input(b"\x1b]1", 0);
    keys.raw(b"\x1b]1", 0);
    h.goes_on(0, true, T25);
    h.note_input(b"0", t100);
    keys.raw(b"0", t100);
    assert_eq!((h.mode(), h.frames.deadline), ("string", T275));
    assert_eq!((keys.mode(), keys.s.wait_deadline(0)), ("string", T275));
    assert!(!h.goes_on(0, true, T275 - 1));
    assert!(h.goes_on(0, true, T275) && !h.is_inside());
    h.note_input(open, t280);
    keys.raw(open, t280);
    assert_eq!((h.mode(), keys.mode()), ("paste", "paste"));
    h.reset_frames();

    // A key that was set aside comes before the report.
    let mut keys = Keys::new();
    keys.raw(b"\x1b\x1b]1", 0);
    assert!(keys.raw(open, t100).is_empty());
    assert_eq!((keys.mode(), keys.s.decoder.saved.len()), ("string", 1));
    assert_eq!(keys.s.wait_deadline(0), T275);
    assert_eq!(keys.report(REPORT, T275), [esc(), SIZE]);
    assert!(keys.is_done());

    let mut keys = Keys::new();
    h.note_input(b"\x1b]1", 0);
    keys.raw(b"\x1b]1", 0);
    h.expire(T25);
    keys.raw(b"", T25);
    for b in [&b""[..], b"x"] {
        h.note_input(b, t100);
        keys.raw(b, t100);
        assert_eq!((h.mode(), h.frames.deadline), ("string", T275));
        assert_eq!((keys.mode(), keys.s.wait_deadline(0)), ("string", T275));
    }
    h.note_input(open, t280);
    keys.raw(open, t280);
    assert_eq!((h.mode(), keys.mode()), ("paste", "paste"));
    h.reset_frames();

    // The decoder saw the start 10 ms later than the host.
    let with_a = [REPORT, b"a"].concat();
    for ticked in [true, false] {
        let mut keys = Keys::new();
        keys.raw(b"\x1b]1", t10);
        if ticked {
            keys.raw(b"", t35);
            assert_eq!(keys.s.wait_deadline(0), t10 + T275);
        }
        assert_eq!(keys.report(&with_a, T275), [SIZE, k(b'a', 0)]);
        assert!(keys.is_done());
    }
    let mut keys = Keys::new();
    keys.raw(b"\x1b]11;rgb:aa/", t10);
    assert_eq!(keys.report(&with_a, T250), [SIZE, k(b'a', 0)]);
    let mut keys = Keys::new();
    keys.raw(b"\x1b\x1b]1", t10);
    keys.raw(b"", t35);
    assert_eq!(keys.report(REPORT, T275), [esc(), SIZE]);
    let mut keys = Keys::new();
    keys.raw(b"\x1b[20", t10);
    assert_eq!(keys.report(REPORT, T25), [unk(0, 0), SIZE]);
    assert_eq!(keys.raw(b"0~", T25), [k(b'0', 0), k(b'~', 0)]);
    // A character that is cut by a report survives it.
    let mut keys = Keys::new();
    keys.raw(b"\xc3", 0);
    assert_eq!(
        keys.report(&[REPORT, b"\xa9"].concat(), 5 * MS),
        [SIZE, k('é', 0)]
    );
    let mut keys = Keys::new();
    h.note_input(b"\x1b", 0);
    keys.raw(b"\x1b", 0);
    h.note_input(b"]x", t100);
    keys.raw(b"]x", t100);
    assert_eq!((h.mode(), h.frames.deadline), ("string", t100 + T250));
    assert_eq!(
        (keys.mode(), keys.s.wait_deadline(0)),
        ("string", t100 + T250)
    );
}

#[test]
fn r7_a_raw_size_report_stays_untrusted_while_the_host_s_own_flushes_across_skew() {
    let (osc, open) = (b"\x1b]0;title", b"\x1b[200~");
    // In one part or in several, a report that the terminal sent within a string is its text.
    let mut h = host();
    let joined = [&osc[..], REPORT, open].concat();
    h.note_input(&joined, 0);
    let mut keys = Keys::new();
    assert!(keys.raw(&joined, 0).is_empty());
    assert_eq!((h.mode(), keys.mode()), ("string", "string"));
    for report in [REPORT, RESUME] {
        let mut h = host();
        let mut keys = Keys::new();
        for (b, now) in [(&osc[..], 0), (report, 5 * MS), (open, 6 * MS)] {
            h.note_input(b, now);
            assert!(keys.raw(b, now).is_empty());
        }
        assert_eq!((h.mode(), keys.mode()), ("string", "string"));
        assert!(!keys.s.decoder.resumed);
    }
    // What came before is read before the report, and the trust ends with it.
    let mut keys = Keys::new();
    assert_eq!(keys.raw(b"ab\x1b", 0), [k(b'a', 0), k(b'b', 0)]);
    assert_eq!(keys.report(REPORT, 35 * MS), [esc(), SIZE]);
    assert!(keys.raw(b"\x1b]0;x", 35 * MS + 1).is_empty());
    assert!(keys.raw(REPORT, 35 * MS + 2).is_empty());
    assert_eq!(keys.mode(), "string");

    let (mut h, mut w, _r) = piped();
    let mut keys = Keys::new();
    for (b, now) in [(&osc[..], 0), (REPORT, 5 * MS), (open, 6 * MS)] {
        // `pass` checks that the host does not call it its own report.
        pass(&mut h, &mut w, b);
        assert!(keys.raw(b, now).is_empty());
    }
    assert_eq!((h.mode(), keys.mode()), ("string", "string"));
    h.reset_frames();

    pass(&mut h, &mut w, b"\x1b]1");
    h.expire(h.frames.deadline);
    assert_eq!(h.mode(), "string");
    h.set_deadline(1);
    h.resized = true;
    let later = h.now() + 1000 * MS;
    let got = read_report(&mut h, later, 48);
    for ticked in [false, true] {
        let mut keys = Keys::new();
        keys.raw(b"\x1b]1", 10 * MS);
        if ticked {
            keys.raw(b"", 35 * MS);
            assert_eq!(keys.s.wait_deadline(0), 10 * MS + T275);
        }
        let events = keys.report(&got, T275);
        assert!(matches!(events[..], [Event::Resize { .. }]));
        assert!(keys.is_done());
        assert!(keys.raw(b"\x1b]0;x", T275 + 1).is_empty());
        assert!(keys.raw(REPORT, T275 + 2).is_empty());
        assert_eq!(keys.mode(), "string");
    }
    let soon = h.now() + MS;
    assert_eq!(read(&mut h, soon).0, Input::Timeout);
    h.close();
    assert_eq!(read(&mut h, 0).0, Input::Closed);
}

#[test]
fn r7_queued_kitty_text_preserves_the_observed_boundary_across_skew() {
    let payload = b"\x1b[101;3:2;101:769u\x1b]0;title";
    let key = |code, key| Event::Key {
        code,
        mods: MOD_ALT,
        kind: KeyKind::Repeat,
        key,
        us_key: None,
    };
    let (k1, k2) = (key(101, 101), key(769, 0));
    let mut h = host();
    h.note_input(payload, 0);
    assert_eq!(h.mode(), "string");
    h.expire(h.frames.deadline);
    assert!(h.is_idle());

    // Only the first character was read when the report came.
    let mut s = InputStream::new();
    let mut b = payload.to_vec();
    assert_eq!(s.decode(&b, 10 * MS, false), k1);
    assert!(s.decoder.has_text());
    let seen = s.observed;
    b.extend(REPORT);
    assert_eq!(s.decode(&b, T250, true), k2);
    assert_eq!(s.observed, seen);
    assert_eq!(s.decode(&b, T250, true), SIZE);
    assert!(s.decoder.mode == Mode::Key && s.deadline == 0 && s.observed == b.len());
    s.compact(&mut b);
    for more in [b"\x1b]0;x", REPORT] {
        b.extend(more);
        assert_eq!(s.decode(&b, T250 + 1, false), None);
        assert_eq!(mode_name(&s.decoder), "string");
    }

    let mut s = InputStream::new();
    let mut b = b"a\x1b[101;3:2;101:769u".to_vec();
    assert_eq!(s.decode(&b, 10 * MS, false), k(b'a', 0));
    b.extend(REPORT);
    for want in [k1, k2, SIZE] {
        assert_eq!(s.decode(&b, T250, true), want);
    }
    assert!(s.decoder.mode == Mode::Key);

    let mut keys = Keys::new();
    assert_eq!(keys.raw(payload, 10 * MS), [k1, k2]);
    assert_eq!(keys.report(REPORT, T250), [SIZE]);
    assert_eq!(keys.mode(), "key");

    let (mut h, mut w, _r) = piped();
    pass(&mut h, &mut w, payload);
    assert_eq!(h.mode(), "string");
    h.set_deadline(1);
    h.resized = true;
    let later = h.now() + 1000 * MS;
    read_report(&mut h, later, 48);
}

#[test]
fn r7_host_tracks_an_interrupted_paste_opener() {
    let (t5, t15, t30, t45) = (5 * MS, 15 * MS, 30 * MS, 45 * MS);
    let start = b"\x1b[20\x1b[?1u0~abc";
    let kitty = Event::KittyFlags(1);
    let mut h = host();

    let mut keys = Keys::new();
    h.note_input(start, 0);
    assert_eq!(keys.raw(start, 0), [kitty]);
    assert_eq!(
        (keys.mode(), keys.s.wait_deadline(0)),
        ("paste", PASTE_TIMEOUT)
    );
    assert!(keys.s.decoder.saved.is_empty());
    assert!(h.mode() == "paste" && h.is_inside());
    assert!(h.frames.decoder.saved.is_empty() && h.pending.is_empty());
    assert_eq!(h.frames.deadline, PASTE_TIMEOUT);
    h.resized = true;
    assert!(!h.goes_on(0, true, T25) && h.mode() == "paste" && h.is_inside());
    h.note_input(b"def\x1b[201~", t30);
    assert_eq!(keys.raw(b"def\x1b[201~", t30), [pasted(0, 6)]);
    assert!(h.is_idle() && !h.is_inside() && keys.mode() == "key");
    assert_eq!(keys.report(REPORT, t30), [SIZE]);

    // An interrupt spoils the paste, which still goes on to its end.
    let mut keys = Keys::new();
    h.note_input(start, 0);
    keys.raw(start, 0);
    h.note_input(b"\x03", t30);
    assert!(keys.raw(b"\x03", t30).is_empty());
    assert!(h.mode() == "paste" && h.is_inside());
    assert!(keys.mode() == "paste" && keys.s.decoder.overflow);
    h.note_input(b"rm\x1b[201~", t30);
    assert_eq!(keys.raw(b"rm\x1b[201~", t30), [unk(0, 0)]);
    assert!(h.is_idle() && !h.is_inside());
    assert!(keys.mode() == "key" && !keys.s.decoder.overflow);

    let mut keys = Keys::new();
    h.note_input(b"\x1b[20", 0);
    keys.raw(b"\x1b[20", 0);
    assert!(h.is_inside() && h.mode() == "key");
    h.note_input(b"\x1b[?1u", t5);
    assert_eq!(keys.raw(b"\x1b[?1u", t5), [kitty]);
    assert_eq!(
        (keys.s.decoder.saved.len(), keys.s.wait_deadline(0)),
        (4, t5 + T25)
    );
    assert!(h.is_inside() && h.mode() == "key");
    assert_eq!((h.frames.decoder.saved.len(), h.pending.len()), (4, 0));
    assert_eq!(h.frames.deadline, t5 + T25);
    assert!(!h.goes_on(10 * MS, true, 10 * MS) && h.is_inside());
    h.note_input(b"0~abc", t15);
    assert!(keys.raw(b"0~abc", t15).is_empty());
    let due = t15 + PASTE_TIMEOUT;
    assert_eq!((keys.mode(), keys.s.wait_deadline(0)), ("paste", due));
    assert_eq!((h.mode(), h.frames.deadline), ("paste", due));
    assert!(!h.goes_on(0, true, t15 + T25) && h.mode() == "paste");
    h.note_input(b"\x1b[201~", t45);
    assert_eq!(keys.raw(b"\x1b[201~", t45), [pasted(0, 3)]);
    assert!(h.is_idle() && !h.is_inside());
    assert_eq!(keys.report(REPORT, t45), [SIZE]);

    h.note_input(b"\x1b[20\x1b[?1u", 0);
    assert!(h.is_inside() && h.mode() == "key" && h.frames.deadline == T25);
    h.expire(T25 - 1);
    assert!(h.is_inside() && h.frames.decoder.saved.len() == 4);
    h.expire(T25);
    assert!(h.is_idle() && !h.is_inside() && h.frames.deadline == 0);
    h.note_input(b"0~", T25);
    assert!(h.mode() == "key" && !h.is_inside());

    // The text of a paste is not kept.
    h.note_input(&[&b"\x1b[200~"[..], &[b'a'; 2048]].concat(), 0);
    assert!(h.mode() == "paste" && h.pending.is_empty());
    h.note_input(b"xyz\x1b[20", t5);
    assert!(h.mode() == "paste" && h.pending.len() == 4);
    h.note_input(b"1~", 10 * MS);
    assert!(h.is_idle());

    let (mut h, mut w, _r) = piped();
    pass(&mut h, &mut w, start);
    h.resized = true;
    let soon = h.now() + 2 * MS;
    assert_eq!(read(&mut h, soon).0, Input::Timeout);
    pass(&mut h, &mut w, b"\x1b[201~");
    let later = h.now() + 1000 * MS;
    read_report(&mut h, later, 48);
    assert!(h.mode() == "key" && !h.resized);
}

#[test]
fn r7_host_defers_partial_alt_utf8_linux_f1_x10_mouse_and_utf8_until_complete_or_25_ms() {
    let (t10, t20) = (10 * MS, 20 * MS);
    let mut h = host();
    no_allocs(|| h.note_input(b"hello world", 0));
    assert!(!h.is_inside() && h.is_idle());

    h.resized = true;
    for (start, rest, want) in [
        (&b"\x1b\xc3"[..], &b"\xa9"[..], k('é', MOD_ALT)),
        (b"\x1b[[", b"A", k(KEY_F1, 0)),
        (b"\xc3", b"\xa9", k('é', 0)),
    ] {
        let mut keys = Keys::new();
        h.note_input(start, 0);
        assert!(h.is_inside());
        assert_eq!((h.frames.deadline, h.effective_deadline(0)), (T25, T25));
        assert!(keys.raw(start, 0).is_empty());
        assert!(!h.goes_on(0, true, t20));
        h.note_input(rest, t20);
        assert!(!h.is_inside() && h.is_idle() && h.frames.deadline == 0);
        assert_eq!(keys.raw(rest, t20), [want]);
    }
    let mut keys = Keys::new();
    h.note_input(b"\x1b[M", 0);
    assert!(h.is_inside() && h.frames.deadline == T25);
    assert!(keys.raw(b"\x1b[M", 0).is_empty());
    assert!(!h.goes_on(0, true, t10));
    h.note_input(b" !", t10);
    assert!(h.is_inside() && h.frames.deadline == t10 + T25);
    assert!(keys.raw(b" !", t10).is_empty());
    h.note_input(b"!", t20);
    assert!(!h.is_inside() && h.is_idle());
    assert!(matches!(keys.raw(b"!", t20)[..], [Event::Mouse { .. }]));

    for start in [
        &b"\x1b\xc3"[..],
        b"\x1b[[",
        b"\x1b[M",
        b"\x1b[M !",
        b"a\xc3",
    ] {
        h.note_input(start, 0);
        assert!(h.is_inside() && h.frames.deadline == T25, "{start:?}");
        h.expire(T25 - 1);
        assert!(h.is_inside(), "{start:?}");
        h.expire(T25);
        assert!(!h.is_inside() && h.is_idle(), "{start:?}");
    }
}

#[test]
fn r7_host_keeps_waiting_when_esc_bracket_esc_rearms_the_trailing_esc() {
    let mut h = host();
    h.note_input(b"\x1b]\x1b", 0);
    h.resized = true;
    assert!(h.is_inside() && h.frames.deadline == T25);
    assert!(h.goes_on(0, true, T25));
    assert!(h.is_inside() && h.frames.deadline == 2 * T25);
    assert!(!h.goes_on(2 * T25, true, T25 + 1));
    assert!(h.goes_on(0, true, 2 * T25));
    assert!(!h.is_inside() && h.frames.deadline == 0);
    const { assert!(MIN_READ >= 32) }
}
