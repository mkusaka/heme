//! `apps/bfzf/main.blood`.
use crate::*;

/// Maximum initial reservation for a bounded top-K hit buffer; larger limits grow on demand
/// while keeping the logical heap cap exact (guards against `--limit u64.MAX` OOM).
pub(crate) const TOP_K_INIT_CAP: u64 = 4_096;

/// Maximum (and default) parallel scoring worker count for `-j`/`--threads`.
pub(crate) const MAX_JOBS: u64 = 8;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Fault {
    Usage,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum OutFault {
    BrokenPipe,
    Io(IoKind),
}

/// What the command line asks for beyond running: a help page, the version, or a shell completion script.
#[derive(Debug)]
pub(crate) enum Task {
    Run,
    Help(Str),
    Version,
    Completion(Str),
}

#[derive(Debug)]
pub(crate) enum RawFault {
    Usage,
    BadUtf8(Str),
}

#[derive(Debug)]
pub(crate) struct Options {
    pub task: Task,
    pub query: Str,
    pub path: Str,
    pub raw_path: OsPath,
    pub has_file: bool,
    pub limit: Option<u64>,
    pub threads: u64,
    pub mode: heme_fuzzy::CaseMode,
    pub sort: bool,
    pub score: bool,
    pub color: ColorMode,
    pub exact: bool,
    pub read0: bool,
    pub print0: bool,
}

/// The release triple on its own: `--version` prints `bfzf ` before it, so the version is one fact.
pub(crate) const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub(crate) const VERSION: &str = concat!("hfzf ", env!("CARGO_PKG_VERSION"), "\n");

#[derive(Debug)]
pub(crate) struct Cli {
    pub query: Option<Str>,
    pub filter: Option<Str>,
    pub limit: Option<u64>,
    pub threads: Option<u64>,
    pub ignore_case: bool,
    pub case_sensitive: bool,
    pub exact: bool,
    pub no_sort: bool,
    pub score: bool,
    pub highlight: bool,
    pub color: Str,
    pub read0: bool,
    pub print0: bool,
    pub pos: Vec<heme_cli::RawOperand>,
}

/// `--color`'s value: `always` or `never` (`auto` is refused by `bfzf`).
pub(crate) fn color_of(text: &str) -> Result<ColorMode, Fault> {
    let c: ColorMode = match rt::ColorMode::parse(text) {
        Ok(v) => v,
        Err(Malformed { .. }) => return Err(Fault::Usage),
    };
    if matches!(c, ColorMode::Auto) {
        return Err(Fault::Usage);
    }
    Ok(c)
}

pub(crate) fn bfzf_spec() -> heme_cli::Spec {
    let mut spec: heme_cli::Spec = heme_cli::root(
        Str::lit("hfzf"),
        Str::lit("hfzf - a non-interactive fuzzy filter for candidate lines"),
    );
    <Cli as heme_cli::Command>::spec(&mut spec, heme_cli::ROOT_CMD);
    let after: Str = rt::text(&[
        &"Built-ins and shorthands:\n  +i                         compare with case (shorthand for --case-sensitive)\n      --completions <SHELL>  print shell completions (bash, zsh, or fish)\n\nWorker threads (-j/--threads) accept 1..=",
        &MAX_JOBS,
        &" (default ",
        &MAX_JOBS,
        &").\nExit 0 on match, 1 on no match, 2 on a usage, input, or file error.",
    ]);
    heme_cli::with_after_help(
        heme_cli::with_usage_lines(
            heme_cli::with_version(spec, VERSION),
            vec![Str::lit("hfzf [OPTIONS] [QUERY] [FILE]")],
        ),
        &after,
    )
}

/// Reports whether `raw` (`argv[1..]`) names the removed conflicting `-0` or `-n` short
/// option before `--`, stepping over option values so a literal value or argument after `--`
/// is never mistaken for a flag.
pub(crate) fn has_removed_short_flag(spec: &heme_cli::Spec, raw: &[Bytes]) -> bool {
    let mut skip: u64 = 0;
    for i in 0..raw.len() as u64 {
        let a = &raw[i as usize];
        if skip > 0 {
            skip -= 1;
            continue;
        }
        if rt::bytes::eq(a, b"--") {
            return false;
        }
        if a.len() >= 2 && a[0] == b'-' {
            skip = heme_cli::next_value_words_bytes(spec, a);
            if a[1] != b'-' {
                let mut j: u64 = 1;
                while j < a.len() as u64 {
                    let b: u8 = a[j as usize];
                    if b == b'0' || b == b'n' {
                        return true;
                    }
                    // Only `-i`, `-h`, and `-V` are zero-arg short flags; stop at value-taking
                    // (`-f`, `-j`) or unknown short units to match `std.cli`'s cluster scan.
                    if b != b'i' && b != b'h' && b != b'V' {
                        break;
                    }
                    j += 1;
                }
            }
        }
    }
    false
}

/// Reports whether `words` supplies a recognized query option (`-f`, `--query`, `--filter`)
/// whose inline or following value was consumed, preserving any earlier completed occurrence.
/// Delegates to `cli.prescan` so short clusters stop at unknown units and follow the matcher's
/// own classifier; non-UTF-8 positionals that survived `cli.matches_bytes` on `--help`/`-V`
/// map to `"x"` (a non-flag plain word token).
pub(crate) fn has_prescanned_query_flag(spec: &heme_cli::Spec, words: &[Bytes]) -> bool {
    let mut safe: Vec<Str> = Vec::with_capacity(words.len());
    for i in 0..words.len() as u64 {
        let w: Str = match bytes_to_str(&words[i as usize]) {
            Ok(v) => v,
            Err(Malformed { .. }) => Str::lit("x"),
        };
        safe.push(w);
    }
    let hits: Vec<heme_cli::Hit> = heme_cli::prescan(spec, &safe);
    for h in hits.iter() {
        let f = spec.field(h.arg);
        if (f == "query" || f == "filter") && h.text.is_some() {
            return true;
        }
    }
    false
}

pub(crate) fn decode_raw_utf8_bytes(arg_no: u64, raw: &[u8]) -> Result<Str, RawFault> {
    Ok(match bytes_to_str(raw) {
        Ok(v) => v,
        Err(Malformed { at }) => {
            let bad: u8 = if at < raw.len() as u64 {
                raw[at as usize]
            } else {
                0
            };
            let err: heme_cli::Utf8Error = heme_cli::Utf8Error {
                index: arg_no,
                at,
                byte: bad,
            };
            return Err(RawFault::BadUtf8(err.message()));
        }
    })
}

pub(crate) fn validate_nonfile_positionals(
    has_q_flag: bool,
    pos_items: &[(u64, Bytes)],
) -> Result<(), RawFault> {
    let max_pos: u64 = if has_q_flag { 1 } else { 2 };
    if !has_q_flag && !pos_items.is_empty() {
        let (q_no, q_bytes) = &pos_items[0];
        let _ = decode_raw_utf8_bytes(*q_no, q_bytes)?;
    }
    let mut idx: u64 = max_pos;
    while idx < pos_items.len() as u64 {
        let (p_no, p_bytes) = &pos_items[idx as usize];
        let _ = decode_raw_utf8_bytes(*p_no, p_bytes)?;
        idx += 1;
    }
    Ok(())
}

/// Returns the canonical [[cli.Utf8Error.message]] when `err` is the `ParseError.Custom`
/// emitted by `std.cli` for a non-UTF-8 argument
/// (`"argument <index> is not valid UTF-8 (byte <at>: 0x<hh>)"`).
pub(crate) fn bad_utf8_error_message(err: &heme_cli::ParseError) -> Option<Str> {
    let heme_cli::ParseError::Custom { message, .. } = err else {
        return None;
    };
    let b = message.as_bytes();
    let head: &[u8] = b"argument ";
    let mid: &[u8] = b" is not valid UTF-8 (byte ";
    let tail: &[u8] = b": 0x";
    if b.len() < head.len() || !rt::bytes::eq(&b[..head.len()], head) {
        return None;
    }
    let mut pos: u64 = head.len() as u64;
    let index: u64 = match rt::bytes::parse_u64(b, 10, &mut pos) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => return None,
        Err(rt::OneOf2::B(Overflow {})) => return None,
    };
    if pos > b.len() as u64
        || b.len() as u64 - pos < mid.len() as u64
        || !rt::bytes::eq(&b[pos as usize..(pos + mid.len() as u64) as usize], mid)
    {
        return None;
    }
    pos += mid.len() as u64;
    let at: u64 = match rt::bytes::parse_u64(b, 10, &mut pos) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => return None,
        Err(rt::OneOf2::B(Overflow {})) => return None,
    };
    if pos > b.len() as u64
        || b.len() as u64 - pos < tail.len() as u64
        || !rt::bytes::eq(&b[pos as usize..(pos + tail.len() as u64) as usize], tail)
    {
        return None;
    }
    pos += tail.len() as u64;
    if b.len() as u64 - pos != 3 {
        return None;
    }
    let byte_val: u64 = match rt::bytes::parse_u64(b, 16, &mut pos) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => return None,
        Err(rt::OneOf2::B(Overflow {})) => return None,
    };
    if pos >= b.len() as u64
        || b.len() as u64 - pos != 1
        || b[pos as usize] != b')'
        || byte_val > 255
    {
        return None;
    }
    let bad: heme_cli::Utf8Error = heme_cli::Utf8Error {
        index,
        at,
        byte: byte_val as u8,
    };
    let canon: Str = bad.message();
    if *message == canon { Some(canon) } else { None }
}

/// Parses raw OS-byte `argv[1..]` into `Options`, preserving raw `OsPath` bytes on `FILE`
/// while failing closed with 1-based non-aliasing diagnostics on non-UTF-8 options or queries
/// (including under `--help`, `-V`, and `--completions`).
pub(crate) fn parse_raw_args_from(raw: &[Bytes]) -> Result<Options, RawFault> {
    let spec: heme_cli::Spec = bfzf_spec();
    let mut words: Vec<Bytes> = Vec::with_capacity(raw.len());
    let mut pos_items: Vec<(u64, Bytes)> = Vec::new();
    let mut literal: bool = false;
    let mut skip: u64 = 0;
    for i in 0..raw.len() as u64 {
        let rb = &raw[i as usize];
        if literal {
            pos_items.push((i + 1, rt::clone_vec(&raw[i as usize])));
            words.push(rt::clone_vec(&raw[i as usize]));
        } else if skip > 0 {
            skip -= 1;
            words.push(rt::clone_vec(&raw[i as usize]));
        } else if rt::bytes::eq(rb, b"--") {
            literal = true;
            words.push(rt::clone_vec(&raw[i as usize]));
        } else if rt::bytes::eq(rb, b"+i") {
            let mut cs: Bytes = Bytes::with_capacity(16);
            rt::push_bytes(&mut cs, "--case-sensitive".as_bytes());
            words.push(cs);
        } else if rb.len() >= 2 && rb[0] == b'-' {
            skip = heme_cli::next_value_words_bytes(&spec, rb);
            words.push(rt::clone_vec(&raw[i as usize]));
        } else {
            pos_items.push((i + 1, rt::clone_vec(&raw[i as usize])));
            words.push(rt::clone_vec(&raw[i as usize]));
        }
    }
    let mut o: Options = Options {
        task: Task::Run,
        query: Str::new(),
        path: Str::new(),
        raw_path: rt::OsPath::new(),
        has_file: false,
        limit: None,
        threads: MAX_JOBS,
        mode: heme_fuzzy::CaseMode::Smart,
        sort: true,
        score: false,
        color: ColorMode::Never,
        exact: false,
        read0: false,
        print0: false,
    };
    let m: heme_cli::Matches = match heme_cli::matches_bytes(spec, &words) {
        Ok(v) => v,
        Err(heme_cli::Usage { kind, message, .. }) => {
            if let heme_cli::UsageKind::Error(err) = &kind {
                if let Some(msg) = bad_utf8_error_message(err) {
                    return Err(RawFault::BadUtf8(msg));
                }
                return Err(RawFault::Usage);
            }
            validate_nonfile_positionals(
                has_prescanned_query_flag(&bfzf_spec(), &words),
                &pos_items,
            )?;
            if has_removed_short_flag(&bfzf_spec(), raw) {
                return Err(RawFault::Usage);
            }
            o.task = match kind {
                heme_cli::UsageKind::Version => Task::Version,
                heme_cli::UsageKind::Help(_) => Task::Help(message),
                _ => Task::Completion(message),
            };
            return Ok(o);
        }
    };
    let c: Cli = match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) {
        Ok(v) => v,
        Err(heme_cli::Usage { .. }) => return Err(RawFault::Usage),
    };
    let color_val: ColorMode = match color_of(&c.color) {
        Ok(v) => v,
        Err(Fault::Usage) => return Err(RawFault::Usage),
    };
    o.limit = c.limit;
    if let Some(n) = c.threads {
        if n == 0 || n > MAX_JOBS {
            return Err(RawFault::Usage);
        }
        o.threads = n;
    }
    o.mode = match heme_cli::last_of(
        &m,
        heme_cli::ROOT_CMD,
        &vec![Str::lit("ignore_case"), Str::lit("case_sensitive")],
    ) {
        Some(value) => {
            if value == "ignore_case" {
                heme_fuzzy::CaseMode::Insensitive
            } else {
                heme_fuzzy::CaseMode::Sensitive
            }
        }
        None => heme_fuzzy::CaseMode::Smart,
    };
    o.color = match heme_cli::last_of(
        &m,
        heme_cli::ROOT_CMD,
        &vec![Str::lit("highlight"), Str::lit("color")],
    ) {
        Some(value) => {
            if value == "highlight" {
                ColorMode::Always
            } else {
                color_val
            }
        }
        None => ColorMode::Never,
    };
    o.sort = !c.no_sort;
    o.score = c.score;
    o.exact = c.exact;
    o.read0 = c.read0;
    o.print0 = c.print0;
    let mut has_q_flag: bool = false;
    for h in m.hits.iter() {
        let f = m.spec.field(h.arg);
        if f == "limit" || f == "threads" {
            if let Some(lt) = &h.text
                && lt.starts_with("+")
            {
                return Err(RawFault::Usage);
            }
        } else if f == "query" || f == "filter" {
            o.query = match &h.text {
                Some(value) => rt::owned(&value),
                None => Str::new(),
            };
            has_q_flag = true;
        }
    }
    validate_nonfile_positionals(has_q_flag, &pos_items)?;
    let pos_nos: Vec<u64> = heme_cli::hit_arg_nos(&m, heme_cli::ROOT_CMD, "pos");
    let max_pos: u64 = if has_q_flag { 1 } else { 2 };
    if c.pos.len() as u64 > max_pos {
        return Err(RawFault::Usage);
    }
    if !has_q_flag && c.pos.len() >= 1 {
        o.query = decode_raw_utf8_bytes(
            if !pos_nos.is_empty() { pos_nos[0] } else { 1 },
            c.pos[0].path.view_of(),
        )?;
    }
    if c.pos.len() as u64 == max_pos {
        let file_op: heme_cli::RawOperand = c.pos[(max_pos - 1) as usize].clone();
        o.raw_path = file_op.path.clone();
        o.path = file_op.path.display_safe();
        o.has_file = !file_op.is_stdin();
    }
    Ok(o)
}

pub(crate) fn effective_path(o: &Options) -> OsPath {
    if o.raw_path.len() > 0 || o.path.is_empty() {
        o.raw_path.clone()
    } else {
        rt::OsPath::from_str(&o.path)
    }
}

/// Reads the named file (other than `-`) or standard input directly into one raw `Bytes` buffer
/// (preserving arbitrary non-UTF-8 candidate bytes and raw `OsPath` filenames cleanly).
pub(crate) fn read_all_bytes(o: &Options) -> Result<Bytes, IoError> {
    if o.has_file {
        let eff_path: OsPath = effective_path(o);
        let hint: u64 = match 'try_8: {
            let st: Stat = match rt::sys::fs::stat_follow_os(&eff_path) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(if st.len > 0 && st.len < 1_073_741_824 {
                st.len + rt::io::STDOUT_BUFFER_BYTES
            } else {
                4_096
            })
        } {
            Ok(v) => v,
            Err(IoError { .. }) => 4_096,
        };
        let mut b: Bytes = Bytes::with_capacity(hint as usize);
        rt::sys::fs::read_into_os(&eff_path, &mut b)?;
        Ok(b)
    } else {
        let size = rt::sys::stdin_size();
        let hint = if size > 0 && size < 1_073_741_824 {
            size + rt::io::STDOUT_BUFFER_BYTES
        } else {
            rt::io::STDOUT_BUFFER_BYTES
        };
        let mut b = Bytes::with_capacity(hint as usize);
        'try_9: {
            while (match rt::sys::stdio::read_in(&mut b) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            }) > 0
            {}
            Ok(())
        }
        .map_err(|e| e.with_path("<stdin>"))?;
        Ok(b)
    }
}

#[inline(always)]
pub(crate) fn hit_mlen(h: heme_fuzzy::ScanHit) -> u64 {
    h.len_cr >> 1u64
}

#[inline(always)]
pub(crate) fn hit_raw_end(h: heme_fuzzy::ScanHit) -> u64 {
    h.start
        .wrapping_add((h.len_cr >> 1u64))
        .wrapping_add((h.len_cr & 1))
}

#[inline(always)]
pub(crate) fn hit_match_end(h: heme_fuzzy::ScanHit) -> u64 {
    h.start.wrapping_add((h.len_cr >> 1u64))
}

/// Plain-data term descriptor pointing into `QueryPlan`'s flat byte buffers (no owned `str`, so
/// inner loops never trigger copies).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TermSpec {
    pub kind: heme_fuzzy::TermKind,
    pub negate: bool,
    pub fold: heme_fuzzy::CaseFold,
    /// True when ASCII matching rules hold for every record in the input buffer (matching
    /// `fuzzy`'s per-record `needs_unicode`, so nonmatching records cannot alter scoring).
    pub ascii_fast: bool,
    pub ascii_only: bool,
    pub has_sk: bool,
    pub trim_left: bool,
    pub trim_right: bool,
    pub off: u64,
    pub len: u64,
}

/// Half-open span `[start, start + len)` of OR-ed alternatives inside `QueryPlan.specs`.
/// Every group in `QueryPlan.groups` must match (`AND`), while within a group the first matching
/// alternative wins (`OR`, binding tighter than whitespace `AND` just like `fzf`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct GroupSpan {
    pub start: u64,
    pub len: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SkipByte {
    pub lo: u8,
    pub alpha: bool,
    pub is_first: bool,
}

/// Compiled query ready for zero-alloc scanning across candidate lines.
#[derive(Debug)]
pub(crate) struct QueryPlan {
    pub raw: Bytes,
    pub lo: Bytes,
    pub alpha: Bytes,
    pub specs: Vec<TermSpec>,
    pub groups: Vec<GroupSpan>,
    pub skip: Option<SkipByte>,
    pub single_fuzzy: bool,
    pub single_ascii: bool,
    pub single_anchor_ascii: bool,
    pub has_any_sk: bool,
    pub driver_score: bool,
    pub driver_sb: u8,
    pub driver_sf: u8,
    pub driver_gi: u64,
    pub impossible: bool,
}

pub(crate) fn probe_buf_state(text: &[u8], cur: u8) -> u8 {
    if cur != 0 {
        cur
    } else if rt::bytes::is_ascii(text) {
        1
    } else if buffer_has_sk_unicode(text) {
        3
    } else {
        2
    }
}

/// Checks whether a non-ASCII buffer holds `U+017F` (`ſ`, folds to `'s'`) or `U+212A` (`K`, folds
/// to `'k'`), the only two non-ASCII Unicode scalars that simple-case-fold to ASCII.
pub(crate) fn buffer_has_sk_unicode(text: &[u8]) -> bool {
    let long_s: [u8; 2] = [0xC5, 0xBF];
    if rt::bytes::find(text, 0, text.len() as u64, &long_s) < text.len() as u64 {
        return true;
    }
    let kelvin: [u8; 3] = [0xE2, 0x84, 0xAA];
    rt::bytes::find(text, 0, text.len() as u64, &kelvin) < text.len() as u64
}

/// Splits `query` into `fzf` `AND`-of-`OR` term groups using `fuzzy.next_query_token` and
/// `fuzzy.parse_query_token` so `\ ` stays inside a term as a literal space and term syntax is
/// read once. A standalone unescaped `|` joins its left and right neighbors into one `GroupSpan`
/// (`|` binds tighter than whitespace `AND`), while a leading, trailing, or immediately
/// consecutive `|` behaves like `fzf` (`| b` matches literal `|` and `b`; `a |` ignores the
/// dangling trailing bar; `a | | b` matches `(a OR '|') AND b`). Matching `fzf` 0.75.0,
/// discarding an empty-after-markers token (such as `^`, `!`, or `'`) keeps `pending_or` alive
/// while clearing `prev_bar`, so `a | ^ b` and `a | ^ | b` match `a OR b`, whereas `a | | b` and
/// `a | ^ | | b` match `(a OR '|') AND b`. `exact` is `--exact`.
pub(crate) fn parse_query_groups(
    query: &str,
    exact: bool,
) -> (Vec<heme_fuzzy::Term>, Vec<GroupSpan>) {
    let qmode: heme_fuzzy::QueryMode = if exact {
        heme_fuzzy::QueryMode::Exact
    } else {
        heme_fuzzy::QueryMode::Fuzzy
    };
    let mut terms: Vec<heme_fuzzy::Term> = Vec::new();
    let mut groups: Vec<GroupSpan> = Vec::new();
    let mut pending_or: bool = false;
    let mut prev_bar: bool = false;
    let mut at: u64 = 0;
    while let Some(tok) = heme_fuzzy::next_query_token(query, at) {
        at = tok.end;
        let is_bar: bool = !tok.has_escape
            && tok.end - tok.start == 1
            && query.as_bytes()[tok.start as usize] == b'|';
        if is_bar && !groups.is_empty() && !prev_bar {
            pending_or = true;
            prev_bar = true;
            continue;
        }
        prev_bar = false;
        let Some(term) = heme_fuzzy::parse_query_token(query, tok, qmode) else {
            continue;
        };
        let idx: u64 = terms.len() as u64;
        terms.push(term);
        if pending_or {
            let last: u64 = groups.len() as u64 - 1;
            groups[last as usize].len += 1;
            pending_or = false;
        } else {
            groups.push(GroupSpan { start: idx, len: 1 });
        }
    }
    (terms, groups)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BufProbe {
    Scan,
    Defer,
}

pub(crate) fn compile_query(
    needle: &str,
    mode: heme_fuzzy::CaseMode,
    sep: u8,
    text: &[u8],
    exact: bool,
) -> QueryPlan {
    compile_query_probe(needle, mode, sep, text, exact, BufProbe::Scan)
}

/// `Defer` skips scanning `text` (assuming `U+017F`/`U+212A` may exist) so workers probe chunks.
pub(crate) fn compile_query_probe(
    needle: &str,
    mode: heme_fuzzy::CaseMode,
    sep: u8,
    text: &[u8],
    exact: bool,
    probe: BufProbe,
) -> QueryPlan {
    let mut buf_state: u8 = if matches!(probe, BufProbe::Defer) {
        3
    } else {
        0
    };
    let nb_all = needle.as_bytes();
    if !nb_all.is_empty() && !rt::bytes::is_ascii(nb_all) {
        buf_state = probe_buf_state(text, buf_state);
    }
    let buf_ascii: bool = buf_state == 1;
    let (terms, groups) = parse_query_groups(needle, exact);
    let mut raw: Bytes = Bytes::with_capacity(needle.len());
    let mut lo: Bytes = Bytes::with_capacity(needle.len());
    let mut alpha: Bytes = Bytes::with_capacity(needle.len());
    let mut specs: Vec<TermSpec> = Vec::with_capacity(terms.len());
    let mut skip: Option<SkipByte> = None;
    let mut best_rank: u8 = 255;
    let mut sk_skip: Option<SkipByte> = None;
    let mut sk_rank: u8 = 255;
    let mut impossible: bool = false;
    let mut has_any_sk: bool = false;
    let mut pos_groups: u64 = 0;
    let mut driver_gi: u64 = u64::MAX;
    let mut driver_cost: i64 = 999;
    let mut driver_sb: u8 = 0;
    let mut driver_sf: u8 = 0;
    for gi in 0..groups.len() as u64 {
        let g: GroupSpan = groups[gi as usize];
        let singleton: bool = g.len == 1;
        let mut group_impossible: bool = g.len > 0;
        for ti in g.start..g.start + g.len {
            let kind: heme_fuzzy::TermKind = terms[ti as usize].kind;
            let negate: bool = terms[ti as usize].negate;
            let ttext = terms[ti as usize].text.as_bytes();
            let fold: heme_fuzzy::CaseFold = heme_fuzzy::fold_of(mode, ttext);
            let is_fold: bool = matches!(fold, heme_fuzzy::CaseFold::Fold);
            let ascii: bool = rt::bytes::is_ascii(ttext);
            let has_sk: bool = ascii && is_fold && heme_fuzzy::has_ascii_sk(ttext);
            if has_sk {
                has_any_sk = true;
            }
            let ascii_fast: bool = ascii && (!has_sk || buf_state == 1);
            if !(!negate && buf_ascii && !ascii && heme_fuzzy::requires_non_ascii(ttext, fold)) {
                group_impossible = false;
            }
            let is_anc: bool = matches!(kind, heme_fuzzy::TermKind::Prefix)
                || matches!(kind, heme_fuzzy::TermKind::Suffix)
                || matches!(kind, heme_fuzzy::TermKind::Exact);
            let allow_skip: bool = singleton && !negate && !(groups.len() == 1 && ascii && is_anc);
            let mut t_sb: u8 = 0;
            let mut t_sf: u8 = 0;
            let mut t_rank: u8 = 255;
            let mut has_sep_cr: bool = false;
            let off: u64 = raw.len() as u64;
            let mut k: u64 = 0;
            while k < ttext.len() as u64 {
                let b: u8 = ttext[k as usize];
                if b < 128 {
                    let w: u8 = if is_fold { b.to_ascii_lowercase() } else { b };
                    let is_a: bool = is_fold && rt::text::is_ascii_lower(w);
                    rt::push_byte(&mut raw, b);
                    rt::push_byte(&mut lo, w);
                    rt::push_byte(&mut alpha, if is_a { 1 } else { 0 });
                    if b == sep || (sep == b'\n' && b == b'\r') {
                        has_sep_cr = true;
                    }
                    if allow_skip && w != sep && !(sep == b'\n' && w == b'\r') {
                        let r: u8 = heme_fuzzy::byte_skip_rank(w, fold);
                        if r <= 23 {
                            if is_a && (w == b's' || w == b'k') {
                                if matches!(sk_skip, None) || r < sk_rank {
                                    sk_skip = Some(SkipByte {
                                        lo: w,
                                        alpha: is_a,
                                        is_first: ti == 0 && k == 0,
                                    });
                                    sk_rank = r;
                                }
                            } else {
                                if matches!(skip, None) || r < best_rank {
                                    skip = Some(SkipByte {
                                        lo: w,
                                        alpha: is_a,
                                        is_first: ti == 0 && k == 0,
                                    });
                                    best_rank = r;
                                }
                                if r < t_rank {
                                    t_sb = w;
                                    t_sf = 1
                                        | (if is_a { 2 } else { 0 })
                                        | (if k == 0 { 4 } else { 0 });
                                    t_rank = r;
                                }
                            }
                        }
                    }
                    k += 1;
                } else {
                    let width: u64 = rt::text::scalar_len(b);
                    let end_s: u64 = if k + width <= ttext.len() as u64 {
                        k + width
                    } else {
                        ttext.len() as u64
                    };
                    let can_skip: bool =
                        allow_skip && (!is_fold || !heme_fuzzy::non_ascii_folds(ttext, k));
                    for j in k..end_s {
                        let bj: u8 = ttext[j as usize];
                        rt::push_byte(&mut raw, bj);
                        rt::push_byte(&mut lo, bj);
                        rt::push_byte(&mut alpha, 0);
                        if can_skip && bj != sep {
                            let r: u8 =
                                heme_fuzzy::byte_skip_rank(bj, heme_fuzzy::CaseFold::Sensitive);
                            if matches!(skip, None) || r < best_rank {
                                skip = Some(SkipByte {
                                    lo: bj,
                                    alpha: false,
                                    is_first: ti == 0 && j == 0,
                                });
                                best_rank = r;
                            }
                        }
                    }
                    k = end_s;
                }
            }
            let trim_left: bool = (matches!(kind, heme_fuzzy::TermKind::Prefix)
                || matches!(kind, heme_fuzzy::TermKind::Whole))
                && !ttext.is_empty()
                && matches!(ws_width_at(ttext, 0, ttext.len() as u64), None);
            let trim_right: bool = (matches!(kind, heme_fuzzy::TermKind::Suffix)
                || matches!(kind, heme_fuzzy::TermKind::Whole))
                && !ttext.is_empty()
                && matches!(ws_width_before(ttext, 0, ttext.len() as u64), None);
            if singleton
                && !negate
                && ascii
                && !ttext.is_empty()
                && groups.len() >= 2
                && (matches!(kind, heme_fuzzy::TermKind::Fuzzy)
                    || (is_anc
                        && ttext.len() <= 64
                        && (!matches!(kind, heme_fuzzy::TermKind::Exact) || !has_sep_cr)))
            {
                let cost: i64 = (if t_rank <= 23 { t_rank as i64 } else { 40 })
                    - (if is_anc && ttext.len() >= 2 { 20 } else { 0 })
                    - (ttext.len() as u64).min(8) as i64;
                if cost < driver_cost {
                    driver_cost = cost;
                    driver_gi = gi;
                    driver_sb = t_sb;
                    driver_sf = t_sf | (if ascii_fast { 8 } else { 0 });
                }
            }
            specs.push(TermSpec {
                kind,
                negate,
                fold,
                ascii_fast,
                ascii_only: ascii,
                has_sk,
                trim_left,
                trim_right,
                off,
                len: ttext.len() as u64,
            });
        }
        if g.len > 1 || (g.len == 1 && !specs[g.start as usize].negate) {
            pos_groups += 1;
        }
        if group_impossible {
            impossible = true;
        }
    }
    let single_fuzzy: bool = groups.len() == 1
        && specs.len() == 1
        && !specs[0].negate
        && matches!(specs[0].kind, heme_fuzzy::TermKind::Fuzzy);
    let single_ascii: bool = single_fuzzy && specs[0].ascii_only;
    let mut single_anchor_ascii: bool = groups.len() == 1
        && specs.len() == 1
        && !specs[0].negate
        && specs[0].ascii_only
        && specs[0].len >= 1
        && specs[0].len <= 64
        && (matches!(specs[0].kind, heme_fuzzy::TermKind::Prefix)
            || matches!(specs[0].kind, heme_fuzzy::TermKind::Suffix)
            || matches!(specs[0].kind, heme_fuzzy::TermKind::Exact));
    if single_anchor_ascii && matches!(specs[0].kind, heme_fuzzy::TermKind::Exact) {
        let rv = &raw[..];
        for k in 0..rv.len() as u64 {
            let b: u8 = rv[k as usize];
            if b == sep || (sep == b'\n' && b == b'\r') {
                single_anchor_ascii = false;
                break;
            }
        }
        if single_anchor_ascii && specs[0].has_sk && !specs[0].ascii_fast {
            buf_state = probe_buf_state(text, buf_state);
            if buf_state != 3 {
                specs[0].ascii_fast = true;
            }
        }
    }
    if driver_gi != u64::MAX {
        let dti: u64 = groups[driver_gi as usize].start;
        if matches!(specs[dti as usize].kind, heme_fuzzy::TermKind::Exact)
            && specs[dti as usize].has_sk
            && !specs[dti as usize].ascii_fast
        {
            buf_state = probe_buf_state(text, buf_state);
            if buf_state != 3 {
                specs[dti as usize].ascii_fast = true;
                driver_sf |= 8;
            } else {
                driver_gi = u64::MAX;
            }
        }
    }
    let driver_score: bool = driver_gi != u64::MAX
        && (!matches!(
            specs[groups[driver_gi as usize].start as usize].kind,
            heme_fuzzy::TermKind::Fuzzy
        ) || pos_groups <= 1);
    if !single_anchor_ascii
        && let Some(skc) = sk_skip
        && sk_rank < best_rank
    {
        buf_state = probe_buf_state(text, buf_state);
        if buf_state != 3 {
            skip = Some(skc);
            best_rank = sk_rank;
        }
    }
    if buf_state == 1 && single_ascii {
        specs[0].ascii_fast = true;
    }
    if single_ascii && best_rank > 23 {
        skip = None;
    }
    if single_anchor_ascii {
        skip = None;
    }
    QueryPlan {
        raw,
        lo,
        alpha,
        specs,
        groups,
        skip,
        single_fuzzy,
        single_ascii,
        single_anchor_ascii,
        has_any_sk,
        driver_score,
        driver_sb,
        driver_sf,
        driver_gi,
        impossible,
    }
}

/// End offset of candidate `text[start..at]`, dropping the single `\r` right before a `\n`.
#[inline]
pub(crate) fn line_end(text: &[u8], start: u64, at: u64, sep: u8) -> u64 {
    if at < text.len() as u64 && sep == b'\n' && at > start && text[(at - 1) as usize] == b'\r' {
        at - 1
    } else {
        at
    }
}

#[inline]
pub(crate) fn anchor_of(kind: heme_fuzzy::TermKind) -> heme_fuzzy::Anchor {
    match kind {
        heme_fuzzy::TermKind::Whole => heme_fuzzy::Anchor::Whole,
        heme_fuzzy::TermKind::Boundary => heme_fuzzy::Anchor::Boundary,
        heme_fuzzy::TermKind::Prefix => heme_fuzzy::Anchor::Prefix,
        heme_fuzzy::TermKind::Suffix => heme_fuzzy::Anchor::Suffix,
        _ => heme_fuzzy::Anchor::Exact,
    }
}

/// Pre-lowered ASCII SIMD byte subsequence check directly over `hay[from..to]`.
#[inline]
pub(crate) fn has_subseq_range(
    lo: &[u8],
    alpha: &[u8],
    off: u64,
    k0: u64,
    n: u64,
    hay: &[u8],
    from: u64,
    to: u64,
) -> bool {
    if n - k0 > to - from {
        return false;
    }
    let mut at: u64 = from;
    for k in k0..n {
        let w: u8 = lo[(off + k) as usize];
        let p: u64 = if alpha[(off + k) as usize] != 0 {
            rt::bytes::find_byte2(hay, at, to, w, w ^ 32)
        } else {
            rt::bytes::find_byte(hay, at, to, w)
        };
        if p >= to || to - p < n - k {
            return false;
        }
        at = p + 1;
    }
    true
}

/// Prepares one self-contained `AnchorSlot` per spec when `plan` contains any anchored term
/// (returns empty with zero allocations for fuzzy-only queries).
pub(crate) fn prepare_anchor_slots(plan: &QueryPlan) -> Vec<heme_fuzzy::AnchorSlot> {
    let specs = &plan.specs[..];
    let mut has_anchored: bool = false;
    for i in 0..specs.len() as u64 {
        if !matches!(specs[i as usize].kind, heme_fuzzy::TermKind::Fuzzy) {
            has_anchored = true;
            break;
        }
    }
    if !has_anchored {
        return Vec::new();
    }
    let raw_n = &plan.raw[..];
    let mut slots: Vec<heme_fuzzy::AnchorSlot> = Vec::with_capacity(specs.len());
    for i in 0..specs.len() as u64 {
        let s: TermSpec = specs[i as usize];
        let tn = if matches!(s.kind, heme_fuzzy::TermKind::Fuzzy) {
            &raw_n[..0]
        } else {
            &raw_n[s.off as usize..(s.off + s.len) as usize]
        };
        slots.push(heme_fuzzy::AnchorSlot::new(tn, s.fold));
    }
    slots
}

/// ASCII subset of Unicode `White_Space` (including `\v`, which `std.text.is_ascii_space` omits).
#[inline]
pub(crate) fn is_ascii_ws(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

/// Byte width of a Unicode `White_Space` scalar starting at `bytes[at]` inside `bytes[..limit]`,
/// or `None` for non-whitespace or invalid UTF-8.
#[inline]
pub(crate) fn ws_width_at(bytes: &[u8], at: u64, limit: u64) -> Option<u64> {
    if at >= limit {
        return None;
    }
    let b: u8 = bytes[at as usize];
    if b < 128 {
        return if is_ascii_ws(b) { Some(1) } else { None };
    }
    match 'try_20: {
        let d: Decoded = match rt::bytes::decode_utf8_at(bytes, at) {
            Ok(v) => v,
            Err(e) => break 'try_20 Err(e),
        };
        Ok(if d.len <= limit - at && rt::text::is_whitespace(d.c) {
            Some(d.len)
        } else {
            None
        })
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => None,
    }
}

/// Byte width of a Unicode `White_Space` scalar ending at `bytes[hi]` inside `bytes[lo..hi]`,
/// or `None` for non-whitespace or invalid UTF-8.
#[inline]
pub(crate) fn ws_width_before(bytes: &[u8], lo: u64, hi: u64) -> Option<u64> {
    if hi <= lo {
        return None;
    }
    let last: u8 = bytes[(hi - 1) as usize];
    if last < 128 {
        return if is_ascii_ws(last) { Some(1) } else { None };
    }
    if (last & 0xC0) != 0x80 {
        return None;
    }
    let mut start: u64 = hi - 1;
    let mut back: u64 = 0;
    while start > lo && back < 3 && (bytes[start as usize] & 0xC0) == 0x80 {
        start -= 1;
        back += 1;
    }
    match 'try_22: {
        let d: Decoded = match rt::bytes::decode_utf8_at(bytes, start) {
            Ok(v) => v,
            Err(e) => break 'try_22 Err(e),
        };
        Ok(if start + d.len == hi && rt::text::is_whitespace(d.c) {
            Some(d.len)
        } else {
            None
        })
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => None,
    }
}

/// Byte window `[lo, hi)` inside `line` tested for an anchored term, trimming leading Unicode
/// `White_Space` for `Prefix`/`Whole` and trailing Unicode `White_Space` for `Suffix`/`Whole`
/// unless the term itself starts or ends with whitespace (matching `fzf 0.75.0`).
#[inline]
pub(crate) fn anchor_window(s: TermSpec, line: &[u8]) -> (u64, u64) {
    let mut lo: u64 = 0;
    let mut hi: u64 = line.len() as u64;
    if s.trim_left {
        while let Some(w) = ws_width_at(line, lo, hi) {
            lo += w;
        }
    }
    if s.trim_right {
        while let Some(w) = ws_width_before(line, lo, hi) {
            hi -= w;
        }
    }
    (lo, hi)
}

#[inline]
pub(crate) fn match_anchor_span(
    m: &mut heme_fuzzy::Matcher,
    s: TermSpec,
    slot: &heme_fuzzy::AnchorSlot,
    line: &[u8],
) -> Option<heme_fuzzy::ByteSpan> {
    let (wlo, whi) = anchor_window(s, line);
    let sub = &line[wlo as usize..whi as usize];
    let sp: heme_fuzzy::ByteSpan = m.anchored_span(slot, sub, anchor_of(s.kind))?;
    Some(heme_fuzzy::ByteSpan {
        start: wlo + sp.start,
        end: wlo + sp.end,
    })
}

#[inline]
pub(crate) fn term_matches_raw(
    m: &mut heme_fuzzy::Matcher,
    s: TermSpec,
    slots: &[heme_fuzzy::AnchorSlot],
    ti: u64,
    raw_n: &[u8],
    lo: &[u8],
    alpha: &[u8],
    raw: &[u8],
    start: u64,
    end: u64,
) -> bool {
    let line = &raw[start as usize..end as usize];
    match s.kind {
        heme_fuzzy::TermKind::Fuzzy => {
            if s.ascii_fast {
                has_subseq_range(lo, alpha, s.off, 0, s.len, raw, start, end)
            } else {
                heme_fuzzy::is_subseq(
                    &raw_n[s.off as usize..(s.off + s.len) as usize],
                    line,
                    s.fold,
                )
            }
        }
        _ => matches!(match_anchor_span(m, s, &slots[ti as usize], line), Some(_)),
    }
}

#[inline]
pub(crate) fn term_score_one(
    m: &mut heme_fuzzy::Matcher,
    s: TermSpec,
    slots: &[heme_fuzzy::AnchorSlot],
    ti: u64,
    raw_n: &[u8],
    lo: &[u8],
    alpha: &[u8],
    raw: &[u8],
    start: u64,
    end: u64,
    need_score: bool,
) -> Option<i64> {
    if s.negate || !need_score {
        let raw_hit: bool = term_matches_raw(m, s, slots, ti, raw_n, lo, alpha, raw, start, end);
        let ok: bool = if s.negate { !raw_hit } else { raw_hit };
        return if ok { Some(0) } else { None };
    }
    let line = &raw[start as usize..end as usize];
    match s.kind {
        heme_fuzzy::TermKind::Fuzzy => {
            let tn = &raw_n[s.off as usize..(s.off + s.len) as usize];
            if s.ascii_only && end - start < 64 && raw.len() >= 64 && start <= raw.len() as u64 - 64
            {
                m.score_ascii_window(tn, raw, start, end, s.fold, heme_fuzzy::MatchGoal::Score)
            } else {
                m.score_only_folded(tn, line, s.fold)
            }
        }
        _ => {
            let (wlo, whi) = anchor_window(s, line);
            m.anchored_score(
                &slots[ti as usize],
                &line[wlo as usize..whi as usize],
                anchor_of(s.kind),
            )
        }
    }
}

pub(crate) fn prepare_matchers(
    specs: &[TermSpec],
    mode: heme_fuzzy::CaseMode,
) -> Vec<heme_fuzzy::Matcher> {
    if specs.len() <= 1 || specs.len() > 16 {
        return Vec::new();
    }
    let mut nf: u64 = 0;
    for &s in specs.iter() {
        if matches!(s.kind, heme_fuzzy::TermKind::Fuzzy) {
            nf += 1;
        }
    }
    if nf < 2 {
        return Vec::new();
    }
    let mut out: Vec<heme_fuzzy::Matcher> = Vec::with_capacity(specs.len());
    for _ in 0u64..specs.len() as u64 {
        out.push(heme_fuzzy::Matcher::new(mode));
    }
    out
}

#[inline(always)]
pub(crate) fn win_mask64(v0: U8x32, v1: U8x32, v0l: U8x32, v1l: U8x32, w: u8, is_a: bool) -> u64 {
    if is_a {
        v0l.eq(U8x32::splat(w)).bitmask() as u64
            | ((v1l.eq(U8x32::splat(w)).bitmask() as u64) << 32u64)
    } else {
        v0.eq(U8x32::splat(w)).bitmask() as u64
            | ((v1.eq(U8x32::splat(w)).bitmask() as u64) << 32u64)
    }
}

#[inline(always)]
pub(crate) fn win_term_64(
    v0: U8x32,
    v1: U8x32,
    v0l: U8x32,
    v1l: U8x32,
    valid: u64,
    lo: &[u8],
    alpha: &[u8],
    raw: &[u8],
    start: u64,
    s: TermSpec,
) -> bool {
    let n: u64 = s.len;
    let off: u64 = s.off;
    if matches!(s.kind, heme_fuzzy::TermKind::Fuzzy) {
        let mut rem: u64 = valid;
        for k in 0u64..n {
            let hits: u64 = rem
                & win_mask64(
                    v0,
                    v1,
                    v0l,
                    v1l,
                    lo[off.wrapping_add(k) as usize],
                    alpha[off.wrapping_add(k) as usize] != 0,
                );
            if hits == 0 {
                return false;
            }
            let hi: u64 = (hits.trailing_zeros() as u64).wrapping_add(1);
            if hi >= 64 {
                if k.wrapping_add(1) < n {
                    return false;
                }
            } else {
                rem = valid & u64::MAX.wrapping_shl(hi as u32);
            }
        }
        return true;
    }
    let m0: u64 = win_mask64(v0, v1, v0l, v1l, lo[off as usize], alpha[off as usize] != 0) & valid;
    if m0 == 0 {
        return false;
    }
    let mut cands: u64 = if n == 1 {
        m0
    } else {
        m0 & (win_mask64(
            v0,
            v1,
            v0l,
            v1l,
            lo[off.wrapping_add(n).wrapping_sub(1) as usize],
            alpha[off.wrapping_add(n).wrapping_sub(1) as usize] != 0,
        ) & valid)
            .wrapping_shr(n.wrapping_sub(1) as u32)
    };
    while cands != 0 {
        let at: u64 = cands.trailing_zeros() as u64;
        cands &= cands.wrapping_sub(1);
        let mut ok: bool = true;
        for k in 1u64..(if n > 1 { n.wrapping_sub(1) } else { 1 }) {
            let b: u8 = raw[start.wrapping_add(at).wrapping_add(k) as usize];
            if (if alpha[off.wrapping_add(k) as usize] != 0 {
                b | 32
            } else {
                b
            }) != lo[off.wrapping_add(k) as usize]
            {
                ok = false;
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}

/// Returns `0` rejected, `1` passed with non-ASCII in `0..width` (under `has_any_sk`), `2` passed ASCII-clean.
#[inline]
pub(crate) fn screen_compiled_64(
    groups: &[GroupSpan],
    specs: &[TermSpec],
    lo: &[u8],
    alpha: &[u8],
    raw: &[u8],
    start: u64,
    width: u64,
    skip_gi: u64,
    has_any_sk: bool,
) -> u8 {
    let w0_: &[_; 64] = rt::window(raw, start);
    let v0 = U8x32::load(w0_, 0);
    let v1 = U8x32::load(w0_, 32);
    let valid: u64 = 1u64.wrapping_shl(width as u32).wrapping_sub(1);
    let v0l = v0 | U8x32::splat(32u8);
    let v1l = v1 | U8x32::splat(32u8);
    let non_ascii: bool = has_any_sk
        && (v0 | v1).ge(U8x32::splat(128u8)).any()
        && (((v0.ge(U8x32::splat(128u8)).bitmask() as u64
            | ((v1.ge(U8x32::splat(128u8)).bitmask() as u64) << 32u64))
            & valid)
            != 0);
    for gi in 0u64..groups.len() as u64 {
        if gi == skip_gi {
            continue;
        }
        let g: GroupSpan = groups[gi as usize];
        if g.len == 1 {
            let s: TermSpec = specs[g.start as usize];
            if !s.ascii_only
                || s.len == 0
                || !(matches!(s.kind, heme_fuzzy::TermKind::Fuzzy)
                    || matches!(s.kind, heme_fuzzy::TermKind::Exact))
            {
                continue;
            }
            if s.negate {
                if matches!(s.kind, heme_fuzzy::TermKind::Exact)
                    && s.len <= width
                    && win_term_64(v0, v1, v0l, v1l, valid, lo, alpha, raw, start, s)
                {
                    return 0;
                }
            } else if s.len > width
                || (!(s.has_sk && non_ascii)
                    && !win_term_64(v0, v1, v0l, v1l, valid, lo, alpha, raw, start, s))
            {
                return 0;
            }
        } else {
            let mut all_chk: bool = true;
            let mut any_ok: bool = false;
            for ti in g.start..g.start.wrapping_add(g.len) {
                let s: TermSpec = specs[ti as usize];
                if s.negate
                    || !s.ascii_only
                    || s.len == 0
                    || !(matches!(s.kind, heme_fuzzy::TermKind::Fuzzy)
                        || matches!(s.kind, heme_fuzzy::TermKind::Exact))
                {
                    all_chk = false;
                    break;
                }
                if s.len <= width
                    && ((s.has_sk && non_ascii)
                        || win_term_64(v0, v1, v0l, v1l, valid, lo, alpha, raw, start, s))
                {
                    any_ok = true;
                    break;
                }
            }
            if all_chk && !any_ok {
                return 0;
            }
        }
    }
    if non_ascii { 1 } else { 2 }
}

/// Scores `raw[start..end]` against compiled `AND`-of-`OR` `groups` without redundant forward scans.
pub(crate) fn score_compiled(
    m: &mut heme_fuzzy::Matcher,
    ms: &mut Vec<heme_fuzzy::Matcher>,
    groups: &[GroupSpan],
    specs: &[TermSpec],
    slots: &[heme_fuzzy::AnchorSlot],
    raw_n: &[u8],
    lo: &[u8],
    alpha: &[u8],
    raw: &[u8],
    start: u64,
    end: u64,
    need_score: bool,
    skip_gi: u64,
    has_any_sk: bool,
) -> Option<i64> {
    let scr: u8 = if end - start < 64 && raw.len() >= 64 && start <= raw.len() as u64 - 64 {
        screen_compiled_64(
            groups,
            specs,
            lo,
            alpha,
            raw,
            start,
            end - start,
            skip_gi,
            has_any_sk,
        )
    } else {
        0xFF
    };
    if scr == 0 {
        return None;
    }
    for gi in 0..groups.len() as u64 {
        let g: GroupSpan = groups[gi as usize];
        if gi == skip_gi || g.len != 1 || !specs[g.start as usize].negate {
            continue;
        }
        let s: TermSpec = specs[g.start as usize];
        if scr != 0xFF
            && matches!(s.kind, heme_fuzzy::TermKind::Exact)
            && s.ascii_only
            && s.len > 0
            && (!s.has_sk || scr == 2)
        {
            continue;
        }
        if term_matches_raw(m, s, slots, g.start, raw_n, lo, alpha, raw, start, end) {
            return None;
        }
    }
    let mut total: i64 = 0;
    for gi in 0..groups.len() as u64 {
        let g: GroupSpan = groups[gi as usize];
        if gi == skip_gi || (g.len == 1 && specs[g.start as usize].negate) {
            continue;
        }
        if g.len == 1 && !need_score && scr != 0xFF {
            let s: TermSpec = specs[g.start as usize];
            if s.ascii_only
                && s.len > 0
                && (matches!(s.kind, heme_fuzzy::TermKind::Fuzzy)
                    || matches!(s.kind, heme_fuzzy::TermKind::Exact))
                && (!s.has_sk || scr == 2)
            {
                continue;
            }
        }
        let mut matched_group: bool = false;
        for k in 0..g.len {
            let ti: u64 = g.start + k;
            let sc_opt: Option<i64> = if ti < ms.len() as u64
                && need_score
                && !specs[ti as usize].negate
                && matches!(specs[ti as usize].kind, heme_fuzzy::TermKind::Fuzzy)
            {
                term_score_one(
                    &mut ms[ti as usize],
                    specs[ti as usize],
                    slots,
                    ti,
                    raw_n,
                    lo,
                    alpha,
                    raw,
                    start,
                    end,
                    true,
                )
            } else {
                term_score_one(
                    m,
                    specs[ti as usize],
                    slots,
                    ti,
                    raw_n,
                    lo,
                    alpha,
                    raw,
                    start,
                    end,
                    need_score,
                )
            };
            if let Some(sc) = sc_opt {
                total += sc;
                matched_group = true;
                break;
            }
        }
        if !matched_group {
            return None;
        }
    }
    Some(total)
}

/// Whether `a` ranks strictly worse than `b` (`score desc`, then match `len asc`, then `start asc`).
#[inline]
pub(crate) fn hit_worse(a: heme_fuzzy::ScanHit, b: heme_fuzzy::ScanHit) -> bool {
    if a.score != b.score {
        return a.score < b.score;
    }
    let la: u64 = hit_mlen(a);
    let lb: u64 = hit_mlen(b);
    if la != lb {
        return la > lb;
    }
    a.start > b.start
}

/// Inserts `h` into a bounded binary heap of size `<= cap` whose root `hits[0]` is the worst
/// kept `Hit`.
pub(crate) fn push_top_k(hits: &mut Vec<heme_fuzzy::ScanHit>, cap: u64, h: heme_fuzzy::ScanHit) {
    let len: u64 = hits.len() as u64;
    if len < cap {
        hits.push(h);
        let mut i: u64 = len;
        while i > 0 {
            let p: u64 = (i - 1) >> 1;
            if hit_worse(hits[i as usize], hits[p as usize]) {
                hits.swap(p as usize, i as usize);
                i = p;
            } else {
                break;
            }
        }
        return;
    }
    if !hit_worse(hits[0], h) {
        return;
    }
    hits[0] = h;
    let mut i: u64 = 0;
    loop {
        let l: u64 = (i << 1) + 1;
        if l >= cap {
            break;
        }
        let r: u64 = l + 1;
        let worst_child: u64 = if r < cap && hit_worse(hits[r as usize], hits[l as usize]) {
            r
        } else {
            l
        };
        if hit_worse(hits[worst_child as usize], hits[i as usize]) {
            hits.swap(i as usize, worst_child as usize);
            i = worst_child;
        } else {
            break;
        }
    }
}

/// Paints the scalars of `line` that hold any of `positions` green: a match covering a multibyte
/// scalar paints that whole scalar, so no ANSI pair ever sits inside a character.
pub(crate) fn paint(out: &mut Bytes, line: &[u8], positions: &[u64]) {
    if positions.is_empty() {
        rt::push_bytes(out, line);
        return;
    }
    let mut at: u64 = 0;
    let mut seg: u64 = 0;
    let mut k: u64 = 0;
    let mut on: bool = false;
    while at < line.len() as u64 {
        if !on
            && k < positions.len() as u64
            && positions[k as usize] > at
            && positions[k as usize] < line.len() as u64
            && line[positions[k as usize] as usize] < 128
        {
            at = positions[k as usize];
        }
        let b: u8 = line[at as usize];
        let width: u64 = if b < 128 {
            1
        } else {
            match rt::bytes::utf8_step(line, at) {
                Ok(v) => v,
                Err(Malformed { .. }) => 1,
            }
        };
        let end: u64 = if at + width < line.len() as u64 {
            at + width
        } else {
            line.len() as u64
        };
        let mut hit: bool = false;
        while k < positions.len() as u64 && positions[k as usize] < end {
            hit = true;
            k += 1;
        }
        if hit != on {
            if at > seg {
                rt::push_bytes(out, &line[seg as usize..at as usize]);
            }
            rt::push_bytes(out, (if hit { "\x1b[1;32m" } else { "\x1b[0m" }).as_bytes());
            on = hit;
            seg = at;
        }
        at = end;
        if !on && k >= positions.len() as u64 {
            break;
        }
    }
    if seg < line.len() as u64 {
        rt::push_bytes(out, &line[seg as usize..line.len()]);
    }
    if on {
        rt::push_bytes(out, "\x1b[0m".as_bytes());
    }
}

/// Appends `start..end` to `out`.
pub(crate) fn push_span(out: &mut Vec<u64>, start: u64, end: u64) {
    for p in start..end {
        out.push(p);
    }
}

/// Fills `out` with sorted, unique byte positions across the winning positive alternative of each group.
pub(crate) fn fill_paint_positions(
    m: &mut heme_fuzzy::Matcher,
    groups: &[GroupSpan],
    specs: &[TermSpec],
    slots: &[heme_fuzzy::AnchorSlot],
    raw_n: &[u8],
    line: &[u8],
    out: &mut Vec<u64>,
) {
    out.clear();
    let mut hits: u64 = 0;
    for gi in 0..groups.len() as u64 {
        let g: GroupSpan = groups[gi as usize];
        for k in 0..g.len {
            let ti: u64 = g.start + k;
            let s: TermSpec = specs[ti as usize];
            if s.negate {
                let raw_hit: bool = match s.kind {
                    heme_fuzzy::TermKind::Fuzzy => heme_fuzzy::is_subseq(
                        &raw_n[s.off as usize..(s.off + s.len) as usize],
                        line,
                        s.fold,
                    ),
                    _ => matches!(match_anchor_span(m, s, &slots[ti as usize], line), Some(_)),
                };
                if !raw_hit {
                    break;
                }
                continue;
            }
            let matched: bool = match s.kind {
                heme_fuzzy::TermKind::Fuzzy => matches!(
                    m.match_indices_folded_into(
                        &raw_n[s.off as usize..(s.off + s.len) as usize],
                        line,
                        s.fold,
                        out
                    ),
                    Some(_)
                ),
                _ => {
                    if let Some(sp) = match_anchor_span(m, s, &slots[ti as usize], line) {
                        push_span(out, sp.start, sp.end);
                        true
                    } else {
                        false
                    }
                }
            };
            if matched {
                hits += 1;
                break;
            }
        }
    }
    if hits > 1 && out.len() > 1 {
        rt::vec_::sort_unstable(out);
        let mut w: u64 = 1;
        for r in 1..out.len() as u64 {
            let v: u64 = out[r as usize];
            if v != out[(w - 1) as usize] {
                out[w as usize] = v;
                w += 1;
            }
        }
        out.truncate(w as usize);
    }
}

/// One kept line, with its score and, when asked, its highlight, then the output terminator.
/// `match_line` drops any trailing `\r` right before `\n` for anchor/highlight positions while
/// `raw_line` preserves the original candidate bytes verbatim on output.
pub(crate) fn emit_compiled(
    out: &mut Bytes,
    o: &Options,
    m: &mut heme_fuzzy::Matcher,
    groups: &[GroupSpan],
    specs: &[TermSpec],
    slots: &[heme_fuzzy::AnchorSlot],
    raw_n: &[u8],
    raw_line: &[u8],
    match_line: &[u8],
    score: i64,
    pos_buf: &mut Vec<u64>,
) {
    if o.score {
        push_score_tab(out, score);
    }
    if matches!(o.color, ColorMode::Always) && !groups.is_empty() {
        if groups.len() == 1
            && specs.len() == 1
            && !specs[0].negate
            && matches!(specs[0].kind, heme_fuzzy::TermKind::Fuzzy)
        {
            pos_buf.clear();
            let _ = m.match_indices_folded_into(raw_n, match_line, specs[0].fold, pos_buf);
        } else {
            fill_paint_positions(m, groups, specs, slots, raw_n, match_line, pos_buf);
        }
        paint(out, raw_line, pos_buf);
    } else {
        rt::push_bytes(out, raw_line);
    }
    rt::push_byte(out, if o.print0 { 0 } else { b'\n' });
}

pub(crate) fn write_stdout_checked(bytes: &[u8]) -> Result<(), IoError> {
    if !rt::sys::stdio::write_out_or_broken_pipe(bytes)? {
        return Err(rt::sys::io_of(libc::EPIPE, "<stdout>"));
    };
    Ok(())
}

#[inline]
pub(crate) fn flush_if_full(out: &mut Bytes, stream: bool) -> Result<(), IoError> {
    if stream && out.len() as u64 >= rt::io::STDOUT_BUFFER_BYTES {
        write_stdout_checked(out)?;
        out.clear();
    };
    Ok(())
}

/// Records one matched candidate `text[start..raw_end]` (with match end `match_end`) into `hits`
/// (when sorting) or streams it to `out` (when `--no-sort`), returning `true` when `--no-sort`
/// reached `limit`.
#[inline]
pub(crate) fn record_hit(
    text: &[u8],
    start: u64,
    raw_end: u64,
    match_end: u64,
    score: i64,
    o: &Options,
    limit: Option<u64>,
    do_sort: bool,
    use_heap: bool,
    plain_emit: bool,
    term_byte: u8,
    stream: bool,
    groups: &[GroupSpan],
    specs: &[TermSpec],
    slots: &[heme_fuzzy::AnchorSlot],
    raw_n: &[u8],
    m: &mut heme_fuzzy::Matcher,
    hits: &mut Vec<heme_fuzzy::ScanHit>,
    out: &mut Bytes,
    pos_buf: &mut Vec<u64>,
    count: &mut u64,
) -> Result<bool, IoError> {
    *count += 1;
    if matches!(limit, Some(0)) {
        return Ok(true);
    }
    if do_sort {
        let h: heme_fuzzy::ScanHit = heme_fuzzy::ScanHit {
            start,
            len_cr: ((match_end - start) << 1u64) | (if raw_end != match_end { 1 } else { 0 }),
            score,
        };
        if use_heap {
            if let Some(lim) = limit
                && ((hits.len() as u64) < lim || score >= hits[0].score)
            {
                push_top_k(hits, lim, h);
            }
        } else {
            hits.push(h);
        }
        return Ok(false);
    }
    if plain_emit {
        rt::push_bytes(out, &text[start as usize..raw_end as usize]);
        rt::push_byte(out, term_byte);
    } else {
        emit_compiled(
            out,
            o,
            m,
            groups,
            specs,
            slots,
            raw_n,
            &text[start as usize..raw_end as usize],
            &text[start as usize..match_end as usize],
            score,
            pos_buf,
        );
    }
    flush_if_full(out, stream)?;
    match limit {
        Some(lim) => Ok(*count >= lim),
        None => Ok(false),
    }
}

/// Consume a half-open span of whole records. Every offset is absolute
/// so the input-order tiebreaker survives splitting and merging.
#[derive(Clone, Copy, Debug)]
pub struct Records {
    pub pos: u64,
    pub stop: u64,
}

#[inline]
pub(crate) fn records_next_hit_with(
    r: &mut Records,
    text: &[u8],
    plan: &QueryPlan,
    sep: u8,
    goal: heme_fuzzy::MatchGoal,
    slots: &[heme_fuzzy::AnchorSlot],
    m: &mut heme_fuzzy::Matcher,
    ms: &mut Vec<heme_fuzzy::Matcher>,
) -> Option<heme_fuzzy::ScanHit> {
    let need_score = matches!(goal, heme_fuzzy::MatchGoal::Score);
    let raw_n = &plan.raw[..];
    let specs = &plan.specs[..];
    let lo_n = &plan.lo[..];
    let alpha_n = &plan.alpha[..];
    let groups = &plan.groups[..];
    while r.pos < r.stop {
        let mut start = r.pos;
        let mut from = start;
        let mut first = false;
        let mut at: u64 = 0;
        if let Some(sk) = plan.skip {
            let hit = if sk.alpha {
                rt::bytes::find_byte2(text, start, r.stop, sk.lo, sk.lo ^ 32)
            } else {
                rt::bytes::find_byte(text, start, r.stop, sk.lo)
            };
            if hit >= r.stop {
                return None;
            }
            start = heme_fuzzy::line_start_back(text, start, hit, sep);
            from = hit + 1;
            first = sk.is_first;
            at = rt::bytes::find_byte(text, from, r.stop, sep);
        } else if text.len() >= 64 && start <= text.len() as u64 - 64 {
            let sm: u64 = rt::bytes::mask64(text, start, sep);
            at = if sm != 0 {
                (start + sm.trailing_zeros() as u64).min(r.stop)
            } else if start + 64 >= r.stop {
                r.stop
            } else {
                rt::bytes::find_byte(text, start + 64, r.stop, sep)
            };
        } else {
            at = rt::bytes::find_byte(text, from, r.stop, sep);
        }
        let end = line_end(text, start, at, sep);
        r.pos = if at < r.stop { at + 1 } else { r.stop };
        let matched: Option<i64> = if plan.single_ascii {
            let fold = specs[0].fold;
            if end - start < 64 && start + 64 <= text.len() as u64 {
                m.score_ascii_window(raw_n, text, start, end, fold, goal)
            } else if !need_score && specs[0].ascii_fast {
                if has_subseq_range(
                    lo_n,
                    alpha_n,
                    0,
                    if first { 1 } else { 0 },
                    raw_n.len() as u64,
                    text,
                    if first { from } else { start },
                    end,
                ) {
                    Some(0)
                } else {
                    None
                }
            } else if !need_score {
                if heme_fuzzy::is_subseq(raw_n, &text[start as usize..end as usize], fold) {
                    Some(0)
                } else {
                    None
                }
            } else if first {
                m.score_ascii_from(
                    raw_n,
                    &text[start as usize..end as usize],
                    fold,
                    from - 1 - start,
                )
            } else {
                m.score_only_folded(raw_n, &text[start as usize..end as usize], fold)
            }
        } else if plan.single_fuzzy {
            if need_score {
                m.score_only_folded(raw_n, &text[start as usize..end as usize], specs[0].fold)
            } else if heme_fuzzy::is_subseq(
                raw_n,
                &text[start as usize..end as usize],
                specs[0].fold,
            ) {
                Some(0)
            } else {
                None
            }
        } else {
            score_compiled(
                m,
                ms,
                groups,
                specs,
                slots,
                raw_n,
                lo_n,
                alpha_n,
                text,
                start,
                end,
                need_score,
                u64::MAX,
                plan.has_any_sk,
            )
        };
        if let Some(score) = matched {
            return Some(heme_fuzzy::ScanHit {
                start,
                len_cr: ((end - start) << 1u64) | (if at != end { 1 } else { 0 }),
                score,
            });
        }
    }
    None
}

impl Records {
    #[inline]
    pub fn next_hit(
        &mut self,
        text: &[u8],
        plan: &QueryPlan,
        sep: u8,
        goal: heme_fuzzy::MatchGoal,
        slots: &[heme_fuzzy::AnchorSlot],
        m: &mut heme_fuzzy::Matcher,
    ) -> Option<heme_fuzzy::ScanHit> {
        let mut empty_ms: Vec<heme_fuzzy::Matcher> = Vec::new();
        records_next_hit_with(self, text, plan, sep, goal, slots, m, &mut empty_ms)
    }
}

#[inline(always)]
pub(crate) fn region_eq_lo(
    text: &[u8],
    at: u64,
    lo: &[u8],
    alpha: &[u8],
    raw_n: &[u8],
    n: u64,
    count_diff: bool,
) -> (bool, u64) {
    let mut diff: u64 = 0;
    for k in 0u64..n {
        let b: u8 = text[at.wrapping_add(k) as usize];
        if (if alpha[k as usize] != 0 { b | 32 } else { b }) != lo[k as usize] {
            return (false, 0);
        }
        if count_diff && b != raw_n[k as usize] {
            diff = diff.wrapping_add(1);
        }
    }
    (true, diff)
}

#[inline(always)]
pub(crate) fn anchor_score_inline(
    m: &mut heme_fuzzy::Matcher,
    slot: &heme_fuzzy::AnchorSlot,
    kind: heme_fuzzy::Anchor,
    text: &[u8],
    start: u64,
    end: u64,
    at: u64,
    base: i64,
    diff: u64,
) -> Option<i64> {
    if at == start {
        return Some(base.wrapping_add(16).wrapping_sub(diff as i64));
    }
    let pb: u8 = text[at.wrapping_sub(1) as usize];
    let cb: u8 = text[at as usize];
    if (pb | cb) < 128 {
        return Some(
            base.wrapping_add(heme_fuzzy::boundary_after_u8(pb, cb) as i64)
                .wrapping_sub(diff as i64),
        );
    }
    m.anchored_score(slot, &text[start as usize..end as usize], kind)
}

#[inline(always)]
pub(crate) fn push_exact_hit(
    m: &mut heme_fuzzy::Matcher,
    slot: &heme_fuzzy::AnchorSlot,
    text: &[u8],
    start: u64,
    lat: u64,
    at: u64,
    is_nl: bool,
    base: i64,
    diff: u64,
    need_score: bool,
    max_hits: u64,
    out: &mut Vec<heme_fuzzy::ScanHit>,
) -> bool {
    let has_cr: bool = is_nl
        && lat > start
        && lat < text.len() as u64
        && text[lat.wrapping_sub(1) as usize] == b'\r';
    let end: u64 = lat.wrapping_sub((if has_cr { 1 } else { 0 }));
    let sc_opt: Option<i64> = if !need_score {
        Some(0)
    } else {
        anchor_score_inline(
            m,
            slot,
            heme_fuzzy::Anchor::Exact,
            text,
            start,
            end,
            at,
            base,
            diff,
        )
    };
    if let Some(sc) = sc_opt {
        out.push(heme_fuzzy::ScanHit {
            start,
            len_cr: (end.wrapping_sub(start) << 1u64) | (if has_cr { 1 } else { 0 }),
            score: sc,
        });
        return max_hits > 0 && out.len() as u64 >= max_hits;
    }
    false
}

#[inline(always)]
pub(crate) fn push_edge_hit(
    m: &mut heme_fuzzy::Matcher,
    s: TermSpec,
    slot: &heme_fuzzy::AnchorSlot,
    raw_n: &[u8],
    lo_n: &[u8],
    alpha_n: &[u8],
    text: &[u8],
    start: u64,
    at: u64,
    is_nl: bool,
    base: i64,
    need_score: bool,
    max_hits: u64,
    out: &mut Vec<heme_fuzzy::ScanHit>,
) -> bool {
    let is_pre: bool = matches!(s.kind, heme_fuzzy::TermKind::Prefix);
    let anc: heme_fuzzy::Anchor = if is_pre {
        heme_fuzzy::Anchor::Prefix
    } else {
        heme_fuzzy::Anchor::Suffix
    };
    let n: u64 = s.len;
    let ki: u64 = if is_pre { 0 } else { n.wrapping_sub(1) };
    let has_cr: bool =
        is_nl && at > start && at < text.len() as u64 && text[at.wrapping_sub(1) as usize] == b'\r';
    let end: u64 = at.wrapping_sub((if has_cr { 1 } else { 0 }));
    let mut lo: u64 = start;
    let mut hi: u64 = end;
    if is_pre && s.trim_left && lo < hi && (text[lo as usize] <= 32 || text[lo as usize] >= 128) {
        while let Some(w) = ws_width_at(text, lo, hi) {
            lo = lo.wrapping_add(w);
        }
    } else if !is_pre
        && s.trim_right
        && hi > lo
        && (text[hi.wrapping_sub(1) as usize] <= 32 || text[hi.wrapping_sub(1) as usize] >= 128)
    {
        while let Some(w) = ws_width_before(text, lo, hi) {
            hi = hi.wrapping_sub(w);
        }
    }
    if hi.wrapping_sub(lo) < n {
        return false;
    }
    let chk_at: u64 = if is_pre { lo } else { hi.wrapping_sub(n) };
    let kb: u8 = text[(if is_pre { lo } else { hi.wrapping_sub(1) }) as usize];
    let sc_opt: Option<i64> = if (if alpha_n[ki as usize] != 0 {
        kb | 32
    } else {
        kb
    }) == lo_n[ki as usize]
    {
        let (ok, diff) = region_eq_lo(
            text,
            chk_at,
            lo_n,
            alpha_n,
            raw_n,
            n,
            need_score && matches!(s.fold, heme_fuzzy::CaseFold::Fold),
        );
        if !ok {
            None
        } else if !need_score {
            Some(0)
        } else {
            anchor_score_inline(m, slot, anc, text, lo, hi, chk_at, base, diff)
        }
    } else {
        None
    };
    let fin: Option<i64> = if matches!(sc_opt, Some(_)) {
        sc_opt
    } else if s.has_sk
        && !rt::bytes::is_ascii(&text[chk_at as usize..chk_at.wrapping_add(n) as usize])
    {
        m.anchored_score(slot, &text[lo as usize..hi as usize], anc)
    } else {
        None
    };
    if let Some(sc) = fin {
        out.push(heme_fuzzy::ScanHit {
            start,
            len_cr: (end.wrapping_sub(start) << 1u64) | (if has_cr { 1 } else { 0 }),
            score: if need_score { sc } else { 0 },
        });
        return max_hits > 0 && out.len() as u64 >= max_hits;
    }
    false
}

pub(crate) fn scan_edge_ascii(
    m: &mut heme_fuzzy::Matcher,
    s: TermSpec,
    slot: &heme_fuzzy::AnchorSlot,
    raw_n: &[u8],
    lo_n: &[u8],
    alpha_n: &[u8],
    text: &[u8],
    pos0: u64,
    stop: u64,
    sep: u8,
    need_score: bool,
    max_hits: u64,
    out: &mut Vec<heme_fuzzy::ScanHit>,
) -> u64 {
    let n: u64 = s.len;
    let base: i64 = 32i64
        .wrapping_add(16i64.wrapping_mul(n as i64))
        .wrapping_add(12i64.wrapping_mul(n.wrapping_sub(1) as i64));
    let is_nl: bool = sep == b'\n';
    let is_pre: bool = matches!(s.kind, heme_fuzzy::TermKind::Prefix);
    let ki: u64 = if is_pre { 0 } else { n.wrapping_sub(1) };
    let kw: u8 = lo_n[ki as usize];
    let ka: bool = alpha_n[ki as usize] != 0;
    let want_ws: bool = if is_pre { s.trim_left } else { s.trim_right };
    let want_hi: bool = want_ws || s.has_sk;
    let mut pos: u64 = pos0;
    if stop.wrapping_sub(pos0) >= 64 {
        let mut p: u64 = pos0;
        let mut carry: u64 = 1;
        while p.wrapping_add(64) <= stop {
            let w1_: &[_; 64] = rt::window(text, p);
            let v0 = U8x32::load(w1_, 0);
            let v1 = U8x32::load(w1_, 32);
            let sep_m: u64 = v0.eq(U8x32::splat(sep)).bitmask() as u64
                | ((v1.eq(U8x32::splat(sep)).bitmask() as u64) << 32u64);
            let next_sep: u64 =
                if !is_pre && p.wrapping_add(64) < stop && text[p.wrapping_add(64) as usize] == sep
                {
                    1u64 << 63u64
                } else {
                    0
                };
            let mut edges: u64 = if is_pre {
                let st: u64 = (sep_m << 1u64) | carry;
                carry = sep_m >> 63u64;
                st
            } else {
                (sep_m >> 1u64) | next_sep
            };
            edges ^= edges & sep_m;
            if edges != 0 {
                let km: u64 = win_mask64(
                    v0,
                    v1,
                    v0 | U8x32::splat(32u8),
                    v1 | U8x32::splat(32u8),
                    kw,
                    ka,
                );
                let wm: u64 = if want_ws {
                    (v0 - U8x32::splat(33u8)).ge(U8x32::splat(95u8)).bitmask() as u64
                        | (((v1 - U8x32::splat(33u8)).ge(U8x32::splat(95u8)).bitmask() as u64)
                            << 32u64)
                } else if want_hi {
                    v0.ge(U8x32::splat(128u8)).bitmask() as u64
                        | ((v1.ge(U8x32::splat(128u8)).bitmask() as u64) << 32u64)
                } else {
                    0
                };
                let pre_m: u64 = km | wm;
                let mut cand: u64 = edges & pre_m;
                if !is_pre && is_nl {
                    let cr_e: u64 = edges
                        & (v0.eq(U8x32::splat(b'\r')).bitmask() as u64
                            | ((v1.eq(U8x32::splat(b'\r')).bitmask() as u64) << 32u64));
                    if cr_e != 0 {
                        cand = (edges & (km | (wm ^ (wm & cr_e)))) | (cr_e & ((pre_m << 1u64) | 1));
                    }
                }
                while cand != 0 {
                    let bit: u64 = cand.trailing_zeros() as u64;
                    cand &= cand.wrapping_sub(1);
                    let start: u64 = if is_pre {
                        p.wrapping_add(bit)
                    } else {
                        let pm: u64 = sep_m & 1u64.wrapping_shl(bit as u32).wrapping_sub(1);
                        if pm != 0 {
                            p.wrapping_add(64u64.wrapping_sub(pm.leading_zeros() as u64))
                        } else {
                            heme_fuzzy::line_start_back(text, pos0, p, sep)
                        }
                    };
                    let at: u64 = if is_pre {
                        let fm: u64 = sep_m.wrapping_shr(bit as u32);
                        if fm != 0 {
                            start.wrapping_add(fm.trailing_zeros() as u64)
                        } else {
                            rt::bytes::find_byte(text, p.wrapping_add(64), stop, sep)
                        }
                    } else {
                        p.wrapping_add(bit).wrapping_add(1)
                    };
                    if push_edge_hit(
                        m, s, slot, raw_n, lo_n, alpha_n, text, start, at, is_nl, base, need_score,
                        max_hits, out,
                    ) {
                        return if at < stop { at.wrapping_add(1) } else { stop };
                    }
                }
            }
            if !is_pre {
                if next_sep != 0 {
                    pos = p.wrapping_add(65);
                } else if sep_m != 0 {
                    pos = p.wrapping_add(64u64.wrapping_sub(sep_m.leading_zeros() as u64));
                }
            }
            p = p.wrapping_add(64);
        }
        if is_pre {
            pos = if carry != 0 {
                p
            } else {
                let ns: u64 = rt::bytes::find_byte(text, p, stop, sep);
                if ns < stop { ns.wrapping_add(1) } else { stop }
            };
        }
    }
    while pos < stop {
        let start: u64 = pos;
        let at: u64 = rt::bytes::find_byte(text, start, stop, sep);
        pos = if at < stop { at.wrapping_add(1) } else { stop };
        if push_edge_hit(
            m, s, slot, raw_n, lo_n, alpha_n, text, start, at, is_nl, base, need_score, max_hits,
            out,
        ) {
            return pos;
        }
    }
    stop
}

pub(crate) fn scan_exact1_ascii(
    m: &mut heme_fuzzy::Matcher,
    s: TermSpec,
    slot: &heme_fuzzy::AnchorSlot,
    r0: u8,
    w0: u8,
    a0: bool,
    text: &[u8],
    pos0: u64,
    stop: u64,
    sep: u8,
    need_score: bool,
    max_hits: u64,
    out: &mut Vec<heme_fuzzy::ScanHit>,
) -> u64 {
    let cdiff: bool = need_score && matches!(s.fold, heme_fuzzy::CaseFold::Fold);
    let is_nl: bool = sep == b'\n';
    let tlen: u64 = text.len() as u64;
    let mut pos: u64 = pos0;
    if heme_fuzzy::byte_skip_rank(w0, s.fold) <= 23 {
        while pos < stop {
            let at: u64 = if a0 {
                rt::bytes::find_byte2(text, pos, stop, w0, w0 ^ 32)
            } else {
                rt::bytes::find_byte(text, pos, stop, w0)
            };
            if at >= stop {
                return stop;
            }
            let start: u64 = heme_fuzzy::line_start_back(text, pos, at, sep);
            let lat: u64 = rt::bytes::find_byte(text, at.wrapping_add(1), stop, sep);
            pos = if lat < stop {
                lat.wrapping_add(1)
            } else {
                stop
            };
            if push_exact_hit(
                m,
                slot,
                text,
                start,
                lat,
                at,
                is_nl,
                48,
                if cdiff && text[at as usize] != r0 {
                    1
                } else {
                    0
                },
                need_score,
                max_hits,
                out,
            ) {
                return pos;
            }
        }
        return stop;
    }
    while tlen >= 64 && pos <= tlen.wrapping_sub(64) && pos < stop {
        let w2_: &[_; 64] = rt::window(text, pos);
        let v0 = U8x32::load(w2_, 0);
        let v1 = U8x32::load(w2_, 32);
        let rem: u64 = stop.wrapping_sub(pos);
        let lim_m: u64 = if rem >= 64 {
            u64::MAX
        } else {
            1u64.wrapping_shl(rem as u32).wrapping_sub(1)
        };
        let mut sep_m: u64 = (v0.eq(U8x32::splat(sep)).bitmask() as u64
            | ((v1.eq(U8x32::splat(sep)).bitmask() as u64) << 32u64))
            & lim_m;
        let hit_m: u64 = win_mask64(
            v0,
            v1,
            v0 | U8x32::splat(32u8),
            v1 | U8x32::splat(32u8),
            w0,
            a0,
        ) & lim_m;
        if sep_m == 0 {
            if rem <= 64 {
                return pos;
            }
            let lat: u64 = rt::bytes::find_byte(text, pos.wrapping_add(64), stop, sep);
            let hp: u64 = if hit_m != 0 {
                pos.wrapping_add(hit_m.trailing_zeros() as u64)
            } else if a0 {
                rt::bytes::find_byte2(text, pos.wrapping_add(64), lat, w0, w0 ^ 32)
            } else {
                rt::bytes::find_byte(text, pos.wrapping_add(64), lat, w0)
            };
            let start: u64 = pos;
            pos = if lat < stop {
                lat.wrapping_add(1)
            } else {
                stop
            };
            if hp < lat
                && push_exact_hit(
                    m,
                    slot,
                    text,
                    start,
                    lat,
                    hp,
                    is_nl,
                    48,
                    if cdiff && text[hp as usize] != r0 {
                        1
                    } else {
                        0
                    },
                    need_score,
                    max_hits,
                    out,
                )
            {
                return pos;
            }
            continue;
        }
        let mut cur: u64 = 0;
        while sep_m != 0 {
            let ra: u64 = sep_m.trailing_zeros() as u64;
            sep_m &= sep_m.wrapping_sub(1);
            let hm: u64 = hit_m
                & 1u64
                    .wrapping_shl(ra as u32)
                    .wrapping_sub(1u64.wrapping_shl(cur as u32));
            if hm != 0 {
                let hp: u64 = pos.wrapping_add(hm.trailing_zeros() as u64);
                if push_exact_hit(
                    m,
                    slot,
                    text,
                    pos.wrapping_add(cur),
                    pos.wrapping_add(ra),
                    hp,
                    is_nl,
                    48,
                    if cdiff && text[hp as usize] != r0 {
                        1
                    } else {
                        0
                    },
                    need_score,
                    max_hits,
                    out,
                ) {
                    return pos.wrapping_add(ra).wrapping_add(1);
                }
            }
            cur = ra.wrapping_add(1);
        }
        pos = pos.wrapping_add(cur);
    }
    pos
}

pub(crate) fn scan_single_anchor_ascii(
    m: &mut heme_fuzzy::Matcher,
    s: TermSpec,
    slot: &heme_fuzzy::AnchorSlot,
    raw_n: &[u8],
    lo_n: &[u8],
    alpha_n: &[u8],
    text: &[u8],
    pos0: u64,
    stop: u64,
    sep: u8,
    need_score: bool,
    max_hits: u64,
    out: &mut Vec<heme_fuzzy::ScanHit>,
) -> u64 {
    if matches!(s.kind, heme_fuzzy::TermKind::Prefix)
        || matches!(s.kind, heme_fuzzy::TermKind::Suffix)
    {
        return scan_edge_ascii(
            m, s, slot, raw_n, lo_n, alpha_n, text, pos0, stop, sep, need_score, max_hits, out,
        );
    }
    let n: u64 = s.len;
    if n == 1 && s.ascii_fast {
        return scan_exact1_ascii(
            m,
            s,
            slot,
            raw_n[0],
            lo_n[0],
            alpha_n[0] != 0,
            text,
            pos0,
            stop,
            sep,
            need_score,
            max_hits,
            out,
        );
    }
    let base: i64 = 32i64
        .wrapping_add(16i64.wrapping_mul(n as i64))
        .wrapping_add(12i64.wrapping_mul(n.wrapping_sub(1) as i64));
    let cdiff: bool = need_score && matches!(s.fold, heme_fuzzy::CaseFold::Fold);
    let is_nl: bool = sep == b'\n';
    if n >= 2 && s.ascii_fast && stop.wrapping_sub(pos0) > n.wrapping_add(63) {
        let span_off: u64 = n.wrapping_sub(1);
        let w0: u8 = lo_n[0];
        let a0: bool = alpha_n[0] != 0;
        let wl: u8 = lo_n[span_off as usize];
        let al: bool = alpha_n[span_off as usize] != 0;
        let simd_end: u64 = stop.wrapping_sub(span_off).wrapping_sub(64);
        let budget: u64 = stop.wrapping_sub(pos0).wrapping_add(1024);
        let mut work: u64 = 0;
        let mut floor: u64 = pos0;
        let mut p: u64 = pos0;
        while p <= simd_end {
            let w3_: &[_; 64] = rt::window(text, p);
            let v0a = U8x32::load(w3_, 0);
            let v0b = U8x32::load(w3_, 32);
            let vla = U8x32::load(text, p.wrapping_add(span_off) as usize);
            let vlb = U8x32::load(text, p.wrapping_add(span_off).wrapping_add(32) as usize);
            let mut cands: u64 = win_mask64(
                v0a,
                v0b,
                v0a | U8x32::splat(32u8),
                v0b | U8x32::splat(32u8),
                w0,
                a0,
            ) & win_mask64(
                vla,
                vlb,
                vla | U8x32::splat(32u8),
                vlb | U8x32::splat(32u8),
                wl,
                al,
            );
            let mut jumped: bool = false;
            while cands != 0 {
                let at: u64 = p.wrapping_add(cands.trailing_zeros() as u64);
                cands &= cands.wrapping_sub(1);
                if at < floor {
                    continue;
                }
                let (ok, diff) = region_eq_lo(text, at, lo_n, alpha_n, raw_n, n, cdiff);
                if ok {
                    let start: u64 = heme_fuzzy::line_start_back(text, floor, at, sep);
                    let lat: u64 = rt::bytes::find_byte(text, at.wrapping_add(n), stop, sep);
                    floor = if lat < stop {
                        lat.wrapping_add(1)
                    } else {
                        stop
                    };
                    if push_exact_hit(
                        m, slot, text, start, lat, at, is_nl, base, diff, need_score, max_hits, out,
                    ) {
                        return floor;
                    }
                    if floor > p.wrapping_add(64) {
                        p = floor;
                        jumped = true;
                        break;
                    }
                } else {
                    work = work.wrapping_add(n);
                    if work > budget {
                        return floor;
                    }
                }
            }
            if !jumped {
                p = p.wrapping_add(64);
            }
        }
        return floor;
    }
    pos0
}

#[inline(always)]
pub(crate) fn plan_skip_info(plan: &QueryPlan) -> (u8, u8) {
    let af: u8 = if !plan.specs.is_empty() && plan.specs[0].ascii_fast {
        8
    } else {
        0
    };
    match plan.skip {
        Some(sk) => (
            sk.lo,
            1 | (if sk.alpha { 2 } else { 0 }) | (if sk.is_first { 4 } else { 0 }) | af,
        ),
        None => (0, af),
    }
}

pub(crate) fn fold_top_k(
    hits: &mut Vec<heme_fuzzy::ScanHit>,
    cap: u64,
    batch: &[heme_fuzzy::ScanHit],
) {
    for i in 0u64..batch.len() as u64 {
        let h: heme_fuzzy::ScanHit = batch[i as usize];
        if (hits.len() as u64) < cap || h.score >= hits[0].score {
            push_top_k(hits, cap, h);
        }
    }
}

#[inline(always)]
pub(crate) fn scan_spec_batch(
    m: &mut heme_fuzzy::Matcher,
    s: TermSpec,
    slot_v: &[heme_fuzzy::AnchorSlot],
    ti: u64,
    raw_n: &[u8],
    lo_n: &[u8],
    alpha_n: &[u8],
    text: &[u8],
    pos: u64,
    stop: u64,
    sep: u8,
    goal: heme_fuzzy::MatchGoal,
    sb: u8,
    sf: u8,
    take: u64,
    out: &mut Vec<heme_fuzzy::ScanHit>,
) -> u64 {
    let rn = &raw_n[s.off as usize..(s.off + s.len) as usize];
    if matches!(s.kind, heme_fuzzy::TermKind::Fuzzy) {
        m.scan_ascii_records(rn, text, pos, stop, sep, s.fold, goal, sb, sf, take, out)
    } else {
        scan_single_anchor_ascii(
            m,
            s,
            &slot_v[ti as usize],
            rn,
            &lo_n[s.off as usize..(s.off + s.len) as usize],
            &alpha_n[s.off as usize..(s.off + s.len) as usize],
            text,
            pos,
            stop,
            sep,
            matches!(goal, heme_fuzzy::MatchGoal::Score),
            take,
            out,
        )
    }
}

pub(crate) fn collect_fast_sorted(
    text: &[u8],
    plan: &QueryPlan,
    mode: heme_fuzzy::CaseMode,
    sep: u8,
    part: Records,
    cap: u64,
    slot_v: &[heme_fuzzy::AnchorSlot],
    m: &mut heme_fuzzy::Matcher,
    ms: &mut Vec<heme_fuzzy::Matcher>,
    hits: &mut Vec<heme_fuzzy::ScanHit>,
) -> (u64, u64) {
    let raw_n = &plan.raw[..];
    let lo_n = &plan.lo[..];
    let alpha_n = &plan.alpha[..];
    let specs = &plan.specs[..];
    let groups = &plan.groups[..];
    let mut pos: u64 = part.pos;
    let stop: u64 = part.stop;
    let mut count: u64 = 0;
    if plan.single_ascii || plan.single_anchor_ascii {
        let (sb, sf) = plan_skip_info(plan);
        if cap == 0 {
            return (
                scan_spec_batch(
                    m,
                    specs[0],
                    slot_v,
                    0,
                    raw_n,
                    lo_n,
                    alpha_n,
                    text,
                    pos,
                    stop,
                    sep,
                    heme_fuzzy::MatchGoal::Score,
                    sb,
                    sf,
                    0,
                    hits,
                ),
                hits.len() as u64,
            );
        }
        let mut batch: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(TOP_K_INIT_CAP as usize);
        while pos < stop {
            batch.clear();
            let np: u64 = scan_spec_batch(
                m,
                specs[0],
                slot_v,
                0,
                raw_n,
                lo_n,
                alpha_n,
                text,
                pos,
                stop,
                sep,
                heme_fuzzy::MatchGoal::Score,
                sb,
                sf,
                TOP_K_INIT_CAP,
                &mut batch,
            );
            let got: u64 = batch.len() as u64;
            if got > 0 {
                fold_top_k(hits, cap, &batch);
                count += got;
            }
            if np == pos && got == 0 {
                break;
            }
            pos = np;
        }
    } else if plan.driver_gi != u64::MAX {
        let dgi: u64 = plan.driver_gi;
        let dti: u64 = groups[dgi as usize].start;
        let ds: TermSpec = specs[dti as usize];
        let drv_goal: heme_fuzzy::MatchGoal = if plan.driver_score {
            heme_fuzzy::MatchGoal::Score
        } else {
            heme_fuzzy::MatchGoal::Exists
        };
        let skip_gi: u64 = if plan.driver_score { dgi } else { u64::MAX };
        let mut dm: heme_fuzzy::Matcher = heme_fuzzy::Matcher::new(mode);
        let mut batch: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(TOP_K_INIT_CAP as usize);
        while pos < stop {
            batch.clear();
            let np: u64 = scan_spec_batch(
                &mut dm,
                ds,
                slot_v,
                dti,
                raw_n,
                lo_n,
                alpha_n,
                text,
                pos,
                stop,
                sep,
                drv_goal,
                plan.driver_sb,
                plan.driver_sf,
                TOP_K_INIT_CAP,
                &mut batch,
            );
            for i in 0u64..batch.len() as u64 {
                let h: heme_fuzzy::ScanHit = batch[i as usize];
                if let Some(rest) = score_compiled(
                    m,
                    ms,
                    groups,
                    specs,
                    slot_v,
                    raw_n,
                    lo_n,
                    alpha_n,
                    text,
                    h.start,
                    hit_match_end(h),
                    true,
                    skip_gi,
                    plan.has_any_sk,
                ) {
                    let fh: heme_fuzzy::ScanHit = heme_fuzzy::ScanHit {
                        start: h.start,
                        len_cr: h.len_cr,
                        score: if plan.driver_score {
                            h.score + rest
                        } else {
                            rest
                        },
                    };
                    count += 1;
                    if cap == 0 {
                        hits.push(fh);
                    } else if (hits.len() as u64) < cap || fh.score >= hits[0].score {
                        push_top_k(hits, cap, fh);
                    }
                }
            }
            if np == pos && batch.is_empty() {
                break;
            }
            pos = np;
        }
    }
    (pos, count)
}

pub fn collect_hits(
    text: &[u8],
    plan: &QueryPlan,
    mode: heme_fuzzy::CaseMode,
    sep: u8,
    part: Records,
    cap: u64,
) -> Vec<heme_fuzzy::ScanHit> {
    let mut m = heme_fuzzy::Matcher::new(mode);
    let slots = prepare_anchor_slots(plan);
    let slot_v = &slots[..];
    let mut ms = prepare_matchers(&plan.specs, mode);
    let mut hits: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(
        (if cap > 0 {
            cap.min(TOP_K_INIT_CAP)
        } else {
            ((part.stop - part.pos) / 64).min(TOP_K_INIT_CAP)
        }) as usize,
    );
    let (np, _) = collect_fast_sorted(
        text, plan, mode, sep, part, cap, slot_v, &mut m, &mut ms, &mut hits,
    );
    let mut cursor = Records {
        pos: np,
        stop: part.stop,
    };
    while let Some(h) = (if ms.is_empty() {
        cursor.next_hit(
            text,
            plan,
            sep,
            heme_fuzzy::MatchGoal::Score,
            slot_v,
            &mut m,
        )
    } else {
        records_next_hit_with(
            &mut cursor,
            text,
            plan,
            sep,
            heme_fuzzy::MatchGoal::Score,
            slot_v,
            &mut m,
            &mut ms,
        )
    }) {
        if cap == 0 {
            hits.push(h);
        } else if (hits.len() as u64) < cap || h.score >= hits[0].score {
            push_top_k(&mut hits, cap, h);
        }
    }
    hits
}

/// Runs `collect_hits` across whole-record spans, probing each chunk when `needs_probe` is set.
pub(crate) fn parallel_collect_runs(
    text: &[u8],
    parts: &[Records],
    plan: &QueryPlan,
    needle: &str,
    mode: heme_fuzzy::CaseMode,
    sep: u8,
    exact: bool,
    needs_probe: bool,
    cap: u64,
) -> Vec<Vec<heme_fuzzy::ScanHit>> {
    rt::tasks::par_map(parts, |&part| {
        if needs_probe {
            let wp = compile_query(
                needle,
                mode,
                sep,
                &text[part.pos as usize..part.stop as usize],
                exact,
            );
            if wp.impossible {
                Vec::new()
            } else {
                collect_hits(text, &wp, mode, sep, part, cap)
            }
        } else {
            collect_hits(text, plan, mode, sep, part, cap)
        }
    })
}

/// Splits `text` after `sep` into at most `chunks` non-empty spans of whole records.
pub(crate) fn split_records(text: &[u8], sep: u8, chunks: u64) -> Vec<Records> {
    let n = text.len() as u64;
    if n == 0 || chunks <= 1 {
        return if n == 0 {
            Vec::new()
        } else {
            vec![Records { pos: 0, stop: n }]
        };
    }
    let mut parts: Vec<Records> = Vec::with_capacity(chunks as usize);
    let mut start: u64 = 0;
    for i in 1..chunks {
        let target = n / chunks * i;
        if target < start {
            continue;
        }
        let at = rt::bytes::find_byte(text, target, n, sep);
        if at == n {
            break;
        }
        parts.push(Records {
            pos: start,
            stop: at + 1,
        });
        start = at + 1;
        if start == n {
            break;
        }
    }
    if start < n {
        parts.push(Records {
            pos: start,
            stop: n,
        });
    }
    parts
}

/// Merges per-worker hit runs; when `cap > 0 && size > cap`, folds into one bounded `cap` heap.
pub(crate) fn merge_runs(
    runs: &[Vec<heme_fuzzy::ScanHit>],
    size: u64,
    cap: u64,
) -> Vec<heme_fuzzy::ScanHit> {
    if cap > 0 && size > cap {
        let mut hits: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(cap as usize);
        for run in runs.iter() {
            fold_top_k(&mut hits, cap, run);
        }
        return hits;
    }
    let mut hits: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(size as usize);
    for run in runs.iter() {
        hits.extend_from_slice(run);
    }
    hits
}

pub(crate) const STAGE_CAP: u64 = 262_144;

pub(crate) const PAR_MIN_BYTES: u64 = 2_097_152;

pub(crate) const PAR_MIN_RECORDS: u64 = 65_536;

pub(crate) const STREAM_MAX_BYTES: u64 = 4_194_304;

/// Returns `true` once `text` holds at least `need` copies of `needle`, in `STAGE_CAP` slices.
pub(crate) fn has_at_least_bytes(text: &[u8], needle: u8, need: u64) -> bool {
    let n = text.len() as u64;
    if need == 0 {
        return true;
    }
    let (mut seen, mut pos) = (0u64, 0u64);
    while pos < n && n - pos >= need - seen {
        let end = if n - pos > STAGE_CAP {
            pos + STAGE_CAP
        } else {
            n
        };
        seen += rt::bytes::count_byte(&text[pos as usize..end as usize], needle);
        if seen >= need {
            return true;
        }
        pos = end;
    }
    false
}

/// `pack_mode`: `0` = hit index; `1` = `(start << 16) | raw_len`; `2` = `(delta << 51) | (start << 11) | raw_len`.
pub(crate) fn bucket_order_slices(
    runs: &[&[heme_fuzzy::ScanHit]],
    n: u64,
    pack_mode: u8,
    high_out: &mut i64,
) -> Option<Vec<u64>> {
    if n < 256 || n > 0xFFFF_FFFF {
        return None;
    }
    let (mut high, mut low, mut longest) = (i64::MIN, i64::MAX, 0u64);
    for &run in runs.iter() {
        for &h in run.iter() {
            if h.score > high {
                high = h.score;
            }
            if h.score < low {
                low = h.score;
            }
            let ml: u64 = hit_mlen(h);
            if ml > longest {
                longest = ml;
            }
        }
    }
    if low < -65_536
        || high > 65_536
        || longest > 1_024
        || (pack_mode == 2 && high.wrapping_sub(low) >= 8_192)
    {
        return None;
    }
    let stride: u64 = longest.wrapping_add(1);
    let size: u64 = (high.wrapping_sub(low).wrapping_add(1) as u64).wrapping_mul(stride);
    if size > 131_072 || size > n.wrapping_mul(8) {
        return None;
    }
    let mut slots: Vec<u32> = vec![0; size as usize];
    for &run in runs.iter() {
        for &h in run.iter() {
            slots[(high.wrapping_sub(h.score) as u64)
                .wrapping_mul(stride)
                .wrapping_add(hit_mlen(h)) as usize] = slots[(high.wrapping_sub(h.score) as u64)
                .wrapping_mul(stride)
                .wrapping_add(hit_mlen(h))
                as usize]
                .wrapping_add(1);
        }
    }
    let mut next: u32 = 0;
    for i in 0u64..size {
        let c: u32 = slots[i as usize];
        slots[i as usize] = next;
        next = next.wrapping_add(c);
    }
    let mut order: Vec<u64> = vec![0; n as usize];
    let mut idx: u64 = 0;
    for &run in runs.iter() {
        for &h in run.iter() {
            let ml: u64 = hit_mlen(h);
            let delta: u64 = high.wrapping_sub(h.score) as u64;
            let k: u64 = delta.wrapping_mul(stride).wrapping_add(ml);
            let dst: u32 = slots[k as usize];
            let rlen: u64 = ml.wrapping_add((h.len_cr & 1));
            order[dst as u64 as usize] = if pack_mode == 1 {
                (h.start << 16u64) | rlen
            } else if pack_mode == 2 {
                (delta << 51u64) | (h.start << 11u64) | rlen
            } else {
                idx
            };
            slots[k as usize] = dst.wrapping_add(1);
            idx = idx.wrapping_add(1);
        }
    }
    *high_out = high;
    Some(order)
}

#[inline]
pub(crate) fn bucket_order_mode(
    hits: &[heme_fuzzy::ScanHit],
    pack_mode: u8,
    high_out: &mut i64,
) -> Option<Vec<u64>> {
    let one: [&[heme_fuzzy::ScanHit]; 1] = [hits];
    bucket_order_slices(&one, hits.len() as u64, pack_mode, high_out)
}

#[inline(always)]
pub(crate) fn format_score_tab(score: i64, tmp: &mut [u8; 32]) -> u64 {
    let mut p: u64 = 31;
    tmp[p as usize] = b'\t';
    let neg: bool = score < 0;
    let mut v: u64 = if neg {
        0u64.wrapping_sub(score as u64)
    } else {
        score as u64
    };
    loop {
        p = p.wrapping_sub(1);
        tmp[p as usize] = 48u64.wrapping_add((v % 10)) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    if neg {
        p = p.wrapping_sub(1);
        tmp[p as usize] = b'-';
    }
    p
}

#[inline(always)]
pub(crate) fn push_score_tab(out: &mut Bytes, score: i64) {
    let mut tmp: [u8; 32] = [0u8; 32];
    let p: u64 = format_score_tab(score, &mut tmp);
    rt::push_bytes(out, &tmp[p as usize..32]);
}

#[inline(always)]
pub(crate) fn copy_line_stage(
    text: &[u8],
    tlen: u64,
    start: u64,
    rlen: u64,
    sep_eq: bool,
    term_byte: u8,
    sv: &mut [u8],
    opos: u64,
) -> u64 {
    let wlen: u64 = rlen.wrapping_add(1);
    if wlen <= 32 && start.wrapping_add(32) <= tlen {
        U8x32::load(text, start as usize).store(sv, opos as usize);
        if !sep_eq {
            sv[opos.wrapping_add(rlen) as usize] = term_byte;
        }
        return opos.wrapping_add(wlen);
    }
    if wlen <= 64 && start.wrapping_add(64) <= tlen {
        U8x32::load(text, start as usize).store(sv, opos as usize);
        U8x32::load(text, start.wrapping_add(32) as usize)
            .store(sv, opos.wrapping_add(32) as usize);
        if !sep_eq {
            sv[opos.wrapping_add(rlen) as usize] = term_byte;
        }
        return opos.wrapping_add(wlen);
    }
    if rlen >= 32 {
        let mut c: u64 = 0;
        while c.wrapping_add(32) < rlen {
            U8x32::load(text, start.wrapping_add(c) as usize)
                .store(sv, opos.wrapping_add(c) as usize);
            c = c.wrapping_add(32);
        }
        U8x32::load(text, start.wrapping_add(rlen).wrapping_sub(32) as usize)
            .store(sv, opos.wrapping_add(rlen).wrapping_sub(32) as usize);
    } else {
        for c in 0u64..rlen {
            sv[opos.wrapping_add(c) as usize] = text[start.wrapping_add(c) as usize];
        }
    }
    sv[opos.wrapping_add(rlen) as usize] = term_byte;
    opos.wrapping_add(wlen)
}

pub(crate) fn write_raw_line(
    text: &[u8],
    start: u64,
    rlen: u64,
    sep_eq: bool,
    term_byte: u8,
) -> Result<(), IoError> {
    if sep_eq && start + rlen < text.len() as u64 {
        write_stdout_checked(&text[start as usize..(start + rlen + 1) as usize])
    } else {
        write_stdout_checked(&text[start as usize..(start + rlen) as usize])?;
        let tb: [u8; 1] = [term_byte];
        write_stdout_checked(&tb)
    }
}

pub(crate) fn emit_plain_stream(
    text: &[u8],
    hits: &[heme_fuzzy::ScanHit],
    packed: &[u64],
    use_packed: bool,
    count: u64,
    sep_eq: bool,
    term_byte: u8,
    sv: &mut [u8],
) -> Result<(), IoError> {
    let cap: u64 = sv.len() as u64;
    let mut opos: u64 = 0;
    let tlen: u64 = text.len() as u64;
    for i in 0u64..count {
        let start: u64 = if use_packed {
            packed[i as usize] >> 16u64
        } else {
            hits[i as usize].start
        };
        let rlen: u64 = if use_packed {
            packed[i as usize] & 0xFFFF
        } else {
            hit_raw_end(hits[i as usize]).wrapping_sub(start)
        };
        if opos.wrapping_add(rlen).wrapping_add(65) > cap {
            if opos > 0 {
                write_stdout_checked(&sv[..opos as usize])?;
                opos = 0;
            }
        }
        if rlen < 64 || rlen.wrapping_add(65) <= cap {
            opos = copy_line_stage(text, tlen, start, rlen, sep_eq, term_byte, sv, opos);
        } else {
            write_raw_line(text, start, rlen, sep_eq, term_byte)?;
        }
    }
    if opos > 0 {
        write_stdout_checked(&sv[..opos as usize])?;
    };
    Ok(())
}

pub(crate) fn emit_scored_stream(
    text: &[u8],
    hits: &[heme_fuzzy::ScanHit],
    packed: &[u64],
    use_packed: bool,
    count: u64,
    score_high: i64,
    sep_eq: bool,
    term_byte: u8,
    sv: &mut [u8],
) -> Result<(), IoError> {
    let cap: u64 = sv.len() as u64;
    let mut opos: u64 = 0;
    let tlen: u64 = text.len() as u64;
    let mut pbuf: [u8; 32] = [0u8; 32];
    let mut pv = U8x32::splat(0);
    let mut plen: u64 = 0;
    let mut has_prev: bool = false;
    let mut prev_sc: i64 = 0;
    for i in 0u64..count {
        let pk: u64 = if use_packed { packed[i as usize] } else { 0 };
        let start: u64 = if use_packed {
            (pk >> 11u64) & 0xFF_FFFF_FFFF
        } else {
            hits[i as usize].start
        };
        let rlen: u64 = if use_packed {
            pk & 0x7FF
        } else {
            hit_raw_end(hits[i as usize]).wrapping_sub(start)
        };
        let sc: i64 = if use_packed {
            score_high.wrapping_sub((pk >> 51u64) as i64)
        } else {
            hits[i as usize].score
        };
        if !has_prev || sc != prev_sc {
            let mut tmp: [u8; 32] = [0u8; 32];
            let ps: u64 = format_score_tab(sc, &mut tmp);
            plen = 32u64.wrapping_sub(ps);
            for j in 0u64..plen {
                pbuf[j as usize] = tmp[ps.wrapping_add(j) as usize];
            }
            pv = U8x32::from_array(pbuf);
            prev_sc = sc;
            has_prev = true;
        }
        if opos.wrapping_add(plen).wrapping_add(rlen).wrapping_add(65) > cap && opos > 0 {
            write_stdout_checked(&sv[..opos as usize])?;
            opos = 0;
        }
        if plen.wrapping_add(rlen).wrapping_add(65) <= cap {
            pv.store(sv, opos as usize);
            opos = copy_line_stage(
                text,
                tlen,
                start,
                rlen,
                sep_eq,
                term_byte,
                sv,
                opos.wrapping_add(plen),
            );
        } else {
            write_stdout_checked(&pbuf[..plen as usize])?;
            write_raw_line(text, start, rlen, sep_eq, term_byte)?;
        }
    }
    if opos > 0 {
        write_stdout_checked(&sv[..opos as usize])?;
    };
    Ok(())
}

pub(crate) fn nth_record_end(text: &[u8], sep: u8, lim: u64) -> u64 {
    let mut rem: u64 = lim;
    let mut p: u64 = 0;
    let n: u64 = text.len() as u64;
    while n >= 64 && p <= n - 64 {
        let mut m: u64 = rt::bytes::mask64(text, p, sep);
        if m != 0 {
            let c: u64 = m.count_ones() as u64;
            if rem <= c {
                let mut k: u64 = 1;
                while k < rem {
                    m &= m - 1;
                    k += 1;
                }
                return p + m.trailing_zeros() as u64 + 1;
            }
            rem -= c;
        }
        p += 64;
    }
    while p < n {
        if text[p as usize] == sep {
            rem -= 1;
            if rem == 0 {
                return p + 1;
            }
        }
        p += 1;
    }
    n
}

/// Returns exact emitted record count for `Some(k)` (`k > 0`), `1` when non-empty otherwise.
pub(crate) fn emit_empty_query(
    text: &[u8],
    o: &Options,
    limit: Option<u64>,
    sep: u8,
    term_byte: u8,
    out: &mut Bytes,
    stage: &mut Vec<u8>,
    stream: bool,
) -> Result<u64, IoError> {
    let n: u64 = text.len() as u64;
    if n == 0 {
        return Ok(0);
    }
    if matches!(limit, Some(0)) {
        return Ok(1);
    }
    let cut: u64 = match limit {
        Some(lim) => nth_record_end(text, sep, lim),
        None => n,
    };
    let needs_term: bool = text[(cut - 1) as usize] != sep;
    let sep_eq: bool = sep == term_byte;
    let recs: u64 = match limit {
        Some(lim) => {
            if cut < n {
                lim
            } else {
                rt::bytes::count_byte(text, sep) + (if needs_term { 1 } else { 0 })
            }
        }
        None => 1,
    };
    let tb: [u8; 1] = [term_byte];
    if !o.score && sep_eq {
        if stream {
            write_stdout_checked(&text[..cut as usize])?;
            if needs_term {
                write_stdout_checked(&tb)?;
            }
        } else {
            rt::push_bytes(out, &text[..cut as usize]);
            if needs_term {
                rt::push_byte(out, term_byte);
            }
        }
        return Ok(recs);
    }
    if stream && stage.is_empty() {
        *stage = vec![0; STAGE_CAP as usize];
    }
    let sv = &mut stage[..];
    if stream && !o.score {
        let mut off: u64 = 0;
        while off < cut {
            let chunk: u64 = STAGE_CAP.min(cut - off);
            let mut j: u64 = 0;
            while j + 32 <= chunk {
                let v = U8x32::load(text, (off + j) as usize);
                v.eq(U8x32::splat(sep))
                    .select(U8x32::splat(term_byte), v)
                    .store(sv, j as usize);
                j += 32;
            }
            while j < chunk {
                let b: u8 = text[(off + j) as usize];
                sv[j as usize] = if b == sep { term_byte } else { b };
                j += 1;
            }
            write_stdout_checked(&sv[..chunk as usize])?;
            off += chunk;
        }
        if needs_term {
            write_stdout_checked(&tb)?;
        }
        return Ok(recs);
    }
    let mut cursor: Hits = rt::bytes::hits(sep, 0);
    let mut start: u64 = 0;
    let mut opos: u64 = 0;
    while start < cut {
        let at: u64 = cursor.next(text).unwrap_or(cut).min(cut);
        let rlen: u64 = at - start;
        if stream {
            if opos + rlen + 67 > STAGE_CAP && opos > 0 {
                write_stdout_checked(&sv[..opos as usize])?;
                opos = 0;
            }
            if rlen + 67 <= STAGE_CAP {
                sv[opos as usize] = b'0';
                sv[(opos + 1) as usize] = b'\t';
                opos = copy_line_stage(text, n, start, rlen, sep_eq, term_byte, sv, opos + 2);
            } else {
                write_stdout_checked(b"0\t")?;
                write_raw_line(text, start, rlen, sep_eq, term_byte)?;
            }
        } else {
            if o.score {
                rt::push_bytes(out, "0\t".as_bytes());
            }
            rt::push_bytes(out, &text[start as usize..at as usize]);
            rt::push_byte(out, term_byte);
        }
        if at == cut {
            break;
        }
        start = at + 1;
    }
    if stream && opos > 0 {
        write_stdout_checked(&sv[..opos as usize])?;
    }
    Ok(recs)
}

pub(crate) fn filter_chunk(
    text: &[u8],
    o: &Options,
    limit: Option<u64>,
    out: &mut Bytes,
    stage: &mut Vec<u8>,
    stream: bool,
) -> Result<u64, IoError> {
    let needle: Str = o.query.clone();
    let sep: u8 = if o.read0 { 0 } else { b'\n' };
    let term_byte: u8 = if o.print0 { 0 } else { b'\n' };
    let n: u64 = text.len() as u64;
    let may_par: bool = o.sort && o.threads > 1 && n >= PAR_MIN_BYTES && !matches!(limit, Some(0));
    let mut plan = compile_query_probe(
        &needle,
        o.mode,
        sep,
        text,
        o.exact,
        if may_par {
            BufProbe::Defer
        } else {
            BufProbe::Scan
        },
    );
    if plan.impossible {
        return Ok(0);
    }
    // A record is every span between separators, including an empty one (a blank line, or an
    // empty NUL record): dropping those silently changed what `fzf --filter` keeps. A final
    // separator closes the record before it, never opens a new one.
    if plan.groups.is_empty() {
        return emit_empty_query(text, o, limit, sep, term_byte, out, stage, stream);
    }
    let do_sort: bool = o.sort;
    let use_heap: bool = do_sort
        && (match limit {
            Some(lim) => lim > 0,
            None => false,
        });
    let cap: u64 = if use_heap { limit.unwrap_or(0) } else { 0 };
    let plain_emit: bool = !o.score && !matches!(o.color, ColorMode::Always);
    let stage_emit: bool = stream && !matches!(o.color, ColorMode::Always);
    let goal: heme_fuzzy::MatchGoal = if do_sort || o.score {
        heme_fuzzy::MatchGoal::Score
    } else {
        heme_fuzzy::MatchGoal::Exists
    };
    let want_pack: u8 = if !stage_emit {
        0
    } else if !o.score && n < (1u64 << 47u64) {
        1
    } else if o.score && n < (1u64 << 40u64) {
        2
    } else {
        0
    };
    let mut hits: Vec<heme_fuzzy::ScanHit> = Vec::new();
    let mut ord_opt: Option<Vec<u64>> = None;
    let (mut score_high, mut count, mut pos, mut par_done) = (0i64, 0u64, 0u64, false);
    if may_par {
        let needs_probe: bool = plan.has_any_sk || !rt::bytes::is_ascii(needle.as_bytes());
        let width: u64 = if has_at_least_bytes(text, sep, PAR_MIN_RECORDS) {
            o.threads.min(rt::tasks::width())
        } else {
            1
        };
        let parts = if width > 1 {
            split_records(text, sep, width)
        } else {
            Vec::new()
        };
        if parts.len() >= 2 {
            let runs = parallel_collect_runs(
                text,
                &parts,
                &plan,
                &needle,
                o.mode,
                sep,
                o.exact,
                needs_probe,
                cap,
            );
            let mut total: u64 = 0;
            for run in runs.iter() {
                total += run.len() as u64;
            }
            if total == 0 {
                return Ok(0);
            }
            if !use_heap && want_pack != 0 {
                let mut views = Vec::with_capacity(runs.len());
                for run in runs.iter() {
                    views.push(run.as_slice());
                }
                ord_opt = bucket_order_slices(&views, total, want_pack, &mut score_high);
            }
            if matches!(ord_opt, None) {
                hits = merge_runs(&runs, total, cap);
            }
            count = total;
            pos = n;
            par_done = true;
        } else if needs_probe {
            plan = compile_query(&needle, o.mode, sep, text, o.exact);
            if plan.impossible {
                return Ok(0);
            }
        }
    }
    let mut m: heme_fuzzy::Matcher = heme_fuzzy::Matcher::new(o.mode);
    let slots = if par_done && stage_emit {
        Vec::new()
    } else {
        prepare_anchor_slots(&plan)
    };
    let slot_v = &slots[..];
    let groups = &plan.groups[..];
    let specs = &plan.specs[..];
    let raw_n = &plan.raw[..];
    let mut pos_buf: Vec<u64> = Vec::new();
    let mut ms: Vec<heme_fuzzy::Matcher> = if par_done {
        Vec::new()
    } else {
        prepare_matchers(specs, o.mode)
    };
    let (lo_n, alpha_n) = (&plan.lo[..], &plan.alpha[..]);
    if !par_done && do_sort && n > 0 {
        let init_cap = (if use_heap { cap } else { n / 64 }).min(TOP_K_INIT_CAP);
        hits = Vec::with_capacity(init_cap as usize);
    }
    let has_fast = plan.single_ascii || plan.single_anchor_ascii || plan.driver_gi != u64::MAX;
    if !par_done && !matches!(limit, Some(0)) && has_fast {
        if do_sort {
            let (np, c) = collect_fast_sorted(
                text,
                &plan,
                o.mode,
                sep,
                Records { pos: 0, stop: n },
                cap,
                slot_v,
                &mut m,
                &mut ms,
                &mut hits,
            );
            pos = np;
            count = c;
        } else {
            let (mut rem_lim, has_lim) = (limit.unwrap_or(0), matches!(limit, Some(_)));
            let mut batch: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(
                (if has_lim {
                    rem_lim.min(TOP_K_INIT_CAP)
                } else {
                    TOP_K_INIT_CAP
                }) as usize,
            );
            if stage_emit && stage.is_empty() {
                *stage = vec![0; STAGE_CAP as usize];
            }
            let sv = &mut stage[..];
            let is_drv: bool = plan.driver_gi != u64::MAX;
            let dti: u64 = if is_drv {
                groups[plan.driver_gi as usize].start
            } else {
                0
            };
            let (sb, sf) = if is_drv {
                (plan.driver_sb, plan.driver_sf)
            } else {
                plan_skip_info(&plan)
            };
            let drv_goal: heme_fuzzy::MatchGoal = if !is_drv {
                goal
            } else if o.score && plan.driver_score {
                heme_fuzzy::MatchGoal::Score
            } else {
                heme_fuzzy::MatchGoal::Exists
            };
            let skip_gi: u64 = if !o.score || plan.driver_score {
                plan.driver_gi
            } else {
                u64::MAX
            };
            let mut dm: heme_fuzzy::Matcher = heme_fuzzy::Matcher::new(o.mode);
            let mut done: bool = false;
            while pos < n && !done {
                batch.clear();
                let take: u64 = if !is_drv && has_lim {
                    rem_lim.min(TOP_K_INIT_CAP)
                } else {
                    TOP_K_INIT_CAP
                };
                let np: u64 = if is_drv {
                    scan_spec_batch(
                        &mut dm,
                        specs[dti as usize],
                        slot_v,
                        dti,
                        raw_n,
                        lo_n,
                        alpha_n,
                        text,
                        pos,
                        n,
                        sep,
                        drv_goal,
                        sb,
                        sf,
                        take,
                        &mut batch,
                    )
                } else {
                    scan_spec_batch(
                        &mut m, specs[0], slot_v, 0, raw_n, lo_n, alpha_n, text, pos, n, sep, goal,
                        sb, sf, take, &mut batch,
                    )
                };
                let mut keep: u64 = 0;
                if is_drv {
                    for i in 0u64..batch.len() as u64 {
                        let h: heme_fuzzy::ScanHit = batch[i as usize];
                        if let Some(rest) = score_compiled(
                            &mut m,
                            &mut ms,
                            groups,
                            specs,
                            slot_v,
                            raw_n,
                            lo_n,
                            alpha_n,
                            text,
                            h.start,
                            hit_match_end(h),
                            o.score,
                            skip_gi,
                            plan.has_any_sk,
                        ) {
                            batch[keep as usize] = heme_fuzzy::ScanHit {
                                start: h.start,
                                len_cr: h.len_cr,
                                score: if o.score && plan.driver_score {
                                    h.score + rest
                                } else {
                                    rest
                                },
                            };
                            keep += 1;
                            count += 1;
                            if has_lim {
                                rem_lim -= 1;
                                if rem_lim == 0 {
                                    done = true;
                                    break;
                                }
                            }
                        }
                    }
                } else {
                    keep = batch.len() as u64;
                    count += keep;
                    if has_lim && keep > 0 {
                        rem_lim -= keep;
                        if rem_lim == 0 {
                            done = true;
                        }
                    }
                }
                if keep > 0 {
                    let eo: Vec<u64> = Vec::new();
                    if stage_emit && !o.score {
                        emit_plain_stream(
                            text,
                            &batch,
                            &eo,
                            false,
                            keep,
                            sep == term_byte,
                            term_byte,
                            sv,
                        )?;
                    } else if stage_emit {
                        emit_scored_stream(
                            text,
                            &batch,
                            &eo,
                            false,
                            keep,
                            0,
                            sep == term_byte,
                            term_byte,
                            sv,
                        )?;
                    } else {
                        for i in 0u64..keep {
                            let h: heme_fuzzy::ScanHit = batch[i as usize];
                            emit_compiled(
                                out,
                                o,
                                &mut m,
                                groups,
                                specs,
                                slot_v,
                                raw_n,
                                &text[h.start as usize..hit_raw_end(h) as usize],
                                &text[h.start as usize..hit_match_end(h) as usize],
                                h.score,
                                &mut pos_buf,
                            );
                            flush_if_full(out, stream)?;
                        }
                    }
                }
                if done {
                    pos = n;
                    break;
                }
                if np == pos && batch.is_empty() {
                    break;
                }
                pos = np;
            }
        }
    }
    if pos < n {
        let mut cursor = Records { pos, stop: n };
        while let Some(h) =
            records_next_hit_with(&mut cursor, text, &plan, sep, goal, slot_v, &mut m, &mut ms)
        {
            if record_hit(
                text,
                h.start,
                hit_raw_end(h),
                hit_match_end(h),
                h.score,
                o,
                limit,
                do_sort,
                use_heap,
                plain_emit,
                term_byte,
                stream,
                groups,
                specs,
                slot_v,
                raw_n,
                &mut m,
                &mut hits,
                out,
                &mut pos_buf,
                &mut count,
            )? {
                break;
            }
        }
    }
    if do_sort && (!hits.is_empty() || matches!(ord_opt, Some(_))) {
        if matches!(ord_opt, None) && !use_heap && (!stage_emit || (!par_done && want_pack != 0)) {
            ord_opt = bucket_order_mode(&hits, want_pack, &mut score_high);
        }
        let has_ord: bool = matches!(ord_opt, Some(_));
        if !has_ord {
            rt::sure(rt::vec_::sort_unstable_by(
                &mut hits,
                |&a, &b| -> Result<_, std::convert::Infallible> {
                    if a.score != b.score {
                        Ok(b.score.cmp(&a.score))
                    } else if hit_mlen(a) != hit_mlen(b) {
                        Ok(hit_mlen(a).cmp(&hit_mlen(b)))
                    } else {
                        Ok(a.start.cmp(&b.start))
                    }
                },
            ));
        }
        let ord_v: Vec<u64> = match ord_opt {
            Some(v) => v,
            None => Vec::new(),
        };
        let ord_s = &ord_v[..];
        let avail: u64 = if has_ord {
            ord_s.len() as u64
        } else {
            hits.len() as u64
        };
        let emit_n = match limit {
            Some(lim) if avail > lim => lim,
            Some(_) | None => avail,
        };
        if stage_emit {
            if stage.is_empty() {
                *stage = vec![0; STAGE_CAP as usize];
            }
            let sv = &mut stage[..STAGE_CAP as usize];
            if !o.score {
                emit_plain_stream(
                    text,
                    &hits,
                    ord_s,
                    has_ord,
                    emit_n,
                    sep == term_byte,
                    term_byte,
                    sv,
                )?;
            } else {
                emit_scored_stream(
                    text,
                    &hits,
                    ord_s,
                    has_ord,
                    emit_n,
                    score_high,
                    sep == term_byte,
                    term_byte,
                    sv,
                )?;
            }
        } else if plain_emit {
            for i in 0..emit_n {
                let h: heme_fuzzy::ScanHit = if has_ord {
                    hits[ord_s[i as usize] as usize]
                } else {
                    hits[i as usize]
                };
                rt::push_bytes(out, &text[h.start as usize..hit_raw_end(h) as usize]);
                rt::push_byte(out, term_byte);
            }
        } else {
            for i in 0..emit_n {
                let h: heme_fuzzy::ScanHit = if has_ord {
                    hits[ord_s[i as usize] as usize]
                } else {
                    hits[i as usize]
                };
                emit_compiled(
                    out,
                    o,
                    &mut m,
                    groups,
                    specs,
                    slot_v,
                    raw_n,
                    &text[h.start as usize..hit_raw_end(h) as usize],
                    &text[h.start as usize..hit_match_end(h) as usize],
                    h.score,
                    &mut pos_buf,
                );
                flush_if_full(out, stream)?;
            }
        }
    }
    if stream && !out.is_empty() {
        write_stdout_checked(out)?;
        out.clear();
    }
    Ok(count)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StdioMode {
    Buffered,
    NativeStream,
    NativeFile(Option<FileId>),
}

/// Stats an inherited raw descriptor (stdin or stdout) without closing it.
pub(crate) fn stat_raw_fd(raw: i32) -> Option<Stat> {
    if raw < 0 {
        return None;
    }
    let fd: Fd = rt::os::from_raw(raw);
    let st: Option<Stat> = rt::sys::fs::stat_fd(fd).ok();
    let _ = rt::os::into_raw(fd);
    st
}

/// Whether input may alias a regular-file stdout. Fails closed when `stat_fd` failed or either
/// regular file lacks a `FileId` (for example FAT32/exFAT).
pub(crate) fn may_alias_regular(in_st: Option<Stat>, out_id: Option<FileId>) -> bool {
    let Some(s) = in_st else {
        return true;
    };
    if !matches!(s.kind, FileKind::File) {
        return false;
    }
    match (s.file_id(), out_id) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    }
}

#[derive(Debug)]
pub(crate) enum StreamInput {
    Stdin,
    File { fd: Fd, label: Str },
}

pub(crate) fn close_stream_input(src: StreamInput) {
    match src {
        StreamInput::Stdin => {}
        StreamInput::File { fd, .. } => rt::sys::fs::close_quiet(fd),
    }
}

pub(crate) fn read_stream_some(
    src: &StreamInput,
    buf: &mut Bytes,
    max_bytes: u64,
) -> Result<u64, IoError> {
    match src {
        StreamInput::Stdin => {
            Ok(rt::sys::stdio::read_in_max(buf, max_bytes).map_err(|e| e.with_path("<stdin>"))?)
        }
        StreamInput::File { fd, label } => {
            Ok(rt::sys::fs::read_some_max(*fd, buf, max_bytes).map_err(|e| e.with_path(label))?)
        }
    }
}

/// Next whole-record span end in `data[pos..]`, capped at `max_bytes` save one oversized record.
pub(crate) fn next_stream_span(data: &[u8], pos: u64, sep: u8, max_bytes: u64) -> u64 {
    let n = data.len() as u64;
    if n - pos <= max_bytes {
        return n;
    }
    let hi = pos + max_bytes;
    if let Some(rel) = rt::bytes::rfind_byte(&data[pos as usize..hi as usize], sep) {
        return pos + rel + 1;
    }
    let at = rt::bytes::find_byte(data, hi, n, sep);
    if at < n { at + 1 } else { n }
}

/// Drops `buf[0..cut]`, shrinking back to `STREAM_MAX_BYTES` after an oversized record.
pub(crate) fn consume_stream_buf(buf: &mut Bytes, cut: u64) {
    let tail = buf.len() as u64 - cut;
    if buf.capacity() as u64 > STREAM_MAX_BYTES * 2 && tail <= STREAM_MAX_BYTES {
        let mut fresh = Bytes::with_capacity(STREAM_MAX_BYTES as usize);
        if tail > 0 {
            rt::push_bytes(&mut fresh, &buf[cut as usize..buf.len()]);
        }
        *buf = fresh;
    } else {
        buf.drain(..cut as usize);
    }
}

pub(crate) fn run_filter_chunk(
    text: &[u8],
    o: &Options,
    limit: Option<u64>,
    out: &mut Bytes,
    stage: &mut Vec<u8>,
) -> Result<u64, OutFault> {
    Ok(match filter_chunk(text, o, limit, out, stage, true) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => {
            if matches!(kind, IoKind::BrokenPipe) {
                return Err(OutFault::BrokenPipe);
            } else {
                return Err(OutFault::Io(kind));
            }
        }
    })
}

/// Streams `--no-sort` in reused whole-record chunks (256 KiB doubling to 4 MiB under `--limit`,
/// jumping to 4 MiB otherwise), buffering to EOF first if input may alias native stdout.
pub(crate) fn stream_nosort(
    o: &Options,
    stdio: StdioMode,
) -> Result<bool, rt::OneOf2<IoError, OutFault>> {
    let mut in_st: Option<Stat> = None;
    let src: StreamInput = if o.has_file {
        let eff_path = effective_path(o);
        let label = eff_path.display_safe();
        let fd = rt::sys::fs::open_os(&eff_path, OpenHow::Read).map_err(rt::OneOf2::A)?;
        if matches!(stdio, StdioMode::NativeFile(..)) {
            in_st = rt::sys::fs::stat_fd(fd).ok();
        }
        StreamInput::File { fd, label }
    } else {
        if matches!(stdio, StdioMode::NativeFile(..)) {
            in_st = stat_raw_fd(0);
        }
        StreamInput::Stdin
    };
    let mut src_scope = Scoped::new(src, close_stream_input);
    let src = &mut *src_scope;
    let mut out = Bytes::with_capacity(rt::io::STDOUT_BUFFER_BYTES as usize);
    let mut stage: Vec<u8> = Vec::new();
    if let StdioMode::NativeFile(out_id) = stdio
        && may_alias_regular(in_st, out_id)
    {
        let in_len = if let Some(s) = in_st
            && s.len < 1_073_741_824
        {
            s.len
        } else {
            0
        };
        let mut all = Bytes::with_capacity((rt::io::STDOUT_BUFFER_BYTES + in_len) as usize);
        while read_stream_some(src, &mut all, u64::MAX).map_err(rt::OneOf2::A)? > 0 {}
        return Ok(run_filter_chunk(&all, o, o.limit, &mut out, &mut stage)
            .map_err(rt::OneOf2::B)?
            > 0);
    }
    let sep: u8 = if o.read0 { 0 } else { b'\n' };
    let mut target: u64 = STAGE_CAP;
    let mut buf = Bytes::with_capacity(target as usize);
    let (mut scanned, mut rem, mut matched, mut eof) = (0u64, o.limit, false, false);
    while !eof {
        let want = if target > buf.len() as u64 {
            (target - buf.len() as u64).max(rt::sys::READ_SPARE)
        } else {
            STAGE_CAP
        };
        if (buf.capacity() as u64 - buf.len() as u64) < want {
            bytes_reserve(&mut buf, want);
        }
        let goal_len = target.max(scanned + rt::sys::READ_SPARE);
        while (buf.len() as u64) < goal_len {
            let room = (buf.capacity() as u64).min(goal_len) - buf.len() as u64;
            if buf.len() as u64 > scanned && room < rt::sys::READ_SPARE {
                break;
            }
            let max_read = if (buf.len() as u64) < target {
                goal_len - buf.len() as u64
            } else {
                STREAM_MAX_BYTES
            };
            if read_stream_some(src, &mut buf, max_read).map_err(rt::OneOf2::A)? == 0 {
                eof = true;
                break;
            }
        }
        let cut: u64 = if eof {
            buf.len() as u64
        } else if let Some(rel) = rt::bytes::rfind_byte(&(&buf)[scanned as usize..buf.len()], sep) {
            scanned + rel + 1
        } else {
            0
        };
        if cut == 0 {
            scanned = buf.len() as u64;
        }
        let mut pos: u64 = 0;
        while pos < cut {
            let end = next_stream_span(&(&buf)[..cut as usize], pos, sep, STREAM_MAX_BYTES);
            let got = run_filter_chunk(
                &(&buf)[pos as usize..end as usize],
                o,
                rem,
                &mut out,
                &mut stage,
            )
            .map_err(rt::OneOf2::B)?;
            if got > 0 {
                matched = true;
                if let Some(left) = rem {
                    if left == 0 || got >= left {
                        return Ok(true);
                    }
                    rem = Some(left - got);
                }
            }
            pos = end;
        }
        if cut > 0 && !eof {
            consume_stream_buf(&mut buf, cut);
            scanned = buf.len() as u64;
        }
        target = if matches!(rem, Some(_)) {
            (target * 2).min(STREAM_MAX_BYTES)
        } else {
            STREAM_MAX_BYTES
        };
    }
    Ok(matched)
}

pub(crate) fn write_help_or_version(text: &str) -> Result<(), OutFault> {
    let ok: bool = match rt::sys::stdio::write_out_or_broken_pipe(text.as_bytes()) {
        Ok(v) => v,
        Err(IoError { kind, .. }) => return Err(OutFault::Io(kind)),
    };
    if !ok {
        return Err(OutFault::BrokenPipe);
    };
    Ok(())
}

pub(crate) fn run_options(
    o: &Options,
    stdio: StdioMode,
) -> Result<u8, rt::OneOf2<IoError, OutFault>> {
    if let Task::Help(text) = &o.task {
        write_help_or_version(text).map_err(rt::OneOf2::B)?;
        return Ok(0);
    }
    if matches!(o.task, Task::Version) {
        write_help_or_version(VERSION).map_err(rt::OneOf2::B)?;
        return Ok(0);
    }
    if let Task::Completion(script) = &o.task {
        write_help_or_version(script).map_err(rt::OneOf2::B)?;
        return Ok(0);
    }
    if !o.sort && !matches!(stdio, StdioMode::Buffered) {
        return Ok(if stream_nosort(o, stdio)? { 0 } else { 1 });
    }
    let buf: Bytes = read_all_bytes(o).map_err(rt::OneOf2::A)?;
    let mut out: Bytes = Bytes::with_capacity(rt::io::STDOUT_BUFFER_BYTES as usize);
    let mut stage: Vec<u8> = Vec::new();
    if run_filter_chunk(&buf, o, o.limit, &mut out, &mut stage).map_err(rt::OneOf2::B)? > 0 {
        Ok(0)
    } else {
        Ok(1)
    }
}

pub(crate) fn exec_raw_words_with(raw: &[Bytes], stdio: StdioMode) -> u8 {
    let err: Str = match 'try_96: {
        return match run_options(
            &(match parse_raw_args_from(raw) {
                Ok(v) => v,
                Err(e) => break 'try_96 Err(rt::OneOf3::C(e)),
            }),
            stdio,
        ) {
            Ok(v) => v,
            Err(e) => {
                break 'try_96 Err(match e {
                    rt::OneOf2::A(e) => rt::OneOf3::A(e),
                    rt::OneOf2::B(e) => rt::OneOf3::B(e),
                });
            }
        };
    } {
        Ok(v) => v,
        Err(rt::OneOf3::B(OutFault::BrokenPipe)) => return 0,
        Err(rt::OneOf3::B(OutFault::Io(kind))) => rt::text(&[&"hfzf: <stdout>: ", &kind]),
        Err(rt::OneOf3::C(RawFault::Usage)) => Str::lit("hfzf: bad arguments; see hfzf --help"),
        Err(rt::OneOf3::C(RawFault::BadUtf8(msg))) => rt::text(&[&"hfzf: ", &msg]),
        Err(rt::OneOf3::A(IoError { kind, path })) => rt::text(&[&"hfzf: ", &path, &": ", &kind]),
    };
    rt::sys::stdio::eprintln(&err);
    2
}

pub fn exec_raw_words(raw: &[Bytes]) -> u8 {
    exec_raw_words_with(raw, StdioMode::Buffered)
}

pub fn main() -> u8 {
    {
        rt::sys::process::ignore_sigpipe();
        let raw_args: Vec<Bytes> = rt::os::args_bytes();
        let out_st: Option<Stat> = { stat_raw_fd(1) };
        match out_st {
            Some(s) if matches!(s.kind, FileKind::File) => {
                exec_raw_words_with(&raw_args, StdioMode::NativeFile(s.file_id()))
            }
            Some(_) => exec_raw_words_with(&raw_args, StdioMode::NativeStream),
            None => exec_raw_words(&raw_args),
        }
    }
}
