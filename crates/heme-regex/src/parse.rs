//! regex.parse: the text of a split pattern into the tree `regex.pattern` compiles. This file
//! holds the entry points (`parse`/`parse_unicode` and `PatternInfo`); bracket classes live in
//! `parse/classes.blood`, escapes in `parse/escapes.blood`, AST analysis in `parse/analyze.blood`,
//! the frame machine in `engine/parse_tree.blood`, and scalar sets and folding in
//! `regex_parse_sets.blood`.
use crate::*;

mod analyze;
mod classes;
mod escapes;
mod posix;
mod sets;

pub(crate) use analyze::*;
pub(crate) use classes::*;
pub(crate) use escapes::*;
pub(crate) use posix::*;
pub use sets::*;

/// A pattern in the compiler's form: the tree `pat_tree` read, and the sets its atoms named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub(crate) root: usize,
    pub(crate) parts: Vec<Part>,
    pub(crate) sets: Vec<Set>,
    /// Every alternative begins with `^`/`\A`, so a match may only start at byte 0.
    pub(crate) anchored: bool,
    /// Some paths begin with `^`/`\A` or a `^`/`\A` sits after a symbol / inside a repeat (`^foo|bar`, `a^`, `^?foo`).
    pub(crate) mixed_anchor: bool,
    /// Any `Part.Repeat` has `lazy == true` (unless cleared via `Parsed.clear_lazy`).
    pub(crate) has_lazy: bool,
    /// Any `Part.Choice` has `>= 2` arms (leftmost-first tie-break metadata).
    pub(crate) has_choice: bool,
    /// Any `Part.LineStart` or `Part.LineEnd` (`(?m)^` / `(?m)$`).
    pub(crate) has_multiline: bool,
    /// Any `(?!X)` assertion, the one lookaround this dialect reads. `fd` and `rg` refuse
    /// lookaround, so a caller that mirrors either CLI can refuse the same text by this fact
    /// instead of scanning the pattern again.
    pub(crate) has_lookaround: bool,
    /// Explicit capture group count (limited by the parse budget).
    pub(crate) captures: usize,
    /// Capture group names in 1-based open-paren order (slot `idx - 1` is `""` if unnamed).
    pub(crate) capture_names: Vec<String>,
    pub(crate) text_len: usize,
    pub(crate) has_upper: bool,
    pub(crate) ascii_fast: bool,
    pub(crate) word_unicode: bool,
    /// The raw-byte fallback can reconstruct built-in Unicode boundaries, not a custom word set.
    pub(crate) builtin: bool,
    pub(crate) raw_bytes: bool,
    /// The haystack is walked byte by byte in this mode (an empty match steps one byte, never a
    /// whole UTF-8 scalar), the shape `rg --no-unicode` searches in.
    pub(crate) byte_mode: bool,
    pub(crate) raw_ill: bool,
    pub(crate) literal_newline_at: Option<usize>,
    pub(crate) literal_cr_at: Option<usize>,
    /// The byte where the pattern spells a literal NUL, which is the line terminator under
    /// `--null-data`; callers refuse that span the way `rg` does.
    pub(crate) literal_nul_at: Option<usize>,
}

/// One sound required ASCII literal (exact or ASCII-folded) guaranteed to appear inside every
/// match of a pattern. Extracted strictly from `Parsed` (after escapes and inline `(?i)` flags
/// have been lowered into scalar sets), so Unicode fold orbits (`s`/`S`/`ſ`, `k`/`K`/`K`) are
/// never treated as ASCII-folded pairs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredLiteral {
    pub text: String,
    pub fold: bool,
}

/// AST properties of a parsed pattern, computed once from `Parsed` without re-lexing raw text.
/// The two `literal_*_at` offsets are the byte where the pattern spells that literal, so a caller
/// can refuse the same span `Refused` names; `literal_alts` is a choice of plain runs; and
/// `required_non_ascii_atom` is one mandatory atom holding no ASCII scalar at all. The facts come
/// from the tree's own flags, so a caller that case-folds the pattern asks `analyze_options`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternInfo {
    pub has_upper_literal: bool,
    pub allows_ascii_fast: bool,
    pub can_match_newline: bool,
    pub lead_literals: Vec<String>,
    pub required_literals: Vec<RequiredLiteral>,
    pub anchored_start: bool,
    pub literal_newline_at: Option<usize>,
    pub literal_cr_at: Option<usize>,
    pub literal_nul_at: Option<usize>,
    pub literal_alts: Vec<String>,
    pub required_non_ascii_atom: bool,
    pub has_lookaround: bool,
    pub mixed_anchor: bool,
    pub has_lazy: bool,
    pub has_choice: bool,
    pub has_multiline: bool,
    pub captures: usize,
}

/// Read `text` against the pinned `u`, or refuse it with the bytes that made it impossible.
/// **What compiles.** Literals, `.` (any scalar but a line feed unless `(?s)`), `\n \r \t \f \v \0`,
/// `\x7F`, `\x{10FFFF}`, `\` before any ASCII punctuation, `\p{Lu}` / `\P{...}` / `\p{^...}` general
/// categories, Unicode scripts and binary properties (the builtin UCD 16.0.0 tables, which also
/// answer when the caller pinned its own rows: `\p{Greek}` works under `regex.ascii()`),
/// POSIX bracket classes (`[[:digit:]]`, etc.), `\s` (`White_Space`), `\d` (`Nd`), `\w` (letters,
/// numbers and `_`), their complements `\S \D \W`, classes `[a-z]` and `[^...]` (a negated class
/// folds its members and then complements them, so `(?i:[^a])` refuses both `a` and `A`), `^` / `$`
/// (whole-input anchors, or line anchors under `(?m)`), `\A` / `\z` (whole-input start/end anchors),
/// mixed-anchor alternatives such as `^a|b` (routed to PikeVM in `Matcher`; refused by `pattern`),
/// captures `(...)` and named captures `(?P<name>...)` (up to 64 groups), non-capturing `(?:...)`,
/// inline flags `i`, `m`, `s`, `u`, `x`, `U` (scoped `(?flags:...)` or group-wide `(?flags)` with
/// `-` negation; simple folding so `s` also matches `ſ`), `|`, `?`, `*`, `+`, `{m}`, `{m,}`, `{m,n}`,
/// lazy quantifiers (`*?`, `+?`, `??`, `{m,n}?`, or via `(?U)`; routed to PikeVM in `Matcher`),
/// possessive single-symbol quantifiers (`\p{N}{1,3}+`), `\b`/`\B` word boundaries (in `Matcher` /
/// `Pike`, respecting `(?u)`/`(?-u)`), and `(?!X)` where `X` is one class or scalar.
///
/// **What is refused,** naming the bytes that spelled it: lookbehind, backreferences, `(?=...)`,
/// `(?!...)` longer than one symbol, possessive groups, `\Z \y \Y`, unknown flags/properties/escapes,
/// patterns over 4096 bytes, over 64 captures, over 512 distinct atoms, or over 16384 nodes.
pub fn parse(text: &str, u: &Unicode) -> Result<Parsed, Refused> {
    parse_with(text, u, false)
}

/// Read `text` against the builtin pinned UCD 16.0.0 tables (`\w` Perl word, `\d` `Nd`,
/// `\s` `White_Space`, all general categories `\p{...}`, and simple `C`/`S` case folding).
/// `(?-u)` / `(?-u:...)` switches any region to ASCII semantics; `(?u)` restores Unicode.
pub fn parse_unicode(text: &str) -> Result<Parsed, Refused> {
    parse_with(text, &empty_unicode(), true)
}

/// Clamp a refusal span to `0..=text.len` and widen to enclosing UTF-8 scalar boundaries so
/// callers can always slice `text[from..to]` safely.
pub(crate) fn pat_clamp_refused(text: &str, from: usize, to: usize, why: String) -> Refused {
    let mut c_from: usize = if from <= text.len() { from } else { text.len() };
    while c_from > 0 && c_from < text.len() && (text.as_bytes()[c_from] & 192) == 128 {
        c_from -= 1;
    }
    let mut c_to: usize = if to <= text.len() { to } else { text.len() };
    if c_to < c_from {
        c_to = c_from;
    }
    while c_to < text.len() && (text.as_bytes()[c_to] & 192) == 128 {
        c_to += 1;
    }
    Refused {
        from: c_from,
        to: c_to,
        why,
    }
}

pub(crate) fn parse_with(text: &str, u: &Unicode, builtin: bool) -> Result<Parsed, Refused> {
    parse_with_budget(text, u, builtin, BudgetMode::ConstBounded)
}

pub(crate) fn parse_with_budget(
    text: &str,
    u: &Unicode,
    builtin: bool,
    budget: BudgetMode,
) -> Result<Parsed, Refused> {
    parse_with_mode(
        text,
        u,
        builtin,
        budget,
        Flags {
            icase: false,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        false,
        false,
    )
}

/// Parse with explicit starting `flags`: `unicode: false` reads the text in byte mode until an
/// inline `(?u)` re-enables it, the shape `rg --no-unicode` needs at the first atom; `icase: true`
/// starts the fold on, so `analyze_options` folds without a `"(?i)"` prefix that would shift every
/// offset it reports. `posix_ucp` reads POSIX bracket classes as Unicode properties, the
/// Oniguruma reading (see `parse_unicode_ucp`).
pub(crate) fn parse_with_mode(
    text: &str,
    u: &Unicode,
    builtin: bool,
    budget: BudgetMode,
    flags: Flags,
    posix_ucp: bool,
    raw_ill: bool,
) -> Result<Parsed, Refused> {
    parse_with_dialect(
        text,
        u,
        builtin,
        budget,
        flags,
        posix_ucp,
        raw_ill,
        Dialect::Default,
    )
}

/// Refuse `text` before allocating parser state when it exceeds `budget`'s byte cap.
pub(crate) fn pat_check_bytes(text: &str, budget: BudgetMode) -> Result<(), Refused> {
    let max_bytes = pat_max_bytes(budget);
    if text.len() > max_bytes {
        return Err(pat_clamp_refused(
            text,
            max_bytes,
            text.len(),
            format!("a pattern may be at most {max_bytes} bytes"),
        ));
    }
    Ok(())
}

pub(crate) fn parse_with_dialect(
    text: &str,
    u: &Unicode,
    builtin: bool,
    budget: BudgetMode,
    flags: Flags,
    posix_ucp: bool,
    raw_ill: bool,
    dialect: Dialect,
) -> Result<Parsed, Refused> {
    pat_check_bytes(text, budget)?;
    let mut p = pat_parser(text, builtin);
    p.budget = budget;
    p.flags = flags;
    p.posix_ucp = posix_ucp;
    p.raw_ill = raw_ill;
    let root = match match dialect {
        Dialect::Default => {
            let mut ast = pcre_ast_new();
            pat_tree(&mut p, u, &mut ast)
        }
        Dialect::PosixBre => pat_posix_tree(&mut p, u, true),
        Dialect::PosixEre => pat_posix_tree(&mut p, u, false),
    } {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            return Err(pat_clamp_refused(text, from, to, why));
        }
    };
    let max_nodes: usize = if matches!(budget, BudgetMode::Runtime) {
        PIKE_RUNTIME_MAX_OPS
    } else {
        MAX_NODES
    };
    if pat_node_cost(&p.parts, root) > max_nodes {
        return Err(Refused {
            from: 0,
            to: text.len(),
            why: format!("the pattern exceeds the {max_nodes} node budget"),
        });
    }
    let raw_bytes = 'scan: {
        for i in 0..p.sets.len() {
            let rs = &p.sets[i].ranges;
            if !rs.is_empty() && rs[rs.len() - 1].hi > PAT_SCALARS {
                break 'scan true;
            }
        }
        false
    };
    // Unicode mode is a top-level flag: `--no-unicode` starts outside it (and `(?u)` returns),
    // so the final flag answers whether an empty match may step a whole scalar.
    let byte_mode = !p.flags.unicode;
    let all_front = pat_front(&p.parts, root, true);
    let start = pat_starting(&p.parts, root);
    let anchored = matches!(start, Front::All) && all_front;
    let mixed_anchor = matches!(start, Front::Some) || !all_front;
    let has_lookaround = pat_has_lookaround(&p.parts);
    Ok(Parsed {
        root,
        parts: p.parts,
        sets: p.sets,
        anchored,
        mixed_anchor,
        has_lookaround,
        has_lazy: p.has_lazy,
        has_choice: p.has_choice,
        has_multiline: p.has_multiline,
        captures: p.captures,
        capture_names: p.capture_names,
        text_len: text.len(),
        has_upper: p.has_upper,
        ascii_fast: p.ascii_fast,
        word_unicode: p.flags.unicode,
        builtin,
        raw_bytes,
        byte_mode,
        raw_ill,
        literal_newline_at: p.literal_newline_at,
        literal_cr_at: p.literal_cr_at,
        literal_nul_at: p.literal_nul_at,
    })
}

/// Parse `text` with runtime search budgets (no 4096-byte / 512-atom / 64-capture ceiling),
/// enforcing the exact default-dialect syntax (rejecting backreferences and multi-char lookarounds).
pub fn parse_runtime(text: &str) -> Result<Parsed, Refused> {
    parse_with_budget(text, &empty_unicode(), true, BudgetMode::Runtime)
}

/// Parse `text` against caller-pinned `u` tables (such as `regex.ascii()`) with runtime search
/// budgets and default-dialect semantics (matching `Matcher.compile_with_unicode(..., budget: .Runtime)`).
pub fn parse_runtime_with_unicode(text: &str, u: &Unicode) -> Result<Parsed, Refused> {
    parse_with_budget(text, u, false, BudgetMode::Runtime)
}

/// Parse `text` as Unicode with POSIX bracket classes read as Unicode properties too: the
/// Oniguruma dialect jq's `test`/`match`/`gsub` use, where `[[:alpha:]]` matches `é` and
/// `[[:^alpha:]]` is its complement.
pub fn parse_unicode_ucp(text: &str) -> Result<Parsed, Refused> {
    parse_with_mode(
        text,
        &empty_unicode(),
        true,
        BudgetMode::ConstBounded,
        Flags {
            icase: false,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        true,
        false,
    )
}

/// Parse with runtime search budgets in byte mode: every atom starts outside Unicode, so dot and
/// negated classes step single bytes and a non-ASCII escape names a raw byte, until an inline
/// (?u) re-enables Unicode. This is the default engine's rg --no-unicode dialect.
pub fn parse_runtime_bytes(text: &str) -> Result<Parsed, Refused> {
    parse_with_mode(
        text,
        &empty_unicode(),
        true,
        BudgetMode::Runtime,
        Flags {
            icase: false,
            unicode: false,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        false,
        false,
    )
}

/// Parse with runtime search budgets in Unicode mode while mapping ill-formed UTF-8 bytes
/// `0x80..=0xFF` onto width-1 surrogate-escaped codes `0xDC80..=0xDCFF` (and admitting those
/// escapes in the pattern), as POSIX/One True AWK UTF-8 regex matching requires.
pub fn parse_runtime_lossy(text: &str) -> Result<Parsed, Refused> {
    parse_with_mode(
        text,
        &empty_unicode(),
        true,
        BudgetMode::Runtime,
        Flags {
            icase: false,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        false,
        true,
    )
}

/// Parse `pattern` with runtime search budgets and return its structural `PatternInfo`.
pub fn analyze_runtime(pattern: &str) -> Result<PatternInfo, Refused> {
    Ok(parse_runtime(pattern)?.info())
}

/// Parse `pattern` against builtin UCD 16.0.0 and return its structural `PatternInfo`.
pub fn analyze(pattern: &str) -> Result<PatternInfo, Refused> {
    Ok(parse_unicode(pattern)?.info())
}

/// Parse `pattern` with runtime budgets and derive `PatternInfo` from the folded tree when
/// `fold` is on. Folding is a parse-time rewrite (`ſ` closes over `s`/`S`, `K` over
/// `k`/`K`), so a structural fact read from the unfolded tree would disagree with the matcher.
/// The fold starts as the parser's own flag rather than a `"(?i)"` prefix, so every reported
/// offset (`literal_newline_at`, a refusal's `from`/`to`) still indexes `pattern` and the
/// byte budget counts the caller's own bytes.
pub fn analyze_options(pattern: &str, fold: bool) -> Result<PatternInfo, Refused> {
    if !fold {
        return analyze_runtime(pattern);
    }
    Ok(parse_with_mode(
        pattern,
        &empty_unicode(),
        true,
        BudgetMode::Runtime,
        Flags {
            icase: true,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        false,
        false,
    )?
    .info())
}

impl Parsed {
    /// Structural properties derived directly from an already-parsed `Parsed` tree.
    pub fn info(&self) -> PatternInfo {
        PatternInfo {
            has_upper_literal: self.has_upper,
            allows_ascii_fast: self.ascii_fast,
            can_match_newline: part_can_match_nl(&self.parts, &self.sets, self.root),
            lead_literals: extract_lead_literals(self),
            required_literals: extract_required_literals(self),
            anchored_start: self.anchored,
            literal_newline_at: self.literal_newline_at,
            literal_cr_at: self.literal_cr_at,
            literal_nul_at: self.literal_nul_at,
            literal_alts: pat_literal_alts(self),
            required_non_ascii_atom: pat_required_non_ascii_atom(self),
            has_lookaround: self.has_lookaround,
            mixed_anchor: self.mixed_anchor,
            has_lazy: self.has_lazy,
            has_choice: self.has_choice,
            has_multiline: self.has_multiline,
            captures: self.captures,
        }
    }
}

impl Parsed {
    /// Whether any part asserts the start or end of the whole input, rather than a line.
    pub fn has_text_anchor(&self) -> bool {
        for i in 0..self.parts.len() {
            match &self.parts[i] {
                Part::AtStart | Part::AtEnd => {
                    return true;
                }
                _ => {}
            }
        }
        false
    }
}

impl Parsed {
    /// Clear `has_lazy` so `Matcher.from_parsed` may build a flat DFA for presence checks
    /// (`is_match` / `matches`) instead of forcing PikeVM routing. The underlying `Part.Repeat` nodes
    /// keep their `lazy` flag so `prog` preserves lazy spans in `pike_find_all_bytes_raw` and
    /// `captures`; callers that rely on lazy `find` spans should leave `has_lazy` set.
    pub fn clear_lazy(&mut self) {
        self.has_lazy = false;
    }
}

impl Parsed {
    /// Maximal mandatory contiguous exact-ASCII literal disjunctions (2..=8 unique non-empty arms,
    /// each at least 3 bytes and up to `LITERAL_LIMIT` bytes, containing no newline, capped at 64 sets)
    /// extracted directly from the parsed AST. Every match contains at least one arm from each
    /// returned set; inline `(?i)` and character classes come from resolved scalar sets, so Unicode
    /// fold orbits (`s`/`S`/`ſ`, `k`/`K`/`K`) and non-ASCII/raw-high-byte classes are excluded.
    pub fn required_literal_sets(&self) -> Vec<Vec<String>> {
        extract_required_literal_sets(self)
    }
}

pub(crate) fn pat_note_nl(p: &mut Parser, at: usize, c: usize) {
    if c == 10 && p.literal_newline_at.is_none() {
        p.literal_newline_at = Some(at);
    }
}

pub(crate) fn pat_note_cr(p: &mut Parser, at: usize, c: usize) {
    if c == 13 && p.literal_cr_at.is_none() {
        p.literal_cr_at = Some(at);
    }
}

pub(crate) fn pat_note_nul(p: &mut Parser, at: usize, c: usize) {
    if c == 0 && p.literal_nul_at.is_none() {
        p.literal_nul_at = Some(at);
    }
}

pub(crate) fn pat_note_scalar(p: &mut Parser, c: usize) {
    if c >= 128 {
        p.ascii_fast = false;
    }
    if p.flags.icase || c >= PAT_SCALARS || (55296..=57343).contains(&c) {
        return;
    }
    if (65..=90).contains(&c) || (c >= 128 && lower_char(c as u32) != c as u32) {
        p.has_upper = true;
    }
}
