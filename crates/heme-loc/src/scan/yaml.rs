//! YAML: quotes open strings only where a node starts, and `#` needs white space before it.
use super::{Cursor, Kind, Phase, Step, Str, find, is_ws};
use crate::simd::{WIDTH, any_of, text};
use heme_simd::U8x64;

/// Where the cursor is within the current node.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Node {
    LineStart,
    Ready,
    /// One, two or three dashes at the start of a line.
    Dash1,
    Dash2,
    Dash3,
    AfterColon,
    AfterDash,
    Plain,
    /// A tag or an anchor.
    Prop,
    /// After a quoted scalar or a flow collection.
    Closed,
}

impl Node {
    fn ready(self) -> bool {
        matches!(self, Node::LineStart | Node::Ready)
    }
}

type Table = [bool; 256];

/// White space, the end of a line, NUL, `#` and quotes, and also `more`.
const fn stops(more: &[u8]) -> Table {
    let mut table = [false; 256];
    let all = b" \t\r\x0b\x0c\n\0#\"'";
    let mut i = 0;
    while i < all.len() + more.len() {
        let b = if i < all.len() {
            all[i]
        } else {
            more[i - all.len()]
        };
        table[b as usize] = true;
        i += 1;
    }
    table
}

/// Where a plain scalar and a tag can change into something else, outside and inside `[]` or `{}`.
static PLAIN: [Table; 2] = [stops(b":"), stops(b":[]{},")];
static PROP: [Table; 2] = [stops(b""), stops(b"[]{},")];

impl Cursor<'_> {
    #[inline(never)]
    pub(super) fn yaml_code(&mut self) -> Step {
        let d = self.c.d;
        while self.i < d.len() {
            if self.st.flow == 0 && self.st.node == Node::LineStart && self.i + WIDTH <= d.len() {
                if !self.yaml_blocks() {
                    return Step::Binary;
                }
                if self.i >= d.len() {
                    break;
                }
            }
            let n = self.st.node;
            let in_flow = self.st.flow > 0;
            let table = match n {
                Node::Plain => Some(&PLAIN),
                Node::Prop => Some(&PROP),
                _ => None,
            };
            if let Some(table) = table {
                let table = &table[usize::from(in_flow)];
                let rest = d[self.i..].iter();
                self.i += rest.take_while(|b| !table[usize::from(**b)]).count();
                if self.i >= d.len() {
                    self.st.kind = Kind::Code;
                    break;
                }
            }
            let i = self.i;
            let b = d[i];
            if is_ws(b) {
                if self.st.kind == Kind::Start {
                    self.st.kind = Kind::Blank;
                }
                self.i += d[i..].iter().take_while(|b| is_ws(**b)).count();
                self.st.node = match n {
                    Node::Dash2 | Node::Plain | Node::Closed => Node::Plain,
                    _ => Node::Ready,
                };
                continue;
            }
            match b {
                0 => return Step::Binary,
                b'\n' => {
                    self.newline(i);
                    continue;
                }
                b'#' if self.st.kind == Kind::Start || is_ws(self.before(i)) => {
                    self.mark_comment();
                    if self.rest_of_line(i + 1, Phase::LineComment) == Step::Binary {
                        return Step::Binary;
                    }
                    continue;
                }
                b'"' | b'\'' if n.ready() => {
                    self.st.kind = Kind::Code;
                    self.i += 1;
                    let double = b == b'"';
                    let hit = if double {
                        find(d, i + 1, [0, b'\n', b'"', b'\\'])
                    } else {
                        find(d, i + 1, [0, b'\n', b'\''])
                    };
                    let closed = match d[hit..] {
                        [b'"', ..] if double => true,
                        [b'\'', next, ..] if !double => next != b'\'',
                        _ => false,
                    };
                    if closed {
                        self.st.node = Node::Closed;
                        self.i = hit + 1;
                        self.seg_lo = self.i;
                        continue;
                    }
                    self.st.phase = Phase::Str(if double { Str::Double } else { Str::Single });
                    return Step::Go;
                }
                b'#' | b'"' | b'\'' => {
                    self.st.kind = Kind::Code;
                    if n != Node::Prop {
                        self.st.node = Node::Plain;
                    }
                    self.i += 1;
                    continue;
                }
                _ => {}
            }
            if self.st.kind < Kind::Comment {
                self.line_lo = i;
                self.seg_lo = i;
            }
            self.st.kind = Kind::Code;
            self.i += 1;
            self.st.node = match b {
                b':' => match n {
                    Node::Closed => Node::Ready,
                    Node::Prop => n,
                    _ => Node::AfterColon,
                },
                b'[' | b'{' if n.ready() || in_flow => {
                    self.st.flow = self.st.flow.saturating_add(1);
                    Node::Ready
                }
                b']' | b'}' if in_flow => {
                    self.st.flow -= 1;
                    Node::Closed
                }
                b',' if in_flow => Node::Ready,
                b'-' => match n {
                    Node::LineStart => Node::Dash1,
                    Node::Dash1 => Node::Dash2,
                    Node::Dash2 => Node::Dash3,
                    Node::Ready => Node::AfterDash,
                    _ => Node::Plain,
                },
                b'?' if n.ready() => Node::AfterDash,
                b'!' | b'&' if n.ready() => Node::Prop,
                _ => Node::Plain,
            };
        }
        // A comment can have reached the end of the chunk.
        Step::Stop
    }

    /// Whole lines without quotes, `[]` and `{}`, 64 bytes at once: each is blank, a comment if a
    /// `#` comes first, or code. `false` for a NUL byte.
    fn yaml_blocks(&mut self) -> bool {
        let d = self.c.d;
        let from = self.i;
        let mut i = from;
        let mut open = u64::from(self.st.kind == Kind::Code);
        while i + WIDTH <= d.len() {
            let b = U8x64::load(d, i);
            let tokens = any_of(b, b"\"'[{]}".map(U8x64::splat)).bitmask();
            if b.eq(0).any() {
                return false;
            }
            let mut ends = b.eq(b'\n').bitmask();
            if tokens != 0 {
                ends &= (tokens & tokens.wrapping_neg()) - 1;
            }
            if ends == 0 {
                break;
            }
            let len = WIDTH - ends.leading_zeros() as usize;
            let keep = u64::MAX >> (WIDTH - len);
            let hashes = b.eq(b'#').bitmask() & keep;
            let sum = (text(b) & keep).wrapping_add(!ends).wrapping_add(open);
            let filled = u64::from((sum & ends).count_ones());
            // No carry has come to a `#` that is the first text of its line.
            let comments = u64::from((hashes & !sum).count_ones());
            self.code += filled - comments;
            self.comments += comments;
            self.blanks += u64::from(ends.count_ones()) - filled;
            open = 0;
            i += len;
        }
        if i > from {
            self.i = i;
            self.line_lo = i;
            self.seg_lo = i;
            self.st.kind = Kind::Start;
            self.st.prev = b' ';
        }
        true
    }
}
