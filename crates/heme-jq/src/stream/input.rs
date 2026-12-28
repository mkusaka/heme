//! `apps/bjq/stream/input.blood`.
use crate::*;

/// Query effects must follow the running filter, including through limit/first's
/// buffered sinks. The command layer owns the host capabilities; a test supplies a
/// deterministic source, clock and diagnostic tape instead.
pub trait QueryHost: Send + Sync {
    fn refill(
        &self,
        source: &Input,
        fd: &mut Option<i32>,
        data: &mut Bytes,
    ) -> Result<bool, Fault> {
        rt::service::undefined("QueryHost.refill")
    }
    fn release(&self, fd: &mut Option<i32>) {
        rt::service::undefined("QueryHost.release")
    }
    fn diagnostic(&self, tape: &mut Vec<Str>, text: &str) {
        rt::service::undefined("QueryHost.diagnostic")
    }
    fn now_ns(&self) -> i64 {
        rt::service::undefined("QueryHost.now_ns")
    }
    fn zone_offset(&self, seconds: i64) -> Option<i64> {
        rt::service::undefined("QueryHost.zone_offset")
    }
    fn zone_name(&self, offset: i64) -> Str {
        rt::service::undefined("QueryHost.zone_name")
    }
    fn no_color(&self) -> bool {
        rt::service::undefined("QueryHost.no_color")
    }
    fn environment(&self) -> Value {
        rt::service::undefined("QueryHost.environment")
    }
    fn program_name(&self) -> Str {
        rt::service::undefined("QueryHost.program_name")
    }
    fn origin(&self) -> Str {
        rt::service::undefined("QueryHost.origin")
    }
    fn directory(&self) -> Str {
        rt::service::undefined("QueryHost.directory")
    }
    fn home(&self) -> Str {
        rt::service::undefined("QueryHost.home")
    }
    fn module_file(&self, path: &OsPath) -> Option<ModuleFile> {
        rt::service::undefined("QueryHost.module_file")
    }
}
pub static QUERY_HOST: rt::service::Service<dyn QueryHost> = rt::service::Service::new();
pub mod query_host {
    use super::*;
    pub fn refill(source: &Input, fd: &mut Option<i32>, data: &mut Bytes) -> Result<bool, Fault> {
        match QUERY_HOST.active() {
            Some(layer) => layer.refill(source, fd, data),
            None => QUERY_HOST.required("QueryHost").refill(source, fd, data),
        }
    }
    pub fn release(fd: &mut Option<i32>) {
        match QUERY_HOST.active() {
            Some(layer) => layer.release(fd),
            None => QUERY_HOST.required("QueryHost").release(fd),
        }
    }
    pub fn diagnostic(tape: &mut Vec<Str>, text: &str) {
        match QUERY_HOST.active() {
            Some(layer) => layer.diagnostic(tape, text),
            None => QUERY_HOST.required("QueryHost").diagnostic(tape, text),
        }
    }
    pub fn now_ns() -> i64 {
        match QUERY_HOST.active() {
            Some(layer) => layer.now_ns(),
            None => QUERY_HOST.required("QueryHost").now_ns(),
        }
    }
    pub fn zone_offset(seconds: i64) -> Option<i64> {
        match QUERY_HOST.active() {
            Some(layer) => layer.zone_offset(seconds),
            None => QUERY_HOST.required("QueryHost").zone_offset(seconds),
        }
    }
    pub fn zone_name(offset: i64) -> Str {
        match QUERY_HOST.active() {
            Some(layer) => layer.zone_name(offset),
            None => QUERY_HOST.required("QueryHost").zone_name(offset),
        }
    }
    pub fn no_color() -> bool {
        match QUERY_HOST.active() {
            Some(layer) => layer.no_color(),
            None => QUERY_HOST.required("QueryHost").no_color(),
        }
    }
    pub fn environment() -> Value {
        match QUERY_HOST.active() {
            Some(layer) => layer.environment(),
            None => QUERY_HOST.required("QueryHost").environment(),
        }
    }
    pub fn program_name() -> Str {
        match QUERY_HOST.active() {
            Some(layer) => layer.program_name(),
            None => QUERY_HOST.required("QueryHost").program_name(),
        }
    }
    pub fn origin() -> Str {
        match QUERY_HOST.active() {
            Some(layer) => layer.origin(),
            None => QUERY_HOST.required("QueryHost").origin(),
        }
    }
    pub fn directory() -> Str {
        match QUERY_HOST.active() {
            Some(layer) => layer.directory(),
            None => QUERY_HOST.required("QueryHost").directory(),
        }
    }
    pub fn home() -> Str {
        match QUERY_HOST.active() {
            Some(layer) => layer.home(),
            None => QUERY_HOST.required("QueryHost").home(),
        }
    }
    pub fn module_file(path: &OsPath) -> Option<ModuleFile> {
        match QUERY_HOST.active() {
            Some(layer) => layer.module_file(path),
            None => QUERY_HOST.required("QueryHost").module_file(path),
        }
    }
}

pub(crate) fn refill_host_source(
    source: &Input,
    fd: &mut Option<i32>,
    data: &mut Bytes,
) -> Result<bool, Fault> {
    match source {
        Input::Stdin => Ok(
            match 'try_1: {
                Ok((match rt::sys::stdio::read_in(data) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) == 0)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => return Err(io("<stdin>", &kind.message())),
            },
        ),
        Input::File(path) => Ok(
            match 'try_2: {
                // The evaluator's Vec cannot own a linear Fd. Only this
                // helper parks it between pulls. run_pulling installs a
                // release on entry, including early halt and failure.
                let handle = match *fd {
                    None => match rt::sys::fs::open_os(path, OpenHow::Read) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    Some(raw) => rt::os::from_raw(raw),
                };
                let end_3__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_3: {
                    rt::Flow::Value({
                        Ok((match rt::sys::fs::read_some(handle, data) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 rt::Flow::Fail(e),
                        }) == 0)
                    })
                };
                *fd = Some(rt::os::into_raw(handle));
                match end_3__ {
                    rt::Flow::Value(v) => v,
                    rt::Flow::Fail(e) => Err(e),
                }
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => return Err(io(&path.display_safe(), &kind.message())),
            },
        ),
    }
}

pub(crate) fn release_host_fd(fd: &mut Option<i32>) {
    let open = *fd;
    *fd = None;
    if let Some(f) = open {
        let _ = rt::sys::fs::close(rt::os::from_raw(f));
    }
}

pub struct CommandHost;
impl CommandHost {
    pub fn provide() -> rt::service::Provided {
        QUERY_HOST.provide_fixed(&(&Self as &dyn QueryHost))
    }
}
impl QueryHost for CommandHost {
    fn refill(
        &self,
        source: &Input,
        fd: &mut Option<i32>,
        data: &mut Bytes,
    ) -> Result<bool, Fault> {
        refill_host_source(source, fd, data)
    }
    fn release(&self, fd: &mut Option<i32>) {
        release_host_fd(fd);
    }
    fn diagnostic(&self, _tape: &mut Vec<Str>, text: &str) {
        let _ = rt::os::write_raw_all(2, text.as_bytes());
    }
    fn now_ns(&self) -> i64 {
        rt::sys::clock::wall().ns
    }
    fn zone_offset(&self, seconds: i64) -> Option<i64> {
        host_offset(seconds)
    }
    fn zone_name(&self, offset: i64) -> Str {
        host_zone_name(offset)
    }
    fn no_color(&self) -> bool {
        matches!(rt::sys::env::var("NO_COLOR"), Some(text) if !text.is_empty())
    }
    fn environment(&self) -> Value {
        let mut obj = ObjAccum::new();
        for entry in rt::sys::env::vars_bytes().iter() {
            let key = rt::text::from_utf8_lossy(&entry.key);
            let text = rt::text::from_utf8_lossy(&entry.value);
            obj.set(&key, Value::Str(text));
        }
        obj.into_value()
    }
    fn program_name(&self) -> Str {
        argv_zero()
    }
    fn origin(&self) -> Str {
        rt::path::parent_in(rt::path::host_flavor(), &argv_zero()).unwrap_or_else(|_| Str::lit("."))
    }
    fn directory(&self) -> Str {
        rt::sys::fs::resolve(".").unwrap_or_else(|_| Str::lit("."))
    }
    fn home(&self) -> Str {
        match rt::sys::env::var("HOME") {
            Some(dir) => dir,
            None => Str::new(),
        }
    }
    fn module_file(&self, path: &OsPath) -> Option<ModuleFile> {
        // Open non-blocking and require a regular file (following symlinks) so a FIFO or device
        // at `~/.jq` or a module path never hangs or reads unboundedly.
        let fd = match rt::sys::fs::open_os(path, OpenHow::ReadNonBlock) {
            Ok(v) => v,
            Err(_) => return None,
        };
        let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
        let raw = match rt::sys::fs::read_regular_bounded_fd(fd, rt::sys::MAX_FILE_LEN) {
            Ok(v) => v,
            Err(_) => return None,
        };
        let text = match bytes_to_str(&raw) {
            Ok(v) => v,
            Err(_) => return None,
        };
        Some(ModuleFile {
            path: module_path(path),
            text,
        })
    }
}

/// Sandboxed `QueryHost` for in-process callers (such as `bsh`): reads only through the caller's
/// `std.sys.Fs` / `std.sys.Stdio` capabilities, with deterministic clock/UTC/empty environment and
/// no host module loading or raw fd 2 writes.
pub struct SandboxHost;
impl SandboxHost {
    pub fn provide() -> rt::service::Provided {
        QUERY_HOST.provide_fixed(&(&Self as &dyn QueryHost))
    }
}
impl QueryHost for SandboxHost {
    fn refill(
        &self,
        source: &Input,
        fd: &mut Option<i32>,
        data: &mut Bytes,
    ) -> Result<bool, Fault> {
        refill_host_source(source, fd, data)
    }
    fn release(&self, fd: &mut Option<i32>) {
        release_host_fd(fd);
    }
    fn diagnostic(&self, _tape: &mut Vec<Str>, text: &str) {
        rt::sys::stdio::eprintln(&rt::text::trim_end(text));
    }
    fn now_ns(&self) -> i64 {
        0
    }
    fn zone_offset(&self, _seconds: i64) -> Option<i64> {
        Some(0)
    }
    fn zone_name(&self, _offset: i64) -> Str {
        Str::lit("UTC")
    }
    fn no_color(&self) -> bool {
        true
    }
    fn environment(&self) -> Value {
        ObjAccum::new().into_value()
    }
    fn program_name(&self) -> Str {
        Str::lit("jq")
    }
    fn origin(&self) -> Str {
        Str::lit(".")
    }
    fn directory(&self) -> Str {
        Str::lit(".")
    }
    fn home(&self) -> Str {
        Str::lit(".")
    }
    fn module_file(&self, _path: &OsPath) -> Option<ModuleFile> {
        None
    }
}

pub(crate) fn module_path(path: &OsPath) -> OsPath {
    let name = match path.to_str() {
        Ok(v) => v,
        Err(_) => return path.clone(),
    };
    let full = match rt::sys::fs::resolve(&name) {
        Ok(v) => v,
        Err(_) => return path.clone(),
    };
    rt::OsPath::from_str(&full)
}

pub(crate) fn argv_zero() -> Str {
    let Some(name) = rt::os::argv0_bytes() else {
        return Str::lit("hjq");
    };
    rt::text::from_utf8_lossy(&name)
}

#[derive(Debug)]
pub(crate) struct InputSite {
    pub(crate) name: Str,
    pub(crate) line: u64,
    pub(crate) had_io: bool,
}

pub(crate) fn source_name(source: &Input) -> Str {
    match source {
        Input::File(path) => path.display_safe(),
        Input::Stdin => Str::lit("<stdin>"),
    }
}

/// A pull cursor is needed only when the program itself reads input. Command
/// iteration and input/inputs share the same cursor, so consuming the next value
/// in a subexpression also advances the command's outer loop.
#[derive(Debug)]
pub(crate) struct InputFeed {
    pub(crate) sources: Vec<Input>,
    pub(crate) index: u64,
    pub(crate) fd: Option<i32>,
    pub(crate) raw: bool,
    pub(crate) slurp: bool,
    pub(crate) data: Bytes,
    pub(crate) rest: Bytes,
    pub(crate) at: u64,
    pub(crate) next_nl_plus1: u64,
    pub(crate) bom: u64,
    pub(crate) lines: u64,
    pub(crate) eof: bool,
    pub(crate) started: bool,
    pub(crate) done: bool,
    pub(crate) reader: JsonReader,
}

pub(crate) fn reads_source(ast: &Ast) -> bool {
    for node in ast.nodes.iter() {
        if matches!(
            node,
            Node::Call {
                op: Builtin::Input
                    | Builtin::Inputs
                    | Builtin::InputFilename
                    | Builtin::InputLineNumber,
                ..
            }
        ) {
            return true;
        }
    }
    false
}

pub(crate) fn input_feed(
    files: &Vec<Input>,
    raw: bool,
    slurp: bool,
    mode: JsonMode,
    seq: bool,
    cap: u64,
) -> InputFeed {
    let sources: Vec<Input> = if files.is_empty() {
        vec![Input::Stdin]
    } else {
        rt::clone_vec(files)
    };
    InputFeed {
        sources,
        raw,
        slurp,
        data: Bytes::with_capacity(IN_CHUNK as usize),
        rest: Bytes::new(),
        reader: json_reader(mode, seq, cap),
        index: 0,
        fd: None,
        at: 0,
        next_nl_plus1: 0,
        bom: 0,
        lines: 0,
        eof: false,
        started: false,
        done: false,
    }
}

/// jq reports the number of newline-terminated lines it has read, so a last line
/// without a newline keeps the previous count. Caches the next newline position per chunk
/// so `--stream` over a long single-line JSON document stays O(N) instead of O(N^2).
pub(crate) fn feed_line(next_nl_plus1: &mut u64, data: &[u8], end: u64, lines: u64) -> u64 {
    if *next_nl_plus1 == 0 || end > *next_nl_plus1 - 1 {
        *next_nl_plus1 = rt::bytes::find_byte(data, end, data.len() as u64, b'\n') + 1;
    }
    if *next_nl_plus1 - 1 < data.len() as u64 {
        lines + 1
    } else {
        lines
    }
}

pub(crate) fn read_part(feed: &mut InputFeed, site: &mut InputSite) -> Result<(), Fault> {
    feed.data.clear();
    feed.at = 0;
    feed.next_nl_plus1 = 0;
    if !feed.started {
        site.name = source_name(&feed.sources[feed.index as usize]);
        site.line = 0;
        feed.lines = 0;
        feed.bom = 0;
    }
    feed.eof = match query_host::refill(
        &feed.sources[feed.index as usize],
        &mut feed.fd,
        &mut feed.data,
    ) {
        Ok(v) => v,
        Err(err) => {
            if !matches!(err.kind, FaultKind::Io) {
                return Err(err.clone());
            }
            let mut tape: Vec<Str> = Vec::new();
            query_host::diagnostic(&mut tape, &rt::str_concat(&err.text(), "\n"));
            site.had_io = true;
            true
        }
    };
    if feed.eof {
        query_host::release(&mut feed.fd);
    } else if site.name.is_empty() {
        site.name = source_name(&feed.sources[feed.index as usize]);
    }
    feed.started = true;
    if !feed.raw {
        let data = &feed.data[..];
        let prev_at = feed.at;
        if let Err(err) = 'try_6: {
            let _ = match {
                let eof = feed.eof;
                bom_step(data, &mut feed.at, &mut feed.bom, eof)
            } {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(())
        } {
            if feed.reader.seq {
                feed.bom = BOM_DONE;
            } else {
                site.line = {
                    let end = feed.at;
                    feed_line(&mut feed.next_nl_plus1, data, end, 0)
                };
                return Err(err);
            }
        }
        if feed.reader.seq && feed.at > prev_at {
            feed.reader.abandoned = true;
        }
    };
    Ok(())
}

pub(crate) fn pull_raw(feed: &mut InputFeed, site: &mut InputSite) -> Option<Value> {
    let data = &feed.data[..];
    let end = rt::bytes::find_byte(data, feed.at, data.len() as u64, b'\n');
    let tail = &data[feed.at as usize..end as usize];
    if end < data.len() as u64 {
        feed.at = end + 1;
        feed.lines += 1;
        site.line = feed.lines;
        return Some(take_line(&mut feed.rest, tail));
    }
    feed.at = end;
    rt::push_bytes(&mut feed.rest, tail);
    None
}

/// The command loop can skip a malformed sequence record. An explicit
/// `input` hands the parse error to the filter, where `try` can catch it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Demand {
    Command,
    Explicit,
}

pub(crate) fn pull_json(
    feed: &mut InputFeed,
    site: &mut InputSite,
    demand: Demand,
) -> Result<Option<Value>, Fault> {
    let data = &feed.data[..];
    loop {
        let result = match {
            let eof = feed.eof;
            read_json(&mut feed.reader, data, &mut feed.at, eof)
        } {
            Ok(v) => v,
            Err(err) => {
                let rs = feed.at > 0 && data[(feed.at - 1) as usize] == 30;
                let nl = feed.at > 0 && data[(feed.at - 1) as usize] == b'\n';
                site.line = {
                    let end = feed.at;
                    let lines = feed.reader.line - 1;
                    feed_line(&mut feed.next_nl_plus1, data, end, lines)
                };
                if nl {
                    site.line = feed.reader.line - 1;
                }
                let state = if feed.reader.seq {
                    if rs {
                        LexState::Normal
                    } else {
                        LexState::Resync
                    }
                } else if nl {
                    LexState::Normal
                } else {
                    LexState::SkipLine
                };
                let msg = if feed.reader.seq && !rs && !feed.reader.ended {
                    rt::str_concat(&err.msg, " (need RS to resync)")
                } else {
                    err.msg
                };
                if matches!(feed.reader.mode, JsonMode::Errors) {
                    let path = reader_path(&feed.reader);
                    reset_reader(&mut feed.reader, state);
                    return Ok(Some(event_pair(Value::Str(msg), path)));
                }
                reset_reader(&mut feed.reader, state);
                if !feed.reader.seq || matches!(demand, Demand::Explicit) {
                    return Err(parse_fault(&msg));
                }
                let mut tape: Vec<Str> = Vec::new();
                query_host::diagnostic(
                    &mut tape,
                    &rt::text(&[&"jq: ignoring parse error: ", &msg, &"\n"]),
                );
                continue;
            }
        };
        if feed.at > 0 && data[(feed.at - 1) as usize] == b'\n' {
            site.line = feed.reader.line - 1;
        } else {
            site.line = {
                let end = feed.at;
                let lines = feed.reader.line - 1;
                feed_line(&mut feed.next_nl_plus1, data, end, lines)
            };
        }
        return Ok(result);
    }
}

pub(crate) fn next_document(
    feed: &mut InputFeed,
    site: &mut InputSite,
    demand: Demand,
) -> Result<Option<Value>, Fault> {
    while feed.index < feed.sources.len() as u64 {
        if !feed.raw && feed.bom == BOM_BAD {
            return Err(parse_fault("Malformed BOM"));
        }
        if feed.at == feed.data.len() as u64 && !feed.eof && feed.reader.ready.is_empty() {
            read_part(feed, site)?;
            if !feed.raw && feed.bom < BOM_DONE && !feed.eof {
                continue;
            }
        }
        let ended = feed.reader.ended;
        let item = if feed.raw {
            pull_raw(feed, site)
        } else {
            pull_json(feed, site, demand)?
        };
        // Keep the active source for queued --stream close markers instead of
        // clearing it at a chunk boundary or blocking on another read (jq 1.8.2).
        if matches!(item, Some(_)) {
            return Ok(item);
        }
        if feed.eof {
            // Without a final newline jq has already closed the source
            // when a filter asks for a value past the end.
            if !feed.slurp && !feed.raw && (ended || feed.reader.col != 0) {
                site.name = Str::new();
                site.line = 0;
            }
            feed.index += 1;
            feed.started = false;
            feed.bom = 0;
            feed.eof = false;
            feed.reader = json_reader(feed.reader.mode, feed.reader.seq, feed.reader.cap);
        }
    }
    if feed.raw && !feed.rest.is_empty() {
        return Ok(Some(take_line(&mut feed.rest, b"")));
    }
    Ok(None)
}

pub(crate) fn pull_input(
    feed: &mut InputFeed,
    site: &mut InputSite,
    demand: Demand,
) -> Result<Option<Value>, Fault> {
    if feed.done || feed.index == feed.sources.len() as u64 {
        if !site.had_io || site.line != 0 {
            site.name = Str::new();
            site.line = 0;
        }
        return Ok(None);
    }
    if !feed.slurp {
        return next_document(feed, site, demand);
    }
    feed.done = true;
    if feed.raw {
        let mut all = Bytes::new();
        while feed.index < feed.sources.len() as u64 {
            read_part(feed, site)?;
            rt::push_bytes(&mut all, &feed.data);
            feed.lines += rt::bytes::count_byte(&feed.data, b'\n');
            site.line = feed.lines;
            if feed.eof {
                feed.started = false;
                feed.index += 1;
            }
        }
        return Ok(Some(Value::Str(jq_text(&all))));
    }
    let mut items = Vec::new();
    while let Some(value) = next_document(feed, site, demand)? {
        items.push_grown(value);
    }
    // Each document already passed its parser limit. Slurp constructs a new value.
    Ok(Some(check_owned_depth(list_of(items), MAX_TREE_DEPTH)?))
}

pub(crate) fn read_input(ast: &mut Ast) -> Result<Option<Value>, Fault> {
    if ast.feeds.is_empty() {
        return Ok(None);
    }
    let got = match pull_input(&mut ast.feeds[0], &mut ast.site, Demand::Explicit) {
        Ok(v) => v,
        Err(Fault {
            kind: FaultKind::Parse,
            msg,
            ..
        }) => return Err(runtime(&msg)),
        Err(err) => return Err(err),
    };
    if let Some(v) = &got {
        observe_value_depth(ast, v);
    }
    Ok(got)
}

pub(crate) fn inputs_limited(
    ast: &mut Ast,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    while !sink_reached(sink, stop) {
        let Some(value) = read_input(ast)? else {
            return Ok(());
        };
        eval_pipe_owned_limited(ast, conts, at, value, stop, sink)?;
    }
    Ok(())
}

pub(crate) fn run_pulling(
    ctx: &mut Ctx,
    files: &Vec<Input>,
    raw: bool,
    null_input_flag: bool,
    mode: JsonMode,
) -> Result<(), Fault> {
    ctx.ast.feeds.push_grown(input_feed(
        files,
        raw,
        ctx.slurp,
        mode,
        ctx.fmt.seq,
        ctx.depth_cap,
    ));
    let end_12__ = 'defer_12: {
        if null_input_flag {
            match run_value(ctx, Value::Null) {
                Ok(v) => v,
                Err(e) => break 'defer_12 Err(e),
            };
            break 'defer_12 Ok(());
        }
        while let Some(value) =
            match pull_input(&mut ctx.ast.feeds[0], &mut ctx.ast.site, Demand::Command) {
                Ok(v) => v,
                Err(e) => break 'defer_12 Err(e),
            }
        {
            let shallow = !matches!(mode, JsonMode::Values)
                && ctx.ast.feeds[0].reader.levels.len() as u64 + 2 < FAST_WALK_DEPTH;
            match deliver_checked(ctx, value, shallow) {
                Ok(v) => v,
                Err(e) => break 'defer_12 Err(e),
            };
            if ctx.ast.site.had_io {
                break;
            }
        }
        Ok(())
    };
    query_host::release(&mut ctx.ast.feeds[0].fd);
    end_12__
}
