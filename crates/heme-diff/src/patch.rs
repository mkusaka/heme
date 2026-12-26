//! `--apply`: one file's unified patch, checked byte for byte.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// The patch cannot be read.
    Bad,
    /// A line of the file is not what the patch expects.
    Mismatch,
    /// The patch is for more than one file.
    MultiFile,
}

pub struct Header {
    pub a_start: usize,
    pub a_count: usize,
    pub b_count: usize,
}

/// `N` or `N,N` with at most eighteen digits each; a missing count is one.
fn range(s: &[u8]) -> Option<((usize, usize), &[u8])> {
    let number = |s: &[u8]| -> Option<(usize, usize)> {
        let n = s.iter().take_while(|b| b.is_ascii_digit()).count();
        let text = std::str::from_utf8(&s[..n]).ok()?;
        (n <= 18).then_some(())?;
        Some((text.parse().ok()?, n))
    };
    let (start, n) = number(s)?;
    let s = &s[n..];
    match s.strip_prefix(b",") {
        None => Some(((start, 1), s)),
        Some(s) => {
            let (count, n) = number(s)?;
            Some(((start, count), &s[n..]))
        }
    }
}

/// `@@ -A[,N] +B[,M] @@`, then white space or the end of the line.
pub fn header(line: &[u8]) -> Option<Header> {
    let field = |s: &[u8], mark: &[u8]| -> Option<usize> {
        let spaces = s.iter().take_while(|b| **b == b' ').count();
        (spaces > 0 && s[spaces..].starts_with(mark)).then_some(spaces + mark.len())
    };
    let s = line.strip_prefix(b"@@")?;
    let ((a_start, a_count), s) = range(&s[field(s, b"-")?..])?;
    let ((b_start, b_count), s) = range(&s[field(s, b"+")?..])?;
    let s = &s[field(s, b"@@")?..];
    if !matches!(s.first(), None | Some(b' ' | b'\t' | b'\n' | b'\r'))
        || a_count > 0 && a_start == 0
        || b_count > 0 && b_start == 0
    {
        return None;
    }
    Some(Header {
        a_start,
        a_count,
        b_count,
    })
}

fn is_old_file(line: &[u8]) -> bool {
    line.starts_with(b"--- ") || line.starts_with(b"---\t")
}

fn is_new_file(line: &[u8]) -> bool {
    line.starts_with(b"+++ ") || line.starts_with(b"+++\t")
}

/// Builds the patched file.
struct Output<'a> {
    base: &'a [u8],
    /// Bytes and lines of `base` already consumed.
    at: usize,
    line: usize,
    out: Vec<u8>,
    /// The output ended without a newline, so nothing may follow.
    ended: bool,
}

impl Output<'_> {
    /// The end of the next base line when it is exactly `want`.
    fn matches(&self, want: &[u8]) -> Result<usize, Refusal> {
        let rest = &self.base[self.at..];
        let last = !want.ends_with(b"\n");
        if rest.is_empty() || !rest.starts_with(want) || last && rest.len() != want.len() {
            return Err(Refusal::Mismatch);
        }
        Ok(self.at + want.len())
    }

    /// Copies unchanged lines up to line `to`.
    fn copy_until(&mut self, to: usize) -> Result<(), Refusal> {
        if to == self.line {
            return Ok(());
        }
        let mut end = self.at;
        for _ in self.line..to {
            if end == self.base.len() {
                return Err(Refusal::Mismatch);
            }
            let rest = &self.base[end..];
            end += memchr::memchr(b'\n', rest).map_or(rest.len(), |i| i + 1);
        }
        if self.ended {
            return Err(Refusal::Bad);
        }
        self.out.extend_from_slice(&self.base[self.at..end]);
        self.ended = self.base[end - 1] != b'\n';
        (self.at, self.line) = (end, to);
        Ok(())
    }
}

pub fn apply(base: &[u8], patch: &[u8]) -> Result<Vec<u8>, Refusal> {
    let lines: Vec<&[u8]> = patch.split_inclusive(|b| *b == b'\n').collect();
    let mut o = Output {
        base,
        at: 0,
        line: 0,
        out: Vec::with_capacity(base.len() + patch.len()),
        ended: false,
    };
    #[derive(PartialEq)]
    enum Phase {
        Before,
        /// After `diff --git`: a `---` line belongs to the same file.
        GitHeader,
        InFile,
    }
    let mut phase = Phase::Before;
    let mut applied = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        if line.starts_with(b"diff --git ") {
            if phase != Phase::Before {
                return Err(Refusal::MultiFile);
            }
            phase = Phase::GitHeader;
        } else if is_old_file(line) {
            if phase == Phase::InFile {
                return Err(Refusal::MultiFile);
            }
            phase = Phase::InFile;
        } else if line.starts_with(b"@@") {
            let h = header(line).ok_or(Refusal::Bad)?;
            // A hunk without old lines names the line before it.
            let target = h.a_start - usize::from(h.a_count > 0);
            if target < o.line {
                return Err(Refusal::Bad);
            }
            o.copy_until(target)?;
            i = hunk(&mut o, &h, &lines, i)?;
            phase = Phase::InFile;
            applied = true;
        }
    }
    if !applied {
        return Err(Refusal::Bad);
    }
    if o.at < base.len() {
        if o.ended {
            return Err(Refusal::Bad);
        }
        o.out.extend_from_slice(&base[o.at..]);
    }
    Ok(o.out)
}

/// Applies the body that starts at line `i` and returns the line after it.
fn hunk(o: &mut Output, h: &Header, lines: &[&[u8]], mut i: usize) -> Result<usize, Refusal> {
    let (mut old, mut new) = (0, 0);
    while i < lines.len() {
        let line = lines[i];
        let full = old == h.a_count && new == h.b_count;
        // Some tools strip the space of an empty context line.
        let bare = line == b"\n";
        if full && bare {
            break;
        }
        let next_file = || is_old_file(line) && lines.get(i + 1).is_some_and(|l| is_new_file(l));
        if full && next_file() {
            break;
        }
        let (tag, mut text) = if bare {
            (b' ', line)
        } else {
            (line[0], &line[1..])
        };
        if !matches!(tag, b' ' | b'-' | b'+') {
            break;
        }
        if !text.ends_with(b"\n") {
            return Err(Refusal::Bad);
        }
        i += 1;
        let unterminated = lines.get(i).is_some_and(|l| l.starts_with(b"\\ "));
        if unterminated {
            if bare {
                return Err(Refusal::Bad);
            }
            text = &text[..text.len() - 1];
            i += 1;
        }
        let takes_old = tag != b'+';
        let takes_new = tag != b'-';
        if takes_new && o.ended || takes_old && old == h.a_count || takes_new && new == h.b_count {
            return Err(Refusal::Bad);
        }
        if takes_old {
            o.at = o.matches(text)?;
            o.line += 1;
            old += 1;
        }
        if takes_new {
            o.out.extend_from_slice(text);
            o.ended |= unterminated;
            new += 1;
        }
    }
    if (old, new) == (h.a_count, h.b_count) {
        Ok(i)
    } else {
        Err(Refusal::Bad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_and_refuses() {
        let p = b"--- a\n+++ b\n@@ -1,3 +1,3 @@ f\n a\n-b\n+B\n c\n";
        assert_eq!(apply(b"a\nb\nc\nd\n", p).unwrap(), b"a\nB\nc\nd\n");
        assert_eq!(apply(b"a\nx\nc\n", p), Err(Refusal::Mismatch));
        assert_eq!(apply(b"a\n", b"text\n"), Err(Refusal::Bad));
        let two = [&p[..], p].concat();
        assert_eq!(apply(b"a\nb\nc\n", &two), Err(Refusal::MultiFile));
        let end = b"@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+b\n";
        assert_eq!(apply(b"a", end).unwrap(), b"b\n");
        assert_eq!(apply(b"a\n", end), Err(Refusal::Mismatch));
    }
}
