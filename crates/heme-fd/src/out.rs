//! Record formatting: the plain, coloured, templated and hyperlinked forms of one result.
use crate::exec::{self, Token};

pub const FLUSH_AT: usize = 64 * 1024;

const COLOR_ON: &[u8] = b"\x1b[1;32m";
const COLOR_OFF: &[u8] = b"\x1b[0m";

/// How every record is written.
pub struct Style {
    pub terminator: u8,
    pub color: bool,
    /// `--path-separator`; an empty replacement removes separators.
    pub separator: Option<Vec<u8>>,
    pub template: Option<Vec<Token>>,
    /// The directory OSC 8 links resolve relative records against.
    pub link_base: Option<Vec<u8>>,
    /// Directories end in a separator, except in templates and in what a command receives.
    pub dir_slash: bool,
}

/// Appends `src` with its separators rewritten.
pub fn mapped(out: &mut Vec<u8>, src: &[u8], sep: Option<&[u8]>) {
    let Some(sep) = sep else {
        out.extend_from_slice(src);
        return;
    };
    for (i, part) in src.split(|b| *b == b'/').enumerate() {
        if i > 0 {
            out.extend_from_slice(sep);
        }
        out.extend_from_slice(part);
    }
}

fn link(out: &mut Vec<u8>, base: &[u8], prefix: &[u8], body: &[u8]) {
    let trim = |p| <[u8]>::strip_prefix(p, b"./").unwrap_or(p);
    let (prefix, body) = (trim(prefix), trim(body));
    let lead = if prefix.is_empty() { body } else { prefix };
    out.extend_from_slice(b"\x1b]8;;file://");
    let mut url = |bytes: &[u8]| {
        for &b in bytes {
            if b.is_ascii_alphanumeric() || b"/:-._~".contains(&b) {
                out.push(b);
            } else {
                const HEX: &[u8] = b"0123456789ABCDEF";
                out.extend([b'%', HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]]);
            }
        }
    };
    if lead.first() != Some(&b'/') {
        url(base);
        if !base.ends_with(b"/") {
            url(b"/");
        }
    }
    url(prefix);
    url(body);
    out.extend_from_slice(b"\x1b\\");
}

impl Style {
    /// Appends one record: `prefix` then `body`, highlighting `span` of `body`.
    pub fn record(
        &self,
        out: &mut Vec<u8>,
        prefix: &[u8],
        body: &[u8],
        span: (usize, usize),
        dir: bool,
    ) {
        let sep = self.separator.as_deref();
        if let Some(base) = &self.link_base {
            link(out, base, prefix, body);
        }
        if let Some(t) = &self.template {
            exec::expand(t, &[prefix, body].concat(), true, sep, out);
        } else {
            mapped(out, prefix, sep);
            if self.color && span.1 > span.0 {
                let (lo, hi) = (span.0, span.1.min(body.len()));
                mapped(out, &body[..lo], sep);
                out.extend_from_slice(COLOR_ON);
                mapped(out, &body[lo..hi], sep);
                out.extend_from_slice(COLOR_OFF);
                mapped(out, &body[hi..], sep);
            } else {
                mapped(out, body, sep);
            }
        }
        if dir && self.dir_slash {
            mapped(out, b"/", sep);
        }
        if self.link_base.is_some() {
            out.extend_from_slice(b"\x1b]8;;\x1b\\");
        }
        out.push(self.terminator);
    }
}
