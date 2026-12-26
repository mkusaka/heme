//! Script parser: joins every `-e`/`-f` source into one program of resolved instructions.
use crate::err::{Res, SedError};
use crate::regex::Regex;
use crate::translate::{Dialect, EscapedLf, Flags, gnu_escape};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Addr {
    Line(u64),
    Last,
    Step {
        first: u64,
        step: u64,
    },
    /// `None` is the empty regex `//`.
    Regex(Option<usize>),
    Plus(u64),
    Multiple(u64),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Range {
    Any,
    One(Addr),
    Two(Addr, Addr, usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Address {
    pub range: Range,
    pub negated: bool,
}

impl Address {
    const ANY: Self = Self {
        range: Range::Any,
        negated: false,
    };
    pub fn is_any(&self) -> bool {
        self.range == Range::Any && !self.negated
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Case {
    UpperNext,
    LowerNext,
    Upper,
    Lower,
    End,
}

#[derive(Debug)]
pub enum Part {
    Literal(Vec<u8>),
    /// `0` is the whole match.
    Group(usize),
    Case(Case),
}

pub struct Subst {
    pub re: Option<usize>,
    pub parts: Vec<Part>,
    pub global: bool,
    /// 0 when no number was given.
    pub nth: u64,
    pub print: bool,
    pub write: Option<usize>,
    pub max_group: usize,
}

impl Subst {
    /// The replacement when it is a constant string.
    pub fn plain(&self) -> Option<&[u8]> {
        match &self.parts[..] {
            [] => Some(b""),
            [Part::Literal(l)] => Some(l),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    /// `{`: jumps past its block when the address does not match.
    Block(usize),
    Subst(usize),
    Translit(usize),
    Delete,
    DeleteFirst,
    Print,
    PrintFirst,
    Next,
    NextAppend,
    HoldCopy,
    HoldAppend,
    GetCopy,
    GetAppend,
    Exchange,
    LineNumber,
    List(u64),
    /// `None` is a lone `a\` at the end of the script, which prints nothing.
    Append(Option<usize>),
    Insert(Option<usize>),
    Change(Option<usize>),
    Quit(u8),
    QuitSilent(u8),
    ReadFile(usize),
    ReadLine(usize),
    Write(usize),
    WriteFirst(usize),
    Branch(usize),
    BranchIf(usize),
    BranchUnless(usize),
    FileName,
    Zap,
}

pub struct Instr {
    pub addr: Address,
    pub op: Op,
}

#[derive(Default)]
pub struct Script {
    pub instrs: Vec<Instr>,
    pub regexes: Vec<Regex>,
    pub substs: Vec<Subst>,
    pub luts: Vec<[u8; 256]>,
    pub texts: Vec<Vec<u8>>,
    pub write_files: Vec<String>,
    pub read_files: Vec<String>,
    pub line_files: Vec<String>,
    pub ranges: usize,
    pub quiet: bool,
    pub uses_last: bool,
}

#[derive(Clone, Copy)]
pub struct Options {
    pub dialect: Dialect,
    pub posix: bool,
    pub null_data: bool,
    pub line_wrap: u64,
}

/// How a script source that is not the last one ends: with its own newline or with an added one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Break {
    Physical,
    Synthetic,
}

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
    opt: Options,
    breaks: &'a HashMap<usize, Break>,
    out: Script,
    labels: HashMap<String, usize>,
    jumps: Vec<(usize, String)>,
    blocks: Vec<usize>,
}

fn bad<T>(m: impl Into<String>) -> Res<T> {
    Err(SedError::usage(m))
}

pub fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t')
}

/// Whether an address can start with `b`.
pub fn starts_addr(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'$' | b'/' | b'\\')
}

/// The commands `--posix` refuses.
pub fn is_gnu_only(cmd: u8) -> bool {
    b"QTRWFz".contains(&cmd)
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn intern(files: &mut Vec<String>, name: String) -> usize {
    files.iter().position(|f| *f == name).unwrap_or_else(|| {
        files.push(name);
        files.len() - 1
    })
}

pub fn parse(src: &[u8], breaks: &HashMap<usize, Break>, opt: Options) -> Res<Script> {
    let mut p = Parser {
        src,
        pos: 0,
        opt,
        breaks,
        out: Script {
            quiet: src.starts_with(b"#n"),
            ..Script::default()
        },
        labels: HashMap::new(),
        jumps: vec![],
        blocks: vec![],
    };
    p.run()?;
    // Blood resolves the last jump first, so that is the missing label it reports.
    for (at, label) in p.jumps.iter().rev() {
        let target = if label.is_empty() {
            p.out.instrs.len()
        } else {
            *p.labels
                .get(label)
                .ok_or_else(|| SedError::fatal(format!("can't find label for jump to `{label}'")))?
        };
        let op = &mut p.out.instrs[*at].op;
        *op = match op {
            Op::Branch(_) => Op::Branch(target),
            Op::BranchIf(_) => Op::BranchIf(target),
            _ => Op::BranchUnless(target),
        };
    }
    Ok(p.out)
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn at_digit(&self) -> bool {
        self.peek().is_some_and(|b| b.is_ascii_digit())
    }

    fn skip_blanks(&mut self) {
        while self.peek().is_some_and(is_blank) {
            self.pos += 1;
        }
    }

    fn skip_line(&mut self) {
        while self.peek().is_some_and(|b| b != b'\n') {
            self.pos += 1;
        }
    }

    fn skip_separators(&mut self) {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\n' | b';') => self.pos += 1,
                Some(b'#') => self.skip_line(),
                _ => return,
            }
        }
    }

    fn expect_end(&mut self) -> Res<()> {
        self.skip_blanks();
        match self.peek() {
            None | Some(b'\n' | b';' | b'}' | b'#') => Ok(()),
            _ => bad("extra characters after command"),
        }
    }

    fn number(&mut self) -> u64 {
        let mut n = 0u64;
        while let Some(d @ b'0'..=b'9') = self.peek() {
            n = n
                .checked_mul(10)
                .and_then(|n| n.checked_add(u64::from(d - b'0')))
                .unwrap_or(u64::MAX);
            self.pos += 1;
        }
        n
    }

    fn filename(&mut self) -> Res<String> {
        self.skip_blanks();
        let start = self.pos;
        self.skip_line();
        if start == self.pos {
            return bad("missing filename in r/R/w/W commands");
        }
        Ok(lossy(&self.src[start..self.pos]))
    }

    fn label(&mut self) -> String {
        self.skip_blanks();
        let start = self.pos;
        while !matches!(
            self.peek(),
            None | Some(b' ' | b'\t' | b'\n' | b';' | b'}' | b'#')
        ) {
            self.pos += 1;
        }
        lossy(&self.src[start..self.pos])
    }

    // ---- Regex text ----

    /// Bytes taken by a backslash inside `[...]`, or `None` when the bracket cannot continue.
    fn bracket_escape(&self) -> Option<usize> {
        let next = *self.src.get(self.pos + 1)?;
        if next == b'\n' {
            return None;
        }
        // A control escape may not swallow the newline that ends the command.
        if self.opt.posix || (next == b'c' && self.src.get(self.pos + 2) == Some(&b'\n')) {
            return Some(1);
        }
        match gnu_escape(self.src, self.pos + 1, EscapedLf::Reject) {
            Ok(Some((_, end))) => Some(end - self.pos),
            Ok(None) => Some(1),
            // The bracket parser reports this error once the pattern is complete.
            Err(_) => Some(3),
        }
    }

    /// Reads a regex up to `delim`. Outside brackets `\<delim>` becomes the delimiter itself.
    fn regex_text(&mut self, delim: u8) -> Option<Vec<u8>> {
        let mut out = vec![];
        // Inside a bracket: how many items it holds so far.
        let mut bracket: Option<usize> = None;
        loop {
            let c = self.peek().filter(|c| *c != b'\n')?;
            let Some(items) = &mut bracket else {
                self.pos += 1;
                if c == delim {
                    return Some(out);
                }
                match c {
                    b'\\' => {
                        let e = self.peek()?;
                        if e == b'\n' && self.breaks.contains_key(&self.pos) {
                            return None;
                        }
                        if e != delim {
                            out.push(b'\\');
                        }
                        out.push(e);
                        self.pos += 1;
                    }
                    b'[' => {
                        out.push(c);
                        if self.peek() == Some(b'^') {
                            out.push(b'^');
                            self.pos += 1;
                        }
                        bracket = Some(0);
                    }
                    _ => out.push(c),
                }
                continue;
            };
            if c == b'\\' {
                *items += 1;
                let n = self.bracket_escape()?;
                let end = (self.pos + n).min(self.src.len());
                out.extend_from_slice(&self.src[self.pos..end]);
                self.pos += n;
                continue;
            }
            self.pos += 1;
            out.push(c);
            if c == b']' {
                bracket = (*items == 0).then_some(1);
                continue;
            }
            *items += 1;
            if c == b'['
                && let Some(kind @ (b':' | b'.' | b'=')) = self.peek()
            {
                out.push(kind);
                self.pos += 1;
                while let Some(d) = self.peek().filter(|d| *d != b'\n') {
                    out.push(d);
                    self.pos += 1;
                    if d == kind && self.peek() == Some(b']') {
                        out.push(b']');
                        self.pos += 1;
                        break;
                    }
                }
            }
        }
    }

    fn compile(&mut self, pat: &[u8], icase: bool, multiline: bool) -> Res<Option<usize>> {
        if pat.is_empty() {
            if icase || multiline {
                return bad("cannot specify modifiers on empty regexp");
            }
            return Ok(None);
        }
        let flags = Flags {
            icase,
            multiline,
            null_data: self.opt.null_data,
            posix: self.opt.posix,
        };
        self.out
            .regexes
            .push(Regex::new(pat, self.opt.dialect, flags)?);
        Ok(Some(self.out.regexes.len() - 1))
    }

    // ---- Addresses ----

    fn regex_addr(&mut self, delim: u8) -> Res<Addr> {
        let Some(pat) = self.regex_text(delim) else {
            return bad("unterminated address regex");
        };
        let (mut icase, mut multiline) = (false, false);
        while !self.opt.posix {
            match self.peek() {
                Some(b'I') => icase = true,
                Some(b'M') => multiline = true,
                _ => break,
            }
            self.pos += 1;
        }
        Ok(Addr::Regex(self.compile(&pat, icase, multiline)?))
    }

    fn one_addr(&mut self) -> Res<Addr> {
        let c = self.peek();
        if self.at_digit() {
            let first = self.number();
            if self.peek() == Some(b'~') {
                self.pos += 1;
                if !self.at_digit() {
                    return bad("unexpected `,'");
                }
                if self.opt.posix {
                    return bad("invalid usage of ~ in --posix mode");
                }
                let step = self.number();
                if step > 0 {
                    return Ok(Addr::Step { first, step });
                }
            }
            return Ok(Addr::Line(first));
        }
        self.pos += 1;
        match c {
            Some(b'$') => {
                self.out.uses_last = true;
                Ok(Addr::Last)
            }
            Some(b'/') => self.regex_addr(b'/'),
            Some(b'\\') => match self.peek() {
                None | Some(b'\n') => bad("unterminated address regex"),
                Some(delim) => {
                    self.pos += 1;
                    self.regex_addr(delim)
                }
            },
            _ => bad("unexpected `,'"),
        }
    }

    fn starts_addr(&self) -> bool {
        self.peek().is_some_and(starts_addr)
    }

    fn address(&mut self) -> Res<Address> {
        self.skip_blanks();
        if !self.starts_addr() {
            return Ok(Address::ANY);
        }
        let a1 = self.one_addr()?;
        self.skip_blanks();
        let range = if self.peek() == Some(b',') {
            self.pos += 1;
            self.skip_blanks();
            let a2 = match self.peek() {
                Some(c @ (b'+' | b'~')) => {
                    if self.opt.posix {
                        let c = char::from(c);
                        return bad(format!("invalid usage of {c}N in --posix mode"));
                    }
                    self.pos += 1;
                    if !self.at_digit() {
                        return bad("unexpected `,'");
                    }
                    let n = self.number();
                    if c == b'+' {
                        Addr::Plus(n)
                    } else {
                        Addr::Multiple(n)
                    }
                }
                _ if self.starts_addr() => self.one_addr()?,
                _ => return bad("unexpected `,'"),
            };
            if a1 == Addr::Line(0) && (self.opt.posix || !matches!(a2, Addr::Regex(_))) {
                return bad("invalid usage of line address 0");
            }
            self.out.ranges += 1;
            self.skip_blanks();
            Range::Two(a1, a2, self.out.ranges - 1)
        } else if a1 == Addr::Line(0) {
            return bad("invalid usage of line address 0");
        } else {
            Range::One(a1)
        };
        Ok(Address {
            range,
            negated: false,
        })
    }

    // ---- Command operands ----

    /// Text of `a`, `i` and `c`. `inline` text began right after a backslash on the same line,
    /// and a backslash that starts it is not paired with the byte after it when looking for the end.
    fn text(&mut self, inline: bool) -> Res<Vec<u8>> {
        let src = self.src;
        let mut chunk = self.pos;
        let mut end = self.pos + usize::from(inline && self.peek() == Some(b'\\'));
        let mut raw = vec![];
        loop {
            match src.get(end) {
                None | Some(b'\n') => {
                    self.pos = end;
                    break;
                }
                Some(b'\\') => {}
                _ => {
                    end += 1;
                    continue;
                }
            }
            let next = end + 1;
            if next >= src.len() {
                if self.opt.posix {
                    return bad("incomplete command");
                }
                self.pos = src.len();
                raw.extend_from_slice(&src[chunk..end]);
                // Blood leaves this text undecoded.
                return Ok(raw);
            }
            if src[next] == b'\n' {
                match self.breaks.get(&next) {
                    Some(Break::Synthetic) => {
                        if self.opt.posix {
                            return bad("incomplete command");
                        }
                        raw.extend_from_slice(&src[chunk..end]);
                        chunk = next;
                    }
                    Some(Break::Physical) => {
                        self.pos = next;
                        end = next + 1;
                        break;
                    }
                    None => {}
                }
            }
            end += 2;
        }
        raw.extend_from_slice(&src[chunk..end]);
        decode(&raw, EscapedLf::Reject)
    }

    /// An `s` replacement or `y` operand, with only `\<delim>` unescaped.
    fn operand(&mut self, delim: u8) -> Option<Vec<u8>> {
        let mut out = vec![];
        loop {
            let c = self.peek().filter(|c| *c != b'\n')?;
            self.pos += 1;
            if c == delim {
                return Some(out);
            }
            if c != b'\\' {
                out.push(c);
                continue;
            }
            let e = self.peek()?;
            if e == b'\n' && self.breaks.contains_key(&self.pos) {
                return None;
            }
            if e != delim || delim == b'&' {
                out.push(b'\\');
            }
            out.push(e);
            self.pos += 1;
        }
    }

    fn replacement(&self, raw: &[u8]) -> Res<(Vec<Part>, usize)> {
        let (mut parts, mut lit, mut max_group) = (vec![], vec![], 0);
        let mut i = 0;
        while i < raw.len() {
            let c = raw[i];
            i += 1;
            let part = if c == b'&' {
                Part::Group(0)
            } else if c != b'\\' {
                lit.push(c);
                continue;
            } else {
                let Some(&e) = raw.get(i) else { break };
                i += 1;
                let gnu = !self.opt.posix;
                match e {
                    b'0'..=b'9' => {
                        let n = usize::from(e - b'0');
                        max_group = max_group.max(n);
                        Part::Group(n)
                    }
                    b'u' if gnu => Part::Case(Case::UpperNext),
                    b'l' if gnu => Part::Case(Case::LowerNext),
                    b'U' if gnu => Part::Case(Case::Upper),
                    b'L' if gnu => Part::Case(Case::Lower),
                    b'E' if gnu => Part::Case(Case::End),
                    _ => {
                        if let Some((v, end)) = gnu_escape(raw, i - 1, EscapedLf::Allow)? {
                            lit.push(v);
                            i = end;
                        } else {
                            lit.push(e);
                        }
                        continue;
                    }
                }
            };
            if !lit.is_empty() {
                parts.push(Part::Literal(std::mem::take(&mut lit)));
            }
            parts.push(part);
        }
        if !lit.is_empty() {
            parts.push(Part::Literal(lit));
        }
        Ok((parts, max_group))
    }

    fn subst(&mut self) -> Res<Op> {
        const UNTERMINATED: &str = "unterminated `s' command";
        let Some(delim) = self.peek().filter(|c| *c != b'\n') else {
            return bad(UNTERMINATED);
        };
        self.pos += 1;
        let Some(pat) = self.regex_text(delim) else {
            return bad(UNTERMINATED);
        };
        let Some(raw) = self.operand(delim) else {
            return bad(UNTERMINATED);
        };
        let (parts, max_group) = self.replacement(&raw)?;
        let (mut global, mut print, mut icase, mut multiline) = (false, false, false, false);
        let (mut nth, mut write) = (0, None);
        loop {
            self.skip_blanks();
            let gnu = !self.opt.posix;
            match self.peek() {
                None | Some(b'\n' | b';' | b'}' | b'#') => break,
                Some(b'g') => {
                    if global {
                        return bad("multiple `g' options to `s' command");
                    }
                    global = true;
                }
                Some(b'p') => print = true,
                Some(b'i' | b'I') if gnu => icase = true,
                Some(b'm' | b'M') if gnu => multiline = true,
                Some(b'0'..=b'9') => {
                    if nth > 0 {
                        return bad("multiple number options to `s' command");
                    }
                    nth = self.number();
                    if nth == 0 {
                        return bad("number option to `s' command may not be zero");
                    }
                    continue;
                }
                Some(b'w') => {
                    self.pos += 1;
                    let name = self.filename()?;
                    write = Some(intern(&mut self.out.write_files, name));
                    break;
                }
                _ => return bad("unknown option to `s'"),
            }
            self.pos += 1;
        }
        let re = self.compile(&pat, icase, multiline)?;
        if let Some(r) = re
            && (self.out.regexes[r].groups as usize) < max_group
        {
            return bad("invalid reference on `s' command's RHS");
        }
        self.out.substs.push(Subst {
            re,
            parts,
            global,
            nth,
            print,
            write,
            max_group,
        });
        Ok(Op::Subst(self.out.substs.len() - 1))
    }

    fn translit(&mut self) -> Res<Op> {
        const UNTERMINATED: &str = "unterminated `y' command";
        let Some(delim) = self.peek().filter(|c| *c != b'\n') else {
            return bad(UNTERMINATED);
        };
        self.pos += 1;
        let mut side = || match self.operand(delim) {
            Some(raw) => decode(&raw, EscapedLf::Allow),
            None => bad(UNTERMINATED),
        };
        let (from, to) = (side()?, side()?);
        if from.len() != to.len() {
            return bad("strings for `y' command are different lengths");
        }
        let mut lut: [u8; 256] = std::array::from_fn(|i| i as u8);
        for (f, t) in from.iter().zip(to) {
            lut[usize::from(*f)] = t;
        }
        self.out.luts.push(lut);
        Ok(Op::Translit(self.out.luts.len() - 1))
    }

    fn text_command(&mut self) -> Res<Option<usize>> {
        const EXPECTED: &str = "expected \\ after `a', `c' or `i'";
        self.skip_blanks();
        let mut inline = false;
        match self.peek() {
            None | Some(b'\n') => return bad(EXPECTED),
            Some(b'\\') => {
                self.pos += 1;
                match self.peek() {
                    None => return Ok(None),
                    Some(b'\n') => {
                        if self.opt.posix && self.breaks.get(&self.pos) == Some(&Break::Synthetic) {
                            return bad("incomplete command");
                        }
                        self.pos += 1;
                    }
                    _ => inline = true,
                }
            }
            _ if self.opt.posix => return bad(EXPECTED),
            _ => {}
        }
        let t = self.text(inline)?;
        self.out.texts.push(t);
        Ok(Some(self.out.texts.len() - 1))
    }

    /// An optional number after `l`, `q` or `Q`, a GNU extension.
    fn optional_number(&mut self) -> Res<Option<u64>> {
        self.skip_blanks();
        if !self.at_digit() {
            return Ok(None);
        }
        if self.opt.posix {
            return bad("extra characters after command");
        }
        Ok(Some(self.number()))
    }

    fn command(&mut self, cmd: u8, addr: Address) -> Res<()> {
        let unknown = || bad(format!("unknown command: `{}'", lossy(&[cmd])));
        if self.opt.posix && is_gnu_only(cmd) {
            return unknown();
        }
        self.pos += 1;
        let op = match cmd {
            b's' => self.subst()?,
            b'y' => self.translit()?,
            b'a' => Op::Append(self.text_command()?),
            b'i' => Op::Insert(self.text_command()?),
            b'c' => Op::Change(self.text_command()?),
            b'r' => {
                let name = self.filename()?;
                self.out.read_files.push(name);
                Op::ReadFile(self.out.read_files.len() - 1)
            }
            b'R' => {
                let name = self.filename()?;
                Op::ReadLine(intern(&mut self.out.line_files, name))
            }
            b'w' | b'W' => {
                let name = self.filename()?;
                let id = intern(&mut self.out.write_files, name);
                if cmd == b'w' {
                    Op::Write(id)
                } else {
                    Op::WriteFirst(id)
                }
            }
            b'b' | b't' | b'T' => {
                let label = self.label();
                self.jumps.push((self.out.instrs.len(), label));
                let op = match cmd {
                    b'b' => Op::Branch(0),
                    b't' => Op::BranchIf(0),
                    _ => Op::BranchUnless(0),
                };
                // A label ends at a blank, so another command may follow it directly.
                self.out.instrs.push(Instr { addr, op });
                return Ok(());
            }
            b':' => {
                if !addr.is_any() {
                    return bad(": doesn't want any addresses");
                }
                let label = self.label();
                if label.is_empty() {
                    return bad("\":\" lacks a label");
                }
                self.labels.insert(label, self.out.instrs.len());
                return Ok(());
            }
            b'l' => Op::List(self.optional_number()?.unwrap_or(self.opt.line_wrap)),
            b'q' | b'Q' => {
                if matches!(addr.range, Range::Two(..)) {
                    return bad("command only uses one address");
                }
                let code = self.optional_number()?.unwrap_or(0) as u8;
                if cmd == b'q' {
                    Op::Quit(code)
                } else {
                    Op::QuitSilent(code)
                }
            }
            b'd' => Op::Delete,
            b'D' => Op::DeleteFirst,
            b'p' => Op::Print,
            b'P' => Op::PrintFirst,
            b'n' => Op::Next,
            b'N' => Op::NextAppend,
            b'h' => Op::HoldCopy,
            b'H' => Op::HoldAppend,
            b'g' => Op::GetCopy,
            b'G' => Op::GetAppend,
            b'x' => Op::Exchange,
            b'=' => Op::LineNumber,
            b'F' => Op::FileName,
            b'z' => Op::Zap,
            _ => return unknown(),
        };
        self.out.instrs.push(Instr { addr, op });
        self.expect_end()
    }

    fn run(&mut self) -> Res<()> {
        loop {
            self.skip_separators();
            if self.pos >= self.src.len() {
                break;
            }
            let mut addr = self.address()?;
            self.skip_blanks();
            if self.peek() == Some(b'!') {
                addr.negated = true;
                self.pos += 1;
                self.skip_blanks();
                if self.peek() == Some(b'!') {
                    return bad("multiple `!'s");
                }
            }
            match self.peek() {
                None => return bad("missing command"),
                Some(b'#') => return bad("comments don't accept any addresses"),
                Some(b'{') => {
                    self.pos += 1;
                    self.blocks.push(self.out.instrs.len());
                    let op = Op::Block(0);
                    self.out.instrs.push(Instr { addr, op });
                }
                Some(b'}') => {
                    self.pos += 1;
                    let open = self.blocks.pop().filter(|_| addr.is_any());
                    let Some(open) = open else {
                        return bad("unexpected `}'");
                    };
                    self.out.instrs[open].op = Op::Block(self.out.instrs.len());
                    self.expect_end()?;
                }
                Some(cmd) => self.command(cmd, addr)?,
            }
        }
        if self.blocks.is_empty() {
            Ok(())
        } else {
            bad("unmatched `{'")
        }
    }
}

fn decode(raw: &[u8], lf: EscapedLf) -> Res<Vec<u8>> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] != b'\\' {
            out.push(raw[i]);
            i += 1;
            continue;
        }
        i += 1;
        if let Some((v, end)) = gnu_escape(raw, i, lf)? {
            out.push(v);
            i = end;
        } else if let Some(b) = raw.get(i) {
            out.push(*b);
            i += 1;
        }
    }
    Ok(out)
}
