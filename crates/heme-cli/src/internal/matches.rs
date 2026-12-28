//! `std/cli/internal/matches.blood`.
use crate::*;

/// Lossless [[std.path.OsPath]] carried by additional multi-arity slot `i` (`0`-based within
/// `extra`, i.e. the second token of a 2-arity option is `i == 0`).
pub(crate) fn hit_extra_os_path(h: &Hit, i: u64) -> OsPath {
    if i < h.raw_extra.len() as u64 {
        rt::OsPath::from_bytes(&h.raw_extra[i as usize])
    } else if i < h.extra.len() as u64 {
        rt::OsPath::from_str(&h.extra[i as usize])
    } else {
        rt::OsPath::new()
    }
}

/// Number of hit positions for argument `arg`, using the index `matches` built (or scanning
/// `hits` when a caller assembled `Matches` by hand), without allocating.
pub fn count_positions_of(m: &Matches, arg: ArgId) -> u64 {
    let idx: u64 = arg.id as u64;
    if m.index.start.len() as u64 > idx + 1 {
        m.index.start[(idx + 1) as usize] - m.index.start[idx as usize]
    } else {
        let mut count: u64 = 0;
        for h in m.hits.iter() {
            if h.arg == arg {
                count += 1;
            }
        }
        count
    }
}

/// Post-last-reset slice of hits for one argument (in `m.index.order` when `indexed`, else
/// directly in `m.hits`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ActiveHits {
    pub(crate) start: u64,
    pub(crate) hi: u64,
    pub(crate) count: u64,
    pub(crate) indexed: bool,
}

/// Finds the hits of `arg` remaining after the last `--no-<option>` reset without allocating.
pub(crate) fn active_hits_of(m: &Matches, arg: ArgId) -> ActiveHits {
    let idx: u64 = arg.id as u64;
    let indexed: bool = m.index.start.len() as u64 > idx + 1;
    let lo: u64 = if indexed {
        m.index.start[idx as usize]
    } else {
        0
    };
    let hi: u64 = if indexed {
        m.index.start[(idx + 1) as usize]
    } else {
        m.hits.len() as u64
    };
    let mut start: u64 = lo;
    let mut count: u64 = 0;
    for i in lo..hi {
        let k: u64 = if indexed {
            m.index.order[i as usize]
        } else {
            i
        };
        if !indexed && m.hits[k as usize].arg.id as u64 != idx {
            continue;
        }
        if m.hits[k as usize].reset {
            start = i + 1;
            count = 0;
        } else {
            count += 1;
        }
    }
    ActiveHits {
        start,
        hi,
        count,
        indexed,
    }
}

/// Number of hits of `arg` remaining after its last reset, using the index `matches` built (or
/// scanning `hits` when a caller assembled `Matches` by hand), without allocating.
pub fn count_active_of(m: &Matches, arg: ArgId) -> u64 {
    active_hits_of(m, arg).count
}

/// Every active occurrence of `field` on `cmd`, in argv order (from `m.index` when built, else
/// `m.hits`), falling back to the field's `env` or declared default when `use_fb` is set and
/// nothing is active. `push_hit` maps a hit position into the output; `fb` does the same for a
/// fallback text.
pub fn collect_active<T>(
    m: &Matches,
    cmd: CmdId,
    field: &str,
    use_fb: bool,
    mut push_hit: impl FnMut(u64, &mut Vec<T>),
    fb: impl FnOnce(Str) -> Option<T>,
) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    let Some(arg) = m.spec.find_arg(cmd, field) else {
        return out;
    };
    let idx: u64 = arg.id as u64;
    let span: ActiveHits = active_hits_of(m, arg);
    if span.count > 0 {
        buf_reserve(&mut out, span.count);
        for i in span.start..span.hi {
            let k: u64 = if span.indexed {
                m.index.order[i as usize]
            } else {
                i
            };
            if !span.indexed && m.hits[k as usize].arg.id as u64 != idx {
                continue;
            }
            push_hit(k, &mut out);
        }
    } else if use_fb && let Some(d) = fallback_text(m, idx) {
        if let Some(v) = fb(d) {
            out.push(v);
        }
    }
    out
}

/// Every positional occurrence of `field` on `cmd` (from `m.index` when built, else `m.hits`),
/// falling back to `map_fb` when none is set, mapped by `map_hit`.
pub(crate) fn collect_positions<T>(
    m: &Matches,
    cmd: CmdId,
    field: &str,
    mut map_hit: impl FnMut(u64) -> T,
    map_fb: impl FnOnce(Str) -> T,
) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    let Some(arg) = m.spec.find_arg(cmd, field) else {
        return out;
    };
    let idx: u64 = arg.id as u64;
    let n: u64 = count_positions_of(m, arg);
    if n > 0 {
        buf_reserve(&mut out, n);
        if m.index.start.len() as u64 > idx + 1 {
            for k in m.index.start[idx as usize]..m.index.start[(idx + 1) as usize] {
                out.push(map_hit(m.index.order[k as usize]));
            }
        } else {
            for k in 0..m.hits.len() as u64 {
                if m.hits[k as usize].arg.id as u64 == idx {
                    out.push(map_hit(k));
                }
            }
        }
    } else if let Some(d) = fallback_text(m, idx) {
        out.push(map_fb(d));
    }
    out
}

/// Index of the first `env_vals` entry matching `a`'s configured `env` variable, or `.None` when
/// `a` has no `env`, is multi-arity (one variable cannot carry a complete token group), or is unset.
pub fn env_fallback_index(a: &Arg, env_vals: &Vec<EnvVal>) -> Option<u64> {
    if arg_arity(a) > 1 || a.opts.env.is_empty() {
        return None;
    }
    for i in 0..env_vals.len() as u64 {
        if env_vals[i as usize].name == a.opts.env {
            return Some(i);
        }
    }
    None
}

/// Returns `arg`'s fallback text when no hit is active: the first matching entry in `m.env_vals`
/// (preserving an empty value), else its declared default, else `.None`. Multi-arity options have
/// no single-string fallback.
pub(crate) fn fallback_text(m: &Matches, arg: u64) -> Option<Str> {
    if arg_arity(&m.spec.args[arg as usize]) > 1 {
        return None;
    }
    if let Some(i) = env_fallback_index(&m.spec.args[arg as usize], &m.env_vals) {
        return Some(m.env_vals[i as usize].value.clone());
    }
    match &m.spec.args[arg as usize].default {
        Some(d) => Some(rt::owned(&d)),
        None => None,
    }
}

/// Every [[std.path.OsPath]] given for `field` of `cmd`, in order; its `env` or declared default
/// when none is set right now; none when `cmd` declares no argument for `field`. Preserves raw
/// non-UTF-8 bytes from [[cli.matches_bytes]] on POSIX and honors `--no-<option>` resets.
pub fn os_paths(m: &Matches, cmd: CmdId, field: &str) -> Vec<OsPath> {
    collect_active::<OsPath>(
        m,
        cmd,
        field,
        true,
        |k, out| {
            out.push(m.hits[k as usize].os_path());
            if !m.hits[k as usize].raw_extra.is_empty() {
                for b in m.hits[k as usize].raw_extra.iter() {
                    out.push(rt::OsPath::from_bytes(b));
                }
            } else {
                for e in m.hits[k as usize].extra.iter() {
                    out.push(rt::OsPath::from_str(e));
                }
            }
        },
        |d| Some(rt::OsPath::from_str(&d)),
    )
}

/// The last [[std.path.OsPath]] given for `field` of `cmd`, or `None` when absent.
pub fn os_path(m: &Matches, cmd: CmdId, field: &str) -> Option<OsPath> {
    let mut ps: Vec<OsPath> = os_paths(m, cmd, field);
    ps.pop()
}

/// The last [[std.path.OsPath]] given for a required `field` of `cmd` (empty when absent).
pub fn os_path_one(m: &Matches, cmd: CmdId, field: &str) -> OsPath {
    match os_path(m, cmd, field) {
        Some(p) => p,
        None => rt::OsPath::new(),
    }
}

/// Every `(name, path)` pair given for a 2-arity `(str, std.path.OsPath)` option `field` of `cmd`,
/// preserving raw OS bytes on the second token on POSIX and honoring `--no-<option>` resets.
pub fn os_path_pairs(m: &Matches, cmd: CmdId, field: &str) -> Vec<(Str, OsPath)> {
    collect_active::<(Str, OsPath)>(
        m,
        cmd,
        field,
        false,
        |k, out| {
            let first: Str = match &m.hits[k as usize].text {
                Some(t) => rt::owned(&t),
                None => Str::new(),
            };
            out.push((first, hit_extra_os_path(&m.hits[k as usize], 0)));
        },
        |_d| None,
    )
}

/// The last `(name, path)` pair given for a 2-arity `(str, std.path.OsPath)` option `field` of `cmd`.
pub fn os_path_pair(m: &Matches, cmd: CmdId, field: &str) -> Option<(Str, OsPath)> {
    let mut ps: Vec<(Str, OsPath)> = os_path_pairs(m, cmd, field);
    ps.pop()
}

/// The last `(name, path)` pair given for a required 2-arity `(str, std.path.OsPath)` option `field`.
pub fn os_path_pair_one(m: &Matches, cmd: CmdId, field: &str) -> (Str, OsPath) {
    match os_path_pair(m, cmd, field) {
        Some(p) => p,
        None => (Str::new(), rt::OsPath::new()),
    }
}

/// Every positional occurrence for `field` of `cmd` as a lossless [[cli.RawOperand]]: preserves
/// raw OS bytes from [[cli.matches_bytes]] on POSIX and carries `after_double_dash` so `-` (stdin)
/// and `-- -` (a file named `-`) stay apart.
pub fn raw_operands(m: &Matches, cmd: CmdId, field: &str) -> Vec<RawOperand> {
    collect_positions::<RawOperand>(
        m,
        cmd,
        field,
        |k| RawOperand {
            path: m.hits[k as usize].os_path(),
            after_double_dash: m.hits[k as usize].after_double_dash,
        },
        |d| RawOperand {
            path: rt::OsPath::from_str(&d),
            after_double_dash: false,
        },
    )
}

/// The last raw positional occurrence for `field` of `cmd`, or `None` when absent.
pub fn raw_operand(m: &Matches, cmd: CmdId, field: &str) -> Option<RawOperand> {
    let mut ops: Vec<RawOperand> = raw_operands(m, cmd, field);
    ops.pop()
}

/// The last raw positional occurrence for a required `field` of `cmd` (an empty path when absent).
pub fn raw_operand_one(m: &Matches, cmd: CmdId, field: &str) -> RawOperand {
    match raw_operand(m, cmd, field) {
        Some(op) => op,
        None => RawOperand {
            path: rt::OsPath::new(),
            after_double_dash: false,
        },
    }
}

/// Every occurrence's values for `field` of `cmd`, grouped per occurrence (each inner `Vec` has
/// `arity` items for a multi-arity option, or `1` for a standard option). A `--no-<option>` reset
/// clears every earlier occurrence, so a reset argument falls back to `env` then its declared
/// default, exactly like [[cli.texts]].
pub fn groups(m: &Matches, cmd: CmdId, field: &str) -> Vec<Vec<Str>> {
    collect_active::<Vec<Str>>(
        m,
        cmd,
        field,
        true,
        |k, out| {
            let mut row: Vec<Str> = Vec::with_capacity(1 + m.hits[k as usize].extra.len());
            row.push(match &m.hits[k as usize].text {
                Some(t) => rt::owned(&t),
                None => Str::lit("true"),
            });
            for e in m.hits[k as usize].extra.iter() {
                row.push(rt::owned(&e));
            }
            out.push(row);
        },
        |d| Some(vec![d]),
    )
}

/// The last occurrence's values for `field` of `cmd`, or `None` when absent.
pub fn group(m: &Matches, cmd: CmdId, field: &str) -> Option<Vec<Str>> {
    let mut gs: Vec<Vec<Str>> = groups(m, cmd, field);
    gs.pop()
}

/// Every `(first, second)` pair given for a 2-arity option `field` of `cmd`, in order; a
/// `--no-<option>` reset clears every pair before it, the way it clears [[cli.texts]].
pub fn pairs(m: &Matches, cmd: CmdId, field: &str) -> Vec<(Str, Str)> {
    collect_active::<(Str, Str)>(
        m,
        cmd,
        field,
        false,
        |k, out| {
            let b: Str = if !m.hits[k as usize].extra.is_empty() {
                m.hits[k as usize].extra[0].clone()
            } else {
                Str::new()
            };
            let first: Str = match &m.hits[k as usize].text {
                Some(t) => rt::owned(&t),
                None => Str::new(),
            };
            out.push((first, b));
        },
        |_d| None,
    )
}

/// The last `(first, second)` pair given for a 2-arity option `field` of `cmd`, or `None`.
pub fn pair(m: &Matches, cmd: CmdId, field: &str) -> Option<(Str, Str)> {
    let mut ps: Vec<(Str, Str)> = pairs(m, cmd, field);
    ps.pop()
}

/// The last `(first, second)` pair given for a required 2-arity option `field` of `cmd`.
pub fn pair_one(m: &Matches, cmd: CmdId, field: &str) -> (Str, Str) {
    match pair(m, cmd, field) {
        Some(p) => p,
        None => (Str::new(), Str::new()),
    }
}

/// Saturating `u8` occurrence count of `field` on `cmd` (clamps at `255`).
pub fn count_u8(m: &Matches, cmd: CmdId, field: &str) -> u8 {
    let n: u64 = count_hits(m, cmd, field);
    if n > u8::MAX as u64 { u8::MAX } else { n as u8 }
}

/// Saturating `u16` occurrence count of `field` on `cmd` (clamps at `65535`).
pub fn count_u16(m: &Matches, cmd: CmdId, field: &str) -> u16 {
    let n: u64 = count_hits(m, cmd, field);
    if n > u16::MAX as u64 {
        u16::MAX
    } else {
        n as u16
    }
}

/// Saturating `u32` occurrence count of `field` on `cmd` (clamps at `4294967295`).
pub fn count_u32(m: &Matches, cmd: CmdId, field: &str) -> u32 {
    let n: u64 = count_hits(m, cmd, field);
    if n > u32::MAX as u64 {
        u32::MAX
    } else {
        n as u32
    }
}

/// The command name of `cmd`.
pub fn cmd_name(m: &Matches, cmd: CmdId) -> Str {
    m.spec.cmds[cmd.id as u64 as usize].name.clone()
}

/// Whether `cmd` is its parent's unnamed default action.
pub fn is_default_cmd(m: &Matches, cmd: CmdId) -> bool {
    m.spec.cmds[cmd.id as u64 as usize].is_default
}
