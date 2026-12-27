//! The description of a command line, and the usage line.
use crate::error::{ErrorStyle, ParseError};
use crate::parse::{Usage, UsageKind};
use crate::scan::Found;
use crate::text::{is_exact_alias, kebab_name};

/// A command of a [`Spec`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CmdId(pub(crate) usize);

/// An argument of a [`Spec`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ArgId(pub(crate) usize);

/// The command that every spec starts with.
pub const ROOT: CmdId = CmdId(0);

/// How often an argument takes a value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Never.
    Flag,
    /// Never, except for `--flag=true` and `--flag=false`.
    Toggle,
    /// Exactly once.
    One,
    /// At most once.
    Maybe,
    /// Any number of times.
    Many,
}

impl Kind {
    pub(crate) fn takes_value(self) -> bool {
        !matches!(self, Kind::Flag | Kind::Toggle)
    }
}

/// Rules of an argument that do not change how it is written.
#[derive(Clone, Default, Debug)]
pub struct Options {
    /// The value of a bare option (`--verify`), whose value then has to be in the same word.
    pub default_missing: String,
    /// Splits every value.
    pub delimiter: String,
    /// Whole arguments that turn this one off (`-N`).
    pub negate: Vec<String>,
    /// Arguments that this flag stands for.
    pub expand: Vec<String>,
    /// A positional also takes words with a hyphen that no option claims.
    pub allow_hyphen_values: bool,
    /// The same, unless an ASCII letter or a hyphen follows (`-1`).
    pub allow_non_letter_hyphens: bool,
    /// Everything after the first word of this positional belongs to it.
    pub trailing_var_arg: bool,
    /// [`Spec::prescan`] reports this argument.
    pub prescan: bool,
    /// Nothing else is required next to this argument.
    pub early_exit: bool,
    /// Fields that have to be given as well.
    pub require: Vec<String>,
    /// Fields that cannot be given as well.
    pub conflicts: Vec<String>,
    /// A variable that gives the value when the command line does not.
    pub env: String,
    /// The value is a path, which does not have to be UTF-8.
    pub raw_bytes: bool,
    /// The same for the second value of a pair.
    pub raw_pair_value: bool,
}

/// How an argument is written on the command line.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Role {
    Option,
    Flag,
    /// A flag that can be repeated.
    Count,
    Positional,
}

/// What [`Spec::arg`] needs to know about an argument.
#[derive(Clone, Debug)]
pub struct Attrs {
    pub role: Role,
    pub short: String,
    /// The field in kebab case when empty.
    pub long: String,
    /// More names. One that starts with `+` or `-` is a whole argument.
    pub aliases: Vec<String>,
    /// A repeated option is no error.
    pub last_wins: bool,
    /// The number of values.
    pub arity: u8,
    pub value_name: String,
    pub default: Option<String>,
    /// A flag also has the name `--no-<long>`.
    pub negatable: bool,
    pub help: String,
    pub opts: Options,
    /// The heading in the help page.
    pub section: String,
    /// Only `--help-all` shows it.
    pub hidden: bool,
    /// `-h` shows it.
    pub short_help: bool,
    /// What a shell offers as the value: `files`, `dirs`, `none` or words.
    pub complete: String,
    /// The accepted values.
    pub choices: Vec<String>,
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

/// Defines methods that set one field each.
macro_rules! setters {
    ($($(#[$doc:meta])* $name:ident($arg:ident: $t:ty) $($field:ident).+ = $value:expr;)*) => {
        $($(#[$doc])* #[must_use] pub fn $name(mut self, $arg: $t) -> Attrs {
            self.$($field).+ = $value;
            self
        })*
    };
}

impl Attrs {
    pub fn new(role: Role) -> Attrs {
        Attrs {
            role,
            short: String::new(),
            long: String::new(),
            aliases: Vec::new(),
            last_wins: false,
            arity: 1,
            value_name: String::new(),
            default: None,
            negatable: false,
            help: String::new(),
            opts: Options::default(),
            section: String::new(),
            hidden: false,
            short_help: true,
            complete: String::new(),
            choices: Vec::new(),
        }
    }
    pub fn option() -> Attrs {
        Attrs::new(Role::Option)
    }
    pub fn flag() -> Attrs {
        Attrs::new(Role::Flag)
    }
    pub fn count() -> Attrs {
        Attrs::new(Role::Count)
    }
    pub fn positional() -> Attrs {
        Attrs::new(Role::Positional)
    }
    setters! {
        short(s: &str) short = s.into();
        long(s: &str) long = s.into();
        aliases(a: &[&str]) aliases = strings(a);
        last_wins(on: bool) last_wins = on;
        arity(n: u8) arity = n;
        value_name(s: &str) value_name = s.into();
        default(s: &str) default = Some(s.into());
        negatable(on: bool) negatable = on;
        help(s: &str) help = s.into();
        opts(o: Options) opts = o;
        section(s: &str) section = s.into();
        hidden(on: bool) hidden = on;
        short_help(on: bool) short_help = on;
        complete(s: &str) complete = s.into();
        choices(c: &[&str]) choices = strings(c);
        default_missing(s: &str) opts.default_missing = s.into();
        delimiter(s: &str) opts.delimiter = s.into();
        negate(n: &[&str]) opts.negate = strings(n);
        expand(e: &[&str]) opts.expand = strings(e);
        prescan(on: bool) opts.prescan = on;
        early_exit(on: bool) opts.early_exit = on;
        require(f: &[&str]) opts.require = strings(f);
        conflicts(f: &[&str]) opts.conflicts = strings(f);
        env(s: &str) opts.env = s.into();
        trailing_var_arg(on: bool) opts.trailing_var_arg = on;
        allow_hyphen_values(on: bool) opts.allow_hyphen_values = on;
        allow_non_letter_hyphens(on: bool) opts.allow_non_letter_hyphens = on;
        /// The value does not have to be UTF-8.
        raw_bytes(on: bool) opts.raw_bytes = on;
        /// The second value of a pair does not have to be UTF-8.
        raw_pair_value(on: bool) opts.raw_pair_value = on;
    }
}

/// A command of a program.
#[derive(Clone, Debug)]
pub struct Cmd {
    pub name: String,
    pub(crate) help: String,
    /// The root is its own parent.
    pub(crate) parent: usize,
    /// It runs when no other child of its parent is named.
    pub(crate) is_default: bool,
    pub(crate) aliases: Vec<String>,
    pub hidden: bool,
}

/// An argument whose attributes are checked.
#[derive(Clone, Debug)]
pub struct Arg {
    pub(crate) cmd: usize,
    /// The name by which its values are read.
    pub field: String,
    pub(crate) kind: Kind,
    pub(crate) a: Attrs,
}

impl Arg {
    pub(crate) fn is_positional(&self) -> bool {
        self.a.role == Role::Positional
    }
    pub(crate) fn is_option(&self) -> bool {
        self.a.role == Role::Option
    }
    pub(crate) fn short(&self) -> Option<&str> {
        Some(&self.a.short[..]).filter(|s| !s.is_empty())
    }
    pub(crate) fn arity(&self) -> usize {
        usize::from(self.a.arity)
    }
    pub(crate) fn is_required(&self) -> bool {
        self.kind == Kind::One && (self.arity() > 1 || self.a.default.is_none())
    }
    /// Whether `--name` is this argument.
    pub(crate) fn has_long(&self, name: &str) -> bool {
        let alias = |a: &String| !is_exact_alias(a) && a == name;
        !self.is_positional() && (self.a.long == name || self.a.aliases.iter().any(alias))
    }
    pub(crate) fn metavar(&self) -> String {
        if self.a.value_name.is_empty() {
            self.field.to_uppercase()
        } else {
            self.a.value_name.clone()
        }
    }
    /// `<KEY> <VALUE>`, one name per value.
    pub(crate) fn metavars(&self) -> String {
        let names: Vec<&str> = self.a.value_name.split([' ', '\t']).collect();
        let names: Vec<&str> = names.into_iter().filter(|n| !n.is_empty()).collect();
        if self.arity() > 1 && names.len() == self.arity() {
            let names: Vec<String> = names.iter().map(|n| format!("<{n}>")).collect();
            return names.join(" ");
        }
        vec![format!("<{}>", self.metavar()); self.arity()].join(" ")
    }
    /// The argument as it was declared: `--depth <DEPTH>`, `<PATH>`, `[FILES]...`.
    pub(crate) fn display(&self) -> String {
        match self.a.role {
            Role::Positional => {
                let name = self.metavar();
                let more = if self.kind == Kind::Many { "..." } else { "" };
                if self.is_required() {
                    format!("<{name}>{more}")
                } else {
                    format!("[{name}]{more}")
                }
            }
            Role::Option => format!("--{} {}", self.a.long, self.metavars()),
            _ => format!("--{}", self.a.long),
        }
    }
}

/// A value from the environment.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EnvVal {
    pub name: String,
    pub value: String,
}

/// One use of an argument.
#[derive(Clone, Debug)]
pub struct Hit {
    pub arg: ArgId,
    /// The first value. `None` for a bare flag, and for a value that is not UTF-8.
    pub text: Option<String>,
    /// The option as it was written.
    pub(crate) shown: String,
    pub after_double_dash: bool,
    pub(crate) extra: Vec<String>,
    /// A negation that takes back every value before.
    pub(crate) reset: bool,
    /// The position on the command line from 1, or 0 for an expansion.
    pub arg_no: usize,
    pub(crate) raw: Option<Vec<u8>>,
    pub(crate) raw_extra: Vec<Vec<u8>>,
}

impl Hit {
    pub(crate) fn new(arg: usize, text: Option<String>, shown: &str, arg_no: usize) -> Hit {
        Hit {
            arg: ArgId(arg),
            text,
            shown: shown.into(),
            after_double_dash: false,
            extra: Vec::new(),
            reset: false,
            arg_no,
            raw: None,
            raw_extra: Vec::new(),
        }
    }
    /// The first value as bytes. A bare flag has none.
    pub fn bytes(&self) -> Vec<u8> {
        match (&self.raw, &self.text) {
            (Some(b), _) => b.clone(),
            (None, Some(t)) => t.clone().into_bytes(),
            _ => Vec::new(),
        }
    }
    /// Whether this turns a flag off, or takes back a value.
    pub(crate) fn is_off(&self, a: &Arg) -> bool {
        self.reset || !a.kind.takes_value() && self.text.as_deref() == Some("false")
    }
}

/// Every command and argument of a program, the root first.
#[derive(Clone, Debug)]
pub struct Spec {
    pub cmds: Vec<Cmd>,
    pub args: Vec<Arg>,
    pub version: String,
    pub(crate) after_help: String,
    /// The usage lines of the root, when the computed one does not fit.
    pub usage_lines: Vec<String>,
    /// The width of the help page. 0 for no limit.
    pub wrap: usize,
    pub error_style: ErrorStyle,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Name {
    Long,
    Short,
}

impl Spec {
    /// A program with this name and description.
    pub fn new(name: &str, help: &str) -> Spec {
        let mut s = Spec {
            cmds: Vec::new(),
            args: Vec::new(),
            version: String::new(),
            after_help: String::new(),
            usage_lines: Vec::new(),
            wrap: 100,
            error_style: ErrorStyle::Clap,
        };
        s.push_cmd(ROOT, name, &[], help, false);
        s
    }
    /// The line that `-V` and `--version` print. They exist only with it.
    #[must_use]
    pub fn version(mut self, version: &str) -> Spec {
        self.version = version.into();
        self
    }
    /// Text at the end of the help page of the root.
    #[must_use]
    pub fn after_help(mut self, text: &str) -> Spec {
        self.after_help = text.into();
        self
    }
    #[must_use]
    pub fn usage_lines(mut self, lines: &[&str]) -> Spec {
        self.usage_lines = strings(lines);
        self
    }
    #[must_use]
    pub fn wrap(mut self, width: usize) -> Spec {
        self.wrap = width;
        self
    }
    #[must_use]
    pub fn error_style(mut self, style: ErrorStyle) -> Spec {
        self.error_style = style;
        self
    }

    fn push_cmd(
        &mut self,
        parent: CmdId,
        name: &str,
        aliases: &[&str],
        help: &str,
        is_default: bool,
    ) -> CmdId {
        self.cmds.push(Cmd {
            name: name.into(),
            help: help.into(),
            parent: parent.0,
            is_default,
            aliases: strings(aliases),
            hidden: false,
        });
        CmdId(self.cmds.len() - 1)
    }
    /// Adds a subcommand.
    pub fn sub(&mut self, parent: CmdId, name: &str, help: &str) -> CmdId {
        self.push_cmd(parent, name, &[], help, false)
    }
    /// Adds a subcommand with more names.
    pub fn sub_aliased(
        &mut self,
        parent: CmdId,
        name: &str,
        aliases: &[&str],
        help: &str,
    ) -> CmdId {
        self.push_cmd(parent, name, aliases, help, false)
    }
    /// The command that runs when no subcommand is named. There is one at most.
    pub fn default_sub(&mut self, parent: CmdId, help: &str) -> CmdId {
        match self.default_child(parent.0) {
            Some(c) => CmdId(c),
            None => self.push_cmd(parent, "", &[], help, true),
        }
    }
    /// Shows a command in `--help-all` only.
    pub fn hide(&mut self, cmd: CmdId) {
        self.cmds[cmd.0].hidden = true;
    }

    /// Adds an argument, whose values are read by the name `field`.
    pub fn arg(&mut self, cmd: CmdId, field: &str, mut kind: Kind, mut a: Attrs) -> ArgId {
        if a.role == Role::Option && !kind.takes_value() {
            a.role = Role::Flag;
            a.negatable = false;
        }
        if a.long.is_empty() && a.role != Role::Positional {
            a.long = kebab_name(field);
        }
        match a.role {
            Role::Positional => a.arity = 1,
            Role::Option => {
                a.arity = a.arity.max(1);
                if a.arity > 1 {
                    // One text cannot stand for several values.
                    a.default = None;
                    a.opts.env.clear();
                }
            }
            Role::Flag | Role::Count => {
                a.arity = 1;
                a.value_name.clear();
                a.last_wins = false;
                if a.role == Role::Count {
                    kind = Kind::Flag;
                    a.default = None;
                    a.negatable = false;
                } else if kind != Kind::Toggle {
                    kind = Kind::Flag;
                }
                a.negatable &= !a.long.starts_with("no-");
            }
        }
        self.args.push(Arg {
            cmd: cmd.0,
            field: field.into(),
            kind,
            a,
        });
        ArgId(self.args.len() - 1)
    }

    /// Adds a flag. `short` may be empty.
    pub fn flag(&mut self, cmd: CmdId, field: &str, short: &str, help: &str) -> ArgId {
        self.arg(
            cmd,
            field,
            Kind::Flag,
            Attrs::flag().short(short).help(help),
        )
    }

    /// The subcommand of `cmd` with this name.
    pub fn find_child(&self, cmd: CmdId, name: &str) -> Option<CmdId> {
        self.child(cmd.0, name).map(CmdId)
    }
    pub fn find_arg(&self, cmd: CmdId, field: &str) -> Option<ArgId> {
        let is = |a: &Arg| a.cmd == cmd.0 && a.field == field;
        self.args.iter().position(is).map(ArgId)
    }
    pub fn field(&self, arg: ArgId) -> &str {
        &self.args[arg.0].field
    }
    /// The name of a command. A default command has none.
    pub fn command_name(&self, cmd: CmdId) -> &str {
        &self.cmds[cmd.0].name
    }

    /// The named children of `cmd`.
    pub(crate) fn children(&self, cmd: usize) -> impl Iterator<Item = usize> {
        (1..self.cmds.len()).filter(move |c| {
            let c = &self.cmds[*c];
            c.parent == cmd && !c.is_default
        })
    }
    pub(crate) fn has_children(&self, cmd: usize) -> bool {
        self.children(cmd).next().is_some()
    }
    pub(crate) fn child(&self, cmd: usize, name: &str) -> Option<usize> {
        let is = |c: &usize| {
            let c = &self.cmds[*c];
            c.name == name || c.aliases.iter().any(|a| a == name)
        };
        self.children(cmd).find(is)
    }
    pub(crate) fn default_child(&self, cmd: usize) -> Option<usize> {
        (1..self.cmds.len()).find(|c| self.cmds[*c].parent == cmd && self.cmds[*c].is_default)
    }
    /// `cmd`, its default command, the default command of that, and so on.
    pub(crate) fn defaults(&self, cmd: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(cmd), |c| self.default_child(*c))
    }
    pub(crate) fn default_chain(&self, cmd: usize) -> Vec<usize> {
        self.defaults(cmd).collect()
    }
    /// The commands above `cmd`, the closest one first.
    pub(crate) fn ancestors(&self, cmd: usize) -> Vec<usize> {
        let parent = |c: &usize| (*c != 0).then(|| self.cmds[*c].parent);
        std::iter::successors(parent(&cmd), parent).collect()
    }
    /// From the root to `cmd`.
    pub(crate) fn path_to(&self, cmd: usize) -> Vec<usize> {
        let mut path = self.ancestors(cmd);
        path.reverse();
        path.push(cmd);
        path
    }
    /// The commands whose options `cmd` accepts, in the order in which they are searched.
    pub(crate) fn scopes(&self, cmd: usize) -> Vec<usize> {
        let mut out = vec![cmd];
        out.extend(self.ancestors(cmd));
        for c in &self.default_chain(cmd)[1..] {
            if !out.contains(c) {
                out.push(*c);
            }
        }
        out
    }
    /// A default command is shown as its parent.
    pub(crate) fn visible(&self, mut cmd: usize) -> usize {
        while self.cmds[cmd].is_default {
            cmd = self.cmds[cmd].parent;
        }
        cmd
    }
    /// `app serve deploy`.
    pub(crate) fn full_name(&self, cmd: usize) -> String {
        let path = self.path_to(cmd).into_iter();
        let names = path.filter(|c| *c == 0 || !self.cmds[*c].is_default);
        let names: Vec<&str> = names.map(|c| &self.cmds[c].name[..]).collect();
        names.join(" ")
    }
    pub(crate) fn positionals(&self, cmd: usize) -> Vec<usize> {
        let is = |i: &usize| self.args[*i].cmd == cmd && self.args[*i].is_positional();
        (0..self.args.len()).filter(is).collect()
    }

    /// The spelling with which the user last gave `arg`.
    pub(crate) fn shown(&self, hits: &[Hit], arg: usize) -> String {
        let last = hits.iter().rfind(|h| h.arg.0 == arg);
        match last {
            Some(h) if !h.reset && !h.shown.is_empty() => h.shown.clone(),
            _ => self.args[arg].display(),
        }
    }

    pub(crate) fn error(&self, err: ParseError) -> Box<Usage> {
        Box::new(Usage {
            message: self.render_error(&err, &self.error_style),
            usage: self.usage(err.cmd()),
            code: 2,
            kind: UsageKind::Error(err),
        })
    }
    pub(crate) fn custom(&self, cmd: usize, message: String) -> Box<Usage> {
        let cmd = CmdId(cmd);
        self.error(ParseError::Custom { cmd, message })
    }

    /// The first spelling of `ai` that the scanner takes for it on `path`.
    pub(crate) fn reachable(&self, path: &[usize], ai: usize) -> Option<String> {
        let a = &self.args[ai];
        if a.is_positional() {
            return Some(a.display());
        }
        let tail = if a.is_option() {
            format!(" {}", a.metavars())
        } else {
            String::new()
        };
        let long = Some(&a.a.long).filter(|l| !l.is_empty());
        let names = long.into_iter().chain(&a.a.aliases);
        for name in names.filter(|n| !n.is_empty()) {
            let exact = is_exact_alias(name) && *name != a.a.long;
            let word = if exact {
                name.clone()
            } else {
                format!("--{name}")
            };
            if self.owns(path, ai, &word) {
                return Some(word + &tail);
            }
            let no = format!("--no-{name}");
            if a.a.negatable
                && !exact
                && !name.starts_with("no-")
                && self.resolve(path, &no) == Found::Negated(ai)
            {
                return Some(no);
            }
        }
        let short = a.short().map(|s| format!("-{s}"));
        short.filter(|s| self.owns(path, ai, s)).map(|s| s + &tail)
    }

    /// The usage line of a command. The operands of a default command decide for it, so the way to
    /// the other commands is a line of its own.
    pub fn usage(&self, cmd: CmdId) -> String {
        let base = self.visible(cmd.0);
        let path = self.path_to(base);
        let has_subs = self.has_children(base);
        let chain = self.default_chain(base);
        let name = self.full_name(base);
        let (mut options, mut own_options, mut default_operands) = (false, false, false);
        let (mut required, mut operands) = (String::new(), String::new());
        for (ai, a) in self.args.iter().enumerate() {
            if !chain.contains(&a.cmd) {
                continue;
            }
            let own = a.cmd == base;
            if a.is_positional() {
                operands += &format!(" {}", a.display());
                default_operands |= !own;
                continue;
            }
            let negated = |n: &String| self.resolve(&path, n) == Found::Negated(ai);
            let shown = self.reachable(&path, ai);
            if shown.is_none() && !a.a.opts.negate.iter().any(negated) {
                continue;
            }
            options = true;
            own_options |= own;
            if let Some(shown) = shown
                && (own || !has_subs)
                && a.is_required()
            {
                required += &format!(" {shown}");
            }
        }
        let some = |on| if on { " [OPTIONS]" } else { "" };
        let mut out = format!("Usage: {name}{}{required}{operands}", some(options));
        if has_subs && default_operands {
            out += &format!("\n       {name}{}{required} <COMMAND>", some(own_options));
        } else if has_subs {
            out += if chain.len() > 1 {
                " [COMMAND]"
            } else {
                " <COMMAND>"
            };
        }
        out
    }
}
