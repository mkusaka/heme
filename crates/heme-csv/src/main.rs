//! `hcsv`: a Rust port of Blood's `bcsv`. See docs/tools/hcsv.md.
mod cli;
mod columns;
mod fault;
mod number;
mod out;
mod parallel;
mod parse;
mod sidecar;
mod simd;
mod sinks;
mod stream;
mod sys;

use cli::{Action, Command, Input, Options};
use columns::{Columns, Header};
use fault::{Fault, Res, io, usage};
use number::Moments;
use out::Out;
use parallel::Rest;
use parse::Exact;
use sidecar::Sidecar;
use sinks::{Count, Filter, Json, Place, Rewrite, Select, Sink, Slice, Stats};
use std::fs::File;
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;
use stream::{Pieces, Source, Stream};

struct Run<'a> {
    o: &'a Options,
    /// The input, when it is a file.
    file: Option<(&'a File, &'a Path)>,
    pieces: Pieces,
    stream: Stream,
}

impl Run<'_> {
    /// Reads the first record. The flag tells a blank one from none at all.
    fn header(&mut self) -> Res<(Header, bool)> {
        // `headers` answers as soon as the first line arrives.
        let early = self.o.command == Command::Headers;
        loop {
            let eof = self.pieces.eof;
            let piece = if eof { &[] } else { self.pieces.next(early)? };
            if let Some(found) = self.stream.header(piece, eof)? {
                return Ok(found);
            }
        }
    }

    /// What the parallel reader needs to take over from here.
    fn rest(&self, width: usize) -> Option<Rest<'_>> {
        let (file, path) = self.file.filter(|_| self.o.jobs > 1 && !self.pieces.eof)?;
        Some(Rest {
            file,
            path,
            from: self.stream.offset,
            width,
        })
    }

    fn finish(mut self, mut sink: impl Sink) -> Res<()> {
        self.stream.feed(&[], false, &mut sink)?;
        self.stream.drain(&mut self.pieces, &mut sink)?;
        match sink.out() {
            Some(out) => out.flush(),
            None => Ok(()),
        }
    }
}

/// Passes the first record through `sink` as if it were read again.
fn replay(h: &Header, sink: &mut impl Sink) -> Res<()> {
    let record = Exact {
        data: &h.data,
        raw: &h.data,
        spans: &h.spans,
    };
    let place = Place {
        offset: 0,
        line: &|| h.line,
    };
    sink.row(&record, &place)?;
    sink.out().map_or(Ok(()), Out::check)
}

fn print(text: &str) -> Res<()> {
    let mut out = Out::stdout();
    out.buf.extend_from_slice(text.as_bytes());
    out.flush()
}

fn run(o: &Options, source: Source, file: Option<(&File, &Path)>) -> Res<()> {
    let (d, comment) = (o.dialect, o.comment);
    let mut run = Run {
        o,
        file,
        pieces: Pieces::new(source),
        stream: Stream::new(d, comment, o.bom),
    };
    let out = Out::stdout();
    let slice = |out| Slice::new(d, comment, o.start.unwrap_or(0), o.len, out);
    match o.command {
        Command::Dump => return run.finish(Json::arrays(d.quote, true, out)),
        Command::ToTsv => return run.finish(Rewrite::tsv(d, comment, out)),
        Command::Slice if !o.headers => return run.finish(slice(out)),
        Command::ToJson if !o.headers => return run.finish(Json::arrays(d.quote, false, out)),
        _ => {}
    }
    let (h, found) = run.header()?;
    let columns = || Columns::new(&h, d.quote, o.headers);
    match o.command {
        Command::Count => {
            let mut sink = Count(u64::from(found && !o.headers));
            // Finish the current piece before handing over to other threads.
            run.stream.feed(&[], false, &mut sink)?;
            match run.rest(h.spans.len()).and_then(|r| r.count(o)) {
                Some(n) => sink.0 += n,
                None => run.stream.drain(&mut run.pieces, &mut sink)?,
            }
            print(&format!("{}\t{}\n", sink.0, h.spans.len()))
        }
        Command::Stats => {
            let column = columns().one(&o.args[0])?;
            let mut sink = Stats::new(column, d.quote, Moments::default());
            if !o.headers {
                replay(&h, &mut sink)?;
            }
            run.stream.feed(&[], false, &mut sink)?;
            let mut values = sink.values;
            let rest = run.rest(h.spans.len());
            if !rest.is_some_and(|r| r.stats(o, column, &mut values)) {
                run.stream.drain(&mut run.pieces, &mut sink)?;
                values = sink.values;
            }
            print(&values.render())
        }
        Command::Headers => {
            let mut out = out;
            columns::list_names(&h, d.quote, &mut out.buf);
            out.flush()
        }
        Command::Select => {
            let mut sink = Select::new(d, comment, columns().list(&o.args[0])?, out);
            run.stream.eager |= sink.width() > 64;
            if found {
                replay(&h, &mut sink)?;
            }
            run.finish(sink)
        }
        Command::Filter => {
            let column = columns().one(&o.args[0])?;
            let op = o.op.expect("parsed with the command");
            let mut sink = Filter::new(d, comment, column, op, &o.args[2], out);
            if found && o.headers {
                sink.keep(&Exact {
                    data: &h.data,
                    raw: &h.data,
                    spans: &h.spans,
                });
            } else if found {
                replay(&h, &mut sink)?;
            }
            run.finish(sink)
        }
        Command::Slice => {
            let mut head = Slice::new(d, comment, 0, None, out);
            if found {
                replay(&h, &mut head)?;
            }
            run.finish(slice(head.out))
        }
        Command::ToJson => {
            let sink = Json::objects(columns::unique_names(&h, d.quote), d.quote, out);
            run.stream.eager |= sink.key_bytes() > 1024;
            run.finish(sink)
        }
        Command::Index | Command::Dump | Command::ToTsv => unreachable!("handled earlier"),
    }
}

fn start(o: &Options) -> Res<()> {
    let path = match &o.input {
        Input::Implicit if std::io::stdin().is_terminal() => {
            return usage(
                "no input file (pass FILE, pipe stdin, or pass '-' to read from a terminal)",
            );
        }
        Input::Implicit | Input::Stdin => return run(o, Source::stdin(), None),
        Input::File(path) => path,
    };
    if o.command == Command::Index {
        return sidecar::build(o, path);
    }
    let file = File::open(path).map_err(io(path))?;
    if matches!(o.command, Command::Count | Command::Slice)
        && let Some(sidecar) = Sidecar::load(&file, path, o)
    {
        return match o.command {
            Command::Count => print(&format!("{}\t{}\n", sidecar.rows, sidecar.columns)),
            _ => sidecar.slice(&file, o),
        };
    }
    let source = Source::File(file.try_clone().map_err(io(path))?, fault::shown(path));
    run(o, source, Some((&file, path)))
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = cli::parse(&args).and_then(|a| match a {
        Action::Help => print(cli::HELP),
        Action::Version => print(cli::VERSION),
        Action::Run(o) => start(&o),
    });
    match result {
        Ok(()) | Err(Fault::Closed) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("hcsv: {fault}");
            ExitCode::from(2)
        }
    }
}
