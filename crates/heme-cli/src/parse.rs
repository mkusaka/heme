//! The entry points: [`Spec::matches`], [`Spec::prescan`], and what to print when a program ends
//! before it starts.
use crate::complete::Shell;
use crate::error::ParseError;
use crate::help::HelpLevel;
use crate::hits::{Matching, set_hits};
use crate::matches::Matches;
use crate::scan::{Event, Next, Scan, Spelled, Take, Word};
use crate::spec::{ArgId, CmdId, EnvVal, Hit, ROOT, Spec};
use std::io::Write;

/// Why there is nothing to run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UsageKind {
    Help(HelpLevel),
    Version,
    Completion(Shell),
    Error(ParseError),
}

/// What a program prints instead of running.
#[derive(Clone, Debug)]
pub struct Usage {
    /// The whole text.
    pub message: String,
    /// The usage line of the command.
    pub usage: String,
    /// The exit code: 0, or 2 for an error.
    pub code: u8,
    pub kind: UsageKind,
}

impl Usage {
    /// An error that the program found itself.
    pub fn refuse(message: &str) -> Usage {
        let message = message.to_string();
        Usage {
            message: message.clone(),
            usage: String::new(),
            code: 2,
            kind: UsageKind::Error(ParseError::Custom { cmd: ROOT, message }),
        }
    }
    /// Writes an error to `err` and everything else to `out`. Returns the exit code.
    pub fn write(&self, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
        // There is no one left to tell when this fails.
        let _ = if self.code == 0 {
            out.write_all(self.message.as_bytes())
                .and_then(|()| out.flush())
        } else {
            writeln!(err, "{}", self.message.trim_end())
        };
        self.code
    }
    /// Prints it and returns the exit code.
    pub fn report(&self) -> u8 {
        self.write(&mut std::io::stdout(), &mut std::io::stderr())
    }
}

impl Spec {
    pub(crate) fn help_usage(&self, cmd: CmdId, level: HelpLevel) -> Usage {
        Usage {
            message: self.help(cmd, level),
            usage: self.usage(cmd),
            code: 0,
            kind: UsageKind::Help(level),
        }
    }
    pub(crate) fn version_usage(&self, cmd: CmdId) -> Usage {
        let end = if self.version.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        Usage {
            message: format!("{}{end}", self.version),
            usage: self.usage(cmd),
            code: 0,
            kind: UsageKind::Version,
        }
    }
    pub(crate) fn completion_usage(
        &self,
        cmd: CmdId,
        shell: &str,
    ) -> Result<Box<Usage>, Box<Usage>> {
        let Some(shell) = Shell::parse(shell) else {
            return Err(self.custom(
                cmd.0,
                format!("invalid value '{shell}' for '--completions': expected bash, zsh or fish"),
            ));
        };
        Ok(Box::new(Usage {
            message: self.complete(shell),
            usage: self.usage(cmd),
            code: 0,
            kind: UsageKind::Completion(shell),
        }))
    }

    /// Reads words that are text.
    pub fn matches(&self, args: &[impl AsRef<str>]) -> Result<Matches<'_>, Box<Usage>> {
        let words = |i: usize| Word::text(args[i].as_ref());
        self.run(args.len(), &words, true, &|_| None)
    }
    /// Reads the words of a process. Only paths may be something else than UTF-8.
    pub fn matches_bytes(&self, args: &[Vec<u8>]) -> Result<Matches<'_>, Box<Usage>> {
        self.matches_env(args, &|_| None)
    }
    /// The same, and `env` gives the values of variables that stand in for arguments.
    pub fn matches_env(
        &self,
        args: &[Vec<u8>],
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Matches<'_>, Box<Usage>> {
        let words = |i: usize| Word {
            bytes: &args[i],
            text: None,
        };
        self.run(args.len(), &words, true, env)
    }

    /// `raw` lets paths be something else than UTF-8.
    pub(crate) fn run<'a>(
        &self,
        count: usize,
        words: &dyn Fn(usize) -> Word<'a>,
        raw: bool,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Matches<'_>, Box<Usage>> {
        let mut scan = Scan::new(self);
        let mut m = Matching::new(self, raw);
        let mut expanded = String::new();
        let mut current = None;
        loop {
            match scan.advance(count) {
                Next::Same => {}
                Next::Done => break,
                Next::Budget => return Err(m.over_budget()),
                Next::Expanded(word) => {
                    expanded = word;
                    current = None;
                    m.arg_no = 0;
                }
                Next::Arg(i) => {
                    current = Some(words(i));
                    m.arg_no = i + 1;
                }
            }
            let word = current.unwrap_or(Word::text(&expanded));
            let event = scan.step(self, word);
            m.cmd = scan.cmd;
            m.event(word, &scan.path, event)?;
        }
        if let Some(info) = m.info {
            return Err(info);
        }
        if let Some(p) = &m.pending {
            return m.fail(ParseError::MissingValue {
                cmd: CmdId(m.cmd),
                arg: p.arg.map(ArgId),
                flag: p.shown.clone(),
                need: p.need as u8,
                got: p.values.len() as u8,
            });
        }
        let below = self.default_chain(m.cmd).split_off(1);
        m.cmd = below.last().copied().unwrap_or(m.cmd);
        scan.path.extend(below);

        let active = m.active();
        m.relations(&active)?;
        let env_vals: Vec<EnvVal> = self.args.iter().filter_map(|a| sample(a, env)).collect();
        let cmd = CmdId(m.cmd);
        let early = |(a, on): (&crate::Arg, &bool)| *on && a.a.opts.early_exit;
        if !self.args.iter().zip(&active).any(early) {
            let missing = |i: &usize| {
                let a = &self.args[*i];
                a.is_required()
                    && scan.path.contains(&a.cmd)
                    && set_hits(&m.hits, *i) == 0
                    && crate::matches::env_value(a, &env_vals).is_none()
            };
            let args: Vec<ArgId> = (0..self.args.len()).filter(missing).map(ArgId).collect();
            if !args.is_empty() {
                return m.fail(ParseError::MissingRequired { cmd, args });
            }
            if self.has_children(m.cmd) {
                return m.fail(ParseError::MissingSubcommand { cmd });
            }
        }
        Ok(Matches::new(self, m.hits, scan.path, env_vals))
    }

    /// The uses of every argument with `prescan`, in order and without errors. For a program that
    /// has to know them before it can put the command line together. It ends at `--`.
    pub fn prescan(&self, args: &[impl AsRef<str>]) -> Vec<Hit> {
        let mut scan = Scan::new(self);
        let mut out = Vec::new();
        // An option whose values are still to come, and how many.
        let mut held: Option<(Hit, usize)> = None;
        let mut expanded = String::new();
        let mut current = None;
        loop {
            match scan.advance(args.len()) {
                Next::Same => {}
                Next::Done | Next::Budget => break,
                Next::Expanded(word) => {
                    expanded = word;
                    current = None;
                }
                Next::Arg(i) => current = Some(args[i].as_ref()),
            }
            let word = current.unwrap_or(&expanded);
            let shown = |name: Spelled| match name {
                Spelled::Whole => word.to_string(),
                Spelled::Long(end) => word[..end].to_string(),
                Spelled::Short(from, to) => format!("-{}", &word[from..to]),
            };
            let goes_on = match scan.step(self, Word::text(word)) {
                Event::Value => {
                    if let Some((mut hit, need)) = held.take() {
                        match hit.text {
                            None => hit.text = Some(word.into()),
                            Some(_) => hit.extra.push(word.into()),
                        }
                        if need > 1 {
                            held = Some((hit, need - 1));
                        } else {
                            out.push(hit);
                        }
                    }
                    true
                }
                Event::EndOfOptions => false,
                Event::Arg {
                    arg,
                    name,
                    take,
                    value,
                    fits,
                } => {
                    if self.args[arg].a.opts.prescan {
                        let text = match take {
                            Take::Fallback => Some(self.args[arg].a.opts.default_missing.clone()),
                            // An alias that is a whole argument has no value in itself.
                            _ => value.map(|at| word[at..].into()),
                        };
                        let hit = Hit::new(arg, text, &shown(name), 0);
                        match take {
                            Take::Words(n) | Take::Inline(n) if n > 0 => held = Some((hit, n)),
                            _ => out.push(hit),
                        }
                    }
                    fits
                }
                Event::Negated { arg, name, .. } => {
                    if self.args[arg].a.opts.prescan {
                        let reset = self.args[arg].kind.takes_value();
                        let text = (!reset).then(|| "false".to_string());
                        let mut hit = Hit::new(arg, text, &shown(name), 0);
                        hit.reset = reset;
                        out.push(hit);
                    }
                    true
                }
                Event::Word(placed, _) => !placed.absorbs,
                _ => true,
            };
            if !goes_on {
                break;
            }
        }
        // The command line ended before the option had all its values.
        out.extend(held.map(|(hit, _)| hit));
        out
    }
}

fn sample(a: &crate::Arg, env: &dyn Fn(&str) -> Option<String>) -> Option<EnvVal> {
    let name = &a.a.opts.env;
    // One text cannot stand for several values.
    if name.is_empty() || a.arity() > 1 {
        return None;
    }
    Some(EnvVal {
        name: name.clone(),
        value: env(name)?,
    })
}
