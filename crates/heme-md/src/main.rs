//! `hmd`: renders Markdown as ANSI for a terminal or as HTML, streaming files and pipes.
mod app;
#[cfg(test)]
mod bmd_tests;
mod cli;
mod startup;
mod sys;

use std::process::ExitCode;

fn main() -> ExitCode {
    let words = std::env::args_os().skip(1).collect();
    app::exec(words, &sys::SystemFs, &mut sys::SystemStdio::default()).into()
}
