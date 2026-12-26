//! Generated inputs. Blood's test runner passes the seed; here each test goes through a fixed
//! number of them, with a generator of its own.
use super::fast::{find_literal_icase, icase_find_from};
use super::tables::*;
use super::*;
use crate::fast::slice::count_lines;
use crate::fast::translit::{Shift, effective};
use crate::regex::Regex;
use crate::translate::Flags;

const SEEDS: u64 = 16;

struct Tape(u64);

impl Tape {
    /// A number below `n`.
    fn pick(&mut self, n: usize) -> usize {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn byte(&mut self) -> u8 {
        self.pick(256) as u8
    }

    fn choose<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.pick(items.len())]
    }

    fn flip(&mut self) -> bool {
        self.pick(2) == 1
    }

    fn random_bytes(&mut self, max: usize) -> Vec<u8> {
        let pool = b"aAbBcCxX012 \t\n\r\x00\x80\xc0\xe0\xff";
        let n = self.pick(max + 1);
        (0..n)
            .map(|_| match self.pick(pool.len() + 4) {
                i if i < pool.len() => pool[i],
                _ => self.byte(),
            })
            .collect()
    }

    fn ascii_lines(&mut self, max_lines: usize, max_cols: usize, sep: u8) -> Vec<u8> {
        let mut v = vec![];
        let lines = self.pick(max_lines + 1);
        for i in 0..lines {
            for _ in 0..self.pick(max_cols + 1) {
                v.push(self.choose(b"aAbBcCxXyY012 "));
            }
            if i + 1 < lines || self.flip() {
                v.push(sep);
            }
        }
        v
    }
}

fn for_each_seed(f: impl Fn(&mut Tape)) {
    (0..SEEDS).for_each(|seed| f(&mut Tape(seed)));
}

fn ref_find_icase(hay: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(from);
    }
    let windows = hay.windows(needle.len()).enumerate().skip(from);
    let mut hits = windows.filter(|(_, w)| w.eq_ignore_ascii_case(needle));
    hits.next().map(|(p, _)| p)
}

#[test]
fn seeded_icase_literal_search_matches_scalar_ascii_lower_scan_across_arbitrary_bytes() {
    for_each_seed(|t| {
        for _ in 0..48 {
            let hay = t.random_bytes(160);
            let n = if t.pick(8) == 0 {
                0
            } else if t.pick(4) == 0 && !hay.is_empty() {
                1 + t.pick(hay.len().min(24))
            } else {
                1 + t.pick(20)
            };
            let needle: Vec<u8> = if n > 0 && hay.len() >= n && t.flip() {
                let start = t.pick(hay.len() - n + 1);
                let part = hay[start..start + n].iter();
                part.map(|b| {
                    if t.flip() {
                        b.to_ascii_uppercase()
                    } else {
                        b.to_ascii_lowercase()
                    }
                })
                .collect()
            } else {
                (0..n).map(|_| t.byte()).collect()
            };
            let from = t.pick(hay.len() + 8);
            let want = ref_find_icase(&hay, from, &needle);
            let got = find_literal_icase(&hay, from, &needle);
            assert_eq!(got, want.unwrap_or(hay.len() + 1));
            // An empty needle never reaches this search in hsed.
            if n > 0 {
                let got = icase_find_from(&hay, from, &needle);
                assert_eq!(got, want.unwrap_or(hay.len()));
            }
        }
    });
}

fn ref_count_lines(data: &[u8], sep: u8) -> u64 {
    let count = data.iter().filter(|b| **b == sep).count() as u64;
    match data.last() {
        None => 0,
        Some(b) if *b == sep => count,
        Some(_) => count + 1,
    }
}

/// The only run of bytes that move by the same nonzero distance, if there is exactly one.
fn classify_shift_runs(lut: &[u8; 256]) -> Option<Shift> {
    let moves: Vec<u8> = (0..=255u8)
        .map(|b| lut[usize::from(b)].wrapping_sub(b))
        .collect();
    let mut at = 0;
    let mut runs = vec![];
    for run in moves.chunk_by(|a, b| a == b) {
        if run[0] != 0 {
            runs.push(Shift {
                lo: at as u8,
                span: (run.len() - 1) as u8,
                delta: run[0],
            });
        }
        at += run.len();
    }
    (runs.len() == 1).then(|| runs[0])
}

#[test]
fn seeded_fast_count_lines_fast_effective_lut_and_fast_detect_shift_match_scalar_references() {
    for_each_seed(|t| {
        for _ in 0..40 {
            let sep = t.choose(b"\n\0");
            let data = t.random_bytes(180);
            assert_eq!(count_lines(&data, sep), ref_count_lines(&data, sep));

            let mut lut: [u8; 256] = std::array::from_fn(|i| i as u8);
            match t.pick(3) {
                0 => assert_eq!(Shift::detect(&lut), None),
                1 => {
                    let (a, b) = (t.byte(), t.byte());
                    let (lo, hi) = (a.min(b), a.max(b));
                    let delta = 1 + t.pick(255) as u8;
                    for i in lo..=hi {
                        lut[usize::from(i)] = i.wrapping_add(delta);
                    }
                    let span = hi - lo;
                    assert_eq!(Shift::detect(&lut), Some(Shift { lo, span, delta }));
                }
                _ => {
                    for _ in 0..1 + t.pick(24) {
                        lut[t.pick(256)] = t.byte();
                    }
                    assert_eq!(Shift::detect(&lut), classify_shift_runs(&lut));
                }
            }
            let eff = effective(&lut, sep);
            for b in 0..=255u8 {
                let want = if b == sep { sep } else { lut[usize::from(b)] };
                assert_eq!(eff[usize::from(b)], want);
            }
            let shift = Shift::detect(&eff);
            assert_eq!(shift, classify_shift_runs(&eff));
            if let Some(s) = shift {
                for b in 0..=255u8 {
                    let inside = b.wrapping_sub(s.lo) <= s.span;
                    let want = b.wrapping_add(if inside { s.delta } else { 0 });
                    assert_eq!(eff[usize::from(b)], want);
                }
            }
        }
    });
}

#[test]
fn seeded_fast_paths_match_vm_byte_for_byte_across_generated_scripts_and_configs() {
    let _world = world::enter();
    let translits = [
        ("ab", "ba"),
        ("abc", "XYZ"),
        ("aA0", "Xx1"),
        ("abcdefghijklmnopqrstuvwxyz", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
    ];
    for_each_seed(|t| {
        let mut handled = 0;
        for _ in 0..36 {
            let quiet = t.flip();
            let dialect = t.choose(&[Dialect::Bre, Dialect::Ere]);
            let sep = t.choose(b"\n\0");
            let posix = t.pick(4) == 0;
            let c = Cfg {
                quiet,
                dialect,
                sep,
                posix,
                ..cfg()
            };
            let input = if t.pick(3) == 0 {
                t.random_bytes(96)
            } else {
                t.ascii_lines(6, 16, sep)
            };
            let kind = t.pick(12);
            let pat = t.choose(SEED_PATS);
            let repl = t.choose(SEED_REPLS);
            let script = match kind {
                0 => format!("s/{pat}/{repl}/"),
                1 => format!("s/{pat}/{repl}/g"),
                2 => format!("s/{pat}/{repl}/2"),
                3 if !posix => format!("s/{pat}/{repl}/gI"),
                4 => {
                    let (from, to) = t.choose(&translits);
                    format!("y/{from}/{to}/")
                }
                5 => format!("/{pat}/d"),
                6 => format!("/{pat}/p"),
                7 => format!(
                    "{},{}{}",
                    1 + t.pick(5),
                    1 + t.pick(5),
                    t.choose(&["d", "p"])
                ),
                8 => format!("{}q", 1 + t.pick(6)),
                9 if !posix => format!("{}Q", 1 + t.pick(6)),
                10 if sep == b'\n' => "N;s/\\n/ /".into(),
                11 => "s/a/Z/g;s/b/Y/g".into(),
                _ => "p".into(),
            };
            let (fast, vm, has_plan) = run_fast_pair(&script, &input, c);
            if has_plan {
                assert!(
                    fast == vm,
                    "{script} on {:?}",
                    input.escape_ascii().to_string()
                );
                handled += 1;
            }
        }
        assert!(handled > 0);
    });
}

#[test]
fn seeded_transliteration_substitution_hold_space_and_line_count_obey_algebraic_invariants() {
    let _world = world::enter();
    for_each_seed(|t| {
        for _ in 0..32 {
            let sep = t.choose(b"\n\0");
            let c = Cfg { sep, ..cfg() };
            let quiet = Cfg { quiet: true, ..c };
            let input = &t.ascii_lines(6, 14, sep)[..];

            assert_sed_bytes("", input, input, c);
            let atom = t.choose(&["a", "b", "x", "0", "foo"]);
            assert_sed_bytes(&format!("s/{atom}/{atom}/g"), input, input, c);
            assert_sed_bytes("", input, b"", quiet);
            assert_sed_bytes("d", input, b"", c);
            assert_sed_bytes("h;d", input, b"", c);
            assert_sed_bytes("p", input, input, quiet);
            assert_sed_bytes("h;g", input, input, c);
            assert_sed_bytes("N;P;D", input, input, c);

            let swapped = run_vm_raw("y/ab/ba/", input, c);
            assert_sed_bytes("y/ab/ba/", swapped, input, c);
            let upper = "y/abcdefghijklmnopqrstuvwxyz/ABCDEFGHIJKLMNOPQRSTUVWXYZ/";
            assert_sed_bytes(upper, input, input.to_ascii_uppercase(), c);

            let lines = count_lines(input, sep) as usize;
            if lines > 0 {
                let k = 1 + t.pick(lines);
                let parts: Vec<&[u8]> = input.split(|b| *b == sep).take(k).collect();
                let want = [&parts.join(&sep)[..], &[sep]].concat();
                assert_sed_bytes(&format!("{k}q"), input, want, c);
            }

            let input = t.ascii_lines(6, 12, b'\n');
            let numbers = 1..=count_lines(&input, b'\n');
            let want: String = numbers.map(|n| format!("{n}\n")).collect();
            assert_sed_bytes("=", input, want, mode_cfg(SedMode::QuietBre));
        }
    });
}

#[test]
fn seeded_cli_flag_aliases_and_regex_compilation_obey_equivalence_invariants() {
    let _world = world::enter();
    for_each_seed(|t| {
        let (mut ere_differs, mut posix_differs) = (0, 0);
        for step in 0..32 {
            let a = match step {
                0 => "s/a+/X/g",
                1 => "s/a/\\u&/g",
                _ => t.choose(SEED_EXPR_PARTS),
            };
            let b = if step < 2 {
                "s/b/B/"
            } else {
                t.choose(SEED_EXPR_PARTS)
            };
            let combined = &format!("{a}\n{b}")[..];
            let mut input = t.ascii_lines(5, 10, b'\n');
            if step < 2 {
                input.extend_from_slice(b"aa\n");
            }
            let run = |words: &[&str]| {
                let r = exec_bytes(&bytes_of(words), &input, &[]);
                assert_eq!((r.0, &r.2[..]), (0, &b""[..]), "{words:?}");
                r.1
            };
            let joined = run(&[combined]);
            assert_eq!(run(&["-e", a, "-e", b]), joined);
            let extended = run(&["-E", combined]);
            assert_eq!(run(&["-r", combined]), extended);
            ere_differs += u32::from(extended != joined);
            assert_eq!(run(&[combined]), joined);

            let [by_flag, by_env] = [(&["--posix", a][..], false), (&[a], true)].map(|(w, env)| {
                let Ok(Command::Run(c)) = parse_cli(w, env) else {
                    panic!("{w:?}");
                };
                c
            });
            assert_eq!(by_flag.posix, by_env.posix);
            assert_eq!(by_flag.quiet, by_env.quiet);
            assert!(by_flag.dialect == by_env.dialect);
            assert_eq!(by_flag.line_wrap, by_env.line_wrap);

            let pat = t.choose(SEED_PATS);
            let dialect = t.choose(&[Dialect::Bre, Dialect::Ere]);
            let flags = Flags {
                icase: t.flip(),
                multiline: t.flip(),
                ..Flags::default()
            };
            let re = Regex::new(pat.as_bytes(), dialect, flags).unwrap();
            // A bare anchor has no case to keep.
            assert!(re.shape.icase == flags.icase || re.is_anchor_start() || re.is_anchor_end());

            let by_flag = run(&["--posix", combined]);
            world::with(|w| w.posix = true);
            let by_env = run(&[combined]);
            world::with(|w| w.posix = false);
            assert_eq!(by_flag, by_env);
            posix_differs += u32::from(by_flag != joined);
        }
        assert!(ere_differs > 0 && posix_differs > 0);
    });
}

#[test]
fn seeded_split_stdin_reads_match_unsplit_stdin_and_run_vm_bytes_across_arbitrary_chunks() {
    let _world = world::enter();
    for_each_seed(|t| {
        for _ in 0..32 {
            let script = t.choose(SEED_STREAM_SCRIPTS);
            let nul = t.flip();
            let quiet = t.pick(3) == 0;
            let sep = if nul { 0 } else { b'\n' };
            let input = if t.flip() {
                t.random_bytes(140)
            } else {
                t.ascii_lines(6, 18, sep)
            };
            let mode = t.pick(3);
            let mut sizes = vec![];
            let mut left = input.len();
            while left > 0 {
                let size = match mode {
                    0 => 1,
                    1 => 1 + t.pick(left.min(7)),
                    _ => 1 + t.pick(left),
                };
                sizes.push(size);
                left -= size;
            }
            let mut words = vec![];
            if nul {
                words.push(&b"-z"[..]);
            }
            if quiet {
                words.push(b"-n");
            }
            words.push(script.as_bytes());

            let whole = exec_bytes(&words, &input, &[]);
            let split = exec_bytes(&words, &input, &sizes);
            assert_eq!((whole.0, &whole.2[..]), (0, &b""[..]), "{script}");
            assert_eq!(split, whole, "{script}");
            let c = Cfg {
                quiet,
                sep,
                ..cfg()
            };
            assert_eq!(run_vm_raw(script, &input, c), whole.1, "{script}");
        }
    });
}
