//! `apps/bdiff/patch.blood`.
use crate::*;

/// Apply only a single complete, verified unified patch.
#[derive(Debug)]
pub enum Applied {
    Ok(Bytes),
    Mismatch,
    Bad,
    Multi,
}

pub fn apply_quiet(base: &[u8], patch: &[u8]) -> Applied {
    match 'try_1: {
        Ok(Applied::Ok(
            match heme_diff_lib::apply_unified(base, patch) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
        ))
    } {
        Ok(v) => v,
        Err(heme_diff_lib::PatchError::NotAPatch) => Applied::Bad,
        Err(heme_diff_lib::PatchError::BadHunk(_)) => Applied::Bad,
        Err(heme_diff_lib::PatchError::Mismatch(_)) => Applied::Mismatch,
        Err(heme_diff_lib::PatchError::MultiFile(_)) => Applied::Multi,
    }
}
