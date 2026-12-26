//! JavaScript and TypeScript: enough grammar to tell a regular expression from a division, and in
//! JSX a tag from a comparison.
use super::{Cursor, Kind, Phase, Step, Str, Word, find, has_text, is_ident, is_ws};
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

/// Deeper scopes are only counted, up to [`MAX_COUNT`], as in the pinned version.
const MAX_DEPTH: usize = 32;
const MAX_COUNT: usize = MAX_DEPTH + 255;

/// The open brackets, tags and `case` labels, which are rarely needed except for the innermost one.
#[derive(Clone, Copy, Debug)]
struct Scopes {
    /// The scope at every depth. The first one is that of the file, and the last one that of all
    /// that are too deep.
    at: [Scope; MAX_DEPTH + 2],
    depth: u16,
    in_case: bool,
    /// Open `?` in a `case` label.
    ternaries: u8,
}

/// What a word is for the grammar, from what was before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    /// It starts a statement.
    Statement,
    /// It follows an operand.
    AfterValue,
    Operand,
    /// It follows `.` or `#`, so it is no keyword.
    Property,
}

#[derive(Clone, Copy, Debug)]
pub struct State {
    ctx: Ctx,
    pending: Pending,
    scopes: Scopes,
    /// A word that ended the chunk and may go on.
    word: Option<(Role, Word)>,
}

impl State {
    pub fn new() -> State {
        let mut at = [Scope::None; MAX_DEPTH + 2];
        at[MAX_DEPTH + 1] = Scope::Overflow;
        State {
            ctx: Ctx::Stmt,
            pending: Pending::None,
            scopes: Scopes {
                at,
                depth: 0,
                in_case: false,
                ternaries: 0,
            },
            word: None,
        }
    }
}

/// The state during a scan. What every token needs is apart from the rest, so that it can stay in
/// registers.
struct Grammar<'s> {
    ctx: Ctx,
    pending: Pending,
    top: Scope,
    scopes: &'s mut Scopes,
}

impl Grammar<'_> {
    #[inline(always)]
    fn top(&self) -> Scope {
        self.top
    }

    #[inline(always)]
    fn set_top(&mut self, s: Scope) {
        self.top = s;
        if let Some(at) = self.scopes.at.get_mut(usize::from(self.scopes.depth)) {
            *at = s;
        }
    }

    /// `counted` scopes are closed by a bracket of their own, so they must balance.
    #[inline(always)]
    fn push(&mut self, s: Scope, counted: bool) {
        let depth = usize::from(self.scopes.depth);
        if depth < MAX_DEPTH {
            self.scopes.depth += 1;
            self.set_top(s);
        } else if counted {
            self.scopes.depth = (depth + 1).min(MAX_COUNT) as u16;
            self.top = Scope::Overflow;
        }
    }

    #[inline(always)]
    fn pop(&mut self) {
        self.scopes.depth = self.scopes.depth.saturating_sub(1);
        self.top = self.scopes.at[usize::from(self.scopes.depth).min(MAX_DEPTH + 1)];
    }

    #[inline(always)]
    fn pop_while(&mut self, f: impl Fn(Scope) -> bool) {
        while f(self.top()) {
            self.pop();
        }
    }

    /// An operator in `for (` means that it is no `for (x of y)`.
    #[inline(always)]
    fn leave_for_head(&mut self) {
        if self.top() == Scope::ParenFor {
            self.set_top(Scope::ParenControl);
        }
    }

    /// Ends an operator that can no longer grow.
    #[inline(always)]
    fn settled(&self) -> Ctx {
        match self.ctx {
            Ctx::Plus | Ctx::Minus | Ctx::Eq | Ctx::Ques | Ctx::Lt => Ctx::Expr,
            Ctx::AfterLt if self.top() == Scope::Children => Ctx::Expr,
            c => c,
        }
    }

    #[inline(always)]
    fn at_statement_level(&self) -> bool {
        matches!(self.top(), Scope::None | Scope::Block)
    }

    #[inline(always)]
    fn end_line(&mut self) {
        self.ctx = self.settled();
        if self.ctx == Ctx::Value && self.at_statement_level() {
            self.ctx = Ctx::ValueNl;
        }
    }

    #[inline(always)]
    fn expect_operand(&mut self) {
        self.ctx = Ctx::Expr;
        self.pending = Pending::None;
    }

    #[inline(always)]
    fn end_operand(&mut self) {
        self.ctx = Ctx::Value;
        self.pending = Pending::None;
    }

    /// Takes a word whose first byte is `b` into account before its end is known.
    #[inline(always)]
    fn begin_word(&mut self, b: u8, jsx: bool) -> Role {
        match self.ctx {
            Ctx::Dot => return Role::Property,
            Ctx::AfterLt => {
                if !b.is_ascii_digit() {
                    self.push(Scope::Tag, false);
                    self.pending = Pending::None;
                }
                return Role::Operand;
            }
            _ => {}
        }
        if jsx && self.pending == Pending::JsxExtends && self.top() == Scope::Tag {
            self.set_top(Scope::TypeArgs);
            self.pending = Pending::None;
        }
        match self.ctx {
            Ctx::Stmt | Ctx::ValueNl => Role::Statement,
            Ctx::Value => Role::AfterValue,
            _ => Role::Operand,
        }
    }

    /// Ends a word. One with more than ten bytes can be empty here.
    #[inline(always)]
    fn end_word(&mut self, w: &[u8], role: Role, jsx: bool) {
        use Pending as P;
        let class_or_fn = matches!(self.pending, P::FnExpr | P::ClassExpr);
        if role == Role::Property || !(2..=10).contains(&w.len()) {
            self.ctx = Ctx::Value;
            if !class_or_fn {
                let label = role == Role::Statement && w.len() == 1;
                self.pending = if label { P::Label } else { P::None };
            }
            return;
        }
        let stmt = role == Role::Statement;
        let value = role == Role::AfterValue;
        let before = self.pending;
        let name = if class_or_fn {
            before
        } else if stmt {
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
                    self.scopes.in_case = true;
                    self.scopes.ternaries = 0;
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
    #[inline(always)]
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
                if self.scopes.in_case && self.scopes.ternaries < 63 {
                    self.scopes.ternaries += 1;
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
                self.scopes.in_case = false;
                self.scopes.ternaries = 0;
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
                if self.scopes.in_case {
                    if self.scopes.ternaries > 0 {
                        self.scopes.ternaries -= 1;
                    } else if level {
                        self.scopes.in_case = false;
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

    #[inline(always)]
    fn close_ternary(&mut self) {
        if self.scopes.in_case {
            self.scopes.ternaries = self.scopes.ternaries.saturating_sub(1);
        }
    }

    #[inline(always)]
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
            self.pop();
            self.ctx = Ctx::Value;
        } else if jsx && top == Scope::ClosingTag {
            self.pop();
            if self.top() == Scope::Children {
                self.pop();
            }
            self.ctx = Ctx::Value;
        } else {
            self.leave_for_head();
            self.ctx = Ctx::Expr;
        }
    }

    #[inline(always)]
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

    /// A `/` that opens no comment. Returns whether it opens a regular expression; otherwise it is
    /// part of a tag or a division.
    #[inline(always)]
    fn slash(&mut self, jsx: bool) -> bool {
        if jsx && self.ctx == Ctx::AfterLt {
            self.push(Scope::ClosingTag, false);
            self.expect_operand();
            return false;
        }
        self.ctx = self.settled();
        let top = self.top();
        if jsx && matches!(top, Scope::Tag | Scope::SelfClosing | Scope::ClosingTag) {
            if top == Scope::Tag {
                self.set_top(Scope::SelfClosing);
            }
            self.expect_operand();
            return false;
        }
        if allows_regex(self.ctx) {
            self.end_operand();
            return true;
        }
        self.leave_for_head();
        self.expect_operand();
        false
    }

    #[inline(always)]
    fn close(&mut self, b: u8, jsx: bool) {
        self.ctx = Ctx::Value;
        if self.top == Scope::Overflow {
            return self.pop();
        }
        if jsx {
            self.pop_while(|s| is_open_tag(s) || b == b'}' && s == Scope::Children);
        }
        let top = self.top();
        match (b, top) {
            (b'}', Scope::Block) => {
                self.scopes.in_case = false;
                self.scopes.ternaries = 0;
                self.ctx = Ctx::Stmt;
            }
            (b')', Scope::ParenControl | Scope::ParenFor) => self.ctx = Ctx::Stmt,
            (b')', Scope::ParenFnExpr) => self.pending = Pending::Body,
            (b')', Scope::ParenClassExtends) => self.pending = Pending::ClassExpr,
            (b'}', Scope::Object) | (b')', Scope::Paren) | (b']', Scope::Bracket) => {}
            _ => return,
        }
        self.pop();
    }
}

#[inline(always)]
fn is_open_tag(s: Scope) -> bool {
    matches!(
        s,
        Scope::Tag | Scope::SelfClosing | Scope::ClosingTag | Scope::TypeArgs
    )
}

#[inline(always)]
fn allows_regex(c: Ctx) -> bool {
    matches!(
        c,
        Ctx::Stmt | Ctx::Expr | Ctx::Eq | Ctx::Plus | Ctx::Minus | Ctx::Ques | Ctx::Lt
    )
}

pub fn is_js_ident(b: u8) -> bool {
    is_ident(b) || b == b'$'
}

/// Whether a regular expression could change the counts: a `/` that opens no comment, with a
/// quote or `/*` after it on the same line.
pub fn needs_grammar(d: &[u8]) -> bool {
    let slash = |from: usize| memchr::memchr(b'/', &d[from..]).map(|n| from + n);
    let mut next = slash(0);
    while let Some(i) = next {
        let after_comment = i > 1 && d[i - 2] == b'*';
        let comment = matches!(d.get(i + 1), Some(b'/' | b'*'));
        if comment || i > 0 && d[i - 1] == b'/' && !after_comment {
            next = slash(i + 1);
            continue;
        }
        let mut from = i + 1;
        loop {
            let hit = find(d, from, [0, b'\n', b'"', b'\'', b'`', b'/']);
            match d[hit..] {
                [] => return false,
                [b'\n', ..] => {
                    next = slash(hit + 1);
                    break;
                }
                [b'/', b'*', ..] => return true,
                [b'/' | 0, ..] => from = hit + 1,
                _ => return true,
            }
        }
    }
    false
}

/// The keywords after which a `'` opens a string in JSX.
fn is_before_quote(w: &[u8]) -> bool {
    matches!(
        w,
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

/// The bytes of a word, including all that are not ASCII.
static WORD: [bool; 256] = {
    let mut table = [false; 256];
    let mut b = 0;
    while b < 256 {
        let c = b as u8;
        table[b] = c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80;
        b += 1;
    }
    table
};

#[inline(always)]
fn word_len(d: &[u8]) -> usize {
    d.iter().take_while(|b| WORD[usize::from(**b)]).count()
}

impl Cursor<'_> {
    /// A `'` after an identifier byte is an apostrophe in JSX text, except after some keywords.
    pub(super) fn jsx_quote_opens(&self, hit: usize) -> bool {
        if !is_js_ident(self.before(hit)) {
            return true;
        }
        let word = self.word_before(hit);
        if word.len() < hit {
            return is_before_quote(word);
        }
        // Its start can be in the chunk before.
        let mut whole = self.st.tail;
        whole.push(word);
        whole.get().is_some_and(is_before_quote)
    }

    /// Marks the line as code; its first token bounds look-behind.
    #[inline(always)]
    fn js_token(&mut self, i: usize) {
        if self.st.kind < Kind::Comment {
            self.line_lo = i;
            self.seg_lo = i;
        }
        self.st.kind = Kind::Code;
    }

    /// Code with regular expressions. Comments, strings and expressions that end on their line are
    /// handled here.
    #[inline(never)]
    pub(super) fn js_code(&mut self) -> Step {
        let State {
            ctx,
            pending,
            mut scopes,
            ..
        } = self.st.js;
        let top = scopes.at[usize::from(scopes.depth).min(MAX_DEPTH + 1)];
        let mut js = Grammar {
            ctx,
            pending,
            top,
            scopes: &mut scopes,
        };
        let step = self.js_tokens(&mut js);
        self.st.js.ctx = js.ctx;
        self.st.js.pending = js.pending;
        self.st.js.scopes = scopes;
        step
    }

    #[inline(always)]
    fn js_tokens(&mut self, js: &mut Grammar) -> Step {
        let c = self.c;
        let d = c.d;
        let jsx = c.has(JSX);
        if let Some((role, mut word)) = self.st.js.word {
            let len = word_len(&d[self.i..]);
            word.push(&d[self.i..self.i + len]);
            self.i += len;
            if self.i >= d.len() {
                self.st.js.word = Some((role, word));
                return Step::Stop;
            }
            self.st.js.word = None;
            js.end_word(word.get().unwrap_or_default(), role, jsx);
        }
        // The cursor has the place only where something else needs it.
        let mut i = self.i;
        while let Some(&b) = d.get(i) {
            // Most tokens are one of these two.
            if is_ws(b) {
                if self.st.kind == Kind::Start {
                    self.st.kind = Kind::Blank;
                }
                i += d[i..].iter().take_while(|b| is_ws(**b)).count();
                js.ctx = js.settled();
                continue;
            }
            if WORD[usize::from(b)] {
                self.js_token(i);
                let len = word_len(&d[i..]);
                let word = &d[i..i + len];
                i += len;
                let role = js.begin_word(b, jsx);
                if i >= d.len() && c.partial {
                    self.i = i;
                    let mut start = Word::EMPTY;
                    start.push(word);
                    self.st.js.word = Some((role, start));
                    return Step::Stop;
                }
                js.end_word(word, role, jsx);
                continue;
            }
            match b {
                b'\n' => {
                    js.end_line();
                    self.newline(i);
                    i += 1;
                }
                0 => return Step::Binary,
                b'/' => {
                    self.i = i;
                    if c.waits(i, 2) {
                        return Step::Stop;
                    }
                    let step = match d.get(i + 1) {
                        Some(b'*') => {
                            js.ctx = js.settled();
                            self.js_block_comment()
                        }
                        Some(b'/') => {
                            js.end_line();
                            self.mark_comment();
                            self.rest_of_line(i + 2, Phase::LineComment)
                        }
                        _ if js.slash(jsx) => self.js_regex(),
                        _ => self.enter(Phase::Code, i + 1),
                    };
                    if step != Step::Go || self.st.phase != Phase::Code {
                        return step;
                    }
                    i = self.i;
                }
                b'"' | b'\'' | b'`' => {
                    self.js_token(i);
                    if jsx && js.pending == Pending::JsxExtends && js.top() == Scope::Tag {
                        js.set_top(Scope::TypeArgs);
                    }
                    js.end_operand();
                    if b == b'\'' && jsx && !self.jsx_quote_opens(i) {
                        i += 1;
                        continue;
                    }
                    let hit = find(d, i + 1, [0, b'\n', b, b'\\']);
                    if d.get(hit) == Some(&b) {
                        i = hit + 1;
                        self.seg_lo = i;
                        continue;
                    }
                    let mode = match b {
                        b'"' => Str::Double,
                        b'\'' => Str::Single,
                        _ => Str::Backtick,
                    };
                    return self.enter(Phase::Str(mode), i + 1);
                }
                _ => {
                    self.js_token(i);
                    i += 1;
                    js.punct(b, jsx);
                }
            }
        }
        self.i = i;
        Step::Stop
    }

    /// A comment that starts here, up to its end or that of the chunk.
    fn js_block_comment(&mut self) -> Step {
        let c = self.c;
        let d = c.d;
        self.mark_comment();
        self.i += 2;
        while self.i < d.len() {
            if self.st.kind == Kind::Start {
                self.st.kind = Kind::Blank;
            }
            let hit = find(d, self.i, [0, b'\n', b'*']);
            if self.st.kind == Kind::Blank && has_text(&d[self.i..hit]) {
                self.st.kind = Kind::Comment;
            }
            match d[hit..] {
                [0, ..] => return Step::Binary,
                [b'\n', ..] => self.newline(hit),
                [b'*', b'/', ..] => {
                    self.mark_comment();
                    self.i = hit + 2;
                    self.seg_lo = self.i;
                    return Step::Go;
                }
                [b'*', _, ..] => {
                    self.mark_comment();
                    self.i = hit + 1;
                }
                _ => {
                    self.i = hit;
                    break;
                }
            }
        }
        self.st.phase = Phase::Block { depth: 1 };
        Step::Go
    }

    /// A regular expression that starts here, up to its end, that of the line or of the chunk.
    fn js_regex(&mut self) -> Step {
        let d = self.c.d;
        self.st.kind = Kind::Code;
        let mut in_class = false;
        let mut i = self.i + 1;
        loop {
            match d[i..] {
                [] => {
                    self.st.phase = Phase::Regex { in_class };
                    return self.stop_at(i);
                }
                [b'/', ..] if !in_class => return self.close(i + 1),
                [b'\\'] => {
                    self.st.phase = Phase::RegexEscaped { in_class };
                    self.i = i + 1;
                    return Step::Go;
                }
                [0, ..] | [b'\\', 0, ..] => return Step::Binary,
                [b'\\', b'\n', ..] => {
                    self.newline(i + 1);
                    return Step::Go;
                }
                [b'\\', _, ..] => i += 1,
                [b'\n', ..] => {
                    self.newline(i);
                    return Step::Go;
                }
                [b'[', ..] => in_class = true,
                [b']', ..] => in_class = false,
                _ => {}
            }
            i += 1;
        }
    }

    /// The rest of a regular expression that started in the chunk before. It ends at `/` outside a
    /// class, or at the end of the line.
    pub(super) fn regex(&mut self, in_class: bool) -> Step {
        let c = self.c;
        if self.st.kind == Kind::Start {
            self.st.kind = Kind::Blank;
        }
        let hit = if in_class {
            find(c.d, self.i, [0, b'\n', b']', b'\\'])
        } else {
            find(c.d, self.i, [0, b'\n', b'/', b'[', b'\\'])
        };
        if self.st.kind != Kind::Code && has_text(&c.d[self.i..hit]) {
            self.st.kind = Kind::Code;
        }
        let end = match c.d[hit..] {
            [] => return self.stop_at(hit),
            [0, ..] | [b'\\', 0, ..] => return Step::Binary,
            [b'\n', ..] => hit,
            [b'\\', b'\n', ..] => {
                self.st.kind = Kind::Code;
                hit + 1
            }
            [b'\\'] => {
                self.enter(Phase::RegexEscaped { in_class }, hit + 1);
                return Step::Stop;
            }
            [b'\\', ..] => return self.enter(Phase::Regex { in_class }, hit + 2),
            [b'/', ..] => return self.close(hit + 1),
            [b, ..] => {
                let in_class = b == b'[';
                return self.enter(Phase::Regex { in_class }, hit + 1);
            }
        };
        self.st.phase = Phase::Code;
        self.newline(end);
        Step::Go
    }
}
