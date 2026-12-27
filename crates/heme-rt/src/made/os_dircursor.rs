//! Translated from `std.os.DirCursor`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd/dirent.blood
impl DirCursor {
    /// The cursor's byte offset: the start of the record the next `next_in_chunk` decodes.
    pub fn at(self) -> u64 {
        self.at
    }
}

// std/os/fd/dirent.blood
impl DirCursor {
    /// Byte count filled into `buf` by the most recent `DirCursor.read_chunk` call.
    pub fn chunk_bytes(self) -> u64 {
        self.filled
    }
}

// std/os/fd/dirent.blood
impl DirCursor {
    /// Creates a fresh `DirCursor` positioned at the start of an open `DirFd`.
    pub fn new() -> DirCursor {
        DirCursor {
            seek: 0,
            filled: 0,
            at: 0,
            layout: rt::sys::dirent_layout(),
        }
    }
}

// std/os/fd/dirent.blood
impl DirCursor {
    /// Yields the next non-dot `RawDirent` from `dir`, refilling `buf` (`chunk_cap` bytes) as needed.
    pub fn next(
        &mut self,
        dir: &DirFd,
        buf: &mut Bytes,
        chunk_cap: u64,
    ) -> Result<Option<RawDirent>, Errno> {
        loop {
            if let Some(d) = self.next_in_chunk(buf)? {
                return Ok(Some(d));
            }
            if !self.read_chunk(dir, buf, chunk_cap)? {
                return Ok(None);
            }
        }
    }
}

// std/os/fd/dirent.blood
impl DirCursor {
    /// Yields the next non-dot `RawDirent` from the currently loaded chunk `buf[0..cur.filled]`, or
    /// `None` when the chunk is exhausted. Fails `EINVAL` on a malformed dirent record.
    pub fn next_in_chunk(&mut self, buf: &Bytes) -> Result<Option<RawDirent>, Errno> {
        while self.at < self.filled {
            let at: u64 = self.at;
            let (reclen, name_at, namlen, dtype, hidden) =
                rt::decode_dirent_at(buf, self.filled, at, self.layout)?;
            self.at = at + reclen;
            if !rt::is_dot_or_dotdot_bytes(buf, name_at, at + reclen) {
                let ino: u64 = if cfg!(target_os = "linux") {
                    load_u64_le(buf, at)
                } else {
                    0
                };
                return Ok(Some(RawDirent {
                    name_off: name_at,
                    name_len: namlen,
                    dtype,
                    hidden,
                    ino,
                }));
            }
        }
        Ok(None)
    }
}

// std/os/fd/dirent.blood
impl DirCursor {
    /// A cursor over bytes some reader already filled into `buf[0..filled]`, positioned at record
    /// offset `at`: parallel workers decode disjoint record ranges of one shared chunk without a
    /// second `getdents` call.
    pub fn over(filled: u64, at: u64) -> DirCursor {
        DirCursor {
            seek: 0,
            filled,
            at,
            layout: rt::sys::dirent_layout(),
        }
    }
}

// std/os/fd/dirent.blood
impl DirCursor {
    /// Reads the next chunk of packed kernel dirents (`<= chunk_cap` bytes, clamped to
    /// `4096..=2_147_483_647`) from `dir` into `buf`, returning `true` when at least one byte was read
    /// and `false` at EOF.
    pub fn read_chunk(
        &mut self,
        dir: &DirFd,
        buf: &mut Bytes,
        chunk_cap: u64,
    ) -> Result<bool, Errno> {
        let cap: u64 = rt::dir_cursor_chunk_cap(chunk_cap);
        if (buf.len() as u64) < cap {
            *buf = vec![0; cap as usize];
        }
        let mut seek_box: DirSeek = DirSeek { pos: self.seek };
        let n: i64 = {
            let slice = &mut buf[..cap as usize];
            rt::read_dents_raw_fd(dir.raw, slice, &mut seek_box)?
        };
        self.seek = seek_box.pos;
        self.at = 0;
        if n <= 0 {
            self.filled = 0;
            Ok(false)
        } else {
            self.filled = n as u64;
            Ok(true)
        }
    }
}

// std/os/fd/dirent.blood
#[cfg(test)]
impl DirCursor {
    /// Scans the currently loaded chunk `buf[0..cur.filled]` in L1 cache without advancing `cur`,
    /// returning `true` iff any entry in the chunk has exact name `target` (e.g. `"CACHEDIR.TAG"`).
    pub fn chunk_has_name(self, buf: &Bytes, target: &str) -> bool {
        let want_len: u64 = target.len() as u64;
        if want_len == 0 || self.filled == 0 || self.filled > buf.len() as u64 {
            return false;
        }
        let tb = target.as_bytes();
        if rt::bytes::find_byte(tb, 0, want_len, 0) < want_len {
            return false;
        }
        let mut at: u64 = 0;
        while at < self.filled {
            if self.filled - at < self.layout.name_at {
                return false;
            }
            let reclen: u64 = rt::dirent_len(
                buf[(at + self.layout.rec_at) as usize],
                buf[(at + self.layout.rec_at + 1) as usize],
            );
            if reclen < self.layout.name_at || reclen > self.filled - at {
                return false;
            }
            let name_at: u64 = at + self.layout.name_at;
            let rec_end: u64 = at + reclen;
            if self.layout.name_at + want_len < reclen
                && buf[name_at as usize] == target.as_bytes()[0]
                && buf[(name_at + want_len) as usize] == 0
            {
                let namlen: u64 = match self.layout.namlen_at {
                    None => want_len,
                    Some(len_at) => {
                        rt::dirent_len(buf[(at + len_at) as usize], buf[(at + len_at + 1) as usize])
                    }
                };
                if namlen == want_len {
                    let eq: bool = 'find_2: {
                        for k in 1..want_len {
                            if buf[(name_at + k) as usize] != target.as_bytes()[k as usize] {
                                break 'find_2 false;
                            }
                        }
                        true
                    };
                    if eq && name_at + want_len < rec_end {
                        return true;
                    }
                }
            }
            at += reclen;
        }
        false
    }
}
