//! Errors as data, the three ways to write them, and the names that a typo may have meant.
use crate::scan::Found;
use crate::spec::{ArgId, CmdId, Name, Spec};
use crate::text::{distance, is_exact_alias, json};

/// Why a command line was refused. `flag` is what the user typed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ParseError {
    UnknownFlag {
        cmd: CmdId,
        flag: String,
        /// The closest option.
        suggestion: Option<String>,
        /// After `--` it would be an operand.
        pass_through_tip: bool,
    },
    UnknownSubcommand {
        cmd: CmdId,
        name: String,
        suggestion: Option<String>,
    },
    /// An operand too many.
    UnexpectedArgument {
        cmd: CmdId,
        token: String,
    },
    /// A flag with a value. `arg` is `None` for `--help=x`.
    UnexpectedValue {
        cmd: CmdId,
        arg: Option<ArgId>,
        flag: String,
        value: String,
    },
    /// The command line ends before an option has its values. `arg` is `None` for
    /// `--completions`.
    MissingValue {
        cmd: CmdId,
        arg: Option<ArgId>,
        flag: String,
        need: u8,
        got: u8,
    },
    InvalidValue {
        cmd: CmdId,
        arg: ArgId,
        flag: String,
        raw: String,
        /// What the argument takes, unless `detail` says more.
        expected: String,
        detail: String,
    },
    Duplicate {
        cmd: CmdId,
        arg: ArgId,
        flag: String,
    },
    MissingRequired {
        cmd: CmdId,
        args: Vec<ArgId>,
    },
    MissingSubcommand {
        cmd: CmdId,
    },
    Conflict {
        cmd: CmdId,
        first: ArgId,
        first_flag: String,
        second: ArgId,
        second_flag: String,
    },
    MissingDependency {
        cmd: CmdId,
        arg: ArgId,
        flag: String,
        required: ArgId,
    },
    /// An error in the words of the program.
    Custom {
        cmd: CmdId,
        message: String,
    },
}

/// How an error is written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ErrorStyle {
    /// A sentence, a tip, the usage line and where to find help.
    Clap,
    /// One line after this prefix, if it is not empty.
    Compact { prefix: String },
    /// A JSON object on one line.
    Json,
}

impl ParseError {
    /// The command in which it happened.
    pub fn cmd(&self) -> CmdId {
        use ParseError::*;
        match self {
            UnknownFlag { cmd, .. }
            | UnknownSubcommand { cmd, .. }
            | UnexpectedArgument { cmd, .. }
            | UnexpectedValue { cmd, .. }
            | MissingValue { cmd, .. }
            | InvalidValue { cmd, .. }
            | Duplicate { cmd, .. }
            | MissingRequired { cmd, .. }
            | MissingSubcommand { cmd }
            | Conflict { cmd, .. }
            | MissingDependency { cmd, .. }
            | Custom { cmd, .. } => *cmd,
        }
    }
}

/// Longer names are no typos.
const MAX_LEN: usize = 64;

/// The closest name so far. Of equally close ones the first counts.
struct Suggest<'q> {
    query: &'q str,
    cap: usize,
    /// Whether the query itself is an answer, because only its hyphens were wrong.
    exact: bool,
    best: Option<(usize, String)>,
}

impl<'q> Suggest<'q> {
    fn new(query: &'q str, exact: bool) -> Suggest<'q> {
        // Two short names always have most letters in common, so they need to be closer.
        let cap = match query.len() {
            0..=2 => 0,
            3..=6 => 2,
            _ => 3,
        };
        Suggest {
            query,
            cap,
            exact,
            best: None,
        }
    }
    fn is_hopeless(&self) -> bool {
        self.query.is_empty() || self.query.len() > MAX_LEN || self.cap == 0 && !self.exact
    }
    fn offer(&mut self, name: &str, works: impl FnOnce() -> bool) {
        if name.is_empty()
            || name.len() > MAX_LEN
            || is_exact_alias(name)
            || !self.exact && name == self.query
        {
            return;
        }
        let best = self.best.as_ref().map_or(usize::MAX, |b| b.0);
        if let Some(d) = distance(name, self.query, self.cap)
            && d < best
            && works()
        {
            self.best = Some((d, name.into()));
        }
    }
    fn answer(self) -> Option<String> {
        self.best.map(|b| b.1)
    }
}

/// The members of a JSON object.
struct Json(String);

impl Json {
    fn raw(&mut self, key: &str, value: &str) {
        let comma = if self.0.is_empty() { "" } else { "," };
        self.0 += &format!("{comma}{}:{value}", json(key));
    }
    fn text(&mut self, key: &str, value: &str) {
        self.raw(key, &json(value));
    }
}

impl Spec {
    /// The option whose long name is closest to `name`.
    pub(crate) fn suggest_long(&self, cmd: CmdId, name: &str, exact: bool) -> Option<String> {
        let mut near = Suggest::new(name, exact);
        if near.is_hopeless() {
            return None;
        }
        let path = self.path_to(cmd.0);
        let scopes = self.scopes(cmd.0);
        let options = self.args.iter().enumerate();
        for (i, a) in options.filter(|(_, a)| scopes.contains(&a.cmd)) {
            let is = |word: String, found: Found| self.resolve(&path, &word) == found;
            for word in &a.a.opts.negate {
                if let Some(name) = word.strip_prefix("--") {
                    near.offer(name, || is(word.clone(), Found::Negated(i)));
                }
            }
            if a.is_positional() {
                continue;
            }
            let names = || std::iter::once(&a.a.long).chain(&a.a.aliases);
            for name in names() {
                near.offer(name, || is(format!("--{name}"), Found::Arg(i)));
            }
            let negatable = |n: &&String| {
                !n.is_empty() && !is_exact_alias(n) && !n.starts_with("no-") && a.a.negatable
            };
            for name in names().filter(negatable) {
                let no = format!("no-{name}");
                near.offer(&no, || is(format!("--{no}"), Found::Negated(i)));
            }
        }
        near.answer().map(|name| format!("--{name}"))
    }
    fn suggest_subcommand(&self, cmd: CmdId, name: &str) -> Option<String> {
        let mut near = Suggest::new(name, false);
        if near.is_hopeless() {
            return None;
        }
        for c in self.children(cmd.0) {
            near.offer(&self.cmds[c].name, || true);
            for alias in &self.cmds[c].aliases {
                near.offer(alias, || true);
            }
        }
        near.answer()
    }

    pub(crate) fn unknown_flag(&self, cmd: CmdId, flag: &str) -> ParseError {
        let bare = flag.trim_start_matches('-');
        let chain = self.default_chain(cmd.0);
        ParseError::UnknownFlag {
            cmd,
            flag: flag.into(),
            suggestion: self.suggest_long(cmd, bare, flag != format!("--{bare}")),
            pass_through_tip: chain.iter().any(|c| !self.positionals(*c).is_empty()),
        }
    }
    pub(crate) fn unknown_subcommand(&self, cmd: CmdId, name: &str) -> ParseError {
        ParseError::UnknownSubcommand {
            cmd,
            name: name.into(),
            suggestion: self.suggest_subcommand(cmd, name),
        }
    }

    /// How to write each argument that is missing.
    fn missing(&self, cmd: CmdId, args: &[ArgId]) -> Vec<String> {
        let path = self.path_to(self.visible(cmd.0));
        let shown = |a: &ArgId| {
            let shown = self.reachable(&path, a.0);
            shown.unwrap_or_else(|| self.args[a.0].display())
        };
        args.iter().map(shown).collect()
    }

    fn sentence(&self, err: &ParseError) -> String {
        use ParseError::*;
        let shown = |a: &ArgId| self.args[a.0].display();
        let similar = |what, s: &String| format!("\n\n  tip: a similar {what} exists: '{s}'");
        match err {
            UnknownFlag {
                flag,
                suggestion,
                pass_through_tip,
                ..
            } => {
                let tip = match suggestion {
                    Some(s) => similar("argument", s),
                    None if *pass_through_tip => {
                        format!("\n\n  tip: to pass '{flag}' as a value, use '-- {flag}'")
                    }
                    None => String::new(),
                };
                format!("unexpected argument '{flag}' found{tip}")
            }
            UnknownSubcommand {
                name, suggestion, ..
            } => {
                let tip = suggestion.as_ref().map(|s| similar("subcommand", s));
                format!(
                    "unrecognized subcommand '{name}'{}",
                    tip.unwrap_or_default()
                )
            }
            UnexpectedArgument { token, .. } => format!("unexpected argument '{token}' found"),
            UnexpectedValue { flag, value, .. } => {
                format!("unexpected value '{value}' for '{flag}' found; no more were expected")
            }
            MissingValue {
                arg,
                flag,
                need,
                got,
                ..
            } => {
                let shown = arg.as_ref().map_or(flag.clone(), shown);
                let got = match got {
                    0 => "none were supplied".into(),
                    1 => "only 1 was supplied".into(),
                    _ => format!("only {got} were supplied"),
                };
                if *need <= 1 {
                    format!("a value is required for '{shown}' but none was supplied")
                } else {
                    format!("{need} values are required for '{shown}' but {got}")
                }
            }
            InvalidValue {
                arg,
                raw,
                expected,
                detail,
                ..
            } => {
                let shown = shown(arg);
                if detail.is_empty() {
                    format!("invalid value '{raw}' for '{shown}': expected {expected}")
                } else {
                    format!("invalid value '{raw}' for '{shown}': {detail}")
                }
            }
            Duplicate { arg, .. } => {
                let shown = shown(arg);
                format!("the argument '{shown}' cannot be used multiple times")
            }
            MissingRequired { cmd, args } => {
                let mut out = "the following required arguments were not provided:".to_string();
                for a in self.missing(*cmd, args) {
                    out += &format!("\n  {a}");
                }
                out
            }
            MissingSubcommand { cmd } => {
                let name = self.full_name(cmd.0);
                format!("'{name}' requires a subcommand but one was not provided")
            }
            Conflict { first, second, .. } => {
                let (first, second) = (shown(first), shown(second));
                format!("the argument '{first}' cannot be used with '{second}'")
            }
            MissingDependency { arg, required, .. } => {
                let (arg, required) = (shown(arg), shown(required));
                format!("the argument '{arg}' requires '{required}'")
            }
            Custom { message, .. } => message.clone(),
        }
    }

    fn compact(&self, err: &ParseError) -> String {
        use ParseError::*;
        let hint = |s: &Option<String>| {
            let hint = s.as_ref().map(|s| format!(" (did you mean '{s}'?)"));
            hint.unwrap_or_default()
        };
        match err {
            UnknownFlag {
                flag, suggestion, ..
            } => format!("unrecognized flag '{flag}'{}", hint(suggestion)),
            UnknownSubcommand {
                name, suggestion, ..
            } => format!("unrecognized subcommand '{name}'{}", hint(suggestion)),
            UnexpectedArgument { token, .. } => format!("unexpected argument '{token}'"),
            UnexpectedValue { flag, .. } => format!("flag '{flag}' takes no value"),
            MissingValue { flag, need, .. } if *need <= 1 => {
                format!("flag '{flag}' requires a value")
            }
            MissingValue {
                flag, need, got, ..
            } => format!("flag '{flag}' requires {need} values, got {got}"),
            InvalidValue {
                flag,
                expected,
                detail,
                ..
            } => {
                let why = if detail.is_empty() { expected } else { detail };
                format!("error parsing flag {flag}: {why}")
            }
            Duplicate { flag, .. } => format!("flag '{flag}' given more than once"),
            MissingRequired { cmd, args } => {
                let colon = if args.is_empty() { "" } else { ": " };
                let args = self.missing(*cmd, args).join(", ");
                format!("missing required arguments{colon}{args}")
            }
            MissingSubcommand { .. } => "a subcommand is required".into(),
            Conflict {
                first_flag,
                second_flag,
                ..
            } => format!("flag '{first_flag}' cannot be used with '{second_flag}'"),
            MissingDependency { flag, required, .. } => {
                let required = self.args[required.0].display();
                format!("flag '{flag}' requires '{required}'")
            }
            Custom { message, .. } => message.clone(),
        }
    }

    fn json(&self, err: &ParseError) -> String {
        use ParseError::*;
        let mut o = Json(String::new());
        let shown = |a: &ArgId| self.args[a.0].display();
        o.text(
            "kind",
            match err {
                UnknownFlag { .. } => "unknown_flag",
                UnknownSubcommand { .. } => "unknown_subcommand",
                UnexpectedArgument { .. } => "unexpected_argument",
                UnexpectedValue { .. } => "unexpected_value",
                MissingValue { .. } => "missing_value",
                InvalidValue { .. } => "invalid_value",
                Duplicate { .. } => "duplicate",
                MissingRequired { .. } => "missing_required",
                MissingSubcommand { .. } => "missing_subcommand",
                Conflict { .. } => "conflict",
                MissingDependency { .. } => "missing_dependency",
                Custom { .. } => "custom",
            },
        );
        o.text("cmd", &self.full_name(err.cmd().0));
        match err {
            UnknownFlag {
                flag, suggestion, ..
            } => {
                o.text("flag", flag);
                if let Some(s) = suggestion {
                    o.text("suggestion", s);
                }
            }
            UnknownSubcommand {
                name, suggestion, ..
            } => {
                o.text("name", name);
                if let Some(s) = suggestion {
                    o.text("suggestion", s);
                }
            }
            UnexpectedArgument { token, .. } => o.text("token", token),
            UnexpectedValue { flag, value, .. } => {
                o.text("flag", flag);
                o.text("value", value);
            }
            MissingValue {
                arg,
                flag,
                need,
                got,
                ..
            } => {
                o.text("flag", flag);
                o.text("display", &arg.as_ref().map_or(flag.clone(), shown));
                o.raw("need", &need.to_string());
                o.raw("got", &got.to_string());
            }
            InvalidValue {
                arg,
                flag,
                raw,
                expected,
                detail,
                ..
            } => {
                o.text("flag", flag);
                o.text("display", &shown(arg));
                o.text("value", raw);
                o.text("expected", expected);
                o.text("detail", detail);
            }
            Duplicate { arg, flag, .. } => {
                o.text("flag", flag);
                o.text("display", &shown(arg));
            }
            MissingRequired { cmd, args } => {
                let args: Vec<String> = self.missing(*cmd, args).iter().map(|a| json(a)).collect();
                o.raw("args", &format!("[{}]", args.join(",")));
            }
            MissingSubcommand { .. } => {}
            Conflict {
                first_flag,
                second_flag,
                ..
            } => {
                o.text("first", first_flag);
                o.text("second", second_flag);
            }
            MissingDependency { flag, required, .. } => {
                o.text("flag", flag);
                o.text("required", &shown(required));
            }
            Custom { message, .. } => o.text("message", message),
        }
        format!("{{{}}}", o.0)
    }

    /// The whole text of an error, with a line break at the end.
    pub fn render_error(&self, err: &ParseError, style: &ErrorStyle) -> String {
        match style {
            ErrorStyle::Clap => {
                let cmd = self.visible(err.cmd().0);
                let hint = if !self.is_claimed(cmd, "help", Name::Long) {
                    "\n\nFor more information, try '--help'."
                } else if !self.is_claimed(cmd, "h", Name::Short) {
                    "\n\nFor more information, try '-h'."
                } else {
                    ""
                };
                let (text, usage) = (self.sentence(err), self.usage(err.cmd()));
                format!("error: {text}\n\n{usage}{hint}\n")
            }
            ErrorStyle::Compact { prefix } => {
                let colon = if prefix.is_empty() { "" } else { ": " };
                format!("{prefix}{colon}{}\n", self.compact(err))
            }
            ErrorStyle::Json => self.json(err) + "\n",
        }
    }
}
