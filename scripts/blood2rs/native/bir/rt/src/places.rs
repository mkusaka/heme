//! Typed storage for compiler-verified BIR. These are not safe APIs for general Rust clients.

use std::cell::{Cell, UnsafeCell};
use std::mem::MaybeUninit;

/// A BIR register/local. The generated function keeps it at a stable address once lent.
pub struct Slot<T: Copy> {
    storage: UnsafeCell<MaybeUninit<T>>,
    present: Cell<bool>,
}

impl<T: Copy> Slot<T> {
    /// A value initializer, not shared storage. Each binding is its own empty slot.
    #[allow(clippy::declare_interior_mutable_const)]
    pub const EMPTY: Self = Self {
        storage: UnsafeCell::new(MaybeUninit::uninit()),
        present: Cell::new(false),
    };

    #[inline(always)]
    pub const fn uninit() -> Self {
        // Construct the presence flag separately: copying EMPTY can materialize
        // full-size backing storage even though those bytes are uninitialized.
        Self {
            storage: UnsafeCell::new(MaybeUninit::uninit()),
            present: Cell::new(false),
        }
    }

    #[inline(always)]
    pub const fn with(value: T) -> Self {
        Self {
            storage: UnsafeCell::new(MaybeUninit::new(value)),
            present: Cell::new(true),
        }
    }

    #[inline(always)]
    pub fn ptr(&self) -> P<T> {
        P(self.storage.get().cast())
    }

    /// Read a checked initialized local without changing its presence flag.
    #[inline(always)]
    pub fn read(&self) -> T {
        // SAFETY: checked BIR proves that this local contains a valid T. The
        // slot is aligned for T; unlike a projected P, it needs no unaligned load.
        unsafe { self.storage.get().cast::<T>().read() }
    }

    /// Store a full checked value without setting or clearing the ownership flag.
    #[inline(always)]
    pub fn write_bits(&self, value: T) {
        // SAFETY: checked BIR gives the writer access to the whole local. Its
        // aligned UnsafeCell storage fits T; ownership changes are separate.
        unsafe { self.storage.get().cast::<T>().write(value) }
    }

    #[inline(always)]
    pub fn write(&self, value: T) {
        self.ptr().write(value);
        self.set_present(true);
    }

    #[inline(always)]
    pub fn set_present(&self, present: bool) {
        self.present.set(present);
    }

    #[inline(always)]
    pub fn is_present(&self) -> bool {
        self.present.get()
    }
}

/// An address whose validity, initialization and access mode come from checked BIR.
#[repr(transparent)]
pub struct P<T>(*mut T);

impl<T> Copy for P<T> {}
impl<T> Clone for P<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> P<T> {
    #[inline(always)]
    pub fn from_raw(ptr: *mut T) -> Self {
        Self(ptr)
    }

    #[inline(always)]
    pub fn as_raw(self) -> *mut T {
        self.0
    }

    /// Address conversion at a BIR operation that exposes a pointer word.
    #[inline(always)]
    pub fn expose_address(self) -> u64 {
        self.0.expose_provenance() as u64
    }

    /// Restore the address word produced by a BIR or C pointer operation.
    /// Validity is required only when the checked program uses it for access.
    #[inline(always)]
    pub fn from_address(addr: u64) -> Self {
        Self(std::ptr::with_exposed_provenance_mut(addr as usize))
    }

    #[inline(always)]
    pub fn project<U>(self, offset: usize) -> P<U> {
        P(self.0.cast::<u8>().wrapping_add(offset).cast())
    }

    #[inline(always)]
    pub fn element(self, index: usize) -> Self {
        P(self.0.wrapping_add(index))
    }

    /// Clear a moved-out cell without constructing or reading a Rust value.
    #[inline(always)]
    pub fn clear_bytes(self) {
        let len = core::mem::size_of::<T>();
        if len != 0 {
            // SAFETY: checked BIR has just moved out of this writable cell. Its
            // physical layout is T's, and the vacant bytes are not read as a value.
            unsafe { self.0.cast::<u8>().write_bytes(0, len) };
        }
    }
}

impl<T: Copy> P<T> {
    #[inline(always)]
    pub fn read(self) -> T {
        // SAFETY: BIR verifies initialization, type validity and the readable extent of a
        // place after every projection. A packed field need not be naturally aligned.
        unsafe { self.0.read_unaligned() }
    }

    #[inline(always)]
    pub fn write(self, value: T) {
        // SAFETY: BIR verifies the writable extent, exclusive access (including loans),
        // and type of the place. An overwrite's ownership effects are separate from storage.
        unsafe { self.0.write_unaligned(value) }
    }

    #[inline(always)]
    pub fn swap(self, other: Self) {
        let left = self.read();
        let right = other.read();
        self.write(right);
        other.write(left);
    }

    #[inline(always)]
    pub fn swap_bytes(self, other: Self) {
        let len = size_of::<T>();
        if len == 0 {
            return;
        }
        let mut temp = MaybeUninit::<T>::uninit();
        let temp = temp.as_mut_ptr().cast::<u8>();
        let left = self.0.cast::<u8>();
        let right = other.0.cast::<u8>();
        // SAFETY: checked BIR supplies two readable and writable T-sized places.
        // The fresh stack temporary cannot alias either place. The middle copy
        // permits overlapping places, and byte pointers permit packed alignment.
        unsafe {
            std::ptr::copy_nonoverlapping(left, temp, len);
            std::ptr::copy(right, left, len);
            std::ptr::copy_nonoverlapping(temp, right, len);
        }
    }
}

impl P<bool> {
    #[inline(always)]
    pub fn read_bool(self) -> bool {
        // Blood's one-bit memory load ignores the other bits, including when a
        // C union overlays the boolean. Do not load those bytes as a Rust bool.
        self.project::<u8>(0).read() & 1 != 0
    }

    #[inline(always)]
    pub fn swap_bool(self, other: Self) {
        let left = self.read_bool();
        let right = other.read_bool();
        self.write(right);
        other.write(left);
    }
}

#[cfg(test)]
mod tests {
    use super::{P, Slot};

    #[test]
    fn clearing_cell_bytes_covers_only_the_typed_extent() {
        let slot = Slot::with([1u64, 2, 3, 4]);
        slot.ptr().project::<[u64; 2]>(8).clear_bytes();
        assert_eq!(slot.ptr().read(), [1, 0, 0, 4]);
    }

    #[test]
    fn an_ownership_hole_is_not_read_as_an_initialized_slot() {
        let slot = Slot::<u64>::uninit();
        let p = slot.ptr();
        assert!(!slot.is_present());
        slot.write(5);
        assert!(slot.is_present());
        assert_eq!(p.read(), 5);
        slot.set_present(false);
        assert!(!slot.is_present());
        slot.write(9);
        assert_eq!(p.read(), 9);
    }

    #[test]
    fn register_bit_access_leaves_ownership_presence_unchanged() {
        #[repr(align(64))]
        #[derive(Clone, Copy)]
        struct Aligned([u64; 2]);

        let slot = Slot::<Aligned>::uninit();
        let address = slot.ptr();
        slot.write_bits(Aligned([3, 7]));
        assert_eq!(slot.read().0, [3, 7]);
        assert!(!slot.is_present());
        slot.set_present(true);
        slot.write_bits(Aligned([11, 13]));
        assert_eq!(address.read().0, [11, 13]);
        assert!(slot.is_present());
    }

    #[test]
    fn boolean_memory_load_ignores_bits_outside_the_blood_boolean() {
        let slot = Slot::with(0xfeu8);
        let field = slot.ptr().project::<bool>(0);
        assert!(!field.read_bool());
        slot.write(0xff);
        assert!(field.read_bool());
        let other = Slot::with(0xfeu8);
        field.swap_bool(other.ptr().project::<bool>(0));
        assert_eq!(slot.ptr().read(), 0);
        assert_eq!(other.ptr().read(), 1);
    }

    #[test]
    fn empty_slot_constants_have_independent_storage_and_presence() {
        let left = Slot::<u64>::EMPTY;
        let right = Slot::<u64>::EMPTY;
        assert_ne!(left.ptr().as_raw(), right.ptr().as_raw());
        left.write(3);
        assert!(!right.is_present());
        right.write(7);
        assert_eq!((left.read(), right.read()), (3, 7));
    }

    #[test]
    fn large_uninit_slots_start_absent_and_store_independently() {
        let left = Slot::<[u8; 192]>::uninit();
        let right = Slot::<[u8; 192]>::uninit();
        assert!(!left.is_present());
        assert!(!right.is_present());
        left.write([23; 192]);
        assert!(left.is_present());
        assert!(!right.is_present());
        right.write([81; 192]);
        assert_eq!(left.read(), [23; 192]);
        assert_eq!(right.read(), [81; 192]);
    }

    #[test]
    fn exposed_address_recovers_the_same_slot() {
        let slot = Slot::<u64>::uninit();
        let p = slot.ptr();
        p.write(37);
        let same = P::<u64>::from_address(p.expose_address());
        assert_eq!(same.as_raw(), p.as_raw());
        assert_eq!(same.read(), 37);
    }

    #[test]
    fn two_disjoint_views_share_one_slot() {
        let slot = Slot::<[u64; 2]>::uninit();
        let p = slot.ptr();
        let first = p.project::<u64>(0);
        let second = p.project::<u64>(8);
        first.write(40);
        second.write(2);
        first.swap(second);
        assert_eq!(p.read(), [2, 40]);
    }

    #[test]
    fn overlapping_swap_uses_the_original_left_bytes_for_the_last_write() {
        let slot = Slot::with([0u8, 1, 2, 3, 4, 5]);
        let p = slot.ptr();
        let left = p.project::<[u8; 4]>(0);
        let right = p.project::<[u8; 4]>(2);
        left.swap_bytes(right);
        assert_eq!(slot.read(), [2, 3, 0, 1, 2, 3]);
        left.swap_bytes(left);
        assert_eq!(slot.read(), [2, 3, 0, 1, 2, 3]);
        slot.write([0, 1, 2, 3, 4, 5]);
        right.swap_bytes(left);
        assert_eq!(slot.read(), [2, 3, 4, 5, 2, 3]);
    }

    #[test]
    fn byte_swap_respects_unaligned_extents() {
        let slot = Slot::with([0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let p = slot.ptr();
        p.project::<u32>(1).swap_bytes(p.project::<u32>(5));
        assert_eq!(slot.read(), [0, 5, 6, 7, 8, 1, 2, 3, 4, 9]);
        p.project::<()>(1).swap_bytes(p.project::<()>(9));
        assert_eq!(slot.read(), [0, 5, 6, 7, 8, 1, 2, 3, 4, 9]);
    }

    #[test]
    fn variant_projection_loads_cell_before_adding_field_offset() {
        use std::mem::{offset_of, size_of};

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Tagged {
            tag: u8,
            cell: P<u8>,
        }

        let payload = Slot::with([11u32, 23u32]);
        let root = Slot::with(Tagged {
            tag: 1,
            cell: payload.ptr().project(0),
        });
        let field = root
            .ptr()
            .project::<P<u8>>(offset_of!(Tagged, cell))
            .read()
            .project::<u32>(size_of::<u32>());
        assert_eq!(field.read(), 23);
        field.write(31);
        assert_eq!(payload.ptr().read(), [11, 31]);
        assert_eq!(root.ptr().read().tag, 1);
    }

    #[test]
    fn packed_storage_does_not_require_alignment() {
        let slot = Slot::<[u8; 9]>::uninit();
        let p = slot.ptr();
        p.write([0; 9]);
        let field = p.project::<u64>(1);
        field.write(0x0102_0304_0506_0708);
        assert_eq!(P::from_raw(field.as_raw()).read(), 0x0102_0304_0506_0708);
        assert_eq!(p.read()[1..], 0x0102_0304_0506_0708u64.to_ne_bytes());
    }
}
