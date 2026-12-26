use super::*;

pub fn dbt_mix(h: u64, v: u64) -> u64 {
    h ^ v
        .wrapping_add(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(h << 6)
        .wrapping_add(h >> 2)
}

pub fn dbt_hash_bytes(h0: u64, s: &[u8]) -> u64 {
    let mut h = dbt_mix(h0, s.len() as u64);
    for i in 0..s.len() as u64 {
        h = dbt_mix(h, s[i as usize] as u64);
    }
    h
}

pub fn dbt_read_u16_be(img: &[u8], off: u64) -> u64 {
    ((img[off as usize] as u64) << 8) | img[(off + 1) as usize] as u64
}

pub fn dbt_read_u32_be(img: &[u8], off: u64) -> u32 {
    ((img[off as usize] as u32) << 24)
        | ((img[(off + 1) as usize] as u32) << 16)
        | ((img[(off + 2) as usize] as u32) << 8)
        | img[(off + 3) as usize] as u32
}
