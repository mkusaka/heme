//! Completion scripts for bash, zsh and fish.
mod bash;
mod fish;
mod zsh;

use crate::spec::{Arg, CmdId, Kind, Name, Spec};
use crate::text::is_exact_alias;

/// A shell with a completion script.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

impl Shell {
    pub(crate) fn parse(name: &str) -> Option<Shell> {
        match name {
            "bash" => Some(Shell::Bash),
            "zsh" => Some(Shell::Zsh),
            "fish" => Some(Shell::Fish),
            _ => None,
        }
    }
}

/// What a shell offers as a value.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Hint {
    /// Whatever the shell offers by itself, which is files.
    Auto,
    Words(Vec<String>),
    Files,
    Dirs,
    Nothing,
}

impl Hint {
    fn of(a: &Arg) -> Hint {
        let words: Vec<String> = a.a.complete.split_whitespace().map(String::from).collect();
        match &a.a.complete[..] {
            "files" => Hint::Files,
            "dirs" => Hint::Dirs,
            "none" => Hint::Nothing,
            _ if !words.is_empty() => Hint::Words(words),
            _ if !a.a.choices.is_empty() => Hint::Words(a.a.choices.clone()),
            _ => Hint::Auto,
        }
    }
    fn is_files(&self) -> bool {
        matches!(self, Hint::Auto | Hint::Files)
    }
}

/// The name of the shell function: `_app_complete`.
fn function(name: &str) -> String {
    let safe = |b: u8| {
        if b.is_ascii_alphanumeric() {
            b as char
        } else {
            '_'
        }
    };
    let name: String = name.bytes().map(safe).collect();
    format!("_{name}_complete")
}

/// `text` in single quotes for bash and zsh.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// `text` in a comment. A line break would end the comment and run the rest.
fn comment(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_control()).collect()
}

/// `text` with a backslash before each of `special`.
fn escaped(text: &str, special: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if special.contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `--name`, or the alias itself when it is a whole argument.
fn option_word(name: &str) -> String {
    if is_exact_alias(name) {
        name.into()
    } else {
        format!("--{name}")
    }
}

/// How many of the next words are values of `a`.
fn value_words(a: &Arg) -> usize {
    if a.is_option() && a.a.opts.default_missing.is_empty() {
        a.arity()
    } else {
        0
    }
}

fn is_many(a: &Arg) -> bool {
    a.kind == Kind::Many
}

fn push_new(words: &mut Vec<String>, word: String) {
    if !words.contains(&word) {
        words.push(word);
    }
}

impl Spec {
    /// Commands with a name, and the root.
    fn named_commands(&self) -> impl Iterator<Item = usize> {
        (0..self.cmds.len()).filter(|c| !self.cmds[*c].is_default)
    }
    /// `serve deploy` of `app serve deploy`.
    fn relative(&self, cmd: usize) -> String {
        let name = self.full_name(cmd);
        let rest = name.strip_prefix(&self.cmds[0].name[..]);
        let rest = rest.and_then(|r| r.strip_prefix(' '));
        rest.map_or(name.clone(), String::from)
    }
    /// The arguments of `cmd` and its default commands.
    fn chain_args(&self, cmd: usize) -> Vec<&Arg> {
        let of = |c: usize| self.args.iter().filter(move |a| a.cmd == c);
        self.default_chain(cmd).into_iter().flat_map(of).collect()
    }
    fn chain_positionals(&self, cmd: usize) -> Vec<&Arg> {
        let mut args = self.chain_args(cmd);
        args.retain(|a| a.is_positional());
        args
    }
    /// The names of a built-in option that `cmd` does not use otherwise.
    fn builtin_words(&self, cmd: usize, short: &str, long: &str) -> Vec<String> {
        let mut out = Vec::new();
        if !self.is_claimed(cmd, short, Name::Short) {
            out.push(format!("-{short}"));
        }
        if !self.is_claimed(cmd, long, Name::Long) {
            out.push(format!("--{long}"));
        }
        out
    }

    /// Every option and subcommand that can follow `cmd`.
    pub(crate) fn complete_words(&self, cmd: CmdId) -> Vec<String> {
        let mut out = Vec::new();
        for a in self.chain_args(cmd.0).iter().filter(|a| !a.is_positional()) {
            if let Some(s) = a.short() {
                push_new(&mut out, format!("-{s}"));
            }
            push_new(&mut out, format!("--{}", a.a.long));
            for alias in &a.a.aliases {
                push_new(&mut out, option_word(alias));
            }
        }
        for c in self.children(cmd.0) {
            push_new(&mut out, self.cmds[c].name.clone());
            for alias in &self.cmds[c].aliases {
                push_new(&mut out, alias.clone());
            }
        }
        for word in self.builtin_words(cmd.0, "h", "help") {
            push_new(&mut out, word);
        }
        if !self.version.is_empty() && cmd.0 == 0 {
            for word in self.builtin_words(0, "V", "version") {
                push_new(&mut out, word);
            }
        }
        out
    }

    /// The options with a value that `cmd` accepts, each with the names that a closer command does
    /// not use otherwise.
    fn active_options(&self, cmd: usize) -> Vec<(&Arg, Vec<String>)> {
        let mut out = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for scope in self.scopes(cmd) {
            for a in &self.args {
                if a.cmd != scope || a.is_positional() {
                    continue;
                }
                let mut words = vec![format!("--{}", a.a.long)];
                words.extend(a.short().map(|s| format!("-{s}")));
                words.extend(a.a.aliases.iter().map(|n| option_word(n)));
                let mut own = Vec::new();
                for word in words {
                    if !seen.contains(&word) {
                        seen.push(word.clone());
                        own.push(word);
                    }
                }
                if a.is_option() && !own.is_empty() {
                    out.push((a, own));
                }
            }
        }
        out
    }

    /// The completion script for a shell.
    pub fn complete(&self, shell: Shell) -> String {
        match shell {
            Shell::Bash => self.bash(),
            Shell::Zsh => self.zsh(),
            Shell::Fish => self.fish(),
        }
    }
}
