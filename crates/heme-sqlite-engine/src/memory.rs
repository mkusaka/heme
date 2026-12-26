use crate::*;

/// The committed bytes of a private database: a `:memory:` connection or an
/// opened image, laid out as its main file would be. Nothing else can name,
/// lock, read or recover it, so a commit copies pages straight in: no
/// journal, checksum, sync or read-back.
#[derive(Debug)]
pub struct MemoryBase {
    pub bytes: Bytes,
}

impl MemoryBase {
    pub fn len(&self) -> u64 {
        self.bytes.len() as u64
    }
}

impl MemoryBase {
    /// Replace `dst` with the `len` bytes at `at`, as a file read would.
    pub fn read(&self, at: u64, len: u64, dst: &mut Bytes) -> Result<(), Error> {
        if at > self.bytes.len() as u64 || len > self.bytes.len() as u64 - at {
            return Err(Error::Truncated);
        }
        dst.clear();
        dst.extend_from_slice(&self.bytes[at as usize..(at + len) as usize]);
        Ok(())
    }
}

/// A private pager over `image`, or a writer's empty virtual database. The
/// image passes a stored main file's checks: its header's whole pages.
pub fn acquire_memory(image: &[u8], access: Access) -> Result<Pager, Error> {
    let mut p = opening_pager(":memory:", access, "")?;
    p.work = workspace_new(if matches!(access, Access::Reader) {
        ScratchPolicy::ReadOnly
    } else {
        ScratchPolicy::Memory
    });
    p.lease.scope = LeaseScope::PrivateVolume;
    p.lease.guard = Guard::Private;
    if !image.is_empty() {
        let head = decode_head(image, image.len() as u64)?;
        if extent_pages(head) * head.header.page_size != image.len() as u64 {
            return Err(Error::Truncated);
        }
        p.pool = pool_for(
            geometry(head.header.page_size, head.header.reserved)?,
            p.cache_size,
            access,
        )?;
        p.snap.head = head;
        p.snap.base = Base::Main;
        p.snap.main_bytes = image.len() as u64;
        p.memory.bytes.extend_from_slice(image);
    }
    set_phase(&mut p, Phase::Snapshot)?;
    Ok(p)
}

impl Database {
    /// A private database seeded with per-connection `SipKey` `key` for keyed query
    /// hash tables: `image`, or a new empty one for a writer. It has no name,
    /// journal, log or scratch file, so no call on it reaches std.sys.Fs.
    pub fn open_memory_with_key(
        image: &[u8],
        access: Access,
        key: SipKey,
    ) -> Result<Database, Error> {
        if matches!(access, Access::SharedWriter)
            || (image.is_empty() && matches!(access, Access::Reader))
        {
            return Err(Error::Usage);
        }
        let p = acquire_memory(image, access)?;
        if matches!(access, Access::Reader) {
            return Ok(Database {
                session: read_session_with_key(p, key)?,
                reads: Vec::new(),
                active_serial: 0,
                active_readers: 0,
                active_writer: 0,
                family: None,
                shm: Vec::new(),
                shm_tried: None,
            });
        }
        let mut session = writer_session_with_key(p, key)?;
        session.boundary = ErrorBoundary::Statement;
        Ok(Database {
            session,
            reads: Vec::new(),
            active_serial: 0,
            active_readers: 0,
            active_writer: 0,
            family: None,
            shm: Vec::new(),
            shm_tried: None,
        })
    }
}

impl Database {
    /// A private database: `image`, or a new empty one for a writer. It has no
    /// name, journal, log or scratch file, so no call on it reaches std.sys.Fs.
    /// Its hash tables use an all-zero key. When querying untrusted data, call
    /// `Database.open_memory_with_key` with a key from `std.sys.Random`.
    pub fn open_memory(image: &[u8], access: Access) -> Result<Database, Error> {
        Database::open_memory_with_key(image, access, default_hash_key())
    }
}

impl Database {
    /// Open a fresh, private, writable in-memory database seeded with
    /// per-connection `SipKey` `key` for keyed query hash tables.
    #[inline]
    pub fn open_memory_rw_with_key(key: SipKey) -> Result<Database, Error> {
        Database::open_memory_with_key(&[], Access::Exclusive, key)
    }
}

impl Database {
    /// Open a fresh, private, writable in-memory database. Its hash tables use an
    /// all-zero key. When querying untrusted data, call
    /// `Database.open_memory_rw_with_key` with a key from `std.sys.Random`.
    #[inline]
    pub fn open_memory_rw() -> Result<Database, Error> {
        Database::open_memory_rw_with_key(default_hash_key())
    }
}

/// Patch only the 12 header bytes that change on a counter/extent-only commit:
/// change_counter (24..28 BE), page_count (28..32 BE), and version-valid-for
/// (92..96 BE), matching `encode_head` when `h.rest.count is .Valid`.
#[inline]
pub fn patch_header_12(dst: &mut Bytes, h: Head) {
    let cc = h.header.change_counter;
    store_u32_be(dst, 24, cc);
    store_u32_be(dst, 28, h.header.page_count as u32);
    store_u32_be(dst, 92, cc);
}

/// Write a single `memory_dirty` `.Main(main_epoch)` frame back to `p.memory`.
pub fn flush_memory_frame(p: &mut Pager, slot: FrameId) -> Result<(), Error> {
    let idx = slot.raw as u64;
    if idx >= p.pool.frames.len() as u64 {
        return Err(Error::Corrupt);
    }
    let Some(f0) = p.pool.frames[idx as usize] else {
        return Ok(());
    };
    if !f0.memory_dirty {
        return Ok(());
    }
    if !matches!(p.lease.scope, LeaseScope::PrivateVolume) || !matches!(p.snap.base, Base::Main) {
        return Err(Error::Corrupt);
    }
    let VersionKey::Main(e) = f0.tag.version else {
        return Err(Error::Corrupt);
    };
    let g = p.pool.geometry;
    let pages = extent_pages(p.snap.head);
    let total = pages * g.size;
    if e.raw != p.snap.main_epoch.raw || f0.tag.page.raw == 0 || f0.tag.page.raw as u64 > pages {
        return Err(Error::Corrupt);
    }
    if (p.memory.bytes.len() as u64) < total {
        p.memory.bytes.resize(total as usize, 0);
    }
    let at = page_offset(g, f0.tag.page)?;
    if at > total || g.size > total - at {
        return Err(Error::Corrupt);
    }
    let page = slot_bytes(&p.pool, slot);
    if page.len() as u64 != g.size {
        return Err(Error::Corrupt);
    }
    copy_bytes(&mut p.memory.bytes, at, page, 0, g.size);
    let mut f = f0;
    f.memory_dirty = false;
    p.pool.frames[idx as usize] = Some(f);
    if p.pool.memory_dirty_count == 0 {
        return Err(Error::Corrupt);
    }
    p.pool.memory_dirty_count -= 1;
    Ok(())
}

#[cold]
pub fn flush_memory_slow(p: &mut Pager) -> Result<(), Error> {
    if !matches!(p.lease.scope, LeaseScope::PrivateVolume) || !matches!(p.snap.base, Base::Main) {
        return Err(Error::Corrupt);
    }
    let g = p.pool.geometry;
    let pages = extent_pages(p.snap.head);
    let total = pages * g.size;
    if (p.memory.bytes.len() as u64) < total {
        p.memory.bytes.resize(total as usize, 0);
    }
    let epoch = p.snap.main_epoch;
    for i in 0..p.pool.frames.len() as u64 {
        let Some(f0) = p.pool.frames[i as usize] else {
            continue;
        };
        if !f0.memory_dirty {
            continue;
        }
        let VersionKey::Main(e) = f0.tag.version else {
            return Err(Error::Corrupt);
        };
        if e.raw != epoch.raw || f0.tag.page.raw == 0 || f0.tag.page.raw as u64 > pages {
            return Err(Error::Corrupt);
        }
        let at = page_offset(g, f0.tag.page)?;
        if at > total || g.size > total - at {
            return Err(Error::Corrupt);
        }
        let page = slot_bytes(&p.pool, FrameId { raw: i as u32 });
        if page.len() as u64 != g.size {
            return Err(Error::Corrupt);
        }
        copy_bytes(&mut p.memory.bytes, at, page, 0, g.size);
        let mut f = f0;
        f.memory_dirty = false;
        p.pool.frames[i as usize] = Some(f);
        if p.pool.memory_dirty_count == 0 {
            return Err(Error::Corrupt);
        }
        p.pool.memory_dirty_count -= 1;
    }
    if p.pool.memory_dirty_count != 0 {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// Write every `memory_dirty` `.Main(main_epoch)` frame back to `p.memory`.
/// O(1) when `p.pool.memory_dirty_count == 0`.
#[inline]
pub fn flush_memory(p: &mut Pager) -> Result<(), Error> {
    if p.pool.memory_dirty_count == 0 {
        return Ok(());
    }
    flush_memory_slow(p)
}

/// Publish a sealed batch: size the image to the new extent, then copy each
/// changed page directly from its resident private frame (or fault if spilled).
pub fn install_memory(p: &mut Pager, batch: &Sealed) -> Result<(), Error> {
    check_batch(p, batch)?;
    let g = p.pool.geometry;
    let total = extent_pages(batch.to) * g.size;
    p.memory.bytes.resize(total as usize, 0);
    let d = p.edits.heads;
    let mut it = scan_dir(d);
    let mut seen = 0u64;
    loop {
        let Some((id, entry)) = next_entry_raw(&mut p.work, d, &mut it)? else {
            break;
        };
        let Entry::Head(v) = entry else {
            return Err(Error::Corrupt);
        };
        if v.raw == 0 {
            return Err(Error::Corrupt);
        }
        let at = page_offset(g, id)?;
        if at > total || g.size > total - at {
            return Err(Error::Corrupt);
        }
        if let Some(t) = resident(&p.pool, private_tag(id, v)) {
            let page = slot_bytes(&p.pool, t.slot);
            if page.len() as u64 != g.size {
                return Err(Error::Corrupt);
            }
            copy_bytes(&mut p.memory.bytes, at, page, 0, g.size);
        } else {
            let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
            let page = frame_view(&p.pool, t)?;
            if page.len() as u64 != g.size {
                return Err(Error::Corrupt);
            }
            copy_bytes(&mut p.memory.bytes, at, page, 0, g.size);
        }
        seen += 1;
    }
    if seen != batch.changed {
        return Err(Error::Corrupt);
    }
    if batch.header_only_page1 {
        if (p.memory.bytes.len() as u64) < DB_HEADER_LEN
            || batch.to.header.page_count > MAX_DB_PAGES
        {
            return Err(Error::Corrupt);
        }
        patch_header_12(&mut p.memory.bytes, batch.to);
    };
    Ok(())
}
