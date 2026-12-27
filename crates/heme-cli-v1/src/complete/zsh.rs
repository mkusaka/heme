//! The zsh script: one `_arguments` function for each command.
use super::{
    Hint, comment, escaped, function, is_many, option_word, push_new, quoted, value_words,
};
use crate::spec::{Arg, Role, Spec};
use crate::text::first_line;

/// A name or description, in which `[`, `]` and `:` mean something.
fn description(text: &str) -> String {
    escaped(text, "\\:[]")
}

/// A word in a list of values.
fn word(text: &str) -> String {
    escaped(text, "\\ \t'\"`()[]:;&|<>*?#!~{}=$")
}

/// Every name of an option with what `_arguments` needs before it: `*` when it can be repeated,
/// or else the names that it rules out.
fn each_name(names: &[String], many: bool, render: impl Fn(&str, &str) -> String) -> String {
    let safe: Vec<String> = names.iter().map(|n| description(n)).collect();
    let prefix = if many {
        "*".into()
    } else if safe.len() > 1 {
        format!("({})", safe.join(" "))
    } else {
        String::new()
    };
    let names = names.iter().zip(&safe);
    let names = names.map(|(name, safe)| render(name, &format!("{prefix}{safe}")));
    names.collect::<Vec<String>>().join(" ")
}

fn flags(names: &[String], many: bool, help: &str) -> String {
    each_name(names, many, |_, spec| quoted(&format!("{spec}[{help}]")))
}

fn value_name(a: &Arg) -> &str {
    if a.a.value_name.is_empty() {
        &a.field
    } else {
        &a.a.value_name
    }
}

/// `:name:action`
fn action(a: &Arg) -> String {
    let action = match Hint::of(a) {
        Hint::Words(words) => {
            let words: Vec<String> = words.iter().map(|w| word(w)).collect();
            format!("({})", words.join(" "))
        }
        Hint::Dirs => "_files -/".into(),
        Hint::Nothing => String::new(),
        Hint::Auto | Hint::Files => "_files".into(),
    };
    format!(":{}:{action}", description(value_name(a)))
}

/// An operand at a position from 1, or any with 0.
fn operand(a: &Arg, index: usize) -> String {
    let at = if index == 0 || is_many(a) {
        "*".into()
    } else {
        index.to_string()
    };
    quoted(&format!("{at}{}", action(a)))
}

/// The operands up to the first one that can be repeated.
fn operands(args: &[&Arg], first: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        out.push(operand(a, first + i));
        if is_many(a) {
            break;
        }
    }
    out
}

fn option(a: &Arg) -> String {
    let help = description(first_line(&a.a.help));
    let mut names = Vec::new();
    if let Some(s) = a.short() {
        push_new(&mut names, format!("-{s}"));
    }
    push_new(&mut names, format!("--{}", a.a.long));
    for alias in &a.a.aliases {
        push_new(&mut names, option_word(alias));
    }
    if a.a.role != Role::Option {
        return flags(&names, a.a.role == Role::Count, &help);
    }
    let values = action(a).repeat(a.arity());
    let optional = value_words(a) == 0;
    each_name(&names, is_many(a) || a.a.last_wins, |name, spec| {
        let long = name.strip_prefix("--").is_some_and(|n| a.has_long(n));
        let short = name.strip_prefix('-').is_some_and(|n| a.short() == Some(n));
        if !optional {
            let mark = match (long, short) {
                (true, _) => "=",
                (_, true) => "+",
                _ => "",
            };
            quoted(&format!("{spec}{mark}[{help}]{values}"))
        } else if long {
            quoted(&format!("{spec}=-[{help}]:{values}"))
        } else if !short {
            quoted(&format!("{spec}[{help}]"))
        } else if a.arity() == 1 {
            quoted(&format!("{spec}-[{help}]:{values}"))
        } else {
            // Zsh waits for the later values even after a bare `-s`, so only `-sVALUE` has them.
            let bare = quoted(&format!("{spec}[{help}]"));
            let full = quoted(&format!("!{spec}-[{help}]{values}"));
            format!("{bare} {full}")
        }
    })
}

impl Spec {
    fn zsh_name(&self, cmd: usize) -> String {
        let name = function(&self.cmds[0].name);
        if cmd == 0 {
            name
        } else {
            format!("{name}_{cmd}")
        }
    }

    fn zsh_command(&self, cmd: usize) -> String {
        let kids: Vec<usize> = self.children(cmd).collect();
        let positionals = self.chain_positionals(cmd);
        let mut out = format!("{}() {{\n", self.zsh_name(cmd));
        if !kids.is_empty() {
            out += "    local curcontext=\"$curcontext\" state line\n";
            out += "    local -a commands\n    commands=(\n";
            for k in &kids {
                let c = &self.cmds[*k];
                for name in std::iter::once(&c.name).chain(&c.aliases) {
                    let entry = format!("{}:{}", description(name), first_line(&c.help));
                    out += &format!("        {}\n", quoted(&entry));
                }
            }
            out += "    )\n";
        }

        let args = self.chain_args(cmd);
        let named = args.iter().filter(|a| !a.is_positional());
        let mut specs: Vec<String> = named.map(|a| option(a)).collect();
        let help = self.builtin_words(cmd, "h", "help");
        if !help.is_empty() {
            specs.push(flags(&help, false, "Print help"));
        }
        if cmd == 0 && !self.version.is_empty() {
            let version = self.builtin_words(cmd, "V", "version");
            if !version.is_empty() {
                specs.push(flags(&version, false, "Print version"));
            }
        }
        if !kids.is_empty() {
            specs.push("'1:command:->command'".into());
        }
        if !kids.is_empty() || positionals.is_empty() {
            specs.push("'*::arg:->args'".into());
        } else {
            specs.extend(operands(&positionals, 1));
        }
        out += "    _arguments -C \\\n        ";
        out += &specs.join(" \\\n        ");
        out.push('\n');
        if !kids.is_empty() {
            out += &self.zsh_children(cmd, &kids, &positionals);
        }
        out + "}\n"
    }

    fn zsh_children(&self, cmd: usize, kids: &[usize], positionals: &[&Arg]) -> String {
        let label = quoted(&format!("{} command", self.full_name(cmd)));
        let mut out = String::from("    case $state in\n        command)\n");
        out += &format!("            _describe -t commands {label} commands\n");
        if let Some(first) = positionals.first() {
            match Hint::of(first) {
                Hint::Words(words) => {
                    let words = words
                        .iter()
                        .map(|w| format!(" {}", quoted(&description(w))));
                    let words: String = words.collect();
                    let name = quoted(value_name(first));
                    out += "            local -a pos_words\n";
                    out += &format!("            pos_words=({words} )\n");
                    out += &format!("            _describe -t arguments {name} pos_words\n");
                }
                Hint::Dirs => out += "            _files -/\n",
                Hint::Files => out += "            _files\n",
                Hint::Auto | Hint::Nothing => {}
            }
        }
        out += "            ;;\n        args)\n            case $words[1] in\n";
        for k in kids {
            let c = &self.cmds[*k];
            let names = std::iter::once(&c.name).chain(&c.aliases);
            let names: Vec<String> = names.map(|n| quoted(n)).collect();
            out += &format!(
                "                {})\n                    {}\n                    ;;\n",
                names.join("|"),
                self.zsh_name(*k)
            );
        }
        let rest = match positionals {
            [] => Vec::new(),
            [first, ..] if is_many(first) => vec![operand(first, 0)],
            [_, rest @ ..] => operands(rest, 1),
        };
        if !rest.is_empty() {
            let rest = rest.join(" ");
            out += &format!(
                "                *)\n                    _arguments {rest}\n                    ;;\n"
            );
        }
        out + "            esac\n            ;;\n    esac\n"
    }

    pub(super) fn zsh(&self) -> String {
        let name = comment(&self.cmds[0].name);
        let commands: String = self.named_commands().map(|c| self.zsh_command(c)).collect();
        let function = self.zsh_name(0);
        format!(
            "#compdef {name}\n# zsh completion for {name} -- generated by std.cli; edit the spec, not this file.\n{commands}{function} \"$@\"\n"
        )
    }
}
