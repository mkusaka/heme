//! User-space hardware counters inherited by children. Linux only; elsewhere `open` is `None`.
use crate::types::HwSample;

/// `(value, time_enabled, time_running)` per counter: instructions, cycles, branch misses.
type Snapshot = [Option<[u64; 3]>; 3];

pub struct Counters {
    #[cfg(target_os = "linux")]
    files: [Option<std::fs::File>; 3],
}

impl Counters {
    #[cfg(target_os = "linux")]
    pub fn open() -> Option<Counters> {
        use std::os::fd::FromRawFd;
        // PERF_COUNT_HW_{INSTRUCTIONS,CPU_CYCLES,BRANCH_MISSES}.
        let files = [1u64, 0, 5].map(|config| {
            // The 64-byte first version of `perf_event_attr`: type 0 (hardware) and size, config,
            // period, sample type, read format (enabled | running), then
            // inherit | exclude_kernel | exclude_hv.
            let mut attr: [u64; 8] = [64 << 32, config, 0, 0, 3, 2 | 32 | 64, 0, 0];
            const CLOEXEC: libc::c_ulong = 8;
            // SAFETY: the kernel reads `size` (64) bytes from `attr`, which are initialized.
            let fd = unsafe {
                libc::syscall(
                    libc::SYS_perf_event_open,
                    attr.as_mut_ptr(),
                    0,
                    -1,
                    -1,
                    CLOEXEC,
                )
            };
            // SAFETY: a non-negative result is a fresh descriptor owned by nobody else.
            (fd >= 0).then(|| unsafe { std::fs::File::from_raw_fd(fd as i32) })
        });
        files
            .iter()
            .any(Option::is_some)
            .then_some(Counters { files })
    }

    #[cfg(not(target_os = "linux"))]
    pub fn open() -> Option<Counters> {
        None
    }

    #[cfg(target_os = "linux")]
    pub fn snapshot(&self) -> Snapshot {
        use std::io::Read;
        self.files.each_ref().map(|f| {
            let mut b = [0u8; 24];
            f.as_ref()?.read_exact(&mut b).ok()?;
            let word = |i: usize| u64::from_ne_bytes(b[i * 8..][..8].try_into().unwrap());
            Some([word(0), word(1), word(2)])
        })
    }

    #[cfg(not(target_os = "linux"))]
    pub fn snapshot(&self) -> Snapshot {
        [None; 3]
    }
}

/// Counter deltas, scaled up when the kernel multiplexed them. The reported times belong to the
/// counter that was resident for the smallest share.
pub fn diff(after: &Snapshot, before: &Snapshot) -> Option<HwSample> {
    let deltas: Vec<Option<[u64; 3]>> = after
        .iter()
        .zip(before)
        .map(|(a, b)| {
            let (a, b) = (a.as_ref()?, b.as_ref()?);
            let enabled = a[1].checked_sub(b[1])?;
            Some([
                a[0].checked_sub(b[0])?,
                enabled,
                a[2].checked_sub(b[2])?.min(enabled),
            ])
        })
        .collect();
    let scaled = |i: usize| match deltas[i]? {
        [_, _, 0] => None,
        [v, e, r] if e == r || v == 0 => Some(v),
        [v, e, r] => Some((v as f64 * (e as f64 / r as f64) + 0.5) as u64),
    };
    let mut worst: Option<(u64, u64)> = None;
    for [_, e, r] in deltas.iter().flatten().copied().filter(|d| d[1] > 0) {
        let lower =
            |(we, wr): (u64, u64)| u128::from(r) * u128::from(we) < u128::from(wr) * u128::from(e);
        if worst.is_none_or(lower) {
            worst = Some((e, r));
        }
    }
    let s = HwSample {
        instructions: scaled(0),
        cycles: scaled(1),
        branch_misses: scaled(2),
        cache_misses: None,
        time_enabled: worst.map(|w| w.0),
        time_running: worst.map(|w| w.1),
    };
    (s != HwSample::default()).then_some(s)
}

/// Share of time the counters were scheduled, in percent.
pub fn residency(enabled: u64, running: u64) -> f64 {
    if running >= enabled {
        100.0
    } else {
        running as f64 * 100.0 / enabled as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplexed_counters_are_scaled_and_the_worst_residency_wins() {
        let before = [Some([100, 10, 10]), Some([0, 0, 0]), None];
        let after = [Some([1100, 110, 60]), Some([500, 100, 100]), None];
        let s = diff(&after, &before).unwrap();
        assert_eq!((s.instructions, s.cycles), (Some(2000), Some(500)));
        assert_eq!((s.time_enabled, s.time_running), (Some(100), Some(50)));
        assert_eq!(s.branch_misses, None);
        assert_eq!(residency(100, 50), 50.0);
    }

    #[test]
    fn unscheduled_or_regressed_counters_are_absent() {
        assert_eq!(diff(&[None; 3], &[None; 3]), None);
        let s = diff(
            &[Some([5, 10, 0]), None, None],
            &[Some([0, 0, 0]), None, None],
        )
        .unwrap();
        assert_eq!((s.instructions, s.time_running), (None, Some(0)));
        assert_eq!(
            diff(
                &[Some([1, 1, 1]), None, None],
                &[Some([2, 1, 1]), None, None]
            ),
            None
        );
    }
}
