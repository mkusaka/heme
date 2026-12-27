//! The scalar sets a pattern's atoms name: half-open `Chars` ranges, the algebra that unions,
//! complements and normalizes them, case-folding closure, and the pinned Unicode tables behind
//! `\p{..}`, `\s`, `\d` and `\w`. The reader that builds the tree is `engine/parse_tree.blood`,
//! and the parse entry is `regex_parse.blood`.
use crate::*;
use std::cmp::Ordering;
use std::collections::HashSet;

/// Every scalar, and the code point after the last: the class map covers U+0000..U+10FFFF,
/// surrogates included because a reader never produces one.
pub(crate) const PAT_SCALARS: usize = 1114112;

/// Virtual code points `PAT_RAW_BASE..PAT_RAW_END` representing raw bytes `0x80..=0xFF`
/// under `(?-u)` in runtime byte mode (disjoint from Unicode scalars `0..PAT_SCALARS`).
pub(crate) const PAT_RAW_BASE: usize = 1114112;

pub(crate) const PAT_RAW_END: usize = 1114240;

/// The scalars in one page of the reader's two-stage map (`scalar >> 8`).
pub(crate) const PAT_PAGE: usize = 256;

/// How many pages cover every scalar.
pub(crate) const PAT_PAGES: usize = PAT_SCALARS / PAT_PAGE;

/// The most symbols a pattern may name, end of input included: a mask is one word.
pub(crate) const PAT_CLASSES: usize = 64;

/// Maximum pattern length in bytes under const-bounded and runtime budgets.
pub(crate) const PAT_BYTES: usize = 4096;

pub(crate) const PAT_RUNTIME_BYTES: usize = 1_048_576;

/// The most distinct scalar sets a pattern may name (after deduplication).
pub(crate) const PAT_ATOMS: usize = 512;

/// The most distinct scalar sets a runtime-budget pattern may name (after deduplication).
pub(crate) const PAT_RUNTIME_ATOMS: usize = 16384;

/// How deep groups may nest: one frame per group, bounded so a hostile pattern can't grow one.
pub(crate) const PAT_DEPTH: usize = 32;

/// The widest `{m,n}` span a pattern may unroll (a bound or a `max - min`). The copies are
/// emitted one at a time, so `pat_node_cost <= MAX_NODES` is what actually keeps the unrolled
/// program small; this only says which bounds are expressible, and `{1,4096}` must be.
pub(crate) const PAT_UNROLL: usize = 4096;

/// Maximum explicit capture groups per pattern (1-based indices `1..=PAT_CAPTURES`).
pub(crate) const PAT_CAPTURES: usize = 64;

/// Maximum explicit capture groups per runtime-budget pattern (1-based indices `1..=PAT_RUNTIME_CAPTURES`).
pub(crate) const PAT_RUNTIME_CAPTURES: usize = 16384;

/// The pinned Unicode files a pattern's atoms resolve against: `DerivedGeneralCategory.txt` for
/// `\p{..}`, `PropList.txt` for `\s`, and `CaseFolding.txt` for `(?i:)`. The caller pins the
/// version, so the same text against the same files is the same scanner everywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unicode {
    pub general: Vec<u8>,
    pub properties: Vec<u8>,
    pub folding: Vec<u8>,
}

/// A pattern the subset cannot compile: the bytes of its text, and why. `pattern` fails with
/// this, so the `const` that reads it with `?` reports it under the text those bytes spell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub from: usize,
    pub to: usize,
    pub why: String,
}

/// A scalar range, `lo` up to but not including `hi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chars {
    pub lo: usize,
    pub hi: usize,
}

/// The scalars one atom matches, as sorted disjoint ranges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Set {
    pub(crate) ranges: Vec<Chars>,
}

/// One node of the parse tree; `kids` are indices into the same `parts`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// An empty alternative, which matches nothing.
    Nothing,
    /// One atom: a class of scalars.
    Sym {
        set: usize,
    },
    /// `$` / `\z`: the input ends here.
    AtEnd,
    /// `^` / `\A`: the match starts at byte 0.
    AtStart,
    /// `(?m)^` and `(?m)$` accept a line edge. `R` treats CRLF as one break.
    LineStart {
        crlf: bool,
    },
    LineEnd {
        crlf: bool,
    },
    /// `a b c`, in order.
    Series {
        kids: Vec<usize>,
    },
    /// `a|b|c`, the first that matches first.
    Choice {
        kids: Vec<usize>,
    },
    /// `a?`, `a*`, `a+`, `a{m,n}`, and their possessive / lazy spellings.
    Repeat {
        body: usize,
        min: usize,
        max: usize,
        possessive: bool,
        lazy: bool,
    },
    /// `(...)`, `(?P<name>...)`, `(?<name>...)`: 1-based open-paren index (`name == ""` if unnamed).
    Capture {
        idx: usize,
        name: String,
        body: usize,
    },
    /// `(?!a)`: the next position is outside `set`, which end of input also satisfies.
    /// `unicode` records `Flags.unicode` when `a` was parsed; when true and the pattern permits
    /// strict checks, a non-empty assertion rejects an ill-formed UTF-8 byte at that position.
    Not {
        set: usize,
        unicode: bool,
    },
    /// `\b`, `\B`, `\<`, `\>`, or `\b{start}` / `\b{end}` / `\b{start-half}` /
    /// `\b{end-half}` against word `set`.
    WordBound {
        set: usize,
        kind: WordBoundKind,
    },
    /// Only PCRE mode admits these. The regular parser rejects them before NFA lowering.
    StartSearch,
    /// `$` in PCRE mode and `\Z`: the text ends here, optionally before one final newline
    /// (`\r\n` as one break when `crlf` is set).
    EndTextOptNl {
        crlf: bool,
    },
    Atomic {
        body: usize,
    },
    Look {
        kind: PcreLookKind,
        body: usize,
    },
    Backref {
        idx: u32,
        icase: bool,
        unicode: bool,
    },
    ResetStart,
    Grapheme,
}

/// Lookaround assertion kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PcreLookKind {
    PosAhead,
    NegAhead,
    PosBehind,
    NegBehind,
}

/// Which word-boundary relation to assert between the preceding and following scalars. `Start`
/// and `End` are the `\<` / `\>` half-boundaries rg spells `\b{start}` / `\b{end}`;
/// `StartHalf` (`\b{start-half}`) asserts only that the preceding scalar is not a word scalar, and
/// `EndHalf` (`\b{end-half}`) only that the following one is not (end of input counts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WordBoundKind {
    Boundary,
    NotBoundary,
    Start,
    End,
    StartHalf,
    EndHalf,
}

/// Inline parser flags scoped to a group or following atoms: `i`, `u`, `s`, `m`, `R`, `x`, `U`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) icase: bool,
    pub(crate) unicode: bool,
    pub(crate) dotall: bool,
    pub(crate) multiline: bool,
    pub(crate) crlf: bool,
    pub(crate) extended: bool,
    pub(crate) swap_greed: bool,
}

/// Open group frame kind on the parser stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameKind {
    Plain,
    Not,
    BranchReset { base_caps: usize, max_caps: usize },
    Capture { idx: usize },
    Atomic,
    Look { kind: PcreLookKind },
}

/// One open group: the alternatives finished inside it, the one being built, and what to restore
/// when its `)` arrives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    /// Maximum repeat nesting across the alternatives and siblings in this group.
    pub(crate) repeat_depth: usize,
    pub(crate) alts: Vec<Vec<usize>>,
    pub(crate) outer: Flags,
    pub(crate) open: usize,
    pub(crate) kind: FrameKind,
    /// `Flags.unicode` when this frame's latest single-symbol item was parsed.
    pub(crate) sym_unicode: bool,
    pub(crate) name: String,
}

/// The parse: the text, the byte it is at, the pinned Unicode rows (or builtin UCD 16.0.0 tables),
/// and what the atoms and parts named so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Parser {
    pub(crate) text: String,
    pub(crate) at: usize,
    pub(crate) flags: Flags,
    pub(crate) builtin: bool,
    pub(crate) general: Option<Vec<Range>>,
    pub(crate) properties: Option<Vec<Range>>,
    pub(crate) folds: Option<Vec<Fold>>,
    pub(crate) gc_table: Option<Vec<usize>>,
    pub(crate) gc_masks: Vec<usize>,
    pub(crate) gc_sets: Vec<Set>,
    pub(crate) space: Option<Set>,
    pub(crate) word: Option<Set>,
    pub(crate) digit: Option<Set>,
    pub(crate) sets: Vec<Set>,
    pub(crate) set_hashes: Vec<usize>,
    /// Open-addressed hash table over `sets` (0 = empty, `id + 1` = index), allocated lazily
    /// once `sets.len()` reaches `PAT_SET_INDEX_MIN` so small patterns pay zero overhead.
    pub(crate) set_index: Vec<usize>,
    pub(crate) parts: Vec<Part>,
    pub(crate) has_upper: bool,
    pub(crate) ascii_fast: bool,
    pub(crate) has_lazy: bool,
    pub(crate) has_choice: bool,
    pub(crate) has_multiline: bool,
    pub(crate) captures: usize,
    pub(crate) capture_names: Vec<String>,
    pub(crate) capture_name_set: HashSet<String>,
    pub(crate) in_neg_class: bool,
    pub(crate) literal_newline_at: Option<usize>,
    pub(crate) literal_cr_at: Option<usize>,
    pub(crate) literal_nul_at: Option<usize>,
    pub(crate) budget: BudgetMode,
    pub(crate) pcre_mode: bool,
    /// POSIX bracket classes name Unicode properties instead of their ASCII subsets: the
    /// Oniguruma reading jq's regex builtins use, where the alpha class matches é. ripgrep keeps
    /// the ASCII reading, so only callers that ask for it set this.
    pub(crate) posix_ucp: bool,
    /// Permit surrogate-escaped raw bytes (`\u{DC80}..=\u{DCFF}`) for ill-formed UTF-8 matching.
    pub(crate) raw_ill: bool,
    pub(crate) in_quote: bool,
    pub(crate) pcre_word: Option<Set>,
}

/// Whether parsing and DFA compilation enforce `const`-refinement ceilings or runtime search caps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetMode {
    ConstBounded,
    Runtime,
}

/// Maximum pattern length in bytes permitted under `budget`.
pub(crate) fn pat_max_bytes(budget: BudgetMode) -> usize {
    if matches!(budget, BudgetMode::Runtime) {
        PAT_RUNTIME_BYTES
    } else {
        PAT_BYTES
    }
}

/// Maximum distinct deduplicated atom sets permitted under `budget`.
pub(crate) fn pat_max_atoms(budget: BudgetMode) -> usize {
    if matches!(budget, BudgetMode::Runtime) {
        PAT_RUNTIME_ATOMS
    } else {
        PAT_ATOMS
    }
}

/// Maximum explicit capture groups permitted under `budget`.
pub(crate) fn pat_max_captures(budget: BudgetMode) -> usize {
    if matches!(budget, BudgetMode::Runtime) {
        PAT_RUNTIME_CAPTURES
    } else {
        PAT_CAPTURES
    }
}

/// What `pat_peek` returns past the last byte: `0xFF` starts no valid UTF-8, so it never is one.
pub(crate) const PAT_END: u8 = 255;

pub(crate) fn pat_frame(open: usize, outer: Flags, kind: FrameKind) -> Frame {
    Frame {
        alts: vec![Vec::new()],
        outer,
        open,
        kind,
        repeat_depth: 0,
        sym_unicode: false,
        name: String::new(),
    }
}

/// A parser over `text`, whose `(?i:)` groups fold through `folding` (or builtin UCD 16.0.0).
pub(crate) fn pat_parser(text: &str, builtin: bool) -> Parser {
    Parser {
        text: text.to_string(),
        at: 0,
        flags: Flags {
            icase: false,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        builtin,
        general: None,
        properties: None,
        folds: None,
        gc_table: None,
        gc_masks: Vec::new(),
        gc_sets: Vec::new(),
        space: None,
        word: None,
        digit: None,
        sets: Vec::new(),
        set_hashes: Vec::new(),
        set_index: Vec::new(),
        parts: Vec::new(),
        has_upper: false,
        ascii_fast: true,
        has_lazy: false,
        has_choice: false,
        has_multiline: false,
        captures: 0,
        capture_names: Vec::new(),
        capture_name_set: HashSet::new(),
        in_neg_class: false,
        literal_newline_at: None,
        literal_cr_at: None,
        literal_nul_at: None,
        budget: BudgetMode::ConstBounded,
        pcre_mode: false,
        posix_ucp: false,
        raw_ill: false,
        in_quote: false,
        pcre_word: None,
    }
}

/// An empty `Unicode` value used when `Parser.builtin` supplies the pinned UCD 16.0.0 tables.
pub(crate) fn empty_unicode() -> Unicode {
    Unicode {
        general: Vec::new(),
        properties: Vec::new(),
        folding: Vec::new(),
    }
}

/// The byte at the cursor, or `PAT_END`.
pub(crate) fn pat_peek(p: &mut Parser) -> u8 {
    if p.at < p.text.len() {
        p.text.as_bytes()[p.at]
    } else {
        PAT_END
    }
}

/// The `Hex[..Hex] ; property` records of a pinned UCD range file.
pub(crate) fn pat_rows(data: &[u8]) -> Result<Vec<Range>, Refused> {
    Ok(match ranges(&data[0..data.len()]) {
        Ok(v) => v,
        Err(Malformed { at }) => {
            return Err(Refused {
                from: 0,
                to: 0,
                why: format!("malformed pinned Unicode range at table byte {at}"),
            });
        }
    })
}

/// The `C` and `S` records of a pinned `CaseFolding.txt`: its simple foldings, as a flat list so a
/// lookup is a `buf` read and never fails.
pub(crate) fn pat_pairs(data: &[u8]) -> Result<Vec<Fold>, Refused> {
    let rows = match folds(&data[0..data.len()]) {
        Ok(v) => v,
        Err(Malformed { at }) => {
            return Err(Refused {
                from: 0,
                to: 0,
                why: format!("malformed pinned Unicode fold at table byte {at}"),
            });
        }
    };
    let mut pairs = Vec::new();
    for row in &rows {
        pairs.push(*row);
    }
    Ok(pairs)
}

/// Whether a pinned-table row property falls inside general-category bitmask `want`.
pub(crate) fn pat_gc_row_matches(property: &str, want: usize) -> bool {
    (gc_mask(property) & want) != 0
}

/// The general-category bitmask `name` names in the current dialect. PCRE2 takes only the 1- and
/// 2-letter codes, matched without regard to case (UAX #44 LM3: `\p{lu}`, `\p{L&}`, `\p{cs}`);
/// the regular dialect also takes long names, a `gc=`/`General_Category=` prefix, and `Is_`.
pub(crate) fn pat_gc_mask(p: &Parser, name: &str) -> usize {
    if p.pcre_mode {
        return gc_mask_fold(name);
    }
    let mask = gc_mask(name);
    if mask != 0 { mask } else { gc_mask_long(name) }
}

/// The set of scalars whose general category is `name`. `DerivedGeneralCategory.txt` groups its
/// rows by category, not by scalar, so each category's rows are read as one sorted set and the
/// categories are united: `\p{L}` is `Lu`, `Ll`, `Lt`, `Lm` and `Lo` in one.
pub(crate) fn pat_general(p: &mut Parser, name: &str, u: &Unicode) -> Result<Set, Refused> {
    if p.builtin {
        let mask = pat_gc_mask(p, name);
        if mask == 0 {
            return Ok(pat_none());
        }
        for i in 0..p.gc_masks.len() {
            if p.gc_masks[i] == mask {
                return Ok(Set {
                    ranges: p.gc_sets[i].ranges.clone(),
                });
            }
        }
        if p.gc_table.is_none() {
            p.gc_table = Some(decode_gc());
        }
        let ranges = match &p.gc_table {
            Some(tbl) => general_ranges_from(&tbl[..], mask),
            None => Vec::new(),
        };
        p.gc_masks.push(mask);
        p.gc_sets.push(Set {
            ranges: ranges.clone(),
        });
        return Ok(Set { ranges });
    }
    if p.general.is_none() {
        p.general = Some(pat_rows(&u.general)?);
    }
    let want = pat_gc_mask(p, name);
    if want == 0 {
        return Ok(pat_none());
    }
    match &p.general {
        Some(rows) => Ok(pat_general_table(rows, want)),
        None => Ok(pat_none()),
    }
}

/// The set of scalars whose general category lies in `want`, over rows already parsed.
pub(crate) fn pat_general_table(rows: &[Range], want: usize) -> Set {
    let mut all = pat_none();
    let mut category = pat_none();
    let mut held = String::new();
    let mut held_match = false;
    for row in rows {
        if row.property != held {
            if held_match {
                all = pat_union(&all, &category);
            }
            category = pat_none();
            held = row.property.clone();
            held_match = pat_gc_row_matches(&held, want);
        }
        if held_match {
            pat_append(
                &mut category.ranges,
                Chars {
                    lo: row.lo,
                    hi: row.hi + 1,
                },
            );
        }
    }
    if held_match {
        pat_union(&all, &category)
    } else {
        all
    }
}

/// The set of scalars whose `PropList.txt` property is `name` (`White_Space`). That file is one
/// list in scalar order, so one property's rows are already sorted.
pub(crate) fn pat_property(p: &mut Parser, name: &str, u: &Unicode) -> Result<Set, Refused> {
    if p.properties.is_none() {
        p.properties = Some(pat_rows(&u.properties)?);
    }
    match &p.properties {
        Some(rows) => Ok(pat_property_table(rows, name)),
        None => Ok(pat_none()),
    }
}

/// The set of scalars whose `PropList.txt` property is `name`, over rows already parsed.
pub(crate) fn pat_property_table(rows: &[Range], name: &str) -> Set {
    let mut out: Vec<Chars> = Vec::new();
    for row in rows {
        if row.property == name {
            pat_append(
                &mut out,
                Chars {
                    lo: row.lo,
                    hi: row.hi + 1,
                },
            );
        }
    }
    Set { ranges: out }
}

/// The builtin pinned UCD 16.0.0 set a property name names, and whether it came from a script:
/// scripts, binary properties, `\p{Age=}` and the explicit `\p{scx=}` sets live only in those
/// tables (a pinned `Unicode` carries general categories, `PropList` rows and folding), so a
/// caller pinning ASCII rows still gets `\p{Greek}`/`\p{Han}`/`\p{Alphabetic}`. `pcre` reads a
/// bare script name as `Script_Extensions`, the way PCRE2 does.
pub(crate) fn pat_builtin_prop(prop: &str, pcre: bool) -> (Set, bool) {
    if !pcre {
        // Rust `regex`'s extra properties: `\p{Age=3.0}` (cumulative) and the explicit
        // `\p{scx=...}` / `\p{Script_Extensions=...}` sets; a bare name stays `Script`.
        if let Some(ranges) = lookup_age_chars(prop) {
            return (Set { ranges }, false);
        } else if let Some(ranges) = lookup_prefixed_script_ext_chars(prop) {
            return (Set { ranges }, true);
        }
    } else if let Some(ranges) = lookup_script_ext_chars(prop) {
        return (Set { ranges }, true);
    }
    match lookup_script_chars(prop) {
        Some(ranges) => (Set { ranges }, true),
        None => (pat_none(), false),
    }
}

/// ASCII `\s`: tab through carriage return (`0x09..0x0D`) and space (`0x20`).
pub(crate) fn pat_ascii_space() -> Set {
    let out: Vec<Chars> = vec![Chars { lo: 9, hi: 14 }, Chars { lo: 32, hi: 33 }];
    Set { ranges: out }
}

/// PCRE2 `\h` horizontal whitespace (Unicode or ASCII).
pub(crate) fn pat_pcre_hspace(unicode: bool) -> Set {
    let mut out: Vec<Chars> = Vec::new();
    out.push(Chars { lo: 9, hi: 10 });
    out.push(Chars { lo: 32, hi: 33 });
    if unicode {
        out.push(Chars { lo: 160, hi: 161 });
        out.push(Chars { lo: 5760, hi: 5761 });
        out.push(Chars { lo: 6158, hi: 6159 });
        out.push(Chars { lo: 8192, hi: 8203 });
        out.push(Chars { lo: 8239, hi: 8240 });
        out.push(Chars { lo: 8287, hi: 8288 });
        out.push(Chars {
            lo: 12288,
            hi: 12289,
        });
    }
    Set { ranges: out }
}

/// PCRE2 `\v` vertical whitespace (Unicode or ASCII).
pub(crate) fn pat_pcre_vspace(unicode: bool) -> Set {
    let mut out: Vec<Chars> = Vec::new();
    out.push(Chars { lo: 10, hi: 14 });
    if unicode {
        out.push(Chars { lo: 133, hi: 134 });
        out.push(Chars { lo: 8232, hi: 8234 });
    }
    Set { ranges: out }
}

/// ASCII `\d`: `0..9`.
pub(crate) fn pat_ascii_digit() -> Set {
    pat_single(48, 58)
}

/// ASCII `\w`: `0..9`, `A..Z`, `_`, `a..z`.
pub(crate) fn pat_ascii_word() -> Set {
    let out: Vec<Chars> = vec![
        Chars { lo: 48, hi: 58 },
        Chars { lo: 65, hi: 91 },
        Chars { lo: 95, hi: 96 },
        Chars { lo: 97, hi: 123 },
    ];
    Set { ranges: out }
}

/// The scalars `\s` matches under the current `unicode` flag.
pub(crate) fn pat_space(p: &mut Parser, u: &Unicode) -> Result<Set, Refused> {
    if !p.flags.unicode {
        return Ok(pat_ascii_space());
    }
    if p.builtin {
        if p.space.is_none() {
            p.space = Some(Set {
                ranges: space_ranges(),
            });
        }
        return Ok(match &p.space {
            Some(sp) => Set {
                ranges: sp.ranges.clone(),
            },
            None => pat_none(),
        });
    }
    pat_property(p, "White_Space", u)
}

/// The scalars `\d` matches under the current `unicode` flag.
pub(crate) fn pat_digit(p: &mut Parser, u: &Unicode) -> Result<Set, Refused> {
    if !p.flags.unicode {
        return Ok(pat_ascii_digit());
    }
    if p.builtin {
        if p.digit.is_none() {
            p.digit = Some(Set {
                ranges: digit_ranges(),
            });
        }
        return Ok(match &p.digit {
            Some(d) => Set {
                ranges: d.ranges.clone(),
            },
            None => pat_none(),
        });
    }
    pat_general(p, "Nd", u)
}

/// Whether `p` is compiling raw-byte `(?-u)` semantics: the default engine's
/// `regex::bytes::Regex` pattern, or a PCRE `-P` pattern under `(?-u)` (whole or scoped). Every
/// atom then names bytes `0x00..=0xFF` — `0x80..=0xFF` as the virtual codes
/// `PAT_RAW_BASE..PAT_RAW_END` — so dot, negated classes, ranges and `\xNN` step one raw byte
/// instead of one UTF-8 scalar.
pub(crate) fn pat_runtime_bytes(p: &Parser) -> bool {
    !p.flags.unicode && (p.pcre_mode || matches!(p.budget, BudgetMode::Runtime))
}

/// The code a byte-mode atom stores for `v`: the byte itself below 128, else its virtual
/// `PAT_RAW_BASE..PAT_RAW_END` code, so one raw `0x80..=0xFF` never reads as a Unicode scalar.
pub(crate) fn pat_byte_to_raw_code(v: usize) -> usize {
    if v >= 128 {
        PAT_RAW_BASE + (v - 128)
    } else {
        v
    }
}

/// Convert an ASCII scalar (`0..128`) or virtual raw high byte (`PAT_RAW_BASE..PAT_RAW_END`) to `u8`.
pub(crate) fn pat_raw_code_to_byte(c: usize) -> Option<u8> {
    if c < 128 {
        Some(c as u8)
    } else if (PAT_RAW_BASE..PAT_RAW_END).contains(&c) {
        Some((c - PAT_RAW_BASE + 128) as u8)
    } else {
        None
    }
}

/// Inclusive byte range `lo..=hi_incl` encoded in `(0..128) U (PAT_RAW_BASE..PAT_RAW_END)`.
pub(crate) fn pat_byte_range(lo: u8, hi_incl: u8) -> Set {
    let mut out: Vec<Chars> = Vec::new();
    let lo_u = lo as usize;
    let hi_u = hi_incl as usize + 1;
    if lo_u < 128 {
        let a_hi: usize = if hi_u < 128 { hi_u } else { 128 };
        out.push(Chars { lo: lo_u, hi: a_hi });
    }
    if hi_u > 128 {
        let r_lo: usize = lo_u.saturating_sub(128);
        let r_hi = hi_u - 128;
        out.push(Chars {
            lo: PAT_RAW_BASE + r_lo,
            hi: PAT_RAW_BASE + r_hi,
        });
    }
    Set { ranges: out }
}

/// All 256 raw bytes `0x00..=0xFF`.
pub(crate) fn pat_byte_all() -> Set {
    pat_byte_range(0, 255)
}

/// All 256 raw bytes not in `a` (`((0..128) \ a) U ((PAT_RAW_BASE..PAT_RAW_END) \ a)`).
pub(crate) fn pat_byte_complement(a: &Set) -> Set {
    pat_union(
        &pat_complement_to(a, 128),
        &pat_difference(&pat_single(PAT_RAW_BASE, PAT_RAW_END), a),
    )
}

/// The scalars `\w` matches under the current `unicode` flag. Builtin default mode uses UCD 16.0.0
/// Perl word (`L | M | Nd | Nl | Pc | Other_Alphabetic | Join_Control`) matching `ripgrep`;
/// `-P` (`p.pcre_mode`) uses PCRE2 UCP word (`L | Mn | N | Pc`) matching PCRE2 10.45 / `rg -P`.
pub(crate) fn pat_word(p: &mut Parser, u: &Unicode) -> Result<Set, Refused> {
    if !p.flags.unicode {
        return Ok(pat_ascii_word());
    }
    if p.builtin && p.pcre_mode {
        if p.pcre_word.is_none() {
            if p.gc_table.is_none() {
                p.gc_table = Some(decode_gc());
            }
            let mask = gc_mask("L") | gc_mask("Mn") | gc_mask("N") | gc_mask("Pc");
            let ranges = match &p.gc_table {
                Some(tbl) => general_ranges_from(&tbl[..], mask),
                None => Vec::new(),
            };
            p.pcre_word = Some(Set { ranges });
        }
        return Ok(match &p.pcre_word {
            Some(w) => Set {
                ranges: w.ranges.clone(),
            },
            None => pat_none(),
        });
    }
    if p.builtin {
        if p.word.is_none() {
            p.word = Some(Set {
                ranges: word_ranges(),
            });
        }
        return Ok(match &p.word {
            Some(w) => Set {
                ranges: w.ranges.clone(),
            },
            None => pat_none(),
        });
    }
    let letters = pat_general(p, "L", u)?;
    let numbers = pat_general(p, "N", u)?;
    if p.pcre_mode {
        let marks = pat_general(p, "Mn", u)?;
        let conn = pat_general(p, "Pc", u)?;
        return Ok(pat_union(
            &pat_union(&letters, &marks),
            &pat_union(&numbers, &conn),
        ));
    }
    Ok(pat_union(&pat_union(&letters, &numbers), &pat_one(95)))
}

/// The one scalar range `lo..hi`.
pub(crate) fn pat_single(lo: usize, hi: usize) -> Set {
    let out: Vec<Chars> = vec![Chars { lo, hi }];
    Set { ranges: out }
}

/// The empty set, which matches no scalar.
pub(crate) fn pat_none() -> Set {
    Set { ranges: Vec::new() }
}

/// The one scalar `c`.
pub(crate) fn pat_one(c: usize) -> Set {
    pat_single(c, c + 1)
}

/// Append `x`, merging it with the range before it when they touch or overlap.
pub(crate) fn pat_append(out: &mut Vec<Chars>, x: Chars) {
    let n = out.len();
    if n > 0 && x.lo <= out[n - 1].hi {
        let last = out[n - 1];
        out[n - 1] = Chars {
            lo: last.lo,
            hi: if x.hi > last.hi { x.hi } else { last.hi },
        };
    } else {
        out.push(x);
    }
}

/// Whether every scalar in sorted, disjoint `needle` is contained in sorted, merged `hay`.
pub(crate) fn pat_ranges_subset(hay: &[Chars], needle: &[Chars]) -> bool {
    let hn = hay.len();
    let nn = needle.len();
    if nn == 0 {
        return true;
    }
    if hn == 0 {
        return false;
    }
    let first_lo = needle[0].lo;
    let last_hi = needle[nn - 1].hi;
    if first_lo >= hay[0].lo && last_hi <= hay[0].hi {
        return true;
    }
    if first_lo < hay[0].lo || last_hi > hay[hn - 1].hi {
        return false;
    }
    let mut i: usize = 0;
    for j in 0..nn {
        let r = needle[j];
        while i < hn && hay[i].hi <= r.lo {
            i += 1;
        }
        if i >= hn || hay[i].lo > r.lo || hay[i].hi < r.hi {
            return false;
        }
    }
    true
}

/// Write the union of sorted, disjoint `a` and `b` into `out`, reusing its allocation.
pub(crate) fn pat_union_into(a: &[Chars], b: &[Chars], out: &mut Vec<Chars>) {
    out.clear();
    let an = a.len();
    let bn = b.len();
    let need: usize = if an > bn { an } else { bn };
    if need > 0 {
        out.reserve(need);
    }
    let mut i: usize = 0;
    let mut j: usize = 0;
    while i < an || j < bn {
        let from_a = if j >= bn {
            true
        } else if i >= an {
            false
        } else {
            a[i].lo <= b[j].lo
        };
        let x = if from_a { a[i] } else { b[j] };
        if from_a {
            i += 1;
        } else {
            j += 1;
        }
        pat_append(out, x);
    }
}

/// `a` with `b`'s scalars added, both sorted and disjoint.
pub(crate) fn pat_union(a: &Set, b: &Set) -> Set {
    let mut out: Vec<Chars> = Vec::new();
    pat_union_into(&a.ranges[..], &b.ranges[..], &mut out);
    Set { ranges: out }
}

/// Scalars present in both `a` and `b`, both sorted and disjoint.
pub(crate) fn pat_intersect(a: &Set, b: &Set) -> Set {
    let mut out: Vec<Chars> = Vec::new();
    let mut i: usize = 0;
    let mut j: usize = 0;
    while i < a.ranges.len() && j < b.ranges.len() {
        let ra = a.ranges[i];
        let rb = b.ranges[j];
        let lo: usize = if ra.lo > rb.lo { ra.lo } else { rb.lo };
        let hi: usize = if ra.hi < rb.hi { ra.hi } else { rb.hi };
        if lo < hi {
            pat_append(&mut out, Chars { lo, hi });
        }
        if ra.hi < rb.hi {
            i += 1;
        } else {
            j += 1;
        }
    }
    Set { ranges: out }
}

/// Scalars present in `a` but not in `b`, both sorted and disjoint (`a -- b`).
pub(crate) fn pat_difference(a: &Set, b: &Set) -> Set {
    let mut out: Vec<Chars> = Vec::new();
    let mut j: usize = 0;
    for i in 0..a.ranges.len() {
        let ra = a.ranges[i];
        let mut cur = ra.lo;
        while j < b.ranges.len() && b.ranges[j].hi <= cur {
            j += 1;
        }
        let mut k = j;
        while k < b.ranges.len() && cur < ra.hi {
            let rb = b.ranges[k];
            if rb.lo >= ra.hi {
                break;
            }
            if rb.lo > cur {
                pat_append(&mut out, Chars { lo: cur, hi: rb.lo });
            }
            if rb.hi > cur {
                cur = rb.hi;
            }
            if rb.hi <= ra.hi {
                k += 1;
                j = k;
            } else {
                break;
            }
        }
        if cur < ra.hi {
            pat_append(&mut out, Chars { lo: cur, hi: ra.hi });
        }
    }
    Set { ranges: out }
}

/// Scalars present in exactly one of `a` or `b` (`a ~~ b`).
pub(crate) fn pat_sym_difference(a: &Set, b: &Set) -> Set {
    pat_union(&pat_difference(a, b), &pat_difference(b, a))
}

/// Every scalar in `0..limit` that `a` does not hold.
pub(crate) fn pat_complement_to(a: &Set, limit: usize) -> Set {
    let mut out: Vec<Chars> = Vec::new();
    let mut at: usize = 0;
    for i in 0..a.ranges.len() {
        let x = a.ranges[i];
        if x.lo >= limit {
            break;
        }
        if x.lo > at {
            out.push(Chars { lo: at, hi: x.lo });
        }
        let hi: usize = if x.hi < limit { x.hi } else { limit };
        if hi > at {
            at = hi;
        }
    }
    if at < limit {
        out.push(Chars { lo: at, hi: limit });
    }
    Set { ranges: out }
}

/// Every scalar `a` does not hold.
pub(crate) fn pat_complement(a: &Set) -> Set {
    pat_complement_to(a, PAT_SCALARS)
}

/// `ranges` sorted and merged, taking ownership to avoid an extra clone on callers that already
/// hold a fresh buffer. Uses `sort_by` (`O(n log n)`) above 16 ranges so broad character classes
/// and case-fold closures never hit quadratic insertion-sort behavior.
pub(crate) fn pat_normalize_owned(ranges: Vec<Chars>) -> Set {
    let n = ranges.len();
    if n <= 1 {
        return Set { ranges };
    }
    let mut list = ranges;
    if n <= 16 {
        for i in 1..n {
            let x = list[i];
            let j: usize = {
                let mut k = i;
                loop {
                    if k == 0 {
                        break k;
                    } else if list[k - 1].lo <= x.lo {
                        break k;
                    } else {
                        list[k] = list[k - 1];
                        k -= 1;
                        continue;
                    }
                }
            };
            list[j] = x;
        }
        let mut out: Vec<Chars> = Vec::new();
        for i in 0..n {
            pat_append(&mut out, list[i]);
        }
        return Set { ranges: out };
    }
    let mut sorted = Vec::with_capacity(n);
    for i in 0..n {
        sorted.push(list[i]);
    }
    sorted.sort_by(|a, b| {
        if a.lo < b.lo {
            Ordering::Less
        } else if a.lo > b.lo {
            Ordering::Greater
        } else if a.hi < b.hi {
            Ordering::Less
        } else if a.hi > b.hi {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    let mut out: Vec<Chars> = Vec::new();
    for i in 0..n {
        pat_append(&mut out, sorted[i]);
    }
    Set { ranges: out }
}

/// `ranges` sorted and merged, from the order a character class is written in.
pub(crate) fn pat_normalize(ranges: &[Chars]) -> Set {
    pat_normalize_owned(ranges.to_vec())
}

/// Whether `s` holds the scalar `c`.
pub(crate) fn pat_holds(s: &Set, c: usize) -> bool {
    let mut lo: usize = 0;
    let mut hi = s.ranges.len();
    loop {
        if lo >= hi {
            break false;
        }
        let mid = (lo + hi) / 2;
        let x = s.ranges[mid];
        if c < x.lo {
            hi = mid;
            continue;
        } else if c >= x.hi {
            lo = mid + 1;
            continue;
        }
        break true;
    }
}

/// Whether sorted disjoint slice `rs` holds `c`.
#[inline]
pub(crate) fn slice_holds(rs: &[Chars], c: usize) -> bool {
    let mut lo: usize = 0;
    let mut hi = rs.len();
    while lo < hi {
        let mid = lo.wrapping_add(hi) >> 1;
        let x = rs[mid];
        if c < x.lo {
            hi = mid;
        } else if c >= x.hi {
            lo = mid.wrapping_add(1);
        } else {
            return true;
        }
    }
    false
}

/// One step of simple folding closure: any pair crossing `s`'s boundary.
pub(crate) fn pat_fold_step(s: &Set, folds: &[Fold]) -> Vec<Chars> {
    let mut extra: Vec<Chars> = Vec::new();
    let n = s.ranges.len();
    if n == 0 {
        return extra;
    }
    {
        let fs = folds;
        let rs = &s.ranges[..n];
        if n == 1 {
            let rlo = rs[0].lo;
            let rhi = rs[0].hi;
            for i in 0..fs.len() {
                let f = fs[i];
                let hp = f.plain >= rlo && f.plain < rhi;
                let hf = f.folded >= rlo && f.folded < rhi;
                if hp != hf {
                    extra.push(Chars {
                        lo: f.folded,
                        hi: f.folded.wrapping_add(1),
                    });
                    extra.push(Chars {
                        lo: f.plain,
                        hi: f.plain.wrapping_add(1),
                    });
                }
            }
        } else {
            let min_c = rs[0].lo;
            let max_c = rs[n.wrapping_sub(1)].hi;
            for i in 0..fs.len() {
                let f = fs[i];
                let hp = f.plain >= min_c && f.plain < max_c && slice_holds(rs, f.plain);
                let hf = f.folded >= min_c && f.folded < max_c && slice_holds(rs, f.folded);
                if hp != hf {
                    extra.push(Chars {
                        lo: f.folded,
                        hi: f.folded.wrapping_add(1),
                    });
                    extra.push(Chars {
                        lo: f.plain,
                        hi: f.plain.wrapping_add(1),
                    });
                }
            }
        }
    }
    extra
}

/// `s` closed under ASCII-only case folding (`A..Z` <-> `a..z`), for `(?i-u)`.
pub(crate) fn pat_fold_ascii(s: &Set) -> Set {
    if s.ranges.len() == 1 {
        let r = s.ranges[0];
        if r.hi <= 65 || r.lo >= 123 {
            return Set { ranges: vec![r] };
        }
        if r.lo < 128 && r.hi == r.lo + 1 {
            let c = r.lo;
            let up: usize = if (97..=122).contains(&c) { c - 32 } else { c };
            if (65..=90).contains(&up) {
                let lo = up + 32;
                let out: Vec<Chars> = vec![Chars { lo: up, hi: up + 1 }, Chars { lo, hi: lo + 1 }];
                return Set { ranges: out };
            }
            return Set { ranges: vec![r] };
        }
    }
    let mut extra: Vec<Chars> = Vec::new();
    for c in 65..91 {
        let up = pat_holds(s, c);
        let lo = pat_holds(s, c + 32);
        if up != lo {
            let add: usize = if up { c + 32 } else { c };
            extra.push(Chars {
                lo: add,
                hi: add + 1,
            });
        }
    }
    if extra.is_empty() {
        s.clone()
    } else {
        pat_union(s, &pat_normalize(&extra))
    }
}

/// `s` closed transitively under simple folding so equivalence classes like `S`/`s`/`ſ` and
/// `K`/`k`/`K` complete regardless of which member starts in `s`.
pub(crate) fn pat_fold_close(p: &mut Parser, s: &Set, u: &Unicode) -> Result<Set, Refused> {
    // Under built-in Unicode simple case folding, every ASCII scalar 0..128 is closed within ASCII
    // except S/s (which also folds to U+017F) and K/k (which also folds to U+212A), matching
    // `engine/literal.blood:68-71`. Skip loading and scanning the full ~1.5k simple-fold table.
    if p.builtin && s.ranges.len() == 1 {
        let r = s.ranges[0];
        if r.hi <= 128 && r.hi - r.lo == 1 {
            let c = r.lo;
            let up: usize = if (97..=122).contains(&c) { c - 32 } else { c };
            if (65..=90).contains(&up) {
                let lo = up + 32;
                let mut out: Vec<Chars> = Vec::new();
                out.push(Chars { lo: up, hi: up + 1 });
                out.push(Chars { lo, hi: lo + 1 });
                if up == 83 {
                    out.push(Chars { lo: 383, hi: 384 });
                } else if up == 75 {
                    out.push(Chars { lo: 8490, hi: 8491 });
                }
                return Ok(Set { ranges: out });
            }
            return Ok(Set { ranges: vec![r] });
        }
    }
    if p.folds.is_none() {
        let pairs = if p.builtin {
            simple_folds()
        } else {
            pat_pairs(&u.folding)?
        };
        p.folds = Some(pairs);
    }
    match &p.folds {
        Some(folds) => {
            let first = pat_fold_step(s, folds);
            if first.is_empty() {
                Ok(s.clone())
            } else {
                let mut cur = pat_union(s, &pat_normalize(&first));
                Ok(loop {
                    let extra = pat_fold_step(&cur, folds);
                    if extra.is_empty() {
                        break cur;
                    }
                    cur = pat_union(&cur, &pat_normalize(&extra));
                })
            }
        }
        None => Ok(s.clone()),
    }
}

/// `s`, folded when the enclosing group is case-insensitive (Unicode when `u` is set, ASCII under `(?-u)`).
pub(crate) fn pat_folded(p: &mut Parser, s: &Set, u: &Unicode) -> Result<Set, Refused> {
    if p.flags.icase {
        if !p.flags.unicode {
            Ok(pat_fold_ascii(s))
        } else {
            pat_fold_close(p, s, u)
        }
    } else {
        Ok(s.clone())
    }
}
