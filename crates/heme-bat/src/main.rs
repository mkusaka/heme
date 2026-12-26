//! `hbat`: a `cat` clone with syntax highlighting, git change marks, line ranges and a pager.
mod ansi;
mod app;
mod buf;
mod cli;
mod detect;
mod input;
mod lex;
mod lut;
mod render;
mod simd;
mod sink;
#[cfg(test)]
mod tests;
mod theme;
mod types;
mod watch;
mod width;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    app::exec(&args, &mut app::Host::process()).into()
}
