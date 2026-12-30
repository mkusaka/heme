//! `apps/bjq/query/parser.blood`.
use crate::*;

pub(crate) fn is_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

pub(crate) fn is_word_start(c: u8) -> bool {
    (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || c == b'_'
}

pub(crate) fn is_word_char(c: u8) -> bool {
    is_word_start(c) || is_digit(c)
}

pub(crate) fn is_space(c: u8) -> bool {
    c == b' ' || (c >= b'\t' && c <= b'\r')
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Purpose {
    Execute,
    Inspect,
}

#[derive(Debug)]
pub struct Parser {
    pub src: Str,
    pub file: OsPath,
    pub purpose: Purpose,
    pub arg_depth: u64,
    pub uses: Vec<NameUse>,
    pub sources: Vec<ModuleFile>,
    pub first_scope: u64,
    pub at: u64,
    pub last: Option<u64>,
    pub depth: u64,
    /// Deepest nesting reached inside the current subtree, including postfix `?` wrappers.
    pub(crate) peak_depth: u64,
    pub wraps: u64,
    pub nodes: Vec<Node>,
    pub vars: Vec<Var>,
    /// The lexical scopes in force, innermost last.
    pub scopes: Vec<Scope>,
    /// Every user `def` this query declares.
    pub funcs: Vec<Func>,
}

/// Count only runtime frames. Definitions resolve directly to a body
/// and capture the nearest enclosing binding or call.
pub(crate) fn scope_levels(p: &Parser, idx: u64) -> u64 {
    let mut n = 0u64;
    for i in idx + 1..p.scopes.len() as u64 {
        if !matches!(p.scopes[i as usize], Scope::Def(_)) {
            n += 1;
        }
    }
    n
}

impl Parser {
    pub fn peek(&self) -> u8 {
        if self.at < self.src.len() as u64 {
            self.src.as_bytes()[self.at as usize]
        } else {
            0
        }
    }
}

impl Parser {
    pub fn peek_at(&self, off: u64) -> u8 {
        let i: u64 = self.at + off;
        if i < self.src.len() as u64 {
            self.src.as_bytes()[i as usize]
        } else {
            0
        }
    }
}

impl Parser {
    pub fn eat(&mut self, c: u8) -> bool {
        if self.peek() == c {
            self.at = self.at + 1;
            true
        } else {
            false
        }
    }
}

impl Parser {
    pub fn expect(&mut self, c: u8) -> Result<(), Fault> {
        if self.eat(c) {
            return Ok(());
        }
        if c == b']' || c == b'}' || c == b')' {
            return Err(missing_close(self, ""));
        }
        Err(unexpected(
            self,
            if c == b'|' { ", expecting '|'" } else { "" },
        ))
    }
}

impl Parser {
    pub(crate) fn skip_comment(&mut self) {
        while self.at < self.src.len() as u64 {
            let start = self.at;
            self.at =
                rt::bytes::find_byte(self.src.as_bytes(), start, self.src.len() as u64, b'\n');
            if self.at == self.src.len() as u64 {
                return;
            }
            let mut end = self.at;
            if end > start && self.src.as_bytes()[(end - 1) as usize] == b'\r' {
                end -= 1;
            }
            let mut i = end;
            while i > start && self.src.as_bytes()[(i - 1) as usize] == b'\\' {
                i -= 1;
            }
            self.at += 1;
            if (end - i) % 2 == 0 {
                mark_end(self, end);
                return;
            }
            mark_end(self, end - 1);
        }
    }
}

impl Parser {
    pub fn skip(&mut self) {
        loop {
            if is_space(self.peek()) {
                let start = self.at;
                while is_space(self.peek()) {
                    self.at += 1;
                }
                mark_end(self, start);
            } else if self.peek() == b'#' {
                self.skip_comment();
            } else {
                return;
            }
        }
    }
}

impl Parser {
    pub fn word(&mut self) -> Str {
        let start: u64 = self.at;
        while is_word_char(self.peek()) {
            self.at = self.at + 1;
        }
        if self.at == start {
            return Str::new();
        }
        if self.at == self.src.len() as u64 {
            let c = if start > 0 {
                self.src.as_bytes()[(start - 1) as usize]
            } else {
                0
            };
            self.last = Some(if c == b'$' || c == b'.' || c == b'@' {
                start - 1
            } else {
                start
            });
        }
        Str::from(&self.src[start as usize..self.at as usize])
    }
}

impl Parser {
    pub fn at_word(&self, w: &str) -> bool {
        if self.at + w.len() as u64 > self.src.len() as u64 {
            return false;
        }
        for i in 0..w.len() as u64 {
            if self.src.as_bytes()[(self.at + i) as usize] != w.as_bytes()[i as usize] {
                return false;
            }
        }
        !is_word_char(self.peek_at(w.len() as u64))
    }
}

impl Parser {
    pub fn eat_word(&mut self, w: &str) -> bool {
        if !self.at_word(w) {
            return false;
        }
        let start = self.at;
        self.at += w.len() as u64;
        mark_end(self, start);
        true
    }
}

impl Parser {
    pub fn expect_word(&mut self, w: &str) -> Result<(), Fault> {
        if self.eat_word(w) {
            return Ok(());
        }
        Err(unexpected(
            self,
            if w == "as" {
                ", expecting FIELD or as or '.' or '['"
            } else {
                ""
            },
        ))
    }
}

impl Parser {
    pub fn add(&mut self, node: Node) -> NodeId {
        self.nodes.push_grown(node);
        NodeId {
            raw: self.nodes.len() as u64 - 1,
        }
    }
}

impl Parser {
    /// Counts container constructors so flat pipe chains like `1 | [.] | [.] | ...` cannot construct
    /// arbitrarily deep recursive `Value` trees.
    pub fn count_wrap(&mut self) -> Result<(), Fault> {
        if self.wraps >= MAX_WRAP_NODES {
            return Err(compile("query exceeds maximum container constructor count"));
        }
        self.wraps = self.wraps + 1;
        Ok(())
    }
}

impl Parser {
    /// Wraps `inner` in an error-suppressing `Node.Try`, deduplicating idempotent consecutive `?`s
    /// so `(1/0)????...` stays O(1) AST size and O(1) eval stack. Callers chaining steps after `?`
    /// charge [[MAX_QUERY_DEPTH]] when a new `Node.Try` is added.
    pub fn wrap_try(&mut self, inner: NodeId) -> NodeId {
        if matches!(
            self.nodes[inner.raw as usize],
            Node::Try { handler: None, .. }
        ) {
            return inner;
        }
        self.add(Node::Try {
            body: inner,
            handler: None,
        })
    }
}

impl Parser {
    /// Enters one nested recursive construct; every successful `nest` is paired with `unnest` so
    /// sibling expressions and flat chains never leak depth across the query.
    pub fn nest(&mut self) -> Result<(), Fault> {
        if self.depth >= MAX_QUERY_DEPTH {
            return Err(compile("query nests more than 64 levels deep"));
        }
        self.depth = self.depth + 1;
        if self.depth > self.peak_depth {
            self.peak_depth = self.depth;
        };
        Ok(())
    }
}

impl Parser {
    pub fn unnest(&mut self) {
        self.depth = self.depth - 1;
    }
}

#[derive(Debug)]
pub(crate) enum ParsedStr {
    Plain(Str),
    Interp(NodeId),
}

/// End of a contiguous jq lexer escape run starting at `from`.
/// Requires `src` to be valid UTF-8 and `from` to lie on a UTF-8 boundary (or `src.len()`).
/// jq wraps each contiguous escape run in quotes and hands it to `jv_parse`, so plain text,
/// `\(` interpolations, and the closing `"` terminate the run. For `\u`, stop before any
/// non-ASCII byte (matching jq 1.8.2); for a non-ASCII byte after `\`, advance past its
/// continuation bytes to the next `std.text.is_char_boundary` offset and end the run.
pub(crate) fn escape_run_end(src: &str, from: u64) -> u64 {
    let mut i = from;
    let n = src.len() as u64;
    while i + 1 < n && src.as_bytes()[i as usize] == b'\\' {
        let e = src.as_bytes()[(i + 1) as usize];
        if e == b'(' {
            break;
        }
        if e >= 128 {
            i += 2;
            while i < n && !rt::text::is_char_boundary(src, i) {
                i += 1;
            }
            break;
        }
        i += 2;
        if e == b'u' {
            let mut k = 0u64;
            while k < 4 && i < n {
                let b = src.as_bytes()[i as usize];
                if b == b'"' || b == b'\\' || b >= 128 {
                    break;
                }
                i += 1;
                k += 1;
            }
        }
    }
    i
}

impl Parser {
    /// Decodes one escape sequence after `\` (other than `\(` which starts interpolation) bounded
    /// by `run_end`. Matches `jv_parse` in jq 1.8: lone low surrogates decode to U+FFFD, while any
    /// high surrogate not immediately completed by a valid `\uDC00..\uDFFF` escape fails with
    /// `Invalid \uXXXX\uXXXX surrogate pair escape`.
    pub fn push_escape_bounded(&mut self, e: u8, run_end: u64, s: &mut Str) -> Result<(), Fault> {
        if e == 34 {
            rt::text::push_byte(s, 34);
            Ok(())
        } else if e == 92 {
            rt::text::push_byte(s, 92);
            Ok(())
        } else if e == 47 {
            rt::text::push_byte(s, 47);
            Ok(())
        } else if e == 98 {
            rt::text::push_byte(s, 8);
            Ok(())
        } else if e == 102 {
            rt::text::push_byte(s, 12);
            Ok(())
        } else if e == 110 {
            rt::text::push_byte(s, 10);
            Ok(())
        } else if e == 114 {
            rt::text::push_byte(s, 13);
            Ok(())
        } else if e == 116 {
            rt::text::push_byte(s, 9);
            Ok(())
        } else if e == 117 {
            if self.at + 4 > run_end {
                return Err(compile("Invalid \\uXXXX escape"));
            }
            let src_b = self.src.as_bytes();
            let Some(cp) = rt::json::decode_hex4(&src_b[..run_end as usize], self.at) else {
                return Err(compile("Invalid characters in \\uXXXX escape"));
            };
            self.at += 4;
            if is_high_surrogate(cp) {
                let Some(combined) = decode_surrogate_pair(cp, &src_b[..run_end as usize], self.at)
                else {
                    return Err(compile(PAIR_ERROR));
                };
                self.at += 6;
                s.push_str(&rt::text::from_scalar(combined));
                Ok(())
            } else if is_low_surrogate(cp) {
                s.push_str(&rt::text::from_scalar(0xfffd));
                Ok(())
            } else {
                s.push_str(&rt::text::from_scalar(cp));
                Ok(())
            }
        } else {
            Err(compile("Invalid escape"))
        }
    }
}

pub(crate) fn append_str_part(p: &mut Parser, acc: Option<NodeId>, part: NodeId) -> Option<NodeId> {
    match acc {
        None => Some(part),
        Some(prev) => Some(p.add(Node::Binary {
            op: BinOp::Add,
            left: prev,
            right: part,
        })),
    }
}

impl Parser {
    /// Parses a query string literal with JSON escapes and jq `\(expr)` interpolation.
    /// A lone low surrogate becomes U+FFFD; a high surrogate that no `\uDC00..\uDFFF` escape
    /// completes is jq's "Invalid \uXXXX\uXXXX surrogate pair escape" compile error.
    /// Interpolations lower to left-associated `+` over `expr | tostring`, matching jq 1.7's exact
    /// right-outer/left-inner Cartesian order and empty-stream suppression.
    pub fn parse_string(&mut self, wrap: Option<NodeId>) -> Result<ParsedStr, Fault> {
        self.expect(34)?;
        let mut text_start = self.at;
        let mut s: Str = Str::new();
        let mut has_interp: bool = false;
        let mut acc: Option<NodeId> = None;
        loop {
            if self.at >= self.src.len() as u64 {
                self.last = Some(if text_start < self.at {
                    text_start
                } else {
                    self.at - 1
                });
                return Err(unexpected(self, STRING_PART));
            }
            let c: u8 = self.src.as_bytes()[self.at as usize];
            if c == b'"' {
                self.at = self.at + 1;
                break;
            } else if c == b'\\' {
                if self.at + 1 == self.src.len() as u64 {
                    return Err(unexpected(self, STRING_PART));
                }
                if self.peek_at(1) == 40 {
                    self.at += 2;
                    {
                        let start = self.at - 2;
                        mark_end(self, start)
                    };
                    if !has_interp || !s.is_empty() {
                        if !s.is_empty() {
                            let lit: NodeId = self.add(Node::Literal(Value::Str(s.clone())));
                            acc = append_str_part(self, acc, lit);
                            s.clear();
                        }
                    }
                    has_interp = true;
                    self.nest()?;
                    let expr: NodeId = parse_pipe(self)?;
                    self.skip();
                    self.expect(41)?;
                    self.unnest();
                    text_start = self.at;
                    let render = match wrap {
                        Some(format) => self.add(Node::Call {
                            op: Builtin::Format,
                            arg: Some(format),
                        }),
                        None => self.add(Node::Call {
                            op: Builtin::Tostring,
                            arg: None,
                        }),
                    };
                    let part = self.add(Node::Pipe {
                        left: expr,
                        right: render,
                    });
                    acc = append_str_part(self, acc, part);
                } else {
                    let run_start = self.at;
                    let run_end = escape_run_end(&self.src, run_start);
                    while self.at < run_end {
                        let e: u8 = self.src.as_bytes()[(self.at + 1) as usize];
                        self.at += 2;
                        self.push_escape_bounded(e, run_end, &mut s)
                            .map_err(|err| invalid_escape(self, run_start, run_end, &err))?;
                    }
                }
            } else {
                // One whole scalar, never a byte of a multi-byte sequence: slicing a str at a
                // continuation byte traps, and a query string literal is UTF-8.
                let width: u64 = rt::text::scalar_len(self.peek());
                let end: u64 = if self.at + width > self.src.len() as u64 {
                    self.src.len() as u64
                } else {
                    self.at + width
                };
                s.push_str(&self.src[self.at as usize..end as usize]);
                self.at = end;
            }
        }
        if !has_interp {
            return Ok(ParsedStr::Plain(s));
        }
        if !s.is_empty() {
            let tail: NodeId = self.add(Node::Literal(Value::Str(s)));
            acc = append_str_part(self, acc, tail);
        }
        match acc {
            Some(node) => Ok(ParsedStr::Interp(node)),
            None => Ok(ParsedStr::Plain(Str::new())),
        }
    }
}

impl Parser {
    /// Normalizes a loose jq numeric literal (`01` -> `1`, `.5` -> `0.5`, `1.` -> `1`, `1.e2` -> `1e2`,
    /// `000.5` -> `0.5`) into strict RFC 8259 JSON number text.
    pub fn number_text(&mut self) -> Result<Str, Fault> {
        let start: u64 = self.at;
        let neg: bool = self.peek() == 45;
        if neg {
            self.at = self.at + 1;
        }
        let int_start: u64 = self.at;
        while is_digit(self.peek()) {
            self.at = self.at + 1;
        }
        let int_end: u64 = self.at;
        let leading_dot: bool = int_end == int_start;
        if leading_dot && !(self.peek() == 46 && is_digit(self.peek_at(1))) {
            return Err(compile("expected a number"));
        }
        let mut sig_int: u64 = int_start;
        while sig_int + 1 < int_end && self.src.as_bytes()[sig_int as usize] == b'0' {
            sig_int = sig_int + 1;
        }
        let stripped_zero: bool = sig_int > int_start;
        let mut bare_dot: bool = false;
        if self.peek() == 46 {
            self.at = self.at + 1;
            let frac_start: u64 = self.at;
            while is_digit(self.peek()) {
                self.at = self.at + 1;
            }
            bare_dot = self.at == frac_start;
        }
        let exp_start: u64 = self.at;
        if self.peek() == 101 || self.peek() == 69 {
            self.at = self.at + 1;
            if self.peek() == 43 || self.peek() == 45 {
                self.at = self.at + 1;
            }
            let ed_start: u64 = self.at;
            while is_digit(self.peek()) {
                self.at = self.at + 1;
            }
            if self.at == ed_start {
                self.at = exp_start;
            }
        }
        mark_end(self, start);
        if !leading_dot && !bare_dot && !stripped_zero {
            return Ok(Str::from(&self.src[start as usize..self.at as usize]));
        }
        let mut norm: Str = Str::new();
        if neg {
            rt::text::push_byte(&mut norm, b'-');
        }
        if leading_dot {
            rt::text::push_byte(&mut norm, b'0');
            norm.push_str(&self.src[int_start as usize..self.at as usize]);
        } else if bare_dot {
            norm.push_str(&self.src[sig_int as usize..int_end as usize]);
            if self.at > exp_start {
                norm.push_str(&self.src[exp_start as usize..self.at as usize]);
            }
        } else {
            norm.push_str(&self.src[sig_int as usize..self.at as usize]);
        }
        Ok(norm)
    }
}

/// Converts a parsed bracket index to `i64`, truncating toward zero (matching jq 1.7) and
/// handling exponents like `1e2` while preserving full 64-bit integer precision.
pub(crate) fn index_int_of(text: &str) -> i64 {
    if is_plain_int(text) {
        return int_of(text);
    }
    let f: f64 = text_f64(text);
    if f.is_nan() {
        return 0;
    }
    if f >= 9223372036854775808.0 {
        return 9223372036854775807;
    }
    if f <= -9223372036854775808.0 {
        return 0 - 9223372036854775807 - 1;
    }
    f as i64
}

/// The integer `text` names, truncated toward zero, saturated to `i64.MIN`/`i64.MAX` so a
/// silly slice bound or index stays a bound instead of wrapping or trapping.
pub(crate) fn int_of(text: &str) -> i64 {
    let mut i: u64 = 0;
    let mut neg: bool = false;
    if i < text.len() as u64 && text.as_bytes()[i as usize] == b'-' {
        neg = true;
        i = i + 1;
    }
    let mut v: u64 = 0;
    let mut big: bool = false;
    while i < text.len() as u64 {
        let c: u8 = text.as_bytes()[i as usize];
        if !is_digit(c) {
            break;
        }
        if v > 922337203685477580 {
            big = true;
        } else {
            v = v * 10 + (c - 48) as u64;
        }
        i = i + 1;
    }
    if big {
        v = 9223372036854775808;
    }
    if neg {
        if v >= 9223372036854775808 {
            0 - 9223372036854775807 - 1
        } else {
            0 - v as i64
        }
    } else if v > 9223372036854775807 {
        9223372036854775807
    } else {
        v as i64
    }
}

/// Extracts static numeric text from a literal or negated literal node, preserving exact digits.
pub(crate) fn static_num_text(nodes: &Vec<Node>, id: NodeId) -> Option<Str> {
    match &nodes[id.raw as usize] {
        Node::Literal(Value::Number(n)) => Some(n.text.clone()),
        Node::Negate(operand) => match &nodes[operand.raw as usize] {
            Node::Literal(Value::Number(n)) => {
                let mut whole_18__ = negated_number(&n.text);
                let Value::Number(neg) = &mut whole_18__ else {
                    return None;
                };
                let neg = rt::deep::take(neg);
                Some(neg.text)
            }
            _ => None,
        },
        _ => None,
    }
}

impl Parser {
    /// The node `$name` reads: lexically the nearest enclosing pattern binding or value parameter,
    /// otherwise a `--arg`/`--argjson` (or `$ARGS`) binding, otherwise a compile error.
    pub fn var_node(&mut self, name: &str) -> Result<NodeId, Fault> {
        let mut i: u64 = self.scopes.len() as u64;
        while i > self.first_scope {
            i = i - 1;
            match &self.scopes[i as usize] {
                Scope::Bind(names) => {
                    for k in 0..names.len() as u64 {
                        if names[k as usize].name == *name {
                            return Ok({
                                let node = Node::EnvVar {
                                    levels: scope_levels(self, i),
                                    slot: names[k as usize].slot,
                                };
                                self.add(node)
                            });
                        }
                    }
                }
                Scope::Call(func) => {
                    let mut k = self.funcs[*func as usize].params.len() as u64;
                    while k > 0 {
                        k -= 1;
                        if let ParamKind::Val(slot) =
                            self.funcs[*func as usize].params[k as usize].kind
                            && self.funcs[*func as usize].params[k as usize].name == *name
                        {
                            return Ok({
                                let node = Node::EnvVar {
                                    levels: scope_levels(self, i),
                                    slot,
                                };
                                self.add(node)
                            });
                        }
                    }
                }
                Scope::Def(..) | Scope::Label(..) => {}
            }
        }
        for j in 0..self.vars.len() as u64 {
            let var = &self.vars[j as usize].name;
            if var == name
                || (name.len() as u64 == 2 * var.len() as u64 + 2
                    && *name == rt::text(&[&var, &"::", &var]))
            {
                return Ok(self.add(Node::Var(j)));
            }
        }
        if name == "ENV" {
            return Ok(self.add(Node::Call {
                op: Builtin::Env,
                arg: None,
            }));
        }
        if name == "__loc__" {
            let line = rt::bytes::count_byte((&self.src[..self.at as usize]).as_bytes(), b'\n') + 1;
            let mut location = ObjAccum::new();
            location.set("file", Value::Str(self.file.display_safe()));
            location.set("line", number_of(line as f64));
            return Ok(self.add(Node::Literal(location.into_value())));
        }
        let at = if self.at > name.len() as u64 {
            self.at - name.len() as u64 - 1
        } else {
            0
        };
        Ok(unresolved(
            self,
            at,
            rt::text(&[&"$", &name, &" is not defined"]),
        ))
    }
}

pub(crate) fn parser(text: Str, vars: Vec<Var>) -> Parser {
    Parser {
        src: text,
        at: 0,
        depth: 0,
        wraps: 0,
        nodes: Vec::new(),
        vars,
        scopes: Vec::new(),
        funcs: Vec::new(),
        file: rt::OsPath::from_str("<top-level>"),
        purpose: Purpose::Execute,
        arg_depth: 0,
        uses: Vec::new(),
        sources: Vec::new(),
        first_scope: 0,
        last: None,
        peak_depth: 0,
    }
}

pub(crate) fn parse_query(text: Str, vars: Vec<Var>) -> Result<Ast, Fault> {
    parse_query_for_stack(text, vars, DEFAULT_STACK_BYTES)
}

/// `parse_query` with the recursion cap computed from the native stack the process really got:
/// `main` passes [[ensure_stack]]'s answer, so the cap follows `ulimit -s` instead of a constant.
pub(crate) fn parse_query_for_stack(
    text: Str,
    vars: Vec<Var>,
    stack_bytes: u64,
) -> Result<Ast, Fault> {
    finish_program(parser(text, vars), stack_bytes, Vec::new())
}

pub(crate) fn finish_program(
    mut p: Parser,
    stack_bytes: u64,
    libraries: Vec<LibraryEntry>,
) -> Result<Ast, Fault> {
    p.skip();
    if p.at >= p.src.len() as u64 {
        return Err(compile("Top-level program not given (try \".\")"));
    }
    let root = parse_pipe(&mut p)?;
    p.skip();
    if p.at < p.src.len() as u64 {
        return Err(unexpected(&p, ", expecting end of file"));
    }
    check_names(&p)?;
    let mut frames: Vec<Frame> = Vec::new();
    frames.push_grown(Frame {
        parent: 0,
        vars: Vec::new(),
        funcs: Vec::new(),
    });
    for nd in p.nodes.iter() {
        if let Node::CallParam { func, .. } = nd {
            p.funcs[*func as usize].has_call_param = true;
        }
    }
    let flow = plan_flow(&p.nodes, &p.funcs);
    let effects = has_effects(&p.nodes);
    let mut init_depth_ub: u64 = FAST_WALK_DEPTH;
    for vi in 0..p.vars.len() as u64 {
        if has_depth_at_least(&p.vars[vi as usize].value, FAST_WALK_DEPTH) {
            init_depth_ub = MAX_TREE_DEPTH;
        }
    }
    let mut ast = Ast {
        max_depth_ub: init_depth_ub,
        root,
        flow,
        origins: Vec::new(),
        reads_dot: Vec::new(),
        same_read_eq: Vec::new(),
        effects,
        nodes: p.nodes,
        vars: p.vars,
        funcs: p.funcs,
        frames,
        binds: Vec::new(),
        folds: Vec::new(),
        error_values: Vec::new(),
        try_seq: 0,
        label_seq: 0,
        try_escape: None,
        alt_seen: Vec::new(),
        counters: Vec::new(),
        max_depth: call_depth_cap(stack_bytes),
        cur: 0,
        depth: 0,
        path_borrows: 0,
        diag: Vec::new(),
        site: InputSite {
            name: Str::new(),
            line: 0,
            had_io: false,
        },
        feeds: Vec::new(),
        events: Vec::new(),
        program_origin: Str::new(),
        libraries,
        products: 0,
        path_targets: Vec::new(),
        path_ops: Vec::new(),
        pat_keys: Vec::new(),
        bind_memo: Vec::new(),
        regex_cache: Vec::new(),
    };
    ast.origins = plan_reads(&ast);
    ast.reads_dot = plan_reads_dot(&ast);
    ast.same_read_eq = plan_same_read_eq(&ast);
    Ok(ast)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PipeScope {
    Query,
    Member,
}

impl PipeScope {
    /// A comma joins filters in a query but starts the next entry in an object.
    /// Bindings and declarations also require parentheses in a member value.
    pub(crate) fn stage(self, p: &mut Parser) -> Result<NodeId, Fault> {
        match self {
            PipeScope::Query => parse_comma(p),
            PipeScope::Member => parse_expr(p),
        }
    }
}

pub(crate) fn parse_pipe(p: &mut Parser) -> Result<NodeId, Fault> {
    parse_stages(p, PipeScope::Query)
}

pub(crate) fn parse_stages(p: &mut Parser, scope: PipeScope) -> Result<NodeId, Fault> {
    let mut left = scope.stage(p)?;
    loop {
        p.skip();
        if p.peek() != b'|' || p.peek_at(1) == b'=' {
            break;
        }
        p.at += 1;
        let right = scope.stage(p)?;
        left = p.add(Node::Pipe { left, right });
    }
    Ok(left)
}

/// `as` binds one comma operand including arithmetic and assignment.
pub(crate) fn parse_as(p: &mut Parser) -> Result<NodeId, Fault> {
    let base = parse_expr(p)?;
    let saved: u64 = p.at;
    p.skip();
    if !p.eat_word("as") {
        p.at = saved;
        return Ok(base);
    }
    p.nest()?;
    let mut names: Vec<Binding> = Vec::new();
    let pattern = parse_patterns(p, &mut names)?;
    p.scopes.push_grown(Scope::Bind(names));
    p.skip();
    p.expect(124)?;
    let body: NodeId = parse_pipe(p)?;
    p.scopes.truncate(p.scopes.len() - 1);
    p.unnest();
    Ok(p.add(Node::Bind {
        expr: base,
        pattern,
        body,
    }))
}

/// `a, b`: both run on the same input, left first; binds tighter than `|` (jq 1.7 grammar).
/// Evaluated iteratively in `eval_comma`.
pub(crate) fn parse_comma(p: &mut Parser) -> Result<NodeId, Fault> {
    let mut left: NodeId = parse_operand(p)?;
    loop {
        p.skip();
        if !p.eat(44) {
            break;
        }
        let right: NodeId = parse_operand(p)?;
        left = p.add(Node::Comma { left, right });
    }
    Ok(left)
}

/// One comma operand: a `def` chain may start anywhere an expression may.
pub(crate) fn parse_operand(p: &mut Parser) -> Result<NodeId, Fault> {
    p.skip();
    if p.at_word("def") {
        return parse_defs(p);
    }
    if p.eat_word("label") {
        return parse_label(p);
    }
    parse_as(p)
}

/// A label introduces a fresh identity on every execution. Lower it to jq's
/// ordinary binding + try/catch so a closer `try` can intercept `break` too.
/// The lexical scope holds a value but never exposes it as a `$variable`.
pub(crate) fn parse_label(p: &mut Parser) -> Result<NodeId, Fault> {
    p.nest()?;
    p.skip();
    if !p.eat(b'$') || !is_word_start(p.peek()) {
        return Err(unexpected(p, ", expecting BINDING"));
    }
    let name = p.word().clone();
    p.skip();
    p.expect(b'|')?;
    let expr = p.add(Node::FreshLabel);
    p.scopes.push_grown(Scope::Label(name));
    let body = parse_pipe(p)?;
    let token = p.add(Node::EnvVar { levels: 0, slot: 0 });
    let input = p.add(Node::Identity);
    let cond = p.add(Node::Binary {
        op: BinOp::Eq,
        left: input,
        right: token,
    });
    let then = p.add(Node::Call {
        op: Builtin::Empty,
        arg: None,
    });
    let els = p.add(Node::Call {
        op: Builtin::Error,
        arg: None,
    });
    let handler = p.add(Node::If { cond, then, els });
    let guarded = p.add(Node::Try {
        body,
        handler: Some(handler),
    });
    p.scopes.truncate(p.scopes.len() - 1);
    p.unnest();
    Ok(p.add(Node::Bind {
        expr,
        pattern: Pattern::Var(0),
        body: guarded,
    }))
}

pub(crate) fn parse_break(p: &mut Parser) -> Result<NodeId, Fault> {
    let start = p.at - 5;
    p.skip();
    if !p.eat(b'$') || !is_word_start(p.peek()) {
        return Err({
            let err = unexpected(p, ", expecting BINDING");
            with_note(p, err, start, "break requires a label to break to")
        });
    }
    let label = p.word().clone();
    let mut i = p.scopes.len() as u64;
    while i > 0 {
        i -= 1;
        if let Scope::Label(name) = &p.scopes[i as usize]
            && *name == label
        {
            let token = {
                let node = Node::EnvVar {
                    levels: scope_levels(p, i),
                    slot: 0,
                };
                p.add(node)
            };
            return Ok(p.add(Node::Call {
                op: Builtin::Error,
                arg: Some(token),
            }));
        }
    }
    Ok(unresolved(
        p,
        start,
        rt::text(&[&"$*label-", &label, &" is not defined"]),
    ))
}

/// A group of definitions extends the lexical scope of the expression
/// after it. The functions are resolved once, including across aliases.
pub(crate) fn parse_defs(p: &mut Parser) -> Result<NodeId, Fault> {
    let base = p.scopes.len() as u64;
    parse_declarations(p)?;
    if p.at >= p.src.len() as u64 {
        return Err(compile("Top-level program not given (try \".\")"));
    }
    let body = parse_pipe(p)?;
    p.scopes.truncate(base as usize);
    Ok(body)
}

pub(crate) fn parse_declarations(p: &mut Parser) -> Result<(), Fault> {
    loop {
        p.skip();
        if !p.eat_word("def") {
            return Ok(());
        }
        p.nest()?;
        p.skip();
        if !is_word_start(p.peek()) {
            return Err(unexpected(p, ", expecting IDENT"));
        }
        let name = p.word().clone();
        let mut params: Vec<Param> = Vec::new();
        let mut values = 0u64;
        p.skip();
        if p.eat(b'(') {
            loop {
                p.skip();
                let kind = if p.peek() == b'$' && is_word_start(p.peek_at(1)) {
                    p.at += 1;
                    let slot = values;
                    values += 1;
                    ParamKind::Val(slot)
                } else {
                    ParamKind::Filter
                };
                if !is_word_start(p.peek()) {
                    return Err(unexpected(p, ", expecting IDENT or BINDING"));
                }
                let pname = p.word().clone();
                params.push_grown(Param { name: pname, kind });
                p.skip();
                if !p.eat(b';') {
                    break;
                }
            }
            if !p.eat(b')') {
                return Err(missing_close(p, ", expecting ';' or ')'"));
            }
            p.skip();
            if !p.eat(b':') {
                return Err(unexpected(p, ", expecting ':'"));
            }
        } else if !p.eat(b':') {
            return Err(unexpected(p, ", expecting '(' or ':'"));
        }
        let func: u64 = p.funcs.len() as u64;
        p.funcs.push_grown(Func {
            name,
            params,
            body: NodeId { raw: 0 },
            has_call_param: false,
        });
        p.scopes.push_grown(Scope::Def(func));
        p.scopes.push_grown(Scope::Call(func));
        let body: NodeId = parse_pipe(p)?;
        p.scopes.truncate(p.scopes.len() - 1);
        p.funcs[func as usize].body = body;
        p.skip();
        p.expect(59)?;
        // The `def`'s body was the nested construct; the next `def` (or the trailing expression)
        // is a sibling at the enclosing depth, so the level is given back here.
        p.unnest();
    }
}

pub(crate) fn assignment_op(p: &Parser) -> Option<AssignOp> {
    let c = p.peek();
    if c == b'=' && p.peek_at(1) != b'=' {
        return Some(AssignOp::Set);
    }
    if c == b'/' && p.peek_at(1) == b'/' && p.peek_at(2) == b'=' {
        return Some(AssignOp::Alt);
    }
    if p.peek_at(1) != b'=' {
        return None;
    }
    match c {
        b'|' => Some(AssignOp::Update),
        b'+' => Some(AssignOp::Add),
        b'-' => Some(AssignOp::Sub),
        b'*' => Some(AssignOp::Mul),
        b'%' => Some(AssignOp::Mod),
        b'/' => Some(AssignOp::Div),
        _ => None,
    }
}

/// `//` binds below every assignment. jq groups it to the right, but every
/// operand except the last discards false and null either way. Build the
/// left spine that eval_binary_into walks iteratively.
pub(crate) fn parse_expr(p: &mut Parser) -> Result<NodeId, Fault> {
    let mut left = parse_assign(p)?;
    loop {
        p.skip();
        if p.peek() != b'/' || p.peek_at(1) != b'/' || p.peek_at(2) == b'=' {
            break;
        }
        p.at += 2;
        let right = parse_assign(p)?;
        left = p.add(Node::Binary {
            op: BinOp::Alt,
            left,
            right,
        });
    }
    Ok(left)
}

/// Assignments, like comparisons, are non-associative. The RHS can
/// contain another assignment only inside a nested expression.
pub(crate) fn parse_assign(p: &mut Parser) -> Result<NodeId, Fault> {
    let path = parse_or(p)?;
    p.skip();
    let Some(op) = assignment_op(p) else {
        return Ok(path);
    };
    let start = p.at;
    p.at += if matches!(op, AssignOp::Set) {
        1
    } else if matches!(op, AssignOp::Alt) {
        3
    } else {
        2
    };
    mark_end(p, start);
    let rhs = parse_or(p)?;
    p.skip();
    if matches!(assignment_op(p), Some(_)) {
        return Err(unexpected(p, ""));
    }
    Ok(p.add(Node::Assign { path, op, rhs }))
}

pub(crate) fn parse_or(p: &mut Parser) -> Result<NodeId, Fault> {
    let mut left: NodeId = parse_and(p)?;
    loop {
        p.skip();
        if !p.eat_word("or") {
            break;
        }
        let right: NodeId = parse_and(p)?;
        left = p.add(Node::Binary {
            op: BinOp::Or,
            left,
            right,
        });
    }
    Ok(left)
}

pub(crate) fn parse_and(p: &mut Parser) -> Result<NodeId, Fault> {
    let mut left: NodeId = parse_cmp(p)?;
    loop {
        p.skip();
        if !p.eat_word("and") {
            break;
        }
        let right: NodeId = parse_cmp(p)?;
        left = p.add(Node::Binary {
            op: BinOp::And,
            left,
            right,
        });
    }
    Ok(left)
}

/// Non-associative comparison operators matching jq 1.7 (`1 == 1 == true` is a syntax error).
pub(crate) fn parse_cmp(p: &mut Parser) -> Result<NodeId, Fault> {
    let left: NodeId = parse_add(p)?;
    p.skip();
    let op: BinOp = if p.peek() == 61 && p.peek_at(1) == 61 {
        p.at = p.at + 2;
        BinOp::Eq
    } else if p.peek() == 33 && p.peek_at(1) == 61 {
        p.at = p.at + 2;
        BinOp::Ne
    } else if p.peek() == 60 && p.peek_at(1) == 61 {
        p.at = p.at + 2;
        BinOp::Le
    } else if p.peek() == 62 && p.peek_at(1) == 61 {
        p.at = p.at + 2;
        BinOp::Ge
    } else if p.peek() == 60 {
        p.at = p.at + 1;
        BinOp::Lt
    } else if p.peek() == 62 {
        p.at = p.at + 1;
        BinOp::Gt
    } else {
        return Ok(left);
    };
    let right: NodeId = parse_add(p)?;
    p.skip();
    let c = p.peek();
    if c == b'<' || c == b'>' || ((c == b'!' || c == b'=') && p.peek_at(1) == b'=') {
        return Err(unexpected(p, ""));
    }
    Ok(p.add(Node::Binary { op, left, right }))
}

pub(crate) fn parse_add(p: &mut Parser) -> Result<NodeId, Fault> {
    let mut left: NodeId = parse_mul(p)?;
    loop {
        p.skip();
        let op: BinOp = if p.peek() == 43 && p.peek_at(1) != 61 {
            p.at = p.at + 1;
            BinOp::Add
        } else if p.peek() == 45 && p.peek_at(1) != 61 {
            p.at = p.at + 1;
            BinOp::Sub
        } else {
            break;
        };
        let right: NodeId = parse_mul(p)?;
        left = p.add(Node::Binary { op, left, right });
    }
    Ok(left)
}

/// Unary `-` (higher precedence than `* / %`, matching jq 1.8: `-6 % 3` is `(-6) % 3 = 0`,
/// `-1e30 % 3` is `-2`, `6 / -3 * 2` is `-4`).
pub(crate) fn parse_unary(p: &mut Parser) -> Result<NodeId, Fault> {
    p.skip();
    if p.peek() == 45 && p.peek_at(1) != 61 {
        p.at = p.at + 1;
        p.nest()?;
        let operand: NodeId = parse_unary(p)?;
        p.unnest();
        return Ok(p.add(Node::Negate(operand)));
    }
    parse_term(p)
}

/// Operand of `try` or `catch`: binds tighter than `* / % +` (so `try 1/0` is `(try 1)/0` and
/// `try 1 catch 2 + 10` is `(try 1 catch 2) + 10`) while allowing unary `-` (`try -"a" catch "ok"`).
pub(crate) fn parse_try_operand(p: &mut Parser) -> Result<NodeId, Fault> {
    p.skip();
    if p.peek() == 45 {
        p.at = p.at + 1;
        p.nest()?;
        let operand: NodeId = parse_try_operand(p)?;
        p.unnest();
        return Ok(p.add(Node::Negate(operand)));
    }
    parse_term(p)
}

pub(crate) fn parse_term(p: &mut Parser) -> Result<NodeId, Fault> {
    p.skip();
    if p.eat_word("try") {
        let start = p.at - 3;
        p.nest()?;
        let body: NodeId = parse_try_operand(p)?;
        let saved: u64 = p.at;
        p.skip();
        let handler: Option<NodeId> = if p.eat_word("catch") {
            'try_34: {
                Ok(Some(match parse_try_operand(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                }))
            }
            .map_err(|err| with_note(p, err, start, "Possibly unterminated 'try' statement"))?
        } else {
            p.at = saved;
            None
        };
        p.unnest();
        return Ok(p.add(Node::Try { body, handler }));
    }
    parse_postfix(p)
}

pub(crate) fn parse_mul(p: &mut Parser) -> Result<NodeId, Fault> {
    let mut left: NodeId = parse_unary(p)?;
    loop {
        p.skip();
        let op: BinOp = if p.peek() == 42 && p.peek_at(1) != 61 {
            p.at = p.at + 1;
            BinOp::Mul
        } else if p.peek() == 47 && p.peek_at(1) != 47 && p.peek_at(1) != 61 {
            p.at = p.at + 1;
            BinOp::Div
        } else if p.peek() == 37 && p.peek_at(1) != 61 {
            p.at = p.at + 1;
            BinOp::Mod
        } else {
            break;
        };
        let right: NodeId = parse_unary(p)?;
        left = p.add(Node::Binary { op, left, right });
    }
    Ok(left)
}

pub(crate) fn parse_postfix(p: &mut Parser) -> Result<NodeId, Fault> {
    let saved_peak = p.peak_depth;
    p.peak_depth = p.depth;
    let mut base: NodeId = parse_primary(p)?;
    loop {
        let saved: u64 = p.at;
        p.skip();
        let c: u8 = p.peek();
        if c == b'.' && !is_digit(p.peek_at(1)) {
            p.at = p.at + 1;
            // jq accepts a redundant dot before a bracket after any term: `.a.[0]`,
            // `.[0].[1]`, and `.a.["b"]` are all `.[0]`-style steps.
            if p.peek() == 91 {
                continue;
            }
            base = parse_field_on(p, base)?;
        } else if c == b'[' {
            base = parse_brackets(p, base)?;
        } else if p.eat_opt_q() {
            // In jq 1.8, `Term '?'` is a `Term`, so field and bracket steps may follow it.
            // Each new `Node.Try` adds a recursive eval frame, so charge subtree nesting depth
            // (including any `Try`s already wrapped inside a parenthesized `base`).
            let wrapped = p.wrap_try(base);
            if wrapped.raw != base.raw {
                if p.peak_depth >= MAX_QUERY_DEPTH {
                    return Err(compile("query nests more than 64 levels deep"));
                }
                p.peak_depth += 1;
            }
            base = wrapped;
        } else {
            p.at = saved;
            break;
        }
    }
    if saved_peak > p.peak_depth {
        p.peak_depth = saved_peak;
    }
    Ok(base)
}
