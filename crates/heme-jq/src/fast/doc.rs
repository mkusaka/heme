//! Plans for a whole document: lengths, keys, sorting, filtering by kind, and editing one path.
use super::identity::{nested, newline};
use super::matching::{combine, is_number, parse_short, safe_arith};
use super::plan::{BOOLEANS, DocPlan, EditOp, EditPlan, NULLS, NUMBERS, Rhs, STRINGS};
use super::scan::{
    Dup, Kinds, MAX_DEPTH, Span, Track, needs_layout, push_number, push_str, skip_deep,
    skip_scalar, skip_str, skip_ws,
};
use super::stream::{Keyed, sort_keyed};
use super::{Hit, Step, emitted, identity};
use crate::ast::Bin;
use crate::eval::MAX_STEPS;
use crate::num;
use crate::write::{Format, Style};

/// Steps from one array element to the next; `Err` holds the end of the array.
#[inline(always)]
pub fn next_element(d: &[u8], at: usize) -> Option<Result<usize, usize>> {
    let i = skip_ws(d, at);
    match *d.get(i)? {
        b']' => Some(Err(i + 1)),
        b',' => {
            let i = skip_ws(d, i + 1);
            (i < d.len()).then_some(Ok(i))
        }
        _ => None,
    }
}

/// The number of elements in the array at `at`, and its end.
pub fn skip_count(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut i = skip_ws(d, at + 1);
    if *d.get(i)? == b']' {
        return Some((0, i + 1));
    }
    let mut n = 0;
    loop {
        i = skip_deep(d, i, 1)?;
        n += 1;
        match next_element(d, i)? {
            Ok(next) => i = next,
            Err(end) => return Some((n, end)),
        }
    }
}

/// Records the names of the object at `at`; answers how many there are and the object's end.
fn names(dup: &mut Dup, d: &[u8], at: usize) -> Option<(usize, usize)> {
    dup.reset();
    dup.push(0);
    let mut i = skip_ws(d, at + 1);
    if *d.get(i)? == b'}' {
        return Some((0, i + 1));
    }
    let mut n = 0;
    loop {
        if *d.get(i)? != b'"' {
            return None;
        }
        let (end, escaped) = skip_str(d, i)?;
        if escaped || !dup.add(0, d, i + 1, end - 1) {
            return None;
        }
        i = skip_ws(d, end);
        if *d.get(i)? != b':' {
            return None;
        }
        i = skip_ws(d, skip_deep(d, skip_ws(d, i + 1), 1)?);
        n += 1;
        match *d.get(i)? {
            b'}' => return Some((n, i + 1)),
            b',' => i = skip_ws(d, i + 1),
            _ => return None,
        }
    }
}

/// `length`, and the end of the value.
pub fn length(dup: &mut Dup, d: &[u8], at: usize, eof: bool) -> Option<(usize, usize)> {
    match *d.get(at)? {
        b'[' => skip_count(d, at),
        b'{' => names(dup, d, at),
        b'"' => {
            let stop = super::scan::stop_at(d, at + 1);
            (d.get(stop) == Some(&b'"')).then_some((stop - at - 1, stop + 1))
        }
        b'n' => Some((0, skip_scalar(d, at, Track::Ignore, eof, &mut true)?)),
        _ => None,
    }
}

/// An array written element by element.
pub struct List<'a> {
    out: &'a mut Vec<u8>,
    f: &'a Format,
    empty: bool,
}

impl List<'_> {
    pub fn new<'a>(out: &'a mut Vec<u8>, f: &'a Format) -> List<'a> {
        out.push(b'[');
        List {
            out,
            f,
            empty: true,
        }
    }
    pub fn item(&mut self) -> &mut Vec<u8> {
        if !self.empty {
            self.out.push(b',');
        }
        if !self.f.compact {
            newline(self.out, 1);
        }
        self.empty = false;
        self.out
    }
    pub fn end(self) {
        if !self.empty && !self.f.compact {
            self.out.push(b'\n');
        }
        self.out.push(b']');
        if self.f.style != Style::Join {
            self.out.push(b'\n');
        }
    }
}

fn keys(out: &mut Vec<u8>, dup: &mut Dup, d: &[u8], at: usize, sorted: bool, f: &Format) -> Hit {
    let end = match *d.get(at)? {
        b'{' => {
            let (_, end) = names(dup, d, at)?;
            let mut all = dup.names();
            if sorted {
                all.sort_unstable_by(|a, b| a.of(d).cmp(b.of(d)));
            }
            let mut list = List::new(out, f);
            for n in all {
                list.item().extend_from_slice(&d[n.start - 1..n.end + 1]);
            }
            list.end();
            end
        }
        b'[' => {
            let (n, end) = skip_count(d, at)?;
            let mut list = List::new(out, f);
            for i in 0..n {
                num::push_i64(list.item(), i as i64);
            }
            list.end();
            end
        }
        _ => return None,
    };
    emitted(end)
}

/// `sort` or `unique` of an array of numbers.
fn sort_numbers(out: &mut Vec<u8>, d: &[u8], at: usize, unique: bool, f: &Format) -> Hit {
    if *d.get(at)? != b'[' {
        return None;
    }
    let mut i = skip_ws(d, at + 1);
    if *d.get(i)? == b']' {
        List::new(out, f).end();
        return emitted(i + 1);
    }
    // Integers of up to 18 digits sort as machine words.
    let mut ints = vec![];
    let end = loop {
        let end = skip_scalar(d, i, Track::Ignore, false, &mut true)?;
        let Some(v) = num::canon_int(&d[i..end]) else {
            return sort_decimals(out, d, at, unique, f);
        };
        ints.push(v);
        match next_element(d, end)? {
            Ok(next) => i = next,
            Err(end) => break end,
        }
    };
    ints.sort_unstable();
    if unique {
        ints.dedup();
    }
    let mut list = List::new(out, f);
    for v in ints {
        num::push_i64(list.item(), v);
    }
    list.end();
    emitted(end)
}

fn sort_decimals(out: &mut Vec<u8>, d: &[u8], at: usize, unique: bool, f: &Format) -> Hit {
    let mut all = Keyed::default();
    let mut i = skip_ws(d, at + 1);
    let end = loop {
        if !is_number(*d.get(i)?) {
            return None;
        }
        let end = skip_scalar(d, i, Track::Ignore, false, &mut true)?;
        let at = Span { start: i, end };
        all.push(num::top40(at.of(d))?, at)?;
        match next_element(d, end)? {
            Ok(next) => i = next,
            Err(end) => break end,
        }
    };
    let order = sort_keyed(d, &mut all, false);
    let mut list = List::new(out, f);
    for (k, same) in order {
        if unique && same {
            continue;
        }
        let text = all.spans[k].of(d);
        if needs_layout(text) {
            push_number(list.item(), text);
        } else {
            list.item().extend_from_slice(text);
        }
    }
    list.end();
    emitted(end)
}

/// `.. | numbers` and the like: every scalar of the wanted kinds, in document order.
fn kinds(
    out: &mut Vec<u8>,
    dup: &mut Dup,
    d: &[u8],
    at: usize,
    eof: bool,
    style: Style,
    mask: u8,
) -> Hit {
    let raw = style != Style::Json;
    dup.reset();
    let mut open_kinds = Kinds::default();
    let (mut i, mut open, mut key) = (at, 0, false);
    let mut last = None;
    for _ in 0..MAX_STEPS {
        if key {
            if *d.get(i)? != b'"' {
                return None;
            }
            let (end, escaped) = skip_str(d, i)?;
            let new = match escaped {
                true => dup.add_escaped(open - 1, d, i + 1, end - 1),
                false => dup.add(open - 1, d, i + 1, end - 1),
            };
            i = skip_ws(d, end);
            if !new || *d.get(i)? != b':' {
                return None;
            }
            i = skip_ws(d, i + 1);
        }
        match *d.get(i)? {
            c @ (b'{' | b'[') => {
                if open >= MAX_DEPTH {
                    return None;
                }
                i = skip_ws(d, i + 1);
                if *d.get(i)? == c + 2 {
                    i += 1;
                } else {
                    key = c == b'{';
                    open_kinds.set(open, key);
                    if key {
                        dup.push(open);
                    }
                    open += 1;
                    continue;
                }
            }
            c => {
                let (bit, truthy) = match c {
                    b'"' => (STRINGS, true),
                    b'n' => (NULLS, false),
                    b't' => (BOOLEANS, true),
                    b'f' => (BOOLEANS, false),
                    _ => (NUMBERS, true),
                };
                let start = i;
                let mut escaped = false;
                if c == b'"' {
                    (i, escaped) = skip_str(d, i)?;
                } else {
                    i = skip_scalar(d, i, Track::Ignore, eof && open == 0, &mut true)?;
                }
                if mask & bit != 0 {
                    let at = Span { start, end: i };
                    if c == b'"' {
                        push_str(out, d, at, escaped, raw);
                    } else if bit == NUMBERS && needs_layout(at.of(d)) {
                        push_number(out, at.of(d));
                    } else {
                        out.extend_from_slice(at.of(d));
                    }
                    if style != Style::Join {
                        out.push(b'\n');
                    }
                    last = Some(truthy);
                }
            }
        }
        loop {
            if open == 0 {
                return Some(match last {
                    Some(truthy) => Step::Emitted { end: i, truthy },
                    None => Step::Skipped { end: i },
                });
            }
            i = skip_ws(d, i);
            key = open_kinds.object(open - 1);
            let c = *d.get(i)?;
            i += 1;
            if c == b',' {
                i = skip_ws(d, i);
                break;
            }
            if c != if key { b'}' } else { b']' } {
                return None;
            }
            open -= 1;
            if key {
                dup.pop(open);
            }
        }
    }
    None
}

/// `.[] | . + 1` over an array of numbers.
fn map_number(
    out: &mut Vec<u8>,
    d: &[u8],
    at: usize,
    op: Bin,
    rhs: &Rhs,
    wrap: bool,
    style: Style,
) -> Hit {
    if *d.get(at)? != b'[' {
        return None;
    }
    let nl = style != Style::Join;
    let mut i = skip_ws(d, at + 1);
    if *d.get(i)? == b']' {
        if !wrap {
            return Some(Step::Skipped { end: i + 1 });
        }
        out.extend_from_slice(if nl { b"[]\n" } else { b"[]" });
        return emitted(i + 1);
    }
    if wrap {
        out.push(b'[');
    }
    loop {
        if !is_number(*d.get(i)?) {
            return None;
        }
        let end = skip_scalar(d, i, Track::Ignore, false, &mut true)?;
        let text = &d[i..end];
        let int = rhs
            .int
            .and_then(|b| safe_arith(op, num::canon_int(text)?, b));
        match int {
            Some(v) => num::push_i64(out, v),
            None => num::push_double(out, combine(op, parse_short(text)?, rhs.f)?),
        }
        if !wrap && nl {
            out.push(b'\n');
        }
        match next_element(d, end)? {
            Ok(next) => i = next,
            Err(end) => {
                if wrap {
                    out.extend_from_slice(if nl { b"]\n" } else { b"]" });
                }
                return emitted(end);
            }
        }
        if wrap {
            out.push(b',');
        }
    }
}

impl DocPlan {
    pub fn run(
        &self,
        out: &mut Vec<u8>,
        dup: &mut Dup,
        d: &[u8],
        at: usize,
        eof: bool,
        f: &Format,
    ) -> Hit {
        match self {
            DocPlan::KeysLength if !matches!(d.get(at)?, b'[' | b'{') => None,
            DocPlan::Length | DocPlan::KeysLength => {
                let (n, end) = length(dup, d, at, eof)?;
                num::push_i64(out, n as i64);
                if f.style != Style::Join {
                    out.push(b'\n');
                }
                emitted(end)
            }
            DocPlan::Keys { sorted } => keys(out, dup, d, at, *sorted, f),
            DocPlan::Sort { unique } => sort_numbers(out, d, at, *unique, f),
            DocPlan::Kinds(mask) => kinds(out, dup, d, at, eof, f.style, *mask),
            DocPlan::MapNumber { op, rhs, wrap } if eof => {
                map_number(out, d, at, *op, rhs, *wrap, f.style)
            }
            DocPlan::MapNumber { .. } => None,
        }
    }
}

impl EditPlan {
    pub fn run(
        &self,
        out: &mut Vec<u8>,
        dup: &mut Dup,
        d: &[u8],
        at: usize,
        eof: bool,
        style: Style,
    ) -> Hit {
        let nl = style != Style::Join;
        if !self.each {
            dup.reset();
            let end = self.object(out, dup, d, at, 0)?;
            if nl {
                out.push(b'\n');
            }
            return emitted(end);
        }
        if !eof || *d.get(at)? != b'[' {
            return None;
        }
        let mut i = skip_ws(d, at + 1);
        out.push(b'[');
        let mut end = i + 1;
        if *d.get(i)? != b']' {
            out.reserve((d.len() - at).min(16 << 20));
            loop {
                dup.reset();
                i = self.object(out, dup, d, i, 0)?;
                match next_element(d, i)? {
                    Ok(next) => i = next,
                    Err(e) => {
                        end = e;
                        break;
                    }
                }
                out.push(b',');
            }
        }
        out.extend_from_slice(if nl { b"]\n" } else { b"]" });
        emitted(end)
    }

    /// Adds the member that the path names but the object lacks.
    fn missing(&self, out: &mut Vec<u8>, step: usize, first: bool) -> Option<()> {
        let v = match &self.op {
            EditOp::Del => return Some(()),
            EditOp::Set(v) => v,
            EditOp::Arith(Bin::Add, rhs) => &rhs.alone,
            EditOp::Arith(..) => return None,
        };
        if !first {
            out.push(b',');
        }
        for (i, name) in self.path[step..].iter().enumerate() {
            if i > 0 {
                out.push(b'{');
            }
            crate::write::string(out, name, false);
            out.push(b':');
        }
        out.extend_from_slice(v.as_bytes());
        out.resize(out.len() + self.path.len() - step - 1, b'}');
        Some(())
    }

    fn object(
        &self,
        out: &mut Vec<u8>,
        dup: &mut Dup,
        d: &[u8],
        at: usize,
        step: usize,
    ) -> Option<usize> {
        if step >= MAX_DEPTH || *d.get(at)? != b'{' {
            return None;
        }
        let want = self.path[step].as_bytes();
        let mut i = skip_ws(d, at + 1);
        out.push(b'{');
        if *d.get(i)? == b'}' {
            self.missing(out, step, true)?;
            out.push(b'}');
            return Some(i + 1);
        }
        dup.push(step);
        let (mut first, mut found) = (true, false);
        loop {
            if *d.get(i)? != b'"' {
                return None;
            }
            let (end, escaped) = skip_str(d, i)?;
            let name = Span { start: i, end };
            let new = if escaped {
                let same = super::scan::cmp_body(
                    d,
                    Span {
                        start: i + 1,
                        end: end - 1,
                    },
                    true,
                    want,
                );
                same.is_ne() && dup.add_escaped(step, d, i + 1, end - 1)
            } else {
                dup.add(step, d, i + 1, end - 1)
            };
            let colon = skip_ws(d, end);
            if !new || *d.get(colon)? != b':' {
                return None;
            }
            let v = skip_ws(d, colon + 1);
            let c = *d.get(v)?;
            let hit = !escaped && name.body(d) == want;
            let last = step + 1 == self.path.len();
            if hit && last && matches!(self.op, EditOp::Del) {
                found = true;
                i = skip_deep(d, v, step + 1)?;
            } else {
                if !first {
                    out.push(b',');
                }
                first = false;
                push_str(out, d, name, escaped, false);
                out.push(b':');
                if !hit {
                    i = nested(out, dup, d, v, step + 1)?;
                } else {
                    found = true;
                    i = match &self.op {
                        _ if !last => self.object(out, dup, d, v, step + 1)?,
                        EditOp::Set(text) => {
                            out.extend_from_slice(text.as_bytes());
                            skip_deep(d, v, step + 1)?
                        }
                        EditOp::Arith(op, rhs) => {
                            let end = skip_scalar(d, v, Track::Ignore, false, &mut true)?;
                            if c == b'n' && *op == Bin::Add {
                                out.extend_from_slice(rhs.alone.as_bytes());
                            } else if is_number(c) {
                                num::push_double(
                                    out,
                                    combine(*op, parse_short(&d[v..end])?, rhs.f)?,
                                );
                            } else {
                                return None;
                            }
                            end
                        }
                        EditOp::Del => return None,
                    };
                }
            }
            i = skip_ws(d, i);
            match *d.get(i)? {
                b'}' => break,
                b',' => i = skip_ws(d, i + 1),
                _ => return None,
            }
        }
        dup.pop(step);
        if !found {
            self.missing(out, step, first)?;
        }
        out.push(b'}');
        Some(i + 1)
    }
}

/// `.` with `-S`.
pub fn sorted(out: &mut Vec<u8>, dup: &mut Dup, d: &[u8], at: usize, eof: bool, f: &Format) -> Hit {
    if !matches!(d.get(at)?, b'{' | b'[') {
        return identity::compact(out, dup, d, at, eof, f.style);
    }
    let end = sorted_value(out, dup, d, at, 0, f.compact)?;
    if f.style != Style::Join {
        out.push(b'\n');
    }
    emitted(end)
}

/// A member that waits for its turn.
#[derive(Clone, Copy)]
pub struct Member {
    /// The first bytes of the name, in comparison order.
    prefix: u64,
    name: Span,
    value: Span,
    /// The value is a scalar whose text needs no change.
    plain: bool,
}

const MAX_SORTED: usize = 64;

fn sorted_value(
    out: &mut Vec<u8>,
    dup: &mut Dup,
    d: &[u8],
    at: usize,
    depth: usize,
    compact: bool,
) -> Option<usize> {
    if depth >= 32 {
        return None;
    }
    let c = *d.get(at)?;
    if !matches!(c, b'{' | b'[') {
        return nested(out, dup, d, at, 0);
    }
    let mut i = skip_ws(d, at + 1);
    if *d.get(i)? == c + 2 {
        out.extend_from_slice(&[c, c + 2]);
        return Some(i + 1);
    }
    out.push(c);
    let line = |out: &mut Vec<u8>, level| {
        if !compact {
            newline(out, level);
        }
    };
    if c == b'[' {
        loop {
            line(out, depth + 1);
            i = sorted_value(out, dup, d, i, depth + 1, compact)?;
            match next_element(d, i)? {
                Ok(next) => i = next,
                Err(end) => {
                    line(out, depth);
                    out.push(b']');
                    return Some(end);
                }
            }
            out.push(b',');
        }
    }
    let mut row = std::mem::take(dup.row(depth));
    row.clear();
    loop {
        if row.len() >= MAX_SORTED || *d.get(i)? != b'"' {
            return None;
        }
        let (end, escaped) = skip_str(d, i)?;
        if escaped {
            return None;
        }
        let name = Span {
            start: i + 1,
            end: end - 1,
        };
        let prefix = super::stream::prefix(name.of(d));
        i = skip_ws(d, end);
        if *d.get(i)? != b':' {
            return None;
        }
        let v = skip_ws(d, i + 1);
        let mut plain = true;
        i = match *d.get(v)? {
            b'"' => {
                let (end, escaped) = skip_str(d, v)?;
                plain = !escaped;
                end
            }
            b'{' | b'[' => {
                plain = false;
                skip_deep(d, v, depth + 1)?
            }
            _ => skip_scalar(d, v, Track::Clean, false, &mut plain)?,
        };
        let value = Span { start: v, end: i };
        let m = Member {
            prefix,
            name,
            value,
            plain,
        };
        // Insertion from the back: names are often sorted already.
        let mut at = row.len();
        while let Some(prev) = at.checked_sub(1).map(|j| row[j]) {
            let o = prev
                .prefix
                .cmp(&prefix)
                .then_with(|| prev.name.of(d).cmp(name.of(d)));
            if o.is_eq() {
                return None;
            }
            if o.is_lt() {
                break;
            }
            at -= 1;
        }
        row.insert(at, m);
        i = skip_ws(d, i);
        match *d.get(i)? {
            b'}' => break,
            b',' => i = skip_ws(d, i + 1),
            _ => return None,
        }
    }
    for (k, m) in row.iter().enumerate() {
        if k > 0 {
            out.push(b',');
        }
        line(out, depth + 1);
        out.extend_from_slice(&d[m.name.start - 1..m.name.end + 1]);
        out.extend_from_slice(if compact { b":" } else { b": " });
        if m.plain {
            out.extend_from_slice(m.value.of(d));
        } else {
            sorted_value(out, dup, d, m.value.start, depth + 1, compact)?;
        }
    }
    *dup.row(depth) = row;
    line(out, depth);
    out.push(b'}');
    Some(i + 1)
}
