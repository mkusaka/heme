//! Digest of a command's stdout, optionally with its lines sorted first.
#[cfg(target_arch = "aarch64")]
use crate::blake::Hasher as Blake3;
#[cfg(not(target_arch = "aarch64"))]
use blake3::Hasher as Blake3;
use sha2::{Digest as _, Sha256};

pub type Digest = [u8; 32];

pub struct Hasher {
    sha: Option<Sha256>,
    b3: Blake3,
    finished: bool,
    /// Sorting needs the whole output; otherwise hashing streams.
    lines: Option<Vec<u8>>,
}

impl Hasher {
    pub fn new(sha256: bool, sorted: bool) -> Hasher {
        Hasher {
            sha: sha256.then(Sha256::new),
            b3: Blake3::new(),
            finished: false,
            lines: sorted.then(Vec::new),
        }
    }
    fn update(&mut self, b: &[u8]) {
        match &mut self.sha {
            Some(s) => s.update(b),
            None => {
                self.b3.update(b);
            }
        }
    }
    pub fn push(&mut self, b: &[u8]) {
        match &mut self.lines {
            Some(v) => v.extend_from_slice(b),
            None => self.update(b),
        }
    }
    /// The digest; a second call answers zeroes.
    pub fn finish(&mut self) -> Digest {
        if std::mem::replace(&mut self.finished, true) {
            return [0; 32];
        }
        if let Some(all) = self.lines.take().filter(|v| !v.is_empty()) {
            // Whether the last line ends in a newline is preserved, so sorted input hashes as is.
            let body = all.strip_suffix(b"\n").unwrap_or(&all);
            let mut lines: Vec<&[u8]> = body.split(|b| *b == b'\n').collect();
            lines.sort_unstable();
            for (i, l) in lines.iter().enumerate() {
                if i > 0 {
                    self.update(b"\n");
                }
                self.update(l);
            }
            if body.len() < all.len() {
                self.update(b"\n");
            }
        }
        match self.sha.take() {
            Some(s) => s.finalize().into(),
            None => *self.b3.finalize().as_bytes(),
        }
    }
}

pub fn hex(d: &Digest) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// A 64-digit hexadecimal digest in lower case.
pub fn normalize_hex(s: &str) -> Option<String> {
    (s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(sha: bool, sorted: bool, parts: &[&[u8]]) -> String {
        let mut h = Hasher::new(sha, sorted);
        parts.iter().for_each(|p| h.push(p));
        hex(&h.finish())
    }

    #[test]
    fn known_digests() {
        assert_eq!(
            digest(true, false, &[b"a", b"bc"]),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            digest(false, false, &[]),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
        );
    }

    #[test]
    fn sorting_ignores_order_but_not_content() {
        let plain = digest(false, false, &[b"a\nb\nc\n"]);
        assert_eq!(digest(false, true, &[b"c\na", b"\nb\n"]), plain);
        assert_eq!(digest(false, true, &[b"a\nb\nc\n"]), plain);
        assert_ne!(digest(false, true, &[b"c\na\nb"]), plain);
        assert_ne!(digest(false, true, &[b"a\nb\nb\n"]), plain);
        assert_eq!(digest(true, true, &[]), digest(true, false, &[]));
        assert_eq!(
            digest(true, true, &[b"\n\n"]),
            digest(true, false, &[b"\n\n"])
        );
    }

    #[test]
    fn hexadecimal_digests_are_normalized() {
        assert_eq!(normalize_hex(&"AB".repeat(32)), Some("ab".repeat(32)));
        assert!(normalize_hex("ab").is_none() && normalize_hex(&"zz".repeat(32)).is_none());
    }
}
