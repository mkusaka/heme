//! YAML: quotes open strings only where a node starts, and `#` needs white space before it.
use super::{Cursor, Kind, Phase, Str, is_ws};

/// Where the cursor is within the current node.
#[derive(Clone, Copy, PartialEq, Eq)]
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

impl Cursor<'_> {
    pub(super) fn yaml_code(&mut self) {
        while let Some(b) = self.at(self.i) {
            let i = self.i;
            let n = self.node;
            if is_ws(b) {
                if self.kind == Kind::Start {
                    self.kind = Kind::Blank;
                }
                self.i += 1;
                self.node = match n {
                    Node::Dash2 | Node::Plain | Node::Closed => Node::Plain,
                    _ => Node::Ready,
                };
                continue;
            }
            if b == b'\n' {
                self.newline(i);
                continue;
            }
            if b == b'#' {
                if self.kind == Kind::Start || is_ws(self.before(i)) {
                    self.mark_comment();
                    self.rest_of_line(i + 1);
                    continue;
                }
                self.kind = Kind::Code;
                if n != Node::Prop {
                    self.node = Node::Plain;
                }
                self.i += 1;
                continue;
            }
            if matches!(b, b'"' | b'\'') {
                self.kind = Kind::Code;
                self.i += 1;
                if n.ready() {
                    let double = b == b'"';
                    self.phase = Phase::Str(if double { Str::Double } else { Str::Single });
                    return;
                }
                if n != Node::Prop {
                    self.node = Node::Plain;
                }
                continue;
            }
            if self.kind != Kind::Code {
                self.kind = Kind::Code;
                self.line_lo = i;
                self.seg_lo = i;
            }
            self.i += 1;
            let in_flow = self.flow > 0;
            self.node = match b {
                // Inside a plain scalar or a tag most punctuation is text.
                _ if n == Node::Plain && !matches!(b, b':' | b'[' | b'{' | b']' | b'}' | b',') => n,
                b'[' | b'{' | b']' | b'}' | b',' if n == Node::Plain && !in_flow => n,
                _ if n == Node::Prop && !(in_flow && b"[{]},".contains(&b)) => n,
                b':' if n == Node::Closed => Node::Ready,
                b':' => Node::AfterColon,
                b'[' | b'{' if n.ready() || in_flow => {
                    self.flow = self.flow.saturating_add(1);
                    Node::Ready
                }
                b']' | b'}' if in_flow => {
                    self.flow -= 1;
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
    }
}
