use super::*;

fn data(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

fn reference(d: &[u8]) -> [u8; 32] {
    *::blake3::hash(d).as_bytes()
}

#[test]
fn hash_agrees_with_the_reference_around_every_batch_size() {
    let d = data(600 * CHUNK);
    let mut sizes = vec![0, 1, 3, 4, 63, 64, 65, 127, 128, 1023];
    for k in [
        1, 2, 3, 4, 5, 7, 8, 9, 12, 15, 16, 17, 24, 31, 32, 33, 47, 48, 64, 100, 256, 511,
    ] {
        sizes.extend([
            k * CHUNK - 1,
            k * CHUNK,
            k * CHUNK + 1,
            k * CHUNK + 64,
            k * CHUNK + 700,
        ]);
    }
    for n in sizes {
        assert_eq!(hash(&d[..n]), reference(&d[..n]), "{n}");
        let mut h = Hasher::new();
        h.update(&d[..n]);
        assert_eq!(h.finish(), reference(&d[..n]), "streamed {n}");
    }
}

#[test]
fn hash_agrees_with_the_reference_past_a_full_stack_of_groups() {
    for n in [4096 * CHUNK, 4096 * CHUNK + 1, 9000 * CHUNK + 5] {
        let d = data(n);
        assert_eq!(hash(&d), reference(&d), "{n}");
    }
}

#[test]
fn any_split_of_the_input_gives_the_same_hash() {
    let d = data(300 * CHUNK + 17);
    let want = reference(&d);
    let steps = [
        1, 63, 64, 65, 1000, 1024, 1025, 4096, 4097, 8192, 12288, 16384, 16385, 40000, 65536,
        131072,
    ];
    for (i, first) in steps.into_iter().enumerate() {
        let mut h = Hasher::new();
        let mut rest = &d[..];
        let mut k = i;
        while !rest.is_empty() {
            let n = if k == i {
                first
            } else {
                steps[k % steps.len()]
            };
            let (now, after) = rest.split_at(n.min(rest.len()));
            h.update(now);
            rest = after;
            k += 1;
        }
        assert_eq!(h.finish(), want, "{first}");
    }
}

#[test]
fn subtrees_and_parents_rebuild_the_root() {
    for k in [1, 2, 4, 8, 16, 32, 256, 8192] {
        let d = data(2 * k * CHUNK);
        let (left, right) = d.split_at(k * CHUNK);
        let (left, right) = (subtree_cv(left, 0), subtree_cv(right, k as u64));
        assert_eq!(parent_root(&left, &right), reference(&d), "{k}");
    }
}

#[test]
fn counters_carry_into_the_high_word() {
    let d = data(16 * CHUNK);
    for from in [(1 << 32) - 16, (1 << 32) - 8, (1 << 40) + 16, (3 << 32) - 4] {
        let one: Vec<Cv> = (0..16)
            .map(|k| chunk_cv(&d[k * CHUNK..(k + 1) * CHUNK], from + k as u64))
            .collect();
        let g = chunks16(&d, from);
        assert!((0..16).all(|k| lane(&g, k) == one[k]), "{from}");
        let g = chunks4(&d, from, BLOCKS);
        assert!((0..4).all(|k| lane(&g, k) == one[k]), "{from}");
    }
}
