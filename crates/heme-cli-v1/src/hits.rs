//! Turns what the scanner reads into hits, and checks how arguments relate to each other.
use crate::error::ParseError;
use crate::parse::Usage;
use crate::scan::{Builtin, Event, Long, Mode, Placed, Spelled, Take, Word};
use crate::spec::{Arg, ArgId, CmdId, Hit, Kind, Spec};
use crate::{Utf8Error, help::HelpLevel};

type Checked<T> = Result<T, Box<Usage>>;

/// Values that are still to come.
pub(crate) struct Pending {
    /// `None` for `--completions`.
    pub arg: Option<usize>,
    pub shown: String,
    pub need: usize,
    pub values: Vec<Vec<u8>>,
}

/// The state of matching a command line.
pub(crate) struct Matching<'s> {
    pub s: &'s Spec,
    pub hits: Vec<Hit>,
    pub pending: Option<Pending>,
    /// What the first of `--help`, `--version` and `--completions` answers. Mistakes after it do
    /// not count.
    pub info: Option<Box<Usage>>,
    /// An unknown option was let through because of `info`.
    unknown: bool,
    /// Paths do not have to be UTF-8.
    raw: bool,
    pub cmd: usize,
    /// The position of the current word from 1, or 0 for an expansion.
    pub arg_no: usize,
}

/// The parts of `bytes` between the `by`.
fn split<'a>(bytes: &'a [u8], by: &str) -> Vec<&'a [u8]> {
    let by = by.as_bytes();
    let (mut out, mut rest) = (Vec::new(), bytes);
    while !by.is_empty()
        && let Some(at) = rest.windows(by.len()).position(|w| w == by)
    {
        out.push(&rest[..at]);
        rest = &rest[at + by.len()..];
    }
    out.push(rest);
    out
}

/// The hits of `arg` since it was last taken back.
pub(crate) fn set_hits(hits: &[Hit], arg: usize) -> usize {
    let own = hits.iter().rev().filter(|h| h.arg.0 == arg);
    own.take_while(|h| !h.reset).count()
}

impl<'s> Matching<'s> {
    pub fn new(s: &'s Spec, raw: bool) -> Matching<'s> {
        Matching {
            s,
            hits: Vec::new(),
            pending: None,
            info: None,
            unknown: false,
            raw,
            cmd: 0,
            arg_no: 0,
        }
    }

    pub fn fail<T>(&self, err: ParseError) -> Checked<T> {
        Err(self.s.error(err))
    }
    fn id(&self) -> CmdId {
        CmdId(self.cmd)
    }

    /// A part of the current word that starts at `base`.
    fn text<'a>(&self, w: Word<'a>, base: usize) -> Checked<&'a str> {
        if let Some(t) = w.text {
            return Ok(t);
        }
        std::str::from_utf8(w.bytes).map_err(|e| {
            let e = Utf8Error::of(self.arg_no, base, w.bytes, e);
            self.s.custom(self.cmd, e.to_string())
        })
    }
    /// Checks a value, which only some arguments take as any bytes.
    fn check(&self, a: &Arg, slot: usize, w: Word, base: usize) -> Checked<()> {
        let o = &a.a.opts;
        let any = o.raw_bytes || o.raw_pair_value && slot == 1;
        if !(any && self.raw && !self.unknown) {
            self.text(w, base)?;
        }
        Ok(())
    }

    /// Whether `arg` can be given here. A mistake after `--help` is dropped without an error.
    fn allows(&self, arg: usize, shown: &str) -> Checked<bool> {
        let a = &self.s.args[arg];
        let once = matches!(a.kind, Kind::One | Kind::Maybe) && !a.a.last_wins;
        if !once || set_hits(&self.hits, arg) == 0 {
            return Ok(true);
        }
        if self.info.is_some() {
            return Ok(false);
        }
        self.fail(ParseError::Duplicate {
            cmd: self.id(),
            arg: ArgId(arg),
            flag: shown.into(),
        })
    }
    fn hit(&mut self, arg: usize, text: Option<&str>, shown: &str) -> Checked<()> {
        if self.allows(arg, shown)? {
            let text = text.map(str::to_string);
            self.hits.push(Hit::new(arg, text, shown, self.arg_no));
        }
        Ok(())
    }
    fn hit_values(&mut self, arg: usize, values: Vec<Vec<u8>>, shown: &str) -> Checked<()> {
        if !self.allows(arg, shown)? {
            return Ok(());
        }
        let mut hit = Hit::new(arg, None, shown, self.arg_no);
        let texts: Result<Vec<String>, _> = values.iter().cloned().map(String::from_utf8).collect();
        let mut values = values.into_iter();
        match texts {
            Ok(texts) => {
                let mut texts = texts.into_iter();
                hit.text = texts.next();
                hit.extra = texts.collect();
            }
            Err(_) => {
                let first = values.next().unwrap_or_default();
                hit.text = String::from_utf8(first.clone()).ok();
                hit.raw = Some(first);
                hit.raw_extra = values.collect();
            }
        }
        self.hits.push(hit);
        Ok(())
    }
    /// A checked value of an argument that takes one.
    fn hit_value(&mut self, arg: usize, value: &[u8], shown: &str) -> Checked<()> {
        let parts = split(value, &self.s.args[arg].a.opts.delimiter);
        let parts = parts.into_iter().map(<[u8]>::to_vec).collect();
        self.hit_values(arg, parts, shown)
    }
    fn negate(&mut self, arg: usize, shown: &str) -> Checked<()> {
        if !self.s.args[arg].kind.takes_value() {
            return self.hit(arg, Some("false"), shown);
        }
        let mut hit = Hit::new(arg, None, shown, self.arg_no);
        hit.reset = true;
        self.hits.push(hit);
        Ok(())
    }

    /// The error for a word that nothing takes.
    fn unexpected<T>(&self, word: &str) -> Checked<T> {
        self.fail(if crate::scan::is_word(word) {
            ParseError::UnexpectedArgument {
                cmd: self.id(),
                token: word.into(),
            }
        } else {
            self.s.unknown_flag(self.id(), word)
        })
    }
    fn unexpected_value(&self, arg: Option<usize>, flag: &str, value: &str) -> Checked<()> {
        if self.info.is_some() {
            return Ok(());
        }
        self.fail(ParseError::UnexpectedValue {
            cmd: self.id(),
            arg: arg.map(ArgId),
            flag: flag.into(),
            value: value.into(),
        })
    }
    pub fn over_budget(&self) -> Box<Usage> {
        let message = format!(
            "argument expansion ran past the {}-token budget (an 'expand' cycle?)",
            crate::scan::EXPAND_BUDGET
        );
        self.s.custom(self.cmd, message)
    }

    fn help(&mut self, level: HelpLevel) {
        if self.info.is_none() {
            self.info = Some(Box::new(self.s.help_usage(self.id(), level)));
        }
    }
    fn completions(&mut self, shell: &str) -> Checked<()> {
        if self.info.is_none() {
            self.info = Some(self.s.completion_usage(self.id(), shell)?);
        }
        Ok(())
    }

    /// The option as it was written.
    fn spelled(&self, w: Word, name: Spelled) -> Checked<String> {
        let (dashes, from, to) = match name {
            Spelled::Whole => return Ok(self.text(w, 0)?.into()),
            Spelled::Long(end) => ("--", 2, end),
            Spelled::Short(from, to) => ("-", from, to),
        };
        Ok(format!("{dashes}{}", self.text(w.part(from, to), from)?))
    }
    /// The value of `--name=value`.
    fn inline<'a>(&self, w: Word<'a>, at: usize) -> Checked<&'a str> {
        self.text(w.part(at, w.bytes.len()), at)
    }

    pub fn event(&mut self, w: Word, path: &[usize], event: Event) -> Checked<()> {
        match event {
            Event::Value => self.value(w),
            Event::EndOfOptions => Ok(()),
            Event::Builtin(Builtin::Help(level)) => {
                self.help(level);
                Ok(())
            }
            Event::Builtin(Builtin::Version) => {
                if self.info.is_none() {
                    self.info = Some(Box::new(self.s.version_usage(self.id())));
                }
                Ok(())
            }
            Event::Builtin(Builtin::Completions) => {
                self.pending = Some(Pending {
                    arg: None,
                    shown: "--completions".into(),
                    need: 1,
                    values: Vec::new(),
                });
                Ok(())
            }
            Event::Arg {
                arg,
                name,
                take,
                value,
                fits,
            } => {
                let shown = self.spelled(w, name)?;
                if take != Take::Flag {
                    return self.option(w, arg, shown, take, value);
                }
                match value {
                    None => self.hit(arg, None, &shown)?,
                    Some(at) => self.flag_value(arg, &shown, self.inline(w, at)?)?,
                }
                if fits {
                    Ok(())
                } else {
                    Err(self.over_budget())
                }
            }
            Event::Negated { arg, name, value } => {
                let shown = self.spelled(w, name)?;
                match value {
                    None => self.negate(arg, &shown),
                    Some(at) => self.unexpected_value(Some(arg), &shown, self.inline(w, at)?),
                }
            }
            Event::LongEmpty => {
                let word = self.text(w, 0)?;
                self.unknown_option(word)
            }
            Event::LongBroken(l) => self.text(w.part(2, l.end), 2).map(|_| ()),
            Event::LongUnknown(l) => self.long_unknown(w, l),
            Event::ShortBroken(at) => self.inline(w, at).map(|_| ()),
            Event::ShortUnknown(at, next) => {
                if self.info.is_some() {
                    self.unknown = true;
                    self.inline(w, next).map(|_| ())
                } else {
                    let shown = self.spelled(w, Spelled::Short(at, next))?;
                    self.unexpected(&shown)
                }
            }
            Event::Word(placed, mode) => self.word(w, path, placed, mode),
        }
    }

    fn unknown_option(&mut self, word: &str) -> Checked<()> {
        if self.info.is_none() {
            return self.unexpected(word);
        }
        self.unknown = true;
        Ok(())
    }
    fn long_unknown(&mut self, w: Word, l: Long) -> Checked<()> {
        let shown = self.spelled(w, Spelled::Long(l.end))?;
        let Some(at) = l.value else {
            return self.unknown_option(&shown);
        };
        let value = self.inline(w, at)?;
        match &shown[..] {
            "--completions" => self.completions(value),
            "--help" | "--help-all" => self.unexpected_value(None, &shown, value),
            "--version" if !self.s.version.is_empty() => self.unexpected_value(None, &shown, value),
            _ => self.unknown_option(&shown),
        }
    }

    fn flag_value(&mut self, arg: usize, shown: &str, value: &str) -> Checked<()> {
        if self.s.args[arg].kind != Kind::Toggle {
            self.unexpected_value(Some(arg), shown, value)
        } else if value == "true" || value == "false" {
            self.hit(arg, Some(value), shown)
        } else if self.info.is_some() {
            Ok(())
        } else {
            self.fail(ParseError::InvalidValue {
                cmd: self.id(),
                arg: ArgId(arg),
                flag: shown.into(),
                raw: value.into(),
                expected: "true or false".into(),
                detail: String::new(),
            })
        }
    }
    fn option(
        &mut self,
        w: Word,
        arg: usize,
        shown: String,
        take: Take,
        value: Option<usize>,
    ) -> Checked<()> {
        let a = &self.s.args[arg];
        let mut values = Vec::new();
        let need = match take {
            Take::Flag => return Ok(()),
            Take::Fallback => {
                return self.hit_value(arg, a.a.opts.default_missing.as_bytes(), &shown);
            }
            Take::Words(need) => need,
            Take::Inline(more) => {
                let at = value.unwrap_or(w.bytes.len());
                let part = w.part(at, w.bytes.len());
                self.check(a, 0, part, at)?;
                if more == 0 {
                    return self.hit_value(arg, part.bytes, &shown);
                }
                values.push(part.bytes.to_vec());
                more + 1
            }
        };
        self.pending = Some(Pending {
            arg: Some(arg),
            shown,
            need,
            values,
        });
        Ok(())
    }
    fn value(&mut self, w: Word) -> Checked<()> {
        let Some(mut p) = self.pending.take() else {
            return Ok(());
        };
        let Some(arg) = p.arg else {
            let shell = self.text(w, 0)?;
            return self.completions(shell);
        };
        self.check(&self.s.args[arg], p.values.len(), w, 0)?;
        if p.need == 1 {
            return self.hit_value(arg, w.bytes, &p.shown);
        }
        p.values.push(w.bytes.to_vec());
        if p.values.len() == p.need {
            return self.hit_values(arg, p.values, &p.shown);
        }
        self.pending = Some(p);
        Ok(())
    }

    fn word(&mut self, w: Word, path: &[usize], placed: Placed, mode: Mode) -> Checked<()> {
        if placed.named {
            // Options before a subcommand have to belong to it or to a command above it.
            let stray = |h: &&Hit| !path.contains(&self.s.args[h.arg.0].cmd);
            return match self.hits.iter().find(stray) {
                Some(h) if self.info.is_none() => self.unexpected(&h.shown),
                _ => Ok(()),
            };
        }
        let Some(arg) = placed.operand else {
            let word = self.text(w, 0)?;
            if self.info.is_some() {
                return Ok(());
            }
            let cmd = self.id();
            if mode != Mode::Options {
                let token = word.into();
                return self.fail(ParseError::UnexpectedArgument { cmd, token });
            }
            if self.s.has_children(self.cmd) && self.s.positionals(self.cmd).is_empty() {
                return self.fail(self.s.unknown_subcommand(cmd, word));
            }
            return self.unexpected(word);
        };
        self.check(&self.s.args[arg], 0, w, 0)?;
        let text = String::from_utf8(w.bytes.to_vec()).ok();
        let mut hit = Hit::new(arg, text, "", self.arg_no);
        hit.after_double_dash = mode == Mode::AfterDoubleDash;
        hit.raw = hit.text.is_none().then(|| w.bytes.to_vec());
        self.hits.push(hit);
        Ok(())
    }

    /// Which arguments are set after the whole command line.
    pub fn active(&self) -> Vec<bool> {
        let mut on = vec![false; self.s.args.len()];
        for h in &self.hits {
            on[h.arg.0] = !h.is_off(&self.s.args[h.arg.0]);
        }
        on
    }
    /// Checks what the arguments that are set require and refuse.
    pub fn relations(&self, active: &[bool]) -> Checked<()> {
        let s = self.s;
        let cmd = self.id();
        for (i, a) in s.args.iter().enumerate().filter(|(i, _)| active[*i]) {
            let sibling = |field: &String| s.find_arg(CmdId(a.cmd), field);
            for other in a.a.opts.require.iter().filter_map(sibling) {
                if !active[other.0] {
                    return self.fail(ParseError::MissingDependency {
                        cmd,
                        arg: ArgId(i),
                        flag: s.shown(&self.hits, i),
                        required: other,
                    });
                }
            }
            for other in a.a.opts.conflicts.iter().filter_map(sibling) {
                if active[other.0] {
                    return self.fail(ParseError::Conflict {
                        cmd,
                        first: ArgId(i),
                        first_flag: s.shown(&self.hits, i),
                        second: other,
                        second_flag: s.shown(&self.hits, other.0),
                    });
                }
            }
        }
        Ok(())
    }
}
