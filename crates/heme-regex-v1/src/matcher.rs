//! regex.Matcher: a compiled pattern that says whether a whole `str` matches, or searches in one:
//!
//!     let email = regex.Matcher.compile("[^@\\s]+@[^@\\s]+\\.[a-z]{2,}", regex.CompileOptions {})?
//!     email.matches("ann@example.org")
//!
//! `compile` fails with `regex.Refused` when it can't take the pattern. A `const` can't pass a
//! failure on, so to compile the pattern at build time, keep an `Option`. A refused pattern gives
//! `.None`:
//!
//!     const EMAIL: Option<regex.Matcher> =
//!         (try regex.Matcher.compile("[^@\\s]+@[^@\\s]+\\.[a-z]{2,}", regex.CompileOptions {})).ok()
//!
//! `regex.parse` describes the syntax, and `regex.CompileOptions` can change it. `matches` needs
//! the whole input to match; `regex.find`, `regex.is_match` and `regex.find_all` search inside it.
//! The engine never backtracks. Unlike `regex.pattern`, which splits text into pieces and takes the
//! first alternative that matches, `matches` asks only whether some way through the pattern spells
//! the whole input, so `a|ab` matches `ab`.
use crate::*;

mod find;
mod scan;

pub use find::*;
pub(crate) use scan::*;

/// A DFA over a pattern's classes. State 0 is dead and 1 the start: `next[state * stride + class]`
/// is the state after one scalar of `class`, and bit `k` of `accepts[state]` says a match can end
/// there when the next symbol is class `k`, or end of input for the bit `one << stride`. Keeping
/// the whole mask, not one bit, is what makes `$` and `(?!X)` mean what they say: end of input and
/// the scalar outside `X` are different questions, and a search asks one of them per position.
/// `alphabet` maps a scalar to its class, as for `reader`.
///
/// `fwd` and `un` restate that table for scanning raw bytes: one `u32` per state and class, with
/// the next state already shifted into its row, so a step is one array load. `fwd` starts where
/// the pattern does and `un` may start a match at any symbol. A positive run can encode these
/// transitions with one counter in `prog.run`. `fast` means one class covers all wide scalars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matcher {
    pub(crate) stride: usize,
    pub(crate) next: Vec<u16>,
    pub(crate) accepts: Vec<usize>,
    pub(crate) inv: Vec<usize>,
    pub(crate) alphabet: Alphabet,
    /// The pattern starts with `^`, so a search may only try the first byte.
    pub(crate) anchored: bool,
    pub(crate) fwd: Dfa,
    pub(crate) un: Dfa,
    pub(crate) fast: bool,
    /// What a search from every position may jump over while idle in start state(s).
    pub(crate) skip: SkipKind,
    pub(crate) lead: LeadSkip,
    pub(crate) inner: InnerSkip,
    /// Multi-literal SIMD prefilter (`SlimTeddy` / `FatTeddy`) for `2..=64` non-empty literals.
    pub(crate) teddy: Option<Teddy>,
    pub(crate) teddy_full: bool,
    /// Aho–Corasick automaton for a `65+`-arm literal alternation: it answers `find` / `is_match` /
    /// `find_all` exactly (leftmost-first), so the scan never steps every arm at every byte.
    pub(crate) wide: Option<AhoCorasick>,
    /// Whole-buffer required-byte prefilter derived from the parsed AST.
    pub(crate) prefilter: Prefilter,
    /// Class bitmask of `\w` when the pattern uses `\b`/`\B`, or `0` otherwise.
    pub(crate) word_mask: usize,
    /// Anchored start state when preceded by a word scalar (`2` if distinct from state `1`).
    pub(crate) word_start: usize,
    /// Compact PikeVM bytecode (shares `alphabet`), enabling `captures` on every `Matcher`.
    pub(crate) prog: PikeProg,
    /// Route `matches` / `is_match` / `find` / `find_all` through `prog` (lazy, multiline, mixed anchor).
    pub(crate) use_pike: bool,
    /// Whole-word (`-w`) wrapper active: invalid UTF-8 adjacent to a match disqualifies the boundary.
    pub(crate) wrap_word: bool,
    /// A match may not start next to a stray ill-formed UTF-8 byte: `-w`'s `(?<!\w)` and a
    /// Unicode `\b{start-half}` both need a real scalar before the match, so the scan pins the
    /// lane a broken byte resets to at the word lane instead of re-decoding across it.
    pub(crate) ill_prev_word: bool,
    /// The pattern's `\b`/`\B` reads the Unicode word set: the scalar before a position is
    /// re-decoded across up to three stray continuation bytes (`regex-automata`'s `decode_last`),
    /// where an ASCII `\b` calls that byte non-word. False without a word boundary.
    pub(crate) word_uni: bool,
    /// The pattern contains a Unicode `\B` (not-word-boundary): on non-ASCII / ill-formed UTF-8
    /// inputs, `\B` fails whenever either side fails UTF-8 decoding, so non-ASCII inputs route
    /// through the PikeVM where per-side validity is tracked explicitly.
    pub(crate) has_uni_nwb: bool,
    /// Cached single-byte (or ASCII-folded single-letter) lead for `find_all_lead_byte_into`.
    pub(crate) single_lead: SingleLead,
    /// Return POSIX leftmost-longest whole-match spans across every backend (DFA, PikeVM, Teddy, Aho-Corasick).
    pub(crate) longest: bool,
}

/// The bytes that leave an unanchored search's idle start state(s): 1..3 exact ASCII bytes,
/// 2..3 ASCII case-folded letter pairs, or a contiguous ASCII range of at most 32.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SkipKind {
    None,
    Byte { b: u8 },
    Byte2 { a: u8, b: u8 },
    Byte3 { a: u8, b: u8, c: u8 },
    Fold2 { a: u8, b: u8 },
    Fold3 { a: u8, b: u8, c: u8 },
    Range { lo: u8, span: u8 },
}

/// One row per state of `1 << shift` entries: `trans[state << shift | class]`. The state part of
/// an entry is already scaled, so a scan reads `trans[(state & STATE_MASK) + class]` and its top
/// bits say what the arrival state accepts. Empty for a counted run or an oversized table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Dfa {
    pub(crate) trans: Vec<u32>,
    pub(crate) accepts: Vec<usize>,
    pub(crate) inv: Vec<usize>,
    pub(crate) shift: u8,
    pub(crate) direct: Vec<u16>,
}

/// An entry's arrival state accepts for some next symbol.
pub(crate) const MATCH_BIT: u32 = 1 << 31;

/// An entry's arrival state accepts whatever comes next, end of input included, so a scan stops
/// without reading another symbol.
pub(crate) const PURE_MATCH_BIT: u32 = 1 << 30;

/// The state part of a flat transition entry: both tag bits cleared.
pub(crate) const STATE_MASK: u32 = 0x3fff_ffff;

/// Maximum states eligible for a compact 256-entry direct `u16` ASCII transition table
/// (`63 << 8 = 0x3f00 <= DSTATE_MASK`, at most 32 KiB per table, keeping bits 14..15 free for
/// accept tags and `DWIDE_ENTRY = 0xffff` for non-ASCII bytes).
pub(crate) const DIRECT_MAX_STATES: usize = 64;

pub(crate) const DIRECT_MAX_ENTRIES: usize = 16384;

pub(crate) const DPURE_MATCH_BIT: u32 = 0x4000;

pub(crate) const DSTATE_MASK: u32 = 0x3fff;

pub(crate) const DDEAD_ENTRY: u16 = 0xfffe;

pub(crate) const DDEAD_U32: u32 = 0xfffe;

pub(crate) const DWIDE_ENTRY: u16 = 0xffff;

/// The most states a matcher may have; a pattern that needs more is refused. A bounded repeat
/// costs one state per copy, so a four-digit bound (`a{1,4096}`) must fit: the cap leaves room for
/// a two-symbol body (`(ab){1,4096}`) at 2 states a copy. `COMPILE_WORK_BUDGET` still bounds the
/// work and memory a compile may spend, so a larger cap cannot become a DoS.
pub(crate) const MATCH_STATES: usize = 16384;

/// The most entries one flat table may hold: a megabyte of states and classes.
pub(crate) const FLAT_ENTRIES: usize = 262144;

/// A table that was not built.
pub(crate) fn match_no_dfa() -> Dfa {
    Dfa {
        trans: Vec::new(),
        accepts: Vec::new(),
        inv: Vec::new(),
        shift: 0,
        direct: Vec::new(),
    }
}

impl Matcher {
    /// Whether `m` routes matching through the general Pike engine instead of a deterministic scan.
    pub fn uses_pike(&self) -> bool {
        self.use_pike
    }
}

impl Matcher {
    /// Whether a search may only match at the beginning of the input.
    #[inline]
    pub fn is_anchored(&self) -> bool {
        self.anchored
    }
}

impl Matcher {
    /// Whether all wide scalars share one DFA class, enabling the byte-scan fast path.
    #[inline]
    pub fn has_fast_wide_class(&self) -> bool {
        self.fast
    }
}

impl Matcher {
    /// The sound required-byte filter available to a caller driving its own scan.
    #[inline]
    pub fn prefilter(&self) -> Prefilter {
        self.prefilter
    }
}

/// Pattern syntax grammar accepted by `Matcher.compile` and `Matcher.compile_with_unicode`.
///
/// `PosixBre` and `PosixEre` parse the linear-time subset of POSIX.1-2017 BRE (§9.3) and
/// ERE (§9.4), without GNU BRE extensions (`\+`, `\?`, `\|`) or Perl escapes (`\d`, `\w`,
/// `\s`). Backreferences (`\1`–`\9`), collating symbols (`[[.ch.]]`), equivalence classes
/// (`[[=a=]]`), and negated `[:^...:]` classes fail with `Refused`. In `PosixEre`, an unmatched
/// `)` and a bare `}` outside a bound match literally per POSIX.1-2017 §9.4.3. Set
/// `CompileOptions.longest = true` to request POSIX leftmost-longest spans on PikeVM paths;
/// `.` excludes newline and `^`/`$` match start/end of input, matching `Matcher`'s defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// Default `pkg/regex` syntax.
    Default,
    /// POSIX.1-2017 Extended Regular Expressions (ERE, §9.4).
    PosixEre,
    /// POSIX.1-2017 Basic Regular Expressions (BRE, §9.3).
    PosixBre,
}

/// Options controlling how `Matcher.compile`, `Matcher.compile_with_unicode`, and
/// `Matcher.from_parsed` parse and compile a pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompileOptions {
    /// Start parsing in Unicode mode (`true`) or byte mode (`false`, `rg --no-unicode`) until an
    /// inline `(?u)` or `(?-u)` switches it. Ignored by `Matcher.from_parsed`.
    pub unicode: bool,
    /// Read POSIX bracket classes (such as `[[:alpha:]]`) as Unicode properties instead of ASCII
    /// subsets (the Oniguruma/jq reading). Ignored by `Matcher.from_parsed`.
    pub ucp: bool,
    /// Wrap the pattern in whole-word boundaries `(?<!\w)(?:...)(?!\w)` (`rg -w`).
    pub word: bool,
    /// Parse and DFA compilation budget (`ConstBounded` vs `Runtime` PikeVM fallback).
    pub budget: BudgetMode,
    /// Return POSIX leftmost-longest whole-match spans across every backend (DFA, PikeVM, Teddy,
    /// and Aho-Corasick). Intended for patterns without submatch captures; `captures` keeps
    /// ordered-alternative semantics when `prog.captures >= 1` (with zero groups it stays
    /// leftmost-longest).
    pub longest: bool,
    /// Pattern syntax grammar (`Default`, `PosixEre`, or `PosixBre`). Ignored by
    /// `Matcher.from_parsed`.
    pub dialect: Dialect,
}
impl Default for CompileOptions {
    fn default() -> CompileOptions {
        CompileOptions {
            unicode: true,
            ucp: false,
            word: false,
            budget: BudgetMode::ConstBounded,
            longest: false,
            dialect: Dialect::Default,
        }
    }
}

impl Matcher {
    /// Parse `pattern` against the builtin pinned UCD 16.0.0 tables and compile it to a `Matcher`.
    /// Supports inline `(?-u)` / `(?u)` / `(?s)` flags under `Dialect.Default`, or POSIX.1-2017
    /// BRE/ERE under `Dialect.PosixBre` / `Dialect.PosixEre`; refuses unsupported syntax, unknown
    /// properties, or patterns exceeding the selected `options.budget`.
    pub fn compile(pattern: &str, options: CompileOptions) -> Result<Matcher, Refused> {
        let parsed = parse_with_dialect(
            pattern,
            &empty_unicode(),
            true,
            options.budget,
            Flags {
                icase: false,
                unicode: options.unicode,
                dotall: false,
                multiline: false,
                crlf: false,
                extended: false,
                swap_greed: false,
            },
            options.ucp,
            false,
            options.dialect,
        )?;
        let m = if options.word {
            let ws = if parsed.word_unicode {
                Set {
                    ranges: word_ranges(),
                }
            } else {
                pat_ascii_word()
            };
            word_matcher(parsed, ws, options.budget)?
        } else {
            matcher_from_parsed(&parsed, WB_NONE, false, options.budget)?
        };
        Ok(apply_longest(m, options.longest))
    }
}

impl Matcher {
    /// Parse `pattern` against caller-pinned `tables` (such as `regex.ascii()`) and compile it to a
    /// `Matcher`.
    pub fn compile_with_unicode(
        pattern: &str,
        tables: &Unicode,
        options: CompileOptions,
    ) -> Result<Matcher, Refused> {
        let parsed = parse_with_dialect(
            pattern,
            tables,
            false,
            options.budget,
            Flags {
                icase: false,
                unicode: options.unicode,
                dotall: false,
                multiline: false,
                crlf: false,
                extended: false,
                swap_greed: false,
            },
            options.ucp,
            false,
            options.dialect,
        )?;
        let m = if options.word {
            let ws = if parsed.word_unicode {
                let mut p = pat_parser("", false);
                pat_word(&mut p, tables)?
            } else {
                pat_ascii_word()
            };
            word_matcher(parsed, ws, options.budget)?
        } else {
            matcher_from_parsed(&parsed, WB_NONE, false, options.budget)?
        };
        Ok(apply_longest(m, options.longest))
    }
}

impl Matcher {
    /// Compile an already-parsed `Parsed` tree to a `Matcher` without re-parsing.
    /// Applies `options.word`, `options.budget`, and `options.longest`; `options.unicode`,
    /// `options.ucp`, and `options.dialect` are parse-time options and do not alter `parsed`. Whole-word compilation
    /// (`word: true`) of a tree parsed against custom pinned `Unicode` tables in Unicode mode requires
    /// `Matcher.compile_with_unicode`.
    pub fn from_parsed(parsed: &Parsed, options: CompileOptions) -> Result<Matcher, Refused> {
        let m = if options.word {
            if !parsed.builtin && parsed.word_unicode {
                return Err(Refused { from: 0, to: parsed.text_len, why: "whole-word compilation of custom Unicode tables requires Matcher.compile_with_unicode".to_string() });
            }
            let ws = if parsed.word_unicode {
                Set {
                    ranges: word_ranges(),
                }
            } else {
                pat_ascii_word()
            };
            if ws.ranges.is_empty() {
                return Err(Refused {
                    from: 0,
                    to: parsed.text_len,
                    why: "the pinned Unicode rows name no scalar for this class".to_string(),
                });
            }
            let wid = find_word_set(&parsed.sets, &ws);
            if wid < parsed.sets.len() {
                matcher_from_parsed(parsed, wid, true, options.budget)?
            } else {
                let max_atoms = pat_max_atoms(options.budget);
                if parsed.sets.len() >= max_atoms {
                    return Err(Refused {
                        from: 0,
                        to: parsed.text_len,
                        why: format!("a pattern may name at most {max_atoms} distinct atoms"),
                    });
                }
                word_matcher(parsed.clone(), ws, options.budget)?
            }
        } else {
            matcher_from_parsed(parsed, WB_NONE, false, options.budget)?
        };
        Ok(apply_longest(m, options.longest))
    }
}

pub(crate) fn apply_longest(mut m: Matcher, longest: bool) -> Matcher {
    if longest {
        m.longest = true;
        m.prog.longest = true;
    }
    m
}

pub(crate) fn find_word_set(sets: &[Set], ws: &Set) -> usize {
    for i in 0..sets.len() {
        if pat_set_eq(&sets[i], ws) {
            return i;
        }
    }
    sets.len()
}

pub(crate) fn word_matcher(
    mut parsed: Parsed,
    ws: Set,
    budget: BudgetMode,
) -> Result<Matcher, Refused> {
    if ws.ranges.is_empty() {
        return Err(Refused {
            from: 0,
            to: parsed.text_len,
            why: "the pinned Unicode rows name no scalar for this class".to_string(),
        });
    }
    let wid = find_word_set(&parsed.sets, &ws);
    if wid == parsed.sets.len() {
        parsed.sets.push(ws);
    }
    let max_atoms = pat_max_atoms(budget);
    if parsed.sets.len() > max_atoms {
        return Err(Refused {
            from: 0,
            to: parsed.text_len,
            why: format!("a pattern may name at most {max_atoms} distinct atoms"),
        });
    }
    matcher_from_parsed(&parsed, wid, true, budget)
}

/// Whether `c` is a Unicode 16.0.0 Perl word scalar (`\w` in default Unicode mode).
pub fn is_word_scalar(c: u32) -> bool {
    is_word(c)
}

/// Whether `parts` contains any `WordBoundKind.NotBoundary` (`\B`) node.
pub(crate) fn pat_has_not_boundary(parts: &[Part]) -> bool {
    for i in 0..parts.len() {
        if matches!(
            parts[i],
            Part::WordBound {
                kind: WordBoundKind::NotBoundary,
                ..
            }
        ) {
            return true;
        }
    }
    false
}

pub(crate) fn matcher_from_parsed(
    parsed: &Parsed,
    extra_wb: usize,
    wrap_word: bool,
    budget: BudgetMode,
) -> Result<Matcher, Refused> {
    let tlen = parsed.text_len;
    let mut wb = pat_wb_set(&parsed.parts);
    let mut mixed_wb = false;
    if wb == WB_MIXED || (wrap_word && wb != WB_NONE && wb != extra_wb) {
        if matches!(budget, BudgetMode::Runtime) {
            mixed_wb = true;
        } else {
            return Err(Refused {
                from: 0,
                to: tlen,
                why: "mixing Unicode and ASCII word boundaries in one pattern is refused"
                    .to_string(),
            });
        }
    }
    if wrap_word {
        wb = extra_wb;
    }
    let word_uni = if wb == WB_NONE || wb == WB_MIXED {
        false
    } else {
        wb_unicode(&parsed.sets[wb])
    };
    // A byte-mode (`--no-unicode`) boundary is ASCII-only, so a stray ill-formed byte before the
    // match is simply a non-word byte and never disqualifies the start.
    let ill_prev_word =
        word_uni && (wrap_word || pat_start_half_unicode(&parsed.parts, &parsed.sets));
    // A `65+`-arm literal alternation is one automaton, not 65 Teddy buckets: it finds the same
    // leftmost-first span `find` reports but in one pass over the bytes.
    let wide: Option<AhoCorasick> = if parsed.raw_bytes {
        None
    } else {
        extract_aho(parsed)
    };
    let wide_any = wide.is_some();
    // The PikeVM stays the fallback for `captures` and whole-string `matches`, and a wide
    // alternation alone can outgrow the compile-time op budget, so it gets the runtime one.
    let pike_cap: usize = if wide_any || matches!(budget, BudgetMode::Runtime) {
        PIKE_RUNTIME_MAX_OPS
    } else {
        PIKE_MAX_OPS
    };
    let plan = extract_prefilter_plan(parsed);
    let prefilter = plan.pf;
    let tex = extract_teddy(parsed, wrap_word, !matches!(plan.inner, InnerSkip::None));
    let teddy_full = tex.full;
    if parsed.raw_bytes {
        return byte_matcher(parsed, extra_wb, prefilter, plan.inner, tex, pike_cap, wide);
    }
    let over_nfa = matches!(budget, BudgetMode::Runtime)
        && pat_node_cost(&parsed.parts, parsed.root) > MAX_NODES;
    let use_pike = wide_any
        || parsed.mixed_anchor
        || parsed.has_multiline
        || parsed.has_lazy
        || mixed_wb
        || over_nfa;
    let words = pat_sig_words(parsed.sets.len());
    let mut sig = vec![0; words];
    let split = pat_partition_mode(&parsed.sets, &mut sig, words, parsed.raw_ill);
    let pieces = pat_compact(
        &(if parsed.raw_ill {
            split
        } else {
            pat_coalesce_surrogates(split)
        }),
        &mut sig,
        words,
    );
    let count = sig.len() / words;
    if count + 1 > PAT_CLASSES {
        // No scalar class ID can represent this alphabet in one mask. The byte VM
        // already lowers arbitrary Unicode sets to UTF-8 sequences.
        if wide_any || (matches!(budget, BudgetMode::Runtime) && parsed.builtin) {
            return byte_matcher(parsed, extra_wb, prefilter, plan.inner, tex, pike_cap, wide);
        }
        return Err(Refused {
            from: 0,
            to: tlen,
            why: "the pattern names more classes than one mask holds".to_string(),
        });
    }
    let masks = pat_masks(&sig, words, parsed.sets.len());
    let word_mask: usize = if wb == WB_NONE || wb == WB_MIXED {
        0
    } else {
        masks[wb]
    };
    let counted: Option<PikeProg> = if wrap_word {
        None
    } else {
        counted_program(parsed, &masks)
    };
    if use_pike || counted.is_some() {
        let mut prog = match &counted {
            Some(run) => run.clone(),
            None => pike_compile_prog_with_cap(
                parsed, &masks, count, word_mask, wrap_word, word_uni, plan.inner, tex.teddy,
                teddy_full, pike_cap,
            )?,
        };
        let alphabet = pat_alphabet_mode(&pieces, parsed.raw_ill);
        let direct = prog.run.is_some();
        if !direct {
            pike_init_accel(&mut prog, &alphabet);
        }
        let fast = direct && alphabet.pages.is_empty() && alphabet.cells.len() == 1;
        return Ok(Matcher {
            stride: count,
            next: Vec::new(),
            accepts: Vec::new(),
            inv: Vec::new(),
            alphabet,
            anchored: parsed.anchored,
            fwd: match_no_dfa(),
            un: match_no_dfa(),
            fast,
            skip: SkipKind::None,
            lead: LeadSkip::None,
            inner: InnerSkip::None,
            teddy: None,
            teddy_full: false,
            prefilter,
            wide,
            word_mask,
            word_start: 1,
            prog,
            use_pike: !direct,
            wrap_word,
            ill_prev_word,
            word_uni,
            has_uni_nwb: false,
            single_lead: SingleLead::None,
            longest: false,
        });
    }
    let teddy_opt: Option<Teddy> = tex.teddy;
    let mut prog = pike_compile_prog_with_cap(
        parsed, &masks, count, word_mask, wrap_word, word_uni, plan.inner, None, false, pike_cap,
    )?;
    let all: usize = if count + 1 >= 64 {
        usize::MAX
    } else {
        (1 << (count + 1)) - 1
    };
    let mut n = nfa();
    let end = accept(&mut n);
    let strict_not = pat_strict_not(parsed);
    let lanes = if word_mask == 0 {
        let s = pat_lower(
            &mut n,
            &parsed.parts,
            parsed.root,
            &masks,
            1 << count,
            all,
            strict_not,
            end,
        );
        LanePair { nw: s, w: s }
    } else if wrap_word {
        // An ASCII word set takes `ahead_inv`: a raw byte above 127 is a non-word byte, while the
        // Unicode set keeps plain `Ahead` and lets `ill_prev_word` refuse the ill-formed start.
        let end_nw: usize = if word_uni {
            ahead(&mut n, all ^ word_mask, end)
        } else {
            ahead_inv(&mut n, all ^ word_mask, end)
        };
        let inner = pat_lower_wb(
            &mut n,
            &parsed.parts,
            parsed.root,
            &masks,
            word_mask,
            word_uni,
            1 << count,
            all,
            strict_not,
            LanePair {
                nw: end_nw,
                w: end_nw,
            },
        );
        LanePair {
            nw: inner.nw,
            w: ahead(&mut n, 0, end),
        }
    } else {
        pat_lower_wb(
            &mut n,
            &parsed.parts,
            parsed.root,
            &masks,
            word_mask,
            word_uni,
            1 << count,
            all,
            strict_not,
            LanePair { nw: end, w: end },
        )
    };
    let why = node_over(&n);
    if !why.is_empty() {
        if matches!(budget, BudgetMode::Runtime) {
            prog.teddy = teddy_opt;
            prog.teddy_full = teddy_full;
            return Ok(Matcher {
                stride: count,
                next: Vec::new(),
                accepts: Vec::new(),
                inv: Vec::new(),
                alphabet: pat_alphabet_mode(&pieces, parsed.raw_ill),
                anchored: parsed.anchored,
                fwd: match_no_dfa(),
                un: match_no_dfa(),
                fast: false,
                skip: SkipKind::None,
                lead: LeadSkip::None,
                inner: InnerSkip::None,
                teddy: None,
                teddy_full: false,
                prefilter,
                wide: None,
                word_mask,
                word_start: 1,
                prog,
                use_pike: true,
                wrap_word,
                ill_prev_word,
                word_uni,
                has_uni_nwb: false,
                single_lead: SingleLead::None,
                longest: false,
            });
        }
        return Err(Refused {
            from: 0,
            to: tlen,
            why,
        });
    }
    let mut full = false;
    let mut settled = false;
    let mut blow = false;
    let m = match_dfa(
        &n,
        lanes.nw,
        lanes.w,
        count + 1,
        &mut full,
        &mut settled,
        &mut blow,
    );
    if !settled {
        return Err(Refused {
            from: 0,
            to: tlen,
            why: "the pattern's assertions do not settle".to_string(),
        });
    }
    if (blow || full) && teddy_full && teddy_opt.is_some() {
        let alphabet = pat_alphabet_mode(&pieces, parsed.raw_ill);
        return Ok(Matcher {
            stride: count,
            next: Vec::new(),
            accepts: Vec::new(),
            inv: Vec::new(),
            alphabet,
            anchored: false,
            fwd: match_no_dfa(),
            un: match_no_dfa(),
            fast: false,
            skip: SkipKind::None,
            lead: LeadSkip::None,
            inner: InnerSkip::None,
            teddy: teddy_opt,
            teddy_full: true,
            prefilter,
            wide: None,
            word_mask,
            word_start: 1,
            prog,
            use_pike: false,
            wrap_word,
            ill_prev_word,
            word_uni,
            has_uni_nwb: false,
            single_lead: SingleLead::None,
            longest: false,
        });
    }
    if (blow || full) && matches!(budget, BudgetMode::Runtime) {
        prog.teddy = teddy_opt;
        prog.teddy_full = teddy_full;
        return Ok(Matcher {
            stride: count,
            next: Vec::new(),
            accepts: Vec::new(),
            inv: Vec::new(),
            alphabet: pat_alphabet_mode(&pieces, parsed.raw_ill),
            anchored: parsed.anchored,
            fwd: match_no_dfa(),
            un: match_no_dfa(),
            fast: false,
            skip: SkipKind::None,
            lead: LeadSkip::None,
            inner: InnerSkip::None,
            teddy: None,
            teddy_full: false,
            prefilter,
            wide: None,
            word_mask,
            word_start: 1,
            prog,
            use_pike: true,
            wrap_word,
            ill_prev_word,
            word_uni,
            has_uni_nwb: false,
            single_lead: SingleLead::None,
            longest: false,
        });
    }
    if blow {
        let mut why = "the pattern asks for more compile work than the ConstBounded budget allows"
            .to_string();
        why.push_str("; pass CompileOptions { budget: .Runtime } for PikeVM fallback");
        return Err(Refused {
            from: 0,
            to: tlen,
            why,
        });
    }
    if full {
        let mut why = "the pattern needs more than ".to_string();
        regex_decimal(&mut why, MATCH_STATES);
        why.push_str(" DFA states");
        return Err(Refused {
            from: 0,
            to: tlen,
            why,
        });
    }
    let alphabet = pat_alphabet_mode(&pieces, parsed.raw_ill);
    let word_start: usize = if lanes.w != lanes.nw { 2 } else { 1 };
    // A flat scan answers every byte at or above 128 from the one wide cell, so `fast` is true
    // only for a single wide class; Unicode page-map patterns still build flat `fwd`/`un` tables.
    let classes = count + 1;
    let mut has_flat = true;
    let fwd_states = m.accepts.len();
    let mut fwd = match_flat(&m, classes, &mut has_flat);
    let mut un_states: usize = 0;
    let mut un = if has_flat && !parsed.anchored {
        match_unanchored(
            &mut n,
            lanes.nw,
            lanes.w,
            word_mask,
            all,
            classes,
            &mut has_flat,
            &mut un_states,
        )
    } else {
        match_no_dfa()
    };
    let fast = has_flat && alphabet.pages.is_empty() && alphabet.cells.len() == 1;
    let can_skip = has_flat
        && !parsed.anchored
        && un.accepts.len() > 1
        && un.accepts[1] == 0
        && (word_mask == 0 || un.accepts.len() <= 2 || un.accepts[2] == 0);
    let skip = if can_skip {
        match_skip(&un, &alphabet, &pieces, word_mask != 0)
    } else {
        SkipKind::None
    };
    let lead = if can_skip { prog.lead } else { LeadSkip::None };
    let inner = if can_skip {
        prog.inner
    } else {
        InnerSkip::None
    };
    let lead_full = match prog.lead {
        LeadSkip::Exact { full, .. } => full,
        LeadSkip::Fold { full, .. } => full,
        _ => false,
    };
    if !teddy_full && !lead_full {
        if !fwd.trans.is_empty() && (2..=DIRECT_MAX_STATES).contains(&fwd_states) {
            fwd.direct = match_build_direct(&fwd, fwd_states, count, &alphabet);
        }
        let un_hot = has_flat
            && !parsed.anchored
            && teddy_opt.is_none()
            && (!matches!(inner, InnerSkip::None)
                || (matches!(lead, LeadSkip::None)
                    && (matches!(skip, SkipKind::None) || matches!(skip, SkipKind::Range { .. }))));
        if un_hot && (2..=DIRECT_MAX_STATES).contains(&un_states) {
            un.direct = match_build_direct(&un, un_states, count, &alphabet);
        }
    }
    let has_uni_nwb = word_uni && pat_has_not_boundary(&parsed.parts);
    let single_lead = if !parsed.anchored
        && !teddy_full
        && teddy_opt.is_none()
        && prog.run.is_none()
        && matches!(lead, LeadSkip::None)
        && prog.min_bytes >= 1
        && fwd.direct.len() >= 512
    {
        match_single_lead(
            &alphabet,
            &fwd,
            &m.accepts,
            &m.inv,
            &m.next,
            m.stride,
            word_start,
            has_uni_nwb,
        )
    } else {
        SingleLead::None
    };
    Ok(Matcher {
        stride: m.stride,
        next: m.next,
        accepts: m.accepts,
        inv: m.inv,
        alphabet,
        anchored: parsed.anchored,
        fwd,
        un,
        fast,
        skip,
        lead,
        inner,
        teddy: teddy_opt,
        teddy_full,
        prefilter,
        wide: None,
        word_mask,
        word_start,
        prog,
        use_pike: false,
        wrap_word,
        ill_prev_word,
        word_uni,
        has_uni_nwb,
        single_lead,
        longest: false,
    })
}

/// Raw bytes and large alphabets use byte instructions. Only a wide Aho-Corasick
/// alternation with word wrapping still needs a scalar table, for its edge checks.
pub(crate) fn byte_matcher(
    parsed: &Parsed,
    extra_wb: usize,
    prefilter: Prefilter,
    inner: InnerSkip,
    tex: TeddyExtract,
    cap: usize,
    wide: Option<AhoCorasick>,
) -> Result<Matcher, Refused> {
    let mut atoms: Vec<Set> = Vec::new();
    let wrap_word = extra_wb != WB_NONE;
    let word_edges = wrap_word && wide.is_some();
    // hand: clone until a partition can read a borrowed set
    if word_edges {
        atoms.push(Set {
            ranges: parsed.sets[extra_wb].ranges.clone(),
        });
    }
    let words = pat_sig_words(atoms.len());
    let mut sig = vec![0; words];
    let pieces = pat_compact(&pat_partition(&atoms, &mut sig, words), &mut sig, words);
    let count = sig.len() / words;
    let masks = pat_masks(&sig, words, atoms.len());
    let word_mask: usize = if word_edges { masks[0] } else { 0 };
    let word_uni = wrap_word && wb_unicode(&parsed.sets[extra_wb]);
    let prog = pike_compile_raw_prog(parsed, wrap_word, word_uni, inner, tex.teddy, tex.full, cap)?;
    let direct = prog.run.is_some();
    Ok(Matcher {
        stride: count,
        next: Vec::new(),
        accepts: Vec::new(),
        inv: Vec::new(),
        alphabet: pat_alphabet_mode(&pieces, parsed.raw_ill),
        anchored: parsed.anchored,
        fwd: match_no_dfa(),
        un: match_no_dfa(),
        fast: direct,
        skip: SkipKind::None,
        lead: LeadSkip::None,
        inner: InnerSkip::None,
        teddy: None,
        teddy_full: false,
        prefilter,
        wide,
        word_mask,
        word_start: 1,
        prog,
        use_pike: !direct,
        wrap_word,
        ill_prev_word: word_uni,
        word_uni,
        has_uni_nwb: false,
        single_lead: SingleLead::None,
        longest: false,
    })
}

/// The pattern's own table flattened for a scan; `fast` stays false when it would be too big.
pub(crate) fn match_flat(m: &Matcher, classes: usize, fast: &mut bool) -> Dfa {
    let eof = classes - 1;
    let all: usize = if eof + 1 >= 64 {
        usize::MAX
    } else {
        (1 << (eof + 1)) - 1
    };
    let states = m.accepts.len();
    let mut shift: u8 = 0;
    let mut row: usize = 1;
    while row < eof {
        row *= 2;
        shift += 1;
    }
    if states == 0 || states > MATCH_STATES || states * row > FLAT_ENTRIES {
        *fast = false;
        return match_no_dfa();
    }
    let mut cap: usize = 1;
    while cap < states * row {
        cap *= 2;
    }
    let mut trans = vec![0; cap];
    for s in 0..states {
        for k in 0..eof {
            let to = m.next[s * m.stride + k] as usize;
            if to != 0 {
                let acc = m.accepts[to];
                let mut e = (to << shift as usize) as u32;
                if acc != 0 {
                    e |= MATCH_BIT;
                    if (acc & all) == all && inv_allows(&m.inv, to) {
                        e |= PURE_MATCH_BIT;
                    }
                }
                trans[s * row + k] = e;
            }
        }
    }
    let mut acap: usize = 2;
    while acap < states {
        acap *= 2;
    }
    let mut accepts = vec![0; acap];
    accepts[..states].copy_from_slice(&m.accepts[..states]);
    *fast = true;
    Dfa {
        trans,
        accepts,
        inv: m.inv.clone(),
        shift,
        direct: Vec::new(),
    }
}

/// Expand a compact flat `Dfa` (`states <= DIRECT_MAX_STATES`) into a power-of-two 256-entry
/// `u16` table indexed by `(state << 8) + byte`, removing the `alphabet.ascii` load and
/// `b < 128` branch on the hot ASCII scan path. Non-ASCII entries (`128..256`) hold `DWIDE_ENTRY`.
pub(crate) fn match_build_direct(
    dfa: &Dfa,
    states: usize,
    eof: usize,
    alphabet: &Alphabet,
) -> Vec<u16> {
    let trans = &dfa.trans[..];
    if !(2..=DIRECT_MAX_STATES).contains(&states) || eof == 0 || eof > 64 || trans.is_empty() {
        return Vec::new();
    }
    let tmask = trans.len().wrapping_sub(1);
    if (trans.len() & tmask) != 0 {
        return Vec::new();
    }
    let shift = dfa.shift as u32 & 31;
    let row = 1usize.wrapping_shl((shift as usize) as u32);
    let mut cap: usize = 512;
    while cap < states.wrapping_mul(256) {
        cap = cap.wrapping_mul(2);
    }
    let mut direct = vec![DWIDE_ENTRY; cap];
    let mut rmap: [u16; 64] = [0; 64];
    let mut s: usize = 1;
    while s < states {
        let srow = s.wrapping_mul(row);
        let mut k: usize = 0;
        while k < eof {
            let e = trans[srow.wrapping_add(k) & tmask];
            rmap[k] = if e == 0 {
                DDEAD_ENTRY
            } else {
                let to = (e & STATE_MASK).wrapping_shr(shift as u32);
                ((to << 8) | ((e >> 16) & 0xc000)) as u16
            };
            k = k.wrapping_add(1);
        }
        let base = s.wrapping_mul(256);
        let mut b: usize = 0;
        while b < 128 {
            direct[base.wrapping_add(b)] = rmap[alphabet.ascii[b] as usize & 63];
            b = b.wrapping_add(1);
        }
        s = s.wrapping_add(1);
    }
    direct
}

/// The table that may begin a match at any symbol: one node stays ready for it while another
/// tries it here, so no scan needs to restart from every position. Empty when it does not fit.
///
/// Invariant (relied on by `str_un_window`): `match_dfa` interns raw, unclosed NFA target sets
/// (no epsilon-closure interning and no DFA minimization), and `root0`/`root1` are allocated
/// strictly after every pattern node. Thus state `1` (`[root0]`) and state `2` (`[root1]` when
/// `word_mask != 0`) are entered *iff* no pattern `Node.Take` fired on the consumed scalar, so
/// optional and Kleene-star prefixes (`P*Q`, `P?Q`) are never absorbed into the idle state.
pub(crate) fn match_unanchored(
    n: &mut Nfa,
    start0: usize,
    start1: usize,
    word_mask: usize,
    all: usize,
    classes: usize,
    fast: &mut bool,
    out_states: &mut usize,
) -> Dfa {
    *out_states = 0;
    if !*fast {
        return match_no_dfa();
    }
    let need: usize = if word_mask == 0 { 2 } else { 5 };
    if n.nodes.len() + need > MAX_NODES {
        *fast = false;
        return match_no_dfa();
    }
    let root0: usize;
    let root1: usize;
    if word_mask == 0 {
        let loop_id = add(n, Node::Take { mask: all, to: 0 });
        root0 = add(
            n,
            Node::Fork {
                first: start0,
                second: loop_id,
            },
        );
        root1 = root0;
        if !n.over {
            n.nodes[loop_id] = Node::Take {
                mask: all,
                to: root0,
            };
        }
    } else {
        let loop_w = add(
            n,
            Node::Take {
                mask: word_mask,
                to: 0,
            },
        );
        let loop_nw = add(
            n,
            Node::Take {
                mask: all ^ word_mask,
                to: 0,
            },
        );
        let loop_both = add(
            n,
            Node::Fork {
                first: loop_w,
                second: loop_nw,
            },
        );
        root0 = add(
            n,
            Node::Fork {
                first: start0,
                second: loop_both,
            },
        );
        root1 = add(
            n,
            Node::Fork {
                first: start1,
                second: loop_both,
            },
        );
        if !n.over {
            n.nodes[loop_w] = Node::Take {
                mask: word_mask,
                to: root1,
            };
            n.nodes[loop_nw] = Node::Take {
                mask: all ^ word_mask,
                to: root0,
            };
        }
    }
    let mut full = false;
    let mut settled = false;
    let mut blown = false;
    let m = match_dfa(
        n,
        root0,
        root1,
        classes,
        &mut full,
        &mut settled,
        &mut blown,
    );
    if full || !settled || blown {
        *fast = false;
        return match_no_dfa();
    }
    let mut ok = false;
    let dfa = match_flat(&m, classes, &mut ok);
    if ok {
        *out_states = m.accepts.len();
        dfa
    } else {
        *fast = false;
        match_no_dfa()
    }
}

impl Matcher {
    /// Whether `is_match`/`find` can search a whole buffer with flat transitions or a counted edge.
    #[inline]
    pub fn has_flat_dfa(&self) -> bool {
        self.prog.run.is_some()
            || (!self.fwd.trans.is_empty() && (self.anchored || !self.un.trans.is_empty()))
    }
}

impl Matcher {
    /// Whether `m` compiled a portable SIMD `Teddy` multi-literal prefilter (`2..=64` literals).
    pub fn has_teddy(&self) -> bool {
        self.teddy.is_some() || self.prog.teddy.is_some()
    }
}

impl Matcher {
    /// Whether `m` is a pure multi-literal alternation served directly by `Teddy`.
    pub fn teddy_is_full(&self) -> bool {
        self.teddy_full || self.prog.teddy_full
    }
}

/// ASCII bytes that leave idle start state(s) (`1`, and `2` when `has_wb`) when no non-ASCII
/// scalar (`>= 128`) can leave them and idle states never accept.
pub(crate) fn match_skip(t: &Dfa, alphabet: &Alphabet, pieces: &[Piece], has_wb: bool) -> SkipKind {
    if t.accepts[1] != 0 {
        return SkipKind::None;
    }
    let two = has_wb && t.accepts.len() > 2;
    if two && t.accepts[2] != 0 {
        return SkipKind::None;
    }
    let r1 = 1 << t.shift as u32;
    let r2: u32 = if two { 2 << t.shift as u32 } else { r1 };
    for i in 0..pieces.len() {
        let pc = pieces[i];
        if pc.hi > 128 {
            let e1 = t.trans[r1 as usize + pc.class];
            if e1 != r1 && (!two || e1 != r2) {
                return SkipKind::None;
            }
            if two {
                let e2 = t.trans[r2 as usize + pc.class];
                if e2 != r1 && e2 != r2 {
                    return SkipKind::None;
                }
            }
        }
    }
    let mut lo_mask: usize = 0;
    let mut hi_mask: usize = 0;
    for b in 0..128 {
        let cls = alphabet.ascii[b] as usize;
        let e1 = t.trans[r1 as usize + cls];
        let mut leaves = e1 != r1 && (!two || e1 != r2);
        if !leaves && two {
            let e2 = t.trans[r2 as usize + cls];
            leaves = e2 != r1 && e2 != r2;
        }
        if leaves {
            if b < 64 {
                lo_mask |= 1 << b;
            } else {
                hi_mask |= 1 << (b - 64);
            }
        }
    }
    skip_from_ascii_mask(lo_mask, hi_mask)
}

/// The subset construction over `classes` classes, the last of them end of input. A state is the
/// sorted set of NFA nodes waiting for the next scalar. Stops, setting `full`, once past
/// `MATCH_STATES` states; `settled` reports whether the assertion closure converged.
///
/// One state's epsilon graph is read once, not once per class: `match_closure` collects the
/// `Take` nodes once and `match_gates` answers which classes reach each of them, so
/// `^(alpha.*|.*beta.*|...)` walks its shared `Fork` DAG once per state.
pub(crate) fn match_dfa(
    n: &Nfa,
    root: usize,
    root1: usize,
    classes: usize,
    full: &mut bool,
    settled: &mut bool,
    blow: &mut bool,
) -> Matcher {
    let eof = classes - 1;
    let allk: usize = if classes >= 64 {
        usize::MAX
    } else {
        (1 << classes) - 1
    };
    let mut states: Vec<Vec<usize>> = Vec::with_capacity(16);
    states.push(Vec::new());
    states.push(vec![root]);
    if root1 != root {
        states.push(vec![root1]);
    }
    let nlen = n.nodes.len();
    let mut seen = vec![0; nlen];
    let mut queued = vec![0; nlen];
    let mut next: Vec<u16> = Vec::with_capacity(eof * 16);
    // Start at 64 slots so small patterns stay compact; `intern_cloned` doubles `index`
    // before each insertion once `states.len() * 2 >= index.len()`.
    let mut index = vec![0; 64];
    index_seed(&states, &mut index);
    let mut spent: usize = 0;
    let mut stack: Vec<usize> = Vec::new();
    let mut work: Vec<usize> = Vec::new();
    let mut take_pc: Vec<usize> = Vec::new();
    let mut take_mask: Vec<usize> = Vec::new();
    let mut take_to: Vec<usize> = Vec::new();
    let mut out: Vec<usize> = Vec::new();
    let mut gate: Vec<usize> = Vec::new();
    let mut queue: Vec<usize> = Vec::new();
    for _k in 0..eof {
        next.push(0);
    }
    let mut gen_: u32 = 0;
    let mut sgen: u32 = 0;
    let mut s: usize = 1;
    *blow = false;
    while s < states.len() && states.len() <= MATCH_STATES && !*blow {
        let mut has_ahead = false;
        let mut any_mask: usize = 0;
        {
            let start = &states[s];
            sgen += 1;
            work.clear();
            take_pc.clear();
            take_mask.clear();
            take_to.clear();
            spent += match_closure(
                n,
                start,
                &mut stack,
                &mut work,
                &mut take_pc,
                &mut take_mask,
                &mut take_to,
                &mut seen,
                sgen,
                allk,
                &mut any_mask,
                &mut has_ahead,
            );
            if has_ahead {
                if gate.is_empty() {
                    gate = vec![0; nlen];
                }
                queue.clear();
                spent += match_gates(n, start, &work, &mut gate, &mut queue, allk);
            }
        }
        if spent > COMPILE_WORK_BUDGET {
            *blow = true;
            break;
        }
        let take_n = take_mask.len();
        if has_ahead {
            any_mask = 0;
            for i in 0..take_n {
                let eff = take_mask[i] & gate[take_pc[i]];
                take_mask[i] = eff;
                any_mask |= eff;
            }
        }
        if take_n == 0 {
            for _k in 0..eof {
                next.push(0);
            }
        } else if take_n == 1 {
            let mut single_id: u16 = 0;
            let mut have_single = false;
            for k in 0..eof {
                spent += 1;
                if spent > COMPILE_WORK_BUDGET {
                    *blow = true;
                    break;
                }
                if (any_mask & (1 << k)) == 0 {
                    next.push(0);
                } else {
                    if !have_single {
                        out.clear();
                        out.push(take_to[0]);
                        single_id = intern_cloned(&mut states, &mut index, &out) as u16;
                        have_single = true;
                    }
                    next.push(single_id);
                }
            }
        } else {
            let tm = &take_mask[..take_n];
            let tt = &take_to[..take_n];
            for k in 0..eof {
                spent += take_n;
                if spent > COMPILE_WORK_BUDGET {
                    *blow = true;
                    break;
                }
                let bit = 1 << k;
                if (any_mask & bit) == 0 {
                    next.push(0);
                    continue;
                }
                out.clear();
                gen_ += 1;
                for i in 0..take_n {
                    if (tm[i] & bit) != 0 {
                        let to = tt[i];
                        if queued[to] != gen_ {
                            queued[to] = gen_;
                            out.push(to);
                        }
                    }
                }
                if out.len() > 1 {
                    match_sort_in_place(&mut out);
                }
                next.push(intern_cloned(&mut states, &mut index, &out) as u16);
            }
        }
        s += 1;
    }
    *full = s < states.len();
    let mut reach_inv: Vec<u8> = Vec::new();
    let reach = node_accepts(n, &mut reach_inv, settled);
    let mut accepts: Vec<usize> = Vec::with_capacity(states.len());
    let nwords = (states.len() + 63) >> 6;
    let mut inv = vec![0; nwords];
    for st in 0..states.len() {
        let mut bits: usize = 0;
        let mut ok_inv = false;
        let set = &states[st];
        for i in 0..set.len() {
            let nid = set[i];
            bits |= reach[nid];
            if reach_inv[nid] != 0 {
                ok_inv = true;
            }
        }
        accepts.push(bits);
        if ok_inv {
            let w = st >> 6;
            inv[w] |= 1 << (st & 63);
        }
    }
    Matcher {
        stride: eof,
        next,
        accepts,
        inv,
        alphabet: Alphabet {
            ascii: [0; 128],
            pages: Vec::new(),
            cells: Vec::new(),
            raw_ill: false,
        },
        anchored: false,
        fwd: match_no_dfa(),
        un: match_no_dfa(),
        fast: false,
        skip: SkipKind::None,
        lead: LeadSkip::None,
        inner: InnerSkip::None,
        teddy: None,
        teddy_full: false,
        prefilter: Prefilter::None,
        wide: None,
        word_mask: 0,
        word_start: 1,
        prog: empty_pike_prog(),
        use_pike: false,
        wrap_word: false,
        ill_prev_word: false,
        word_uni: false,
        has_uni_nwb: false,
        single_lead: SingleLead::None,
        longest: false,
    }
}

/// How many sweeps the assertion closure gets: a path of `Ahead`/`Fork` edges settles in one pass
/// per nesting of a repeat, and repeats only nest through groups, which `PAT_DEPTH` bounds.
pub(crate) const PAT_SETTLE: usize = 4 * PAT_DEPTH;

/// For each NFA node, the classes under which a match ends here without consuming another symbol:
/// `Match` allows any, a `Fork` either side, a `Take` none, and an `Ahead` exactly the classes its
/// mask names. So `$` names end of input alone and `(?!X)` the scalars outside `X`, and a search
/// still decides at the real next symbol. A cycle can only narrow a path, so sweeping to the least
/// fixpoint gives the exact mask; `settled` says whether it converged within `PAT_SETTLE` sweeps.
pub(crate) fn node_accepts(n: &Nfa, inv_out: &mut Vec<u8>, settled: &mut bool) -> Vec<usize> {
    let nodes = n.nodes.len();
    let mut mask = numbers(nodes, 0);
    *inv_out = vec![0; nodes];
    *settled = false;
    for _round in 0..PAT_SETTLE {
        let mut changed = false;
        for pc in 0..nodes {
            let mut v: usize = 0;
            let mut iv: u8 = 0;
            match n.nodes[pc] {
                Node::Match => {
                    v = usize::MAX;
                    iv = 1;
                }
                Node::Fork { first, second } => {
                    v = mask[first] | mask[second];
                    iv = inv_out[first] | inv_out[second];
                }
                Node::Ahead {
                    mask: bits,
                    to,
                    inv,
                } => {
                    v = bits & mask[to];
                    iv = if inv { inv_out[to] } else { 0 };
                }
                Node::Take { .. } => {}
            }
            if v != mask[pc] {
                mask[pc] = v;
                changed = true;
            }
            if iv != inv_out[pc] {
                inv_out[pc] = iv;
                changed = true;
            }
        }
        if !changed {
            *settled = true;
            break;
        }
    }
    mask
}

/// The epsilon closure of `threads` over `Fork` and `Ahead` edges: every node reachable before a
/// `Take`, once each, plus every `Take` in DFS order. `seen` is generation-tagged by the caller.
/// The return is the nodes popped, so one state's shared structure is walked once instead of once
/// per class.
pub(crate) fn match_closure(
    n: &Nfa,
    threads: &[usize],
    stack: &mut Vec<usize>,
    work: &mut Vec<usize>,
    take_pc: &mut Vec<usize>,
    take_mask: &mut Vec<usize>,
    take_to: &mut Vec<usize>,
    seen: &mut [u32],
    gen_: u32,
    allk: usize,
    any_mask: &mut usize,
    has_ahead: &mut bool,
) -> usize {
    stack.clear();
    for i in 0..threads.len() {
        stack.push(threads[i]);
    }
    let mut visits: usize = 0;
    while let Some(pc) = stack.pop() {
        if seen[pc] != gen_ {
            seen[pc] = gen_;
            visits += 1;
            work.push(pc);
            match n.nodes[pc] {
                Node::Match => {}
                Node::Fork { first, second } => {
                    stack.push(second);
                    stack.push(first);
                }
                Node::Ahead { to, .. } => {
                    *has_ahead = true;
                    stack.push(to);
                }
                Node::Take { mask, to } => {
                    let eff = mask & allk;
                    take_pc.push(pc);
                    take_mask.push(eff);
                    take_to.push(to);
                    *any_mask |= eff;
                }
            }
        }
    }
    visits
}

/// Which classes can reach each node of one state's closure: `gate[pc]` holds bit `k` when some
/// path from a thread to `pc` passes only `Ahead` nodes that admit `k`. A thread is reachable at
/// every class, a `Fork` passes its gate to both sides, and an `Ahead` masks it with its own. The
/// return is the relaxations charged to the compile budget.
#[cold]
pub(crate) fn match_gates(
    n: &Nfa,
    threads: &[usize],
    work: &[usize],
    gate: &mut [usize],
    queue: &mut Vec<usize>,
    all: usize,
) -> usize {
    let mut spent: usize = 0;
    for i in 0..work.len() {
        gate[work[i]] = 0;
    }
    for i in 0..threads.len() {
        let pc = threads[i];
        gate[pc] = all;
        queue.push(pc);
    }
    while let Some(pc) = queue.pop() {
        let g = gate[pc];
        match n.nodes[pc] {
            Node::Fork { first, second } => {
                if (gate[first] | g) != gate[first] {
                    gate[first] |= g;
                    queue.push(first);
                    spent += 1;
                }
                if (gate[second] | g) != gate[second] {
                    gate[second] |= g;
                    queue.push(second);
                    spent += 1;
                }
            }
            Node::Ahead { mask, to, .. } => {
                let t = g & mask;
                if (gate[to] | t) != gate[to] {
                    gate[to] |= t;
                    queue.push(to);
                    spent += 1;
                }
            }
            Node::Match | Node::Take { .. } => {}
        }
    }
    spent
}

/// Sort `out` in ascending order in place, so two orders of one set intern as one state.
pub(crate) fn match_sort_in_place(out: &mut [usize]) {
    let n = out.len();
    if n < 2 {
        return;
    }
    if n > 16 {
        let mut tmp = Vec::with_capacity(n);
        for i in 0..n {
            tmp.push(out[i]);
        }
        tmp.sort_unstable();
        out[..n].copy_from_slice(&tmp[..n]);
        return;
    }
    for i in 1..n {
        let x = out[i];
        let mut j = i;
        while j > 0 && out[j - 1] > x {
            out[j] = out[j - 1];
            j -= 1;
        }
        out[j] = x;
    }
}

/// Pinned rows for ASCII alone: `A-Z` is `Lu`, `a-z` is `Ll`, `0-9` is `Nd`, tab to carriage
/// return and space are `White_Space`, and `A-Z` fold to `a-z`. So `\s`, `\d`, `\p{L}` and `(?i:)`
/// work over ASCII and match no other scalar; pin the UCD files for the rest.
pub fn ascii() -> Unicode {
    let mut folding = String::new();
    for c in 65..91 {
        folding.push_str("00");
        folding.push_str(&match_hex(c));
        folding.push_str("; C; 00");
        folding.push_str(&match_hex(c + 32));
        folding.push_str(";\n");
    }
    Unicode {
        general: match_bytes("0030..0039 ; Nd\n0041..005A ; Lu\n0061..007A ; Ll\n"),
        properties: match_bytes("0009..000D ; White_Space\n0020 ; White_Space\n"),
        folding: match_bytes(&folding),
    }
}

/// The two uppercase hex digits of a byte.
pub(crate) fn match_hex(b: usize) -> String {
    let mut out = String::new();
    out.push_str(&from_scalar(hex_digit_upper(b >> 4) as u32));
    out.push_str(&from_scalar(hex_digit_upper(b) as u32));
    out
}

/// The bytes of `s`.
pub(crate) fn match_bytes(s: &str) -> Vec<u8> {
    let mut b = vec![0; s.len()];
    b[0..s.len()].copy_from_slice(&s.as_bytes()[0..s.len()]);
    b
}
