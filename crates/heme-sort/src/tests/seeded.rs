//! Upstream's seeded models. Its tape of choices is replaced by a generator, so
//! the inputs have the same shapes but other values.
use super::compare::{filtered_hash, reference_filter, reference_word, without_allocating};
use super::tables::*;
use super::*;
use crate::cli::Key;
use crate::compare::{cmp_version, wyhash};
use crate::engine::check;
use crate::external::{Limits, merge_files, sort_stream};
use crate::io::{Sink, Temps};
use crate::key::{blank_field, blank_field_slow, sep_field, sep_field_slow};
use crate::radix::keys::*;
use crate::radix::version::version_word;

const SEEDS: u64 = 40;

struct Tape(u64);

impl Tape {
    fn new(seed: u64) -> Tape {
        Tape(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    fn pick(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let x = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((x ^ x >> 31) % n as u64) as usize
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.pick(n) == 0
    }

    fn bool(&mut self) -> bool {
        self.one_in(2)
    }

    fn from<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.pick(items.len())]
    }

    fn seed(&mut self) -> u64 {
        1 + self.pick(1_000_000) as u64
    }

    fn end(&mut self) -> End {
        if self.bool() { End::Final } else { End::Bare }
    }

    fn flags(&mut self) -> Flags {
        let mode = self.from(&ALL_MODES);
        let filters = matches!(mode, Mode::Byte | Mode::Version | Mode::Random);
        Flags {
            mode,
            reverse: self.bool(),
            fold: self.bool(),
            blanks_start: self.bool(),
            dictionary: filters && self.one_in(3),
            printable: filters && self.one_in(3),
            ..Flags::default()
        }
    }

    /// A record in the style of `mode`. `raw` allows any byte.
    fn line(&mut self, mode: Mode, delim: u8, raw: bool, out: &mut Vec<u8>) {
        if self.one_in(4) {
            for _ in 0..1 + self.pick(3) {
                out.push(self.from(b" \t"));
            }
        }
        match mode {
            Mode::Byte | Mode::Random => {
                if self.one_in(3) {
                    out.extend(b"shared_pfx_");
                }
                let len = match self.pick(4) {
                    0 => self.pick(8),
                    1 => 8 + self.pick(8),
                    2 => 16 + self.pick(16),
                    _ => 32 + self.pick(16),
                };
                for _ in 0..len {
                    let any = raw && self.one_in(5);
                    let b = if any {
                        self.pick(256) as u8
                    } else {
                        self.from(b"abcAB01 \t-!~.:,_")
                    };
                    out.push(if b == delim { b'x' } else { b });
                }
                if delim == b'\n' && self.one_in(6) {
                    out.push(b'\r');
                }
            }
            Mode::Numeric | Mode::Human => {
                if self.one_in(8) {
                    out.extend(self.from(&["abc", "-"]).bytes());
                    return;
                }
                let mut s = String::new();
                if self.bool() {
                    s.push('-');
                }
                if self.one_in(4) {
                    s.push('0');
                }
                s += &self.pick(10_000).to_string();
                if self.one_in(3) {
                    s.push('.');
                    for _ in 0..1 + self.pick(6) {
                        s += &self.pick(10).to_string();
                    }
                }
                if mode == Mode::Human {
                    s += self.from(&SEED_UNITS);
                }
                out.extend(s.bytes());
                if self.one_in(5) {
                    out.push(b'a' + self.pick(4) as u8);
                }
            }
            Mode::General => {
                if self.bool() {
                    out.extend(self.from(&SEED_GEN_TOKENS).bytes());
                    return;
                }
                let mut s = if self.bool() {
                    "-".to_string()
                } else {
                    String::new()
                };
                s += &self.pick(1000).to_string();
                if self.bool() {
                    s += &format!(".{}", self.pick(100));
                }
                if self.bool() {
                    s += self.from(&["e-", "e"]);
                    s += &self.pick(20).to_string();
                }
                out.extend(s.bytes());
            }
            Mode::Month => {
                out.extend(self.from(&SEED_MONTHS).bytes());
                if self.one_in(3) {
                    out.extend(format!(" {}", self.pick(50)).bytes());
                }
            }
            Mode::Version => {
                if self.one_in(6) {
                    out.push(b'.');
                }
                let mut s = self.from(&["", ".", "a", "pkg", "file-", "v"]).to_string();
                for p in 0..self.pick(4) {
                    if p > 0 {
                        s.push('.');
                    }
                    if self.one_in(3) {
                        s.push('0');
                    }
                    s += &self.pick(25).to_string();
                }
                s += self.from(&SEED_VER_SUFFIXES);
                out.extend(s.bytes());
            }
        }
    }

    /// `count` records, some of them empty and some repeating the first one.
    fn document(&mut self, mode: Mode, delim: u8, raw: bool, count: usize, end: End) -> Vec<u8> {
        let mut out = vec![];
        for i in 0..count {
            if i > 0 && self.one_in(5) {
                let first = memchr::memchr(delim, &out).unwrap_or(out.len());
                out.extend_from_within(..first);
            } else if !self.one_in(12) {
                self.line(mode, delim, raw, &mut out);
            }
            if end == End::Final || i + 1 < count {
                out.push(delim);
            }
        }
        out
    }
}

#[test]
fn seeded_radix_sort_matches_comparison_sort_across_modes_modifiers_and_delimiters() {
    for seed in 0..SEEDS {
        let mut t = Tape::new(seed);
        let mut o = options(&[]);
        for _ in 0..48 {
            o.global = t.flags();
            o.unique = t.one_in(3);
            o.stable = t.one_in(3);
            o.zero = t.one_in(4);
            o.seed = t.seed();
            let (count, end) = (t.pick(41), t.end());
            let doc = t.document(o.global.mode, o.delim(), true, count, end);
            assert_sorts_like_reference(&doc, &o);
        }
    }
}

#[test]
fn seeded_multi_key_radix_sort_matches_comparison_sort_across_separators_offsets_and_stability() {
    let tokens = [
        "a",
        "A",
        "b",
        "02",
        "2",
        "10",
        "-1",
        "abcdefgh1",
        "abcdefgh2",
        "  x",
        "JAN",
        "",
    ];
    for seed in 0..SEEDS {
        let mut t = Tape::new(seed);
        let mut o = options(&[]);
        for _ in 0..48 {
            o.sep = t.from(&[None, Some(b':'), Some(b','), Some(b'\t')]);
            o.global = Flags {
                reverse: t.bool(),
                blanks_start: t.one_in(3),
                ..Flags::default()
            };
            o.unique = t.one_in(3);
            o.stable = t.one_in(3);
            o.seed = t.seed();
            o.keys.clear();
            for _ in 0..1 + t.pick(3) {
                let end_field = if t.one_in(3) { 0 } else { 1 + t.pick(5) };
                let flags = Flags {
                    blanks_end: t.one_in(4),
                    local: true,
                    ..t.flags()
                };
                o.keys.push(Key {
                    start_field: 1 + t.pick(5),
                    start_char: if t.one_in(3) { 1 + t.pick(4) } else { 0 },
                    end_field,
                    end_char: if end_field > 0 && t.one_in(3) {
                        1 + t.pick(4)
                    } else {
                        0
                    },
                    flags,
                });
            }
            let mut doc = vec![];
            let count = t.pick(37);
            for i in 0..count {
                for f in 0..1 + t.pick(5) {
                    if f > 0 {
                        match o.sep {
                            Some(s) => doc.push(s),
                            None => (0..1 + t.pick(2)).for_each(|_| doc.push(t.from(b" \t"))),
                        }
                    }
                    doc.extend(t.from(&tokens).bytes());
                }
                if t.bool() || i + 1 < count {
                    doc.push(b'\n');
                }
            }
            assert_sorts_like_reference(&doc, &o);
            let end = memchr::memchr(b'\n', &doc).unwrap_or(doc.len());
            let n = 1 + t.pick(5);
            match o.sep {
                Some(s) => {
                    let slow = sep_field_slow(&doc, 0, end, n, s);
                    assert_eq!(sep_field(&doc, 0, end, n, s), slow);
                }
                None => {
                    let skip = t.bool();
                    let slow = blank_field_slow(&doc, 0, end, n, skip);
                    assert_eq!(blank_field(&doc, 0, end, n, skip), slow);
                }
            }
        }
    }
}

/// The result of `-c` or `-C` on `data`, and the diagnostic.
fn check_bytes(data: &[u8], o: &Options) -> (bool, String) {
    stdio::replace(Capture {
        input: data.to_vec(),
        ..Capture::default()
    });
    let ok = check(o, 1).unwrap();
    let err = stdio::replace(Capture::default()).err;
    (ok, String::from_utf8(err).unwrap())
}

fn first_disorder(data: &[u8], o: &Options) -> Option<(usize, Vec<u8>)> {
    let mut lines: Vec<&[u8]> = data.split(|b| *b == o.delim()).collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let at = lines.windows(2).position(|w| {
        let order = cmp_records(w[0], w[1], o);
        order.is_gt() || o.unique && order.is_eq()
    })?;
    Some((at + 2, lines[at + 1].to_vec()))
}

#[test]
fn seeded_comparators_satisfy_preorder_axioms_and_check_agrees_with_the_first_disorder_oracle() {
    let mut disorders = 0;
    for seed in 0..SEEDS / 4 {
        let mut t = Tape::new(seed);
        let mut o = options(&["-c"]);
        for _ in 0..48 {
            o.global = t.flags();
            o.seed = t.seed();
            let mode = o.global.mode;
            (o.zero, o.unique) = (false, false);
            let [a, b, c] = [(); 3].map(|()| {
                let mut line = vec![];
                t.line(mode, b'\n', true, &mut line);
                line
            });
            let cmp = |a: &[u8], b: &[u8]| cmp_keys(a, b, &o, 0);
            assert!(cmp(&a, &a).is_eq());
            assert_eq!(cmp(&a, &b), cmp(&b, &a).reverse());
            if cmp(&a, &b).is_le() && cmp(&b, &c).is_le() {
                assert!(cmp(&a, &c).is_le());
            }
            let folded = a.to_ascii_uppercase().cmp(&b.to_ascii_uppercase());
            assert_eq!(compare_as(Kind::Fold, &a, &b), folded);

            o.zero = t.one_in(5);
            o.unique = t.bool();
            o.check = if o.zero || t.bool() {
                Check::Quiet
            } else {
                Check::Diagnose
            };
            let count = if t.one_in(5) {
                t.pick(2)
            } else {
                2 + t.pick(25)
            };
            let end = t.end();
            let doc = t.document(mode, o.delim(), false, count, end);
            let want = match first_disorder(&doc, &o) {
                None => (true, String::new()),
                Some((n, line)) => {
                    disorders += 1;
                    let line = String::from_utf8(line).unwrap();
                    let quiet = o.check == Check::Quiet;
                    let msg = format!("hsort: -:{n}: disorder: {line}\n");
                    (false, if quiet { String::new() } else { msg })
                }
            };
            assert_eq!(check_bytes(&doc, &o), want);
            let sorted = sorted_bytes(&doc, &o);
            assert_eq!(check_bytes(&sorted, &o), (true, String::new()));
        }
    }
    assert!(disorders > 0);
}

#[test]
fn seeded_k_way_merge_matches_sorting_the_concatenation_across_flags_and_delimiters() {
    let dir = tempfile::tempdir().unwrap();
    let tmp = dir.path().join("tmp");
    std::fs::create_dir(&tmp).unwrap();
    for seed in 0..SEEDS / 4 {
        let mut t = Tape::new(seed);
        let mut o = options(&["-m"]);
        o.temp_dirs.push(tmp.clone());
        for _ in 0..32 {
            o.global = Flags {
                mode: t.from(&[Mode::Byte, Mode::Numeric, Mode::Month, Mode::Version]),
                reverse: t.bool(),
                ..Flags::default()
            };
            o.unique = t.bool();
            o.stable = t.bool();
            o.zero = t.one_in(4);
            o.batch = 2 + t.pick(5);
            let delim = o.delim();
            o.files.clear();
            let mut all = vec![];
            for i in 0..1 + t.pick(6) {
                let count = t.pick(12);
                let chunk = t.document(o.global.mode, delim, true, count, End::Final);
                all.extend_from_slice(&chunk);
                let mut sorted = sorted_bytes(&chunk, &o);
                // Without its delimiter, an empty last record would be lost.
                if let [.., last, _] = sorted[..]
                    && last != delim
                    && t.one_in(4)
                {
                    sorted.pop();
                }
                let path = dir.path().join(format!("c{i}"));
                std::fs::write(&path, sorted).unwrap();
                o.files.push(path);
            }
            let mut sink = Sink::stdout();
            merge_files(&o, &mut Temps::new(&o), &mut sink).unwrap();
            sink.finish().unwrap();
            let merged = stdio::replace(Capture::default()).out;
            assert!(merged == sorted_bytes(&all, &o), "{o:?}");
            assert_eq!(entries(&tmp), 0);
        }
    }
}

#[test]
fn seeded_external_spill_matches_in_memory_radix_sort_across_z_crlf_and_unterminated_tails() {
    let dir = tempfile::tempdir().unwrap();
    let (tmp, input) = (dir.path().join("tmp"), dir.path().join("in"));
    std::fs::create_dir(&tmp).unwrap();
    for seed in 0..SEEDS / 4 {
        let mut t = Tape::new(seed);
        let mut o = options(&[]);
        o.temp_dirs.push(tmp.clone());
        o.files.push(input.clone());
        for _ in 0..32 {
            o.global = Flags {
                mode: t.from(&[Mode::Byte, Mode::Numeric, Mode::Version, Mode::Random]),
                reverse: t.bool(),
                ..Flags::default()
            };
            o.unique = t.bool();
            o.stable = t.bool();
            o.zero = t.one_in(3);
            o.buffer = t.from(&[256, 512, 1024]);
            o.batch = 2 + t.pick(4);
            o.seed = t.seed();
            let count = if t.one_in(8) {
                t.pick(3)
            } else {
                10 + t.pick(45)
            };
            let end = t.end();
            let doc = t.document(o.global.mode, o.delim(), true, count, end);
            std::fs::write(&input, &doc).unwrap();
            let mut sink = Sink::stdout();
            sort_stream(&o, Limits::new(&o, 1), &mut sink).unwrap();
            sink.finish().unwrap();
            let spilled = stdio::replace(Capture::default()).out;
            o.buffer = 0;
            assert!(spilled == sorted_bytes(&doc, &o), "{o:?}");
            assert_eq!(entries(&tmp), 0);
        }
    }
}

#[test]
fn seeded_filtered_hash_version_and_radix_key_packers_stay_zero_allocation_and_match_references() {
    let mut scratch = Vec::with_capacity(256);
    for seed in 0..SEEDS {
        let mut t = Tape::new(seed);
        for _ in 0..48 {
            let flags = Flags {
                dictionary: t.bool(),
                printable: t.bool(),
                fold: t.bool(),
                ..Flags::default()
            };
            let version = Flags {
                mode: Mode::Version,
                ..flags
            };
            let random = Flags {
                mode: Mode::Random,
                ..flags
            };
            let hash_seed = t.seed();
            let mut texts = [vec![], vec![]];
            if t.bool() {
                for s in &mut texts {
                    s.extend((0..t.pick(121)).map(|_| t.pick(256) as u8));
                }
            } else {
                let mode = t.from(&ALL_MODES);
                texts.iter_mut().for_each(|s| t.line(mode, b'\n', true, s));
            }
            let [a, b] = &texts;
            assert!(a.len() <= 128 && b.len() <= 128);
            let [fa, fb] = [a, b].map(|s| {
                s.iter()
                    .filter_map(|c| reference_filter(*c, flags))
                    .collect::<Vec<u8>>()
            });
            let hash = wyhash(&fa, hash_seed);
            assert_eq!(
                without_allocating(|| filtered_hash(a, flags, hash_seed)),
                hash
            );
            let word = without_allocating(|| pack(a, random, hash_seed, 0, &mut Vec::new()));
            assert_eq!(word, hash);
            let order = without_allocating(|| cmp_field(a, b, version, 0));
            assert_eq!(order, cmp_version(&fa, &fb));
            let word = without_allocating(|| pack(a, version, 0, 0, &mut scratch));
            assert_eq!(word, version_word(&fa, 0).0);
            for skip in [0, 4, 8, 16, 32] {
                let word = without_allocating(|| text_word(a, flags, skip));
                assert_eq!(word, reference_word(&fa, skip));
            }
            assert_eq!(number_word(a, 0, a.len()), number_slow(a));
            assert_eq!(human_word(a, flags.fold), human_slow(a, flags.fold));
        }
    }
}
