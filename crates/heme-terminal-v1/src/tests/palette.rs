//! `palette_tests.blood` and `subcell_tests.blood`, for what is left without a palette of one's
//! own and without octants.
use super::caps_encoder::caps;
use super::screen::*;
use super::support::is_unknown;
use crate::caps::Glyphs;
use crate::input::Event;
use crate::input::stream::Decoder;

#[test]
fn the_terminal_s_answer_about_a_palette_slot_decodes() {
    let read = |s: &str| Decoder::new().next(s.as_bytes(), true, 0, false);
    let slot = |slot, rgb| Event::Palette { slot, rgb };
    assert_eq!(
        read("\x1b]4;17;rgb:ffff/8080/0000\x1b\\"),
        slot(17, 0xFF8000)
    );
    assert_eq!(read("\x1b]4;255;rgb:0a/0b/0c\x07"), slot(255, 0x0A0B0C));
    assert!(is_unknown(read("\x1b]4;300;rgb:0a/0b/0c\x1b\\")));
    assert!(is_unknown(read("\x1b]4;17;?\x1b\\")));
}

#[test]
fn r3_grapheme_pool_compacts_amortized_during_diff_on_fixed_1_cell_grid() {
    let mut g = Grid::new(1, 1);
    let mut e = Encoder::new(false);
    for i in 0..1000 {
        let parts = [65 + i % 26, 0x300 + i % 32, 0x320 + i / 32 % 32];
        let cluster: String = parts.map(ch).iter().collect();
        put_str(&mut g, 0, 0, &cluster, default_style());
        diff(&mut g, &mut e, &mut vec![]);
    }
    assert!(g.pool.len() <= 257 && g.pool.bytes.len() <= 4096);
}

#[test]
fn eighths_fill_from_the_left() {
    // Blood can also fill them from the bottom.
    let bar = |glyphs, n| {
        let mut g = Grid::new(1, 1);
        g.glyphs = glyphs;
        g.put_eighth(0, 0, n, default_style());
        g.text_at(0, 0)
    };
    assert_eq!(bar(Glyphs::Octant, 1), "\u{258f}");
    assert_eq!(bar(Glyphs::Block, 4), "\u{258c}");
    assert_eq!(bar(Glyphs::Octant, 7), "\u{2589}");
    assert_eq!(bar(Glyphs::Octant, 8), "\u{2588}");
    assert_eq!(bar(Glyphs::Ascii, 3), " ");
    assert_eq!(bar(Glyphs::Ascii, 8), "=");
}

#[test]
fn blood_term_glyphs_wins_then_term_program_picks_octants_for_terminals_that_draw_them() {
    let glyphs = |chosen: Option<&str>, program: Option<&str>| {
        let mut vars = vec![("TERM", "xterm-256color")];
        vars.extend(chosen.map(|c| ("BLOOD_TERM_GLYPHS", c)));
        vars.extend(program.map(|p| ("TERM_PROGRAM", p)));
        caps(&vars).glyphs
    };
    for program in ["ghostty", "libghostty", "LibGhostty", "WezTerm", "kitty"] {
        assert_eq!(glyphs(None, Some(program)), Glyphs::Octant, "{program}");
    }
    assert_eq!(glyphs(None, Some("Apple_Terminal")), Glyphs::Block);
    assert_eq!(glyphs(None, None), Glyphs::Block);
    assert_eq!(glyphs(Some("ascii"), Some("ghostty")), Glyphs::Ascii);
    assert_eq!(glyphs(Some("BLOCK"), Some("ghostty")), Glyphs::Block);
    assert_eq!(glyphs(Some("octant"), None), Glyphs::Octant);
    assert_eq!(glyphs(Some("sixel"), Some("ghostty")), Glyphs::Octant);
}

#[test]
fn put_eighth_draws_in_the_grid_s_glyphs() {
    let mut g = Grid::new(8, 2);
    let st = style_fg(rgb(200, 200, 200));
    g.glyphs = Glyphs::Octant;
    g.put_eighth(3, 0, 5, st);
    assert_eq!((g.text_at(3, 0).as_str(), g.style_at(3, 0)), ("▋", st));
    g.glyphs = Glyphs::Ascii;
    g.put_eighth(3, 1, 5, st);
    g.put_eighth(8, 0, 8, st);
    g.put_eighth(0, 2, 8, st);
    assert_eq!(g.text_at(3, 1), "-");
    assert!(verify_invariants(&g));
}
