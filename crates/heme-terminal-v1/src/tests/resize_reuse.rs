//! `resize_reuse_tests.blood`.
use super::screen::*;
use super::support::*;
use crate::grid::{Lanes, MAX_DIM};

/// Every front cell is invalid, every hash is unknown, and every row is damaged.
fn is_front_invalidated(g: &Grid) -> bool {
    g.front.a.iter().all(|a| *a == INVALID)
        && g.front.b.iter().all(|b| *b == 0)
        && g.hashes.len() == g.rows
        && g.hashes.iter().all(|h| *h == 0)
        && damaged_row_count(g) == g.rows
        && verify_invariants(g)
}

/// Cells that both lanes of the front have room for.
fn cell_cap(g: &Grid) -> usize {
    assert_eq!(g.front.a.capacity(), g.front.b.capacity());
    assert_eq!(g.next.a.capacity(), g.next.b.capacity());
    g.front.a.capacity().max(g.next.a.capacity())
}

/// A style that differs from place to place.
fn pattern_style(col: usize, row: usize, seed: usize) -> Style {
    let fg = rgb(
        (col * 17 + seed * 31) % 251,
        (row * 29 + 13) % 251,
        (col + row * 7 + seed) % 251,
    );
    let bg = rgb(
        (row * 19 + seed * 11) % 241,
        (col * 23 + 5) % 241,
        (row + seed * 3) % 241,
    );
    let attr = if (col + row + seed) & 1 == 0 {
        BOLD
    } else {
        UNDERLINE
    };
    style_full(fg, bg, attr)
}

fn pattern_char(col: usize, row: usize, seed: usize) -> char {
    ch(33 + (col * 13 + row * 41 + seed * 7) % 90)
}

/// Shows the pattern of `seed` and draws that of `seed + 1`.
fn paint_pair(g: &mut Grid, seed: usize) {
    for seed in [seed, seed + 1] {
        if has_damage(g) {
            commit(g);
        }
        for r in 0..g.rows {
            for c in 0..g.cols {
                put_char(g, c, r, pattern_char(c, r, seed), pattern_style(c, r, seed));
            }
        }
    }
}

/// The pattern of `seed` is in the part that was there before, and the rest is blank.
fn matches_crop(g: &Grid, cols: usize, rows: usize, seed: usize) -> bool {
    let cell_ok = |c: usize, r: usize| {
        let want = if c < cols && r < rows {
            let st = pattern_style(c, r, seed);
            let a = cell(pattern_char(c, r, seed) as u32, st.attr, 1);
            (a, colors(st.fg, st.bg))
        } else {
            (BLANK, 0)
        };
        cell_at(g, c, r) == want
    };
    (0..g.rows).all(|r| (0..g.cols).all(|c| cell_ok(c, r))) && is_front_invalidated(g)
}

#[test]
fn reuses_and_releases_cell_buffers_across_0x0_and_degenerate_dimensions() {
    let mut g = Grid::new(0, 0);
    assert_eq!(cell_cap(&g), 0);
    assert!(is_front_invalidated(&g));
    // Repeated 0x0 stays empty with zero cell capacity.
    g.resize(0, 0);
    assert_eq!(cell_cap(&g), 0);
    assert!(is_front_invalidated(&g));

    // Grow from 0x0, taint cells, then collapse through 0x5 and 7x0 back to 0x0.
    g.resize(5, 3);
    assert_eq!(g.cols, 5);
    assert_eq!(g.rows, 3);
    assert_eq!(cell_cap(&g), 15);
    assert!(is_front_invalidated(&g));
    assert!(g.next.a.iter().all(|a| *a == BLANK) && g.next.b.iter().all(|b| *b == 0));
    paint_pair(&mut g, 3);

    g.resize(0, 5);
    assert_eq!(g.cols, 0);
    assert_eq!(g.rows, 5);
    assert_eq!(cell_cap(&g), 0);
    assert!(is_front_invalidated(&g));

    g.resize(7, 2);
    assert_eq!(g.cols, 7);
    assert_eq!(g.rows, 2);
    assert_eq!(cell_cap(&g), 14);
    assert!(matches_crop(&g, 0, 5, 0));
    paint_pair(&mut g, 5);

    g.resize(7, 0);
    assert_eq!(g.cols, 7);
    assert_eq!(g.rows, 0);
    assert_eq!(cell_cap(&g), 0);
    assert!(is_front_invalidated(&g));

    g.resize(0, 0);
    assert_eq!(g.cols, 0);
    assert_eq!(g.rows, 0);
    assert_eq!(cell_cap(&g), 0);
    assert!(is_front_invalidated(&g));

    g.resize(4, 2);
    assert_eq!(g.cols, 4);
    assert_eq!(g.rows, 2);
    assert_eq!(cell_cap(&g), 8);
    assert!(matches_crop(&g, 0, 0, 0));
}

#[test]
fn same_size_resize_still_invalidates_front_damages_all_rows_resets_clip_clamps_cursor_and_compacts_pool()
 {
    let mut g = Grid::new(8, 4);
    let st = style_fg_bg(rgb(120, 200, 80), palette(42));
    put_str(&mut g, 0, 0, "keep", st);
    put_str(&mut g, 0, 1, "e\u{0301}", st);
    commit(&mut g);
    // Put a dead pooled cluster in front/pool (overwritten by plain text in next) and an extra unreferenced entry.
    put_str(&mut g, 0, 2, "a\u{0301}", st);
    commit(&mut g);
    put_char(&mut g, 0, 2, ch(88), st);
    g.pool.intern("o\u{0308}");
    assert_eq!(g.pool.len(), 3);
    commit(&mut g);
    assert!(!has_damage(&g));

    // Inject a dangling width-2 cell at column `nc - 1` directly to verify same-size repair still runs.
    g.next.a[3 * 8 + 7] = cell(0x6771, 0, 2);

    g.resize(8, 4);
    assert_eq!(g.cols, 8);
    assert_eq!(g.rows, 4);
    assert_eq!(cell_cap(&g), 32);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 0, 0), "k");
    assert_eq!(cell_text(&g, 3, 0), "p");
    assert_eq!(g.style_at(0, 0), st);
    assert_eq!(cell_text(&g, 0, 1), "e\u{0301}");
    assert_eq!(cell_text(&g, 0, 2), "X");
    assert_eq!(cell_text(&g, 7, 3), " ");
    assert_eq!(cell_width(&g, 7, 3), 1);
    assert_eq!(g.pool.len(), 1);
}

#[test]
fn row_only_width_only_and_simultaneous_grow_or_shrink_preserve_exact_cells_and_blank_exposed_slots()
 {
    let mut g = Grid::new(6, 4);
    // Row-only grow (6x4 -> 6x7) and row-only shrink (6x7 -> 6x2).
    paint_pair(&mut g, 1);
    g.resize(6, 7);
    assert!(matches_crop(&g, 6, 4, 2));
    paint_pair(&mut g, 3);
    g.resize(6, 2);
    assert!(matches_crop(&g, 6, 7, 4));

    // Width-only grow (6x2 -> 11x2) and width-only shrink (11x2 -> 4x2).
    paint_pair(&mut g, 5);
    g.resize(11, 2);
    assert!(matches_crop(&g, 6, 2, 6));
    paint_pair(&mut g, 7);
    g.resize(4, 2);
    assert!(matches_crop(&g, 11, 2, 8));

    // Wider + shorter (4x6 -> 9x3).
    g.resize(4, 6);
    paint_pair(&mut g, 9);
    g.resize(9, 3);
    assert!(matches_crop(&g, 4, 6, 10));

    // Narrower + taller (9x3 -> 5x8).
    paint_pair(&mut g, 11);
    g.resize(5, 8);
    assert!(matches_crop(&g, 9, 3, 12));

    // Wider + taller (5x8 -> 12x10).
    paint_pair(&mut g, 13);
    g.resize(12, 10);
    assert!(matches_crop(&g, 5, 8, 14));

    // Narrower + shorter (12x10 -> 7x5).
    paint_pair(&mut g, 15);
    g.resize(7, 5);
    assert!(matches_crop(&g, 12, 10, 16));
}

#[test]
fn narrow_widths_1_2_3_and_grid_max_dim_clamping_resize_cleanly_without_overflow() {
    let mut g = Grid::new(5, 3);
    put_str(&mut g, 0, 0, "ABCDE", default_style());
    put_str(&mut g, 0, 1, "12345", default_style());
    put_str(&mut g, 0, 2, "vwxyz", default_style());
    commit(&mut g);

    g.resize(3, 2);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 2, 0), "C");
    assert_eq!(cell_text(&g, 2, 1), "3");
    g.resize(2, 4);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 1, 0), "B");
    assert_eq!(cell_text(&g, 1, 1), "2");
    assert_eq!(cell_at(&g, 0, 2).0, BLANK);
    assert_eq!(cell_at(&g, 1, 3).0, BLANK);
    g.resize(1, 3);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 0, 0), "A");
    assert_eq!(cell_text(&g, 0, 1), "1");
    assert_eq!(cell_at(&g, 0, 2).0, BLANK);
    g.resize(1, 1);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 0, 0), "A");
    g.resize(2, 1);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 0, 0), "A");
    assert_eq!(cell_at(&g, 1, 0).0, BLANK);
    g.resize(3, 1);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 0, 0), "A");
    assert_eq!(cell_at(&g, 1, 0).0, BLANK);
    assert_eq!(cell_at(&g, 2, 0).0, BLANK);

    // Clamping at MAX_DIM (65535) with one-axis zero or 1 to stay tiny in memory.
    let mut gc = Grid::new(2, 2);
    gc.resize(0, 70000);
    assert_eq!(gc.cols, 0);
    assert_eq!(gc.rows, MAX_DIM);
    assert_eq!(cell_cap(&gc), 0);
    assert_eq!(damaged_row_count(&gc), MAX_DIM);
    assert!(verify_invariants(&gc));
    gc.resize(70000, 0);
    assert_eq!(gc.cols, MAX_DIM);
    assert_eq!(gc.rows, 0);
    assert_eq!(cell_cap(&gc), 0);
    assert!(verify_invariants(&gc));
    gc.resize(1, 70000);
    assert_eq!(gc.cols, 1);
    assert_eq!(gc.rows, MAX_DIM);
    assert_eq!(cell_cap(&gc), MAX_DIM);
    assert_eq!(gc.next.a.len(), MAX_DIM);
    assert_eq!(gc.front.a[MAX_DIM - 1], INVALID);
    assert!(verify_invariants(&gc));
    put_char(&mut gc, 0, MAX_DIM - 1, ch(89), default_style());
    assert_eq!(cell_text(&gc, 0, MAX_DIM - 1), "Y");
    gc.resize(70000, 1);
    assert_eq!(gc.cols, MAX_DIM);
    assert_eq!(gc.rows, 1);
    assert_eq!(cell_cap(&gc), MAX_DIM);
    assert_eq!(gc.front.a[MAX_DIM - 1], INVALID);
    assert!(verify_invariants(&gc));
    put_char(&mut gc, MAX_DIM - 1, 0, ch(90), default_style());
    assert_eq!(cell_text(&gc, MAX_DIM - 1, 0), "Z");
    // Shrinking back releases the 65535-cell backing.
    gc.resize(4, 2);
    assert_eq!(gc.cols, 4);
    assert_eq!(gc.rows, 2);
    assert_eq!(cell_cap(&gc), 8);
    assert!(is_front_invalidated(&gc));
}

#[test]
fn split_wide_glyphs_width_3_clusters_and_pooled_wide_graphemes_repair_and_compact_cleanly() {
    let mut g = Grid::new(6, 4);
    let st = style_fg(rgb(250, 180, 40));
    // Row 0: "a東bc" -> cols 0=b'a', 1..2=b'東', 3=b'b', 4=b'c'.
    put_str(&mut g, 0, 0, "a東bc", st);
    // Row 1: pooled width-2 at cols 0..1 ("👍🏽") and another pooled width-2 at cols 3..4 ("👨‍👩‍👧").
    put_str(&mut g, 0, 1, "👍🏽", st);
    put_char(&mut g, 2, 1, ch(45), st);
    put_str(&mut g, 3, 1, "👨‍👩‍👧", st);
    // Row 2: width-3 Devanagari cluster at cols 0..2, plus b'X' at col 3.
    let w3 = put_str(
        &mut g,
        0,
        2,
        "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}X",
        st,
    );
    assert_eq!(w3, 4);
    // Row 3: pooled width-2 at cols 2..3 ("👍🏽").
    put_str(&mut g, 2, 3, "👍🏽", st);
    commit(&mut g);

    // Cut to width 4: splits "👨‍👩‍👧" on row 1 (col 3 leader, col 4 continuation), keeps "a東b" and "👍🏽".
    g.resize(4, 4);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 0, 0), "a");
    assert_eq!(cell_text(&g, 1, 0), "東");
    assert_eq!(cell_width(&g, 2, 0), 0);
    assert_eq!(cell_text(&g, 3, 0), "b");
    assert_eq!(cell_text(&g, 0, 1), "👍🏽");
    assert_eq!(cell_text(&g, 2, 1), "-");
    assert_eq!(cell_text(&g, 3, 1), " ");
    assert_eq!(cell_width(&g, 3, 1), 1);
    assert_eq!(cell_text(&g, 2, 3), "👍🏽");
    assert_eq!(cell_width(&g, 3, 3), 0);

    // Cut to width 2: splits b'東' on row 0 (col 1 leader, col 2 continuation), blanks width-3 cluster
    // on row 2 (cols 0 and 1), keeps "👍🏽" on row 1 (cols 0..1), drops "👍🏽" on row 3.
    g.resize(2, 4);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 0, 0), "a");
    assert_eq!(cell_text(&g, 1, 0), " ");
    assert_eq!(cell_width(&g, 1, 0), 1);
    assert_eq!(cell_at(&g, 1, 0).0, BLANK);
    assert_eq!(cell_at(&g, 1, 0).1, 0);
    assert_eq!(cell_text(&g, 0, 1), "👍🏽");
    assert_eq!(cell_width(&g, 0, 1), 2);
    assert_eq!(cell_width(&g, 1, 1), 0);
    assert_eq!(cell_text(&g, 0, 2), " ");
    assert_eq!(cell_text(&g, 1, 2), " ");
    assert_eq!(cell_width(&g, 0, 2), 1);
    assert_eq!(cell_width(&g, 1, 2), 1);
    // Only "👍🏽" remains live in the pool after compaction.
    assert_eq!(g.pool.len(), 1);

    // Cut to width 1: splits the surviving "👍🏽" and compacts the pool to empty.
    g.resize(1, 4);
    assert!(is_front_invalidated(&g));
    assert_eq!(cell_text(&g, 0, 0), "a");
    assert_eq!(cell_at(&g, 0, 1).0, BLANK);
    assert_eq!(cell_at(&g, 0, 1).1, 0);
    assert_eq!(g.pool.len(), 0);
}

#[test]
fn next_two_diff_frames_after_grow_shrink_and_reuse_replay_accurately_into_tdtvt() {
    let mut g = Grid::new(12, 4);
    let st = style_full(rgb(100, 220, 160), palette(236), BOLD);
    put_str(&mut g, 0, 0, "hello 東京", st);
    put_str(&mut g, 1, 2, "👍🏽 ok!", default_style());
    let mut e = Encoder::new(true);
    let mut out = vec![];
    diff(&mut g, &mut e, &mut out);

    // Grow: 12x4 -> 16x6, then diff frame 1 (full repaint) and frame 2 (incremental edit).
    g.resize(16, 6);
    e.forget();
    let mut vt1 = Vt::new(16, 6);
    out.clear();
    let f1 = diff(&mut g, &mut e, &mut out);
    assert!(f1 > 0);
    assert!(vt1.apply(&g, &out));
    assert!(vt1.matches(&g));
    assert!(!has_damage(&g));
    assert!(g.front.a == g.next.a && g.front.b == g.next.b);
    // Frame 2: edit in newly exposed area + retained area.
    put_str(&mut g, 12, 5, "tail", st);
    put_char(&mut g, 0, 0, ch(72), st);
    out.clear();
    let f2 = diff(&mut g, &mut e, &mut out);
    assert!(f2 > 0);
    assert!(vt1.apply(&g, &out));
    assert!(vt1.matches(&g));
    assert!(!has_damage(&g));
    assert!(g.front.a == g.next.a && g.front.b == g.next.b);
    // Idle frame emits zero bytes.
    out.clear();
    assert_eq!(diff(&mut g, &mut e, &mut out), 0);

    // Shrink within retained cap (16x6 -> 7x3, splitting b'東' at col 6..7), then check next two frames.
    g.resize(7, 3);
    assert_eq!(cell_cap(&g), 96);
    assert!(is_front_invalidated(&g));
    e.forget();
    let mut vt2 = Vt::new(7, 3);
    out.clear();
    let f3 = diff(&mut g, &mut e, &mut out);
    assert!(f3 > 0);
    assert!(vt2.apply(&g, &out));
    assert!(vt2.matches(&g));
    assert!(!has_damage(&g));
    assert!(g.front.a == g.next.a && g.front.b == g.next.b);
    // Second frame with no edits emits 0 bytes.
    out.clear();
    assert_eq!(diff(&mut g, &mut e, &mut out), 0);
    // Third frame updates cursor and a cell.
    put_char(&mut g, 6, 0, ch(33), default_style());
    out.clear();
    let f4 = diff(&mut g, &mut e, &mut out);
    assert!(f4 > 0);
    assert!(vt2.apply(&g, &out));
    assert!(vt2.matches(&g));
    assert!(!has_damage(&g));

    // Regrow back within retained cap (7x3 -> 14x5), then verify next two diff frames.
    g.resize(14, 5);
    assert_eq!(cell_cap(&g), 96);
    assert!(is_front_invalidated(&g));
    e.forget();
    let mut vt3 = Vt::new(14, 5);
    out.clear();
    let f5 = diff(&mut g, &mut e, &mut out);
    assert!(f5 > 0);
    assert!(vt3.apply(&g, &out));
    assert!(vt3.matches(&g));
    assert!(!has_damage(&g));
    put_str(&mut g, 8, 4, "grown", default_style());
    out.clear();
    let f6 = diff(&mut g, &mut e, &mut out);
    assert!(f6 > 0);
    assert!(vt3.apply(&g, &out));
    assert!(vt3.matches(&g));
    assert!(!has_damage(&g));
}

#[test]
fn reuses_cell_buffers_with_zero_cell_allocations_within_capacity_and_shrinks_over_retained_buffers()
 {
    // Shrinking and growing within the capacity does not allocate.
    let mut l = Lanes::new(1000);
    no_allocs(|| {
        for (len, a) in [
            (400, 1),
            (999, 2),
            (999, 3),
            (1, 4),
            (2, 5),
            (3, 6),
            (1000, 7),
        ] {
            l.reuse(len, a);
            assert_eq!((l.a.len(), l.a.capacity()), (len, 1000));
            assert!(l.a.iter().all(|v| *v == a));
        }
    });
    // 8192 cells are always kept. More are kept while a quarter is used.
    let mut l = Lanes::new(8192);
    no_allocs(|| {
        l.reuse(1, 1);
        l.reuse(8192, 2);
    });
    assert_eq!(l.a.capacity(), 8192);
    let mut l = Lanes::new(8193);
    no_allocs(|| l.reuse(2049, 1));
    assert_eq!(l.a.capacity(), 8193);
    l.reuse(2048, 2);
    assert_eq!(l.a.capacity(), 2048);
    assert!(l.a.len() == 2048 && l.a.iter().all(|v| *v == 2));
    l.reuse(0, 0);
    assert_eq!((l.a.len(), l.a.capacity()), (0, 0));

    // A grid that changes its size within 5000 cells allocates only what it has per row.
    let mut g = Grid::new(100, 50);
    assert_eq!(cell_cap(&g), 5000);
    let sizes = [
        (80, 40),
        (60, 30),
        (90, 45),
        (100, 50),
        (50, 100),
        (100, 50),
    ];
    for round in 0..4 {
        for (i, (nc, nr)) in sizes.into_iter().enumerate() {
            let (oc, or) = (g.cols, g.rows);
            let seed = round * 10 + i + 1;
            let st = pattern_style(0, 0, seed);
            put_char(&mut g, 0, 0, ch(65 + seed % 26), st);
            put_char(&mut g, oc - 1, or - 1, ch(97 + seed % 26), default_style());
            let ((), n) = count_allocs(|| g.resize(nc, nr));
            assert!(n <= 8, "{n}");
            assert_eq!(cell_cap(&g), 5000);
            assert_eq!(cell_text(&g, 0, 0), ch(65 + seed % 26).to_string());
            assert_eq!(g.style_at(0, 0), st);
            assert!(nc <= oc || cell_at(&g, nc - 1, 0) == (BLANK, 0));
            assert!(nr <= or || cell_at(&g, 0, nr - 1) == (BLANK, 0));
            assert!(is_front_invalidated(&g));
        }
    }

    // A quarter of a huge grid keeps its memory, and less gives it back.
    let mut big = Grid::new(200, 100);
    assert_eq!(cell_cap(&big), 20000);
    put_str(&mut big, 3, 2, "retained", default_style());
    let ((), n) = count_allocs(|| big.resize(100, 50));
    assert!(n <= 8, "{n}");
    assert_eq!(cell_cap(&big), 20000);
    assert_eq!(cell_text(&big, 3, 2), "r");
    big.resize(20, 10);
    assert_eq!(cell_cap(&big), 200);
    assert_eq!(
        (cell_text(&big, 3, 2), cell_text(&big, 10, 2)),
        ("r".into(), "d".into())
    );
    assert!(is_front_invalidated(&big));
    big.resize(0, 0);
    assert_eq!(cell_cap(&big), 0);
    assert!(is_front_invalidated(&big));
}
