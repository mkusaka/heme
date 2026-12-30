//! Connection randomness from `pkg/bsqlite/value.blood`. Copied SQL states
//! carry only the handle: rollback and statement reset never rewind a stream.
use crate::*;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

fn wipe(bytes: &mut [u8]) {
    for b in bytes {
        // SAFETY: b is exclusively borrowed and valid for a byte write.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
}

struct Key([u8; 32]);
impl Drop for Key {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}
struct ConnRng {
    key: Key,
    next_nonce: u64,
}

// Keep keys at stable addresses even when the shared handle table grows.
static STREAMS: LazyLock<Mutex<HashMap<u64, Box<ConnRng>>>> = LazyLock::new(Default::default);
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default)]
pub(crate) struct RngSlot(u64);
impl Drop for RngSlot {
    fn drop(&mut self) {
        if self.0 != 0 {
            STREAMS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&self.0);
        }
    }
}

fn set_pager_random_seed(p: &mut Pager, seed: &[u8; 32]) -> Result<(), Error> {
    let mut table = STREAMS.lock().map_err(|_| Error::Corrupt)?;
    let slot = &mut p.rng_slot.0;
    if *slot == 0 {
        table.try_reserve(1).map_err(|_| Error::ResourceLimit)?;
        // STREAMS serializes allocation; never reuse a retired handle.
        let id = NEXT.load(std::sync::atomic::Ordering::Relaxed);
        NEXT.store(
            id.checked_add(1).ok_or(Error::ResourceLimit)?,
            std::sync::atomic::Ordering::Relaxed,
        );
        *slot = id;
        table.insert(
            *slot,
            Box::new(ConnRng {
                key: Key([0; 32]),
                next_nonce: 0,
            }),
        );
    }
    let st = table.get_mut(slot).ok_or(Error::Corrupt)?;
    wipe(&mut st.key.0);
    st.key.0.copy_from_slice(seed);
    st.next_nonce = 0;
    p.sql.rng = *slot;
    if let Some(live) = &mut p.live_sql {
        live.rng = *slot;
    }
    Ok(())
}

pub(crate) fn seed_pager_random(p: &mut Pager) -> Result<(), Error> {
    let mut raw = heme_rt::sys::random::bytes(32).map_err(|_| Error::Io)?;
    let result = match raw.as_slice().try_into() {
        Ok(seed) => set_pager_random_seed(p, seed),
        Err(_) => Err(Error::Io),
    };
    wipe(&mut raw);
    result
}

impl Database {
    /// Install a deterministic seed, resetting this connection's stream.
    pub fn set_random_seed(&mut self, mut seed: [u8; 32]) -> Result<(), Error> {
        let result = if self.is_poisoned() {
            Err(Error::Io)
        } else {
            set_pager_random_seed(&mut self.session.pager, &seed)
        };
        wipe(&mut seed);
        result
    }
    /// Seed SQL random() and randomblob() from the operating system.
    pub fn seed_random(&mut self) -> Result<(), Error> {
        if self.is_poisoned() {
            return Err(Error::Io);
        }
        seed_pager_random(&mut self.session.pager)
    }
}

#[cfg(test)]
#[test]
fn rng_slot_retires_on_close_and_refuses_nonce_wrap_at_u64_max() -> Result<(), Error> {
    let mut db = Database::open_memory_rw()?;
    db.set_random_seed([0x99; 32])?;
    let handle = db.session.pager.sql.rng;
    assert_ne!(handle, 0);
    STREAMS.lock().unwrap().get_mut(&handle).unwrap().next_nonce = u64::MAX;
    for sql in ["SELECT random()", "SELECT randomblob(1)"] {
        assert!(matches!(db.query(sql), Err(Error::ResourceLimit)));
    }
    db.close();
    assert!(!STREAMS.lock().unwrap().contains_key(&handle));
    Ok(())
}

fn rng_reserve(handle: u64) -> Result<(Key, u64), Error> {
    if handle == 0 {
        return Err(Error::UnseededRandom);
    }
    let mut table = STREAMS.lock().map_err(|_| Error::Corrupt)?;
    let st = table.get_mut(&handle).ok_or(Error::Corrupt)?;
    let nonce = st.next_nonce;
    st.next_nonce = nonce.checked_add(1).ok_or(Error::ResourceLimit)?;
    Ok((Key(st.key.0), nonce))
}

// RFC 8439, as in std/crypto/chacha20_poly1305.blood. The low eight
// bytes of the 96-bit nonce hold the call number in little-endian order.
pub(crate) fn block(key: &[u8; 32], nonce: u64, counter: u32, out: &mut [u8; 64]) {
    let mut state = [0u32; 16];
    state[..4].copy_from_slice(&[0x61707865, 0x3320646e, 0x79622d32, 0x6b206574]);
    for (word, bytes) in state[4..12].iter_mut().zip(key.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    state[12] = counter;
    state[13] = nonce as u32;
    state[14] = (nonce >> 32) as u32;
    let mut x = state;
    for _ in 0..10 {
        for [a, b, c, d] in [
            [0, 4, 8, 12],
            [1, 5, 9, 13],
            [2, 6, 10, 14],
            [3, 7, 11, 15],
            [0, 5, 10, 15],
            [1, 6, 11, 12],
            [2, 7, 8, 13],
            [3, 4, 9, 14],
        ] {
            x[a] = x[a].wrapping_add(x[b]);
            x[d] = (x[d] ^ x[a]).rotate_left(16);
            x[c] = x[c].wrapping_add(x[d]);
            x[b] = (x[b] ^ x[c]).rotate_left(12);
            x[a] = x[a].wrapping_add(x[b]);
            x[d] = (x[d] ^ x[a]).rotate_left(8);
            x[c] = x[c].wrapping_add(x[d]);
            x[b] = (x[b] ^ x[c]).rotate_left(7);
        }
    }
    for (i, bytes) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        bytes.copy_from_slice(&state[i].wrapping_add(x[i]).to_le_bytes());
    }
}

pub(crate) fn rng_next_i64(handle: u64) -> Result<i64, Error> {
    let (key, nonce) = rng_reserve(handle)?;
    let mut buf = [0; 64];
    block(&key.0, nonce, 0, &mut buf);
    let n = i64::from_le_bytes(buf[..8].try_into().unwrap());
    wipe(&mut buf);
    Ok(n)
}

pub(crate) fn rng_append_bytes(handle: u64, count: u64, tmp: &mut Bytes) -> Result<(), Error> {
    let blocks = count.div_ceil(64);
    if blocks > 1 << 32 {
        return Err(Error::ResourceLimit);
    }
    let (key, nonce) = rng_reserve(handle)?;
    let mut buf = [0; 64];
    tmp.reserve(count as usize);
    for ctr in 0..blocks {
        block(&key.0, nonce, ctr as u32, &mut buf);
        tmp.push_bytes(&buf[..(count - ctr * 64).min(64) as usize]);
    }
    wipe(&mut buf);
    Ok(())
}
