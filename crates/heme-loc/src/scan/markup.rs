//! HTML and XML: quotes matter only inside tags, and scripts and styles are raw text.
use super::{Cursor, Kind, is_ws};
use memchr::memchr2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    Text,
    Tag,
    OpenScript,
    OpenStyle,
    RawScript,
    RawStyle,
}

impl Markup {
    fn in_tag(self) -> bool {
        matches!(self, Markup::Tag | Markup::OpenScript | Markup::OpenStyle)
    }
    /// Whether a quote after the byte `before` opens an attribute value.
    pub fn quote_opens(self, before: u8) -> bool {
        self.in_tag() && (before == b'=' || is_ws(before))
    }
}

/// Whether `d` starts with the tag `name`, in any case, and a byte that ends a tag name.
fn is_tag(d: &[u8], name: &[u8]) -> bool {
    let end = d.get(name.len()).copied();
    end.is_some_and(|b| is_ws(b) || matches!(b, b'\n' | b'>' | b'/'))
        && d.iter().zip(name).all(|(b, n)| b | 32 == *n)
}

impl Cursor<'_> {
    pub(super) fn markup_hit(&self) -> Option<usize> {
        let rest = &self.d[self.i..];
        let hit = if self.markup.in_tag() {
            rest.iter()
                .position(|b| matches!(b, b'\n' | b'>' | b'"' | b'\''))
        } else {
            memchr2(b'\n', b'<', rest)
        };
        hit.map(|n| self.i + n)
    }

    /// Follows a tag that starts or ends at `hit`; `false` when nothing does.
    pub(super) fn markup_step(&mut self, hit: usize, b: u8) -> bool {
        let rest = &self.d[hit + 1..];
        let mut len = 1;
        match (b, self.markup) {
            (b'<', Markup::Text) => {
                if is_tag(rest, b"script") {
                    self.markup = Markup::OpenScript;
                    len = 7;
                } else if is_tag(rest, b"style") {
                    self.markup = Markup::OpenStyle;
                    len = 6;
                } else {
                    let alpha = |i: usize| rest.get(i).is_some_and(u8::is_ascii_alphabetic);
                    let slash = matches!(rest.first(), Some(b'/' | b'?'));
                    if alpha(0) || slash || rest.first() == Some(&b'!') && alpha(1) {
                        self.markup = Markup::Tag;
                    }
                }
            }
            (b'<', Markup::RawScript | Markup::RawStyle) => {
                let name: &[u8] = if self.markup == Markup::RawScript {
                    b"script"
                } else {
                    b"style"
                };
                if rest.strip_prefix(b"/").is_some_and(|r| is_tag(r, name)) {
                    self.markup = Markup::Tag;
                    len = 2 + name.len();
                }
            }
            (b'>', m) if m.in_tag() => {
                self.markup = match m {
                    _ if self.before(hit) == b'/' => Markup::Text,
                    Markup::OpenScript => Markup::RawScript,
                    Markup::OpenStyle => Markup::RawStyle,
                    _ => Markup::Text,
                };
            }
            _ => return false,
        }
        self.kind = Kind::Code;
        self.i = hit + len;
        true
    }
}
