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

/// Whether any emitted bash completion arm calls the shared file/directory helper.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BashFileHelper {
    Unused,
    Used,
}

/// Appends the bash 5.3+ open-double-quote guard for [[cli.bash_compgen_helper]]: bash 5.3 leaves
/// `$` and `` ` `` unescaped when completing inside an open double quote, so abort the batch.
pub(crate) fn bash_compgen_dq_guard() -> Str {
    Str::from(
        r#"    if (( !_drop && _meta && (BASH_VERSINFO[0] > 5 \
        || (BASH_VERSINFO[0] == 5 && BASH_VERSINFO[1] >= 3)) )); then
        local +ilu _src _q="" _ch
        _src="$cur"
        if [[ -n "${COMP_LINE-}" ]]; then
            _src="${COMP_LINE:0:${COMP_POINT:-${#COMP_LINE}}}"
        fi
        for (( _i = 0; _i < ${#_src}; _i++ )); do
            _ch="${_src:_i:1}"
            if [[ "$_q" == "'" ]]; then
                if [[ "$_ch" == "'" ]]; then _q=""; fi
            elif [[ "$_ch" == '\' ]]; then
                _i=$((_i + 1))
            elif [[ "$_q" == '$' ]]; then
                if [[ "$_ch" == "'" ]]; then _q=""; fi
            elif [[ -z "$_q" ]]; then
                if [[ "$_ch" == '$' && "${_src:_i+1:1}" == "'" ]]; then
                    _q='$'; _i=$((_i + 1))
                elif [[ "$_ch" == '"' || "$_ch" == "'" ]]; then
                    _q="$_ch"
                fi
            elif [[ "$_ch" == '"' ]]; then
                _q=""
            fi
        done
        if [[ "$_q" == '"' ]]; then _drop=1; fi
    fi
"#,
    )
}

/// Appends the bash 4+ ambiguous common-prefix guard for [[cli.bash_compgen_helper]]: bash 5
/// leaves `$` and `` ` `` unquoted when the longest common prefix of multiple matches does not
/// exist on disk (including under `completion-ignore-case` and `menu-complete`), so abort those
/// batches. Also aborts multi-match `$`/`` ` `` batches whenever `FIGNORE` holds a non-empty
/// suffix rather than mirroring bash's `FIGNORE` parser (which runs after `compgen`).
pub(crate) fn bash_compgen_lcp_guard() -> Str {
    Str::from(
        r#"    if (( !_drop && _meta && BASH_VERSINFO[0] >= 4 && ${#_files[@]} > 0 )); then
        local -a +ilu _all=()
        if [[ -n "${COMPREPLY[@]+x}" ]]; then
            _all=( "${COMPREPLY[@]}" "${_files[@]}" )
        else
            _all=( "${_files[@]}" )
        fi
        if (( ${#_all[@]} > 1 )) \
            && [[ -n "${FIGNORE-}" && -n "${FIGNORE//:/}" ]]; then
            _drop=1
        elif (( ${#_all[@]} > 1 )); then
            local +ilu _lcp _lcp_lo _cand_lo _exact=1 _lcp_path
            _lcp="${_all[0]}"
            _lcp_lo="${_lcp,,}"
            for _seen in "${_all[@]:1}"; do
                _cand_lo="${_seen,,}"
                if (( ${#_lcp_lo} > ${#_cand_lo} )); then
                    _lcp_lo="${_lcp_lo:0:${#_cand_lo}}"
                fi
                while [[ -n "$_lcp_lo" ]] \
                    && [ "${_cand_lo:0:${#_lcp_lo}}" != "$_lcp_lo" ]; do
                    _lcp_lo="${_lcp_lo%?}"
                done
                if [[ -z "$_lcp_lo" ]]; then break; fi
            done
            if [[ "$_lcp_lo" == *'$'* || "$_lcp_lo" == *'`'* ]]; then
                _lcp="${_lcp:0:${#_lcp_lo}}"
                for _seen in "${_all[@]:1}"; do
                    if [ "${_seen:0:${#_lcp}}" != "$_lcp" ]; then
                        _exact=0; break
                    fi
                done
                _lcp_path="$_lcp"
                if [[ "$_lcp_path" == "~/"* && -n "${HOME-}" ]]; then
                    _lcp_path="${HOME%/}/${_lcp_path#\~/}"
                fi
                if (( !_exact )) || [[ ! -e "$_lcp_path" ]]; then
                    _drop=1
                fi
            fi
        fi
    fi
"#,
    )
}

/// Keeps bash 4+ `-o default` intact for `-f` batches dropped solely because `compgen` returned
/// unexpanded non-`~/` tilde-prefixed paths (`_drop == 2`, such as `~+/p`, `~-/p`, or `~user/p`),
/// provided `cur` starts with an unquoted `~` and contains no `$` or `` ` ``, every raw line
/// shares the typed directory prefix (stripping only `"` and empty `''`), its basename contains no
/// `/`, `$`, or `` ` ``, and `eq_pfx` is empty. `$`-prefixed paths are never deferred because
/// completion-function locals and `$1`/`$2` shadow caller variables during `compgen`.
pub(crate) fn bash_compgen_default_guard() -> Str {
    // On POSIX, a filename cannot contain `/`, so checking that every raw line starts with `_cdir`
    // (which ends in `/`) also rejects newline-split fragments. Neither `$fn_name` nor
    // `${fn_name}_files` shadows `HOME`, `PWD`, or `OLDPWD`.
    Str::from(
        r#"    if (( _drop == 2 && BASH_VERSINFO[0] >= 4 )) \
        && [ "$1" = "-f" ] && [[ -z "${eq_pfx-}" ]] \
        && [[ "$cur" == "~"*/* && "$_cdir" == "~"*/* \
        && "$_cdir" != "~/"* && "$cur" != *'$'* \
        && "$cur" != *'`'* ]]; then
        local +ilu _tail
        _keep_def=1
        for cand in "${_raw[@]}"; do
            if [ "${cand:0:${#_cdir}}" != "$_cdir" ]; then
                _keep_def=0; break
            fi
            _tail="${cand:${#_cdir}}"
            if [[ "$_tail" == */* || "$_tail" == *'$'* \
                || "$_tail" == *'`'* ]]; then
                _keep_def=0; break
            fi
        done
    fi
"#,
    )
}

/// The shared `${fn_name}_files` helper function, emitted once per script when at least one arm
/// calls [[cli.bash_compgen_call]]. Takes `-f` or `-d` as `$1` and the current word as `$2`,
/// enabling readline filename quoting on bash 4+ and rejecting broken `compgen` batches.
pub(crate) fn bash_compgen_helper(fn_name: &str) -> Str {
    // One line per name through `while read`, never `mapfile`: macOS ships bash 3.2, which lacks
    // `mapfile` and `compopt` (it gets `-o filenames` at `complete` registration instead).
    // Because `compgen` splits on newlines, validate the whole batch before appending: dropping a
    // single line could promote a later newline fragment to a unique match or lengthen the common
    // prefix of remaining matches. Bash 5 leaves `$` and backticks unquoted under `-o filenames`
    // when `stat` fails (missing fragments, dangling symlinks, nonexistent common prefixes) and on
    // `~/` or `$VAR/` entries, so resolve `~/` batches containing `$`/`` ` `` and matching `$VAR/`
    // prefixes without `eval`, and defer other unexpanded `~` `-f` prefixes (without `$`/`` ` ``)
    // with plain basenames (`_drop=2`) to `-o default`. Deduplicate against existing static
    // `COMPREPLY` words so a positional file arm only enables `-o filenames` on a distinct path.
    // On bash 4+, `builtin compopt` bypasses shadowing; `+o default` runs on unsafe aborted
    // batches, empty `-d` batches, and empty `-f` batches with `eq_pfx` or `$`/`` ` `` in `cur`,
    // and a disabled `compopt`
    // during live completion appends no raw names (though a spec registered with `-o default`
    // cannot clear bash's own default fallback without `compopt`). Read all raw lines before
    // validating so transient process-substitution descriptors (such as `/proc/self/fd/N` on
    // Linux) are closed before `-e` runs, and clear inherited `-i`/`-l`/`-u` attributes so
    // `localvar_inherit` cannot evaluate or case-fold filename assignments.
    let mut out = rt::text(&[&fn_name, &"_files() {\n"]);
    out.push_str(
        r#"    local -a +i _raw=() _files=()
    local +i cur cand _drop=0 _dup _seen _path _meta=0 _tilde=0
    local +i _pfx _var _val _i _id
    if (( BASH_VERSINFO[0] >= 4 )); then
        local +lu _raw _files cur cand _seen _path _pfx _var _val _id
    fi
    cur="$2"
    _id='ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_'
    while IFS= read -r cand; do
        _raw+=( "$cand" )
    done < <(compgen "$1" -- "$cur")
"#,
    );
    // Resolve a single leading `$VAR/` (or `"$VAR/`) once before declaring `_cdir`/`_keep_def`,
    // and read `$1` directly, so no new helper locals shadow user variables during `compgen` or
    // `${!_var-}`.
    out.push_str(r#"    _pfx="${cur#\"}"
    _val=""
    if [[ "$_pfx" == '$'*/* ]]; then
        _pfx="${_pfx%%/*}/"
        _var="${_pfx#\$}"
        _var="${_var%/}"
        if [[ "$_var" == '{'*'}' ]]; then
            _var="${_var:1:$((${#_var} - 2))}"
        fi
        if [[ "$_var" == [$_id]* && "$_var" != *[!${_id}0123456789]* ]]; then
            _val="${!_var-}"
        fi
    else
        _pfx=""
    fi
    local +i _cdir _keep_def=0
    if (( BASH_VERSINFO[0] >= 4 )); then local +lu _cdir; fi
    _cdir=${cur//\"/}
    _cdir=${_cdir//\'\'/}
    if [[ "$_cdir" == */* ]]; then _cdir="${_cdir%/*}/"; else _cdir=""; fi
    for cand in ${_raw[@]+"${_raw[@]}"}; do
        _path="$cand"
        if [[ "$cand" == "~/"* && "$cur" == "~/"* ]]; then
            if [[ -z "${HOME-}" ]]; then _drop=1; break; fi
            if [[ "$_cdir" == *'$'[!/]* ]] \
                && [ "${cand:0:${#_cdir}}" = "$_cdir" ]; then
                _drop=1; break
            fi
            _path="${HOME%/}/${cand#\~/}"
            if [[ "$cand" == *'$'* || "$cand" == *'`'* ]]; then
                _tilde=1
            fi
        elif [[ "$cand" == "~"*/* ]]; then
            _drop=2; break
        elif [[ -n "$_pfx" && -n "$_val" ]] \
            && [ "${cand:0:${#_pfx}}" = "$_pfx" ] \
            && { [ "${cand:0:${#_cdir}}" != "$_cdir" ] \
                || [[ "${_cdir:${#_pfx}}" != *'$'[!/]* ]]; }; then
            _path="${_val%/}/${cand#"$_pfx"}"
            cand="$_path"
        elif [[ "$_cdir" == *'$'[!/]* ]] \
            && [ "${cand:0:${#_cdir}}" = "$_cdir" ]; then
            _drop=1; break
        fi
        if [ "$1" = "-d" ]; then
            if [[ ! -d "$_path" ]]; then _drop=1; break; fi
        elif [[ -e "$_path" ]]; then
            :
        elif [[ -L "$_path" ]]; then
            if [[ "$cand" == *'$'* || "$cand" == *'`'* ]]; then
                _drop=1; break
            fi
        else
            _drop=1; break
        fi
        if [[ "$cand" == *'$'* || "$cand" == *'`'* ]]; then
            _meta=1
        fi
        _dup=0
        if [[ -n "${COMPREPLY[@]+x}" ]]; then
            for _seen in "${COMPREPLY[@]}"; do
                if [ "$_seen" = "$cand" ]; then _dup=1; break; fi
            done
        fi
        if (( !_dup )); then _files+=( "$cand" ); fi
    done
    if (( !_drop && _tilde )); then
        for (( _i = 0; _i < ${#_files[@]}; _i++ )); do
            if [[ "${_files[_i]}" == "~/"* ]]; then
                _files[_i]="${HOME%/}/${_files[_i]#\~/}"
                if [[ ! -e "${_files[_i]}" && ( "${_files[_i]}" == *'$'* || "${_files[_i]}" == *'`'* ) ]]; then
                    _drop=1; break
                fi
            fi
        done
    fi
"#);
    // When `=` is absent from `COMP_WORDBREAKS`, the caller prepends `eq_pfx` (such as
    // `--config=`) to each `COMPREPLY` entry. Under `-o filenames`, bash `stat`s the prefixed
    // string: bash 4+ leaves `$` and `` ` `` unquoted on `stat` failure, and an unrelated directory
    // named `${eq_pfx}${cand}` would make readline append `/` to a file, so fail closed on both.
    out.push_str(
        r#"    if (( !_drop )) && [[ -n "${eq_pfx-}" ]]; then
        if (( BASH_VERSINFO[0] >= 4 )) \
            && { (( _meta )) || [[ "$eq_pfx" == *'$'* \
                || "$eq_pfx" == *'`'* ]]; }; then
            _drop=1
        else
            for _seen in ${_files[@]+"${_files[@]}"}; do
                if [[ -d "${eq_pfx}${_seen}" ]]; then _drop=1; break; fi
            done
        fi
    fi
"#,
    );
    out.push_str(&bash_compgen_dq_guard());
    out.push_str(&bash_compgen_lcp_guard());
    out.push_str(&bash_compgen_default_guard());
    out.push_str(
        r#"    if (( !_drop && ${#_files[@]} > 0 )); then
        if (( BASH_VERSINFO[0] < 4 )) \
            || builtin compopt +o default -o filenames 2>/dev/null \
            || [[ -z "${COMP_TYPE-}" ]]; then
            COMPREPLY+=( "${_files[@]}" )
        fi
    elif (( BASH_VERSINFO[0] >= 4 )) \
        && { [ "$1" = "-d" ] || (( _drop && !_keep_def )) \
            || [[ -n "${eq_pfx-}" || "$cur" == *'$'* \
            || "$cur" == *'`'* ]]; }; then
        builtin compopt +o default 2>/dev/null || :
    fi
}
"#,
    );
    out
}

/// Emits a call to `${fn_name}_files` for `mode` (`-f` or `-d`) at `indent` and records that the
/// script uses the shared helper.
pub(crate) fn bash_compgen_call(
    fn_name: &str,
    mode: &str,
    indent: &str,
    files: &mut BashFileHelper,
) -> Str {
    *files = BashFileHelper::Used;
    rt::text(&[&indent, &fn_name, &"_files ", &mode, &" \"$cur\"\n"])
}

/// The bash `case "$opt"` arm for one option using its unshadowed `pats`:
/// `'--depth'|'-d')` then its `COMPREPLY` lines, `opt_done=1 ;;`. Each spelling is single-quoted
/// because a `case` pattern is expanded (a `$(...)` in a long name would run).
pub(crate) fn bash_value_arm(
    h: &ArgHint,
    pats: &Vec<Str>,
    fn_name: &str,
    files: &mut BashFileHelper,
) -> Str {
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
        out.push_str(&bash_compgen_call(fn_name, "-d", "            ", files));
    } else if matches!(h.kind, CompleteKind::None) {
        out.push_str("            COMPREPLY=()\n");
        out.push_str("            if (( BASH_VERSINFO[0] >= 4 )); then ");
        out.push_str("builtin compopt +o default 2>/dev/null || :; fi\n");
    } else {
        out.push_str(&bash_compgen_call(fn_name, "-f", "            ", files));
    }
    out.push_str("            opt_done=1\n");
    out.push_str("            ;;\n");
    out
}

/// Joins single-quoted `pats` with `|`, appending raw pattern `suffix` after each quote.
pub(crate) fn bash_case_pats(pats: &Vec<Str>, suffix: &str) -> Str {
    let mut out = Str::new();
    for i in 0..pats.len() as u64 {
        if i > 0 {
            out.push_str("|");
        }
        out.push_str(&cmpl_squote(&pats[i as usize]));
        out.push_str(suffix);
    }
    out
}

/// Maps each word-consuming standalone spelling in `active_list` to its owning argument index.
pub(crate) fn bash_standalone_map(s: &Spec, active_list: &Vec<ActiveOption>) -> Map<Str, u64> {
    let mut out: Map<Str, u64> = rt::Map::new();
    for entry in active_list.iter() {
        if cmpl_option_arity(&s.args[entry.arg as usize]) > 0 {
            for sp in entry.spellings.iter() {
                let _ = out.insert(rt::owned(&sp), entry.arg);
            }
        }
    }
    out
}

/// Maps each inline `--name` spelling in `active_list` (with positive arity) to its owner.
pub(crate) fn bash_inline_map(s: &Spec, active_list: &Vec<ActiveOption>) -> Map<Str, u64> {
    let mut out: Map<Str, u64> = rt::Map::new();
    for entry in active_list.iter() {
        if arg_arity(&s.args[entry.arg as usize]) > 0 {
            for sp in entry.inline.iter() {
                let _ = out.insert(rt::owned(&sp), entry.arg);
            }
        }
    }
    out
}

/// Appends the inline `=value` skip arm (`'--opt'=*)`) for `longs` with declared `arity`.
/// `key_suffix` is `"="` when a different option owns the same standalone spelling.
pub(crate) fn bash_push_eq_skip(body: &mut Str, longs: &Vec<Str>, arity: u64, key_suffix: &str) {
    let ep = bash_case_pats(longs, "=*");
    body.push_str(&rt::text(&[&"                ", &ep, &") "]));
    if arity > 1 {
        body.push_str(&rt::text(&[
            &"skip=",
            &(arity - 1),
            &"; opt=\"${w%%=*}",
            &key_suffix,
            &"\"; ",
        ]));
    }
    body.push_str("continue ;;\n");
}

/// Emit the bash option-skip case arms for command `cmd` inside the word-walk loop, so a value
/// consumed by a value-taking option (like `--label read` or `--label=read`) is never mistaken for
/// a subcommand or positional.
pub(crate) fn bash_skip_arm(s: &Spec, cmd: u64, prog: &str) -> Str {
    let active_list = cmpl_cmd_options(s, cmd);
    let standalone = bash_standalone_map(s, &active_list);
    let inline_owners = bash_inline_map(s, &active_list);
    let mut body = Str::new();
    let pad = "                ";
    for entry in active_list.iter() {
        let a = &s.args[entry.arg as usize];
        let arity = cmpl_option_arity(a);
        let full_arity = arg_arity(a);
        if arity > 0 {
            let mut same_eq: Vec<Str> = Vec::new();
            let mut no_eq: Vec<Str> = Vec::new();
            for sp in entry.spellings.iter() {
                match inline_owners.get_cloned(sp) {
                    Some(owner) => {
                        if owner == entry.arg {
                            same_eq.push(rt::owned(&sp));
                        } else {
                            let other_n = arg_arity(&s.args[owner as usize]);
                            let pat = cmpl_squote(sp);
                            body.push_str(&rt::text(&[
                                &pad,
                                &pat,
                                &") skip=",
                                &arity,
                                &"; opt=\"$w\"; eq_ok=2; ",
                            ]));
                            body.push_str(&rt::text(&[
                                &"opt_eq=\"${w}=\"; opt_eq_n=",
                                &other_n,
                                &"; continue ;;\n",
                            ]));
                        }
                    }
                    None => no_eq.push(rt::owned(&sp)),
                }
            }
            if !same_eq.is_empty() {
                let lp = bash_case_pats(&same_eq, "");
                body.push_str(&rt::text(&[
                    &pad,
                    &lp,
                    &") skip=",
                    &arity,
                    &"; opt=\"$w\"; eq_ok=1; continue ;;\n",
                ]));
            }
            if !no_eq.is_empty() {
                let op = bash_case_pats(&no_eq, "");
                body.push_str(&rt::text(&[
                    &pad,
                    &op,
                    &") skip=",
                    &arity,
                    &"; opt=\"$w\"; eq_ok=2; continue ;;\n",
                ]));
            }
        }
        if full_arity > 0 && !entry.inline.is_empty() {
            let mut eq_same: Vec<Str> = Vec::new();
            let mut eq_split: Vec<Str> = Vec::new();
            let mut eq_only: Vec<Str> = Vec::new();
            for sp in entry.inline.iter() {
                match standalone.get_cloned(sp) {
                    Some(owner) => {
                        if owner == entry.arg {
                            eq_same.push(rt::owned(&sp));
                        } else {
                            eq_split.push(rt::owned(&sp));
                        }
                    }
                    None => {
                        eq_same.push(rt::owned(&sp));
                        eq_only.push(rt::owned(&sp));
                    }
                }
            }
            if !eq_only.is_empty() {
                let lp = bash_case_pats(&eq_only, "");
                body.push_str(&rt::text(&[
                    &pad,
                    &lp,
                    &") opt_eq=\"$w\"; opt_eq_n=",
                    &full_arity,
                    &"; continue ;;\n",
                ]));
            }
            if !eq_same.is_empty() {
                bash_push_eq_skip(&mut body, &eq_same, full_arity, "");
            }
            if !eq_split.is_empty() {
                bash_push_eq_skip(&mut body, &eq_split, full_arity, "=");
            }
        }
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
    let mut out = rt::text(&[&"            ", &pat, &")\n"]);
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

/// Whether any visible positional in `s` carries an explicit value hint (`Words`, `Dirs`, or
/// `Files`).
pub(crate) fn bash_has_pos_hints(s: &Spec) -> bool {
    for a in s.args.iter() {
        if !arg_hidden(s, a)
            && matches!(a.form, ArgForm::Positional)
            && bash_hint_emits(&cmpl_hint(a))
        {
            return true;
        }
    }
    false
}

/// Positional hint dispatch for `cmd` (empty when no positional carries `Words`, `Dirs`, or
/// `Files`). Earlier `Auto`/`None` slots still emit empty arms so a trailing `Kind.Many` `*` arm
/// does not claim them.
pub(crate) fn bash_pos_case(s: &Spec, cmd: u64, fn_name: &str, files: &mut BashFileHelper) -> Str {
    let pos_args: Vec<u64> = cmpl_cmd_positionals(s, cmd);
    let any_hint: bool = 'find_13: {
        for &idx in pos_args.iter() {
            if !arg_hidden(s, &s.args[idx as usize])
                && bash_hint_emits(&cmpl_hint(&s.args[idx as usize]))
            {
                break 'find_13 true;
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
        let h: ArgHint = if arg_hidden(s, a) {
            ArgHint {
                kind: CompleteKind::Auto,
                words: Vec::new(),
            }
        } else {
            cmpl_hint(a)
        };
        if matches!(h.kind, CompleteKind::Words) {
            body.push_str(&rt::text(&[&"                ", &label, &")\n"]));
            body.push_str(&bash_append_words(&h.words, "                    "));
            body.push_str("                    ;;\n");
        } else if matches!(h.kind, CompleteKind::Dirs) {
            body.push_str(&rt::text(&[&"                ", &label, &")\n"]));
            body.push_str(&bash_compgen_call(
                fn_name,
                "-d",
                "                    ",
                files,
            ));
            body.push_str("                    ;;\n");
        } else if matches!(h.kind, CompleteKind::Files) {
            body.push_str(&rt::text(&[&"                ", &label, &")\n"]));
            body.push_str(&bash_compgen_call(
                fn_name,
                "-f",
                "                    ",
                files,
            ));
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
/// `cmd`'s own and unshadowed inherited ancestor flags/aliases, subcommands, and any positional
/// value hints.
pub(crate) fn bash_cmd_arm(
    s: &Spec,
    cmd: u64,
    has_pos_hints: bool,
    fn_name: &str,
    files: &mut BashFileHelper,
) -> Str {
    let mut out: Str = Str::new();
    let active_list = cmpl_cmd_options(s, cmd);
    let standalone = bash_standalone_map(s, &active_list);
    let mut arms = Str::new();
    let mut eq_longs: Vec<Str> = Vec::new();
    let mut eq_split: Vec<Str> = Vec::new();
    for entry in active_list.iter() {
        let a = &s.args[entry.arg as usize];
        let arity = cmpl_option_arity(a);
        let full_arity = arg_arity(a);
        let mut pats: Vec<Str> = Vec::new();
        if arity > 0 {
            for sp in entry.spellings.iter() {
                cmpl_push(&mut pats, sp);
            }
        }
        if full_arity > 0 {
            for sp in entry.inline.iter() {
                match standalone.get_cloned(sp) {
                    Some(owner) => {
                        if owner == entry.arg {
                            eq_longs.push(rt::owned(&sp));
                        } else {
                            eq_split.push(rt::owned(&sp));
                            cmpl_push(&mut pats, &rt::text(&[&sp, &"="]));
                        }
                    }
                    None => {
                        eq_longs.push(rt::owned(&sp));
                        cmpl_push(&mut pats, sp);
                    }
                }
            }
        }
        if !pats.is_empty() {
            let hint = if arg_hidden(s, a) {
                ArgHint {
                    kind: CompleteKind::None,
                    words: Vec::new(),
                }
            } else {
                cmpl_hint(a)
            };
            arms.push_str(&bash_value_arm(&hint, &pats, fn_name, files));
        }
    }
    if !arms.is_empty() {
        if !eq_longs.is_empty() || !eq_split.is_empty() {
            let guard: &str = if has_pos_hints {
                "!seen_dd && skip == 0"
            } else {
                "skip == 0"
            };
            out.push_str(&rt::text(&[
                &"        if (( ",
                &guard,
                &" )) && [[ \"$cur\" == --*=* ]]; then\n",
            ]));
            out.push_str("            case \"${cur%%=*}\" in\n");
            if !eq_longs.is_empty() {
                let lp = bash_case_pats(&eq_longs, "");
                out.push_str(&rt::text(&[
                    &"                ",
                    &lp,
                    &") opt=\"${cur%%=*}\"; ",
                ]));
                out.push_str("cur=\"${cur#*=}\"; skip=1\n");
                out.push_str("                    [[ \"${COMP_WORDBREAKS-=}\" != *=* ]] ");
                out.push_str("&& eq_pfx=\"$opt=\" ;;\n");
            }
            if !eq_split.is_empty() {
                let lp = bash_case_pats(&eq_split, "");
                out.push_str(&rt::text(&[
                    &"                ",
                    &lp,
                    &") opt=\"${cur%%=*}=\"; ",
                ]));
                out.push_str("cur=\"${cur#*=}\"; skip=1\n");
                out.push_str("                    [[ \"${COMP_WORDBREAKS-=}\" != *=* ]] ");
                out.push_str("&& eq_pfx=\"$opt\" ;;\n");
            }
            out.push_str("            esac\n");
            out.push_str("        fi\n");
        }
        if has_pos_hints {
            out.push_str("        if (( !seen_dd && skip > 0 )); then\n");
        } else {
            out.push_str("        if (( skip > 0 )); then\n");
        }
        out.push_str("        opt_done=0\n");
        out.push_str("        case \"$opt\" in\n");
        out.push_str(&arms);
        out.push_str("        esac\n");
        out.push_str("        if (( opt_done )); then\n");
        out.push_str("            if [[ -n \"$eq_pfx\" && -n \"${COMPREPLY[@]+x}\" ]]; then\n");
        out.push_str("                for (( i = 0; i < ${#COMPREPLY[@]}; i++ )); do\n");
        out.push_str("                    COMPREPLY[i]=\"$eq_pfx${COMPREPLY[i]}\"\n");
        out.push_str("                done\n");
        out.push_str("            fi\n");
        out.push_str("            return 0\n");
        out.push_str("        fi\n");
        out.push_str("        fi\n");
    }
    let words: Vec<Str> = complete_words(s, at_cmd(cmd));
    if has_pos_hints {
        out.push_str("        if (( !seen_dd )); then\n");
        out.push_str(&bash_fill(&words));
        out.push_str("        fi\n");
        out.push_str(&bash_pos_case(s, cmd, fn_name, files));
    } else {
        out.push_str(&bash_fill(&words));
    }
    out.push_str("            ;;\n");
    out
}

/// Whether the bash script may register `-o default`: only when no declaration anywhere in the
/// spec, positional or option, asks for `complete: none`. That hint means the shell offers
/// nothing, and bash's fallback hands back file names anyway, so a spec with one registers the
/// function without it. Otherwise bash's `-o default` still completes file names whenever the
/// option's arm returns an empty `COMPREPLY` for `--out <TAB>` or `--out=<TAB>`.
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
    out.push_str(
        r"    local cur prev path w cand skip opt eq_ok opt_eq opt_eq_n in_eq
    local eq_pfx opt_done i use_line pt rem joined
",
    );
    if has_pos_hints {
        out.push_str("    local seen_dd pos prev_path\n");
    } else {
        out.push_str("    local seen_dd\n");
    }
    out.push_str(
        r#"    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    path=""
    skip=0
    opt=""
    eq_ok=0
    opt_eq=""
    opt_eq_n=0
    in_eq=0
    eq_pfx=""
    opt_done=0
    use_line=0
    rem=""
    if [[ -n "${COMP_LINE:-}" ]]; then
        pt="${COMP_POINT:-${#COMP_LINE}}"
        rem="${COMP_LINE:0:pt}"
        rem="${rem#"${rem%%[![:space:]]*}"}"
        if [[ "$rem" == "${COMP_WORDS[0]}"* ]]; then
            rem="${rem:${#COMP_WORDS[0]}}"
            use_line=1
        fi
    fi
    seen_dd=0
"#,
    );
    if has_pos_hints {
        out.push_str("    pos=0\n");
    }
    let mut skip_arms = Str::new();
    for i in 0..s.cmds.len() as u64 {
        if !s.cmds[i as usize].is_default {
            skip_arms.push_str(&bash_skip_arm(s, i, prog));
        }
    }
    out.push_str(
        r#"    for w in "${COMP_WORDS[@]:1:$((COMP_CWORD - 1))}"; do
        joined=0
        if (( use_line )); then
            case "$rem" in
                [[:space:]]*) rem="${rem#"${rem%%[![:space:]]*}"}" ;;
                *) [[ -n "$rem" ]] && joined=1 ;;
            esac
            if [[ "$rem" == "$w"* ]]; then
                rem="${rem:${#w}}"
            else
                use_line=0
                joined=0
            fi
        fi
        if (( in_eq )); then
            if (( use_line )); then
                if (( joined )); then in_eq=2; continue; fi
                in_eq=0
                skip=$((skip - 1))
                (( skip == 0 )) && opt=""
            else
                in_eq=0
                skip=$((skip - 1))
                (( skip == 0 )) && opt=""
                continue
            fi
        elif (( use_line && joined )); then
            if [[ "$w" == =* ]] && (( eq_ok == 1 )); then
                eq_ok=0; in_eq=1
                if [[ "$w" != "=" ]]; then in_eq=2; fi
            elif [[ "$w" == =* ]] && [[ -n "$opt_eq" ]]; then
                skip=$opt_eq_n; opt="$opt_eq"; eq_ok=0; opt_eq=""; opt_eq_n=0; in_eq=1
                if [[ "$w" != "=" ]]; then in_eq=2; fi
            else
                if (( eq_ok )); then skip=0; opt=""; eq_ok=0; fi
                opt_eq=""; opt_eq_n=0
            fi
            continue
        elif (( !use_line )) && [[ "$w" == "=" ]]; then
            if (( eq_ok == 1 )); then
                eq_ok=0; in_eq=1; continue
            elif [[ -n "$opt_eq" ]]; then
                skip=$opt_eq_n; opt="$opt_eq"; eq_ok=0
                opt_eq=""; opt_eq_n=0; in_eq=1; continue
            fi
        fi
        eq_ok=0
        opt_eq=""
        opt_eq_n=0
"#,
    );
    if has_pos_hints {
        out.push_str(
            r"        if (( seen_dd )); then
            pos=$((pos + 1))
            continue
        fi
",
        );
    }
    out.push_str(
        r#"        if (( skip > 0 )); then
            skip=$((skip - 1))
            (( skip == 0 )) && opt=""
            continue
        fi
        if [[ "$w" == "--" ]]; then
            seen_dd=1
"#,
    );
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
        out.push_str(
            r#"        if [[ "$path" != "$prev_path" ]]; then
            pos=0
        elif [[ "$w" != -* ]]; then
            pos=$((pos + 1))
        fi
"#,
        );
    }
    out.push_str(r#"    done
    joined=0
    if (( use_line )); then
        case "$rem" in
            [[:space:]]*) ;;
            *) [[ -n "$rem" ]] && joined=1 ;;
        esac
    fi
    if (( seen_dd )); then
        if (( use_line && joined )); then
            COMPREPLY=()
            return 0
        fi
    elif (( in_eq && use_line )) && [[ "$rem" == [[:space:]]* ]]; then
        in_eq=0
        skip=$((skip - 1))
        (( skip == 0 )) && opt=""
    elif (( !in_eq )) && [[ "$cur" == "=" ]] && (( !use_line || joined )) && { (( eq_ok == 1 )) || [[ -n "$opt_eq" ]]; }; then
        if (( eq_ok == 1 )); then
            eq_ok=0; in_eq=1; cur=""
        else
            skip=$opt_eq_n; opt="$opt_eq"; eq_ok=0
            opt_eq=""; opt_eq_n=0; in_eq=1; cur=""
        fi
    elif (( use_line && joined && in_eq != 1 )); then
        COMPREPLY=()
        return 0
    fi
"#);
    if has_pos_hints {
        out.push_str(
            r"    if (( seen_dd )); then
        COMPREPLY=()
    fi
",
        );
    } else {
        out.push_str(
            r"    if (( seen_dd )); then
        COMPREPLY=()
        return 0
    fi
",
        );
    }
    let mut files = BashFileHelper::Unused;
    out.push_str("    case \"$path\" in\n        \"\")\n");
    out.push_str(&bash_cmd_arm(s, 0, has_pos_hints, &fn_name, &mut files));
    for i in 1..s.cmds.len() as u64 {
        if !s.cmds[i as usize].is_default {
            let arm: Str = cmpl_relative(prog, &cmd_path(s, i));
            out.push_str(&rt::text(&[&"        ", &cmpl_squote(&arm), &")\n"]));
            out.push_str(&bash_cmd_arm(s, i, has_pos_hints, &fn_name, &mut files));
        }
    }
    out.push_str("    esac\n}\n");
    let default_opt: &str = if bash_default_ok(s) {
        "-o default "
    } else {
        ""
    };
    let target = cmpl_squote(prog);
    if matches!(files, BashFileHelper::Used) {
        out.push_str(&bash_compgen_helper(&fn_name));
        out.push_str("if (( BASH_VERSINFO[0] >= 4 )); then\n");
        out.push_str(&rt::text(&[
            &"    complete ",
            &default_opt,
            &"-F ",
            &fn_name,
            &" ",
            &target,
            &"\n",
        ]));
        out.push_str("else\n");
        out.push_str(&rt::text(&[
            &"    complete ",
            &default_opt,
            &"-o filenames -F ",
            &fn_name,
            &" ",
            &target,
            &"\n",
        ]));
        out.push_str("fi\n");
    } else {
        out.push_str(&rt::text(&[
            &"complete ",
            &default_opt,
            &"-F ",
            &fn_name,
            &" ",
            &target,
            &"\n",
        ]));
    }
    out
}
