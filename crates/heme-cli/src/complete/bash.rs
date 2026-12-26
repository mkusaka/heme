//! The bash script: one function that walks over the words before the cursor. It works with the
//! bash 3.2 of macOS, so it has no `mapfile`, and it never evaluates a word of the spec.
use super::{Hint, comment, function, is_many, quoted, value_words};
use crate::spec::{Arg, CmdId, Spec};

fn alternatives(words: &[String]) -> String {
    let words: Vec<String> = words.iter().map(|w| quoted(w)).collect();
    words.join("|")
}

/// Adds the words that start with what is typed.
fn offer(words: &[String], indent: &str) -> String {
    let list: String = words.iter().map(|w| format!(" {}", quoted(w))).collect();
    format!(
        "{indent}for cand in{list}; do\n\
         {indent}    [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n\
         {indent}done\n"
    )
}
fn offer_only(words: &[String]) -> String {
    let indent = " ".repeat(12);
    format!("{indent}COMPREPLY=()\n{}", offer(words, &indent))
}
/// Adds files (`-f`) or directories (`-d`).
fn offer_names(mode: &str, indent: &str) -> String {
    format!(
        "{indent}while IFS= read -r cand; do COMPREPLY+=( \"$cand\" ); done \
         < <(compgen {mode} -- \"$cur\")\n"
    )
}

/// Completes the value of an option.
fn value_arm(a: &Arg, names: &[String]) -> String {
    let indent = " ".repeat(12);
    let body = match Hint::of(a) {
        Hint::Words(words) => offer_only(&words),
        Hint::Dirs => offer_names("-d", &indent),
        Hint::Nothing => format!("{indent}COMPREPLY=()\n"),
        Hint::Auto | Hint::Files => offer_names("-f", &indent),
    };
    let names = alternatives(names);
    format!("        {names})\n{body}{indent}return 0\n{indent};;\n")
}

fn has_hint(a: &Arg) -> bool {
    a.is_positional() && matches!(Hint::of(a), Hint::Words(_) | Hint::Dirs | Hint::Files)
}

impl Spec {
    /// Steps over the values of options, so that none is taken for a subcommand.
    fn bash_skip(&self, cmd: usize) -> String {
        let mut body = String::new();
        for (a, names) in self.active_options(cmd) {
            let n = value_words(a);
            if n > 0 {
                let names = alternatives(&names);
                body += &format!("                {names}) skip={n}; opt=\"$w\"; continue ;;\n");
            }
        }
        if body.is_empty() {
            return body;
        }
        let path = if cmd == 0 {
            "\"\"".into()
        } else {
            quoted(&self.relative(cmd))
        };
        format!(
            "            {path})\n                case \"$w\" in\n{body}                esac\n                ;;\n"
        )
    }

    /// Completes operands by their position.
    fn bash_operands(&self, cmd: usize) -> String {
        let args = self.chain_positionals(cmd);
        if !args.iter().any(|a| has_hint(a)) {
            return String::new();
        }
        let indent = " ".repeat(20);
        let mut body = String::new();
        for (i, a) in args.iter().enumerate() {
            let label = if is_many(a) {
                "*".into()
            } else {
                i.to_string()
            };
            let action = match Hint::of(a) {
                Hint::Words(words) => offer(&words, &indent),
                Hint::Dirs => offer_names("-d", &indent),
                Hint::Files => offer_names("-f", &indent),
                Hint::Auto | Hint::Nothing => {
                    body += &format!("                {label}) ;;\n");
                    if is_many(a) {
                        break;
                    }
                    continue;
                }
            };
            body += &format!("                {label})\n{action}{indent};;\n");
            if is_many(a) {
                break;
            }
        }
        format!(
            "        if (( seen_dd )) || [[ \"$cur\" != -* ]]; then\n            case \"$pos\" in\n{body}            esac\n        fi\n"
        )
    }

    fn bash_command(&self, cmd: usize, operands: bool) -> String {
        let options = self.active_options(cmd);
        let options = options.iter().filter(|(a, _)| value_words(a) > 0);
        let arms: String = options.map(|(a, names)| value_arm(a, names)).collect();
        let mut out = String::new();
        if !arms.is_empty() {
            let when = if operands {
                "!seen_dd && skip > 0"
            } else {
                "skip > 0"
            };
            out += &format!(
                "        if (( {when} )); then\n        case \"$opt\" in\n{arms}        esac\n        fi\n"
            );
        }
        let words = offer_only(&self.complete_words(CmdId(cmd)));
        if operands {
            out += &format!("        if (( !seen_dd )); then\n{words}        fi\n");
            out += &self.bash_operands(cmd);
        } else {
            out += &words;
        }
        out + "            ;;\n"
    }

    pub(super) fn bash(&self) -> String {
        let name = &self.cmds[0].name;
        let function = function(name);
        // Only a program with hints for its operands has to count them.
        let operands = self.args.iter().any(has_hint);
        let when = |text: &'static str| if operands { text } else { "" };
        let skips: String = self.named_commands().map(|c| self.bash_skip(c)).collect();
        let skips = if skips.is_empty() {
            skips
        } else {
            format!("        case \"$path\" in\n{skips}        esac\n")
        };
        let mut paths = String::new();
        let names: Vec<String> = self
            .named_commands()
            .skip(1)
            .map(|c| self.relative(c))
            .collect();
        if !names.is_empty() {
            let names = alternatives(&names);
            paths += &format!("            {names}) path=\"${{path:+$path }}$w\" ;;\n");
        }
        for c in self.named_commands().skip(1) {
            let parent = self.cmds[c].parent;
            let above = if parent == 0 {
                String::new()
            } else {
                self.relative(parent) + " "
            };
            for alias in &self.cmds[c].aliases {
                let typed = quoted(&format!("{above}{alias}"));
                paths += &format!(
                    "            {typed}) path={} ;;\n",
                    quoted(&self.relative(c))
                );
            }
        }
        let mut commands = String::new();
        for c in self.named_commands() {
            let path = if c == 0 {
                "\"\"".into()
            } else {
                quoted(&self.relative(c))
            };
            commands += &format!("        {path})\n{}", self.bash_command(c, operands));
        }

        let mut out = format!(
            "# bash completion for {} -- generated by std.cli; edit the spec, not this file.\n",
            comment(name)
        );
        out += &format!("{function}() {{\n");
        out += "    local cur prev path w cand skip opt seen_dd";
        out += when(" pos prev_path");
        out += "\n    cur=\"${COMP_WORDS[COMP_CWORD]}\"\n";
        out += "    prev=\"${COMP_WORDS[COMP_CWORD-1]}\"\n";
        out += "    path=\"\"\n    skip=0\n    opt=\"\"\n    seen_dd=0\n";
        out += when("    pos=0\n");
        out += "    for w in \"${COMP_WORDS[@]:1:$((COMP_CWORD - 1))}\"; do\n";
        out += when(
            "        if (( seen_dd )); then\n            pos=$((pos + 1))\n            continue\n        fi\n",
        );
        out += "        if (( skip > 0 )); then\n            skip=$((skip - 1))\n";
        out += "            (( skip == 0 )) && opt=\"\"\n            continue\n        fi\n";
        out += "        if [[ \"$w\" == \"--\" ]]; then\n            seen_dd=1\n";
        out += if operands {
            "            continue\n"
        } else {
            "            break\n"
        };
        out += "        fi\n";
        out += &skips;
        out += when("        prev_path=\"$path\"\n");
        out += "        case \"${path:+$path }$w\" in\n";
        out += &paths;
        out += "        esac\n";
        out += when(
            "        if [[ \"$path\" != \"$prev_path\" ]]; then\n            pos=0\n        elif [[ \"$w\" != -* ]]; then\n            pos=$((pos + 1))\n        fi\n",
        );
        out += "    done\n    if (( seen_dd )); then\n        COMPREPLY=()\n";
        if !operands {
            out += "        return 0\n";
        }
        out += "    fi\n    case \"$path\" in\n";
        out += &commands;
        out += "    esac\n}\n";
        // The default of bash offers files even where the spec wants nothing.
        let default = if self.args.iter().any(|a| a.a.complete == "none") {
            ""
        } else {
            "-o default "
        };
        out + &format!("complete {default}-F {function} {}\n", quoted(name))
    }
}
