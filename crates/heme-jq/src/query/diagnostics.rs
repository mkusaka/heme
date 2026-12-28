//! `apps/bjq/query/diagnostics.blood`.
use crate::*;

/// jq prints the source line, then as many spaces as the byte offset of
/// the offending token. Keep the plain message separate for embedders.
pub(crate) fn source_error(src: &str, file: &str, at: u64, msg: &str) -> Fault {
    let pos = if at > src.len() as u64 {
        src.len() as u64
    } else {
        at
    };
    let mut start = pos;
    while start > 0 && src.as_bytes()[(start - 1) as usize] != b'\n' {
        start -= 1;
    }
    let end = rt::bytes::find_byte(src.as_bytes(), pos, src.len() as u64, b'\n');
    let line = rt::bytes::count_byte((&src[..start as usize]).as_bytes(), b'\n') + 1;
    let mut text = Str::from(&src[start as usize..end as usize]);
    for _ in start..pos {
        rt::text::push_byte(&mut text, b' ');
    }
    Fault {
        kind: FaultKind::Compile(1),
        msg: rt::owned(&msg),
        path: rt::text(&[&" at ", &file, &", line ", &line, &":\n", &text]),
    }
}

pub(crate) fn compile_at(p: &Parser, at: u64, msg: &str) -> Fault {
    source_error(&p.src, &p.file.display_safe(), at, msg)
}

pub(crate) fn add_report(first: &mut Fault, next: &Fault) {
    let FaultKind::Compile(count) = first.kind else {
        return;
    };
    first.kind = FaultKind::Compile(count + 1);
    first.path.push_str("\njq: error: ");
    first.path.push_str(&next.msg);
    first.path.push_str(&next.path);
}

pub(crate) fn with_note(p: &Parser, mut err: Fault, at: u64, note: &str) -> Fault {
    if err.msg.starts_with("syntax error,") {
        add_report(&mut err, &compile_at(p, at, note));
    }
    err
}

/// Defer unresolved references until the whole query parses. Syntax errors
/// take precedence. A definition that nothing calls need not link. Only
/// after the first unresolved reference do we record calls for this check.
#[derive(Debug)]
pub(crate) enum NameUse {
    Call {
        caller: Option<u64>,
        callee: u64,
    },
    Missing {
        owner: Option<u64>,
        in_arg: bool,
        source: u64,
        at: u64,
        msg: Str,
    },
}

pub(crate) fn enclosing_function(p: &Parser) -> Option<u64> {
    let mut i = p.scopes.len() as u64;
    while i > p.first_scope {
        i -= 1;
        if let Scope::Call(func) = &p.scopes[i as usize] {
            return Some(*func);
        }
    }
    None
}

pub(crate) fn unresolved(p: &mut Parser, at: u64, msg: Str) -> NodeId {
    if matches!(p.purpose, Purpose::Execute) {
        // Store the text once, even for a long line with many missing names.
        let mut source = 0u64;
        while source < p.sources.len() as u64
            && !rt::bytes::eq(p.sources[source as usize].path.view_of(), p.file.view_of())
        {
            source += 1;
        }
        if source == p.sources.len() as u64 {
            p.sources.push_grown(ModuleFile {
                path: p.file.clone(),
                text: p.src.clone(),
            });
        }
        let owner = enclosing_function(p);
        p.uses.push_grown(NameUse::Missing {
            owner,
            in_arg: p.arg_depth != 0,
            source,
            at,
            msg,
        });
    }
    p.add(Node::Identity)
}

pub(crate) fn check_names(p: &Parser) -> Result<(), Fault> {
    if p.uses.is_empty() {
        return Ok(());
    }
    // A function's body precedes every call that can make it reachable.
    // Walking backwards handles nested declarations and self references.
    let mut live: Vec<bool> = Vec::new();
    for _ in p.funcs.iter() {
        live.push_grown(false);
    }
    let mut i = p.uses.len() as u64;
    let mut main_errors = false;
    while i > 0 {
        i -= 1;
        match &p.uses[i as usize] {
            NameUse::Call { caller, callee } => {
                if let Some(f) = *caller
                    && !live[f as usize]
                {
                    continue;
                }
                live[*callee as usize] = true;
            }
            NameUse::Missing { owner, in_arg, .. } => {
                if matches!(*owner, None) && !*in_arg {
                    main_errors = true;
                }
            }
        }
    }
    let mut report = compile("");
    let mut seen = false;
    for entry in p.uses.iter() {
        let NameUse::Missing {
            owner,
            in_arg,
            source,
            at,
            msg,
        } = entry
        else {
            continue;
        };
        if main_errors && (matches!(*owner, Some(_)) || *in_arg) {
            continue;
        }
        if let Some(f) = *owner
            && !live[f as usize]
        {
            continue;
        }
        let file = &p.sources[*source as usize];
        let err = source_error(&file.text, &file.path.display_safe(), *at, msg);
        if seen {
            add_report(&mut report, &err);
        } else {
            report = err;
            seen = true;
        }
        // A long line repeated for every typo must not exhaust the heap.
        if report.path.len() >= 1_048_576 {
            break;
        }
    }
    if seen {
        return Err(report);
    };
    Ok(())
}

/// At EOF jq points at the start of the lexeme it just consumed. Store
/// this position only for multi-byte lexemes and trailing whitespace.
pub(crate) fn mark_end(p: &mut Parser, start: u64) {
    if p.at == p.src.len() as u64 {
        p.last = Some(start);
    }
}

pub(crate) fn reserved(word: &str) -> bool {
    match word {
        "if" | "then" | "elif" | "else" | "end" | "try" | "catch" | "as" | "def" | "and" | "or"
        | "reduce" | "foreach" | "label" | "break" | "import" | "include" | "module" => true,
        _ => false,
    }
}

pub(crate) fn syntax_token(p: &Parser) -> Str {
    let c = p.peek();
    let n = p.peek_at(1);
    if p.at >= p.src.len() as u64 {
        return Str::lit("end of file");
    }
    if is_digit(c) || (c == b'.' && is_digit(n)) {
        return Str::lit("LITERAL");
    }
    if is_word_start(c) {
        let mut end = p.at + 1;
        while end < p.src.len() as u64 && is_word_char(p.src.as_bytes()[end as usize]) {
            end += 1;
        }
        let word = &p.src[p.at as usize..end as usize];
        if reserved(word) {
            return rt::owned(&word);
        }
        return Str::lit("IDENT");
    }
    if c == b'.' && is_word_start(n) {
        return Str::lit("FIELD");
    }
    if c == b'"' {
        return Str::lit("QQSTRING_START");
    }
    if c == b'$' && is_word_start(n) {
        return Str::lit("BINDING");
    }
    if c == b'@' && is_word_char(n) {
        return Str::lit("FORMAT");
    }
    if c == b']' || c == b'}' || c == b')' {
        let open = if c == b']' {
            b'['
        } else if c == b'}' {
            b'{'
        } else {
            b'('
        };
        if p.depth == 0 || rt::bytes::find_byte(p.src.as_bytes(), 0, p.at, open) == p.at {
            return Str::lit("INVALID_CHARACTER");
        }
    }
    if c >= 128 || c == b'@' || c == b'~' || c == b'\\' {
        return Str::lit("INVALID_CHARACTER");
    }
    if c == b'?' && n == b'/' && p.peek_at(2) == b'/' {
        return Str::lit("?//");
    }
    if c == b'/' && n == b'/' && p.peek_at(2) == b'=' {
        return Str::lit("//=");
    }
    if (n == b'='
        && (c == b'='
            || c == b'!'
            || c == b'<'
            || c == b'>'
            || c == b'|'
            || c == b'+'
            || c == b'-'
            || c == b'*'
            || c == b'/'
            || c == b'%'))
        || (c == b'/' && n == b'/')
    {
        return Str::from(&p.src[p.at as usize..(p.at + 2) as usize]);
    }
    rt::text(&[&"'", &&p.src[p.at as usize..(p.at + 1) as usize], &"'"])
}

pub(crate) fn unexpected(p: &Parser, suffix: &str) -> Fault {
    let pos = if p.at >= p.src.len() as u64 && p.at > 0 {
        p.last.unwrap_or_else(|| p.at - 1)
    } else {
        p.at
    };
    syntax_error(p, pos, &syntax_token(p), suffix)
}

/// If the parser needed a different closer, the lexical delimiter
/// stack would have rejected this character before returning the token.
pub(crate) fn missing_close(p: &Parser, suffix: &str) -> Fault {
    let c = p.peek();
    if c == b']' || c == b'}' || c == b')' {
        return syntax_error(p, p.at, "INVALID_CHARACTER", suffix);
    }
    unexpected(p, suffix)
}

pub(crate) fn syntax_error(p: &Parser, pos: u64, token: &str, suffix: &str) -> Fault {
    compile_at(
        p,
        pos,
        &rt::text(&[
            &"syntax error, unexpected ",
            &token,
            &suffix,
            &" (Unix shell quoting issues?)",
        ]),
    )
}

pub(crate) fn unexpected_term(p: &Parser) -> Fault {
    unexpected(
        p,
        if p.at == 0 {
            ", expecting end of file"
        } else {
            ""
        },
    )
}

pub(crate) const STRING_PART: &str =
    ", expecting QQSTRING_TEXT or QQSTRING_INTERP_START or QQSTRING_END";

pub(crate) fn invalid_escape(p: &Parser, run_start: u64, run_end: u64, original: &Fault) -> Fault {
    let raw = &p.src[run_start as usize..run_end as usize];
    let col = raw.len() as u64 + 2;
    compile_at(
        p,
        run_start,
        &rt::text(&[
            &original.msg,
            &" at line 1, column ",
            &col,
            &" (while parsing '\"",
            &raw,
            &"\"')",
        ]),
    )
}
