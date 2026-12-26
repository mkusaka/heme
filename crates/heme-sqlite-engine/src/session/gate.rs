use crate::*;

// Error codes and the statement gate, which Blood declares beside its C interface.

pub const ABI_READER: u32 = 1;

pub const ABI_WRITER: u32 = 6;

pub const ABI_INTEGER: u32 = 1;

pub const ABI_FLOAT: u32 = 2;

pub const ABI_TEXT: u32 = 3;

pub const ABI_BLOB: u32 = 4;

pub const ABI_NULL: u32 = 5;

/// The runtime returns zero when a trap crosses the export boundary.
pub const ABI_TRAP: i32 = 0;

pub const ABI_OK: i32 = 1;

pub const ABI_ROW: i32 = 100;

pub const ABI_DONE: i32 = 101;

pub const ABI_SQL: i32 = -1;

/// Handle contention returns ABI_BUSY; file lock contention returns ABI_FILE_BUSY.
pub const ABI_BUSY: i32 = -5;

pub const ABI_FILE_BUSY: i32 = -6;

pub const ABI_IO: i32 = -10;

pub const ABI_CORRUPT: i32 = -11;

pub const ABI_NOTFOUND: i32 = -12;

pub const ABI_FULL: i32 = -13;

pub const ABI_LIMIT: i32 = -18;

pub const ABI_CONSTRAINT: i32 = -19;

pub const ABI_MISMATCH: i32 = -20;

pub const ABI_MISUSE: i32 = -21;

pub const ABI_RANGE: i32 = -25;

pub const ABI_NOTADB: i32 = -26;

pub const ABI_UNSUPPORTED: i32 = -1001;

pub const ABI_TX: i32 = -1002;

pub const ABI_AMBIGUOUS: i32 = -1003;

pub const ABI_OVERFLOW: i32 = -1004;

pub const ABI_TRUNCATED: i32 = -1005;

pub const ABI_PIPE: i32 = -1006;

pub const ABI_READONLY: i32 = -8;

pub const ABI_CANTOPEN: i32 = -14;

pub const EXT_BUSY_SNAPSHOT: i32 = 517;

pub const EXT_CONSTRAINT_CHECK: i32 = 275;

pub const EXT_CONSTRAINT_FOREIGNKEY: i32 = 787;

pub const EXT_CONSTRAINT_NOTNULL: i32 = 1299;

pub const EXT_CONSTRAINT_PRIMARYKEY: i32 = 1555;

pub const EXT_CONSTRAINT_TRIGGER: i32 = 1811;

pub const EXT_CONSTRAINT_UNIQUE: i32 = 2067;

pub const EXT_CONSTRAINT_ROWID: i32 = 2579;

pub const EXT_CONSTRAINT_DATATYPE: i32 = 3091;

#[inline]
pub fn clear_pager_err(p: &mut Pager) {
    if p.err_primary != 0 {
        p.err_primary = 0;
    }
    if p.err_ext != 0 {
        p.err_ext = 0;
    }
}

#[inline]
pub fn fail_constraint(p: &mut Pager, ext: i32) -> Result<(), Error> {
    p.err_ext = ext;
    Err(Error::Constraint)
}

/// Bit layout of `StatementFamily.gate`.
/// - Bit 0 (`GATE_BUSY`): 1 while `DB_KEY` is claimed by `claim_db`,
///   `finish_child`, `step_child_with_db`, or `reset_child_with_db` (odd word).
///   There is a narrow two-op window between `try_box_ticket(DB_KEY)` and
///   `db_gate_acquire` before any mutation of `db`; a concurrent `reset_child`
///   or `try_pop_range_buf` reading `gate` in that window never touches `DB_KEY`
///   memory and linearizes before the claim.
/// - Bits 1..3: mirror parent flags forcing `reset_child` or `step_child_live`
///   to claim `DB_KEY`.
/// - Bits 4..63: wrapping sequence incremented on releases that publish a new
///   flag state or may invalidate buffered `FastRange` rows (`rb_gate`).
/// `AbiConnection.gate_val` caches the last released even value (initialized to
/// `GATE_BUSY` until the first release); every claim writes `gate_val | 1` with
/// `.Release` on entry and unconditionally writes an even value back with
/// `.Release` before `box_restore`.
pub const GATE_BUSY: u64 = 1;

pub const GATE_DIRTY: u64 = 2;

pub const GATE_NO_FAST: u64 = 4;

pub const GATE_STEP_SLOW: u64 = 8;

pub const GATE_RESET_MASK: u64 = 7;

pub const GATE_STEP_MASK: u64 = 15;

pub const GATE_SEQ_STEP: u64 = 16;

pub const GATE_SEQ_MASK: u64 = 0xffff_ffff_ffff_fff0;

pub fn gate_store(gate: &AtomicU64, value: u64) {
    gate.store(value, std::sync::atomic::Ordering::Release);
}
#[derive(Clone, Copy, Debug)]
pub enum ResidentStep {
    NeedFs,
    Row,
    Done,
}
pub const DRAIN_FALLBACK_KEEP: i32 = 0;

pub const DRAIN_ROWS: i32 = 1;

pub const DRAIN_INELIGIBLE: i32 = 2;

pub const DRAIN_ROWS_STEP_NEXT: i32 = 3;

pub const DRAIN_NEED_BYTES: i32 = 4;

pub const DRAIN_RANGE_ROWS: i32 = 5;

pub const DRAIN_RANGE_ROWS_STEP_NEXT: i32 = 6;

pub const DRAIN_RANGE_B1: i32 = 7;

pub const DRAIN_RANGE_B1_STEP_NEXT: i32 = 8;

pub const DRAIN_STALE: i32 = 9;

pub const DRAIN_ROWS_CLEAN_DONE: i32 = 10;

#[inline]
pub fn copy_bytes_exact(dst: &mut [u8], src: &[u8]) {
    if dst.len() == src.len() && !dst.is_empty() {
        let _ = copy_into(dst, src);
    }
}
