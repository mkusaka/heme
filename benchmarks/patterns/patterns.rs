//! The patterns of docs/blood-vs-rust.md in Rust: `plain` is Blood's text in the syntax of Rust, `better` what Rust offers for it.
//! `patterns NAME.VARIANT RUNS` prints a sum of the results, the same as Blood's program.
#![allow(
    clippy::needless_range_loop,
    clippy::manual_memcpy,
    clippy::large_types_passed_by_value
)]
use std::collections::HashMap;
use std::hint::black_box;

const BYTES: usize = 1 << 20;
const WORDS: usize = 1 << 17;

fn next(x: u64) -> u64 {
    x.wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
}

#[inline(never)]
fn count_plain(xs: &[u8], b: u8) -> u64 {
    let mut n: u64 = 0;
    for i in 0..xs.len() {
        if xs[i] == b {
            n += 1;
        }
    }
    n
}
#[inline(never)]
fn count_iter(xs: &[u8], b: u8) -> u64 {
    xs.iter().filter(|&&x| x == b).count() as u64
}
#[inline(never)]
fn count_better(xs: &[u8], b: u8) -> u64 {
    let mut n: u64 = 0;
    for &x in xs {
        if x == b {
            n = n.wrapping_add(1); // at most one for each byte of a slice
        }
    }
    n
}

#[inline(never)]
fn copy_plain(dst: &mut [u8], src: &[u8], n: u64) {
    let mut i: u64 = 0;
    while i < n {
        dst[i as usize] = src[i as usize];
        i += 1;
    }
}
#[inline(never)]
fn copy_better(dst: &mut [u8], src: &[u8], n: u64) {
    dst[..n as usize].copy_from_slice(&src[..n as usize]);
}

#[inline(never)]
fn sum_plain(xs: &[u64]) -> u64 {
    let mut s: u64 = 0;
    for i in 0..xs.len() {
        s += xs[i];
    }
    s
}
#[inline(never)]
fn sum_better(xs: &[u64]) -> u64 {
    xs.iter().sum()
}

#[inline(never)]
fn dot_plain(a: &[u64], b: &[u64]) -> u64 {
    let mut s: u64 = 0;
    for i in 0..a.len() {
        s = s.wrapping_add(a[i].wrapping_mul(b[i]));
    }
    s
}
#[inline(never)]
fn dot_better(a: &[u64], b: &[u64]) -> u64 {
    a.iter()
        .zip(b)
        .fold(0, |s, (x, y)| s.wrapping_add(x.wrapping_mul(*y)))
}

#[inline(never)]
fn largest_plain(xs: &[u64]) -> u64 {
    let mut m: u64 = 0;
    for i in 0..xs.len() {
        if xs[i] > m {
            m = xs[i];
        }
    }
    m
}
#[inline(never)]
fn largest_better(xs: &[u64]) -> u64 {
    xs.iter().copied().max().unwrap_or(0)
}

#[inline(never)]
fn sorted_plain(xs: &[u64]) -> bool {
    let mut i: u64 = 1;
    while i < xs.len() as u64 {
        if xs[(i - 1) as usize] > xs[i as usize] {
            return false;
        }
        i += 1;
    }
    true
}
#[inline(never)]
fn sorted_better(xs: &[u64]) -> bool {
    xs.is_sorted()
}

#[inline(never)]
fn find_loop_plain(xs: &[u8], b: u8) -> u64 {
    for i in 0..xs.len() {
        if xs[i] == b {
            return i as u64;
        }
    }
    xs.len() as u64
}
#[inline(never)]
fn find_loop_better(xs: &[u8], b: u8) -> u64 {
    // Without a crate; `memchr::memchr` is about as fast as Blood's `find_byte`.
    let mut at = 0;
    for c in xs.chunks(64) {
        if c.iter().fold(false, |a, &x| a | (x == b)) {
            return (at + c.iter().position(|&x| x == b).unwrap()) as u64;
        }
        at += c.len();
    }
    xs.len() as u64
}

#[inline(never)]
fn load4_plain(xs: &[u8]) -> u64 {
    let (mut s, mut i): (u64, u64) = (0, 0);
    while i + 4 <= xs.len() as u64 {
        s = s
            .wrapping_add(xs[i as usize] as u64)
            .wrapping_add((xs[(i + 1) as usize] as u64) << 8)
            .wrapping_add((xs[(i + 2) as usize] as u64) << 16)
            .wrapping_add((xs[(i + 3) as usize] as u64) << 24);
        i += 4;
    }
    s
}
#[inline(never)]
fn load4_better(xs: &[u8]) -> u64 {
    xs.as_chunks::<4>()
        .0
        .iter()
        .fold(0, |s, c| s.wrapping_add(u32::from_le_bytes(*c).into()))
}

#[inline(never)]
fn keys_plain(xs: &[u64], out: &mut [u64]) -> u64 {
    let (mut min, mut max): (u64, u64) = (u64::MAX, 0);
    for i in 0..xs.len() {
        let mag = (xs[i] >> 8).wrapping_mul(20_000);
        let k = if xs[i] % 2 == 1 {
            (1u64 << 63).wrapping_sub(mag)
        } else {
            (1u64 << 63).wrapping_add(mag)
        };
        out[i] = k;
        if k < min {
            min = k;
        }
        if k > max {
            max = k;
        }
    }
    min ^ max
}
#[inline(never)]
fn keys_better(xs: &[u64], out: &mut [u64]) -> u64 {
    let (mut min, mut max): (u64, u64) = (u64::MAX, 0);
    let out = &mut out[..xs.len()];
    for (x, o) in xs.iter().zip(out) {
        let mag = (x >> 8).wrapping_mul(20_000);
        let k = std::hint::select_unpredictable(
            x % 2 == 1,
            (1u64 << 63).wrapping_sub(mag),
            (1u64 << 63).wrapping_add(mag),
        );
        *o = k;
        min = min.min(k);
        max = max.max(k);
    }
    min ^ max
}

#[inline(never)]
fn push_plain(n: u64) -> Vec<u64> {
    let mut v = Vec::new();
    for i in 0..n {
        v.push(i);
    }
    v
}
#[inline(never)]
fn push_better(n: u64) -> Vec<u64> {
    (0..n).collect()
}

#[inline(never)]
fn groups_plain(n: u64) -> Vec<u32> {
    let mut v: Vec<u32> = Vec::new();
    for g in 0..n {
        v.reserve_exact(100);
        for i in 0..100 {
            v.push((g + i) as u32);
        }
    }
    v
}
#[inline(never)]
fn groups_better(n: u64) -> Vec<u32> {
    let mut v: Vec<u32> = Vec::new();
    for g in 0..n {
        v.extend((0..100).map(|i| (g + i) as u32));
    }
    v
}

#[inline(never)]
fn short_texts_plain(line: &str) -> Vec<String> {
    let (mut v, mut at) = (Vec::new(), 0);
    while at + 8 <= line.len() {
        v.push(line[at..at + 8].to_string());
        at += 8;
    }
    v
}
#[inline(never)]
fn short_texts_better(line: &str) -> Vec<&str> {
    let (mut v, mut at) = (Vec::new(), 0);
    while at + 8 <= line.len() {
        v.push(&line[at..at + 8]);
        at += 8;
    }
    v
}

fn push_u64(out: &mut Vec<u8>, x: u64) {
    out.extend_from_slice(x.to_string().as_bytes());
}
#[inline(never)]
fn lines_plain(n: u64) -> Vec<u8> {
    let mut out = Vec::new();
    for i in 0..n {
        out.extend_from_slice(b"key");
        push_u64(&mut out, i);
        out.push(b'=');
        push_u64(&mut out, i * 7);
        out.push(b'\n');
    }
    out
}
#[inline(never)]
fn lines_better(n: u64) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    for i in 0..n {
        writeln!(out, "key{i}={}", i * 7).unwrap();
    }
    out
}

#[inline(never)]
fn words_plain(text: &str) -> u64 {
    let mut m: HashMap<String, u64> = HashMap::new();
    let mut at = 0;
    while at + 3 <= text.len() {
        let w = &text[at..at + 3];
        let n = m.get(w).copied().unwrap_or(0);
        m.insert(w.to_string(), n + 1);
        at += 3;
    }
    m.len() as u64
}
#[inline(never)]
fn words_better(text: &str) -> u64 {
    let mut m: HashMap<&str, u64> = HashMap::new();
    let mut at = 0;
    while at + 3 <= text.len() {
        *m.entry(&text[at..at + 3]).or_default() += 1;
        at += 3;
    }
    m.len() as u64
}

#[inline(never)]
fn sort_numbers_plain(xs: &[u64]) -> u64 {
    let mut v = xs.to_vec();
    v.sort();
    v[v.len() / 2]
}
#[inline(never)]
fn sort_numbers_better(xs: &[u64]) -> u64 {
    let mut v = xs.to_vec();
    v.sort_unstable();
    v[v.len() / 2]
}

#[inline(never)]
fn chars_plain(t: &str) -> u64 {
    let mut n: u64 = 0;
    for c in t.chars() {
        if c as u32 > 127 {
            n += 1;
        }
    }
    n
}
#[inline(never)]
fn chars_better(t: &str) -> u64 {
    // The first byte of a character that is not ASCII is 0xC0 or more.
    let mut n: u64 = 0;
    for &b in t.as_bytes() {
        n = n.wrapping_add(u64::from(b >= 0xC0));
    }
    n
}

#[derive(Clone, Copy)]
struct Wide {
    a: [u64; 32],
}
#[inline(never)]
fn wide_plain(w: Wide, d: u64) -> u64 {
    if d == 0 {
        w.a[3]
    } else {
        wide_plain(w, d - 1) ^ w.a[(d % 32) as usize]
    }
}
#[inline(never)]
fn wide_better(w: &Wide, d: u64) -> u64 {
    if d == 0 {
        w.a[3]
    } else {
        wide_better(w, d - 1) ^ w.a[(d % 32) as usize]
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let runs: u64 = args[2].parse().unwrap();
    let mut x: u64 = 1;
    let bytes: Vec<u8> = (0..BYTES)
        .map(|_| {
            x = next(x);
            b'a' + (x >> 60) as u8
        })
        .collect();
    let nums: Vec<u64> = (0..WORDS)
        .map(|_| {
            x = next(x);
            x >> 24
        })
        .collect();
    let asc: Vec<u64> = (0..WORDS as u64).collect();
    let text = std::str::from_utf8(&bytes).unwrap();
    let wide_text = "h\u{e9}llo w\u{f6}rld \u{65e5}\u{672c}\u{8a9e} ".repeat(40_000);
    let (mut dst, mut out) = (vec![0u8; BYTES], vec![0u64; WORDS]);
    let w = Wide { a: [7; 32] };
    let mut t: u64 = 0;
    for r in 0..runs {
        let k = black_box(r);
        let b = b'a' + (k % 16) as u8;
        let g: u64 = match args[1].as_str() {
            "count.plain" => count_plain(&bytes, b),
            "count.iter" => count_iter(&bytes, b),
            "count.better" => count_better(&bytes, b),
            "copy.plain" => {
                copy_plain(&mut dst, &bytes, BYTES as u64);
                dst[k as usize].into()
            }
            "copy.better" => {
                copy_better(&mut dst, &bytes, BYTES as u64);
                dst[k as usize].into()
            }
            "sum.plain" => sum_plain(&nums),
            "sum.better" => sum_better(&nums),
            "dot.plain" => dot_plain(&nums, &asc),
            "dot.better" => dot_better(&nums, &asc),
            "largest.plain" => largest_plain(&nums),
            "largest.better" => largest_better(&nums),
            "sorted.plain" => sorted_plain(&asc).into(),
            "sorted.better" => sorted_better(&asc).into(),
            "find_loop.plain" => find_loop_plain(&bytes, 1),
            "find_loop.better" => find_loop_better(&bytes, 1),
            "load4.plain" => load4_plain(&bytes),
            "load4.better" => load4_better(&bytes),
            "keys.plain" => keys_plain(&nums, &mut out),
            "keys.better" => keys_better(&nums, &mut out),
            "push.plain" => push_plain(WORDS as u64).len() as u64,
            "push.better" => push_better(WORDS as u64).len() as u64,
            "groups.plain" => groups_plain(1300).len() as u64,
            "groups.better" => groups_better(1300).len() as u64,
            "short_texts.plain" => short_texts_plain(text).len() as u64,
            "short_texts.better" => short_texts_better(text).len() as u64,
            "lines.plain" => lines_plain(20_000).len() as u64,
            "lines.better" => lines_better(20_000).len() as u64,
            "words.plain" => words_plain(text),
            "words.better" => words_better(text),
            "sort_numbers.plain" => sort_numbers_plain(&nums),
            "sort_numbers.better" => sort_numbers_better(&nums),
            "chars.plain" => chars_plain(&wide_text),
            "chars.better" => chars_better(&wide_text),
            "wide.plain" => (0..1000).fold(0u64, |s, i| s.wrapping_add(wide_plain(w, 20 + i % 2))),
            "wide.better" => {
                (0..1000).fold(0u64, |s, i| s.wrapping_add(wide_better(&w, 20 + i % 2)))
            }
            "none" => 0,
            other => panic!("{other}"),
        };
        t = t.wrapping_add(g);
    }
    eprintln!("{t}");
}
