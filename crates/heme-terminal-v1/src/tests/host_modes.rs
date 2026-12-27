//! `host_modes_tests.blood`.
use super::screen::ch;
use super::support::*;
use crate::host::{KITTY, Modes, PIXELS, THEME};
use crate::input::stream::Decoder;
use crate::input::*;

/// The one event in `s`, read with the mouse counted as `form`.
fn one(s: &str, form: Form) -> Event {
    let mut d = Decoder::new();
    d.form = form;
    d.next(s.as_bytes(), true, 0, false).unwrap()
}

fn read(s: &str) -> Event {
    one(s, Form::default())
}

/// Reads `s` after the terminal said that it reports US keys.
fn us(s: &str) -> Event {
    one(
        s,
        Form {
            us_keys: true,
            ..Form::default()
        },
    )
}

fn hk(code: u32, mods: u8, kind: KeyKind, key: u32, us_key: Option<u32>) -> Event {
    Event::Key {
        code,
        mods,
        kind,
        key,
        us_key,
    }
}

/// The events of `s` that `keep` accepts.
fn events(s: &str, form: Form, host: bool, keep: fn(&Event) -> bool) -> Vec<Event> {
    let mut d = Decoder::new();
    d.form = form;
    let next = || d.next(s.as_bytes(), true, 0, host);
    std::iter::from_fn(next).filter(keep).collect()
}

fn mice_in(s: &str, form: Form, host: bool) -> Vec<Event> {
    events(s, form, host, |e| matches!(e, Event::Mouse { .. }))
}

fn mice(s: &str, form: Form) -> Vec<Event> {
    mice_in(s, form, false)
}

fn keys(s: &str) -> Vec<Event> {
    events(s, Form::default(), false, |e| {
        matches!(e, Event::Key { .. })
    })
}

/// Caps lock's bit is dropped from the shortcut (what it changed is the text); key 0 is text with no
/// key, as from an input method; the keypad's Enter and cursor keys mean what the legacy encoding
/// sends for them; and the same key in both encodings is the same event.
#[test]
fn kitty_keys_with_every_flag_pushed_read_as_the_legacy_keys_do_with_their_release_and_text() {
    assert_eq!(
        read("\x1b[97;;97u"),
        Event::Key {
            code: 97,
            mods: 0,
            kind: KeyKind::Press,
            key: 97,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[97;2;65u"),
        Event::Key {
            code: 65,
            mods: MOD_SHIFT,
            kind: KeyKind::Press,
            key: 97,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[97;2:3u"),
        Event::Key {
            code: 97,
            mods: MOD_SHIFT,
            kind: KeyKind::Release,
            key: 97,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[97;1:2;97u"),
        Event::Key {
            code: 97,
            mods: 0,
            kind: KeyKind::Repeat,
            key: 97,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[97;65;65u"),
        Event::Key {
            code: 65,
            mods: 0,
            kind: KeyKind::Press,
            key: 97,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[0;;229u"),
        Event::Key {
            code: 229,
            mods: 0,
            kind: KeyKind::Press,
            key: 0,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[57441;2u"),
        Event::Key {
            code: 57441,
            mods: MOD_SHIFT,
            kind: KeyKind::Press,
            key: 57441,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[13;1:3u"),
        Event::Key {
            code: KEY_ENTER,
            mods: 0,
            kind: KeyKind::Release,
            key: KEY_ENTER,
            us_key: None
        }
    );
    assert_eq!(read("\x1b[32;;32u"), read(" "));
    assert_eq!(
        read("\x1b[57414u"),
        Event::Key {
            code: KEY_ENTER,
            mods: 0,
            kind: KeyKind::Press,
            key: 57414,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[57417;5u"),
        Event::Key {
            code: KEY_LEFT,
            mods: MOD_CTRL,
            kind: KeyKind::Press,
            key: 57417,
            us_key: None
        }
    );
    assert_eq!(
        read("\x1b[57426u"),
        Event::Key {
            code: KEY_DELETE,
            mods: 0,
            kind: KeyKind::Press,
            key: 57426,
            us_key: None
        }
    );
    assert_eq!(read("\x1b[99;5u"), read("\x03"));
    assert_eq!(read("\x1b[9;2u"), read("\x1b[Z"));
    assert_eq!(read("\x1b[113;;113u"), read("q"));
    assert_eq!(read("\x1b[97;3;97u"), read("\x1ba"));
    assert_eq!(
        read("\x1b[27u"),
        Event::Key {
            code: KEY_ESCAPE,
            mods: 0,
            kind: KeyKind::Press,
            key: KEY_ESCAPE,
            us_key: None
        }
    );
}

/// The last line is a canvas of two dots a cell across and four down taking the dot under the
/// pointer.
#[test]
fn a_pixel_mouse_report_is_a_cell_and_a_place_in_it_and_cells_sit_in_the_middle() {
    let cell = Form {
        pixels: true,
        cell: (10, 20),
        ..Form::default()
    };
    assert_eq!(
        one("\x1b[<0;25;45M", cell),
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 2,
            row: 2,
            mods: 0,
            sub: (102, 51)
        }
    );
    assert_eq!(
        one("\x1b[<0;1;1m", cell),
        Event::Mouse {
            kind: MouseKind::Release,
            button: 0,
            col: 0,
            row: 0,
            mods: 0,
            sub: (0, 0)
        }
    );
    assert_eq!(
        one("\x1b[<32;800;480M", cell),
        Event::Mouse {
            kind: MouseKind::Drag,
            button: 0,
            col: 79,
            row: 23,
            mods: 0,
            sub: (230, 243)
        }
    );
    assert_eq!(
        one(
            "\x1b[<0;25;45M",
            Form {
                pixels: true,
                ..Form::default()
            }
        ),
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 0,
            row: 0,
            mods: 0,
            sub: (128, 128)
        }
    );
    assert_eq!(
        one(
            "\x1b[<0;3;3M",
            Form {
                cell: (10, 20),
                ..Form::default()
            }
        ),
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 2,
            row: 2,
            mods: 0,
            sub: (128, 128)
        }
    );
    assert_eq!(
        one("\x1b[<259;5;5M", cell),
        Event::Mouse {
            kind: MouseKind::Leave,
            button: 3,
            col: 0,
            row: 0,
            mods: 0,
            sub: (102, 51)
        }
    );
    // The dot under the pointer, with two across and four down in a cell.
    let Event::Mouse { col, row, sub, .. } = one("\x1b[<0;25;45M", cell) else {
        panic!("not a mouse report");
    };
    assert_eq!(col * 2 + sub.0 as u32 * 2 / 256, 4);
    assert_eq!(row * 4 + sub.1 as u32 * 4 / 256, 8);
}

#[test]
fn the_decoder_counts_pixels_from_the_terminal_s_report_of_mode_1016_in_order_with_the_reports() {
    let s = "\x1b[<0;3;3M\x1b[?1016;1$y\x1b[<0;25;45M\x1b[48;24;80;960;1600t\x1b[<0;25;45M\x1b[?1016;2$y\x1b[<0;3;3M";
    let got = mice(
        s,
        Form {
            cell: (10, 20),
            ..Form::default()
        },
    );
    assert_eq!(got.len(), 4);
    assert_eq!(
        got[0],
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 2,
            row: 2,
            mods: 0,
            sub: (128, 128)
        }
    );
    assert_eq!(
        got[1],
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 2,
            row: 2,
            mods: 0,
            sub: (102, 51)
        }
    );
    assert_eq!(
        got[2],
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 1,
            row: 1,
            mods: 0,
            sub: (51, 25)
        }
    );
    assert_eq!(
        got[3],
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 2,
            row: 2,
            mods: 0,
            sub: (128, 128)
        }
    );
}

/// After the first want, the test does what `Host.apply` does (all of it on, nothing wanted); the
/// reply to the second 1016 question and a second flags reply then ask for nothing again.
#[test]
fn modes_are_wanted_only_once_the_terminal_says_it_has_them_and_once() {
    let cell = Form {
        cell: (10, 20),
        ..Form::default()
    };
    let none = Modes::new(31);
    let mut m = none;
    m.hear(mode(1016, 2), Form::default());
    m.hear(mode(2031, 0), cell);
    m.hear(mode(1016, 4), cell);
    m.hear(Event::DeviceAttrs, cell);
    assert_eq!(m, none);
    m.hear(Event::KittyFlags(0), cell);
    m.hear(mode(1016, 2), cell);
    m.hear(mode(2031, 2), cell);
    assert_eq!(m.want, KITTY | PIXELS | THEME);
    // As `apply` does it.
    (m.on, m.want) = (m.want, 0);
    m.hear(mode(1016, 1), cell);
    m.hear(Event::KittyFlags(27), cell);
    assert_eq!(m.want, 0);
    // Blood also asks for the background again when the theme changes.
}

/// The Dvorak bytes are what Ghostty's encoder (`src/input/key_encode.zig`) sends for the key a US
/// keyboard has as W, which types `,` there: press, release, and with shift (typing `<`). The ru
/// and hu lines are Ghostty's own test vectors. A missing base-layout key means the key's own place
/// once the terminal has said it reports them, and nothing before.
#[test]
fn kitty_alternate_keys_the_shifted_and_base_layout_sub_fields_each_present_or_not() {
    assert_eq!(
        us("\x1b[44::119;;44u"),
        hk(44, 0, KeyKind::Press, 44, Some(119))
    );
    assert_eq!(
        us("\x1b[44::119;1:3u"),
        hk(44, 0, KeyKind::Release, 44, Some(119))
    );
    assert_eq!(
        us("\x1b[44:60:119;2;60u"),
        hk(60, MOD_SHIFT, KeyKind::Press, 44, Some(119))
    );
    assert_eq!(
        us("\x1b[44::119;2:3u"),
        hk(44, MOD_SHIFT, KeyKind::Release, 44, Some(119))
    );
    assert_eq!(
        us("\x1b[44:60:119;2:2;60u"),
        hk(60, MOD_SHIFT, KeyKind::Repeat, 44, Some(119))
    );
    assert_eq!(
        us("\x1b[97:65;2;65u"),
        hk(65, MOD_SHIFT, KeyKind::Press, 97, Some(97))
    );
    assert_eq!(
        us("\x1b[97:65;2u"),
        hk(65, MOD_SHIFT, KeyKind::Press, 97, Some(97))
    );
    assert_eq!(us("\x1b[97;;97u"), hk(97, 0, KeyKind::Press, 97, Some(97)));
    assert_eq!(read("\x1b[97;;97u"), hk(97, 0, KeyKind::Press, 97, None));
    assert_eq!(
        read("\x1b[44::119;;44u"),
        hk(44, 0, KeyKind::Press, 44, Some(119))
    );
    assert_eq!(
        us("\x1b[1095::59;;1095u"),
        hk(1095, 0, KeyKind::Press, 1095, Some(59))
    );
    assert_eq!(
        us("\x1b[1095:1063:59;2;1063u"),
        hk(1063, MOD_SHIFT, KeyKind::Press, 1095, Some(59))
    );
    assert_eq!(
        us("\x1b[337::91;5:3u"),
        hk(337, MOD_CTRL, KeyKind::Release, 337, Some(91))
    );
    assert_eq!(
        us("\x1b[106;65;74u"),
        hk(74, 0, KeyKind::Press, 106, Some(106))
    );
    assert_eq!(us("\x1b[0;;229u"), hk(229, 0, KeyKind::Press, 0, None));
    assert_eq!(
        us("\x1b[1;5A"),
        hk(KEY_UP, MOD_CTRL, KeyKind::Press, KEY_UP, Some(KEY_UP))
    );
    assert_eq!(read("w"), hk(119, 0, KeyKind::Press, 119, None));
}

/// On Dvorak the key a US keyboard has as W types `,`: by character it is `,`, by place it is W.
/// The press, the release and the shifted press all match by place; the character form takes the
/// release by its key. Where the terminal does not say, the place falls back to the character.
#[test]
fn a_key_carries_the_character_it_types_and_its_place_on_a_us_layout() {
    // Blood compares through `types` and `at_us_key`; the fields are the same.
    let parts = |e: Event| match e {
        Event::Key {
            code, key, us_key, ..
        } => (ch(code), ch(key), us_key.map(ch)),
        _ => panic!("not a key"),
    };
    let w = Some('w');
    assert_eq!(parts(us("\x1b[44::119;;44u")), (',', ',', w));
    assert_eq!(parts(us("\x1b[44::119;1:3u")), (',', ',', w));
    assert_eq!(parts(us("\x1b[44:60:119;2;60u")), ('<', ',', w));
    assert_eq!(parts(us("\x1b[97;2:3u")), ('a', 'a', Some('a')));
    assert_eq!(parts(us("\x1b[97;2;65u")), ('A', 'a', Some('a')));
    assert_eq!(parts(read("q")), ('q', 'q', None));
    assert_eq!(parts(read("Q")), ('Q', 'q', None));
    assert_eq!(read("Q").typed(), Some(('Q', 0)));
    assert_eq!(us("\x1b[97;2:3u").typed(), None);
    assert_eq!(Event::Focus(true).typed(), None);
}

/// The flags reply after the push says which flags took: 31 has the alternates (4), a terminal that
/// keeps only 27 does not, and keys after each reply read accordingly.
#[test]
fn the_decoder_learns_from_the_kitty_flags_reply_whether_keys_carry_their_us_place() {
    let got = keys("\x1b[?0u\x1b[97;;97u\x1b[?31u\x1b[97;;97u\x1b[?27u\x1b[97;;97u");
    let a = |place| hk(97, 0, KeyKind::Press, 97, place);
    assert_eq!(got, [a(None), a(Some(97)), a(None)]);
}

/// The bytes Ghostty 1.4.0 sent with flags 31 pushed and the Dvorak layout selected, for physical
/// keys pressed on a macOS VM (captured from Ghostty on macOS, Dvorak layout): its flags reply, then
/// US W (types `,`), shift+W (`<`, with left shift's own press and release), US A, US Q (`'`),
/// US D (`e`) and US W held, each case after a digit. Every key decodes, W reads as forward by
/// place in all its forms, and D strafes rather than counting as `e`.
#[test]
fn ghostty_on_dvorak_recorded_every_key_decodes_and_movement_goes_by_place() {
    let s = "\x1b[?31u\x1b[49;;49u\x1b[49;1:3u\x1b[44::119;;44u\x1b[44::119;1:3u\x1b[50;;50u\x1b[50;1:3u\x1b[57441;2u\x1b[44:60:119;2;60u\x1b[44::119;2:3u\x1b[57441;1:3u\x1b[51;;51u\x1b[51;1:3u\x1b[97;;97u\x1b[97;1:3u\x1b[52;;52u\x1b[52;1:3u\x1b[39::113;;39u\x1b[39::113;1:3u\x1b[53;;53u\x1b[53;1:3u\x1b[101::100;;101u\x1b[101::100;1:3u\x1b[54;;54u\x1b[54;1:3u\x1b[44::119;;44u\x1b[44::119;1:2;44u\x1b[44::119;1:2;44u\x1b[44::119;1:2;44u\x1b[44::119;1:2;44u\x1b[44::119;1:2;44u\x1b[44::119;1:3u\x1b[55;;55u\x1b[55;1:3u";
    assert_eq!(s.len(), 403);
    let mut d = Decoder::new();
    let mut keys = vec![];
    while let Some(e) = d.next(s.as_bytes(), true, 0, false) {
        assert!(matches!(e, Event::KittyFlags(31) | Event::Key { .. }));
        if let Event::Key { .. } = e {
            keys.push(e);
        }
    }
    assert!(d.at == s.len() && d.form.us_keys);
    assert_eq!(keys.len(), 33);
    assert_eq!(keys[2], hk(44, 0, KeyKind::Press, 44, Some(119)));
    assert_eq!(keys[3], hk(44, 0, KeyKind::Release, 44, Some(119)));
    assert_eq!(
        keys[6],
        hk(57441, MOD_SHIFT, KeyKind::Press, 57441, Some(57441))
    );
    assert_eq!(keys[7], hk(60, MOD_SHIFT, KeyKind::Press, 44, Some(119)));
    assert_eq!(keys[8], hk(44, MOD_SHIFT, KeyKind::Release, 44, Some(119)));
    assert_eq!(keys[9], hk(57441, 0, KeyKind::Release, 57441, Some(57441)));
    assert_eq!(keys[12], hk(97, 0, KeyKind::Press, 97, Some(97)));
    assert_eq!(keys[16], hk(39, 0, KeyKind::Press, 39, Some(113)));
    assert_eq!(keys[20], hk(101, 0, KeyKind::Press, 101, Some(100)));
    assert_eq!(keys[25], hk(44, 0, KeyKind::Repeat, 44, Some(119)));
    let at = |i: usize| match keys[i] {
        Event::Key { us_key, .. } => us_key.map(ch),
        _ => None,
    };
    for i in [2, 3, 7, 8, 24, 25, 30] {
        assert_eq!(at(i), Some('w'));
    }
    assert_eq!((at(20), at(21), at(16)), (Some('d'), Some('d'), Some('q')));
    assert!(types(&keys[16], '\'' as u32));
}

#[test]
fn r5_in_band_zero_pixel_size_clears_cached_cell_dimensions_while_duplicate_synthetic_report_keeps_them()
 {
    let cleared = mice(
        "\x1b[?1016;1$y\x1b[48;24;80;960;1600t\x1b[48;24;80;0;0t\x1b[<0;25;45M",
        Form::default(),
    );
    assert_eq!(cleared.len(), 1);
    assert_eq!(
        cleared[0],
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 0,
            row: 0,
            mods: 0,
            sub: (128, 128)
        }
    );

    let kept = mice_in(
        "\x1b[?1016;1$y\x1b[48;24;80;960;1600t\x1b[=48;24;80;0;0t\x1b[<0;25;45M",
        Form::default(),
        true,
    );
    assert_eq!(kept.len(), 1);
    assert!(matches!(kept[0], Event::Mouse { col: 1, row: 1, .. }));

    let synth_cleared = mice_in(
        "\x1b[?1016;1$y\x1b[=48;24;80;960;1600t\x1b[=48;24;80;0;0t\x1b[<0;25;45M",
        Form::default(),
        true,
    );
    assert_eq!(synth_cleared.len(), 1);
    assert_eq!(
        synth_cleared[0],
        Event::Mouse {
            kind: MouseKind::Press,
            button: 0,
            col: 0,
            row: 0,
            mods: 0,
            sub: (128, 128)
        }
    );
}

#[test]
fn r6_valid_synthetic_size_report_updates_its_source_so_a_later_synthetic_zero_report_clears_it() {
    let seq = b"\x1b[?1016;1$y\x1b[48;24;80;960;1600t\x1b[=48;24;80;480;800t\x1b[=48;24;80;0;0t\x1b[<0;25;45M";
    let size = |width, height, inband| Event::Resize {
        cols: 80,
        rows: 24,
        width,
        height,
        inband,
    };
    let mut d = Decoder::new();
    let mut next = |host| {
        let e = d.next(seq, true, 0, host);
        (e, d.form.cell, d.cell_from_host)
    };
    assert_eq!(next(false).0, mode(1016, 1));
    assert_eq!(next(false), (Some(size(1600, 960, true)), (20, 40), false));
    assert_eq!(next(true), (Some(size(800, 480, false)), (10, 20), true));
    assert_eq!(next(true), (Some(size(0, 0, false)), (0, 0), false));
    let mouse = |col, row, sub| Event::Mouse {
        kind: MouseKind::Press,
        button: 0,
        col,
        row,
        mods: 0,
        sub,
    };
    assert_eq!(next(false).0, mouse(0, 0, (128, 128)));
    assert_eq!(next(false).0, None);

    let mid = mice_in(
        "\x1b[?1016;1$y\x1b[48;24;80;960;1600t\x1b[=48;24;80;480;800t\x1b[<0;25;45M\x1b[=48;24;80;0;0t\x1b[<0;25;45M",
        Form::default(),
        true,
    );
    assert_eq!(mid, [mouse(2, 2, (102, 51)), mouse(0, 0, (128, 128))]);
}

#[test]
fn r5_functional_keypad_identities_are_normalized_while_the_physical_key_is_kept() {
    // Blood also matches a release by what it would type.
    for (code, want) in [(57417, KEY_LEFT), (57414, KEY_ENTER)] {
        let press = read(&format!("\x1b[{code};1u"));
        let release = read(&format!("\x1b[{code};1:3u"));
        assert!(types(&press, want) && !types(&press, code));
        assert_eq!(press, hk(want, 0, KeyKind::Press, code, None));
        assert_eq!(release, hk(want, 0, KeyKind::Release, code, None));
    }
}
