//! `grid_draw_tests.blood`.
use super::screen::*;
use super::support::*;

use crate::text::{self, Cut};

fn steady_frames(g: &mut Grid, out: &mut Vec<u8>, frames: usize) {
    let border = style_fg_bg(rgb(120, 180, 255), palette(0));
    let text = style_full(palette(220), None, BOLD | UNDERLINE);
    for f in 0..frames {
        out.clear();
        fill_rect(g, rect(2, 1, 80, 20), ' ', default_style());
        draw_box(g, rect(2, 1, 40, 8), border);
        put_str(g, 4, 2, "Blood TUI 東京 👨‍👩‍👧", text);
        put_char(g, 4 + f % 30, 5, ch(65 + f % 26), text);
        assert!(verify_invariants(g));
        for r in (0..g.rows).filter(|r| g.is_damaged(*r) && g.row_differs(*r)) {
            for c in 0..g.cols {
                g.write_glyph(cell_at(g, c, r).0, out);
            }
        }
        commit(g);
        assert!(!has_damage(g) && verify_invariants(g));
    }
}

#[test]
fn cell_packing_colors_attrs_and_widths() {
    assert_eq!(BLANK, cell(32, 0, 1));
    assert_eq!(colors(None, None), 0);
    let mut g = Grid::new(1, 1);
    assert_eq!(cell_at(&g, 0, 0), (BLANK, 0));
    let (rgb, other) = (rgb(0x12, 0xAB, 0xEF), palette(208));
    assert_eq!(rgb, Some(0x12ABEF));
    for (fg, bg) in [(None, None), (rgb, other), (other, None), (None, rgb)] {
        let style = style_full(fg, bg, BOLD | STRIKE);
        put_char(&mut g, 0, 0, 'x', style);
        assert_eq!(g.style_at(0, 0), style);
    }
    let max = cell(0x10FFFF, 0xFF, 2);
    assert!(!is_pooled(glyph(max)));
    assert_eq!((glyph(max), attr(max), width(max)), (0x10FFFF, 0xFF, 2));
    let pooled = cell(POOLED | 0x7FFF_FFFF, REVERSE, 0);
    assert!(is_pooled(glyph(pooled)));
    assert_eq!(glyph(pooled) & !POOLED, 0x7FFF_FFFF);
    assert_eq!((attr(pooled), width(pooled)), (REVERSE, 0));
}

/// At `commit(&mut g);`: Commit so `front` holds 5 live entries, then overwrite row 1 with 12
/// transient clusters on row 3.
///
/// At `fill_rect(&mut g, rect(0, 1, 24, 1), ' ', st);`: Clear rows 1 and 3 and commit row 1 so only
/// row 2 ("e\u{0301}", "👨‍👩‍👧") + row 3's last ("p\u{0301}") stay live (3 live of 21).
#[test]
fn grapheme_pool_interns_multi_scalar_only_and_compacts() {
    let mut g = Grid::new(24, 4);
    let st = default_style();
    put_str(&mut g, 0, 0, "Aé東😀", st);
    assert_eq!(g.pool.len(), 0);
    assert_eq!(cell_width(&g, 0, 0), 1);
    assert_eq!(cell_width(&g, 1, 0), 1);
    assert_eq!(cell_width(&g, 2, 0), 2);
    assert_eq!(cell_width(&g, 3, 0), 0);
    assert_eq!(cell_width(&g, 4, 0), 2);
    assert_eq!(cell_width(&g, 5, 0), 0);

    put_str(
        &mut g,
        0,
        1,
        "e\u{0301}☀\u{fe0f}👍🏽👨\u{200d}👩\u{200d}👧🇯🇵",
        st,
    );
    put_str(&mut g, 0, 2, "e\u{0301}👨\u{200d}👩\u{200d}👧", st);
    assert_eq!(g.pool.len(), 5);
    assert!(is_pooled(glyph(cell_at(&g, 0, 1).0)));
    assert_eq!(cell_width(&g, 0, 1), 1);
    assert_eq!(cell_width(&g, 1, 1), 2);
    assert_eq!(cell_width(&g, 3, 1), 2);
    assert_eq!(cell_width(&g, 5, 1), 2);
    assert_eq!(cell_width(&g, 7, 1), 2);
    assert!(cell_at(&g, 0, 1).eq(&cell_at(&g, 0, 2)));
    assert!(cell_at(&g, 5, 1).eq(&cell_at(&g, 1, 2)));
    assert_eq!(cell_text(&g, 0, 1), "e\u{0301}");
    assert_eq!(cell_text(&g, 5, 1), "👨\u{200d}👩\u{200d}👧");
    assert_eq!(cell_text(&g, 6, 1), "");
    assert_eq!(cell_text(&g, 7, 1), "🇯🇵");

    let mut out = vec![];
    for c in 0..9 {
        g.write_glyph(cell_at(&g, c, 1).0, &mut out);
    }
    assert_eq!(
        out,
        "e\u{301}☀\u{fe0f}👍🏽👨\u{200d}👩\u{200d}👧🇯🇵".as_bytes()
    );

    commit(&mut g);
    maybe_compact_pool(&mut g);
    assert_eq!(g.pool.len(), 5);

    for k in 0..16 {
        let cluster = format!("{}\u{301}", ch(97 + k));
        put_str(&mut g, 0, 3, &cluster, st);
    }
    fill_rect(&mut g, rect(0, 1, 24, 1), ' ', st);
    commit(&mut g);
    let before_compact = g.pool.len();
    maybe_compact_pool(&mut g);
    let after_compact = g.pool.len();
    let re_intern = g.pool.intern("👨\u{200d}👩\u{200d}👧");
    assert_eq!(before_compact, 20);
    assert_eq!(after_compact, 3);
    assert_eq!(g.pool.len(), 3);
    assert_eq!(glyph(cell_at(&g, 1, 2).0), re_intern);
    assert!(cell_at(&g, 1, 2).eq(&front_cell(&g, 1, 2)));
    assert_eq!(cell_text(&g, 0, 2), "e\u{0301}");
    assert_eq!(cell_text(&g, 1, 2), "👨\u{200d}👩\u{200d}👧");
    assert_eq!(cell_text(&g, 0, 3), "p\u{0301}");
    assert!(verify_invariants(&g));
}

/// At `let mut _w2 = put_str(&mut g, 2, 64, "row64", st);`: Writing the identical content again
/// leaves `next == front` and marks zero rows damaged.
///
/// At `let mut _w3 = put_str(&mut g, 0, 1, "abcd東", st);`: Put a wide glyph spanning cols 4..6 on
/// row 1, then shrink cols to 5 so col 4 splits at right edge.
#[test]
fn double_buffer_retained_next_row_damage_and_resize() {
    let mut g = Grid::new(20, 130);
    let st = style_fg(rgb(10, 200, 120));
    assert!(!has_damage(&g));
    assert_eq!(damaged_row_count(&g), 0);
    assert_eq!(g.damage.len(), 3);
    assert!(verify_invariants(&g));

    put_str(&mut g, 2, 64, "row64", st);
    put_str(&mut g, 0, 129, "tail", st);
    assert!(has_damage(&g));
    assert_eq!(damaged_row_count(&g), 2);
    assert!(g.is_damaged(64));
    assert!(g.is_damaged(129));
    assert!(!g.is_damaged(63));
    assert!(g.row_differs(64));
    assert!(g.row_differs(129));
    assert!(!g.row_differs(0));
    assert!(verify_invariants(&g));

    commit(&mut g);
    put_str(&mut g, 2, 64, "row64", st);
    assert!(!has_damage(&g));
    assert_eq!(damaged_row_count(&g), 0);
    assert!(!g.row_differs(64));
    assert!(cell_at(&g, 2, 64).eq(&front_cell(&g, 2, 64)));
    assert!(verify_invariants(&g));

    g.invalidate();
    assert_eq!(damaged_row_count(&g), 130);
    assert!(g.row_differs(0));
    assert_eq!(cell_text(&g, 2, 64), "r");
    assert!(verify_invariants(&g));
    commit(&mut g);

    put_str(&mut g, 0, 1, "abcd東", st);
    g.resize(5, 4);
    assert_eq!(g.cols, 5);
    assert_eq!(g.rows, 4);
    assert_eq!(damaged_row_count(&g), 4);
    assert_eq!(g.row_text(1), "abcd ");
    assert!(verify_invariants(&g));

    g.resize(0, 0);
    assert_eq!(g.cols, 0);
    assert_eq!(g.rows, 0);
    assert!(!has_damage(&g));
    assert!(verify_invariants(&g));
}

/// At `let mut _p1 = put_str(&mut g, 2, 0, "東", st);`: 1. Overwrite left half of wide glyph with
/// narrow char.
///
/// At `let mut _p3 = put_str(&mut g, 2, 0, "東", st);`: 2. Overwrite right half of wide glyph with
/// narrow char.
///
/// At `let mut _p5 = put_str(&mut g, 2, 0, "漢字", st);`: 3. Wide glyph overwriting middle of two
/// adjacent wide glyphs ("漢字" at 2..6, "界" at 3..5).
///
/// At `let mut _p7 = put_str(&mut g, 7, 0, "東", st);`: 4. Wide glyph at `cols - 1` blanks `cols -
/// 1` instead of dangling `width == 2`.
///
/// At `let mut _p8 = put_str(&mut g, 1, 1, "東京タワー", st);`: 5. `fill_rect` cutting across wide
/// glyphs on both left and right edges.
///
/// At `g.clear();`: 6. `put_str_clipped` with `max_cols = 1` before a wide glyph and
/// `put_str_signed` at `x = -1`.
#[test]
fn wide_glyph_partner_blanking_all_cases() {
    let mut g = Grid::new(8, 2);
    let st = style_fg(palette(3));

    put_str(&mut g, 2, 0, "東", st);
    put_char(&mut g, 2, 0, ch(65), st);
    assert_eq!(cell_text(&g, 2, 0), "A");
    assert_eq!(cell_text(&g, 3, 0), " ");
    assert_eq!(cell_width(&g, 3, 0), 1);
    assert!(verify_invariants(&g));

    put_str(&mut g, 2, 0, "東", st);
    put_char(&mut g, 3, 0, ch(66), st);
    assert_eq!(cell_text(&g, 2, 0), " ");
    assert_eq!(cell_width(&g, 2, 0), 1);
    assert_eq!(cell_text(&g, 3, 0), "B");
    assert!(verify_invariants(&g));

    put_str(&mut g, 2, 0, "漢字", st);
    put_str(&mut g, 3, 0, "界", st);
    assert_eq!(cell_text(&g, 2, 0), " ");
    assert_eq!(cell_width(&g, 2, 0), 1);
    assert_eq!(cell_text(&g, 3, 0), "界");
    assert_eq!(cell_width(&g, 3, 0), 2);
    assert_eq!(cell_width(&g, 4, 0), 0);
    assert_eq!(cell_text(&g, 5, 0), " ");
    assert_eq!(cell_width(&g, 5, 0), 1);
    assert!(verify_invariants(&g));

    put_str(&mut g, 7, 0, "東", st);
    assert_eq!(cell_text(&g, 7, 0), " ");
    assert_eq!(cell_width(&g, 7, 0), 1);
    assert!(verify_invariants(&g));

    put_str(&mut g, 1, 1, "東京タワー", st);
    fill_rect(&mut g, rect(2, 1, 4, 1), ch(46), st);
    assert_eq!(g.row_text(1), "  ....  ");
    assert!(verify_invariants(&g));

    g.clear();
    let end_c = g.put_str(0, 0, 3, "AB東", st);
    let end_z = g.put_str(0, 1, 1, "東", st);
    assert_eq!(end_c, 2);
    assert_eq!(g.row_text(0), "AB      ");
    assert_eq!(end_z, 0);
    // Blood also draws from column -1 here.
    assert!(verify_invariants(&g));
}

/// A 40-cell name in 12 cells, cut at each side: every cut ends in one `…` and fills at most the
/// room; a fitting name is untouched; a wide glyph that would straddle the `…` goes whole; a cut
/// never leaves a space before or after the `…`.
#[test]
fn put_str_fit_cuts_the_right_side_and_the_middle_with_an_ellipsis() {
    // Blood can also cut on the left.
    let mut g = Grid::new(12, 4);
    let st = style_fg(palette(3));
    let name = "TaskSync_for_LocalLog.pull_everything_x";
    assert_eq!(text::width(name), 39);
    assert_eq!(g.put_fit(0, 0, 12, name, st), 12);
    put_str(&mut g, 0, 2, &text::fit(name, 12, Cut::Middle), st);
    assert_eq!(g.put_fit(0, 3, 5, "ab東京", st), 5);
    assert_eq!(g.row_text(0), "TaskSync_fo…");
    assert_eq!(g.row_text(2), "TaskSy…ing_x");
    assert_eq!(g.row_text(3), "ab東…       ");
    assert!(verify_invariants(&g));
    assert_eq!(text::fit("one two three", 9, Cut::Right), "one two…");
    assert_eq!(text::fit("short", 5, Cut::Middle), "short");
    assert_eq!(text::fit("toolong", 1, Cut::Middle), "…");
    assert_eq!(text::fit("toolong", 0, Cut::Right), "");
}

#[test]
fn box_drawing_rounded() {
    let mut g = Grid::new(12, 5);
    draw_box(&mut g, rect(6, 0, 3, 3), default_style());
    for (y, row) in ["╭─╮", "│ │", "╰─╯"].iter().enumerate() {
        assert_eq!(g.row_text(y), format!("      {row}   "));
    }
    assert!(verify_invariants(&g));
}

#[test]
fn steady_frame_zero_heap_allocations() {
    let mut g = Grid::new(120, 40);
    g.pool.intern("👨\u{200d}👩\u{200d}👧");
    commit(&mut g);
    let mut out = Vec::with_capacity(8192);
    no_allocs(|| steady_frames(&mut g, &mut out, 16));
}

/// Changes each lane alone at the start, the middle and the end of a row.
fn compare_edges(g: &mut Grid) {
    commit(g);
    for col in [0, g.cols / 2, g.cols - 1] {
        put_char(g, col, 1, 'X', default_style());
        assert!(g.row_differs(1) && !g.row_differs(0));
        commit_row(g, 1);
        assert!(!g.row_differs(1));
        put_char(g, col, 1, 'X', style_fg(rgb(1, 2, 3)));
        assert!(g.row_differs(1));
        commit_row(g, 1);
        assert!(!g.row_differs(1));
        put_char(g, col, 1, ' ', default_style());
        commit_row(g, 1);
    }
    assert!(!has_damage(g));
}

#[test]
fn row_compare_scalar_vector_and_tail_lanes() {
    for width in [1, 7, 8, 9, 300] {
        compare_edges(&mut Grid::new(width, 2));
    }
}

#[test]
fn random_wide_narrow_ops_preserve_invariants() {
    let mut r = Random(2);
    let st = style_fg_bg(palette(45), palette(0));
    for _ in 0..500 {
        let mut g = Grid::new(12, 4);
        for _ in 0..24 {
            let b = r.below(256);
            let (col, row) = (b % 13, (b >> 4) % 5);
            match (b >> 2) & 7 {
                0 => put_char(&mut g, col, row, ch(65 + b % 26), st),
                1 => _ = put_str(&mut g, col, row, "東京", st),
                2 => _ = put_str(&mut g, col, row, "👨‍👩‍👧e\u{301}", st),
                3 => fill_rect(&mut g, rect(col % 10, row % 4, b % 5 + 1, 1), '+', st),
                4 => draw_box(&mut g, rect(col % 9, 0, b % 5 + 1, 3), st),
                // Blood pushes and pops a clip here.
                5 | 6 => {}
                _ => commit(&mut g),
            }
            assert!(verify_invariants(&g));
        }
    }
}

const TEXTS: [&str; 6] = [
    "abc de",
    "a東b",
    "hello, wide world",
    "x👨‍👩‍👧e\u{301}y z",
    "東京",
    "  ~",
];

/// Draws `s` one cluster at a time, each where the one before ended.
fn put_clusters(g: &mut Grid, col: usize, row: usize, s: &str, st: Style) {
    let (mut rest, mut x) = (s, col);
    while !rest.is_empty() {
        let (n, w) = text::cluster(rest);
        put_str(g, x, row, &rest[..n], st);
        x += w;
        rest = &rest[n..];
    }
}

/// `put_str` writes runs of ASCII straight into the row; whatever is under them (wide glyphs,
/// their halves, a clip edge), the cells and the damage come out as cluster-by-cluster drawing
/// leaves them.
#[test]
fn a_string_is_drawn_as_its_clusters_would_be_one_by_one() {
    let mut r = Random(3);
    for _ in 0..500 {
        let (mut a, mut b) = (Grid::new(12, 3), Grid::new(12, 3));
        for i in 0..16 {
            let op = r.below(256);
            let st = if op & 1 == 0 {
                default_style()
            } else {
                style_fg_bg(palette(45), palette(0))
            };
            if i == 9 {
                commit(&mut a);
                commit(&mut b);
            }
            let (x, y, s) = (op % 13, (op >> 4) % 4, TEXTS[(op >> 1) % 6]);
            put_str(&mut a, x, y, s, st);
            put_clusters(&mut b, x, y, s, st);
            assert!(a.next.a == b.next.a && a.next.b == b.next.b && a.damage == b.damage);
            assert!(verify_invariants(&a));
        }
    }
}
