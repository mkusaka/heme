//! `apps/bdiff/options.blood`.
use crate::*;

#[derive(Debug)]
pub enum Fault {
    Usage,
    Bad(Str),
    TooManyLabels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Normal,
    Unified,
    Context,
    Columns,
    Ed,
    ForwardEd,
    Rcs,
}

#[derive(Debug)]
pub struct Options {
    pub style: Style,
    pub context: u64,
    pub width: u64,
    pub left_column: bool,
    pub suppress_common: bool,
    pub comparison: heme_diff_lib::Options,
    pub presentation: heme_diff_lib::Presentation,
    pub color: ColorMode,
    pub label_a: Option<OsPath>,
    pub label_b: Option<OsPath>,
    pub brief: bool,
    pub report_identical: bool,
    pub recursive: bool,
    pub new_file: bool,
    pub no_dereference: bool,
    pub text: bool,
    pub strip_cr: bool,
    pub stat: bool,
    pub apply: bool,
    pub check: bool,
    pub out: Option<OsPath>,
    pub help: bool,
    pub version: bool,
    pub operands: Vec<OsPath>,
    pub switches: Bytes,
    pub(crate) time_layout: TimeLayout,
}

impl Options {
    pub fn ignores(&self) -> bool {
        self.comparison.normalizes() || self.comparison.ignore_blank || self.strip_cr
    }
}

impl Options {
    pub fn margin(&self) -> u64 {
        if !self.stat && matches!(self.style, Style::Unified | Style::Context) {
            self.context
        } else {
            0
        }
    }
}

#[derive(Debug)]
pub(crate) struct Cli {
    pub(crate) normal: bool,
    pub(crate) unified_flag: bool,
    pub(crate) unified: Vec<Str>,
    pub(crate) context_flag: bool,
    pub(crate) context: Vec<Str>,
    pub(crate) ed: bool,
    pub(crate) forward_ed: bool,
    pub(crate) rcs: bool,
    pub(crate) side_by_side: bool,
    pub(crate) width: Vec<Str>,
    pub(crate) left_column: bool,
    pub(crate) suppress_common_lines: bool,
    pub(crate) label: Vec<Str>,
    pub(crate) brief: bool,
    pub(crate) report_identical_files: bool,
    pub(crate) recursive: bool,
    pub(crate) new_file: bool,
    pub(crate) no_dereference: bool,
    pub(crate) text: bool,
    pub(crate) minimal: bool,
    pub(crate) ignore_case: bool,
    pub(crate) ignore_all_space: bool,
    pub(crate) ignore_space_change: bool,
    pub(crate) ignore_trailing_space: bool,
    pub(crate) ignore_blank_lines: bool,
    pub(crate) strip_trailing_cr: bool,
    pub(crate) expand_tabs: bool,
    pub(crate) initial_tab: bool,
    pub(crate) suppress_blank_empty: bool,
    pub(crate) color: Vec<ColorMode>,
    pub(crate) stat: bool,
    pub(crate) apply: bool,
    pub(crate) check: bool,
    pub(crate) output: Vec<Str>,
    pub(crate) files: Vec<Str>,
}

pub fn usage() -> Str {
    match 'try_1: {
        let _ = match heme_cli::parse_versioned::<Cli>("hdiff", VERSION, &vec![Str::lit("--help")])
        {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(Str::new())
    } {
        Ok(v) => v,
        Err(u) => u.message,
    }
}

pub(crate) fn arg_text(raw: &[u8]) -> Result<Str, Fault> {
    Ok(bytes_to_str(raw).map_err(|_| Fault::Usage)?)
}

pub(crate) fn argument_error(err: &heme_cli::ParseError, args: &[Str]) -> Fault {
    match err {
        heme_cli::ParseError::UnknownFlag { flag, .. } => {
            if flag.len() == 2 && flag.as_bytes()[1] != b'-' {
                return Fault::Bad(rt::text(&[
                    &"invalid option -- '",
                    &rt::text::from_scalar(flag.as_bytes()[1] as u32),
                    &"'",
                ]));
            }
            for arg in args.iter() {
                if arg.len() > flag.len()
                    && arg.as_bytes()[flag.len()] == b'='
                    && arg.starts_with(&**flag)
                {
                    return Fault::Bad(rt::text(&[&"unrecognized option '", &arg, &"'"]));
                }
            }
            Fault::Bad(rt::text(&[&"unrecognized option '", &flag, &"'"]))
        }
        heme_cli::ParseError::MissingValue { flag, .. } => {
            if flag.len() == 2 {
                return Fault::Bad(rt::text(&[
                    &"option requires an argument -- '",
                    &rt::text::from_scalar(flag.as_bytes()[1] as u32),
                    &"'",
                ]));
            }
            Fault::Bad(rt::text(&[&"option '", &flag, &"' requires an argument"]))
        }
        heme_cli::ParseError::UnexpectedValue { flag, .. } => Fault::Bad(rt::text(&[
            &"option '",
            &flag,
            &"' doesn't allow an argument",
        ])),
        heme_cli::ParseError::InvalidValue { flag, raw, .. } => {
            if flag == "--color" {
                Fault::Bad(rt::text(&[&"invalid color '", &raw, &"'"]))
            } else {
                Fault::Usage
            }
        }
        _ => Fault::Usage,
    }
}

/// GNU uses the largest explicitly requested context; bare -u/-c request
/// three. Clamp arbitrarily many decimal digits instead of overflowing.
pub(crate) fn number(s: &str, name: &str) -> Result<u64, Fault> {
    let mut at: u64 = 0;
    while at < s.len() as u64
        && (s.as_bytes()[at as usize] == b' '
            || (s.as_bytes()[at as usize] >= 9 && s.as_bytes()[at as usize] <= 13))
    {
        at += 1;
    }
    let negative = at < s.len() as u64 && s.as_bytes()[at as usize] == b'-';
    if at < s.len() as u64 && (negative || s.as_bytes()[at as usize] == b'+') {
        at += 1;
    }
    if at > 0 && at == s.len() as u64 {
        return Err(Fault::Bad(rt::text(&[&"invalid ", &name, &" '", &s, &"'"])));
    }
    let mut n: u64 = 0;
    while at < s.len() as u64 {
        let c = s.as_bytes()[at as usize];
        if c < b'0' || c > b'9' {
            return Err(Fault::Bad(rt::text(&[&"invalid ", &name, &" '", &s, &"'"])));
        }
        let digit = (c - b'0') as u64;
        n = if n > (u64::MAX - digit) / 10 {
            u64::MAX
        } else {
            n * 10 + digit
        };
        at += 1;
    }
    if negative && n != 0 {
        return Err(Fault::Bad(rt::text(&[&"invalid ", &name, &" '", &s, &"'"])));
    }
    Ok(n)
}

pub(crate) fn style(c: &Cli, o: &mut Options, old_context: Option<u64>) -> Result<(), Fault> {
    let mut count: u64 = 0;
    if c.normal {
        count += 1;
    }
    if c.unified_flag || !c.unified.is_empty() {
        o.style = Style::Unified;
        count += 1;
    }
    if c.context_flag || !c.context.is_empty() {
        o.style = Style::Context;
        count += 1;
    }
    if c.ed {
        o.style = Style::Ed;
        count += 1;
    }
    if c.forward_ed {
        o.style = Style::ForwardEd;
        count += 1;
    }
    if c.rcs {
        o.style = Style::Rcs;
        count += 1;
    }
    if c.side_by_side {
        o.style = Style::Columns;
        count += 1;
    }
    if count > 1 {
        return Err(Fault::Bad(Str::lit("conflicting output style options")));
    }
    let mut n: u64 = if c.unified_flag || c.context_flag {
        3
    } else {
        0
    };
    for s in c.unified.iter() {
        n = n.max(number(s, "context length")?);
    }
    for s in c.context.iter() {
        n = n.max(number(s, "context length")?);
    }
    if matches!(o.style, Style::Unified | Style::Context) {
        o.context = n;
    }
    if let Some(value) = old_context {
        o.context = if c.unified.len() + c.context.len() > 0 {
            n.max(value)
        } else {
            value
        };
    }
    for s in c.width.iter() {
        o.width = number(s, "width")?;
        if o.width == 0 || (matches!(o.style, Style::Columns) && o.width > 2147483647) {
            return Err(Fault::Bad(rt::text(&[&"invalid width '", &s, &"'"])));
        }
    }
    o.left_column = c.left_column;
    o.suppress_common = c.suppress_common_lines;
    Ok(())
}

pub(crate) fn set_options(c: &Cli, o: &mut Options, old_context: Option<u64>) -> Result<(), Fault> {
    style(c, o, old_context)?;
    o.comparison = heme_diff_lib::Options {
        space: if c.ignore_all_space {
            heme_diff_lib::Space::All
        } else if c.ignore_space_change {
            heme_diff_lib::Space::Change
        } else if c.ignore_trailing_space {
            heme_diff_lib::Space::Trailing
        } else {
            heme_diff_lib::Space::Exact
        },
        algorithm: if c.minimal {
            heme_diff_lib::Algorithm::Minimal
        } else {
            heme_diff_lib::Algorithm::Standard
        },
        ignore_case: c.ignore_case,
        ignore_blank: c.ignore_blank_lines,
    };
    o.presentation = heme_diff_lib::Presentation {
        expand_tabs: c.expand_tabs,
        initial_tab: c.initial_tab,
        suppress_blank_empty: c.suppress_blank_empty,
        color: false,
    };
    if !c.color.is_empty() {
        o.color = c.color[c.color.len() - 1];
    }
    o.recursive = c.recursive;
    o.new_file = c.new_file;
    o.no_dereference = c.no_dereference;
    o.brief = c.brief;
    o.report_identical = c.report_identical_files;
    o.text = c.text;
    o.strip_cr = c.strip_trailing_cr;
    o.stat = c.stat;
    o.apply = c.apply;
    o.check = c.check;
    Ok(())
}

/// Remember original spellings for the `diff ...` line before each directory
/// patch. Switch arguments use shell quoting; patch filenames use C quoting.
pub(crate) fn remember(out: &mut Bytes, token: &[u8]) {
    rt::push_byte(out, b' ');
    push_shell_quoted(out, token, PathFlavor::Posix);
}

/// Append `token` with POSIX shell quoting, leaving plain tokens unquoted.
/// Under `PathFlavor.Windows`, native `'\\'` separators do not trigger quoting, but a trailing or
/// doubled `'\\'` still disables double quoting so it cannot escape the closing quote or collapse.
pub(crate) fn push_shell_quoted(out: &mut Bytes, token: &[u8], flavor: PathFlavor) {
    let win = matches!(flavor, PathFlavor::Windows);
    let mut apostrophe = false;
    let mut quotes = token.is_empty();
    let mut double_ok = true;
    for i in 0..token.len() as u64 {
        let c = token[i as usize];
        if c == 39 {
            apostrophe = true;
            continue;
        }
        if c == b' ' {
            quotes = true;
            continue;
        }
        let special = match c {
            b'\t' | b'\n' | b'\r' | b'!' | b'"' | b'$' | b'&' | b'(' | b')' | b'*' | b';'
            | b'<' | b'=' | b'>' | b'?' | b'[' | b'^' | b'`' | b'|' => true,
            b'\\' => !win,
            b'#' | b'~' => i == 0,
            b'{' | b'}' => token.len() == 1,
            _ => false,
        };
        if special {
            quotes = true;
        }
        let unsafe_dquote_bs =
            c == b'\\' && (i + 1 == token.len() as u64 || token[(i + 1) as usize] == b'\\');
        if special
            || unsafe_dquote_bs
            || c < b' '
            || c >= 127
            || c == b'{'
            || c == b'}'
            || c == b'~'
            || c == b'#'
        {
            double_ok = false;
        }
    }
    if !quotes && !apostrophe {
        rt::push_bytes(out, token);
        return;
    }
    if apostrophe && double_ok {
        rt::push_byte(out, b'"');
        rt::push_bytes(out, token);
        rt::push_byte(out, b'"');
        return;
    }
    rt::push_byte(out, 39);
    for &c in token.iter() {
        if c == 39 {
            rt::push_bytes(out, "'\\''".as_bytes());
        } else {
            rt::push_byte(out, c);
        }
    }
    rt::push_byte(out, 39);
}

/// hand: cli.matches_bytes keeps raw bytes only in slots that opt in (OsPath and
/// cli.RawOperand fields, or cli.ArgOptions.raw_bytes / raw_pair_value on a hand-built spec),
/// and cli has no -NUM context flags or switch capture for `remember`. Keep raw operands, -L
/// and -o here; feed option syntax and scalar values to the derived CLI.
pub(crate) fn take_value<'a>(
    words: &'a Vec<Bytes>,
    i: &mut u64,
    token: &'a [u8],
    pos: u64,
) -> &'a [u8] {
    if pos <= token.len() as u64 {
        return &token[pos as usize..token.len()];
    }
    *i += 1;
    &words[*i as usize]
}

pub(crate) fn record_value(
    o: &mut Options,
    short: u8,
    value: &[u8],
    args: &mut Vec<Str>,
) -> Result<(), Fault> {
    if short == b'L' {
        let path = rt::OsPath::from_bytes(value);
        if matches!(o.label_a, None) {
            o.label_a = Some(path);
            Ok(())
        } else if matches!(o.label_b, None) {
            o.label_b = Some(path);
            Ok(())
        } else {
            Err(Fault::TooManyLabels)
        }
    } else if short == b'o' {
        o.out = Some(rt::OsPath::from_bytes(value));
        Ok(())
    } else if value.is_empty() {
        if short == b'W' {
            return Err(Fault::Bad(Str::lit("invalid width ''")));
        }
        args.push(if short == b'U' {
            Str::lit("-U0")
        } else {
            Str::lit("-C0")
        });
        Ok(())
    } else {
        args.push(rt::text(&[
            &"-",
            &rt::text::from_scalar(short as u32),
            &arg_text(value)?,
        ]));
        Ok(())
    }
}

pub(crate) fn long_value(name: &[u8]) -> Option<u8> {
    if rt::bytes::eq(name, b"--label") {
        return Some(b'L');
    }
    if rt::bytes::eq(name, b"--output") {
        return Some(b'o');
    }
    if rt::bytes::eq(name, b"--width") {
        return Some(b'W');
    }
    None
}

pub(crate) fn scan_options(
    words: &Vec<Bytes>,
    o: &mut Options,
    args: &mut Vec<Str>,
) -> Result<Option<u64>, Fault> {
    let mut literal = false;
    let mut old_context: Option<u64> = None;
    let mut i: u64 = 0;
    while i < words.len() as u64 {
        let raw = &words[i as usize];
        let n = raw.len() as u64;
        if literal || n < 2 || raw[0] != b'-' {
            o.operands.push(rt::OsPath::from_bytes(raw));
            i += 1;
            continue;
        }
        remember(&mut o.switches, raw);
        if rt::bytes::eq(raw, b"--") {
            literal = true;
        } else if rt::bytes::eq(raw, b"--unified") {
            args.push(Str::lit("-u"));
        } else if rt::bytes::eq(raw, b"--context") {
            args.push(Str::lit("-c"));
        } else if rt::bytes::eq(raw, b"--unified-flag") || rt::bytes::eq(raw, b"--context-flag") {
            return Err(Fault::Usage);
        } else if raw[1] == b'-' {
            let eq = rt::bytes::find_byte(raw, 2, n, b'=');
            if let Some(k) = long_value(&raw[..eq as usize])
                && (eq < n || i + 1 < words.len() as u64)
            {
                let value = take_value(words, &mut i, raw, eq + 1);
                if eq == n {
                    remember(&mut o.switches, value);
                }
                record_value(o, k, value, args)?;
            } else {
                args.push(arg_text(raw)?);
            }
        } else {
            let mut j: u64 = 1;
            while j < n {
                let k = raw[j as usize];
                if k == b'L' || k == b'o' || k == b'U' || k == b'C' || k == b'W' {
                    if j + 1 == n && i + 1 == words.len() as u64 {
                        break;
                    }
                    let pos = if j + 1 < n { j + 1 } else { n + 1 };
                    let value = take_value(words, &mut i, raw, pos);
                    if pos > n {
                        remember(&mut o.switches, value);
                    }
                    record_value(o, k, value, args)?;
                    j = n;
                } else if k >= b'0' && k <= b'9' {
                    let first = j;
                    while j < n && raw[j as usize] >= b'0' && raw[j as usize] <= b'9' {
                        j += 1;
                    }
                    old_context = Some(number(
                        &arg_text(&raw[first as usize..j as usize])?,
                        "context length",
                    )?);
                } else {
                    if k >= 128 {
                        return Err(Fault::Usage);
                    }
                    args.push(if k == b'v' {
                        Str::lit("-V")
                    } else {
                        rt::text(&[&"-", &rt::text::from_scalar(k as u32)])
                    });
                    j += 1;
                }
            }
            if j < n {
                args.push(rt::text(&[
                    &"-",
                    &rt::text::from_scalar(raw[j as usize] as u32),
                ]));
            }
        }
        i += 1;
    }
    Ok(old_context)
}

pub fn parse_raw_words(words: &Vec<Bytes>) -> Result<Options, Fault> {
    let mut o = Options {
        switches: Bytes::new(),
        style: Style::Normal,
        context: 3,
        width: 130,
        left_column: false,
        suppress_common: false,
        comparison: heme_diff_lib::Options {
            space: heme_diff_lib::Space::Exact,
            ignore_case: false,
            ignore_blank: false,
            algorithm: heme_diff_lib::Algorithm::Standard,
        },
        presentation: heme_diff_lib::Presentation {
            color: false,
            expand_tabs: false,
            initial_tab: false,
            suppress_blank_empty: false,
        },
        color: ColorMode::Never,
        label_a: None,
        label_b: None,
        brief: false,
        report_identical: false,
        recursive: false,
        new_file: false,
        no_dereference: false,
        text: false,
        strip_cr: false,
        stat: false,
        apply: false,
        check: false,
        out: None,
        help: false,
        version: false,
        operands: Vec::new(),
        time_layout: TimeLayout::Ctime,
    };
    let mut norm: Vec<Str> = Vec::new();
    let old_context = scan_options(words, &mut o, &mut norm)?;
    let c = match heme_cli::parse_versioned::<Cli>("hdiff", VERSION, &norm) {
        Ok(v) => v,
        Err(u) => match &u.kind {
            heme_cli::UsageKind::Version => {
                o.version = true;
                return Ok(o);
            }
            heme_cli::UsageKind::Help(..) | heme_cli::UsageKind::Completion(..) => {
                o.help = true;
                return Ok(o);
            }
            heme_cli::UsageKind::Error(err) => return Err(argument_error(err, &norm)),
        },
    };
    set_options(&c, &mut o, old_context)?;
    Ok(o)
}
