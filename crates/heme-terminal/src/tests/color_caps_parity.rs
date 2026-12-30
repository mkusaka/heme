//! `pkg/terminal/color_caps_parity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_caps_encoder::*;
#[allow(unused_imports)]
use crate::tests_clip::*;
#[allow(unused_imports)]
use crate::tests_decode::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_encode_parity::*;
#[allow(unused_imports)]
use crate::tests_encode::*;
#[allow(unused_imports)]
use crate::tests_exit_ir_audit::*;
#[allow(unused_imports)]
use crate::tests_exit_signal_r7::*;
#[allow(unused_imports)]
use crate::tests_grid_draw::*;
#[allow(unused_imports)]
use crate::tests_grid::*;
#[allow(unused_imports)]
use crate::tests_ground::*;
#[allow(unused_imports)]
use crate::tests_host_modes::*;
#[allow(unused_imports)]
use crate::tests_host::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_input_options::*;
#[allow(unused_imports)]
use crate::tests_input::*;
#[allow(unused_imports)]
use crate::tests_opentui_conformance::*;
#[allow(unused_imports)]
use crate::tests_palette::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_r12::*;
#[allow(unused_imports)]
use crate::tests_r7::*;
#[allow(unused_imports)]
use crate::tests_resize_reuse::*;
#[allow(unused_imports)]
use crate::tests_sanitize::*;
#[allow(unused_imports)]
use crate::tests_screen_r7::*;
#[allow(unused_imports)]
use crate::tests_screen::*;
#[allow(unused_imports)]
use crate::tests_scroll::*;
#[allow(unused_imports)]
use crate::tests_split_scrollback::*;
#[allow(unused_imports)]
use crate::tests_subcell::*;
#[allow(unused_imports)]
use crate::tests_torture::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

pub(crate) fn cap_test_text(buf: &Bytes) -> Str {
rt::text::from_utf8_lossy(buf)
}

pub(crate) fn cap_decode_one(raw: &[u8]) -> Event {
let mut d = decoder();
next_event(raw, &mut d, true)
}

#[test]
fn color_caps_parity_explicit_width_inference_cpr_pair_mux_gating_and_width_selection() {
rt::testing::check(|| {
assert!(term_explicit_width_supported("kitty", "0.40.0"));
assert!(!term_explicit_width_supported("kitty", "0.39.1"));
assert!(term_explicit_width_supported("xterm-kitty", "0.40.0"));
assert!(!term_explicit_width_supported("kitty-wrapper", "0.40.0"));
assert!(term_explicit_width_supported("foot", "1.21.0"));
assert!(term_explicit_width_supported("foot-direct", "1.21.0"));
assert!(!term_explicit_width_supported("footnote", "1.21.0"));
assert!(!term_explicit_width_supported("foot", "1.20.9"));
assert!(!term_explicit_width_supported("xterm", "1.21.0"));
assert!(term_scaled_text_supported("kitty", "0.40.0"));
assert!(!term_scaled_text_supported("kitty-wrapper", "0.40.0"));
assert!(!term_scaled_text_supported("foot", "1.21.0"));
// TERM_PROGRAM never infers OSC 66 support; only force_explicit_width: .Some(true) sets explicit_width.
let env_cases: [(Str, Str, Str); 9] = [(Str::lit("xterm-256color"), Str::lit("kitty"), Str::lit("0.40.1")), (Str::lit("xterm-kitty"), Str::lit("kitty"), Str::lit("0.40.1")), (Str::lit("xterm-256color"), Str::lit("xterm-kitty"), Str::lit("0.40.1")), (Str::lit("xterm-256color"), Str::lit("kitty"), Str::lit("0.39.1")), (Str::lit("xterm-256color"), Str::lit("foot"), Str::lit("1.21.0")), (Str::lit("foot"), Str::lit("foot"), Str::lit("1.21.0")), (Str::lit("xterm-256color"), Str::lit("foot-direct"), Str::lit("1.21.0")), (Str::lit("xterm-256color"), Str::lit("ghostty"), Str::lit("1.3.1")), (Str::lit("xterm-ghostty"), Str::lit("ghostty"), Str::lit("1.4.0"))];
let force_cases: [Option<bool>; 3] = [None, Some(false), Some(true)];
for row in env_cases.iter() {
let (term, prog, ver) = row;
for &force in force_cases.iter() {
let c = caps_from_term_env(&Env { term_name: rt::owned(&term), program: Some(rt::owned(&prog)), program_version: Some(rt::owned(&ver)), force_explicit_width: force, colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(c.explicit_width == matches!(force, Some(true)) && !c.scaled_text);
}
}
// Multiplexer presence gates explicit_width inference in public width methods.
let mut k_tmux = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_tmux: true, program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.40.1")), colorterm: Str::new(), glyph: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(k_tmux.mux, Mux::Tmux) && !k_tmux.explicit_width && !k_tmux.scaled_text);
assert!(!k_tmux.infer_explicit_width() && !k_tmux.explicit_width && !k_tmux.scaled_text);
assert!(!k_tmux.apply_term_width("kitty", "0.40.1") && !k_tmux.explicit_width);
let mut k_zj = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_zellij: true, program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.40.1")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(k_zj.mux, Mux::Zellij) && !k_zj.explicit_width && !k_zj.scaled_text);
// Outer non-Zellij TERM_PROGRAM is cleared when has_zellij overrides identity.
assert!(k_zj.term_name == "" && k_zj.term_version == "" && !k_zj.osc52);
assert!(!k_zj.infer_explicit_width() && !k_zj.apply_term_width("kitty", "0.40.1"));
// Zellij osc52 is consistently false whether TERM_PROGRAM is absent or explicitly "Zellij".
let zj_none = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_zellij: true, has_wt_session: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let zj_prog = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_zellij: true, has_wt_session: true, program: Some(Str::lit("Zellij")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(zj_none.mux, Mux::Zellij) && matches!(zj_prog.mux, Mux::Zellij) && !zj_none.osc52 && !zj_prog.osc52);
let mut k_scr = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_sty: true, program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.40.1")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(k_scr.mux, Mux::Screen) && !k_scr.explicit_width && !k_scr.scaled_text);
assert!(!k_scr.infer_explicit_width() && !k_scr.apply_term_width("kitty", "0.40.1"));
let k_tmux_forced = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_tmux: true, force_explicit_width: Some(true), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(k_tmux_forced.explicit_width && !k_tmux_forced.scaled_text);
let mut kforced = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.40.1")), force_explicit_width: Some(false), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(kforced.force_explicit_width == Some(false) && !kforced.explicit_width && !kforced.scaled_text);
// Explicit disable survives positive CPR width probe replies too.
assert!(kforced.apply_reply_raw(b"\x1b[7;11R"));
assert!(kforced.apply_reply_raw(b"\x1b[2;2R"));
assert!(kforced.apply_reply_raw(b"\x1b[2;3R"));
assert!(!kforced.explicit_width && !kforced.scaled_text);
assert!(!kforced.apply_explicit_width_cpr(2, 3));
// Clearing force_explicit_width after CPR arrived under .Some(false) restores measured (true, true).
kforced.force_explicit_width = None;
let _ = kforced.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 });
assert!(kforced.explicit_width_probed && kforced.explicit_width && kforced.scaled_text);
let kforced_on = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), force_explicit_width: Some(true), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(kforced_on.force_explicit_width == Some(true) && kforced_on.explicit_width && !kforced_on.scaled_text);
// Matching xterm TERM accepts TERM_PROGRAM; non-matching custom TERM ignores inherited TERM_PROGRAM (incl. Foot).
let match_xterm = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.45.0")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(match_xterm.notify, NotifyProto::Osc99));
let mut mismatch = caps_from_term_env(&Env { term_name: Str::lit("dumb-custom"), program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.45.1")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(mismatch.term_name == "" && mismatch.term_version == "");
assert!(mismatch.ver_major == 0 && mismatch.ver_minor == 0 && mismatch.ver_patch == 0);
assert!(!mismatch.explicit_width && !mismatch.infer_explicit_width() && matches!(mismatch.notify, NotifyProto::None));
let mismatch_foot = caps_from_term_env(&Env { term_name: Str::lit("dumb-custom"), program: Some(Str::lit("foot")), program_version: Some(Str::lit("1.21.0")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(mismatch_foot.kind, Kind::Unknown) && mismatch_foot.term_name == "" && !mismatch_foot.explicit_width);
// TERM=tmux-256color with inherited TERM_PROGRAM=screen resolves tmux, not GNU Screen.
let tmux_over_screen = caps_from_term_env(&Env { term_name: Str::lit("tmux-256color"), program: Some(Str::lit("screen")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(tmux_over_screen.mux, Mux::Tmux) && !tmux_over_screen.in_screen && tmux_over_screen.bce);
// TERM_PROGRAM="Windows Terminal" without WT_SESSION still resolves OSC 8, OSC 52, and Osc777.
let wt_prog_only = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("Windows Terminal")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(wt_prog_only.kind, Kind::WindowsTerminal) && wt_prog_only.osc8 && wt_prog_only.osc52 && matches!(wt_prog_only.notify, NotifyProto::Osc777));
// Leftover TERM_PROGRAM_VERSION without TERM_PROGRAM does not pair with TERM.
let orphan_ver = caps_from_term_env(&Env { term_name: Str::lit("foot"), program_version: Some(Str::lit("1.21.0")), colorterm: Str::new(), glyph: None, program: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!orphan_ver.explicit_width && orphan_ver.term_version == "");
let mut cpr = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!cpr.apply_explicit_width_cpr(1, 2));
assert!(!cpr.apply_explicit_width_cpr(2, 65535) && !cpr.explicit_width_probed);
assert!(!cpr.explicit_width && !cpr.scaled_text);
assert!(cpr.apply_explicit_width_cpr(2, 2) && cpr.explicit_width && !cpr.scaled_text);
assert!(cpr.apply_explicit_width_cpr(2, 3) && cpr.explicit_width && cpr.scaled_text);
assert!(cpr.apply_explicit_width_cpr(2, 2) && cpr.explicit_width && !cpr.scaled_text);
let mut pair = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(pair.apply_explicit_width_cpr(2, 3) && pair.explicit_width && pair.scaled_text);
assert!(!pair.apply_explicit_width_cpr(2, 3));
let mut tw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tw.apply_term_width("kitty", "0.40.1") && tw.explicit_width && tw.scaled_text);
assert!(!tw.apply_term_width("kitty", "0.40.1"));
let mut infer = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
infer.term_name = Str::lit("foot");
infer.term_version = Str::lit("1.21.0");
assert!(infer.infer_explicit_width() && infer.explicit_width && !infer.scaled_text);
// Measured CPR result takes precedence over subsequent public infer_explicit_width() and XTVERSION.
let mut probed_w = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.40.1")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(probed_w.infer_explicit_width() && probed_w.explicit_width && probed_w.scaled_text);
assert!(probed_w.apply_explicit_width_cpr(2, 2) && probed_w.explicit_width && !probed_w.scaled_text);
assert!(!probed_w.infer_explicit_width() && probed_w.explicit_width && !probed_w.scaled_text);
let mut neg_cpr = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.40.1")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(neg_cpr.infer_explicit_width() && neg_cpr.explicit_width && neg_cpr.scaled_text);
assert!(neg_cpr.apply_reply_raw(b"\x1b[7;11R"));
assert!(neg_cpr.apply_reply_raw(b"\x1b[2;1R"));
assert!(neg_cpr.apply_reply_raw(b"\x1b[2;1R"));
assert!(!neg_cpr.explicit_width && !neg_cpr.scaled_text);
let _ = neg_cpr.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\");
assert!(!neg_cpr.explicit_width && !neg_cpr.scaled_text);
// Pre-setting explicit_width_probed suppresses XTVERSION inference until the CPR pair arrives.
let mut pending_cpr = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
pending_cpr.explicit_width_probed = true;
assert!(pending_cpr.apply_reply_raw(b"\x1b[7;11R"));
assert!(pending_cpr.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\") && !pending_cpr.explicit_width && !pending_cpr.scaled_text);
assert!(pending_cpr.apply_reply_raw(b"\x1b[2;2R"));
assert!(pending_cpr.apply_reply_raw(b"\x1b[2;3R") && pending_cpr.explicit_width && pending_cpr.scaled_text);
infer.force_width = Some(heme_ui_tokens::WidthMethod::Wcwidth);
assert!(infer.select_width_method() == heme_ui_tokens::WidthMethod::Wcwidth);
Ok(())
});
}

#[test]
fn color_caps_parity_environment_overrides_opentui_variables_and_remote_env_isolation() {
rt::testing::check(|| {
assert!(is_override_disabled("0") && is_override_disabled("false") && is_override_disabled("OFF") && is_override_disabled("none"));
assert!(!is_override_disabled("1") && !is_override_disabled("auto"));
assert!(is_override_enabled("1") && is_override_enabled("true") && is_override_enabled("ON"));
assert!(!is_override_enabled("0") && !is_override_enabled("auto"));
let mut n9 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), notification_protocol: Some(Str::lit("osc9")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(n9.notify, NotifyProto::Osc9) && n9.has_notifications() && n9.notify_override == Some(NotifyProto::Osc9));
let _ = n9.apply_reply_raw(b"\x1bP>|ghostty 1.3.1\x1b\\");
assert!(matches!(n9.notify, NotifyProto::Osc9));
let mut ndis = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), notification_protocol: Some(Str::lit("none")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(ndis.notify_override == Some(NotifyProto::None) && !ndis.has_notifications() && matches!(ndis.notify, NotifyProto::None));
assert!(ndis.apply_reply_raw(b"\x1b]99;i=opentui-notifications:p=?;p=title,body\x1b\\"));
assert!(matches!(ndis.notify, NotifyProto::None) && !ndis.has_notifications() && ndis.notify_queried && matches!(ndis.probed_notify, NotifyProto::Osc99));
// Clearing notify_override restores OSC 99 measured while the override was active.
ndis.notify_override = None;
let _ = ndis.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 });
assert!(matches!(ndis.notify, NotifyProto::Osc99) && ndis.has_notifications());
let noff = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("kitty")), notifications: Some(Str::lit("0")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, term_features: None, vte_version: None });
assert!(noff.notify_override == Some(NotifyProto::None) && !noff.has_notifications() && matches!(noff.notify, NotifyProto::None));
let mut gfx = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), graphics: Some(Str::lit("0")), image_protocol: Some(Str::lit("kitty")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(gfx.graphics_disabled && matches!(gfx.image_protocol, ImageProtocol::Kitty));
let gfx_none = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), graphics: Some(Str::lit("NONE")), image_protocol: Some(Str::lit("unknown-proto")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(gfx_none.graphics_disabled && matches!(gfx_none.image_protocol, ImageProtocol::Auto));
assert!(gfx.apply_reply_raw(b"\x1b[?62;4c"));
assert!(!gfx.apply_reply_raw(b"\x1b_Gi=31337;OK\x1b\\"));
assert!(!gfx.sixel && !gfx.kitty_graphics && gfx.reply_settled);
assert!(matches!(gfx.resolve_image_protocol(), ImageProtocol::Blocks));
let vte = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), vte_version: Some(Str::lit("5202")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None });
assert!(vte.osc8);
let vte_old = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), vte_version: Some(Str::lit("5201")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None });
assert!(!vte_old.osc8);
let vte_edge = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), vte_version: Some(Str::lit("4294967296")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None });
assert!(vte_edge.osc8);
let vte_huge = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), vte_version: Some(Str::lit("99999999999999999999999")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None });
assert!(vte_huge.osc8);
let feat = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), term_features: Some(Str::lit("T2NoH")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, vte_version: None });
assert!(matches!(feat.notify, NotifyProto::Osc9) && feat.has_notifications());
assert!(matches!(term_name_notify_protocol("MyApple_Terminal"), NotifyProto::Osc9));
assert!(matches!(term_name_notify_protocol("custom Terminal.app host"), NotifyProto::Osc9));
assert!(matches!(term_name_notify_protocol("APPLE_TERMINAL"), NotifyProto::Osc9));
assert!(matches!(term_name_notify_protocol("WezTerm"), NotifyProto::Osc777));
assert!(matches!(term_name_notify_protocol("foot"), NotifyProto::Osc99));
assert!(matches!(term_name_notify_protocol("footnote"), NotifyProto::None));
assert!(matches!(term_name_notify_protocol("blink"), NotifyProto::Osc777));
assert!(matches!(term_name_notify_protocol("blinker"), NotifyProto::None));
assert!(!term_name_is_hyperlink("footnote") && !term_name_is_osc52("footnote"));
assert!(!term_name_is_osc52("chariot") && !term_name_is_osc52("widescreen"));
assert!(term_name_is_hyperlink("mintty") && term_name_is_hyperlink("zed") && term_name_is_hyperlink("vscode"));
assert!(term_name_is_osc52("mintty") && term_name_is_osc52("zed") && term_name_is_osc52("vscode"));
// Pure caps_from_remote_env_snapshot drops local identity markers without std.sys.Env.
let rem_pure_plain = caps_from_remote_env_snapshot(&Env { term_name: Str::lit("screen-256color"), glyph: Some(Str::lit("ascii")), has_zellij: true, program: Some(Str::lit("kitty")), program_version: Some(Str::lit("0.40.1")), has_wt_session: true, has_vhs: true, has_vte: true, has_xterm: true, has_konsole: true, has_termux: true, has_alacritty: true, vte_version: Some(Str::lit("7600")), term_features: Some(Str::lit("T2NoH")), colorterm: Str::new(), no_color: false, has_tmux: false, has_sty: false, remote: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None });
assert!(rem_pure_plain.remote && rem_pure_plain.in_screen && matches!(rem_pure_plain.mux, Mux::Screen) && !rem_pure_plain.bce);
assert!(rem_pure_plain.color == ColorDepth::C256 && rem_pure_plain.glyphs == Glyphs::Block && !rem_pure_plain.glyph_override);
assert!(rem_pure_plain.term_name == "" && rem_pure_plain.term_version == "");
assert!(!rem_pure_plain.osc8 && matches!(rem_pure_plain.notify, NotifyProto::None) && !rem_pure_plain.has_notifications());
assert!(!rem_pure_plain.explicit_width && !rem_pure_plain.scaled_text && !rem_pure_plain.env_wcwidth_hint);
// Remote snapshot with TERM=screen-256color + has_tmux: true avoids GNU Screen misclassification.
let rem_tmux_screen = caps_from_remote_env_snapshot(&Env { term_name: Str::lit("screen-256color"), colorterm: Str::lit("truecolor"), has_tmux: true, glyph: None, program: None, program_version: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(rem_tmux_screen.remote && !rem_tmux_screen.in_screen && matches!(rem_tmux_screen.mux, Mux::None));
assert!(rem_tmux_screen.bce && rem_tmux_screen.color == ColorDepth::Truecolor);
let rem_pure_ov = caps_from_remote_env_snapshot(&Env { term_name: Str::lit("xterm-256color"), graphics: Some(Str::lit("false")), image_protocol: Some(Str::lit("kitty")), notification_protocol: Some(Str::lit("osc9")), notifications: Some(Str::lit("1")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, term_features: None, vte_version: None });
assert!(rem_pure_ov.remote && rem_pure_ov.graphics_disabled && matches!(rem_pure_ov.image_protocol, ImageProtocol::Kitty));
assert!(matches!(rem_pure_ov.notify, NotifyProto::Osc9) && rem_pure_ov.has_notifications());
{
let _layer_3 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("TERM", "xterm-256color");
rt::sys::env::Test::set("OPENTUI_FORCE_TRUECOLOR", "1");
rt::sys::env::Test::set("OPENTUI_FORCE_EXPLICIT_WIDTH", "1");
rt::sys::env::Test::set("OPENTUI_GRAPHICS", "0");
rt::sys::env::Test::set("OPENTUI_IMAGE_PROTOCOL", "sixel");
rt::sys::env::Test::set("OPENTUI_NOTIFICATION_PROTOCOL", "osc777");
rt::sys::env::Test::set("OPENTUI_NOTIFICATIONS", "1");
rt::sys::env::Test::set("OPENTUI_FORCE_WCWIDTH", "1");
let on = caps_from_env();
assert!(on.color == ColorDepth::Truecolor);
assert!(on.explicit_width && on.force_explicit_width == Some(true));
assert!(on.graphics_disabled && matches!(on.image_protocol, ImageProtocol::Sixel));
assert!(matches!(on.notify, NotifyProto::Osc777) && on.has_notifications());
assert!(on.force_width == Some(heme_ui_tokens::WidthMethod::Wcwidth) && on.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
// OPENTUI_FORCE_EXPLICIT_WIDTH uses strict tri-state parsing.
rt::sys::env::Test::set("OPENTUI_FORCE_EXPLICIT_WIDTH", "auto");
assert!(matches!(caps_from_env().force_explicit_width, None));
rt::sys::env::Test::set("OPENTUI_FORCE_EXPLICIT_WIDTH", "");
assert!(matches!(caps_from_env().force_explicit_width, None));
rt::sys::env::Test::set("OPENTUI_FORCE_EXPLICIT_WIDTH", "none");
assert!(caps_from_env().force_explicit_width == Some(false));
rt::sys::env::Test::set("OPENTUI_FORCE_EXPLICIT_WIDTH", "on");
assert!(caps_from_env().force_explicit_width == Some(true));
// Pure snapshot ignores ambient process OPENTUI_* vars.
let iso = caps_from_remote_env_snapshot(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(iso.remote && !iso.graphics_disabled && matches!(iso.image_protocol, ImageProtocol::Auto));
assert!(matches!(iso.notify, NotifyProto::None) && !iso.explicit_width);
rt::sys::env::Test::unset("OPENTUI_FORCE_TRUECOLOR");
rt::sys::env::Test::unset("OPENTUI_FORCE_EXPLICIT_WIDTH");
rt::sys::env::Test::unset("OPENTUI_GRAPHICS");
rt::sys::env::Test::unset("OPENTUI_IMAGE_PROTOCOL");
rt::sys::env::Test::unset("OPENTUI_NOTIFICATION_PROTOCOL");
rt::sys::env::Test::unset("OPENTUI_NOTIFICATIONS");
rt::sys::env::Test::unset("OPENTUI_FORCE_WCWIDTH");
rt::sys::env::Test::set("TERM", "screen-256color");
rt::sys::env::Test::set("SSH_CONNECTION", "10.0.0.1 54321 10.0.0.2 22");
rt::sys::env::Test::set("BLOOD_TERM_GLYPHS", "ascii");
rt::sys::env::Test::set("ZELLIJ", "1");
rt::sys::env::Test::set("TERM_PROGRAM", "kitty");
rt::sys::env::Test::set("TERM_PROGRAM_VERSION", "0.40.1");
rt::sys::env::Test::set("WT_SESSION", "1");
rt::sys::env::Test::set("VTE_VERSION", "7600");
rt::sys::env::Test::set("TERM_FEATURES", "T2NoH");
let ssh_auto = caps_from_env();
let ssh_explicit = caps_from_remote_env();
assert!(ssh_auto.remote && ssh_explicit.remote);
assert!(ssh_auto.glyphs == Glyphs::Ascii && ssh_auto.glyph_override && !ssh_auto.in_screen);
assert!(ssh_auto.color == ColorDepth::C256 && !ssh_auto.osc8 && matches!(ssh_auto.notify, NotifyProto::None) && ssh_auto.term_name == "");
assert!(ssh_explicit.in_screen == rem_pure_plain.in_screen && ssh_explicit.mux == rem_pure_plain.mux);
assert!(ssh_explicit.glyphs == rem_pure_plain.glyphs && !ssh_explicit.glyph_override);
assert!(ssh_explicit.color == ColorDepth::C256 && !ssh_explicit.osc8 && matches!(ssh_explicit.notify, NotifyProto::None));
assert!(ssh_explicit.term_name == "" && ssh_explicit.term_version == "");
rt::sys::env::Test::unset("SSH_CONNECTION");
rt::sys::env::Test::unset("BLOOD_TERM_GLYPHS");
rt::sys::env::Test::unset("ZELLIJ");
rt::sys::env::Test::unset("TERM_PROGRAM");
rt::sys::env::Test::unset("TERM_PROGRAM_VERSION");
rt::sys::env::Test::unset("WT_SESSION");
rt::sys::env::Test::unset("VTE_VERSION");
rt::sys::env::Test::unset("TERM_FEATURES");
rt::sys::env::Test::set("TERM", "xterm-256color");
rt::sys::env::Test::set("OPENTUI_FORCE_EXPLICIT_WIDTH", "false");
rt::sys::env::Test::set("OPENTUI_NOTIFICATION_PROTOCOL", "none");
rt::sys::env::Test::set("OPENTUI_NOTIFICATIONS", "0");
let off = caps_from_env();
assert!(off.force_explicit_width == Some(false) && !off.explicit_width);
assert!(off.notify_override == Some(NotifyProto::None) && !off.has_notifications() && matches!(off.notify, NotifyProto::None));
rt::sys::env::Test::unset("OPENTUI_FORCE_EXPLICIT_WIDTH");
rt::sys::env::Test::unset("OPENTUI_NOTIFICATION_PROTOCOL");
rt::sys::env::Test::unset("OPENTUI_NOTIFICATIONS");
rt::sys::env::Test::unset("TERM");
Ok(())
}
});
}

#[test]
fn color_caps_parity_unified_xtversion_via_decoder_and_raw_version_validators_and_same_settled_re_sync() {
rt::testing::check(|| {
// Foot: decoded wire event and raw reply agree on Osc99 notifications and semver Sixel >= 1.2.0.
let f_wire = *b"\x1bP>|foot(1.2.0)\x1b\\";
let mut f_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(f_ev.apply_event(cap_decode_one(&f_wire)));
let mut f_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(f_raw.apply_reply_raw(&f_wire));
assert!(matches!(f_ev.notify, NotifyProto::Osc99) && matches!(f_raw.notify, NotifyProto::Osc99));
assert!(f_ev.sixel && f_raw.sixel && f_ev.color == ColorDepth::Truecolor && f_raw.color == ColorDepth::Truecolor);
let f_old_wire = *b"\x1bP>|foot(1.1.9)\x1b\\";
let mut f_old_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = f_old_ev.apply_event(cap_decode_one(&f_old_wire));
let mut f_old_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = f_old_raw.apply_reply_raw(&f_old_wire);
assert!(!f_old_ev.sixel && !f_old_raw.sixel && matches!(f_old_ev.notify, NotifyProto::Osc99) && matches!(f_old_raw.notify, NotifyProto::Osc99));
// Foot prerelease and semver negatives (2-part, bad git suffix, non-hex git rev).
let f_rc_wire = *b"\x1bP>|foot(1.2.0-rc1)\x1b\\";
let mut f_rc = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(f_rc.apply_reply_raw(&f_rc_wire) && !f_rc.sixel && f_rc.term_version == "1.2.0-rc1");
assert!(!f_rc.apply_event(cap_decode_one(&f_rc_wire)) && !f_rc.sixel && f_rc.term_version == "1.2.0-rc1");
assert!(!cap_semantic_version_at_least(b"1.2", 1, 2));
assert!(!cap_semantic_version_at_least(b"1.2.0-rc1", 1, 2));
assert!(!cap_semantic_version_at_least(b"1.2.0-3-x123", 1, 2));
assert!(!cap_semantic_version_at_least(b"1.2.0-3-gzzzz", 1, 2));
assert!(cap_semantic_version_at_least(b"1.2.0-3-gabcdef01", 1, 2));
// WezTerm build date validator positive & negative edge cases (leap year, month/day/time/hash bounds).
assert!(cap_wezterm_build_at_least(b"20200620-000000-01234567", 20200620));
assert!(cap_wezterm_build_at_least(b"20240229-235959-abcdef01", 20200620));
assert!(!cap_wezterm_build_at_least(b"20200619-110809-5046fc22", 20200620));
assert!(!cap_wezterm_build_at_least(b"20230229-110809-5046fc22", 20200620));
assert!(!cap_wezterm_build_at_least(b"20241301-110809-5046fc22", 20200620));
assert!(!cap_wezterm_build_at_least(b"20240203-240000-5046fc22", 20200620));
assert!(!cap_wezterm_build_at_least(b"20240203-110809-5046zzzz", 20200620));
assert!(!cap_wezterm_build_at_least(b"202402-110809-5046fc22", 20200620));
// WezTerm: raw followed by decoded event preserves build date and sixel; event-only avoids "65535.0.0".
let wz_wire = *b"\x1bP>|WezTerm 20240203-110809-5046fc22\x1b\\";
let mut wz_cross = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(wz_cross.apply_reply_raw(&wz_wire) && wz_cross.sixel && wz_cross.term_version == "20240203-110809-5046fc22");
assert!(!wz_cross.apply_event(cap_decode_one(&wz_wire)) && wz_cross.sixel && wz_cross.term_version == "20240203-110809-5046fc22");
let mut wz_ev_only = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = wz_ev_only.apply_event(cap_decode_one(&wz_wire));
assert!(matches!(wz_ev_only.kind, Kind::WezTerm) && wz_ev_only.term_version == "");
// Non-WezTerm with major == 65535 still keeps its formatted version string.
let mut xt_max = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = xt_max.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 65535, minor: 0, patch: 0 });
assert_eq!(&*xt_max.term_version, "65535.0.0");
// Tokenizer parity on multiword fallback, trailing extra parens, and unclosed paren.
let wz_nightly_wire = *b"\x1bP>|WezTerm nightly 20240203\x1b\\";
let mut wz_n_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = wz_n_ev.apply_event(cap_decode_one(&wz_nightly_wire));
let mut wz_n_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = wz_n_raw.apply_reply_raw(&wz_nightly_wire);
assert!(matches!(wz_n_ev.kind, Kind::WezTerm) && matches!(wz_n_raw.kind, Kind::WezTerm) && wz_n_ev.rep && wz_n_raw.rep);
let k_foo_wire = *b"\x1bP>|kitty foo(1.0)\x1b\\";
let mut k_foo_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = k_foo_ev.apply_event(cap_decode_one(&k_foo_wire));
let mut k_foo_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = k_foo_raw.apply_reply_raw(&k_foo_wire);
assert!(matches!(k_foo_ev.kind, Kind::Kitty) && matches!(k_foo_raw.kind, Kind::Kitty));
assert!(k_foo_ev.ver_major == 0 && k_foo_raw.ver_major == 0 && !k_foo_ev.explicit_width && !k_foo_raw.explicit_width);
let k_extra_wire = *b"\x1bP>|kitty 0.40.1 (x)\x1b\\";
let mut k_extra_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = k_extra_ev.apply_event(cap_decode_one(&k_extra_wire));
let mut k_extra_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = k_extra_raw.apply_reply_raw(&k_extra_wire);
assert!(k_extra_ev.ver_minor == 40 && k_extra_raw.ver_minor == 40);
assert!(k_extra_ev.explicit_width && k_extra_raw.explicit_width && k_extra_ev.scaled_text && k_extra_raw.scaled_text);
assert!(!k_extra_raw.apply_event(cap_decode_one(&k_extra_wire)));
let tm_extra_wire = *b"\x1bP>|tmux 3.7 (x)\x1b\\";
let mut tm_extra_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tm_extra_ev.apply_event(cap_decode_one(&tm_extra_wire)));
let mut tm_extra_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tm_extra_raw.apply_reply_raw(&tm_extra_wire));
assert!(matches!(tm_extra_ev.kind, Kind::Tmux));
assert!(matches!(tm_extra_ev.mux, Mux::Tmux));
assert_eq!(tm_extra_ev.ver_major, 3);
assert_eq!(tm_extra_ev.ver_minor, 7);
assert!(matches!(tm_extra_raw.kind, Kind::Tmux));
assert!(matches!(tm_extra_raw.mux, Mux::Tmux));
assert_eq!(tm_extra_raw.ver_major, 3);
assert_eq!(tm_extra_raw.ver_minor, 7);
assert_eq!(&*tm_extra_raw.term_version, "3.7");
assert!(!tm_extra_raw.apply_event(cap_decode_one(&tm_extra_wire)));
assert!(tm_extra_ev.width_method == heme_ui_tokens::WidthMethod::Unicode);
assert!(tm_extra_raw.width_method == heme_ui_tokens::WidthMethod::Unicode);
let tm_nover_wire = *b"\x1bP>|tmux \x1b\\";
let mut tm_nover = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tm_nover.apply_reply_raw(&tm_nover_wire) && matches!(tm_nover.kind, Kind::Tmux) && tm_nover.term_version == "");
assert!(!tm_nover.apply_event(cap_decode_one(&tm_nover_wire)) && tm_nover.term_version == "");
let k_open_wire = *b"\x1bP>|kitty(0.40.1\x1b\\";
let mut k_open_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = k_open_ev.apply_event(cap_decode_one(&k_open_wire));
let mut k_open_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = k_open_raw.apply_reply_raw(&k_open_wire);
assert!(k_open_ev.ver_minor == 40 && k_open_raw.ver_minor == 40 && k_open_ev.explicit_width && k_open_raw.explicit_width);
// iTerm.app promotes to Truecolor on both paths and preserves raw term_name across raw -> event -> raw.
let it_wire = *b"\x1bP>|iTerm.app(3.5.0)\x1b\\";
let mut it_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = it_ev.apply_event(cap_decode_one(&it_wire));
let mut it_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(it_raw.apply_reply_raw(&it_wire) && it_raw.term_name == "iTerm.app" && it_raw.color == ColorDepth::Truecolor);
assert!(matches!(it_ev.kind, Kind::ITerm2) && it_ev.color == ColorDepth::Truecolor);
assert!(!it_raw.apply_event(cap_decode_one(&it_wire)) && it_raw.term_name == "iTerm.app");
assert!(!it_raw.apply_reply_raw(&it_wire));
// libghostty retains width/octant identity without auto-promoting truecolor or kitty_graphics.
let mut lg_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(lg_raw.apply_reply_raw(b"\x1bP>|libghostty(0.1.0)\x1b\\"));
assert!(matches!(lg_raw.kind, Kind::Libghostty) && lg_raw.color == ColorDepth::C256 && !lg_raw.kitty_graphics);
assert!(lg_raw.glyphs == Glyphs::Octant && lg_raw.width_method == heme_ui_tokens::WidthMethod::UnicodeWide);
// Vte hyperlink thresholds: 5000, 5201, 5202, 7600, 0.52.1, 0.52.2, 1.0.0 on both paths, plus VTE(99).
let vte_cases: [(&[u8], bool); 7] = [(&b"\x1bP>|VTE(5000)\x1b\\"[..], false), (&b"\x1bP>|VTE(5201)\x1b\\"[..], false), (&b"\x1bP>|VTE(5202)\x1b\\"[..], true), (&b"\x1bP>|VTE(7600)\x1b\\"[..], true), (&b"\x1bP>|VTE(0.52.1)\x1b\\"[..], false), (&b"\x1bP>|VTE(0.52.2)\x1b\\"[..], true), (&b"\x1bP>|VTE(1.0.0)\x1b\\"[..], true)];
for &tc_row in vte_cases.iter() {
let (wire, want_h) = tc_row;
let mut c_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = c_ev.apply_event(cap_decode_one(wire));
let mut c_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = c_raw.apply_reply_raw(wire);
assert!(c_ev.osc8 == want_h && c_raw.osc8 == want_h && matches!(c_ev.notify, NotifyProto::Osc777) && matches!(c_raw.notify, NotifyProto::Osc777));
}
let mut vte99 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(vte99.apply_reply_raw(b"\x1bP>|VTE(99)\x1b\\") && !vte99.osc8);
assert!(!vte99.apply_event(cap_decode_one(b"\x1bP>|VTE(99)\x1b\\")) && !vte99.osc8);
// Rxvt, AppleTerminal, Kitty bracketed_paste, and Windows Terminal without parens.
let mut rx_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = rx_raw.apply_reply_raw(b"\x1bP>|rxvt(9.31.0)\x1b\\");
let mut ap_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = ap_raw.apply_reply_raw(b"\x1bP>|Apple_Terminal(453)\x1b\\");
assert!(matches!(rx_raw.notify, NotifyProto::Osc777) && matches!(ap_raw.notify, NotifyProto::Osc9));
let mut kb_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
kb_raw.bracketed_paste = false;
assert!(kb_raw.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\") && kb_raw.bracketed_paste);
let mut kb_q = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = kb_q.apply_event(Event::Mode { mode: 2004, value: 4 });
let _ = kb_q.apply_event(Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 1 });
assert!(!kb_q.bracketed_paste);
let mut wt_sp = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(wt_sp.apply_reply_raw(b"\x1bP>|Windows Terminal 1.20.0\x1b\\"));
assert!(matches!(wt_sp.kind, Kind::WindowsTerminal) && wt_sp.term_name == "Windows Terminal" && wt_sp.term_version == "1.20.0");
// Bidirectional override reconciliation on both fresh raw and settled XTVERSION replays.
let mut rs = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), force_hyperlink: Some(false), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = rs.apply_event(Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 1 });
assert!(!rs.osc8 && rs.explicit_width && rs.kitty_graphics && matches!(rs.notify, NotifyProto::Osc99));
rs.force_hyperlink = None;
rs.force_width = Some(heme_ui_tokens::WidthMethod::Wcwidth);
rs.force_explicit_width = Some(false);
rs.graphics_disabled = true;
rs.notify_override = Some(NotifyProto::Osc9);
assert!(rs.apply_event(Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 1 }));
assert!(rs.osc8 && rs.width_method == heme_ui_tokens::WidthMethod::Wcwidth && !rs.explicit_width && !rs.scaled_text);
assert!(!rs.kitty_graphics && matches!(rs.notify, NotifyProto::Osc9));
// Clearing overrides restores Kitty graphics, Osc99 notifications, explicit_width, and width_method.
rs.force_width = None;
rs.force_explicit_width = None;
rs.graphics_disabled = false;
rs.notify_override = None;
assert!(rs.apply_event(Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 1 }));
assert!(rs.explicit_width && rs.scaled_text && rs.kitty_graphics && matches!(rs.notify, NotifyProto::Osc99) && rs.width_method == heme_ui_tokens::WidthMethod::Unicode);
// force_explicit_width = .Some(false) clears flags on raw XTVERSION; .Some(true) overrides negative CPR.
let mut ew_ov = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(ew_ov.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\") && ew_ov.explicit_width && ew_ov.scaled_text);
ew_ov.force_explicit_width = Some(false);
assert!(ew_ov.apply_reply_raw(b"\x1bP>|foot(1.21.0)\x1b\\") && !ew_ov.explicit_width && !ew_ov.scaled_text);
let mut cpr_ov = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(cpr_ov.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\") && cpr_ov.explicit_width && cpr_ov.scaled_text);
assert!(cpr_ov.apply_explicit_width_cpr(1, 1) && cpr_ov.explicit_width_probed && !cpr_ov.explicit_width);
cpr_ov.force_explicit_width = Some(true);
assert!(cpr_ov.apply_reply_raw(b"\x1bP>|XTerm(390)\x1b\\") && cpr_ov.explicit_width);
// Clearing force_explicit_width restores negative CPR (false) and positive CPR (true, true).
cpr_ov.force_explicit_width = None;
assert!(cpr_ov.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 }) && !cpr_ov.explicit_width);
let mut pos_cpr_ov = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(pos_cpr_ov.apply_explicit_width_cpr(2, 3) && pos_cpr_ov.explicit_width && pos_cpr_ov.scaled_text);
assert!(pos_cpr_ov.apply_reply_raw(b"\x1bP>|XTerm(390)\x1b\\"));
pos_cpr_ov.force_explicit_width = Some(false);
assert!(pos_cpr_ov.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 }));
assert!(!pos_cpr_ov.explicit_width && !pos_cpr_ov.scaled_text);
pos_cpr_ov.force_explicit_width = None;
assert!(pos_cpr_ov.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 }));
assert!(pos_cpr_ov.explicit_width && pos_cpr_ov.scaled_text);
// Clearing notify_override restores queried OSC 99; force_truecolor and glyph_override reconcile bidirectionally.
let mut qn_ov = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(qn_ov.apply_reply_raw(b"\x1b]99;i=opentui-notifications:p=?;p=title,body\x1b\\") && matches!(qn_ov.notify, NotifyProto::Osc99));
assert!(qn_ov.apply_reply_raw(b"\x1bP>|XTerm(390)\x1b\\") && matches!(qn_ov.notify, NotifyProto::Osc99));
qn_ov.notify_override = Some(NotifyProto::Osc9);
let _ = qn_ov.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 });
assert!(matches!(qn_ov.notify, NotifyProto::Osc9));
qn_ov.notify_override = None;
let _ = qn_ov.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 });
assert!(matches!(qn_ov.notify, NotifyProto::Osc99));
let mut scr_tc = caps_from_term_env(&Env { term_name: Str::lit("screen-256color"), has_sty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(scr_tc.apply_reply_raw(b"\x1bP>|screen 4.9.0\x1b\\") && scr_tc.color == ColorDepth::C256);
scr_tc.force_truecolor = true;
assert!(scr_tc.apply_event(Event::TermVersion { kind: Kind::Screen, major: 4, minor: 9, patch: 0 }) && scr_tc.color == ColorDepth::Truecolor);
scr_tc.force_truecolor = false;
assert!(scr_tc.apply_event(Event::TermVersion { kind: Kind::Screen, major: 4, minor: 9, patch: 0 }) && scr_tc.color == ColorDepth::C256);
let mut gl_ov = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), glyph: Some(Str::lit("ascii")), colorterm: Str::new(), program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = gl_ov.apply_event(Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 1 });
assert!(gl_ov.glyphs == Glyphs::Ascii && gl_ov.glyph_override);
gl_ov.glyph_override = false;
assert!(gl_ov.apply_event(Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 1 }) && gl_ov.glyphs == Glyphs::Octant);
Ok(())
});
}

#[test]
fn color_caps_parity_utf_8_boundary_truncation_2_3_4_byte_padded_versions_and_hazard_rejection() {
rt::testing::check(|| {
// 2-byte UTF-8: 21 copies of ("\u{00e9}a", 3 bytes) = 63 bytes.
let mut huge2 = Bytes::with_capacity(256);
rt::push_bytes(&mut huge2, "\u{1b}P>|".as_bytes());
let mut want2 = Bytes::with_capacity(64);
for idx in 0u64..30 {
rt::push_bytes(&mut huge2, "\u{00e9}a".as_bytes());
if idx < 21 {
rt::push_bytes(&mut want2, "\u{00e9}a".as_bytes());
}
}
rt::push_bytes(&mut huge2, "ZZZZ(".as_bytes());
for _ in 0u64..25 {
rt::push_bytes(&mut huge2, "\u{00e9}1".as_bytes());
}
rt::push_bytes(&mut huge2, ")\u{1b}\\".as_bytes());
let mut cap2 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(cap2.apply_reply_raw(&huge2));
assert!(cap2.term_name.len() == 63 && cap2.term_name == cap_test_text(&want2) && cap2.term_version.len() == 63);
// 3-byte UTF-8 ("U+4E2D", 3 bytes each): 21 scalars = 63 bytes (never splits 22nd scalar at byte 64).
let mut huge3 = Bytes::with_capacity(128);
rt::push_bytes(&mut huge3, "\u{1b}P>|".as_bytes());
for _ in 0u64..25 {
rt::push_bytes(&mut huge3, "\u{4e2d}".as_bytes());
}
rt::push_bytes(&mut huge3, "(1.0)\u{1b}\\".as_bytes());
let mut cap3 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(cap3.apply_reply_raw(&huge3) && cap3.term_name.len() == 63);
// 4-byte UTF-8 ("U+1F600", 4 bytes each): prefix 'a' + 15 emojis = 61 bytes (never splits 16th emoji at byte 64).
let mut huge4 = Bytes::with_capacity(128);
rt::push_bytes(&mut huge4, "\u{1b}P>|a".as_bytes());
for _ in 0u64..18 {
rt::push_bytes(&mut huge4, "\u{1f600}".as_bytes());
}
rt::push_bytes(&mut huge4, "(1.0)\u{1b}\\".as_bytes());
let mut cap4 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(cap4.apply_reply_raw(&huge4) && cap4.term_name.len() == 61);
// Numeric parsing runs before 64-byte truncation for tmux, Kitty, VTE, and Foot (raw -> event -> raw).
let mut tm_zeros = Bytes::with_capacity(96);
rt::push_bytes(&mut tm_zeros, "\u{1b}P>|tmux ".as_bytes());
for _ in 0u64..63 {
rt::push_byte(&mut tm_zeros, b'0');
}
rt::push_bytes(&mut tm_zeros, "3.7\u{1b}\\".as_bytes());
let mut tm_z = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tm_z.apply_reply_raw(&tm_zeros) && tm_z.ver_major == 3 && tm_z.ver_minor == 7);
assert!(tm_z.width_method == heme_ui_tokens::WidthMethod::Unicode && tm_z.term_version.len() == 64);
let mut k_zeros = Bytes::with_capacity(96);
rt::push_bytes(&mut k_zeros, "\u{1b}P>|kitty(".as_bytes());
for _ in 0u64..64 {
rt::push_byte(&mut k_zeros, b'0');
}
rt::push_bytes(&mut k_zeros, ".40.1)\u{1b}\\".as_bytes());
let mut k_z = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(k_z.apply_reply_raw(&k_zeros) && k_z.explicit_width && k_z.scaled_text);
assert!(!k_z.apply_event(cap_decode_one(&k_zeros)) && k_z.explicit_width && k_z.scaled_text);
assert!(!k_z.apply_reply_raw(&k_zeros) && k_z.explicit_width && k_z.scaled_text);
let mut vte_zeros = Bytes::with_capacity(96);
rt::push_bytes(&mut vte_zeros, "\u{1b}P>|VTE(".as_bytes());
for _ in 0u64..64 {
rt::push_byte(&mut vte_zeros, b'0');
}
rt::push_bytes(&mut vte_zeros, "5202)\u{1b}\\".as_bytes());
let mut vz = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(vz.apply_reply_raw(&vte_zeros) && vz.osc8);
assert!(!vz.apply_event(cap_decode_one(&vte_zeros)) && vz.osc8);
assert!(!vz.apply_reply_raw(&vte_zeros) && vz.osc8);
let mut foot_zeros = Bytes::with_capacity(96);
rt::push_bytes(&mut foot_zeros, "\u{1b}P>|foot(".as_bytes());
for _ in 0u64..64 {
rt::push_byte(&mut foot_zeros, b'0');
}
rt::push_bytes(&mut foot_zeros, "1.2.0)\u{1b}\\".as_bytes());
let mut fz = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(fz.apply_reply_raw(&foot_zeros) && fz.sixel);
assert!(!fz.apply_event(cap_decode_one(&foot_zeros)) && fz.sixel);
assert!(!fz.apply_reply_raw(&foot_zeros) && fz.sixel);
let mut foot_pre = Bytes::with_capacity(96);
rt::push_bytes(&mut foot_pre, "\u{1b}P>|foot(1.2.0-".as_bytes());
for _ in 0u64..64 {
rt::push_byte(&mut foot_pre, b'a');
}
rt::push_bytes(&mut foot_pre, ")\u{1b}\\".as_bytes());
let mut fp = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(fp.apply_reply_raw(&foot_pre) && !fp.sixel && fp.term_version.len() == 64);
let _ = fp.apply_event(Event::TermVersion { kind: Kind::Foot, major: 1, minor: 2, patch: 1 });
assert!(fp.sixel && fp.term_version == "1.2.1" && fp.ver_patch == 1);
let mut foot_60 = Bytes::with_capacity(96);
rt::push_bytes(&mut foot_60, "\u{1b}P>|foot(".as_bytes());
for _ in 0u64..60 {
rt::push_byte(&mut foot_60, b'0');
}
rt::push_bytes(&mut foot_60, "1.2.1)\u{1b}\\".as_bytes());
let mut f60 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(f60.apply_reply_raw(&foot_60) && f60.sixel && f60.ver_patch == 1);
let _ = f60.apply_event(Event::TermVersion { kind: Kind::Foot, major: 1, minor: 2, patch: 0 });
assert!(f60.sixel && f60.term_version == "1.2.0" && f60.ver_patch == 0);
// Invalid UTF-8, C0/DEL/C1, BiDi controls, and line/paragraph separators are rejected atomically.
let mut guard = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("ghostty")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let mut forge = Bytes::with_capacity(80);
rt::push_bytes(&mut forge, "\u{1b}P>|kittyX".as_bytes());
for _ in 0u64..59 {
rt::push_byte(&mut forge, 0x80);
}
rt::push_bytes(&mut forge, "\u{1b}\\".as_bytes());
assert!(!guard.apply_reply_raw(&forge));
assert!(!guard.apply_reply_raw(b"\x1bP>|\xff(1.0)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|(1.0)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty(1.0\xff)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty\x07(0.40.1)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty\x7f(0.40.1)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty\xc2\x9b(0.40.1)\x1b\\"));
// BiDi controls (U+061C, U+200E, U+202E, U+2066) and line/paragraph separators (U+2028, U+2029).
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty\xd8\x9c(0.40.1)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty\xe2\x80\x8e(0.40.1)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty\xe2\x80\xae(0.40.1)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty\xe2\x81\xa6(0.40.1)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty(0.40.1\xe2\x80\xa8)\x1b\\"));
assert!(!guard.apply_reply_raw(b"\x1bP>|kitty(0.40.1\xe2\x80\xa9)\x1b\\"));
// Past-byte-64 invalid UTF-8 and control bytes rejected before truncation.
let mut tail_bad = Bytes::with_capacity(80);
rt::push_bytes(&mut tail_bad, "\u{1b}P>|".as_bytes());
for _ in 0u64..64 {
rt::push_byte(&mut tail_bad, b'A');
}
rt::push_byte(&mut tail_bad, 0xff);
rt::push_bytes(&mut tail_bad, "\u{1b}\\".as_bytes());
assert!(!guard.apply_reply_raw(&tail_bad));
let mut tail_ctrl = Bytes::with_capacity(80);
rt::push_bytes(&mut tail_ctrl, "\u{1b}P>|".as_bytes());
for _ in 0u64..64 {
rt::push_byte(&mut tail_ctrl, b'B');
}
rt::push_byte(&mut tail_ctrl, 0x07);
rt::push_bytes(&mut tail_ctrl, "\u{1b}\\".as_bytes());
assert!(!guard.apply_reply_raw(&tail_ctrl));
assert!(matches!(guard.kind, Kind::Ghostty) && guard.term_name == "ghostty" && !guard.kitty_graphics);
// BiDi hazard in Env.program is dropped before classification and heuristics run.
let env_bidi = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("kitty\u{202e}")), program_version: Some(Str::lit("0.40.1")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(env_bidi.term_name == "" && matches!(env_bidi.kind, Kind::Unknown));
assert!(!env_bidi.osc8 && matches!(env_bidi.notify, NotifyProto::None) && !env_bidi.explicit_width);
Ok(())
});
}

#[test]
fn color_caps_parity_strict_parse_kitty_apc_reply_grammar_utf_8_detail_and_probe_gating() {
rt::testing::check(|| {
assert!(parse_kitty_apc_reply(b"\x1b_Gi=31337;OK\x1b\\") == (Some(KittyApcReply { image_id: 31337, placement_id: None, image_number: None, status: Status::Ok })));
assert!(parse_kitty_apc_reply(b"\x1b_Gi=01,p=02,I=0003;OK\x1b\\") == (Some(KittyApcReply { image_id: 1, placement_id: Some(2), image_number: Some(3), status: Status::Ok })));
assert!(parse_kitty_apc_reply(b"\x1b_Gi=4294967295;OK\x1b\\") == (Some(KittyApcReply { image_id: u32::MAX, placement_id: None, image_number: None, status: Status::Ok })));
assert!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ERROR\x1b\\") == (Some(KittyApcReply { image_id: 31337, placement_id: None, image_number: None, status: Status::Error })));
assert!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOTSUP\x1b\\") == (Some(KittyApcReply { image_id: 31337, placement_id: None, image_number: None, status: Status::Error })));
assert!(parse_kitty_apc_reply(b"\x1b_Gi=31337;EPERM\x1b\\") == (Some(KittyApcReply { image_id: 31337, placement_id: None, image_number: None, status: Status::Error })));
assert!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOTSUP:no graphics\x1b\\") == (Some(KittyApcReply { image_id: 31337, placement_id: None, image_number: None, status: Status::Error })));
assert!(parse_kitty_apc_reply(b"\x1b_Gi=31337;EPERM:denied;detail\x1b\\") == (Some(KittyApcReply { image_id: 31337, placement_id: None, image_number: None, status: Status::Error })));
// Valid non-ASCII UTF-8 in :detail (e.g. ENOENT path) is accepted.
assert!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOENT:/tmp/caf\xc3\xa9\x1b\\") == (Some(KittyApcReply { image_id: 31337, placement_id: None, image_number: None, status: Status::Error })));
// Exact 4096-byte frame accepted; 4097-byte frame rejected.
let mut f4096 = Bytes::with_capacity(4100);
rt::push_bytes(&mut f4096, "\u{1b}_Gi=31337;ENOTSUP:".as_bytes());
while f4096.len() < 4094 {
rt::push_byte(&mut f4096, b'x');
}
rt::push_bytes(&mut f4096, "\u{1b}\\".as_bytes());
assert!(f4096.len() == 4096 && matches!(parse_kitty_apc_reply(&f4096), Some(_)));
let mut f4097 = Bytes::with_capacity(4100);
rt::push_bytes(&mut f4097, "\u{1b}_Gi=31337;ENOTSUP:".as_bytes());
while f4097.len() < 4095 {
rt::push_byte(&mut f4097, b'x');
}
rt::push_bytes(&mut f4097, "\u{1b}\\".as_bytes());
assert!(f4097.len() == 4097 && matches!(parse_kitty_apc_reply(&f4097), None));
// Reject OK:*, malformed, overflowing, control/BiDi/invalid-UTF-8 detail, duplicate-key, and command frames.
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;OK:extra\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;OK:\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=0;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gp=1;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=1,;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=+1;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=4294967296;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337,p=4294967296;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337,I=99999999999;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337,i=31337;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337,p=1,p=2;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337,I=1,I=2;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOTSUP:bad\x07bell\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOTSUP:bad\x7fdel\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOTSUP:bad\xffutf8\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOTSUP:bad\xc2\x9bc1\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOTSUP:bad\xe2\x80\xaebidi\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ENOTSUP:bad\x1bX\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_G\x80=1,i=31337;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31\x00337;OK\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;E:too_short\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;ok\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;\x1b\\"), None));
assert!(matches!(parse_kitty_apc_reply(b"\x1b_Gi=31337;OK\x1b\\\x1b_Gi=1;OK\x1b\\"), None));
// Only OK for probe ID 31337 enables kitty_graphics; errors and foreign IDs do not; repeated OK is idempotent.
let mut err_cap = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!err_cap.apply_reply_raw(b"\x1b_Gi=31337;ERROR\x1b\\"));
assert!(!err_cap.apply_reply_raw(b"\x1b_Gi=31337;ENOTSUP:unsupported\x1b\\"));
assert!(!err_cap.apply_reply_raw(b"\x1b_Gi=31337;EPERM:denied\x1b\\"));
assert!(!err_cap.apply_reply_raw(b"\x1b_Gi=12345;OK\x1b\\"));
assert!(!err_cap.kitty_graphics && !err_cap.kitty_graphics_queried);
let mut lead_zero = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(lead_zero.apply_reply_raw(b"\x1b_Gi=0031337,p=01;OK\x1b\\"));
assert!(lead_zero.kitty_graphics && lead_zero.kitty_graphics_queried);
assert!(!lead_zero.apply_reply_raw(b"\x1b_Gi=0031337,p=01;OK\x1b\\"));
Ok(())
});
}

#[test]
fn color_caps_parity_apply_reply_raw_single_frame_framing_screen_routing_and_vs_code_suppression() {
rt::testing::check(|| {
// Rejects unframed stdin chunks, concatenated multi-frame buffers, trailing text, and bracketed paste.
let mut unframed = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!unframed.apply_reply_raw(b"prefix\x1b[?62;4c"));
assert!(!unframed.apply_reply_raw(b"\x1b[?62;4csuffix"));
assert!(!unframed.apply_reply_raw(b"\x1b[?62;4c\x1b_Gi=31337;OK\x1b\\"));
assert!(!unframed.apply_reply_raw(b"\x1b[200~\x1bP>|kitty(0.40.1)\x1b\\\x1b[201~"));
assert!(!unframed.apply_reply_raw(b"\x1b[1;1R\x1b[2;2R"));
assert!(!unframed.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1bP>|XTerm(390)\x1b\\"));
assert!(!unframed.apply_reply_raw(b"\x1b]11;rgb:f/\x1b]1337;Capabilities=T2NoH\x1b\\"));
assert!(!unframed.reply_settled && !unframed.sixel && !unframed.kitty_graphics && matches!(unframed.kind, Kind::Unknown));
// Aborted/C0/C1/BEL-embedded OSC, DCS, and CSI frames return false early even with pending overrides.
let mut abort_guard = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
abort_guard.force_hyperlink = Some(true);
assert!(!abort_guard.apply_reply_raw(b"\x1b]7501;?:\x18\x07"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]7501;?:\x1a\x1b\\"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]7501;?:\x03\x1b\\"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]7501;?:\x9c\x9d0;x\x07"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]7501;?:\xc2\x9c\x07"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]7501;?:\x07extra\x07"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]1337;Capabilities=No\x18\x07"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]1337;Capabilities=No\x9ctrailing\x07"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]99;i=opentui-notifications:p=?;p=title:\x18\x07"));
assert!(!abort_guard.apply_reply_raw(b"\x1b]99;i=opentui-notifications:p=?;p=title:\x9ctrailing\x07"));
assert!(!abort_guard.apply_reply_raw(b"\x1bP>|kitty\x18\x1b\\"));
assert!(!abort_guard.apply_reply_raw(b"\x1bP>|(1.0)\x1b\\"));
assert!(!abort_guard.apply_reply_raw(b"\x1bP1+r5463\x9c\x1b\\"));
assert!(!abort_guard.apply_reply_raw(b"\x1b[\x18m"));
assert!(!abort_guard.program_status && matches!(abort_guard.notify, NotifyProto::None) && !abort_guard.osc8 && abort_guard.color == ColorDepth::C256);
// Valid BEL-terminated OSC frames (7501, 1337, 99) are accepted.
let mut bel_osc = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(bel_osc.apply_reply_raw(b"\x1b]7501;?\x07") && bel_osc.program_status);
assert!(bel_osc.apply_reply_raw(b"\x1b]1337;Capabilities=T2NoH\x07") && matches!(bel_osc.notify, NotifyProto::Osc9));
assert!(bel_osc.apply_reply_raw(b"\x1b]99;i=opentui-notifications:p=?;p=title\x07") && matches!(bel_osc.notify, NotifyProto::Osc99));
// Decoder-delimited frames applied individually settle every capability family cleanly.
let mut c = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(c.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\"));
assert!(c.apply_reply_raw(b"\x1bP1+r4d73=2570312573\x1b\\"));
assert!(c.apply_reply_raw(b"\x1b[?62;4c"));
assert!(c.apply_reply_raw(b"\x1b[?1016;2$y"));
assert!(c.apply_reply_raw(b"\x1b[?2004;1$y"));
assert!(c.apply_reply_raw(b"\x1b[?2026;1$y"));
assert!(c.apply_reply_raw(b"\x1b[?2031;2$y"));
assert!(c.apply_reply_raw(b"\x1b[?1u"));
assert!(c.apply_reply_raw(b"\x1b_Gi=31337;OK\x1b\\"));
assert!(c.apply_reply_raw(b"\x1b]7501;?\x1b\\"));
assert!(c.from_xtversion && matches!(c.kind, Kind::Kitty) && c.term_name == "kitty" && c.term_version == "0.40.1");
assert!(c.explicit_width && c.scaled_text && c.kitty_graphics && c.kitty_graphics_queried);
assert!(c.sixel && c.sixel_queried && c.reply_settled && c.sync && c.focus_tracking);
assert!(c.sgr_pixels && c.bracketed_paste && c.color_scheme_updates);
assert!(matches!(c.osc52_support, Support::Supported) && c.osc52 && c.program_status && c.color == ColorDepth::Truecolor);
assert!(matches!(c.notify, NotifyProto::Osc99) && c.has_notifications());
// Isolated XTGETTCAP Tc (5463) empty and even-hex promote C256 to Truecolor; odd-hex ignored.
let mut tc_only = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tc_only.apply_reply_raw(b"\x1bP1+r5463=382f382f38\x1b\\") && tc_only.color == ColorDepth::Truecolor);
let mut tc_empty = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tc_empty.apply_reply_raw(b"\x1bP1+r5463\x1b\\") && tc_empty.color == ColorDepth::Truecolor);
let mut odd_hex = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!odd_hex.apply_reply_raw(b"\x1bP1+r5463=382f3\x1b\\") && odd_hex.color == ColorDepth::C256);
assert!(!odd_hex.apply_reply_raw(b"\x1bP1+r5463=\x1b\\") && odd_hex.color == ColorDepth::C256);
// Screen routes KittyFlags & DeviceAttrs without triggering redraw and keeps VS Code suppressed.
let mut u_plain = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
let _ = u_plain.present(1);
assert!(!u_plain.stale(1));
assert!(matches!(sc_read_str(&mut u_plain, "\u{1b}[?3u", 10), Event::KittyFlags(_)));
assert!(u_plain.caps.kitty_keyboard && u_plain.caps.kitty_keyboard_queried && u_plain.modes.kitty == 31);
assert!(!u_plain.stale(1));
assert!(matches!(sc_read_str(&mut u_plain, "\u{1b}[?62;1c", 20), Event::DeviceAttrs));
assert!(u_plain.caps.reply_settled && !u_plain.stale(1));
// Pending force_hyperlink update is applied through sc_apply_caps when DeviceAttrs routes.
let mut u_hl = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
let _ = u_hl.present(1);
assert!(!u_hl.stale(1) && !u_hl.look.links && !u_hl.enc.osc8);
u_hl.look.force_hyperlink = Some(true);
assert!(matches!(sc_read_str(&mut u_hl, "\u{1b}[?62;1c", 10), Event::DeviceAttrs));
assert!(u_hl.caps.osc8 && u_hl.look.links && u_hl.enc.osc8 && u_hl.stale(1));
// Direct modes.kitty = 0 opt-out stays 0 after KittyFlags; VS Code stays suppressed across both orders.
let mut u_optout = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
u_optout.modes.kitty = 0;
assert!(matches!(sc_read_str(&mut u_optout, "\u{1b}[?3u", 10), Event::KittyFlags(_)));
assert!(u_optout.caps.kitty_keyboard_queried && u_optout.modes.kitty == 0);
let mut u_vsc = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("vscode")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
assert!(u_vsc.modes.kitty == 0 && !u_vsc.caps.kitty_keyboard);
assert!(matches!(sc_read_str(&mut u_vsc, "\u{1b}[?0u", 10), Event::KittyFlags(_)));
assert!(!u_vsc.caps.kitty_keyboard && u_vsc.caps.kitty_keyboard_queried && u_vsc.modes.kitty == 0);
let mut u_ord_a = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
assert!(matches!(sc_read_str(&mut u_ord_a, "\u{1b}P>|vscode(1.0.0)\u{1b}\\", 10), Event::TermVersion { .. }));
assert!(matches!(sc_read_str(&mut u_ord_a, "\u{1b}[?3u", 20), Event::KittyFlags(_)));
assert!(u_ord_a.modes.kitty == 0 && !u_ord_a.caps.kitty_keyboard && u_ord_a.caps.kitty_keyboard_queried);
let mut u_ord_b = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
assert!(matches!(sc_read_str(&mut u_ord_b, "\u{1b}[?3u", 10), Event::KittyFlags(_)));
assert!(matches!(sc_read_str(&mut u_ord_b, "\u{1b}P>|vscode(1.0.0)\u{1b}\\", 20), Event::TermVersion { .. }));
assert!(u_ord_b.modes.kitty == 0 && !u_ord_b.caps.kitty_keyboard && u_ord_b.caps.kitty_keyboard_queried);
// Real-world VS Code answers XTVERSION as xterm.js(...) followed by CSI ? 0 u; keep suppressed in both orders.
let mut vsc_xjs_a = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("vscode")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(vsc_xjs_a.apply_reply_raw(b"\x1bP>|xterm.js(6.1.0)\x1b\\"));
assert!(vsc_xjs_a.apply_reply_raw(b"\x1b[?0u"));
assert!(matches!(vsc_xjs_a.kind, Kind::XTermJs) && !vsc_xjs_a.kitty_keyboard && vsc_xjs_a.kitty_keyboard_queried);
let mut vsc_xjs_b = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("vscode")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(vsc_xjs_b.apply_reply_raw(b"\x1b[?0u"));
assert!(vsc_xjs_b.apply_reply_raw(b"\x1bP>|xterm.js(6.1.0)\x1b\\"));
assert!(matches!(vsc_xjs_b.kind, Kind::XTermJs) && !vsc_xjs_b.kitty_keyboard && vsc_xjs_b.kitty_keyboard_queried);
let mut u_vsc_xjs = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("vscode")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
assert!(matches!(sc_read_str(&mut u_vsc_xjs, "\u{1b}P>|xterm.js(6.1.0)\u{1b}\\", 10), Event::TermVersion { .. }));
assert!(matches!(sc_read_str(&mut u_vsc_xjs, "\u{1b}[?0u", 20), Event::KittyFlags(_)));
assert!(!u_vsc_xjs.caps.kitty_keyboard && u_vsc_xjs.caps.kitty_keyboard_queried && u_vsc_xjs.modes.kitty == 0);
// Raw CSI ? u also rejects malformed CSI ? 1;2 u / CSI ? 1$u.
let mut vsc_raw = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("vscode")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!vsc_raw.apply_reply_raw(b"\x1b[?1;2u") && !vsc_raw.apply_reply_raw(b"\x1b[?1$u"));
assert!(vsc_raw.apply_reply_raw(b"\x1b[?0u") && vsc_raw.kitty_keyboard_queried && !vsc_raw.kitty_keyboard);
// Malformed APC frame returns false immediately without applying pending force_hyperlink tail.
let mut bad_apc = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
bad_apc.force_hyperlink = Some(true);
assert!(!bad_apc.apply_reply_raw(b"\x1b_Gi=31337;OK") && !bad_apc.osc8);
assert!(!bad_apc.apply_reply_raw(b"\x1b_Gi=31337;OK\x1b\\\x1b_Gi=1;OK\x1b\\") && !bad_apc.osc8);
// Unknown-Kind named terminals keep their term_name, term_version, and OSC 8/52/notify across Unknown TermVersion.
let mut zed_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("zed")), program_version: Some(Str::lit("0.170.0")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(zed_ev.osc8 && zed_ev.osc52);
let _ = zed_ev.apply_event(Event::TermVersion { kind: Kind::Unknown, major: 0, minor: 1, patch: 0 });
assert!(zed_ev.osc8 && zed_ev.osc52 && zed_ev.term_name == "zed" && zed_ev.term_version == "0.170.0");
let mut warp_ev = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("WarpTerminal")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = warp_ev.apply_event(Event::TermVersion { kind: Kind::Unknown, major: 0, minor: 1, patch: 0 });
assert!(matches!(warp_ev.notify, NotifyProto::Osc777) && warp_ev.has_notifications() && warp_ev.term_name == "WarpTerminal");
Ok(())
});
}

#[test]
fn color_caps_parity_csi_cpr_xtgettcap_osc_99_1337_7501_and_graphics_query_survival() {
rt::testing::check(|| {
// DA1 validation: class 4 (VT132) is not Sixel; malformed and empty interior params rejected.
let mut vt132 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(vt132.apply_reply_raw(b"\x1b[?4;6c") && vt132.reply_settled && !vt132.sixel && !vt132.sixel_queried);
let mut bad = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!bad.apply_reply_raw(b"\x1b[?62;4;1$c"));
assert!(!bad.apply_reply_raw(b"\x1b[?;4c"));
assert!(!bad.apply_reply_raw(b"\x1b[?;c"));
assert!(!bad.apply_reply_raw(b"\x1b[?62;;4c"));
assert!(!bad.apply_reply_raw(b"\x1b[?2026;1y"));
assert!(!bad.reply_settled && !bad.sixel && !bad.sync);
// XTSMGRAPHICS Sixel geometry reply.
let mut xtsm = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(xtsm.apply_reply_raw(b"\x1b[?2;0;800;600S") && xtsm.sixel && xtsm.sixel_queried);
let mut xtsm_err = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!xtsm_err.apply_reply_raw(b"\x1b[?2;1;0;0S") && !xtsm_err.sixel);
// Direct graphics queries (DA1 Sixel + Kitty APC OK) survive a subsequent unknown XTVERSION.
let mut g_surv = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(g_surv.apply_reply_raw(b"\x1b[?62;4c"));
assert!(g_surv.apply_reply_raw(b"\x1b_Gi=31337;OK\x1b\\"));
assert!(g_surv.sixel && g_surv.sixel_queried && g_surv.kitty_graphics && g_surv.kitty_graphics_queried);
assert!(g_surv.apply_reply_raw(b"\x1bP>|unknown(1.0)\x1b\\"));
assert!(g_surv.sixel && g_surv.sixel_queried && g_surv.kitty_graphics && g_surv.kitty_graphics_queried);
// Individual CPR transitions, u16 coordinate bounds, and DA1 clearing pending CPR state.
let mut cpr_step = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!cpr_step.apply_reply_raw(b"\x1b[0;0R") && !cpr_step.cpr_startup_seen);
assert!(!cpr_step.apply_reply_raw(b"\x1b[65536;1R") && !cpr_step.apply_reply_raw(b"\x1b[1;65536R"));
let mut cpr_max = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(cpr_max.apply_reply_raw(b"\x1b[65535;65535R") && cpr_max.cpr_startup_seen);
assert!(cpr_step.apply_reply_raw(b"\x1b[1;1R") && cpr_step.cpr_startup_seen);
assert!(!cpr_step.apply_reply_raw(b"\x1b[2;0R"));
assert!(cpr_step.apply_reply_raw(b"\x1b[2;2R") && cpr_step.explicit_width_probe_first_col == 2);
assert!(cpr_step.apply_reply_raw(b"\x1b[2;3R") && cpr_step.explicit_width && cpr_step.scaled_text);
assert_eq!(cpr_step.explicit_width_probe_first_col, 0);
let mut cpr_da = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(cpr_da.apply_reply_raw(b"\x1b[1;1R") && cpr_da.apply_reply_raw(b"\x1b[2;2R"));
assert_eq!(cpr_da.explicit_width_probe_first_col, 2);
assert!(cpr_da.apply_reply_raw(b"\x1b[?62;1c") && cpr_da.reply_settled && cpr_da.explicit_width_probe_first_col == 0);
let mut late_cpr = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(late_cpr.apply_reply_raw(b"\x1b[?62;1c") && !late_cpr.apply_reply_raw(b"\x1b[1;1R") && !late_cpr.cpr_startup_seen);
// DECRPM modes 1004/1016/2004/2027 and overflow boundary digits (4294969322 does not wrap to 2026).
let mut dm = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(dm.apply_reply_raw(b"\x1b[?1016;1$y") && dm.sgr_pixels);
assert!(!dm.apply_reply_raw(b"\x1b[?1016;1$y"));
assert!(dm.apply_reply_raw(b"\x1b[?1016;4$y") && !dm.sgr_pixels);
assert!(dm.apply_reply_raw(b"\x1b[?1004;0$y") && !dm.focus_tracking);
assert!(dm.apply_reply_raw(b"\x1b[?2004;4$y") && !dm.bracketed_paste && dm.bracketed_paste_queried);
assert!(dm.apply_reply_raw(b"\x1b[?2027;4$y") && dm.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
assert!(dm.apply_reply_raw(b"\x1b[?2027;2$y") && dm.width_method == heme_ui_tokens::WidthMethod::Unicode);
assert!(!dm.apply_reply_raw(b"\x1b[?4294969322;1$y") && !dm.sync);
// XTGETTCAP Ms supported, valid unsupported (0+r4d73), malformed negative rejected, and RGB bad value rejected.
let mut bad_rgb = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!bad_rgb.apply_reply_raw(b"\x1bP1+r524742=30\x1b\\") && bad_rgb.color == ColorDepth::C256);
let mut bad_neg_ms = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!bad_neg_ms.apply_reply_raw(b"\x1bP0+r4d73=zz\x1b\\"));
assert!(!bad_neg_ms.apply_reply_raw(b"\x1bP0+r4d73=\x1b\\"));
assert!(!bad_neg_ms.apply_reply_raw(b"\x1bP0+r4d73=1\x1b\\"));
assert!(matches!(bad_neg_ms.osc52_support, Support::Unknown) && bad_neg_ms.osc52 && bad_neg_ms.can_write_clipboard());
let mut no_ms = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(no_ms.apply_reply_raw(b"\x1bP0+r4d73\x1b\\"));
assert!(matches!(no_ms.osc52_support, Support::Unsupported) && !no_ms.osc52 && !no_ms.can_write_clipboard());
let _ = no_ms.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\");
assert!(!no_ms.osc52 && !no_ms.can_write_clipboard());
// OSC 99, OSC 1337, Zellij notification rules, and OSC 7501 positive + negative replies.
let mut zj_99 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(zj_99.apply_reply_raw(b"\x1b]99;i=opentui-notifications:p=?;p=title,body\x1b\\"));
assert!(!zj_99.apply_reply_raw(b"\x1b]1337;Capabilities=T2NoH\x1b\\"));
assert!(zj_99.apply_reply_raw(b"\x1bP>|Zellij(0.44.1)\x1b\\"));
assert!(matches!(zj_99.mux, Mux::Zellij) && matches!(zj_99.notify, NotifyProto::Osc99) && zj_99.has_notifications());
let mut zj_1337 = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(zj_1337.apply_reply_raw(b"\x1b]1337;Capabilities=T2NoH\x1b\\") && matches!(zj_1337.notify, NotifyProto::Osc9));
assert!(zj_1337.apply_reply_raw(b"\x1bP>|Zellij(0.44.1)\x1b\\"));
assert!(matches!(zj_1337.notify, NotifyProto::None) && !zj_1337.has_notifications() && !zj_1337.notify_queried);
let mut bad99_id = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!bad99_id.apply_reply_raw(b"\x1b]99;i=opentui-notifications-other:p=?;p=title\x1b\\"));
assert!(!bad99_id.notify_queried && matches!(bad99_id.notify, NotifyProto::None));
let mut bad99_title = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!bad99_title.apply_reply_raw(b"\x1b]99;i=opentui-notifications:p=?;p=subtitle\x1b\\"));
assert!(!bad99_title.notify_queried && matches!(bad99_title.notify, NotifyProto::None));
let mut ps = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!ps.apply_reply_raw(b"\x1b]7501;ok\x1b\\"));
assert!(!ps.apply_reply_raw(b"\x1b]7501;\x1b\\"));
assert!(!ps.apply_reply_raw(b"\x1b]7501;??\x1b\\"));
assert!(!ps.apply_reply_raw(b"\x1b]7501;?"));
assert!(!ps.program_status);
assert!(ps.apply_reply_raw(b"\x1b]7501; ? :ok\x1b\\") && ps.program_status);
Ok(())
});
}

#[test]
fn color_caps_parity_sync_policy_kind_based_image_protocol_resolution_and_clipboard_optimism() {
rt::testing::check(|| {
let mut s = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(s.should_sync_output(SyncFrame::Plain) && s.should_sync_output(SyncFrame::Sixel));
// Local .Auto stays optimistic even when reply_settled && !sync.
s.reply_settled = true;
assert!(s.should_sync_output(SyncFrame::Plain));
s.sync_mode = SyncOutputMode::Never;
assert!(!s.should_sync_output(SyncFrame::Plain));
s.sync_mode = SyncOutputMode::Always;
assert!(s.should_sync_output(SyncFrame::Sixel));
s.sync_mode = SyncOutputMode::Auto;
s.mux = Mux::Tmux;
assert!(!s.should_sync_output(SyncFrame::Sixel) && s.should_sync_output(SyncFrame::Plain));
s.mux = Mux::None;
s.remote = true;
s.sync = false;
assert!(!s.should_sync_output(SyncFrame::Plain));
s.sync = true;
assert!(s.should_sync_output(SyncFrame::Sixel));
// Settled remote in_screen suppresses sync even when mux is .None and sync is true.
s.in_screen = true;
assert!(!s.should_sync_output(SyncFrame::Plain));
s.in_screen = false;
s.mux = Mux::Zellij;
assert!(!s.should_sync_output(SyncFrame::Sixel));
// resolve_image_protocol matches c.kind (not c.term_name), so term_name == "" cannot bypass checks.
let mut r = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
r.kitty_graphics = true;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Kitty));
r.from_xtversion = true;
r.kind = Kind::XTermJs;
r.term_name = Str::new();
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
r.sixel = true;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Sixel));
r.mux = Mux::Tmux;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
r.mux = Mux::None;
r.graphics_disabled = true;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
r.graphics_disabled = false;
r.image_protocol = ImageProtocol::Kitty;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Kitty));
r.mux = Mux::Tmux;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
r.sixel = false;
r.image_protocol = ImageProtocol::Sixel;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Sixel));
r.mux = Mux::None;
r.from_xtversion = true;
r.kind = Kind::Kitty;
r.term_name = Str::new();
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
r.kind = Kind::Ghostty;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Sixel));
r.from_xtversion = false;
r.kind = Kind::AppleTerminal;
r.term_name = Str::new();
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
r.image_protocol = ImageProtocol::Blocks;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
r.image_protocol = ImageProtocol::Sixel;
r.graphics_disabled = true;
assert!(matches!(r.resolve_image_protocol(), ImageProtocol::Blocks));
// Screen, Zellij, and program-only tmux/screen/Zellij block graphics consistently.
let scr_k = caps_from_term_env(&Env { term_name: Str::lit("screen-256color"), has_sty: true, image_protocol: Some(Str::lit("kitty")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(scr_k.resolve_image_protocol(), ImageProtocol::Blocks));
let scr_s = caps_from_term_env(&Env { term_name: Str::lit("screen-256color"), has_sty: true, image_protocol: Some(Str::lit("sixel")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(scr_s.resolve_image_protocol(), ImageProtocol::Blocks));
let mut scr_xt = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), image_protocol: Some(Str::lit("sixel")), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(scr_xt.apply_reply_raw(b"\x1bP>|screen 4.9.0\x1b\\") && matches!(scr_xt.resolve_image_protocol(), ImageProtocol::Blocks));
let mut tp_tmux = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("tmux")), image_protocol: Some(Str::lit("kitty")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(tp_tmux.mux, Mux::Tmux) && matches!(tp_tmux.resolve_image_protocol(), ImageProtocol::Blocks));
assert!(tp_tmux.apply_reply_raw(b"\x1b[?62;4c") && !tp_tmux.sixel);
assert!(!tp_tmux.apply_reply_raw(b"\x1b_Gi=31337;OK\x1b\\") && !tp_tmux.kitty_graphics);
let tp_scr = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::lit("truecolor"), program: Some(Str::lit("screen")), image_protocol: Some(Str::lit("sixel")), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(tp_scr.mux, Mux::Screen) && tp_scr.in_screen && !tp_scr.bce && tp_scr.color == ColorDepth::C256);
assert!(matches!(tp_scr.resolve_image_protocol(), ImageProtocol::Blocks));
let tp_zj = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("Zellij")), image_protocol: Some(Str::lit("kitty")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(tp_zj.mux, Mux::Zellij) && matches!(tp_zj.resolve_image_protocol(), ImageProtocol::Blocks));
let mut cb = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(cb.can_write_clipboard());
cb.osc52_support = Support::Supported;
assert!(cb.can_write_clipboard());
cb.osc52_support = Support::Unsupported;
assert!(!cb.can_write_clipboard());
Ok(())
});
}

#[test]
fn color_caps_parity_extended_capability_probe_and_option_gating() {
rt::testing::check(|| {
let mut out = Bytes::with_capacity(1024);
write_caps_probe_extended(&mut out, ExtendedProbeOptions { probes: true, osc10: true, osc11: true, cursor_position: true, decrqm: true, mouse: true, xtgettcap: true, truecolor: true, xtversion: true, graphics: true, sixel: true, explicit_width: true, notifications: true, program_status: true, kitty: true, da1: true });
let got = cap_test_text(&out);
let mut want = Bytes::with_capacity(512);
rt::push_bytes(&mut want, "\u{1b}]10;?\u{1b}\\\u{1b}]11;?\u{1b}\\\u{1b}[6n".as_bytes());
rt::push_bytes(&mut want, "\u{1b}[?1004$p\u{1b}[?1016$p\u{1b}[?2004$p".as_bytes());
rt::push_bytes(&mut want, "\u{1b}[?2026$p\u{1b}[?2027$p\u{1b}[?2031$p".as_bytes());
rt::push_bytes(&mut want, "\u{1b}P+q524742\u{1b}\\\u{1b}P+q5463\u{1b}\\\u{1b}P+q4d73\u{1b}\\\u{1b}[>q".as_bytes());
rt::push_bytes(&mut want, "\u{1b}_Gi=31337,s=1,v=1,a=q,t=d,f=24;AAAA\u{1b}\\\u{1b}[?2;1;0S".as_bytes());
rt::push_bytes(&mut want, "\u{1b}7\u{1b}[2H\u{1b}]66;w=1; \u{1b}\\\u{1b}[6n".as_bytes());
rt::push_bytes(&mut want, "\u{1b}[2H\u{1b}]66;s=2; \u{1b}\\\u{1b}[6n\u{1b}8".as_bytes());
rt::push_bytes(&mut want, "\u{1b}]99;i=".as_bytes());
rt::push_bytes(&mut want, CAP_NOTIFY_QUERY_ID.as_bytes());
rt::push_bytes(&mut want, ":p=?;\u{1b}\\".as_bytes());
rt::push_bytes(&mut want, "\u{1b}]1337;Capabilities\u{1b}\\\u{1b}]7501;?\u{1b}\\\u{1b}[?u\u{1b}[c".as_bytes());
assert_eq!(&*got, &*cap_test_text(&want));
let mut empty = Bytes::with_capacity(32);
write_caps_probe_extended(&mut empty, ExtendedProbeOptions { mouse: false, graphics: false, sixel: false, explicit_width: false, notifications: false, program_status: false, osc10: false, osc11: false, decrqm: false, xtgettcap: false, xtversion: false, cursor_position: false, kitty: false, da1: false, probes: true, truecolor: true });
assert_eq!(empty.len() as u64, 0);
let mut kq = Bytes::with_capacity(32);
write_caps_probe_extended(&mut kq, ExtendedProbeOptions { probes: false, da1: false, osc10: true, osc11: true, cursor_position: true, decrqm: true, mouse: true, xtgettcap: true, truecolor: true, xtversion: true, graphics: true, sixel: true, explicit_width: true, notifications: true, program_status: true, kitty: true });
assert_eq!(&*cap_test_text(&kq), "\u{1b}[?u");
let mut no_sentinel = Bytes::with_capacity(32);
write_caps_probe_extended(&mut no_sentinel, ExtendedProbeOptions { probes: false, kitty: false, da1: false, osc10: true, osc11: true, cursor_position: true, decrqm: true, mouse: true, xtgettcap: true, truecolor: true, xtversion: true, graphics: true, sixel: true, explicit_width: true, notifications: true, program_status: true });
assert_eq!(no_sentinel.len() as u64, 0);
let mut partial = Bytes::with_capacity(128);
write_caps_probe_extended(&mut partial, ExtendedProbeOptions { osc10: false, mouse: false, kitty: false, da1: false, probes: true, osc11: true, cursor_position: true, decrqm: true, xtgettcap: true, truecolor: true, xtversion: true, graphics: true, sixel: true, explicit_width: true, notifications: true, program_status: true });
let p = cap_test_text(&partial);
assert!(!p.contains("\u{1b}]10;?") && p.contains("\u{1b}]11;?"));
assert!(!p.contains("1016$p") && p.contains("1004$p"));
assert!(!p.contains("\u{1b}[?u") && !p.contains("\u{1b}[c"));
let mut width_only = Bytes::with_capacity(64);
write_caps_probe_extended(&mut width_only, ExtendedProbeOptions { mouse: false, graphics: false, sixel: false, explicit_width: true, notifications: false, program_status: false, osc10: false, osc11: false, decrqm: false, xtgettcap: false, xtversion: false, cursor_position: false, kitty: false, da1: false, probes: true, truecolor: true });
let mut want_width = Bytes::with_capacity(64);
rt::push_bytes(&mut want_width, "\u{1b}7\u{1b}[2H\u{1b}]66;w=1; \u{1b}\\\u{1b}[6n".as_bytes());
rt::push_bytes(&mut want_width, "\u{1b}[2H\u{1b}]66;s=2; \u{1b}\\\u{1b}[6n\u{1b}8".as_bytes());
let wt = cap_test_text(&width_only);
assert_eq!(&*wt, &*cap_test_text(&want_width));
assert!(!wt.contains("\u{1b}[s"));
assert!(!wt.contains("\u{1b}[u"));
Ok(())
});
}

#[test]
fn caps_xtversion_hazard_parity_force_explicit_width_clamps_mismatched_and_empty_term_program() {
rt::testing::check(|| {
// Decoder and apply_reply_raw both reject invalid UTF-8 and hazard bytes in XTVERSION.
let bad_utf8 = *b"\x1bP>|kitty(0.40.\xff)\x1b\\";
let bad_bidi = *b"\x1bP>|kitty(0.40.1\xe2\x80\xae)\x1b\\";
assert!(matches!(cap_decode_one(&bad_utf8), Event::Unknown(_)));
assert!(matches!(cap_decode_one(&bad_bidi), Event::Unknown(_)));
let mut raw_caps = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!raw_caps.apply_reply_raw(&bad_utf8));
assert!(!raw_caps.apply_reply_raw(&bad_bidi));
// Post-construction force_explicit_width toggles apply on CPR and non-XTVERSION raw replies.
let mut cpr = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(cpr.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\"));
assert!(cpr.explicit_width);
assert!(cpr.scaled_text);
cpr.force_explicit_width = Some(false);
assert!(cpr.apply_explicit_width_cpr(2, 3));
assert!(!cpr.explicit_width);
assert!(!cpr.scaled_text);
assert!(!cpr.apply_explicit_width_cpr(1, 1));
cpr.force_explicit_width = Some(true);
assert!(cpr.apply_explicit_width_cpr(1, 1));
assert!(cpr.explicit_width);
assert!(!cpr.scaled_text);
let mut raw_ew = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(raw_ew.apply_reply_raw(b"\x1bP>|kitty(0.40.1)\x1b\\") && raw_ew.explicit_width && raw_ew.scaled_text);
raw_ew.force_explicit_width = Some(false);
assert!(raw_ew.apply_reply_raw(b"\x1b[?1004;1$y"));
assert!(!raw_ew.explicit_width);
assert!(!raw_ew.scaled_text);
raw_ew.force_explicit_width = Some(true);
assert!(raw_ew.apply_reply_raw(b"\x1b[?1004;1$y"));
assert!(raw_ew.explicit_width);
assert!(!raw_ew.scaled_text);
// Mismatched outer TERM_PROGRAM preserves innermost TERM osc8/osc52 without leaking outer caps.
let foot_plain = caps_from_term_env(&Env { term_name: Str::lit("foot"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(foot_plain.osc8);
assert!(foot_plain.osc52);
let foot_outer = caps_from_term_env(&Env { term_name: Str::lit("foot"), program: Some(Str::lit("ghostty")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(foot_outer.osc8 == foot_plain.osc8);
assert!(foot_outer.osc52 == foot_plain.osc52);
assert!(foot_outer.notify == NotifyProto::Osc99);
let custom_outer = caps_from_term_env(&Env { term_name: Str::lit("dumb-custom"), program: Some(Str::lit("kitty")), has_wt_session: true, vte_version: Some(Str::lit("7000")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None });
assert!(!custom_outer.osc8);
assert!(!custom_outer.osc52);
// Empty TERM_PROGRAM="" normalizes to .None.
let foot_empty = caps_from_term_env(&Env { term_name: Str::lit("foot"), program: Some(Str::new()), program_version: Some(Str::lit("1.21.0")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert_eq!(&*foot_empty.term_name, "");
assert_eq!(&*foot_empty.term_version, "");
assert!(foot_empty.notify == foot_plain.notify);
Ok(())
});
}

#[test]
fn decoder_max_string_bytes_last_overflow_and_caps_apply_decoded_framing_gates() {
rt::testing::check(|| {
// >128 B XTVERSION (141 B) overflows consistently on single and split reads at default 128 B,
// and succeeds on split reads (with compaction) when max_string_bytes = 4096.
let mut long_xt = Bytes::with_capacity(160);
rt::push_bytes(&mut long_xt, "\u{1b}P>|kitty(0.40.1-".as_bytes());
while long_xt.len() < 138 {
rt::push_byte(&mut long_xt, b'a');
}
rt::push_bytes(&mut long_xt, ")\u{1b}\\".as_bytes());
assert_eq!(long_xt.len() as u64, 141);
let mut d_def = decoder();
let ev_def = next_event(&long_xt, &mut d_def, true);
assert!(matches!(ev_def, Event::Unknown(_)));
assert!(d_def.last_overflow);
let mut c_def = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!c_def.apply_decoded(d_def, ev_def, &long_xt));
assert!(matches!(c_def.kind, Kind::Unknown));
// Next valid event and reset both clear last_overflow; Event.None leaves it intact.
assert!(matches!(next_event(&long_xt, &mut d_def, false), Event::None));
assert!(d_def.last_overflow);
d_def.reset(ResetMode::ClearAll);
assert!(!d_def.last_overflow);
let mut d_big = Decoder::with_options(Options { max_string_bytes: 4096, esc_timeout_ns: ESC_TIMEOUT_NS, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut rx = Bytes::with_capacity(4100);
let xt_all = &long_xt[..];
rt::push_bytes(&mut rx, &xt_all[..135]);
assert!(matches!(next_event_at(&rx, &mut d_big, false, 10), Event::None));
decoder_compact(&mut d_big, &mut rx);
assert_eq!(rx.len() as u64, 135);
rt::push_bytes(&mut rx, &xt_all[135..xt_all.len()]);
let ev_big = next_event_at(&rx, &mut d_big, false, 20);
assert!(matches!(ev_big, Event::TermVersion { .. }));
assert!(!d_big.last_overflow);
let mut c_big = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(c_big.apply_decoded(d_big, ev_big, &rx));
assert!(matches!(c_big.kind, Kind::Kitty));
// OOB and post-compaction spans are rejected without trapping.
assert!(!c_big.apply_decoded(d_big, ev_big, b"short"));
decoder_compact(&mut d_big, &mut rx);
assert!(!c_big.apply_decoded(d_big, ev_big, &rx));
// Exact 4096 B Kitty APC frame survives split read at max_string_bytes = 4096; 4097 B overflows.
let mut apc = Bytes::with_capacity(4100);
rt::push_bytes(&mut apc, "\u{1b}_Gi=31337;ENOTSUP:".as_bytes());
while apc.len() < 4094 {
rt::push_byte(&mut apc, b'x');
}
rt::push_bytes(&mut apc, "\u{1b}\\".as_bytes());
let apc_b = &apc[..];
rt::push_bytes(&mut rx, &apc_b[..4095]);
assert!(matches!(next_event_at(&rx, &mut d_big, false, 30), Event::None));
rt::push_byte(&mut rx, b'\\');
let ev_apc = next_event_at(&rx, &mut d_big, false, 40);
assert!(matches!(ev_apc, Event::Unknown(_)));
assert!(!d_big.last_overflow);
assert!(matches!(parse_kitty_apc_reply(rt::vec_::view_span(&rx, d_big.last_span)), Some(_)));
let mut apc_over = Bytes::with_capacity(4100);
rt::push_bytes(&mut apc_over, "\u{1b}_Gi=31337;ENOTSUP:".as_bytes());
while apc_over.len() < 4095 {
rt::push_byte(&mut apc_over, b'x');
}
rt::push_bytes(&mut apc_over, "\u{1b}\\".as_bytes());
let mut d_over = Decoder::with_options(Options { max_string_bytes: 4096, esc_timeout_ns: ESC_TIMEOUT_NS, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(next_event(&apc_over, &mut d_over, true), Event::Unknown(_)));
assert!(d_over.last_overflow);
// max_string_bytes = 0 discards every control string (never unlimited).
let mut d_zero = Decoder::with_options(Options { max_string_bytes: 0, esc_timeout_ns: ESC_TIMEOUT_NS, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let ev_z = next_event(b"\x1b]11;rgb:f/f/f\x07", &mut d_zero, true);
assert!(matches!(ev_z, Event::Unknown(_)));
assert!(d_zero.last_overflow);
assert_eq!(d_zero.discarded_count, 1);
assert_eq!(ti_string_limit(Decoder::with_options(Options { max_string_bytes: u64::MAX, esc_timeout_ns: ESC_TIMEOUT_NS, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false })), TI_SPAN_MAX);
// Split-overflowed OSC tail starting with an embedded ESC reply is rejected by apply_decoded.
let mut d_tail = decoder();
let mut tb = Bytes::with_capacity(256);
rt::push_bytes(&mut tb, "\u{1b}]99;".as_bytes());
while tb.len() < 140 {
rt::push_byte(&mut tb, b'z');
}
assert!(matches!(next_event_at(&tb, &mut d_tail, false, 10), Event::None));
decoder_compact(&mut d_tail, &mut tb);
rt::push_bytes(&mut tb, "\u{1b}]7501;?:states=idle\u{07}".as_bytes());
let ev_tail = next_event_at(&tb, &mut d_tail, false, 20);
assert!(matches!(ev_tail, Event::Unknown(_)));
assert!(d_tail.last_overflow);
assert!(d_tail.last_raw_protocol == Some(RawProtocol::Osc));
let mut c_gate = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!c_gate.apply_decoded(d_tail, ev_tail, &tb));
// ETX-aborted bounded paste finalized with final = true sets last_overflow and is rejected.
let mut d_paste = decoder();
let mut pb = Bytes::with_capacity(64);
rt::push_bytes(&mut pb, "\u{1b}[200~abcdef\u{03}\u{1b}[?62".as_bytes());
assert!(matches!(next_event_at(&pb, &mut d_paste, false, 10), Event::None));
decoder_compact(&mut d_paste, &mut pb);
rt::push_bytes(&mut pb, ";4c".as_bytes());
let ev_paste = next_event_at(&pb, &mut d_paste, true, 20);
assert!(matches!(ev_paste, Event::Unknown(_)));
assert!(d_paste.last_overflow);
assert!(d_paste.last_raw_protocol == Some(RawProtocol::Csi));
assert!(!c_gate.apply_decoded(d_paste, ev_paste, &pb));
assert!(!c_gate.sixel);
// Overlong CSI drain sets last_overflow; a subsequent streaming-paste chunk clears it.
let mut d_csi = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut cb = Bytes::with_capacity(300);
rt::push_bytes(&mut cb, "\u{1b}[".as_bytes());
for _i in 0u64..270 {
rt::push_byte(&mut cb, b'1');
}
rt::push_bytes(&mut cb, "~\u{1b}[200~hi\u{1b}[201~".as_bytes());
let ev_csi = next_event(&cb, &mut d_csi, true);
assert!(matches!(ev_csi, Event::Unknown(_)));
assert!(d_csi.last_overflow);
assert!(!c_gate.apply_decoded(d_csi, ev_csi, &cb));
let ev_sp = next_event(&cb, &mut d_csi, true);
assert!(matches!(ev_sp, Event::Paste(_)));
assert!(!d_csi.last_overflow);
assert!(!c_gate.apply_decoded(d_csi, ev_sp, &cb));
// Modified F3 (CSI 1;2R) is rejected as Event.Key; expected CPR is accepted; non-CPR CSI R is rejected.
let mut d_f3 = decoder();
let ev_f3 = next_event(b"\x1b[1;2R", &mut d_f3, true);
assert!(matches!(ev_f3, Event::Key { .. }));
assert!(!c_gate.apply_decoded(d_f3, ev_f3, b"\x1b[1;2R"));
assert!(!c_gate.cpr_startup_seen);
let mut d_cpr = decoder();
d_cpr.form.expect_cpr = true;
let ev_cpr = next_event(b"\x1b[1;2R", &mut d_cpr, true);
assert!(matches!(ev_cpr, Event::Unknown(_)));
assert!(d_cpr.last_is_cpr);
assert!(!c_gate.apply_decoded(d_cpr, Event::None, b"\x1b[1;2R"));
d_cpr.last_is_cpr = false;
assert!(!c_gate.apply_decoded(d_cpr, ev_cpr, b"\x1b[1;2R"));
d_cpr.last_is_cpr = true;
assert!(c_gate.apply_decoded(d_cpr, ev_cpr, b"\x1b[1;2R"));
assert!(c_gate.cpr_startup_seen);
Ok(())
});
}

#[test]
fn caps_from_term_env_clears_inherited_term_program_on_specific_term_mismatch() {
rt::testing::check(|| {
// (term, program, version, kind, mux, width, width_2027_off, notify, kitty_kbd, osc8)
let cases: [(Str, Str, Str, Kind, Mux, heme_ui_tokens::WidthMethod, heme_ui_tokens::WidthMethod, NotifyProto, bool, bool); 26] = [(Str::lit("xterm-kitty"), Str::lit("ghostty"), Str::lit("1.3.1"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Unicode, NotifyProto::Osc99, true, true), (Str::lit("xterm-kitty"), Str::lit("vscode"), Str::lit("1.99.0"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Unicode, NotifyProto::Osc99, true, true), (Str::lit("xterm-kitty"), Str::lit("konsole"), Str::lit("25.04.0"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Unicode, NotifyProto::Osc99, true, true), (Str::lit("xterm-kitty"), Str::lit("Windows Terminal"), Str::lit("1.22.0"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Unicode, NotifyProto::Osc99, true, true), (Str::lit("xterm-kitty"), Str::lit("alacritty"), Str::lit("0.15.0"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Unicode, NotifyProto::Osc99, true, true), (Str::lit("xterm-ghostty"), Str::lit("kitty"), Str::lit("0.49.0"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, true), (Str::lit("xterm-ghostty"), Str::lit("vscode"), Str::lit("1.99.0"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, true), (Str::lit("alacritty"), Str::lit("ghostty"), Str::lit("1.3.1"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, true, true), (Str::lit("alacritty"), Str::lit("konsole"), Str::lit("25.04.0"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, true, true), (Str::lit("rxvt-unicode-256color"), Str::lit("ghostty"), Str::lit("1.3.1"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, false), (Str::lit("rxvt-unicode-256color"), Str::lit("Windows Terminal"), Str::lit("1.22.0"), Kind::Unknown, Mux::None, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, false), (Str::lit("xterm-ghostty"), Str::lit("ghostty"), Str::lit("1.3.1"), Kind::Ghostty, Mux::None, heme_ui_tokens::WidthMethod::UnicodeWide, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, true), (Str::lit("xterm-ghostty"), Str::lit("libghostty"), Str::lit("1.3.1"), Kind::Libghostty, Mux::None, heme_ui_tokens::WidthMethod::UnicodeWide, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, true), (Str::lit("xterm-kitty"), Str::lit("kitty"), Str::lit("0.49.0"), Kind::Kitty, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Unicode, NotifyProto::Osc99, true, true), (Str::lit("alacritty"), Str::lit("alacritty"), Str::lit("0.15.0"), Kind::Alacritty, Mux::None, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, true, true), (Str::lit("rxvt-unicode-256color"), Str::lit("rxvt"), Str::lit("9.31.0"), Kind::Rxvt, Mux::None, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, false), (Str::lit("urxvt-256color"), Str::lit("urxvt"), Str::lit("9.31.0"), Kind::Rxvt, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, false), (Str::lit("vte-256color"), Str::lit("vte"), Str::lit("0.76.0"), Kind::Vte, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, false), (Str::lit("gnome-256color"), Str::lit("vte"), Str::lit("0.76.0"), Kind::Vte, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, false), (Str::lit("konsole-256color"), Str::lit("konsole"), Str::lit("25.04.0"), Kind::Konsole, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, true, false), (Str::lit("xterm-256color"), Str::lit("ghostty"), Str::lit("1.3.1"), Kind::Ghostty, Mux::None, heme_ui_tokens::WidthMethod::UnicodeWide, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::Osc777, true, true), (Str::lit("xterm-256color"), Str::lit("vscode"), Str::lit("1.99.0"), Kind::VSCode, Mux::None, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, false, true), (Str::lit("xterm-256color"), Str::lit("alacritty"), Str::lit("0.15.0"), Kind::Alacritty, Mux::None, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, true, true), (Str::lit("tmux-256color"), Str::lit("ghostty"), Str::lit("1.3.1"), Kind::Unknown, Mux::Tmux, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, true, false), (Str::lit("tmux-256color"), Str::lit("tmux"), Str::lit("3.6.0"), Kind::Tmux, Mux::Tmux, heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, true, false), (Str::lit("screen-256color"), Str::lit("kitty"), Str::lit("0.49.0"), Kind::Unknown, Mux::Screen, heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::Wcwidth, NotifyProto::None, true, false)];
for row in cases.iter() {
let (term, prog, ver, want_kind, want_mux, want_w, want_w0, want_notify, want_kk, want_osc8) = row;
let mut c = caps_from_term_env(&Env { term_name: rt::owned(&term), program: Some(rt::owned(&prog)), program_version: Some(rt::owned(&ver)), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(c.kind == *want_kind);
assert!(c.mux == *want_mux);
assert!(c.width_method == *want_w);
assert!(c.notify == *want_notify);
assert!(c.kitty_keyboard == *want_kk);
assert!(c.osc8 == *want_osc8);
assert!(c.explicit_cursor_pos == (matches!(*want_mux, Mux::Tmux | Mux::Screen) || term.starts_with("alacritty") || matches!(*want_kind, Kind::Alacritty)));
if matches!(*want_kind, Kind::Unknown) {
assert!(c.term_name == "" && c.term_version == "");
assert!(c.ver_major == 0 && c.ver_minor == 0 && c.ver_patch == 0);
assert!(!c.explicit_width);
} else {
assert!(c.term_name == *prog && c.term_version == *ver);
}
assert!(c.apply_reply_raw(b"\x1b[?2027;0$y"));
assert!(c.width_method == *want_w0);
}
let kitty_wt = caps_from_term_env(&Env { term_name: Str::lit("xterm-kitty"), has_wt_session: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(matches!(kitty_wt.kind, Kind::Unknown) && kitty_wt.osc8 && kitty_wt.osc52 && matches!(kitty_wt.notify, NotifyProto::Osc99));
let ghostty_vte = caps_from_term_env(&Env { term_name: Str::lit("xterm-ghostty"), has_vte: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(ghostty_vte.width_method == heme_ui_tokens::WidthMethod::Unicode);
let vte_osc8 = caps_from_term_env(&Env { term_name: Str::lit("vte-256color"), program: Some(Str::lit("vte")), program_version: Some(Str::lit("0.76.0")), vte_version: Some(Str::lit("7600")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None });
assert!(matches!(vte_osc8.kind, Kind::Vte) && vte_osc8.osc8 && vte_osc8.term_name == "vte");
for &term in ["xterm-kitty", "xterm-ghostty", "foot"].iter() {
let c = caps_from_term_env(&Env { term_name: rt::owned(&term), has_alacritty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!c.explicit_cursor_pos);
}
for &prog in ["ghostty", "zed"].iter() {
let c = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(rt::owned(&prog)), has_alacritty: true, colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!c.explicit_cursor_pos);
}
assert!(!caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_konsole: true, has_alacritty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }).explicit_cursor_pos);
assert!(caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("alacritty")), has_alacritty: true, colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }).explicit_cursor_pos);
assert!(caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }).explicit_cursor_pos);
assert!(caps_from_term_env(&Env { term_name: Str::lit("alacritty"), has_alacritty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }).explicit_cursor_pos);
Ok(())
});
}
