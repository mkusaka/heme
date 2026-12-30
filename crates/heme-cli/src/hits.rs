//! `std/cli/hits.blood`.
use crate::*;

/// An option or built-in waiting for one or more value tokens in subsequent argv words.
#[derive(Clone, Debug)]
pub(crate) enum Pending {
    None,
    Completions,
    Values {
        arg: u64,
        shown: Str,
        need: u64,
        collected: Vec<Bytes>,
    },
    StrValues {
        arg: u64,
        shown: Str,
        need: u64,
        collected: Vec<Str>,
    },
}

/// A single-value option given twice without `last_wins`.
pub(crate) fn duplicate_hit(s: &Spec, cmd: u64, arg: u64, shown: &str) -> Usage {
    usage_error(
        s,
        ParseError::Duplicate {
            cmd: at_cmd(cmd),
            arg: at_arg(arg),
            flag: rt::owned(&shown),
        },
    )
}

/// Whether `arg` may accept another occurrence; fails on a forbidden duplicate unless `early_ok`.
pub(crate) fn allow_hit(
    s: &Spec,
    hits: &Vec<Hit>,
    cmd: u64,
    arg: u64,
    shown: &str,
    early_ok: bool,
) -> Result<bool, Usage> {
    if !arg_last_wins(&s.args[arg as usize])
        && at_most_once(s.args[arg as usize].kind)
        && set_hits(hits, arg) > 0
    {
        if early_ok {
            return Ok(false);
        }
        return Err(duplicate_hit(s, cmd, arg, shown));
    }
    Ok(true)
}

pub(crate) fn owned_raw_bytes(slice: &[u8]) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(slice.len());
    rt::push_bytes(&mut b, slice);
    b
}

pub(crate) fn try_utf8_opt(slice: &[u8]) -> Option<Str> {
    match 'try_1: {
        Ok(Some(match bytes_to_str(slice) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => None,
    }
}

pub(crate) fn bad_utf8_usage(
    s: &Spec,
    cmd: u64,
    arg_no: u64,
    base_off: u64,
    slice: &[u8],
    at: u64,
) -> Usage {
    let bad: u8 = if at < slice.len() as u64 {
        slice[at as usize]
    } else {
        0
    };
    let err: Utf8Error = Utf8Error {
        index: arg_no,
        at: base_off + at,
        byte: bad,
    };
    usage_error(
        s,
        ParseError::Custom {
            cmd: at_cmd(cmd),
            message: err.message(),
        },
    )
}

pub(crate) fn validate_utf8_slice(
    s: &Spec,
    cmd: u64,
    arg_no: u64,
    base_off: u64,
    slice: &[u8],
) -> Result<(), Usage> {
    match rt::bytes::validate_utf8(slice) {
        Ok(()) => {}
        Err(Malformed { at }) => return Err(bad_utf8_usage(s, cmd, arg_no, base_off, slice, at)),
    };
    Ok(())
}

pub(crate) fn require_utf8_slice(
    s: &Spec,
    cmd: u64,
    arg_no: u64,
    base_off: u64,
    slice: &[u8],
) -> Result<Str, Usage> {
    Ok(match bytes_to_str(slice) {
        Ok(v) => v,
        Err(Malformed { at }) => return Err(bad_utf8_usage(s, cmd, arg_no, base_off, slice, at)),
    })
}

pub(crate) fn slot_accepts_raw(
    a: &Arg,
    slot_idx: u64,
    allow_raw: bool,
    saw_unknown_opt: bool,
) -> bool {
    if !allow_raw || saw_unknown_opt {
        return false;
    }
    if a.opts.raw_bytes {
        return true;
    }
    a.opts.raw_pair_value && slot_idx == 1
}

pub(crate) fn hit(
    s: &Spec,
    hits: &mut Vec<Hit>,
    cmd: u64,
    arg: u64,
    text: &Option<Str>,
    shown: &str,
    arg_no: u64,
    early_ok: bool,
) -> Result<(), Usage> {
    if !allow_hit(s, hits, cmd, arg, shown, early_ok)? {
        return Ok(());
    }
    hits.push(Hit {
        arg: at_arg(arg),
        text: text.clone(),
        shown: rt::owned(&shown),
        arg_no,
        after_double_dash: false,
        extra: Vec::new(),
        reset: false,
        raw: None,
        raw_extra: Vec::new(),
    });
    Ok(())
}

pub(crate) fn hit_raw_values(
    s: &Spec,
    hits: &mut Vec<Hit>,
    cmd: u64,
    arg: u64,
    mut values: Vec<Bytes>,
    shown: &str,
    arg_no: u64,
    early_ok: bool,
) -> Result<(), Usage> {
    if !allow_hit(s, hits, cmd, arg, shown, early_ok)? {
        return Ok(());
    }
    let first_text: Option<Str> = if !values.is_empty() {
        try_utf8_opt(&values[0])
    } else {
        None
    };
    let first_raw: Option<Bytes> = if !values.is_empty() {
        Some(std::mem::take(&mut values[0]))
    } else {
        None
    };
    let extra_cap: u64 = if values.len() > 1 {
        values.len() as u64 - 1
    } else {
        0
    };
    let mut raw_extra: Vec<Bytes> = Vec::with_capacity(extra_cap as usize);
    let mut extra: Vec<Str> = Vec::new();
    let mut all_utf8: bool = first_text.is_some();
    for k in 1..values.len() as u64 {
        if all_utf8 {
            match try_utf8_opt(&values[k as usize]) {
                Some(t) => extra.push(t),
                None => {
                    all_utf8 = false;
                    extra.clear();
                }
            }
        }
        raw_extra.push(std::mem::take(&mut values[k as usize]));
    }
    hits.push(Hit {
        arg: at_arg(arg),
        text: first_text,
        shown: rt::owned(&shown),
        extra,
        arg_no,
        raw: first_raw,
        raw_extra,
        after_double_dash: false,
        reset: false,
    });
    Ok(())
}

pub(crate) fn hit_str_values(
    s: &Spec,
    hits: &mut Vec<Hit>,
    cmd: u64,
    arg: u64,
    mut values: Vec<Str>,
    shown: &str,
    arg_no: u64,
    early_ok: bool,
) -> Result<(), Usage> {
    if !allow_hit(s, hits, cmd, arg, shown, early_ok)? {
        return Ok(());
    }
    let first_text: Option<Str> = if !values.is_empty() {
        Some(std::mem::take(&mut values[0]))
    } else {
        None
    };
    let extra_cap: u64 = if values.len() > 1 {
        values.len() as u64 - 1
    } else {
        0
    };
    let mut extra: Vec<Str> = Vec::with_capacity(extra_cap as usize);
    for k in 1..values.len() as u64 {
        extra.push(std::mem::take(&mut values[k as usize]));
    }
    hits.push(Hit {
        arg: at_arg(arg),
        text: first_text,
        shown: rt::owned(&shown),
        extra,
        arg_no,
        after_double_dash: false,
        reset: false,
        raw: None,
        raw_extra: Vec::new(),
    });
    Ok(())
}

/// Records one 1-arity UTF-8 value occurrence of `arg`, splitting on its `delimiter` without
/// allocating intermediate `Bytes` buffers.
pub(crate) fn push_str_value(
    s: &Spec,
    hits: &mut Vec<Hit>,
    cmd: u64,
    arg: u64,
    val: Str,
    arg_no: u64,
    shown: &str,
    early_ok: bool,
) -> Result<(), Usage> {
    if !allow_hit(s, hits, cmd, arg, shown, early_ok)? {
        return Ok(());
    }
    let delim = &s.args[arg as usize].opts.delimiter;
    if delim.is_empty() {
        hits.push(Hit {
            arg: at_arg(arg),
            text: Some(val),
            shown: rt::owned(&shown),
            arg_no,
            after_double_dash: false,
            extra: Vec::new(),
            reset: false,
            raw: None,
            raw_extra: Vec::new(),
        });
        return Ok(());
    }
    let vb = val.as_bytes();
    let db = delim.as_bytes();
    let mut first: Str = Str::new();
    let mut has_first: bool = false;
    let mut extra: Vec<Str> = Vec::new();
    let mut start: u64 = 0;
    while (start + db.len() as u64) <= vb.len() as u64 {
        let hit: u64 = rt::bytes::find(vb, start, vb.len() as u64, db);
        if hit >= vb.len() as u64 {
            break;
        }
        if !has_first {
            first = Str::from(&val[start as usize..hit as usize]);
            has_first = true;
        } else {
            extra.push(Str::from(&val[start as usize..hit as usize]));
        }
        start = hit + db.len() as u64;
    }
    if !has_first {
        first = Str::from(&val[start as usize..val.len()]);
    } else {
        extra.push(Str::from(&val[start as usize..val.len()]));
    }
    hits.push(Hit {
        arg: at_arg(arg),
        text: Some(first),
        shown: rt::owned(&shown),
        extra,
        arg_no,
        after_double_dash: false,
        reset: false,
        raw: None,
        raw_extra: Vec::new(),
    });
    Ok(())
}

/// Splits `raw_slice` on `delim` in `[u8]` space (single element when `delim` is empty).
pub(crate) fn split_raw_tokens(delim: &str, raw_slice: &[u8]) -> Vec<Bytes> {
    if delim.is_empty() {
        return vec![owned_raw_bytes(raw_slice)];
    }
    let db = delim.as_bytes();
    let mut out: Vec<Bytes> = Vec::new();
    let mut start: u64 = 0;
    while (start + db.len() as u64) <= raw_slice.len() as u64 {
        let hit: u64 = rt::bytes::find(raw_slice, start, raw_slice.len() as u64, db);
        if hit >= raw_slice.len() as u64 {
            break;
        }
        out.push(owned_raw_bytes(&raw_slice[start as usize..hit as usize]));
        start = hit + db.len() as u64;
    }
    out.push(owned_raw_bytes(&raw_slice[start as usize..raw_slice.len()]));
    out
}

/// Records one 1-arity value occurrence of `arg` carrying `raw_slice`, validating UTF-8 unless
/// `slot_accepts_raw` holds.
pub(crate) fn push_raw_value(
    s: &Spec,
    hits: &mut Vec<Hit>,
    cmd: u64,
    arg: u64,
    raw_slice: &[u8],
    arg_no: u64,
    base_off: u64,
    shown: &str,
    allow_raw: bool,
    saw_unknown_opt: bool,
    early_ok: bool,
) -> Result<(), Usage> {
    if !slot_accepts_raw(&s.args[arg as usize], 0, allow_raw, saw_unknown_opt) {
        let val: Str = require_utf8_slice(s, cmd, arg_no, base_off, raw_slice)?;
        push_str_value(s, hits, cmd, arg, val, arg_no, shown, early_ok)?;
        return Ok(());
    }
    let parts: Vec<Bytes> = split_raw_tokens(&s.args[arg as usize].opts.delimiter, raw_slice);
    hit_raw_values(s, hits, cmd, arg, parts, shown, arg_no, early_ok)
}

/// Records a negation of `arg`: a reset with `.None` text for a value-taking option, a reset with
/// `"false"` text for a count flag (clearing prior hits and keeping it distinct from a positive
/// `.None` hit via public `Hit` fields), or `"false"` for a boolean flag.
pub(crate) fn push_negation(
    s: &Spec,
    hits: &mut Vec<Hit>,
    cmd: u64,
    arg: u64,
    shown: &str,
    arg_no: u64,
    early_ok: bool,
) -> Result<(), Usage> {
    let a = &s.args[arg as usize];
    let text = negation_text(a);
    if arg_negates_as_reset(a) {
        hits.push(Hit {
            arg: at_arg(arg),
            text,
            shown: rt::owned(&shown),
            reset: true,
            arg_no,
            after_double_dash: false,
            extra: Vec::new(),
            raw: None,
            raw_extra: Vec::new(),
        });
        Ok(())
    } else {
        hit(s, hits, cmd, arg, &text, shown, arg_no, early_ok)
    }
}

/// The matcher's refusal of a line whose `expand` cycle spent the whole expansion budget.
pub(crate) fn expand_budget_error(s: &Spec, cmd: u64) -> Usage {
    usage_error(
        s,
        ParseError::Custom {
            cmd: at_cmd(cmd),
            message: rt::text(&[
                &"argument expansion ran past the ",
                &EXPAND_BUDGET,
                &"-token budget (an 'expand' cycle?)",
            ]),
        },
    )
}

pub(crate) fn check_hits_on_path(
    s: &Spec,
    hits: &Vec<Hit>,
    path: &Vec<u64>,
    cmd: u64,
) -> Result<(), Usage> {
    for h in hits.iter() {
        if !on_path(path, s.args[h.arg.id as u64 as usize].cmd) {
            return Err(unexpected(s, cmd, &h.shown));
        }
    }
    Ok(())
}

/// A token no option claims: a hyphen-leading one is an unknown flag (with the closest name and
/// the `--` tip), and a bare word is an operand this command has no room for. A word standing in
/// a subcommand's place (a command with children and no positional to take it) is
/// unknown-subcommand error instead, raised where the reader knows the mode; past `--`
/// a word is always an operand.
pub(crate) fn unexpected(s: &Spec, cmd: u64, tok: &str) -> Usage {
    let raw = tok.as_bytes();
    if matches!(cli_shape(raw), CliShape::Word) {
        usage_error(
            s,
            ParseError::UnexpectedArgument {
                cmd: at_cmd(cmd),
                token: rt::owned(&tok),
            },
        )
    } else {
        usage_error(s, unknown_flag_error(s, at_cmd(cmd), tok))
    }
}

/// Whether any hit names an `early_exit` argument (`--type-list`), which answers on its own and
/// skips the missing-argument checks.
pub(crate) fn early_exit_hit(s: &Spec, hits: &Vec<Hit>) -> bool {
    let mut active: Set<u64> = rt::Set::new();
    for h in hits.iter() {
        let ai: u64 = h.arg.id as u64;
        if ai >= s.args.len() as u64 || !s.args[ai as usize].opts.early_exit {
            continue;
        }
        if h.reset
            || (!takes_value(s.args[ai as usize].kind)
                && matches!(&h.text, Some(t) if t == "false"))
        {
            let _ = active.remove(&ai);
        } else {
            let _ = active.insert(ai);
        }
    }
    !active.is_empty()
}

/// Whether `a` has an active `env:` fallback in `env_vals`. Count flags never read `env_vals`,
/// and boolean flags activate only on `"true"`, matching [[read_flag]] so invalid values reach
/// `decode` as `InvalidValue` instead of firing or satisfying relations.
pub(crate) fn env_fallback_active(a: &Arg, env_vals: &Vec<EnvVal>) -> bool {
    if arg_is_count(a) {
        return false;
    }
    let Some(ei) = env_fallback_index(a, env_vals) else {
        return false;
    };
    if takes_value(a.kind) {
        return true;
    }
    env_vals[ei as usize].value == "true"
}

/// Checks the `require` and `conflicts` relations of every argument that is set right now on
/// `path`, including `env:` fallbacks, naming both arguments as the user spelled them. A negated
/// flag is off and overrides `env:`; a reset value option falls back to `env:` like [[cli.texts]].
pub(crate) fn relations(
    s: &Spec,
    hits: &Vec<Hit>,
    env_vals: &Vec<EnvVal>,
    path: &Vec<u64>,
    cmd: u64,
) -> Result<(), Usage> {
    let n: u64 = s.args.len() as u64;
    let has_rel: bool = 'find_8: {
        for i in 0..n {
            if !s.args[i as usize].opts.require.is_empty()
                || !s.args[i as usize].opts.conflicts.is_empty()
            {
                break 'find_8 true;
            }
        }
        false
    };
    if !has_rel {
        return Ok(());
    }
    let mut is_active: Vec<bool> = vec![false; n as usize];
    let mut has_hit: Vec<bool> = vec![false; n as usize];
    for h in hits.iter() {
        let ai: u64 = h.arg.id as u64;
        if ai >= n {
            continue;
        }
        if h.reset {
            has_hit[ai as usize] = false;
            is_active[ai as usize] = false;
        } else if !takes_value(s.args[ai as usize].kind)
            && let Some(t) = &h.text
            && t == "false"
        {
            has_hit[ai as usize] = true;
            is_active[ai as usize] = false;
        } else {
            has_hit[ai as usize] = true;
            is_active[ai as usize] = true;
        }
    }
    if !env_vals.is_empty() {
        for i in 0..n {
            if !has_hit[i as usize] && on_path(path, s.args[i as usize].cmd) {
                is_active[i as usize] = env_fallback_active(&s.args[i as usize], env_vals);
            }
        }
    }
    let mut rel_cmds: Set<u64> = rt::Set::new();
    for i in 0..n {
        if is_active[i as usize]
            && (!s.args[i as usize].opts.require.is_empty()
                || !s.args[i as usize].opts.conflicts.is_empty())
        {
            let _ = rel_cmds.insert(s.args[i as usize].cmd);
        }
    }
    if rel_cmds.is_empty() {
        return Ok(());
    }
    let mut cmd_slot: Map<u64, u64> = rt::Map::new();
    let mut cmd_fields: Vec<Map<Str, u64>> = Vec::new();
    for i in 0..n {
        let c: u64 = s.args[i as usize].cmd;
        if !rel_cmds.contains(&c) {
            continue;
        }
        let si: u64 = match cmd_slot.get_cloned(&c) {
            Some(idx) => idx,
            None => {
                let idx: u64 = cmd_fields.len() as u64;
                let _ = cmd_slot.insert(c, idx);
                cmd_fields.push(rt::Map::new());
                idx
            }
        };
        if matches!(
            cmd_fields[si as usize].get_cloned(&s.args[i as usize].field),
            None
        ) {
            let _ = cmd_fields[si as usize].insert(s.args[i as usize].field.clone(), i);
        }
    }
    for i in 0..n {
        if !is_active[i as usize] {
            continue;
        }
        if s.args[i as usize].opts.require.is_empty()
            && s.args[i as usize].opts.conflicts.is_empty()
        {
            continue;
        }
        let Some(si) = cmd_slot.get_cloned(&s.args[i as usize].cmd) else {
            continue;
        };
        for want in s.args[i as usize].opts.require.iter() {
            if let Some(other) = cmd_fields[si as usize].get_cloned(want)
                && !is_active[other as usize]
            {
                return Err(usage_error(
                    s,
                    ParseError::MissingDependency {
                        cmd: at_cmd(cmd),
                        arg: at_arg(i),
                        flag: shown_of(s, hits, i),
                        required: at_arg(other),
                    },
                ));
            }
        }
        for avoid in s.args[i as usize].opts.conflicts.iter() {
            if let Some(other) = cmd_fields[si as usize].get_cloned(avoid)
                && is_active[other as usize]
            {
                return Err(usage_error(
                    s,
                    ParseError::Conflict {
                        cmd: at_cmd(cmd),
                        first: at_arg(i),
                        first_flag: shown_of(s, hits, i),
                        second: at_arg(other),
                        second_flag: shown_of(s, hits, other),
                    },
                ));
            }
        }
    }
    Ok(())
}

/// Accumulator carried across [[step_argv]] steps during [[matches_core]].
#[derive(Clone, Debug)]
pub(crate) struct MatchState {
    pub(crate) hits: Vec<Hit>,
    pub(crate) pending: Pending,
    pub(crate) early_info: Option<Usage>,
    pub(crate) saw_unknown_opt: bool,
    pub(crate) allow_raw: bool,
    pub(crate) from_str: bool,
}

pub(crate) fn long_name_str(
    spec: &Spec,
    cmd: u64,
    arg_no: u64,
    tok_bytes: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    parts: LongParts,
) -> Result<Str, Usage> {
    if tok_is_utf8 {
        Ok(Str::from(
            &tok_str[parts.name_at as usize..parts.name_end as usize],
        ))
    } else {
        require_utf8_slice(
            spec,
            cmd,
            arg_no,
            parts.name_at,
            &tok_bytes[parts.name_at as usize..parts.name_end as usize],
        )
    }
}

pub(crate) fn short_unit_str(
    spec: &Spec,
    cmd: u64,
    arg_no: u64,
    tok_bytes: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    at: u64,
    next: u64,
) -> Result<Str, Usage> {
    if tok_is_utf8 {
        Ok(Str::from(&tok_str[at as usize..next as usize]))
    } else {
        require_utf8_slice(
            spec,
            cmd,
            arg_no,
            at,
            &tok_bytes[at as usize..next as usize],
        )
    }
}

pub(crate) fn apply_opt_take(
    spec: &Spec,
    ms: &mut MatchState,
    cmd: u64,
    arg: u64,
    shown: &str,
    take: OptTake,
    tok_bytes: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    inline_at: u64,
    arg_no: u64,
) -> Result<(), Usage> {
    match take {
        OptTake::Flag => Ok(()),
        OptTake::Inline(more) => {
            if more == 0 {
                if tok_is_utf8 {
                    let val: Str = Str::from(&tok_str[inline_at as usize..tok_str.len()]);
                    {
                        let early_ok = ms.early_info.is_some();
                        push_str_value(spec, &mut ms.hits, cmd, arg, val, arg_no, shown, early_ok)
                    }
                } else {
                    {
                        let raw_slice = &tok_bytes[inline_at as usize..tok_bytes.len()];
                        let allow_raw = ms.allow_raw;
                        let saw_unknown_opt = ms.saw_unknown_opt;
                        let early_ok = ms.early_info.is_some();
                        push_raw_value(
                            spec,
                            &mut ms.hits,
                            cmd,
                            arg,
                            raw_slice,
                            arg_no,
                            inline_at,
                            shown,
                            allow_raw,
                            saw_unknown_opt,
                            early_ok,
                        )
                    }
                }
            } else if ms.from_str {
                ms.pending = Pending::StrValues {
                    arg,
                    shown: rt::owned(&shown),
                    need: more + 1,
                    collected: vec![Str::from(&tok_str[inline_at as usize..tok_str.len()])],
                };
                Ok(())
            } else {
                let inline_bytes = &tok_bytes[inline_at as usize..tok_bytes.len()];
                if !tok_is_utf8
                    && !slot_accepts_raw(
                        &spec.args[arg as usize],
                        0,
                        ms.allow_raw,
                        ms.saw_unknown_opt,
                    )
                {
                    validate_utf8_slice(spec, cmd, arg_no, inline_at, inline_bytes)?;
                }
                ms.pending = Pending::Values {
                    arg,
                    shown: rt::owned(&shown),
                    need: more + 1,
                    collected: vec![owned_raw_bytes(inline_bytes)],
                };
                Ok(())
            }
        }
        OptTake::Fallback => {
            let fb: Str = spec.args[arg as usize].opts.default_missing.clone();
            {
                let early_ok = ms.early_info.is_some();
                push_str_value(spec, &mut ms.hits, cmd, arg, fb, arg_no, shown, early_ok)
            }
        }
        OptTake::Words(need) => {
            if ms.from_str {
                ms.pending = Pending::StrValues {
                    arg,
                    shown: rt::owned(&shown),
                    need,
                    collected: Vec::new(),
                };
                Ok(())
            } else {
                ms.pending = Pending::Values {
                    arg,
                    shown: rt::owned(&shown),
                    need,
                    collected: Vec::new(),
                };
                Ok(())
            }
        }
    }
}

pub(crate) fn handle_pending_value(
    spec: &Spec,
    ms: &mut MatchState,
    cmd: u64,
    tok_bytes: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    arg_no: u64,
) -> Result<(), Usage> {
    match std::mem::replace(&mut ms.pending, Pending::None) {
        Pending::None => Ok(()),
        Pending::Completions => {
            let shell_word: Str = if tok_is_utf8 {
                rt::owned(&tok_str)
            } else {
                require_utf8_slice(spec, cmd, arg_no, 0, tok_bytes)?
            };
            if matches!(ms.early_info, None) {
                let cu: Usage = completion_usage(spec, cmd, &shell_word);
                if cu.code == 0 {
                    ms.early_info = Some(cu);
                } else {
                    return Err(cu);
                }
            };
            Ok(())
        }
        Pending::StrValues {
            arg,
            shown,
            need,
            mut collected,
        } => {
            if need <= 1 && collected.is_empty() {
                let val: Str = rt::owned(&tok_str);
                {
                    let early_ok = ms.early_info.is_some();
                    push_str_value(spec, &mut ms.hits, cmd, arg, val, arg_no, &shown, early_ok)
                }
            } else {
                collected.push(rt::owned(&tok_str));
                if collected.len() as u64 >= need {
                    {
                        let early_ok = ms.early_info.is_some();
                        hit_str_values(
                            spec,
                            &mut ms.hits,
                            cmd,
                            arg,
                            collected,
                            &shown,
                            arg_no,
                            early_ok,
                        )
                    }
                } else {
                    ms.pending = Pending::StrValues {
                        arg,
                        shown,
                        need,
                        collected,
                    };
                    Ok(())
                }
            }
        }
        Pending::Values {
            arg,
            shown,
            need,
            mut collected,
        } => {
            let slot_idx: u64 = collected.len() as u64;
            if need <= 1 && slot_idx == 0 {
                if tok_is_utf8 {
                    let val: Str = rt::owned(&tok_str);
                    {
                        let early_ok = ms.early_info.is_some();
                        push_str_value(spec, &mut ms.hits, cmd, arg, val, arg_no, &shown, early_ok)
                    }
                } else {
                    {
                        let allow_raw = ms.allow_raw;
                        let saw_unknown_opt = ms.saw_unknown_opt;
                        let early_ok = ms.early_info.is_some();
                        push_raw_value(
                            spec,
                            &mut ms.hits,
                            cmd,
                            arg,
                            tok_bytes,
                            arg_no,
                            0,
                            &shown,
                            allow_raw,
                            saw_unknown_opt,
                            early_ok,
                        )
                    }
                }
            } else {
                if !tok_is_utf8
                    && !slot_accepts_raw(
                        &spec.args[arg as usize],
                        slot_idx,
                        ms.allow_raw,
                        ms.saw_unknown_opt,
                    )
                {
                    validate_utf8_slice(spec, cmd, arg_no, 0, tok_bytes)?;
                }
                collected.push(owned_raw_bytes(tok_bytes));
                if collected.len() as u64 >= need {
                    {
                        let early_ok = ms.early_info.is_some();
                        hit_raw_values(
                            spec,
                            &mut ms.hits,
                            cmd,
                            arg,
                            collected,
                            &shown,
                            arg_no,
                            early_ok,
                        )
                    }
                } else {
                    ms.pending = Pending::Values {
                        arg,
                        shown,
                        need,
                        collected,
                    };
                    Ok(())
                }
            }
        }
    }
}

pub(crate) fn handle_long_flag(
    spec: &Spec,
    ms: &mut MatchState,
    cmd: u64,
    arg: u64,
    shown: &str,
    parts: LongParts,
    tok_bytes: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    arg_no: u64,
) -> Result<(), Usage> {
    if !parts.has_inline {
        {
            let early_ok = ms.early_info.is_some();
            hit(spec, &mut ms.hits, cmd, arg, &None, shown, arg_no, early_ok)
        }?;
        return Ok(());
    }
    let extra: Str = if tok_is_utf8 {
        Str::from(&tok_str[parts.inline_at as usize..tok_str.len()])
    } else {
        require_utf8_slice(
            spec,
            cmd,
            arg_no,
            parts.inline_at,
            &tok_bytes[parts.inline_at as usize..tok_bytes.len()],
        )?
    };
    if matches!(spec.args[arg as usize].kind, Kind::Toggle) {
        if extra != "true" && extra != "false" {
            if !ms.early_info.is_some() {
                return Err(usage_error(
                    spec,
                    ParseError::InvalidValue {
                        cmd: at_cmd(cmd),
                        arg: at_arg(arg),
                        flag: rt::owned(&shown),
                        raw: extra,
                        expected: Str::lit("true or false"),
                        detail: Str::new(),
                    },
                ));
            }
        } else {
            {
                let text = &Some(extra);
                let early_ok = ms.early_info.is_some();
                hit(spec, &mut ms.hits, cmd, arg, text, shown, arg_no, early_ok)
            }?;
        }
    } else if !ms.early_info.is_some() {
        return Err(usage_error(
            spec,
            ParseError::UnexpectedValue {
                cmd: at_cmd(cmd),
                arg: Some(at_arg(arg)),
                flag: rt::owned(&shown),
                value: extra,
            },
        ));
    };
    Ok(())
}

pub(crate) fn handle_long_unknown(
    spec: &Spec,
    ms: &mut MatchState,
    cmd: u64,
    name: &str,
    shown: &str,
    parts: LongParts,
    tok_bytes: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    arg_no: u64,
) -> Result<(), Usage> {
    let extra: Str = if !parts.has_inline {
        Str::new()
    } else if tok_is_utf8 {
        Str::from(&tok_str[parts.inline_at as usize..tok_str.len()])
    } else {
        require_utf8_slice(
            spec,
            cmd,
            arg_no,
            parts.inline_at,
            &tok_bytes[parts.inline_at as usize..tok_bytes.len()],
        )?
    };
    if name == "completions" && parts.has_inline {
        if matches!(ms.early_info, None) {
            let cu: Usage = completion_usage(spec, cmd, &extra);
            if cu.code == 0 {
                ms.early_info = Some(cu);
            } else {
                return Err(cu);
            }
        };
        Ok(())
    } else if (name == "help"
        || name == "help-all"
        || (name == "version" && !spec.version.is_empty()))
        && parts.has_inline
    {
        if !ms.early_info.is_some() {
            return Err(usage_error(
                spec,
                ParseError::UnexpectedValue {
                    cmd: at_cmd(cmd),
                    arg: None,
                    flag: rt::owned(&shown),
                    value: extra,
                },
            ));
        };
        Ok(())
    } else if ms.early_info.is_some() {
        ms.saw_unknown_opt = true;
        Ok(())
    } else {
        Err(unexpected(spec, cmd, shown))
    }
}

pub(crate) fn handle_word(
    spec: &Spec,
    ms: &mut MatchState,
    path: &Vec<u64>,
    cmd: u64,
    outcome: WordOutcome,
    mode: ArgMode,
    tok_bytes: &[u8],
    tok_is_utf8: bool,
    tok_str: &str,
    arg_no: u64,
) -> Result<(), Usage> {
    let after_double_dash: bool = matches!(mode, ArgMode::AfterDoubleDash);
    if outcome.named {
        if !ms.early_info.is_some() {
            check_hits_on_path(spec, &ms.hits, path, cmd)?;
        }
        return Ok(());
    }
    match outcome.operand {
        Some(a) => {
            if tok_is_utf8 {
                ms.hits.push(Hit {
                    arg: at_arg(a),
                    text: Some(rt::owned(&tok_str)),
                    shown: Str::new(),
                    after_double_dash,
                    arg_no,
                    extra: Vec::new(),
                    reset: false,
                    raw: None,
                    raw_extra: Vec::new(),
                });
                Ok(())
            } else {
                let word_opt: Option<Str> = try_utf8_opt(tok_bytes);
                if matches!(word_opt, None)
                    && !slot_accepts_raw(
                        &spec.args[a as usize],
                        0,
                        ms.allow_raw,
                        ms.saw_unknown_opt,
                    )
                {
                    validate_utf8_slice(spec, cmd, arg_no, 0, tok_bytes)?;
                }
                let raw_opt: Option<Bytes> = if matches!(word_opt, Some(_)) {
                    None
                } else {
                    Some(owned_raw_bytes(tok_bytes))
                };
                ms.hits.push(Hit {
                    arg: at_arg(a),
                    text: word_opt,
                    shown: Str::new(),
                    after_double_dash,
                    arg_no,
                    raw: raw_opt,
                    extra: Vec::new(),
                    reset: false,
                    raw_extra: Vec::new(),
                });
                Ok(())
            }
        }
        None => {
            let valid_word: Str = if tok_is_utf8 {
                rt::owned(&tok_str)
            } else {
                require_utf8_slice(spec, cmd, arg_no, 0, tok_bytes)?
            };
            if !ms.early_info.is_some() {
                if !matches!(mode, ArgMode::Options) {
                    return Err(usage_error(
                        spec,
                        ParseError::UnexpectedArgument {
                            cmd: at_cmd(cmd),
                            token: valid_word.clone(),
                        },
                    ));
                }
                if has_children(spec, cmd) && positionals(spec, cmd).is_empty() {
                    return Err(usage_error(
                        spec,
                        unknown_subcommand_error(spec, at_cmd(cmd), &valid_word),
                    ));
                }
                return Err(unexpected(spec, cmd, &valid_word));
            };
            Ok(())
        }
    }
}
