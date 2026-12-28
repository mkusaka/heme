use crate::threads::translated::*;

/// `WaitLine` layout (`8 B`, 8-byte aligned circular `tail` pointer; guarded by an external lock).
/// Usable inline footprint with `tail` at `+0` and a `4 B` lock at `+8` is `12 B` (not an array
/// stride; independently aligned records require `16 B` stride).
pub const WAIT_LINE_BYTES: u64 = 8;

pub const WAIT_LINE_TAIL: u64 = 0;

pub const WAIT_LINE_LOCKED_BYTES: u64 = 12;

pub(crate) const WAIT_LINE_ALIGN_MASK: u64 = 7;

/// `WaitArm` layout (`32 B`, contiguous at `round_a + 32 + 32 * index`, up to `1024` arms).
pub const WAIT_ARM_BYTES: u64 = 32;

pub const WAIT_ARM_PREV: u64 = 0;

pub const WAIT_ARM_NEXT: u64 = 8;

/// Owning `line_a` (with [[WAIT_ARM_DETACHED_BIT]] after a bulk detach), or `0`.
pub const WAIT_ARM_LINE: u64 = 16;

/// Packed metadata word: `(gen << 12) | (kind << 10) | index`.
pub const WAIT_ARM_META: u64 = 24;

/// Bit `62` set in [[WAIT_ARM_LINE]] by [[wait_line_take_all_pinned]] only *after* pinning live
/// rounds and writing final links. Observing this bit via [[wait_arm_is_detached]] (`Acquire`) is
/// the *only* condition permitting an owner to skip the source lock on unregister (observing
/// `WAIT_ARM_LINE == 0` after [[wait_line_pop_front]] does *not*, because the popper may still be
/// pinning the arm under the lock).
pub const WAIT_ARM_DETACHED_BIT: u64 = 0x4000_0000_0000_0000;

/// Maximum contiguous arms per `WaitRound` (10-bit arm index `0..1023`).
pub const WAIT_ROUND_MAX_ARMS: u32 = 1024;

pub(crate) const WAIT_ARM_INDEX_MASK: u64 = 0x3FF;

pub(crate) const WAIT_ARM_KIND_SHIFT: u64 = 10;

pub(crate) const WAIT_ARM_KIND_MASK: u64 = 0x3;

pub(crate) const WAIT_ARM_KIND_CLEAR: u64 = 0xFFFF_FFFF_FFFF_F3FF;

pub(crate) const WAIT_ARM_ID_MASK: u64 = 0xFFF;

pub(crate) const WAIT_ARM_GEN_SHIFT: u64 = 12;

/// `WaitArm` source categories stored in [[WAIT_ARM_META]].
pub const WAIT_ARM_SOURCE: u32 = 0;

pub const WAIT_ARM_CANCEL: u32 = 1;

pub const WAIT_ARM_TIMER: u32 = 2;

/// `WaitRound` layout (`32 B`, `32 B`-aligned on heap so no header or arm splits a cache line).
pub const WAIT_ROUND_BYTES: u64 = 32;

pub const WAIT_ROUND_ALIGN: u64 = 32;

pub const WAIT_ROUND_CTL: u64 = 0;

pub const WAIT_ROUND_CLAIM: u64 = 8;

pub const WAIT_ROUND_BELL: u64 = 12;

/// 8-byte-aligned opaque target (continuation frame or payload slot) plus low 3 metadata bits:
/// `bits 0..2` backend (`WAIT_BACKEND_*`), `bit 2` heap-owned flag ([[wait_round_alloc]]).
pub const WAIT_ROUND_TARGET: u64 = 16;

pub const WAIT_ROUND_DEADLINE: u64 = 24;

pub(crate) const WAIT_TARGET_BACKEND_MASK: u64 = 3;

pub(crate) const WAIT_TARGET_HEAP_OWNED: u64 = 4;

pub(crate) const WAIT_TARGET_META_MASK: u64 = 7;

pub(crate) const WAIT_TARGET_ADDR_MASK: u64 = 0xFFFF_FFFF_FFFF_FFF8;

/// `WaitRound.ctl` states (`bits 0..3`).
pub const WAIT_STATE_ARMING: u64 = 0;

pub const WAIT_STATE_PARKING: u64 = 1;

pub const WAIT_STATE_PARKED: u64 = 2;

pub const WAIT_STATE_READY: u64 = 3;

pub const WAIT_STATE_RUNNING: u64 = 4;

pub const WAIT_STATE_RETIRING: u64 = 5;

pub const WAIT_STATE_IDLE: u64 = 6;

/// Final pin holder claimed the retire wake (`firing_ref == 1`), is waking `bell`, and will drop
/// `firing_ref` to `0` as its final access to the round.
pub const WAIT_STATE_DRAINING: u64 = 7;

/// `WaitRound.ctl` flags (`bits 3..8`).
/// Cancellation request latched on this generation (not a terminal claim until arbitrated).
pub const WAIT_FLAG_CANCELLED: u64 = 8;

/// Exclusive claimant finished moving its payload and published it.
pub const WAIT_FLAG_PUBLISHED: u64 = 16;

/// Round or exclusive claim was aborted; callers must not consume an unpublished payload.
pub const WAIT_FLAG_ABORTED: u64 = 32;

/// Owner registered to sleep on `bell` waiting for [[WAIT_FLAG_PUBLISHED]] (cleared on publish).
pub const WAIT_FLAG_PUB_WAIT: u64 = 64;

/// Owner registered to sleep on `bell` waiting for `firing_ref == 0` in [[wait_round_retire]].
pub const WAIT_FLAG_RETIRE_WAIT: u64 = 128;

/// `WaitRound.ctl` firing-pin refcount (`bits 8..20`, max `4095`) and generation (`bits 20..64`).
pub const WAIT_FIRING_REF_MAX: u64 = 4095;

/// Maximum `firing_ref` pins handed to non-cancel wakes/claims; slot `4095` stays reserved for the
/// single `WAIT_FLAG_CANCELLED` `0 -> 1` transition per generation so cancellation cannot lose its
/// wake under saturation.
pub const WAIT_WAKE_REF_CAP: u64 = 4094;

pub const WAIT_GEN_SHIFT: u64 = 20;

pub const WAIT_GEN_MAX: u64 = 0xFFF_FFFF_FFFF;

pub(crate) const WAIT_STATE_MASK: u64 = 0x7;

pub(crate) const WAIT_STATE_CLEAR: u64 = 0xFFFF_FFFF_FFFF_FFF8;

pub(crate) const WAIT_FLAGS_MASK: u64 = 0xF8;

pub(crate) const WAIT_CTL_CLEAR_PUB_WAIT: u64 = 0xFFFF_FFFF_FFFF_FFBF;

pub(crate) const WAIT_CTL_CLEAR_RETIRE_WAIT: u64 = 0xFFFF_FFFF_FFFF_FF7F;

pub(crate) const WAIT_CTL_CLEAR_WAITERS: u64 = 0xFFFF_FFFF_FFFF_FF3F;

pub(crate) const WAIT_REF_SHIFT: u64 = 8;

pub(crate) const WAIT_REF_MASK: u64 = 0xFFF;

pub(crate) const WAIT_FIRING_REF_ONE: u64 = 256;

/// Reserved `WaitRound.claim` tags (even numbers; caller source tags start at [[WAIT_CLAIM_FIRST]]).
pub const WAIT_CLAIM_NONE: u32 = 0;

pub const WAIT_CLAIM_TIMEOUT: u32 = 2;

pub const WAIT_CLAIM_CANCEL: u32 = 4;

pub const WAIT_CLAIM_POISONED: u32 = 6;

pub const WAIT_CLAIM_ABORTED: u32 = 8;

pub const WAIT_CLAIM_FIRST: u32 = 16;

/// Execution backends stored in the low 2 bits of [[WAIT_ROUND_TARGET]].
/// - `NATIVE`: parks via [[wait_round_park_native]] on `bell`; [[wait_notify]] wakes `bell` on
///   `PARKED`/`PARKING` and returns `bool`.
/// - `DET`: deterministic simulated waiter (no native `bell` wake on `PARKED -> READY`); the
///   scheduler drives parking via [[wait_round_begin_park_coop]] / [[wait_round_commit_park_coop]]
///   and checks [[wait_notify]]'s `bool` return value to re-enqueue.
/// - `CONT`: stackless continuation frame (no native `bell` wake on `PARKED -> READY`); callers
///   must use [[wait_notify_resume]] / [[wait_arm_fire_detached_chain_with]] and enqueue via the
///   returned pinned linear [[ResumeToken]].
pub const WAIT_BACKEND_NATIVE: u32 = 0;

pub const WAIT_BACKEND_DET: u32 = 1;

pub const WAIT_BACKEND_CONT: u32 = 2;

/// Sentinel `deadline_ns` representing an untimed wait (no clock read on park).
pub const WAIT_DEADLINE_NONE: u64 = 0xFFFF_FFFF_FFFF_FFFF;

/// Largest representable finite deadline (`WAIT_DEADLINE_NONE - 1`).
pub const WAIT_DEADLINE_MAX_FINITE: u64 = 0xFFFF_FFFF_FFFF_FFFE;

pub(crate) const WAIT_DRAIN_SPINS: u32 = if cfg!(loom) { 0 } else { 64 };

pub(crate) const WAIT_DRAINING_SPINS: u32 = if cfg!(loom) { 0 } else { 16 };

pub(crate) const WAIT_DRAINING_YIELDS: u32 = if cfg!(loom) { 0 } else { 32 };

/// Bounded fallback slice used only when the final pin holder is preempted between `wake_one_u32`
/// and its final `fetch_sub` in [[WAIT_STATE_DRAINING]], preventing indefinite spinning.
pub(crate) const WAIT_DRAIN_FALLBACK_NS: u64 = 50_000;

/// Outcome returned by [[wait_round_park_native]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitParkStatus {
    /// Wake notification or published exclusive claim arrived. When mixing notify-only wakes and
    /// exclusive claims on the same round, treat `Woken` as a retry indication: re-read
    /// [[wait_round_claim]] and confirm [[wait_round_wait_published]] before reading a payload.
    Woken,
    Cancelled,
    TimedOut,
    Aborted,
}
rt::shown_piece!(WaitParkStatus);
impl std::fmt::Display for WaitParkStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WaitParkStatus::Woken => f.write_str("WaitParkStatus.Woken"),
            WaitParkStatus::Cancelled => f.write_str("WaitParkStatus.Cancelled"),
            WaitParkStatus::TimedOut => f.write_str("WaitParkStatus.TimedOut"),
            WaitParkStatus::Aborted => f.write_str("WaitParkStatus.Aborted"),
        }
    }
}

/// Linear wakeup capability (`16 B`) pinning `firing_ref` on `round_a` until consumed by
/// [[wait_notify]], [[wait_notify_resume]], or [[wait_pin_abort]]. Acquired under the source lock
/// and consumed after payload move and unlock in a region free of recoverable `_longjmp` traps.
#[derive(Debug)]
pub struct FirePin {
    pub(crate) round_a: Round,
    pub(crate) tag: u32,
    pub(crate) exclusive: bool,
}

/// One-shot linear capability (`16 B`) authorizing a continuation scheduler to enqueue a
/// [[WAIT_BACKEND_CONT]] round's target exactly once after its `PARKED -> READY` transition.
/// Retains the round's `firing_ref` pin (preventing retirement, reset, or destruction while in
/// transit) until the scheduler calls [[resume_token_consume]] after enqueuing the target.
#[derive(Debug)]
pub struct ResumeToken {
    pub(crate) round_a: Round,
    pub(crate) target: u64,
}

/// Returns the round address held by `pin` (valid until consumed).
#[inline]
pub fn fire_pin_round(pin: &FirePin) -> Round {
    pin.round_a
}

/// Returns the tag carried by `pin`: [[WAIT_CLAIM_NONE]] (`0`) for notify-only wakes,
/// [[WAIT_CLAIM_CANCEL]] (`4`, with `exclusive == false`) for cancellation pins, or a caller tag
/// `>= WAIT_CLAIM_FIRST` (with `exclusive == true`) for exclusive claim pins.
#[inline]
pub fn fire_pin_tag(pin: &FirePin) -> u32 {
    pin.tag
}

/// Returns `true` iff `pin` holds an exclusive claim that publishes [[WAIT_FLAG_PUBLISHED]].
#[inline]
pub fn fire_pin_is_exclusive(pin: &FirePin) -> bool {
    pin.exclusive
}

/// Returns the 8-byte-aligned target address (payload slot or frame) of the round pinned by `pin`.
/// Across recoverable `@export` boundaries, callers must ensure this target lives in heap-pinned
/// storage retained until `firing_ref == 0`, not on an unwindable stack frame.
#[inline]
pub fn fire_pin_target(pin: &FirePin) -> u64 {
    wait_round_target(pin.round_a)
}

/// Returns the round address pinned by `tok` (valid until [[resume_token_consume]]).
#[inline]
pub fn resume_token_round(tok: &ResumeToken) -> Round {
    tok.round_a
}

/// Returns the continuation target to enqueue (valid until [[resume_token_consume]]).
#[inline]
pub fn resume_token_target(tok: &ResumeToken) -> u64 {
    tok.target
}

/// Releases the `firing_ref` pin retained by `tok` after the scheduler has enqueued `target` and
/// established its own ownership lease over the frame.
#[inline]
pub fn resume_token_consume(tok: ResumeToken) {
    let ResumeToken { round_a, target: _ } = tok;
    wait_round_unpin(round_a);
}

/// Extracts the 3-bit lifecycle state from a packed `ctl` word.
#[inline(always)]
pub fn wait_ctl_state(ctl: u64) -> u64 {
    ctl & WAIT_STATE_MASK
}

/// Extracts the 12-bit `firing_ref` count from a packed `ctl` word.
#[inline(always)]
pub fn wait_ctl_refs(ctl: u64) -> u64 {
    (ctl >> WAIT_REF_SHIFT) & WAIT_REF_MASK
}

/// Extracts the 44-bit monotonic `wait_gen` from a packed `ctl` word.
#[inline(always)]
pub fn wait_ctl_gen(ctl: u64) -> u64 {
    ctl >> WAIT_GEN_SHIFT
}

/// Packs `state`, `flags`, `refs`, and `gen` into a `WaitRound.ctl` word.
#[inline(always)]
pub fn wait_ctl_pack(state: u64, flags: u64, refs: u64, gen_: u64) -> u64 {
    if state > WAIT_STATE_DRAINING || refs > WAIT_FIRING_REF_MAX || gen_ == 0 || gen_ > WAIT_GEN_MAX
    {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    (gen_ << WAIT_GEN_SHIFT) | (refs << WAIT_REF_SHIFT) | (flags & WAIT_FLAGS_MASK) | state
}

/// Advances a non-repeating 44-bit generation (`0 -> 1`, trapping fatally at [[WAIT_GEN_MAX]]).
/// Long-lived callers should replace the round before [[wait_round_gen]] reaches [[WAIT_GEN_MAX]].
#[inline]
pub fn wait_gen_next(gen_: u64) -> u64 {
    if gen_ >= WAIT_GEN_MAX {
        os::trap(TRAP_INTEGER_OVERFLOW | TRAP_FLAG_FATAL, 0);
    }
    gen_ + 1
}

/// Converts a relative duration `dur_ns` from `now_ns` into a finite deadline strictly below
/// [[WAIT_DEADLINE_NONE]], so saturating arithmetic never turns a timed wait into untimed.
#[inline]
#[allow(clippy::absurd_extreme_comparisons)]
pub fn wait_deadline_from(now_ns: u64, dur_ns: u64) -> u64 {
    let sum: u64 = add_sat_u64(now_ns, dur_ns);
    if sum >= WAIT_DEADLINE_NONE {
        WAIT_DEADLINE_MAX_FINITE
    } else {
        sum
    }
}

/// Returns the earlier of two deadlines (where [[WAIT_DEADLINE_NONE]] is infinity).
#[inline]
pub fn wait_deadline_min(a: u64, b: u64) -> u64 {
    if a < b { a } else { b }
}

/// Computes remaining nanoseconds for finite native deadline `dl` at `now_ns`. Returns `0` when
/// `now_ns == 0` (unavailable native monotonic clock) or `now_ns >= dl`, failing closed.
#[inline]
pub fn wait_initial_rem_ns(dl: u64, now_ns: u64) -> u64 {
    if now_ns == 0 || now_ns >= dl {
        0
    } else {
        dl - now_ns
    }
}

/// Returns the contiguous byte size (`32 + 32 * arm_count`) for a `WaitRound` and its arms.
#[inline]
pub fn wait_round_size_bytes(arm_count: u32) -> u64 {
    if arm_count > WAIT_ROUND_MAX_ARMS {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    WAIT_ROUND_BYTES + arm_count as u64 * WAIT_ARM_BYTES
}

#[inline(always)]
pub(crate) fn wl_bump_bell(round_a: Round) -> u32 {
    round_a.bell().fetch_add(1, rt::sync::Ordering::SeqCst)
}

/// Whether `line_a` is a valid wait-line address (non-zero, not detached-tagged, and aligned).
/// Under the BIR VM (`std.perf.steps() != 0`), `atomic_addr` on a `ScopeCell`/`Atomic` returns a
/// consecutive synthetic handle rather than an 8-byte-aligned native byte pointer.
#[inline(always)]
pub(crate) fn wl_line_valid(line_a: Line) -> bool {
    !line_a.is_none()
        && (line_a.addr() & WAIT_ARM_DETACHED_BIT) == 0
        && (os::steps() != 0 || (line_a.addr() & WAIT_LINE_ALIGN_MASK) == 0)
}

#[inline(always)]
pub(crate) fn wl_check_line(line_a: Line) {
    if !wl_line_valid(line_a) {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
}

#[inline(always)]
pub(crate) fn wl_arm_meta_pack(gen_: u64, kind: u32, index: u32) -> u64 {
    if index >= WAIT_ROUND_MAX_ARMS || kind > WAIT_ARM_TIMER || gen_ == 0 || gen_ > WAIT_GEN_MAX {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    (gen_ << WAIT_ARM_GEN_SHIFT) | ((kind as u64) << WAIT_ARM_KIND_SHIFT) | index as u64
}

#[inline(always)]
pub(crate) fn wl_round_from_arm_meta(arm_a: Arm, meta: u64) -> Round {
    let off: u64 = WAIT_ROUND_BYTES + (meta & WAIT_ARM_INDEX_MASK) * WAIT_ARM_BYTES;
    if arm_a.addr() <= off {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    // SAFETY: `off` comes from the index in the arm itself, so this is the head of the same allocation.
    unsafe { arm_a.minus(off) }
}

#[inline(always)]
pub(crate) fn wl_target_pack(target: u64, backend: u32, heap_owned: bool) -> u64 {
    if (target & WAIT_TARGET_META_MASK) != 0 || backend > WAIT_BACKEND_CONT {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    target
        | backend as u64
        | (if heap_owned {
            WAIT_TARGET_HEAP_OWNED
        } else {
            0
        })
}

#[inline(always)]
pub(crate) fn wl_is_cont(raw_target: u64) -> bool {
    (raw_target & WAIT_TARGET_BACKEND_MASK) == WAIT_BACKEND_CONT as u64
}

#[inline(always)]
pub(crate) fn wl_is_native(raw_target: u64) -> bool {
    (raw_target & WAIT_TARGET_BACKEND_MASK) == WAIT_BACKEND_NATIVE as u64
}

/// Initializes an empty `WaitLine` (`8 B`, 8-byte aligned) at `line_a`.
#[inline]
pub fn wait_line_init(line_a: Line) {
    wl_check_line(line_a);
    line_a.tail().store(Arm::NONE, rt::sync::Ordering::Relaxed);
}

/// Returns `true` when `line_a` has no linked arms (caller holds the owning primitive's lock).
#[inline]
pub fn wait_line_is_empty(line_a: Line) -> bool {
    line_a.tail().load(rt::sync::Ordering::Relaxed).is_none()
}

/// Returns the newest (tail) arm of `line_a`, or `0` if empty (caller holds the owning lock).
#[inline]
pub fn wait_line_tail(line_a: Line) -> Arm {
    line_a.tail().load(rt::sync::Ordering::Relaxed)
}

/// Returns the oldest (head) arm of `line_a`, or `0` if empty (caller holds the owning lock).
#[inline]
pub fn wait_line_head(line_a: Line) -> Arm {
    let tail: Arm = wait_line_tail(line_a);
    if tail.is_none() {
        Arm::NONE
    } else {
        tail.next().load(rt::sync::Ordering::Relaxed)
    }
}

/// Returns the arm after `arm_a` on circular `line_a`, or `0` if `arm_a` is the tail (or `0`).
/// Caller holds `line_a`'s lock.
#[inline]
pub fn wait_line_next(line_a: Line, arm_a: Arm) -> Arm {
    if arm_a.is_none() || arm_a == wait_line_tail(line_a) {
        Arm::NONE
    } else {
        arm_a.next().load(rt::sync::Ordering::Relaxed)
    }
}

/// Extracts the 0-based contiguous slot index (`0..1023`) from `arm_a`.
#[inline(always)]
pub fn wait_arm_index(arm_a: Arm) -> u32 {
    (arm_a.meta().load(rt::sync::Ordering::Relaxed) & WAIT_ARM_INDEX_MASK) as u32
}

/// Extracts the `WAIT_ARM_*` source category from `arm_a`.
#[inline(always)]
pub fn wait_arm_kind(arm_a: Arm) -> u32 {
    ((arm_a.meta().load(rt::sync::Ordering::Relaxed) >> WAIT_ARM_KIND_SHIFT) & WAIT_ARM_KIND_MASK)
        as u32
}

/// Extracts the packed wait generation from `arm_a`.
#[inline(always)]
pub fn wait_arm_gen(arm_a: Arm) -> u64 {
    arm_a.meta().load(rt::sync::Ordering::Relaxed) >> WAIT_ARM_GEN_SHIFT
}

/// Computes the owning `WaitRound` address for contiguous `arm_a` in `O(1)`.
#[inline(always)]
pub fn wait_arm_round(arm_a: Arm) -> Round {
    wl_round_from_arm_meta(arm_a, arm_a.meta().load(rt::sync::Ordering::Relaxed))
}

/// Initializes a contiguous `WaitArm` slot at `arm_a` in the unlinked state.
/// Never reinitialize an arm while [[WAIT_ARM_DETACHED_BIT]] is live: a detached chain may still
/// own its links. Reuse is safe only after [[wait_round_retire]] returns (`firing_ref == 0` and
/// `state == IDLE`). [[wait_round_reset]] clears the marker on trailing arms.
///
/// # Safety
/// `arm_a` is arm `index` of its round, and no line holds it.
#[inline]
pub unsafe fn wait_arm_init(arm_a: Arm, gen_: u64, index: u32, kind: u32) {
    let meta: u64 = wl_arm_meta_pack(gen_, kind, index);
    arm_a.prev().store(Arm::NONE, rt::sync::Ordering::Relaxed);
    arm_a.next().store(Arm::NONE, rt::sync::Ordering::Relaxed);
    arm_a.line().store(0, rt::sync::Ordering::Relaxed);
    arm_a.meta().store(meta, rt::sync::Ordering::Relaxed);
}

/// Updates the category (`WAIT_ARM_SOURCE`, `WAIT_ARM_CANCEL`, `WAIT_ARM_TIMER`) of an already
/// initialized, unlinked arm before enrolling it.
pub fn wait_arm_set_kind(arm_a: Arm, kind: u32) {
    let raw: u64 = arm_a.line().load(rt::sync::Ordering::Acquire);
    if raw != 0 || kind > WAIT_ARM_TIMER {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    let meta_a = arm_a.meta();
    let cur: u64 = meta_a.load(rt::sync::Ordering::Relaxed);
    let next: u64 = (cur & WAIT_ARM_KIND_CLEAR) | ((kind as u64) << WAIT_ARM_KIND_SHIFT);
    meta_a.store(next, rt::sync::Ordering::Relaxed);
}

/// Returns `true` if `arm_a` is currently linked onto a line (not `0` and not marked detached).
/// Do *not* skip acquiring the source lock on `false` unless [[wait_arm_is_detached]] is `true`.
#[inline]
pub fn wait_arm_is_linked(arm_a: Arm) -> bool {
    let raw: u64 = arm_a.line().load(rt::sync::Ordering::Acquire);
    raw != 0 && (raw & WAIT_ARM_DETACHED_BIT) == 0
}

/// Returns `true` if [[wait_line_take_all_pinned]] marked `arm_a` detached (`Acquire`), allowing
/// the owner to skip the source lock on unregister before calling [[wait_round_retire]].
#[inline]
pub fn wait_arm_is_detached(arm_a: Arm) -> bool {
    (arm_a.line().load(rt::sync::Ordering::Acquire) & WAIT_ARM_DETACHED_BIT) != 0
}

/// Traps fatally unless `arm_a` is 8-byte aligned, unlinked (not marked detached), and its packed
/// `gen` matches its contiguous owning `WaitRound`'s current generation.
pub fn wait_arm_check_ready(arm_a: Arm) {
    if arm_a.is_none() || (arm_a.addr() & WAIT_TARGET_META_MASK) != 0 {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    let raw: u64 = arm_a.line().load(rt::sync::Ordering::Acquire);
    let meta: u64 = arm_a.meta().load(rt::sync::Ordering::Relaxed);
    let gen_: u64 = meta >> WAIT_ARM_GEN_SHIFT;
    let round_a: Round = wl_round_from_arm_meta(arm_a, meta);
    if raw != 0 || gen_ == 0 || gen_ != wait_round_gen(round_a) {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
}

/// Appends an unlinked `arm_a` to the tail of circular 8-byte-aligned `line_a` (FIFO order).
/// Caller holds the source lock. Traps fatally if `line_a` is misaligned or `arm_a` is not ready.
pub fn wait_line_push_back(line_a: Line, arm_a: Arm) {
    wait_arm_check_ready(arm_a);
    wl_check_line(line_a);
    let tail_a = line_a.tail();
    let tail: Arm = tail_a.load(rt::sync::Ordering::Relaxed);
    if tail.is_none() {
        arm_a.prev().store(arm_a, rt::sync::Ordering::Relaxed);
        arm_a.next().store(arm_a, rt::sync::Ordering::Relaxed);
    } else {
        let head: Arm = tail.next().load(rt::sync::Ordering::Relaxed);
        arm_a.prev().store(tail, rt::sync::Ordering::Relaxed);
        arm_a.next().store(head, rt::sync::Ordering::Relaxed);
        head.prev().store(arm_a, rt::sync::Ordering::Relaxed);
        tail.next().store(arm_a, rt::sync::Ordering::Relaxed);
    }
    arm_a
        .line()
        .store(line_a.addr(), rt::sync::Ordering::Release);
    tail_a.store(arm_a, rt::sync::Ordering::Relaxed);
}

/// Removes `arm_a` from `line_a` if it is currently linked there. Idempotent in O(1); returns
/// `true` iff `arm_a` was unlinked. Caller holds `line_a`'s lock (unless [[wait_arm_is_detached]]
/// already returned `true`).
pub fn wait_line_unlink(line_a: Line, arm_a: Arm) -> bool {
    if !wl_line_valid(line_a) {
        return false;
    }
    let cur_line: u64 = arm_a.line().load(rt::sync::Ordering::Acquire);
    if cur_line != line_a.addr() {
        return false;
    }
    let prev: Arm = arm_a.prev().load(rt::sync::Ordering::Relaxed);
    let next: Arm = arm_a.next().load(rt::sync::Ordering::Relaxed);
    let tail_a = line_a.tail();
    if next == arm_a {
        tail_a.store(Arm::NONE, rt::sync::Ordering::Relaxed);
    } else {
        next.prev().store(prev, rt::sync::Ordering::Relaxed);
        prev.next().store(next, rt::sync::Ordering::Relaxed);
        if tail_a.load(rt::sync::Ordering::Relaxed) == arm_a {
            tail_a.store(prev, rt::sync::Ordering::Relaxed);
        }
    }
    arm_a.prev().store(Arm::NONE, rt::sync::Ordering::Relaxed);
    arm_a.next().store(Arm::NONE, rt::sync::Ordering::Relaxed);
    arm_a.line().store(0, rt::sync::Ordering::Release);
    true
}

/// Pops and returns the oldest (head) arm of `line_a`, or `0` if empty. Caller holds `line_a`'s
/// lock and must pin the returned arm (if firing it) *before* releasing the lock.
#[inline]
pub fn wait_line_pop_front(line_a: Line) -> Arm {
    let head: Arm = wait_line_head(line_a);
    if !head.is_none() {
        let _ = wait_line_unlink(line_a, head);
    }
    head
}

/// Under the source lock, detaches every arm from `line_a`, pins each live round (latching
/// [[WAIT_FLAG_CANCELLED]] when `is_cancel` is `true`), and prepends pinned arms in reverse FIFO
/// order onto the singly-linked `0`-terminated chain `acc`. Consume the returned head once after
/// unlock with [[wait_arm_fire_detached_chain]] or [[wait_arm_fire_detached_chain_with]].
/// [[WAIT_ARM_DETACHED_BIT]] is published with `Release` only after pinning and writing final links.
pub fn wait_line_take_all_pinned(line_a: Line, is_cancel: bool, acc: Arm) -> Arm {
    wl_check_line(line_a);
    let tail_a = line_a.tail();
    let tail: Arm = tail_a.load(rt::sync::Ordering::Relaxed);
    if tail.is_none() {
        return acc;
    }
    let head: Arm = tail.next().load(rt::sync::Ordering::Relaxed);
    // Break the circular ring at `tail` before clearing `line_a` and walking to `0`.
    tail.next().store(Arm::NONE, rt::sync::Ordering::Relaxed);
    tail_a.store(Arm::NONE, rt::sync::Ordering::Relaxed);
    let detached_tag: u64 = line_a.addr() | WAIT_ARM_DETACHED_BIT;
    {
        let (mut cur, mut out): (Arm, Arm) = (head, acc);
        loop {
            if cur.is_none() {
                break out;
            }
            let next: Arm = cur.next().load(rt::sync::Ordering::Relaxed);
            cur.prev().store(Arm::NONE, rt::sync::Ordering::Relaxed);
            let pinned: bool = if is_cancel {
                wait_arm_pin_cancel_locked(cur)
            } else {
                wait_arm_pin_wake_locked(cur)
            };
            cur.next().store(
                if pinned { out } else { Arm::NONE },
                rt::sync::Ordering::Relaxed,
            );
            cur.line().store(detached_tag, rt::sync::Ordering::Release);
            {
                (cur, out) = (next, if pinned { cur } else { out });
                continue;
            };
        }
    }
}

/// Initializes a `WaitRound` and `arm_count` contiguous trailing `WaitArm` slots in-place at
/// `round_a` (zero heap allocation, `ARMING` state). `round_a` and `target` must be 8-byte aligned
/// (prefer [[WAIT_ROUND_ALIGN]] = `32 B` for `round_a`). The buffer must be at least
/// `wait_round_size_bytes(arm_count)` bytes.
///
/// # Safety
/// `round_a` has room for the round and `arm_count` arms, and nobody else uses that memory yet.
pub unsafe fn wait_round_init_at(
    round_a: Round,
    arm_count: u32,
    backend: u32,
    target: u64,
    gen_: u64,
    deadline_ns: u64,
) {
    if round_a.is_none()
        || (round_a.addr() & WAIT_TARGET_META_MASK) != 0
        || arm_count > WAIT_ROUND_MAX_ARMS
    {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    let ctl: u64 = wait_ctl_pack(WAIT_STATE_ARMING, 0, 0, gen_);
    let packed_target: u64 = wl_target_pack(target, backend, false);
    round_a.ctl().store(ctl, rt::sync::Ordering::Relaxed);
    round_a
        .claim()
        .store(WAIT_CLAIM_NONE, rt::sync::Ordering::Relaxed);
    round_a.bell().store(0, rt::sync::Ordering::Relaxed);
    round_a
        .target()
        .store(packed_target, rt::sync::Ordering::Relaxed);
    round_a
        .deadline()
        .store(deadline_ns, rt::sync::Ordering::Relaxed);
    {
        let mut i: u32 = 0;
        loop {
            if i == arm_count {
                break;
            }
            // SAFETY: arm `i` was just taken by its index, and no line holds an arm of a round that is not ready yet. And the caller of this function answers for the index: it is one of the arms that this round was made with.
            unsafe {
                wait_arm_init(
                    round_a.plus(WAIT_ROUND_BYTES + i as u64 * WAIT_ARM_BYTES),
                    gen_,
                    i,
                    WAIT_ARM_SOURCE,
                )
            };
            {
                i = i + 1;
                continue;
            };
        }
    }
    round_a.ctl().store(ctl, rt::sync::Ordering::Release);
}

/// Allocates a single 32-byte-aligned heap block holding one `WaitRound` plus `arm_count` trailing
/// contiguous `WaitArm` slots (`32 + 32 * arm_count` bytes, `ARMING`, `gen = 1`). Returns `0` on
/// OOM or when `arm_count > WAIT_ROUND_MAX_ARMS`. Across recoverable `@export` boundaries, any
/// exclusive-claim `target` must likewise reside in heap-pinned storage kept alive until
/// `firing_ref == 0`.
pub fn wait_round_alloc(arm_count: u32, backend: u32, target: u64, deadline_ns: u64) -> Round {
    if arm_count > WAIT_ROUND_MAX_ARMS {
        return Round::NONE;
    }
    let packed_target: u64 = wl_target_pack(target, backend, true);
    let total: u64 = WAIT_ROUND_BYTES + arm_count as u64 * WAIT_ARM_BYTES;
    // SAFETY: the allocation is as large as the round and its arms, or it is 0.
    let round_a: Round = unsafe { Round::at(os::alloc(total, WAIT_ROUND_ALIGN)) };
    if round_a.is_none() {
        return Round::NONE;
    }
    // SAFETY: the memory above has that size, and nobody else knows it yet.
    unsafe { wait_round_init_at(round_a, arm_count, backend, target, 1, deadline_ns) };
    round_a
        .target()
        .store(packed_target, rt::sync::Ordering::Release);
    round_a
}

/// Returns the address of contiguous trailing arm `index` in `round_a` (traps if `>= 1024`).
/// The `32 B` header omits `arm_count`; callers must keep `index` within the allocated count.
///
/// # Safety
/// `index` is less than the number of arms that `round_a` was made with.
#[inline]
pub unsafe fn wait_round_arm_at(round_a: Round, index: u32) -> Arm {
    if index >= WAIT_ROUND_MAX_ARMS {
        os::trap(TRAP_BOUNDS_CHECK | TRAP_FLAG_FATAL, 0);
    }
    // SAFETY: the caller of this function answers for the index: it is one of the arms that this round was made with.
    unsafe { round_a.plus(WAIT_ROUND_BYTES + index as u64 * WAIT_ARM_BYTES) }
}

/// Re-arms an `IDLE` `WaitRound` and its `arm_count` trailing arms under the next monotonic
/// generation without reallocating (preserving each arm's `kind` and the round's backend/ownership
/// bits). `arm_count` must equal the exact count originally allocated or initialized. Traps
/// fatally if `round_a` is not `IDLE`, still has live pins, or still has a linked arm.
///
/// # Safety
/// `arm_count` is the number of arms that `round_a` was made with.
pub unsafe fn wait_round_reset(
    round_a: Round,
    arm_count: u32,
    target: u64,
    deadline_ns: u64,
) -> u64 {
    if arm_count > WAIT_ROUND_MAX_ARMS || (target & WAIT_TARGET_META_MASK) != 0 {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    let ctl_a = round_a.ctl();
    let cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
    if wait_ctl_state(cur) != WAIT_STATE_IDLE || wait_ctl_refs(cur) != 0 {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    let next_gen: u64 = wait_gen_next(wait_ctl_gen(cur));
    let target_a = round_a.target();
    let meta_bits: u64 = target_a.load(rt::sync::Ordering::Relaxed) & WAIT_TARGET_META_MASK;
    round_a
        .claim()
        .store(WAIT_CLAIM_NONE, rt::sync::Ordering::Relaxed);
    target_a.store(target | meta_bits, rt::sync::Ordering::Relaxed);
    round_a
        .deadline()
        .store(deadline_ns, rt::sync::Ordering::Relaxed);
    let gen_bits: u64 = next_gen << WAIT_ARM_GEN_SHIFT;
    {
        let mut i: u32 = 0;
        loop {
            if i == arm_count {
                break;
            }
            // SAFETY: the caller of this function answers for the index: it is one of the arms that this round was made with.
            let arm_a: Arm = unsafe { round_a.plus(WAIT_ROUND_BYTES + i as u64 * WAIT_ARM_BYTES) };
            let line: u64 = arm_a.line().load(rt::sync::Ordering::Relaxed);
            let meta: u64 = arm_a.meta().load(rt::sync::Ordering::Relaxed);
            if (line != 0 && (line & WAIT_ARM_DETACHED_BIT) == 0)
                || (meta & WAIT_ARM_INDEX_MASK) != i as u64
            {
                os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
            }
            arm_a.prev().store(Arm::NONE, rt::sync::Ordering::Relaxed);
            arm_a.next().store(Arm::NONE, rt::sync::Ordering::Relaxed);
            arm_a.line().store(0, rt::sync::Ordering::Relaxed);
            arm_a.meta().store(
                gen_bits | (meta & WAIT_ARM_ID_MASK),
                rt::sync::Ordering::Relaxed,
            );
            {
                i = i + 1;
                continue;
            };
        }
    }
    ctl_a.store(
        wait_ctl_pack(WAIT_STATE_ARMING, 0, 0, next_gen),
        rt::sync::Ordering::Release,
    );
    next_gen
}

/// Frees a `WaitRound` returned by [[wait_round_alloc]]. Traps fatally unless it is heap-owned,
/// `IDLE`, and has `firing_ref == 0`.
///
/// # Safety
/// Nothing uses `round_a`, a copy of it, or one of its arms after this. No line holds one of its arms.
pub unsafe fn wait_round_free(round_a: Round) {
    if round_a.is_none() {
        return;
    }
    let raw_target: u64 = round_a.target().load(rt::sync::Ordering::Acquire);
    let cur: u64 = round_a.ctl().load(rt::sync::Ordering::Acquire);
    if (raw_target & WAIT_TARGET_HEAP_OWNED) == 0
        || wait_ctl_state(cur) != WAIT_STATE_IDLE
        || wait_ctl_refs(cur) != 0
    {
        os::trap(TRAP_USE_AFTER_FREE | TRAP_FLAG_FATAL, 0);
    }
    // SAFETY: the round came from `os::alloc` with this alignment, nobody holds a pin, and the caller answers for the rest.
    unsafe { os::free(round_a.addr(), WAIT_ROUND_ALIGN) };
}

/// Reads the unpacked 8-byte-aligned target address of `round_a`.
#[inline]
pub fn wait_round_target(round_a: Round) -> u64 {
    round_a.target().load(rt::sync::Ordering::Acquire) & WAIT_TARGET_ADDR_MASK
}

/// Reads the `WAIT_BACKEND_*` tag of `round_a`.
#[inline]
pub fn wait_round_backend(round_a: Round) -> u32 {
    (round_a.target().load(rt::sync::Ordering::Relaxed) & WAIT_TARGET_BACKEND_MASK) as u32
}

/// Reads the current `claim` tag (`Acquire`).
#[inline]
pub fn wait_round_claim(round_a: Round) -> u32 {
    round_a.claim().load(rt::sync::Ordering::Acquire)
}

/// Reads the current generation (`Acquire`).
#[inline]
pub fn wait_round_gen(round_a: Round) -> u64 {
    wait_ctl_gen(round_a.ctl().load(rt::sync::Ordering::Acquire))
}

/// Returns `true` if [[WAIT_FLAG_CANCELLED]] is latched on `round_a`.
#[inline]
pub fn wait_round_is_cancelled(round_a: Round) -> bool {
    (round_a.ctl().load(rt::sync::Ordering::Acquire) & WAIT_FLAG_CANCELLED) != 0
}

/// Returns `true` if [[WAIT_FLAG_PUBLISHED]] is latched on `round_a`.
#[inline]
pub fn wait_round_is_published(round_a: Round) -> bool {
    (round_a.ctl().load(rt::sync::Ordering::Acquire) & WAIT_FLAG_PUBLISHED) != 0
}

/// Returns `true` if [[WAIT_FLAG_ABORTED]] is latched on `round_a`.
#[inline]
pub fn wait_round_is_aborted(round_a: Round) -> bool {
    (round_a.ctl().load(rt::sync::Ordering::Acquire) & WAIT_FLAG_ABORTED) != 0
}

/// Reads the current `ctl` word (`Acquire`).
#[inline]
pub fn wait_round_ctl(round_a: Round) -> u64 {
    round_a.ctl().load(rt::sync::Ordering::Acquire)
}

/// Increments `firing_ref` when `round_a` matches `gen`, is active (not retiring/idle/draining/
/// aborted), and has headroom below [[WAIT_WAKE_REF_CAP]]. Caller keeps `round_a` alive.
pub(crate) fn wait_round_try_pin(round_a: Round, gen_: u64) -> bool {
    let ctl_a = round_a.ctl();
    {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            if wait_ctl_gen(cur) != gen_ {
                break false;
            }
            if wait_ctl_state(cur) >= WAIT_STATE_RETIRING || (cur & WAIT_FLAG_ABORTED) != 0 {
                break false;
            }
            if wait_ctl_refs(cur) >= WAIT_WAKE_REF_CAP {
                break false;
            }
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                cur + WAIT_FIRING_REF_ONE,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break true;
            }
            {
                cur = prev;
                continue;
            };
        }
    }
}

/// Completes a retire wake after transitioning `RETIRING -> DRAINING` while keeping
/// `firing_ref == 1`. The `fetch_sub` is the caller's final touch to `round_a`.
#[inline]
pub(crate) fn wl_finish_draining_wake(round_a: Round, ctl_a: &Atomic<u64>) {
    let _ = wl_bump_bell(round_a);
    os::wake_one(round_a.bell());
    let prev: u64 = ctl_a.fetch_sub(WAIT_FIRING_REF_ONE, rt::sync::Ordering::AcqRel);
    if wait_ctl_refs(prev) == 0 {
        os::trap(TRAP_USE_AFTER_FREE | TRAP_FLAG_FATAL, 0);
    }
}

/// Drops one `firing_ref` pin (`AcqRel`), performing the `RETIRING -> DRAINING` wake handshake if
/// this is the final pin and [[wait_round_retire]] registered [[WAIT_FLAG_RETIRE_WAIT]].
pub(crate) fn wait_round_unpin(round_a: Round) {
    let ctl_a = round_a.ctl();
    {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            let refs: u64 = wait_ctl_refs(cur);
            if refs == 0 {
                os::trap(TRAP_USE_AFTER_FREE | TRAP_FLAG_FATAL, 0);
            }
            if wait_ctl_state(cur) == WAIT_STATE_RETIRING
                && refs == 1
                && (cur & WAIT_FLAG_RETIRE_WAIT) != 0
            {
                let next: u64 =
                    ((cur & WAIT_STATE_CLEAR) & WAIT_CTL_CLEAR_RETIRE_WAIT) | WAIT_STATE_DRAINING;
                let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                    cur,
                    next,
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Acquire,
                );
                if !won {
                    {
                        cur = prev;
                        continue;
                    };
                }
                wl_finish_draining_wake(round_a, ctl_a);
                break;
            }
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                cur - WAIT_FIRING_REF_ONE,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break;
            }
            {
                cur = prev;
                continue;
            };
        }
    }
}

/// Exclusive claim: direct payload handoff (claim-first, move-once, publish-last).
///
/// Caller holds the source lock (keeping `arm_a`'s round alive). `tag` must be at least
/// [[WAIT_CLAIM_FIRST]]. On `.Some(pin)`, the caller is the sole winner and must move its already-
/// evaluated payload into [[fire_pin_target]], unlock, and consume `pin` with [[wait_notify]] or
/// [[wait_notify_resume]] without recoverably trapping (or call [[wait_pin_abort]] on unwind).
/// A late cancel cannot revoke this claim.
pub fn wait_arm_try_claim(arm_a: Arm, tag: u32) -> Option<FirePin> {
    if tag < WAIT_CLAIM_FIRST {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    let meta: u64 = arm_a.meta().load(rt::sync::Ordering::Relaxed);
    let round_a: Round = wl_round_from_arm_meta(arm_a, meta);
    if !wait_round_try_pin(round_a, meta >> WAIT_ARM_GEN_SHIFT) {
        return None;
    }
    let (_, won): (u32, bool) = round_a.claim().compare_exchange(
        WAIT_CLAIM_NONE,
        tag,
        rt::sync::Ordering::SeqCst,
        rt::sync::Ordering::Acquire,
    );
    if !won {
        wait_round_unpin(round_a);
        return None;
    }
    Some(FirePin {
        round_a,
        tag,
        exclusive: true,
    })
}

/// Notify-only: "look again", with no payload handoff.
///
/// Pin under the source lock (keeping `arm_a`'s round alive) and consume after unlock. If
/// cancellation, timeout, a losing select arm, or a partial grant leaves work available, unlink
/// the departing arm and forward via [[wait_line_relay_one_locked]] under the same lock.
pub fn wait_arm_try_wake(arm_a: Arm) -> Option<FirePin> {
    let meta: u64 = arm_a.meta().load(rt::sync::Ordering::Relaxed);
    let round_a: Round = wl_round_from_arm_meta(arm_a, meta);
    if !wait_round_try_pin(round_a, meta >> WAIT_ARM_GEN_SHIFT) {
        return None;
    }
    Some(FirePin {
        round_a,
        tag: WAIT_CLAIM_NONE,
        exclusive: false,
    })
}

/// Scans circular `line_a` from head to tail under the source lock without changing membership,
/// skipping arms that cannot take a wake pin (stale, retiring, or saturated). Consume the returned
/// pin with [[wait_notify]] or [[wait_notify_resume]] after unlock.
pub fn wait_line_relay_one_locked(line_a: Line) -> Option<FirePin> {
    let tail: Arm = wait_line_tail(line_a);
    if tail.is_none() {
        return None;
    }
    let head: Arm = tail.next().load(rt::sync::Ordering::Relaxed);
    {
        let mut cur: Arm = head;
        loop {
            match wait_arm_try_wake(cur) {
                Some(pin) => {
                    break Some(pin);
                }
                None => {
                    if cur == tail {
                        break None;
                    }
                    {
                        cur = cur.next().load(rt::sync::Ordering::Relaxed);
                        continue;
                    };
                }
            }
        }
    }
}

/// Pins an arm for a detached notify-only chain under the source lock (counted against
/// [[WAIT_WAKE_REF_CAP]]). Must be consumed by [[wait_arm_fire_detached_chain]] or
/// [[wait_arm_fire_detached_chain_with]].
pub(crate) fn wait_arm_pin_wake_locked(arm_a: Arm) -> bool {
    let meta: u64 = arm_a.meta().load(rt::sync::Ordering::Relaxed);
    wait_round_try_pin(
        wl_round_from_arm_meta(arm_a, meta),
        meta >> WAIT_ARM_GEN_SHIFT,
    )
}

/// Latches the cancellation-request bit [[WAIT_FLAG_CANCELLED]] on `round_a` without overwriting
/// an existing `claim`, and returns a non-exclusive `FirePin` tagged [[WAIT_CLAIM_CANCEL]]. The
/// first `0 -> 1` cancel transition per generation uses reserved slot [[WAIT_FIRING_REF_MAX]].
/// Caller must keep `round_a`'s storage alive (for example via a hub lock or external lease) across
/// this call; `gen` only rejects reuse of live storage.
pub fn wait_round_try_cancel(round_a: Round, gen_: u64) -> Option<FirePin> {
    if wait_round_try_pin_cancel(round_a, gen_) {
        Some(FirePin {
            round_a,
            tag: WAIT_CLAIM_CANCEL,
            exclusive: false,
        })
    } else {
        None
    }
}

pub(crate) fn wait_round_try_pin_cancel(round_a: Round, gen_: u64) -> bool {
    let ctl_a = round_a.ctl();
    {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            if wait_ctl_gen(cur) != gen_ {
                break false;
            }
            if wait_ctl_state(cur) >= WAIT_STATE_RETIRING || (cur & WAIT_FLAG_ABORTED) != 0 {
                break false;
            }
            let refs: u64 = wait_ctl_refs(cur);
            if (cur & WAIT_FLAG_CANCELLED) != 0 {
                if refs >= WAIT_WAKE_REF_CAP {
                    break false;
                }
            } else if refs >= WAIT_FIRING_REF_MAX {
                os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
            }
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                (cur | WAIT_FLAG_CANCELLED) + WAIT_FIRING_REF_ONE,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break true;
            }
            {
                cur = prev;
                continue;
            };
        }
    }
}

/// Latches [[WAIT_FLAG_CANCELLED]] and pins `arm_a`'s round under the cancel hub's lock.
/// Must be linked onto the chain consumed by [[wait_arm_fire_detached_chain]] or
/// [[wait_arm_fire_detached_chain_with]] after unlock.
pub(crate) fn wait_arm_pin_cancel_locked(arm_a: Arm) -> bool {
    let meta: u64 = arm_a.meta().load(rt::sync::Ordering::Relaxed);
    wait_round_try_pin_cancel(
        wl_round_from_arm_meta(arm_a, meta),
        meta >> WAIT_ARM_GEN_SHIFT,
    )
}

/// Consumes a pinned chain from [[wait_line_take_all_pinned]] after unlock, invoking `on_resume`
/// for every [[WAIT_BACKEND_CONT]] round that crosses `PARKED -> READY` (each token retains its
/// `firing_ref` pin until consumed by [[resume_token_consume]]). Cancellation was already latched
/// at pin time. Reads `next` and `meta` before notifying each arm. `on_resume` must not recoverably
/// trap across `_longjmp` while remaining arms are pinned. Returns the number of arms fired.
pub fn wait_arm_fire_detached_chain_with(head: Arm, mut on_resume: impl FnMut(ResumeToken)) -> u64 {
    {
        let (mut cur, mut fired): (Arm, u64) = (head, 0);
        loop {
            if cur.is_none() {
                break fired;
            }
            let next: Arm = cur.next().load(rt::sync::Ordering::Relaxed);
            let meta: u64 = cur.meta().load(rt::sync::Ordering::Relaxed);
            let round_a: Round = wl_round_from_arm_meta(cur, meta);
            match wait_notify_resume(FirePin {
                round_a,
                tag: WAIT_CLAIM_NONE,
                exclusive: false,
            }) {
                Some(tok) => on_resume(tok),
                None => {}
            }
            {
                (cur, fired) = (next, fired + 1);
                continue;
            };
        }
    }
}

/// Consumes a pinned chain from [[wait_line_take_all_pinned]] after unlock when no continuation
/// scheduler sink is attached. Traps fatally if any [[WAIT_BACKEND_CONT]] arm crosses
/// `PARKED -> READY` so a suspended continuation can never be silently dropped.
pub fn wait_arm_fire_detached_chain(head: Arm) -> u64 {
    wait_arm_fire_detached_chain_with(head, |tok| {
        resume_token_consume(tok);
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    })
}

pub(crate) fn wait_notify_inner(round_a: Round, exclusive: bool, abort_claim: bool) -> (bool, u64) {
    let raw_target: u64 = round_a.target().load(rt::sync::Ordering::Relaxed);
    let native: bool = wl_is_native(raw_target);
    let cont: bool = wl_is_cont(raw_target);
    let ctl_a = round_a.ctl();
    let set_bit: u64 = if abort_claim {
        WAIT_FLAG_ABORTED
    } else if exclusive {
        WAIT_FLAG_PUBLISHED
    } else {
        0
    };
    {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            let st: u64 = wait_ctl_state(cur);
            let refs: u64 = wait_ctl_refs(cur);
            if refs == 0 {
                os::trap(TRAP_USE_AFTER_FREE | TRAP_FLAG_FATAL, 0);
            }
            let active: bool = st < WAIT_STATE_RETIRING;
            let parked: bool = st == WAIT_STATE_PARKED;
            let pub_wake: bool = active
                && (abort_claim || (exclusive && (cur & WAIT_FLAG_PUBLISHED) == 0))
                && (cur & WAIT_FLAG_PUB_WAIT) != 0;
            let retire_wake: bool =
                st == WAIT_STATE_RETIRING && refs == 1 && (cur & WAIT_FLAG_RETIRE_WAIT) != 0;
            let wake_bell: bool =
                retire_wake || pub_wake || (native && (parked || st == WAIT_STATE_PARKING));
            let keep_for_resume: bool = cont && parked;
            let next_st: u64 = if retire_wake {
                WAIT_STATE_DRAINING
            } else if active {
                WAIT_STATE_READY
            } else {
                st
            };
            let masked: u64 = (cur & WAIT_STATE_CLEAR)
                & (if pub_wake {
                    WAIT_CTL_CLEAR_PUB_WAIT
                } else {
                    0xFFFF_FFFF_FFFF_FFFF
                })
                & (if retire_wake {
                    WAIT_CTL_CLEAR_RETIRE_WAIT
                } else {
                    0xFFFF_FFFF_FFFF_FFFF
                });
            let base_next: u64 = masked | next_st | set_bit;
            let next: u64 = if wake_bell || keep_for_resume {
                base_next
            } else {
                base_next - WAIT_FIRING_REF_ONE
            };
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                next,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Acquire,
            );
            if !won {
                {
                    cur = prev;
                    continue;
                };
            }
            if !wake_bell {
                // Either the pin was fused-dropped above or transferred to the returned ResumeToken.
                break (parked, raw_target);
            }
            if retire_wake {
                wl_finish_draining_wake(round_a, ctl_a);
            } else {
                let _ = wl_bump_bell(round_a);
                os::wake_one(round_a.bell());
                if !keep_for_resume {
                    wait_round_unpin(round_a);
                }
            }
            break (parked, raw_target);
        }
    }
}

/// Consumes `pin` for [[WAIT_BACKEND_NATIVE]] or [[WAIT_BACKEND_DET]] rounds after unlock,
/// publishes [[WAIT_FLAG_PUBLISHED]] (for exclusive claims), advances active states to `READY`,
/// wakes `bell` only when required, and drops `firing_ref` as its final touch to `round_a`.
/// Traps fatally on [[WAIT_BACKEND_CONT]] rounds; use [[wait_notify_resume]] for continuations.
/// Returns `true` iff this call performed the exact `PARKED -> READY` transition.
#[inline]
pub fn wait_notify(pin: FirePin) -> bool {
    let FirePin {
        round_a,
        tag: _,
        exclusive,
    } = pin;
    if wl_is_cont(round_a.target().load(rt::sync::Ordering::Relaxed)) {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    let (woke_parked, _): (bool, u64) = wait_notify_inner(round_a, exclusive, false);
    woke_parked
}

/// Backend-aware companion to [[wait_notify]]: returns `.Some(ResumeToken)` (retaining `firing_ref`
/// until [[resume_token_consume]]) iff a [[WAIT_BACKEND_CONT]] round crossed `PARKED -> READY`.
#[inline]
pub fn wait_notify_resume(pin: FirePin) -> Option<ResumeToken> {
    let FirePin {
        round_a,
        tag: _,
        exclusive,
    } = pin;
    let (woke_parked, raw_target): (bool, u64) = wait_notify_inner(round_a, exclusive, false);
    if woke_parked && wl_is_cont(raw_target) {
        Some(ResumeToken {
            round_a,
            target: raw_target & WAIT_TARGET_ADDR_MASK,
        })
    } else {
        None
    }
}

/// Aborts an in-flight `pin` (for example from a sender-side unwind hook) without setting
/// [[WAIT_FLAG_PUBLISHED]], waking any parked waiter or retiring owner and dropping the pin's
/// reference; only an exclusive pin latches [[WAIT_FLAG_ABORTED]] and wakes a [[WAIT_FLAG_PUB_WAIT]]
/// sleeper, whereas a non-exclusive pin preserves any latched [[WAIT_FLAG_CANCELLED]] without
/// aborting an independent exclusive claim. Returns `.Some(ResumeToken)` if a [[WAIT_BACKEND_CONT]]
/// round crossed `PARKED -> READY`.
#[inline]
pub fn wait_pin_abort(pin: FirePin) -> Option<ResumeToken> {
    let FirePin {
        round_a,
        tag: _,
        exclusive,
    } = pin;
    let (woke_parked, raw_target): (bool, u64) = wait_notify_inner(round_a, false, exclusive);
    if woke_parked && wl_is_cont(raw_target) {
        Some(ResumeToken {
            round_a,
            target: raw_target & WAIT_TARGET_ADDR_MASK,
        })
    } else {
        None
    }
}

// Single-owner protocol: while sleeping for publication, `state` is never `PARKED`/`PARKING`, so
// at most 1 exclusive publish plus `WAIT_FIRING_REF_MAX` (4095) delayed bumpers can increment the
// 32-bit `bell` (far below `2^32`), making an untimed `park_point` wrap-free without polling.
#[cold]
pub(crate) fn wl_wait_published_slow(round_a: Round, ctl_a: &Atomic<u64>) -> bool {
    let bell_a = round_a.bell();
    {
        let mut spin: u32 = 0;
        loop {
            let cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
            if (cur & WAIT_FLAG_ABORTED) != 0 || wait_ctl_state(cur) >= WAIT_STATE_RETIRING {
                break false;
            }
            if (cur & WAIT_FLAG_PUBLISHED) != 0 {
                break true;
            }
            if spin < WAIT_DRAIN_SPINS && os::steps() == 0 {
                {
                    spin = spin + 1;
                    continue;
                };
            }
            let snap: u32 = bell_a.load(rt::sync::Ordering::SeqCst);
            let cur2: u64 = ctl_a.load(rt::sync::Ordering::SeqCst);
            if (cur2 & WAIT_FLAG_ABORTED) != 0 || wait_ctl_state(cur2) >= WAIT_STATE_RETIRING {
                break false;
            }
            if (cur2 & WAIT_FLAG_PUBLISHED) != 0 {
                break true;
            }
            if (cur2 & WAIT_FLAG_PUB_WAIT) == 0 {
                let (_, won): (u64, bool) = ctl_a.compare_exchange(
                    cur2,
                    cur2 | WAIT_FLAG_PUB_WAIT,
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Acquire,
                );
                if !won {
                    continue;
                }
            }
            park_point(bell_a, snap, None, 0);
            continue;
        }
    }
}

/// Waits until an exclusive claimant that set `claim >= WAIT_CLAIM_FIRST` sets
/// [[WAIT_FLAG_PUBLISHED]]. Returns `true` iff the payload was published on an active, unaborted
/// round, or `false` if the round was aborted/retiring (callers must check this before reading a
/// transferred payload). Registers [[WAIT_FLAG_PUB_WAIT]] only when parking so early claims emit
/// zero `bell` wakes.
#[inline]
pub fn wait_round_wait_published(round_a: Round) -> bool {
    let ctl_a = round_a.ctl();
    let cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
    if (cur & WAIT_FLAG_ABORTED) != 0 || wait_ctl_state(cur) >= WAIT_STATE_RETIRING {
        return false;
    }
    if (cur & WAIT_FLAG_PUBLISHED) != 0 {
        return true;
    }
    wl_wait_published_slow(round_a, ctl_a)
}

/// Re-arms a `READY` or `RUNNING` round back to `ARMING` for another notify-only retry-loop pass.
/// Returns `true` if a wakeup had moved the round to `READY` (caller should re-poll before parking).
pub fn wait_round_rearm(round_a: Round) -> bool {
    let ctl_a = round_a.ctl();
    {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            let st: u64 = wait_ctl_state(cur);
            if st != WAIT_STATE_READY && st != WAIT_STATE_RUNNING {
                break false;
            }
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                (cur & WAIT_STATE_CLEAR) | WAIT_STATE_ARMING,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break st == WAIT_STATE_READY;
            }
            {
                cur = prev;
                continue;
            };
        }
    }
}

/// Phase 1 of cooperative parking (`ARMING -> PARKING`). Returns `false` if a wakeup, exclusive
/// claim, cancellation, or abort already arrived so the caller skips suspending the frame.
#[inline]
pub fn wait_round_begin_park_coop(round_a: Round) -> bool {
    wait_round_begin_park_from(round_a, wait_round_ctl(round_a))
}

/// Retries CAS failures caused solely by `firing_ref` or metadata changes while rechecking state.
pub(crate) fn wait_round_begin_park_from(round_a: Round, initial: u64) -> bool {
    let ctl_a = round_a.ctl();
    {
        let mut cur: u64 = initial;
        loop {
            if wait_ctl_state(cur) != WAIT_STATE_ARMING
                || (cur & (WAIT_FLAG_CANCELLED | WAIT_FLAG_ABORTED)) != 0
            {
                break false;
            }
            if wait_round_claim(round_a) != WAIT_CLAIM_NONE {
                break false;
            }
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                (cur & WAIT_STATE_CLEAR) | WAIT_STATE_PARKING,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break true;
            }
            {
                cur = prev;
                continue;
            };
        }
    }
}

/// Phase 2 of cooperative parking (`PARKING -> PARKED`), invoked by the scheduler only *after*
/// control returns from the suspended frame. Returns `true` if parked, or `false` if a concurrent
/// wakeup/cancel raced it away from `PARKING` (scheduler must re-enqueue immediately).
pub fn wait_round_commit_park_coop(round_a: Round) -> bool {
    let ctl_a = round_a.ctl();
    {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            if wait_ctl_state(cur) != WAIT_STATE_PARKING
                || (cur & (WAIT_FLAG_CANCELLED | WAIT_FLAG_ABORTED)) != 0
            {
                break false;
            }
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                (cur & WAIT_STATE_CLEAR) | WAIT_STATE_PARKED,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break true;
            }
            {
                cur = prev;
                continue;
            };
        }
    }
}

/// Marks a `READY`, `ARMING`, or `PARKING` round `RUNNING` once resumed.
pub fn wait_round_mark_running(round_a: Round) -> bool {
    let ctl_a = round_a.ctl();
    {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            let st: u64 = wait_ctl_state(cur);
            if st == WAIT_STATE_RUNNING {
                break true;
            }
            if st != WAIT_STATE_READY && st != WAIT_STATE_ARMING && st != WAIT_STATE_PARKING {
                break false;
            }
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                (cur & WAIT_STATE_CLEAR) | WAIT_STATE_RUNNING,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break true;
            }
            {
                cur = prev;
                continue;
            };
        }
    }
}

pub(crate) fn wait_round_resolve_claim(round_a: Round, claimed: u32) -> WaitParkStatus {
    if claimed == WAIT_CLAIM_ABORTED {
        return WaitParkStatus::Aborted;
    }
    if claimed >= WAIT_CLAIM_FIRST && !wait_round_wait_published(round_a) {
        return WaitParkStatus::Aborted;
    }
    let _ = wait_round_mark_running(round_a);
    if claimed == WAIT_CLAIM_CANCEL {
        WaitParkStatus::Cancelled
    } else if claimed == WAIT_CLAIM_TIMEOUT {
        WaitParkStatus::TimedOut
    } else {
        WaitParkStatus::Woken
    }
}

pub(crate) fn wait_round_finish_claim(
    round_a: Round,
    terminal_tag: u32,
    fallback: WaitParkStatus,
) -> WaitParkStatus {
    let (prev, won): (u32, bool) = round_a.claim().compare_exchange(
        WAIT_CLAIM_NONE,
        terminal_tag,
        rt::sync::Ordering::SeqCst,
        rt::sync::Ordering::Acquire,
    );
    if won {
        let _ = wait_round_mark_running(round_a);
        return fallback;
    }
    wait_round_resolve_claim(round_a, prev)
}

/// Parks the calling native OS thread on `round_a`'s private `bell` via [[park_point]] until a
/// wakeup, cancellation, abort, or `deadline_ns` arrives. Traps if `round_a`'s backend is not
/// [[WAIT_BACKEND_NATIVE]]. Reads no clock when `deadline_ns` is [[WAIT_DEADLINE_NONE]].
/// Finite deadlines use the native monotonic clock ([[monotonic_ns]]). Callers running under VM
/// cooperative fibers must pass [[WAIT_DEADLINE_NONE]] and arm a virtual timer externally (this
/// module intentionally avoids referencing `std.tasks.fiber_*` so pure native tests stay un-tainted).
/// On WASM (`target_os == 3`), timed waits return [[WaitParkStatus.TimedOut]] and untimed blocking
/// waits trap fatally.
pub fn wait_round_park_native(round_a: Round) -> WaitParkStatus {
    if wait_round_backend(round_a) != WAIT_BACKEND_NATIVE {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
    }
    let ctl_a = round_a.ctl();
    let bell_a = round_a.bell();
    let dl: u64 = round_a.deadline().load(rt::sync::Ordering::Relaxed);
    let has_dl: bool = dl != WAIT_DEADLINE_NONE;
    let init_now: u64 = if has_dl { os::monotonic_ns() } else { 0 };
    let init_rem: u64 = if !has_dl {
        0
    } else {
        wait_initial_rem_ns(dl, init_now)
    };
    {
        let (mut rem_ns, mut last_now, mut fresh): (u64, u64, bool) = (init_rem, init_now, true);
        loop {
            let cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
            let st: u64 = wait_ctl_state(cur);
            if (cur & WAIT_FLAG_ABORTED) != 0 || st >= WAIT_STATE_RETIRING {
                break WaitParkStatus::Aborted;
            }
            let claimed: u32 = wait_round_claim(round_a);
            if claimed != WAIT_CLAIM_NONE {
                break wait_round_resolve_claim(round_a, claimed);
            }
            if (cur & WAIT_FLAG_CANCELLED) != 0 {
                break wait_round_finish_claim(
                    round_a,
                    WAIT_CLAIM_CANCEL,
                    WaitParkStatus::Cancelled,
                );
            }
            if st == WAIT_STATE_READY {
                let _ = wait_round_mark_running(round_a);
                break WaitParkStatus::Woken;
            }
            if st != WAIT_STATE_ARMING {
                os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
            }
            let (step_ns, step_now): (u64, u64) = if !has_dl {
                (0, 0)
            } else if fresh {
                (rem_ns, last_now)
            } else {
                let now: u64 = os::monotonic_ns();
                let left: u64 = wait_initial_rem_ns(dl, now);
                (
                    if left < rem_ns { left } else { rem_ns },
                    if now > last_now { now } else { last_now },
                )
            };
            if has_dl && step_ns == 0 {
                break wait_round_finish_claim(
                    round_a,
                    WAIT_CLAIM_TIMEOUT,
                    WaitParkStatus::TimedOut,
                );
            }
            let rem_opt: Option<u64> = if has_dl { Some(step_ns) } else { None };
            let snap: u32 = bell_a.load(rt::sync::Ordering::SeqCst);
            let (_, parked): (u64, bool) = ctl_a.compare_exchange(
                cur,
                (cur & WAIT_STATE_CLEAR) | WAIT_STATE_PARKED,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Acquire,
            );
            if !parked {
                {
                    (rem_ns, last_now, fresh) = (step_ns, step_now, false);
                    continue;
                };
            }
            park_point(bell_a, snap, rem_opt, 0);
            {
                let mut after: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
                loop {
                    if wait_ctl_state(after) != WAIT_STATE_PARKED {
                        break;
                    }
                    let (prev, restored): (u64, bool) = ctl_a.compare_exchange(
                        after,
                        (after & WAIT_STATE_CLEAR) | WAIT_STATE_ARMING,
                        rt::sync::Ordering::SeqCst,
                        rt::sync::Ordering::Acquire,
                    );
                    if restored {
                        break;
                    }
                    {
                        after = prev;
                        continue;
                    };
                }
            }
            if !has_dl {
                {
                    (rem_ns, last_now, fresh) = (0, 0, true);
                    continue;
                };
            }
            // `park_point` only returns with `bell` unchanged once its full `step_ns` budget elapsed.
            let bell_now: u32 = bell_a.load(rt::sync::Ordering::Acquire);
            if bell_now == snap {
                {
                    (rem_ns, last_now, fresh) = (0, step_now, true);
                    continue;
                };
            }
            {
                (rem_ns, last_now, fresh) = (step_ns, step_now, false);
                continue;
            };
        }
    }
}

/// Owner-only helper closing a heap-pinned round during a recoverable `@export` `_longjmp` unwind
/// so no late sender can claim `0 -> tag` into an abandoned frame. Must not be called concurrently
/// with `wait_round_park_native`, `wait_round_wait_published`, `wait_round_retire`, or
/// `wait_round_free` (cross-thread callers use [[wait_round_try_cancel]], or [[wait_pin_abort]] on
/// an exclusive pin).
/// No-op when `round_a` is already `IDLE`. Does not free `round_a` or dispose any already-published
/// payload; the owner or deferred reclaimer must retire `round_a` before freeing `round_a` and its
/// heap-pinned `target`.
pub fn wait_round_abort_trap(round_a: Round) {
    let ctl_a = round_a.ctl();
    if wait_ctl_state(ctl_a.load(rt::sync::Ordering::Acquire)) == WAIT_STATE_IDLE {
        return;
    }
    let _ = round_a.claim().compare_exchange(
        WAIT_CLAIM_NONE,
        WAIT_CLAIM_ABORTED,
        rt::sync::Ordering::SeqCst,
        rt::sync::Ordering::Acquire,
    );
    let native: bool = wl_is_native(round_a.target().load(rt::sync::Ordering::Relaxed));
    let need_wake: bool = {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            let st: u64 = wait_ctl_state(cur);
            if st == WAIT_STATE_IDLE {
                break false;
            }
            let next_st: u64 = if st == WAIT_STATE_DRAINING {
                WAIT_STATE_DRAINING
            } else {
                WAIT_STATE_RETIRING
            };
            let had_waiter: bool = (cur & (WAIT_FLAG_PUB_WAIT | WAIT_FLAG_RETIRE_WAIT)) != 0
                || (native && (st == WAIT_STATE_PARKED || st == WAIT_STATE_PARKING));
            let next: u64 =
                ((cur & WAIT_STATE_CLEAR) & WAIT_CTL_CLEAR_WAITERS) | next_st | WAIT_FLAG_ABORTED;
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                next,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break had_waiter;
            }
            {
                cur = prev;
                continue;
            };
        }
    };
    if need_wake {
        let _ = wl_bump_bell(round_a);
        os::wake_one(round_a.bell());
    }
}

// Once `state >= WAIT_STATE_RETIRING`, no new pin can be acquired, so at most `WAIT_FIRING_REF_MAX`
// (4095) `bell` bumps remain (far below `2^32`); untimed `park_point` in `RETIRE_WAIT` cannot wrap.
// Only `WAIT_STATE_DRAINING` keeps the bounded `WAIT_DRAIN_FALLBACK_NS` slice in case the final
// pin holder is preempted between `wake_one_u32` and its final `fetch_sub`.
#[cold]
pub(crate) fn wl_retire_slow(round_a: Round, ctl_a: &Atomic<u64>) {
    let bell_a = round_a.bell();
    {
        let (mut spin, mut drain_spin): (u32, u32) = (0, 0);
        loop {
            let cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
            if wait_ctl_refs(cur) == 0 {
                break;
            }
            if wait_ctl_state(cur) == WAIT_STATE_DRAINING {
                if drain_spin < WAIT_DRAINING_SPINS && os::steps() == 0 {
                    {
                        drain_spin = drain_spin + 1;
                        continue;
                    };
                }
                if drain_spin < WAIT_DRAINING_YIELDS && os::steps() == 0 {
                    os::pool_yield_now();
                    {
                        drain_spin = drain_spin + 1;
                        continue;
                    };
                }
                let snap: u32 = bell_a.load(rt::sync::Ordering::Acquire);
                if wait_ctl_refs(ctl_a.load(rt::sync::Ordering::Acquire)) == 0 {
                    break;
                }
                park_point(bell_a, snap, Some(WAIT_DRAIN_FALLBACK_NS), 0);
                continue;
            }
            if spin < WAIT_DRAIN_SPINS && os::steps() == 0 {
                {
                    spin = spin + 1;
                    continue;
                };
            }
            let snap: u32 = bell_a.load(rt::sync::Ordering::SeqCst);
            let cur2: u64 = ctl_a.load(rt::sync::Ordering::SeqCst);
            if wait_ctl_refs(cur2) == 0 {
                break;
            }
            if wait_ctl_state(cur2) == WAIT_STATE_DRAINING {
                continue;
            }
            if (cur2 & WAIT_FLAG_RETIRE_WAIT) == 0 {
                let (_, won): (u64, bool) = ctl_a.compare_exchange(
                    cur2,
                    cur2 | WAIT_FLAG_RETIRE_WAIT,
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Acquire,
                );
                if !won {
                    continue;
                }
            }
            park_point(bell_a, snap, None, 0);
            continue;
        }
    }
}

/// Transitions `round_a` to `RETIRING`, waits until every outstanding [[FirePin]] and
/// [[ResumeToken]] drops (`firing_ref == 0`) via the lifetime-safe [[WAIT_FLAG_RETIRE_WAIT]] ->
/// [[WAIT_STATE_DRAINING]] handshake, and stores `IDLE` so `round_a` can be reset or freed.
/// Preserves [[WAIT_FLAG_PUBLISHED]] and [[WAIT_FLAG_ABORTED]] observed after draining until the
/// next [[wait_round_reset]] so post-abort cleanup can tell whether a sender published an
/// initialized payload (or called [[wait_pin_abort]]) during retirement. Owner-only; unlink (or
/// confirm [[wait_arm_is_detached]] for) every arm first.
pub fn wait_round_retire(round_a: Round) {
    let ctl_a = round_a.ctl();
    let (gen_, init_refs, init_ctl): (u64, u64, u64) = {
        let mut cur: u64 = ctl_a.load(rt::sync::Ordering::Acquire);
        loop {
            let g: u64 = wait_ctl_gen(cur);
            let st: u64 = wait_ctl_state(cur);
            if st == WAIT_STATE_IDLE {
                return;
            }
            if st == WAIT_STATE_RETIRING || st == WAIT_STATE_DRAINING {
                break (g, wait_ctl_refs(cur), cur);
            }
            let next: u64 =
                ((cur & WAIT_STATE_CLEAR) & WAIT_CTL_CLEAR_WAITERS) | WAIT_STATE_RETIRING;
            let (prev, won): (u64, bool) = ctl_a.compare_exchange(
                cur,
                next,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Acquire,
            );
            if won {
                break (g, wait_ctl_refs(cur), next);
            }
            {
                cur = prev;
                continue;
            };
        }
    };
    let final_ctl: u64 = if init_refs != 0 {
        wl_retire_slow(round_a, ctl_a);
        ctl_a.load(rt::sync::Ordering::Acquire)
    } else {
        init_ctl
    };
    let keep_flags: u64 = final_ctl & (WAIT_FLAG_PUBLISHED | WAIT_FLAG_ABORTED);
    ctl_a.store(
        wait_ctl_pack(WAIT_STATE_IDLE, keep_flags, 0, gen_),
        rt::sync::Ordering::Release,
    );
}

/// Step-uncounted (`@cold`, zero counted callees) bulk detach+pin companion to
/// [[wait_line_take_all_pinned]] for paths reachable from recoverable `@export` step budgets.
#[cold]
pub fn wait_line_detach_all_uc(line_a: Line, is_cancel: bool, acc: Arm) -> Arm {
    if line_a.is_none()
        || (line_a.addr() & WAIT_ARM_DETACHED_BIT) != 0
        || (os::steps() == 0 && (line_a.addr() & WAIT_LINE_ALIGN_MASK) != 0)
    {
        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
        return acc;
    }
    let tail: Arm = line_a.tail().load(rt::sync::Ordering::Relaxed);
    if tail.is_none() {
        return acc;
    }
    let head: Arm = tail.next().load(rt::sync::Ordering::Relaxed);
    tail.next().store(Arm::NONE, rt::sync::Ordering::Relaxed);
    line_a.tail().store(Arm::NONE, rt::sync::Ordering::Relaxed);
    let detached_tag: u64 = line_a.addr() | WAIT_ARM_DETACHED_BIT;
    let mut cur: Arm = head;
    let mut out: Arm = acc;
    while !cur.is_none() {
        let next: Arm = cur.next().load(rt::sync::Ordering::Relaxed);
        let meta: u64 = cur.meta().load(rt::sync::Ordering::Relaxed);
        let gen_: u64 = meta.wrapping_shr(WAIT_ARM_GEN_SHIFT as u32);
        let off: u64 = WAIT_ROUND_BYTES
            .wrapping_add((meta & WAIT_ARM_INDEX_MASK).wrapping_mul(WAIT_ARM_BYTES));
        // SAFETY: `off` comes from the index in the arm itself, so this is the head of the same allocation.
        let round_a: Round = unsafe { cur.minus(off) };
        cur.prev().store(Arm::NONE, rt::sync::Ordering::Relaxed);
        let pinned: bool = if cur.addr() <= off {
            os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
            false
        } else {
            {
                let mut c: u64 = round_a.ctl().load(rt::sync::Ordering::Acquire);
                loop {
                    if c.wrapping_shr(WAIT_GEN_SHIFT as u32) != gen_
                        || (c & WAIT_STATE_MASK) >= WAIT_STATE_RETIRING
                        || (c & WAIT_FLAG_ABORTED) != 0
                    {
                        break false;
                    }
                    let refs: u64 = c.wrapping_shr(WAIT_REF_SHIFT as u32) & WAIT_REF_MASK;
                    let first_cancel: bool = is_cancel && (c & WAIT_FLAG_CANCELLED) == 0;
                    if first_cancel && refs >= WAIT_FIRING_REF_MAX {
                        os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
                        break false;
                    }
                    let cap: u64 = if first_cancel {
                        WAIT_FIRING_REF_MAX
                    } else {
                        WAIT_WAKE_REF_CAP
                    };
                    if refs >= cap {
                        break false;
                    }
                    let want: u64 = u64::wrapping_add(
                        (if is_cancel {
                            c | WAIT_FLAG_CANCELLED
                        } else {
                            c
                        }),
                        WAIT_FIRING_REF_ONE,
                    );
                    let (prev, won): (u64, bool) = round_a.ctl().compare_exchange(
                        c,
                        want,
                        rt::sync::Ordering::AcqRel,
                        rt::sync::Ordering::Acquire,
                    );
                    if won {
                        break true;
                    }
                    {
                        c = prev;
                        continue;
                    };
                }
            }
        };
        cur.next().store(
            if pinned { out } else { Arm::NONE },
            rt::sync::Ordering::Relaxed,
        );
        cur.line().store(detached_tag, rt::sync::Ordering::Release);
        if pinned {
            out = cur;
        }
        cur = next;
    }
    out
}

/// Step-uncounted (`@cold`, zero counted callees) companion to [[wait_arm_fire_detached_chain]].
/// Traps fatally if any non-native arm crosses `PARKED -> READY` without a scheduler sink.
#[cold]
pub fn wait_line_fire_chain_uc(head: Arm) -> u64 {
    let mut cur: Arm = head;
    let mut fired: u64 = 0;
    while !cur.is_none() {
        let next: Arm = cur.next().load(rt::sync::Ordering::Relaxed);
        let meta: u64 = cur.meta().load(rt::sync::Ordering::Relaxed);
        let off: u64 = WAIT_ROUND_BYTES
            .wrapping_add((meta & WAIT_ARM_INDEX_MASK).wrapping_mul(WAIT_ARM_BYTES));
        // SAFETY: `off` comes from the index in the arm itself, so this is the head of the same allocation.
        let round_a: Round = unsafe { cur.minus(off) };
        let raw_target: u64 = round_a.target().load(rt::sync::Ordering::Relaxed);
        let backend: u64 = raw_target & WAIT_TARGET_BACKEND_MASK;
        let native: bool = backend == WAIT_BACKEND_NATIVE as u64;
        {
            let mut c: u64 = round_a.ctl().load(rt::sync::Ordering::Acquire);
            loop {
                let st: u64 = c & WAIT_STATE_MASK;
                let refs: u64 = c.wrapping_shr(WAIT_REF_SHIFT as u32) & WAIT_REF_MASK;
                if refs == 0 {
                    os::trap(TRAP_USE_AFTER_FREE | TRAP_FLAG_FATAL, 0);
                    break;
                }
                let parked: bool = st == WAIT_STATE_PARKED;
                let retire_wake: bool =
                    st == WAIT_STATE_RETIRING && refs == 1 && (c & WAIT_FLAG_RETIRE_WAIT) != 0;
                let wake_bell: bool =
                    retire_wake || (native && (parked || st == WAIT_STATE_PARKING));
                let next_st: u64 = if retire_wake {
                    WAIT_STATE_DRAINING
                } else if st < WAIT_STATE_RETIRING {
                    WAIT_STATE_READY
                } else {
                    st
                };
                let masked: u64 = (c & WAIT_STATE_CLEAR)
                    & (if retire_wake {
                        WAIT_CTL_CLEAR_RETIRE_WAIT
                    } else {
                        0xFFFF_FFFF_FFFF_FFFF
                    });
                let base_next: u64 = masked | next_st;
                let want: u64 = if wake_bell || (!native && parked) {
                    base_next
                } else {
                    base_next.wrapping_sub(WAIT_FIRING_REF_ONE)
                };
                let (prev, won): (u64, bool) = round_a.ctl().compare_exchange(
                    c,
                    want,
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Acquire,
                );
                if !won {
                    {
                        c = prev;
                        continue;
                    };
                }
                if wake_bell {
                    let bell_a = round_a.bell();
                    let _ = bell_a.fetch_add(1, rt::sync::Ordering::SeqCst);
                    os::wake_one(bell_a);
                    if retire_wake {
                        let _ = round_a
                            .ctl()
                            .fetch_sub(WAIT_FIRING_REF_ONE, rt::sync::Ordering::AcqRel);
                    } else {
                        // Unpin with RETIRE_WAIT -> DRAINING handshake inline (zero counted callees).
                        {
                            let mut u: u64 = round_a.ctl().load(rt::sync::Ordering::Acquire);
                            loop {
                                let ur: u64 = u.wrapping_shr(WAIT_REF_SHIFT as u32) & WAIT_REF_MASK;
                                if ur == 0 {
                                    os::trap(TRAP_USE_AFTER_FREE | TRAP_FLAG_FATAL, 0);
                                    break;
                                }
                                if (u & WAIT_STATE_MASK) == WAIT_STATE_RETIRING
                                    && ur == 1
                                    && (u & WAIT_FLAG_RETIRE_WAIT) != 0
                                {
                                    let un: u64 = ((u & WAIT_STATE_CLEAR)
                                        & WAIT_CTL_CLEAR_RETIRE_WAIT)
                                        | WAIT_STATE_DRAINING;
                                    let (up, uok): (u64, bool) = round_a.ctl().compare_exchange(
                                        u,
                                        un,
                                        rt::sync::Ordering::SeqCst,
                                        rt::sync::Ordering::Acquire,
                                    );
                                    if !uok {
                                        {
                                            u = up;
                                            continue;
                                        };
                                    }
                                    let _ = bell_a.fetch_add(1, rt::sync::Ordering::SeqCst);
                                    os::wake_one(bell_a);
                                    let _ = round_a
                                        .ctl()
                                        .fetch_sub(WAIT_FIRING_REF_ONE, rt::sync::Ordering::AcqRel);
                                    break;
                                }
                                let (up, uok): (u64, bool) = round_a.ctl().compare_exchange(
                                    u,
                                    u.wrapping_sub(WAIT_FIRING_REF_ONE),
                                    rt::sync::Ordering::AcqRel,
                                    rt::sync::Ordering::Acquire,
                                );
                                if uok {
                                    break;
                                }
                                {
                                    u = up;
                                    continue;
                                };
                            }
                        }
                    }
                }
                if !native && parked {
                    os::trap(TRAP_REQUIRES_VIOLATION | TRAP_FLAG_FATAL, 0);
                }
                break;
            }
        }
        fired = fired.wrapping_add(1);
        cur = next;
    }
    fired
}

/// Step-uncounted (`@cold`, zero counted callees) detach-and-fire while the caller holds `line_a`'s
/// lock, used by `CancelHub` so a recoverable step trap cannot split detach from fire.
#[cold]
pub fn wait_line_drain_and_fire_uc(line_a: Line, is_cancel: bool) {
    let head: Arm = wait_line_detach_all_uc(line_a, is_cancel, Arm::NONE);
    if !head.is_none() {
        let _ = wait_line_fire_chain_uc(head);
    }
}

/// `std.sync.WaitFlag.state` bit shared with `std.sync.WaitFlag` (internal to `std.rt`).
pub const WAIT_FLAG_STATE_SET: u32 = 1;

/// `std.sync.WaitFlag.state` bit shared with `std.sync.WaitFlag` (internal to `std.rt`).
pub const WAIT_FLAG_STATE_HAS_WAKE: u32 = 2;

/// `std.sync.WaitFlag.state` bit shared with `std.sync.WaitFlag` (internal to `std.rt`).
pub const WAIT_FLAG_STATE_HAS_LINE: u32 = 4;

/// Step-uncounted (`@cold`, zero counted callees) commit path for `std.sync.WaitFlag.notify_all`:
/// atomically publishes `SET` (`1`), wakes `state`, wakes `wake` if `HAS_WAKE` (`2`), and if
/// `HAS_LINE` (`4`) acquires the raw 4 B leaf lock (`0=unlocked, 1=locked, 2=contended`), detaches
/// `line_a`, unlocks, and fires every pinned waiter without releasing to a step-counted caller.
#[cold]
pub fn wait_flag_notify_commit_uc(
    state_a: &Atomic<u32>,
    wake_a: &Atomic<u32>,
    line_a: Line,
    lock_a: &Atomic<u32>,
) {
    let prev: u32 = state_a.fetch_or(WAIT_FLAG_STATE_SET, rt::sync::Ordering::SeqCst);
    if (prev & WAIT_FLAG_STATE_SET) != 0 {
        return;
    }
    os::wake_all(state_a);
    if (prev & WAIT_FLAG_STATE_HAS_WAKE) != 0 {
        let _ = wake_a.fetch_add(1, rt::sync::Ordering::SeqCst);
        os::wake_all(wake_a);
    }
    if (prev & WAIT_FLAG_STATE_HAS_LINE) == 0 {
        return;
    }
    let (lc0, lwon0): (u32, bool) = lock_a.compare_exchange(
        MUTEX_UNLOCKED,
        MUTEX_LOCKED,
        rt::sync::Ordering::Acquire,
        rt::sync::Ordering::Relaxed,
    );
    if !lwon0 {
        let mut lc: u32 = lc0;
        let mut spins: u32 = 0;
        while lc == MUTEX_LOCKED && spins < os::LOCK_SPINS {
            lc = lock_a.load(rt::sync::Ordering::Relaxed);
            spins = spins.wrapping_add(1);
        }
        let mut parked: bool = false;
        loop {
            if lc == MUTEX_UNLOCKED {
                let want: u32 = if parked {
                    MUTEX_LOCKED_CONTENDED
                } else {
                    MUTEX_LOCKED
                };
                let (lp, ok): (u32, bool) = lock_a.compare_exchange(
                    MUTEX_UNLOCKED,
                    want,
                    rt::sync::Ordering::Acquire,
                    rt::sync::Ordering::Relaxed,
                );
                if ok {
                    break;
                }
                lc = lp;
                continue;
            }
            if lc == MUTEX_LOCKED {
                let (lp, sw): (u32, bool) = lock_a.compare_exchange(
                    MUTEX_LOCKED,
                    MUTEX_LOCKED_CONTENDED,
                    rt::sync::Ordering::Relaxed,
                    rt::sync::Ordering::Relaxed,
                );
                if !sw {
                    lc = lp;
                    continue;
                }
            }
            parked = true;
            os::park(lock_a, MUTEX_LOCKED_CONTENDED);
            lc = lock_a.load(rt::sync::Ordering::Relaxed);
        }
    }
    let head: Arm = wait_line_detach_all_uc(line_a, false, Arm::NONE);
    let uprev: u32 = lock_a.swap(MUTEX_UNLOCKED, rt::sync::Ordering::Release);
    if uprev == MUTEX_LOCKED_CONTENDED {
        os::wake_one(lock_a);
    }
    if !head.is_none() {
        let _ = wait_line_fire_chain_uc(head);
    }
}
