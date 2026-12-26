//! `hcsv`: a Rust port of Blood's `bcsv`. See docs/tools/hcsv.md.
mod cli;
mod fault;
mod host;
mod index;
mod ops;
mod out;
mod sys;
#[cfg(test)]
mod tests;

use cli::{Action, Command, Input, Opts};
use fault::{Fault, Res, io, shown, usage};
use host::{Host, System};
use ops::stream;
use std::ffi::OsString;
use std::io::Read;
use std::process::ExitCode;

fn start(host: &mut dyn Host, o: Opts) -> Res<()> {
    let path = match &o.input {
        Input::Implicit if host.is_tty() => {
            return usage(
                "no input file (pass FILE, pipe stdin, or pass '-' to read from a terminal)",
            );
        }
        Input::Implicit | Input::Stdin => {
            return stream::run(host, o, "<stdin>", |h, buf| h.read_in(buf), |_, _| false);
        }
        Input::File(path) => path.clone(),
    };
    if o.command == Command::Index {
        return index::build(host, &o, &path);
    }
    let file = host.open(&path).map_err(io(&path))?;
    if o.command == Command::Count && index::count(host, &file, &o)?
        || o.command == Command::Slice && index::slice(host, &file, &o)?
    {
        return Ok(());
    }
    stream::run(
        host,
        o,
        &shown(&path),
        |_, buf| (&file).read(buf),
        |host, st| host.reduce(&file, &path, st),
    )
}

fn run(host: &mut dyn Host, args: &[OsString]) -> Res<()> {
    match cli::parse(args)? {
        Action::Help => out::write(host, cli::HELP.as_bytes()),
        Action::Version => out::write(host, cli::VERSION.as_bytes()),
        Action::Run(o) => start(host, *o),
    }
}

/// Runs a command line and returns its exit code.
fn exec(host: &mut dyn Host, args: &[OsString]) -> u8 {
    match run(host, args) {
        Ok(()) | Err(Fault::Closed) => 0,
        Err(fault) => {
            host.write_err(&format!("hcsv: {fault}"));
            2
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ExitCode::from(exec(&mut System, &args))
}
