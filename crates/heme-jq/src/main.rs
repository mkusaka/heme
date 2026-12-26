//! `hjq`: jq 1.8 in Rust, ported from Blood's `bjq`.
mod ast;
mod builtins;
mod cli;
mod eval;
mod format;
mod input;
mod json;
mod jstr;
mod libm;
mod math;
mod num;
mod ops;
mod origin;
mod os;
mod parse;
mod paths;
mod regex;
mod rx;
mod time;
mod value;
mod write;

use ast::Reading;
use cli::{Bad, Cli, Show};
use eval::{Exc, R, Run};
use input::{Asker, Feed, Pause, Sink, Source, Stop};
use json::Mode;
use std::ffi::OsString;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use value::Value;

fn say(s: &str) {
    // A diagnostic that cannot be written is dropped.
    let _ = std::io::stderr().write_all(s.as_bytes());
}

/// Standard output with its own buffer, and what the results so far mean for the exit code.
struct Output {
    file: Result<File, std::io::Error>,
    buf: Vec<u8>,
    fmt: write::Format,
    unbuffered: bool,
    produced: bool,
    truthy: bool,
}

impl Output {
    fn flush(&mut self) -> R {
        if self.buf.is_empty() {
            return Ok(());
        }
        let r = match &mut self.file {
            Ok(f) => f.write_all(&self.buf),
            Err(e) => Err(std::io::Error::from_raw_os_error(
                e.raw_os_error().unwrap_or(0),
            )),
        };
        self.buf.clear();
        r.map_err(|e| {
            os::die_of_sigpipe(&e);
            Exc::Output(os::error_text(&e))
        })
    }

    fn emit(&mut self, v: &Value) -> R {
        write::result(&mut self.buf, v, &self.fmt)?;
        self.wrote(v.truthy())
    }

    fn wrote(&mut self, truthy: bool) -> R {
        self.produced = true;
        self.truthy = truthy;
        if self.unbuffered || self.buf.len() >= write::FLUSH {
            self.flush()?;
        }
        Ok(())
    }
}

struct Session {
    run: Run,
    out: Output,
    failed: bool,
    slurp: bool,
    held: Vec<Value>,
    reading: Reading,
}

impl Session {
    fn evaluate(&mut self, v: Value) -> R {
        let (root, out) = (self.run.prog.root, &mut self.out);
        if self.run.prog.multi(root) {
            return self.run.many(root, &None, v, &mut |x| out.emit(&x));
        }
        match self.run.one(root, &None, v)? {
            Some(x) => out.emit(&x),
            None => Ok(()),
        }
    }

    /// Runs one input. An error is reported and the next input still runs.
    fn deliver(&mut self, v: Value, line: Option<&mut dyn FnMut() -> usize>) -> R {
        let r = self.evaluate(v);
        self.failed = false;
        let Err(Exc::Err(e)) = r else {
            return r;
        };
        if let Some(line) = line {
            self.run.feed.borrow_mut().site.line = line();
        }
        self.report(&e)
    }

    fn report(&mut self, e: &Value) -> R {
        self.out.flush()?;
        let feed = self.run.feed.borrow();
        let site = &feed.site;
        let at = if site.name.is_empty() {
            "<unknown>".into()
        } else {
            format!("{}:{}", site.name, site.line)
        };
        let (note, text) = match e {
            Value::Str(s) => ("", s.to_string()),
            v => (" (not a string)", v.to_json()),
        };
        let text = json::before_nul(&text);
        say(&format!("jq: error (at {at}){note}: {text}\n"));
        self.out.produced = false;
        self.out.truthy = false;
        self.failed = true;
        Ok(())
    }

    fn pulling(&mut self, null_input: bool) -> Result<(), Stop> {
        if null_input {
            return Ok(self.deliver(Value::Null, None)?);
        }
        loop {
            let mut got = self.run.feed.borrow_mut().pull(Asker::Loop);
            if matches!(got, Err(Pause::Wait)) {
                self.idle()?;
                got = self.run.feed.borrow_mut().pull(Asker::LoopAgain);
            }
            let v = match got {
                Ok(Some(v)) => v,
                Err(Pause::Parse(m)) => return Err(Stop::Parse(m)),
                Ok(None) | Err(Pause::Wait) => return Ok(()),
            };
            self.deliver(v, None)?;
            if self.run.feed.borrow().site.had_io {
                return Ok(());
            }
        }
    }

    fn source(&mut self, s: &Source, raw: bool, rest: &mut Vec<u8>) -> Result<(), Stop> {
        {
            let site = &mut self.run.feed.borrow_mut().site;
            site.name = s.name();
            site.line = 0;
        }
        let r = s.open().map_err(Stop::Io).and_then(|mut f| {
            if !raw {
                let how = std::mem::replace(&mut self.reading, Reading::Whole);
                let r = input::stream(&mut f, &how, self);
                self.reading = how;
                let lines = r?;
                if self.slurp {
                    self.run.feed.borrow_mut().site.line = lines;
                }
                return Ok(());
            }
            if !self.slurp {
                return input::stream_raw(&mut f, rest, self);
            }
            let from = rest.len();
            let r = std::io::Read::read_to_end(&mut f, rest);
            let lines = memchr::memchr_iter(b'\n', &rest[from..]).count();
            self.run.feed.borrow_mut().site.line = lines;
            r?;
            Ok(())
        });
        let Err(Stop::Io(e)) = r else {
            return r;
        };
        if !self.slurp {
            self.out.flush()?;
        }
        say(&s.error(&e));
        self.run.feed.borrow_mut().site.had_io = true;
        Ok(())
    }

    fn files(&mut self, sources: &[Source], raw: bool) -> Result<(), Stop> {
        let mut rest = vec![];
        for (i, s) in sources.iter().enumerate() {
            if self.run.feed.borrow().site.had_io && !self.slurp {
                // jq finishes one more iteration after a file it could not open.
                let mut feed = Feed::new(sources[i..].to_vec(), raw, false, Mode::Values, false);
                std::mem::swap(&mut feed.site, &mut self.run.feed.borrow_mut().site);
                self.run.feed.replace(feed);
                self.pulling(false)?;
                break;
            }
            self.source(s, raw, &mut rest)?;
        }
        if raw && (self.slurp || !rest.is_empty()) {
            self.deliver(input::take_line(&mut rest, b""), None)?;
        } else if self.slurp && !raw {
            let all = std::mem::take(&mut self.held);
            self.deliver(Value::arr(all), None)?;
        }
        Ok(())
    }
}

impl Sink for Session {
    fn value(&mut self, v: Value, line: &mut dyn FnMut() -> usize) -> R {
        if self.slurp {
            self.held.push(v);
            return Ok(());
        }
        self.deliver(v, Some(line))
    }
    fn copy(&mut self, text: &[u8]) -> R {
        self.failed = false;
        let mut buf = std::mem::take(&mut self.out.buf);
        let fmt = self.out.fmt;
        write::copy(&mut buf, text, &fmt, |b| {
            std::mem::swap(b, &mut self.out.buf);
            let r = self.out.flush();
            std::mem::swap(b, &mut self.out.buf);
            r
        })?;
        self.out.buf = buf;
        self.out.wrote(!matches!(text[0], b'n' | b'f'))
    }
    fn idle(&mut self) -> R {
        self.out.flush()
    }
}

fn exit_code(n: i64) -> i32 {
    // jq reports a negative status as success.
    i32::try_from(n.clamp(0, 255)).unwrap_or(0)
}

fn parent(p: &Path) -> PathBuf {
    match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.into(),
        _ => ".".into(),
    }
}

fn execute(c: Cli, name: &str) -> i32 {
    let mut out = Output {
        file: os::standard(1),
        buf: vec![],
        fmt: c.fmt,
        unbuffered: c.unbuffered,
        produced: false,
        truthy: false,
    };
    let text = match c.show {
        Show::Run => None,
        Show::Help => Some(cli::HELP),
        Show::Version => Some(cli::VERSION),
        Show::Build => Some(cli::BUILD),
    };
    if let Some(t) = text {
        out.buf.extend_from_slice(t.as_bytes());
        return match out.flush() {
            // Help is best effort, as in jq.
            Err(e) if c.show != Show::Help => failure(e),
            _ => 0,
        };
    }
    let filter = match &c.filter_file {
        None => c.filter.unwrap_or_else(|| ".".into()),
        Some(p) => match std::fs::read(p) {
            Err(e) => {
                let why = os::error_text(&e);
                say(&format!(
                    "{name}: Could not open {}: {why}\n",
                    input::shown(p)
                ));
                return 2;
            }
            Ok(b) => match String::from_utf8(b) {
                Ok(s) => s,
                Err(_) => {
                    say("jq: error: the filter file is not UTF-8\njq: 1 compile error\n");
                    return 3;
                }
            },
        },
    };
    let libs = parse::Libs {
        dirs: c.libraries.clone(),
        origin: parent(Path::new(name)),
        home: std::env::var_os("HOME").map_or(".".into(), PathBuf::from),
    };
    let mut prog = match parse::compile(&filter, c.vars, &libs) {
        Ok(p) => p,
        Err(f) => {
            say(&(f.text() + "\n"));
            return 3;
        }
    };
    if let Some(p) = &c.filter_file {
        let full = p.canonicalize().unwrap_or(p.clone());
        prog.origin_dir = input::shown(&parent(&full));
    }
    prog.libraries = c.libraries;
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    out.fmt.color = !c.mono && (c.color || (os::is_tty(1) && !no_color));
    let sources = if c.files.is_empty() {
        vec![Source::Stdin]
    } else {
        c.files
    };
    let events = c.fmt.seq || c.mode != Mode::Values;
    let pull = prog.reads_source() || (!c.raw_input && events);
    let feed = if pull {
        Feed::new(sources.clone(), c.raw_input, c.slurp, c.mode, c.fmt.seq)
    } else {
        Feed::new(vec![], false, false, Mode::Values, false)
    };
    let f = &out.fmt;
    let reading = match prog.reading() {
        _ if c.slurp => Reading::Whole,
        Reading::Copy if f.color || f.sorted || f.ascii => Reading::Whole,
        r => r,
    };
    // The program lives until exit, so evaluation can borrow it freely.
    let prog = Box::leak(Box::new(prog));
    let mut s = Session {
        run: Run::new(prog, libs, feed),
        out,
        failed: false,
        slurp: c.slurp,
        held: vec![],
        reading,
    };
    let r = if pull {
        s.pulling(c.null_input)
    } else if c.null_input {
        s.deliver(Value::Null, None).map_err(Stop::Exc)
    } else {
        s.files(&sources, c.raw_input)
    };
    let had_io = s.run.feed.borrow().site.had_io;
    let code = match r {
        Ok(()) => None,
        Err(Stop::Exc(Exc::Halt(n))) => Some(exit_code(if c.exit_status { n.abs() } else { n })),
        Err(Stop::Exc(Exc::Output(m))) => return failure(Exc::Output(m)),
        Err(Stop::Parse(m)) => {
            if let Err(e) = s.out.flush() {
                return failure(e);
            }
            say(&format!("jq: parse error: {m}\n"));
            return if had_io { 2 } else { 5 };
        }
        // `source` reports read errors, and `deliver` evaluation errors.
        Err(Stop::Io(_) | Stop::Exc(_)) => Some(5),
    };
    if let Err(e) = s.out.flush() {
        return failure(e);
    }
    // Exiting frees everything at once.
    let (failed, produced, truthy) = (s.failed, s.out.produced, s.out.truthy);
    std::mem::forget(s);
    match code {
        Some(n) => n,
        None if had_io => 2,
        None if failed => 5,
        None if !c.exit_status => 0,
        None if !produced => 4,
        None => i32::from(!truthy),
    }
}

fn failure(e: Exc) -> i32 {
    if let Exc::Output(m) = e {
        say(&format!("jq: error: writing output failed: {m}\n"));
    }
    2
}

fn run() -> i32 {
    let mut argv: Vec<OsString> = std::env::args_os().collect();
    let name = if argv.is_empty() {
        "hjq".into()
    } else {
        argv.remove(0)
    };
    let shown = name.to_string_lossy();
    match cli::parse(&argv) {
        Ok(c) => execute(c, &shown),
        Err(Bad::File(m)) => {
            say(&format!("{shown}: {m}\n"));
            2
        }
        Err(Bad::Usage(m)) => {
            say(&format!(
                "{shown}: {m}\nUse {shown} --help for help with command-line options,\nor see the jq manpage, or online docs  at https://jqlang.github.io/jq\n"
            ));
            2
        }
    }
}

fn main() {
    os::restore_sigpipe();
    // Evaluation recurses natively, so it needs far more stack than the main thread has. The
    // pages are only reserved until they are used.
    for mb in [1024, 256, 64] {
        let t = std::thread::Builder::new().stack_size(mb << 20);
        if let Ok(t) = t.spawn(|| std::process::exit(run())) {
            // The thread exits the process; a panic is the only way back.
            let _ = t.join();
            std::process::exit(5);
        }
    }
    say("hjq: cannot allocate a stack\n");
    std::process::exit(5);
}
