//! Cross-process lock directory, format-compatible with Blood's `std.perf.EpochLock`, so `hbench`
//! and `bbench` serialize against each other.
//!
//! The highest `<epoch, 20 digits>.lock` file is the lock. An epoch is taken by hard-linking a
//! fully written claim file to its name: exactly one contender wins, and nobody reads a partial
//! record. A holder that stops renewing goes stale and is reclaimed by the next epoch.
use crate::binary::os_text;
use crate::types::{Failure, Kind};
use serde::{Deserialize, Serialize};
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

/// How long a holder may go without renewing before another owner may take over.
const STALE_NS: u64 = 600_000_000_000;
/// Claim names tried when other contenders hold them.
const CLAIM_ATTEMPTS: u64 = 64;

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub enum State {
    Held,
    Released,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Record {
    pub epoch: u64,
    pub owner: String,
    pub since_ns: u64,
    pub state: State,
}

enum Fault {
    Io(std::io::Error),
    Busy(Record),
    Lost(Option<u64>),
}

impl From<std::io::Error> for Fault {
    fn from(e: std::io::Error) -> Fault {
        Fault::Io(e)
    }
}

pub struct Lock {
    dir: String,
    owner: String,
    epoch: u64,
    renewed_ns: u64,
    held: bool,
    stale_ns: u64,
    clock: fn() -> u64,
}

/// The epoch of a `<20 digits>.lock` name, or of a claim file when `claims` is set.
fn epoch_of(name: &str, claims: bool) -> Option<u64> {
    let (digits, rest) = name.split_at_checked(20)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let is_claim = || {
        // Only the spelling that `publish` writes: no signs or leading zeros.
        let (pid, nonce) = rest.strip_prefix(".claim-")?.rsplit_once('-')?;
        let plain_pid = pid.parse::<i32>().is_ok_and(|p| p.to_string() == pid);
        Some(plain_pid && nonce.parse::<u64>().is_ok_and(|n| n.to_string() == nonce))
    };
    (rest == ".lock" || (claims && is_claim() == Some(true)))
        .then(|| digits.parse().ok())
        .flatten()
}

impl Lock {
    fn path(&self, epoch: u64) -> PathBuf {
        PathBuf::from(&self.dir).join(format!("{epoch:020}.lock"))
    }

    fn entries(&self) -> std::io::Result<Vec<String>> {
        std::fs::read_dir(&self.dir)?
            .map(|e| Ok(e?.file_name().to_string_lossy().into_owned()))
            .collect()
    }

    fn top(&self) -> std::io::Result<Option<u64>> {
        Ok(self
            .entries()?
            .iter()
            .filter_map(|n| epoch_of(n, false))
            .max())
    }

    /// `Ok(None)` when the file vanished; `Some(None)` when it holds no valid record.
    fn read(&self, epoch: u64) -> std::io::Result<Option<Option<Record>>> {
        match std::fs::read(self.path(epoch)) {
            Ok(b) => {
                let r = serde_json::from_slice::<Record>(&b).ok();
                Ok(Some(r.filter(|r| r.epoch == epoch)))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn record(&self, epoch: u64, state: State) -> Vec<u8> {
        let r = Record {
            epoch,
            owner: self.owner.clone(),
            since_ns: (self.clock)(),
            state,
        };
        serde_json::to_vec(&r).expect("a record always serializes")
    }

    /// Publishes `epoch`; `false` when another contender was first.
    fn publish(&self, epoch: u64) -> std::io::Result<bool> {
        let bytes = self.record(epoch, State::Held);
        let pid = std::process::id();
        let seed = crate::exec::now_ns();
        let mut tries = (0..CLAIM_ATTEMPTS).map(|i| seed.wrapping_add(i));
        let claim = loop {
            let Some(nonce) = tries.next() else {
                return Err(ErrorKind::AlreadyExists.into());
            };
            let p = PathBuf::from(&self.dir).join(format!("{epoch:020}.claim-{pid}-{nonce}"));
            match std::fs::File::create_new(&p) {
                Ok(mut f) => {
                    if let Err(e) = f.write_all(&bytes) {
                        let _ = std::fs::remove_file(&p);
                        return Err(e);
                    }
                    break p;
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        };
        let target = self.path(epoch);
        let linked = std::fs::hard_link(&claim, &target);
        let _ = std::fs::remove_file(&claim);
        match linked {
            Ok(()) => {}
            // NotFound: a newer winner pruned the claim first.
            Err(e) if matches!(e.kind(), ErrorKind::AlreadyExists | ErrorKind::NotFound) => {
                return Ok(false);
            }
            Err(e) => return Err(e),
        }
        // A slow contender can link an epoch that was already superseded and pruned.
        if self.top()? != Some(epoch) {
            let _ = std::fs::remove_file(&target);
            return Ok(false);
        }
        Ok(true)
    }

    fn won(&mut self, epoch: u64) {
        self.epoch = epoch;
        self.held = true;
        self.renewed_ns = (self.clock)();
        for n in self.entries().unwrap_or_default() {
            if epoch_of(&n, true).is_some_and(|e| e < epoch) {
                let _ = std::fs::remove_file(PathBuf::from(&self.dir).join(n));
            }
        }
    }

    fn try_acquire(&mut self) -> Result<(), Fault> {
        std::fs::create_dir_all(&self.dir)?;
        for _ in 0..8 {
            let next = match self.top()? {
                None => 1,
                Some(top) => {
                    match self.read(top)? {
                        None => continue,
                        Some(Some(r)) if r.state == State::Held => {
                            // A reading ahead of the clock predates a reboot.
                            let now = (self.clock)();
                            if now >= r.since_ns && now - r.since_ns < self.stale_ns {
                                return Err(Fault::Busy(r));
                            }
                        }
                        Some(_) => {}
                    }
                    top.checked_add(1)
                        .ok_or_else(|| std::io::Error::from_raw_os_error(libc::EINVAL))?
                }
            };
            if self.publish(next)? {
                self.won(next);
                return Ok(());
            }
        }
        Err(std::io::Error::from_raw_os_error(libc::ETIMEDOUT).into())
    }

    fn check_owned(&self) -> Result<(), Fault> {
        let top = self.top()?;
        let ours = |r: &Record| r.owner == self.owner && r.state == State::Held;
        if top == Some(self.epoch) && self.read(self.epoch)?.flatten().as_ref().is_some_and(ours) {
            return Ok(());
        }
        Err(Fault::Lost(top))
    }

    fn renew(&mut self) -> Result<(), Fault> {
        self.check_owned()?;
        let next = self.epoch + 1;
        if !self.publish(next)? {
            return Err(Fault::Lost(self.top()?));
        }
        self.won(next);
        Ok(())
    }

    fn try_release(&mut self) -> Result<(), Fault> {
        self.held = false;
        self.check_owned()?;
        std::fs::write(
            self.path(self.epoch),
            self.record(self.epoch, State::Released),
        )?;
        if self.top()? != Some(self.epoch) {
            let _ = std::fs::remove_file(self.path(self.epoch));
        }
        Ok(())
    }

    fn failure(&self, f: Fault, step: &str) -> Failure {
        let dir = &self.dir;
        Kind::LockFailed.because(match f {
            Fault::Io(e) => format!("--lock '{dir}': {step}{}", os_text(&e)),
            Fault::Busy(r) => format!(
                "--lock '{dir}': lock is held by '{}' (epoch {})",
                r.owner, r.epoch
            ),
            Fault::Lost(top) => {
                let why = match top {
                    Some(t) => format!("reclaimed at epoch {t}"),
                    None => "lock record removed".into(),
                };
                format!(
                    "--lock '{dir}': lock lost while running (held epoch {}, {why})",
                    self.epoch
                )
            }
        })
    }

    pub fn acquire(dir: &str) -> Result<Lock, Failure> {
        let owner = format!("hbench-{}", std::process::id());
        Lock::acquire_as(dir, owner, STALE_NS, crate::exec::now_ns)
    }

    /// `clock` answers monotonic nanoseconds.
    pub fn acquire_as(
        dir: &str,
        owner: String,
        stale_ns: u64,
        clock: fn() -> u64,
    ) -> Result<Lock, Failure> {
        let mut l = Lock {
            dir: dir.into(),
            owner,
            stale_ns,
            clock,
            epoch: 0,
            renewed_ns: 0,
            held: false,
        };
        match l.try_acquire() {
            Ok(()) => Ok(l),
            Err(f) => Err(l.failure(f, "")),
        }
    }

    pub fn renew_if_due(&mut self) -> Result<(), Failure> {
        let since = (self.clock)().checked_sub(self.renewed_ns);
        if since.is_some_and(|t| t < (self.stale_ns / 4).max(1)) {
            return Ok(());
        }
        self.renew().map_err(|f| self.failure(f, "renew failed: "))
    }

    pub fn release(mut self) -> Result<(), Failure> {
        self.try_release()
            .map_err(|f| self.failure(f, "release failed: "))
    }
}

/// Gives the lock back on an early exit; failures there are dropped.
impl Drop for Lock {
    fn drop(&mut self) {
        if self.held {
            let _ = self.try_release();
        }
    }
}

/// The record of the current epoch in `dir`.
#[cfg(test)]
pub fn peek(dir: &str) -> Option<Record> {
    let l = Lock {
        dir: dir.into(),
        owner: String::new(),
        epoch: 0,
        renewed_ns: 0,
        held: false,
        stale_ns: STALE_NS,
        clock: crate::exec::now_ns,
    };
    l.read(l.top().ok()??).ok()??
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epochs_climb_and_a_live_holder_blocks() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("a/b");
        let d = d.to_str().unwrap();
        let mut a = Lock::acquire(d).ok().unwrap();
        assert_eq!(a.epoch, 1);
        let busy = Lock::acquire(d).err().unwrap();
        assert!(busy.message.contains("lock is held by 'hbench-") && busy.exit_code() == 2);
        assert!(a.renew().is_ok());
        assert_eq!((a.epoch, a.entries().unwrap().len()), (2, 1));
        assert!(a.release().is_ok());
        assert_eq!(Lock::acquire(d).ok().unwrap().epoch, 3);
    }

    #[test]
    fn stale_corrupt_and_future_records_are_reclaimed() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().to_str().unwrap();
        let file = |n: u64| t.path().join(format!("{n:020}.lock"));
        std::fs::write(file(4), "garbage").unwrap();
        std::fs::write(t.path().join("notes.txt"), "keep").unwrap();
        assert_eq!(Lock::acquire(d).ok().unwrap().epoch, 5);
        let rec = |epoch, since| {
            format!(r#"{{"epoch":{epoch},"owner":"x","since_ns":{since},"state":"Held"}}"#)
        };
        std::fs::write(file(9), rec(9, u64::MAX)).unwrap();
        let l = Lock::acquire(d).ok().unwrap();
        assert_eq!(l.epoch, 10);
        assert!(t.path().join("notes.txt").exists() && !file(9).exists());
        // Another owner publishing a newer epoch makes the release report the loss.
        std::fs::write(file(11), rec(11, 1)).unwrap();
        let e = l.release().err().unwrap();
        assert!(e.message.contains("held epoch 10, reclaimed at epoch 11"));
    }

    #[test]
    fn only_one_of_many_contenders_wins() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().to_str().unwrap().to_string();
        let won: Vec<_> = std::thread::scope(|s| {
            let h: Vec<_> = (0..8).map(|_| s.spawn(|| Lock::acquire(&d).ok())).collect();
            h.into_iter().filter_map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(won.len(), 1);
    }

    #[test]
    fn foreign_names_are_ignored() {
        assert_eq!(epoch_of("00000000000000000007.lock", false), Some(7));
        assert_eq!(epoch_of("00000000000000000007.claim-12-34", true), Some(7));
        assert_eq!(epoch_of("00000000000000000007.claim-12-34", false), None);
        for n in [
            "7.lock",
            "00000000000000000007.lockx",
            "é",
            "+0000000000000000007.lock",
        ] {
            assert_eq!(epoch_of(n, true), None, "{n}");
        }
    }
}
