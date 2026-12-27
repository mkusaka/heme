//! `torture_tests.blood`: input and sizes that a terminal, a driver or a program can really send.
use super::caps_encoder::{caps, runtime, version};
use super::screen::*;
use super::support::*;
use crate::caps::{Depth, Glyphs, Kind};
use crate::input::stream::{Decoder, MAX_SAVED, Mode};
use crate::input::*;
use crate::scroll::is_bottom_scroll;
use crate::text::plain_one;

fn count_all(b: &[u8], last: bool) -> usize {
    let mut d = Decoder::new();
    std::iter::from_fn(|| d.next(b, last, 0, false)).count()
}

fn first(s: &str) -> Event {
    Decoder::new().next(s.as_bytes(), true, 0, false).unwrap()
}

#[test]
fn every_truncation_of_an_escape_is_consumed_or_waits_never_traps() {
    let full = b"\x1b[<0;12;5M\x1b[?2026;1$y\x1b]11;rgb:1e/1e/1e\x1bP>|XTVERSION\x1b\\q";
    for cut in 0..full.len() {
        assert!(count_all(&full[..cut], false) <= count_all(&full[..cut], true) + 1);
    }
}

#[test]
fn absurd_parameters_saturate_huge_csi_numbers_mouse_coordinates_and_key_codes() {
    let nines = "99999999999999999999";
    let csi = first(&format!("\x1b[{nines}999999;{nines}m"));
    assert!(matches!(csi, Event::Unknown { .. }));
    let mouse = first(&format!("\x1b[<{nines};{nines};{nines}M"));
    assert!(matches!(mouse, Event::Mouse { .. }));
    assert!(matches!(first("\x1b[1114111;1;97u"), Event::Key { .. }));
    assert!(matches!(first("\x1b[0;0;0u"), Event::Unknown { .. }));
    assert!(matches!(first("\x1b[200~"), Event::Paste { .. }));
    let Event::Resize { cols, rows, .. } = first(&format!("\x1b[48;{nines};{nines};0;0t")) else {
        panic!("not a size");
    };
    assert!(cols <= MAX_COLS && rows <= MAX_ROWS);
    // More cells than pixels must not divide by zero.
    assert_eq!(count_all(b"\x1b[48;2;2;1;1t\x1b[<0;1;1M", true), 2);
}

#[test]
fn invalid_utf8_nul_and_control_bytes_are_refused_one_at_a_time() {
    let bad = "\u{80}\u{bf}\u{c0}\u{af}\u{e0}\u{80}\u{ed}\u{a0}\u{80}\u{f4}\u{90}\u{80}\u{80}\u{f5}\0\x07";
    assert_eq!(count_all(bad.as_bytes(), true), 16);
    assert!(matches!(first("\x1b[55296u"), Event::Unknown { .. }));
    assert!(matches!(first("\x1b[1114112u"), Event::Unknown { .. }));
}

#[test]
fn an_unterminated_reply_expires_and_the_next_byte_is_a_key_on_any_later_buffer_length() {
    let long = [&b"\x1b]11;"[..], &[b'a'; 200]].concat();
    let mut s = InputStream::new();
    assert_eq!(s.decode(&long, 10, false), None);
    let due = s.deadline;
    assert!(due > 10);
    // The buffer is much shorter now, so old positions must not be used in it.
    let e = s.decode(b"q", due, false);
    assert!(s.decoder.mode == Mode::Key);
    assert!(!matches!(e, Some(Event::Paste { .. })));
}

#[test]
fn an_interrupted_key_prefix_cannot_overrun_the_saved_array() {
    let long = [&b"\x1b["[..], &[b'1'; 300]].concat();
    assert_eq!(count_all(&long, false), 0);
    let mut d = Decoder::new();
    assert_eq!(d.next(&long, false, 0, false), None);
    assert!(d.saved.len() <= MAX_SAVED);
}

#[test]
fn a_zero_sized_grid_is_a_legal_grid() {
    let mut g = Grid::new(0, 0);
    assert!(g.cols == 0 && g.rows == 0 && !has_damage(&g) && verify_invariants(&g));
    g.clear();
    g.invalidate();
    for (cols, rows) in [(3, 2), (0, 5), (7, 0), (0, 0)] {
        g.resize(cols, rows);
        assert_eq!((g.cols, g.rows), (cols, rows));
        assert!(verify_invariants(&g));
    }
    put_char(&mut g, 0, 0, 'x', default_style());
    g.clear();
    let mut e = Encoder::new(true);
    diff(&mut g, &mut e, &mut vec![]);
    assert_eq!(diff(&mut g, &mut e, &mut vec![]), 0);
}

#[test]
fn a_single_cell_and_a_one_row_grid_keep_the_wide_glyph_invariant() {
    let mut one = Grid::new(1, 1);
    put_char(&mut one, 0, 0, '京', default_style());
    assert!(verify_invariants(&one) && cell_width(&one, 0, 0) == 1);
    let mut row = Grid::new(3, 1);
    put_char(&mut row, 2, 0, '京', default_style());
    assert!(verify_invariants(&row) && cell_width(&row, 2, 0) == 1);
    put_char(&mut row, 1, 0, '東', default_style());
    assert!(verify_invariants(&row));
}

const FAMILY: &str = "👩‍👩‍👧‍👦";

#[test]
fn graphemes_and_combining_marks_at_the_last_column_never_split_a_cell() {
    let mut g = Grid::new(4, 2);
    for x in 0..4 {
        put_str(&mut g, x, 0, "e\u{301}", default_style());
        put_str(&mut g, x, 1, FAMILY, default_style());
        assert!(verify_invariants(&g));
    }
    for (cols, x) in [(2, 1), (1, 0)] {
        let mut g = Grid::new(cols, 1);
        put_str(&mut g, x, 0, FAMILY, default_style());
        assert!(verify_invariants(&g));
    }
}

#[test]
fn absurd_columns_and_lengths_saturate_instead_of_wrapping() {
    let mut g = Grid::new(8, 2);
    let far = usize::MAX;
    put_char(&mut g, far, 0, 'x', default_style());
    put_char(&mut g, far - 1, 1, '京', default_style());
    assert!(put_str(&mut g, far - 3, 0, "hello", default_style()) >= far - 3);
    assert!(g.put_str(far - 3, 0, far, "hello", default_style()) >= far - 3);
    assert!(verify_invariants(&g));
}

#[test]
fn an_out_of_pool_glyph_index_encodes_without_a_trap() {
    let mut g = Grid::new(6, 1);
    g.next.a[0] = cell(POOLED | 0x7FFF_FFFF, 0, 1);
    g.mark(0);
    let mut out = vec![];
    assert!(diff(&mut g, &mut Encoder::new(true), &mut out) > 0);
    assert!(out.contains(&b'?'));
}

#[test]
fn the_encoder_writes_nothing_for_an_unchanged_grid_at_any_size() {
    for cols in 0..5 {
        for rows in 0..5 {
            let mut g = Grid::new(cols, rows);
            let mut e = Encoder::new(true);
            let mut next = |g: &mut Grid| diff(g, &mut e, &mut vec![]);
            next(&mut g);
            assert_eq!(next(&mut g), 0);
            g.invalidate();
            next(&mut g);
            assert_eq!(next(&mut g), 0);
        }
    }
}

#[test]
fn a_paste_never_leaks_payload_as_keys_and_a_missing_terminator_expires() {
    let p = b"\x1b[200~abc";
    let mut d = Decoder::new();
    assert_eq!(d.next(p, false, 0, false), None);
    assert!(matches!(
        d.next(p, true, 0, false),
        Some(Event::Paste { .. })
    ));
    let big = [&b"\x1b[200~"[..], &vec![b'a'; MAX_PASTE + 8]].concat();
    let e = Decoder::new().next(&big, false, 0, false);
    assert!(!matches!(e, Some(Event::Key { .. })));
}

#[test]
fn regression_truncated_buffer_in_a_string_with_pending_esc_never_underflows_or_reads_oob() {
    let mut d = Decoder::new();
    let mut next = |b: &[u8], now| d.next(b, false, now, false);
    assert_eq!(next(b"\x1b]11;rgb:11/22/33\x1b", 10), None);
    assert_eq!(next(b"", 11), None);
    assert!(is_unknown(next(b"\\q", 12)));
    assert_eq!(next(b"\\q", 12), k(b'q', 0));
    assert!(d.mode == Mode::Key);

    let mut d = Decoder::new();
    let mut next = |b: &[u8], now| d.next(b, false, now, false);
    assert_eq!(next(b"\x1bP>|Ghostty", 10), None);
    assert_eq!(next(b"", 11), None);
    assert!(is_unknown(next(b"\x1b\\k", 12)));
    assert_eq!(next(b"\x1b\\k", 12), k(b'k', 0));
    assert!(d.mode == Mode::Key);
}

#[test]
fn regression_malformed_bracketed_paste_csi_params_never_enter_paste_mode() {
    for params in [
        "200:1",
        "200:0:1",
        "200;0;1",
        "200;0;0;1",
        "200;0;0;0;0;1",
        "200:0:0:1",
    ] {
        let b = format!("\x1b[{params}~a");
        let mut d = Decoder::new();
        assert!(
            is_unknown(d.next(b.as_bytes(), false, 10, false)),
            "{params}"
        );
        assert_eq!(d.next(b.as_bytes(), false, 10, false), k(b'a', 0));
        assert!(d.mode == Mode::Key);
    }
}

#[test]
fn regression_0x0_0x5_5x0_1x1_frames_and_narrow_resize_with_wide_chars_at_the_last_column() {
    let mut g = Grid::new(0, 0);
    let mut e = Encoder::new(true);
    for (cols, rows) in [(0, 0), (0, 5), (5, 0), (1, 1), (5, 2), (1, 2), (0, 0)] {
        g.resize(cols, rows);
        e.forget();
        diff(&mut g, &mut e, &mut vec![]);
        assert_eq!((g.cols, g.rows), (cols, rows));
        assert!(verify_invariants(&g));
    }
    for w in 1..7 {
        let mut g = Grid::new(w, 2);
        let mut m = Vt::new(w, 2);
        let st = style_fg_bg(rgb(200, 180, 120), palette(4));
        put_char(&mut g, w - 1, 0, '東', st);
        put_str(&mut g, w - 1, 1, "e\u{301}\u{302}", st);
        put_str(&mut g, w - 1, 0, &format!("東\u{301}{FAMILY}"), st);
        assert!(verify_invariants(&g));
        assert!(m.frame(&mut g, &mut Encoder::new(true), &mut vec![]));
        if w > 1 {
            g.resize(w - 1, 1);
            assert!(verify_invariants(&g));
        }
        g.resize(0, 0);
        assert!(verify_invariants(&g));
    }
}

fn push_hostile_token(b: &mut Vec<u8>, r: &mut Random) {
    let nines = "99999999999999999999";
    match r.below(16) {
        0 => b.push_str(&format!("\x1b[{nines};{nines}u")),
        1 => b.push_str(&format!("\x1b[<{nines};-{nines};-1M")),
        2 => b.push_str(&format!("\x1b[48;{nines};{nines};{nines};{nines}t")),
        3 => {
            b.push_str("\x1b[");
            for _ in 0..260 + r.below(40) {
                b.push(b'0' + r.below(10) as u8);
            }
            b.push(b'm');
        }
        4 => b.push_str(&format!("\x1b]11;rgb:ffff/8000/{}", "a".repeat(160))),
        5 => b.push_str(&format!("\x1bP>|{}\x1b\\", "x".repeat(160))),
        6 => b.push_str(&format!("\x1b_Ga=T,q=2;{}", "y".repeat(150))),
        7 => b.push_str("\x1b^pm-payload\x1bX"),
        8 => {
            b.push_str("\x1b[200~paste\x1b[202~");
            b.push_str(if r.below(2) == 0 { "\x1b[201~" } else { "\x03" });
        }
        9 => b.push_str("\x1b[200:1~a\x1b[200;0;1~b"),
        10 => b.extend(b"\x80\xc0\xaf\xe0\x80\xaf\xed\xa0\x80\xf4\x90\x80\xff"),
        11 => b.push_str("\x1b[?1016;1$y\x1b[48;24;80;480;640t\x1b[<35;123;456M"),
        12 => b.push_str("\x1b[97;1;55296:65:1114112:66u"),
        13 => b.push_str("é東🦀\x1b🦀e\u{301}"),
        14 => b.push_str("\x1b[1;5\x1b[?cC"),
        _ => b.extend((0..12).map(|_| r.next() as u8)),
    }
}

#[test]
fn deterministic_seeded_hostile_vt_fuzzer_huge_csi_unclosed_strings_paste_mouse_malformed_utf8() {
    let mut r = Random(0x5EED_CAFE_BEEF_1234);
    for seed in 0..500 {
        let mut corpus = vec![];
        for _ in 0..8 {
            push_hostile_token(&mut corpus, &mut r);
        }
        let mut s = InputStream::new();
        let mut rx = vec![];
        let mut now = 1_000_000 + seed * 100;
        let mut rest = &corpus[..];
        while !rest.is_empty() {
            let (part, tail) = rest.split_at((1 + r.below(7)).min(rest.len()));
            rest = tail;
            rx.extend(part);
            now += 1_000_000;
            let mut steps = 0;
            while let Some(e) = s.decode(&rx, now, false) {
                steps += 1;
                assert!(steps < 512);
                match e {
                    Event::Key { code, .. } => assert!(char::from_u32(code).is_some()),
                    Event::Resize { cols, rows, .. } => {
                        assert!(cols <= MAX_COLS && rows <= MAX_ROWS);
                    }
                    _ => {}
                }
            }
            s.compact(&mut rx);
            assert!(rx.len() <= 2048);
            if r.below(8) == 0 && s.deadline != 0 {
                now = s.deadline;
                s.decode(&rx, now, false);
                s.compact(&mut rx);
            }
        }
        // Whatever is still open runs out of time, and then a key is a key.
        if s.deadline != 0 {
            now = s.deadline;
            s.decode(&rx, now, false);
            s.compact(&mut rx);
        }
        now += PASTE_TIMEOUT;
        s.decode(&rx, now, false);
        s.compact(&mut rx);
        rx.push(b'Z');
        let mut events = std::iter::from_fn(|| s.decode(&rx, now, false)).take(64);
        assert!(events.any(|e| e.typed() == Some(('Z', 0))), "{corpus:?}");
    }
}

#[test]
fn steady_state_hostile_vt_decode_hot_path_makes_zero_heap_allocations() {
    let mut payload = vec![];
    payload.push_str("\x1b[99999999999999999999A\x1b[?1016;1$y\x1b[48;24;80;480;640t");
    payload.push_str("\x1b[<0;-5;12M\x1b[<35;120;240M\x1b[<0;120;240m\x1b[97;1;65:66u");
    payload.push_str(&format!("\x1b[{}m", "9".repeat(320)));
    payload.push_str(&format!("\x1b]11;rgb:{}\x07", "a".repeat(200)));
    payload.push_str(&format!("\x1b_Ga=T;{}\x1b\\", "b".repeat(200)));
    payload.extend(b"\xc0\xaf\xed\xa0\x80");
    payload.push_str("é東q");

    let mut s = InputStream::new();
    let mut rx = Vec::with_capacity(512);
    let mut events = 0;
    no_allocs(|| {
        let mut now = 1000;
        for part in payload.chunks(19) {
            rx.extend_from_slice(part);
            now += 100;
            while s.decode(&rx, now, false).is_some() {
                events += 1;
            }
            s.compact(&mut rx);
        }
        if s.deadline != 0 {
            now = s.deadline;
            while s.decode(&rx, now, false).is_some() {
                events += 1;
            }
            s.compact(&mut rx);
        }
    });
    assert!(events >= 10 && rx.is_empty() && s.decoder.mode == Mode::Key);
}

#[test]
fn steady_state_cell_draw_eighths_and_multi_depth_diff_allocate_nothing() {
    let mut g = Grid::new(40, 8);
    let mut encoders = [Depth::True, Depth::C256, Depth::C16].map(|depth| {
        let mut e = Encoder::new(true);
        e.depth = depth;
        e
    });
    let st = style_full(rgb(210, 120, 45), rgb(24, 30, 42), BOLD);
    let mut out = Vec::with_capacity(frame_capacity(40, 8));
    let mut turn = |f: usize| {
        g.clear();
        g.fill(0, 0, 16, 1, st);
        g.put_eighth((f + 2) % 20, 1, f as u32 % 8 + 1, st);
        g.put_str(0, 2, 24, "steady hot ASCII text", st);
        g.settle();
        out.clear();
        if !f.is_multiple_of(3) {
            g.invalidate();
        }
        diff(&mut g, &mut encoders[f % 3], &mut out)
    };
    // The first search for a colour fills the tables.
    (0..3).for_each(|f| assert!(turn(f) > 0));
    let total: usize = no_allocs(|| (3..9).map(&mut turn).sum());
    assert!(total > 0);
    assert!(verify_invariants(&g));
}

#[test]
fn r9_oversized_resize_scales_pixels_clamped_edge_scroll_uncertain_width_and_version_reset() {
    // A size that is cut down keeps the size of a cell.
    let b = b"\x1b[?1016;1$y\x1b[48;24;2048;480;16384t\x1b[<0;17;1M";
    let mut d = Decoder::new();
    let mut next = || d.next(b, false, 10, false);
    next();
    next();
    assert!(matches!(next(), Some(Event::Mouse { col: 2, row: 0, .. })));

    // The last row of a grid that was cut down is not the terminal's, so a line feed there does
    // not scroll.
    let mut rt = runtime(&[], 80, 600);
    assert_eq!(rt.grid.rows, MAX_ROWS);
    assert!(rt.encoder.rows_clamped && !is_bottom_scroll(&rt.grid, &rt.encoder));
    let size = Event::Resize {
        cols: 80,
        rows: MAX_ROWS,
        width: 0,
        height: 0,
        inband: true,
    };
    rt.route(size);
    assert!(!is_bottom_scroll(&rt.grid, &rt.encoder));
    assert!(is_bottom_scroll(&Grid::new(80, 24), &Encoder::new(true)));

    let (mut g1, mut g2) = (Grid::new(4, 1), Grid::new(4, 1));
    put_char(&mut g1, 0, 0, '\u{2764}', default_style());
    put_char(&mut g1, 1, 0, 'x', default_style());
    put_str(&mut g2, 0, 0, "\u{2764}x", default_style());
    assert!(is_pooled(glyph(g1.next.a[0])) && is_pooled(glyph(g2.next.a[0])));

    // What a terminal says about itself replaces what the environment said.
    let mut c = caps(&[("TERM", "xterm-256color"), ("TERM_PROGRAM", "kitty")]);
    assert!(c.rep && c.glyphs == Glyphs::Octant);
    c.hear(version(Kind::Alacritty, 0, 13));
    assert!(!c.rep && c.glyphs == Glyphs::Block);

    // The answer about a mode does not bring colours back.
    let mut rt = runtime(&[("NO_COLOR", "1"), ("COLORTERM", "truecolor")], 16, 4);
    rt.route(mode(2027, 0));
    assert_eq!(
        (rt.caps.depth, rt.encoder.depth),
        (Depth::Mono, Depth::Mono)
    );
}

#[test]
fn plain_w1_bytes_rejects_invalid_utf8_continuation_bytes_across_all_lead_ranges() {
    for b in [
        &b"\xc2\xa0"[..],
        b"\xc2\xbf",
        b"\xc3\x80",
        b"\xcb\xbf",
        b"\xce\x80",
        b"\xd1\xbf",
        b"\xe2\x94\x80",
        b"\xe2\x95\xbf",
        b"\xe2\x96\x80",
        b"\xe2\x96\x9f",
    ] {
        assert_eq!(plain_one(b), b.len(), "{b:x?}");
    }
    for b in [
        &b"\xc2\xa9"[..],
        b"\xc2\xad",
        b"\xc2\xae",
        b"\xcc\x80",
        b"\xe2\x96\xa0",
        b"\xc2\xc0",
        b"\xc2\xff",
        b"\xc3\x41",
        b"\xc3\x7f",
        b"\xc3\xc0",
        b"\xc3\xff",
        b"\xce\x00",
        b"\xd1\xfe",
        b"\xe2\x94\x41",
        b"\xe2\x94\x7f",
        b"\xe2\x94\xc0",
        b"\xe2\x95\x00",
        b"\xe2\x95\xff",
        b"\xe2\x96\x00",
        b"\xe2\x96\x7f",
        b"\xe2\x96\xc0",
        b"\xc2",
        b"\xc3",
        b"\xe2\x94",
        b"",
    ] {
        assert_eq!(plain_one(b), 0, "{b:x?}");
    }
}
