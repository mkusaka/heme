//! Translated from `std.json.Framer`.
use crate::json::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json/framer.blood
impl Framer {
    /// Bytes currently buffered for an incomplete in-flight value spanning chunks.
    #[inline]
    pub fn buffered_len(&self) -> u64 {
        if self.buf_dirty {
            0
        } else {
            self.buf.len() as u64
        }
    }
}

// std/json/framer.blood
impl Framer {
    /// Feeds `chunk` with an explicit `eof` flag (`true` on the final chunk).
    pub fn feed_eof(&mut self, chunk: &[u8], eof: bool) -> FeedResult {
        if let Some(err) = self.failed {
            return FeedResult::Invalid {
                at: err.at,
                reason: err.reason,
            };
        }
        if self.buf_dirty {
            self.buf.clear();
            self.buf_dirty = false;
        }
        let base_off: u64 = self.stream_off;
        let idle: bool = self.depth == 0
            && matches!(self.state, rt::json::FrameState::WantValue)
            && self.buf.is_empty();
        let mut start: u64 = 0;
        if idle {
            start = rt::json::skip_ws(chunk, 0);
            if start >= chunk.len() as u64 {
                self.stream_off = base_off.wrapping_add(chunk.len() as u64);
                return if eof {
                    FeedResult::Eof
                } else {
                    FeedResult::NeedMore
                };
            }
            if let Some(limit) = self.max_value_bytes
                && limit == 0
            {
                return self.fail_at(base_off.wrapping_add(start), FramerError::ValueTooLarge);
            }
        }
        let mut scan_end: u64 = chunk.len() as u64;
        let mut scan_eof: bool = eof;
        let mut rem: u64 = 0;
        let mut has_limit: bool = false;
        if let Some(limit) = self.max_value_bytes {
            has_limit = true;
            rem = limit.wrapping_sub(self.buf.len() as u64);
            if (chunk.len() as u64).wrapping_sub(start) > rem {
                scan_end = start.wrapping_add(rem).wrapping_add(1);
                scan_eof = false;
            }
        }
        match self.scan_step(&chunk[..scan_end as usize], start, scan_eof) {
            ScanStep::Done(end) => {
                if has_limit && end.wrapping_sub(start) > rem {
                    return self.fail_at(
                        base_off.wrapping_add(start).wrapping_add(rem),
                        FramerError::ValueTooLarge,
                    );
                }
                self.stream_off = base_off.wrapping_add(end);
                if idle {
                    FeedResult::Value {
                        span: ValueSpan::Chunk {
                            from: start,
                            to: end,
                        },
                        consumed: end,
                    }
                } else {
                    if end > 0 {
                        rt::push_bytes(&mut self.buf, &chunk[..end as usize]);
                    }
                    self.buf_dirty = true;
                    FeedResult::Value {
                        span: ValueSpan::Buffered(self.buf.len() as u64),
                        consumed: end,
                    }
                }
            }
            ScanStep::More => {
                if has_limit && scan_end.wrapping_sub(start) > rem {
                    return self.fail_at(
                        base_off.wrapping_add(start).wrapping_add(rem),
                        FramerError::ValueTooLarge,
                    );
                }
                if chunk.len() as u64 > start {
                    rt::push_bytes(&mut self.buf, &chunk[start as usize..chunk.len()]);
                }
                self.stream_off = base_off.wrapping_add(chunk.len() as u64);
                FeedResult::NeedMore
            }
            ScanStep::Bad { at, reason } => self.fail_at(base_off.wrapping_add(at), reason),
        }
    }
}

// std/json/framer.blood
impl Framer {
    /// True iff `f` has not failed and is waiting between top-level JSON values.
    #[inline]
    pub fn is_idle(&self) -> bool {
        matches!(self.failed, None)
            && self.depth == 0
            && matches!(self.state, rt::json::FrameState::WantValue)
    }
}

// std/json/framer.blood
impl Framer {
    /// Creates a `Framer` with default options (`max_depth = std.json.MAX_DEPTH`, unbounded values).
    pub fn new() -> Framer {
        rt::Framer::with_options(FramerOptions {
            max_depth: rt::json::MAX_DEPTH,
            max_value_bytes: None,
        })
    }
}

// std/json/framer.blood
impl Framer {
    /// Resets `f` to its initial idle state while retaining options and buffer capacity.
    pub fn reset(&mut self) {
        self.state = rt::json::FrameState::WantValue;
        self.stack_lo = 0;
        self.stack_hi = 0;
        self.stack_extra.clear();
        self.depth = 0;
        self.stream_off = 0;
        self.buf.clear();
        self.buf_dirty = false;
        self.failed = None;
    }
}

// std/json/framer.blood
impl Framer {
    /// Total stream bytes consumed since construction or the last `reset()`.
    #[inline]
    pub fn stream_offset(&self) -> u64 {
        self.stream_off
    }
}

// std/json/framer.blood
impl Framer {
    /// Resolves a `ValueSpan` returned by `feed`, `feed_eof`, or `finish` into its zero-copy `[u8]`
    /// JSON value slice. Pass the exact same `chunk` slice given to `feed`/`feed_eof` (or `""` after
    /// `finish()`).
    #[inline]
    pub fn value<'a>(&'a self, chunk: &'a [u8], span: ValueSpan) -> &'a [u8] {
        match span {
            ValueSpan::Chunk { from, to } => &chunk[from as usize..to as usize],
            ValueSpan::Buffered(len) => &self.buf[..len as usize],
        }
    }
}

// std/json/framer.blood
impl Framer {
    /// Creates a `Framer` with explicit `options`.
    pub fn with_options(options: FramerOptions) -> Framer {
        Framer {
            state: rt::json::FrameState::WantValue,
            stack_lo: 0,
            stack_hi: 0,
            stack_extra: Vec::new(),
            depth: 0,
            max_depth: options.max_depth,
            max_value_bytes: options.max_value_bytes,
            stream_off: 0,
            buf: Bytes::new(),
            buf_dirty: false,
            failed: None,
        }
    }
}

// std/json/framer.blood
impl Framer {
    #[inline]
    pub(crate) fn fail_at(&mut self, at: u64, reason: FramerError) -> FeedResult {
        self.stream_off = at;
        self.failed = Some(StickyErr { at, reason });
        FeedResult::Invalid { at, reason }
    }
}

// std/json/framer.blood
impl Framer {
    /// Core resumable state-machine step over `data[start..]`. Holds hot state in local registers and
    /// writes back to `f` only on exit.
    pub(crate) fn scan_step(&mut self, data: &[u8], start: u64, eof: bool) -> ScanStep {
        let n: u64 = data.len() as u64;
        let max_depth: u64 = self.max_depth;
        let mut st: rt::json::FrameState = self.state;
        let mut lo: u64 = self.stack_lo;
        let mut hi: u64 = self.stack_hi;
        let mut depth: u64 = self.depth;
        let mut i: u64 = start;
        loop {
            match st {
                rt::json::FrameState::WantValue => {
                    i = rt::json::skip_ws(data, i);
                    if i >= n {
                        return self.save_step(
                            rt::json::FrameState::WantValue,
                            lo,
                            hi,
                            depth,
                            if eof {
                                ScanStep::Bad {
                                    at: n,
                                    reason: FramerError::Truncated,
                                }
                            } else {
                                ScanStep::More
                            },
                        );
                    }
                    let c: u8 = data[i as usize];
                    if c == b'"' {
                        let stop: u64 = rt::json::stop_at(data, i.wrapping_add(1));
                        if stop < n && data[stop as usize] == b'"' {
                            i = stop.wrapping_add(1);
                            if depth == 0 {
                                return self.save_step(
                                    rt::json::FrameState::WantValue,
                                    lo,
                                    hi,
                                    0,
                                    ScanStep::Done(i),
                                );
                            }
                            st = rt::json::framer_after_value(
                                data,
                                n,
                                &mut i,
                                lo,
                                hi,
                                &self.stack_extra,
                                depth,
                            );
                        } else {
                            st = rt::json::FrameState::InString {
                                phase: StrPhase::Plain,
                                is_key: false,
                            };
                            i = stop;
                        }
                    } else if c == b'{' {
                        if depth >= max_depth {
                            return self.save_step(
                                rt::json::FrameState::WantValue,
                                lo,
                                hi,
                                depth,
                                ScanStep::Bad {
                                    at: i,
                                    reason: FramerError::MaxDepth,
                                },
                            );
                        }
                        rt::json::framer_stack_push(
                            &mut lo,
                            &mut hi,
                            &mut self.stack_extra,
                            depth,
                            true,
                        );
                        depth = depth.wrapping_add(1);
                        i = i.wrapping_add(1);
                        if i < n && data[i as usize] == b'"' {
                            let stop: u64 = rt::json::stop_at(data, i.wrapping_add(1));
                            if stop.wrapping_add(1) < n
                                && data[stop as usize] == b'"'
                                && data[stop.wrapping_add(1) as usize] == b':'
                            {
                                i = stop.wrapping_add(2);
                                st = rt::json::FrameState::WantValue;
                            } else if stop < n && data[stop as usize] == b'"' {
                                i = stop.wrapping_add(1);
                                st = rt::json::FrameState::ObjColon;
                            } else {
                                i = stop;
                                st = rt::json::FrameState::InString {
                                    phase: StrPhase::Plain,
                                    is_key: true,
                                };
                            }
                        } else {
                            st = rt::json::FrameState::ObjFirst;
                        }
                    } else if c == b'[' {
                        if depth >= max_depth {
                            return self.save_step(
                                rt::json::FrameState::WantValue,
                                lo,
                                hi,
                                depth,
                                ScanStep::Bad {
                                    at: i,
                                    reason: FramerError::MaxDepth,
                                },
                            );
                        }
                        rt::json::framer_stack_push(
                            &mut lo,
                            &mut hi,
                            &mut self.stack_extra,
                            depth,
                            false,
                        );
                        depth = depth.wrapping_add(1);
                        st = rt::json::FrameState::ArrFirst;
                        i = i.wrapping_add(1);
                    } else if c >= b'1' && c <= b'9' {
                        let d_end: u64 = rt::json::digit_run_end(data, i.wrapping_add(1));
                        if d_end < n {
                            let c2: u8 = data[d_end as usize];
                            if c2 == b'.' {
                                i = d_end.wrapping_add(1);
                                st = rt::json::FrameState::InNumber(NumPhase::AfterDot);
                            } else if (c2 | 32) == b'e' {
                                i = d_end.wrapping_add(1);
                                st = rt::json::FrameState::InNumber(NumPhase::AfterExp);
                            } else if rt::json::framer_is_scalar_delim(c2, depth == 0) {
                                i = d_end;
                                if depth == 0 {
                                    return self.save_step(
                                        rt::json::FrameState::WantValue,
                                        lo,
                                        hi,
                                        0,
                                        ScanStep::Done(i),
                                    );
                                }
                                st = rt::json::framer_after_value(
                                    data,
                                    n,
                                    &mut i,
                                    lo,
                                    hi,
                                    &self.stack_extra,
                                    depth,
                                );
                            } else {
                                return self.save_step(
                                    rt::json::FrameState::InNumber(NumPhase::IntDigits),
                                    lo,
                                    hi,
                                    depth,
                                    ScanStep::Bad {
                                        at: d_end,
                                        reason: FramerError::Syntax,
                                    },
                                );
                            }
                        } else {
                            i = d_end;
                            st = rt::json::FrameState::InNumber(NumPhase::IntDigits);
                        }
                    } else if c == b'0' {
                        if i.wrapping_add(1) < n {
                            let c2: u8 = data[i.wrapping_add(1) as usize];
                            if c2 == b'.' {
                                i = i.wrapping_add(2);
                                st = rt::json::FrameState::InNumber(NumPhase::AfterDot);
                            } else if (c2 | 32) == b'e' {
                                i = i.wrapping_add(2);
                                st = rt::json::FrameState::InNumber(NumPhase::AfterExp);
                            } else if rt::json::framer_is_scalar_delim(c2, depth == 0) {
                                i = i.wrapping_add(1);
                                if depth == 0 {
                                    return self.save_step(
                                        rt::json::FrameState::WantValue,
                                        lo,
                                        hi,
                                        0,
                                        ScanStep::Done(i),
                                    );
                                }
                                st = rt::json::framer_after_value(
                                    data,
                                    n,
                                    &mut i,
                                    lo,
                                    hi,
                                    &self.stack_extra,
                                    depth,
                                );
                            } else {
                                return self.save_step(
                                    rt::json::FrameState::InNumber(NumPhase::LeadingZero),
                                    lo,
                                    hi,
                                    depth,
                                    ScanStep::Bad {
                                        at: i.wrapping_add(1),
                                        reason: FramerError::Syntax,
                                    },
                                );
                            }
                        } else {
                            i = i.wrapping_add(1);
                            st = rt::json::FrameState::InNumber(NumPhase::LeadingZero);
                        }
                    } else if c == b'-' {
                        i = i.wrapping_add(1);
                        st = rt::json::FrameState::InNumber(NumPhase::AfterMinus);
                    } else if c == b't' {
                        if n.wrapping_sub(i) >= 5
                            && load_u32_le(data, i) == 0x6575_7274
                            && rt::json::framer_is_scalar_delim(
                                data[i.wrapping_add(4) as usize],
                                depth == 0,
                            )
                        {
                            i = i.wrapping_add(4);
                            if depth == 0 {
                                return self.save_step(
                                    rt::json::FrameState::WantValue,
                                    lo,
                                    hi,
                                    0,
                                    ScanStep::Done(i),
                                );
                            }
                            st = rt::json::framer_after_value(
                                data,
                                n,
                                &mut i,
                                lo,
                                hi,
                                &self.stack_extra,
                                depth,
                            );
                        } else {
                            st = rt::json::FrameState::InLiteral {
                                kind: LitKind::True,
                                matched: 1,
                            };
                            i = i.wrapping_add(1);
                        }
                    } else if c == b'f' {
                        if n.wrapping_sub(i) >= 6
                            && load_u32_le(data, i.wrapping_add(1)) == 0x6573_6c61
                            && rt::json::framer_is_scalar_delim(
                                data[i.wrapping_add(5) as usize],
                                depth == 0,
                            )
                        {
                            i = i.wrapping_add(5);
                            if depth == 0 {
                                return self.save_step(
                                    rt::json::FrameState::WantValue,
                                    lo,
                                    hi,
                                    0,
                                    ScanStep::Done(i),
                                );
                            }
                            st = rt::json::framer_after_value(
                                data,
                                n,
                                &mut i,
                                lo,
                                hi,
                                &self.stack_extra,
                                depth,
                            );
                        } else {
                            st = rt::json::FrameState::InLiteral {
                                kind: LitKind::False,
                                matched: 1,
                            };
                            i = i.wrapping_add(1);
                        }
                    } else if c == b'n' {
                        if n.wrapping_sub(i) >= 5
                            && load_u32_le(data, i) == 0x6c6c_756e
                            && rt::json::framer_is_scalar_delim(
                                data[i.wrapping_add(4) as usize],
                                depth == 0,
                            )
                        {
                            i = i.wrapping_add(4);
                            if depth == 0 {
                                return self.save_step(
                                    rt::json::FrameState::WantValue,
                                    lo,
                                    hi,
                                    0,
                                    ScanStep::Done(i),
                                );
                            }
                            st = rt::json::framer_after_value(
                                data,
                                n,
                                &mut i,
                                lo,
                                hi,
                                &self.stack_extra,
                                depth,
                            );
                        } else {
                            st = rt::json::FrameState::InLiteral {
                                kind: LitKind::Null,
                                matched: 1,
                            };
                            i = i.wrapping_add(1);
                        }
                    } else {
                        return self.save_step(
                            rt::json::FrameState::WantValue,
                            lo,
                            hi,
                            depth,
                            ScanStep::Bad {
                                at: i,
                                reason: FramerError::Syntax,
                            },
                        );
                    }
                }
                rt::json::FrameState::ObjFirst => {
                    i = rt::json::skip_ws(data, i);
                    if i >= n {
                        return self.save_step(
                            rt::json::FrameState::ObjFirst,
                            lo,
                            hi,
                            depth,
                            if eof {
                                ScanStep::Bad {
                                    at: n,
                                    reason: FramerError::Truncated,
                                }
                            } else {
                                ScanStep::More
                            },
                        );
                    }
                    let c: u8 = data[i as usize];
                    if c == b'}' {
                        depth = depth.wrapping_sub(1);
                        i = i.wrapping_add(1);
                        if depth == 0 {
                            return self.save_step(
                                rt::json::FrameState::WantValue,
                                lo,
                                hi,
                                0,
                                ScanStep::Done(i),
                            );
                        }
                        st = rt::json::framer_after_value(
                            data,
                            n,
                            &mut i,
                            lo,
                            hi,
                            &self.stack_extra,
                            depth,
                        );
                    } else if c == b'"' {
                        let stop: u64 = rt::json::stop_at(data, i.wrapping_add(1));
                        if stop < n && data[stop as usize] == b'"' {
                            if stop.wrapping_add(1) < n
                                && data[stop.wrapping_add(1) as usize] == b':'
                            {
                                i = stop.wrapping_add(2);
                                st = rt::json::FrameState::WantValue;
                            } else {
                                i = stop.wrapping_add(1);
                                st = rt::json::FrameState::ObjColon;
                            }
                        } else {
                            i = stop;
                            st = rt::json::FrameState::InString {
                                phase: StrPhase::Plain,
                                is_key: true,
                            };
                        }
                    } else {
                        return self.save_step(
                            rt::json::FrameState::ObjFirst,
                            lo,
                            hi,
                            depth,
                            ScanStep::Bad {
                                at: i,
                                reason: FramerError::Syntax,
                            },
                        );
                    }
                }
                rt::json::FrameState::ObjKey => {
                    i = rt::json::skip_ws(data, i);
                    if i >= n {
                        return self.save_step(
                            rt::json::FrameState::ObjKey,
                            lo,
                            hi,
                            depth,
                            if eof {
                                ScanStep::Bad {
                                    at: n,
                                    reason: FramerError::Truncated,
                                }
                            } else {
                                ScanStep::More
                            },
                        );
                    }
                    if data[i as usize] != b'"' {
                        return self.save_step(
                            rt::json::FrameState::ObjKey,
                            lo,
                            hi,
                            depth,
                            ScanStep::Bad {
                                at: i,
                                reason: FramerError::Syntax,
                            },
                        );
                    }
                    let stop: u64 = rt::json::stop_at(data, i.wrapping_add(1));
                    if stop < n && data[stop as usize] == b'"' {
                        if stop.wrapping_add(1) < n && data[stop.wrapping_add(1) as usize] == b':' {
                            i = stop.wrapping_add(2);
                            st = rt::json::FrameState::WantValue;
                        } else {
                            i = stop.wrapping_add(1);
                            st = rt::json::FrameState::ObjColon;
                        }
                    } else {
                        i = stop;
                        st = rt::json::FrameState::InString {
                            phase: StrPhase::Plain,
                            is_key: true,
                        };
                    }
                }
                rt::json::FrameState::ObjColon => {
                    i = rt::json::skip_ws(data, i);
                    if i >= n {
                        return self.save_step(
                            rt::json::FrameState::ObjColon,
                            lo,
                            hi,
                            depth,
                            if eof {
                                ScanStep::Bad {
                                    at: n,
                                    reason: FramerError::Truncated,
                                }
                            } else {
                                ScanStep::More
                            },
                        );
                    }
                    if data[i as usize] != b':' {
                        return self.save_step(
                            rt::json::FrameState::ObjColon,
                            lo,
                            hi,
                            depth,
                            ScanStep::Bad {
                                at: i,
                                reason: FramerError::Syntax,
                            },
                        );
                    }
                    i = i.wrapping_add(1);
                    st = rt::json::FrameState::WantValue;
                }
                rt::json::FrameState::ObjAfter => {
                    i = rt::json::skip_ws(data, i);
                    if i >= n {
                        return self.save_step(
                            rt::json::FrameState::ObjAfter,
                            lo,
                            hi,
                            depth,
                            if eof {
                                ScanStep::Bad {
                                    at: n,
                                    reason: FramerError::Truncated,
                                }
                            } else {
                                ScanStep::More
                            },
                        );
                    }
                    let c: u8 = data[i as usize];
                    if c == b',' {
                        i = i.wrapping_add(1);
                        st = rt::json::FrameState::ObjKey;
                    } else if c == b'}' {
                        depth = depth.wrapping_sub(1);
                        i = i.wrapping_add(1);
                        if depth == 0 {
                            return self.save_step(
                                rt::json::FrameState::WantValue,
                                lo,
                                hi,
                                0,
                                ScanStep::Done(i),
                            );
                        }
                        st = rt::json::framer_after_value(
                            data,
                            n,
                            &mut i,
                            lo,
                            hi,
                            &self.stack_extra,
                            depth,
                        );
                    } else {
                        return self.save_step(
                            rt::json::FrameState::ObjAfter,
                            lo,
                            hi,
                            depth,
                            ScanStep::Bad {
                                at: i,
                                reason: FramerError::Syntax,
                            },
                        );
                    }
                }
                rt::json::FrameState::ArrFirst => {
                    i = rt::json::skip_ws(data, i);
                    if i >= n {
                        return self.save_step(
                            rt::json::FrameState::ArrFirst,
                            lo,
                            hi,
                            depth,
                            if eof {
                                ScanStep::Bad {
                                    at: n,
                                    reason: FramerError::Truncated,
                                }
                            } else {
                                ScanStep::More
                            },
                        );
                    }
                    if data[i as usize] == b']' {
                        depth = depth.wrapping_sub(1);
                        i = i.wrapping_add(1);
                        if depth == 0 {
                            return self.save_step(
                                rt::json::FrameState::WantValue,
                                lo,
                                hi,
                                0,
                                ScanStep::Done(i),
                            );
                        }
                        st = rt::json::framer_after_value(
                            data,
                            n,
                            &mut i,
                            lo,
                            hi,
                            &self.stack_extra,
                            depth,
                        );
                    } else {
                        st = rt::json::FrameState::WantValue;
                    }
                }
                rt::json::FrameState::ArrAfter => {
                    i = rt::json::skip_ws(data, i);
                    if i >= n {
                        return self.save_step(
                            rt::json::FrameState::ArrAfter,
                            lo,
                            hi,
                            depth,
                            if eof {
                                ScanStep::Bad {
                                    at: n,
                                    reason: FramerError::Truncated,
                                }
                            } else {
                                ScanStep::More
                            },
                        );
                    }
                    let c: u8 = data[i as usize];
                    if c == b',' {
                        i = i.wrapping_add(1);
                        st = rt::json::FrameState::WantValue;
                    } else if c == b']' {
                        depth = depth.wrapping_sub(1);
                        i = i.wrapping_add(1);
                        if depth == 0 {
                            return self.save_step(
                                rt::json::FrameState::WantValue,
                                lo,
                                hi,
                                0,
                                ScanStep::Done(i),
                            );
                        }
                        st = rt::json::framer_after_value(
                            data,
                            n,
                            &mut i,
                            lo,
                            hi,
                            &self.stack_extra,
                            depth,
                        );
                    } else {
                        return self.save_step(
                            rt::json::FrameState::ArrAfter,
                            lo,
                            hi,
                            depth,
                            ScanStep::Bad {
                                at: i,
                                reason: FramerError::Syntax,
                            },
                        );
                    }
                }
                rt::json::FrameState::InString { phase, is_key } => {
                    let mut ph: StrPhase = phase;
                    match rt::json::framer_scan_string(data, &mut i, &mut ph, eof) {
                        ScanStep::Done(end) => {
                            i = end;
                            if is_key {
                                st = rt::json::FrameState::ObjColon;
                            } else if depth == 0 {
                                return self.save_step(
                                    rt::json::FrameState::WantValue,
                                    lo,
                                    hi,
                                    0,
                                    ScanStep::Done(i),
                                );
                            } else {
                                st = rt::json::framer_after_value(
                                    data,
                                    n,
                                    &mut i,
                                    lo,
                                    hi,
                                    &self.stack_extra,
                                    depth,
                                );
                            }
                        }
                        ScanStep::More => {
                            return self.save_step(
                                rt::json::FrameState::InString { phase: ph, is_key },
                                lo,
                                hi,
                                depth,
                                ScanStep::More,
                            );
                        }
                        ScanStep::Bad { at, reason } => {
                            return self.save_step(
                                rt::json::FrameState::InString { phase: ph, is_key },
                                lo,
                                hi,
                                depth,
                                ScanStep::Bad { at, reason },
                            );
                        }
                    }
                }
                rt::json::FrameState::InLiteral { kind, matched } => {
                    let word_text__ = rt::json::framer_literal_word(kind);
                    let word = word_text__.as_bytes();
                    let mut m: u64 = matched as u64;
                    while m < word.len() as u64 {
                        if i >= n {
                            return self.save_step(
                                rt::json::FrameState::InLiteral {
                                    kind,
                                    matched: m as u8,
                                },
                                lo,
                                hi,
                                depth,
                                if eof {
                                    ScanStep::Bad {
                                        at: n,
                                        reason: FramerError::Truncated,
                                    }
                                } else {
                                    ScanStep::More
                                },
                            );
                        }
                        if data[i as usize] != word[m as usize] {
                            return self.save_step(
                                rt::json::FrameState::InLiteral {
                                    kind,
                                    matched: m as u8,
                                },
                                lo,
                                hi,
                                depth,
                                ScanStep::Bad {
                                    at: i,
                                    reason: FramerError::Syntax,
                                },
                            );
                        }
                        m = m.wrapping_add(1);
                        i = i.wrapping_add(1);
                    }
                    if i >= n {
                        if eof {
                            if depth == 0 {
                                return self.save_step(
                                    rt::json::FrameState::WantValue,
                                    lo,
                                    hi,
                                    0,
                                    ScanStep::Done(i),
                                );
                            }
                            st = if rt::json::framer_stack_is_obj(
                                lo,
                                hi,
                                &self.stack_extra,
                                depth.wrapping_sub(1),
                            ) {
                                rt::json::FrameState::ObjAfter
                            } else {
                                rt::json::FrameState::ArrAfter
                            };
                        } else {
                            return self.save_step(
                                rt::json::FrameState::InLiteral {
                                    kind,
                                    matched: m as u8,
                                },
                                lo,
                                hi,
                                depth,
                                ScanStep::More,
                            );
                        }
                    } else if rt::json::framer_is_scalar_delim(data[i as usize], depth == 0) {
                        if depth == 0 {
                            return self.save_step(
                                rt::json::FrameState::WantValue,
                                lo,
                                hi,
                                0,
                                ScanStep::Done(i),
                            );
                        }
                        st = rt::json::framer_after_value(
                            data,
                            n,
                            &mut i,
                            lo,
                            hi,
                            &self.stack_extra,
                            depth,
                        );
                    } else {
                        return self.save_step(
                            rt::json::FrameState::InLiteral {
                                kind,
                                matched: m as u8,
                            },
                            lo,
                            hi,
                            depth,
                            ScanStep::Bad {
                                at: i,
                                reason: FramerError::Syntax,
                            },
                        );
                    }
                }
                rt::json::FrameState::InNumber(phase) => {
                    let mut ph: NumPhase = phase;
                    loop {
                        if matches!(
                            ph,
                            NumPhase::IntDigits | NumPhase::FracDigits | NumPhase::ExpDigits
                        ) {
                            i = rt::json::digit_run_end(data, i);
                        }
                        if i >= n {
                            let accepting: bool = matches!(
                                ph,
                                NumPhase::LeadingZero
                                    | NumPhase::IntDigits
                                    | NumPhase::FracDigits
                                    | NumPhase::ExpDigits
                            );
                            if eof {
                                if accepting {
                                    if depth == 0 {
                                        return self.save_step(
                                            rt::json::FrameState::WantValue,
                                            lo,
                                            hi,
                                            0,
                                            ScanStep::Done(i),
                                        );
                                    }
                                    st = if rt::json::framer_stack_is_obj(
                                        lo,
                                        hi,
                                        &self.stack_extra,
                                        depth.wrapping_sub(1),
                                    ) {
                                        rt::json::FrameState::ObjAfter
                                    } else {
                                        rt::json::FrameState::ArrAfter
                                    };
                                    break;
                                }
                                return self.save_step(
                                    rt::json::FrameState::InNumber(ph),
                                    lo,
                                    hi,
                                    depth,
                                    ScanStep::Bad {
                                        at: n,
                                        reason: FramerError::Truncated,
                                    },
                                );
                            }
                            return self.save_step(
                                rt::json::FrameState::InNumber(ph),
                                lo,
                                hi,
                                depth,
                                ScanStep::More,
                            );
                        }
                        let c: u8 = data[i as usize];
                        match ph {
                            NumPhase::AfterMinus => {
                                if c == b'0' {
                                    ph = NumPhase::LeadingZero;
                                    i = i.wrapping_add(1);
                                } else if c >= b'1' && c <= b'9' {
                                    ph = NumPhase::IntDigits;
                                    i = i.wrapping_add(1);
                                } else {
                                    return self.save_step(
                                        rt::json::FrameState::InNumber(ph),
                                        lo,
                                        hi,
                                        depth,
                                        ScanStep::Bad {
                                            at: i,
                                            reason: FramerError::Syntax,
                                        },
                                    );
                                }
                            }
                            NumPhase::LeadingZero | NumPhase::IntDigits => {
                                if c == b'.' {
                                    ph = NumPhase::AfterDot;
                                    i = i.wrapping_add(1);
                                } else if (c | 32) == b'e' {
                                    ph = NumPhase::AfterExp;
                                    i = i.wrapping_add(1);
                                } else if rt::json::framer_is_scalar_delim(c, depth == 0) {
                                    if depth == 0 {
                                        return self.save_step(
                                            rt::json::FrameState::WantValue,
                                            lo,
                                            hi,
                                            0,
                                            ScanStep::Done(i),
                                        );
                                    }
                                    st = rt::json::framer_after_value(
                                        data,
                                        n,
                                        &mut i,
                                        lo,
                                        hi,
                                        &self.stack_extra,
                                        depth,
                                    );
                                    break;
                                } else {
                                    return self.save_step(
                                        rt::json::FrameState::InNumber(ph),
                                        lo,
                                        hi,
                                        depth,
                                        ScanStep::Bad {
                                            at: i,
                                            reason: FramerError::Syntax,
                                        },
                                    );
                                }
                            }
                            NumPhase::AfterDot => {
                                if rt::json::framer_is_digit(c) {
                                    ph = NumPhase::FracDigits;
                                    i = i.wrapping_add(1);
                                } else {
                                    return self.save_step(
                                        rt::json::FrameState::InNumber(ph),
                                        lo,
                                        hi,
                                        depth,
                                        ScanStep::Bad {
                                            at: i,
                                            reason: FramerError::Syntax,
                                        },
                                    );
                                }
                            }
                            NumPhase::FracDigits => {
                                if (c | 32) == b'e' {
                                    ph = NumPhase::AfterExp;
                                    i = i.wrapping_add(1);
                                } else if rt::json::framer_is_scalar_delim(c, depth == 0) {
                                    if depth == 0 {
                                        return self.save_step(
                                            rt::json::FrameState::WantValue,
                                            lo,
                                            hi,
                                            0,
                                            ScanStep::Done(i),
                                        );
                                    }
                                    st = rt::json::framer_after_value(
                                        data,
                                        n,
                                        &mut i,
                                        lo,
                                        hi,
                                        &self.stack_extra,
                                        depth,
                                    );
                                    break;
                                } else {
                                    return self.save_step(
                                        rt::json::FrameState::InNumber(ph),
                                        lo,
                                        hi,
                                        depth,
                                        ScanStep::Bad {
                                            at: i,
                                            reason: FramerError::Syntax,
                                        },
                                    );
                                }
                            }
                            NumPhase::AfterExp => {
                                if c == b'+' || c == b'-' {
                                    ph = NumPhase::AfterExpSign;
                                    i = i.wrapping_add(1);
                                } else if rt::json::framer_is_digit(c) {
                                    ph = NumPhase::ExpDigits;
                                    i = i.wrapping_add(1);
                                } else {
                                    return self.save_step(
                                        rt::json::FrameState::InNumber(ph),
                                        lo,
                                        hi,
                                        depth,
                                        ScanStep::Bad {
                                            at: i,
                                            reason: FramerError::Syntax,
                                        },
                                    );
                                }
                            }
                            NumPhase::AfterExpSign => {
                                if rt::json::framer_is_digit(c) {
                                    ph = NumPhase::ExpDigits;
                                    i = i.wrapping_add(1);
                                } else {
                                    return self.save_step(
                                        rt::json::FrameState::InNumber(ph),
                                        lo,
                                        hi,
                                        depth,
                                        ScanStep::Bad {
                                            at: i,
                                            reason: FramerError::Syntax,
                                        },
                                    );
                                }
                            }
                            NumPhase::ExpDigits => {
                                if rt::json::framer_is_scalar_delim(c, depth == 0) {
                                    if depth == 0 {
                                        return self.save_step(
                                            rt::json::FrameState::WantValue,
                                            lo,
                                            hi,
                                            0,
                                            ScanStep::Done(i),
                                        );
                                    }
                                    st = rt::json::framer_after_value(
                                        data,
                                        n,
                                        &mut i,
                                        lo,
                                        hi,
                                        &self.stack_extra,
                                        depth,
                                    );
                                    break;
                                } else {
                                    return self.save_step(
                                        rt::json::FrameState::InNumber(ph),
                                        lo,
                                        hi,
                                        depth,
                                        ScanStep::Bad {
                                            at: i,
                                            reason: FramerError::Syntax,
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// std/json/framer.blood
impl Framer {
    #[inline(always)]
    pub(crate) fn save_step(
        &mut self,
        st: rt::json::FrameState,
        lo: u64,
        hi: u64,
        depth: u64,
        step: ScanStep,
    ) -> ScanStep {
        self.state = st;
        self.stack_lo = lo;
        self.stack_hi = hi;
        self.depth = depth;
        step
    }
}
