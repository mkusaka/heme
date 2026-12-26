//! Reads the values of a matched command line.
use crate::error::ParseError;
use crate::parse::Usage;
use crate::spec::{Arg, ArgId, CmdId, EnvVal, Hit, Spec};
use crate::value::Value;

/// What a command line says.
#[derive(Clone, Debug)]
pub struct Matches<'s> {
    pub spec: &'s Spec,
    pub hits: Vec<Hit>,
    /// The commands that were entered, the root first.
    path: Vec<usize>,
    pub env_vals: Vec<EnvVal>,
    /// The hits of argument `a` are `order[start[a]..start[a + 1]]`.
    start: Vec<usize>,
    order: Vec<usize>,
}

/// An operand as it was given.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RawOperand {
    pub path: Vec<u8>,
    /// Tells `-- -`, which is a file, from `-`.
    pub after_double_dash: bool,
}

impl RawOperand {
    /// Whether it means standard input: a `-` before `--`.
    pub fn is_stdin(&self) -> bool {
        self.path == b"-" && !self.after_double_dash
    }
}

/// The value of the variable that stands in for `a`.
pub(crate) fn env_value<'e>(a: &Arg, vals: &'e [EnvVal]) -> Option<&'e str> {
    let name = &a.a.opts.env;
    let own = vals.iter().find(|v| !name.is_empty() && v.name == *name);
    own.filter(|_| a.arity() == 1).map(|v| &v.value[..])
}

impl<'s> Matches<'s> {
    pub(crate) fn new(
        spec: &'s Spec,
        hits: Vec<Hit>,
        path: Vec<usize>,
        env_vals: Vec<EnvVal>,
    ) -> Matches<'s> {
        let mut start = vec![0; spec.args.len() + 1];
        for h in &hits {
            start[h.arg.0 + 1] += 1;
        }
        for k in 1..start.len() {
            start[k] += start[k - 1];
        }
        let mut next = start.clone();
        let mut order = vec![0; hits.len()];
        for (i, h) in hits.iter().enumerate() {
            order[next[h.arg.0]] = i;
            next[h.arg.0] += 1;
        }
        Matches {
            spec,
            hits,
            path,
            env_vals,
            start,
            order,
        }
    }

    fn positions(&self, arg: usize) -> &[usize] {
        &self.order[self.start[arg]..self.start[arg + 1]]
    }
    /// The uses of `field` that no negation took back.
    fn active(&self, cmd: CmdId, field: &str) -> impl Iterator<Item = &Hit> {
        let arg = self.spec.find_arg(cmd, field);
        let all = arg.map_or(&[][..], |a| self.positions(a.0));
        let reset = all.iter().rposition(|i| self.hits[*i].reset);
        all[reset.map_or(0, |r| r + 1)..]
            .iter()
            .map(|i| &self.hits[*i])
    }
    /// The value of an argument that is not given: a variable, or else the default.
    fn fallback(&self, cmd: CmdId, field: &str) -> Option<&str> {
        let a = &self.spec.args[self.spec.find_arg(cmd, field)?.0];
        // One text cannot stand for several values.
        let default = a.a.default.as_deref().filter(|_| a.arity() == 1);
        env_value(a, &self.env_vals).or(default)
    }
    /// Reads every use, or else the fallback.
    fn collect<T>(
        &self,
        cmd: CmdId,
        field: &str,
        read: impl Fn(&Hit, &mut Vec<T>),
        fallback: impl Fn(&str) -> T,
    ) -> Vec<T> {
        let mut out = Vec::new();
        let mut any = false;
        for h in self.active(cmd, field) {
            any = true;
            read(h, &mut out);
        }
        if !any {
            out.extend(self.fallback(cmd, field).map(fallback));
        }
        out
    }

    /// Every value of `field`, a bare flag as `true`. The fallback when there is none.
    pub fn texts(&self, cmd: CmdId, field: &str) -> Vec<String> {
        self.groups(cmd, field).into_iter().flatten().collect()
    }
    /// The last value of `field`.
    pub fn text(&self, cmd: CmdId, field: &str) -> Option<String> {
        self.texts(cmd, field).pop()
    }
    /// Whether a flag is on.
    pub fn has(&self, cmd: CmdId, field: &str) -> bool {
        self.text(cmd, field).as_deref() == Some("true")
    }
    /// The same as [`Matches::texts`], with the values of each use together.
    pub fn groups(&self, cmd: CmdId, field: &str) -> Vec<Vec<String>> {
        let read = |h: &Hit, out: &mut Vec<Vec<String>>| {
            let mut row = vec![h.text.clone().unwrap_or("true".into())];
            row.extend(h.extra.iter().cloned());
            out.push(row);
        };
        self.collect(cmd, field, read, |d| vec![d.into()])
    }
    /// The first two values of each use. There is no fallback.
    pub fn pairs(&self, cmd: CmdId, field: &str) -> Vec<(String, String)> {
        let pair = |h: &Hit| {
            let second = h.extra.first().cloned();
            (
                h.text.clone().unwrap_or_default(),
                second.unwrap_or_default(),
            )
        };
        self.active(cmd, field).map(pair).collect()
    }
    /// Every value of `field` as bytes.
    pub fn os_paths(&self, cmd: CmdId, field: &str) -> Vec<Vec<u8>> {
        let read = |h: &Hit, out: &mut Vec<Vec<u8>>| {
            out.push(h.bytes());
            if h.raw_extra.is_empty() {
                out.extend(h.extra.iter().map(|e| e.as_bytes().to_vec()));
            } else {
                out.extend(h.raw_extra.iter().cloned());
            }
        };
        self.collect(cmd, field, read, |d| d.as_bytes().to_vec())
    }
    /// The first two values of each use, the second one as bytes.
    pub fn os_path_pairs(&self, cmd: CmdId, field: &str) -> Vec<(String, Vec<u8>)> {
        let pair = |h: &Hit| {
            let raw = h.raw_extra.first().cloned();
            let text = || h.extra.first().map(|e| e.as_bytes().to_vec());
            let second = raw.or_else(text).unwrap_or_default();
            (h.text.clone().unwrap_or_default(), second)
        };
        self.active(cmd, field).map(pair).collect()
    }
    /// The operands of `field`.
    pub fn raw_operands(&self, cmd: CmdId, field: &str) -> Vec<RawOperand> {
        let read = |h: &Hit, out: &mut Vec<RawOperand>| {
            out.push(RawOperand {
                path: h.bytes(),
                after_double_dash: h.after_double_dash,
            });
        };
        self.collect(cmd, field, read, |d| RawOperand {
            path: d.into(),
            after_double_dash: false,
        })
    }

    /// The position of every value of `field` on the command line from 1. Expansions have 0.
    pub fn hit_arg_nos(&self, cmd: CmdId, field: &str) -> Vec<usize> {
        let numbers = |h: &Hit| {
            let more = h.extra.len().max(h.raw_extra.len());
            std::iter::repeat_n(h.arg_no, 1 + more)
        };
        self.active(cmd, field).flat_map(numbers).collect()
    }
    /// Whether the `index`-th operand came after `--`.
    pub fn positional_after_dd(&self, index: usize) -> bool {
        let operand = |h: &&Hit| self.spec.args[h.arg.0].is_positional();
        let hit = self.hits.iter().filter(operand).nth(index);
        hit.is_some_and(|h| h.after_double_dash)
    }
    /// How often `field` was given.
    pub fn count(&self, cmd: CmdId, field: &str) -> usize {
        let arg = self.spec.find_arg(cmd, field);
        arg.map_or(0, |a| self.positions(a.0).len())
    }
    pub fn count_u8(&self, cmd: CmdId, field: &str) -> u8 {
        self.count(cmd, field).try_into().unwrap_or(u8::MAX)
    }
    pub fn count_u16(&self, cmd: CmdId, field: &str) -> u16 {
        self.count(cmd, field).try_into().unwrap_or(u16::MAX)
    }
    pub fn count_u32(&self, cmd: CmdId, field: &str) -> u32 {
        self.count(cmd, field).try_into().unwrap_or(u32::MAX)
    }
    /// Which of `fields` was given last.
    pub fn last_of(&self, cmd: CmdId, fields: &[&str]) -> Option<&'s str> {
        let spec = self.spec;
        let mut reset = Vec::new();
        for h in self.hits.iter().rev() {
            let a = &spec.args[h.arg.0];
            if a.cmd != cmd.0 || !fields.contains(&&a.field[..]) {
                continue;
            }
            if h.reset {
                reset.push(h.arg);
            } else if !reset.contains(&h.arg) {
                return Some(&a.field);
            }
        }
        None
    }
    /// The subcommand of `cmd` that was entered, or `cmd`.
    pub fn chosen(&self, cmd: CmdId) -> CmdId {
        let step = self.path.windows(2).rfind(|w| w[0] == cmd.0);
        step.map_or(cmd, |w| CmdId(w[1]))
    }

    /// The value of `field` as a `T`.
    pub fn read<T: Value>(&self, cmd: CmdId, field: &str) -> Result<T, Box<Usage>> {
        T::read(&self.texts(cmd, field))
            .map_err(|e| self.invalid(cmd, field, &e.text, &e.expected, &e.detail))
    }
    /// The error for a value of `field` that the program does not accept.
    pub fn invalid(
        &self,
        cmd: CmdId,
        field: &str,
        text: &str,
        expected: &str,
        detail: &str,
    ) -> Box<Usage> {
        let s = self.spec;
        let Some(arg) = s.find_arg(cmd, field) else {
            let path = s.full_name(cmd.0);
            return s.custom(cmd.0, format!("'{field}' is not an argument of '{path}'"));
        };
        s.error(ParseError::InvalidValue {
            cmd,
            arg,
            flag: s.shown(&self.hits, arg.0),
            raw: text.into(),
            expected: expected.into(),
            detail: detail.into(),
        })
    }
    /// The error for more than one of `fields`.
    pub fn conflicts_of(&self, cmd: CmdId, fields: &[&str]) -> Box<Usage> {
        let s = self.spec;
        let is_on = |a: &ArgId| {
            let last = self.positions(a.0).last();
            last.is_some_and(|i| !self.hits[*i].is_off(&s.args[a.0]))
        };
        let on = fields.iter().filter_map(|f| s.find_arg(cmd, f));
        let on: Vec<ArgId> = on.filter(is_on).collect();
        let [first, second, ..] = on[..] else {
            return s.custom(cmd.0, "only one arm of an option group may be used".into());
        };
        s.error(ParseError::Conflict {
            cmd,
            first,
            first_flag: s.shown(&self.hits, first.0),
            second,
            second_flag: s.shown(&self.hits, second.0),
        })
    }
}
