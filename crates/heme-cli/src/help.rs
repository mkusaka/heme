//! `std/cli/help.blood`.
use crate::*;

/// Which tier of help to render: `-h` shows one line per argument, `--help` shows the full text,
/// and `--help-all` adds the arguments and subcommands marked hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpLevel {
    /// `-h`: the first paragraph, one line per row, nothing long-only or hidden.
    Short,
    /// `--help`: the full about text and every argument's full help.
    Long,
    /// `--help-all`: `Long` plus `hidden` arguments and subcommands.
    All,
}
rt::shown_piece!(HelpLevel);
impl std::fmt::Display for HelpLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HelpLevel::Short => f.write_str("HelpLevel.Short"),
            HelpLevel::Long => f.write_str("HelpLevel.Long"),
            HelpLevel::All => f.write_str("HelpLevel.All"),
        }
    }
}

/// The text up to its first blank line (the paragraph `-h` prints as a command's about text), handling CRLF.
pub(crate) fn first_paragraph(text: &str) -> Str {
    let tb = text.as_bytes();
    let lf: u64 = rt::bytes::find(tb, 0, tb.len() as u64, b"\n\n");
    let crlf: u64 = rt::bytes::find(tb, 0, tb.len() as u64, b"\r\n\r\n");
    let cut: u64 = if lf < crlf { lf } else { crlf };
    if cut < tb.len() as u64 {
        Str::from(&text[..cut as usize])
    } else {
        rt::owned(&text)
    }
}

/// `text` with every line after the first indented by `n` spaces (the hanging indent a wrapped
/// row needs).
pub(crate) fn hang(text: &str, n: u64) -> Str {
    let tb = text.as_bytes();
    let len: u64 = tb.len() as u64;
    let first: u64 = rt::bytes::find_byte(tb, 0, len, b'\n');
    if first == len {
        return rt::owned(&text);
    }
    let mut out: Bytes = Bytes::with_capacity((len + n + 1) as usize);
    rt::push_bytes(&mut out, &tb[..first as usize]);
    let mut pos: u64 = first + 1;
    loop {
        rt::push_byte(&mut out, b'\n');
        if n > 0 {
            out.resize((out.len() as u64 + n) as usize, b' ');
        }
        let next: u64 = rt::bytes::find_byte(tb, pos, len, b'\n');
        rt::push_bytes(&mut out, &tb[pos as usize..next as usize]);
        if next == len {
            break;
        }
        pos = next + 1;
    }
    match rt::bytes_into_str(out) {
        Ok(v) => v,
        Err(Malformed { .. }) => rt::owned(&text),
    }
}

/// `word` broken into lines no wider than `width` cells at grapheme boundaries, the way a
/// terminal must break a word longer than its column. Returns the cell width of the last line.
pub(crate) fn break_word(out: &mut Str, word: &str, width: u64) -> u64 {
    let mut col: u64 = 0;
    let mut i: u64 = 0;
    while i < word.len() as u64 {
        let end: u64 = rt::text::next_grapheme(word, i);
        let g: Str = Str::from(&word[i as usize..end as usize]);
        let gw: u64 = rt::text::str_width(&g);
        if col > 0 && width > 0 && col + gw > width {
            out.push_str("\n");
            col = 0;
        }
        out.push_str(&g);
        col += gw;
        i = end;
    }
    col
}

/// `line` wrapped on spaces into lines no wider than `width` terminal cells, appended to `out`.
/// A word wider than the whole column is broken at grapheme boundaries so no line ever overflows.
pub(crate) fn wrap_line(out: &mut Str, line: &str, width: u64) {
    let words = rt::text::words_views(line);
    let mut col: u64 = 0;
    let mut any: bool = false;
    for &w in words.iter() {
        let ww: u64 = rt::text::str_width(w);
        if !any {
            if width > 0 && ww > width {
                col = break_word(out, w, width);
            } else {
                out.push_str(w);
                col = ww;
            }
            any = true;
        } else if width > 0 && ww > width {
            out.push_str("\n");
            col = break_word(out, w, width);
        } else if width == 0 || col + 1 + ww <= width {
            out.push_str(" ");
            out.push_str(w);
            col += 1 + ww;
        } else {
            out.push_str("\n");
            out.push_str(w);
            col = ww;
        }
    }
}

/// `text` wrapped to `width` terminal cells, honouring its own line breaks and never splitting a
/// grapheme cluster: CJK, emoji and combining marks each break where a terminal would break them.
/// `0` leaves the text untouched.
pub(crate) fn wrap_text(text: &str, width: u64) -> Str {
    if width == 0 || text.is_empty() {
        return rt::owned(&text);
    }
    let mut out: Str = Str::with_capacity(text.len());
    let tb = text.as_bytes();
    let mut start: u64 = 0;
    loop {
        let hit: u64 = rt::bytes::find_byte(tb, start, tb.len() as u64, 10);
        if start > 0 {
            out.push_str("\n");
        }
        wrap_line(&mut out, &text[start as usize..hit as usize], width);
        if hit >= tb.len() as u64 {
            break;
        }
        start = hit + 1;
    }
    out
}

/// The bracketed facts clap puts after an argument's help: its environment fallback, its default,
/// its accepted values.
pub(crate) fn meta_suffix(a: &Arg) -> Str {
    let mut out: Str = Str::new();
    if !a.opts.env.is_empty() {
        out.push_str(&rt::text(&[&" [env: ", &a.opts.env, &"]"]));
    }
    if let Some(value) = &a.default {
        let shown_own__;
        let shown: &str = if value.is_empty() {
            "\"\""
        } else {
            shown_own__ = rt::owned(&value);
            &*shown_own__
        };
        out.push_str(&rt::text(&[&" [default: ", &shown, &"]"]));
    }
    if !a.choices.is_empty() {
        out.push_str(&rt::text(&[
            &" [possible values: ",
            &rt::text::join(&a.choices, ", "),
            &"]",
        ]));
    }
    out
}

/// The row text for `a` at `level`: its help (one line at `Short`), then its bracketed facts.
pub(crate) fn row_text(a: &Arg, level: HelpLevel) -> Str {
    let body: Str = if matches!(level, HelpLevel::Short) {
        first_line(&a.help)
    } else {
        a.help.clone()
    };
    let meta: Str = meta_suffix(a);
    if body.is_empty() {
        return rt::text::trim_start(&meta);
    }
    rt::text(&[&body, &meta])
}

/// Whether `tok` is a single-scalar single-dash short option (e.g. `-N`, not `--no-enc` or `-off`).
pub(crate) fn is_short_unit_token(tok: &str) -> bool {
    let raw = tok.as_bytes();
    raw.len() >= 2 && raw[0] == b'-' && raw[1] != b'-' && short_end(raw, 1) == raw.len() as u64
}

/// Formats one flag name (or alias) keeping only the positive/negative spellings resolved to `ai`
/// on `path`.
pub(crate) fn push_owned_flag_name(
    out: &mut Vec<Str>,
    s: &Spec,
    path: &Vec<u64>,
    ai: u64,
    name: &str,
    negatable: bool,
) {
    if name.is_empty() {
        return;
    }
    if negatable && !name.starts_with("no-") {
        let pos_owned: bool = arg_owns_token(s, path, ai, &rt::text(&[&"--", &name]));
        let neg_owned: bool = arg_owns_negate(s, path, ai, &rt::text(&[&"--no-", &name]));
        if pos_owned && neg_owned {
            out.push(rt::text(&[&"--[no-]", &name]));
        } else if pos_owned {
            out.push(rt::text(&[&"--", &name]));
        } else if neg_owned {
            out.push(rt::text(&[&"--no-", &name]));
        }
    } else if arg_owns_token(s, path, ai, &rt::text(&[&"--", &name])) {
        out.push(rt::text(&[&"--", &name]));
    }
}

/// How argument `ai` is written in a help row (`-d, --depth <DEPTH>`, `-v, --[no-]verbose`,
/// `    --long`, or `<PATH>`), keeping only spellings that `scan.blood` resolves to `ai` on
/// `path`, or `.None` when every spelling is shadowed or claimed by a built-in/subcommand.
pub(crate) fn effective_row_left(s: &Spec, path: &Vec<u64>, ai: u64) -> Option<Str> {
    let a = &s.args[ai as usize];
    let (short, longs, short_suffix, suffix) = match &a.form {
        ArgForm::Positional => return Some(display(a)),
        ArgForm::Flag {
            short,
            long,
            negatable,
            aliases,
            ..
        } => {
            let mut ls: Vec<Str> = Vec::new();
            push_owned_flag_name(&mut ls, s, path, ai, long, *negatable);
            for al in aliases.iter() {
                if al.is_empty() {
                    continue;
                }
                if is_exact_alias(al) {
                    if arg_owns_token(s, path, ai, al) {
                        ls.push(rt::owned(&al));
                    }
                } else {
                    push_owned_flag_name(&mut ls, s, path, ai, al, *negatable);
                }
            }
            (short.clone(), ls, Str::new(), Str::new())
        }
        ArgForm::Option {
            short,
            long,
            aliases,
            arity,
            ..
        } => {
            let mut ls: Vec<Str> = Vec::new();
            let mut last_long: Option<u64> = None;
            if !long.is_empty() && arg_owns_token(s, path, ai, &rt::text(&[&"--", &long])) {
                last_long = Some(ls.len() as u64);
                ls.push(rt::text(&[&"--", &long]));
            }
            for al in aliases.iter() {
                if al.is_empty() {
                    continue;
                }
                let exact = is_exact_alias(al);
                let tok: Str = if exact {
                    rt::owned(&al)
                } else {
                    rt::text(&[&"--", &al])
                };
                if arg_owns_token(s, path, ai, &tok) {
                    if !exact {
                        last_long = Some(ls.len() as u64);
                    }
                    ls.push(tok);
                }
            }
            let is_fallback = matches!(take_of(a, false), OptTake::Fallback);
            if is_fallback && let Some(i) = last_long {
                ls[i as usize].push_str(&option_value_suffix(a, *arity, OptionSyntax::Long));
                (short.clone(), ls, Str::new(), Str::new())
            } else if is_fallback || ls.is_empty() {
                (
                    short.clone(),
                    ls,
                    option_value_suffix(a, *arity, OptionSyntax::Short),
                    Str::new(),
                )
            } else {
                (
                    short.clone(),
                    ls,
                    Str::new(),
                    option_value_suffix(a, *arity, OptionSyntax::Long),
                )
            }
        }
    };
    let short_kept: &str = match &short {
        Some(v) => {
            if !v.is_empty() && arg_owns_token(s, path, ai, &rt::text(&[&"-", &v])) {
                v
            } else {
                ""
            }
        }
        None => "",
    };
    if !short_kept.is_empty() && !longs.is_empty() {
        Some(rt::text(&[
            &"-",
            &short_kept,
            &short_suffix,
            &", ",
            &rt::text::join(&longs, ", "),
            &suffix,
        ]))
    } else if !short_kept.is_empty() {
        Some(rt::text(&[&"-", &short_kept, &short_suffix]))
    } else if !longs.is_empty() {
        Some(rt::text(&[&"    ", &rt::text::join(&longs, ", "), &suffix]))
    } else {
        let mut short_negs: Vec<Str> = Vec::new();
        let mut long_negs: Vec<Str> = Vec::new();
        for neg in a.opts.negate.iter() {
            if !neg.is_empty() && arg_owns_negate(s, path, ai, neg) {
                if is_short_unit_token(neg) {
                    short_negs.push(rt::owned(&neg));
                } else {
                    long_negs.push(rt::owned(&neg));
                }
            }
        }
        if !short_negs.is_empty() && !long_negs.is_empty() {
            Some(rt::text(&[
                &rt::text::join(&short_negs, ", "),
                &", ",
                &rt::text::join(&long_negs, ", "),
            ]))
        } else if !short_negs.is_empty() {
            Some(rt::text::join(&short_negs, ", "))
        } else if !long_negs.is_empty() {
            Some(rt::text(&[&"    ", &rt::text::join(&long_negs, ", ")]))
        } else {
            None
        }
    }
}

/// Whether `a` is an option or flag rather than a positional.
pub(crate) fn is_named(a: &Arg) -> bool {
    !matches!(a.form, ArgForm::Positional)
}

/// Whether `a` renders at `level`: `Short` drops hidden and long-only rows, `Long` drops hidden
/// rows, and `All` keeps everything.
pub(crate) fn row_visible(a: &Arg, level: HelpLevel) -> bool {
    if a.hidden {
        matches!(level, HelpLevel::All)
    } else if !a.short_help {
        !matches!(level, HelpLevel::Short)
    } else {
        true
    }
}

/// The widest left column among `rows`, measured in terminal cells.
pub(crate) fn left_width(rows: &Vec<Row>) -> u64 {
    let mut w: u64 = 0;
    for r in rows.iter() {
        let cw: u64 = rt::text::str_width(&r.left);
        if cw > w {
            w = cw;
        }
    }
    w
}

/// Renders one section, wrapping the text at `width`. The help sits beside the flag, aligned to
/// the widest flag with a hanging indent.
pub(crate) fn render_section(out: &mut Str, title: &str, rows: &Vec<Row>, width: u64) {
    if rows.is_empty() {
        return;
    }
    out.push_str(&rt::text(&[&"\n", &title, &":\n"]));
    let widest: u64 = left_width(rows);
    let mut_col: u64 = 2 + widest + 2;
    let own_line: bool = width > 0 && mut_col + 20 > width;
    let text_col: u64 = if own_line { 6 } else { mut_col };
    let avail: u64 = if width > text_col {
        width - text_col
    } else {
        0
    };
    for r in rows.iter() {
        out.push_str(&rt::text(&[&"  ", &r.left]));
        if !r.text.is_empty() {
            if own_line {
                out.push_str("\n");
                for _ in 0..text_col {
                    out.push_str(" ");
                }
            } else {
                for _ in rt::text::str_width(&r.left)..widest + 2 {
                    out.push_str(" ");
                }
            }
            out.push_str(&hang(&wrap_text(&r.text, avail), text_col));
        }
        out.push_str("\n");
    }
}

/// The `Usage:` block: the spec's override lines when it has them (one `Usage:` label, the rest
/// aligned under it), otherwise the computed usage line.
pub(crate) fn usage_block(s: &Spec, cmd: CmdId) -> Str {
    let base: u64 = visible_cmd(s, cmd.id as u64);
    let mut out: Str = Str::new();
    if !s.usage_lines.is_empty() && base == 0 {
        let mut first: bool = true;
        for line in s.usage_lines.iter() {
            out.push_str(if first { "Usage: " } else { "       " });
            out.push_str(line);
            out.push_str("\n");
            first = false;
        }
    } else {
        out.push_str(&usage(s, cmd));
        out.push_str("\n");
    }
    out
}

/// The command rows under `Commands:`, hidden children omitted below `All`.
pub(crate) fn command_rows(s: &Spec, base: u64, level: HelpLevel) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for i in 1..s.cmds.len() as u64 {
        if s.cmds[i as usize].parent == base && !s.cmds[i as usize].is_default {
            if !s.cmds[i as usize].hidden || matches!(level, HelpLevel::All) {
                let body: Str = if matches!(level, HelpLevel::Short) {
                    first_line(&s.cmds[i as usize].help)
                } else {
                    s.cmds[i as usize].help.clone()
                };
                rows.push(Row {
                    left: cmd_left(&s.cmds[i as usize]),
                    text: body,
                });
            }
        }
    }
    rows
}

/// Whether any child of `base` is hidden.
pub(crate) fn has_hidden_cmd(s: &Spec, base: u64) -> bool {
    'find_14: {
        for i in 1..s.cmds.len() as u64 {
            if s.cmds[i as usize].parent == base
                && !s.cmds[i as usize].is_default
                && s.cmds[i as usize].hidden
            {
                break 'find_14 true;
            }
        }
        false
    }
}

/// Whether an option `name` answering to `kind` (including an exact-token alias) is declared on
/// any command scope active at `base` ([[cmd_option_scopes]]): shared by builtin help rows,
/// error hints, and completions, matching the scopes the parser searches.
pub(crate) fn declared_above(s: &Spec, base: u64, name: &str, kind: OptKind) -> bool {
    for &scope in cmd_option_scopes(s, base).iter() {
        if option_claimed_at(s, scope, name, kind) {
            return true;
        }
    }
    false
}

/// The clap rows a command gets for free: `-h, --help` (each half omitted when the command or an
/// ancestor already spells it) and, on a versioned root, `-V, --version`.
pub(crate) fn builtin_rows(s: &Spec, base: u64, entered: u64) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let has_h_short: bool = declared_above(s, entered, "h", OptKind::Short);
    let has_h_long: bool = declared_above(s, entered, "help", OptKind::Long);
    if !has_h_short && !has_h_long {
        rows.push(Row {
            left: Str::lit("-h, --help"),
            text: Str::lit("Print help"),
        });
    } else if !has_h_long {
        rows.push(Row {
            left: Str::lit("    --help"),
            text: Str::lit("Print help"),
        });
    } else if !has_h_short {
        rows.push(Row {
            left: Str::lit("-h"),
            text: Str::lit("Print help"),
        });
    }
    if !s.version.is_empty() && base == 0 {
        let has_v_short: bool = declared_above(s, entered, "V", OptKind::Short);
        let has_v_long: bool = declared_above(s, entered, "version", OptKind::Long);
        if !has_v_short && !has_v_long {
            rows.push(Row {
                left: Str::lit("-V, --version"),
                text: Str::lit("Print version"),
            });
        } else if !has_v_long {
            rows.push(Row {
                left: Str::lit("    --version"),
                text: Str::lit("Print version"),
            });
        } else if !has_v_short {
            rows.push(Row {
                left: Str::lit("-V"),
                text: Str::lit("Print version"),
            });
        }
    }
    rows
}

/// `base`'s own arguments (and those of its `default_child` chain `own_chain`) whose spellings
/// resolve back to them on `path`, grouped into named sections (in declaration order), then
/// unnamed positionals under `Arguments` and unnamed options under `Options`.
pub(crate) fn arg_sections(
    out: &mut Str,
    s: &Spec,
    base: u64,
    entered: u64,
    own_chain: &Vec<u64>,
    path: &Vec<u64>,
    level: HelpLevel,
    has_more_own: &mut bool,
) {
    let mut sec_idx: Map<Str, u64> = rt::Map::new();
    let mut buckets: Vec<Vec<Row>> = Vec::new();
    let mut order: Vec<(Str, u64)> = Vec::new();
    let mut pos: Vec<Row> = Vec::new();
    let mut opts: Vec<Row> = Vec::new();
    for ai in 0..s.args.len() as u64 {
        let a = &s.args[ai as usize];
        if !rt::vec_::contains(own_chain, &a.cmd) {
            continue;
        }
        let Some(left) = effective_row_left(s, path, ai) else {
            continue;
        };
        // Register named sections before visibility filtering so section ordering stays identical
        // across HelpLevel::Short/Long/All.
        if !a.section.is_empty() {
            let bi: u64 = match sec_idx.get_cloned(&a.section) {
                Some(i) => i,
                None => {
                    let i: u64 = buckets.len() as u64;
                    sec_idx.insert(a.section.clone(), i);
                    buckets.push(Vec::new());
                    order.push((a.section.clone(), i));
                    i
                }
            };
            if row_visible(a, level) {
                buckets[bi as usize].push(Row {
                    left,
                    text: row_text(a, level),
                });
            } else {
                *has_more_own = true;
            }
        } else if row_visible(a, level) {
            let row = Row {
                left,
                text: row_text(a, level),
            };
            if is_named(a) {
                opts.push(row);
            } else {
                pos.push(row);
            }
        } else {
            *has_more_own = true;
        }
    }
    for entry in order.iter() {
        render_section(out, &entry.0, &buckets[entry.1 as usize], s.wrap);
    }
    for r in builtin_rows(s, base, entered).iter() {
        opts.push(r.clone());
    }
    render_section(out, "Arguments", &pos, s.wrap);
    render_section(out, "Options", &opts, s.wrap);
}

/// Every option declared by a strict ancestor of `base` (via [[cmd_ancestors]]) that still owns
/// at least one reachable spelling on `path` (via [[effective_row_left]]), rendered root-first
/// under `Global Options:`.
pub(crate) fn global_rows(
    s: &Spec,
    base: u64,
    path: &Vec<u64>,
    level: HelpLevel,
    has_more_global: &mut bool,
) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let ancestors: Vec<u64> = cmd_ancestors(s, base);
    if ancestors.is_empty() {
        return rows;
    }
    let n_anc: u64 = ancestors.len() as u64;
    let mut anc_bucket: Map<u64, u64> = rt::Map::new();
    let mut buckets: Vec<Vec<Row>> = Vec::with_capacity(n_anc as usize);
    for k in 0..n_anc {
        anc_bucket.insert(ancestors[(n_anc - 1 - k) as usize], k);
        buckets.push(Vec::new());
    }
    for ai in 0..s.args.len() as u64 {
        let a = &s.args[ai as usize];
        if !is_named(a) {
            continue;
        }
        if let Some(k) = anc_bucket.get_cloned(&a.cmd) {
            if let Some(left) = effective_row_left(s, path, ai) {
                if row_visible(a, level) {
                    buckets[k as usize].push(Row {
                        left,
                        text: row_text(a, level),
                    });
                } else {
                    *has_more_global = true;
                }
            }
        }
    }
    for k in 0..n_anc {
        for r in buckets[k as usize].iter() {
            rows.push(Row {
                left: r.left.clone(),
                text: r.text.clone(),
            });
        }
    }
    rows
}

/// First non-empty about text along `own_chain`.
pub(crate) fn cmd_about(s: &Spec, own_chain: &Vec<u64>) -> Str {
    for &cid in own_chain.iter() {
        if !s.cmds[cid as usize].help.is_empty() {
            return s.cmds[cid as usize].help.clone();
        }
    }
    Str::new()
}

/// The help page for `cmd` at `level`: the about text, the `Usage:` block, the named sections,
/// the ancestor options under `Global Options:`, the after-help text, and the tip naming the tier
/// that holds what this one leaves out.
pub fn help(s: &Spec, cmd: CmdId, level: HelpLevel) -> Str {
    let entered: u64 = cmd.id as u64;
    let base: u64 = visible_cmd(s, entered);
    let own_chain: Vec<u64> = cmd_default_chain(s, base);
    let path: Vec<u64> = cmd_path_ids(s, entered);
    let mut out: Str = Str::new();
    let about: Str = cmd_about(s, &own_chain);
    let shown_about_own__;
    let shown_about: &str = if matches!(level, HelpLevel::Short) {
        shown_about_own__ = first_paragraph(&about);
        &*shown_about_own__
    } else {
        &about
    };
    if !shown_about.is_empty() {
        out.push_str(&wrap_text(shown_about, s.wrap));
        out.push_str("\n\n");
    }
    out.push_str(&usage_block(s, cmd));
    let cmds: Vec<Row> = command_rows(s, base, level);
    render_section(&mut out, "Commands", &cmds, s.wrap);
    let mut more_own: bool = false;
    arg_sections(
        &mut out,
        s,
        base,
        entered,
        &own_chain,
        &path,
        level,
        &mut more_own,
    );
    let mut more_global: bool = false;
    let globals: Vec<Row> = global_rows(s, base, &path, level, &mut more_global);
    render_section(&mut out, "Global Options", &globals, s.wrap);
    if !s.after_help.is_empty() && base == 0 {
        // Printed verbatim: after-help is example text a program preformatted (indented shell
        // lines), so wrapping it would reflow what the author laid out.
        out.push_str("\n");
        out.push_str(&s.after_help);
        if !s.after_help.ends_with("\n") {
            out.push_str("\n");
        }
    }
    if !matches!(level, HelpLevel::All) && (more_global || more_own || has_hidden_cmd(s, base)) {
        let flag: &str = if matches!(level, HelpLevel::Short)
            && !declared_above(s, entered, "help", OptKind::Long)
        {
            "--help"
        } else if !declared_above(s, entered, "help-all", OptKind::Long) {
            "--help-all"
        } else {
            return out;
        };
        let reason: &str = if matches!(level, HelpLevel::Short) {
            "for the full reference"
        } else {
            "to include hidden options"
        };
        out.push_str(&rt::text(&[
            &"\nRun '",
            &cmd_path(s, base),
            &" ",
            &flag,
            &"' ",
            &reason,
            &".\n",
        ]));
    }
    out
}
