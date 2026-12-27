/// The same view with a lifetime of its own.
///
/// Blood checks which fields a function changes, so it lets a program look at one field of a value
/// while a function changes other fields of it. Rust only sees that the whole value is lent out.
///
/// # Safety
///
/// `view` lies in the memory of a list, not in the value that is lent out, and nobody changes, moves,
/// or frees it while the result is in use. `World.touched` in `blood2rs` finds that out for every use in a
/// translated program, and stops the translation otherwise. Blood's checker has the same rule.
#[inline(always)]
pub unsafe fn held<'a, T: ?Sized>(view: &T) -> &'a T {
    // SAFETY: the caller promises that the view stays valid.
    unsafe { &*std::ptr::from_ref(view) }
}
