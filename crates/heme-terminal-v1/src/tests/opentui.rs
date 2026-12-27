//! `opentui_conformance_tests.blood`.
use super::caps_encoder::{caps, runtime, version};
use super::replies::REPLIES;
use super::screen::*;
use super::support::*;
use crate::caps::{Depth, Glyphs, Kind, Mux, version as parse_version};
use crate::host::{Host, Modes, UNICODE};
use crate::input::stream::Decoder;
use crate::input::*;
use crate::text::{WidthMethod, width_with};
use std::os::fd::AsRawFd as _;
use std::time::{Duration, Instant};

fn all(b: &[u8]) -> Vec<Event> {
    let mut d = Decoder::new();
    std::iter::from_fn(|| d.next(b, true, 0, false)).collect()
}

fn unknown(e: &Event) -> bool {
    matches!(e, Event::Unknown { .. })
}

fn mouse(kind: MouseKind, button: u8, col: u32, row: u32) -> Event {
    let (mods, sub) = (0, (128, 128));
    Event::Mouse {
        kind,
        button,
        col,
        row,
        mods,
        sub,
    }
}

#[test]
fn opentui_input_modify_other_keys_rxvt_linux_console_ss3_mods_keypad_and_shift_f3() {
    assert_eq!(
        all(b"\x1b[27;9;127~\x1b[27;5;13~\x1b[27;2;13~\x1b[27;6;9~\x1b[27;9;27~\x1b[27;9;97~"),
        [
            k(KEY_BACKSPACE, MOD_SUPER),
            k(KEY_ENTER, MOD_CTRL),
            k(KEY_ENTER, MOD_SHIFT),
            k(KEY_TAB, MOD_SHIFT | MOD_CTRL),
            k(KEY_ESCAPE, MOD_SUPER),
            k(b'a', MOD_SUPER),
        ]
    );
    assert_eq!(
        all(b"\x1b[7$\x1b[8^\x1b[3@\x1b[a\x1b[b\x1b[c\x1b[d"),
        [
            k(KEY_HOME, MOD_SHIFT),
            k(KEY_END, MOD_CTRL),
            k(KEY_DELETE, MOD_SHIFT | MOD_CTRL),
            k(KEY_UP, MOD_SHIFT),
            k(KEY_DOWN, MOD_SHIFT),
            k(KEY_RIGHT, MOD_SHIFT),
            k(KEY_LEFT, MOD_SHIFT),
        ]
    );
    let f = |n: u32, mods| k(KEY_F1 + n - 1, mods);
    assert_eq!(all(b"\x1b[[A\x1b[[E"), [f(1, 0), f(5, 0)]);
    assert_eq!(
        all(b"\x1bO1;2A\x1bO5P\x1bOj\x1bOp\x1bOa\x1bOM"),
        [
            k(KEY_UP, MOD_SHIFT),
            f(1, MOD_CTRL),
            k(b'*', 0),
            k(b'0', 0),
            k(KEY_UP, MOD_CTRL),
            k(KEY_ENTER, 0),
        ]
    );
    let extended =
        all(b"\x1b[25~\x1b[26~\x1b[28~\x1b[29~\x1b[31~\x1b[32~\x1b[33~\x1b[34~\x1b[29;5~");
    let want = [13, 14, 15, 16, 17, 18, 19, 20].map(|n| f(n, 0));
    assert_eq!(extended[..8], want);
    assert_eq!(extended[8..], [f(16, MOD_CTRL)]);
    // Blood can also expect a report of the cursor's place, which nobody asks for here.
    let got = all(b"\x1b[R\x1b[1;2R\x1b[1;1R\x1b[2;2R\x1b[?1u\x1b[1;2R");
    assert_eq!(got[..2], [f(3, 0), f(3, MOD_SHIFT)]);
    assert!(unknown(&got[2]) && unknown(&got[3]) && unknown(&got[5]));
    assert_eq!(got[4], Event::KittyFlags(1));
    let null = all(b"\x1b[0u\x1b[0;1u");
    assert!(null.len() == 2 && null.iter().all(unknown));
}

#[test]
fn opentui_mouse_wheel_release_wheel_in_motion_button_3_release_and_x10_framing() {
    use MouseKind::*;
    let wheel = all(b"\x1b[<64;5;5m\x1b[<64;5;5M");
    assert!(wheel.len() == 2 && unknown(&wheel[0]));
    assert_eq!(wheel[1], mouse(ScrollUp, 0, 4, 4));
    let motion = all(b"\x1b[<96;4;4M\x1b[<1;4;4M\x1b[<96;5;5M\x1b[<3;5;5m\x1b[<3;5;5m");
    let want = [
        mouse(Move, 3, 3, 3),
        mouse(Press, 1, 3, 3),
        mouse(Drag, 1, 4, 4),
        mouse(Release, 1, 4, 4),
    ];
    assert_eq!(motion[..4], want);
    assert!(motion.len() == 5 && unknown(&motion[4]));
    assert_eq!(
        all(b"\x1b[M ! \x1b[M !#\x1b[M#!#k"),
        [
            mouse(Press, 0, 0, 255),
            mouse(Press, 0, 0, 2),
            mouse(Release, 0, 0, 2),
            k(b'k', 0)
        ]
    );
    let mut d = Decoder::new();
    assert_eq!(d.next(b"\x1b[M !", false, 0, false), None);
    assert_eq!(d.next(b"\x1b[M !!", false, 0, false), mouse(Press, 0, 0, 0));
}

const XTERM: (&str, &str) = ("TERM", "xterm-256color");
const TMUX: [(&str, &str); 2] = [("TERM", "tmux-256color"), ("TMUX", "x")];

#[test]
fn opentui_caps_screen_256_cap_ssh_isolation_tmux_zellij_ghostty_vscode_quirks_and_decrpm_2027() {
    use WidthMethod::*;
    let screen = [("TERM", "screen-256color"), ("STY", "x")];
    let mut c = caps(
        &[
            &screen[..],
            &[("COLORTERM", "truecolor"), ("WT_SESSION", "x")],
        ]
        .concat(),
    );
    assert_eq!((c.depth, c.bce, c.mux), (Depth::C256, false, Mux::Screen));
    assert!(c.in_screen && c.width_method == Wcwidth);
    assert!(!c.hear(Event::TrueColor) && c.depth == Depth::C256);
    let forced = caps(&[&screen[..], &[("BLOOD_TERM_TRUECOLOR", "1")]].concat());
    assert_eq!(forced.depth, Depth::True);

    let ghostty = [
        XTERM,
        ("TERM_PROGRAM", "ghostty"),
        ("TERM_PROGRAM_VERSION", "1.3.1"),
    ];
    let c = caps(&[&ghostty[..], &[("WT_SESSION", "x"), ("SSH_TTY", "x")]].concat());
    assert_eq!(
        (c.depth, c.kind, c.width_method),
        (Depth::C256, Kind::Unknown, Unicode)
    );

    let mut c = caps(&ghostty);
    assert_eq!(c.width_method, UnicodeWide);
    c.hear(mode(2027, 0));
    assert_eq!(c.width_method, Wcwidth);
    c.hear(version(Kind::Kitty, 0, 48));
    assert_eq!(c.width_method, Unicode);

    let mut c = caps(&TMUX);
    assert_eq!((c.mux, c.width_method), (Mux::Tmux, Wcwidth));
    c.hear(version(Kind::Tmux, 3, 5));
    assert_eq!(c.width_method, Wcwidth);
    c.hear(version(Kind::Tmux, 3, 6));
    assert_eq!(c.width_method, Unicode);
    assert_eq!(parse_version("next-3.8"), (3, 8, 0));
    assert_eq!(parse_version("openbsd-7.8").0, 0);

    let mut c = caps(&[
        ("TERM", "screen-256color"),
        ("TMUX", "x"),
        ("TERM_PROGRAM", "ghostty"),
    ]);
    c.hear(version(Kind::Zellij, 0, 44));
    assert_eq!((c.mux, c.width_method), (Mux::Zellij, Wcwidth));

    let c = caps(&[XTERM, ("TERM_PROGRAM", "vscode")]);
    assert!(!c.kitty_keyboard && c.width_method == Wcwidth);

    let mut m = Modes::new(31);
    m.hear(mode(2027, 1), Form::default());
    assert_eq!(m.want, 0);
    m.hear(mode(2027, 2), Form::default());
    assert_eq!(m.want, UNICODE);
}

#[test]
fn opentui_output_a_closed_pipe_stops_the_host_without_ending_the_process() {
    // Blood also runs its write loop on made-up results; `Host.write` in `host.rs` does that
    // over a pipe.
    let _turn = Turn::take();
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    let mut h = Host::over(-1, w.as_raw_fd());
    assert!(!h.write(b"ping"));
    assert!(!h.active);
}

#[test]
fn opentui_draw_width_method_advances_devanagari_conjuncts_by_2_and_splits_zwj_in_wcwidth() {
    let mut g = Grid::new(16, 1);
    assert_eq!(
        put_str(&mut g, 0, 0, "\u{915}\u{94d}\u{924}!", default_style()),
        3
    );
    assert_eq!([0, 1, 2].map(|x| cell_width(&g, x, 0)), [2, 0, 1]);
    let mut g = Grid::new(16, 1);
    g.width_method = WidthMethod::Wcwidth;
    assert_eq!(
        put_str(&mut g, 0, 0, "\u{1f468}\u{200d}\u{1f469}!", default_style()),
        5
    );
}

#[test]
fn opentui_terminal_replies_never_leak_a_key() {
    for parts in REPLIES {
        let mut s = InputStream::new();
        let mut b = vec![];
        let mut now = 1_000_000;
        let mut read = |b: &mut Vec<u8>, now| {
            while let Some(e) = s.decode(b, now, false) {
                assert!(!matches!(e, Event::Key { .. }), "{e:?} in {parts:?}");
            }
            s.compact(b);
        };
        for part in *parts {
            b.extend(*part);
            now += 1_000_000;
            read(&mut b, now);
        }
        read(&mut b, now + 1_000_000_000);
    }
}

fn row(g: &Grid, y: usize) -> String {
    g.row_text(y).trim_end_matches(' ').to_owned()
}

#[test]
fn opentui_draw_wcwidth_retains_combining_marks_without_quadratic_cluster_scans() {
    let mut g = Grid::new(32, 4);
    g.width_method = WidthMethod::Wcwidth;
    for (y, (s, w)) in [
        ("cafe\u{301}", 4),
        ("\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947}", 4),
        ("\u{1112}\u{1161}\u{11ab}", 2),
        ("1\u{fe0f}\u{20e3}", 1),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(put_str(&mut g, 0, y, s, default_style()), w);
        assert_eq!(row(&g, y), s);
    }
    assert!(verify_invariants(&g));

    let marks = format!("e{}", "\u{301}".repeat(2000));
    let mut g = Grid::new(8, 1);
    g.width_method = WidthMethod::Wcwidth;
    let start = Instant::now();
    assert_eq!(put_str(&mut g, 0, 0, &marks, default_style()), 1);
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(cell_text(&g, 0, 0), marks);
}

/// A cluster of three columns.
const THREE: &str = "\u{915}\u{94d}\u{924}\u{94d}\u{924}";

#[test]
fn opentui_draw_no_zwj_splits_on_zwj_and_three_columns_use_continuations_without_spaces() {
    let mut g = Grid::new(12, 1);
    g.width_method = WidthMethod::NoZwj;
    let st = style_fg_bg(rgb(255, 255, 255), rgb(10, 20, 30));
    assert_eq!(put_str(&mut g, 0, 0, "\u{1f468}\u{200d}\u{1f469}!", st), 5);
    assert_eq!(
        (cell_width(&g, 0, 0), cell_text(&g, 0, 0).as_str()),
        (2, "\u{1f468}")
    );
    assert_eq!(
        (cell_width(&g, 2, 0), cell_text(&g, 2, 0).as_str()),
        (2, "\u{1f469}")
    );
    assert_eq!(cell_text(&g, 4, 0), "!");
    assert!(verify_invariants(&g));

    let mut g = Grid::new(8, 1);
    assert_eq!(put_str(&mut g, 0, 0, &format!("{THREE}X"), st), 4);
    assert_eq!([0, 1, 2, 3].map(|x| cell_width(&g, x, 0)), [2, 0, 0, 1]);
    assert_eq!(row(&g, 0), format!("{THREE}X"));
    assert!(verify_invariants(&g));
    let mut e = Encoder::new(false);
    let mut out = vec![];
    e.redraw(&mut g);
    diff(&mut g, &mut e, &mut out);
    assert_eq!((count(&out, THREE), count(&out, "\x1b[1;4HX")), (1, 1));

    put_char(&mut g, 1, 0, 'Y', default_style());
    assert_eq!([0, 1, 2].map(|x| cell_text(&g, x, 0)), [" ", "Y", " "]);
    assert!(verify_invariants(&g));

    let mut g = Grid::new(6, 1);
    assert_eq!(put_str(&mut g, 0, 0, THREE, default_style()), 3);
    g.resize(2, 1);
    assert!(verify_invariants(&g) && g.row_text(0) == "  ");
    // Blood clips the grid here.
    let mut g = Grid::new(2, 1);
    assert_eq!(put_str(&mut g, 0, 0, THREE, default_style()), 3);
    assert!(verify_invariants(&g) && g.row_text(0) == "  ");
}

#[test]
fn opentui_draw_sibling_helpers_and_lone_ri_agree_with_the_width_method() {
    let mut g = Grid::new(8, 2);
    assert_eq!(put_str(&mut g, 0, 0, "\u{1f1fa}!", default_style()), 2);
    assert_eq!(width_with("\u{1f1fa}!", WidthMethod::Unicode), 2);
    let heart = "\u{2764}\u{fe0f}";
    assert_eq!(put_str(&mut g, 0, 1, &heart[..3], default_style()), 1);
    assert_eq!(width_with(&heart[..3], WidthMethod::Unicode), 1);
    let kta = "\u{915}\u{94d}\u{924}";
    assert_eq!(put_str(&mut g, 0, 5, kta, default_style()), 2);
    let mut g = Grid::new(8, 1);
    put_str(&mut g, 0, 0, kta, default_style());
    assert_eq!([0, 1].map(|x| cell_width(&g, x, 0)), [2, 0]);
    let mut g = Grid::new(8, 1);
    g.width_method = WidthMethod::Wcwidth;
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    assert_eq!(g.put_fit(0, 0, 2, family, default_style()), 1);
    assert_eq!(cell_text(&g, 0, 0), "…");
    let mut g = Grid::new(4, 1);
    put_char(&mut g, 0, 0, '\u{1f1fa}', default_style());
    assert_eq!(cell_width(&g, 0, 0), 1);
}

#[test]
fn opentui_encode_explicit_pos_covers_wide_cjk_non_ascii_and_printing_through() {
    let mut g = Grid::new(6, 1);
    let mut e = Encoder::new(false);
    e.explicit_pos = true;
    put_str(&mut g, 0, 0, "中AéB", default_style());
    let mut out = vec![];
    diff(&mut g, &mut e, &mut out);
    assert_eq!(
        (count(&out, "\x1b[1;3HA"), count(&out, "\x1b[1;5HB")),
        (1, 1)
    );
    put_char(&mut g, 2, 0, '1', default_style());
    put_char(&mut g, 4, 0, '2', default_style());
    out.clear();
    diff(&mut g, &mut e, &mut out);
    assert_eq!(count(&out, "é"), 0);
}

#[test]
fn opentui_input_csi_0_u_leaves_kitty_inactive_and_unknown_dollar_does_not_leak_its_final_byte() {
    let f3 = k(KEY_F1 + 2, MOD_SHIFT);
    let got = all(b"\x1b[?0u\x1b[1;2R\x1b[?1u\x1b[1;2R\x1b[?0u\x1b[1;2R");
    assert_eq!((got.len(), got[1], got[5]), (6, f3, f3));
    assert!(unknown(&got[3]));
    let got = all(b"\x1b[99$q\x1b[0$y\x1b[10$p\x1b[80$|\x1b[7$");
    assert!(got.len() == 5 && got[..4].iter().all(unknown));
    assert_eq!(got[4], k(KEY_HOME, MOD_SHIFT));
}

#[test]
fn opentui_caps_inherited_term_program_is_cleared_and_the_runtime_applies_updates() {
    use WidthMethod::*;
    let ghostty = ("TERM_PROGRAM", "ghostty");
    let c = caps(&[("TERM", "screen-256color"), ("STY", "x"), ghostty]);
    assert_eq!(
        (c.kind, c.glyphs, c.rep),
        (Kind::Unknown, Glyphs::Block, false)
    );
    let inner = [&TMUX[..], &[ghostty, ("TERM_PROGRAM_VERSION", "4.0.0")]].concat();
    let c = caps(&inner);
    assert_eq!(
        (c.kind, c.glyphs, c.rep),
        (Kind::Unknown, Glyphs::Block, false)
    );
    assert_eq!(c.width_method, Wcwidth);
    let c = caps(&[("TERM", "alacritty"), ("TERM_PROGRAM", "kitty")]);
    assert_eq!(
        (c.kind, c.glyphs, c.width_method),
        (Kind::Unknown, Glyphs::Block, Wcwidth)
    );
    let c = caps(&[("TERM", "wezterm"), ("TERM_PROGRAM", "wezterm")]);
    assert_eq!((c.kind, c.glyphs), (Kind::WezTerm, Glyphs::Octant));

    let mut rt = runtime(&inner, 16, 4);
    assert_eq!(rt.grid.width_method, Wcwidth);
    rt.route(version(Kind::Tmux, 3, 6));
    assert_eq!(
        (rt.caps.width_method, rt.grid.width_method),
        (Unicode, Unicode)
    );

    let mut rt = runtime(&[("COLORTERM", "truecolor")], 16, 4);
    rt.route(mode(2027, 0));
    assert_eq!(rt.grid.width_method, Wcwidth);
    rt.route(version(Kind::Ghostty, 1, 3));
    rt.route(mode(2027, 1));
    assert_eq!(rt.grid.width_method, UnicodeWide);
    rt.route(version(Kind::VSCode, 1, 0));
    assert_eq!(rt.modes.kitty, 0);
    rt.route(version(Kind::Screen, 4, 9));
    assert_eq!(rt.caps.depth, Depth::C256);
    rt.route(Event::TrueColor);
    assert_eq!(rt.caps.depth, Depth::C256);

    let mut rt = runtime(&[("BLOOD_TERM_TRUECOLOR", "1")], 8, 2);
    rt.route(version(Kind::Screen, 4, 9));
    assert_eq!(rt.caps.depth, Depth::True);
}

#[test]
fn opentui_draw_no_zwj_and_cut_text_stay_strictly_bounded() {
    // Blood also copies three columns through `put_lanes`.
    let mut g = Grid::new(8, 1);
    g.width_method = WidthMethod::NoZwj;
    let text = "\u{2764}\u{fe0e}\u{200d}\u{1f525}";
    assert_eq!(put_str(&mut g, 0, 0, text, default_style()), 3);
    assert_eq!(
        (cell_width(&g, 0, 0), cell_text(&g, 0, 0).as_str()),
        (1, "\u{2764}\u{fe0e}")
    );
    assert_eq!(
        (cell_width(&g, 1, 0), cell_text(&g, 1, 0).as_str()),
        (2, "\u{1f525}")
    );
    let mut g = Grid::new(4, 1);
    let text = "e\u{301}\u{fe0f}";
    assert_eq!(put_str(&mut g, 0, 0, &text[..3], default_style()), 1);
}

#[test]
fn r4_caps_ignore_an_orphan_program_version_when_inferring_mux_identity() {
    use WidthMethod::*;
    let v = ("TERM_PROGRAM_VERSION", "3.6.0");
    let tmux = |more: &[(&'static str, &'static str)]| caps(&[&TMUX[..], &[v], more].concat());
    for more in [&[][..], &[("TERM_PROGRAM", "custom-term")]] {
        let c = tmux(more);
        assert_eq!(
            (c.kind, c.version, c.width_method),
            (Kind::Tmux, (0, 0), Wcwidth)
        );
    }
    let c = tmux(&[("TERM_PROGRAM", "tmux")]);
    assert_eq!(
        (c.kind, c.version, c.width_method),
        (Kind::Tmux, (3, 6), Unicode)
    );
    let ghostty = [
        ("TERM_PROGRAM", "ghostty"),
        ("TERM_PROGRAM_VERSION", "1.3.1"),
    ];
    let c = caps(&[&[XTERM, ("ZELLIJ", "0")][..], &ghostty].concat());
    assert_eq!(
        (c.kind, c.version, c.width_method),
        (Kind::Zellij, (0, 0), Wcwidth)
    );
}
