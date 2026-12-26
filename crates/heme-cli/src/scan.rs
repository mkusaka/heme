//! What each word of a command line means. The matcher and the pre-scan both go through
//! [`Scan::step`], and help and errors ask [`Spec::resolve`], so they all agree.
use crate::help::HelpLevel;
use crate::spec::{Arg, Name, Spec};
use crate::text::{char_width, is_exact_alias};

/// A word of the command line. `text` is set when it is known to be UTF-8.
#[derive(Clone, Copy)]
pub(crate) struct Word<'a> {
    pub bytes: &'a [u8],
    pub text: Option<&'a str>,
}

impl<'a> Word<'a> {
    pub fn text(s: &'a str) -> Word<'a> {
        Word {
            bytes: s.as_bytes(),
            text: Some(s),
        }
    }
    fn as_str(&self) -> Option<&'a str> {
        self.text.or_else(|| std::str::from_utf8(self.bytes).ok())
    }
    pub fn part(&self, from: usize, to: usize) -> Word<'a> {
        Word {
            bytes: &self.bytes[from..to],
            text: self.text.map(|t| &t[from..to]),
        }
    }
}

/// How words are read from here on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Options,
    /// A positional takes everything that is left.
    Trailing,
    AfterDoubleDash,
}

/// What a word says about an argument.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Found {
    Arg(usize),
    /// A spelling that turns the argument off.
    Negated(usize),
    Nothing,
}

/// The parts of `--name=value`.
#[derive(Clone, Copy)]
pub(crate) struct Long {
    /// Where the name ends. It starts after the two hyphens.
    pub end: usize,
    /// Where the value starts, if there is one.
    pub value: Option<usize>,
}

/// An option that every program has unless it declares it itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Builtin {
    Help(HelpLevel),
    Version,
    /// Takes the name of a shell.
    Completions,
}

/// What an option asks of the words after it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Take {
    Flag,
    /// The value is in the same word; so many more are to follow.
    Inline(usize),
    /// The value that a bare option has.
    Fallback,
    Words(usize),
}

impl Take {
    fn of(a: &Arg, inline: bool) -> Take {
        if !a.kind.takes_value() {
            Take::Flag
        } else if inline {
            Take::Inline(a.arity() - 1)
        } else if !a.a.opts.default_missing.is_empty() {
            Take::Fallback
        } else {
            Take::Words(a.arity())
        }
    }
    fn words(self) -> usize {
        match self {
            Take::Flag | Take::Fallback => 0,
            Take::Inline(n) | Take::Words(n) => n,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// `--`
    Separator,
    /// `--name`
    Long,
    /// `-abc`
    Short,
    Word,
}

fn shape(w: &[u8]) -> Shape {
    match w {
        b"--" => Shape::Separator,
        [b'-', b'-', ..] => Shape::Long,
        [b'-', _, ..] => Shape::Short,
        _ => Shape::Word,
    }
}

pub(crate) fn is_word(w: &str) -> bool {
    shape(w.as_bytes()) == Shape::Word
}

fn long_parts(w: &[u8]) -> Long {
    match w[2..].iter().position(|b| *b == b'=') {
        Some(n) => Long {
            end: n + 2,
            value: Some(n + 3),
        },
        None => Long {
            end: w.len(),
            value: None,
        },
    }
}

/// The end of the character at `at`, or `at` when there is no whole one.
pub(crate) fn short_end(w: &[u8], at: usize) -> usize {
    let n = w.get(at).map_or(0, |b| char_width(*b));
    match w.get(at..at + n) {
        Some(c) if std::str::from_utf8(c).is_ok() => at + n,
        _ => at,
    }
}

enum Token {
    EndOfOptions,
    Builtin(Builtin),
    /// An alias that is a whole argument.
    Exact(usize),
    Long(Long),
    Short,
    Word,
}

/// One letter of `-abc`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Letter {
    /// No whole character.
    Broken,
    Option(usize, Take),
    Help,
    Version,
    Negate(usize),
    Unknown,
}

/// `dashes` and `name` are the parts of the word, as a word is looked at without a copy.
fn negates(a: &Arg, dashes: &str, name: &str) -> bool {
    let is = |n: &String| n.strip_prefix(dashes) == Some(name);
    a.a.opts.negate.iter().any(is)
}

fn has_exact(a: &Arg, word: &[u8]) -> bool {
    let is = |n: &String| is_exact_alias(n) && n.as_bytes() == word;
    !a.is_positional() && a.a.aliases.iter().any(is)
}

impl Spec {
    /// Asks the commands on `path` from the innermost one out, and then its default commands.
    fn in_scopes<T>(&self, path: &[usize], f: impl Fn(usize) -> Option<T>) -> Option<T> {
        let below = path
            .last()
            .into_iter()
            .flat_map(|c| self.defaults(*c).skip(1));
        path.iter().rev().copied().chain(below).find_map(f)
    }
    fn arg_at(&self, cmd: usize, is: impl Fn(&Arg) -> bool) -> Option<usize> {
        self.args.iter().position(|a| a.cmd == cmd && is(a))
    }
    /// The option of `cmd` itself with this name.
    pub(crate) fn named(&self, cmd: usize, name: &str, kind: Name) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        self.arg_at(cmd, |a| match kind {
            Name::Long => a.has_long(name),
            Name::Short => !a.is_positional() && a.short() == Some(name),
        })
    }
    fn lookup(&self, path: &[usize], name: &str, kind: Name) -> Option<usize> {
        self.in_scopes(path, |c| self.named(c, name, kind))
    }
    fn negate_at(&self, cmd: usize, dashes: &str, name: &str) -> Option<usize> {
        self.arg_at(cmd, |a| negates(a, dashes, name))
    }
    fn lookup_negate(&self, path: &[usize], dashes: &str, name: &str) -> Option<usize> {
        self.in_scopes(path, |c| self.negate_at(c, dashes, name))
    }
    fn long_at(&self, cmd: usize, name: &str) -> Found {
        if let Some(a) = self.named(cmd, name, Name::Long) {
            return Found::Arg(a);
        }
        let base = name.strip_prefix("no-").filter(|b| !b.starts_with("no-"));
        let flag = base.and_then(|b| self.named(cmd, b, Name::Long));
        match flag.filter(|a| self.args[*a].a.negatable) {
            Some(a) => Found::Negated(a),
            None => Found::Nothing,
        }
    }
    fn lookup_declared(&self, path: &[usize], name: &str) -> Found {
        let at = |c| Some(self.long_at(c, name)).filter(|f| *f != Found::Nothing);
        if name.is_empty() {
            return Found::Nothing;
        }
        self.in_scopes(path, at).unwrap_or(Found::Nothing)
    }
    fn lookup_long(&self, path: &[usize], name: &str) -> Found {
        match self.lookup_declared(path, name) {
            Found::Nothing if !name.is_empty() => self
                .lookup_negate(path, "--", name)
                .map_or(Found::Nothing, Found::Negated),
            found => found,
        }
    }

    /// The option of `cmd` itself that is written `spelling`: `--long`, `-s`, or a whole alias.
    pub fn find_option(&self, cmd: crate::CmdId, spelling: &str) -> Option<crate::ArgId> {
        let exact = || self.exact_at(cmd.0, spelling.as_bytes());
        let named = || match spelling.strip_prefix("--") {
            Some(name) => self.named(cmd.0, name, Name::Long),
            None => self.named(cmd.0, spelling.strip_prefix('-')?, Name::Short),
        };
        exact().or_else(named).map(crate::ArgId)
    }

    fn exact_at(&self, cmd: usize, w: &[u8]) -> Option<usize> {
        let shaped = w.len() > 1 && matches!(w[0], b'+' | b'-') && w != b"--";
        shaped.then(|| self.arg_at(cmd, |a| has_exact(a, w)))?
    }

    /// Whether `cmd` itself uses a name, also as a whole alias.
    fn claims_name(&self, cmd: usize, name: &str, kind: Name) -> bool {
        let dashes = if kind == Name::Long { "--" } else { "-" };
        self.named(cmd, name, kind).is_some()
            || self
                .exact_at(cmd, format!("{dashes}{name}").as_bytes())
                .is_some()
    }
    /// Whether any command whose options `cmd` accepts uses a name.
    pub(crate) fn is_claimed(&self, cmd: usize, name: &str, kind: Name) -> bool {
        self.scopes(cmd)
            .iter()
            .any(|c| self.claims_name(*c, name, kind))
    }

    fn is_builtin(&self, name: &str, kind: Name) -> bool {
        let version = !self.version.is_empty();
        match kind {
            Name::Long => {
                matches!(name, "help" | "help-all" | "completions") || version && name == "version"
            }
            Name::Short => name == "h" || version && name == "V",
        }
    }
    fn builtin(&self, path: &[usize], w: &[u8]) -> Option<Builtin> {
        let (which, name, kind) = match w {
            b"--help-all" => (Builtin::Help(HelpLevel::All), "help-all", Name::Long),
            b"--completions" => (Builtin::Completions, "completions", Name::Long),
            b"--help" => (Builtin::Help(HelpLevel::Long), "help", Name::Long),
            b"--version" => (Builtin::Version, "version", Name::Long),
            b"-h" => (Builtin::Help(HelpLevel::Short), "h", Name::Short),
            b"-V" => (Builtin::Version, "V", Name::Short),
            _ => return None,
        };
        let on = self.is_builtin(name, kind) && self.lookup(path, name, kind).is_none();
        on.then_some(which)
    }

    /// Whether `cmd` itself reads a whole short word.
    fn claims_short(&self, path: &[usize], cmd: usize, w: &str) -> bool {
        let b = w.as_bytes();
        let end = short_end(b, 1);
        if end == 1 {
            return false;
        }
        let only_negates = |name: &str| {
            !self.is_builtin(name, Name::Short)
                && self.negate_at(cmd, "-", name).is_some()
                && self.lookup(path, name, Name::Short).is_none()
        };
        if end == b.len() {
            let name = &w[1..];
            return self.named(cmd, name, Name::Short).is_some() || only_negates(name);
        }
        if !w.contains('=') && self.negate_at(cmd, "", w).is_some() {
            return true;
        }
        let mut at = 1;
        while at < b.len() {
            let next = short_end(b, at);
            if next == at {
                return false;
            }
            let name = &w[at..next];
            match self.named(cmd, name, Name::Short) {
                Some(a) if self.args[a].kind.takes_value() => return true,
                Some(_) => {}
                None if !only_negates(name) => return false,
                None => {}
            }
            at = next;
        }
        true
    }
    fn claims(&self, path: &[usize], cmd: usize, w: &str, shape: Shape) -> bool {
        match shape {
            Shape::Long => {
                let parts = long_parts(w.as_bytes());
                let name = &w[2..parts.end];
                !name.is_empty()
                    && (self.long_at(cmd, name) != Found::Nothing
                        || parts.value.is_none()
                            && !self.is_builtin(name, Name::Long)
                            && self.negate_at(cmd, "", w).is_some()
                            && self.lookup_declared(path, name) == Found::Nothing)
            }
            Shape::Short => self.claims_short(path, cmd, w),
            Shape::Separator | Shape::Word => false,
        }
    }
    /// Whether a command that is searched before `stop` reads the word in the usual way.
    fn is_claimed_before(&self, path: &[usize], stop: usize, w: &str, shape: Shape) -> bool {
        let inner = path[path.len() - 1];
        if shape == Shape::Word {
            return inner != stop && self.child(inner, w).is_some();
        }
        let below = self.defaults(inner).skip(1);
        let mut order = path.iter().rev().copied().chain(below);
        order
            .by_ref()
            .take_while(|c| *c != stop)
            .any(|c| self.claims(path, c, w, shape))
    }

    fn token(&self, path: &[usize], w: Word, options: bool) -> Token {
        if !options {
            return Token::Word;
        }
        let shape = shape(w.bytes);
        if shape == Shape::Separator {
            return Token::EndOfOptions;
        }
        if let Some(arg) = self.in_scopes(path, |c| self.exact_at(c, w.bytes)) {
            // A whole alias wins on its own command, but not over a closer one.
            let (inner, cmd) = (path[path.len() - 1], self.args[arg].cmd);
            let hidden = cmd != inner
                && (shape != Shape::Word || self.has_children(inner))
                && w.as_str()
                    .is_some_and(|w| self.is_claimed_before(path, cmd, w, shape));
            if !hidden {
                return Token::Exact(arg);
            }
        }
        match shape {
            Shape::Separator => Token::EndOfOptions,
            Shape::Long | Shape::Short => match self.builtin(path, w.bytes) {
                Some(b) => Token::Builtin(b),
                None if shape == Shape::Long => Token::Long(long_parts(w.bytes)),
                None => Token::Short,
            },
            Shape::Word => Token::Word,
        }
    }

    fn letter(&self, path: &[usize], name: &str, inline: bool) -> Letter {
        if let Some(a) = self.lookup(path, name, Name::Short) {
            Letter::Option(a, Take::of(&self.args[a], inline))
        } else if name == "h" {
            Letter::Help
        } else if name == "V" && !self.version.is_empty() {
            Letter::Version
        } else if let Some(a) = self.lookup_negate(path, "-", name) {
            Letter::Negate(a)
        } else {
            Letter::Unknown
        }
    }
    /// A negation of several letters after one hyphen (`-off`).
    fn long_negate(&self, path: &[usize], w: &str) -> Option<usize> {
        if w.contains('=') {
            return None;
        }
        let arg = self.lookup_negate(path, "", w)?;
        let cmd = self.args[arg].cmd;
        let hidden =
            cmd != path[path.len() - 1] && self.is_claimed_before(path, cmd, w, Shape::Short);
        (!hidden).then_some(arg)
    }
    /// The letter at `at`, and where the next one starts.
    fn letter_at(&self, path: &[usize], w: Word, at: usize) -> (Letter, usize) {
        let next = short_end(w.bytes, at);
        if next == at {
            return (Letter::Broken, next);
        }
        if at == 1
            && next < w.bytes.len()
            && let Some(a) = w.as_str().and_then(|w| self.long_negate(path, w))
        {
            return (Letter::Negate(a), w.bytes.len());
        }
        let name = std::str::from_utf8(&w.bytes[at..next]).unwrap_or_default();
        (self.letter(path, name, next < w.bytes.len()), next)
    }

    /// What a whole word without a value means on `path`.
    pub(crate) fn resolve(&self, path: &[usize], w: &str) -> Found {
        if w.is_empty() || path.is_empty() {
            return Found::Nothing;
        }
        match self.token(path, Word::text(w), true) {
            Token::EndOfOptions | Token::Builtin(_) | Token::Word => Found::Nothing,
            Token::Exact(a) => Found::Arg(a),
            Token::Long(l) if l.value.is_some() => Found::Nothing,
            Token::Long(l) => self.lookup_long(path, &w[2..l.end]),
            Token::Short => {
                let end = short_end(w.as_bytes(), 1);
                if end == 1 {
                    return Found::Nothing;
                }
                if end < w.len() {
                    let arg = self.long_negate(path, w);
                    return arg.map_or(Found::Nothing, Found::Negated);
                }
                match self.letter(path, &w[1..end], false) {
                    Letter::Option(a, _) => Found::Arg(a),
                    Letter::Negate(a) => Found::Negated(a),
                    _ => Found::Nothing,
                }
            }
        }
    }
    /// Whether a word is `ai`, or an argument that the same command declares with the same name.
    pub(crate) fn owns(&self, path: &[usize], ai: usize, w: &str) -> bool {
        match self.resolve(path, w) {
            Found::Arg(a) => a == ai || self.args[a].cmd == self.args[ai].cmd,
            _ => false,
        }
    }

    /// How many words after `word` are its values. For a look at the command line before it is
    /// matched.
    pub fn next_value_words(&self, word: &[u8]) -> usize {
        let path = [0];
        let w = Word {
            bytes: word,
            text: None,
        };
        match self.token(&path, w, true) {
            Token::Builtin(b) => usize::from(b == Builtin::Completions),
            Token::Exact(a) => Take::of(&self.args[a], false).words(),
            Token::Long(l) => {
                let name = std::str::from_utf8(&word[2..l.end]).unwrap_or_default();
                match self.lookup_long(&path, name) {
                    Found::Arg(a) => Take::of(&self.args[a], l.value.is_some()).words(),
                    _ => 0,
                }
            }
            Token::Short => {
                let mut at = 1;
                while at < word.len() {
                    let (letter, next) = self.letter_at(&path, w, at);
                    match letter {
                        Letter::Option(_, Take::Flag) => {}
                        Letter::Option(_, take) => return take.words(),
                        Letter::Broken | Letter::Unknown => return 0,
                        Letter::Help | Letter::Version | Letter::Negate(_) => {}
                    }
                    at = next;
                }
                0
            }
            Token::EndOfOptions | Token::Word => 0,
        }
    }
}

/// So many words can come from expansions. Arguments that expand to each other stop here.
pub(crate) const EXPAND_BUDGET: usize = 4096;

/// The next word to read.
pub(crate) enum Next {
    /// More of the same word.
    Same,
    Done,
    /// The expansions used up their budget.
    Budget,
    Expanded(String),
    Arg(usize),
}

/// Where a word took the reader.
#[derive(Clone, Copy)]
pub(crate) struct Placed {
    /// It named a subcommand.
    pub named: bool,
    /// The positional it fills.
    pub operand: Option<usize>,
    /// That positional takes everything after it as well.
    pub absorbs: bool,
}

/// One thing that was read. Offsets are in the current word.
pub(crate) enum Event {
    Value,
    EndOfOptions,
    Builtin(Builtin),
    /// A flag or an option, which was written `word[..end]`, or as `-` and `word[from..end]`.
    /// `value` is where its value starts.
    Arg {
        arg: usize,
        name: Spelled,
        take: Take,
        value: Option<usize>,
        /// The expansion of the flag still fits in the budget.
        fits: bool,
    },
    Negated {
        arg: usize,
        name: Spelled,
        value: Option<usize>,
    },
    LongEmpty,
    LongBroken(Long),
    LongUnknown(Long),
    ShortBroken(usize),
    ShortUnknown(usize, usize),
    Word(Placed, Mode),
}

/// Which part of the word names the argument.
#[derive(Clone, Copy)]
pub(crate) enum Spelled {
    Whole,
    /// `--name`, up to here.
    Long(usize),
    /// A letter from and to here.
    Short(usize, usize),
}

/// The state of reading a command line.
pub(crate) struct Scan {
    /// Words to read before the next argument, last one first.
    injected: Vec<String>,
    /// Expansions of letters. A later letter of the same word may need its value first.
    deferred: Vec<String>,
    budget: usize,
    next: usize,
    pub path: Vec<usize>,
    pub cmd: usize,
    pos: Vec<usize>,
    next_pos: usize,
    mode: Mode,
    /// Values that are still to come.
    owed: usize,
    /// The next letter of the current word, or 0.
    letter: usize,
    /// The letters after a built-in one are known to be fine.
    tail_checked: bool,
}

impl Scan {
    pub fn new(s: &Spec) -> Scan {
        Scan {
            injected: Vec::new(),
            deferred: Vec::new(),
            budget: EXPAND_BUDGET,
            next: 0,
            path: vec![0],
            cmd: 0,
            pos: s.positionals(0),
            next_pos: 0,
            mode: Mode::Options,
            owed: 0,
            letter: 0,
            tail_checked: false,
        }
    }

    fn inject(&mut self, words: &[String]) -> bool {
        if words.len() > self.budget {
            return false;
        }
        self.injected.extend(words.iter().rev().cloned());
        self.budget -= words.len();
        true
    }
    fn defer(&mut self, words: &[String]) -> bool {
        if self.deferred.len() + words.len() > self.budget {
            return false;
        }
        self.deferred.extend_from_slice(words);
        true
    }

    pub fn advance(&mut self, args: usize) -> Next {
        if self.letter > 0 {
            return Next::Same;
        }
        if self.owed == 0 && !self.deferred.is_empty() {
            let words = std::mem::take(&mut self.deferred);
            if !self.inject(&words) {
                return Next::Budget;
            }
        }
        if let Some(w) = self.injected.pop() {
            return Next::Expanded(w);
        }
        if self.next == args {
            return Next::Done;
        }
        self.next += 1;
        Next::Arg(self.next - 1)
    }

    /// Moves to the command that a word names, or into the default command that takes it.
    fn place(&mut self, s: &Spec, name: Option<&str>) -> Placed {
        if let Some(c) = name.and_then(|n| s.child(self.cmd, n)) {
            self.enter(s, c);
            return Placed {
                named: true,
                operand: None,
                absorbs: false,
            };
        }
        while self.next_pos >= self.pos.len()
            && let Some(c) = s.default_child(self.cmd)
        {
            self.enter(s, c);
        }
        let operand = self.pos.get(self.next_pos).copied();
        if let Some(a) = operand
            && s.args[a].kind != crate::Kind::Many
        {
            self.next_pos += 1;
        }
        Placed {
            named: false,
            operand,
            absorbs: operand.is_some_and(|a| s.args[a].a.opts.trailing_var_arg),
        }
    }
    fn enter(&mut self, s: &Spec, cmd: usize) {
        self.cmd = cmd;
        self.path.push(cmd);
        self.pos = s.positionals(cmd);
        self.next_pos = 0;
    }

    /// Whether the next positional takes a word that starts with a hyphen and this byte.
    fn takes_hyphen(&self, s: &Spec, first: u8) -> bool {
        let allows = |a: usize| {
            let o = &s.args[a].a.opts;
            o.allow_hyphen_values
                || o.allow_non_letter_hyphens && first.is_ascii() && !first.is_ascii_alphabetic()
        };
        if let Some(a) = self.pos.get(self.next_pos) {
            return allows(*a);
        }
        let below = s.defaults(self.cmd).skip(1);
        let first = below.map(|c| s.positionals(c)).find(|p| !p.is_empty());
        first.is_some_and(|p| allows(p[0]))
    }

    /// Reads one word, or one letter of it.
    pub fn step(&mut self, s: &Spec, w: Word) -> Event {
        if self.letter > 0 {
            return self.step_letter(s, w, self.letter);
        }
        if self.owed > 0 {
            self.owed -= 1;
            return Event::Value;
        }
        match s.token(&self.path, w, self.mode == Mode::Options) {
            Token::EndOfOptions => {
                self.mode = Mode::AfterDoubleDash;
                Event::EndOfOptions
            }
            Token::Builtin(b) => {
                self.owed = usize::from(b == Builtin::Completions);
                Event::Builtin(b)
            }
            Token::Exact(arg) => self.found(s, arg, Spelled::Whole, None),
            Token::Long(l) if l.end == 2 => Event::LongEmpty,
            Token::Long(l) => {
                let Some(name) = w.part(2, l.end).as_str() else {
                    return Event::LongBroken(l);
                };
                let value = l.value;
                let spelled = Spelled::Long(l.end);
                match s.lookup_long(&self.path, name) {
                    Found::Arg(arg) => self.found(s, arg, spelled, value),
                    Found::Negated(arg) => Event::Negated {
                        arg,
                        name: spelled,
                        value,
                    },
                    Found::Nothing => Event::LongUnknown(l),
                }
            }
            Token::Short => self.step_letter(s, w, 1),
            Token::Word => {
                let mode = self.mode;
                let name = w.as_str().filter(|_| mode == Mode::Options);
                let placed = self.place(s, name);
                if placed.absorbs && mode == Mode::Options {
                    self.mode = Mode::Trailing;
                }
                Event::Word(placed, mode)
            }
        }
    }

    fn found(&mut self, s: &Spec, arg: usize, name: Spelled, value: Option<usize>) -> Event {
        let take = Take::of(&s.args[arg], value.is_some());
        let mut fits = true;
        if take == Take::Flag {
            fits = self.inject(&s.args[arg].a.opts.expand);
        } else {
            self.owed = take.words();
        }
        Event::Arg {
            arg,
            name,
            take,
            value,
            fits,
        }
    }

    /// The first letter after a built-in one that nothing answers to. Help is only shown when the
    /// rest of the word is fine.
    fn bad_tail(&self, s: &Spec, w: Word, mut at: usize) -> Option<Event> {
        while at < w.bytes.len() {
            let (letter, next) = s.letter_at(&self.path, w, at);
            match letter {
                Letter::Option(_, take) if take != Take::Flag => return None,
                Letter::Broken => return Some(Event::ShortBroken(at)),
                Letter::Unknown => return Some(Event::ShortUnknown(at, next)),
                _ => at = next,
            }
        }
        None
    }

    fn step_letter(&mut self, s: &Spec, w: Word, at: usize) -> Event {
        if at == 1 {
            self.tail_checked = false;
        }
        let (letter, next) = s.letter_at(&self.path, w, at);
        let unknown = matches!(letter, Letter::Broken | Letter::Unknown);
        self.letter = 0;
        if unknown && at == 1 && self.takes_hyphen(s, w.bytes[1]) {
            let placed = self.place(s, None);
            if placed.absorbs {
                self.mode = Mode::Trailing;
            }
            return Event::Word(placed, Mode::Options);
        }
        let more = if next < w.bytes.len() { next } else { 0 };
        let name = Spelled::Short(at, next);
        match letter {
            Letter::Broken => Event::ShortBroken(at),
            Letter::Unknown => Event::ShortUnknown(at, next),
            Letter::Help | Letter::Version => {
                if !self.tail_checked && more > 0 {
                    if let Some(bad) = self.bad_tail(s, w, more) {
                        return bad;
                    }
                    self.tail_checked = true;
                }
                self.letter = more;
                Event::Builtin(if letter == Letter::Help {
                    Builtin::Help(HelpLevel::Short)
                } else {
                    Builtin::Version
                })
            }
            Letter::Negate(arg) => {
                self.letter = more;
                Event::Negated {
                    arg,
                    name,
                    value: None,
                }
            }
            Letter::Option(arg, Take::Flag) => {
                self.letter = more;
                let fits = self.defer(&s.args[arg].a.opts.expand);
                Event::Arg {
                    arg,
                    name,
                    take: Take::Flag,
                    value: None,
                    fits,
                }
            }
            Letter::Option(arg, take) => {
                self.owed = take.words();
                Event::Arg {
                    arg,
                    name,
                    take,
                    value: (more > 0).then_some(next),
                    fits: true,
                }
            }
        }
    }
}
