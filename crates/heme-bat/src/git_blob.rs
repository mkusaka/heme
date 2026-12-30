//! The read-only subset of pkg/git/object, pack and diff/lfs needed by the gutter.
use crate::{GIT_DIFF_LIMIT, rt};
use heme_compress::deflate;
use heme_git::git::{ObjectKind, Oid, Repo};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug)]
pub(crate) enum GitReadError {
    Index,
    BadObject,
    ObjectTooLarge,
}
use GitReadError::{BadObject, ObjectTooLarge};

const INPUT_LIMIT: u64 = GIT_DIFF_LIMIT + 65536;

use rt::sys::fs::read_regular_bounded_nofollow as bounded;

fn inflate(bytes: &[u8], loose: bool) -> Result<Vec<u8>, GitReadError> {
    let opts = deflate::Options {
        max_out: GIT_DIFF_LIMIT + if loose { 32 } else { 0 },
        ..deflate::Options::default()
    };
    let mut data = Vec::new();
    let result = if loose {
        deflate::inflate_zlib_into(bytes, opts, &mut data).map(|_| ())
    } else {
        deflate::inflate_zlib_consumed_into(bytes, opts, &mut data).map(|_| ())
    };
    result.map_err(|e| match e {
        deflate::Error::OutputTooLarge => ObjectTooLarge,
        _ => BadObject,
    })?;
    Ok(data)
}

pub(crate) fn read(repo: &Repo, oid: Oid) -> Result<Vec<u8>, GitReadError> {
    let hex = oid.to_hex();
    let path = format!("{}/{}/{}", repo.objects_dir(), &hex[..2], &hex[2..]);
    let data = if let Ok(bytes) = bounded(&path, INPUT_LIMIT) {
        let mut data = inflate(&bytes, true)?;
        let end = data.iter().position(|&b| b == 0).ok_or(BadObject)?;
        let len = data.len() - end - 1;
        if len as u64 > GIT_DIFF_LIMIT {
            return Err(ObjectTooLarge);
        }
        if data[..end] != *format!("blob {len}").as_bytes() {
            return Err(BadObject);
        }
        data.drain(..=end);
        data
    } else {
        let packs = std::fs::read_dir(repo.packs_dir().as_ref() as &str).map_err(|_| BadObject)?;
        let (path, offset) = packs
            .flatten()
            .find_map(|e| {
                let path = e.path();
                if path.extension()? != "idx" {
                    return None;
                }
                let offset = find_offset(&path, oid)?;
                Some((path.with_extension("pack"), offset))
            })
            .ok_or(BadObject)?;
        let mut file = regular(&path).ok_or(BadObject)?;
        let mut header = [0; 12];
        file.read_exact(&mut header).map_err(|_| BadObject)?;
        if &header[..4] != b"PACK" || !matches!(&header[4..8], [0, 0, 0, 2 | 3]) {
            return Err(BadObject);
        }
        packed(&mut file, &path.with_extension("idx"), offset, oid)?
    };
    if Oid::hash_object(oid.format(), ObjectKind::Blob, &data) != oid {
        return Err(BadObject);
    }
    Ok(data)
}

fn regular(path: &Path) -> Option<File> {
    let mut opts = File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = opts.read(true).open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

// Version 2 fanout, sorted names, CRCs, 32-bit offsets and optional large offsets.
fn find_offset(path: &Path, oid: Oid) -> Option<u64> {
    let mut f = regular(path)?;
    let mut header = [0u8; 1032];
    f.read_exact(&mut header).ok()?;
    if &header[..8] != b"\xfftOc\0\0\0\x02" {
        return None;
    }
    let fan =
        |i: usize| u32::from_be_bytes(header[8 + 4 * i..12 + 4 * i].try_into().unwrap()) as u64;
    let first = oid.byte(0) as usize;
    let mut lo = if first == 0 { 0 } else { fan(first - 1) };
    let mut hi = fan(first);
    let count = fan(255);
    if hi > count {
        return None;
    }
    let n = oid.raw_len();
    let key: Vec<_> = (0..n).map(|i| oid.byte(i)).collect();
    let mut name = vec![0; n as usize];
    while lo < hi {
        let mid = (lo + hi) / 2;
        f.seek(SeekFrom::Start(1032 + mid * n)).ok()?;
        f.read_exact(&mut name).ok()?;
        match name.cmp(&key) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                let base = 1032 + count * (n + 4);
                f.seek(SeekFrom::Start(base + 4 * mid)).ok()?;
                let mut word = [0; 4];
                f.read_exact(&mut word).ok()?;
                let offset = u32::from_be_bytes(word) as u64;
                if offset < 1 << 31 {
                    return Some(offset);
                }
                f.seek(SeekFrom::Start(
                    base + 4 * count + 8 * (offset & 0x7fff_ffff),
                ))
                .ok()?;
                let mut big = [0; 8];
                f.read_exact(&mut big).ok()?;
                return Some(u64::from_be_bytes(big));
            }
        }
    }
    None
}

fn delta_size(input: &mut &[u8]) -> Result<usize, GitReadError> {
    let mut size = 0;
    for shift in (0..28).step_by(7) {
        let b = input.read_u8_checked()?;
        size |= ((b & 127) as usize) << shift;
        if b & 128 == 0 {
            return Ok(size);
        }
    }
    Err(ObjectTooLarge)
}

trait DeltaByte {
    fn read_u8_checked(&mut self) -> Result<u8, GitReadError>;
}
impl DeltaByte for &[u8] {
    fn read_u8_checked(&mut self) -> Result<u8, GitReadError> {
        let (&b, tail) = self.split_first().ok_or(BadObject)?;
        *self = tail;
        Ok(b)
    }
}

fn apply_delta(base: &[u8], mut delta: &[u8]) -> Result<Vec<u8>, GitReadError> {
    if delta_size(&mut delta)? != base.len() {
        return Err(BadObject);
    }
    let size = delta_size(&mut delta)?;
    if size as u64 > GIT_DIFF_LIMIT {
        return Err(ObjectTooLarge);
    }
    let mut out = Vec::with_capacity(size.min(delta.len()));
    while !delta.is_empty() {
        let cmd = delta.read_u8_checked()?;
        let bytes = if cmd & 128 != 0 {
            let mut fields = [0u8; 8];
            for (bit, byte) in fields[..7].iter_mut().enumerate() {
                if cmd & (1 << bit) != 0 {
                    *byte = delta.read_u8_checked()?;
                }
            }
            let start = u32::from_le_bytes(fields[..4].try_into().unwrap()) as usize;
            let mut n = u32::from_le_bytes(fields[4..].try_into().unwrap()) as usize;
            if n == 0 {
                n = 65536;
            }
            base.get(start..)
                .and_then(|tail| tail.get(..n))
                .ok_or(BadObject)?
        } else {
            if cmd == 0 {
                return Err(BadObject);
            }
            let (literal, tail) = delta.split_at_checked(cmd as usize).ok_or(BadObject)?;
            delta = tail;
            literal
        };
        if bytes.len() > size - out.len() {
            return Err(BadObject);
        }
        out.extend_from_slice(bytes);
    }
    if out.len() != size {
        return Err(BadObject);
    }
    Ok(out)
}

fn packed(file: &mut File, idx: &Path, mut offset: u64, oid: Oid) -> Result<Vec<u8>, GitReadError> {
    let mut deltas = Vec::<Vec<u8>>::new();
    let mut visited = Vec::new();
    loop {
        if offset < 12 || visited.contains(&offset) || deltas.len() > 64 {
            return Err(BadObject);
        }
        visited.push(offset);
        file.seek(SeekFrom::Start(offset)).map_err(|_| BadObject)?;
        let mut bytes = Vec::new();
        file.take(INPUT_LIMIT)
            .read_to_end(&mut bytes)
            .map_err(|_| BadObject)?;
        let mut at = 0;
        let mut b = *bytes.first().ok_or(BadObject)?;
        let kind = (b >> 4) & 7;
        let mut size = (b & 15) as u64;
        let mut shift = 4;
        while b & 128 != 0 {
            at += 1;
            b = *bytes.get(at).ok_or(BadObject)?;
            if shift > 22 {
                return Err(ObjectTooLarge);
            }
            size |= ((b & 127) as u64) << shift;
            shift += 7;
        }
        if size > GIT_DIFF_LIMIT {
            return Err(ObjectTooLarge);
        }
        let mut stream = &bytes[at + 1..];
        let parent = match kind {
            3 => None,
            6 => {
                let mut b = stream.read_u8_checked()?;
                let mut distance = (b & 127) as u64;
                while b & 128 != 0 {
                    b = stream.read_u8_checked()?;
                    distance = distance
                        .checked_add(1)
                        .and_then(|n| n.checked_mul(128))
                        .ok_or(BadObject)?
                        | (b & 127) as u64;
                }
                Some(offset.checked_sub(distance).ok_or(BadObject)?)
            }
            7 => {
                let (raw, tail) = stream
                    .split_at_checked(oid.raw_len() as usize)
                    .ok_or(BadObject)?;
                stream = tail;
                let base = Oid::try_from_bytes(oid.format(), raw).ok_or(BadObject)?;
                Some(find_offset(idx, base).ok_or(BadObject)?)
            }
            _ => return Err(BadObject),
        };
        let mut data = inflate(stream, false)?;
        if data.len() as u64 != size {
            return Err(BadObject);
        }
        if let Some(parent) = parent {
            deltas.push(data);
            offset = parent;
        } else {
            while let Some(delta) = deltas.pop() {
                data = apply_delta(&data, &delta)?;
            }
            return Ok(data);
        }
    }
}

pub(crate) fn is_lfs(repo: &Repo, rel: &str, data: &[u8]) -> bool {
    let Some(rest) = data.strip_prefix(b"version https://git-lfs.github.com/spec/v1\noid sha256:")
    else {
        return false;
    };
    if rest.len() < 72
        || !rest[..64]
            .iter()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return false;
    }
    let Some(size) = rest[64..]
        .strip_prefix(b"\nsize ")
        .and_then(|s| s.strip_suffix(b"\n"))
    else {
        return false;
    };
    if !matches!(size.first(), Some(b'1'..=b'9'))
        || std::str::from_utf8(size)
            .ok()
            .and_then(|s| s.parse::<i64>().ok())
            .is_none()
    {
        return false;
    }
    let mut filtered = false;
    let mut dir = repo.root.to_string();
    let mut suffix = rel;
    loop {
        apply_attrs(&format!("{dir}/.gitattributes"), suffix, &mut filtered);
        let Some((part, tail)) = suffix.split_once('/') else {
            break;
        };
        dir.push('/');
        dir.push_str(part);
        suffix = tail;
    }
    apply_attrs(
        &format!("{}/info/attributes", repo.common_dir),
        rel,
        &mut filtered,
    );
    filtered
}

fn apply_attrs(path: &str, rel: &str, filtered: &mut bool) {
    let Ok(data) = bounded(path, GIT_DIFF_LIMIT) else {
        return;
    };
    for line in data.split(|&b| b == b'\n') {
        let Ok(text) = std::str::from_utf8(line) else {
            continue;
        };
        let mut fields = text.split_ascii_whitespace();
        let Some(pattern) = fields.next() else {
            continue;
        };
        if pattern.starts_with('#') {
            continue;
        }
        let name = if pattern.contains('/') {
            rel
        } else {
            rel.rsplit('/').next().unwrap_or(rel)
        };
        let pattern = pattern.trim_start_matches('/');
        if pattern == name
            || pattern
                .strip_prefix('*')
                .is_some_and(|ext| name.ends_with(ext))
        {
            for attr in fields {
                if attr.starts_with("filter=") || matches!(attr, "filter" | "-filter" | "!filter") {
                    *filtered = attr == "filter=lfs";
                }
            }
        }
    }
}
