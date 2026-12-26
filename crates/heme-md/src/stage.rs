//! Output staging on the stack (`stage_put` and friends in pkg/md/md.blood): short pieces gather in
//! a small buffer with overlapping fixed-size copies, and only full buffers reach the `Vec`.
use crate::bytes::{escape_lanes, find_escape, is_escape};
use crate::simd::{load16, load32, tz};

#[inline(always)]
fn put8(buf: &mut [u8], at: usize, v: [u8; 8]) {
    buf[at..at + 8].copy_from_slice(&v);
}

#[inline(always)]
fn get8(s: &[u8], at: usize) -> [u8; 8] {
    s[at..at + 8].try_into().unwrap()
}

/// Copies at most 32 bytes to `buf[at..]` with overlapping moves instead of a `memcpy` call.
#[inline(always)]
pub fn copy32(buf: &mut [u8], at: usize, s: &[u8]) {
    let n = s.len();
    let buf = &mut buf[at..at + n];
    if n >= 8 {
        if n <= 16 {
            put8(buf, 0, get8(s, 0));
            put8(buf, n - 8, get8(s, n - 8));
        } else {
            let (a, b) = (load16(s, 0), load16(s, n - 16));
            a.store((&mut buf[..16]).try_into().unwrap());
            b.store((&mut buf[n - 16..]).try_into().unwrap());
        }
    } else if n >= 4 {
        let (a, b): ([u8; 4], [u8; 4]) =
            (s[..4].try_into().unwrap(), s[n - 4..].try_into().unwrap());
        buf[..4].copy_from_slice(&a);
        buf[n - 4..].copy_from_slice(&b);
    } else if n > 0 {
        let mid = n >> 1;
        buf[0] = s[0];
        buf[mid] = s[mid];
        buf[n - 1] = s[n - 1];
    }
}

/// `copy32` for any length, 32 bytes a step.
#[inline(always)]
fn copy(buf: &mut [u8], at: usize, s: &[u8]) {
    let n = s.len();
    if n <= 32 {
        return copy32(buf, at, s);
    }
    let buf = &mut buf[at..at + n];
    let mut k = 0;
    while n - k >= 32 {
        load32(s, k).store(buf, k);
        k += 32;
    }
    if k < n {
        load32(s, n - 32).store(buf, n - 32);
    }
}

pub struct Stage<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> Stage<N> {
    #[inline(always)]
    pub fn new() -> Self {
        Stage {
            buf: [0; N],
            len: 0,
        }
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.len
    }

    /// The staged bytes from `from` on.
    #[inline(always)]
    pub fn since(&self, from: usize) -> &[u8] {
        &self.buf[from..self.len]
    }

    #[inline(always)]
    pub fn truncate(&mut self, len: usize) {
        self.len = len;
    }

    #[inline(always)]
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        if self.len > 0 {
            self.spill(out, b"");
        }
    }

    #[cold]
    #[inline(never)]
    fn spill(&mut self, out: &mut Vec<u8>, s: &[u8]) {
        out.extend_from_slice(&self.buf[..self.len]);
        out.extend_from_slice(s);
        self.len = 0;
    }

    /// Makes room for `n` more bytes.
    #[inline(always)]
    pub fn reserve(&mut self, out: &mut Vec<u8>, n: usize) {
        if self.len + n > N {
            self.flush(out);
        }
    }

    #[inline(always)]
    pub fn put(&mut self, out: &mut Vec<u8>, s: &[u8]) {
        if s.len() <= 128 && self.len + s.len() <= N {
            copy(&mut self.buf, self.len, s);
            self.len += s.len();
        } else {
            self.spill(out, s);
        }
    }

    /// Appends a piece for which there is room.
    #[inline(always)]
    pub fn push(&mut self, s: &[u8]) {
        copy(&mut self.buf, self.len, s);
        self.len += s.len();
    }

    #[inline(always)]
    pub fn byte(&mut self, out: &mut Vec<u8>, b: u8) {
        if self.len == N {
            self.flush(out);
        }
        self.buf[self.len] = b;
        self.len += 1;
    }

    /// Appends the entity for `b`. Needs 8 bytes of room.
    #[inline(always)]
    fn entity(&mut self, b: u8) {
        let (w, len) = match b {
            b'<' => (*b"&lt;\0\0\0\0", 4),
            b'>' => (*b"&gt;\0\0\0\0", 4),
            b'&' => (*b"&amp;\0\0\0", 5),
            b'"' => (*b"&quot;\0\0", 6),
            0 => (*b"\xef\xbf\xbd\0\0\0\0\0", 3),
            _ => (*b"&#39;\0\0\0", 5),
        };
        put8(&mut self.buf, self.len, w);
        self.len += len;
    }

    /// Appends `s[from..to]` (at most 32 bytes) and may write past it: 8 bytes of room are enough
    /// for a short piece.
    #[inline(always)]
    fn piece(&mut self, s: &[u8], from: usize, to: usize) {
        if to - from <= 8 && from + 8 <= s.len() {
            put8(&mut self.buf, self.len, get8(s, from));
        } else {
            copy32(&mut self.buf, self.len, &s[from..to]);
        }
        self.len += to - from;
    }
}

/// Appends `s` with HTML escapes.
#[inline]
pub fn escape(out: &mut Vec<u8>, s: &[u8], xhtml: bool) {
    let hit = find_escape(s, 0, xhtml);
    if hit == s.len() {
        out.extend_from_slice(s);
    } else {
        escape_from(out, s, hit, xhtml);
    }
}

/// `escape` once the first byte to replace is known. Every 32 input bytes grow to at most 192, so
/// the buffer is only checked once per block.
fn escape_from(out: &mut Vec<u8>, s: &[u8], first: usize, xhtml: bool) {
    const ROOM: usize = 312;
    let n = s.len();
    let mut st = Stage::<512>::new();
    if first <= 256 {
        st.push(&s[..first]);
    } else {
        out.extend_from_slice(&s[..first]);
    }
    st.entity(s[first]);
    let mut p = first + 1;
    while n - p >= 32 {
        if st.len > ROOM {
            st.flush(out);
        }
        let v = load32(s, p);
        let mut m = escape_lanes(v, xhtml).mask();
        if m == 0 {
            v.store(&mut st.buf, st.len);
            st.len += 32;
        } else {
            let mut seg = p;
            while m != 0 {
                let hit = p + tz(m);
                m &= m - 1;
                st.piece(s, seg, hit);
                st.entity(s[hit]);
                seg = hit + 1;
            }
            st.piece(s, seg, p + 32);
        }
        p += 32;
    }
    if st.len > ROOM {
        st.flush(out);
    }
    let mut seg = p;
    while p < n {
        if is_escape(s[p], xhtml) {
            st.piece(s, seg, p);
            st.entity(s[p]);
            seg = p + 1;
        }
        p += 1;
    }
    st.piece(s, seg, n);
    st.flush(out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_every_layout() {
        for len in 0..400 {
            for step in [1, 2, 7, 31, 32, 33, 300] {
                let s: Vec<u8> = (0..len)
                    .map(|i| {
                        if i % step == step / 2 {
                            b"<>&\"\0'"[i / step % 6]
                        } else {
                            b'a' + (i % 26) as u8
                        }
                    })
                    .collect();
                for xhtml in [true, false] {
                    let mut want = String::new();
                    for b in &s {
                        match b {
                            b'<' => want.push_str("&lt;"),
                            b'>' => want.push_str("&gt;"),
                            b'&' => want.push_str("&amp;"),
                            b'"' => want.push_str("&quot;"),
                            0 => want.push('\u{fffd}'),
                            b'\'' if !xhtml => want.push_str("&#39;"),
                            b => want.push(*b as char),
                        }
                    }
                    let mut got = b"x".to_vec();
                    escape(&mut got, &s, xhtml);
                    assert_eq!(got[1..], *want.as_bytes(), "{len} {step}");
                }
            }
        }
    }

    #[test]
    fn staged_pieces_keep_their_order() {
        let (mut out, mut want) = (vec![], vec![]);
        let mut st = Stage::<256>::new();
        for n in 0..200usize {
            let s: Vec<u8> = (0..n).map(|i| (i + n) as u8).collect();
            st.put(&mut out, &s);
            st.byte(&mut out, 0);
            want.extend_from_slice(&s);
            want.push(0);
        }
        st.flush(&mut out);
        assert_eq!(out, want);
    }
}
