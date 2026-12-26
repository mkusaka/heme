//! JavaScript and TypeScript: enough grammar to tell a regular expression from a division, and in
//! JSX a tag from a comparison.
use super::{Cursor, Kind, Phase, Str, is_ident};
use crate::lang::flag::JSX;

/// What the last token means for a following `/`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ctx {
    /// A statement can start here.
    Stmt,
    /// An operand is expected.
    Expr,
    // Operators that may still grow: `=`, `+`, `-`, `?`, `<`.
    Eq,
    Plus,
    Minus,
    Ques,
    Lt,
    /// After an operand.
    Value,
    /// After an operand that ended a line, where a statement may start.
    ValueNl,
    /// After `.` or `#`: a property name follows.
    Dot,
    /// After a `<` that may open a JSX tag.
    AfterLt,
}

/// A keyword or name seen just before, which decides what a bracket or `:` means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pending {
    None,
    /// `if`, `while`, `with`, `switch`, `catch`: the parentheses hold a condition.
    Control,
    For,
    ForDecl,
    FnExpr,
    ClassExpr,
    /// The parameters of a function expression ended: `{` opens its body.
    Body,
    Arrow,
    Async,
    Export,
    ExportDefault,
    /// A name at the start of a statement, which `:` turns into a label.
    Label,
    Default,
    JsxExtends,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Scope {
    None,
    Block,
    Object,
    Paren,
    ParenFnExpr,
    ParenControl,
    /// `for (`, before its first operator.
    ParenFor,
    Bracket,
    Tag,
    SelfClosing,
    ClosingTag,
    Children,
    TypeArgs,
    ParenClassExtends,
    /// Deeper than [`MAX_DEPTH`].
    Overflow,
}

/// Deeper scopes are only counted, as in the pinned version.
const MAX_DEPTH: usize = 32;

pub struct State {
    ctx: Ctx,
    pending: Pending,
    in_case: bool,
    /// Open `?` in a `case` label.
    ternaries: u8,
    scopes: Vec<Scope>,
    overflow: u8,
}

impl State {
    pub fn new() -> State {
        State {
            ctx: Ctx::Stmt,
            pending: Pending::None,
            in_case: false,
            ternaries: 0,
            scopes: Vec::new(),
            overflow: 0,
        }
    }

    fn top(&self) -> Scope {
        if self.overflow > 0 {
            Scope::Overflow
        } else {
            self.scopes.last().copied().unwrap_or(Scope::None)
        }
    }

    fn set_top(&mut self, s: Scope) {
        if self.overflow == 0
            && let Some(t) = self.scopes.last_mut()
        {
            *t = s;
        }
    }

    /// `counted` scopes are closed by a bracket of their own, so they must balance.
    fn push(&mut self, s: Scope, counted: bool) {
        if self.overflow == 0 && self.scopes.len() < MAX_DEPTH {
            self.scopes.push(s);
        } else if counted {
            self.overflow = self.overflow.saturating_add(1);
        }
    }

    fn pop_while(&mut self, f: impl Fn(Scope) -> bool) {
        while f(self.top()) {
            self.scopes.pop();
        }
    }

    /// An operator in `for (` means that it is no `for (x of y)`.
    fn leave_for_head(&mut self) {
        if self.top() == Scope::ParenFor {
            self.set_top(Scope::ParenControl);
        }
    }

    /// Ends an operator that can no longer grow.
    fn settled(&self) -> Ctx {
        match self.ctx {
            Ctx::Plus | Ctx::Minus | Ctx::Eq | Ctx::Ques | Ctx::Lt => Ctx::Expr,
            Ctx::AfterLt if self.top() == Scope::Children => Ctx::Expr,
            c => c,
        }
    }

    fn at_statement_level(&self) -> bool {
        matches!(self.top(), Scope::None | Scope::Block)
    }

    fn end_line(&mut self) {
        self.ctx = self.settled();
        if self.ctx == Ctx::Value && self.at_statement_level() {
            self.ctx = Ctx::ValueNl;
        }
    }

    fn expect_operand(&mut self) {
        self.ctx = Ctx::Expr;
        self.pending = Pending::None;
    }

    fn end_operand(&mut self) {
        self.ctx = Ctx::Value;
        self.pending = Pending::None;
    }

    fn word(&mut self, w: &[u8], jsx: bool) {
        use Pending as P;
        let class_or_fn = matches!(self.pending, P::FnExpr | P::ClassExpr);
        if self.ctx == Ctx::Dot {
            self.ctx = Ctx::Value;
            if !class_or_fn {
                self.pending = P::None;
            }
            return;
        }
        let (mut stmt, mut value) = (false, false);
        if self.ctx == Ctx::AfterLt {
            if !w[0].is_ascii_digit() {
                self.push(Scope::Tag, false);
                self.pending = P::None;
            }
        } else {
            if jsx && self.pending == P::JsxExtends && self.top() == Scope::Tag {
                self.set_top(Scope::TypeArgs);
                self.pending = P::None;
            }
            stmt = matches!(self.ctx, Ctx::Stmt | Ctx::ValueNl);
            value = self.ctx == Ctx::Value;
        }
        let before = self.pending;
        let name = if class_or_fn && self.pending != P::None {
            before
        } else if stmt && w.len() <= 10 {
            P::Label
        } else {
            P::None
        };
        let declares = stmt || matches!(before, P::Export | P::ExportDefault);
        let in_for = self.top() == Scope::ParenFor;
        let (ctx, pending) = match w {
            b"new" | b"void" | b"throw" | b"yield" | b"delete" | b"return" | b"typeof"
            | b"instanceof" => (Ctx::Expr, P::None),
            b"in" => {
                self.leave_for_head();
                (Ctx::Expr, P::None)
            }
            b"of" if in_for && value && before != P::ForDecl => {
                self.leave_for_head();
                (Ctx::Expr, P::None)
            }
            b"do" | b"try" | b"else" | b"finally" => (Ctx::Stmt, P::None),
            b"if" | b"with" | b"while" | b"switch" => (Ctx::Value, P::Control),
            b"for" => (Ctx::Value, P::For),
            b"var" | b"const" | b"let" if in_for && !value => (Ctx::Value, P::ForDecl),
            b"var" | b"const" => (Ctx::Value, P::None),
            b"case" => {
                if self.at_statement_level() {
                    self.in_case = true;
                    self.ternaries = 0;
                }
                (Ctx::Expr, P::None)
            }
            b"catch" => (Ctx::Stmt, P::Control),
            b"await" if before == P::For => (Ctx::Expr, P::For),
            b"await" => (Ctx::Expr, P::None),
            b"async" if declares => (Ctx::Value, P::Async),
            b"class" if declares => (Ctx::Value, P::None),
            b"class" => (Ctx::Value, P::ClassExpr),
            b"export" if stmt => (Ctx::Stmt, P::Export),
            b"export" => (Ctx::Value, P::None),
            b"default" if before == P::Export => (Ctx::Expr, P::ExportDefault),
            b"default" => (Ctx::Expr, P::Default),
            b"extends" if jsx && self.top() == Scope::Tag => (Ctx::Value, P::JsxExtends),
            b"function" if declares || before == P::Async => (Ctx::Value, P::None),
            b"function" => (Ctx::Value, P::FnExpr),
            _ => (Ctx::Value, name),
        };
        self.ctx = ctx;
        self.pending = pending;
    }

    /// Punctuation other than quotes and `/`.
    fn punct(&mut self, b: u8, jsx: bool) {
        use Pending as P;
        if self.ctx == Ctx::AfterLt && b != b'>' {
            self.ctx = Ctx::Expr;
        }
        let ctx = self.ctx;
        let settled = self.settled();
        let grows = match b {
            b'=' | b'>' => true,
            b'+' => ctx == Ctx::Plus,
            b'-' => ctx == Ctx::Minus,
            b'?' | b'.' => ctx == Ctx::Ques,
            _ => false,
        };
        if jsx && self.pending == P::JsxExtends && self.top() == Scope::Tag && !grows {
            self.set_top(Scope::TypeArgs);
            self.pending = P::None;
        }
        let pending = std::mem::replace(&mut self.pending, P::None);
        match b {
            b'+' | b'-' => {
                let one = if b == b'+' { Ctx::Plus } else { Ctx::Minus };
                if ctx == one {
                    // `++` and `--`.
                    self.ctx = Ctx::Value;
                } else {
                    self.leave_for_head();
                    self.ctx = one;
                }
            }
            b'?' if ctx == Ctx::Ques => {
                self.close_ternary();
                self.ctx = Ctx::Expr;
            }
            b'?' => {
                self.leave_for_head();
                if self.in_case && self.ternaries < 63 {
                    self.ternaries += 1;
                }
                self.ctx = Ctx::Ques;
            }
            b'.' => {
                if ctx == Ctx::Ques {
                    self.close_ternary();
                }
                self.ctx = Ctx::Dot;
                if pending == P::ClassExpr {
                    self.pending = pending;
                }
            }
            b'=' => {
                self.leave_for_head();
                self.ctx = if ctx == Ctx::Eq { Ctx::Expr } else { Ctx::Eq };
            }
            b'>' => self.greater(ctx, jsx),
            b'<' => self.less(ctx, settled, jsx),
            b'{' => {
                let object = jsx && matches!(self.top(), Scope::Tag | Scope::Children)
                    || matches!(pending, P::Body | P::ClassExpr | P::ForDecl)
                    || pending != P::Arrow && settled == Ctx::Expr;
                let scope = if object { Scope::Object } else { Scope::Block };
                self.push(scope, true);
                self.ctx = if object { Ctx::Expr } else { Ctx::Stmt };
            }
            b'(' => {
                let scope = match pending {
                    P::Control => Scope::ParenControl,
                    P::For => Scope::ParenFor,
                    P::FnExpr => Scope::ParenFnExpr,
                    P::ClassExpr => Scope::ParenClassExtends,
                    _ => Scope::Paren,
                };
                self.push(scope, true);
                self.ctx = Ctx::Expr;
            }
            b'[' => {
                self.push(Scope::Bracket, true);
                self.ctx = Ctx::Expr;
            }
            b'}' | b')' | b']' => self.close(b, jsx),
            b';' => {
                if jsx {
                    self.pop_while(is_open_tag);
                }
                self.leave_for_head();
                self.in_case = false;
                self.ternaries = 0;
                self.ctx = if self.at_statement_level() {
                    Ctx::Stmt
                } else {
                    Ctx::Expr
                };
            }
            b',' => {
                if jsx && self.top() == Scope::Tag {
                    self.set_top(Scope::TypeArgs);
                }
                self.leave_for_head();
                self.ctx = Ctx::Expr;
            }
            b':' => {
                self.leave_for_head();
                let level = self.at_statement_level();
                let label = level && matches!(pending, P::Label | P::Default | P::Async);
                let mut case = false;
                if self.in_case {
                    if self.ternaries > 0 {
                        self.ternaries -= 1;
                    } else if level {
                        self.in_case = false;
                        case = true;
                    }
                }
                self.ctx = if label || case { Ctx::Stmt } else { Ctx::Expr };
            }
            b'!' => {
                // After an operand this is TypeScript's non-null assertion.
                if matches!(settled, Ctx::Value | Ctx::Dot) {
                    self.ctx = Ctx::Value;
                } else {
                    self.leave_for_head();
                    self.ctx = Ctx::Expr;
                }
            }
            b'*' => {
                self.leave_for_head();
                self.ctx = Ctx::Expr;
                if pending == P::FnExpr {
                    self.pending = pending;
                }
            }
            b'%' | b'&' | b'|' | b'^' | b'~' => {
                self.leave_for_head();
                self.ctx = Ctx::Expr;
            }
            b'#' => self.ctx = Ctx::Dot,
            _ => self.ctx = Ctx::Value,
        }
    }

    fn close_ternary(&mut self) {
        if self.in_case {
            self.ternaries = self.ternaries.saturating_sub(1);
        }
    }

    fn greater(&mut self, ctx: Ctx, jsx: bool) {
        let top = self.top();
        if ctx == Ctx::Eq {
            self.leave_for_head();
            self.ctx = Ctx::Expr;
            self.pending = Pending::Arrow;
        } else if jsx && ctx == Ctx::AfterLt {
            self.push(Scope::Children, false);
            self.ctx = Ctx::Value;
        } else if jsx && top == Scope::Tag {
            self.set_top(Scope::Children);
            self.ctx = Ctx::Value;
        } else if jsx && matches!(top, Scope::SelfClosing | Scope::TypeArgs) {
            self.scopes.pop();
            self.ctx = Ctx::Value;
        } else if jsx && top == Scope::ClosingTag {
            self.scopes.pop();
            if self.top() == Scope::Children {
                self.scopes.pop();
            }
            self.ctx = Ctx::Value;
        } else {
            self.leave_for_head();
            self.ctx = Ctx::Expr;
        }
    }

    fn less(&mut self, ctx: Ctx, settled: Ctx, jsx: bool) {
        let top = self.top();
        if !jsx {
            self.leave_for_head();
            self.ctx = Ctx::Expr;
        } else if top == Scope::TypeArgs || top == Scope::Tag && !allows_regex(settled) {
            self.push(Scope::TypeArgs, false);
            self.ctx = Ctx::Expr;
        } else if top == Scope::Tag
            || ctx != Ctx::Lt && (top == Scope::Children || allows_regex(settled))
        {
            self.ctx = Ctx::AfterLt;
        } else {
            self.leave_for_head();
            self.ctx = Ctx::Lt;
        }
    }

    fn close(&mut self, b: u8, jsx: bool) {
        self.ctx = Ctx::Value;
        if self.overflow > 0 {
            self.overflow -= 1;
            return;
        }
        if jsx {
            self.pop_while(|s| is_open_tag(s) || b == b'}' && s == Scope::Children);
        }
        let top = self.top();
        match (b, top) {
            (b'}', Scope::Block) => {
                self.in_case = false;
                self.ternaries = 0;
                self.ctx = Ctx::Stmt;
            }
            (b')', Scope::ParenControl | Scope::ParenFor) => self.ctx = Ctx::Stmt,
            (b')', Scope::ParenFnExpr) => self.pending = Pending::Body,
            (b')', Scope::ParenClassExtends) => self.pending = Pending::ClassExpr,
            (b'}', Scope::Object) | (b')', Scope::Paren) | (b']', Scope::Bracket) => {}
            _ => return,
        }
        self.scopes.pop();
    }
}

fn is_open_tag(s: Scope) -> bool {
    matches!(
        s,
        Scope::Tag | Scope::SelfClosing | Scope::ClosingTag | Scope::TypeArgs
    )
}

fn allows_regex(c: Ctx) -> bool {
    matches!(
        c,
        Ctx::Stmt | Ctx::Expr | Ctx::Eq | Ctx::Plus | Ctx::Minus | Ctx::Ques | Ctx::Lt
    )
}

fn is_js_ident(b: u8) -> bool {
    is_ident(b) || b == b'$'
}

/// Whether a regular expression could change the counts: a `/` that opens no comment, with a
/// quote or `/*` after it on the same line.
pub fn needs_grammar(d: &[u8]) -> bool {
    d.split(|b| *b == b'\n').any(|line| {
        let slash = memchr::memchr_iter(b'/', line).find(|&i| {
            let after_comment = i > 1 && line[i - 2] == b'*';
            !matches!(line.get(i + 1), Some(b'/' | b'*'))
                && (i == 0 || line[i - 1] != b'/' || after_comment)
        });
        slash.is_some_and(|i| {
            let rest = &line[i + 1..];
            rest.iter().any(|b| matches!(b, b'"' | b'\'' | b'`'))
                || rest.windows(2).any(|w| w == b"/*")
        })
    })
}

impl Cursor<'_> {
    /// A `'` after an identifier byte is an apostrophe in JSX text, except after these keywords.
    pub(super) fn jsx_quote_opens(&self, hit: usize) -> bool {
        if !is_js_ident(self.before(hit)) {
            return true;
        }
        let word = self.d[self.line_lo..hit].iter().rev();
        let len = word.take(11).take_while(|b| is_js_ident(**b)).count();
        matches!(
            &self.d[hit - len..hit],
            b"in"
                | b"of"
                | b"as"
                | b"new"
                | b"case"
                | b"void"
                | b"else"
                | b"from"
                | b"throw"
                | b"yield"
                | b"await"
                | b"return"
                | b"typeof"
                | b"delete"
                | b"export"
                | b"import"
                | b"default"
                | b"extends"
                | b"satisfies"
                | b"instanceof"
        )
    }

    /// Marks the line as code; its first token bounds look-behind.
    fn js_token(&mut self) {
        if self.kind != Kind::Code {
            if self.kind != Kind::Comment {
                self.line_lo = self.i;
                self.seg_lo = self.i;
            }
            self.kind = Kind::Code;
        }
    }

    pub(super) fn js_code(&mut self) {
        let jsx = self.has(JSX);
        while let Some(b) = self.at(self.i) {
            let i = self.i;
            match b {
                b' ' | b'\t' | b'\r' | 11 | 12 => {
                    if self.kind == Kind::Start {
                        self.kind = Kind::Blank;
                    }
                    self.i += 1;
                    self.js.ctx = self.js.settled();
                }
                b'\n' => {
                    self.js.end_line();
                    self.newline(i);
                }
                b'/' => {
                    if self.js_slash(jsx) {
                        return;
                    }
                }
                b'"' | b'\'' | b'`' => {
                    self.js_token();
                    if jsx && self.js.pending == Pending::JsxExtends && self.js.top() == Scope::Tag
                    {
                        self.js.set_top(Scope::TypeArgs);
                    }
                    self.js.end_operand();
                    self.i += 1;
                    if b == b'\'' && jsx && !self.jsx_quote_opens(i) {
                        continue;
                    }
                    self.phase = Phase::Str(match b {
                        b'"' => Str::Double,
                        b'\'' => Str::Single,
                        _ => Str::Backtick,
                    });
                    return;
                }
                _ if is_js_ident(b) || b >= 0x80 => {
                    self.js_token();
                    let word = |b: &&u8| is_js_ident(**b) || **b >= 0x80;
                    self.i += self.d[i..].iter().take_while(word).count();
                    let w = &self.d[i..self.i];
                    self.js.word(w, jsx);
                }
                _ => {
                    self.js_token();
                    self.i += 1;
                    self.js.punct(b, jsx);
                }
            }
        }
    }

    /// A comment, regular expression, tag end or division. Returns whether the phase changed.
    fn js_slash(&mut self, jsx: bool) -> bool {
        let i = self.i;
        match self.at(i + 1) {
            Some(b'*') => {
                self.js.ctx = self.js.settled();
                self.mark_comment();
                self.phase = Phase::Block { depth: 1 };
                self.i += 2;
                return true;
            }
            Some(b'/') => {
                self.mark_comment();
                self.js.end_line();
                self.rest_of_line(i + 2);
                return false;
            }
            _ => {}
        }
        self.kind = Kind::Code;
        self.i += 1;
        if jsx && self.js.ctx == Ctx::AfterLt {
            self.js.push(Scope::ClosingTag, false);
            self.js.expect_operand();
            return false;
        }
        self.js.ctx = self.js.settled();
        let top = self.js.top();
        if jsx && matches!(top, Scope::Tag | Scope::SelfClosing | Scope::ClosingTag) {
            if top == Scope::Tag {
                self.js.set_top(Scope::SelfClosing);
            }
            self.js.expect_operand();
            return false;
        }
        if allows_regex(self.js.ctx) {
            self.js.end_operand();
            self.phase = Phase::Regex { in_class: false };
            return true;
        }
        self.js.leave_for_head();
        self.js.expect_operand();
        false
    }

    /// A regular expression ends at `/` outside a class, or at the end of the line.
    pub(super) fn regex(&mut self, mut in_class: bool) {
        self.kind = Kind::Code;
        while let Some(b) = self.at(self.i) {
            self.i += 1;
            match b {
                b'\\' if self.at(self.i).is_some_and(|b| b != b'\n') => self.i += 1,
                b'\n' => {
                    self.phase = Phase::Code;
                    self.newline(self.i - 1);
                    return;
                }
                b'[' => in_class = true,
                b']' => in_class = false,
                b'/' if !in_class => {
                    self.phase = Phase::Code;
                    self.seg_lo = self.i;
                    return;
                }
                _ => {}
            }
        }
    }
}
