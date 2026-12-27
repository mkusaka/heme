//! `grid_tests.blood`.
use super::screen::*;
use super::support::*;

use crate::grid::{MAX_DIM, blank_hash};
use crate::pool::Pool;

#[test]
fn generation_clear_leaves_neither_half_of_a_stale_wide_cell() {
    let mut g = Grid::new(6, 3);
    put_str(&mut g, 1, 1, "東京", style_fg(rgb(10, 20, 30)));
    commit(&mut g);
    g.clear();
    put_str(&mut g, 2, 1, "x", default_style());
    assert_eq!(cell_text(&g, 1, 1), " ");
    assert_eq!(cell_width(&g, 3, 1), 1);
    assert_eq!(cell_at(&g, 4, 1).1, 0);
    g.clear();
    assert_eq!(cell_text(&g, 2, 1), " ");
    assert!(verify_damage(&g));
}

#[test]
fn adversarial_wide_cjk_emoji_and_combining_marks_at_right_margin_and_overwrites() {
    let mut g = Grid::new(5, 2);
    let st = style_fg(rgb(200, 100, 50));
    // Wide char at right edge (col 4 of 5) blanks cell 4 instead of overflowing to row 1.
    put_str(&mut g, 0, 0, "abcd東", st);
    assert_eq!(cell_text(&g, 3, 0), "d");
    assert_eq!(cell_text(&g, 4, 0), " ");
    assert_eq!(cell_width(&g, 4, 0), 1);
    assert_eq!(cell_text(&g, 0, 1), " ");
    assert!(verify_invariants(&g));
    // Emoji at right margin via put_char blanks cell 4 too.
    put_char(&mut g, 4, 0, ch(0x1f980), st);
    assert_eq!(cell_text(&g, 4, 0), " ");
    assert_eq!(cell_width(&g, 4, 0), 1);
    assert!(verify_invariants(&g));
    // Combining mark cluster at right edge is width 1, pooled, and survives compact_pool.
    put_str(&mut g, 4, 0, "e\u{301}", st);
    assert_eq!(cell_text(&g, 4, 0), "e\u{301}");
    assert_eq!(cell_width(&g, 4, 0), 1);
    g.compact();
    assert_eq!(cell_text(&g, 4, 0), "e\u{301}");
    // Overwrite right half of wide CJK with another wide emoji: blanks left orphan.
    put_str(&mut g, 0, 1, "東京", st);
    put_str(&mut g, 1, 1, "🦀", st);
    assert_eq!(cell_text(&g, 0, 1), " ");
    assert_eq!(cell_text(&g, 1, 1), "🦀");
    assert_eq!(cell_width(&g, 2, 1), 0);
    assert_eq!(cell_text(&g, 3, 1), " ");
    assert!(verify_invariants(&g));
    // Saturating put_str_clipped does not overflow on usize::MAX max_cols.
    let end_col = g.put_str(2, 0, usize::MAX, "hi", st);
    assert_eq!(end_col, 4);
    assert_eq!(cell_text(&g, 2, 0), "h");
    assert_eq!(cell_text(&g, 3, 0), "i");
    assert!(verify_invariants(&g));
}

#[test]
fn adversarial_0x0_and_1x1_grid_creation_drawing_diff_and_wide_char_split_resize() {
    let mut g = Grid::new(4, 2);
    put_str(&mut g, 0, 0, "東京", default_style());
    let mut e = Encoder::new(true);
    let mut out = Vec::<u8>::new();
    diff(&mut g, &mut e, &mut out);
    // Shrink to 1x1: splits wide char at (0,0) -> blanked, cursor clamped to (0,0).
    g.resize(1, 1);
    assert_eq!(g.cols, 1);
    assert_eq!(g.rows, 1);
    assert_eq!(cell_text(&g, 0, 0), " ");
    assert_eq!(cell_width(&g, 0, 0), 1);
    assert!(verify_invariants(&g));
    put_str(&mut g, 0, 0, "🦀", default_style());
    assert_eq!(cell_text(&g, 0, 0), " ");
    assert!(verify_invariants(&g));
    diff(&mut g, &mut e, &mut out);
    // Shrink to 0x0: draw, clear, diff, and resize back without trapping.
    g.resize(0, 0);
    assert_eq!(g.cols, 0);
    assert_eq!(g.rows, 0);
    assert!(verify_invariants(&g));
    put_str(&mut g, 0, 0, "hello東", default_style());
    fill_rect(&mut g, rect(0, 0, 4, 4), ch(b'x'), default_style());
    g.clear();
    diff(&mut g, &mut e, &mut out);
    // Also degenerate 0x3 and 3x0.
    let mut g0 = Grid::new(0, 3);
    assert!(verify_invariants(&g0));
    g0.clear();
    diff(&mut g0, &mut e, &mut out);
    let mut g1 = Grid::new(3, 0);
    assert!(verify_invariants(&g1));
    diff(&mut g1, &mut e, &mut out);
    // Regrow from 0x0.
    g.resize(3, 2);
    put_str(&mut g, 0, 0, "ok", default_style());
    assert_eq!(cell_text(&g, 0, 0), "o");
    assert_eq!(cell_text(&g, 1, 0), "k");
    assert!(verify_invariants(&g));
    // Undercurled space is not counted as a plain blank by scroll matching.
    let mut gs = Grid::new(4, 2);
    put_char(&mut gs, 0, 0, ch(32), style_full(None, None, UNDERCURL));
    commit(&mut gs);
    assert_eq!(gs.matches(0, 0), 1);
}

#[test]
fn off_clip_put_str_saturates_column_addition_at_u64_max() {
    let mut g = Grid::new(8, 4);
    assert_eq!(
        put_str(&mut g, usize::MAX, 99, "abc", default_style()),
        usize::MAX
    );
    assert!(verify_invariants(&g));
}

#[test]
fn put_str_clipped_stops_before_a_wide_cluster_would_overflow() {
    // The other half of Blood's test is about its `put_str` without a limit, which is not here.
    let mut g = Grid::new(8, 4);
    let near_max = usize::MAX - 1;
    assert_eq!(g.put_str(0, 0, 1, "中", default_style()), 0);
    assert_eq!(g.put_str(near_max, 0, 1, "中", default_style()), near_max);
    assert!(verify_invariants(&g));
}

#[test]
fn r4_new_grid_skips_blank_hash_on_zero_rows_clamps_to_max_dim_and_guards_pool_text() {
    let gz = Grid::new(1_000_000_000, 0);
    assert_eq!((gz.cols, gz.rows), (MAX_DIM, 0));
    assert!(verify_invariants(&gz));
    let gmax = Grid::new(usize::MAX, 0);
    assert_eq!((gmax.cols, gmax.rows), (MAX_DIM, 0));
    assert!(verify_invariants(&gmax));

    // Entries that are empty, dropped by a compaction, or out of bounds give no text.
    let ep = Pool::new();
    assert!(ep.text(0).is_empty() && ep.text(99).is_empty());
    let mut gp = Grid::new(2, 1);
    let id = gp.pool.intern("e\u{301}");
    assert_eq!(gp.pool.text(id), "e\u{301}".as_bytes());
    gp.compact();
    assert!(gp.pool.text(id).is_empty());
    let mut bad = Pool::new();
    bad.spans.push((10, 5));
    assert!(bad.text(0).is_empty());

    // The last cell of the largest grid can be drawn.
    let mut gw = Grid::new(65536, 1);
    assert_eq!((gw.cols, gw.rows), (MAX_DIM, 1));
    put_char(&mut gw, 65534, 0, 'Z', default_style());
    assert_eq!(cell_text(&gw, 65534, 0), "Z");
    let mut gr = Grid::new(2, 1);
    gr.resize(65536, 1);
    assert_eq!((gr.cols, gr.rows), (MAX_DIM, 1));
    put_char(&mut gr, 65534, 0, 'Q', default_style());
    assert_eq!(cell_text(&gr, 65534, 0), "Q");
}

#[test]
fn stale_pooled_glyph_emits_a_question_mark() {
    let mut g = Grid::new(4, 1);
    let seed = |g: &mut Grid, x: usize, a: u64| {
        g.next.a[x] = a;
        g.mark(0);
    };
    seed(&mut g, 0, cell(POOLED, 0, 1));
    assert_eq!(cell_text(&g, 0, 0), "?");
    g.pool.intern("e\u{301}");
    seed(&mut g, 1, cell(POOLED | 5, 0, 1));
    assert_eq!(cell_text(&g, 1, 0), "?");
    seed(&mut g, 2, cell(POOLED | 5, 0, 0));
    assert_eq!(cell_text(&g, 2, 0), "");
    put_str(&mut g, 2, 0, "京", default_style());
    assert_eq!(cell_text(&g, 3, 0), "");
}

#[test]
fn pack_cell_clamps_width_above_2_without_wrapping() {
    for (w, want) in [(0, 0), (1, 1), (2, 2), (3, 2), (4, 2), (5, 2), (255, 2)] {
        for (c, bits) in [('A', BOLD), ('B', ITALIC)] {
            let a = cell(c as u32, bits, w);
            assert_eq!((glyph(a), attr(a), width(a)), (c as u32, bits, want));
        }
    }
}

/// Draws a part of `s` and interns it twice.
fn draw_slice(g: &mut Grid, s: &str, at: usize, len: usize, x: usize, y: usize) -> (usize, u32) {
    let part = &s[at..at + len];
    let end = put_str(g, x, y, part, default_style());
    let first = g.pool.intern(part);
    assert_eq!(g.pool.intern(part), first);
    assert!(is_pooled(first));
    assert_eq!(cell_text(g, x, y), part);
    (end, first)
}

#[test]
fn sub_slices_of_local_str_forward_through_a_helper_to_put_str_and_pool_intern() {
    let mut g = Grid::new(8, 6);
    let (comb, zwj, sun) = ("e\u{301}", "👨\u{200d}👩\u{200d}👧", "\u{2600}");
    let (n, z, u) = (comb.len(), zwj.len(), sun.len());

    let (e1, c1) = draw_slice(&mut g, &format!("a{comb}b"), 1, n, 0, 0);
    let (e2, z1) = draw_slice(&mut g, &format!("x{zwj}y"), 1, z, 1, 0);
    let (e3, u1) = draw_slice(&mut g, &format!("z{sun}q"), 1, u, 3, 0);
    assert_eq!((e1, e2, e3), (1, 3, 4));

    let l_comb = format!("0123456789{comb}abcdefghijklmnop");
    let l_zwj = format!("0123456789{zwj}abcdefghij");
    let l_sun = format!("0123456789{sun}abcdefghijklmnop");
    assert_eq!(draw_slice(&mut g, &l_comb, 10, n, 0, 1), (1, c1));
    assert_eq!(draw_slice(&mut g, &l_zwj, 10, z, 1, 1), (3, z1));
    assert_eq!(draw_slice(&mut g, &l_sun, 10, u, 3, 1), (4, u1));

    // Parts of parts.
    let s_outer = format!("xa{comb}bq");
    let l_outer = format!("0123456789a{comb}babcdefghij");
    let inner = |s: &str| s[1..s.len() - 1].to_owned();
    assert_eq!(draw_slice(&mut g, &inner(&s_outer), 1, n, 1, 4), (2, c1));
    assert_eq!(draw_slice(&mut g, &l_comb[1..], 9, n, 2, 4), (3, c1));
    assert_eq!(draw_slice(&mut g, &inner(&l_outer), 10, n, 3, 4), (4, c1));
    assert_eq!(no_allocs(|| g.pool.intern(&s_outer[2..2 + n])), c1);
    assert_eq!(no_allocs(|| g.pool.intern(&l_outer[11..11 + n])), c1);
    let fam = "👨\u{200d}👩\u{200d}👧\u{200d}👦";
    let l_fam = format!("0123456789{fam}abcdefghijklmnop");
    let fam_id = g.pool.intern(fam);
    assert!(is_pooled(fam_id));
    assert_eq!(
        no_allocs(|| g.pool.intern(&l_fam[10..10 + fam.len()])),
        fam_id
    );

    let s_pad = format!("ab{comb}{sun}cd");
    assert_eq!(put_str(&mut g, 4, 5, &inner(&s_pad), default_style()), 8);
    assert_eq!(cell_text(&g, 5, 5), comb);
    assert_eq!(cell_text(&g, 6, 5), sun);

    // Clusters that are new.
    let (new_o, new_u) = ("o\u{308}", "u\u{308}");
    let s_new = format!("xa{new_o}yq");
    let l_new = format!("0123456789{new_u}abcdefghijklmnop");
    let before = g.pool.len();
    let miss = g.pool.intern(&s_new[2..2 + new_o.len()]);
    assert!(is_pooled(miss));
    assert_eq!(g.pool.len(), before + 1);
    assert_eq!(g.pool.intern(&s_new[2..2 + new_o.len()]), miss);
    assert_eq!(g.pool.len(), before + 1);
    assert_eq!(
        draw_slice(&mut g, &inner(&s_new), 1, new_o.len(), 0, 5),
        (1, miss)
    );
    assert_eq!(
        draw_slice(&mut g, &inner(&l_new), 9, new_u.len(), 2, 5).0,
        3
    );
    assert!(verify_invariants(&g));
}

#[test]
fn pool_intern_spreads_bmp_pua_scalars_across_low_byte_hash_buckets() {
    let mut p = Pool::new();
    for i in 0..16 {
        assert!(is_pooled(p.intern(&ch(0xE000 + i).to_string())));
    }
    assert_eq!(p.hashes.len(), 16);
    let mut low: Vec<u64> = p.hashes.iter().map(|h| h & 0xFF).collect();
    low.sort();
    low.dedup();
    assert!(low.len() >= 4);
}

#[test]
fn output_row_hash_depends_on_glyph_and_style_but_not_paint_history() {
    let mut g = Grid::new(4, 2);
    let blank = g.row_hash(0);
    put_str(&mut g, 1, 0, "x", default_style());
    let plain = g.row_hash(0);
    put_str(&mut g, 1, 0, "x", style_fg(rgb(1, 2, 3)));
    assert!(g.row_hash(0) != plain);
    assert!(plain != blank);
    assert_eq!(g.row_hash(1), blank);
    g.clear();
    put_str(&mut g, 1, 0, "x", default_style());
    assert_eq!(g.row_hash(0), plain);
}

/// Swapping two cells changes the row hash wherever they sit (each of the four hash chains and
/// the tail past the last whole four).
#[test]
fn a_blank_row_hashes_to_the_blank_hash_at_every_width_and_cells_are_hashed_in_place() {
    for cols in 1..10 {
        let g = Grid::new(cols, 1);
        assert_eq!(g.row_hash(0), blank_hash(cols));
        assert!(blank_hash(cols) != blank_hash(cols + 1));
    }
    for i in 0..8 {
        let mut g = Grid::new(9, 2);
        put_str(&mut g, i, 0, "ab", default_style());
        put_str(&mut g, i, 1, "ba", default_style());
        assert!(g.row_hash(0) != g.row_hash(1));
        assert!(g.row_hash(0) != blank_hash(9));
    }
}
