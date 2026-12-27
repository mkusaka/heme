//! `std/cli/complete/bash.blood`.
use crate::*;

/// The bash statements that fill `COMPREPLY` with every word in `words` that starts with the typed
/// prefix `$cur`, at `indent`. Each word is a single-quoted literal in a `for` list, never a
/// `compgen -W` list: compgen re-expands its words, so a `$(...)` in an accepted value would run
/// on TAB, and a space inside a word would split it.
pub(crate) fn bash_fill_at(words: &Vec<Str>, indent: &str) -> Str {
    let mut out: Str = rt::owned(&indent);
    out.push_str("COMPREPLY=()\n");
    out.push_str(indent);
    out.push_str("for cand in");
    for w in words.iter() {
        out.push_str(&rt::text(&[&" ", &cmpl_squote(w)]));
    }
    out.push_str("; do\n");
    out.push_str(indent);
    out.push_str("    [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n");
    out.push_str(indent);
    out.push_str("done\n");
    out
}

/// [[cli.bash_fill_at]] at the indent of a `case "$path"` arm body.
pub(crate) fn bash_fill(words: &Vec<Str>) -> Str {
    bash_fill_at(words, "            ")
}

/// The `COMPREPLY` line that fills file (`-f`) or directory (`-d`) names under `$cur`.
/// One line per name through `while read`, never `mapfile`: macOS ships bash 3.2, which has no
/// `mapfile`, so that form silently completed nothing there. Reading a line at a time also keeps
/// a name with a space in it whole, and `read -r` leaves a glob character as written instead of
/// expanding it against the directory.
pub(crate) fn bash_compgen(mode: &str) -> Str {
    let out: Str = rt::text(&[
        &"            while IFS= read -r cand; do COMPREPLY+=( \"$cand\" ); done < <(compgen ",
        &mode,
        &" -- \"$cur\")\n",
    ]);
    out
}

/// The bash `case "$opt"` arm for one option using its unshadowed `pats`:
/// `'--depth'|'-d')` then its `COMPREPLY` lines, `return 0 ;;`. Each spelling is single-quoted
/// because a `case` pattern is expanded (a `$(...)` in a long name would run).
pub(crate) fn bash_value_arm(a: &Arg, pats: &Vec<Str>) -> Str {
    let h: ArgHint = cmpl_hint(a);
    let mut out: Str = Str::lit("        ");
    for i in 0..pats.len() as u64 {
        if i > 0 {
            out.push_str("|");
        }
        out.push_str(&cmpl_squote(&pats[i as usize]));
    }
    out.push_str(")\n");
    if matches!(h.kind, CompleteKind::Words) {
        out.push_str(&bash_fill(&h.words));
    } else if matches!(h.kind, CompleteKind::Dirs) {
        out.push_str(&bash_compgen("-d"));
    } else if matches!(h.kind, CompleteKind::None) {
        out.push_str("            COMPREPLY=()\n");
    } else {
        out.push_str(&bash_compgen("-f"));
    }
    out.push_str("            return 0\n");
    out.push_str("            ;;\n");
    out
}

/// Emit the bash option-skip case arms for command `cmd` inside the word-walk loop, so a value
/// consumed by a value-taking option (like `--label read`) is never mistaken for a subcommand.
pub(crate) fn bash_skip_arm(s: &Spec, cmd: u64, prog: &str) -> Str {
    let active_list: Vec<ActiveOption> = cmpl_cmd_options(s, cmd);
    let mut body: Str = Str::new();
    for entry in active_list.iter() {
        let a = &s.args[entry.arg as usize];
        let arity: u64 = cmpl_option_arity(a);
        if arity == 0 || entry.spellings.is_empty() {
            continue;
        }
        body.push_str("                ");
        for i in 0..entry.spellings.len() as u64 {
            if i > 0 {
                body.push_str("|");
            }
            body.push_str(&cmpl_squote(&entry.spellings[i as usize]));
        }
        body.push_str(&rt::text(&[
            &") skip=",
            &arity,
            &"; opt=\"$w\"; continue ;;\n",
        ]));
    }
    if body.is_empty() {
        return Str::new();
    }
    let pat_own__;
    let pat: &str = if cmd == 0 {
        "\"\""
    } else {
        pat_own__ = cmpl_squote(&cmpl_relative(prog, &cmd_path(s, cmd)));
        &*pat_own__
    };
    let mut out: Str = rt::text(&[&"            ", &pat, &")\n"]);
    out.push_str("                case \"$w\" in\n");
    out.push_str(&body);
    out.push_str("                esac\n");
    out.push_str("                ;;\n");
    out
}

/// Appends single-quoted candidate words matching `$cur` to `COMPREPLY` without clearing it.
pub(crate) fn bash_append_words(words: &Vec<Str>, indent: &str) -> Str {
    let mut out: Str = rt::owned(&indent);
    out.push_str("for cand in");
    for w in words.iter() {
        out.push_str(&rt::text(&[&" ", &cmpl_squote(w)]));
    }
    out.push_str("; do\n");
    out.push_str(indent);
    out.push_str("    [[ \"$cand\" == \"$cur\"* ]] && COMPREPLY+=( \"$cand\" )\n");
    out.push_str(indent);
    out.push_str("done\n");
    out
}

/// Whether `hint` produces explicit bash completion candidates (rather than `Auto` or `None`).
pub(crate) fn bash_hint_emits(hint: &ArgHint) -> bool {
    matches!(hint.kind, CompleteKind::Words)
        || matches!(hint.kind, CompleteKind::Dirs)
        || matches!(hint.kind, CompleteKind::Files)
}

/// Whether any positional in `s` carries an explicit value hint (`Words`, `Dirs`, or `Files`).
pub(crate) fn bash_has_pos_hints(s: &Spec) -> bool {
    for a in s.args.iter() {
        if matches!(a.form, ArgForm::Positional) && bash_hint_emits(&cmpl_hint(a)) {
            return true;
        }
    }
    false
}

/// Positional hint dispatch for `cmd` (empty when no positional carries `Words`, `Dirs`, or
/// `Files`). Earlier `Auto`/`None` slots still emit empty arms so a trailing `Kind.Many` `*` arm
/// does not claim them.
pub(crate) fn bash_pos_case(s: &Spec, cmd: u64) -> Str {
    let pos_args: Vec<u64> = cmpl_cmd_positionals(s, cmd);
    let any_hint: bool = 'find_7: {
        for &idx in pos_args.iter() {
            if bash_hint_emits(&cmpl_hint(&s.args[idx as usize])) {
                break 'find_7 true;
            }
        }
        false
    };
    if !any_hint {
        return Str::new();
    }
    let mut body: Str = Str::new();
    for pi in 0..pos_args.len() as u64 {
        let a = &s.args[pos_args[pi as usize] as usize];
        let is_many: bool = matches!(a.kind, Kind::Many);
        let label_own__;
        let label: &str = if is_many {
            "*"
        } else {
            label_own__ = rt::text(&[&pi]);
            &*label_own__
        };
        let h: ArgHint = cmpl_hint(a);
        if matches!(h.kind, CompleteKind::Words) {
            body.push_str(&rt::text(&[&"                ", &label, &")\n"]));
            body.push_str(&bash_append_words(&h.words, "                    "));
            body.push_str("                    ;;\n");
        } else if matches!(h.kind, CompleteKind::Dirs) {
            body.push_str(&rt::text(&[&"                ", &label, &")\n"]));
            body.push_str("                    while IFS= read -r cand; do COMPREPLY+=( \"$cand\" ); done < <(compgen -d -- \"$cur\")\n");
            body.push_str("                    ;;\n");
        } else if matches!(h.kind, CompleteKind::Files) {
            body.push_str(&rt::text(&[&"                ", &label, &")\n"]));
            body.push_str("                    while IFS= read -r cand; do COMPREPLY+=( \"$cand\" ); done < <(compgen -f -- \"$cur\")\n");
            body.push_str("                    ;;\n");
        } else {
            body.push_str(&rt::text(&[&"                ", &label, &") ;;\n"]));
        }
        if is_many {
            break;
        }
    }
    let mut out: Str = Str::lit("        if (( seen_dd )) || [[ \"$cur\" != -* ]]; then\n");
    out.push_str("            case \"$pos\" in\n");
    out.push_str(&body);
    out.push_str("            esac\n");
    out.push_str("        fi\n");
    out
}

/// Emit the bash `case "$path"` arm body for command `cmd`: scoped option-value hints (when the
/// preceding word opened a value-taking option on `cmd`, an ancestor, or `cmd`'s default action),
/// `cmd`'s own flags/aliases/subcommands, and any positional value hints.
pub(crate) fn bash_cmd_arm(s: &Spec, cmd: u64, has_pos_hints: bool) -> Str {
    let mut out: Str = Str::new();
    let active_list: Vec<ActiveOption> = cmpl_cmd_options(s, cmd);
    let mut arms: Str = Str::new();
    for entry in active_list.iter() {
        let a = &s.args[entry.arg as usize];
        if cmpl_option_arity(a) > 0 && !entry.spellings.is_empty() {
            arms.push_str(&bash_value_arm(a, &entry.spellings));
        }
    }
    if !arms.is_empty() {
        if has_pos_hints {
            out.push_str("        if (( !seen_dd && skip > 0 )); then\n");
        } else {
            out.push_str("        if (( skip > 0 )); then\n");
        }
        out.push_str("        case \"$opt\" in\n");
        out.push_str(&arms);
        out.push_str("        esac\n");
        out.push_str("        fi\n");
    }
    let words: Vec<Str> = complete_words(s, at_cmd(cmd));
    if has_pos_hints {
        out.push_str("        if (( !seen_dd )); then\n");
        out.push_str(&bash_fill(&words));
        out.push_str("        fi\n");
        out.push_str(&bash_pos_case(s, cmd));
    } else {
        out.push_str(&bash_fill(&words));
    }
    out.push_str("            ;;\n");
    out
}

/// Whether the bash script may register `-o default`: only when no declaration anywhere in the
/// spec, positional or option, asks for `complete: none`. That hint means the shell offers
/// nothing, and bash's fallback hands back file names anyway, so a spec with one registers the
/// function without it. An option's arm answers `--out <TAB>` with an empty list, but
/// `--out=<TAB>` never reaches that arm, and the fallback would then complete a value the spec
/// ruled out.
pub(crate) fn bash_default_ok(s: &Spec) -> bool {
    for a in s.args.iter() {
        if a.complete == "none" {
            return false;
        }
    }
    true
}

/// The self-contained bash script for `s`.
pub(crate) fn bash_script(s: &Spec) -> Str {
    let prog = &s.cmds[0].name;
    let fn_name: Str = cmpl_ident(prog);
    let has_pos_hints: bool = bash_has_pos_hints(s);
    let mut out: Str = rt::text(&[
        &"# bash completion for ",
        &cmpl_comment(prog),
        &" -- generated by std.cli; edit the spec, not this file.\n",
    ]);
    out.push_str(&rt::text(&[&fn_name, &"() {\n"]));
    if has_pos_hints {
        out.push_str("    local cur prev path w cand skip opt seen_dd pos prev_path\n");
    } else {
        out.push_str("    local cur prev path w cand skip opt seen_dd\n");
    }
    out.push_str("    cur=\"${COMP_WORDS[COMP_CWORD]}\"\n");
    out.push_str("    prev=\"${COMP_WORDS[COMP_CWORD-1]}\"\n");
    out.push_str("    path=\"\"\n");
    out.push_str("    skip=0\n");
    out.push_str("    opt=\"\"\n");
    out.push_str("    seen_dd=0\n");
    if has_pos_hints {
        out.push_str("    pos=0\n");
    }
    let mut skip_arms: Str = Str::new();
    for i in 0..s.cmds.len() as u64 {
        if !s.cmds[i as usize].is_default {
            skip_arms.push_str(&bash_skip_arm(s, i, prog));
        }
    }
    out.push_str("    for w in \"${COMP_WORDS[@]:1:$((COMP_CWORD - 1))}\"; do\n");
    if has_pos_hints {
        out.push_str("        if (( seen_dd )); then\n");
        out.push_str("            pos=$((pos + 1))\n");
        out.push_str("            continue\n");
        out.push_str("        fi\n");
    }
    out.push_str("        if (( skip > 0 )); then\n");
    out.push_str("            skip=$((skip - 1))\n");
    out.push_str("            (( skip == 0 )) && opt=\"\"\n");
    out.push_str("            continue\n");
    out.push_str("        fi\n");
    out.push_str("        if [[ \"$w\" == \"--\" ]]; then\n");
    out.push_str("            seen_dd=1\n");
    if has_pos_hints {
        out.push_str("            continue\n");
    } else {
        out.push_str("            break\n");
    }
    out.push_str("        fi\n");
    if !skip_arms.is_empty() {
        out.push_str("        case \"$path\" in\n");
        out.push_str(&skip_arms);
        out.push_str("        esac\n");
    }
    if has_pos_hints {
        out.push_str("        prev_path=\"$path\"\n");
    }
    out.push_str("        case \"${path:+$path }$w\" in\n");
    let paths: Vec<Str> = cmpl_paths(s);
    if !paths.is_empty() {
        out.push_str("            ");
        for i in 0..paths.len() as u64 {
            if i > 0 {
                out.push_str("|");
            }
            let rel: Str = cmpl_relative(prog, &paths[i as usize]);
            out.push_str(&cmpl_squote(&rel));
        }
        out.push_str(") path=\"${path:+$path }$w\" ;;\n");
    }
    let alias_paths: Vec<(Str, Str)> = cmpl_alias_paths(s, prog);
    for pair in alias_paths.iter() {
        let (ap, canon) = pair;
        out.push_str(&rt::text(&[
            &"            ",
            &cmpl_squote(ap),
            &") path=",
            &cmpl_squote(canon),
            &" ;;\n",
        ]));
    }
    out.push_str("        esac\n");
    if has_pos_hints {
        out.push_str("        if [[ \"$path\" != \"$prev_path\" ]]; then\n");
        out.push_str("            pos=0\n");
        out.push_str("        elif [[ \"$w\" != -* ]]; then\n");
        out.push_str("            pos=$((pos + 1))\n");
        out.push_str("        fi\n");
    }
    out.push_str("    done\n");
    if has_pos_hints {
        out.push_str("    if (( seen_dd )); then\n");
        out.push_str("        COMPREPLY=()\n");
        out.push_str("    fi\n");
    } else {
        out.push_str("    if (( seen_dd )); then\n");
        out.push_str("        COMPREPLY=()\n");
        out.push_str("        return 0\n");
        out.push_str("    fi\n");
    }
    out.push_str("    case \"$path\" in\n");
    out.push_str("        \"\")\n");
    out.push_str(&bash_cmd_arm(s, 0, has_pos_hints));
    for i in 1..s.cmds.len() as u64 {
        if !s.cmds[i as usize].is_default {
            let arm: Str = cmpl_relative(prog, &cmd_path(s, i));
            out.push_str(&rt::text(&[&"        ", &cmpl_squote(&arm), &")\n"]));
            out.push_str(&bash_cmd_arm(s, i, has_pos_hints));
        }
    }
    out.push_str("    esac\n");
    out.push_str("}\n");
    if bash_default_ok(s) {
        out.push_str(&rt::text(&[
            &"complete -o default -F ",
            &fn_name,
            &" ",
            &cmpl_squote(prog),
            &"\n",
        ]));
    } else {
        out.push_str(&rt::text(&[
            &"complete -F ",
            &fn_name,
            &" ",
            &cmpl_squote(prog),
            &"\n",
        ]));
    }
    out
}
