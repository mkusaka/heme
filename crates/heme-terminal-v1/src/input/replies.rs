//! Replies that are strings: colours, the terminal's version, and capabilities.
use super::*;
use crate::caps::version;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reply {
    Rgb,
    Tc,
    Unsupported,
    Version,
    Foreground,
    Background,
    Palette,
    UnknownOsc,
    Unknown,
}

impl Reply {
    fn prefix(self) -> &'static [u8] {
        match self {
            Reply::Rgb => b"\x1bP1+r524742",
            Reply::Tc => b"\x1bP1+r5463",
            Reply::Unsupported => b"\x1bP0+r",
            Reply::Version => b"\x1bP>|",
            Reply::Foreground => b"\x1b]10;",
            Reply::Background => b"\x1b]11;",
            Reply::Palette => b"\x1b]4;",
            Reply::UnknownOsc => b"\x1b]",
            Reply::Unknown => b"\x1b_",
        }
    }

    pub fn prefix_len(self) -> usize {
        self.prefix().len()
    }

    /// Whether a BEL may end the string.
    pub fn allows_bel(self) -> bool {
        matches!(
            self,
            Reply::Foreground | Reply::Background | Reply::Palette | Reply::UnknownOsc
        )
    }
}

/// What starts at an escape byte.
pub enum Lead {
    /// Keys, or something that a key decoder understands.
    Key,
    /// Too short to tell.
    Wait,
    String(Reply),
    Report {
        event: Event,
        end: usize,
        resumed: bool,
    },
}

/// Classifies the sequence that starts `b[at..]`.
pub fn lead(b: &[u8], at: usize, last: bool, form: &Form, host: bool) -> Lead {
    let s = &b[at..];
    let wait = if last { Lead::Key } else { Lead::Wait };
    let known: &[Reply] = match s.get(1) {
        None => return wait,
        Some(b'[') => match s.get(2) {
            None => return wait,
            Some(b'?' | b'=') => {
                let c = Csi::parse(b, at + 2);
                return match c.end {
                    escape::End::Open => wait,
                    escape::End::Final(_) => match c.event(at, form, host) {
                        Event::Unknown { .. } => Lead::Key,
                        event => Lead::Report {
                            event,
                            end: c.len,
                            resumed: host && c.is_resume(),
                        },
                    },
                    _ => Lead::Key,
                };
            }
            _ => return Lead::Key,
        },
        Some(b'P') => &[Reply::Rgb, Reply::Tc, Reply::Unsupported, Reply::Version],
        Some(b']') => &[Reply::Foreground, Reply::Background, Reply::Palette],
        Some(b'_' | b'^' | b'X') => &[],
        _ => return Lead::Key,
    };
    if s.len() == 2 {
        return wait;
    }
    for reply in known {
        let prefix = reply.prefix();
        if s.starts_with(prefix) {
            return Lead::String(*reply);
        }
        if !last && prefix.starts_with(s) {
            return Lead::Wait;
        }
    }
    let other = if s[1] == b']' {
        Reply::UnknownOsc
    } else {
        Reply::Unknown
    };
    // An empty string is one, but an escape that starts something else is a key.
    match (s[2], s.get(3)) {
        (0x1B, None) => wait,
        (0x1B, Some(b'\\')) => Lead::String(other),
        (0x1B, Some(_)) => Lead::Key,
        _ => Lead::String(other),
    }
}

/// A colour as X11 writes it: `rgb:` and three components of one to four hex digits.
fn color(b: &[u8]) -> Option<u32> {
    let text = std::str::from_utf8(b).ok()?.strip_prefix("rgb:")?;
    let mut parts = text.split('/').map(|s| {
        let fits = (1..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit());
        let max = 16u32.pow(s.len().min(4) as u32) - 1;
        let v = fits.then(|| u32::from_str_radix(s, 16).ok())??;
        Some((v * 255 + max / 2) / max)
    });
    let rgb = [parts.next()??, parts.next()??, parts.next()??];
    let whole = parts.next().is_none();
    whole.then_some(rgb[0] << 16 | rgb[1] << 8 | rgb[2])
}

/// Whether a version number may start `b`.
fn starts_version(b: &[u8]) -> bool {
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    b.is_empty()
        || b[0] == b'('
        || digit(0)
        || matches!(b[0], b'v' | b'V') && digit(1)
        || b.starts_with(b"next-") && digit(5)
}

/// The terminal's name and version, as `name version` or `name(version)`.
fn named(b: &[u8]) -> Option<Event> {
    let mut stop = 0;
    let mut first_space = None;
    while stop < b.len() && b[stop] != b'(' {
        if b[stop] != b' ' {
            stop += 1;
            continue;
        }
        first_space.get_or_insert(stop);
        let next = stop + b[stop..].iter().take_while(|c| **c == b' ').count();
        if starts_version(&b[next..]) {
            break;
        }
        stop = next;
    }
    let name = |to: usize| {
        Kind::named(
            std::str::from_utf8(&b[..to])
                .unwrap_or("")
                .trim_end_matches(' '),
        )
    };
    let mut kind = name(stop);
    if kind == Kind::Unknown {
        // The first word alone may be the name.
        stop = first_space?;
        kind = name(stop);
    }
    if kind == Kind::Unknown {
        return None;
    }
    let text = std::str::from_utf8(&b[stop..]).unwrap_or("");
    let mut v = text
        .trim_start_matches([' ', '('])
        .trim_end_matches([')', ' ']);
    if let Some(rest) = v.strip_prefix(['v', 'V'])
        && rest.starts_with(|c: char| c.is_ascii_digit())
    {
        v = rest;
    }
    Some(Event::Version {
        kind,
        version: version(v),
    })
}

/// The meaning of a whole reply, without its terminator. `at` and `end` locate it.
pub fn event(reply: Reply, b: &[u8], at: usize, end: usize) -> Event {
    let known = b.get(reply.prefix_len()..).and_then(|body| match reply {
        Reply::Unsupported | Reply::UnknownOsc | Reply::Unknown => None,
        Reply::Rgb => {
            let eight = body.eq_ignore_ascii_case(b"=382f382f38");
            (body.is_empty() || body == b"=38" || eight).then_some(Event::TrueColor)
        }
        Reply::Tc => body.is_empty().then_some(Event::TrueColor),
        Reply::Version => named(body),
        Reply::Foreground => color(body).map(Event::Foreground),
        Reply::Background => color(body).map(|rgb| {
            let part = |shift: u32| rgb >> shift & 255;
            Event::Background {
                light: 299 * part(16) + 587 * part(8) + 114 * part(0) >= 128_000,
                rgb: Some(rgb),
            }
        }),
        Reply::Palette => {
            let semi = body.iter().position(|b| *b == b';')?;
            let digits = &body[..semi];
            let slot = std::str::from_utf8(digits).ok()?;
            let plain = digits.iter().all(u8::is_ascii_digit);
            Some(Event::Palette {
                slot: slot.parse().ok().filter(|_| plain)?,
                rgb: color(&body[semi + 1..])?,
            })
        }
    });
    known.unwrap_or(unknown(at, end))
}
