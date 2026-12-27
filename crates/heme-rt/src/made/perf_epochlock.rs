//! Translated from `std.perf.EpochLock`.
pub use crate::made::types::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf/epoch_lock.blood
impl EpochLock {
    /// The record of the lock's current epoch in `dir`, or `None` when it holds no readable one.
    pub fn peek(dir: &str) -> Result<Option<EpochRecord>, IoError> {
        if !rt::sys::fs::exists(dir)? {
            return Ok(None);
        }
        let Some(top) = rt::perf::elock_top(dir)? else {
            return Ok(None);
        };
        match rt::perf::elock_read(dir, top)? {
            ElockSeen::Found(record) => Ok(Some(record)),
            ElockSeen::Gone => Ok(None),
            ElockSeen::Corrupt => Ok(None),
        }
    }
}

// std/perf/epoch_lock.blood
impl EpochLock {
    /// Gives the epoch back: its record stays as the directory's top, marked `Released`, so the
    /// next owner takes the following epoch at once. A newer owner that reclaimed and pruned the
    /// epoch while this call was rewriting it would see that file come back, so it is removed again
    /// whenever the epoch is no longer the top.
    pub fn release(self) -> Result<(), rt::OneOf2<IoError, LockLost>> {
        let EpochLock { dir, epoch, owner } = self;
        rt::perf::elock_check_owned(&dir, epoch, &owner)?;
        rt::perf::elock_rewrite(
            &dir,
            &EpochRecord {
                epoch,
                owner,
                since_ns: rt::sys::clock::now(),
                state: EpochState::Released,
            },
        )
        .map_err(rt::OneOf2::A)?;
        if rt::perf::elock_top(&dir).map_err(rt::OneOf2::A)? != Some(epoch) {
            rt::perf::elock_remove_quiet(&rt::path::join(&dir, &rt::perf::epoch_lock_name(epoch)));
        };
        Ok(())
    }
}

// std/perf/epoch_lock.blood
impl EpochLock {
    /// Releases `l` and drops any failure, the cleanup a scope runs on its way out
    /// (`errdefer std.perf.EpochLock.release_quiet(move l)`); a stale holder simply loses the lock.
    pub fn release_quiet(self) {
        let _ = rt::EpochLock::release(self).ok();
    }
}

// std/perf/epoch_lock.blood
impl EpochLock {
    /// Restarts the stale timeout for a run longer than `stale_after_ns` by taking the next epoch
    /// over the one `l` holds. Renewing publishes the same name a contender reclaiming the held
    /// epoch as stale would, so exactly one of them wins it: a holder that loses fails `LockLost`
    /// and never believes it still holds the lock beside the new owner. Fails `Invalid` when the
    /// held epoch is the last one a name can carry.
    pub fn renew(&mut self) -> Result<(), rt::OneOf2<IoError, LockLost>> {
        rt::perf::elock_check_owned(&self.dir, self.epoch, &self.owner)?;
        let next: u64 = rt::perf::elock_next(&self.dir, self.epoch).map_err(rt::OneOf2::A)?;
        let record: EpochRecord = EpochRecord {
            epoch: next,
            owner: self.owner.clone(),
            since_ns: rt::sys::clock::now(),
            state: EpochState::Held,
        };
        if !rt::perf::elock_publish(&self.dir, &record).map_err(rt::OneOf2::A)? {
            return Err(rt::OneOf2::B(LockLost {
                epoch: self.epoch,
                top: rt::perf::elock_top(&self.dir).map_err(rt::OneOf2::A)?,
            }));
        }
        rt::perf::elock_prune(&self.dir, next);
        self.epoch = next;
        Ok(())
    }
}

// std/perf/epoch_lock.blood
impl EpochLock {
    /// Takes the lock in `dir` (created when missing) for `owner` without waiting: the next epoch
    /// when the directory holds none, a released one, or a stale one; fails `LockBusy` naming the
    /// live holder otherwise. Fails `TimedOut` if other contenders keep changing the directory
    /// through every retry.
    pub fn try_acquire(
        dir: &str,
        owner: &str,
        cfg: EpochLockConfig,
    ) -> Result<EpochLock, rt::OneOf2<IoError, LockBusy>> {
        rt::sys::fs::make_dir_all(dir).map_err(rt::OneOf2::A)?;
        let epoch: u64 = 'find_1: {
            for _ in 0..rt::perf::ELOCK_RETRIES {
                match rt::perf::elock_attempt(dir, owner, cfg).map_err(rt::OneOf2::A)? {
                    ElockStep::Won(epoch) => break 'find_1 epoch,
                    ElockStep::Busy(holder) => return Err(rt::OneOf2::B(LockBusy { holder })),
                    ElockStep::Raced => {}
                }
            }
            return Err(rt::OneOf2::A(rt::sys::io(IoKind::TimedOut, dir)));
        };
        rt::perf::elock_prune(dir, epoch);
        Ok(EpochLock {
            dir: rt::owned(&dir),
            epoch,
            owner: rt::owned(&owner),
        })
    }
}
