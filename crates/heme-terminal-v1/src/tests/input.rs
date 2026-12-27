//! `input_tests.blood`.
use super::support::*;
use crate::caps::{Caps, Glyphs, Kind};
use crate::host::PROBES;
use crate::input::escape::Step;
use crate::input::stream::{Decoder, MAX_SAVED, Mode, Pass};
use crate::input::{plain, *};
use crate::runtime::Runtime;

#[test]
fn extended_probe_asks_once_and_fences_the_batch_with_da1() {
    assert_eq!(PROBES, b"\x1bP+q524742\x1b\\\x1b[>q\x1b]11;?\x1b\\\x1b[?2031$p\x1b[?2027$p\x1b[?1016$p\x1b[?2026$p\x1b[?u\x1b[c");
    assert!(one("\x1bP1+r524742=38\x1b\\", Event::TrueColor));
    assert!(one(
        "\x1bP>|kitty(0.35)\x1b\\",
        Event::Version {
            kind: Kind::Kitty,
            version: (0, 35, 0)
        }
    ));
    assert!(one(
        "\x1bP>|Windows Terminal 1.22.0\x1b\\",
        Event::Version {
            kind: Kind::WindowsTerminal,
            version: (1, 22, 0)
        }
    ));
    assert!(one(
        "\x1bP>|Windows Terminal (1.22.0)\x1b\\",
        Event::Version {
            kind: Kind::WindowsTerminal,
            version: (1, 22, 0)
        }
    ));
    assert!(one(
        "\x1bP>|Windows Terminal v1.22.0\x1b\\",
        Event::Version {
            kind: Kind::WindowsTerminal,
            version: (1, 22, 0)
        }
    ));
    assert!(one(
        "\x1bP>|alacritty 0.13.0\x1b\\",
        Event::Version {
            kind: Kind::Alacritty,
            version: (0, 13, 0)
        }
    ));
    assert!(one(
        "\x1bP>|WezTerm 20240203-110809-5046fc22\x1b\\",
        Event::Version {
            kind: Kind::WezTerm,
            version: (65535, 0, 0)
        }
    ));
    assert!(one(
        "\x1bP>|WezTerm nightly\x1b\\",
        Event::Version {
            kind: Kind::WezTerm,
            version: (0, 0, 0)
        }
    ));
    assert!(one(
        "\x1bP>|tmux 3.4\x1b\\",
        Event::Version {
            kind: Kind::Tmux,
            version: (3, 4, 0)
        }
    ));
    assert!(one(
        "\x1bP>|tmux next-3.6\x1b\\",
        Event::Version {
            kind: Kind::Tmux,
            version: (3, 6, 0)
        }
    ));
    assert!(one(
        "\x1bP>|ghostty 1.0.0\x1b\\",
        Event::Version {
            kind: Kind::Ghostty,
            version: (1, 0, 0)
        }
    ));
    assert!(one(
        "\x1bP>|foot(1.16.2)\x1b\\",
        Event::Version {
            kind: Kind::Foot,
            version: (1, 16, 2)
        }
    ));
    assert!(one(
        "\x1bP>|iTerm2 3.5.0\x1b\\",
        Event::Version {
            kind: Kind::ITerm2,
            version: (3, 5, 0)
        }
    ));
    assert!(one(
        "\x1b]11;rgb:0/00/0000\x07",
        Event::Background {
            light: false,
            rgb: Some(0)
        }
    ));
    assert!(one(
        "\x1b[?997;2n",
        Event::Background {
            light: true,
            rgb: None
        }
    ));
    assert!(one("\x1b]11;rgb:f/zz/f\x07", unk(0, 16)));
}

fn dec(d: &mut Decoder, rx: &[u8], last: bool) -> Option<Event> {
    d.next(rx, last, 0, false)
}

fn at(d: &mut Decoder, rx: &[u8], last: bool, now: u64) -> Option<Event> {
    d.next(rx, last, now, false)
}

fn next_event(b: &[u8], d: &mut Decoder, last: bool) -> Option<Event> {
    d.next(b, last, 0, false)
}

fn next_event_at(b: &[u8], d: &mut Decoder, last: bool, now: u64) -> Option<Event> {
    d.next(b, last, now, false)
}

#[test]
fn an_abandoned_osc_expires_independently_and_subsequent_keys_survive() {
    let mut rx = Vec::<u8>::new();
    let mut d = Decoder::new();
    rx.push_str("\x1b]11;rgb:f/");
    assert_eq!(at(&mut d, &rx, false, 1), None);
    assert_eq!(d.deadline(rx.len(), false, 1), 1 + REPLY_TIMEOUT);
    assert_eq!(at(&mut d, &rx, true, 1 + ESC_TIMEOUT), None);
    assert_eq!(
        d.deadline(rx.len(), true, 1 + ESC_TIMEOUT),
        1 + REPLY_TIMEOUT
    );
    d.compact(&mut rx);
    rx.push_str("k\x03");
    assert_eq!(at(&mut d, &rx, false, 1 + REPLY_TIMEOUT), k(107u32, 0));
    assert_eq!(
        at(&mut d, &rx, false, 1 + REPLY_TIMEOUT),
        k(99u32, MOD_CTRL)
    );
    assert_eq!(d.at, rx.len());
}

#[test]
fn ctrl_c_interrupts_a_string_even_before_its_deadline() {
    let mut rx = Vec::<u8>::new();
    let mut d = Decoder::new();
    rx.push_str("\x1bP>|unfinished");
    assert_eq!(at(&mut d, &rx, false, 1), None);
    rx.push_str("\x03k");
    assert_eq!(at(&mut d, &rx, false, 2), k(99u32, MOD_CTRL));
    assert_eq!(at(&mut d, &rx, false, 2), k(107u32, 0));
    assert_eq!(d.at, rx.len());
}

#[test]
fn a_new_size_decodes_from_the_terminal_s_report_and_from_the_host_s() {
    assert!(one(
        "\x1b[48;24;80;480;1600t",
        Event::Resize {
            cols: 80,
            rows: 24,
            width: 1600,
            height: 480,
            inband: true
        }
    ));
    assert!(one(
        "\x1b[48:1;24:9;80;0;0t",
        Event::Resize {
            cols: 80,
            rows: 24,
            width: 0,
            height: 0,
            inband: true
        }
    ));
    assert!(one_report(
        "\x1b[=48;42;140;630;1260t",
        Event::Resize {
            cols: 140,
            rows: 42,
            width: 1260,
            height: 630,
            inband: false
        }
    ));
    assert!(one("\x1b[=48;42;140;630;1260t", unk(0, 22)));
    assert!(one("\x1b[8;24;80t", unk(0, 10)));
    assert!(one("\x1b[=8;24;80t", unk(0, 11)));
}

#[test]
fn the_host_s_size_report_interrupts_a_key_at_every_byte_and_the_key_survives() {
    for key in [
        "\x1b[A",
        "\x1b[1;5C",
        "\x1b[97;5u",
        "\x1bOP",
        "\u{e9}",
        "\x1b[24;2~",
    ] {
        assert!(weave_in(
            key,
            "\x1b[=48;42;140;0;0t",
            Event::Resize {
                cols: 140,
                rows: 42,
                width: 0,
                height: 0,
                inband: false
            },
            true
        ));
    }
}

#[test]
fn a_theme_reply_interrupts_and_resumes_ctrl_right() {
    let mut rx = Vec::<u8>::new();
    let mut d = Decoder::new();
    rx.push_str("\x1b[1;5");
    assert_eq!(dec(&mut d, &rx, false), None);
    rx.push_str("\x1b]11;rgb:f/f/f\x07Ck");
    assert_eq!(
        dec(&mut d, &rx, false),
        Event::Background {
            light: true,
            rgb: Some(0xffffff)
        }
    );
    d.compact(&mut rx);
    assert_eq!(dec(&mut d, &rx, false), k(KEY_RIGHT, MOD_CTRL));
    assert_eq!(dec(&mut d, &rx, false), k(107u32, 0));
    assert_eq!(d.at, rx.len());
}

fn weave_in(key: &str, reply: &str, report: Event, trusted: bool) -> bool {
    let mut plain = Decoder::new();
    let want = dec(&mut plain, key.as_bytes(), true).unwrap();
    assert!(matches!(want, Event::Key { .. }) && plain.at == key.len());
    (0..=key.len()).all(|cut| {
        let (head, tail) = key.as_bytes().split_at(cut);
        let mut rx = [head, reply.as_bytes(), tail].concat();
        let mut d = Decoder::new();
        let first = d.next(&rx, true, 0, trusted);
        d.compact(&mut rx);
        let second = d.next(&rx, true, 0, trusted);
        let (a, b) = if cut == key.len() {
            (want, report)
        } else {
            (report, want)
        };
        first == a && second == b && d.at == rx.len()
    })
}

fn weave(key: &str, reply: &str, report: Event) -> bool {
    weave_in(key, reply, report, false)
}

#[test]
fn replies_at_every_byte_boundary_preserve_multibyte_keys() {
    let keys = [
        "é",
        "東",
        "🦀",
        "\x1ba",
        "\x1b\x01",
        "\x1b🦀",
        "\x1b\x1b",
        "\x1b]",
        "\x1bP",
        "\x1bOA",
        "\x1bOB",
        "\x1bOC",
        "\x1bOD",
        "\x1bOH",
        "\x1bOF",
        "\x1bOP",
        "\x1bOQ",
        "\x1bOR",
        "\x1bOS",
        "\x1bOM",
        "\x1b[A",
        "\x1b[B",
        "\x1b[1;5C",
        "\x1b[D",
        "\x1b[H",
        "\x1b[F",
        "\x1b[P",
        "\x1b[Q",
        "\x1b[R",
        "\x1b[S",
        "\x1b[Z",
        "\x1b[1~",
        "\x1b[2~",
        "\x1b[3~",
        "\x1b[4~",
        "\x1b[5~",
        "\x1b[6~",
        "\x1b[7~",
        "\x1b[8~",
        "\x1b[11~",
        "\x1b[12~",
        "\x1b[13;2:3~",
        "\x1b[14~",
        "\x1b[15~",
        "\x1b[17~",
        "\x1b[18~",
        "\x1b[19~",
        "\x1b[20~",
        "\x1b[21~",
        "\x1b[23~",
        "\x1b[24;2~",
        "\x1b[97:65;2u",
        "\x1b[1;3:2A",
        "\x1b[97;1:3u",
    ];
    for key in keys {
        assert!(weave(
            key,
            "\x1b]11;rgb:f/f/f\x07",
            Event::Background {
                light: true,
                rgb: Some(0xffffff)
            }
        ));
        assert!(weave(
            key,
            "\x1bP>|kitty\x1b\\",
            Event::Version {
                kind: Kind::Kitty,
                version: (0, 0, 0)
            }
        ));
        assert!(weave(key, "\x1b[?62;1c", Event::DeviceAttrs));
    }
}

#[test]
fn a_recognized_theme_reply_survives_esc_timeout_and_first_paint() {
    let mut d = Decoder::new();
    let mut rx = Vec::<u8>::new();
    rx.push_str("\x1b]11;rgb:ffff/");
    assert_eq!(dec(&mut d, &rx, false), None);
    assert_eq!(dec(&mut d, &rx, true), None);
    d.compact(&mut rx);
    rx.push_str("ffff/ffff\x07k");
    assert_eq!(
        dec(&mut d, &rx, false),
        Event::Background {
            light: true,
            rgb: Some(0xffffff)
        }
    );
    assert_eq!(dec(&mut d, &rx, false), k(107u32, 0));
    assert_eq!(d.at, rx.len());
}

fn version_length(n: usize) -> bool {
    let mut b = b"\x1bP>|wezterm ".to_vec();
    b.resize(n - 2, b'0');
    b.push(27);
    let mut d = Decoder::new();
    let waiting = dec(&mut d, &b, true).is_none();
    d.compact(&mut b);
    let bounded = b.len() <= 128;
    b.push_str("\\k");
    let framed = match dec(&mut d, &b, false) {
        Some(Event::Version {
            kind: Kind::WezTerm,
            ..
        }) => n == 128,
        Some(Event::Unknown { .. }) => n > 128,
        _ => false,
    };
    waiting && bounded && framed && dec(&mut d, &b, false) == k(107u32, 0) && d.at == b.len()
}

#[test]
fn string_length_limit_drains_through_split_st_without_releasing_payload() {
    assert!(version_length(128));
    assert!(version_length(129));
    assert!(version_length(240));
}

#[test]
fn unmatched_probe_prefixes_frame_unknown_strings_instead_of_leaking_payload_as_keys() {
    assert!(one(
        "\x1bP",
        Event::Key {
            code: 80,
            mods: MOD_ALT,
            kind: KeyKind::Press,
            key: 112,
            us_key: None
        }
    ));
    assert!(one("\x1b]", k(93u32, MOD_ALT)));
    assert!(two("\x1bPx\x1b\\\x1b]x\x07", unk(0, 5), unk(5, 4)));
    let mut rx = Vec::<u8>::new();
    rx.push_str("\x1bPx");
    let mut d = Decoder::new();
    assert_eq!(at(&mut d, &rx, true, 1), None);
    rx.push_str("k");
    assert_eq!(at(&mut d, &rx, false, 1 + REPLY_TIMEOUT), k(b'k', 0));
}

fn program_parity(chosen: Option<&str>) -> bool {
    // An xterm, so that TERM_PROGRAM is not taken for that of an outer terminal.
    let caps = Caps::from_env(|v| match v {
        "TERM" => Some("xterm-256color".into()),
        "TERM_PROGRAM" => Some("wezterm".into()),
        "BLOOD_TERM_GLYPHS" => chosen.map(String::from),
        _ => None,
    });
    let mut d = Decoder::new();
    let event = dec(&mut d, b"\x1bP>|wezterm 20240203\x1b\\", false);
    let octants = matches!(event, Some(Event::Version { kind, .. }) if kind.is_modern());
    octants && (caps.glyphs == Glyphs::Octant) == chosen.is_none()
}

#[test]
fn xtversion_and_term_program_share_the_octant_classifier_and_override() {
    assert!(program_parity(None));
    assert!(program_parity(Some("ascii")));
}

/// All of `s`, read as final input, is the one event `want`.
fn one(s: &str, want: Event) -> bool {
    let mut d = Decoder::new();
    next_event(s.as_bytes(), &mut d, true) == want && d.at == s.len()
}

/// `one` for a report that the host made up.
fn one_report(s: &str, want: Event) -> bool {
    let mut d = Decoder::new();
    d.next(s.as_bytes(), true, 0, true) == want && d.at == s.len()
}

fn two(s: &str, a: Event, b: impl Into<Option<Event>>) -> bool {
    let mut d = Decoder::new();
    next_event(s.as_bytes(), &mut d, true) == a
        && next_event(s.as_bytes(), &mut d, true) == b.into()
        && d.at == s.len()
}

/// Without final input, every shorter prefix of `s` gives no event and is not consumed.
fn prefixes_wait(s: &str) -> bool {
    no_allocs(|| {
        (1..s.len()).all(|n| {
            let mut d = Decoder::new();
            next_event(&s.as_bytes()[..n], &mut d, false).is_none() && d.at == 0
        })
    })
}

#[test]
fn utf8_widths_advance_to_the_next_key_and_reject_a_lone_continuation() {
    let mut raw = "aé東🦀?".as_bytes().to_vec();
    raw[10] = 0x80;
    {
        let input = &raw[..];
        let mut d = Decoder::new();
        assert!(next_event(input, &mut d, false) == k(97u32, 0));
        assert!(next_event(input, &mut d, false) == k(233u32, 0));
        assert!(next_event(input, &mut d, false) == k(0x6771u32, 0));
        assert!(next_event(input, &mut d, false) == k(0x1f980u32, 0));
        assert!(next_event(input, &mut d, false) == unk(10, 1));
        assert_eq!(d.at, input.len());
    }
}

/// `ED BC B9` is UTF-8's encoding of a surrogate, which no scalar may be: it used to decode as
/// `0xdf39` and hand an app a scalar `std.text.Char` traps on, killing a running TUI
/// (`apps/monitor/FINDINGS.md`). Each byte is now its own unknown span, and the input after it
/// still decodes.
#[test]
fn a_utf_8_surrogate_is_unknown_bytes_not_a_scalar_an_app_s_char_traps_on() {
    let mut raw = Vec::new();
    raw.push(0xed);
    raw.push(0xbc);
    raw.push(0xb9);
    raw.push(107);
    {
        let input = &raw[..];
        let mut d = Decoder::new();
        assert!(next_event(input, &mut d, true) == unk(0, 1));
        assert!(next_event(input, &mut d, true) == unk(1, 1));
        assert!(next_event(input, &mut d, true) == unk(2, 1));
        assert!(next_event(input, &mut d, true) == k(107u32, 0));
        assert_eq!(d.at, input.len());
    }
}

#[test]
fn legacy_keys_control_bytes_and_utf8_text() {
    let text = one("a", k(97u32, 0))
        && one(
            "Q",
            Event::Key {
                code: 81,
                mods: 0,
                kind: KeyKind::Press,
                key: 113,
                us_key: None,
            },
        )
        && one("é", k(233u32, 0))
        && one("東", k(0x6771u32, 0))
        && one("🦀", k(0x1f980u32, 0));
    let controls = one("\r", k(KEY_ENTER, 0))
        && one("\t", k(KEY_TAB, 0))
        && one("\x7f", k(KEY_BACKSPACE, 0))
        && one("\x08", k(KEY_BACKSPACE, 0))
        && one("\x01", k(97u32, MOD_CTRL))
        && one("\x1a", k(122u32, MOD_CTRL))
        && one("\x00", k(32u32, MOD_CTRL))
        && one("\x1c", k(92u32, MOD_CTRL));
    let alt = one("\x1b", k(KEY_ESCAPE, 0))
        && one("\x1ba", k(97u32, MOD_ALT))
        && one("\x1b\x01", k(97u32, MOD_CTRL | MOD_ALT))
        && one("\x1bé", k(233u32, MOD_ALT))
        && one("\x1b\x1b", k(KEY_ESCAPE, MOD_ALT))
        && one("\x1b[", k(91u32, MOD_ALT))
        && one(
            "\x1bO",
            Event::Key {
                code: 79,
                mods: MOD_ALT,
                kind: KeyKind::Press,
                key: 111,
                us_key: None,
            },
        );
    assert!(text);
    assert!(controls);
    assert!(alt);
}

#[test]
fn legacy_csi_and_ss3_keys_with_modifiers() {
    let arrows = one("\x1b[A", k(KEY_UP, 0))
        && one("\x1b[B", k(KEY_DOWN, 0))
        && one("\x1b[1;5C", k(KEY_RIGHT, MOD_CTRL))
        && one("\x1b[1;2D", k(KEY_LEFT, MOD_SHIFT))
        && one("\x1bOA", k(KEY_UP, 0))
        && one("\x1b[H", k(KEY_HOME, 0))
        && one("\x1bOF", k(KEY_END, 0));
    let fkeys = one("\x1bOP", k(KEY_F1, 0))
        && one("\x1bOS", k(KEY_F1 + 3, 0))
        && one("\x1b[R", k(KEY_F1 + 2, 0))
        && one("\x1b[1;3Q", k(KEY_F1 + 1, MOD_ALT))
        && one("\x1b[15~", k(KEY_F1 + 4, 0))
        && one("\x1b[21~", k(KEY_F1 + 9, 0))
        && one("\x1b[24;2~", k(KEY_F1 + 11, MOD_SHIFT))
        && one("\x1b[11~", k(KEY_F1, 0));
    let tilde = one("\x1b[2~", k(KEY_INSERT, 0))
        && one("\x1b[3;5~", k(KEY_DELETE, MOD_CTRL))
        && one("\x1b[1~", k(KEY_HOME, 0))
        && one("\x1b[8~", k(KEY_END, 0))
        && one("\x1b[5~", k(KEY_PAGE_UP, 0))
        && one("\x1b[6~", k(KEY_PAGE_DOWN, 0))
        && one("\x1b[Z", k(KEY_TAB, MOD_SHIFT))
        && one("\x1bOM", k(KEY_ENTER, 0));
    assert!(arrows);
    assert!(fkeys);
    assert!(tilde);
}

#[test]
fn kitty_keys_report_mods_and_event_kinds() {
    let keys = one("\x1b[97;5u", k(97u32, MOD_CTRL))
        && one("\x1b[27u", k(KEY_ESCAPE, 0))
        && one("\x1b[13;2u", k(KEY_ENTER, MOD_SHIFT))
        && one(
            "\x1b[97:65;2u",
            Event::Key {
                code: 65,
                mods: MOD_SHIFT,
                kind: KeyKind::Press,
                key: 97,
                us_key: None,
            },
        )
        && one("\x1b[57399;9u", k(57399u32, MOD_SUPER))
        && one("\x1b[127;3u", k(KEY_BACKSPACE, MOD_ALT));
    let kinds = one(
        "\x1b[97;1:3u",
        Event::Key {
            code: 97,
            mods: 0,
            kind: KeyKind::Release,
            key: 97,
            us_key: None,
        },
    ) && one(
        "\x1b[1;3:2A",
        Event::Key {
            code: KEY_UP,
            mods: MOD_ALT,
            kind: KeyKind::Repeat,
            key: KEY_UP,
            us_key: None,
        },
    ) && one(
        "\x1b[3;1:3~",
        Event::Key {
            code: KEY_DELETE,
            mods: 0,
            kind: KeyKind::Release,
            key: KEY_DELETE,
            us_key: None,
        },
    ) && one("\x1b[13~", k(KEY_F1 + 2, 0));
    assert!(keys);
    assert!(kinds);
}

#[test]
fn probe_replies_focus_driver_waits_and_unknown_sequences() {
    let replies = one("\x1b[?1u", Event::KittyFlags(1))
        && one("\x1b[?62;22c", Event::DeviceAttrs)
        && one("\x1b[?1;2c", Event::DeviceAttrs)
        && one(
            "\x1b[?2026;2$y",
            Event::Mode {
                mode: 2026,
                value: 2,
            },
        )
        && one(
            "\x1b[?2026;0$y",
            Event::Mode {
                mode: 2026,
                value: 0,
            },
        );
    let focus = one("\x1b[I", Event::Focus(true)) && one("\x1b[O", Event::Focus(false));
    let unknown = two("\x1b[5xq", unk(0, 4), k(113u32, 0))
        && two("\x1bOZq", unk(0, 3), k(113u32, 0))
        && two("\x1b[201~a", unk(0, 6), k(97u32, 0))
        && two("\x1b[1\x1ba", unk(0, 3), k(97u32, MOD_ALT));
    let waits = one("\x1b[=3;7w", Event::Frames { n: 3, mark: 7 })
        && one("\x1b[=2w", Event::Frames { n: 2, mark: 0 });
    assert!(replies);
    assert!(focus);
    assert!(unknown);
    assert!(waits);
}

#[test]
fn the_probe_replies_drive_the_encoder() {
    // The shorter questions of Blood's `write_probe` are the end of the ones that are asked here.
    for ask in ["\x1b[?2026$p", "\x1b[?u\x1b[c"] {
        let at = PROBES.windows(ask.len()).any(|w| w == ask.as_bytes());
        assert!(at, "{ask:?}");
    }
    let caps = Caps::from_env(|_| None);
    let mut rt = Runtime::new((80, 24, 0, 0), caps);
    assert!(!rt.is_synchronized());
    let mut seen = 0;
    for e in rt.decode(b"\x1b[?2026;1$y\x1b[?0u\x1b[?62c", false, 0) {
        seen += match e {
            Event::Mode { .. } => 1,
            Event::KittyFlags(_) => 10,
            Event::DeviceAttrs => 100,
            _ => 1000,
        };
        rt.route(e);
    }
    assert_eq!(seen, 111);
    assert!(rt.is_synchronized());
}

#[test]
fn sgr_mouse_press_release_drag_move_and_wheel() {
    let press = one(
        "\x1b[<0;10;5M",
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 9,
            row: 4,
            mods: 0,
            sub: (128, 128),
        },
    ) && one(
        "\x1b[<2;1;1m",
        Event::Mouse {
            kind: MouseKind::Release,
            button: 2,
            col: 0,
            row: 0,
            mods: 0,
            sub: (128, 128),
        },
    ) && one(
        "\x1b[<20;300;200M",
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 299,
            row: 199,
            mods: MOD_CTRL | MOD_SHIFT,
            sub: (128, 128),
        },
    ) && one(
        "\x1b[<129;4;4M",
        Event::Mouse {
            kind: MouseKind::Press,
            button: 5,
            col: 3,
            row: 3,
            mods: 0,
            sub: (128, 128),
        },
    );
    let motion = one(
        "\x1b[<32;11;5M",
        Event::Mouse {
            kind: MouseKind::Drag,
            button: 0,
            col: 10,
            row: 4,
            mods: 0,
            sub: (128, 128),
        },
    ) && one(
        "\x1b[<35;7;2M",
        Event::Mouse {
            kind: MouseKind::Move,
            button: 3,
            col: 6,
            row: 1,
            mods: 0,
            sub: (128, 128),
        },
    ) && one(
        "\x1b[<40;7;2M",
        Event::Mouse {
            kind: MouseKind::Drag,
            button: 0,
            col: 6,
            row: 1,
            mods: MOD_ALT,
            sub: (128, 128),
        },
    );
    let wheel = one(
        "\x1b[<64;3;3M",
        Event::Mouse {
            kind: MouseKind::ScrollUp,
            button: 0,
            col: 2,
            row: 2,
            mods: 0,
            sub: (128, 128),
        },
    ) && one(
        "\x1b[<65;3;3M",
        Event::Mouse {
            kind: MouseKind::ScrollDown,
            button: 1,
            col: 2,
            row: 2,
            mods: 0,
            sub: (128, 128),
        },
    ) && one(
        "\x1b[<66;3;3M",
        Event::Mouse {
            kind: MouseKind::ScrollLeft,
            button: 2,
            col: 2,
            row: 2,
            mods: 0,
            sub: (128, 128),
        },
    ) && one(
        "\x1b[<67;3;3M",
        Event::Mouse {
            kind: MouseKind::ScrollRight,
            button: 3,
            col: 2,
            row: 2,
            mods: 0,
            sub: (128, 128),
        },
    );
    assert!(press);
    assert!(motion);
    assert!(wheel);
}

#[test]
fn bracketed_paste_is_one_span_and_waits_for_its_end() {
    let whole = two("\x1b[200~hi\x1b[Ax\x1b[201~q", pasted(6, 6), k(113u32, 0))
        && one("\x1b[200~\x1b[201~", pasted(6, 0))
        && one("\x1b[200~cut", pasted(6, 3));
    let mut buf = Vec::<u8>::new();
    let mut d = Decoder::new();
    buf.push_str("z\x1b[200~ab\x1b[2");
    let e1 = next_event(&buf, &mut d, false);
    let e2 = next_event(&buf, &mut d, false);
    let waits = e1 == k(122u32, 0) && e2.is_none() && d.at == 1 && d.scan == 7;
    d.compact(&mut buf);
    let compacted = d.at == 0 && d.scan == 6 && buf.len() == 11;
    buf.push_str("01~!");
    let e3 = next_event(&buf, &mut d, false);
    let e4 = next_event(&buf, &mut d, false);
    let done = e3 == pasted(6, 2) && e4 == k(33u32, 0) && d.scan == 0;
    assert!(whole);
    assert!(waits);
    assert!(compacted);
    assert!(done);
}

/// At `let mut cut_utf8 = {`: The first two bytes of "東" (e6 9d b1), then a bad lead byte
/// 0xff.
#[test]
fn split_sequences_wait_for_the_rest() {
    for csi in ["\x1b[1;5C", "\x1b[<35;100;20M", "\x1b[?2026;2$y", "\x1bOP"] {
        assert!(prefixes_wait(csi));
    }
    for text in ["東", "🦀", "\x1bé"] {
        assert!(prefixes_wait(text));
    }
    assert!(two("\x1b[1;5", unk(0, 5), None));
    let cut = &"東".as_bytes()[..2];
    let mut d = Decoder::new();
    assert_eq!(next_event(cut, &mut d, false), None);
    assert_eq!(next_event(cut, &mut d, true), unk(0, 2));
    assert_eq!(d.at, 2);
    let broken = [0xE6, 0xFF, 0xB1];
    let mut d2 = Decoder::new();
    assert_eq!(next_event(&broken, &mut d2, false), unk(0, 1));
    assert_eq!(next_event(&broken, &mut d2, false), unk(1, 1));
    assert_eq!(next_event(&broken, &mut d2, false), unk(2, 1));
}

#[test]
fn long_csi_and_huge_numbers_cannot_overflow_or_stall() {
    let mut input = [57; 320];
    input[..2].copy_from_slice(b"\x1b[");
    input[318..].copy_from_slice(b"mk");
    let mut d = Decoder::new();
    assert_eq!(next_event(&input, &mut d, false), unk(0, 319));
    assert_eq!(next_event(&input, &mut d, false), k(b'k', 0));
    assert_eq!(d.at, 320);
    assert!(one("\x1b[99999999999999999999999;5u", unk(0, 28)));
}

fn count_events(input: &[u8]) -> usize {
    let mut d = Decoder::new();
    no_allocs(|| std::iter::from_fn(|| next_event(input, &mut d, true)).count())
}

#[test]
fn decoding_makes_zero_heap_allocations() {
    let input =
        "ab東\x1b[1;5C\x1b[97;5u\x1b[<0;10;5M\x1b[200~paste\x1b[201~\x1b[I\x1bOP\x1b[?2026;1$y\x1b";
    for _ in 0..16 {
        assert_eq!(count_events(input.as_bytes()), 11);
    }
}

#[test]
fn random_bytes_always_make_progress() {
    let mut r = Random(1);
    for _ in 0..1000 {
        // More of the bytes that sequences are made of, so that the decoder's branches are hit.
        let n = 1 + r.below(32);
        let input: Vec<u8> = (0..n)
            .map(|_| match r.next() as u8 {
                0..b'@' => 27,
                b'@'..b'`' => b'[',
                b'`'..b'p' => b'<',
                b'p'..128 => b';',
                b => b,
            })
            .collect();
        let mut d = Decoder::new();
        let mut prev = 0;
        let mut steps = 0;
        while next_event(&input, &mut d, true).is_some() {
            assert!(
                (d.at > prev || steps == 0) && d.at <= n && steps <= n,
                "{input:?}"
            );
            (prev, steps) = (d.at, steps + 1);
        }
        assert_eq!(d.at, n, "{input:?}");
    }
}

/// Every event `rx` decodes to as final input, compacting after each as a host does.
fn all(src: &[u8]) -> Vec<Event> {
    let mut b = src.to_vec();
    let mut d = Decoder::new();
    let mut out = vec![];
    while let Some(e) = dec(&mut d, &b, true) {
        out.push(e);
        d.compact(&mut b);
    }
    out
}

/// A Kitty key whose text is more than one scalar (`e` and a combining acute; a family emoji
/// joined by ZWJ, as text with no key) arrives whole: the key with the first scalar, then each
/// other one as text (key 0) with the key's mods and kind, before what follows; also when a reply
/// interrupts the key at any byte, so part of it sits in the decoder's saved prefix.
#[test]
fn a_kitty_key_s_text_of_several_scalars_arrives_whole() {
    let key = "\x1b[101;3:2;101:769u";
    let want = vec![
        Event::Key {
            code: 101,
            mods: MOD_ALT,
            kind: KeyKind::Repeat,
            key: 101,
            us_key: None,
        },
        Event::Key {
            code: 769,
            mods: MOD_ALT,
            kind: KeyKind::Repeat,
            key: 0,
            us_key: None,
        },
        k(120u32, 0),
    ];
    let mut rx = Vec::<u8>::new();
    rx.push_str(key);
    rx.push_str("x");
    assert_eq!(all(&rx), want);
    rx.clear();
    rx.push_str("\x1b[0;;128104:8205:128105u");
    let family = all(&rx);
    assert_eq!(family.len(), 3);
    assert!(types(&family[0], 128104));
    assert!(types(&family[1], 8205));
    assert!(types(&family[2], 128105));
    let reply = Event::DeviceAttrs;
    for cut in 1..key.len() {
        rx.clear();
        rx.push_str(&key[..cut]);
        rx.push_str("\x1b[?62;1c");
        rx.push_str(&key[cut..]);
        rx.push_str("x");
        let got = all(&rx);
        assert_eq!(got.len(), 4);
        assert_eq!(got[0], reply);
        assert_eq!(got[1], want[0]);
        assert_eq!(got[2], want[1]);
        assert_eq!(got[3], want[2]);
    }
}

#[test]
fn oversized_resize_reports_clamp_cell_dimensions_and_csi_8_reports_stay_unknown() {
    assert!(one("\x1b[8;65535;65535t", unk(0, 16)));
    assert!(one(
        "\x1b[48;65535;65535;0;0t",
        Event::Resize {
            cols: MAX_COLS,
            rows: MAX_ROWS,
            width: 0,
            height: 0,
            inband: true
        }
    ));
    assert!(one_report(
        "\x1b[=48;65535;65535;0;0t",
        Event::Resize {
            cols: MAX_COLS,
            rows: MAX_ROWS,
            width: 0,
            height: 0,
            inband: false
        }
    ));
}

#[test]
fn adversarial_csi_overflow_decstbm_and_malformed_ecma_48_ordering() {
    assert!(one("\x1b[99999999999999999999A", k(KEY_UP, 0)));
    assert!(one("\x1b[0;0r", unk(0, 6)));
    assert!(one("\x1b[1?2u", unk(0, 6)));
    assert!(one("\x1b[?2026;1!$y", unk(0, 12)));
    assert!(one("\x1b[?2026;1$2y", unk(0, 12)));
    assert!(two("\x1b[200?~a", unk(0, 7), k(97u32, 0)));
}

#[test]
fn adversarial_kitty_keys_reject_utf_16_surrogates_across_key_text_shifted_and_base() {
    assert!(one("\x1b[55296u", unk(0, 8)));
    assert!(one("\x1b[57343u", unk(0, 8)));
    assert!(one("\x1b[97;1;55296u", k(97u32, 0)));
    assert!(one(
        "\x1b[97:55296;2u",
        Event::Key {
            code: 97,
            mods: MOD_SHIFT,
            kind: KeyKind::Press,
            key: 97,
            us_key: None
        }
    ));
    assert!(one(
        "\x1b[97:65:57343;1u",
        Event::Key {
            code: 97,
            mods: 0,
            kind: KeyKind::Press,
            key: 97,
            us_key: None
        }
    ));
    let mut rx = Vec::<u8>::new();
    rx.push_str("\x1b[97;1;65:55296:66u");
    let evs = all(&rx);
    assert_eq!(evs.len(), 2);
    assert!(types(&evs[0], 65));
    assert!(types(&evs[1], 66));
}

#[test]
fn adversarial_unterminated_osc_and_dcs_stay_memory_bounded_and_saturate_deadlines() {
    let mut d = Decoder::new();
    let mut rx = Vec::<u8>::new();
    rx.push_str("\x1b]11;rgb:");
    for _chunk in 0..16 {
        for _i in 0..256 {
            rx.push(48);
        }
        assert_eq!(at(&mut d, &rx, false, 10), None);
        d.compact(&mut rx);
        assert!(rx.len() <= 128);
    }
    rx.push_str("z");
    assert_eq!(at(&mut d, &rx, false, 10 + REPLY_TIMEOUT), k(122u32, 0));
    // Unterminated DCS expires cleanly too.
    let mut d2 = Decoder::new();
    let mut rx2 = Vec::<u8>::new();
    rx2.push_str("\x1bP>|");
    for _i in 0..300 {
        rx2.push(97);
    }
    assert_eq!(at(&mut d2, &rx2, false, 5), None);
    d2.compact(&mut rx2);
    assert_eq!(rx2.len(), 0);
    rx2.push_str("q");
    assert_eq!(at(&mut d2, &rx2, false, 5 + REPLY_TIMEOUT), k(113u32, 0));
    // Near-u64::MAX monotonic clock saturates instead of trapping.
    let mut d3 = Decoder::new();
    let mut rx3 = Vec::<u8>::new();
    rx3.push_str("\x1b]11;rgb:f/");
    let huge_now = 0xffff_ffff_ffff_fff0;
    assert_eq!(at(&mut d3, &rx3, false, huge_now), None);
    assert_eq!(
        d3.deadline(rx3.len(), false, huge_now),
        0xffff_ffff_ffff_ffff
    );
    let d4 = Decoder::new();
    let rx4 = [27];
    assert_eq!(
        d4.deadline(rx4.len(), false, huge_now),
        0xffff_ffff_ffff_ffff
    );
}

#[test]
fn adversarial_split_multibyte_utf_8_across_1_byte_chunks_and_overlong_forms() {
    let raw = "é東🦀\x1b🦀e\u{301}".as_bytes().to_vec();
    let mut d = Decoder::new();
    let mut rx = Vec::<u8>::new();
    let mut got = vec![];
    for (i, b) in raw.iter().enumerate() {
        rx.push(*b);
        while let Some(ev) = at(&mut d, &rx, false, i as u64 + 1) {
            got.push(ev);
            d.compact(&mut rx);
        }
    }
    assert_eq!(got.len(), 6);
    assert_eq!(got[0], k(233u32, 0));
    assert_eq!(got[1], k(0x6771u32, 0));
    assert_eq!(got[2], k(0x1f980u32, 0));
    assert_eq!(got[3], k(0x1f980u32, MOD_ALT));
    assert_eq!(got[4], k(101u32, 0));
    assert_eq!(got[5], k(0x301u32, 0));
    // Overlong 2/3-byte slash and >U+10FFFF rejected cleanly, following b'k' survives.
    let bad = [0xc0, 0xaf, 0xe0, 0x80, 0xaf, 0xf4, 0x90, 0x80, 0x80, 107];
    let mut bad_rx = Vec::<u8>::new();
    bad_rx.extend(bad);
    let bad_evs = all(&bad_rx);
    assert_eq!(bad_evs.len(), 10);
    assert_eq!(bad_evs[9], k(107u32, 0));
    for e in &bad_evs[..9] {
        assert!(is_unknown(Some(*e)));
    }
}

#[test]
fn paste_scan_skips_stray_esc_bytes_and_long_osc_skips_stray_esc_before_st() {
    let mut raw = Vec::<u8>::new();
    raw.push_str("\x1b[200~hello ");
    raw.push(27);
    raw.push_str("[202~ mid ");
    raw.push(27);
    raw.push_str("X tail\x1b[201~\x1b]11;");
    for _i in 0..140 {
        raw.push(b'a');
    }
    raw.push(27);
    raw.push(b'x');
    raw.push(27);
    raw.push(27);
    raw.push(b'\\');
    raw.push_str("z");
    {
        let view = &raw[..];
        let mut d = Decoder::new();
        let ev1 = next_event_at(view, &mut d, false, 100);
        assert!(matches!(ev1, Some(Event::Paste { len: 24, .. })));
        let ev2 = next_event_at(view, &mut d, false, 100);
        assert!(is_unknown(ev2));
        let ev3 = next_event_at(view, &mut d, false, 100);
        assert!(ev3 == k(b'z', 0));
    }
}

#[test]
fn p0_term_1_unknown_osc_dcs_apc_pm_sos_strings_are_framed_and_never_leak_as_keystrokes() {
    // OSC 10 foreground reply decodes cleanly; unknown OSCs (52, 0, empty ST/BEL) stay Unknown.
    assert!(two(
        "\x1b]10;rgb:ffff/ffff/ffff\x07q",
        Event::Foreground(0xffffff),
        k(b'q', 0)
    ));
    assert!(two("\x1b]52;c;SGVsbG8=\x1b\\q", unk(0, 17), k(b'q', 0)));
    assert!(two("\x1b]0;rm -rf /\x07k", unk(0, 13), k(b'k', 0)));
    assert!(two("\x1b]\x1b\\k", unk(0, 4), k(b'k', 0)));
    assert!(two("\x1b]\x07k", unk(0, 3), k(b'k', 0)));
    // Unknown DCS (unrecognized XTGETTCAP, DECRQSS).
    assert!(two(
        "\x1bP1+r544e=787465726d\x1b\\q",
        unk(0, 22),
        k(b'q', 0)
    ));
    assert!(two("\x1bP1$r0m\x1b\\k", unk(0, 9), k(b'k', 0)));
    // Unknown APC (Kitty graphics), PM, and SOS.
    assert!(two("\x1b_Gi=1;OK\x1b\\q", unk(0, 11), k(b'q', 0)));
    assert!(two("\x1b^delete-all\x1b\\k", unk(0, 14), k(b'k', 0)));
    assert!(two("\x1bXsecret-payload\x1b\\m", unk(0, 18), k(b'm', 0)));
    // Bare 2-byte ESC introducers with final=true still decode as Alt keys.
    assert!(one("\x1b]", k(b']', MOD_ALT)));
    assert!(one(
        "\x1bP",
        Event::Key {
            code: 'P' as u32,
            mods: MOD_ALT,
            kind: KeyKind::Press,
            key: 'p' as u32,
            us_key: None
        }
    ));
    assert!(one("\x1b_", k(b'_', MOD_ALT)));
    assert!(one("\x1b^", k(b'^', MOD_ALT)));
    assert!(one(
        "\x1bX",
        Event::Key {
            code: 'X' as u32,
            mods: MOD_ALT,
            kind: KeyKind::Press,
            key: 'x' as u32,
            us_key: None
        }
    ));
    // Streaming >128 B unknown APC stays memory-bounded and swallows through split ST.
    let mut rx = Vec::<u8>::new();
    let mut d = Decoder::new();
    rx.push_str("\x1b_Ga=T,q=2;");
    for _c in 0..8 {
        for _i in 0..200 {
            rx.push(b'y');
        }
        assert_eq!(at(&mut d, &rx, false, 100), None);
        d.compact(&mut rx);
        assert!(rx.len() <= 128);
    }
    rx.push(27);
    assert_eq!(at(&mut d, &rx, false, 101), None);
    d.compact(&mut rx);
    rx.push_str("\\z");
    assert!(is_unknown(at(&mut d, &rx, false, 102)));
    assert_eq!(at(&mut d, &rx, false, 102), k(b'z', 0));
    // Unknown APC interrupting a partial key preserves the key.
    rx.clear();
    let mut d2 = Decoder::new();
    rx.push_str("\x1b[1;5\x1b_Gi=7;OK\x1b\\C");
    assert!(is_unknown(at(&mut d2, &rx, false, 10)));
    d2.compact(&mut rx);
    assert_eq!(at(&mut d2, &rx, false, 10), k(KEY_RIGHT, MOD_CTRL));
}

#[test]
fn p0_term_1_valid_64b_kitty_csi_decodes_and_256b_csi_drains_through_final_byte_without_leaking() {
    // 16-scalar Kitty text (~130 B > old 64 B cap, <= 256 B MAX_CSI).
    let mut kbuf = Vec::<u8>::new();
    kbuf.push_str("\x1b[0;;");
    for i in 0..16 {
        if i > 0 {
            kbuf.push(b':');
        }
        kbuf.push_str(&(128512 + i).to_string());
    }
    kbuf.push(b'u');
    kbuf.push(b'k');
    assert!(kbuf.len() > 64);
    assert!(kbuf.len() <= 256);
    let kevs = all(&kbuf);
    assert_eq!(kevs.len(), 17);
    for (i, e) in kevs[..16].iter().enumerate() {
        assert!(types(e, 128512 + i as u32));
    }
    assert_eq!(kevs[16], k(b'k', 0));

    // Single-shot 400 B CSI drains completely through final b'm'; only following b'q' emerges.
    let mut cbuf = Vec::<u8>::new();
    cbuf.push_str("\x1b[");
    for _i in 0..400 {
        cbuf.push(b'9');
    }
    cbuf.push_str("mq");
    let cevs = all(&cbuf);
    assert_eq!(cevs.len(), 2);
    assert!(is_unknown(Some(cevs[0])));
    assert_eq!(cevs[1], k(b'q', 0));

    // Multi-chunk streaming 1000 B CSI stays O(1) bounded after compact and never leaks digits.
    let mut sbuf = Vec::<u8>::new();
    let mut sd = Decoder::new();
    sbuf.push_str("\x1b[");
    for _c in 0..5 {
        for _i in 0..200 {
            sbuf.push(b'5');
        }
        assert_eq!(at(&mut sd, &sbuf, false, 50), None);
        sd.compact(&mut sbuf);
        assert!(sbuf.len() <= MAX_CSI);
    }
    sbuf.push_str("uz");
    assert!(is_unknown(at(&mut sd, &sbuf, false, 51)));
    assert_eq!(at(&mut sd, &sbuf, false, 51), k(b'z', 0));

    // Ctrl-C interrupts an overlong CSI drain immediately after compact without dropping progress.
    sbuf.clear();
    let mut sd2 = Decoder::new();
    sbuf.push_str("\x1b[");
    for _i in 0..300 {
        sbuf.push(b'7');
    }
    assert_eq!(at(&mut sd2, &sbuf, false, 10), None);
    sd2.compact(&mut sbuf);
    assert_eq!(sbuf.len(), 0);
    sbuf.push_str("\x03x");
    assert_eq!(at(&mut sd2, &sbuf, false, 11), k(b'c', MOD_CTRL));
    assert_eq!(at(&mut sd2, &sbuf, false, 11), k(b'x', 0));
}

#[test]
fn p0_term_2_bracketed_paste_cap_streaming_bound_etx_drain_timeout_and_p1_0() {
    // CSI 200;1~ must not enter paste mode.
    assert!(two("\x1b[200;1~a", unk(0, 8), k(b'a', 0)));
    // ETX inside paste aborts the whole paste through CSI 201 ~, never leaking payload as keys.
    assert!(two("\x1b[200~abc\x03rm\x1b[201~k", unk(0, 18), k(b'k', 0)));
    assert!(one("\x1b[200~abc\x03k", unk(0, 11)));
    let uf = "\x1b[200~abc\x03k".as_bytes().to_vec();
    {
        let input = &uf[..];
        let mut ud = Decoder::new();
        assert_eq!(next_event(input, &mut ud, true), unk(0, 11));
        assert_eq!(next_event(input, &mut ud, true), None);
    }
    // Streaming ETX-aborted paste stays bounded through compact and a split CSI 201 ~.
    let mut sr = Vec::<u8>::new();
    let mut sdm = Decoder::new();
    sr.push_str("\x1b[200~abc\x03");
    assert_eq!(at(&mut sdm, &sr, false, 50), None);
    sdm.compact(&mut sr);
    assert_eq!(sr.len(), 4);
    assert!(sr == b"abc\x03");
    sr.push_str("danger\x1b[2");
    assert_eq!(at(&mut sdm, &sr, false, 50), None);
    sdm.compact(&mut sr);
    assert!(sr.len() <= 5);
    sr.push_str("01~z");
    assert!(is_unknown(at(&mut sdm, &sr, false, 51)));
    assert_eq!(at(&mut sdm, &sr, false, 51), k(b'z', 0));
    let mut sd_short = Decoder::new();
    let short_in = b"0~\x03";
    assert_eq!(sd_short.paste(short_in, 2, PASTE_TIMEOUT, false), None);
    assert_eq!(sd_short.at, 2);
    assert_eq!(sd_short.scan, 2);
    assert!(sd_short.overflow);
    let mut fr = Vec::<u8>::new();
    let mut fd = Decoder::new();
    fr.push_str("\x1b[200~abc\x03");
    assert_eq!(at(&mut fd, &fr, false, 50), None);
    fd.compact(&mut fr);
    assert_eq!(fr.len(), 4);
    assert!(fr == b"abc\x03");
    assert_eq!(at(&mut fd, &fr, true, 50), unk(0, 4));
    assert!(!fd.overflow);
    assert!(fd.mode == Mode::Key);
    assert_eq!(at(&mut fd, &fr, true, 50), None);
    // An unclosed streaming ETX-aborted paste expires cleanly and resets overflow for later pastes.
    let mut er = Vec::<u8>::new();
    let mut ed = Decoder::new();
    er.push_str("\x1b[200~abc\x03danger");
    assert_eq!(at(&mut ed, &er, false, 100), None);
    assert_eq!(ed.deadline(er.len(), false, 100), 100 + PASTE_TIMEOUT);
    ed.expire(100 + PASTE_TIMEOUT);
    assert!(ed.mode == Mode::Key);
    assert!(!ed.overflow);
    assert_eq!(at(&mut ed, &er, false, 100 + PASTE_TIMEOUT), None);
    ed.compact(&mut er);
    er.push_str("\x1b[200~ok\x1b[201~");
    let pev = at(&mut ed, &er, false, 100 + PASTE_TIMEOUT);
    assert_eq!(pev, pasted(6, 2));
    // Unclosed paste expires at PASTE_TIMEOUT without leaking any payload bytes.
    let mut prx = Vec::<u8>::new();
    let mut pd = Decoder::new();
    prx.push_str("\x1b[200~danger");
    assert_eq!(at(&mut pd, &prx, false, 100), None);
    assert_eq!(pd.deadline(prx.len(), false, 100), 100 + PASTE_TIMEOUT);
    prx.push_str("q");
    assert_eq!(at(&mut pd, &prx, false, 100 + PASTE_TIMEOUT), k(b'q', 0));
    // Streaming paste > PASTE_MAX_BYTES drains bounded (<= 5 trailing bytes) through split CSI 201 ~.
    let mut big = Vec::<u8>::new();
    let mut bd = Decoder::new();
    big.push_str("\x1b[200~");
    for _chunk in 0..17 {
        for _i in 0..65536 {
            big.push(b'a');
        }
        assert_eq!(at(&mut bd, &big, false, 200), None);
        bd.compact(&mut big);
    }
    assert!(big.len() <= 5);
    big.push_str("\x1b[201");
    assert_eq!(at(&mut bd, &big, false, 201), None);
    bd.compact(&mut big);
    assert_eq!(big.len(), 5);
    big.push_str("~k");
    assert!(is_unknown(at(&mut bd, &big, false, 202)));
    assert_eq!(at(&mut bd, &big, false, 202), k(b'k', 0));
}

#[test]
fn p0_term_2_kitty_0x10ffff_guard_negative_sgr_mouse_coords_extra_button_drag_and_rgb_8_8_8() {
    // Unicode scalar upper bound on Kitty CSI key u.
    assert!(one("\x1b[1114111u", k(0x10ffffu32, 0)));
    assert!(one("\x1b[1114112u", unk(0, 10)));
    assert!(one("\x1b[99999999u", unk(0, 11)));
    // Negative SGR mouse coords clamp cleanly to 0; releases do not stick drag state.
    assert!(one(
        "\x1b[<32;-5;-10M",
        Event::Mouse {
            kind: MouseKind::Drag,
            button: 0,
            col: 0,
            row: 0,
            mods: 0,
            sub: (128, 128)
        }
    ));
    assert!(one(
        "\x1b[<0;-1;5m",
        Event::Mouse {
            kind: MouseKind::Release,
            button: 0,
            col: 0,
            row: 4,
            mods: 0,
            sub: (128, 128)
        }
    ));
    assert!(one(
        "\x1b[<0;5;-2M",
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 4,
            row: 0,
            mods: 0,
            sub: (128, 128)
        }
    ));
    // Extra button 7 drag (128 + 32 + 3 = 163) is MouseKind::Drag, not MouseKind::Move.
    assert!(one(
        "\x1b[<163;4;4M",
        Event::Mouse {
            kind: MouseKind::Drag,
            button: 7,
            col: 3,
            row: 3,
            mods: 0,
            sub: (128, 128)
        }
    ));
    // Malformed minus signs stay Event::Unknown.
    assert!(one("\x1b[<0;-;3M", unk(0, 9)));
    assert!(one("\x1b[<0;--5;3M", unk(0, 11)));
    assert!(one("\x1b[<0;5-2;3M", unk(0, 11)));
    assert!(one("\x1b[<-1;5;3M", unk(0, 10)));
    assert!(one("\x1b[-5A", unk(0, 5)));
    // XTGETTCAP RGB=8/8/8 (upper, lower, mixed case) and empty body.
    assert!(one("\x1bP1+r524742\x1b\\", Event::TrueColor));
    assert!(one("\x1bP1+r524742=382F382F38\x1b\\", Event::TrueColor));
    assert!(one("\x1bP1+r524742=382f382f38\x1b\\", Event::TrueColor));
    assert!(one("\x1bP1+r524742=382f382F38\x1b\\", Event::TrueColor));
    assert!(one("\x1bP1+r524742=39\x1b\\", unk(0, 16)));
    // 16-bit XParseColor rounds 0x8000 -> 0x80 (not 0x7f).
    assert!(one(
        "\x1b]4;17;rgb:ffff/8000/0000\x1b\\",
        Event::Palette {
            slot: 17,
            rgb: 0xff8000
        }
    ));
}

#[test]
fn r4_oversized_and_malformed_ss3_parameter_runs_drain_through_final_without_leaking_keys() {
    // ESC O + 17 b'1' bytes + b'A' + b'x': only b'x' survives as a key.
    let mut buf = Vec::<u8>::new();
    buf.push_str("\x1bO");
    for _i in 0..17 {
        buf.push(b'1');
    }
    buf.push_str("Ax");
    let evs = all(&buf);
    assert_eq!(evs.len(), 2);
    assert!(is_unknown(Some(evs[0])));
    assert_eq!(evs[1], k(b'x', 0));

    // Every single split boundary preserves b'x' as the sole key.
    for sp in 1..buf.len() {
        let mut d = Decoder::new();
        let mut rx = Vec::<u8>::new();
        rx.extend(&buf[..sp]);
        let mut keys = vec![];
        while let Some(ev) = at(&mut d, &rx, false, 10) {
            if let Event::Key { .. } = ev {
                keys.push(ev);
            }
            d.compact(&mut rx);
        }
        rx.extend(&buf[sp..]);
        while let Some(ev) = at(&mut d, &rx, true, 11) {
            if let Event::Key { .. } = ev {
                keys.push(ev);
            }
            d.compact(&mut rx);
        }
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0], k(b'x', 0));
    }

    // Streaming compaction stays O(1) while draining oversized SS3 across 3 chunks.
    let mut sd = Decoder::new();
    let mut srx = Vec::<u8>::new();
    srx.push_str("\x1bO1111111111");
    assert_eq!(at(&mut sd, &srx, false, 20), None);
    srx.push_str("1111111");
    assert_eq!(at(&mut sd, &srx, false, 21), None);
    sd.compact(&mut srx);
    assert_eq!(srx.len(), 0);
    srx.push_str("Ax");
    assert!(is_unknown(at(&mut sd, &srx, false, 22)));
    assert_eq!(at(&mut sd, &srx, false, 22), k(b'x', 0));

    // Malformed extra semicolon and interrupting Ctrl-C never leak trailing SS3 bytes.
    assert!(two("\x1bO1;2;3Ax", unk(0, 8), k(b'x', 0)));
    let mut cbuf = Vec::<u8>::new();
    cbuf.push_str("\x1bO");
    for _i in 0..17 {
        cbuf.push(b'1');
    }
    cbuf.push_str("\x03x");
    let cevs = all(&cbuf);
    assert_eq!(cevs.len(), 3);
    assert!(is_unknown(Some(cevs[0])));
    assert_eq!(cevs[1], k(b'c', MOD_CTRL));
    assert_eq!(cevs[2], k(b'x', 0));
}

#[test]
fn decoder_clamps_out_of_range_saved_len_and_text_counters_without_trapping() {
    // Blood keeps these in arrays with a length that can be out of range. The vectors here cannot
    // hold more than their content, so the most that fits takes the place of too much.
    let full = |text: &[u8]| {
        let mut d = Decoder::new();
        d.saved.extend(text);
        d.saved.extend(&[0; MAX_SAVED]);
        d
    };
    let mut d = full(b"ab");
    assert_eq!(next_event_at(b"x", &mut d, false, 1), k(b'a', 0));
    assert_eq!(d.saved.len(), MAX_SAVED - 1);

    let dk = full(b"q");
    assert_eq!(piece(&dk, b"", false, false), (Some(k(b'q', 0)), 1));

    let mut dc = full(b"mn");
    let pass = Pass {
        last: false,
        now: 1,
        host: false,
        drain_deadline: 0,
    };
    assert_eq!(dc.take(b"", Step::Event(k(b'm', 0)), 1, &pass), k(b'm', 0));
    assert_eq!(dc.saved.len(), MAX_SAVED - 1);
    assert_eq!(dc.saved[0], b'n');

    let mut du = full(b"\x1b[A");
    assert_eq!(next_event_at(b"", &mut du, false, 1), k(KEY_UP, 0));
    assert_eq!(du.saved.len(), MAX_SAVED - 3);

    let mut dt = Decoder::new();
    dt.text.extend(&['z' as u32]);
    let z = Event::Key {
        code: 'z' as u32,
        mods: 0,
        kind: KeyKind::Press,
        key: 0,
        us_key: None,
    };
    assert_eq!(next_event_at(b"k", &mut dt, false, 1), z);
    assert!(!dt.has_text());
    assert_eq!(next_event_at(b"k", &mut dt, false, 1), k(b'k', 0));

    let mut dt2 = Decoder::new();
    assert_eq!(next_event_at(b"k", &mut dt2, false, 1), k(b'k', 0));
    assert!(!dt2.has_text());

    let mut dp = InputStream::new();
    dp.decoder = full(b"\x1b");
    dp.has_promotable(b"x");
    let mut dm = Decoder::new();
    dm.at = 1;
    dm.queue_text(&[b"\x1b[0;;".to_vec(), b"65:".repeat(300), b"u".to_vec()].concat());
    assert!(dm.text.len() <= MAX_CSI / 2);
}

#[test]
fn alt_prefixed_malformed_bytes_keep_the_leading_esc_in_event_unknown_spans() {
    let bad1 = [0x1b, 0xff];
    let mut d1 = Decoder::new();
    assert_eq!(next_event_at(&bad1, &mut d1, false, 1), unk(0, 2));
    assert_eq!(d1.at, 2);
    let mut d1f = Decoder::new();
    assert_eq!(next_event_at(&bad1, &mut d1f, true, 1), unk(0, 2));

    let cut = [0x1b, 0xe2, 0x82];
    let mut d2 = Decoder::new();
    assert_eq!(next_event_at(&cut, &mut d2, false, 1), None);
    assert_eq!(next_event_at(&cut, &mut d2, true, 1), unk(0, 3));
    assert_eq!(d2.at, 3);

    let bad_cont = [0x1b, 0xe2, 0x20];
    let mut d3 = Decoder::new();
    assert_eq!(next_event_at(&bad_cont, &mut d3, false, 1), unk(0, 2));
    assert_eq!(next_event_at(&bad_cont, &mut d3, false, 1), k(b' ', 0));

    let bad_full = [0x1b, 0xe2, 0x82, 0x20];
    let mut d4 = Decoder::new();
    assert_eq!(next_event_at(&bad_full, &mut d4, false, 1), unk(0, 2));
    assert_eq!(d4.at, 2);

    let mid = [b'x', 0x1b, 0xff, b'y'];
    let mut d5 = Decoder::new();
    assert_eq!(next_event_at(&mid, &mut d5, false, 1), k(b'x', 0));
    assert_eq!(next_event_at(&mid, &mut d5, false, 1), unk(1, 2));
    assert_eq!(next_event_at(&mid, &mut d5, false, 1), k(b'y', 0));

    let alt_ok = [0x1b, 0xc3, 0xa9];
    let mut d6 = Decoder::new();
    assert_eq!(
        next_event_at(&alt_ok, &mut d6, false, 1),
        k(0xe9u32, MOD_ALT)
    );
}

#[test]
fn c1_control_scalars_u_0080_u_009f_emit_event_unknown_across_plain_stream_and_kitty_paths() {
    let lo = [0xc2, 0x80, b'k'];
    let mut d1 = Decoder::new();
    assert_eq!(next_event_at(&lo, &mut d1, false, 1), unk(0, 2));
    assert_eq!(next_event_at(&lo, &mut d1, false, 1), k(b'k', 0));

    let csi8 = [0xc2, 0x9b, b'k'];
    let mut d2 = Decoder::new();
    assert_eq!(next_event_at(&csi8, &mut d2, false, 1), unk(0, 2));
    assert_eq!(next_event_at(&csi8, &mut d2, false, 1), k(b'k', 0));

    let hi = [0xc2, 0x9f];
    let mut d3 = Decoder::new();
    assert_eq!(next_event_at(&hi, &mut d3, false, 1), unk(0, 2));

    let nbsp = [0xc2, 0xa0];
    let mut d4 = Decoder::new();
    assert_eq!(next_event_at(&nbsp, &mut d4, false, 1), k(0xa0u32, 0));

    let alt_c1 = [0x1b, 0xc2, 0x9b];
    let mut d5 = Decoder::new();
    assert_eq!(next_event_at(&alt_c1, &mut d5, false, 1), unk(0, 3));

    let mut d6 = Decoder::new();
    d6.saved.extend(&[0xC2]);
    let tail_c1 = [0x80, b'k'];
    assert_eq!(next_event_at(&tail_c1, &mut d6, false, 1), unk(0, 1));
    assert_eq!(next_event_at(&tail_c1, &mut d6, false, 1), k(b'k', 0));

    assert_eq!(plain(&hi, 0, 0, false), Some((unk(0, 2), 2)));

    assert!(one("\x1b[128u", unk(0, 6)));
    assert!(one("\x1b[155u", unk(0, 6)));
    assert!(one("\x1b[159u", unk(0, 6)));
    assert!(one("\x1b[155;1;97u", unk(0, 11)));
    assert!(one("\x1b[160u", k(160u32, 0)));

    assert!(one("\x1b[27u", k(KEY_ESCAPE, 0)));
    assert!(one("\x1b[13u", k(KEY_ENTER, 0)));
    assert!(one("\x1b[9u", k(KEY_TAB, 0)));
    assert!(one("\x1b[127u", k(KEY_BACKSPACE, 0)));
    assert!(one("\r", k(KEY_ENTER, 0)));
    assert!(one("\x03", k(b'c', MOD_CTRL)));
}

/// Decodes one key and how many bytes it takes, without allocating.
fn piece(d: &Decoder, tail: &[u8], last: bool, host: bool) -> (Option<Event>, usize) {
    no_allocs(|| match d.step(tail, last, host) {
        Some((Step::Event(e), n)) => (Some(e), n),
        Some(_) => panic!("not a key"),
        None => (None, 0),
    })
}

#[test]
fn ti_key_piece_makes_zero_heap_allocations() {
    let d = Decoder::new();
    let utf8 = [0xc3, 0xa9];
    let arrow = [0x1b, b'[', b'A'];
    let kitty = [0x1b, b'[', b'9', b'7', b';', b'5', b'u'];
    let esc = [0x1b];

    let ascii = piece(&d, b"a", false, false);
    assert_eq!(ascii.0, k(97u32, 0));
    assert_eq!(ascii.1, 1);
    let scalar = piece(&d, &utf8, false, false);
    assert_eq!(scalar.0, k(233u32, 0));
    assert_eq!(scalar.1, 2);
    let csi = piece(&d, &arrow, true, false);
    assert_eq!(csi.0, k(KEY_UP, 0));
    assert_eq!(csi.1, 3);
    let key = piece(&d, &kitty, true, false);
    assert_eq!(key.0, k(97u32, MOD_CTRL));
    assert_eq!(key.1, 7);
    let incomplete = piece(&d, &esc, false, false);
    assert!(incomplete.0.is_none());
    let empty = piece(&d, b"", false, false);
    assert!(empty.0.is_none());
    assert_eq!(empty.1, 0);

    let mut ds = Decoder::new();
    ds.saved.extend(b"\x1b[");
    let completed = piece(&ds, b"A", false, false);
    assert_eq!(completed.0, k(KEY_UP, 0));
    assert_eq!(completed.1, 3);

    let mut dc = Decoder::new();
    dc.saved.extend(b"q");
    dc.saved.extend(&[0; MAX_SAVED]);
    let clamped = piece(&dc, b"", false, false);
    assert_eq!(clamped.0, k(b'q', 0));
    assert_eq!(clamped.1, 1);

    let rep = [
        0x1b, b'[', b'=', b'4', b'8', b';', b'4', b'2', b';', b'1', b'4', b'0', b';', b'6', b'3',
        b'0', b';', b'1', b'2', b'6', b'0', b't',
    ];
    let host_resize = piece(&d, &rep, true, true);
    assert!(
        host_resize.0
            == Event::Resize {
                cols: 140,
                rows: 42,
                width: 1260,
                height: 630,
                inband: false
            }
            && host_resize.1 == 22
    );

    let mut df = Decoder::new();
    df.form = Form {
        pixels: true,
        cell: (800, 600),
        us_keys: true,
        kitty: true,
        held_buttons: 0,
    };
    let us_key = piece(&df, &kitty, true, false);
    assert_eq!(
        us_key.0,
        Event::Key {
            code: 97,
            mods: MOD_CTRL,
            kind: KeyKind::Press,
            key: 97,
            us_key: Some(97)
        }
    );
    assert_eq!(us_key.1, 7);
    let px_mouse = [
        0x1b, b'[', b'<', b'0', b';', b'8', b'0', b'5', b';', b'6', b'0', b'5', b'M',
    ];
    let px = piece(&df, &px_mouse, true, false);
    assert_eq!(
        px.0,
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 1,
            row: 1,
            mods: 0,
            sub: (1, 1)
        }
    );
    assert_eq!(px.1, 13);

    let mut dt = Decoder::new();
    dt.saved.extend(b"q");
    dt.saved.extend(&[0; MAX_SAVED]);
    let clamped_tail = piece(&dt, b"xyz", false, false);
    assert_eq!(clamped_tail.0, k(b'q', 0));
    assert_eq!(clamped_tail.1, 1);

    let mut dl = Decoder::new();
    dl.saved.extend(b"\x1b[");
    dl.saved.extend(&[b'1'; MAX_SAVED]);
    let over = no_allocs(|| dl.step(b"22", false, false));
    assert!(matches!(over, Some((Step::Drain, _))));
}
