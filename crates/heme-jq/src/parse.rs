//! The query parser: recursive descent over jq's grammar, resolving names as it goes, with
//! jq's (Bison's) wording for syntax errors.
use crate::ast::{Assign, Bin, Entry, Func, Id, Key, Node, Origin, Param, Pattern, Patterns};
use crate::ast::{Program, Regex};
use crate::json;
use crate::ops::{self, Op};
use crate::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const MAX_DEPTH: usize = 64;
const MAX_WRAPS: usize = 512;
const NO_PROGRAM: &str = "Top-level program not given (try \".\")";
const STRING_PART: &str = ", expecting QQSTRING_TEXT or QQSTRING_INTERP_START or QQSTRING_END";

/// One or more compile errors; `rest` holds the location and any further errors.
#[derive(Debug, Clone, Default)]
pub struct Fault {
    pub msg: String,
    pub rest: String,
    pub count: usize,
}

impl Fault {
    pub fn new(msg: impl Into<String>) -> Fault {
        Fault {
            msg: msg.into(),
            rest: String::new(),
            count: 1,
        }
    }
    pub fn text(&self) -> String {
        let s = if self.count == 1 { "" } else { "s" };
        format!(
            "jq: error: {}{}\njq: {} compile error{s}",
            self.msg, self.rest, self.count
        )
    }
    fn add(&mut self, next: &Fault) {
        self.count += 1;
        self.rest += "\njq: error: ";
        self.rest += &next.msg;
        self.rest += &next.rest;
    }
}

type P<T> = Result<T, Fault>;

fn source_error(src: &str, file: &str, at: usize, msg: &str) -> Fault {
    let b = src.as_bytes();
    let pos = at.min(b.len());
    let start = memchr::memrchr(b'\n', &b[..pos]).map_or(0, |i| i + 1);
    let end = memchr::memchr(b'\n', &b[pos..]).map_or(b.len(), |i| pos + i);
    let line = memchr::memchr_iter(b'\n', &b[..start]).count() + 1;
    let text = String::from_utf8_lossy(&b[start..end]);
    let pad = " ".repeat(pos - start);
    Fault {
        msg: msg.into(),
        rest: format!(" at {file}, line {line}:\n{text}{pad}"),
        count: 1,
    }
}

enum Scope {
    Label(String),
    Bind(Vec<String>),
    Call(usize),
    Def(usize),
}

/// References are checked once the whole query parses, so syntax errors win and an unused
/// definition may mention unknown names.
enum Use {
    Call {
        caller: Option<usize>,
        callee: usize,
    },
    Missing {
        owner: Option<usize>,
        in_arg: bool,
        source: usize,
        at: usize,
        msg: String,
    },
}

pub struct Import {
    path: String,
    alias: String,
    data: bool,
    options: Value,
}

/// How modules are found; the command line supplies the search path.
pub struct Libs {
    pub dirs: Vec<PathBuf>,
    pub origin: PathBuf,
    pub home: PathBuf,
}

pub struct Parser {
    src: Rc<str>,
    file: Rc<str>,
    /// Inspecting a module for `modulemeta`: unknown names are fine.
    inspect: bool,
    at: usize,
    last: Option<usize>,
    depth: usize,
    arg_depth: usize,
    wraps: usize,
    nodes: Vec<Node>,
    vars: Vec<(String, Value)>,
    scopes: Vec<Scope>,
    first_scope: usize,
    funcs: Vec<Func>,
    uses: Vec<Use>,
    sources: Vec<(Rc<str>, Rc<str>)>,
}

/// The end of the contiguous escapes from `from` on. `\(` starts an interpolation instead.
pub fn escape_run_end(b: &[u8], from: usize) -> usize {
    let mut end = from;
    while end + 1 < b.len() && b[end] == b'\\' && b[end + 1] != b'(' {
        let u = b[end + 1] == b'u';
        end += 2;
        if u {
            let n = b[end..].iter().take(4);
            end += n.take_while(|c| !matches!(c, b'"' | b'\\')).count();
        }
    }
    end
}

fn word_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}
fn word_char(c: u8) -> bool {
    word_start(c) || c.is_ascii_digit()
}
fn space(c: u8) -> bool {
    c == b' ' || (9..=13).contains(&c)
}

fn reserved(w: &str) -> bool {
    matches!(
        w,
        "if" | "then"
            | "elif"
            | "else"
            | "end"
            | "try"
            | "catch"
            | "as"
            | "def"
            | "and"
            | "or"
            | "reduce"
            | "foreach"
            | "label"
            | "break"
            | "import"
            | "include"
            | "module"
    )
}

enum Text {
    Plain(String),
    Interp(Id),
}

impl Parser {
    pub fn new(src: &str, file: &str, vars: Vec<(String, Value)>) -> Parser {
        Parser {
            src: src.into(),
            file: file.into(),
            inspect: false,
            at: 0,
            last: None,
            depth: 0,
            arg_depth: 0,
            wraps: 0,
            nodes: vec![],
            vars,
            scopes: vec![],
            first_scope: 0,
            funcs: vec![],
            uses: vec![],
            sources: vec![],
        }
    }

    // ---- lexing helpers

    fn peek(&self) -> u8 {
        self.peek_at(0)
    }
    fn peek_at(&self, n: usize) -> u8 {
        self.src.as_bytes().get(self.at + n).copied().unwrap_or(0)
    }
    fn done(&self) -> bool {
        self.at >= self.src.len()
    }
    fn eat(&mut self, c: u8) -> bool {
        let hit = self.peek() == c && !self.done();
        self.at += usize::from(hit);
        hit
    }
    /// At end of input Bison points at the start of the last lexeme.
    fn mark_end(&mut self, start: usize) {
        if self.at == self.src.len() {
            self.last = Some(start);
        }
    }

    fn skip(&mut self) {
        loop {
            let start = self.at;
            if space(self.peek()) {
                while space(self.peek()) {
                    self.at += 1;
                }
                self.mark_end(start);
            } else if self.peek() == b'#' {
                self.comment();
            } else {
                return;
            }
        }
    }

    /// A backslash before the newline continues a comment.
    fn comment(&mut self) {
        let src = self.src.clone();
        let b = src.as_bytes();
        while self.at < b.len() {
            let start = self.at;
            let Some(n) = memchr::memchr(b'\n', &b[start..]) else {
                self.at = b.len();
                return;
            };
            let mut end = start + n;
            self.at = end + 1;
            if end > start && b[end - 1] == b'\r' {
                end -= 1;
            }
            let slashes = b[start..end]
                .iter()
                .rev()
                .take_while(|c| **c == b'\\')
                .count();
            if slashes % 2 == 0 {
                self.mark_end(end);
                return;
            }
            self.mark_end(end - 1);
        }
    }

    fn word(&mut self) -> String {
        let start = self.at;
        while word_char(self.peek()) {
            self.at += 1;
        }
        if self.at == start {
            return String::new();
        }
        let sigil = start > 0 && matches!(self.src.as_bytes()[start - 1], b'$' | b'.' | b'@');
        self.mark_end(start - usize::from(sigil));
        self.src[start..self.at].to_string()
    }

    fn at_word(&self, w: &str) -> bool {
        self.src.as_bytes()[self.at..].starts_with(w.as_bytes())
            && !word_char(self.peek_at(w.len()))
    }

    fn eat_word(&mut self, w: &str) -> bool {
        if !self.at_word(w) {
            return false;
        }
        let start = self.at;
        self.at += w.len();
        self.mark_end(start);
        true
    }

    fn expect_word(&mut self, w: &str) -> P<()> {
        if self.eat_word(w) {
            return Ok(());
        }
        let hint = if w == "as" {
            ", expecting FIELD or as or '.' or '['"
        } else {
            ""
        };
        Err(self.unexpected(hint))
    }

    fn expect(&mut self, c: u8) -> P<()> {
        if self.eat(c) {
            return Ok(());
        }
        if matches!(c, b']' | b'}' | b')') {
            return Err(self.missing_close(""));
        }
        Err(self.unexpected(if c == b'|' { ", expecting '|'" } else { "" }))
    }

    fn qualified(&mut self) -> P<String> {
        let start = self.at;
        self.word();
        while self.peek() == b':' && self.peek_at(1) == b':' {
            self.at += 2;
            if !word_start(self.peek()) {
                return Err(self.unexpected(", expecting IDENT"));
            }
            self.word();
        }
        Ok(self.src[start..self.at].to_string())
    }

    fn at_alt(&self) -> bool {
        self.peek() == b'?' && self.peek_at(1) == b'/' && self.peek_at(2) == b'/'
    }
    fn eat_opt(&mut self) -> bool {
        !self.at_alt() && self.eat(b'?')
    }

    // ---- errors

    fn error_at(&self, at: usize, msg: &str) -> Fault {
        source_error(&self.src, &self.file, at, msg)
    }

    fn note(&self, mut e: Fault, at: usize, note: &str) -> Fault {
        if e.msg.starts_with("syntax error,") {
            e.add(&self.error_at(at, note));
        }
        e
    }

    fn token(&self) -> String {
        if self.done() {
            return "end of file".into();
        }
        let (c, n) = (self.peek(), self.peek_at(1));
        if c.is_ascii_digit() || (c == b'.' && n.is_ascii_digit()) {
            return "LITERAL".into();
        }
        if word_start(c) {
            let rest = &self.src[self.at..];
            let end = rest
                .bytes()
                .position(|c| !word_char(c))
                .unwrap_or(rest.len());
            let w = &rest[..end];
            return if reserved(w) {
                w.into()
            } else {
                "IDENT".into()
            };
        }
        let named = match c {
            b'.' if word_start(n) => "FIELD",
            b'"' => "QQSTRING_START",
            b'$' if word_start(n) => "BINDING",
            b'@' if word_char(n) => "FORMAT",
            _ => "",
        };
        if !named.is_empty() {
            return named.into();
        }
        const BAD: &str = "INVALID_CHARACTER";
        if matches!(c, b']' | b'}' | b')') {
            let open = match c {
                b']' => b'[',
                b'}' => b'{',
                _ => b'(',
            };
            if self.depth == 0 || !self.src.as_bytes()[..self.at].contains(&open) {
                return BAD.into();
            }
        }
        if c >= 128 || matches!(c, b'@' | b'~' | b'\\') {
            return BAD.into();
        }
        if self.at_alt() {
            return "?//".into();
        }
        if c == b'/' && n == b'/' && self.peek_at(2) == b'=' {
            return "//=".into();
        }
        if (n == b'=' && b"=!<>|+-*/%".contains(&c)) || (c == b'/' && n == b'/') {
            return self.src[self.at..self.at + 2].into();
        }
        format!("'{}'", c as char)
    }

    fn syntax(&self, pos: usize, token: &str, hint: &str) -> Fault {
        let msg = format!("syntax error, unexpected {token}{hint} (Unix shell quoting issues?)");
        self.error_at(pos, &msg)
    }

    fn unexpected(&self, hint: &str) -> Fault {
        let pos = if self.done() && self.at > 0 {
            self.last.unwrap_or(self.at - 1)
        } else {
            self.at
        };
        self.syntax(pos, &self.token(), hint)
    }

    fn missing_close(&self, hint: &str) -> Fault {
        if matches!(self.peek(), b']' | b'}' | b')') {
            return self.syntax(self.at, "INVALID_CHARACTER", hint);
        }
        self.unexpected(hint)
    }

    fn unexpected_term(&self) -> Fault {
        self.unexpected(if self.at == 0 {
            ", expecting end of file"
        } else {
            ""
        })
    }

    fn owner(&self) -> Option<usize> {
        let own = &self.scopes[self.first_scope..];
        own.iter().rev().find_map(|s| match s {
            Scope::Call(f) => Some(*f),
            _ => None,
        })
    }

    fn unresolved(&mut self, at: usize, msg: String) -> Id {
        if !self.inspect {
            let source = self.sources.iter().position(|s| s.0 == self.file);
            let source = source.unwrap_or_else(|| {
                self.sources.push((self.file.clone(), self.src.clone()));
                self.sources.len() - 1
            });
            let owner = self.owner();
            self.uses.push(Use::Missing {
                owner,
                in_arg: self.arg_depth != 0,
                source,
                at,
                msg,
            });
        }
        self.add(Node::Identity)
    }

    fn check_names(&self) -> P<()> {
        let mut live = vec![false; self.funcs.len()];
        let mut main_errors = false;
        // A body precedes every call that can reach it, so one backwards pass is enough.
        for u in self.uses.iter().rev() {
            match u {
                Use::Call { caller, callee } => {
                    if caller.is_none_or(|f| live[f]) {
                        live[*callee] = true;
                    }
                }
                Use::Missing { owner, in_arg, .. } => {
                    main_errors |= owner.is_none() && !in_arg;
                }
            }
        }
        let mut report: Option<Fault> = None;
        for u in &self.uses {
            let Use::Missing {
                owner,
                in_arg,
                source,
                at,
                msg,
            } = u
            else {
                continue;
            };
            if (main_errors && (owner.is_some() || *in_arg)) || owner.is_some_and(|f| !live[f]) {
                continue;
            }
            let (file, text) = &self.sources[*source];
            let e = source_error(text, file, *at, msg);
            match &mut report {
                Some(r) => r.add(&e),
                None => report = Some(e),
            }
            if report.as_ref().is_some_and(|r| r.rest.len() >= 1 << 20) {
                break;
            }
        }
        report.map_or(Ok(()), Err)
    }

    // ---- building

    fn node(&self, id: Id) -> &Node {
        &self.nodes[id as usize]
    }
    fn add(&mut self, n: Node) -> Id {
        self.nodes.push(n);
        (self.nodes.len() - 1) as Id
    }
    fn call(&mut self, op: Op, args: Vec<Id>) -> Id {
        self.add(Node::Call(op, args))
    }
    fn pipe(&mut self, a: Id, b: Id) -> Id {
        if matches!(self.node(a), Node::Identity) {
            return b;
        }
        self.add(Node::Pipe(a, b))
    }
    fn wrap(&mut self) -> P<()> {
        if self.wraps >= MAX_WRAPS {
            return Err(Fault::new(
                "query exceeds maximum container constructor count",
            ));
        }
        self.wraps += 1;
        Ok(())
    }
    fn nest(&mut self) -> P<()> {
        if self.depth >= MAX_DEPTH {
            return Err(Fault::new("query nests more than 64 levels deep"));
        }
        self.depth += 1;
        Ok(())
    }
    fn unnest(&mut self) {
        self.depth -= 1;
    }

    /// Run-time frames between the current scope and scope `i`; definitions have none.
    fn levels(&self, i: usize) -> usize {
        let inner = self.scopes[i + 1..].iter();
        inner.filter(|s| !matches!(s, Scope::Def(_))).count()
    }

    // ---- strings and literals

    fn string(&mut self, wrap: Option<Id>) -> P<Text> {
        self.at += 1;
        let mut text_start = self.at;
        let mut s: Vec<u8> = vec![];
        let mut acc: Option<Id> = None;
        let mut interp = false;
        fn join(p: &mut Parser, acc: Option<Id>, part: Id) -> Id {
            match acc {
                None => part,
                Some(a) => p.add(Node::Binary(Bin::Add, a, part)),
            }
        }
        fn literal(p: &mut Parser, s: &mut Vec<u8>) -> Id {
            let t = String::from_utf8_lossy(s).into_owned();
            s.clear();
            p.add(Node::Literal(Value::from(t)))
        }
        loop {
            if self.done() {
                self.last = Some(if text_start < self.at {
                    text_start
                } else {
                    self.at - 1
                });
                return Err(self.unexpected(STRING_PART));
            }
            match self.peek() {
                b'"' => {
                    self.at += 1;
                    break;
                }
                b'\\' if self.at + 1 == self.src.len() => {
                    return Err(self.unexpected(STRING_PART));
                }
                b'\\' if self.peek_at(1) == b'(' => {
                    self.at += 2;
                    self.mark_end(self.at - 2);
                    if !s.is_empty() {
                        let lit = literal(self, &mut s);
                        acc = Some(join(self, acc, lit));
                    }
                    interp = true;
                    self.nest()?;
                    let e = self.pipeline()?;
                    self.skip();
                    self.expect(b')')?;
                    self.unnest();
                    text_start = self.at;
                    let render = match wrap {
                        Some(f) => self.call(Op::Format, vec![f]),
                        None => self.call(Op::Tostring, vec![]),
                    };
                    let part = self.add(Node::Pipe(e, render));
                    acc = Some(join(self, acc, part));
                }
                b'\\' => self.escapes(&mut s)?,
                c => {
                    s.push(c);
                    self.at += 1;
                }
            }
        }
        if !interp {
            return Ok(Text::Plain(String::from_utf8_lossy(&s).into_owned()));
        }
        if !s.is_empty() {
            let tail = literal(self, &mut s);
            acc = Some(join(self, acc, tail));
        }
        Ok(match acc {
            Some(id) => Text::Interp(id),
            None => Text::Plain(String::new()),
        })
    }

    /// jq hands each contiguous run of escapes to its JSON parser as one string.
    fn escapes(&mut self, s: &mut Vec<u8>) -> P<()> {
        let src = self.src.clone();
        let b = src.as_bytes();
        let start = self.at;
        let mut end = escape_run_end(b, start);
        while !src.is_char_boundary(end) {
            end += 1;
        }
        let run = &b[start..end];
        let mut i = 0;
        while i < run.len() {
            match json::escape(&run[i + 1..], s) {
                Ok(n) => i += 1 + n,
                Err(m) => {
                    let raw = &src[start..end];
                    let msg = format!(
                        "{m} at line 1, column {} (while parsing '\"{raw}\"')",
                        raw.len() + 2
                    );
                    return Err(self.error_at(start, &msg));
                }
            }
        }
        self.at = end;
        Ok(())
    }

    fn number(&mut self) -> P<Id> {
        let start = self.at;
        let Some((t, n)) = json::number_text(&self.src.as_bytes()[start..]) else {
            return Err(Fault::new("expected a number"));
        };
        self.at += n;
        self.mark_end(start);
        Ok(self.add(Node::Literal(Value::literal(&t))))
    }

    fn format(&mut self) -> P<Id> {
        if !word_char(self.peek_at(1)) {
            return Err(self.unexpected_term());
        }
        self.at += 1;
        let w = self.word();
        let name = self.add(Node::Literal(Value::from(w)));
        let saved = self.at;
        self.skip();
        if self.peek() != b'"' {
            self.at = saved;
            return Ok(self.call(Op::Format, vec![name]));
        }
        Ok(match self.string(Some(name))? {
            Text::Plain(t) => self.add(Node::Literal(Value::from(t))),
            Text::Interp(id) => id,
        })
    }

    // ---- names

    fn var(&mut self, name: &str) -> Id {
        for i in (self.first_scope..self.scopes.len()).rev() {
            let slot = match &self.scopes[i] {
                Scope::Bind(names) => names.iter().position(|n| n == name),
                Scope::Call(f) => {
                    let ps = &self.funcs[*f].params;
                    let hit = ps.iter().rposition(|p| p.is_val && p.name == name);
                    hit.map(|k| ps[..k].iter().filter(|p| p.is_val).count())
                }
                _ => None,
            };
            if let Some(slot) = slot {
                let levels = self.levels(i);
                return self.add(Node::Var { levels, slot });
            }
        }
        let twice = name.split_once("::").filter(|(a, b)| a == b);
        let hit = self
            .vars
            .iter()
            .position(|(v, _)| v == name || twice.is_some_and(|t| t.0 == v));
        if let Some(i) = hit {
            return self.add(Node::Global(i));
        }
        if name == "ENV" {
            return self.call(Op::Env, vec![]);
        }
        if name == "__loc__" {
            let line = memchr::memchr_iter(b'\n', &self.src.as_bytes()[..self.at]).count() + 1;
            let mut o = crate::value::Obj::new();
            o.set("file".into(), Value::from(&*self.file));
            o.set("line".into(), Value::Num(line as f64));
            return self.add(Node::Literal(Value::obj(o)));
        }
        let at = self.at.saturating_sub(name.len() + 1);
        self.unresolved(at, format!("${name} is not defined"))
    }

    fn function(&mut self, name: &str) -> P<Id> {
        let (saved, mark) = (self.at, self.uses.len());
        let mut args = vec![];
        self.skip();
        if self.eat(b'(') {
            self.nest()?;
            self.arg_depth += 1;
            loop {
                args.push(self.pipeline()?);
                self.skip();
                if !self.eat(b';') {
                    break;
                }
            }
            if !self.eat(b')') {
                return Err(self.missing_close(", expecting ';' or ')'"));
            }
            self.arg_depth -= 1;
            self.unnest();
        } else {
            self.at = saved;
        }
        for i in (self.first_scope..self.scopes.len()).rev() {
            match self.scopes[i] {
                Scope::Def(func) => {
                    let f = &self.funcs[func];
                    if f.name == name && f.params.len() == args.len() {
                        let caller = self.owner();
                        self.uses.push(Use::Call {
                            caller,
                            callee: func,
                        });
                        let holder = self.levels(i);
                        return Ok(self.add(Node::CallUser { func, holder, args }));
                    }
                }
                Scope::Call(func) if args.is_empty() => {
                    let ps = &self.funcs[func].params;
                    if let Some(slot) = ps.iter().rposition(|p| p.name == name) {
                        let holder = self.levels(i);
                        return Ok(self.add(Node::CallParam { func, holder, slot }));
                    }
                }
                _ => {}
            }
        }
        let Some(op) = ops::find(name, args.len()) else {
            self.uses.truncate(mark);
            let msg = format!("{name}/{} is not defined", args.len());
            return Ok(self.unresolved(saved - name.len(), msg));
        };
        let edit = matches!(op, Op::Sub | Op::Gsub);
        let is_regex = match op {
            Op::Test | Op::Match | Op::Capture | Op::Scan | Op::Splits => true,
            Op::Split => args.len() == 2,
            _ => edit,
        };
        Ok(self.add(if is_regex {
            let f = 1 + usize::from(edit);
            Node::Regex(Regex {
                op,
                pattern: args[0],
                flags: args.get(f).copied(),
                replace: edit.then(|| args[1]),
            })
        } else if op == Op::Del {
            Node::Del(args[0])
        } else {
            Node::Call(op, args)
        }))
    }

    // ---- grammar

    fn pipeline(&mut self) -> P<Id> {
        self.stages(false)
    }

    /// In an object value a comma starts the next member instead.
    fn stages(&mut self, member: bool) -> P<Id> {
        let stage = |p: &mut Parser| if member { p.expr() } else { p.comma() };
        let mut left = stage(self)?;
        loop {
            self.skip();
            if self.peek() != b'|' || self.peek_at(1) == b'=' {
                return Ok(left);
            }
            self.at += 1;
            let right = stage(self)?;
            left = self.add(Node::Pipe(left, right));
        }
    }

    fn comma(&mut self) -> P<Id> {
        let mut left = self.operand()?;
        loop {
            self.skip();
            if !self.eat(b',') {
                return Ok(left);
            }
            let right = self.operand()?;
            left = self.add(Node::Comma(left, right));
        }
    }

    fn operand(&mut self) -> P<Id> {
        self.skip();
        if self.at_word("def") {
            let base = self.scopes.len();
            self.declarations()?;
            if self.done() {
                return Err(Fault::new(NO_PROGRAM));
            }
            let body = self.pipeline()?;
            self.scopes.truncate(base);
            return Ok(body);
        }
        if self.eat_word("label") {
            return self.label();
        }
        let base = self.expr()?;
        let saved = self.at;
        self.skip();
        if !self.eat_word("as") {
            self.at = saved;
            return Ok(base);
        }
        self.nest()?;
        let (pat, names) = self.patterns()?;
        self.scopes.push(Scope::Bind(names));
        self.skip();
        self.expect(b'|')?;
        let body = self.pipeline()?;
        self.scopes.pop();
        self.unnest();
        Ok(self.add(Node::Bind(base, pat, body)))
    }

    /// `label $x | f` binds a fresh token; `break $x` throws it. A closer `try` can see it.
    fn label(&mut self) -> P<Id> {
        self.nest()?;
        self.skip();
        if !self.eat(b'$') || !word_start(self.peek()) {
            return Err(self.unexpected(", expecting BINDING"));
        }
        let name = self.word();
        self.skip();
        self.expect(b'|')?;
        let fresh = self.add(Node::FreshLabel);
        self.scopes.push(Scope::Label(name));
        let body = self.pipeline()?;
        let token = self.add(Node::Var { levels: 0, slot: 0 });
        let input = self.add(Node::Identity);
        let cond = self.add(Node::Binary(Bin::Eq, input, token));
        let then = self.call(Op::Empty, vec![]);
        let els = self.call(Op::Error, vec![]);
        let handler = self.add(Node::If(cond, then, els));
        let guarded = self.add(Node::Try(body, Some(handler)));
        self.scopes.pop();
        self.unnest();
        let pat = Patterns {
            arms: vec![Pattern::Var(0)],
            width: 1,
        };
        Ok(self.add(Node::Bind(fresh, pat, guarded)))
    }

    fn breaks(&mut self) -> P<Id> {
        let start = self.at - 5;
        self.skip();
        if !self.eat(b'$') || !word_start(self.peek()) {
            let e = self.unexpected(", expecting BINDING");
            return Err(self.note(e, start, "break requires a label to break to"));
        }
        let name = self.word();
        let hit = self
            .scopes
            .iter()
            .rposition(|s| matches!(s, Scope::Label(n) if *n == name));
        match hit {
            Some(i) => {
                let levels = self.levels(i);
                let token = self.add(Node::Var { levels, slot: 0 });
                Ok(self.call(Op::Error, vec![token]))
            }
            None => Ok(self.unresolved(start, format!("$*label-{name} is not defined"))),
        }
    }

    fn declarations(&mut self) -> P<()> {
        loop {
            self.skip();
            if !self.eat_word("def") {
                return Ok(());
            }
            self.nest()?;
            self.skip();
            if !word_start(self.peek()) {
                return Err(self.unexpected(", expecting IDENT"));
            }
            let name = self.word();
            let mut params = vec![];
            self.skip();
            if self.eat(b'(') {
                loop {
                    self.skip();
                    let is_val = self.peek() == b'$' && word_start(self.peek_at(1));
                    self.at += usize::from(is_val);
                    if !word_start(self.peek()) {
                        return Err(self.unexpected(", expecting IDENT or BINDING"));
                    }
                    let name = self.word();
                    params.push(Param { name, is_val });
                    self.skip();
                    if !self.eat(b';') {
                        break;
                    }
                }
                if !self.eat(b')') {
                    return Err(self.missing_close(", expecting ';' or ')'"));
                }
                self.skip();
                if !self.eat(b':') {
                    return Err(self.unexpected(", expecting ':'"));
                }
            } else if !self.eat(b':') {
                return Err(self.unexpected(", expecting '(' or ':'"));
            }
            let func = self.funcs.len();
            self.funcs.push(Func {
                name,
                params,
                body: 0,
            });
            self.scopes.push(Scope::Def(func));
            self.scopes.push(Scope::Call(func));
            let body = self.pipeline()?;
            self.scopes.pop();
            self.funcs[func].body = body;
            self.skip();
            self.expect(b';')?;
            self.unnest();
        }
    }

    fn assign_op(&self) -> Option<(Assign, usize)> {
        let (c, n) = (self.peek(), self.peek_at(1));
        if c == b'=' && n != b'=' {
            return Some((Assign::Set, 1));
        }
        if c == b'/' && n == b'/' && self.peek_at(2) == b'=' {
            return Some((Assign::Alt, 3));
        }
        if n != b'=' {
            return None;
        }
        let op = match c {
            b'|' => Assign::Update,
            b'+' => Assign::Op(Bin::Add),
            b'-' => Assign::Op(Bin::Sub),
            b'*' => Assign::Op(Bin::Mul),
            b'%' => Assign::Op(Bin::Mod),
            b'/' => Assign::Op(Bin::Div),
            _ => return None,
        };
        Some((op, 2))
    }

    fn expr(&mut self) -> P<Id> {
        let mut left = self.assignment()?;
        loop {
            self.skip();
            let alt = self.peek() == b'/' && self.peek_at(1) == b'/';
            if !alt || self.peek_at(2) == b'=' {
                return Ok(left);
            }
            self.at += 2;
            let right = self.assignment()?;
            left = self.add(Node::Binary(Bin::Alt, left, right));
        }
    }

    fn assignment(&mut self) -> P<Id> {
        let path = self.binary(0)?;
        self.skip();
        let Some((op, n)) = self.assign_op() else {
            return Ok(path);
        };
        let start = self.at;
        self.at += n;
        self.mark_end(start);
        let rhs = self.binary(0)?;
        self.skip();
        if self.assign_op().is_some() {
            return Err(self.unexpected(""));
        }
        Ok(self.add(Node::Assign(path, op, rhs)))
    }

    /// Levels: `or`, `and`, comparison (non-associative), additive, multiplicative.
    fn binary(&mut self, level: usize) -> P<Id> {
        if level == 5 {
            return self.unary();
        }
        let mut left = self.binary(level + 1)?;
        loop {
            self.skip();
            let Some(op) = self.eat_op(level) else {
                return Ok(left);
            };
            let right = self.binary(level + 1)?;
            left = self.add(Node::Binary(op, left, right));
            if level == 2 {
                self.skip();
                let (c, n) = (self.peek(), self.peek_at(1));
                if matches!(c, b'<' | b'>') || (matches!(c, b'!' | b'=') && n == b'=') {
                    return Err(self.unexpected(""));
                }
                return Ok(left);
            }
        }
    }

    fn eat_op(&mut self, level: usize) -> Option<Bin> {
        let (c, n) = (self.peek(), self.peek_at(1));
        let one = n != b'=';
        let (op, len) = match (level, c) {
            (0, _) => return self.eat_word("or").then_some(Bin::Or),
            (1, _) => return self.eat_word("and").then_some(Bin::And),
            (2, b'=') if n == b'=' => (Bin::Eq, 2),
            (2, b'!') if n == b'=' => (Bin::Ne, 2),
            (2, b'<') if n == b'=' => (Bin::Le, 2),
            (2, b'>') if n == b'=' => (Bin::Ge, 2),
            (2, b'<') => (Bin::Lt, 1),
            (2, b'>') => (Bin::Gt, 1),
            (3, b'+') if one => (Bin::Add, 1),
            (3, b'-') if one => (Bin::Sub, 1),
            (4, b'*') if one => (Bin::Mul, 1),
            (4, b'/') if one && n != b'/' => (Bin::Div, 1),
            (4, b'%') if one => (Bin::Mod, 1),
            _ => return None,
        };
        self.at += len;
        Some(op)
    }

    fn unary(&mut self) -> P<Id> {
        self.skip();
        if self.peek() == b'-' && self.peek_at(1) != b'=' {
            self.at += 1;
            self.nest()?;
            let e = self.unary()?;
            self.unnest();
            return Ok(self.add(Node::Negate(e)));
        }
        self.term()
    }

    fn try_operand(&mut self) -> P<Id> {
        self.skip();
        if self.peek() == b'-' {
            self.at += 1;
            self.nest()?;
            let e = self.try_operand()?;
            self.unnest();
            return Ok(self.add(Node::Negate(e)));
        }
        self.term()
    }

    fn term(&mut self) -> P<Id> {
        self.skip();
        if !self.eat_word("try") {
            return self.postfix();
        }
        let start = self.at - 3;
        self.nest()?;
        let body = self.try_operand()?;
        let saved = self.at;
        self.skip();
        let handler = if self.eat_word("catch") {
            match self.try_operand() {
                Ok(h) => Some(h),
                Err(e) => {
                    return Err(self.note(e, start, "Possibly unterminated 'try' statement"));
                }
            }
        } else {
            self.at = saved;
            None
        };
        self.unnest();
        Ok(self.add(Node::Try(body, handler)))
    }

    fn postfix(&mut self) -> P<Id> {
        let mut base = self.primary()?;
        loop {
            let saved = self.at;
            self.skip();
            let c = self.peek();
            if c == b'.' && !self.peek_at(1).is_ascii_digit() {
                self.at += 1;
                // `.a.[0]` is `.a[0]`.
                if self.peek() != b'[' {
                    base = self.field_on(base)?;
                }
            } else if c == b'[' {
                base = self.brackets(base)?;
            } else if c == b'?' && !self.at_alt() {
                self.at += 1;
                if !matches!(self.node(base), Node::Try(_, None)) {
                    base = self.add(Node::Try(base, None));
                }
                loop {
                    let s = self.at;
                    self.skip();
                    if !self.eat_opt() {
                        self.at = s;
                        return Ok(base);
                    }
                }
            } else {
                self.at = saved;
                return Ok(base);
            }
        }
    }

    fn field_on(&mut self, base: Id) -> P<Id> {
        const HINT: &str = ", expecting FORMAT or QQSTRING_START or '['";
        let c = self.peek();
        if (space(c) || c == b'#') && !self.done() {
            self.skip();
            if self.peek() == b'[' {
                return Ok(base);
            }
            if self.peek() != b'"' {
                return Err(self.unexpected(HINT));
            }
        }
        let name = if self.peek() == b'"' {
            match self.string(None)? {
                Text::Plain(t) => t,
                Text::Interp(key) => {
                    let optional = self.eat_opt();
                    return Ok(self.add(Node::DynIndex {
                        target: base,
                        key,
                        optional,
                    }));
                }
            }
        } else if word_start(c) {
            self.word()
        } else {
            return Err(self.unexpected(HINT));
        };
        let optional = self.eat_opt();
        let step = self.add(Node::Index {
            key: Value::from(name),
            optional,
        });
        Ok(self.pipe(base, step))
    }

    fn dot(&mut self) -> P<Id> {
        let start = self.at - 1;
        if self.eat(b'.') {
            return Ok(self.call(Op::Recurse, vec![]));
        }
        let id = self.add(Node::Identity);
        if word_start(self.peek()) {
            return self.field_on(id);
        }
        self.skip();
        if self.peek() == b'"' {
            return self.field_on(id);
        }
        const NOTE: &str = "try .[\"field\"] instead of .field for unusually named fields";
        if self.peek() == b'@' && word_char(self.peek_at(1)) {
            let key = self.format()?;
            if matches!(self.node(key), Node::Call(Op::Format, _)) {
                self.skip();
                let e = self.unexpected(", expecting QQSTRING_START");
                return Err(self.note(e, start, NOTE));
            }
            let optional = self.eat_opt();
            return Ok(self.add(Node::DynIndex {
                target: id,
                key,
                optional,
            }));
        }
        if word_start(self.peek()) {
            let saved = self.at;
            let w = self.word();
            if !reserved(&w) {
                self.skip();
                let e = self.unexpected("");
                return Err(self.note(e, start, NOTE));
            }
            self.at = saved;
        } else if matches!(self.peek(), b'{' | b'$' | b'~') {
            let e = self.unexpected("");
            return Err(self.note(e, start, NOTE));
        }
        Ok(id)
    }

    fn brackets(&mut self, base: Id) -> P<Id> {
        self.at += 1;
        self.skip();
        if self.eat(b']') {
            let optional = self.eat_opt();
            let each = self.add(Node::Iterate { optional });
            return Ok(self.pipe(base, each));
        }
        self.nest()?;
        if self.eat(b':') {
            self.skip();
            if self.peek() == b']' {
                return Err(self.unexpected(""));
            }
            let to = self.pipeline()?;
            return self.slice(base, None, Some(to));
        }
        let first = self.pipeline()?;
        self.skip();
        if self.eat(b':') {
            self.skip();
            let to = if self.peek() == b']' {
                None
            } else {
                Some(self.pipeline()?)
            };
            return self.slice(base, Some(first), to);
        }
        self.expect(b']')?;
        self.unnest();
        let optional = self.eat_opt();
        let key = match self.node(first) {
            Node::Literal(v @ (Value::Str(_) | Value::Int(_))) => Some(v.clone()),
            Node::Negate(e) => match self.node(*e) {
                Node::Literal(Value::Int(i)) => Some(Value::Int(-i)),
                _ => None,
            },
            _ => None,
        };
        if let Some(key) = key {
            let step = self.add(Node::Index { key, optional });
            return Ok(self.pipe(base, step));
        }
        Ok(self.add(Node::DynIndex {
            target: base,
            key: first,
            optional,
        }))
    }

    fn slice(&mut self, target: Id, from: Option<Id>, to: Option<Id>) -> P<Id> {
        self.skip();
        self.expect(b']')?;
        self.unnest();
        let optional = self.eat_opt();
        Ok(self.add(Node::DynSlice {
            target,
            from,
            to,
            optional,
        }))
    }

    fn primary(&mut self) -> P<Id> {
        self.skip();
        let c = self.peek();
        if self.done() {
            return Err(self.unexpected_term());
        }
        match c {
            b'.' if self.peek_at(1).is_ascii_digit() => self.number(),
            b'.' => {
                self.at += 1;
                self.dot()
            }
            b'(' => {
                self.nest()?;
                self.at += 1;
                let e = self.pipeline()?;
                self.skip();
                self.expect(b')')?;
                self.unnest();
                Ok(e)
            }
            b'[' => {
                self.wrap()?;
                self.nest()?;
                self.at += 1;
                self.skip();
                if self.eat(b']') {
                    self.unnest();
                    return Ok(self.add(Node::Array(None)));
                }
                let e = self.pipeline()?;
                self.skip();
                self.expect(b']')?;
                self.unnest();
                Ok(self.add(Node::Array(Some(e))))
            }
            b'{' => self.object(),
            b'"' => Ok(match self.string(None)? {
                Text::Plain(t) => self.add(Node::Literal(Value::from(t))),
                Text::Interp(id) => id,
            }),
            b'$' => {
                self.at += 1;
                if !word_start(self.peek()) {
                    return Err(self.unexpected(", expecting '$'"));
                }
                let name = self.qualified()?;
                self.mark_end(self.at - name.len() - 1);
                Ok(self.var(&name))
            }
            b'@' => self.format(),
            b'0'..=b'9' => self.number(),
            c if word_start(c) => {
                let w = self.qualified()?;
                match &*w {
                    "null" => Ok(self.add(Node::Literal(Value::Null))),
                    "true" => Ok(self.add(Node::Literal(Value::Bool(true)))),
                    "false" => Ok(self.add(Node::Literal(Value::Bool(false)))),
                    "if" => self.conditional(),
                    "break" => self.breaks(),
                    "reduce" => self.fold(true),
                    "foreach" => self.fold(false),
                    _ if reserved(&w) => {
                        self.at -= w.len();
                        Err(self.unexpected_term())
                    }
                    _ => {
                        self.mark_end(self.at - w.len());
                        self.function(&w)
                    }
                }
            }
            _ => Err(self.unexpected_term()),
        }
    }

    fn conditional(&mut self) -> P<Id> {
        let start = self.at - 2;
        self.nest()?;
        let cond = self.pipeline()?;
        self.skip();
        self.expect_word("then")?;
        let (arms, mut els) = match self.branches(cond) {
            Ok(x) => x,
            Err(e) => return Err(self.note(e, start, "Possibly unterminated 'if' statement")),
        };
        self.unnest();
        for (c, t) in arms.into_iter().rev() {
            els = self.add(Node::If(c, t, els));
        }
        Ok(els)
    }

    fn branches(&mut self, first: Id) -> P<(Vec<(Id, Id)>, Id)> {
        let mut arms = vec![(first, self.pipeline()?)];
        loop {
            self.skip();
            if !self.eat_word("elif") {
                break;
            }
            let c = self.pipeline()?;
            self.skip();
            self.expect_word("then")?;
            arms.push((c, self.pipeline()?));
        }
        let els = if self.eat_word("else") {
            self.pipeline()?
        } else {
            self.add(Node::Identity)
        };
        self.skip();
        self.expect_word("end")?;
        Ok((arms, els))
    }

    fn fold(&mut self, reduce: bool) -> P<Id> {
        self.nest()?;
        self.skip();
        let expr = self.expr()?;
        self.skip();
        self.expect_word("as")?;
        let (pat, names) = self.patterns()?;
        self.skip();
        self.expect(b'(')?;
        let init = self.pipeline()?;
        self.skip();
        self.expect(b';')?;
        self.scopes.push(Scope::Bind(names));
        let update = self.pipeline()?;
        self.skip();
        let mut extract = None;
        if !reduce && self.eat(b';') {
            extract = Some(self.pipeline()?);
            self.skip();
        }
        self.expect(b')')?;
        self.scopes.pop();
        self.unnest();
        Ok(self.add(if reduce {
            Node::Reduce {
                expr,
                pat,
                init,
                update,
            }
        } else {
            Node::Foreach {
                expr,
                pat,
                init,
                update,
                extract,
            }
        }))
    }

    fn patterns(&mut self) -> P<(Patterns, Vec<String>)> {
        let mut names = vec![];
        let mut arms = vec![self.pattern(&mut names)?];
        self.skip();
        while self.at_alt() {
            self.at += 3;
            arms.push(self.pattern(&mut names)?);
            self.skip();
        }
        let width = names.len();
        Ok((Patterns { arms, width }, names))
    }

    fn pattern(&mut self, names: &mut Vec<String>) -> P<Pattern> {
        const NAME: &str = "expected a variable name in a pattern";
        fn slot(names: &mut Vec<String>, name: String) -> Pattern {
            let i = names.iter().position(|n| *n == name).unwrap_or_else(|| {
                names.push(name);
                names.len() - 1
            });
            Pattern::Var(i)
        }
        self.skip();
        if self.eat(b'$') {
            let name = self.word();
            if name.is_empty() {
                return Err(Fault::new(NAME));
            }
            return Ok(slot(names, name));
        }
        self.wrap()?;
        self.nest()?;
        if self.eat(b'[') {
            let mut parts = vec![];
            loop {
                parts.push(self.pattern(names)?);
                self.skip();
                if !self.eat(b',') {
                    break;
                }
            }
            self.expect(b']')?;
            self.unnest();
            return Ok(Pattern::Array(parts));
        }
        if !self.eat(b'{') {
            return Err(self.unexpected(", expecting BINDING or '[' or '{'"));
        }
        let mut fields = vec![];
        loop {
            self.skip();
            let key = if self.eat(b'$') {
                let name = self.word();
                if name.is_empty() {
                    return Err(Fault::new(NAME));
                }
                let key = || Key::Name((&*name).into());
                fields.push((key(), slot(names, name.clone())));
                self.skip();
                if self.eat(b',') {
                    continue;
                }
                if self.peek() == b'}' {
                    break;
                }
                key()
            } else if self.eat(b'(') {
                let e = self.pipeline()?;
                self.skip();
                self.expect(b')')?;
                Key::Expr(e)
            } else if self.peek() == b'"' {
                match self.string(None)? {
                    Text::Plain(t) => Key::Name(t.into()),
                    Text::Interp(e) => Key::Expr(e),
                }
            } else if word_start(self.peek()) {
                Key::Name(self.word().into())
            } else {
                return Err(self.unexpected(""));
            };
            self.skip();
            self.expect(b':')?;
            let p = self.pattern(names)?;
            fields.push((key, p));
            self.skip();
            if !self.eat(b',') {
                break;
            }
        }
        self.expect(b'}')?;
        self.unnest();
        Ok(Pattern::Object(fields))
    }

    fn object(&mut self) -> P<Id> {
        self.wrap()?;
        self.nest()?;
        self.at += 1;
        let mut entries = vec![];
        self.skip();
        if self.eat(b'}') {
            self.unnest();
            return Ok(self.add(Node::Object(entries)));
        }
        loop {
            self.skip();
            let c = self.peek();
            // `key: value`, or a shorthand that reads the member it names.
            let (key, short) = if c == b'(' {
                let start = self.at;
                self.nest()?;
                self.at += 1;
                let k = self.pipeline()?;
                self.skip();
                self.expect(b')')?;
                self.unnest();
                self.skip();
                if self.peek() != b':' {
                    return Err(self.unexpected(", expecting ':'"));
                }
                if let Node::Literal(v) = self.node(k)
                    && !matches!(v, Value::Str(_))
                {
                    let msg = format!("Cannot use {} as object key", v.describe());
                    return Err(self.error_at(start, &msg));
                }
                (Key::Expr(k), None)
            } else if c == b'$' {
                self.at += 1;
                let name = self.word();
                if name.is_empty() {
                    let msg = "expected a variable name after a dollar sign";
                    return Err(Fault::new(msg));
                }
                let var = self.var(&name);
                self.skip();
                if self.peek() == b':' {
                    (Key::Expr(var), None)
                } else {
                    (Key::Name(name.into()), Some(var))
                }
            } else if c == b'"' || word_start(c) {
                let text = if c == b'"' {
                    self.string(None)?
                } else {
                    Text::Plain(self.word())
                };
                self.skip();
                let colon = self.peek() == b':';
                match text {
                    Text::Plain(t) if colon => (Key::Name(t.into()), None),
                    Text::Plain(t) => {
                        let key = Value::from(&*t);
                        let get = Node::Index {
                            key,
                            optional: false,
                        };
                        (Key::Name(t.into()), Some(self.add(get)))
                    }
                    Text::Interp(e) if colon => (Key::Expr(e), None),
                    Text::Interp(key) => {
                        let target = self.add(Node::Identity);
                        let get = Node::DynIndex {
                            target,
                            key,
                            optional: false,
                        };
                        (Key::Expr(key), Some(self.add(get)))
                    }
                }
            } else {
                return Err(self.unexpected(""));
            };
            let value = match short {
                Some(v) => v,
                None => {
                    self.at += 1;
                    self.stages(true)?
                }
            };
            entries.push(Entry { key, value });
            self.skip();
            if self.eat(b',') {
                self.skip();
                if self.eat(b'}') {
                    break;
                }
                continue;
            }
            if self.eat(b'}') {
                break;
            }
            return Err(self.missing_close(", expecting '}'"));
        }
        self.unnest();
        Ok(self.add(Node::Object(entries)))
    }

    // ---- modules

    fn metadata(&self, id: Id, start: usize) -> P<Value> {
        let constant = || self.error_at(start, "Module metadata must be constant");
        match self.node(id) {
            Node::Literal(v) => Ok(v.clone()),
            Node::Negate(e) => {
                let v = self.metadata(*e, start)?;
                crate::value::negate(&v).map_err(|_| constant())
            }
            Node::Object(entries) => {
                let mut o = crate::value::Obj::new();
                for e in entries {
                    let Key::Name(k) = &e.key else {
                        return Err(constant());
                    };
                    o.set(k.clone(), self.metadata(e.value, start)?);
                }
                Ok(Value::obj(o))
            }
            Node::Array(body) => {
                let (mut items, mut todo) = (vec![], Vec::from_iter(*body));
                while let Some(id) = todo.pop() {
                    if let Node::Comma(a, b) = self.node(id) {
                        todo.push(*b);
                        todo.push(*a);
                    } else {
                        items.push(self.metadata(id, start)?);
                    }
                }
                Ok(Value::arr(items))
            }
            _ => Err(constant()),
        }
    }

    fn options(&mut self, start: usize) -> P<Value> {
        self.skip();
        if self.eat(b';') {
            return Ok(Value::obj(crate::value::Obj::new()));
        }
        let saved = self.nodes.len();
        let id = self.primary()?;
        let v = self.metadata(id, start)?;
        self.nodes.truncate(saved);
        if !matches!(v, Value::Obj(_)) {
            return Err(self.error_at(start, "Module metadata must be an object"));
        }
        self.skip();
        self.expect(b';')?;
        Ok(v)
    }

    fn header(&mut self) -> P<(Value, Vec<Import>)> {
        self.skip();
        let first = self.at;
        let meta = if self.eat_word("module") {
            self.options(first)?
        } else {
            Value::obj(crate::value::Obj::new())
        };
        let mut deps = vec![];
        loop {
            self.skip();
            let start = self.at;
            let named = self.eat_word("import");
            if !named && !self.eat_word("include") {
                return Ok((meta, deps));
            }
            self.skip();
            let quote = self.at;
            if self.peek() != b'"' {
                return Err(self.unexpected(", expecting FORMAT or QQSTRING_START"));
            }
            let saved = std::mem::replace(&mut self.inspect, true);
            let Text::Plain(path) = self.string(None)? else {
                return Err(self.error_at(quote, "Import path must be constant"));
            };
            self.inspect = saved;
            self.skip();
            let (mut data, mut alias) = (false, String::new());
            if named {
                if !self.eat_word("as") {
                    return Err(self.unexpected(", expecting as"));
                }
                self.skip();
                data = self.eat(b'$');
                alias = self.word();
                if alias.is_empty() {
                    return Err(self.unexpected(", expecting IDENT"));
                }
            }
            let options = self.options(start)?;
            deps.push(Import {
                path,
                alias,
                data,
                options,
            });
        }
    }

    fn link(&mut self, deps: Vec<Import>, libs: &Libs, stack: &mut Vec<PathBuf>) -> P<()> {
        // Every dependency is looked up before any is parsed, last one first.
        let mut files = vec![];
        for d in deps.iter().rev() {
            let f = libs.lookup(&d.path, d.data, &d.options);
            files.push(f.map_err(|m| Fault::new(m + "\n"))?);
        }
        for d in deps {
            let Some((path, text)) = files.pop().flatten() else {
                continue;
            };
            let shown = path.to_string_lossy().into_owned();
            if d.data {
                let v = json::all(json::strip_bom(text.as_bytes()), &mut json::Keys::new());
                let v = v.map_err(|m| Fault::new(format!("Bad JSON in {shown}: {m}\n")))?;
                self.vars.push((d.alias, v));
                continue;
            }
            if stack.len() >= MAX_DEPTH {
                return Err(Fault::new("module import depth exceeded"));
            }
            if stack.contains(&path) {
                return Err(Fault::new(format!("cyclic module import: {shown}")));
            }
            stack.push(path);
            let src = std::mem::replace(&mut self.src, text.into());
            let file = std::mem::replace(&mut self.file, shown.into());
            let at = std::mem::take(&mut self.at);
            let last = self.last.take();
            let base = self.scopes.len();
            let first_scope = std::mem::replace(&mut self.first_scope, base);
            let vars = self.vars.len();
            let (_, inner) = self.header()?;
            self.link(inner, libs, stack)?;
            let exports = self.scopes.len();
            self.declarations()?;
            if !self.done() {
                let msg = "Library should only have function definitions, not a main expression";
                return Err(self.error_at(self.at, msg));
            }
            for j in base..self.scopes.len() {
                if let Scope::Def(f) = self.scopes[j] {
                    let name = &mut self.funcs[f].name;
                    if j < exports {
                        // Imports stay private to the module that made them.
                        name.clear();
                    } else if !d.alias.is_empty() {
                        *name = format!("{}::{name}", d.alias);
                    }
                }
            }
            for v in &mut self.vars[vars..] {
                v.0.clear();
            }
            self.src = src;
            self.file = file;
            self.at = at;
            self.last = last;
            self.first_scope = first_scope;
            stack.pop();
        }
        Ok(())
    }
}

type Found = Option<(PathBuf, String)>;

impl Libs {
    pub fn search(&self, options: &Value) -> Vec<PathBuf> {
        if let Value::Obj(o) = options
            && let Some(v) = o.get("search")
        {
            let one = |v: &Value| match v {
                Value::Str(s) => Some(PathBuf::from(s.as_str())),
                _ => None,
            };
            return match v {
                Value::Arr(a) => a.iter().filter_map(one).collect(),
                v => one(v).into_iter().collect(),
            };
        }
        if !self.dirs.is_empty() {
            return self.dirs.clone();
        }
        ["~/.jq", "$ORIGIN/../lib/jq", "$ORIGIN/../lib"]
            .map(PathBuf::from)
            .to_vec()
    }

    fn lookup(&self, name: &str, data: bool, options: &Value) -> Result<Found, String> {
        let mut prev = "";
        for part in name.split('/') {
            if part == ".." {
                return Err(format!(
                    "Relative paths to modules may not traverse to parent directories ({name})"
                ));
            }
            if !part.is_empty() && part == prev {
                return Err(format!(
                    "module names must not have equal consecutive components: {name}"
                ));
            }
            prev = part;
        }
        let ext = if data { ".json" } else { ".jq" };
        let child = Path::new(name)
            .file_name()
            .map_or(name.into(), |f| f.to_string_lossy());
        for dir in self.search(options) {
            let root = if let Ok(r) = dir.strip_prefix("$ORIGIN") {
                self.origin.join(r)
            } else if let Ok(r) = dir.strip_prefix("~") {
                self.home.join(r)
            } else {
                dir
            };
            for p in [
                root.join(format!("{name}{ext}")),
                root.join(name).join(format!("{child}{ext}")),
            ] {
                if let Ok(text) = std::fs::read_to_string(&p) {
                    return Ok(Some((std::fs::canonicalize(&p).unwrap_or(p), text)));
                }
            }
        }
        let optional = matches!(options, Value::Obj(o) if matches!(o.get("optional"), Some(Value::Bool(true))));
        if optional {
            return Ok(None);
        }
        Err(format!("module not found: {name}"))
    }

    /// `modulemeta`: the declared interface, without loading dependencies.
    pub fn meta(&self, name: &str) -> Result<Value, String> {
        let Some((path, text)) = self.lookup(name, false, &Value::Null)? else {
            return Err(format!("module not found: {name}"));
        };
        let mut p = Parser::new(&text, &path.to_string_lossy(), vec![]);
        p.inspect = true;
        let whole = |f: Fault| f.msg.clone() + &f.rest;
        let (meta, deps) = p.header().map_err(whole)?;
        p.declarations().map_err(whole)?;
        let fields = |v: Value| match v {
            Value::Obj(o) => crate::value::take_rc(o),
            _ => crate::value::Obj::new(),
        };
        let deps = deps.into_iter().map(|d| {
            let mut o = fields(d.options);
            if !d.alias.is_empty() {
                o.set("as".into(), Value::from(d.alias));
            }
            o.set("is_data".into(), Value::Bool(d.data));
            o.set("relpath".into(), Value::from(d.path));
            Value::obj(o)
        });
        let defs = p.scopes.iter().filter_map(|s| match s {
            Scope::Def(f) => {
                let f = &p.funcs[*f];
                Some(Value::from(format!("{}/{}", f.name, f.params.len())))
            }
            _ => None,
        });
        let mut o = fields(meta);
        o.set("deps".into(), Value::arr(deps.collect()));
        o.set("defs".into(), Value::arr(defs.collect()));
        Ok(Value::obj(o))
    }
}

pub fn compile(text: &str, vars: Vec<(String, Value)>, libs: &Libs) -> P<Program> {
    let mut p = Parser::new(text, "<top-level>", vars);
    p.skip();
    if ["module", "import", "include"].iter().any(|w| p.at_word(w)) {
        let (_, deps) = p.header()?;
        p.link(deps, libs, &mut vec![])?;
    }
    p.skip();
    if p.done() {
        return Err(Fault::new(NO_PROGRAM));
    }
    let root = p.pipeline()?;
    p.skip();
    if !p.done() {
        return Err(p.unexpected(", expecting end of file"));
    }
    p.check_names()?;
    let is_step = |n: &&Node| matches!(n, Node::Index { .. });
    let steps = p.nodes.iter().filter(is_step).count();
    let multi = crate::ast::plan_flow(&p.nodes, &p.funcs);
    let mut prog = Program {
        origins: vec![Origin::Unknown; p.nodes.len()],
        nodes: p.nodes,
        funcs: p.funcs,
        vars: p.vars,
        root,
        multi,
        steps,
        wraps: p.wraps,
        origin_dir: String::new(),
        libraries: vec![],
    };
    crate::origin::plan(&mut prog);
    Ok(prog)
}
