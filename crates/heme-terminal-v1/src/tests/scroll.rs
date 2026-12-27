//! `scroll_tests.blood`.
use super::encode::{TET_CODE, tet_ink, tet_number, tet_tint};
use super::screen::*;
use super::support::Random;
use crate::scroll::{Odds, SGR_COST, keep_hashes, odds};

/// A counter row over a list of unique rows starting at item `first`, the bar on list row
/// `sel`. With `rel`, each row is numbered by its distance from the bar, as an editor's relative
/// line numbers are, so every row changes a little when the list moves.
fn tst_page(g: &mut Grid, first: usize, sel: usize, tick: usize, rel: bool) {
    g.clear();
    let x = put_str(g, 0, 0, "picked ", tet_ink(1));
    tet_number(g, x, 0, tick, tet_ink(4));
    for r in 1..g.rows {
        let k = r - 1;
        let st = if k == sel {
            style_fg_bg(rgb(192, 202, 245), tet_tint())
        } else {
            tet_ink(0)
        };
        if k == sel {
            fill_rect(g, rect(0, r, g.cols, 1), ' ', st)
        }
        let n = if !rel { first + k } else { k.abs_diff(sel) };
        let y = tet_number(g, 1, r, n, st);
        put_str(g, y + 1, r, TET_CODE[(first + k) % 12], st);
    }
}

/// What the frame from `(first, sel, tick)` to `(first2, sel2, tick2)` wrote at 80x24, and how
/// often a scroll was searched for in it.
fn tst_frame(
    from: (usize, usize),
    to: (usize, usize, usize),
    rel: bool,
    hard: bool,
) -> (Stats, usize) {
    let mut g = Grid::new(80, 24);
    let mut e = Encoder::new(true);
    e.hard_scroll = hard;
    let mut m = Vt::new(80, 24);
    tst_page(&mut g, from.0, from.1, 0, rel);
    assert!(m.frame(&mut g, &mut e, &mut vec![]));
    m.take_stats();
    e.searches = 0;
    tst_page(&mut g, to.0, to.1, to.2, rel);
    assert!(m.frame(&mut g, &mut e, &mut vec![]));
    (m.stats, e.searches)
}

/// The frame an app writes most: the bar moves a row and a figure elsewhere changes with it.
/// Three rows change, none of them is a row the last frame held somewhere else, and they are
/// not three rows in a run, so nothing could have scrolled and nothing is searched: the frame
/// fits a step budget the search alone used to exceed, and writes what it writes with hardware
/// scrolling off.
#[test]
fn a_selection_move_beside_a_changing_figure_is_not_searched_for_a_scroll() {
    let (moved, searches) = tst_frame((40, 5), (40, 6, 1), false, true);
    assert!(moved.bytes > 0);
    assert_eq!((searches, moved.scrolls), (0, 0));
    let (off, _) = tst_frame((40, 5), (40, 6, 1), false, false);
    assert_eq!(off.bytes, moved.bytes);
}

/// Rows that turn blank equal every blank row the last frame held: that names no move.
#[test]
fn rows_that_turn_blank_are_not_searched_for_a_scroll() {
    let mut g = Grid::new(80, 24);
    let mut e = Encoder::new(true);
    let mut m = Vt::new(80, 24);
    let mut paint = |g: &mut Grid, keep: fn(usize) -> bool| {
        g.clear();
        for r in (0..24).filter(|r| keep(*r)) {
            put_str(g, 2, r, TET_CODE[r % 12], tet_ink(0));
        }
        m.take_stats();
        assert!(m.frame(g, &mut e, &mut vec![]));
        (m.stats, e.searches)
    };
    let (_, before) = paint(&mut g, |r| r < 6 || r & 1 == 1);
    let (s, after) = paint(&mut g, |r| r & 1 == 1);
    assert!(s.bytes > 0);
    assert_eq!((after - before, s.erase_el), (0, 3));
}

/// A list that moves under its bar is still found by its row hashes and scrolled, and the
/// figure that changed with it is repainted where it is.
#[test]
fn a_list_that_moves_is_still_searched_and_scrolled() {
    let (one, searches) = tst_frame((40, 11), (41, 11, 1), false, true);
    assert_eq!((searches, one.scrolls, one.scroll_lines), (1, 1, 1));
    let (off, searches) = tst_frame((40, 11), (41, 11, 1), false, false);
    assert_eq!(searches, 0);
    assert!(one.bytes > 0 && 3 * one.bytes < off.bytes);
}

/// With relative line numbers no row moves whole: every row's number changes as it moves, so no
/// hash names a shift. The rows that changed are a run, so one line up and one line down are
/// still tried by cells, and the list scrolls.
#[test]
fn a_list_whose_every_row_changed_a_little_as_it_moved_is_still_scrolled() {
    let (one, searches) = tst_frame((40, 11), (41, 11, 0), true, true);
    assert_eq!((searches, one.scrolls, one.scroll_lines), (1, 1, 1));
    let (off, _) = tst_frame((40, 11), (41, 11, 0), true, false);
    assert!(one.bytes > 0 && 2 * one.bytes < off.bytes);
}

/// `commit_unhashed` leaves `front_hashes[r] == 0` (unknown). When hardware scrolling turns back
/// on, two unrelated unhashed rows must never match as `ts_moved` or pull a scroll anchor across them.
#[test]
fn unhashed_front_rows_hash_0_never_match_each_other_in_scroll_detection() {
    let mut g = Grid::new(80, 12);
    let mut e = Encoder::new(false);
    e.hard_scroll = false;
    let mut m = Vt::new(80, 12);
    let mut out = vec![];
    for (r, line) in TET_CODE.iter().enumerate() {
        put_str(&mut g, 0, r, line, tet_ink(0));
    }
    assert!(m.frame(&mut g, &mut e, &mut out));
    assert_eq!(g.hashes[5], 0);
    assert_eq!(g.hashes[6], 0);
    keep_hashes(&mut g);
    assert!(!g.moved(5, 6));
    assert!(!g.moved(5, 5));

    // Give row 0 a known hash while rows 2..12 stay unhashed (0), then move row 0 to row 1 and
    // alter two other rows: row 0's anchor must not falsely extend across unhashed rows 2..12.
    commit_row(&mut g, 0);
    e.hard_scroll = true;
    m.take_stats();
    out.clear();
    put_str(&mut g, 0, 1, TET_CODE[0], tet_ink(0));
    put_str(&mut g, 0, 0, "fresh header row", tet_ink(1));
    put_str(&mut g, 0, 2, "different row two", tet_ink(2));
    diff(&mut g, &mut e, &mut out);
    assert!(m.apply(&g, &out));
    assert!(m.matches(&g));
    assert!(!has_damage(&g));
    assert_eq!(m.stats.scrolls, 0);
}

#[test]
fn steady_state_hardware_scroll_and_diff_hot_path_makes_zero_heap_allocations() {
    let mut g = Grid::new(80, 24);
    let mut e = Encoder::new(true);
    let mut m = Vt::new(80, 24);
    tst_page(&mut g, 40, 11, 0, false);
    assert!(m.frame(&mut g, &mut e, &mut vec![]));
    m.take_stats();
    for step in 1..6 {
        tst_page(&mut g, 40 + step, 11, step, false);
        // `frame` checks that encoding does not allocate.
        assert!(m.frame(&mut g, &mut e, &mut vec![]));
    }
    assert!(m.stats.bytes > 0);
    assert_eq!(m.stats.scrolls, 5);
}

/// Bytes to draw row `r` over front row `over`, counted cell by cell.
fn reference_cost(g: &Grid, r: usize, over: usize, fresh: bool, rep: bool) -> i64 {
    let cols = g.cols;
    let lane = |v: &[u64], r: usize| v[r * cols..(r + 1) * cols].to_vec();
    let (na, nb) = (lane(&g.next.a, r), lane(&g.next.b, r));
    let (fa, fb) = (lane(&g.front.a, over), lane(&g.front.b, over));
    let Some(end) = nb.last().map(|b| bg(*b)) else {
        return 0;
    };
    let tail = (0..cols)
        .rev()
        .find(|i| !is_blank(na[*i]) || bg(nb[*i]) != end);
    let tail = tail.map_or(0, |i| i + 1);
    let (mut n, mut run) = (0, 0);
    let mut pen: Option<(u16, u64)> = None;
    for i in 0..cols {
        if !fresh && (na[i], nb[i]) == (fa[i], fb[i]) {
            run = 0;
            continue;
        }
        let blank = is_blank(na[i]);
        let styled =
            pen.is_none_or(|(a, b)| bg(nb[i]) != bg(b) || !blank && (attr(na[i]), nb[i]) != (a, b));
        let sgr = if styled { SGR_COST } else { 0 };
        if i >= tail {
            return n + 3 + sgr;
        }
        let alike = i > 0
            && if blank {
                is_blank(na[i - 1]) && bg(nb[i]) == bg(nb[i - 1])
            } else {
                (na[i], nb[i]) == (na[i - 1], nb[i - 1])
            };
        run = if (rep || blank) && alike { run + 1 } else { 1 };
        n += (run <= 4) as i64 + sgr;
        let (a, b) = pen.unwrap_or_default();
        pen = Some(if blank {
            (a, b & 0xFFFF_FFFF | nb[i] & 0xFFFF_FFFF_0000_0000)
        } else {
            (attr(na[i]), nb[i])
        });
    }
    n
}

#[test]
fn row_cost_matches_reference_cost_across_plain_blanks_attrs_runs_and_tails() {
    let mut g = Grid::new(18, 2);
    let mut rng = Random(0x9E37_79B9_7F4A_7C15);
    for case in 0..400 {
        for i in 0..36 {
            let word = rng.next();
            let a = match word >> 58 & 7 {
                // A blank, sometimes with attributes that do not show on it.
                0..3 => cell(32, if word & 1 != 0 { BOLD | ITALIC } else { 0 }, 1),
                3 => cell(32, UNDERLINE, 1),
                _ => cell(65 + (word >> 8 & 3) as u32, (word >> 16 & 15) as u16, 1),
            };
            let back = (word >> 24 & 3 != 0).then_some(0x010200 | (word >> 26 & 1) as u32);
            let fore = (word >> 28 & 1 != 0).then_some(0xFF0001);
            let next = if case & 1 == 0 && i % 18 >= 12 {
                (BLANK, 0)
            } else {
                (a, colors(fore, back))
            };
            (g.next.a[i], g.next.b[i]) = next;
            (g.front.a[i], g.front.b[i]) = if word >> 32 & 3 == 0 {
                next
            } else {
                (BLANK, (word >> 34 & 3) << 32)
            };
        }
        for (fresh, rep) in [(false, false), (false, true), (true, false), (true, true)] {
            for over in [0, 1] {
                let got = g.row_cost(0, (!fresh).then_some(over), rep);
                assert_eq!(got, reference_cost(&g, 0, over, fresh, rep), "case {case}");
            }
        }
    }
    let empty = Grid::new(0, 1);
    assert_eq!(empty.row_cost(0, Some(0), false), 0);
    assert_eq!(empty.row_cost(0, None, true), 0);
}

/// Row `r` of a tall test screen: `"item <item>"` on a blank row, so different items hash
/// differently and identical items share a hash.
fn tst_tall_row(g: &mut Grid, r: usize, item: usize) {
    fill_rect(g, rect(0, r, g.cols, 1), ' ', default_style());
    let x = put_str(g, 0, r, "item ", tet_ink(0));
    let end = tet_number(g, x, r, item, tet_ink(1));
    assert!(end <= g.cols);
}

fn tst_tall_page(g: &mut Grid, base: usize) {
    for r in 0..g.rows {
        tst_tall_row(g, r, base + r)
    }
}

/// How many rows of the front have hash `h`.
fn front_count(g: &Grid, h: u64) -> usize {
    g.hashes.iter().filter(|v| **v == h).count()
}

/// Checks the verdicts of `odds` with plain scans over the rows.
fn odds_checked(g: &mut Grid) -> Odds {
    let known = g.hashes.iter().any(|h| *h != 0);
    let (mut moved, mut run, mut longest) = (false, 0, 0);
    for r in 0..g.rows {
        if g.is_damaged(r) {
            let h = g.row_hash(r);
            run += 1;
            longest = longest.max(run);
            moved |= known && h != 0 && front_count(g, h) == 1;
        } else {
            run = 0;
        }
    }
    let got = odds(g);
    assert_eq!((got.moved, got.run), (moved, longest >= 3));
    got
}

/// What a frame on a tall grid did.
struct Tall {
    odds: Option<Odds>,
    searches: usize,
    stats: Stats,
    out: Vec<u8>,
}

/// Two frames at 48x64. Kind 0 moves every row up by one; kind 1 has two rows alike and changes
/// three others to the same; kind 2 changes three rows to new ones. `hard` allows a scroll in the
/// second frame, and `ask` looks at the odds before it.
fn tst_tall_run(kind: usize, ask: bool, hard: bool) -> Tall {
    let mut g = Grid::new(48, 64);
    let mut e = Encoder::new(true);
    let mut m = Vt::new(48, 64);
    tst_tall_page(&mut g, 0);
    if kind == 1 {
        tst_tall_row(&mut g, 10, 500);
        tst_tall_row(&mut g, 11, 500);
    }
    assert!(m.frame(&mut g, &mut e, &mut vec![]));
    m.take_stats();
    e.searches = 0;
    e.hard_scroll = hard;
    match kind {
        0 => {
            tst_tall_page(&mut g, 1);
            assert!(g.hashes[1] != 0 && g.hashes[1] != g.hashes[0]);
            assert_eq!(g.row_hash(0), g.hashes[1]);
        }
        1 => {
            assert!(g.hashes[10] != 0 && front_count(&g, g.hashes[10]) == 2);
            for r in [5, 30, 50] {
                tst_tall_row(&mut g, r, 500);
                assert_eq!(g.row_hash(r), g.hashes[10]);
            }
        }
        _ => {
            assert!(g.hashes[0] != 0 && g.hashes[63] != 0);
            for (r, item) in [(2, 900), (20, 901), (45, 902)] {
                tst_tall_row(&mut g, r, item);
                assert!(g.row_hash(r) != 0 && front_count(&g, g.row_hash(r)) == 0);
            }
        }
    }
    let odds = ask.then(|| odds_checked(&mut g));
    let mut out = vec![];
    assert!(m.frame(&mut g, &mut e, &mut out));
    Tall {
        odds,
        searches: e.searches,
        stats: m.stats,
        out,
    }
}

/// A tall grid's indexed front hashes agree with the linear scan: a unique shifted row scrolls,
/// two identical front rows do not make their shared hash look unique, and all-new rows match
/// nothing. Output bytes are identical with or without the early `ts_odds` pass and, when no
/// scroll is found, with hardware scrolling off; scroll search counts follow the same rules.
#[test]
fn tall_grid_scroll_odds_index_front_hashes_without_changing_diff() {
    for (kind, scrolls) in [(0, 1), (1, 0), (2, 0)] {
        let asked = tst_tall_run(kind, true, true);
        let odds = asked.odds.as_ref().unwrap();
        let moves = scrolls == 1;
        assert_eq!((odds.moved, odds.run, odds.indexed), (moves, moves, true));
        assert_eq!((asked.searches, asked.stats.scrolls), (scrolls, scrolls));
        assert_eq!(asked.stats.scroll_lines, scrolls);
        let plain = tst_tall_run(kind, false, true);
        assert_eq!((plain.searches, plain.stats.scrolls), (scrolls, scrolls));
        assert_eq!(plain.out, asked.out);
        let off = tst_tall_run(kind, false, false);
        assert_eq!((off.searches, off.stats.scrolls), (0, 0));
        if moves {
            assert!(off.out.len() > asked.out.len());
        } else {
            assert_eq!(off.out, asked.out);
        }
    }
}

/// `ts_odds` against the linear-scan oracle on a 64-row probe collision that wraps from the
/// table's last slot to slot 0, and on an unchanged 64-row frame whose lazy indexing must not
/// run.
#[test]
fn tall_grid_odds_oracle_covers_probe_wraparound_and_skips_indexing_unchanged_frames() {
    // Two rows whose hashes both belong in the last slot of the index, so one wraps to the first.
    let mut scratch = Grid::new(48, 1);
    let mut hash = |item: usize| {
        tst_tall_row(&mut scratch, 0, item);
        scratch.row_hash(0)
    };
    let is_last = |h: u64| h != 0 && h & 127 == 127;
    let mut last = (1000..200_000).filter(|i| is_last(hash(*i)));
    let item_a = last.next().unwrap();
    let item_b = last.next().unwrap();
    let (h_a, h_b) = (hash(item_a), hash(item_b));
    assert_ne!(h_a, h_b);

    let mut g = Grid::new(48, 64);
    let mut others =
        (5000..205_000).filter(|i| ![item_a, item_b].contains(i) && !is_last(hash(*i)));
    for r in 0..64 {
        let item = match r {
            60 => item_a,
            61 => item_b,
            _ => others.next().unwrap(),
        };
        tst_tall_row(&mut g, r, item);
    }
    commit(&mut g);
    assert!(!has_damage(&g));
    assert_eq!((g.hashes[60], g.hashes[61]), (h_a, h_b));
    assert_eq!((front_count(&g, h_a), front_count(&g, h_b)), (1, 1));
    assert!((0..60).chain(62..64).all(|r| !is_last(g.hashes[r])));

    let unchanged = odds_checked(&mut g);
    assert!(!unchanged.moved && !unchanged.run && !unchanged.indexed);

    tst_tall_row(&mut g, 5, item_b);
    tst_tall_row(&mut g, 6, 900_000_000);
    tst_tall_row(&mut g, 7, 900_000_001);
    assert_eq!(g.row_hash(5), h_b);
    assert_eq!(damaged_row_count(&g), 3);
    assert!((5..8).all(|r| g.is_damaged(r)));
    let collision = odds_checked(&mut g);
    assert!(collision.moved && collision.run && collision.indexed);
}
