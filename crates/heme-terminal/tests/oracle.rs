//! Runs scripts of drawing and input operations, and compares the exact bytes and events with
//! those of Blood's `pkg/terminal`.
//!
//! `tests/oracle/` holds a Blood program that runs the same scripts. Its answers to
//! `tests/scripts.txt` are in `tests/scripts.golden`. To compare random scripts as well, copy the
//! directory to `apps/tterm` of the pinned upstream, build `tterm.main`, and set
//! `HEME_TERMINAL_ORACLE` to the result. `HEME_TERMINAL_CASES` sets the number of scripts.
use heme_terminal as terminal;
use heme_terminal::{Attr, Border, ColorDepth, Event, Glyphs, Style};
use heme_ui_tokens::{Cut, WidthMethod};
use std::fmt::Write as _;
use std::io::Write as _;

fn unhex(s: &str) -> Vec<u8> {
    let digits = s.as_bytes().as_chunks::<2>().0;
    let byte = |p: &[u8; 2]| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap();
    digits.iter().map(byte).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").unwrap();
        s
    })
}

fn show(e: Event) -> Option<String> {
    let opt = |v: Option<u32>| v.map_or("-".into(), |v| v.to_string());
    Some(match e {
        Event::None => return None,
        Event::Key {
            code,
            mods,
            kind,
            key,
            us_key,
        } => format!("key {code} {mods} {kind} {key} {}", opt(us_key)),
        Event::Mouse {
            kind,
            button,
            col,
            row,
            mods,
            sub_x,
            sub_y,
        } => {
            format!("mouse {kind} {button} {col} {row} {mods} {sub_x} {sub_y}")
        }
        Event::Paste(span) => format!("paste {} {}", span.off, span.len),
        Event::Focus(gained) => format!("focus {}", u8::from(gained)),
        Event::Mode { mode, value } => format!("mode {mode} {value}"),
        Event::KittyFlags(flags) => format!("kitty {flags}"),
        Event::Background { light, rgb } => format!("background {} {}", u8::from(light), opt(rgb)),
        Event::Foreground(rgb) => format!("foreground {rgb}"),
        Event::Palette { slot, rgb } => format!("palette {slot} {rgb}"),
        Event::Truecolor => "truecolor".into(),
        Event::TermVersion {
            kind,
            major,
            minor,
            patch,
        } => format!("version {kind} {major} {minor} {patch}").replace("Kind.", ""),
        Event::DeviceAttrs => "attrs".into(),
        Event::Unknown(span) => format!("unknown {} {}", span.off, span.len),
        Event::Resize {
            cols,
            rows,
            width,
            height,
            inband,
        } => {
            format!("resize {cols} {rows} {width} {height} {}", u8::from(inband))
        }
        Event::Frames { n, mark } => format!("frames {n} {mark}"),
    })
}

/// Runs a script. Each line is one operation; `main.blood` runs the same ones, with the same calls.
fn run(script: &str) -> String {
    let mut out = String::new();
    let mut g = terminal::new_grid(1, 1);
    let mut e = terminal::new_encoder(true);
    let mut keys = terminal::input_stream();
    let mut rx = vec![];
    for line in script.lines() {
        let v: Vec<&str> = line.split(' ').collect();
        let n = |i: usize| -> u64 { v.get(i).map_or(0, |s| s.parse().unwrap()) };
        let text = |i: usize| {
            let bytes = v.get(i).map_or(vec![], |s| unhex(s));
            String::from_utf8(bytes).unwrap()
        };
        let style = |i: usize| Style {
            fg: terminal::unpack_color(n(i) as u32),
            bg: terminal::unpack_color(n(i + 1) as u32),
            attr: Attr {
                bits: n(i + 2) as u16,
            },
        };
        let area = || terminal::rect(n(1), n(2), n(3), n(4));
        let method = |n: u64| match n {
            0 => WidthMethod::Wcwidth,
            1 => WidthMethod::Unicode,
            2 => WidthMethod::NoZwj,
            _ => WidthMethod::UnicodeWide,
        };
        match v[0] {
            "N" => {
                g = terminal::new_grid(n(1), n(2));
                e = terminal::new_encoder(n(3) == 1);
            }
            "C" => {
                e.depth = match n(1) {
                    0 => ColorDepth::Mono,
                    1 => ColorDepth::C16,
                    2 => ColorDepth::C256,
                    _ => ColorDepth::Truecolor,
                };
                e.rep = n(2) == 1;
                e.bce = n(3) == 1;
                e.explicit_cursor_pos = n(4) == 1;
                g.width_method = method(n(5));
                g.glyphs = if n(6) == 0 {
                    Glyphs::Octant
                } else {
                    Glyphs::Ascii
                };
                terminal::redraw(&mut g, &mut e);
            }
            "c" => terminal::clear(&mut g),
            "s" => drop(terminal::put_str_clipped(
                &mut g,
                n(1),
                n(2),
                n(3),
                &text(7),
                style(4),
            )),
            "S" => drop(terminal::put_str(&mut g, n(1), n(2), &text(7), style(4))),
            "f" => terminal::clear_rect(&mut g, area(), style(5)),
            "b" => terminal::draw_box(&mut g, area(), Border::Rounded, style(5)),
            "p" => terminal::put_char(&mut g, n(1), n(2), n(3) as u32, style(4)),
            "e" => terminal::put_eighth_h(&mut g, n(1), n(2), n(3) as u8, style(4)),
            "r" => {
                terminal::resize(&mut g, n(1), n(2));
                terminal::redraw(&mut g, &mut e);
            }
            "z" => {
                terminal::resize(&mut g, n(1), n(2));
                terminal::encoder_forget(&mut e);
            }
            "R" => terminal::redraw(&mut g, &mut e),
            "d" => {
                let mut frame = vec![];
                terminal::diff(&mut g, &mut e, &mut frame);
                writeln!(out, "{}", hex(&frame)).unwrap();
            }
            "n" => {
                keys = terminal::input_stream();
                rx.clear();
                keys.cursor.form.kitty_active = n(1) == 1;
            }
            "k" => terminal::compact_input(&mut keys, &mut rx),
            "i" => {
                rx.extend(unhex(v[3]));
                let decode = if n(2) == 1 {
                    terminal::decode_host_report
                } else {
                    terminal::decode
                };
                while let Some(e) = show(decode(&mut keys, &rx, n(1))) {
                    writeln!(out, "{e}").unwrap();
                }
                writeln!(out, "wait {} at {}", keys.deadline, keys.cursor.at).unwrap();
            }
            "w" => {
                let (s, m) = (text(3), method(n(1)));
                let cut = if n(2) >= 1000 {
                    Cut::Middle
                } else {
                    Cut::Right
                };
                let fit = heme_ui_tokens::fit_with(&s, n(2) % 1000, cut, m);
                let widths = (
                    heme_ui_tokens::str_width_with(&s, m),
                    heme_rt::text::str_width(&s),
                );
                writeln!(out, "{} {} {}", widths.0, widths.1, hex(fit.as_bytes())).unwrap();
            }
            op => panic!("unknown operation {op}"),
        }
    }
    out
}

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }

    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.next(of.len())]
    }

    fn style(&mut self) -> String {
        const RGB: usize = 3 << 24;
        let colors = [0, 0, RGB | 0x112233, RGB | 0xF87171, RGB | 0x112234, RGB];
        let attrs = [0, 0, 0, 1, 2, 3, 8, 32, 33, 128, 256, 264];
        let (f, b, a) = (self.next(6), self.next(6), self.next(12));
        format!("{} {} {}", colors[f], colors[b], attrs[a])
    }

    fn text(&mut self) -> String {
        const PARTS: [&str; 44] = [
            "a",
            "b",
            "zz",
            "    ",
            " ",
            "word",
            "aaaaaaaaa",
            "=====",
            "..........",
            "x y  z",
            "The quick brown fox jumps over the lazy dog, twice in a row",
            "é",
            "e\u{301}",
            "ß",
            "日本",
            "語",
            "─",
            "│││",
            "█▌",
            "●",
            "…",
            "\u{200d}",
            "\u{fe0f}",
            "☀",
            "☀\u{fe0f}",
            "❤\u{fe0f}",
            "👍🏽",
            "👩\u{200d}👩\u{200d}👧",
            "🇯🇵",
            "🇯",
            "क\u{94d}ष",
            "नि",
            "\u{1100}\u{1161}",
            "한",
            "\t",
            "\u{1b}",
            "\u{7f}",
            "\u{a0}",
            "\u{ad}",
            "Ωж",
            "\u{e0a0}",
            "\u{600}5",
            "\u{202e}",
            "\u{1F3FB}",
        ];
        (0..self.next(6)).map(|_| self.pick(&PARTS)).collect()
    }

    /// Frames of random drawing, mostly small changes and scrolling lists.
    fn frames(&mut self) -> String {
        let (mut cols, mut rows) = (1 + self.next(90), 1 + self.next(45));
        let mut s = format!("N {cols} {rows} {}\n", self.next(2));
        if self.next(2) == 0 {
            let [d, r, b, x, m, g] = [4, 2, 2, 2, 4, 2].map(|n| self.next(n));
            writeln!(s, "C {d} {r} {b} {x} {m} {g}").unwrap();
        }
        let list: Vec<(String, String)> = (0..150).map(|_| (self.style(), self.text())).collect();
        let mut top = 0;
        for _ in 0..1 + self.next(12) {
            if self.next(3) > 0 {
                s += "c\n";
            }
            if self.next(2) == 0 {
                top = (top + self.next(5)).saturating_sub(self.next(5));
                for y in 0..rows {
                    let (style, text) = &list[(top + y) % 150];
                    let text = format!("{:>6} {text}", top + y);
                    writeln!(s, "s 0 {y} {cols} {style} {}", hex(text.as_bytes())).unwrap();
                }
            }
            for _ in 0..self.next(8) {
                let (x, y) = (self.next(cols + 2), self.next(rows + 1));
                let (w, h) = (self.next(cols + 2), self.next(rows + 1));
                let (style, text) = (self.style(), hex(self.text().as_bytes()));
                match self.next(12) {
                    0..5 => writeln!(s, "s {x} {y} {w} {style} {text}"),
                    5 => writeln!(s, "S {x} {y} 0 {style} {text}"),
                    6 => writeln!(s, "f {x} {y} {w} {h} {style}"),
                    7 => writeln!(s, "b {x} {y} {w} {h} {style}"),
                    8 => writeln!(
                        s,
                        "p {x} {y} {} {style}",
                        [97, 0x65E5, 0x2600, 0x258D][self.next(4)]
                    ),
                    9 => writeln!(s, "e {x} {y} {} {style}", self.next(10)),
                    10 if self.next(4) == 0 => {
                        (cols, rows) = (1 + self.next(90), 1 + self.next(45));
                        writeln!(s, "{} {cols} {rows}", self.pick(&["r", "z"]))
                    }
                    _ if self.next(6) == 0 => writeln!(s, "R"),
                    _ => writeln!(s, "s {x} {y} {w} {style} {text}"),
                }
                .unwrap();
            }
            s += "d\n";
        }
        s
    }

    /// Input in random pieces at random times.
    fn input(&mut self) -> String {
        const PARTS: [&str; 88] = [
            "a",
            "u",
            "é",
            "日",
            "\r",
            "\t",
            "\x7f",
            "\0",
            "\x03",
            "\x1a",
            "\x1c",
            "\x1b",
            "\x1b[",
            "\x1bO",
            "\x1b[A",
            "\x1b[1;5C",
            "\x1b[1;2:3D",
            "\x1bOB",
            "\x1bO5A",
            "\x1bO2;3P",
            "\x1bOM",
            "\x1bOj",
            "\x1bOa",
            "\x1b[3~",
            "\x1b[15;3~",
            "\x1b[3$",
            "\x1b[7^",
            "\x1b[8@",
            "\x1b[Z",
            "\x1b[a",
            "\x1b[[A",
            "\x1b[[Z",
            "\x1b[97u",
            "\x1b[97:65;2u",
            "\x1b[97;5:3u",
            "\x1b[0;;97:98:99u",
            "\x1b[1089::99;5u",
            "\x1b[57414;1:2u",
            "\x1b[13;2u",
            "\x1b[27;5;97~",
            "\x1b[I",
            "\x1b[O",
            "\x1b[<0;5;9M",
            "\x1b[<0;5;9m",
            "\x1b[<35;1;1M",
            "\x1b[<32;7;7M",
            "\x1b[<64;1;1M",
            "\x1b[<3;2;2m",
            "\x1b[<256;1;1M",
            "\x1b[<0;-3;4M",
            "\x1b[M !!",
            "\x1b[M#\"\"",
            "\x1b[200~",
            "\x1b[201~",
            "pasted text",
            "\x1b[48;24;80;480;800t",
            "\x1b[1;2R",
            "\x1b[5;7R",
            "\x1b[?1u",
            "\x1b[?5u",
            "\x1b[?0u",
            "\x1b[?62;4c",
            "\x1b[?2026;2$y",
            "\x1b[?1016;1$y",
            "\x1b[?997;2n",
            "\x1b[=5;6w",
            "\x1b]11;rgb:ffff/fff/f\x1b\\",
            "\x1b]11;rgb:00/00/00\x07",
            "\x1b]10;rgb:12/34/5\x07",
            "\x1b]4;17;rgb:aa/bb/cc\x1b\\",
            "\x1b]52;c;zz\x07",
            "\x1bP1+r524742=382f382f38\x1b\\",
            "\x1bP0+r524742\x1b\\",
            "\x1bP1+r5463\x1b\\",
            "\x1bP>|ghostty 1.3.0\x1b\\",
            "\x1bP>|WezTerm 2024-1\x1b\\",
            "\x1bP>|foo bar(1)\x1b\\",
            "\x1bP>|kitty(0.3.1)\x1b\\",
            "\x1b_Gi=1;OK\x1b\\",
            "\x1bPzz\x1b\\",
            "\x1b]\x1b\\",
            "\x1b\x1b",
            "\x1b[1;2",
            "\x1b[38;5;1",
            "\x1ba",
            "\x1bé",
            "\x1b[=48;30;90;0;0t",
            "\x1b[=49;9;9;0;0t",
        ];
        let mut bytes = vec![];
        for _ in 0..1 + self.next(9) {
            match self.next(30) {
                0 => bytes.push(0x80 + self.next(128) as u8),
                1 => bytes.extend(format!("\x1b[{}", "1;".repeat(self.next(150))).bytes()),
                2 => bytes.extend(format!("\x1b]11;{}", "z".repeat(self.next(150))).bytes()),
                _ => bytes.extend(self.pick(&PARTS).bytes()),
            }
        }
        let mut s = String::from("n 0\n");
        let mut now = 1000u64;
        while !bytes.is_empty() {
            let n = if self.next(3) == 0 {
                bytes.len()
            } else {
                1 + self.next(12)
            };
            let part: Vec<u8> = bytes.drain(..n.min(bytes.len())).collect();
            now += [0, 1_000_000, 30_000_000, 300_000_000, 6_000_000_000][self.next(5)];
            writeln!(s, "i {now} 0 {}", hex(&part)).unwrap();
            if self.next(8) == 0 {
                let report = "\x1b[=48;24;80;0;0t";
                writeln!(s, "i {now} 1 {}", hex(report.as_bytes())).unwrap();
            }
            if self.next(2) == 0 {
                s += "k\n";
            }
            if self.next(4) == 0 {
                now += [10_000_000, 26_000_000, 251_000_000][self.next(3)];
                writeln!(s, "i {now} 0 ").unwrap();
            }
        }
        for _ in 0..2 {
            now += 6_000_000_000;
            writeln!(s, "i {now} 0 ").unwrap();
        }
        s
    }

    fn widths(&mut self) -> String {
        let mut s = String::new();
        for _ in 0..20 {
            let cut = self.next(2) * 1000 + self.next(12);
            let text = (0..4).map(|_| self.text()).collect::<String>();
            writeln!(s, "w {} {cut} {}", self.next(4), hex(text.as_bytes())).unwrap();
        }
        s
    }

    fn script(&mut self) -> String {
        match self.next(4) {
            0 | 1 => self.frames(),
            2 => self.input(),
            _ => self.widths(),
        }
    }
}

#[test]
fn recorded_scripts_give_the_same_bytes_and_events() {
    let golden = include_str!("scripts.golden");
    let mine = run(include_str!("scripts.txt"));
    for (i, (a, b)) in mine.lines().zip(golden.lines()).enumerate() {
        assert_eq!(a, b, "line {}", i + 1);
    }
    assert_eq!(mine.len(), golden.len());
}

/// Prints the recorded scripts. Run it alone with `--ignored --no-capture` after changing the
/// generator.
#[test]
#[ignore = "writes the input of the other test"]
fn print_scripts() {
    let mut rng = Rng(7);
    for _ in 0..30 {
        print!("{}", rng.script());
    }
}

fn ask(oracle: &std::ffi::OsStr, script: &str) -> String {
    let mut child = std::process::Command::new(oracle)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let sent = script.to_owned();
    let writer = std::thread::spawn(move || input.write_all(sent.as_bytes()));
    let answer = child.wait_with_output().unwrap().stdout;
    writer.join().unwrap().unwrap();
    String::from_utf8(answer).unwrap().replace("Kind.", "")
}

#[test]
fn random_scripts_give_the_same_bytes_and_events() {
    let Some(oracle) = std::env::var_os("HEME_TERMINAL_ORACLE") else {
        return;
    };
    let cases: u64 = std::env::var("HEME_TERMINAL_CASES").map_or(200, |n| n.parse().unwrap());
    for seed in 1..=cases {
        let mut rng = Rng(u64::wrapping_mul(seed, 0x9E37_79B9_7F4A_7C15) | 1);
        let scripts: Vec<String> = (0..20).map(|_| rng.script()).collect();
        let all = scripts.concat();
        if run(&all) == ask(&oracle, &all) {
            continue;
        }
        for script in scripts {
            let (mine, theirs) = (run(&script), ask(&oracle, &script));
            let at = mine.lines().zip(theirs.lines()).position(|(a, b)| a != b);
            let line = |s: &str| at.and_then(|i| s.lines().nth(i)).map(String::from);
            if mine != theirs {
                let path = std::env::temp_dir().join("heme-terminal-script");
                std::fs::write(&path, &script).unwrap();
                let (mine, theirs) = (line(&mine), line(&theirs));
                panic!("seed {seed}, line {at:?} of {path:?}\n  heme {mine:?}\n blood {theirs:?}");
            }
        }
    }
}
