//! Searches in bytes (`std.bytes`).
#[cfg(test)]
pub use heme_rt::bytes::find_pair_offsets;
pub use heme_rt::bytes::{
    common_prefix_len, find, find_byte, find_byte2, find_byte3, find_non_ascii, mask64,
};

#[cfg(test)]
mod tests {
    use super::find;

    /// Every branch by needle length, with few letters so that parts of the needle are everywhere.
    #[test]
    fn long_needles_are_found_where_a_plain_search_finds_them() {
        let mut seed = 11u64;
        let mut below = |n: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let mut hits = 0;
        for _ in 0..20_000 {
            let letters = 1 + below(4);
            let len = below(700);
            let d: Vec<u8> = (0..len).map(|_| b'a' + below(letters) as u8).collect();
            let m = below(40).min(len);
            let cut = below(len - m + 1);
            let mut n = d[cut as usize..(cut + m) as usize].to_vec();
            if m > 0 && below(2) == 0 {
                n[below(m) as usize] = b'a' + below(5) as u8;
            }
            let to = below(len + 1);
            let from = below(to + 1);
            let part = &d[from as usize..to as usize];
            let at = match n.len() {
                0 => Some(0),
                k => part.windows(k).position(|w| w == n),
            };
            hits += u32::from(at.is_some());
            let want = at.map_or(to, |i| from + i as u64);
            assert_eq!(find(&d, from, to, &n), want, "{d:?} {from} {to} {n:?}");
        }
        assert!(hits > 5_000);
    }
}
