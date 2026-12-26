//! A disk that forgets what was not synced, to replay the steps of an in-place edit up to a
//! power cut.
use super::world::Step;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone)]
pub enum Op {
    Create(PathBuf),
    Write(Vec<u8>),
    Sync,
    Close,
    Rename(PathBuf, PathBuf),
    SyncDir,
    Remove(PathBuf),
}

impl From<Step<'_>> for Op {
    fn from(s: Step) -> Self {
        match s {
            Step::Create(p) => Self::Create(p.into()),
            Step::Write(d) => Self::Write(d.into()),
            Step::Sync => Self::Sync,
            Step::Close => Self::Close,
            Step::Rename(a, b) => Self::Rename(a.into(), b.into()),
            Step::SyncDir(_) => Self::SyncDir,
            Step::Remove(p) => Self::Remove(p.into()),
        }
    }
}

pub type Files = HashMap<PathBuf, Vec<u8>>;

/// Every state a power cut can leave behind. Changes of names reach the disk in order, up to any
/// point after the last directory sync. The text of the temporary may be missing until it was
/// synced itself.
pub fn cuts(before: &Files, log: &[Op]) -> Vec<Files> {
    let mut all = vec![];
    for cut in 0..=log.len() {
        let done = &log[..cut];
        let is_sync = |o: &Op| matches!(o, Op::SyncDir);
        let durable = done.iter().rposition(is_sync).map_or(0, |p| p + 1);
        let text: Vec<u8> = done
            .iter()
            .flat_map(|o| match o {
                Op::Write(d) => &d[..],
                _ => b"",
            })
            .copied()
            .collect();
        let synced = done.iter().any(|o| matches!(o, Op::Sync));
        for names in durable..=cut {
            for kept in [true, false] {
                if synced && !kept {
                    continue;
                }
                let mut files = before.clone();
                for op in &done[..names] {
                    match op {
                        Op::Create(p) => {
                            let text = if kept { text.clone() } else { vec![] };
                            files.insert(p.clone(), text);
                        }
                        Op::Rename(a, b) => {
                            let text = files.remove(a).expect("renamed file exists");
                            files.insert(b.clone(), text);
                        }
                        Op::Remove(p) => {
                            files.remove(p);
                        }
                        Op::Write(_) | Op::Sync | Op::Close | Op::SyncDir => {}
                    }
                }
                all.push(files);
            }
        }
    }
    all
}
