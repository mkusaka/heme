//! Virtual columns that read other virtual columns.
//!
//! Blood evaluates such a chain by recursion, one level for each column. A schema decides how long
//! the chain is and how often a column is read, so a damaged or hostile one could use up the stack,
//! or read a column 2^n times. Here a long chain continues on a second, larger stack, and a column
//! that was already computed for the row is not computed again. The values are the same.
use crate::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// The second stack. One level takes about 6 KiB, so it holds more columns than SQLite allows
/// in a table (2,000 by default).
const DEEP_STACK: usize = 64 << 20;

/// What has to be left for one more column. A single expression is at most `MAX_EXPR_DEPTH` deep.
const STACK_SPARE: usize = 1 << 20;

/// Values are kept after this many nested reads for one row; ordinary tables have only a few.
const KEEP_AFTER: u32 = 64;

/// Where this thread is in a chain.
struct Chain {
    /// How many virtual columns are being computed right now.
    depth: Cell<u32>,
    /// The nested reads since the outermost one began.
    reads: Cell<u32>,
    /// Below this address another column may not begin. Zero is not known yet.
    floor: Cell<usize>,
    on_deep_stack: Cell<bool>,
}

thread_local! {
    static CHAIN: Chain = const {
        Chain {
            depth: Cell::new(0),
            reads: Cell::new(0),
            floor: Cell::new(0),
            on_deep_stack: Cell::new(false),
        }
    };
    /// The columns already computed for the row of the outermost read.
    static KNOWN: RefCell<HashMap<u32, OwnedVal>> = RefCell::new(HashMap::new());
}

/// The lowest address of this thread's stack, and its size.
#[cfg(target_os = "macos")]
fn stack_bounds() -> (usize, usize) {
    // SAFETY: both functions only read the attributes of the calling thread.
    let (top, size) = unsafe {
        let me = libc::pthread_self();
        (
            libc::pthread_get_stackaddr_np(me) as usize,
            libc::pthread_get_stacksize_np(me),
        )
    };
    (top.saturating_sub(size), size)
}

/// The lowest address of this thread's stack, and its size.
#[cfg(target_os = "linux")]
fn stack_bounds() -> (usize, usize) {
    let mut attr = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
    let mut low = std::ptr::null_mut();
    let mut size = 0;
    // SAFETY: `attr` is read and destroyed only after it was filled, and the results are ours.
    unsafe {
        if libc::pthread_getattr_np(libc::pthread_self(), attr.as_mut_ptr()) != 0 {
            return (0, 0);
        }
        libc::pthread_attr_getstack(attr.as_ptr(), &mut low, &mut size);
        libc::pthread_attr_destroy(attr.as_mut_ptr());
    }
    (low as usize, size)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn stack_bounds() -> (usize, usize) {
    (0, 0)
}

/// Whether the stack has room for one more column.
#[inline]
fn has_room(chain: &Chain) -> bool {
    let mut floor = chain.floor.get();
    if floor == 0 {
        let (low, size) = stack_bounds();
        floor = low + STACK_SPARE.min(size / 2) + 1;
        chain.floor.set(floor);
    }
    let here = 0u8;
    std::ptr::from_ref(&here) as usize >= floor
}

/// Reads a virtual column with `compute`, which may come back here for the columns it needs.
/// `compute` must give the same value each time for one row.
#[inline]
pub fn read_nested(
    ci: u32,
    tmp: &mut Bytes,
    compute: impl Fn(&mut Bytes) -> Result<OwnedVal, Error> + Sync,
) -> Result<Val, Error> {
    let value = CHAIN.with(|chain| {
        let depth = chain.depth.get();
        if depth > 0 {
            return read_inner(chain, ci, tmp, &compute);
        }
        chain.depth.set(1);
        let value = compute(tmp);
        chain.depth.set(0);
        if chain.reads.replace(0) > KEEP_AFTER {
            KNOWN.with_borrow_mut(HashMap::clear);
        }
        value
    });
    lend_owned(&value?, BytesIn::Computed, tmp)
}

/// Reads a column that another one needs.
#[inline]
fn read_inner(
    chain: &Chain,
    ci: u32,
    tmp: &mut Bytes,
    compute: &(impl Fn(&mut Bytes) -> Result<OwnedVal, Error> + Sync),
) -> Result<OwnedVal, Error> {
    let reads = chain.reads.get().saturating_add(1);
    chain.reads.set(reads);
    if reads > KEEP_AFTER
        && let Some(known) = KNOWN.with_borrow(|known| known.get(&ci).cloned())
    {
        return Ok(known);
    }
    let depth = chain.depth.get();
    chain.depth.set(depth + 1);
    let value = if has_room(chain) {
        compute(tmp)
    } else {
        on_deep_stack(chain, tmp, compute)
    };
    chain.depth.set(depth);
    if chain.reads.get() > KEEP_AFTER
        && let Ok(v) = &value
    {
        KNOWN.with_borrow_mut(|known| known.insert(ci, v.clone()));
    }
    value
}

/// Continues on the large stack. There is only one: a chain that fills it is refused.
#[cold]
fn on_deep_stack(
    chain: &Chain,
    tmp: &mut Bytes,
    compute: &(impl Fn(&mut Bytes) -> Result<OwnedVal, Error> + Sync),
) -> Result<OwnedVal, Error> {
    if chain.on_deep_stack.get() {
        return Err(Error::ResourceLimit);
    }
    let (depth, reads) = (chain.depth.get(), chain.reads.get());
    let known = KNOWN.take();
    let run = move || {
        CHAIN.with(|chain| {
            chain.on_deep_stack.set(true);
            chain.depth.set(depth);
            chain.reads.set(reads);
            KNOWN.set(known);
            let value = compute(tmp);
            (value, chain.reads.get(), KNOWN.take())
        })
    };
    let finished = std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(DEEP_STACK);
        thread.spawn_scoped(scope, run).ok()?.join().ok()
    });
    let Some((value, reads, known)) = finished else {
        return Err(Error::ResourceLimit);
    };
    chain.reads.set(reads);
    KNOWN.set(known);
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;

    /// A column that needs at least 128 KiB of stack, up to three times as much without optimization, and
    /// the column before it. Its value is its number.
    fn level(n: u32, tmp: &mut Bytes) -> Result<OwnedVal, Error> {
        let used = black_box([n as u8; 128 << 10]);
        let value = if n == 0 {
            0
        } else {
            let before = read_nested(n - 1, tmp, |tmp| level(n - 1, tmp))?;
            let Val::Int(before) = before else {
                return Err(Error::Corrupt);
            };
            before + 1
        };
        black_box(&used);
        Ok(OwnedVal::Int(value))
    }

    #[test]
    fn a_chain_goes_on_on_a_larger_stack_and_is_refused_where_that_ends() {
        let mut tmp = Bytes::new();
        // 12 to 38 MiB for the second: more than the first stack has, less than the large one.
        for n in [5, 100] {
            let value = read_nested(n, &mut tmp, |tmp| level(n, tmp));
            assert!(matches!(value, Ok(Val::Int(v)) if v == i64::from(n)), "{n}");
        }
        // 250 MiB or more.
        for _ in 0..2 {
            let value = read_nested(2000, &mut tmp, |tmp| level(2000, tmp));
            assert!(matches!(value, Err(Error::ResourceLimit)));
        }
        // What was refused leaves nothing behind.
        let value = read_nested(5, &mut tmp, |tmp| level(5, tmp));
        assert!(matches!(value, Ok(Val::Int(5))));
    }
}
