//! `caps_encoder_tests.blood`.
use super::screen::*;
use super::support::mode;
use crate::caps::{Caps, Depth, Glyphs, Kind};
use crate::input::Event;
use crate::runtime::Runtime;
use crate::text::WidthMethod;

pub fn caps(vars: &[(&str, &str)]) -> Caps {
    Caps::from_env(|k| vars.iter().find(|v| v.0 == k).map(|v| v.1.into()))
}

pub fn runtime(vars: &[(&str, &str)], cols: u16, rows: u16) -> Runtime {
    Runtime::new((cols, rows, 0, 0), caps(vars))
}

pub fn version(kind: Kind, major: u16, minor: u16) -> Event {
    let version = (major, minor, 0);
    Event::Version { kind, version }
}

/// One frame of an `A` in `style` at the depth of a terminal's name, and nothing after it.
fn check_frame(term: &str, style: Style, want: &str) {
    let mut g = Grid::new(4, 1);
    let mut e = Encoder::new(false);
    e.depth = caps(&[("TERM", term)]).depth;
    put_char(&mut g, 0, 0, 'A', style);
    let mut out = vec![];
    diff(&mut g, &mut e, &mut out);
    assert_eq!(String::from_utf8_lossy(&out), want);
    assert_eq!(diff(&mut g, &mut e, &mut out), 0);
}

#[test]
fn an_rgb_ink_is_written_at_the_depth_the_terminal_s_name_gives() {
    let style = style_fg_bg(rgb(255, 0, 0), rgb(0, 0, 255));
    check_frame(
        "xterm-256color",
        style,
        "\x1b[H\x1b[0;38;5;196;48;5;21mA\x1b[?25l",
    );
    check_frame("vt100", style, "\x1b[H\x1b[0;91;104mA\x1b[?25l");
}

#[test]
fn a_new_encoder_maps_an_rgb_ink_to_the_nearest_colour_its_depth_has() {
    for (depth, want) in [
        (Depth::C256, "\x1b[H\x1b[0;38;5;196mA\x1b[?25l"),
        (Depth::C16, "\x1b[H\x1b[0;91mA\x1b[?25l"),
    ] {
        let mut g = Grid::new(1, 1);
        let mut e = Encoder::new(false);
        e.depth = depth;
        put_char(&mut g, 0, 0, 'A', style_fg(rgb(255, 0, 0)));
        let mut out = vec![];
        diff(&mut g, &mut e, &mut out);
        assert_eq!(out, want.as_bytes());
    }
}

#[test]
fn ordinary_frame_deltas_use_the_negotiated_depth_until_it_changes() {
    let mut g = Grid::new(1, 1);
    let mut e = Encoder::new(false);
    e.depth = caps(&[("TERM", "vt100")]).depth;
    let mut show = |e: &mut Encoder, c, color| {
        put_char(&mut g, 0, 0, c, style_fg(palette(color)));
        let mut out = vec![];
        diff(&mut g, e, &mut out);
        String::from_utf8(out).unwrap()
    };
    assert_eq!(show(&mut e, 'A', 196), "\x1b[H\x1b[0;91mA\x1b[?25l");
    assert_eq!(show(&mut e, 'B', 21), "\x1b[H\x1b[94mB");
    e.depth = Depth::C256;
    e.redraw(&mut g);
    let mut out = vec![];
    diff(&mut g, &mut e, &mut out);
    assert_eq!(out, b"\x1b[H\x1b[0;38;5;21mB\x1b[?25l");
}

#[test]
fn with_no_reply_vt100_is_16_colours_and_an_explicit_glyph_choice_holds() {
    let mut c = caps(&[("TERM", "vt100"), ("BLOOD_TERM_GLYPHS", "block")]);
    assert_eq!((c.depth, c.glyphs), (Depth::C16, Glyphs::Block));
    c.hear(version(Kind::Kitty, 0, 40));
    assert_eq!(c.glyphs, Glyphs::Block);
}

#[test]
fn caps_bce_reaches_encoder_bce() {
    let mut e = Encoder::new(false);
    e.follow(&caps(&[("TERM", "screen-256color")]));
    assert!(!e.bce);
    e.follow(&caps(&[("TERM", "xterm-256color")]));
    assert!(e.bce);
}

#[test]
fn tcap_caps_for_env_no_color_overrides_colorterm_truecolor() {
    let vars = [
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("NO_COLOR", "1"),
    ];
    assert_eq!(caps(&vars).depth, Depth::Mono);
}

#[test]
fn tcap_caps_for_env_term_dumb_is_mono_with_ascii_glyphs() {
    for vars in [
        &[("TERM", "dumb"), ("COLORTERM", "truecolor")][..],
        &[("TERM", "dumb")],
    ] {
        let c = caps(vars);
        assert_eq!((c.depth, c.glyphs), (Depth::Mono, Glyphs::Ascii));
    }
}

#[test]
fn tcap_caps_from_env_no_color_only_disables_colour_when_non_empty() {
    let base = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")];
    let with = |more: &[(&str, &str)]| caps(&[&base[..], more].concat());
    assert_eq!(with(&[("NO_COLOR", "1")]).depth, Depth::Mono);
    assert_eq!(with(&[("NO_COLOR", "")]).depth, Depth::True);
    let ghostty = ("TERM_PROGRAM", "ghostty");
    let c = with(&[("BLOOD_TERM_GLYPHS", "ascii"), ghostty]);
    assert_eq!((c.depth, c.glyphs), (Depth::True, Glyphs::Ascii));
    assert_eq!(with(&[ghostty]).glyphs, Glyphs::Octant);
}

#[test]
fn tcap_a_mono_screen_ignores_a_truecolor_reply() {
    let mut rt = runtime(&[("TERM", "dumb")], 8, 2);
    rt.route(Event::TrueColor);
    assert_eq!(rt.caps.depth, Depth::Mono);
}

#[test]
fn tcap_mono_depth_switch_invalidates() {
    let mut e = Encoder::new(false);
    let mut g = Grid::new(4, 1);
    put_str(
        &mut g,
        0,
        0,
        "A",
        style_fg_bg(rgb(255, 0, 0), rgb(0, 0, 255)),
    );
    let mut out = vec![];
    assert!(diff(&mut g, &mut e, &mut out) > 0);
    // Another depth repaints cells that did not change, here without a colour.
    e.follow(&caps(&[("TERM", "dumb")]));
    out.clear();
    assert!(diff(&mut g, &mut e, &mut out) > 0);
    assert_eq!((count(&out, "38;"), count(&out, "A")), (0, 1));
    assert_eq!(diff(&mut g, &mut e, &mut out), 0);
}

#[test]
fn tcap_the_glyph_override_is_preserved() {
    let vars = [
        ("TERM", "xterm-256color"),
        ("BLOOD_TERM_GLYPHS", "ascii"),
        ("TERM_PROGRAM", "ghostty"),
    ];
    for vars in [&vars[..], &[("TERM", "dumb")]] {
        let mut rt = runtime(vars, 8, 2);
        assert_eq!(rt.grid.glyphs, Glyphs::Ascii);
        rt.route(version(Kind::Kitty, 0, 40));
        assert_eq!(rt.grid.glyphs, Glyphs::Ascii);
    }
}

#[test]
fn tcap_truecolor_fg_bg_swap_updates_bg() {
    let mut g = Grid::new(2, 1);
    let (red, blue) = (rgb(255, 0, 0), rgb(0, 0, 255));
    put_str(&mut g, 0, 0, "A", style_fg_bg(red, blue));
    put_str(&mut g, 1, 0, "B", style_fg_bg(blue, red));
    let mut out = vec![];
    diff(&mut g, &mut Encoder::new(false), &mut out);
    assert_eq!(
        (count(&out, "38;2;0;0;255"), count(&out, "48;2;255;0;0")),
        (1, 1)
    );
}

#[test]
fn tracks_mode_2027_unset_valid_0_to_4_replies_and_ignores_out_of_range_255() {
    let mut c = caps(&[]);
    assert_eq!((c.mode_2027, c.width_method), (None, WidthMethod::Unicode));
    for value in [5, 255] {
        assert!(!c.hear(mode(2027, value)));
    }
    assert_eq!((c.mode_2027, c.width_method), (None, WidthMethod::Unicode));
    // Each value, whether it changes anything, and what is known after it.
    for (value, changed, known, method) in [
        (0, true, 0, WidthMethod::Wcwidth),
        (1, true, 1, WidthMethod::Unicode),
        (255, false, 1, WidthMethod::Unicode),
        (2, false, 2, WidthMethod::Unicode),
        (3, false, 3, WidthMethod::Unicode),
        (4, true, 4, WidthMethod::Wcwidth),
        (255, false, 4, WidthMethod::Wcwidth),
    ] {
        assert_eq!(c.hear(mode(2027, value)), changed, "{value}");
        assert_eq!(
            (c.mode_2027, c.width_method),
            (Some(known), method),
            "{value}"
        );
    }

    // tmux goes by its version until the terminal answers.
    let tmux = |v| {
        let program = [("TMUX", "x"), ("TERM", "tmux-256color")];
        caps(
            &[
                &program[..],
                &[("TERM_PROGRAM", "tmux"), ("TERM_PROGRAM_VERSION", v)],
            ]
            .concat(),
        )
    };
    let mut c = tmux("3.5");
    assert_eq!(c.width_method, WidthMethod::Wcwidth);
    c.hear(mode(2027, 2));
    assert_eq!(c.width_method, WidthMethod::Unicode);
    c.hear(mode(2027, 0));
    assert_eq!(c.width_method, WidthMethod::Wcwidth);
    let mut c = tmux("3.6");
    assert_eq!(c.width_method, WidthMethod::Unicode);
    c.hear(mode(2027, 0));
    assert_eq!(c.width_method, WidthMethod::Wcwidth);
    assert!(!c.hear(mode(2027, 255)));
    assert_eq!(
        (c.mode_2027, c.width_method),
        (Some(0), WidthMethod::Wcwidth)
    );
}
