//! `tui/runtime_tests.blood` and `tui/r10_tests.blood`, for a program that draws the whole screen
//! itself.
use super::caps_encoder::{runtime, version};
use super::screen::*;
use super::support::*;
use crate::caps::{Depth, Glyphs, Kind};
use crate::input::*;
use crate::runtime::Runtime;
use crate::text::WidthMethod;

const TRUE: (&str, &str) = ("COLORTERM", "truecolor");

fn draw(rt: &mut Runtime) {
    rt.grid.clear();
    rt.grid.put_str(0, 0, 80, "Hello", default_style());
    rt.grid
        .put_str(6, 0, 80, "OK", style_fg_bg(palette(7), palette(4)));
}

/// Draws and returns the bytes of the frame.
fn render(rt: &mut Runtime) -> Vec<u8> {
    draw(rt);
    rt.frame()
}

fn resize(cols: usize, rows: usize, inband: bool) -> Event {
    let (width, height) = (0, 0);
    Event::Resize {
        cols,
        rows,
        width,
        height,
        inband,
    }
}

/// The terminal's whole screen is unknown.
fn is_forgotten(rt: &Runtime) -> bool {
    let g = &rt.grid;
    rt.dirty
        && g.front.a.iter().all(|a| *a == INVALID)
        && g.hashes.iter().all(|h| *h == 0)
        && damaged_row_count(g) == g.rows
        && verify_invariants(g)
        && rt.encoder.pen.is_none()
        && rt.encoder.position.is_none()
        && !rt.encoder.cursor_hidden
}

fn is_size(e: Event, want: (usize, usize)) -> bool {
    matches!(e, Event::Resize { cols, rows, .. } if (cols, rows) == want)
}

#[test]
fn tui_runtime_mono_ignores_truecolor_and_glyph_override_blocks_octant() {
    let mut rt = runtime(&[("TERM", "dumb")], 20, 4);
    render(&mut rt);
    rt.route(Event::TrueColor);
    assert_eq!(rt.caps.depth, Depth::Mono);
    rt.route(version(Kind::Kitty, 0, 40));
    assert_eq!(
        (rt.caps.glyphs, rt.grid.glyphs),
        (Glyphs::Ascii, Glyphs::Ascii)
    );
    assert!(rt.encoder.rep);
}

#[test]
fn tui_runtime_resize_updates_size_and_emits_diff() {
    let mut rt = runtime(&[TRUE], 20, 4);
    assert!(!render(&mut rt).is_empty() && !rt.dirty);
    rt.route(resize(32, 8, false));
    assert_eq!((rt.grid.cols, rt.grid.rows, rt.dirty), (32, 8, true));
    assert!(!render(&mut rt).is_empty());
}

#[test]
fn tui_runtime_step_bytes_decodes_key() {
    let mut rt = runtime(&[TRUE], 20, 4);
    assert_eq!(rt.decode(b"a", false, 1000), [k(b'a', 0)]);
}

#[test]
fn r2_term_version_switches_bce_off_when_nothing_else_changes() {
    // The rest of Blood's test is about themes, focus, and its loop.
    let vars = [("TERM", "alacritty"), ("COLORTERM", "")];
    let mut rt = runtime(&vars, 10, 2);
    rt.caps.depth = Depth::C256;
    rt.encoder.follow(&rt.caps);
    assert!(rt.encoder.bce && rt.caps.explicit_pos);
    assert_eq!(rt.caps.width_method, WidthMethod::Wcwidth);
    rt.route(version(Kind::Screen, 4, 9));
    assert!(!rt.encoder.bce);
}

#[test]
fn tui_runtime_rx_report_provenance_and_reset() {
    let mut rt = runtime(&[TRUE], 40, 10);
    let report = b"\x1b[=48;30;100;0;0t";
    assert!(rt.decode(b"\x1b]0;title", false, 0).is_empty());
    assert!(rt.decode(report, false, 5_000_000).is_empty());
    assert!(rt.parts.is_empty());
    rt.append(report, true);
    let events = rt.decode(b"", false, 10_000_000);
    assert!(events.len() == 1 && is_size(events[0], (100, 30)) && rt.parts.is_empty());
    assert!(rt.decode(b"\x1b]0;x", false, 11_000_000).is_empty());
    assert!(rt.decode(report, false, 12_000_000).is_empty());
    assert!(rt.parts.is_empty());
}

#[test]
fn tui_runtime_rx_chunks_preserve_boundaries_across_repeated_reads() {
    let new = || runtime(&[TRUE], 40, 10);
    // A string and then a report, both unread.
    let mut rt = new();
    rt.append(b"\x1b]0;title", false);
    rt.append(b"\x1b[=48;25;90;0;0t", true);
    let events = rt.drain(1_000_000);
    assert!(events.len() == 1 && is_size(events[0], (90, 25)) && rt.parts.is_empty());

    // What looks like a report within the string is part of it.
    let mut rt = new();
    assert!(rt.decode(b"\x1b]0;title", false, 0).is_empty());
    rt.append(b"\x1b[=48;30;100;0;0t", false);
    rt.append(b"\x1b[=48;40;120;0;0t", true);
    let events = rt.drain(2_000_000);
    assert!(events.len() == 1 && is_size(events[0], (120, 40)) && rt.parts.is_empty());

    let mut rt = new();
    rt.decode(b"a", false, 0);
    rt.append(b"\x1b]0;z", false);
    rt.append(b"\x1b[=48;22;88;0;0t", true);
    let events = rt.decode(b"b", false, 3_000_000);
    assert!(events.len() == 2 && is_size(events[0], (88, 22)));
    assert_eq!(events[1], k(b'b', 0));

    // A paste that never ended does not swallow the report and what follows it.
    let mut rt = new();
    rt.append(b"\x1b[200~hello", false);
    rt.append(b"\x1b[=48;30;100;0;0t", false);
    rt.append(b"\x1b[=48;28;110;0;0t", true);
    rt.append(b"x", false);
    let events = rt.drain(1_000_000);
    assert!(events.len() == 2 && is_size(events[0], (110, 28)));
    assert_eq!(events[1], k(b'x', 0));
    assert!(rt.parts.is_empty() && rt.keys.decoder.is_idle());
}

#[test]
fn tui_runtime_resize_invalidates_and_forgets_without_redraw() {
    // Blood also resizes an inline screen.
    let mut rt = runtime(&[TRUE], 20, 4);
    assert!(!render(&mut rt).is_empty() && !rt.dirty);
    assert_eq!(damaged_row_count(&rt.grid), 0);
    assert!(rt.encoder.pen.is_some() && rt.encoder.cursor_hidden);
    assert!(render(&mut rt).is_empty());
    for (cols, rows) in [(20, 4), (30, 7), (12, 2)] {
        rt.encoder.position = Some((0, 0));
        rt.route(resize(cols, rows, false));
        assert_eq!((rt.grid.cols, rt.grid.rows), (cols, rows));
        assert!(is_forgotten(&rt));
        let out = render(&mut rt);
        assert_eq!(count(&out, "Hello"), 1);
        assert!(!rt.dirty && damaged_row_count(&rt.grid) == 0);
    }
}

#[test]
fn tui_runtime_new_propagates_caps_rep() {
    assert!(
        runtime(&[("TERM", "xterm"), ("TERM_PROGRAM", "kitty")], 20, 4)
            .encoder
            .rep
    );
    assert!(!runtime(&[("TERM", "xterm")], 20, 4).encoder.rep);
}

#[test]
fn r10_runtime_new_copies_caps_rep() {
    let vars = [("TERM", "ghostty"), TRUE, ("TERM_PROGRAM", "ghostty")];
    let mut rt = runtime(&vars, 64, 2);
    assert!(rt.caps.rep && rt.encoder.rep);
    rt.grid.put_str(0, 0, 64, &"X".repeat(60), default_style());
    assert_eq!(count(&rt.frame(), "\x1b[59b"), 1);
    let rt = runtime(&[("TERM", "dumb"), ("NO_COLOR", "1")], 64, 2);
    assert!(!rt.caps.rep && !rt.encoder.rep);
}

#[test]
fn r15_term_version_enables_and_revokes_rep_on_kitty_then_alacritty() {
    let mut rt = runtime(&[TRUE], 40, 12);
    for (kind, rep) in [
        (Kind::Unknown, false),
        (Kind::Kitty, true),
        (Kind::Alacritty, false),
    ] {
        rt.route(version(kind, 0, 35));
        assert_eq!((rt.caps.rep, rt.encoder.rep), (rep, rep), "{kind:?}");
    }
}

#[test]
fn r16_late_capability_events_trigger_a_redraw() {
    let mut rt = runtime(&[("TERM", "alacritty")], 20, 4);
    assert_eq!(rt.caps.width_method, WidthMethod::Wcwidth);
    render(&mut rt);
    rt.route(mode(2027, 1));
    assert_eq!(rt.caps.width_method, WidthMethod::Unicode);
    assert!(is_forgotten(&rt));
    assert!(!render(&mut rt).is_empty());

    let mut rt = runtime(&[("TERM", "xterm-256color")], 20, 4);
    render(&mut rt);
    rt.route(Event::TrueColor);
    assert!(rt.caps.depth == Depth::True && is_forgotten(&rt));
    assert!(!render(&mut rt).is_empty());

    // Blood changes the encoder behind the back of the runtime here; only a change of what is
    // known about the terminal can do that.
    let mut rt = runtime(&[("TERM", "xterm-256color")], 20, 4);
    render(&mut rt);
    rt.route(version(Kind::Screen, 4, 9));
    assert!(!rt.encoder.bce && rt.encoder.explicit_pos && is_forgotten(&rt));
}

#[test]
fn r16_runtime_0x0_resize_inband_dedup_and_per_event_resumed_provenance() {
    let mut rt = runtime(&[TRUE], 20, 6);
    render(&mut rt);
    for (cols, rows) in [(0, 0), (0, 8), (8, 0)] {
        rt.route(resize(cols, rows, false));
        assert_eq!((rt.grid.cols, rt.grid.rows, rt.dirty), (20, 6, false));
    }
    // Until the terminal reports its size itself, the same size again may mean a new screen.
    rt.route(resize(20, 6, false));
    assert!(rt.dirty);
    render(&mut rt);
    rt.route(resize(30, 10, true));
    assert_eq!((rt.grid.cols, rt.grid.rows, rt.dirty), (30, 10, true));
    render(&mut rt);
    for inband in [false, true] {
        rt.route(resize(30, 10, inband));
        assert!(!rt.dirty);
    }

    // The process was stopped at some point before these events: one redraw, whichever comes
    // first.
    let events = rt.decode(b"\x1b[=48;10;30;0;0t\x1b[=49;10;30;0;0tx", true, 10_000);
    assert_eq!(events.len(), 3);
    rt.route(events[1]);
    assert!((rt.grid.cols, rt.grid.rows) == (30, 10) && is_forgotten(&rt));
    render(&mut rt);
    let events = rt.decode(b"\x1b[=48;10;30;0;0t\x1b[=49;10;30;0;0ty", true, 15_000);
    rt.route(events[0]);
    assert!(rt.dirty);
    render(&mut rt);
    rt.route(events[1]);
    assert!(!rt.dirty);

    let events = rt.decode(b"\x1b[=49;0;0;0;0ty", true, 20_000);
    assert_eq!(events.len(), 2);
    rt.route(events[0]);
    assert!((rt.grid.cols, rt.grid.rows) == (30, 10) && is_forgotten(&rt));
}

#[test]
fn r19_rows_clamped_follows_the_size() {
    let big = MAX_ROWS + 10;
    let mut rt = runtime(&[TRUE], 80, big as u16);
    assert!(rt.encoder.rows_clamped);
    for (rows, clamped) in [(24, false), (big, true), (24, false)] {
        // The decoder cuts the rows of a report itself, and a grid of the most rows never scrolls
        // by a line feed either way.
        rt.route(resize(80, rows, false));
        assert_eq!(rt.encoder.rows_clamped, clamped, "{rows}");
    }
}

#[test]
fn r22_the_earlier_deadline_wins_and_zero_means_none() {
    // The rest of Blood's test is about focus and its loop.
    let mut rt = runtime(&[TRUE], 16, 4);
    for (keys, frame, want) in [
        (0, 0, 0),
        (100, 0, 100),
        (0, 50, 50),
        (100, 50, 50),
        (30, 50, 30),
    ] {
        rt.keys.deadline = keys;
        assert_eq!(rt.wait_deadline(frame), want);
    }
}

/// What the host reports after a change of the size.
fn report(rt: &mut Runtime, cols: usize, rows: usize, width: usize, height: usize) {
    let b = format!("\x1b[=48;{rows};{cols};{height};{width}t");
    for e in rt.decode(b.as_bytes(), true, 0) {
        rt.route(e);
    }
}

fn cell_of(rt: &Runtime) -> ((u32, u32), bool) {
    (rt.form().cell, rt.keys.decoder.cell_from_host)
}

#[test]
fn r11_a_host_resize_refreshes_mode_1016_pixel_geometry_and_modes() {
    use crate::host::PIXELS;
    let mut rt = runtime(&[TRUE], 80, 24);
    rt.route(mode(1016, 2));
    assert_eq!(rt.modes.want & PIXELS, 0);
    report(&mut rt, 80, 24, 800, 480);
    assert_eq!(cell_of(&rt), ((10, 20), true));
    assert_eq!(rt.modes.want & PIXELS, PIXELS);
    report(&mut rt, 80, 24, 0, 0);
    assert_eq!(cell_of(&rt), ((0, 0), false));
    assert_eq!(rt.modes.want & PIXELS, 0);

    rt.keys.decoder.form.pixels = true;
    report(&mut rt, 80, 24, 1600, 960);
    assert_eq!(cell_of(&rt), ((20, 40), true));
    let events = rt.decode(b"\x1b[<0;25;45M", false, 0);
    assert!(matches!(events[..], [Event::Mouse { col: 1, row: 1, .. }]));
    for (width, height) in [(0, 0), (800, 480)] {
        report(&mut rt, 0, 0, width, height);
        assert_eq!(cell_of(&rt), ((20, 40), true));
    }
    // The terminal's own report counts more.
    rt.decode(b"\x1b[48;24;80;480;800t", false, 1);
    assert_eq!(cell_of(&rt), ((10, 20), false));
    for (cols, rows) in [(80, 24), (0, 0)] {
        report(&mut rt, cols, rows, 0, 0);
        assert_eq!(cell_of(&rt), ((10, 20), false));
    }

    let mut rt = runtime(&[TRUE], 80, 24);
    let tall = MAX_ROWS + 100;
    report(&mut rt, 10, tall, 100, tall * 20);
    assert_eq!((rt.grid.rows, cell_of(&rt)), (MAX_ROWS, ((10, 20), true)));
}

#[test]
fn r11_startup_geometry_and_buffered_host_resize_ordering() {
    use crate::host::PIXELS;
    let size = (80, 24, 800, 480);
    let mut rt = Runtime::new(size, super::caps_encoder::caps(&[TRUE]));
    assert_eq!(cell_of(&rt), ((10, 20), true));
    rt.route(mode(1016, 2));
    assert_eq!(rt.modes.want & PIXELS, PIXELS);

    // What is unread from before a new size is read with the old one.
    rt.keys.decoder.form.pixels = true;
    rt.append(b"\x1b[<0;25;45M", false);
    rt.append(b"\x1b[=48;24;80;960;1600t", true);
    let events = rt.decode(b"\x1b[<0;25;45M", false, 10);
    assert!(matches!(
        events[..],
        [
            Event::Mouse { col: 2, row: 2, .. },
            Event::Resize { .. },
            Event::Mouse { col: 1, row: 1, .. }
        ]
    ));
    assert_eq!(cell_of(&rt), ((20, 40), true));

    let mut rt = runtime(&[TRUE], 80, 24);
    rt.append(b"\x1b[48;24;80;480;800t", false);
    rt.append(b"\x1b[=48;24;80;960;1600t", true);
    assert_eq!(cell_of(&rt), ((0, 0), false));
    rt.drain(20);
    assert_eq!(cell_of(&rt), ((20, 40), true));

    // An escape that waits is read when its time is over, before the size.
    let mut rt = runtime(&[TRUE], 80, 24);
    assert!(rt.decode(b"\x1b", false, 0).is_empty());
    let due = rt.deadline();
    let events = rt.decode(b"\x1b[=48;24;80;960;1600t", true, due);
    assert_eq!((events.len(), events[0]), (2, k(KEY_ESCAPE, 0)));
    assert!(rt.deadline() == 0 && rt.keys.decoder.saved.is_empty());
}
