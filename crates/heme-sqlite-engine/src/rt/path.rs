//! Path splitting (`std.path`).
pub use heme_rt::path::{PathFlavor, file_name_view_in, host_flavor, parent_view_in};

#[inline]
pub fn is_sep_in(flavor: PathFlavor, b: u8) -> bool {
    heme_rt::path::is_sep_in(flavor, b)
}
#[inline]
pub fn is_root_in(flavor: PathFlavor, path: &str) -> bool {
    heme_rt::path::is_root_in(flavor, path)
}
