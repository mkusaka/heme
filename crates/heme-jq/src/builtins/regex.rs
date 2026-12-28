//! `apps/bjq/builtins/regex.blood`.
use crate::*;

/// The replacement is a filter over named captures. The other operands
/// produce values, with different argument orders in jq's definitions.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RegexCall {
    pub(crate) op: Builtin,
    pub(crate) pattern: NodeId,
    pub(crate) flags: Option<NodeId>,
    pub(crate) replace: Option<NodeId>,
}

pub(crate) fn match_form(op: Builtin) -> bool {
    matches!(op, Builtin::Test | Builtin::Match | Builtin::Capture)
}

pub(crate) fn regex_call(op: Builtin, args: &Vec<NodeId>) -> Option<RegexCall> {
    let edit = matches!(op, Builtin::Sub | Builtin::Gsub);
    if !edit
        && !match_form(op)
        && !matches!(op, Builtin::Scan | Builtin::Splits)
        && !(matches!(op, Builtin::Split) && args.len() == 2)
    {
        return None;
    }
    let f = if edit { 2u64 } else { 1 };
    Some(RegexCall {
        op,
        pattern: args[0],
        flags: if args.len() as u64 > f {
            Some(args[f as usize])
        } else {
            None
        },
        replace: if edit { Some(args[1]) } else { None },
    })
}

pub(crate) fn first_regex_operand(call: RegexCall) -> NodeId {
    if match_form(call.op)
        && let Some(id) = call.flags
    {
        return id;
    }
    call.pattern
}

/// `match`, `test` and `capture` consume the flags first, then run
/// the pattern filter for each result. `scan`, `splits`, `split/2` and
/// substitutions bind `$re` first and stream `$flags` per jq 1.8's `builtin.jq`.
pub(crate) fn regex_operand(
    ast: &mut Ast,
    id: NodeId,
    call: RegexCall,
    slot: u64,
    arg: Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if let Some(node) = call.flags {
        let input = clone_value(&ast.binds[slot as usize]);
        let first = ast.binds.len() as u64;
        ast.binds.push_grown(arg);
        let end_1__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_1: {
            let kind = ContKind::Second { slot, first };
            let next = conts_prefix(
                Cont {
                    id,
                    env: ast.cur,
                    kind,
                },
                conts,
                at,
            );
            let second = if match_form(call.op) {
                call.pattern
            } else {
                node
            };
            match eval_stage_limited(ast, second, &next, 0, &input, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'defer_1 rt::Flow::Return(Err(e)),
            };
            break 'defer_1 rt::Flow::Return(Ok(()));
        };
        truncate_vec_values_iter(&mut ast.binds, first);
        match end_1__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let input = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
    let failed: Option<Fault> = match 'try_2: {
        if match_form(call.op) && !matches!(arg, Value::Str(_)) {
            let Value::List(items) = &arg else {
                break 'try_2 Err(runtime(&rt::text(&[
                    &type_name(&arg),
                    &" not a string or array",
                ])));
            };
            if items.is_empty() {
                break 'try_2 Err(runtime("array not a string or array"));
            }
            let flags = if items.len() > 1 {
                items[1].clone()
            } else {
                Value::Null
            };
            match regex_run(ast, call, &input, &items[0], &flags, conts, at, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        } else {
            match regex_run(ast, call, &input, &arg, &Value::Null, conts, at, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    ast.binds[slot as usize] = input;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

/// Oniguruma's `\y` and `\Y` assert a grapheme boundary, or its
/// absence. At the edges of a pattern these are predicates on the
/// match span; they never need to become capture groups.
#[derive(Clone, Copy, Debug)]
pub(crate) enum GraphemeEdge {
    Either,
    Break,
    Join,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ReEdges {
    pub(crate) start: GraphemeEdge,
    pub(crate) end: GraphemeEdge,
}

pub(crate) fn matches_edge(hay: &str, at: u64, edge: GraphemeEdge) -> bool {
    if matches!(edge, GraphemeEdge::Either) {
        return true;
    }
    if at == 0 || at == hay.len() as u64 {
        return matches!(edge, GraphemeEdge::Break);
    }
    let first = rt::text::prev_grapheme(hay, at);
    let boundary = rt::text::next_grapheme(hay, first) == at;
    boundary == matches!(edge, GraphemeEdge::Break)
}

#[derive(Debug)]
pub(crate) struct ReForm {
    pub(crate) pattern: Str,
    pub(crate) global: bool,
    pub(crate) skip_empty: bool,
    pub(crate) longest: bool,
    pub(crate) edges: ReEdges,
    pub(crate) renamed: Map<Str, Str>,
}

/// Group-scoped `(?m)` / `(?x)` flags tracked while rewriting jq's non-multiline `$` to `\Z`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReScope {
    pub(crate) m_mode: bool,
    pub(crate) x_mode: bool,
}

#[derive(Debug)]
pub(crate) enum CompiledRe {
    Fast(heme_regex::Matcher),
    Pcre(heme_regex::PcreMatcher),
}

#[derive(Debug)]
pub(crate) struct ReMatch {
    pub(crate) slots: Vec<Option<heme_regex::Span>>,
}

pub(crate) fn re_match_get(rm: &ReMatch, idx: u64) -> Option<heme_regex::Span> {
    if idx < rm.slots.len() as u64 {
        rm.slots[idx as usize]
    } else {
        None
    }
}

pub(crate) fn re_match_len(rm: &ReMatch) -> u64 {
    rm.slots.len() as u64
}

pub(crate) fn re_capture_name(plan: &RegexPlan, idx: u64) -> Str {
    let internal = match &plan.code {
        CompiledRe::Fast(m) => {
            let names = m.capture_names();
            if idx < names.len() as u64 {
                names[idx as usize].clone()
            } else {
                Str::new()
            }
        }
        CompiledRe::Pcre(m) => {
            let names = m.capture_names();
            if idx < names.len() as u64 {
                names[idx as usize].clone()
            } else {
                Str::new()
            }
        }
    };
    if !plan.form.renamed.is_empty() {
        if let Some(source) = plan.form.renamed.get_cloned(&internal) {
            return source;
        }
    }
    internal
}

pub(crate) fn re_is_match(cr: &CompiledRe, hay: &str) -> bool {
    match cr {
        CompiledRe::Fast(m) => heme_regex::is_match(m, hay),
        CompiledRe::Pcre(m) => m.is_match(hay.as_bytes()),
    }
}

pub(crate) fn re_prefix(c: u8) -> Str {
    if c == 105 {
        Str::lit("(?i)")
    } else if c == 109 {
        Str::lit("(?s)")
    } else if c == 120 {
        Str::lit("(?x)")
    } else if c == 112 {
        Str::lit("(?s)")
    } else {
        Str::new()
    }
}

#[inline]
pub(crate) fn is_inline_flag_byte(b: u8) -> bool {
    b == 105 || b == 109 || b == 115 || b == 117 || b == 120 || b == 85 || b == 82 || b == b'-'
}

#[derive(Debug)]
pub(crate) struct NameIndex {
    pub(crate) declared: Set<Str>,
    pub(crate) declared_ready: bool,
    pub(crate) reserved: Set<Str>,
    pub(crate) reserved_ready: bool,
    pub(crate) head: Map<Str, u64>,
    pub(crate) entries: Vec<Str>,
    pub(crate) prev: Vec<u64>,
    pub(crate) renamed: Map<Str, Str>,
    pub(crate) next_id: u64,
}

pub(crate) fn ensure_reserved_gen_names(re: &str, ni: &mut NameIndex) {
    if ni.reserved_ready {
        return;
    }
    ni.reserved_ready = true;
    let n: u64 = re.len() as u64;
    let mut p: u64 = 0;
    while p < n {
        let g: u64 = rt::bytes::find_byte(re.as_bytes(), p, n, b'g');
        if g >= n {
            break;
        }
        let mut e: u64 = g + 1;
        while e < n && is_digit(re.as_bytes()[e as usize]) {
            e += 1;
        }
        if e > g + 1 {
            ni.reserved.insert(Str::from(&re[g as usize..e as usize]));
        }
        p = e;
    }
}

pub(crate) fn ensure_declared_names(re: &str, ni: &mut NameIndex) {
    if ni.declared_ready {
        return;
    }
    ni.declared_ready = true;
    let n: u64 = re.len() as u64;
    let mut p: u64 = 2;
    let mut gt: u64 = 0;
    while p < n {
        let lt: u64 = rt::bytes::find_byte(re.as_bytes(), p, n, b'<');
        if lt >= n {
            break;
        }
        if re.as_bytes()[(lt - 2) as usize] == b'(' && re.as_bytes()[(lt - 1) as usize] == b'?' {
            if gt <= lt {
                gt = rt::bytes::find_byte(re.as_bytes(), lt + 1, n, b'>');
            }
            if gt >= n {
                break;
            }
            let next_open: u64 = rt::bytes::find_byte(re.as_bytes(), lt + 1, gt, b'<');
            if next_open == gt && gt > lt + 1 {
                ni.declared
                    .insert(Str::from(&re[(lt + 1) as usize..gt as usize]));
            }
        }
        p = lt + 1;
    }
}

/// Oniguruma allows repeated capture names. The matchers need unique
/// names, so give later groups a private spelling and restore the name
/// when constructing jq's captures. Keep numeric group positions intact.
pub(crate) fn group_name(re: &str, i: u64, ni: &mut NameIndex, out: &mut Bytes) -> u64 {
    let end = rt::bytes::find_byte(re.as_bytes(), i + 3, re.len() as u64, b'>');
    if end == re.len() as u64 || end == i + 3 {
        return i;
    }
    let name = &re[(i + 3) as usize..end as usize];
    let old_head: u64 = ni.head.get_cloned(name).unwrap_or(u64::MAX);
    let internal = if old_head == u64::MAX {
        rt::owned(&name)
    } else {
        ensure_reserved_gen_names(re, ni);
        let mut picked: Str = Str::new();
        loop {
            let cand: Str = rt::text(&[&"g", &ni.next_id]);
            ni.next_id += 1;
            if !ni.reserved.contains(&cand) {
                picked = cand;
                break;
            }
        }
        ni.renamed.insert(picked.clone(), rt::owned(&name));
        picked
    };
    rt::push_bytes(out, "(?<".as_bytes());
    rt::push_bytes(out, internal.as_bytes());
    rt::push_byte(out, b'>');
    let idx: u64 = ni.entries.len() as u64;
    ni.entries.push_grown(internal);
    ni.prev.push_grown(old_head);
    ni.head.insert(rt::owned(&name), idx);
    end + 1
}

/// A name reference tries the most recent capture of that name first.
pub(crate) fn back_reference(
    re: &str,
    i: u64,
    ni: &NameIndex,
    out: &mut Bytes,
) -> Result<u64, Fault> {
    let end = rt::bytes::find_byte(re.as_bytes(), i + 3, re.len() as u64, b'>');
    if end == re.len() as u64 {
        return Ok(i);
    }
    let name = &re[(i + 3) as usize..end as usize];
    if name.is_empty() || is_digit(name.as_bytes()[0]) || name.as_bytes()[0] == b'-' {
        return Ok(i);
    }
    let mut cur: u64 = ni.head.get_cloned(name).unwrap_or(u64::MAX);
    if cur == u64::MAX {
        return Err(runtime(&rt::text(&[
            &"Regex failure: undefined name <",
            &name,
            &"> reference",
        ])));
    }
    let mut emitted = false;
    while cur != u64::MAX {
        rt::push_bytes(out, (if emitted { "|" } else { "(?:" }).as_bytes());
        rt::push_bytes(out, "\\k<".as_bytes());
        rt::push_bytes(out, ni.entries[cur as usize].as_bytes());
        rt::push_byte(out, b'>');
        emitted = true;
        cur = ni.prev[cur as usize];
    }
    rt::push_byte(out, b')');
    Ok(end + 1)
}

/// jq uses Oniguruma's Perl-NG syntax. An unrecognized letter escape
/// usually quotes that letter; \x consumes up to two hex digits.
pub(crate) fn re_escape(
    re: &str,
    i: u64,
    ni: &mut NameIndex,
    out: &mut Bytes,
) -> Result<u64, Fault> {
    let ch = re.as_bytes()[(i + 1) as usize];
    let at = i + 2;
    let next = if at < re.len() as u64 {
        re.as_bytes()[at as usize]
    } else {
        0
    };
    if ch == b'Q' {
        let mut j = at;
        while j + 1 < re.len() as u64
            && !(re.as_bytes()[j as usize] == b'\\' && re.as_bytes()[(j + 1) as usize] == b'E')
        {
            j += 1;
        }
        let end = if j + 1 < re.len() as u64 {
            j + 2
        } else {
            re.len() as u64
        };
        rt::push_bytes(out, (&re[i as usize..end as usize]).as_bytes());
        return Ok(end);
    }
    if ch == b'g' && next == b'<' {
        let end = rt::bytes::find_byte(re.as_bytes(), at + 1, re.len() as u64, b'>');
        if end < re.len() as u64 && end > at + 1 && is_word_start(re.as_bytes()[(at + 1) as usize])
        {
            let name = &re[(at + 1) as usize..end as usize];
            let exists: bool = if rt::bytes::find_byte(name.as_bytes(), 0, name.len() as u64, b'<')
                < name.len() as u64
            {
                re.contains(&*rt::text(&[&"(?<", &name, &">"]))
            } else {
                ensure_declared_names(re, ni);
                ni.declared.contains(name)
            };
            if !exists {
                return Err(runtime(&rt::text(&[
                    &"Regex failure: undefined name <",
                    &name,
                    &"> reference",
                ])));
            }
        }
    }
    if ch == b'k' && next == b'<' {
        let end = back_reference(re, i, ni, out)?;
        if end > i {
            return Ok(end);
        }
    }
    if ch == b'x' && next != b'{' {
        if rt::num::digit_value(next) >= 16 {
            rt::push_byte(out, b'x');
            return Ok(at);
        }
        if at + 1 == re.len() as u64 || rt::num::digit_value(re.as_bytes()[(at + 1) as usize]) >= 16
        {
            rt::push_bytes(out, "\\x0".as_bytes());
            rt::push_byte(out, next);
            return Ok(at + 1);
        }
    }
    if ch == b'c' {
        if at == re.len() as u64 {
            return Err(runtime("Regex failure: end pattern at control"));
        }
        if next < 128 {
            rt::push_byte(out, if next == b'?' { 127 } else { next & 31 });
            return Ok(at + 1);
        }
    }
    if ch == b'e' {
        rt::push_bytes(out, "\\x1b".as_bytes());
        return Ok(at);
    }
    if ch == b'N' {
        rt::push_bytes(out, "[^\\n]".as_bytes());
        return Ok(at);
    }
    if ch == b'O' {
        rt::push_bytes(out, "(?s:.)".as_bytes());
        return Ok(at);
    }
    let literal = *b"hijlmoquvCEFHIJLMTUV";
    if rt::bytes::find_byte(&literal, 0, literal.len() as u64, ch) < literal.len() as u64
        || ((ch == b'k' || ch == b'g') && next != b'<' && next != 39 && next != b'{')
        || ((ch == b'p' || ch == b'P') && next != b'{')
    {
        rt::push_byte(out, ch);
        return Ok(at);
    }
    let end = i + 1 + rt::text::scalar_len(ch);
    rt::push_bytes(out, (&re[i as usize..end as usize]).as_bytes());
    Ok(end)
}

/// Walk the pattern once outside classes, escapes and comments. In jq's
/// default mode, an unescaped dollar matches before a single final LF.
pub(crate) fn normalize_regex(
    re: &str,
    init_x: bool,
    longest: bool,
    ni: &mut NameIndex,
    edges: &mut ReEdges,
) -> Result<Str, Fault> {
    let n: u64 = re.len() as u64;
    let mut out: Bytes = Bytes::with_capacity((n + 8) as usize);
    let mut stack: Vec<ReScope> = Vec::new();
    let mut m_mode: bool = false;
    let mut x_mode: bool = init_x;
    let mut in_class: bool = false;
    let mut class_start: u64 = 0;
    let mut i: u64 = 0;
    while i < n {
        let c: u8 = re.as_bytes()[i as usize];
        if in_class {
            if c == b'\\' && i + 1 < n {
                rt::push_byte(&mut out, c);
                let nb: u8 = re.as_bytes()[(i + 1) as usize];
                let w: u64 = if nb >= 128 {
                    rt::text::scalar_len(nb)
                } else {
                    1
                };
                let end: u64 = if i + 1 + w > n { n } else { i + 1 + w };
                rt::push_bytes(&mut out, (&re[(i + 1) as usize..end as usize]).as_bytes());
                i = end;
                continue;
            }
            if c == b'[' && i + 1 < n && re.as_bytes()[(i + 1) as usize] == b':' {
                // POSIX class `[:...:]` inside `[...]`.
                let mut j: u64 = i + 2;
                while j + 1 < n
                    && !(re.as_bytes()[j as usize] == b':'
                        && re.as_bytes()[(j + 1) as usize] == b']')
                {
                    j = j + 1;
                }
                let end: u64 = if j + 1 < n { j + 2 } else { n };
                rt::push_bytes(&mut out, (&re[i as usize..end as usize]).as_bytes());
                i = end;
                continue;
            }
            rt::push_byte(&mut out, c);
            let at_head: bool = i == class_start
                || (i == class_start + 1 && re.as_bytes()[class_start as usize] == 94);
            if c == b']' && !at_head {
                in_class = false;
            }
            i = i + 1;
            continue;
        }
        if x_mode && c == 35 {
            let mut j: u64 = i + 1;
            while j < n && re.as_bytes()[j as usize] != b'\n' {
                j = j + 1;
            }
            let end: u64 = if j < n { j + 1 } else { n };
            rt::push_bytes(&mut out, (&re[i as usize..end as usize]).as_bytes());
            i = end;
            continue;
        }
        if c == b'\\' && i + 1 < n {
            let next = re.as_bytes()[(i + 1) as usize];
            if (next == b'y' || next == b'Y') && (i == 0 || i + 2 == n) {
                let edge = if next == b'y' {
                    GraphemeEdge::Break
                } else {
                    GraphemeEdge::Join
                };
                if i == 0 {
                    edges.start = edge;
                } else {
                    edges.end = edge;
                }
                i += 2;
                continue;
            }
            i = re_escape(re, i, ni, &mut out)?;
            continue;
        }
        if c == b'*'
            || c == b'+'
            || c == b'}'
            || (c == b'?' && i > 0 && re.as_bytes()[(i - 1) as usize] != b'(')
        {
            rt::push_byte(&mut out, c);
            i += 1;
            // Repeating a Kleene star is still a Kleene star. Longest
            // match search ignores a quantifier's preference for shorter runs.
            if c == b'*' {
                while i < n && re.as_bytes()[i as usize] == b'*' {
                    i += 1;
                }
            }
            if longest && i < n && re.as_bytes()[i as usize] == b'?' {
                i += 1;
            }
            continue;
        }
        if c == b'[' {
            in_class = true;
            class_start = i + 1;
            rt::push_byte(&mut out, c);
            i = i + 1;
            continue;
        }
        if c == 36 && !m_mode {
            rt::push_bytes(&mut out, "\\Z".as_bytes());
            i = i + 1;
            continue;
        }
        if c == 41 {
            if !stack.is_empty() {
                let prev: ReScope = stack.pop().expect("pop of an empty buffer");
                m_mode = prev.m_mode;
                x_mode = prev.x_mode;
            }
            rt::push_byte(&mut out, c);
            i = i + 1;
            continue;
        }
        if c == 40 && i + 1 < n && re.as_bytes()[(i + 1) as usize] == 63 {
            let k: u8 = if i + 2 < n {
                re.as_bytes()[(i + 2) as usize]
            } else {
                0
            };
            if k == b'<'
                && i + 3 < n
                && re.as_bytes()[(i + 3) as usize] != b'!'
                && re.as_bytes()[(i + 3) as usize] != b'='
            {
                let end = group_name(re, i, ni, &mut out);
                if end > i {
                    stack.push_grown(ReScope { m_mode, x_mode });
                    i = end;
                    continue;
                }
            }
            if k == 35 {
                let mut j: u64 = i + 3;
                while j < n && re.as_bytes()[j as usize] != 41 {
                    j = j + 1;
                }
                let end: u64 = if j < n { j + 1 } else { n };
                rt::push_bytes(&mut out, (&re[i as usize..end as usize]).as_bytes());
                i = end;
                continue;
            }
            if is_inline_flag_byte(k) {
                let mut j: u64 = i + 2;
                let mut neg: bool = false;
                let mut nm: bool = m_mode;
                let mut nx: bool = x_mode;
                while j < n && is_inline_flag_byte(re.as_bytes()[j as usize]) {
                    let fb: u8 = re.as_bytes()[j as usize];
                    if fb == 45 {
                        neg = true;
                    } else if fb == 109 {
                        nm = !neg;
                    } else if fb == 120 {
                        nx = !neg;
                    }
                    j = j + 1;
                }
                if j < n && re.as_bytes()[j as usize] == b':' {
                    stack.push_grown(ReScope { m_mode, x_mode });
                    m_mode = nm;
                    x_mode = nx;
                    rt::push_bytes(&mut out, (&re[i as usize..(j + 1) as usize]).as_bytes());
                    i = j + 1;
                    continue;
                }
                if j < n && re.as_bytes()[j as usize] == 41 {
                    m_mode = nm;
                    x_mode = nx;
                    rt::push_bytes(&mut out, (&re[i as usize..(j + 1) as usize]).as_bytes());
                    i = j + 1;
                    continue;
                }
            }
            stack.push_grown(ReScope { m_mode, x_mode });
            rt::push_byte(&mut out, c);
            i = i + 1;
            continue;
        }
        if c == 40 {
            stack.push_grown(ReScope { m_mode, x_mode });
            rt::push_byte(&mut out, c);
            i = i + 1;
            continue;
        }
        let w: u64 = if c >= 128 { rt::text::scalar_len(c) } else { 1 };
        let end: u64 = if i + w > n { n } else { i + w };
        rt::push_bytes(&mut out, (&re[i as usize..end as usize]).as_bytes());
        i = end;
    }
    Ok(bytes_to_str(&out).unwrap_or_else(|_| rt::owned(&re)))
}

/// jq's flag letters: `g` global, `i` case-insensitive, `m` dot matches newline,
/// `n` ignore empty matches, `s` `^`/`$` for the whole input, `p` both `m` and `s`, `x` extended,
/// `l` longest match in the remaining text.
pub(crate) fn re_form(re: &str, flags: &str) -> Result<ReForm, Fault> {
    let mut prefix: Str = Str::new();
    let mut global: bool = false;
    let mut skip_empty: bool = false;
    let mut longest = false;
    let mut init_x: bool = false;
    for i in 0..flags.len() as u64 {
        let c: u8 = flags.as_bytes()[i as usize];
        if c == 103 {
            global = true;
        } else if c == 110 {
            skip_empty = true;
        } else if c == 108 {
            longest = true;
        } else if c == 115 {
        } else {
            if c == 120 {
                init_x = true;
            }
            let p: Str = re_prefix(c);
            if p.is_empty() {
                return Err(runtime(&rt::text(&[
                    &flags,
                    &" is not a valid modifier string",
                ])));
            }
            prefix.push_str(&p);
        }
    }
    let mut ni = NameIndex {
        declared: rt::Set::new(),
        declared_ready: false,
        reserved: rt::Set::new(),
        reserved_ready: false,
        head: rt::Map::new(),
        entries: Vec::new(),
        prev: Vec::new(),
        renamed: rt::Map::new(),
        next_id: 0,
    };
    let mut edges = ReEdges {
        start: GraphemeEdge::Either,
        end: GraphemeEdge::Either,
    };
    let rewritten = normalize_regex(re, init_x, longest, &mut ni, &mut edges)?;
    Ok(ReForm {
        pattern: rt::str_concat(&prefix, &rewritten),
        global,
        skip_empty,
        longest,
        edges,
        renamed: ni.renamed,
    })
}

pub(crate) fn re_failure(pattern: &str, why: &str) -> Fault {
    let detail_own__;
    let detail: &str = match why {
        "an unclosed character class" => {
            if pattern.ends_with("[]") {
                "empty char-class"
            } else {
                "premature end of char-class"
            }
        }
        "a class range needs one scalar on each side, in order" => "empty range in char class",
        "a group needs `)`" | "a capture group name needs `>`" => {
            "end pattern with unmatched parenthesis"
        }
        "backreference to non-existent capture group" => "invalid backref number/name",
        "an unmatched `)`" => "unmatched close parenthesis",
        "a repetition has nothing before it to repeat" => {
            "target of repeat operator is not specified"
        }
        "a repetition bound ends before it starts" => "upper is smaller than lower in repeat range",
        "unknown POSIX character class" => "invalid POSIX bracket type",
        "an unknown group prefix is refused" => {
            if pattern.ends_with("(?") {
                "end pattern in group"
            } else {
                "undefined group option"
            }
        }
        "only `i`, `m`, `R`, `s`, `u`, `x` and `U` are flags here"
        | "only `i`, `m`, `s`, `u`, `x` and `U` are flags here" => "end pattern in group",
        "an unknown escape" => {
            if pattern.ends_with("\\") {
                "end pattern at escape"
            } else {
                detail_own__ = rt::owned(&why);
                &*detail_own__
            }
        }
        _ => {
            if why.ends_with("are flags here") {
                "end pattern in group"
            } else {
                detail_own__ = rt::owned(&why);
                &*detail_own__
            }
        }
    };
    runtime(&rt::text(&[&"Regex failure: ", &detail]))
}

/// Oniguruma reads `{start}`, `{end}`, `{start-half}`, and `{end-half}` after `\b` as literals,
/// whereas `regex.Matcher` parses them as extended word-boundary assertions.
pub(crate) fn has_named_word_bound(pattern: &str) -> bool {
    pattern.contains("\\b{")
        && (pattern.contains("\\b{start}")
            || pattern.contains("\\b{end}")
            || pattern.contains("\\b{start-half}")
            || pattern.contains("\\b{end-half}"))
}

pub(crate) fn compile_re(pattern: &str) -> Result<CompiledRe, Fault> {
    // The bounded backtracking engine handles lookaround, backreferences,
    // \Z, and Oniguruma literal \b{...} braces. Ordinary patterns use the linear engine.
    Ok(
        match 'try_16: {
            if has_named_word_bound(pattern) || heme_regex::needs_pcre(pattern) {
                return Ok(CompiledRe::Pcre(match heme_regex::compile_pcre(pattern) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                }));
            }
            Ok(CompiledRe::Fast(
                match heme_regex::Matcher::compile(
                    pattern,
                    heme_regex::CompileOptions {
                        ucp: true,
                        unicode: true,
                        word: false,
                        budget: heme_regex::BudgetMode::ConstBounded,
                        longest: false,
                        dialect: heme_regex::Dialect::Default,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(heme_regex::Refused { why, .. }) => return Err(re_failure(pattern, &why)),
        },
    )
}

pub(crate) fn num_value(n: i64) -> Value {
    Value::Number(Number { text: i64_text(n) })
}

/// Offset of the current match in bytes and in Unicode scalars. Count
/// intervening scalars once instead of starting at byte zero for every hit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReOffset {
    pub(crate) byte: u64,
    pub(crate) chars: u64,
}

pub(crate) fn re_offset(hay: &str, base: ReOffset, pos: u64) -> u64 {
    if pos < base.byte {
        return cp_offset(hay, pos);
    }
    base.chars + cp_offset(&hay[base.byte as usize..pos as usize], pos - base.byte)
}

pub(crate) fn capture_text(hay: &str, cap: &ReMatch, group: u64) -> Value {
    if let Some(sp) = re_match_get(cap, group) {
        return Value::Str(Str::from(&hay[sp.lo as usize..sp.hi as usize]));
    }
    Value::Null
}

/// jq writes `string` before `length` for empty and unmatched groups.
pub(crate) fn capture_object(
    hay: &str,
    base: ReOffset,
    cap: &ReMatch,
    group: u64,
    name: Str,
) -> Value {
    let mut acc = ObjAccum::new();
    if let Some(sp) = re_match_get(cap, group) {
        acc.set("offset", num_value(re_offset(hay, base, sp.lo) as i64));
        if sp.lo == sp.hi {
            acc.set("string", Value::Str(Str::new()));
            acc.set("length", num_value(0));
        } else {
            let count = cp_offset(&hay[sp.lo as usize..sp.hi as usize], sp.hi - sp.lo);
            acc.set("length", num_value(count as i64));
            acc.set("string", capture_text(hay, cap, group));
        }
    } else {
        acc.set("offset", num_value(-1));
        acc.set("string", Value::Null);
        acc.set("length", num_value(0));
    }
    acc.set(
        "name",
        if name.is_empty() {
            Value::Null
        } else {
            Value::Str(name)
        },
    );
    acc.into_value()
}

pub(crate) fn match_object(
    plan: &RegexPlan,
    hay: &str,
    cap: &ReMatch,
    base: &mut ReOffset,
) -> Value {
    let (lo, hi) = re_span0(cap, base.byte);
    *base = ReOffset {
        byte: lo,
        chars: re_offset(hay, *base, lo),
    };
    let mut acc = ObjAccum::new();
    acc.set("offset", num_value(base.chars as i64));
    acc.set(
        "length",
        num_value(cp_offset(&hay[lo as usize..hi as usize], hi - lo) as i64),
    );
    acc.set(
        "string",
        Value::Str(Str::from(&hay[lo as usize..hi as usize])),
    );
    let mut groups = Vec::new();
    for g in 1..re_match_len(cap) {
        groups.push_grown(capture_object(
            hay,
            *base,
            cap,
            g,
            re_capture_name(plan, g - 1),
        ));
    }
    acc.set("captures", list_of(groups));
    acc.into_value()
}

pub(crate) fn scan_item(hay: &str, cap: &ReMatch) -> Value {
    if re_match_len(cap) <= 1 {
        return capture_text(hay, cap, 0);
    }
    let mut groups = Vec::new();
    for g in 1..re_match_len(cap) {
        groups.push_grown(capture_text(hay, cap, g));
    }
    list_of(groups)
}

pub(crate) fn from_fast_captures(cap: &heme_regex::Captures) -> ReMatch {
    let total: u64 = cap.len();
    let mut slots: Vec<Option<heme_regex::Span>> = Vec::with_capacity(total as usize);
    for g in 0..total {
        slots.push_grown(cap.get(g));
    }
    ReMatch { slots }
}

/// Where the whole match of one capture set sits, or `fallback` when the engine recorded none.
pub(crate) fn re_span0(rm: &ReMatch, fallback: u64) -> (u64, u64) {
    match re_match_get(rm, 0) {
        Some(sp) => (sp.lo, sp.hi),
        None => (fallback, fallback),
    }
}

/// The byte just past one UTF-8 scalar that starts at `at`: an empty match advances by a whole
/// character, never into the middle of a multi-byte one. Answers `hay.len + 1` at end of input
/// so a caller's loop can stop without a second bound.
pub(crate) fn next_after_empty(hay: &str, at: u64) -> u64 {
    if at >= hay.len() as u64 {
        return hay.len() as u64 + 1;
    }
    let b: u8 = hay.as_bytes()[at as usize];
    let step: u64 = if b >= 128 { rt::text::scalar_len(b) } else { 1 };
    at + (if step > 0 { step } else { 1 })
}

/// Both engines return byte spans. Validate them once before slicing a
/// string, including for a pattern that explicitly selects byte mode.
pub(crate) fn re_boundary(hay: &str, at: u64) -> bool {
    at <= hay.len() as u64 && rt::text::is_char_boundary(hay, at)
}

pub(crate) fn captures_at(cr: &CompiledRe, hay: &str, at: u64) -> Result<Option<ReMatch>, Fault> {
    let matched = match cr {
        CompiledRe::Fast(m) => {
            let Some(cap) = m.captures_at(hay, at) else {
                return Ok(None);
            };
            from_fast_captures(&cap)
        }
        CompiledRe::Pcre(m) => {
            let Some(slots) = m.captures_at(hay.as_bytes(), at) else {
                return Ok(None);
            };
            ReMatch { slots }
        }
    };
    for &slot in matched.slots.iter() {
        if let Some(sp) = slot
            && (sp.lo > sp.hi || !re_boundary(hay, sp.lo) || !re_boundary(hay, sp.hi))
        {
            return Err(runtime("Regex failure: invalid UTF-8 match boundary"));
        }
    }
    Ok(Some(matched))
}

#[derive(Debug)]
pub(crate) struct RegexPlan {
    pub(crate) form: ReForm,
    pub(crate) code: CompiledRe,
    pub(crate) end_at: Option<CompiledRe>,
    pub(crate) nonempty: Option<CompiledRe>,
}

/// With `n`, a zero-width first alternative must not hide a non-empty
/// match starting at the same position. Force the alternative to have
/// consumed a scalar, then convert its relative spans back to byte offsets.
pub(crate) fn retry_nonempty(
    fallback: &CompiledRe,
    hay: &str,
    start: u64,
) -> Result<Option<ReMatch>, Fault> {
    let Some(mut hit) = captures_at(fallback, &hay[start as usize..hay.len()], 0)? else {
        return Ok(None);
    };
    for slot in hit.slots.iter_mut() {
        if let Some(sp) = *slot {
            *slot = Some(heme_regex::Span {
                lo: start + sp.lo,
                hi: start + sp.hi,
            });
        }
    }
    Ok(Some(hit))
}

/// FIND_LONGEST searches the remaining string, not just the first
/// position that matches. For ambiguous branches `find_at` can select
/// a wider span than leftmost-first capture extraction. Pin the end to
/// reconstruct its captures, keeping the original start context.
pub(crate) fn match_from(
    plan: &RegexPlan,
    hay: &str,
    at: u64,
    ceiling: Option<u64>,
) -> Result<Option<ReMatch>, Fault> {
    let mut best: Option<ReMatch> = None;
    let mut width = 0u64;
    let mut start = at;
    while start <= hay.len() as u64 {
        let Some(mut cap) = captures_at(&plan.code, hay, start)? else {
            break;
        };
        let (lo, hi) = re_span0(&cap, start);
        if lo < start {
            return Err(runtime("Regex failure: invalid match position"));
        }
        if lo == hi
            && lo < hay.len() as u64
            && let Some(alt) = &plan.nonempty
        {
            if let Some(found) = retry_nonempty(alt, hay, lo)? {
                cap = found;
            }
        }
        if plan.form.longest
            && let CompiledRe::Fast(m) = &plan.code
        {
            if let Some(sp) = heme_regex::find_at(m, hay, lo)
                && sp.lo == lo
                && sp.hi > hi
                && re_boundary(hay, sp.hi)
            {
                if cap.slots.len() == 1 {
                    cap.slots[0] = Some(sp);
                } else if let Some(end_at) = &plan.end_at
                    && let Some(exact) = captures_at(end_at, &hay[..sp.hi as usize], lo)?
                {
                    cap = exact;
                }
            }
        }
        let (begin, end) = re_span0(&cap, start);
        if (end > begin || !plan.form.skip_empty)
            && matches_edge(hay, begin, plan.form.edges.start)
            && matches_edge(hay, end, plan.form.edges.end)
        {
            if !plan.form.longest {
                return Ok(Some(cap));
            }
            if matches!(best, None) || end - begin > width {
                width = end - begin;
                best = Some(cap);
            }
            if limit_reached(width, ceiling) || width >= hay.len() as u64 - begin {
                break;
            }
        }
        start = next_after_empty(hay, begin);
        if plan.form.longest && start <= hay.len() as u64 && width >= hay.len() as u64 - start {
            break;
        }
    }
    Ok(best)
}

#[derive(Debug)]
pub(crate) struct RegexCursor {
    pub(crate) at: u64,
    pub(crate) ceiling: Option<u64>,
    pub(crate) echoes: u64,
    pub(crate) matched: Vec<bool>,
}

pub(crate) fn collapse_empty_match(mut cap: ReMatch, at: u64) -> ReMatch {
    for slot in cap.slots.iter_mut() {
        if matches!(*slot, Some(_)) {
            *slot = Some(heme_regex::Span { lo: at, hi: at });
        }
    }
    cap
}

pub(crate) fn echo_capture(at: u64, matched: &Vec<bool>) -> ReMatch {
    let mut slots: Vec<Option<heme_regex::Span>> = Vec::with_capacity(matched.len());
    for &ok in matched.iter() {
        slots.push_grown(if ok {
            Some(heme_regex::Span { lo: at, hi: at })
        } else {
            None
        });
    }
    ReMatch { slots }
}

/// Tests whether `plan` still matches an empty span at a non-start interior position
/// immediately after `hay[lo..next]` when no character matches ahead (what Oniguruma sees at
/// continuation bytes `lo + 1..next` in jq 1.8's byte-stepped `f_match` loop).
pub(crate) fn can_echo_empty(
    plan: &RegexPlan,
    hay: &str,
    lo: u64,
    next: u64,
) -> Result<Option<Vec<bool>>, Fault> {
    if !matches_edge(hay, next, plan.form.edges.start)
        || !matches_edge(hay, next, plan.form.edges.end)
    {
        return Ok(None);
    }
    let width = next - lo;
    let probe = rt::str_concat(&hay[lo as usize..next as usize], "\u{0000}");
    let Some(hit) = captures_at(&plan.code, &probe, width)? else {
        return Ok(None);
    };
    let (hlo, hhi) = re_span0(&hit, width);
    if hlo != width || hhi != width {
        return Ok(None);
    }
    let mut mask: Vec<bool> = Vec::with_capacity(hit.slots.len());
    for &slot in hit.slots.iter() {
        mask.push_grown(matches!(slot, Some(_)));
    }
    Ok(Some(mask))
}

/// jq 1.8 resumes after an empty match by one *byte* (`start = base + region->end[0] + 1`) while
/// reporting codepoint offsets via `jvp_utf8_next`. Never hand a partial UTF-8 character to
/// `pkg/regex`: represent interior continuation-byte empty matches at the next scalar boundary,
/// preserving which capture groups actually matched (`""` vs `null`).
pub(crate) fn next_match(
    plan: &RegexPlan,
    hay: &str,
    cursor: &mut RegexCursor,
) -> Result<Option<ReMatch>, Fault> {
    if cursor.echoes != 0 {
        cursor.echoes -= 1;
        return Ok(Some(echo_capture(cursor.at, &cursor.matched)));
    }
    if cursor.at > hay.len() as u64 {
        return Ok(None);
    }
    let Some(cap) = match_from(plan, hay, cursor.at, cursor.ceiling)? else {
        return Ok(None);
    };
    let (lo, hi) = re_span0(&cap, cursor.at);
    cursor.ceiling = Some(hi - lo);
    cursor.at = if plan.form.global {
        hi
    } else {
        hay.len() as u64 + 1
    };
    if lo == hi {
        if plan.form.global {
            cursor.at = next_after_empty(hay, lo);
            if cursor.at > lo + 1 && !plan.form.skip_empty {
                if let Some(mask) = can_echo_empty(plan, hay, lo, cursor.at)? {
                    cursor.echoes = cursor.at - lo - 1;
                    cursor.matched = mask;
                }
            }
        }
        return Ok(Some(collapse_empty_match(cap, lo)));
    }
    Ok(Some(cap))
}

pub(crate) fn named_object(plan: &RegexPlan, hay: &str, cap: &ReMatch) -> Value {
    let mut acc = ObjAccum::new();
    for g in 1..re_match_len(cap) {
        let name = re_capture_name(plan, g - 1);
        if !name.is_empty() {
            acc.set(&name, capture_text(hay, cap, g));
        }
    }
    acc.into_value()
}

/// Some jq 1.8 definitions add "g" to the flags before the matcher's own
/// argument checks (`"g" + $flags` in `scan`, `$flags + "g"` in `splits`/`split`/`gsub`).
pub(crate) fn modifiers(op: Builtin, flags: &Value) -> Result<Value, Fault> {
    if matches!(op, Builtin::Scan) {
        return value_add(&Value::Str(Str::lit("g")), flags);
    }
    if matches!(op, Builtin::Splits | Builtin::Split | Builtin::Gsub) {
        return value_add(flags, &Value::Str(Str::lit("g")));
    }
    Ok(flags.clone())
}

pub(crate) fn regex_plan(
    op: Builtin,
    input: &Value,
    pattern: &Value,
    flags: &Value,
) -> Result<RegexPlan, Fault> {
    let opts = modifiers(op, flags)?;
    if !matches!(input, Value::Str(_)) {
        return Err(runtime(&rt::text(&[
            &describe(input),
            &" cannot be matched, as it is not a string",
        ])));
    }
    let Value::Str(re) = pattern else {
        return Err(runtime(&rt::text(&[
            &describe(pattern),
            &" is not a string",
        ])));
    };
    let form = match &opts {
        Value::Null => re_form(re, "")?,
        Value::Str(text) => re_form(re, text)?,
        _ => return Err(runtime(&rt::text(&[&describe(&opts), &" is not a string"]))),
    };
    let code = compile_re(&form.pattern)?;
    let end_at: Option<CompiledRe> = if form.longest
        && let CompiledRe::Fast(m) = &code
        && !m.capture_names().is_empty()
    {
        Some(compile_re(&rt::text(&[&"(?:", &form.pattern, &")\\z"]))?)
    } else {
        None
    };
    let nonempty: Option<CompiledRe> = if form.skip_empty {
        Some(compile_re(&rt::text(&[
            &"\\A(?:",
            &form.pattern,
            &")(?<=[\\s\\S])",
        ]))?)
    } else {
        None
    };
    Ok(RegexPlan {
        form,
        code,
        end_at,
        nonempty,
    })
}

pub(crate) const REGEX_CACHE_CAP: u64 = 32;

#[derive(Debug)]
pub(crate) struct RegexCacheEntry {
    pub(crate) pattern: Str,
    pub(crate) flags: Str,
    pub(crate) plan: RegexPlan,
}

/// Each cache slot is a 1-element `buf<RegexCacheEntry>` so checking a plan out across recursive
/// `mut ast` evaluation moves only a 24-byte buffer header instead of copying `RegexPlan` inline.
pub(crate) fn regex_cache_remove(
    cache: &mut Vec<Vec<RegexCacheEntry>>,
    at: u64,
) -> Vec<RegexCacheEntry> {
    let mut j: u64 = at;
    let last: u64 = cache.len() as u64 - 1;
    while j < last {
        cache.swap(j as usize, (j + 1) as usize);
        j += 1;
    }
    cache.pop().expect("pop of an empty buffer")
}

pub(crate) fn regex_cache_take(
    cache: &mut Vec<Vec<RegexCacheEntry>>,
    pattern: &str,
    flags: &str,
) -> Option<Vec<RegexCacheEntry>> {
    let mut i: u64 = cache.len() as u64;
    while i > 0 {
        i -= 1;
        let e = &cache[i as usize][0];
        if e.pattern == *pattern && e.flags == *flags {
            return Some(regex_cache_remove(cache, i));
        }
    }
    None
}

pub(crate) fn regex_cache_put(cache: &mut Vec<Vec<RegexCacheEntry>>, slot: Vec<RegexCacheEntry>) {
    let key = &slot[0];
    // Avoid duplicate entries if a nested evaluation compiled the same key while ours was checked out.
    for i in 0..cache.len() as u64 {
        let e = &cache[i as usize][0];
        if e.pattern == key.pattern && e.flags == key.flags {
            return;
        }
    }
    if cache.len() as u64 >= REGEX_CACHE_CAP {
        let _ = regex_cache_remove(cache, 0);
    }
    cache.push_grown(slot);
}

pub(crate) fn regex_run_with_plan(
    ast: &mut Ast,
    call: RegexCall,
    hay: &str,
    plan: &RegexPlan,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut cursor = RegexCursor {
        at: 0,
        ceiling: None,
        echoes: 0,
        matched: Vec::new(),
    };
    if matches!(call.op, Builtin::Test) {
        let direct = !plan.form.skip_empty
            && matches!(plan.form.edges.start, GraphemeEdge::Either)
            && matches!(plan.form.edges.end, GraphemeEdge::Either);
        let found = if direct {
            re_is_match(&plan.code, hay)
        } else {
            matches!(next_match(plan, hay, &mut cursor)?, Some(_))
        };
        eval_pipe_limited(ast, conts, at, &Value::Bool(found), stop, sink)?;
        return Ok(());
    }
    if matches!(call.op, Builtin::Split | Builtin::Splits) {
        regex_split(ast, call.op, plan, hay, conts, at, stop, sink)?;
        return Ok(());
    }
    if let Some(filter) = call.replace {
        substitute(ast, plan, hay, filter, conts, at, stop, sink)?;
        return Ok(());
    }
    let mut base = ReOffset { byte: 0, chars: 0 };
    while !sink_reached(sink, stop) {
        let Some(cap) = next_match(plan, hay, &mut cursor)? else {
            break;
        };
        let value = match call.op {
            Builtin::Scan => scan_item(hay, &cap),
            Builtin::Capture => named_object(plan, hay, &cap),
            _ => match_object(plan, hay, &cap, &mut base),
        };
        eval_pipe_limited(ast, conts, at, &value, stop, sink)?;
    }
    Ok(())
}

pub(crate) fn regex_run(
    ast: &mut Ast,
    call: RegexCall,
    input: &Value,
    pattern: &Value,
    flags: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let opts = modifiers(call.op, flags)?;
    let Value::Str(hay) = input else {
        return Err(runtime(&rt::text(&[
            &describe(input),
            &" cannot be matched, as it is not a string",
        ])));
    };
    let Value::Str(re) = pattern else {
        return Err(runtime(&rt::text(&[
            &describe(pattern),
            &" is not a string",
        ])));
    };
    let flag_text: &str = match &opts {
        Value::Null => "",
        Value::Str(text) => text,
        _ => return Err(runtime(&rt::text(&[&describe(&opts), &" is not a string"]))),
    };
    let slot: Vec<RegexCacheEntry> = match regex_cache_take(&mut ast.regex_cache, re, flag_text) {
        Some(hit) => hit,
        None => vec![RegexCacheEntry {
            pattern: rt::owned(&re),
            flags: rt::owned(&flag_text),
            plan: regex_plan(call.op, input, pattern, flags)?,
        }],
    };
    let failed: Option<Fault> = match 'try_31: {
        match regex_run_with_plan(ast, call, hay, &slot[0].plan, conts, at, stop, sink) {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    regex_cache_put(&mut ast.regex_cache, slot);
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn regex_split(
    ast: &mut Ast,
    op: Builtin,
    plan: &RegexPlan,
    hay: &str,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut parts = Vec::new();
    let mut prev = 0u64;
    let mut cursor = RegexCursor {
        at: 0,
        ceiling: None,
        echoes: 0,
        matched: Vec::new(),
    };
    loop {
        let Some(cap) = next_match(plan, hay, &mut cursor)? else {
            break;
        };
        let (lo, hi) = re_span0(&cap, prev);
        let piece = Value::Str(if lo > prev {
            Str::from(&hay[prev as usize..lo as usize])
        } else {
            Str::new()
        });
        prev = hi;
        if matches!(op, Builtin::Split) {
            parts.push_grown(piece);
        } else {
            eval_pipe_limited(ast, conts, at, &piece, stop, sink)?;
            if sink_reached(sink, stop) {
                return Ok(());
            }
        }
    }
    let mut value = Value::Str(Str::from(&hay[prev as usize..hay.len()]));
    if matches!(op, Builtin::Split) {
        parts.push_grown(value);
        value = list_of(parts);
    }
    eval_pipe_limited(ast, conts, at, &value, stop, sink)
}

/// jq zips the replacement filter's answers by ordinal. Append each
/// capture's gap directly to its result string; no match or gap table.
pub(crate) fn substitute(
    ast: &mut Ast,
    plan: &RegexPlan,
    hay: &str,
    filter: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut result: Vec<Str> = Vec::new();
    let mut prev = 0u64;
    let mut cursor = RegexCursor {
        at: 0,
        ceiling: None,
        echoes: 0,
        matched: Vec::new(),
    };
    loop {
        let Some(cap) = next_match(plan, hay, &mut cursor)? else {
            break;
        };
        let (lo, hi) = re_span0(&cap, prev);
        let values = eval(ast, filter, named_object(plan, hay, &cap))?;
        for i in 0..values.len() as u64 {
            if i == result.len() as u64 {
                result.push_grown(Str::new());
            }
            result[i as usize].push_str(&hay[prev as usize..lo as usize]);
            match &values[i as usize] {
                Value::Str(text) => result[i as usize].push_str(text),
                Value::Null => {}
                other => {
                    return Err(arithmetic_fault(
                        &Value::Str(Str::from(&hay[prev as usize..lo as usize])),
                        other,
                        "added",
                    ));
                }
            }
        }
        prev = hi;
    }
    if result.is_empty() {
        eval_pipe_limited(ast, conts, at, &Value::Str(rt::owned(&hay)), stop, sink)?;
        return Ok(());
    }
    for mut text in result {
        if sink_reached(sink, stop) {
            break;
        }
        text.push_str(&hay[prev as usize..hay.len()]);
        eval_pipe_limited(ast, conts, at, &Value::Str(text), stop, sink)?;
    }
    Ok(())
}
