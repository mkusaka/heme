//! ncdu JSON v1 export and import. Names are raw bytes in both directions.
use crate::fmt::*;
use crate::sys::Kind;
use crate::tree::*;
use std::io::{self, Read, Write};

const MAX_DEPTH: usize = 4096;
/// An endless device or pipe must fail at a known point instead of filling memory.
const MAX_BYTES: u64 = 256 << 20;

const LABELS: [(Excl, &str); 6] = [
    (Excl::Pattern, "pattern"),
    (Excl::OtherFs, "otherfs"),
    (Excl::KernFs, "kernfs"),
    (Excl::Firmlink, "frmlink"),
    (Excl::Cache, "cache"),
    (Excl::Cycle, "cycle"),
];

fn put_entry(t: &Tree, id: Id, name: &[u8], out: &mut Vec<u8>) {
    let n = t.node(id);
    let kind = n.flags.kind();
    let link = n.flags.has(HARDLINK).then(|| &t.links[n.aux as usize]);
    let (asize, dsize, mtime) = match (kind, link) {
        (Kind::Dir, _) => {
            let d = t.dir(id);
            (d.own_asize, d.own_dsize, d.mtime)
        }
        // ncdu deduplicates by inode on import, so every name states the full size.
        (_, Some(l)) => (l.asize, l.dsize, 0),
        _ => (n.asize, n.dsize, n.aux as i64),
    };
    out.extend_from_slice(b"{\"name\":");
    put_json_raw(out, name);
    for (key, v) in [
        ("asize", asize),
        ("dsize", dsize),
        ("mtime", mtime.max(0) as u64),
    ] {
        if v > 0 {
            let _ = write!(out, ",\"{key}\":{v}");
        }
    }
    if kind == Kind::Dir {
        let dev = t.dir(id).dev;
        if id == ROOT || dev != 0 {
            let _ = write!(out, ",\"dev\":{dev}");
        }
    } else {
        if kind != Kind::File {
            out.extend_from_slice(b",\"notreg\":true");
        }
        if kind == Kind::Symlink {
            out.extend_from_slice(b",\"symlink\":true");
        }
        if let Some(l) = link {
            let _ = write!(out, ",\"ino\":{},\"hlnkc\":true", l.ino);
            let n = if l.nlink > 1 { l.nlink } else { l.seen };
            if n > 1 {
                let _ = write!(out, ",\"nlink\":{n}");
            }
        }
    }
    if n.flags.has(READ_ERR) {
        out.extend_from_slice(b",\"read_error\":true");
    }
    if let Some((_, label)) = LABELS.iter().find(|l| l.0 == n.flags.excl()) {
        let _ = write!(out, ",\"excluded\":\"{label}\"");
    }
    out.push(b'}');
}

/// Splits a path into its parent and last component.
fn split_path(p: &[u8]) -> (&[u8], &[u8]) {
    let trim = |p: &[u8]| p.iter().rposition(|b| *b != b'/').map_or(0, |i| i + 1);
    let end = trim(p);
    let start = p[..end]
        .iter()
        .rposition(|b| *b == b'/')
        .map_or(0, |i| i + 1);
    let leaf = if end > start { &p[start..end] } else { p };
    let parent = match (start, trim(&p[..start])) {
        (0, _) => &b"."[..],
        (_, 0) => b"/",
        (_, n) => &p[..n],
    };
    (parent, leaf)
}

pub fn export(t: &Tree, timestamp: u64, w: &mut dyn Write) -> io::Result<()> {
    let mut out = vec![];
    let _ = write!(
        out,
        "[1,0,{{\"progname\":\"hdu\",\"progver\":\"{}\",\"timestamp\":{timestamp}}},",
        crate::VERSION
    );
    if !t.is_dir(ROOT) {
        // The format requires a directory at the top, so wrap the file in its parent.
        let (parent, leaf) = split_path(&t.root);
        out.extend_from_slice(b"[{\"name\":");
        put_json_raw(&mut out, parent);
        out.extend_from_slice(b"},");
        put_entry(t, ROOT, leaf, &mut out);
        out.extend_from_slice(b"]]\n");
        return w.write_all(&out);
    }
    out.push(b'[');
    put_entry(t, ROOT, &t.root, &mut out);
    let mut stack = vec![(ROOT, 0)];
    while let Some((dir, next)) = stack.last_mut() {
        let Some(&kid) = t.kids(*dir).get(*next) else {
            out.push(b']');
            stack.pop();
            continue;
        };
        *next += 1;
        out.push(b',');
        if t.is_dir(kid) {
            out.push(b'[');
            stack.push((kid, 0));
        }
        put_entry(t, kid, t.name(kid), &mut out);
        if out.len() >= 1 << 16 {
            w.write_all(&out)?;
            out.clear();
        }
    }
    out.extend_from_slice(b"]\n");
    w.write_all(&out)
}

/// A parse error: what was expected, and where.
#[derive(Debug, PartialEq)]
pub struct Bad(pub &'static str, pub usize);

pub enum ReadError {
    Bad(Bad),
    Io(io::Error),
}

/// Reads an export, refusing input that cannot be one as early as possible.
pub fn read(mut src: impl Read, size: u64) -> Result<Vec<u8>, ReadError> {
    let too_big = |n| ReadError::Bad(Bad("input exceeds the 256 MiB ncdu import limit", n));
    if size > MAX_BYTES {
        return Err(too_big(size as usize));
    }
    let mut data = Vec::with_capacity(size as usize + 1);
    let mut checked = false;
    loop {
        if data.len() as u64 > MAX_BYTES {
            return Err(too_big(data.len()));
        }
        let got = (&mut src)
            .take(1 << 16)
            .read_to_end(&mut data)
            .map_err(ReadError::Io)?;
        if !checked && let Some(at) = data.iter().position(|b| !is_ws(*b)) {
            if data[at] != b'[' {
                let msg = "expected an ncdu JSON export beginning with '['";
                return Err(ReadError::Bad(Bad(msg, at)));
            }
            checked = true;
        }
        if got == 0 {
            return Ok(data);
        }
    }
}

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

struct Parser<'a> {
    d: &'a [u8],
    at: usize,
}

const VALUE: &str = "a JSON value";
const JSON_DEPTH: usize = 128;

impl Parser<'_> {
    /// Skips whitespace and returns the next byte without consuming it.
    fn peek(&mut self) -> Option<u8> {
        while self.d.get(self.at).is_some_and(|b| is_ws(*b)) {
            self.at += 1;
        }
        self.d.get(self.at).copied()
    }

    fn eat(&mut self, want: u8) -> Result<(), Bad> {
        if self.peek() != Some(want) {
            return Err(Bad("unexpected token", self.at));
        }
        self.at += 1;
        Ok(())
    }

    /// Whether a scalar may end at `end`.
    fn ends(&self, end: usize) -> bool {
        self.d
            .get(end)
            .is_none_or(|b| is_ws(*b) || matches!(b, b',' | b']' | b'}'))
    }

    fn uint(&mut self, what: &'static str) -> Result<u64, Bad> {
        self.peek();
        let s = &self.d[self.at..];
        let n = s.iter().take_while(|b| b.is_ascii_digit()).count();
        let v = std::str::from_utf8(&s[..n])
            .ok()
            .and_then(|s| s.parse().ok());
        match v {
            Some(v) if (n == 1 || s[0] != b'0') && self.ends(self.at + n) => {
                self.at += n;
                Ok(v)
            }
            _ => Err(Bad(what, self.at)),
        }
    }

    fn time(&mut self) -> Result<i64, Bad> {
        if self.peek() != Some(b'-') {
            return Ok(self.uint("u64")?.min(i64::MAX as u64) as i64);
        }
        let start = self.at;
        self.at += 1;
        let digit = self.d.get(self.at).is_some_and(u8::is_ascii_digit);
        match self.uint("i64") {
            Ok(v) if digit && v <= 1 << 63 => Ok((v as i64).wrapping_neg()),
            _ => Err(Bad("i64", start)),
        }
    }

    fn word(&mut self, w: &[u8]) -> bool {
        let ok = self.d[self.at..].starts_with(w) && self.ends(self.at + w.len());
        if ok {
            self.at += w.len();
        }
        ok
    }

    fn bool(&mut self) -> Result<bool, Bad> {
        self.peek();
        if self.word(b"true") {
            Ok(true)
        } else if self.word(b"false") {
            Ok(false)
        } else {
            Err(Bad("bool", self.at))
        }
    }

    fn hex4(&self, at: usize) -> Option<u32> {
        let s = self.d.get(at..at + 4)?;
        let ok = s.iter().all(u8::is_ascii_hexdigit);
        ok.then(|| u32::from_str_radix(std::str::from_utf8(s).ok()?, 16).ok())?
    }

    /// Decodes a string at the current position. Bytes above 0x7F are kept as they are.
    fn string(&mut self) -> Option<Vec<u8>> {
        if self.peek() != Some(b'"') {
            return None;
        }
        let mut i = self.at + 1;
        let mut out = vec![];
        loop {
            let b = *self.d.get(i)?;
            i += 1;
            match b {
                b'"' => break,
                0..0x20 => return None,
                b'\\' => {
                    let c = *self.d.get(i)?;
                    i += 1;
                    out.push(match c {
                        b'"' | b'\\' | b'/' => c,
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'b' => 8,
                        b'f' => 12,
                        b'u' => {
                            let mut v = self.hex4(i)?;
                            i += 4;
                            if (0xD800..0xDC00).contains(&v)
                                && self.d.get(i..i + 2) == Some(b"\\u")
                                && let Some(lo) = self.hex4(i + 2)
                                && (0xDC00..0xE000).contains(&lo)
                            {
                                v = 0x10000 + ((v - 0xD800) << 10) + (lo - 0xDC00);
                                i += 6;
                            }
                            let ch = char::from_u32(v).unwrap_or('\u{fffd}');
                            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                            continue;
                        }
                        _ => return None,
                    });
                }
                _ => out.push(b),
            }
        }
        self.at = i;
        Some(out)
    }

    /// A string that must be valid UTF-8, such as an object key.
    fn text(&mut self) -> Result<Vec<u8>, Bad> {
        self.peek();
        let at = self.at;
        self.string()
            .filter(|s| std::str::from_utf8(s).is_ok())
            .ok_or(Bad("str", at))
    }

    fn number(&mut self) -> bool {
        let digits = |p: &Self, i: usize| {
            p.d[i.min(p.d.len())..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count()
        };
        let mut i = self.at + (self.d[self.at] == b'-') as usize;
        let n = digits(self, i);
        if n == 0 || (n > 1 && self.d[i] == b'0') {
            return false;
        }
        i += n;
        if self.d.get(i) == Some(&b'.') {
            let n = digits(self, i + 1);
            if n == 0 {
                return false;
            }
            i += 1 + n;
        }
        if matches!(self.d.get(i), Some(b'e' | b'E')) {
            i += 1 + matches!(self.d.get(i + 1), Some(b'+' | b'-')) as usize;
            let n = digits(self, i);
            if n == 0 {
                return false;
            }
            i += n;
        }
        let ok = self.ends(i);
        if ok {
            self.at = i;
        }
        ok
    }

    /// Skips one value of any type.
    fn skip(&mut self) -> Result<(), Bad> {
        let mut open: Vec<u8> = vec![];
        loop {
            let Some(b) = self.peek() else {
                return Err(Bad(VALUE, self.at));
            };
            let start = self.at;
            if b == b'[' || b == b'{' {
                if open.len() >= JSON_DEPTH {
                    return Err(Bad("at most 128 levels of nesting", start));
                }
                self.at += 1;
                open.push(b + 2);
                if self.peek() == Some(b + 2) {
                    self.at += 1;
                    open.pop();
                } else {
                    if b == b'{' {
                        self.key()?;
                    }
                    continue;
                }
            } else {
                let ok = match b {
                    b'"' => self.text().is_ok(),
                    b'-' | b'0'..=b'9' => self.number(),
                    _ => self.word(b"true") || self.word(b"false") || self.word(b"null"),
                };
                if !ok {
                    return Err(Bad(VALUE, start));
                }
            }
            // A value just ended: close containers until another value is due.
            loop {
                let Some(&close) = open.last() else {
                    return Ok(());
                };
                match self.peek() {
                    Some(b',') => {
                        self.at += 1;
                        if close == b'}' {
                            self.key()?;
                        }
                        break;
                    }
                    Some(c) if c == close => {
                        self.at += 1;
                        open.pop();
                    }
                    _ if close == b'}' => return Err(Bad("`,` or `}`", self.at)),
                    _ => return Err(Bad("`,` or `]`", self.at)),
                }
            }
        }
    }

    fn key(&mut self) -> Result<(), Bad> {
        self.peek();
        let at = self.at;
        self.text().map_err(|_| Bad("str", at))?;
        if self.peek() != Some(b':') {
            return Err(Bad("`:`", self.at));
        }
        self.at += 1;
        Ok(())
    }
}

struct Meta {
    name: Vec<u8>,
    asize: u64,
    dsize: u64,
    mtime: i64,
    dev: Option<u64>,
    ino: u64,
    nlink: u32,
    hlnkc: bool,
    notreg: bool,
    symlink: bool,
    read_err: bool,
    excl: Excl,
}

impl Meta {
    fn parse(p: &mut Parser) -> Result<Meta, Bad> {
        p.eat(b'{')?;
        let mut m = Meta {
            name: vec![],
            asize: 0,
            dsize: 0,
            mtime: 0,
            dev: None,
            ino: 0,
            nlink: 1,
            hlnkc: false,
            notreg: false,
            symlink: false,
            read_err: false,
            excl: Excl::None,
        };
        if p.peek() == Some(b'}') {
            p.at += 1;
            return Err(Bad("non-empty entry name", p.at));
        }
        loop {
            let key = p.text()?;
            p.eat(b':')?;
            match &key[..] {
                b"name" => {
                    p.peek();
                    let at = p.at;
                    m.name = p.string().ok_or(Bad("str", at))?;
                }
                b"asize" => m.asize = p.uint("u64")?,
                b"dsize" => m.dsize = p.uint("u64")?,
                b"mtime" => m.mtime = p.time()?,
                b"dev" => m.dev = Some(p.uint("u64")?),
                b"ino" => m.ino = p.uint("u64")?,
                b"nlink" => m.nlink = p.uint("u64")?.clamp(1, u32::MAX as u64) as u32,
                b"hlnkc" => m.hlnkc = p.bool()?,
                b"notreg" => m.notreg = p.bool()?,
                b"symlink" => m.symlink = p.bool()?,
                b"mode" => m.symlink |= p.uint("u64")? & 0xF000 == 0xA000,
                b"read_error" => m.read_err = p.bool()?,
                b"excluded" => {
                    let s = p.text()?;
                    let hit = LABELS.iter().find(|l| l.1.as_bytes() == s);
                    m.excl = hit.map_or(Excl::None, |l| l.0);
                }
                _ => p.skip()?,
            }
            if p.peek() == Some(b'}') {
                p.at += 1;
                break;
            }
            p.eat(b',')?;
        }
        if m.name.is_empty() {
            return Err(Bad("non-empty entry name", p.at));
        }
        if m.name.contains(&0) {
            return Err(Bad("entry name without NUL byte", p.at));
        }
        if m.excl != Excl::None {
            (m.asize, m.dsize) = (0, 0);
        }
        Ok(m)
    }

    fn flags(&self, dir: bool) -> Flags {
        let kind = match (dir, self.symlink, self.notreg) {
            (true, ..) => Kind::Dir,
            (_, true, _) => Kind::Symlink,
            (_, _, true) => Kind::Other,
            _ => Kind::File,
        };
        Flags::new(kind, self.excl, if self.read_err { READ_ERR } else { 0 })
    }
}

pub fn import(data: &[u8]) -> Result<Tree, Bad> {
    let p = &mut Parser { d: data, at: 0 };
    p.eat(b'[')?;
    if p.uint("u64")? != 1 {
        return Err(Bad("unsupported ncdu version", p.at));
    }
    p.eat(b',')?;
    p.uint("u64")?;
    p.eat(b',')?;
    if p.peek() != Some(b'{') {
        return Err(Bad("ncdu metadata object", p.at));
    }
    p.skip()?;
    p.eat(b',')?;
    let is_dir = match p.peek() {
        None => return Err(Bad("unexpected eof", p.at)),
        Some(b) => b != b'{',
    };
    if is_dir {
        p.eat(b'[')?;
    }
    let m = Meta::parse(p)?;
    let mut t = Tree::new(&m.name, m.dsize, m.asize, m.mtime, m.dev.unwrap_or(0), 0);
    t.nodes[0].flags = m.flags(is_dir);
    t.count.errors = m.read_err as u64;
    if is_dir {
        read_dirs(p, &mut t)?;
        t.roll_up();
        t.finalize();
    } else {
        t.nodes[0].aux = clamp_mtime(m.mtime);
        let f = t.nodes[0].flags;
        t.count.dirs = 0;
        t.count.files = (f.live() && f.kind() == Kind::File) as u64;
        t.count.symlinks = (f.live() && f.kind() == Kind::Symlink) as u64;
    }
    p.eat(b']')?;
    match p.peek() {
        None => Ok(t),
        Some(_) => Err(Bad("end of input", p.at)),
    }
}

/// Reads the contents of the root array until it closes.
fn read_dirs(p: &mut Parser, t: &mut Tree) -> Result<(), Bad> {
    struct Open {
        /// `None` inside an excluded directory, whose contents are parsed but not kept.
        id: Option<Id>,
        dev: u64,
        kids: Vec<Id>,
    }
    let root_live = t.nodes[0].flags.live();
    let mut stack = vec![Open {
        id: root_live.then_some(ROOT),
        dev: t.dirs[0].dev,
        kids: vec![],
    }];
    while let Some(top) = stack.last() {
        if p.peek() == Some(b']') {
            p.at += 1;
            let Some(done) = stack.pop() else { break };
            if let Some(id) = done.id {
                let start = t.children.len() as u32;
                let di = t.node(id).aux as usize;
                t.dirs[di].child_start = start;
                t.dirs[di].child_len = done.kids.len() as u32;
                t.children.extend(done.kids);
            }
            continue;
        }
        p.eat(b',')?;
        let is_dir = match p.peek() {
            None => return Err(Bad("unexpected eof", p.at)),
            Some(b) => b == b'[',
        };
        if is_dir {
            if stack.len() >= MAX_DEPTH {
                return Err(Bad("ncdu directory nesting exceeds 4096 levels", p.at));
            }
            p.at += 1;
        }
        let m = Meta::parse(p)?;
        let (parent, parent_dev) = (top.id, top.dev);
        let dev = m.dev.unwrap_or(parent_dev);
        let Some(parent) = parent else {
            if is_dir {
                stack.push(Open {
                    id: None,
                    dev,
                    kids: vec![],
                });
            }
            continue;
        };
        let flags = m.flags(is_dir);
        let live = flags.live();
        let aux = if is_dir {
            t.dirs.len() as u32
        } else {
            clamp_mtime(m.mtime)
        };
        let id = t.push(parent, &m.name, m.dsize, m.asize, aux, flags);
        t.count.errors += m.read_err as u64;
        if let Some(top) = stack.last_mut() {
            top.kids.push(id);
        }
        let pd = t.node(parent).aux as usize;
        t.dirs[pd].items += live as u64;
        if is_dir {
            t.dirs.push(Dir {
                node: id,
                child_start: 0,
                child_len: 0,
                hidden: 0,
                items: 0,
                mtime: m.mtime,
                own_dsize: m.dsize,
                own_asize: m.asize,
                dev,
                ino: 0,
            });
            t.count.dirs += live as u64;
            stack.push(Open {
                id: live.then_some(id),
                dev,
                kids: vec![],
            });
            continue;
        }
        if !live {
            continue;
        }
        match flags.kind() {
            Kind::File => t.count.files += 1,
            Kind::Symlink => t.count.symlinks += 1,
            _ => {}
        }
        if (m.hlnkc || m.nlink > 1) && m.ino != 0 {
            let nlink = if m.nlink > 1 { m.nlink } else { 2 };
            t.add_link(id, (dev, m.ino), nlink, (m.dsize, m.asize), m.mtime);
        } else {
            let n = &mut t.nodes[parent as usize];
            n.dsize = n.dsize.saturating_add(m.dsize);
            n.asize = n.asize.saturating_add(m.asize);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_files_split_into_parent_and_leaf() {
        assert_eq!(split_path(b"a"), (&b"."[..], &b"a"[..]));
        assert_eq!(split_path(b"/a"), (&b"/"[..], &b"a"[..]));
        assert_eq!(split_path(b"x//b/"), (&b"x"[..], &b"b"[..]));
    }

    #[test]
    fn a_round_trip_keeps_bytes_and_links() {
        let src = b"[1,0,{},[{\"name\":\"r\",\"dsize\":1,\"dev\":3},\
            {\"name\":\"b\xff\\n\",\"asize\":5,\"dsize\":8,\"mtime\":9},\
            [{\"name\":\"d\",\"dev\":3},{\"name\":\"h\",\"dsize\":4,\"ino\":2,\"hlnkc\":true,\"nlink\":2}],\
            {\"name\":\"i\",\"dsize\":4,\"ino\":2,\"hlnkc\":true,\"nlink\":2},\
            {\"name\":\"x\",\"excluded\":\"pattern\"}]]";
        let t = import(src).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(t.size(ROOT, false), 13);
        assert_eq!(t.size(2, false), 0, "shared bytes belong to the root");
        let mut out = vec![];
        export(&t, 7, &mut out).unwrap();
        let again = import(&out).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(again.names, t.names);
        assert_eq!(again.size(ROOT, false), 13);
    }

    #[test]
    fn nesting_is_bounded() {
        let mut s = b"[1,0,{},".to_vec();
        for _ in 0..MAX_DEPTH + 1 {
            s.extend_from_slice(b"[{\"name\":\"d\"},");
        }
        assert!(matches!(import(&s), Err(Bad(m, _)) if m.contains("4096")));
    }
}
