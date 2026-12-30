//! `std/cli/matches.blood`.
use crate::*;

/// The number of occurrences of `arg` that are set right now: a `--no-<option>` reset clears
/// the running count, so `-E a --no-encoding -E b` counts one and a reset arg is missing again.
/// Every duplicate and required check reads this, never the raw hit count.
pub(crate) fn set_hits(hits: &Vec<Hit>, arg: u64) -> u64 {
    let mut c: u64 = 0;
    for h in hits.iter() {
        if h.arg.id as u64 == arg {
            if h.reset {
                c = 0;
            } else {
                c += 1;
            }
        }
    }
    c
}

/// Whether `arg` is set right now, the state `require`/`conflicts` read: a later reset clears a
/// value option, and a flag's last hit decides it, so a `--no-<flag>` spelling ("false") turns
/// the flag off instead of counting as a use.
pub(crate) fn active(s: &Spec, hits: &Vec<Hit>, arg: u64) -> bool {
    let flag: bool = !takes_value(s.args[arg as usize].kind);
    let mut on: bool = false;
    for h in hits.iter() {
        if h.arg.id as u64 == arg {
            if h.reset {
                on = false;
            } else if flag
                && let Some(t) = &h.text
                && t == "false"
            {
                on = false;
            } else {
                on = true;
            }
        }
    }
    on
}

/// Groups hit positions by argument in one counting pass: `start[a]..start[a + 1]` indexes
/// `order`, whose values are hit positions in argv order.
pub(crate) fn build_index(s: &Spec, hits: &Vec<Hit>) -> HitIndex {
    let n: u64 = s.args.len() as u64;
    let mut start: Vec<u64> = vec![0; (n + 1) as usize];
    for h in hits.iter() {
        let slot: u64 = h.arg.id as u64;
        start[(slot + 1) as usize] = start[(slot + 1) as usize] + 1;
    }
    for k in 1..n + 1 {
        start[k as usize] = start[k as usize] + start[(k - 1) as usize];
    }
    let mut cursor: Vec<u64> = rt::clone_vec(&start);
    let mut order: Vec<u64> = vec![0; hits.len()];
    let mut pos: u64 = 0;
    for h in hits.iter() {
        let slot: u64 = h.arg.id as u64;
        order[cursor[slot as usize] as usize] = pos;
        cursor[slot as usize] = cursor[slot as usize] + 1;
        pos += 1;
    }
    HitIndex { start, order }
}

/// Every text given for `field` of `cmd`, in order; its default when none is set right now; none
/// when `cmd` declares no argument for `field`. An empty value is one text like any other, a bare
/// flag contributes `"true"` (`"false"` when negated), and a multi-arity option contributes each
/// occurrence's tokens in order. A `--no-<option>` reset clears what came before it, so a reset
/// argument is as unset as one never given and falls back to `env` then its declared default.
pub fn texts(m: &Matches, cmd: CmdId, field: &str) -> Vec<Str> {
    collect_active::<Str>(
        m,
        cmd,
        field,
        true,
        |k, out| {
            out.push(match &m.hits[k as usize].text {
                Some(t) => rt::owned(&t),
                None => Str::lit("true"),
            });
            for e in m.hits[k as usize].extra.iter() {
                out.push(rt::owned(&e));
            }
        },
        |d| Some(d),
    )
}

/// 1-based `argv[1..]` indices for each value contributed by active occurrences of `field` on
/// `cmd` (repeating the occurrence's index for multi-arity or delimiter-split hits, and `0` for
/// `expand`-injected tokens), clearing on `--no-<option>` resets. `env` and declared default
/// fallbacks have no entry, so an unset or reset field returns `[]`.
pub fn hit_arg_nos(m: &Matches, cmd: CmdId, field: &str) -> Vec<u64> {
    collect_active::<u64>(
        m,
        cmd,
        field,
        false,
        |k, out| {
            let extra: u64 = if !m.hits[k as usize].raw_extra.is_empty() {
                m.hits[k as usize].raw_extra.len() as u64
            } else {
                m.hits[k as usize].extra.len() as u64
            };
            for _ in 0..(1 + extra) {
                out.push(m.hits[k as usize].arg_no);
            }
        },
        |_d| None,
    )
}

/// Whether the `index`-th positional hit in `m` (0-based across all positional hits in parse
/// order) appeared after `--`, or `false` when `index` is out of range.
pub fn positional_after_dd(m: &Matches, index: u64) -> bool {
    let mut seen: u64 = 0;
    for h in m.hits.iter() {
        if matches!(
            m.spec.args[h.arg.id as u64 as usize].form,
            ArgForm::Positional
        ) {
            if seen == index {
                return h.after_double_dash;
            }
            seen += 1;
        }
    }
    false
}

/// Number of times `field` of `cmd` appeared on the command line (`0` when absent or undeclared).
/// For a `Count` flag, a `negate` spelling clears the running count.
pub fn count_hits(m: &Matches, cmd: CmdId, field: &str) -> u64 {
    let Some(arg) = m.spec.find_arg(cmd, field) else {
        return 0;
    };
    if arg_is_count(&m.spec.args[arg.id as u64 as usize]) {
        return count_active_of(m, arg);
    }
    count_positions_of(m, arg)
}

/// The field name in `fields` hit last on `cmd`, or `None` when none appeared.
pub fn last_of(m: &Matches, cmd: CmdId, fields: &Vec<Str>) -> Option<Str> {
    let n: u64 = m.hits.len() as u64;
    if n == 0 || fields.is_empty() {
        return None;
    }
    let mut reset_args: Set<ArgId> = rt::Set::new();
    if fields.len() > 16 {
        let mut wanted: Set<Str> = rt::Set::with_capacity(fields.len() as u64);
        for f in fields.iter() {
            let _ = wanted.insert(rt::owned(&f));
        }
        for k in 0..n {
            let h = &m.hits[(n - 1 - k) as usize];
            let a = &m.spec.args[h.arg.id as u64 as usize];
            if a.cmd != cmd.id as u64 || !wanted.contains(&a.field) {
                continue;
            }
            if h.reset {
                let _ = reset_args.insert(h.arg);
                continue;
            }
            if reset_args.contains(&h.arg) {
                continue;
            }
            return Some(a.field.clone());
        }
        return None;
    }
    for k in 0..n {
        let h = &m.hits[(n - 1 - k) as usize];
        let a = &m.spec.args[h.arg.id as u64 as usize];
        if a.cmd != cmd.id as u64 || !fields.iter().any(|item__| item__ == &a.field) {
            continue;
        }
        if h.reset {
            let _ = reset_args.insert(h.arg);
            continue;
        }
        if reset_args.contains(&h.arg) {
            continue;
        }
        return Some(a.field.clone());
    }
    None
}

/// The subcommand entered under `cmd` (`cmd` itself when none was).
pub fn chosen(m: &Matches, cmd: CmdId) -> CmdId {
    let mut found: u64 = cmd.id as u64;
    for i in 1..m.path.len() as u64 {
        if m.path[(i - 1) as usize] == cmd.id as u64 {
            found = m.path[i as usize];
        }
    }
    at_cmd(found)
}

/// The refusal of an option-group field given more than one arm: the first two arms set are the
/// conflict, named as the user spelled them. The field names are the group's own keys, so no
/// caller has to remember which arm came first.
pub fn conflicts_of(m: &Matches, cmd: CmdId, fields: Vec<Str>) -> Usage {
    let mut first: Option<ArgId> = None;
    let mut second: Option<ArgId> = None;
    for name in fields.iter() {
        if let Some(a) = m.spec.find_arg(cmd, name)
            && active(&m.spec, &m.hits, a.id as u64)
        {
            if matches!(first, None) {
                first = Some(a);
            } else if matches!(second, None) {
                second = Some(a);
            }
        }
    }
    match (first, second) {
        (Some(x), Some(y)) => usage_error(
            &m.spec,
            ParseError::Conflict {
                cmd,
                first: x,
                first_flag: shown_of(&m.spec, &m.hits, x.id as u64),
                second: y,
                second_flag: shown_of(&m.spec, &m.hits, y.id as u64),
            },
        ),
        _ => usage_error(
            &m.spec,
            ParseError::Custom {
                cmd,
                message: Str::lit("only one arm of an option group may be used"),
            },
        ),
    }
}

/// `invalid value 'TEXT' for '--name <NAME>': expected E`, for `field` of `cmd`; the undeclared
/// refusal when `cmd` declares no argument for `field`.
pub fn invalid(
    m: &Matches,
    cmd: CmdId,
    field: &str,
    text: &str,
    expected: &str,
    detail: &str,
) -> Usage {
    match m.spec.find_arg(cmd, field) {
        Some(value) => usage_error(
            &m.spec,
            ParseError::InvalidValue {
                cmd,
                arg: value,
                flag: shown_of(&m.spec, &m.hits, value.id as u64),
                raw: rt::owned(&text),
                expected: rt::owned(&expected),
                detail: rt::owned(&detail),
            },
        ),
        None => undeclared(&m.spec, cmd.id as u64, field),
    }
}
