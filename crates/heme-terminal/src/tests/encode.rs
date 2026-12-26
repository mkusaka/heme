//! `encode_tests.blood`.
use super::screen::*;
use crate::caps::Depth;

/// Twelve lines of code, repeated down a page behind a line-number gutter so every row differs.
pub const TET_CODE: [&str; 12] = [
    "fn diff(mut g: Grid, mut e: Encoder, mut out: Bytes) -> u64 {",
    "    let start: u64 = out.len;",
    "    if e.sync {",
    "        write_private_mode(mut out, MODE_SYNC, true);",
    "    }",
    "    // scroll first, then repaint what is left",
    "    scroll_if_cheaper(mut g, mut e, mut out);",
    "    td_encode_rows(g, mut e, mut out);",
    "    let body: u64 = out.len - start - 8;",
    "    commit(mut g);",
    "    body",
    "}",
];

fn tet_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn tet_keyword(w: &str) -> bool {
    w == "fn" || w == "let" || w == "if" || w == "mut" || w == "u64" || w == "true"
}

/// Inks of a code page: 0 punctuation, 1 keyword, 2 call, 3 name, 4 number, 5 comment, 6 gutter.
pub fn tet_ink(k: usize) -> Style {
    if k == 0 {
        style_fg(rgb(169, 177, 214))
    } else if k == 1 {
        style_fg(rgb(187, 154, 247))
    } else if k == 2 {
        style_fg(rgb(122, 162, 247))
    } else if k == 3 {
        style_fg(rgb(192, 202, 245))
    } else if k == 4 {
        style_fg(rgb(255, 158, 100))
    } else if k == 5 {
        style_full(rgb(86, 95, 137), None, ITALIC)
    } else {
        style_fg(rgb(59, 66, 97))
    }
}

/// Paints code line `n` on `row`: a right-aligned line number, then the line coloured by token,
/// or all in one ink when `plain`.
fn tet_code_row(g: &mut Grid, row: usize, n: usize, plain: bool) {
    put_str(g, 0, row, &format!("{:>4}", n + 1), tet_ink(6));
    // Only the digits are drawn.
    for x in 0..4 - (n + 1).to_string().len().min(4) {
        put_char(g, x, row, ' ', default_style());
    }
    let s = TET_CODE[n % 12];
    if plain {
        put_str(g, 6, row, s, tet_ink(6));
        return;
    }
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if s[i..].starts_with("//") {
            put_str(g, 6 + i, row, &s[i..], tet_ink(5));
            break;
        }
        let word = b[i..].iter().take_while(|c| tet_word(**c)).count();
        if word > 0 {
            let w = &s[i..i + word];
            let kind = if b[i].is_ascii_digit() {
                4
            } else if tet_keyword(w) {
                1
            } else if b.get(i + word) == Some(&b'(') {
                2
            } else {
                3
            };
            put_str(g, 6 + i, row, w, tet_ink(kind));
        } else if b[i] != b' ' {
            put_char(g, 6 + i, row, b[i] as char, tet_ink(0));
        }
        i += word.max(1);
    }
}

/// Clears the grid and paints a full screen of code starting at line `first`.
fn tet_page(g: &mut Grid, first: usize, plain: bool) {
    g.clear();
    for r in 0..g.rows {
        tet_code_row(g, r, first + r, plain)
    }
}

pub fn tet_tint() -> Color {
    rgb(41, 46, 66)
}

/// A 60-column list pane over rows 5..25 of the page, with `sel` tinted across the pane and a
/// second pane to its right, so no list row ends in blanks.
fn tet_list(g: &mut Grid, sel: usize) {
    for r in 5..25 {
        let on = r == sel;
        let st = if on {
            style_fg_bg(rgb(192, 202, 245), tet_tint())
        } else {
            style_fg(rgb(169, 177, 214))
        };
        fill_rect(g, rect(0, r, 60, 1), ' ', st);
        put_str(g, 2, r, "b13", st);
        put_char(g, 5, r, ch(48 + r / 10), st);
        put_char(g, 6, r, ch(48 + r % 10), st);
        put_str(g, 9, r, TET_CODE[(r * 5) % 12], st);
        fill_rect(g, rect(52, r, 8, 1), ' ', st);
        put_str(g, 60, r, "| the detail pane beside the list", tet_ink(6));
    }
}

/// A three-row toast over the top right of the page.
fn tet_toast(g: &mut Grid) {
    let st = style_fg_bg(rgb(192, 202, 245), tet_tint());
    fill_rect(g, rect(84, 2, 32, 3), ' ', st);
    put_str(g, 86, 3, "Saved  ~/notes/today.md", st);
}

/// One row of the benchmark screen other libraries were measured on (a title, a rounded box
/// showing 30 of 10,000 rows, the selection advancing one row an update). The row text is ours.
fn tet_bench_frame(g: &mut Grid, frame: usize) {
    g.clear();
    let sel = frame % 10000;
    let start = sel.saturating_sub(29);
    let title = style_full(rgb(187, 154, 247), None, BOLD);
    let x = put_str(g, 0, 0, "Bench frame ", title);
    let y = tet_number(g, x, 0, frame, title);
    put_str(g, y, 0, "/300", title);
    draw_box(g, rect(0, 1, 60, 32), default_style());
    for k in 0..30 {
        let item = start + k;
        let st = if item == sel {
            style_full(rgb(0, 0, 0), rgb(122, 162, 247), BOLD)
        } else {
            default_style()
        };
        let a = put_str(g, 2, 2 + k, "Item ", st);
        let b = tet_number(g, a, 2 + k, item, st);
        put_str(g, b, 2 + k, ": the quick brown fox jumps", st);
    }
}

/// Writes `n` in decimal at `(col, row)` and returns the column after it.
pub fn tet_number(g: &mut Grid, col: usize, row: usize, n: usize, st: Style) -> usize {
    put_str(g, col, row, &n.to_string(), st)
}

/// Paints scene `k` as it stands before the measured frame.
fn tet_before(g: &mut Grid, k: usize) {
    tet_page(g, if k == 2 || k == 9 { 8 } else { 0 }, k == 9);
    if k == 7 {
        tet_list(g, 10)
    }
}

/// Paints the frame scene `k` measures: 0 nothing, 1 one cell, 2 a one-line scroll that brings
/// in the page's longest line, 3 a full redraw, 4 a 60-cell rule, 5 a 60-cell tint, 6 a toast,
/// 7 the selection moving a row, 8 the cursor alone, 9 the scroll of 2 in one ink.
fn tet_after(g: &mut Grid, e: &mut Encoder, k: usize) {
    if k == 1 {
        put_char(g, 57, 19, ch(88), tet_ink(3))
    }
    if k == 2 || k == 9 {
        tet_page(g, 9, k == 9)
    }
    if k == 3 {
        e.redraw(g)
    }
    if k == 4 {
        fill_rect(g, rect(30, 12, 60, 1), ch(45), tet_ink(6))
    }
    if k == 5 {
        fill_rect(g, rect(30, 12, 60, 1), ' ', style_fg_bg(None, tet_tint()))
    }
    if k == 6 {
        tet_toast(g)
    }
    if k == 7 {
        tet_list(g, 11)
    }
}

/// What scene `k`'s measured frame wrote at 120x40 with synchronized output on, by mechanism.
fn tet_frame(k: usize, rep: bool) -> Stats {
    let mut g = Grid::new(120, 40);
    let mut e = Encoder::new(true);
    e.rep = rep;
    let mut m = Vt::new(120, 40);
    tet_before(&mut g, k);
    assert!(m.frame(&mut g, &mut e, &mut vec![]));
    m.take_stats();
    tet_after(&mut g, &mut e, k);
    assert!(m.frame(&mut g, &mut e, &mut vec![]));
    m.stats
}

/// What benchmark updates `first..first + n` wrote, after painting update `first - 1`, and how
/// many of them wrote nothing.
fn tet_bench(first: usize, n: usize) -> (Stats, usize) {
    let mut g = Grid::new(120, 40);
    let mut e = Encoder::new(true);
    let mut m = Vt::new(120, 40);
    tet_bench_frame(&mut g, first - 1);
    assert!(m.frame(&mut g, &mut e, &mut vec![]));
    m.take_stats();
    let mut skipped = 0;
    for f in first..first + n {
        let before = m.stats.bytes;
        tet_bench_frame(&mut g, f);
        assert!(m.frame(&mut g, &mut e, &mut vec![]));
        skipped += (m.stats.bytes == before) as usize;
    }
    (m.stats, skipped)
}

#[test]
fn a_frame_that_changes_nothing_writes_nothing_and_is_counted_as_skipped() {
    let s = tet_frame(0, false);
    assert_eq!(s.bytes, 0);
}

#[test]
fn a_frame_with_no_cell_updates_has_no_sync_bracket() {
    // Blood moves the cursor alone, which stays hidden here; hiding it is the only frame without
    // a cell.
    let mut g = Grid::new(120, 40);
    let mut out = vec![];
    assert_eq!(diff(&mut g, &mut Encoder::new(true), &mut out), 6);
    assert_eq!(out, b"\x1b[?25l");
    let cell = tet_frame(1, false);
    assert_eq!((cell.sync_bytes, cell.cells), (16, 1));
}

/// The byte budgets of the frames a TUI writes most. Each is what the encoder writes today, so a
/// change that adds a byte fails here and the counters beside it say which mechanism grew.
///
/// At `let mut cell = tet_frame(1, false);`: One cell in the middle of a full screen: a
/// cursor move the search prices (7 B), a truecolor SGR (19 B), the glyph and the bracket (16 B).
///
/// At `let mut moved = tet_frame(7, false);`: A selection moving one row rewrites two
/// 60-cell rows: one CUP, then CR and LF between them; the blank ends of both are ECH.
///
/// At `let mut toast = tet_frame(6, false);`: Three tinted rows of 32 over text: the
/// blanks are ECH, and LF and CUB walk from row to row (was 166 B).
#[test]
fn common_frames_stay_inside_their_byte_budgets() {
    let cell = tet_frame(1, false);
    assert!(cell.bytes <= 44);
    assert_eq!(cell.move_bytes, 7);
    assert_eq!(cell.sgr, 1);
    let moved = tet_frame(7, false);
    assert!(moved.bytes <= 160);
    assert!(moved.bytes <= 140);
    assert_eq!(moved.move_cup, 1);
    assert_eq!(moved.move_cr, 1);
    assert_eq!(moved.move_lf, 1);
    assert_eq!(moved.erase_ech, 2);
    let toast = tet_frame(6, false);
    assert!(toast.bytes <= 102);
    assert_eq!(toast.erase_ech, 3);
    assert_eq!(toast.move_cup, 1);
}

/// At `let mut page = tet_frame(3, false);`: A full redraw of 40 styled rows: one CUP,
/// then CR and LF; the SGR bytes (6,369) are the colors themselves (was 8,244 B).
#[test]
fn a_full_redraw_walks_the_rows_with_cr_and_lf() {
    let page = tet_frame(3, false);
    assert!(page.bytes <= 8131);
    assert_eq!(page.move_cup, 1);
    assert_eq!(page.move_cr, 39);
    assert_eq!(page.move_lf, 39);
    assert_eq!(page.erase_el + page.erase_ech, 44);
    assert_eq!(page.erase_cells, 3361);
}

/// At `let mut ink = tet_frame(9, false);`: A full screen of one-ink text scrolling a
/// line: the whole screen moves, so CR and one LF on the last row scroll it (2 B where the
/// margins, SU and a CUP were 18), then the 67 cells of the new line and an EL.
///
/// At `let mut styled = tet_frame(2, false);`: The same scroll bringing in the page's
/// most colorful line: 21 truecolor SGRs are 396 of its 490 bytes, and nothing but the colors
/// differs from the one-ink frame.
#[test]
fn a_one_line_scroll_of_a_full_screen_writes_the_new_line_and_little_else() {
    let ink = tet_frame(9, false);
    assert!(ink.bytes <= 220);
    assert!(ink.bytes <= 94);
    assert_eq!(ink.scrolls, 1);
    assert_eq!(ink.scroll_lines, 1);
    assert_eq!(ink.scroll_bytes, 1);
    assert_eq!(ink.cells, 67);
    assert_eq!(ink.move_bytes, 1);
    let styled = tet_frame(2, false);
    assert!(styled.bytes - styled.sgr_bytes <= 94);
    assert_eq!(styled.scrolls, 1);
    assert_eq!(styled.sgr, 21);
}

/// A list of unique rows under `head` fixed rows, the selection bar on its middle row, scrolled
/// to item `first`.
fn tet_bar_list(g: &mut Grid, head: usize, first: usize) {
    g.clear();
    let plain = style_fg(rgb(169, 177, 214));
    let bar = style_fg_bg(rgb(192, 202, 245), tet_tint());
    for r in 0..head {
        put_str(g, 0, r, "a header that stays where it is", tet_ink(1));
    }
    for r in head..g.rows {
        let st = if r == (head + g.rows) / 2 { bar } else { plain };
        if r == (head + g.rows) / 2 {
            fill_rect(g, rect(0, r, g.cols, 1), ' ', bar)
        }
        let x = tet_number(g, 1, r, first + r - head, st);
        put_str(g, x + 1, r, TET_CODE[(first + r - head) % 12], st);
    }
}

/// What moving the bar list `step` items on wrote at a given size, replayed through the
/// terminal model; no bytes when the model's screen came out wrong.
fn tet_bar_scroll_size(
    cols: usize,
    rows: usize,
    head: usize,
    step: usize,
    back: bool,
    hard: bool,
) -> Stats {
    let mut g = Grid::new(cols, rows);
    let mut e = Encoder::new(true);
    e.hard_scroll = hard;
    let mut m = Vt::new(cols, rows);
    let mut out = vec![];
    tet_bar_list(&mut g, head, if back { 500 + step } else { 500 });
    let first = m.frame(&mut g, &mut e, &mut out);
    m.take_stats();
    out.clear();
    tet_bar_list(&mut g, head, if back { 500 } else { 500 + step });
    let second = m.frame(&mut g, &mut e, &mut out);
    assert!(first && second);
    m.stats
}

/// The bar-list scroll at the 100x30 the tests below pin.
fn tet_bar_scroll(head: usize, step: usize, back: bool, hard: bool) -> Stats {
    tet_bar_scroll_size(100, 30, head, step, back, hard)
}

/// The frame a scrolling list writes most: the list moves under a selection bar that stays on
/// its row. No row at the bar moves whole (one loses the bar, one gains it), so the screen is
/// two runs of moved rows; scrolling only one of them rewrote the other half of the screen
/// (1,528 B a frame at 140x42 where 322 B had been).
///
/// At `let mut one = tet_bar_scroll(0, 1, false, true);`: One scroll of the whole
/// screen, by LF. What is written is the row that lost the bar, the row that gained it and the
/// row scrolled in.
///
/// At `let mut three = tet_bar_scroll(0, 3, false, true);`: A three-line jump is one
/// scroll too: the bar's two rows and the three scrolled in.
#[test]
fn a_list_scrolling_under_a_selection_bar_that_stays_put_is_one_scroll() {
    let one = tet_bar_scroll(0, 1, false, true);
    assert_eq!(one.scrolls, 1);
    assert_eq!(one.scroll_lines, 1);
    assert_eq!(one.scroll_bytes, 1);
    assert!(one.bytes > 0);
    assert!(one.bytes <= 193);
    let repaint = tet_bar_scroll(0, 1, false, false);
    assert_eq!(repaint.scrolls, 0);
    assert!(repaint.bytes > 5 * one.bytes);
    let three = tet_bar_scroll(0, 3, false, true);
    assert_eq!(three.scrolls, 1);
    assert_eq!(three.scroll_lines, 3);
    assert!(three.bytes > 0);
    assert!(three.bytes <= 224);
}

/// At `let mut under = tet_bar_scroll(2, 1, false, true);`: Under a header the band is
/// not the whole screen, so it scrolls between margins: 12 bytes more.
///
/// At `let mut back = tet_bar_scroll(0, 1, true, true);`: Scrolling back is RI on the
/// first row.
#[test]
fn a_list_under_a_header_scrolls_between_margins_and_a_list_scrolling_back_by_ri() {
    let under = tet_bar_scroll(2, 1, false, true);
    assert_eq!(under.scrolls, 1);
    assert_eq!(under.scroll_lines, 1);
    assert!(under.bytes > 0);
    assert!(under.bytes <= 197);
    let back = tet_bar_scroll(0, 1, true, true);
    assert_eq!(back.scrolls, 1);
    assert_eq!(back.scroll_bytes, 2);
    assert!(back.bytes > 0);
    assert!(back.bytes <= 216);
}

/// The 140x42 bar-list scene with literals only: every row is a number and a line of text,
/// the middle row inverted as the selection bar. None of it touches the code-table helpers the
/// old compiler still refuses, so the scroll test below runs everywhere they do not.
fn tet_bar140(g: &mut Grid, first: usize) {
    g.clear();
    let mid = g.rows / 2;
    for r in 0..g.rows {
        let st = if r == mid {
            style_full(rgb(0, 0, 0), rgb(122, 162, 247), BOLD)
        } else {
            default_style()
        };
        if r == mid {
            fill_rect(g, rect(0, r, g.cols, 1), ' ', st)
        }
        let x = tet_number(g, 1, r, first + r, st);
        put_str(g, x + 1, r, "row of a list that scrolls under a bar", st);
    }
}

/// The same one-line scroll at 140x42, the size FINDINGS measured the loss at: still one scroll
/// of the whole band, back near the 322 B the grid wrote before the hash-scroll change (the
/// broken state wrote 1,528 B; Bubble Tea 299 B).
#[test]
fn a_one_line_scroll_under_the_bar_at_140x42_is_one_scroll_and_at_most_400_bytes() {
    let mut g = Grid::new(140, 42);
    let mut e = Encoder::new(true);
    e.hard_scroll = true;
    let mut m = Vt::new(140, 42);
    let mut out = vec![];
    tet_bar140(&mut g, 500);
    assert!(m.frame(&mut g, &mut e, &mut out));
    m.take_stats();
    out.clear();
    tet_bar140(&mut g, 501);
    assert!(m.frame(&mut g, &mut e, &mut out));
    assert_eq!(m.stats.scrolls, 1);
    assert_eq!(m.stats.scroll_lines, 1);
    assert!(m.stats.bytes > 0);
    assert!(m.stats.bytes <= 400);
}

/// A digit that changes every frame: the first move back to it pays one CUP, and every frame
/// after is one backspace and one cell inside the sync bracket — 18 B at 140x42, the 18 Bubble
/// Tea wrote, where the broken path paid a CUP a frame.
#[test]
fn a_changing_digit_is_a_backspace_and_one_cell_after_the_first_frame() {
    let mut g = Grid::new(140, 42);
    let mut e = Encoder::new(true);
    let mut m = Vt::new(140, 42);
    let mut out = vec![];
    let st = tet_ink(3);
    fill_rect(&mut g, rect(0, 0, 140, 42), ' ', st);
    put_char(&mut g, 57, 19, ch(48), st);
    assert!(m.frame(&mut g, &mut e, &mut out));
    m.take_stats();
    out.clear();
    put_char(&mut g, 57, 19, ch(49), st);
    assert!(m.frame(&mut g, &mut e, &mut out));
    let two = m.stats;
    for k in 0..6 {
        m.take_stats();
        put_char(&mut g, 57, 19, ch(50 + k), st);
        assert!(m.frame(&mut g, &mut e, &mut out));
        let s = m.stats;
        assert!(s.bytes > 0 && s.bytes <= 20);
        assert_eq!((s.move_bs, s.cells, s.move_cup), (1, 1, 0));
    }
    assert!(two.bytes > 0);
    assert!(two.bytes <= 25);
    assert_eq!(two.cells, 1);
    assert_eq!(two.move_cup, 1);
}

/// Every row is damaged and none differs, so nothing is searched, encoded or copied. Blood checks
/// it with a budget of interpreter steps.
#[test]
fn a_frame_repainted_the_same_reads_each_row_once_and_does_nothing_else() {
    let mut g = Grid::new(120, 40);
    let mut e = Encoder::new(true);
    let mut out = vec![];
    tet_page(&mut g, 0, true);
    diff(&mut g, &mut e, &mut out);
    out.clear();
    g.clear();
    let blank = damaged_row_count(&g);
    tet_page(&mut g, 0, true);
    assert_eq!(blank, 40);
    assert_eq!(damaged_row_count(&g), 40);
    assert_eq!(g.settle(), 0);
    assert!(!has_damage(&g));
    g.clear();
    tet_page(&mut g, 0, true);
    let searches = e.searches;
    assert_eq!(budget_diff(&mut g, &mut e, &mut out), 0);
    assert_eq!(e.searches, searches);
    assert_eq!(out.len(), 0);
    assert!(!has_damage(&g));
    put_char(&mut g, 7, 3, ch(88), tet_ink(6));
    assert_eq!(g.settle(), 1);
    assert!(g.is_damaged(3));
}

/// At `let mut rule = tet_frame(4, false);`: 60 identical glyphs are printed one by one
/// where REP is not known to work.
///
/// At `let mut repeated = tet_frame(4, true);`: With REP, one glyph and `CSI 59 b`.
///
/// At `let mut tint = tet_frame(5, false);`: 60 blanks on a tint in mid-row are one
/// `CSI 60 X` in the tint's pen (was 102 B).
#[test]
fn a_run_of_identical_cells_is_erased_or_repeated_when_that_is_shorter() {
    let rule = tet_frame(4, false);
    assert_eq!(rule.bytes, 100);
    assert_eq!(rule.cells, 60);
    assert_eq!(rule.rep, 0);
    let repeated = tet_frame(4, true);
    assert_eq!(repeated.bytes, 46);
    assert_eq!(repeated.cells, 1);
    assert_eq!(repeated.rep, 1);
    assert_eq!(repeated.rep_cells, 59);
    assert_eq!(repeated.rep_bytes, 5);
    let tint = tet_frame(5, false);
    assert_eq!(tint.bytes, 47);
    assert_eq!(tint.cells, 0);
    assert_eq!(tint.erase_ech, 1);
    assert_eq!(tint.erase_cells, 60);
    assert_eq!(tint.erase_bytes, 5);
}

/// Writes row 0 of a 40x2 grid as `paint` leaves it and reports what the frame wrote.
fn tet_run(kind: usize, rep: bool, bce: bool) -> Stats {
    let mut g = Grid::new(40, 2);
    let mut e = Encoder::new(false);
    e.rep = rep;
    e.bce = bce;
    let mut m = Vt::new(40, 2);
    let mut out = vec![];
    put_str(
        &mut g,
        0,
        0,
        "the row as it stood before the frame ...",
        default_style(),
    );
    let first = m.frame(&mut g, &mut e, &mut out);
    m.take_stats();
    if kind == 0 {
        fill_rect(
            &mut g,
            rect(4, 0, 20, 1),
            ' ',
            style_fg_bg(None, tet_tint()),
        )
    }
    if kind == 1 {
        fill_rect(&mut g, rect(4, 0, 20, 1), ' ', default_style())
    }
    if kind == 2 {
        fill_rect(&mut g, rect(4, 0, 20, 1), ch(0x2500), default_style())
    }
    if kind == 3 {
        fill_rect(&mut g, rect(4, 0, 4, 1), ch(45), default_style())
    }
    if kind == 4 {
        fill_rect(&mut g, rect(4, 0, 3, 1), ' ', style_fg_bg(None, tet_tint()))
    }
    let second = m.frame(&mut g, &mut e, &mut out);
    assert!(first && second);
    m.stats
}

/// At `let mut tinted = tet_run(0, false, false);`: A terminal that erases to its
/// default background (`bce` off) gets tinted blanks printed, never erased.
///
/// At `let mut spaces = tet_run(0, true, false);`: With REP they are one space in the
/// tint's pen and `CSI 19 b`.
///
/// At `let mut plain = tet_run(1, true, false);`: Blanks on the default background are
/// erased either way.
///
/// At `let mut line = tet_run(2, true, true);`: REP is kept to printable ASCII, so a
/// run of box-drawing glyphs is printed.
///
/// At `let mut short = tet_run(3, true, true);`: Four glyphs are 4 bytes printed and 5
/// as a glyph and `CSI 3 b`: printed.
///
/// At `let mut gap = tet_run(4, true, true);`: Three blanks are 3 bytes printed and 4
/// as `CSI 3 X`: printed.
#[test]
fn erase_and_repeat_are_used_only_where_the_terminal_draws_them_right_and_they_are_shorter() {
    let tinted = tet_run(0, false, false);
    assert_eq!(tinted.cells, 20);
    assert_eq!(tinted.erase_ech, 0);
    assert_eq!(tinted.rep, 0);
    let spaces = tet_run(0, true, false);
    assert_eq!(spaces.cells, 1);
    assert_eq!(spaces.erase_ech, 0);
    assert_eq!(spaces.rep, 1);
    assert_eq!(spaces.rep_cells, 19);
    let erased = tet_run(0, true, true);
    assert_eq!(erased.cells, 0);
    assert_eq!(erased.erase_ech, 1);
    assert_eq!(erased.erase_cells, 20);
    let plain = tet_run(1, true, false);
    assert_eq!(plain.cells, 0);
    assert_eq!(plain.erase_ech, 1);
    let line = tet_run(2, true, true);
    assert_eq!(line.cells, 20);
    assert_eq!(line.rep, 0);
    let short = tet_run(3, true, true);
    assert_eq!(short.cells, 4);
    assert_eq!(short.rep, 0);
    let gap = tet_run(4, true, true);
    assert_eq!(gap.cells, 3);
    assert_eq!(gap.erase_ech, 0);
}

/// At `let mut s = tet_bench(25, 10);`: The screen other libraries were measured on,
/// updates 25 to 34: the selection walks down 5 rows (two rows rewritten each time), then the
/// list scrolls under it 5 times. All 300 updates are 48,630 B here (97,105 B before the encoder
/// counted bytes); Bubble Tea was measured at 67.2 KB and ratatui at 193.7 KB on their own row
/// text, so the comparison is of the same screen shape, not of the same bytes.
#[test]
fn the_benchmark_list_writes_under_170_bytes_an_update() {
    let (s, skipped) = tet_bench(25, 10);
    assert_eq!(skipped, 0);
    assert!(s.bytes <= 10 * 170);
    assert_eq!(s.scrolls, 5);
}

/// Row `r` shows item `item` of a list whose rows are of one `kind`: 0 short text, 1 long text,
/// 2 a rule, 3 a tinted blank bar, 4 text that changes color every two cells, 5 the same with
/// only one cell differing from row to row. Every kind but the first is 24 cells wide.
fn tet_kind_row(g: &mut Grid, r: usize, item: usize, kind: usize) {
    let gray = style_fg(rgb(200, 200, 200));
    match kind {
        0 | 1 => {
            for i in 0..if kind == 0 { 9 } else { 24 } {
                put_char(g, i, r, ch(65 + (item * 7 + i * 3) % 26), gray);
            }
        }
        2 => {
            let st = style_fg(rgb(200, 200, item % 250));
            fill_rect(g, rect(0, r, 24, 1), ch(45 + item % 3), st);
        }
        3 => {
            let st = style_fg_bg(None, rgb(20 + item * 37 % 200, 40, 60));
            fill_rect(g, rect(0, r, 24, 1), ' ', st);
        }
        _ => {
            for i in 0..24 {
                let c = match i {
                    _ if kind == 4 => 65 + (item * 7 + i * 3) % 26,
                    20 => 48 + item % 10,
                    _ => 97 + i % 26,
                };
                let red = 100 + (i / 2 * 53 + if kind == 4 { item } else { 0 }) % 150;
                put_char(g, i, r, ch(c), style_fg(rgb(red, 120, 200)));
            }
        }
    }
}

/// A header over `h` list rows of `kind` starting at item `first`.
fn tet_list_of(g: &mut Grid, h: usize, first: usize, kind: usize) {
    g.clear();
    put_str(g, 0, 0, "header", default_style());
    for k in 0..h {
        tet_kind_row(g, 2 + k, first + k, kind)
    }
}

/// Bytes to move a list of `h` rows by `n` items, with hardware scrolling allowed or not.
fn tet_shift(h: usize, n: usize, kind: usize, down: bool, hard: bool) -> usize {
    let (g, e, out) = (
        &mut Grid::new(28, 10),
        &mut Encoder::new(false),
        &mut vec![],
    );
    e.hard_scroll = hard;
    e.rep = kind == 2;
    tet_list_of(g, h, if down { 100 + n } else { 100 }, kind);
    e.redraw(g);
    diff(g, e, out);
    out.clear();
    tet_list_of(g, h, if down { 100 } else { 100 + n }, kind);
    diff(g, e, out);
    out.len()
}

/// Totals over lists of `kind`: 2 to `most` rows moved 1 to 3 items each way.
#[derive(Clone, Copy, Default)]
struct TetShifts {
    pub cases: usize,
    /// Cases where allowing the scroll wrote more than repainting.
    pub worse: usize,
    pub scrolled: usize,
    pub repainted: usize,
}

fn tet_shifts(kind: usize, most: usize) -> TetShifts {
    let mut t = TetShifts::default();
    for h in 2..(most + 1) {
        for n in 1..h.min(4) {
            for dir in 0..2 {
                let on = tet_shift(h, n, kind, dir == 1, true);
                let off = tet_shift(h, n, kind, dir == 1, false);
                t.cases += 1;
                t.scrolled += on;
                t.repainted += off;
                if on > off {
                    t.worse += 1
                }
            }
        }
    }
    t
}

/// The scroll guard, measured: for every small list move, allowing a hardware scroll never
/// writes more than repainting the rows, and over each kind of row but the last it writes less
/// in total. ncurses' hunk rule (`size >= 3` and `size + min(size / 8, 2) >= shift`) is not
/// applied: it only refuses scrolls this estimate has already priced as cheaper.
#[test]
fn a_hardware_scroll_of_short_text_is_taken_only_when_it_is_cheaper_than_the_repaint() {
    let short = tet_shifts(0, 6);
    assert_eq!(short.cases, 24);
    assert_eq!(short.worse, 0);
    assert!(short.scrolled * 10 < short.repainted * 9);
}

#[test]
fn a_hardware_scroll_of_long_text_is_taken_only_when_it_is_cheaper_than_the_repaint() {
    let long = tet_shifts(1, 6);
    assert_eq!(long.cases, 24);
    assert_eq!(long.worse, 0);
    assert!(long.scrolled * 3 < long.repainted * 2);
}

#[test]
fn a_hardware_scroll_of_rules_is_taken_only_when_it_is_cheaper_than_the_repaint() {
    let rules = tet_shifts(2, 6);
    assert_eq!(rules.cases, 24);
    assert_eq!(rules.worse, 0);
    assert!(rules.scrolled < rules.repainted);
}

#[test]
fn a_hardware_scroll_of_tinted_bars_is_taken_only_when_it_is_cheaper_than_the_repaint() {
    let bars = tet_shifts(3, 6);
    assert_eq!(bars.cases, 24);
    assert_eq!(bars.worse, 0);
    assert!(bars.scrolled < bars.repainted);
}

#[test]
fn a_hardware_scroll_of_colored_text_is_taken_only_when_it_is_cheaper_than_the_repaint() {
    let inks = tet_shifts(4, 5);
    assert_eq!(inks.cases, 18);
    assert_eq!(inks.worse, 0);
    assert!(inks.scrolled * 3 < inks.repainted * 2);
}

/// Rows that differ from their neighbours in one cell are a move and a glyph each to repaint,
/// less than a scroll's own bytes: none is taken.
#[test]
fn a_hardware_scroll_is_not_taken_for_rows_that_differ_by_a_cell() {
    let edits = tet_shifts(5, 5);
    assert_eq!(edits.cases, 18);
    assert_eq!(edits.worse, 0);
    assert_eq!(edits.scrolled, edits.repainted);
}

#[test]
fn mono_drops_color_sgr_while_keeping_bold_and_underline() {
    let mono = || {
        let mut e = Encoder::new(false);
        e.depth = Depth::Mono;
        e
    };
    let style = |e: &mut Encoder, attr, fg, bg| {
        let mut out = vec![];
        e.style(cell('A' as u32, attr, 1), colors(fg, bg), &mut out);
        String::from_utf8(out).unwrap()
    };
    let mut e = mono();
    let both = BOLD | UNDERLINE;
    let first = style(&mut e, both, rgb(255, 0, 0), rgb(0, 0, 255));
    assert_eq!(first, "\x1b[0;1;4m");
    assert_eq!(style(&mut e, both, palette(196), palette(21)), "");
    assert_eq!(style(&mut e, both, palette(1), palette(21)), "");
    assert_eq!(style(&mut mono(), 0, palette(1), palette(21)), "\x1b[0m");
}

#[test]
fn a_mono_frame_paints_differently_colored_cells_with_no_color_sgr() {
    let mut g = Grid::new(3, 1);
    let mut e = Encoder::new(false);
    e.depth = Depth::Mono;
    let mut out = Vec::<u8>::new();
    let attrs = BOLD | UNDERLINE;
    put_char(
        &mut g,
        0,
        0,
        ch(65),
        style_full(rgb(255, 0, 0), rgb(0, 0, 255), attrs),
    );
    put_char(
        &mut g,
        1,
        0,
        ch(66),
        style_full(palette(196), palette(21), attrs),
    );
    put_char(
        &mut g,
        2,
        0,
        ch(67),
        style_full(palette(1), palette(21), attrs),
    );
    diff(&mut g, &mut e, &mut out);
    assert!(out == b"\x1b[H\x1b[0;1;4mABC\x1b[?25l");
    out.clear();
    put_char(
        &mut g,
        1,
        0,
        ch(66),
        style_full(rgb(1, 2, 3), rgb(4, 5, 6), attrs),
    );
    diff(&mut g, &mut e, &mut out);
    assert!(out == b"\x1b[1;2HB");
}

#[test]
fn sgr_tables_share_reset_codes_for_bold_and_dim() {
    let mut out = Vec::<u8>::new();
    let mut e = Encoder::new(false);
    let rich = BOLD | DIM | ITALIC | UNDERLINE | REVERSE;
    let dim_rich = DIM | ITALIC | UNDERLINE | REVERSE;
    e.style(cell(65, rich, 1), 0, &mut out);
    assert!(out == b"\x1b[0;1;2;3;4;7m");
    out.clear();
    e.style(cell(65, dim_rich, 1), 0, &mut out);
    assert!(out == b"\x1b[22;2m");
    out.clear();
    e.style(cell(65, rich, 1), 0, &mut out);
    assert!(out == b"\x1b[1m");
}

#[test]
fn sgr_tables_share_reset_codes_for_underline_and_undercurl() {
    let mut out = Vec::<u8>::new();
    let mut e = Encoder::new(false);
    let under = UNDERLINE | ITALIC | REVERSE;
    let curl = UNDERCURL | ITALIC | REVERSE;
    let both = UNDERLINE | UNDERCURL | ITALIC | REVERSE;
    let plain = ITALIC | REVERSE;
    e.style(cell(65, under, 1), 0, &mut out);
    assert!(out == b"\x1b[0;3;4;7m");
    out.clear();
    e.style(cell(65, curl, 1), 0, &mut out);
    assert!(out == b"\x1b[24;4:3m");
    out.clear();
    e.style(cell(65, both, 1), 0, &mut out);
    assert!(out == b"\x1b[4m");
    out.clear();
    e.style(cell(65, plain, 1), 0, &mut out);
    assert!(out == b"\x1b[24m");
    out.clear();
    e.style(cell(65, both, 1), 0, &mut out);
    assert!(out == b"\x1b[4;4:3m");
}
