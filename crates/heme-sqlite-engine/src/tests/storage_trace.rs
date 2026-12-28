use super::*;

/// Diagnostic disk for publication order. TraceDisk is a std.sim.Disk over
/// one std.sim.SimFs that also keeps an ordered log of every durable
/// effect, each descriptor named by the path it was opened at:
///   write PATH AT LEN | sync PATH | trunc PATH LEN | remove PATH |
///   rename FROM TO | replace PATH LEN | crash | EIO <event>
/// Reading TRACE_PATH returns the log. Faults count from the moment they are
/// set: eio_at, read_eio_at, meta_eio_at, and short_write_at are rebased from
/// the current operation counts, and eintr_mask restarts its bit position.
pub const TRACE_PATH: &str = "/@trace";

#[derive(Debug)]
pub struct TraceState {
    pub sim: SimFs,
    pub names: Vec<Str>,
    pub log: Bytes,
}

pub fn trace_state() -> TraceState {
    TraceState {
        sim: sim_fs(SimFsFaults {
            eio_at: 0,
            space: 0,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            short_write_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        }),
        names: Vec::new(),
        log: Bytes::new(),
    }
}

pub fn trace_fd(s: &mut TraceState, fd: i32) {
    if fd >= 0 && (fd as u64) < s.names.len() as u64 {
        s.log
            .extend_from_slice(s.names[fd as u64 as usize].as_bytes());
    } else {
        s.log.extend_from_slice("?".as_bytes());
    }
}

/// Stage the event line for op, or return false for a pure read.
pub fn trace_begin(s: &mut TraceState, op: &SimOp) -> bool {
    match op {
        SimOp::WriteAt { fd, at, bytes } => {
            s.log.extend_from_slice("write ".as_bytes());
            trace_fd(s, *fd);
            s.log
                .extend_from_slice(Str::from(format!(" {at} {}", bytes.len() as u64)).as_bytes());
        }
        SimOp::WriteFd { fd, bytes } => {
            s.log.extend_from_slice("write ".as_bytes());
            trace_fd(s, *fd);
            s.log
                .extend_from_slice(Str::from(format!(" - {}", bytes.len() as u64)).as_bytes());
        }
        SimOp::Write { path, bytes } => s.log.extend_from_slice(
            Str::from(format!("replace {path} {}", bytes.len() as u64)).as_bytes(),
        ),
        SimOp::Sync(fd) => {
            s.log.extend_from_slice("sync ".as_bytes());
            trace_fd(s, *fd);
        }
        SimOp::Truncate { fd, len } => {
            s.log.extend_from_slice("trunc ".as_bytes());
            trace_fd(s, *fd);
            s.log
                .extend_from_slice(Str::from(format!(" {len}")).as_bytes());
        }
        SimOp::Remove(path) => s
            .log
            .extend_from_slice(Str::from(format!("remove {path}")).as_bytes()),
        SimOp::Rename { from, to } => s
            .log
            .extend_from_slice(Str::from(format!("rename {from} {to}")).as_bytes()),
        _ => return false,
    }
    true
}

pub fn trace_run(s: &mut TraceState, op: &SimOp) -> Result<SimOut, IoError> {
    if let SimOp::Read(path) = op
        && path == TRACE_PATH
    {
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(&s.log);
        return Ok(SimOut::Bytes(out));
    }
    let mark = s.log.len() as u64;
    let durable = trace_begin(s, op);
    let opened = match op {
        SimOp::Open { path, how } => path.to_text(),
        _ => Str::new(),
    };
    let got = match sim_fs_run(&mut s.sim, op) {
        Ok(v) => v,
        Err(e) => {
            if durable {
                let mut line = Bytes::new();
                line.extend_from_slice("EIO ".as_bytes());
                line.extend_from_slice(&s.log[mark as usize..]);
                s.log.truncate(mark as usize);
                s.log.extend_from_slice(&line);
                s.log.push(10);
            }
            return Err(e);
        }
    };
    if durable {
        s.log.push(10);
    }
    if let SimOut::Fd(raw) = &got
        && *raw >= 0
    {
        while (s.names.len() as u64) <= *raw as u64 {
            s.names.push(Str::new());
        }
        s.names[*raw as u64 as usize] = opened;
    }
    Ok(got)
}

pub fn trace_note(s: &mut TraceState, event: &str) {
    s.log.extend_from_slice(event.as_bytes());
    s.log.push(10);
}

pub fn trace_faults(s: &mut TraceState, f: SimFsFaults) {
    let mut next = f;
    next.eio_at = if f.eio_at == 0 {
        0
    } else {
        s.sim.ops + f.eio_at
    };
    next.read_eio_at = if f.read_eio_at == 0 {
        0
    } else {
        s.sim.read_ops + f.read_eio_at
    };
    next.meta_eio_at = if f.meta_eio_at == 0 {
        0
    } else {
        s.sim.meta_ops + f.meta_eio_at
    };
    next.short_write_at = if f.short_write_at == 0 {
        0
    } else {
        s.sim.write_ops + f.short_write_at
    };
    if f.eintr_mask != 0 || f.eintr_mask != s.sim.faults.eintr_mask {
        s.sim.eintr_ops = 0;
    }
    s.sim.faults = next;
}

pub struct TraceDisk {
    st: Rc<RefCell<TraceState>>,
}
impl TraceDisk {
    pub fn provide() -> Rc<Self> {
        let st = Rc::new(RefCell::new(trace_state()));
        Rc::new(Self { st })
    }
}
impl Disk for TraceDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        let mut got: Result<SimOut, IoError> = Err(io_error(IoKind::Invalid, ""));
        (|m: &mut TraceState| -> () {
            got = trace_run(m, op);
        })(&mut *self.st.borrow_mut());
        match got {
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }
    fn crash(&self, seed: u64) {
        (|m: &mut TraceState| -> () {
            sim_fs_crash(&mut m.sim, seed);
            m.names.clear();
            trace_note(m, "crash");
        })(&mut *self.st.borrow_mut());
    }
    fn crash_from(&self, t: &mut Tape) {
        (|m: &mut TraceState| -> () {
            sim_fs_crash_from(&mut m.sim, t);
            m.names.clear();
            trace_note(m, "crash");
        })(&mut *self.st.borrow_mut());
    }
    fn faults(&self, f: SimFsFaults) {
        (|m: &mut TraceState| trace_faults(m, f))(&mut *self.st.borrow_mut());
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        let f = sim_fs_faults_from(t, max_eio_op, max_space);
        (|m: &mut TraceState| trace_faults(m, f))(&mut *self.st.borrow_mut());
    }
}

/// The durable events since the trace began, one per line.
pub fn trace_lines() -> Result<Vec<Str>, Error> {
    let raw = fs::read(TRACE_PATH).map_err(|e| io_to_err(&e))?;
    let mut out: Vec<Str> = Vec::new();
    let mut start = 0u64;
    for i in 0..raw.len() as u64 {
        if raw[i as usize] == 10 {
            let mut line = Bytes::new();
            line.extend_from_slice(&(&raw)[start as usize..i as usize]);
            out.push(bytes_to_str(&line).map_err(|_| Error::Io)?);
            start = i + 1;
        }
    }
    Ok(out)
}
