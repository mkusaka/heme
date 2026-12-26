//! The `sed` cycle: addresses, pattern and hold spaces, the append queue.
use crate::err::{Res, SedError};
use crate::io::{BUF, Output, Reader, Record, WriteFiles, open_input};
use crate::script::{Addr, Address, Instr, Op, Range, Script};
use crate::subst;
use memchr::memchr;
use std::io::Read;

#[derive(Clone, Copy)]
enum Queued {
    Text(usize),
    File(usize),
    Line(usize),
}

#[derive(Clone, Copy, Default)]
struct RangeState {
    active: bool,
    started: bool,
    end: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    No,
    Inside,
    /// The last line of a range, or a match of anything that is not a range.
    End,
}

/// State that survives from one `-i` file to the next.
pub struct Shared {
    /// What `//` reuses: the last regex that was evaluated.
    pub last_regex: Option<usize>,
    /// Regexes already checked against (or compiled for) an `s` command's group references.
    pub checked: Vec<bool>,
}

impl Shared {
    pub fn new(s: &Script) -> Self {
        let mut checked = vec![false; s.regexes.len()];
        for r in s.substs.iter().filter_map(|x| x.re) {
            checked[r] = true;
        }
        Self {
            last_regex: None,
            checked,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Mode {
    pub sep: u8,
    pub separate: bool,
    pub posix: bool,
    pub quiet: bool,
    pub unbuffered: bool,
}

/// A buffer whose live part starts at `start`, so taking lines off the front is cheap.
#[derive(Default)]
struct Space {
    buf: Vec<u8>,
    start: usize,
    /// Whether the record had its trailing separator.
    terminated: bool,
}

impl Space {
    fn view(&self) -> &[u8] {
        &self.buf[self.start..]
    }
    fn clear(&mut self) {
        self.buf.clear();
        self.start = 0;
    }
    fn compact(&mut self) {
        if self.start >= 4096 && self.start >= self.buf.len() - self.start {
            self.buf.drain(..self.start);
            self.start = 0;
        }
    }
    /// Puts `data` and `sep` in front, leaving room so that repeated calls stay linear.
    fn prepend(&mut self, data: &[u8], sep: u8) {
        let need = data.len() + 1;
        if self.start < need {
            let live = self.buf.len() - self.start;
            let room = live.max(need).max(4096) + need;
            let mut fresh = Vec::with_capacity(room + live);
            fresh.resize(room, 0);
            fresh.extend_from_slice(self.view());
            self.buf = fresh;
            self.start = room;
        }
        self.start -= need;
        self.buf[self.start..self.start + data.len()].copy_from_slice(data);
        self.buf[self.start + data.len()] = sep;
    }
}

/// How `l` shows a byte: the text and its length.
pub fn list_form(b: u8) -> ([u8; 4], usize) {
    let named = |c| ([b'\\', c, 0, 0], 2);
    match b {
        b'\\' => named(b'\\'),
        b' '..=b'~' => ([b, 0, 0, 0], 1),
        7 => named(b'a'),
        8 => named(b'b'),
        12 => named(b'f'),
        b'\n' => named(b'n'),
        b'\r' => named(b'r'),
        b'\t' => named(b't'),
        11 => named(b'v'),
        _ => {
            let d = |n: u8| b'0' + (b >> n & 7);
            ([b'\\', d(6), d(3), d(0)], 4)
        }
    }
}

struct LineFile {
    data: Vec<u8>,
    pos: usize,
    loaded: bool,
}

enum Cycle {
    Continue,
    Stop,
    Quit(u8),
}

struct Vm<'a> {
    mode: Mode,
    reader: Reader<'a>,
    out: &'a mut Output,
    files: &'a mut WriteFiles,
    shared: &'a mut Shared,
    ps: Space,
    hs: Space,
    scratch: Vec<u8>,
    ranges: Vec<RangeState>,
    queue: Vec<Queued>,
    line_files: Vec<LineFile>,
    substituted: bool,
    line: u64,
    /// A record printed without its separator owes one to whatever is printed next.
    owed: bool,
    is_last: bool,
    file: Option<usize>,
}

pub struct Outcome {
    pub code: u8,
    pub quit: bool,
    /// Some input could not be read.
    pub failed: bool,
}

pub fn run(
    script: &mut Script,
    mode: Mode,
    reader: Reader,
    out: &mut Output,
    files: &mut WriteFiles,
    shared: &mut Shared,
) -> Res<Outcome> {
    let terminated = true;
    let mut vm = Vm {
        mode,
        reader,
        out,
        files,
        shared,
        ps: Space {
            terminated,
            ..Space::default()
        },
        hs: Space {
            terminated,
            ..Space::default()
        },
        scratch: vec![],
        ranges: vec![RangeState::default(); script.ranges],
        queue: vec![],
        line_files: script
            .line_files
            .iter()
            .map(|_| LineFile {
                data: vec![],
                pos: 0,
                loaded: false,
            })
            .collect(),
        substituted: false,
        line: 0,
        owed: false,
        is_last: false,
        file: None,
    };
    let quit = loop {
        if !vm.read_line(script)? {
            break None;
        }
        match vm.cycle(script)? {
            Cycle::Continue => {}
            Cycle::Stop => break None,
            Cycle::Quit(code) => break Some(code),
        }
        if !vm.flush_if_due()? {
            break None;
        }
    };
    vm.out.flush()?;
    let failed = vm.reader.failed;
    let code = match quit {
        _ if vm.out.closed => 0,
        Some(c) if c != 0 => c,
        _ if failed => 2,
        _ => 0,
    };
    Ok(Outcome {
        code,
        quit: quit.is_some(),
        failed,
    })
}

impl Vm<'_> {
    // ---- Output ----

    fn settle(&mut self) {
        if self.owed {
            self.out.buf.push(self.mode.sep);
            self.owed = false;
        }
    }

    fn print_space(&mut self) {
        self.settle();
        self.out.buf.extend_from_slice(self.ps.view());
        if self.ps.terminated {
            self.out.buf.push(self.mode.sep);
        } else {
            self.owed = true;
        }
    }

    fn print_text(&mut self, text: &[u8]) {
        self.settle();
        self.out.buf.extend_from_slice(text);
        self.out.buf.push(self.mode.sep);
    }

    fn print_first(&mut self) {
        self.settle();
        let ps = self.ps.view();
        let line = memchr(self.mode.sep, ps);
        self.out
            .buf
            .extend_from_slice(&ps[..line.unwrap_or(ps.len())]);
        if line.is_some() || self.ps.terminated {
            self.out.buf.push(self.mode.sep);
        } else {
            self.owed = true;
        }
    }

    fn list(&mut self, width: u64) {
        self.settle();
        let (sep, out) = (self.mode.sep, &mut self.out.buf);
        let mut col = 0;
        for &b in self.ps.view() {
            let (form, len) = list_form(b);
            if width > 0 && col + len as u64 >= width {
                out.extend_from_slice(&[b'\\', sep]);
                col = 0;
            }
            out.extend_from_slice(&form[..len]);
            col += len as u64;
        }
        out.extend_from_slice(&[b'$', sep]);
    }

    /// `false` once nobody reads standard output any more.
    fn flush_if_due(&mut self) -> Res<bool> {
        if self.mode.unbuffered || self.out.buf.len() >= BUF {
            self.out.flush()?;
        }
        Ok(!self.out.closed)
    }

    fn flush_queue(&mut self, script: &Script) {
        for item in std::mem::take(&mut self.queue) {
            match item {
                Queued::Text(i) => {
                    self.settle();
                    self.out.buf.extend_from_slice(&script.texts[i]);
                    // GNU sed ends queued text with a newline even under -z.
                    self.out.buf.push(b'\n');
                }
                Queued::File(i) => {
                    self.settle();
                    let _ = read_whole(&script.read_files[i], &mut self.out.buf);
                }
                Queued::Line(i) => {
                    let f = &mut self.line_files[i];
                    let rest = &f.data[f.pos..];
                    if rest.is_empty() {
                        continue;
                    }
                    let n = memchr(self.mode.sep, rest).map_or(rest.len(), |n| n + 1);
                    f.pos += n;
                    if self.owed {
                        self.out.buf.push(self.mode.sep);
                        self.owed = false;
                    }
                    self.out.buf.extend_from_slice(&rest[..n]);
                }
            }
        }
    }

    fn write_file(&mut self, i: usize, first_only: bool) -> Res<()> {
        if self.out.is_stdout() && self.files.is_stdout(i) {
            // Keep the order with everything else on standard output.
            if first_only {
                self.print_first();
            } else {
                self.print_space();
            }
            return Ok(());
        }
        let sep = self.mode.sep;
        let ps = self.ps.view();
        let (data, terminated) = match memchr(sep, ps).filter(|_| first_only) {
            Some(n) => (&ps[..n], true),
            None => (ps, self.ps.terminated),
        };
        self.files.write(i, data, sep, terminated)
    }

    // ---- Input ----

    /// Starts a cycle with the next line.
    fn read_line(&mut self, script: &Script) -> Res<bool> {
        self.flush_queue(script);
        if !self.flush_if_due()? {
            return Ok(false);
        }
        self.scratch.clear();
        let Some(rec) = self.reader.read(&mut self.scratch, false)? else {
            return Ok(false);
        };
        std::mem::swap(&mut self.ps.buf, &mut self.scratch);
        self.ps.start = 0;
        self.accept(&rec);
        Ok(true)
    }

    fn accept(&mut self, rec: &Record) {
        if self.file != Some(rec.file) {
            self.file = Some(rec.file);
            if self.mode.separate {
                self.line = 0;
                self.hs.clear();
                self.hs.terminated = true;
                self.ranges.fill(RangeState::default());
                self.line_files.iter_mut().for_each(|f| f.pos = 0);
            }
        }
        self.line += 1;
        self.is_last = rec.last;
        self.ps.terminated = rec.terminated;
        self.substituted = false;
    }

    // ---- Addresses ----

    fn resolve(&mut self, re: Option<usize>) -> Res<usize> {
        if re.is_some() {
            self.shared.last_regex = re;
        }
        self.shared
            .last_regex
            .ok_or_else(|| SedError::usage("no previous regular expression"))
    }

    fn matches(&mut self, script: &mut Script, a: Addr) -> Res<bool> {
        Ok(match a {
            Addr::Line(n) => self.line == n,
            Addr::Last => self.is_last,
            Addr::Step { first, step } => {
                self.line >= first && (self.line - first).is_multiple_of(step)
            }
            Addr::Regex(re) => {
                let i = self.resolve(re)?;
                script.regexes[i].is_match(self.ps.view())?
            }
            Addr::Plus(_) | Addr::Multiple(_) => false,
        })
    }

    fn range(&mut self, script: &mut Script, a1: Addr, a2: Addr, slot: usize) -> Res<Hit> {
        let st = self.ranges[slot];
        let line = self.line;
        // On the opening line a regex is not tried, and a line number may already be past.
        let (mut end, mut done) = (st.end, false);
        if st.active {
            match a2 {
                Addr::Line(_) if line > st.end => {
                    self.ranges[slot].active = false;
                    return Ok(Hit::No);
                }
                Addr::Line(_) | Addr::Plus(_) | Addr::Multiple(_) => done = line >= st.end,
                _ => done = self.matches(script, a2)?,
            }
        } else {
            match a1 {
                Addr::Line(_) if st.started => return Ok(Hit::No),
                Addr::Line(0) => done = self.matches(script, a2)?,
                Addr::Line(n) => {
                    if line < n {
                        return Ok(Hit::No);
                    }
                    if line > n && matches!(a2, Addr::Line(m) if line > m) {
                        self.ranges[slot].started = true;
                        return Ok(Hit::No);
                    }
                }
                _ => {
                    if !self.matches(script, a1)? {
                        return Ok(Hit::No);
                    }
                }
            }
            if a1 != Addr::Line(0) {
                match a2 {
                    Addr::Line(n) => end = n,
                    Addr::Plus(n) => end = line.saturating_add(n),
                    Addr::Multiple(0) => end = line,
                    Addr::Multiple(m) => end = (line / m + 1).saturating_mul(m),
                    Addr::Last | Addr::Step { .. } => done = self.matches(script, a2)?,
                    Addr::Regex(_) => {}
                }
                if matches!(a2, Addr::Line(_) | Addr::Plus(_) | Addr::Multiple(_)) {
                    done = end <= line;
                }
            }
        }
        self.ranges[slot] = RangeState {
            active: !done,
            started: true,
            end,
        };
        Ok(if done { Hit::End } else { Hit::Inside })
    }

    fn select(&mut self, script: &mut Script, a: Address) -> Res<Hit> {
        let hit = match a.range {
            Range::Any => Hit::End,
            Range::One(x) => {
                if self.matches(script, x)? {
                    Hit::End
                } else {
                    Hit::No
                }
            }
            Range::Two(a1, a2, slot) => self.range(script, a1, a2, slot)?,
        };
        Ok(match (a.negated, hit) {
            (false, h) => h,
            (true, Hit::No) => Hit::End,
            (true, _) => Hit::No,
        })
    }

    // ---- Commands ----

    fn subst(&mut self, script: &mut Script, i: usize) -> Res<()> {
        let sub = &script.substs[i];
        let r = self.resolve(sub.re)?;
        if !std::mem::replace(&mut self.shared.checked[r], true)
            && !self.mode.posix
            && (script.regexes[r].groups as usize) < sub.max_group
        {
            return Err(SedError::usage("invalid reference on `s' command's RHS"));
        }
        self.scratch.clear();
        let re = &mut script.regexes[r];
        if !subst::apply(sub, re, self.ps.view(), &mut self.scratch)? {
            return Ok(());
        }
        std::mem::swap(&mut self.ps.buf, &mut self.scratch);
        self.ps.start = 0;
        self.substituted = true;
        if sub.print {
            self.print_space();
        }
        match sub.write {
            Some(w) => self.write_file(w, false),
            None => Ok(()),
        }
    }

    /// `G;h;d` copies the growing hold space twice per line. When the `d` is certain to run, the
    /// three commands amount to putting the pattern space in front of the hold space.
    fn fold_reverse(&mut self, script: &mut Script, pc: usize) -> Res<bool> {
        let [
            Instr {
                addr,
                op: Op::HoldCopy,
            },
            Instr {
                addr: del,
                op: Op::Delete,
            },
            ..,
        ] = &script.instrs[pc..]
        else {
            return Ok(false);
        };
        // Evaluating a regex or a range early would change state the program can see.
        let pure = matches!(
            del.range,
            Range::Any | Range::One(Addr::Line(_) | Addr::Last | Addr::Step { .. })
        );
        let (addr, del) = (*addr, *del);
        if !addr.is_any() || !pure || self.select(script, del)? == Hit::No {
            return Ok(false);
        }
        self.hs.prepend(self.ps.view(), self.mode.sep);
        self.ps.clear();
        Ok(true)
    }

    fn cycle(&mut self, script: &mut Script) -> Res<Cycle> {
        let mut pc = 0;
        let mut autoprint = !self.mode.quiet;
        while let Some(&Instr { addr, op }) = script.instrs.get(pc) {
            let here = pc;
            pc += 1;
            let hit = if addr.is_any() {
                Hit::End
            } else {
                self.select(script, addr)?
            };
            if hit == Hit::No {
                if let Op::Block(end) = op {
                    pc = end;
                }
                continue;
            }
            let mut jump = None;
            match op {
                Op::Block(_) => {}
                Op::Subst(i) => self.subst(script, i)?,
                Op::Translit(i) => {
                    let lut = &script.luts[i];
                    for b in &mut self.ps.buf[self.ps.start..] {
                        *b = lut[usize::from(*b)];
                    }
                }
                Op::Delete => {
                    self.ps.clear();
                    autoprint = false;
                    break;
                }
                Op::DeleteFirst => {
                    let Some(n) = memchr(self.mode.sep, self.ps.view()) else {
                        self.ps.clear();
                        autoprint = false;
                        break;
                    };
                    self.ps.start += n + 1;
                    self.ps.compact();
                    jump = Some(0);
                }
                Op::Print => self.print_space(),
                Op::PrintFirst => self.print_first(),
                Op::Next => {
                    if !self.mode.quiet {
                        self.print_space();
                    }
                    if (self.mode.separate && self.is_last) || !self.read_line(script)? {
                        autoprint = false;
                        break;
                    }
                }
                Op::NextAppend => {
                    let mut rec = None;
                    if !(self.mode.separate && self.is_last) {
                        if !self.flush_if_due()? {
                            autoprint = false;
                            break;
                        }
                        self.ps.compact();
                        rec = self.reader.read(&mut self.ps.buf, true)?;
                    }
                    let Some(rec) = rec else {
                        autoprint &= !self.mode.posix;
                        break;
                    };
                    self.flush_queue(script);
                    self.accept(&rec);
                }
                Op::HoldCopy => {
                    self.hs.clear();
                    self.hs.buf.extend_from_slice(self.ps.view());
                    self.hs.terminated = self.ps.terminated;
                }
                Op::HoldAppend => {
                    self.hs.compact();
                    self.hs.buf.push(self.mode.sep);
                    self.hs.buf.extend_from_slice(self.ps.view());
                    self.hs.terminated = self.ps.terminated;
                }
                Op::GetCopy => {
                    self.ps.clear();
                    self.ps.buf.extend_from_slice(self.hs.view());
                    self.ps.terminated = self.hs.terminated;
                }
                Op::GetAppend => {
                    if self.fold_reverse(script, pc)? {
                        autoprint = false;
                        break;
                    }
                    self.ps.compact();
                    self.ps.buf.push(self.mode.sep);
                    self.ps.buf.extend_from_slice(self.hs.view());
                    self.ps.terminated = self.hs.terminated;
                }
                Op::Exchange => std::mem::swap(&mut self.ps, &mut self.hs),
                Op::LineNumber => {
                    let n = self.line.to_string();
                    self.print_text(n.as_bytes());
                }
                Op::List(width) => self.list(width),
                Op::Append(t) => self.queue.extend(t.map(Queued::Text)),
                Op::Insert(t) => {
                    if let Some(t) = t {
                        self.print_text(&script.texts[t]);
                    }
                }
                Op::Change(t) => {
                    if let Some(t) = t.filter(|_| hit == Hit::End) {
                        self.print_text(&script.texts[t]);
                    }
                    self.ps.clear();
                    autoprint = false;
                    break;
                }
                Op::Quit(code) => {
                    if autoprint {
                        self.print_space();
                    }
                    self.settle();
                    self.flush_queue(script);
                    return Ok(Cycle::Quit(code));
                }
                Op::QuitSilent(code) => return Ok(Cycle::Quit(code)),
                Op::ReadFile(i) => self.queue.push(Queued::File(i)),
                Op::ReadLine(i) => {
                    let f = &mut self.line_files[i];
                    if !std::mem::replace(&mut f.loaded, true)
                        && read_whole(&script.line_files[i], &mut f.data).is_err()
                    {
                        f.data.clear();
                    }
                    self.queue.push(Queued::Line(i));
                }
                Op::Write(i) => self.write_file(i, false)?,
                Op::WriteFirst(i) => self.write_file(i, true)?,
                Op::Branch(t) => jump = Some(t),
                Op::BranchIf(t) => {
                    jump = std::mem::take(&mut self.substituted).then_some(t);
                }
                Op::BranchUnless(t) => {
                    jump = (!std::mem::take(&mut self.substituted)).then_some(t);
                }
                Op::FileName => {
                    let name = self.reader.name(self.file.unwrap_or(0)).to_owned();
                    self.print_text(name.as_bytes());
                }
                Op::Zap => self.ps.clear(),
            }
            if let Some(t) = jump {
                pc = t;
                // A loop that never reads still has to notice a closed pipe.
                if t <= here && !self.flush_if_due()? {
                    return Ok(Cycle::Stop);
                }
            }
        }
        if autoprint {
            self.print_space();
        }
        if !self.out.closed {
            self.flush_queue(script);
        }
        Ok(Cycle::Continue)
    }
}

/// Appends a whole file, or nothing when it cannot be read.
fn read_whole(path: &str, out: &mut Vec<u8>) -> std::io::Result<()> {
    let len = out.len();
    let r = open_input(path).and_then(|mut f| f.read_to_end(out));
    if r.is_err() {
        out.truncate(len);
    }
    r.map(drop)
}
