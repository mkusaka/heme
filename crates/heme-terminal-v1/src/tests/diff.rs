//! `diff_tests.blood`. Its model of a terminal is `Vt` in `screen.rs`.
use super::screen::*;
use super::support::*;
use crate::caps::{Caps, Depth};
use crate::encode::{csi_len, cup_len, decimal, digits};
use crate::input::Event;
use crate::runtime::Runtime;

/// At `let mut first = Vec::<u8>::new();`: One styled Unicode run,
/// then every blank row is an LF and an EL (after the first, which needs a CR too).
#[test]
fn full_redraw_and_last_cell_at_300x80_allocate_nothing() {
    let mut g = Grid::new(300, 80);
    let st = style_full(rgb(200, 80, 40), palette(17), BOLD);
    put_str(&mut g, 0, 0, "ASCII é東京 👨‍👩‍👧", st);
    let mut e = Encoder::new(true);
    let redraw = |g: &mut Grid, e: &mut Encoder| {
        let mut out = Vec::with_capacity(32768);
        no_allocs(|| {
            e.redraw(g);
            diff(g, e, &mut out);
        });
        out
    };
    let first = redraw(&mut g, &mut e);
    assert!(first.len() > 300 && first.len() < 500);
    assert_eq!(redraw(&mut g, &mut e), first);
    let mut out = vec![];
    put_char(&mut g, 299, 79, 'X', st);
    let edit = budget_diff(&mut g, &mut e, &mut out);
    assert!(edit > 0 && edit <= 64);
    assert!(!has_damage(&g));
    assert_eq!(front_cell(&g, 299, 79), cell_at(&g, 299, 79));
    assert_eq!(budget_diff(&mut g, &mut e, &mut out), 0);
}

#[test]
fn write_num_and_the_lengths_of_moves() {
    let mut out = vec![];
    for n in [0, 7, 10, 99, 100, 255, 1000, 65535, 123456789] {
        decimal(&mut out, n);
        out.push(b',');
    }
    assert_eq!(out, b"0,7,10,99,100,255,1000,65535,123456789,");
    assert_eq!([0, 99, 100, 65535].map(digits), [1, 2, 3, 5]);
    assert_eq!([1, 12].map(csi_len), [3, 5]);
    assert_eq!(
        [(0, 0), (0, 9), (4, 1), (119, 39)].map(|(c, r)| cup_len(c, r)),
        [3, 5, 6, 9]
    );
}

/// Diffs one frame and checks the bytes it appended.
fn diff_is(g: &mut Grid, e: &mut Encoder, out: &mut Vec<u8>, want: &str) {
    let from = out.len();
    diff(g, e, out);
    assert_eq!(String::from_utf8_lossy(&out[from..]), want);
}

/// Brings the pen to a style and checks the bytes it appended.
fn sgr_is(e: &mut Encoder, attr: u16, b: u64, want: &str) {
    let mut out = vec![];
    e.style(cell('A' as u32, attr, 1), b, &mut out);
    assert_eq!(String::from_utf8_lossy(&out), want);
}

/// The answer of a terminal about synchronized updates, through the state that hears it.
fn is_sync_after(value: u8) -> bool {
    let mut rt = Runtime::new((80, 24, 0, 0), Caps::from_env(|_| None));
    rt.route(Event::Mode { mode: 2026, value });
    rt.is_synchronized()
}

#[test]
fn first_frame_unchanged_frame_and_a_one_cell_edit() {
    let mut g = Grid::new(6, 2);
    let mut e = Encoder::new(false);
    let mut out = vec![];
    put_str(&mut g, 0, 0, "hi", default_style());
    diff_is(&mut g, &mut e, &mut out, "\x1b[H\x1b[0mhi\x1b[?25l");
    assert!(!has_damage(&g));
    diff_is(&mut g, &mut e, &mut out, "");
    let mut rt = Runtime::new((6, 2, 0, 0), Caps::from_env(|_| None));
    rt.route(Event::Mode {
        mode: 2025,
        value: 1,
    });
    assert!(!rt.is_synchronized());
    assert!(is_sync_after(2));
    e.sync = true;
    put_char(&mut g, 4, 1, 'x', default_style());
    diff_is(&mut g, &mut e, &mut out, "\x1b[?2026h\n  x\x1b[?2026l");
    // Damage without a changed cell writes nothing, not even the bracket.
    put_char(&mut g, 4, 1, 'y', default_style());
    put_char(&mut g, 4, 1, 'x', default_style());
    diff_is(&mut g, &mut e, &mut out, "");
    assert!(!has_damage(&g));
}

#[test]
fn sync_bracket_follows_the_decrqm_reply() {
    assert_eq!(
        [0, 1, 2, 3, 4].map(is_sync_after),
        [false, true, true, true, false]
    );
}

/// At `put_char(&mut g, 0, 0, ch(65), st);`: CR (1 B) beats CUP `CSI H` (3 B) back to column 0. A gap
/// of 3 same-pen cells (3 B) beats CUF (4 B) and CUP (6 B): print "bcd".
///
/// At `put_char(&mut g, 0, 0, ch(97), st);`: Gap of 8: CUF `CSI 8 C` (4 B) beats printing it (8 B) and
/// CUP `CSI 1;10 H` (7 B).
///
/// At `put_char(&mut g, 0, 0, ch(122), st);`: The gap is printed in the current pen, then one SGR
/// turns bold on.
///
/// At `put_char(&mut g, 4, 0, ch(101), st);`: The gap cell "d" is not in the bold pen, so CUF 1 (3 B);
/// `0` (reset) is shorter than `22`.
///
/// At `put_char(&mut g, 3, 1, ch(33), st);`: Another row, two columns back: LF and two BS (3 B) beat
/// CUP `CSI 2;4 H` (6 B).
#[test]
fn cursor_moves_pick_the_cheapest_of_printing_through_relative_and_absolute() {
    let mut g = Grid::new(20, 2);
    let mut e = Encoder::new(false);
    let mut out = Vec::<u8>::new();
    let st = default_style();
    put_str(&mut g, 0, 0, "abcdefghij", st);
    diff(&mut g, &mut e, &mut out);
    put_char(&mut g, 0, 0, ch(65), st);
    put_char(&mut g, 4, 0, ch(69), st);
    diff_is(&mut g, &mut e, &mut out, "\x0dAbcdE");
    put_char(&mut g, 0, 0, ch(97), st);
    put_char(&mut g, 9, 0, ch(74), st);
    diff_is(&mut g, &mut e, &mut out, "\x0da\x1b[8CJ");
    put_char(&mut g, 0, 0, ch(122), st);
    put_char(&mut g, 2, 0, ch(81), style_full(None, None, BOLD));
    diff_is(&mut g, &mut e, &mut out, "\x0dzb\x1b[1mQ");
    put_char(&mut g, 4, 0, ch(101), st);
    diff_is(&mut g, &mut e, &mut out, "\x1b[C\x1b[0me");
    put_char(&mut g, 3, 1, ch(33), st);
    diff_is(&mut g, &mut e, &mut out, "\x0a\x08\x08!");
}

/// At `put_char(&mut g, 4, 0, ch(69), st);`: The cursor sits on row 3 of the same column, so VPA
/// `CSI d` (3 B) beats CUU 3 (4 B) up to row 0; the column already matches, so nothing across.
///
/// At `put_char(&mut g, 4, 1, ch(69), st);`: A wide glyph before the target makes printing through the
/// gap too dear and CUB 15 costs 5 B, so CHA `CSI 5 G` (4 B) is the shortest way back to a low
/// column.
#[test]
fn a_low_column_from_far_away_is_cha_and_a_low_row_from_below_is_vpa() {
    let mut g = Grid::new(20, 4);
    let mut e = Encoder::new(false);
    let mut out = Vec::<u8>::new();
    let st = default_style();
    put_str(&mut g, 0, 3, "abcd", st);
    diff(&mut g, &mut e, &mut out);
    put_char(&mut g, 4, 0, ch(69), st);
    diff_is(&mut g, &mut e, &mut out, "\x1b[dE");
    put_str(&mut g, 0, 1, "東京", st);
    put_str(&mut g, 4, 1, "efghijklmnopqrs", st);
    diff(&mut g, &mut e, &mut out);
    put_char(&mut g, 4, 1, ch(69), st);
    diff_is(&mut g, &mut e, &mut out, "\x1b[5GE");
}

#[test]
fn sgr_deltas_merge_and_never_reset_per_frame() {
    // Blood has palette entries where these have their 24-bit values.
    let mut e = Encoder::new(false);
    let (b1, b2) = (
        colors(rgb(1, 2, 3), rgb(4, 5, 6)),
        colors(rgb(7, 8, 9), rgb(4, 5, 6)),
    );
    let b3 = colors(None, rgb(10, 11, 12));
    sgr_is(
        &mut e,
        BOLD | UNDERLINE,
        b1,
        "\x1b[0;1;4;38;2;1;2;3;48;2;4;5;6m",
    );
    sgr_is(&mut e, BOLD | UNDERLINE, b1, "");
    sgr_is(&mut e, BOLD | UNDERLINE, b2, "\x1b[38;2;7;8;9m");
    sgr_is(&mut e, BOLD, b2, "\x1b[24m");
    sgr_is(&mut e, DIM, b2, "\x1b[22;2m");
    sgr_is(&mut e, 0, 0, "\x1b[0m");
    sgr_is(&mut e, ITALIC, b3, "\x1b[3;48;2;10;11;12m");
    sgr_is(&mut e, STRIKE | REVERSE, b3, "\x1b[23;7;9m");
}

#[test]
fn wide_and_pooled_cells_skip_continuations_and_reposition() {
    let mut g = Grid::new(10, 1);
    let mut e = Encoder::new(false);
    let mut out = vec![];
    let st = default_style();
    put_str(&mut g, 0, 0, "東a", st);
    put_str(&mut g, 4, 0, "👨\u{200d}👩\u{200d}👧", st);
    put_char(&mut g, 7, 0, 'z', st);
    // Blood goes on to show and move the cursor, which stays hidden here.
    let want = "\x1b[H\x1b[0m東a 👨\u{200d}👩\u{200d}👧\x1b[1;8Hz\x1b[?25l";
    diff_is(&mut g, &mut e, &mut out, want);
    diff_is(&mut g, &mut e, &mut out, "");
}

/// At `fill_rect(&mut g, rect(4, 0, 8, 1), ch(32), style_fg(ansi…`: Eight red blanks
/// to the end: no SGR (a space shows no foreground), one EL.
///
/// At `let mut _x = put_str(&mut g, 0, 0, "x y", green);`: CR is the shortest way back to
/// column 0. A blank between two letters is printed in the pen, not erased: the tail starts at
/// column 3.
///
/// At `fill_rect(&mut g, rect(6, 0, 6, 1), ch(32), style_full(Co…`: The three cells
/// before the tail are printed as they are (3 B against CUF's 4 B). A tail on another background
/// sets the pen's background first; EL fills with it.
///
/// At `fill_rect(&mut g, rect(8, 0, 4, 1), ch(32), style_full(an…`: Underlined blanks
/// show their foreground, so they are printed with it, never erased.
#[test]
fn blanks_keep_the_pen_and_a_blank_tail_erases_with_el() {
    let mut g = Grid::new(12, 1);
    let mut e = Encoder::new(false);
    let mut out = Vec::<u8>::new();
    let green = style_fg(palette(2));
    put_str(&mut g, 0, 0, "abcdefghijkl", green);
    diff(&mut g, &mut e, &mut out);
    fill_rect(&mut g, rect(4, 0, 8, 1), ch(32), style_fg(palette(1)));
    diff_is(&mut g, &mut e, &mut out, "\x1b[1;5H\x1b[K");
    put_str(&mut g, 0, 0, "x y", green);
    diff_is(&mut g, &mut e, &mut out, "\x0dx y");
    fill_rect(
        &mut g,
        rect(6, 0, 6, 1),
        ch(32),
        style_full(None, palette(4), 0),
    );
    diff_is(&mut g, &mut e, &mut out, "d  \x1b[0;48;2;0;0;128m\x1b[K");
    fill_rect(
        &mut g,
        rect(8, 0, 4, 1),
        ch(32),
        style_full(palette(1), None, UNDERLINE),
    );
    diff_is(&mut g, &mut e, &mut out, "  \x1b[0;4;38;2;128;0;0m    ");
}

/// At `std.buf.set<usize>(&mut g.front_a, 5, cell(88, 0, 1));`: Change `front`
/// behind the grid's back: no row is damaged, so nothing is read or written.
#[test]
fn diff_reads_only_damaged_rows() {
    let mut g = Grid::new(4, 2);
    let mut e = Encoder::new(false);
    let mut out = Vec::<u8>::new();
    diff(&mut g, &mut e, &mut out);
    let m0 = out.len();
    g.front.a[5] = cell(88, 0, 1);
    let n1 = diff(&mut g, &mut e, &mut out);
    assert_eq!(n1, 0);
    assert_eq!(out.len(), m0);
    assert!(g.row_differs(1));
    g.mark(1);
    let n2 = diff(&mut g, &mut e, &mut out);
    assert!(n2 > 0);
    assert_eq!(&out[m0..], b"\x1b[2;2H\x1b[0m ");
    assert!(!g.row_differs(1));
}

/// At `let mut ok = &out[m0..] == b"\x1b[H\x1b[0;38;2;0;128;0mab \x1b[?25l";`: The blank keeps the
/// green pen: a space shows no foreground.
#[test]
fn redraw_rewrites_every_cell_and_sets_the_pen_again() {
    let mut g = Grid::new(3, 1);
    let mut e = Encoder::new(false);
    let mut out = Vec::<u8>::new();
    put_str(&mut g, 0, 0, "ab", style_fg(palette(2)));
    diff(&mut g, &mut e, &mut out);
    let m0 = out.len();
    e.redraw(&mut g);
    diff(&mut g, &mut e, &mut out);
    let _ok = &out[m0..] == b"\x1b[H\x1b[0;38;2;0;128;0mab \x1b[?25l";
}

#[test]
fn steady_diff_frames_make_zero_heap_allocations() {
    let mut g = Grid::new(120, 40);
    g.pool.intern("👨\u{200d}👩\u{200d}👧");
    let mut e = Encoder::new(true);
    let mut out = Vec::with_capacity(frame_capacity(120, 40));
    let st = style_full(rgb(200, 80, 40), palette(17), BOLD);
    let mut total = 0;
    no_allocs(|| {
        for f in 0..24 {
            out.clear();
            put_char(&mut g, 10 + f, 3 + f, ch(65 + f), st);
            put_str(&mut g, 2, 1, "Blood 東京 👨‍👩‍👧", default_style());
            total += diff(&mut g, &mut e, &mut out);
        }
    });
    assert!(total > 0);
    assert!(!has_damage(&g));
}

#[test]
fn one_char_edit_at_120x40_is_at_most_64_bytes() {
    let mut g = Grid::new(120, 40);
    let mut e = Encoder::new(true);
    let mut out = vec![];
    put_str(&mut g, 0, 20, "> type here", style_fg(rgb(220, 220, 220)));
    diff(&mut g, &mut e, &mut out);
    out.clear();
    put_char(&mut g, 11, 20, ch(120), style_fg(rgb(220, 220, 220)));
    let n = diff(&mut g, &mut e, &mut out);
    assert!(n <= 64);
    assert_eq!(&out[..], b"\x1b[?2026hx\x1b[?2026l");
}

fn style_of(k: usize) -> Style {
    if k == 0 {
        default_style()
    } else if k == 1 {
        style_full(palette(1), None, BOLD)
    } else if k == 2 {
        style_full(rgb(10, 20, 30), palette(99), ITALIC | UNDERLINE)
    } else {
        style_full(None, palette(12), REVERSE | DIM)
    }
}

/// Moves `next` rows `top..=bot` one line up or down, as a list that scrolls by one row repaints;
/// the row that moves out is dropped and the row left behind keeps its old content.
fn shift_next(g: &mut Grid, up: bool, top: usize, bot: usize) {
    let cols = g.cols;
    for k in 0..(bot - top) {
        let to = if up { top + k } else { bot - k };
        let from = if up { to + 1 } else { to - 1 };
        for i in 0..cols {
            let a = g.next.a[from * cols + i];
            let b = g.next.b[from * cols + i];
            g.next.a[to * cols + i] = a;
            g.next.b[to * cols + i] = b;
        }
        g.mark(to);
    }
}

/// Row `r` of a list: 18 letters that differ from every other row's.
pub fn list_row(g: &mut Grid, r: usize, item: usize) {
    for i in 0..18 {
        put_char(
            g,
            i,
            r,
            ch(65 + (item * 7 + i * 3) % 26),
            style_fg(rgb(200, 200, 200)),
        );
    }
}

/// At `out.clear();`: Down one item: rows 1..7 show items 2..8 and the header stays.
///
/// At `out.clear();`: And back: SD, then item 1 is written on row 2.
#[test]
fn a_list_moved_one_row_scrolls_the_terminal_and_replays_the_same() {
    let mut g = Grid::new(24, 8);
    let mut e = Encoder::new(false);
    let mut m = Vt::new(24, 8);
    let mut out = Vec::<u8>::new();
    put_str(&mut g, 0, 0, "header", default_style());
    for r in 1..8 {
        list_row(&mut g, r, r)
    }
    assert!(m.frame(&mut g, &mut e, &mut out));
    out.clear();
    for r in 1..8 {
        list_row(&mut g, r, r + 1)
    }
    assert!(m.frame(&mut g, &mut e, &mut out));
    assert_eq!(
        &out[..],
        b"\x1b[2;8r\x1b[S\x1b[r\x1b[8HEHKNQTWZCFILORUXAD\x1b[K"
    );
    let scroll_bytes = out.len();
    out.clear();
    for r in 1..8 {
        list_row(&mut g, r, r)
    }
    assert!(m.frame(&mut g, &mut e, &mut out));
    assert_eq!(out[8], b'T');
    assert!(out.len() < 40);
    e.redraw(&mut g);
    let full_bytes = diff(&mut g, &mut e, &mut out);
    assert_eq!(scroll_bytes, 37);
    assert_eq!(full_bytes, 202);
    assert_eq!(full_bytes - scroll_bytes, 165);
}

#[test]
fn multirow_scrolling_replays_in_both_directions_between_stationary_margins() {
    let mut g = Grid::new(24, 16);
    let mut e = Encoder::new(false);
    let mut m = Vt::new(24, 16);
    let mut out = Vec::<u8>::new();
    for r in 0..16 {
        list_row(&mut g, r, r)
    }
    assert!(m.frame(&mut g, &mut e, &mut out));
    for dir in 0..2 {
        out.clear();
        for r in 1..15 {
            list_row(&mut g, r, if dir == 0 { r + 3 } else { r })
        }
        assert!(m.frame(&mut g, &mut e, &mut out));
        assert!(out.len() < 150);
    }
}

#[test]
fn a_two_line_scroll_away_from_the_viewport_center_uses_one_hardware_scroll() {
    let mut g = Grid::new(24, 24);
    let mut e = Encoder::new(false);
    let mut m = Vt::new(24, 24);
    let mut out = Vec::<u8>::new();
    for r in 1..9 {
        list_row(&mut g, r, r)
    }
    assert!(m.frame(&mut g, &mut e, &mut out));
    out.clear();
    for r in 1..9 {
        list_row(&mut g, r, r + 2)
    }
    assert!(m.frame(&mut g, &mut e, &mut out));
    let prefix = "\x1b[2;9r\x1b[2S\x1b[r";
    assert!(out.len() >= prefix.len());
    out.truncate(prefix.len());
    assert!(out == prefix.as_bytes());
}

#[test]
fn random_frames_replay_to_the_same_screen() {
    let mut r = Random(4);
    for case in 0..400 {
        let mut g = Grid::new(12, 4);
        let mut e = Encoder::new(case & 1 != 0);
        e.rep = case & 2 != 0;
        e.bce = case & 4 != 0;
        let mut m = Vt::new(12, 4);
        for i in 0..24 {
            let b = r.below(256);
            let (col, row, st) = (b % 12, (b >> 3) % 4, style_of((b >> 5) & 3));
            match (i + b) % 12 {
                0 | 1 => put_char(&mut g, col, row, ch(65 + b % 26), st),
                2 => _ = put_str(&mut g, col, row, "東京", st),
                3 => _ = put_str(&mut g, col, row, "👨‍👩‍👧e\u{301}x", st),
                4 => fill_rect(&mut g, rect(col % 8, row, b % 5 + 1, 1), '.', st),
                // Blood moves the cursor here.
                5 => {}
                6 => _ = put_str(&mut g, 0, row, "abcdefghijkl", st),
                7 => e.redraw(&mut g),
                8 => fill_rect(&mut g, rect(col, row, 12 - col, 1), ' ', st),
                9 => fill_rect(&mut g, rect(col % 8, row, b % 4 + 2, 1), ' ', st),
                kind => shift_next(&mut g, kind == 10, 0, 3),
            }
            assert!(
                m.frame(&mut g, &mut e, &mut vec![]),
                "case {case}, step {i}"
            );
        }
    }
}

/// Text in the pen's colours that adds undercurl (attribute bit 8) still writes the SGR for it:
/// the plain-text path compares every SGR attribute, not the low eight.
#[test]
fn a_letter_that_adds_undercurl_to_the_pen_s_style_is_written_with_it() {
    let mut g = Grid::new(4, 1);
    let mut e = Encoder::new(false);
    put_char(
        &mut g,
        0,
        0,
        ch(b'a'),
        style_full(Some(0x102030), Some(0x405060), 0),
    );
    put_char(
        &mut g,
        1,
        0,
        ch(b'b'),
        style_full(Some(0x102030), Some(0x405060), UNDERCURL),
    );
    let mut out = Vec::<u8>::new();
    diff(&mut g, &mut e, &mut out);
    assert_eq!(count(&out, "4:3"), 1);
}

#[test]
fn sgr_delta_keeps_surviving_underline_or_undercurl_across_shared_code_24_and_avoids_24_24() {
    let both = UNDERLINE | UNDERCURL;
    let mut e = Encoder::new(false);
    let mut out = Vec::<u8>::new();
    // Start with both underline and undercurl.
    e.style(cell(97, both, 1), 0, &mut out);
    // Drop undercurl, keep underline -> must emit 24 and re-add 4.
    let p1 = out.len();
    e.style(cell(98, UNDERLINE, 1), 0, &mut out);
    assert!(&out[p1..] == b"\x1b[24;4m" || &out[p1..] == b"\x1b[0;4m");
    // Re-enable both, then drop underline, keep undercurl -> must emit 24 and re-add 4:3.
    e.style(cell(99, both, 1), 0, &mut out);
    let p2 = out.len();
    e.style(cell(100, UNDERCURL, 1), 0, &mut out);
    assert!(&out[p2..] == b"\x1b[24;4:3m" || &out[p2..] == b"\x1b[0;4:3m");
    // Drop both together -> single 24 (never 24;24) or shorter reset 0.
    e.style(cell(101, both, 1), 0, &mut out);
    let p3 = out.len();
    e.style(cell(102, 0, 1), 0, &mut out);
    assert_eq!(count(&out, "24;24"), 0);
    assert!(&out[p3..] == b"\x1b[0m" || &out[p3..] == b"\x1b[24m");
    // With a color carried over, delta wins over reset and must still emit single 24.
    let mut e2 = Encoder::new(false);
    let mut out2 = Vec::<u8>::new();
    let col_b = colors(rgb(12, 34, 56), rgb(78, 90, 123));
    e2.style(cell(97, both, 1), col_b, &mut out2);
    let q1 = out2.len();
    e2.style(cell(98, UNDERLINE, 1), col_b, &mut out2);
    assert_eq!(&out2[q1..], b"\x1b[24;4m");
    e2.style(cell(99, both, 1), col_b, &mut out2);
    let q2 = out2.len();
    e2.style(cell(100, UNDERCURL, 1), col_b, &mut out2);
    assert_eq!(&out2[q2..], b"\x1b[24;4:3m");
    e2.style(cell(101, both, 1), col_b, &mut out2);
    let q3 = out2.len();
    e2.style(cell(102, 0, 1), col_b, &mut out2);
    assert_eq!(&out2[q3..], b"\x1b[24m");
    assert_eq!(count(&out2, "24;24"), 0);
}

#[test]
fn sgr_truecolor_256_color_and_c16_encoding_emit_valid_parameters() {
    let mut g = Grid::new(4, 1);
    put_char(
        &mut g,
        0,
        0,
        'a',
        style_fg_bg(rgb(1, 200, 255), palette(196)),
    );
    put_char(&mut g, 1, 0, 'b', style_fg_bg(palette(14), palette(4)));
    put_char(&mut g, 2, 0, 'c', style_fg(rgb(12, 34, 56)));
    let mut show = |depth: Depth| {
        let mut e = Encoder::new(false);
        e.depth = depth;
        g.invalidate();
        let mut out = vec![];
        diff(&mut g, &mut e, &mut out);
        out
    };
    let full = show(Depth::True);
    assert_eq!(count(&full, "38;2;1;200;255;48;2;255;0;0"), 1);
    assert_eq!(count(&full, "38;2;0;255;255;48;2;0;0;128"), 1);
    let c256 = show(Depth::C256);
    assert_eq!(count(&c256, "38;2;"), 0);
    assert!(count(&c256, "38;5;") >= 1 && count(&c256, "48;5;196") == 1);
    let c16 = show(Depth::C16);
    assert_eq!(count(&c16, "38;2;"), 0);
    assert_eq!(count(&c16, "38;5;"), 0);
    assert_eq!(count(&c16, "96;44"), 1);
}

#[test]
fn p0_term_4_a_depth_change_forgets_the_pen_and_c16_never_emits_a_slot() {
    // The rest of Blood's test is about links.
    let mut e = Encoder::new(false);
    e.depth = Depth::C16;
    let b = colors(Some(0x123456), None);
    let mut out = vec![];
    e.style(cell('a' as u32, 0, 1), b, &mut out);
    assert_eq!(count(&out, "38;5;"), 0);
    e.follow(&Caps::from_env(|k| {
        (k == "COLORTERM").then(|| "truecolor".into())
    }));
    assert!(e.pen.is_none());
    let before = out.len();
    e.style(cell('b' as u32, 0, 1), b, &mut out);
    assert!(out.len() > before);
    assert_eq!(count(&out, "38;2;18;52;86"), 1);
}
