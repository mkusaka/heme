//! ripgrep's two line shapes: the human `path:line:text` form with its colours, headings,
//! columns, byte offsets, replacements, max-column omission, and context lines, and the `--json`
//! records. One bounded window decides every context line, so whole files and streamed huge files
//! share identical formatting.
use crate::*;

mod body;
mod context;
mod multiline;
mod render;

pub use body::*;
pub use context::*;
pub use multiline::*;
pub use render::*;

/// What one output line is: the pattern matched it, or it sits beside a match as context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Match,
    Context,
}

/// Which binary-file notice ripgrep prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryNotice {
    Matches,
    StoppedAfterMatch,
}

/// Whether a file heading is the first printed output or needs a separating blank line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadingGap {
    First,
    AfterFile,
}

/// Converts a `printed_any` flag to a typed `HeadingGap`.
pub fn heading_gap(printed_any: bool) -> HeadingGap {
    if printed_any {
        HeadingGap::AfterFile
    } else {
        HeadingGap::First
    }
}

/// Prefix, colour, and truncation toggles for human line rendering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub color: bool,
    pub show_path: bool,
    pub show_line: bool,
    pub null_sep: bool,
    pub show_col: bool,
    pub show_offset: bool,
    pub crlf: bool,
    /// The byte that ends one printed record: NUL under `--null-data`, else `\n`.
    pub term: u8,
    pub trim: bool,
    pub max_columns: Option<usize>,
    pub max_columns_preview: bool,
    pub colors: ColorSpecs,
    /// `--hyperlink-format default`: wraps printed paths in an OSC-8 `file://` link.
    pub hyperlink: HyperlinkFormat,
}

impl Format {
    #[inline]
    pub fn has_match_color(self) -> bool {
        self.color && !self.colors.matched.is_empty()
    }
}

impl Format {
    #[inline]
    pub fn has_highlight_color(self) -> bool {
        self.color && !self.colors.highlight.is_empty()
    }
}

/// Whether output emits a file-path heading line above each file's matches instead of repeating
/// the path on every line.
#[inline]
pub fn use_heading(opts: &Options) -> bool {
    opts.heading && !opts.json && !opts.vimgrep && matches!(opts.mode, Mode::Lines)
}

/// The byte that ends one printed record: NUL under `--null-data`, else `\n`. Inter-file gaps are
/// records too, so they use it as well rather than a stray newline.
pub fn record_term(opts: &Options) -> u8 {
    if opts.null_data { 0 } else { NL }
}

/// Builds a line `Format` from `opts` and resolved `color` (suppressing per-line path when
/// heading mode prints the path once per file).
#[inline]
pub fn fmt_for(opts: &Options, color: bool) -> Format {
    Format {
        color,
        show_path: opts.with_filename && !use_heading(opts),
        show_line: opts.line_number,
        null_sep: opts.null_sep,
        show_col: opts.column,
        show_offset: opts.byte_offset,
        crlf: opts.crlf,
        term: record_term(opts),
        trim: opts.trim,
        max_columns: opts.max_columns,
        max_columns_preview: opts.max_columns_preview,
        colors: opts.colors,
        hyperlink: opts.hyperlink,
    }
}

/// The default colours ripgrep writes: path magenta, line number green, match bold red, then a reset.
pub const ANSI_RESET: &str = "\x1b[0m";

pub const ANSI_PATH: &str = "\x1b[0m\x1b[35m";

pub const ANSI_NUMBER: &str = "\x1b[0m\x1b[32m";

pub const ANSI_MATCH: &str = "\x1b[0m\x1b[1m\x1b[31m";

/// Appends one context-group separator line: `sep` (default `--`) unless `--no-context-separator`.
pub fn push_context_sep(out: &mut Vec<u8>, sep: Option<&str>, fmt: Format) {
    if let Some(s) = sep {
        out.extend_from_slice(s.as_bytes());
        push_line_term(out, fmt);
    }
}

pub fn push_term_color_sgr(out: &mut Vec<u8>, col: TermColor, fg: bool, intense: bool) {
    match col {
        TermColor::None => {}
        TermColor::Ansi { code } => {
            if intense {
                out.extend_from_slice(
                    (if fg {
                        "\x1b[38;5;".to_string()
                    } else {
                        "\x1b[48;5;".to_string()
                    })
                    .as_bytes(),
                );
                push_u64(out, (code + 8) as usize);
                out.push(109);
            } else {
                out.extend_from_slice(
                    (if fg {
                        "\x1b[3".to_string()
                    } else {
                        "\x1b[4".to_string()
                    })
                    .as_bytes(),
                );
                out.push(48 + code);
                out.push(109);
            }
        }
        TermColor::Ansi256 { code } => {
            out.extend_from_slice(
                (if fg {
                    "\x1b[38;5;".to_string()
                } else {
                    "\x1b[48;5;".to_string()
                })
                .as_bytes(),
            );
            push_u64(out, code as usize);
            out.push(109);
        }
        TermColor::Rgb { r, g, b } => {
            out.extend_from_slice(
                (if fg {
                    "\x1b[38;2;".to_string()
                } else {
                    "\x1b[48;2;".to_string()
                })
                .as_bytes(),
            );
            push_u64(out, r as usize);
            out.push(59);
            push_u64(out, g as usize);
            out.push(59);
            push_u64(out, b as usize);
            out.push(109);
        }
    }
}

/// Appends `termcolor::Ansi::set_color` SGR escape sequence for `spec`.
pub fn push_color_open(out: &mut Vec<u8>, spec: ColorSpec) {
    out.extend_from_slice(ANSI_RESET.as_bytes());
    if spec.bold {
        out.extend_from_slice("\x1b[1m".as_bytes());
    }
    if spec.italic {
        out.extend_from_slice("\x1b[3m".as_bytes());
    }
    if spec.underline {
        out.extend_from_slice("\x1b[4m".as_bytes());
    }
    push_term_color_sgr(out, spec.fg, true, spec.intense);
    push_term_color_sgr(out, spec.bg, false, spec.intense);
}

/// Counts visible (uncolored) output bytes in `data` for `--stats` accounting.
/// Returns `data.len` in O(1) when `!strip_ansi`; otherwise strips CSI SGR sequences (`\x1b[[0-9;]*m`).
pub fn stats_visible_len(data: &[u8], strip_ansi: bool) -> usize {
    if !strip_ansi || data.is_empty() {
        return data.len();
    }
    let mut visible: usize = 0;
    let mut i: usize = 0;
    while i < data.len() {
        let esc = find_byte(data, i, data.len(), 27);
        visible += esc - i;
        if esc >= data.len() {
            break;
        }
        if esc + 2 < data.len() && data[esc + 1] == 91 {
            let mut k = esc + 2;
            while k < data.len() && ((data[k] >= 48 && data[k] <= 57) || data[k] == 59) {
                k += 1;
            }
            if k < data.len() && data[k] == 109 {
                i = k + 1;
                continue;
            }
        }
        visible += 1;
        i = esc + 1;
    }
    visible
}

/// Appends `x` in decimal.
pub fn push_num(out: &mut Vec<u8>, x: usize) {
    push_u64(out, x);
}

/// Appends the record terminator path and count lists share: `\r\n` under `--crlf`, else `\n`.
/// `--files` keeps its plain `\n` (its list predates line search), matching `ripgrep`.
pub fn push_list_term(out: &mut Vec<u8>, opts: &Options) {
    // `--null-data` ends every printed record with NUL (`--files` is a plain list and keeps `\n`).
    if opts.null_data && !matches!(opts.mode, Mode::Files) {
        out.push(0);
        return;
    }
    if opts.crlf && !matches!(opts.mode, Mode::Files) {
        out.push(13);
    }
    out.push(NL);
}

/// Writes `path` followed by NUL (`-0`) or the list terminator (`--files`, `-l`,
/// `--files-without-match`). `path` is the file's raw OS bytes, written exactly.
pub fn push_path(out: &mut Vec<u8>, path: &[u8], opts: &Options, color: bool) {
    if !color && opts.path_separator.is_none() {
        out.extend_from_slice(path);
    } else {
        push_path_display(out, path, opts.path_separator, fmt_for(opts, color));
    }
    if opts.null_sep {
        out.push(0);
    } else {
        push_list_term(out, opts);
    }
}

/// Writes `path:count` (with NUL separator under `-0`), or `count` when `!opts.with_filename`,
/// through the list terminator.
pub fn push_count(out: &mut Vec<u8>, path: &[u8], n: usize, opts: &Options, color: bool) {
    if opts.with_filename {
        push_path_display(out, path, opts.path_separator, fmt_for(opts, color));
        out.push(if opts.null_sep { 0 } else { 58 });
    }
    push_u64(out, n);
    push_list_term(out, opts);
}

/// Appends `path` as a coloured/plain heading terminated by `\n` (or `\0` under `-0`),
/// preceded by a blank line when `gap` is `HeadingGap.AfterFile`; when `!show_name` (`-I --heading`),
/// only the inter-file blank line is written.
pub fn push_heading(out: &mut Vec<u8>, path: &[u8], fmt: Format, show_name: bool, gap: HeadingGap) {
    if matches!(gap, HeadingGap::AfterFile) {
        out.push(fmt.term);
    }
    if show_name {
        push_path_styled(out, path, fmt);
        if fmt.null_sep {
            out.push(0);
        } else {
            if fmt.crlf {
                out.push(13);
            }
            out.push(fmt.term);
        }
    }
}

/// Writes ripgrep's JSON `ArbitraryData` object: `{"text":"..."}` when `data` is valid UTF-8,
/// or `{"bytes":"<base64>"}` for invalid UTF-8 so byte offsets in `submatches` stay in bounds.
pub fn json_data(out: &mut Vec<u8>, data: &[u8]) {
    if std::str::from_utf8(data).is_ok() {
        reserve(out, data.len() + 12);
        out.extend_from_slice("{\"text\":".as_bytes());
        json::push_str_bytes(out, data);
        out.push(125);
    } else {
        out.extend_from_slice("{\"bytes\":\"".as_bytes());
        let mut b64 = String::new();
        enc::push_base64(&mut b64, data, data.len(), enc::Base64::Standard);
        out.extend_from_slice(b64.as_bytes());
        out.extend_from_slice("\"}".as_bytes());
    }
}

/// Streams a JSON `ArbitraryData` object through `sink` directly to fd 1 once `data` outgrows one
/// cache-resident chunk, bypassing double-copying clean runs into `sink`, and returns exact bytes
/// written. A `\0` run escapes in one tight six-bytes-per-byte loop (a 64 MiB NUL line would
/// otherwise cost 64M `find_escape` calls), and invalid UTF-8 base64s in 48 KiB chunks (a multiple
/// of 3, so every chunk encodes without padding and RAM stays O(1) for any line length).
pub fn stream_json_data(sink: &mut Vec<u8>, data: &[u8]) -> Result<usize, os::Errno> {
    // A line this small costs less to escape into one `str` than to track run by run.
    if data.len() < 4096 {
        let before = sink.len();
        json_data(sink, data);
        return Ok(sink.len() - before);
    }
    if std::str::from_utf8(data).is_ok() {
        let mut n: usize = 0;
        sink.extend_from_slice("{\"text\":\"".as_bytes());
        n += 9;
        // One reserve for the whole loop: `push_str` never reallocates while flushing.
        reserve(sink, OUT_CHUNK + 64);
        let mut i: usize = 0;
        while i < data.len() {
            let esc = json::find_escape(data, i);
            if esc > i {
                let run = &data[i..esc];
                write_bytes(sink, run)?;
                n += run.len();
            }
            if esc >= data.len() {
                break;
            }
            if data[esc] == 0 {
                // NUL (the classic binary-padding line) is the one escape worth batching.
                let mut j = esc;
                while j < data.len() && data[j] == 0 {
                    sink.extend_from_slice("\\u0000".as_bytes());
                    n += 6;
                    j += 1;
                    if sink.len() >= OUT_CHUNK {
                        flush(sink)?;
                    }
                }
                i = j;
                continue;
            }
            let eb = sink.len();
            json::push_escape_byte(sink, data[esc]);
            n += sink.len() - eb;
            if sink.len() >= OUT_CHUNK {
                flush(sink)?;
            }
            i = esc + 1;
        }
        sink.extend_from_slice("\"}".as_bytes());
        n += 2;
        if sink.len() >= OUT_CHUNK {
            flush(sink)?;
        }
        return Ok(n);
    }
    // 49152 = 48 KiB is divisible by 3: each full chunk encodes to exactly 64 KiB of RFC 4648
    // base64 with no padding, so only the final chunk can pad and memory stays O(1).
    let mut n: usize = 0;
    sink.extend_from_slice("{\"bytes\":\"".as_bytes());
    n += 10;
    let mut at: usize = 0;
    while at < data.len() {
        let take: usize = if data.len() - at > 49152 {
            49152
        } else {
            data.len() - at
        };
        let mut b64 = String::new();
        enc::push_base64(&mut b64, &data[at..at + take], take, enc::Base64::Standard);
        sink.extend_from_slice(b64.as_bytes());
        n += b64.len();
        at += take;
        if sink.len() >= OUT_CHUNK {
            flush(sink)?;
        }
    }
    sink.extend_from_slice("\"}".as_bytes());
    n += 2;
    if sink.len() >= OUT_CHUNK {
        flush(sink)?;
    }
    Ok(n)
}

/// Streams one huge JSON `match` record directly to fd 1 without growing `sink` to `text.len`,
/// returning exact bytes emitted for `bytes_printed` accounting.
pub fn stream_json_line_record(
    sink: &mut Vec<u8>,
    path: &[u8],
    show_line: bool,
    number: usize,
    offset: usize,
    text: &[u8],
    subs: &[Submatch],
    replace: Option<&str>,
    e: &Engine,
) -> Result<usize, os::Errno> {
    let mut emitted: usize = 0;
    let b0 = sink.len();
    sink.extend_from_slice("{\"type\":\"match\",\"data\":{\"path\":".as_bytes());
    json_data(sink, path);
    sink.extend_from_slice(",\"lines\":".as_bytes());
    emitted += sink.len() - b0;
    emitted += stream_json_data(sink, text)?;
    let b1 = sink.len();
    sink.extend_from_slice(",\"line_number\":".as_bytes());
    if show_line {
        push_num(sink, number);
    } else {
        sink.extend_from_slice("null".as_bytes());
    }
    sink.extend_from_slice(",\"absolute_offset\":".as_bytes());
    push_num(sink, offset);
    sink.extend_from_slice(",\"submatches\":[".as_bytes());
    emitted += sink.len() - b1;
    let body = &text[..line_body_len(text)];
    let caps = match replace {
        Some(tpl) => {
            if !subs.is_empty() {
                line_captures_for(body, tpl, e)
            } else {
                Vec::new()
            }
        }
        None => Vec::new(),
    };
    let mut rep = Vec::new();
    let mut pcre_cur = PcreReplayCursor::default();
    for k in 0..subs.len() {
        let sm = subs[k];
        let bk = sink.len();
        if k > 0 {
            sink.push(b',');
        }
        sink.extend_from_slice("{\"match\":".as_bytes());
        emitted += sink.len() - bk;
        emitted += stream_json_data(sink, &text[sm.start..sm.end])?;
        if let Some(tpl) = replace {
            rep.clear();
            push_expanded_match_cur(&mut rep, body, sm, k, &caps, tpl, e, &mut pcre_cur);
            let br = sink.len();
            sink.extend_from_slice(",\"replacement\":".as_bytes());
            emitted += sink.len() - br;
            emitted += stream_json_data(sink, &rep[..])?;
        }
        let be = sink.len();
        sink.extend_from_slice(",\"start\":".as_bytes());
        push_num(sink, sm.start);
        sink.extend_from_slice(",\"end\":".as_bytes());
        push_num(sink, sm.end);
        sink.push(125);
        emitted += sink.len() - be;
        if sink.len() >= OUT_CHUNK {
            flush(sink)?;
        }
    }
    let bf = sink.len();
    sink.extend_from_slice("]}}\n".as_bytes());
    emitted += sink.len() - bf;
    if sink.len() >= OUT_CHUNK {
        flush(sink)?;
    }
    Ok(emitted)
}

/// Appends ripgrep's binary-file notice (`binary file matches` for explicit CLI files, or
/// `WARNING: stopped searching binary file after match` when a NUL appears after output).
pub fn push_binary_notice(
    out: &mut Vec<u8>,
    path: &[u8],
    fmt: Format,
    notice: BinaryNotice,
    at: usize,
) {
    if fmt.show_path {
        push_path_styled(out, path, fmt);
        out.extend_from_slice(": ".as_bytes());
    }
    match notice {
        BinaryNotice::StoppedAfterMatch => {
            out.extend_from_slice("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset ".as_bytes());
        }
        BinaryNotice::Matches => {
            out.extend_from_slice(
                "binary file matches (found \"\\0\" byte around offset ".as_bytes(),
            );
        }
    }
    push_u64(out, at);
    out.extend_from_slice(")\n".as_bytes());
}

/// The path a JSON record names: `rg` keeps the file's real path there, so `--path-separator`
/// rewrites displayed paths only and never `path.text` in `--json` output.
#[inline]
pub fn json_path(path: &[u8], _opts: &Options) -> Vec<u8> {
    path_bytes(path)
}

/// `path` with every separator replaced by `sep` (`--path-separator`). Raw bytes in and out:
/// separators are spliced one byte at a time, so a non-UTF-8 name crosses over unchanged.
pub fn shown_path_bytes_in(flavor: path::PathFlavor, path: &[u8], sep: Option<u8>) -> Vec<u8> {
    let Some(s) = sep else {
        return path_bytes(path);
    };
    let mut out = Vec::with_capacity(path.len() + 8);
    let mut run_start: usize = 0;
    for k in 0..path.len() {
        if path::is_sep_in(flavor, path[k]) {
            if k > run_start {
                out.extend_from_slice(&path[run_start..k]);
            }
            out.push(s);
            run_start = k + 1;
        }
    }
    if run_start < path.len() {
        out.extend_from_slice(&path[run_start..]);
    }
    out
}

pub fn shown_path_bytes(path: &[u8], sep: Option<u8>) -> Vec<u8> {
    shown_path_bytes_in(path::host_flavor(), path, sep)
}

/// Writes `path` after `--path-separator` rewriting: with no separator the raw bytes stream
/// straight out, and only a set separator builds a spliced copy.
pub fn push_path_display(out: &mut Vec<u8>, path: &[u8], sep: Option<u8>, fmt: Format) {
    match sep {
        None => {
            push_path_styled(out, path, fmt);
        }
        Some(_) => {
            let shown = shown_path_bytes(path, sep);
            push_path_styled(out, &shown[..], fmt);
        }
    }
}

/// Writes a heading for `path` with `--path-separator` applied: raw bytes stream straight out
/// when no separator is set, and only a set separator builds a spliced copy.
pub fn push_heading_display(
    out: &mut Vec<u8>,
    path: &[u8],
    sep: Option<u8>,
    fmt: Format,
    show_name: bool,
    gap: HeadingGap,
) {
    match sep {
        None => {
            push_heading(out, path, fmt, show_name, gap);
        }
        Some(_) => {
            let shown = shown_path_bytes(path, sep);
            push_heading(out, &shown[..], fmt, show_name, gap);
        }
    }
}

/// Percent-encodes one raw path byte for an OSC-8 `file://` URL: only RFC 3986 unreserved
/// bytes plus `/` and `:` pass literally (with `\` mapped to `/` on Windows). Every control byte
/// (ESC, BEL, C0/C1, DEL), whitespace, `%`, `#`, `?`, and non-ASCII byte becomes `%XX`, so a
/// crafted filename can never terminate or inject into the OSC-8 escape sequence.
pub fn push_osc8_url_byte(out: &mut Vec<u8>, b: u8) {
    if b.is_ascii_digit()
        || b.is_ascii_uppercase()
        || b.is_ascii_lowercase()
        || b == b'/'
        || b == b':'
        || b == b'-'
        || b == b'.'
        || b == b'_'
        || b == b'~'
    {
        out.push(b);
    } else if b == b'\\' && os::target_os() == 2 {
        out.push(b'/');
    } else {
        out.push(b'%');
        out.push(hex_digit_upper((b >> 4) as usize));
        out.push(hex_digit_upper(b as usize));
    }
}

/// Writes `path` (raw OS bytes) wrapped in an OSC-8 `file://` hyperlink under
/// `--hyperlink-format default` with colour on.
pub fn push_path_styled(out: &mut Vec<u8>, path: &[u8], fmt: Format) {
    let link = fmt.color && matches!(fmt.hyperlink, HyperlinkFormat::Default);
    if link {
        out.extend_from_slice("\x1b]8;;file://".as_bytes());
        for i in 0..path.len() {
            push_osc8_url_byte(out, path[i]);
        }
        out.extend_from_slice("\x1b\\".as_bytes());
    }
    if fmt.color {
        push_color_open(out, fmt.colors.path);
    }
    out.extend_from_slice(path);
    if fmt.color {
        out.extend_from_slice(ANSI_RESET.as_bytes());
    }
    if link {
        out.extend_from_slice("\x1b]8;;\x1b\\".as_bytes());
    }
}

/// Writes a match line's `path`, `line`, `column`, and `byte_offset` prefixes.
#[inline]
pub fn push_match_prefix(
    out: &mut Vec<u8>,
    path: &[u8],
    number: usize,
    col: Option<usize>,
    offset: usize,
    field_sep: &[u8],
    fmt: Format,
) {
    push_prefix_at(
        out,
        path,
        number,
        col,
        offset,
        LineKind::Match,
        field_sep,
        field_sep,
        fmt,
    );
}

/// Writes optional `path`, `line`, `column` (match lines only), and `byte_offset` prefixes.
pub fn push_prefix_at(
    out: &mut Vec<u8>,
    path: &[u8],
    number: usize,
    col: Option<usize>,
    offset: usize,
    kind: LineKind,
    field_sep: &[u8],
    ctx_sep: &[u8],
    fmt: Format,
) {
    let sep = if matches!(kind, LineKind::Match) {
        field_sep
    } else {
        ctx_sep
    };
    reserve_record(out, 0);
    if fmt.show_path {
        push_path_styled(out, path, fmt);
        if fmt.null_sep {
            out.push(0);
        } else {
            out.extend_from_slice(sep);
        }
    }
    if fmt.show_line {
        if fmt.color {
            push_color_open(out, fmt.colors.line);
        }
        push_u64(out, number);
        if fmt.color {
            out.extend_from_slice(ANSI_RESET.as_bytes());
        }
        out.extend_from_slice(sep);
    }
    if fmt.show_col
        && let Some(c) = col
    {
        if fmt.color {
            push_color_open(out, fmt.colors.column);
        }
        push_u64(out, c);
        if fmt.color {
            out.extend_from_slice(ANSI_RESET.as_bytes());
        }
        out.extend_from_slice(sep);
    }
    if fmt.show_offset {
        if fmt.color {
            push_color_open(out, fmt.colors.column);
        }
        push_u64(out, offset);
        if fmt.color {
            out.extend_from_slice(ANSI_RESET.as_bytes());
        }
        out.extend_from_slice(sep);
    }
}
