//! How deep user calls may nest, computed from the stack the evaluator really has.

/// The stack asked for first. Pages are only reserved until they are used.
pub const WANTED_STACK_BYTES: usize = 1 << 30;
/// What one evaluator frame is budgeted to cost.
const CALL_STACK_BYTES: usize = 40_960;
/// Kept back for the query's own fixed nesting.
const STACK_RESERVE_BYTES: usize = 1_048_576;
/// The hard ceiling. A call with a filter parameter spends two frames.
const MAX_CALL_DEPTH: usize = 4096;
/// The stack assumed when none is reported.
pub const DEFAULT_STACK_BYTES: usize = 8_388_608;

/// Nested calls allowed before a typed fault; zero bytes means that no limit is known.
pub fn call_depth_cap(effective_stack_bytes: usize) -> usize {
    let bytes = match effective_stack_bytes {
        0 => DEFAULT_STACK_BYTES,
        n => n,
    };
    (bytes.saturating_sub(STACK_RESERVE_BYTES) / CALL_STACK_BYTES).clamp(1, MAX_CALL_DEPTH)
}
