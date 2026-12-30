//! `apps/bjq/query/primary.blood`.
use crate::*;

/// Each arm writes the same frame. Missing members of the union are null;
/// binding a name twice overwrites its slot in document order.
pub(crate) fn bind_slot(names: &mut Vec<Binding>, name: Str) -> Pattern {
    for binding in names.iter() {
        if binding.name == name {
            return Pattern::Var(binding.slot);
        }
    }
    let slot = names.len() as u64;
    names.push_grown(Binding { name, slot });
    Pattern::Var(slot)
}

impl Parser {
    pub fn at_qalt(&self) -> bool {
        self.peek() == b'?' && self.peek_at(1) == b'/' && self.peek_at(2) == b'/'
    }
}

impl Parser {
    pub fn eat_opt_q(&mut self) -> bool {
        let saved_at = self.at;
        let saved_last = self.last;
        self.skip();
        if !self.at_qalt() && self.eat(b'?') {
            return true;
        }
        self.at = saved_at;
        self.last = saved_last;
        false
    }
}

pub(crate) fn parse_patterns(p: &mut Parser, names: &mut Vec<Binding>) -> Result<Pattern, Fault> {
    let first = parse_pattern(p, names)?;
    p.skip();
    if !p.at_qalt() {
        return Ok(first);
    }
    let mut arms: Vec<Pattern> = vec![first];
    while p.at_qalt() {
        p.at += 3;
        arms.push_grown(parse_pattern(p, names)?);
        p.skip();
    }
    Ok(Pattern::Choice {
        arms,
        width: names.len() as u64,
    })
}

pub(crate) fn parse_pattern(p: &mut Parser, names: &mut Vec<Binding>) -> Result<Pattern, Fault> {
    p.skip();
    if p.eat(b'$') {
        let name = p.word().clone();
        if name.is_empty() {
            return Err(compile("expected a variable name in a pattern"));
        }
        return Ok(bind_slot(names, name));
    }
    p.count_wrap()?;
    p.nest()?;
    if p.eat(b'[') {
        let mut parts: Vec<Pattern> = Vec::new();
        loop {
            parts.push_grown(parse_pattern(p, names)?);
            p.skip();
            if !p.eat(b',') {
                break;
            }
        }
        p.expect(b']')?;
        p.unnest();
        return Ok(Pattern::Array(parts));
    }
    if !p.eat(b'{') {
        return Err(unexpected(p, ", expecting BINDING or '[' or '{'"));
    }
    let mut fields: Vec<PatField> = Vec::new();
    loop {
        p.skip();
        let key: Key = if p.eat(b'$') {
            let name = p.word().clone();
            if name.is_empty() {
                return Err(compile("expected a variable name in a pattern"));
            }
            fields.push_grown(PatField {
                key: Key::Name(name.clone()),
                pat: bind_slot(names, name.clone()),
            });
            p.skip();
            if p.eat(b',') {
                continue;
            }
            if p.peek() == b'}' {
                break;
            }
            Key::Name(name)
        } else if p.eat(b'(') {
            let node = parse_pipe(p)?;
            p.skip();
            p.expect(b')')?;
            Key::Expr(node)
        } else if p.peek() == b'"' {
            match p.parse_string(None)? {
                ParsedStr::Plain(text) => Key::Name(text),
                ParsedStr::Interp(node) => Key::Expr(node),
            }
        } else if is_word_start(p.peek()) {
            Key::Name(p.word().clone())
        } else {
            return Err(unexpected(p, ""));
        };
        p.skip();
        p.expect(b':')?;
        fields.push_grown(PatField {
            key,
            pat: parse_pattern(p, names)?,
        });
        p.skip();
        if !p.eat(b',') {
            break;
        }
    }
    p.expect(b'}')?;
    p.unnest();
    Ok(Pattern::Object(fields))
}

/// Appends `.name`, `."name"`, or `."a\(.x)"` (with optional single `?`) onto `base`.
pub(crate) fn parse_field_on(p: &mut Parser, base: NodeId) -> Result<NodeId, Fault> {
    let c = p.peek();
    if is_space(c) || c == b'#' {
        p.skip();
        if p.peek() == b'[' {
            return Ok(base);
        }
        if p.peek() != b'"' {
            return Err(unexpected(p, ", expecting FORMAT or QQSTRING_START or '['"));
        }
    }
    if p.peek() == b'"' {
        match p.parse_string(None)? {
            ParsedStr::Plain(text) => {
                let optional: bool = p.eat_opt_q();
                let seg: NodeId = p.add(Node::Field {
                    name: text,
                    optional,
                });
                if matches!(p.nodes[base.raw as usize], Node::Identity) {
                    Ok(seg)
                } else {
                    Ok(p.add(Node::Pipe {
                        left: base,
                        right: seg,
                    }))
                }
            }
            ParsedStr::Interp(node) => {
                let optional: bool = p.eat_opt_q();
                Ok(p.add(Node::DynIndex {
                    target: base,
                    key: node,
                    optional,
                }))
            }
        }
    } else if is_word_start(c) {
        let name: Str = p.word().clone();
        let optional: bool = p.eat_opt_q();
        let seg: NodeId = p.add(Node::Field { name, optional });
        if matches!(p.nodes[base.raw as usize], Node::Identity) {
            Ok(seg)
        } else {
            Ok(p.add(Node::Pipe {
                left: base,
                right: seg,
            }))
        }
    } else {
        Err(unexpected(p, ", expecting FORMAT or QQSTRING_START or '['"))
    }
}

/// A path that starts with `.`: `..`, `.foo`, `."a b"`, `."a\(.x)"`, or bare `.` (postfix `.`,
/// `[`, and `?` steps are appended by `parse_postfix`).
pub(crate) fn parse_dot(p: &mut Parser) -> Result<NodeId, Fault> {
    let start = p.at - 1;
    if p.eat(b'.') {
        return Ok(p.add(Node::Recurse));
    }
    let id = p.add(Node::Identity);
    if is_word_start(p.peek()) {
        return parse_field_on(p, id);
    }
    p.skip();
    if p.peek() == b'"' {
        return parse_field_on(p, id);
    }
    let note = "try .[\"field\"] instead of .field for unusually named fields";
    if p.peek() == b'@' && is_word_char(p.peek_at(1)) {
        let key = parse_format(p)?;
        if matches!(
            p.nodes[key.raw as usize],
            Node::Call {
                op: Builtin::Format,
                ..
            }
        ) {
            p.skip();
            return Err({
                let err = unexpected(p, ", expecting QQSTRING_START");
                with_note(p, err, start, note)
            });
        }
        let optional = p.eat_opt_q();
        return Ok(p.add(Node::DynIndex {
            target: id,
            key,
            optional,
        }));
    }
    if is_word_start(p.peek()) {
        let saved = p.at;
        let w = p.word();
        if !reserved(&w) {
            p.skip();
            return Err({
                let err = unexpected(p, "");
                with_note(p, err, start, note)
            });
        }
        p.at = saved;
    } else if p.peek() == b'{' || p.peek() == b'$' || p.peek() == b'~' {
        return Err({
            let err = unexpected(p, "");
            with_note(p, err, start, note)
        });
    }
    Ok(id)
}

/// `[expr]`, `[a:b]`, `[:b]`, `[a:]`, `["key"]`, or `[]` as a suffix of `base`.
/// Plain literal indices, keys, and slices lower to static `Index`/`Field`/`Slice` nodes so
/// zero-DOM fast paths continue to apply unchanged.
pub(crate) fn parse_brackets(p: &mut Parser, base: NodeId) -> Result<NodeId, Fault> {
    p.expect(91)?;
    p.skip();
    if p.eat(93) {
        let optional: bool = p.eat_opt_q();
        let iterate: NodeId = p.add(Node::Iterate(optional));
        return Ok(p.add(Node::Pipe {
            left: base,
            right: iterate,
        }));
    }
    p.nest()?;
    if p.peek() == 58 {
        p.at = p.at + 1;
        p.skip();
        if p.peek() == 93 {
            return Err(unexpected(p, ""));
        }
        let to_node: NodeId = parse_pipe(p)?;
        p.skip();
        p.expect(93)?;
        p.unnest();
        let optional: bool = p.eat_opt_q();
        if let Some(t) = static_num_text(&p.nodes, to_node)
            && let Some(tv) = canon_i64_text(&t)
        {
            let slice: NodeId = p.add(Node::Slice {
                from: None,
                to: Some(SliceBound::Int(tv)),
                optional,
            });
            return Ok(p.add(Node::Pipe {
                left: base,
                right: slice,
            }));
        }
        return Ok(p.add(Node::DynSlice {
            target: base,
            from: None,
            to: Some(to_node),
            optional,
        }));
    }
    let first: NodeId = parse_pipe(p)?;
    p.skip();
    if p.eat(58) {
        p.skip();
        let to_opt: Option<NodeId> = if p.peek() == 93 {
            None
        } else {
            Some(parse_pipe(p)?)
        };
        p.skip();
        p.expect(93)?;
        p.unnest();
        let optional: bool = p.eat_opt_q();
        if let Some(ft) = static_num_text(&p.nodes, first)
            && let Some(fv) = canon_i64_text(&ft)
        {
            match to_opt {
                None => {
                    let slice: NodeId = p.add(Node::Slice {
                        from: Some(SliceBound::Int(fv)),
                        to: None,
                        optional,
                    });
                    return Ok(p.add(Node::Pipe {
                        left: base,
                        right: slice,
                    }));
                }
                Some(tn) => {
                    if let Some(tt) = static_num_text(&p.nodes, tn)
                        && let Some(tv) = canon_i64_text(&tt)
                    {
                        let slice: NodeId = p.add(Node::Slice {
                            from: Some(SliceBound::Int(fv)),
                            to: Some(SliceBound::Int(tv)),
                            optional,
                        });
                        return Ok(p.add(Node::Pipe {
                            left: base,
                            right: slice,
                        }));
                    }
                }
            }
        }
        return Ok(p.add(Node::DynSlice {
            target: base,
            from: Some(first),
            to: to_opt,
            optional,
        }));
    }
    p.expect(93)?;
    p.unnest();
    let optional: bool = p.eat_opt_q();
    if let Node::Literal(Value::Str(key)) = &p.nodes[first.raw as usize] {
        let field: NodeId = p.add(Node::Field {
            name: rt::owned(&key),
            optional,
        });
        return Ok(p.add(Node::Pipe {
            left: base,
            right: field,
        }));
    }
    if let Some(nt) = static_num_text(&p.nodes, first)
        && let Some(idx) = canon_i64_text(&nt)
    {
        let index: NodeId = p.add(Node::Index {
            index: idx,
            optional,
        });
        return Ok(p.add(Node::Pipe {
            left: base,
            right: index,
        }));
    }
    Ok(p.add(Node::DynIndex {
        target: base,
        key: first,
        optional,
    }))
}

pub(crate) fn parse_primary(p: &mut Parser) -> Result<NodeId, Fault> {
    p.skip();
    let c: u8 = p.peek();
    if c == b'.' {
        if is_digit(p.peek_at(1)) {
            let text: Str = p.number_text()?;
            Ok(p.add(Node::Literal(Value::Number(Number { text }))))
        } else {
            p.at = p.at + 1;
            parse_dot(p)
        }
    } else if c == 40 {
        p.nest()?;
        p.at = p.at + 1;
        let inner: NodeId = parse_pipe(p)?;
        p.skip();
        p.expect(41)?;
        p.unnest();
        Ok(inner)
    } else if c == b'[' {
        p.count_wrap()?;
        p.nest()?;
        p.at = p.at + 1;
        p.skip();
        if p.eat(93) {
            p.unnest();
            Ok(p.add(Node::Array(None)))
        } else {
            let body: NodeId = parse_pipe(p)?;
            p.skip();
            p.expect(93)?;
            p.unnest();
            Ok(p.add(Node::Array(Some(body))))
        }
    } else if c == b'{' {
        parse_object(p)
    } else if c == b'"' {
        match p.parse_string(None)? {
            ParsedStr::Plain(text) => Ok(p.add(Node::Literal(Value::Str(text)))),
            ParsedStr::Interp(node) => Ok(node),
        }
    } else if c == 36 {
        p.at += 1;
        if !is_word_start(p.peek()) {
            return Err(unexpected(p, ", expecting '$'"));
        }
        let name = qualified_name(p)?;
        {
            let start = p.at - name.len() as u64 - 1;
            mark_end(p, start)
        };
        p.var_node(&name)
    } else if c == b'@' {
        parse_format(p)
    } else if is_digit(c) {
        let text: Str = p.number_text()?;
        Ok(p.add(Node::Literal(Value::Number(Number { text }))))
    } else if is_word_start(c) {
        let w = qualified_name(p)?;
        if w == "null" {
            Ok(p.add(Node::Literal(Value::Null)))
        } else if w == "true" {
            Ok(p.add(Node::Literal(Value::Bool(true))))
        } else if w == "false" {
            Ok(p.add(Node::Literal(Value::Bool(false))))
        } else if w == "if" {
            parse_if(p)
        } else if w == "break" {
            parse_break(p)
        } else if w == "reduce" {
            parse_reduce(p)
        } else if w == "foreach" {
            parse_foreach(p)
        } else if reserved(&w) {
            p.at -= w.len() as u64;
            Err(unexpected_term(p))
        } else {
            {
                let start = p.at - w.len() as u64;
                mark_end(p, start)
            };
            parse_call(p, &w)
        }
    } else {
        Err(unexpected_term(p))
    }
}

/// Parse an argument list once. Resolve `(name, arity)` in lexical order,
/// then try the builtin registry. A parameter can shadow an earlier
/// parameter with the same name. A comma still belongs to a single filter.
pub(crate) fn parse_call(p: &mut Parser, name: &str) -> Result<NodeId, Fault> {
    let mut args: Vec<NodeId> = Vec::new();
    let saved = p.at;
    let mark = p.uses.len() as u64;
    p.skip();
    if p.eat(b'(') {
        p.nest()?;
        p.arg_depth += 1;
        loop {
            args.push_grown(parse_pipe(p)?);
            p.skip();
            if !p.eat(b';') {
                break;
            }
        }
        if !p.eat(b')') {
            return Err(missing_close(p, ", expecting ';' or ')'"));
        }
        p.arg_depth -= 1;
        p.unnest();
    } else {
        p.at = saved;
    }
    let count = args.len() as u64;
    let mut i = p.scopes.len() as u64;
    while i > p.first_scope {
        i -= 1;
        match p.scopes[i as usize] {
            Scope::Def(func) => {
                if p.funcs[func as usize].name == *name
                    && p.funcs[func as usize].params.len() as u64 == count
                {
                    if !p.uses.is_empty() {
                        let caller = enclosing_function(p);
                        p.uses.push_grown(NameUse::Call {
                            caller,
                            callee: func,
                        });
                    }
                    return Ok({
                        let node = Node::CallUser {
                            func,
                            holder: scope_levels(p, i),
                            args,
                        };
                        p.add(node)
                    });
                }
            }
            Scope::Call(func) => {
                if count == 0 {
                    let mut slot = p.funcs[func as usize].params.len() as u64;
                    while slot > 0 {
                        slot -= 1;
                        if p.funcs[func as usize].params[slot as usize].name == *name {
                            return Ok({
                                let node = Node::CallParam {
                                    func,
                                    holder: scope_levels(p, i),
                                    slot,
                                };
                                p.add(node)
                            });
                        }
                    }
                }
            }
            Scope::Bind(_) | Scope::Label(_) => {}
        }
    }
    let Some(op) = find_builtin(name, count) else {
        p.uses.truncate(mark as usize);
        return Ok(unresolved(
            p,
            saved - name.len() as u64,
            rt::text(&[&name, &"/", &count, &" is not defined"]),
        ));
    };
    if matches!(op, Builtin::Del) {
        return Ok(p.add(Node::Del(args[0])));
    }
    if let Some(call) = regex_call(op, &args) {
        return Ok(p.add(Node::Regex(call)));
    }
    match count {
        0 => Ok(p.add(Node::Call { op, arg: None })),
        1 => Ok(p.add(Node::Call {
            op,
            arg: Some(args[0]),
        })),
        2 => Ok(p.add(Node::Call2 {
            op,
            a: args[0],
            b: args[1],
        })),
        3 => Ok(p.add(Node::Call3 {
            op,
            a: args[0],
            b: args[1],
            c: args[2],
        })),
        4 => Ok(p.add(Node::Call4 {
            op,
            a: args[0],
            b: args[1],
            c: args[2],
            d: args[3],
        })),
        _ => Err(compile("too many arguments to a function")),
    }
}

pub(crate) fn parse_reduce(p: &mut Parser) -> Result<NodeId, Fault> {
    p.nest()?;
    p.skip();
    let expr = parse_expr(p)?;
    p.skip();
    p.expect_word("as")?;
    let mut names: Vec<Binding> = Vec::new();
    let pattern = parse_patterns(p, &mut names)?;
    // `INIT` reads the scope OUTSIDE the binding (jq: `10 as $x | reduce (1,2) as $x ($x; .)`),
    // so the pattern's scope opens only for `UPDATE`.
    p.skip();
    p.expect(40)?;
    let init: NodeId = parse_pipe(p)?;
    p.skip();
    p.expect(59)?;
    p.scopes.push_grown(Scope::Bind(names));
    // The update reads the state as its input; `|` after it belongs to the enclosing query.
    let update: NodeId = parse_pipe(p)?;
    p.skip();
    p.expect(41)?;
    p.scopes.truncate(p.scopes.len() - 1);
    p.unnest();
    Ok(p.add(Node::Reduce {
        expr,
        pattern,
        init,
        update,
    }))
}

/// `foreach EXP as PATTERN (INIT; UPDATE)` or `(INIT; UPDATE; EXTRACT)`: emit `EXTRACT` (the new
/// state unless written) after every update.
pub(crate) fn parse_foreach(p: &mut Parser) -> Result<NodeId, Fault> {
    p.nest()?;
    p.skip();
    let expr = parse_expr(p)?;
    p.skip();
    p.expect_word("as")?;
    let mut names: Vec<Binding> = Vec::new();
    let pattern = parse_patterns(p, &mut names)?;
    p.skip();
    p.expect(40)?;
    let init: NodeId = parse_pipe(p)?;
    p.skip();
    p.expect(59)?;
    p.scopes.push_grown(Scope::Bind(names));
    let update: NodeId = parse_pipe(p)?;
    p.skip();
    let mut extract: Option<NodeId> = None;
    if p.eat(59) {
        extract = Some(parse_pipe(p)?);
        p.skip();
    }
    p.expect(41)?;
    p.scopes.truncate(p.scopes.len() - 1);
    p.unnest();
    Ok(p.add(Node::Foreach {
        expr,
        pattern,
        init,
        update,
        extract,
    }))
}

/// `@name` (applied to the input) or `@name "text \(e)"` (each interpolation formatted).
pub(crate) fn formatter_named(w: &str) -> Option<Formatter> {
    if w == "text" {
        Some(Formatter::Text)
    } else if w == "json" {
        Some(Formatter::Json)
    } else if w == "html" {
        Some(Formatter::Html)
    } else if w == "uri" {
        Some(Formatter::Uri)
    } else if w == "csv" {
        Some(Formatter::Csv)
    } else if w == "tsv" {
        Some(Formatter::Tsv)
    } else if w == "sh" {
        Some(Formatter::Sh)
    } else if w == "base64" {
        Some(Formatter::Base64)
    } else if w == "base64d" {
        Some(Formatter::Base64d)
    } else {
        None
    }
}

pub(crate) fn parse_format(p: &mut Parser) -> Result<NodeId, Fault> {
    if !is_word_char(p.peek_at(1)) {
        return Err(unexpected_term(p));
    }
    p.at += 1;
    let w = p.word().clone();
    let format = p.add(Node::Literal(Value::Str(w)));
    let saved: u64 = p.at;
    p.skip();
    if p.peek() != 34 {
        p.at = saved;
        return Ok(p.add(Node::Call {
            op: Builtin::Format,
            arg: Some(format),
        }));
    }
    // Only this literal's own interpolations are formatted: a string nested inside one of them
    // parses with no wrapper, so `@uri "x=\({"a b":99}|.["a b"])"` never double-encodes.
    let parsed: ParsedStr = p.parse_string(Some(format))?;
    match parsed {
        ParsedStr::Plain(text) => Ok(p.add(Node::Literal(Value::Str(text)))),
        ParsedStr::Interp(node) => Ok(node),
    }
}

/// `if C then T elif C2 then T2 else E end`, with no `else` meaning `else . end` and the
/// whole elif chain built as `If` nodes evaluated iteratively in `eval_if`.
pub(crate) fn parse_if(p: &mut Parser) -> Result<NodeId, Fault> {
    let start = p.at - 2;
    p.nest()?;
    let mut conds: Vec<NodeId> = Vec::new();
    let mut thens: Vec<NodeId> = Vec::new();
    conds.push_grown(parse_pipe(p)?);
    p.skip();
    p.expect_word("then")?;
    let mut els = 'try_8: {
        thens.push_grown(match parse_pipe(p) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        });
        loop {
            p.skip();
            if !p.eat_word("elif") {
                break;
            }
            conds.push_grown(match parse_pipe(p) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            });
            p.skip();
            match p.expect_word("then") {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            thens.push_grown(match parse_pipe(p) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            });
        }
        p.skip();
        let tail = if p.eat_word("else") {
            match parse_pipe(p) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            }
        } else {
            p.add(Node::Identity)
        };
        p.skip();
        match p.expect_word("end") {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        Ok(tail)
    }
    .map_err(|err| with_note(p, err, start, "Possibly unterminated 'if' statement"))?;
    p.unnest();
    let mut i = conds.len() as u64;
    while i > 0 {
        i -= 1;
        els = p.add(Node::If {
            cond: conds[i as usize],
            then: thens[i as usize],
            els,
        });
    }
    Ok(els)
}

pub(crate) fn parse_object(p: &mut Parser) -> Result<NodeId, Fault> {
    p.count_wrap()?;
    p.nest()?;
    p.expect(123)?;
    let mut entries: Vec<Entry> = Vec::new();
    p.skip();
    if p.eat(125) {
        p.unnest();
        return Ok(p.add(Node::Object(entries)));
    }
    loop {
        p.skip();
        let c: u8 = p.peek();
        if c == 40 {
            let key_start = p.at;
            p.nest()?;
            p.at = p.at + 1;
            let node: NodeId = parse_pipe(p)?;
            p.skip();
            p.expect(41)?;
            p.unnest();
            p.skip();
            if !p.eat(b':') {
                return Err(unexpected(p, ", expecting ':'"));
            }
            if let Node::Literal(value) = &p.nodes[node.raw as usize] {
                if !matches!(value, Value::Str(_)) {
                    return Err(compile_at(
                        p,
                        key_start,
                        &rt::text(&[&"Cannot use ", &describe(value), &" as object key"]),
                    ));
                }
            }
            let value = parse_stages(p, PipeScope::Member)?;
            entries.push_grown(Entry {
                key: Key::Expr(node),
                value,
            });
        } else if c == 36 {
            p.at = p.at + 1;
            let name: Str = p.word().clone();
            if name == "" {
                return Err(compile("expected a variable name after a dollar sign"));
            }
            let var_node: NodeId = p.var_node(&name)?;
            p.skip();
            if p.eat(58) {
                let value = parse_stages(p, PipeScope::Member)?;
                entries.push_grown(Entry {
                    key: Key::Expr(var_node),
                    value,
                });
            } else {
                entries.push_grown(Entry {
                    key: Key::Name(name),
                    value: var_node,
                });
            }
        } else if c == b'"' {
            match p.parse_string(None)? {
                ParsedStr::Plain(name) => {
                    p.skip();
                    if p.eat(58) {
                        let value = parse_stages(p, PipeScope::Member)?;
                        entries.push_grown(Entry {
                            key: Key::Name(name),
                            value,
                        });
                    } else {
                        let field: NodeId = p.add(Node::Field {
                            name: name.clone(),
                            optional: false,
                        });
                        entries.push_grown(Entry {
                            key: Key::Name(name),
                            value: field,
                        });
                    }
                }
                ParsedStr::Interp(node) => {
                    p.skip();
                    if p.eat(58) {
                        let value = parse_stages(p, PipeScope::Member)?;
                        entries.push_grown(Entry {
                            key: Key::Expr(node),
                            value,
                        });
                    } else {
                        let id: NodeId = p.add(Node::Identity);
                        let field: NodeId = p.add(Node::DynIndex {
                            target: id,
                            key: node,
                            optional: false,
                        });
                        entries.push_grown(Entry {
                            key: Key::Expr(node),
                            value: field,
                        });
                    }
                }
            }
        } else if is_word_start(c) {
            let name: Str = p.word().clone();
            p.skip();
            if p.eat(58) {
                let value = parse_stages(p, PipeScope::Member)?;
                entries.push_grown(Entry {
                    key: Key::Name(name),
                    value,
                });
            } else {
                let field: NodeId = p.add(Node::Field {
                    name: name.clone(),
                    optional: false,
                });
                entries.push_grown(Entry {
                    key: Key::Name(name),
                    value: field,
                });
            }
        } else {
            return Err(unexpected(p, ""));
        }
        p.skip();
        if p.eat(44) {
            p.skip();
            if p.eat(125) {
                break;
            }
            continue;
        }
        if p.eat(125) {
            break;
        }
        return Err(missing_close(p, ", expecting '}'"));
    }
    p.unnest();
    Ok(p.add(Node::Object(entries)))
}
