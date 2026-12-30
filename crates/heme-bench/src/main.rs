//! `apps/bbench/main.blood`.
use crate::*;

pub(crate) fn write_artifact_file(path: &str, content: &str, flag_name: &str) -> Result<(), Str> {
let raw: Vec<u8> = content.as_bytes().to_vec();
match 'try_1: {
match rt::fs_ops::ensure_parent(path) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
match rt::fs_ops::write_atomic(path, &raw) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(Errno { code }) => Err(rt::text(&[&"failed writing ", &flag_name, &" '", &path, &"': ", &rt::Errno::message(Errno { code })])), }
}

pub fn exec_raw(raw: &[Bytes]) -> u8 {
let words: Vec<Str> = match heme_cli::decode_words(raw) { Ok(v) => v, Err(err) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hbench: ", &err.message()]));
return 2;
}, };
exec_words(&words)
}

/// Testable CLI entry seam taking argv words (excluding `argv[0]`).
/// Exit codes: `0` success (or `EPIPE`), `1` output parity mismatch or child failure, `2` usage, I/O, or preflight gate error.
pub fn exec_words(words: &Vec<Str>) -> u8 {
let opts: BenchOptions = match parse_cli(words) { Ok(v) => v, Err(u) => return match u.kind {
heme_cli::UsageKind::Help(_) | heme_cli::UsageKind::Version | heme_cli::UsageKind::Completion(_) => {
let wrote: Result<bool, Str> = match 'try_2: {
Ok(Ok(match rt::sys::stdio::write_out_or_broken_pipe(u.message.as_bytes()) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(IoError { kind, .. }) => Err(rt::text(&[&kind])), };
return match &wrote {
Ok(_) => 0,
Err(msg) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hbench: <stdout>: ", &msg]));
2
},
}
},
heme_cli::UsageKind::Error(_) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hbench: ", &u.message]));
2
},
}, };
let (report, verdict_code) = match execute_suite(&opts) {
Ok(pair) => pair,
Err(err) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hbench: ", &err.message()]));
return err.exit_code();
},
};
for note in report.notes.iter() {
if note.starts_with("--hw:") {
rt::sys::stdio::eprintln(&rt::text(&[&"hbench: ", &note]));
}
}
if let Some(jpath) = &opts.json_out {
let jtext: Str = render_json(&report);
if let Err(e) = write_artifact_file(jpath, &jtext, "--json") {
rt::sys::stdio::eprintln(&rt::text(&[&"hbench: ", &e]));
return 2;
}
}
if let Some(mpath) = &opts.markdown_out {
let mdtext: Str = render_markdown(&report);
if let Err(e) = write_artifact_file(mpath, &mdtext, "--markdown") {
rt::sys::stdio::eprintln(&rt::text(&[&"hbench: ", &e]));
return 2;
}
}
let use_color: bool = opts.color.is_enabled(1);
let term_out: Str = render_terminal(&report, use_color, opts.quiet);
let stdout_ok: Result<bool, Str> = match 'try_4: {
Ok(Ok(match rt::sys::stdio::write_out_or_broken_pipe(term_out.as_bytes()) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }))
} { Ok(v) => v, Err(IoError { kind, .. }) => Err(rt::text(&[&kind])), };
match &stdout_ok {
Ok(_) => verdict_code,
Err(msg) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hbench: <stdout>: ", &msg]));
2
},
}
}

/// Runs [[exec_raw]] under a scoped `SIGPIPE` guard so `bbench` still turns closed-pipe writes into
/// `EPIPE` while [[std.sys.WatchedSpawn]] resets `SIGPIPE` to `SIG_DFL` in spawned children (unless
/// the caller already started `bbench` with `SIG_IGN`).
pub(crate) fn exec_raw_scoped(raw: &[Bytes]) -> u8 {
let sigpipe: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
let code: u8 = exec_raw(raw);
match sigpipe {
Some(g) => g.restore(),
None => {},
}
code
}

pub fn main() -> u8 {
{
let raw_args: Vec<Bytes> = rt::os::args_bytes();
exec_raw_scoped(&raw_args)
}
}
