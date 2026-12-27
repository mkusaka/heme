//! Cuts the input into events, whatever pieces it arrives in.
use super::escape::{Step, escape};
use super::replies::{self, Lead, lead};
use super::*;

/// Most bytes of an unfinished key that are kept aside while something else interrupts it.
pub(crate) const MAX_SAVED: usize = 256;
/// Longest reply that is understood.
const MAX_REPLY: usize = 128;
const PASTE_END: &[u8] = b"\x1b[201~";
const INTERRUPT: u8 = 3;

/// What is being read. Times are in nanoseconds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Key,
    Paste {
        body: usize,
        deadline: u64,
        seen: usize,
    },
    String {
        reply: Reply,
        deadline: u64,
    },
    /// Skipping the rest of a sequence that is too long.
    Drain {
        deadline: u64,
    },
}

impl Mode {
    pub fn deadline(&self) -> u64 {
        match *self {
            Mode::Key => 0,
            Mode::Paste { deadline, .. }
            | Mode::String { deadline, .. }
            | Mode::Drain { deadline } => deadline,
        }
    }

    /// Whether the mode is another one or has another deadline.
    fn differs(&self, other: &Mode) -> bool {
        std::mem::discriminant(self) != std::mem::discriminant(other)
            || self.deadline() != other.deadline()
    }

    pub fn deadline_mut(&mut self) -> Option<&mut u64> {
        match self {
            Mode::Key => None,
            Mode::Paste { deadline, .. }
            | Mode::String { deadline, .. }
            | Mode::Drain { deadline } => Some(deadline),
        }
    }
}

/// At most `N` items in place, so that decoding never allocates. Items beyond that are dropped.
#[derive(Clone, Copy)]
pub(crate) struct Few<T, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy + Default, const N: usize> Few<T, N> {
    pub fn new() -> Few<T, N> {
        Few {
            items: [T::default(); N],
            len: 0,
        }
    }

    pub fn extend(&mut self, more: &[T]) {
        let n = more.len().min(N - self.len);
        self.items[self.len..self.len + n].copy_from_slice(&more[..n]);
        self.len += n;
    }

    pub fn drop_first(&mut self, n: usize) {
        self.items.copy_within(n..self.len, 0);
        self.len -= n;
    }
}

impl<T, const N: usize> std::ops::Deref for Few<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.items[..self.len]
    }
}

/// Position in a buffer that the caller appends to.
pub(crate) struct Decoder {
    /// Everything before this has been decoded.
    pub at: usize,
    /// How far the current string has been searched for its end.
    pub scan: usize,
    pub mode: Mode,
    /// The current string or paste is too long, so its bytes are dropped.
    pub overflow: bool,
    /// The last byte of the string was an escape.
    escaped: bool,
    pub saved: Few<u8, MAX_SAVED>,
    pub form: Form,
    /// Further characters that one key typed.
    pub text: Few<u32, { MAX_CSI / 2 }>,
    text_mods: u8,
    text_kind: KeyKind,
    /// Whether the cell size came from the system or from the terminal.
    pub cell_from_host: bool,
    /// The last host report also said that the process was suspended.
    pub resumed: bool,
}

fn find(b: &[u8], from: usize, want: &[u8]) -> usize {
    let hit = b[from.min(b.len())..].iter().position(|c| want.contains(c));
    hit.map_or(b.len(), |i| from + i)
}

/// Length of the start of a paste's end marker that ends `b[body..]`.
pub(crate) fn paste_tail(b: &[u8], body: usize) -> usize {
    let most = b.len().saturating_sub(body).min(5);
    (1..=most)
        .rev()
        .find(|k| b.ends_with(&PASTE_END[..*k]))
        .unwrap_or(0)
}

impl Decoder {
    pub fn new() -> Decoder {
        Decoder {
            at: 0,
            scan: 0,
            mode: Mode::Key,
            overflow: false,
            escaped: false,
            saved: Few::new(),
            form: Form::default(),
            text: Few::new(),
            text_mods: 0,
            text_kind: KeyKind::Press,
            cell_from_host: false,
            resumed: false,
        }
    }

    /// Whether nothing unfinished is being read.
    pub fn is_idle(&self) -> bool {
        self.mode == Mode::Key && self.saved.is_empty()
    }

    pub fn in_string(&self) -> bool {
        matches!(self.mode, Mode::String { .. })
    }

    pub fn paste_deadline(&self) -> Option<u64> {
        match self.mode {
            Mode::Paste { deadline, .. } => Some(deadline),
            _ => None,
        }
    }

    /// Whether a paste is open whose time is not over.
    pub fn in_paste(&self, now: u64) -> bool {
        self.paste_deadline().is_some_and(|d| now < d)
    }

    /// Forgets the text of an open paste except for what may be the start of its end marker.
    pub fn drop_paste(&mut self, b: &[u8]) {
        if let Mode::Paste { body, .. } = &mut self.mode {
            let keep = paste_tail(b, *body);
            let to = if b.len() > *body + keep {
                b.len() - keep
            } else {
                *body
            };
            if to > self.at {
                (self.at, self.scan, self.overflow) = (to, to, true);
                *body = to;
            }
        }
    }

    /// Drops the bytes that have been decoded and returns how many.
    pub fn compact(&mut self, b: &mut Vec<u8>) -> usize {
        let n = std::mem::take(&mut self.at).min(b.len());
        b.drain(..n);
        self.scan = self.scan.saturating_sub(n);
        if let Mode::Paste { body, seen, .. } = &mut self.mode {
            *body = body.saturating_sub(n);
            *seen = seen.saturating_sub(n);
        }
        n
    }

    pub fn has_text(&self) -> bool {
        !self.text.is_empty()
    }

    /// Ends a string or paste at `at`.
    pub fn end_string(&mut self, at: usize) {
        self.at = at;
        self.scan = 0;
        self.mode = Mode::Key;
        (self.overflow, self.escaped) = (false, false);
    }

    fn paste_event(&mut self, start: usize, body: usize, stop: usize, end: usize) -> Event {
        let over = self.overflow || stop.saturating_sub(body) > MAX_PASTE;
        self.end_string(end);
        if over {
            unknown(start, end)
        } else {
            Event::Paste {
                at: body,
                len: stop - body,
            }
        }
    }

    pub fn paste(&mut self, b: &[u8], body: usize, deadline: u64, last: bool) -> Option<Event> {
        let mut i = self.scan.max(body);
        let stop = loop {
            let stops: &[u8] = if self.overflow { b"\x1b" } else { b"\x03\x1b" };
            let hit = find(b, i, stops);
            if hit == b.len() || b[hit..].starts_with(PASTE_END) {
                break hit;
            }
            self.overflow |= b[hit] == INTERRUPT;
            i = hit + 1;
        };
        let start = self.at;
        if stop < b.len() {
            return Some(self.paste_event(start, body, stop, stop + PASTE_END.len()));
        }
        if last {
            return Some(self.paste_event(start, body, b.len(), b.len()));
        }
        let tail = b.len().saturating_sub(5);
        let long = b.len() > body && b.len() - body - paste_tail(b, body) > MAX_PASTE;
        if self.overflow || long {
            self.overflow = true;
            self.at = self.at.max(tail.max(body));
            self.scan = self.at;
        } else {
            self.scan = tail.max(body);
        }
        self.mode = Mode::Paste {
            body: if self.overflow { self.at } else { body },
            deadline,
            seen: b.len(),
        };
        None
    }

    fn string(&mut self, b: &[u8], reply: Reply) -> Option<Event> {
        let start = self.at;
        let bel = reply.allows_bel();
        let stops: &[u8] = if bel { b"\x03\x1b\x07" } else { b"\x03\x1b" };
        let mut i = self.scan;
        while i < b.len() {
            if !self.escaped {
                i = find(b, i, stops);
                if i == b.len() {
                    self.overflow |= b.len().saturating_sub(start) > MAX_REPLY;
                    break;
                }
            }
            let c = b[i];
            if c == INTERRUPT {
                self.end_string(i + 1);
                return Some(control(c));
            }
            self.overflow |= i.saturating_sub(start) >= MAX_REPLY;
            let terminated = self.escaped && c == b'\\';
            if terminated || bel && c == 7 {
                let end = if terminated {
                    i.saturating_sub(1).max(start)
                } else {
                    i
                };
                let event = if self.overflow {
                    unknown(start, i + 1)
                } else {
                    replies::event(reply, &b[start..end], start, i + 1)
                };
                self.end_string(i + 1);
                return Some(event);
            }
            self.escaped = c == 0x1B;
            i += 1;
        }
        self.scan = b.len();
        if self.overflow {
            self.at = b.len();
        }
        None
    }

    fn drain(&mut self, b: &[u8], start: usize, from: usize, x: &Pass) -> Option<Event> {
        let end = b[from..]
            .iter()
            .position(|c| !(0x20..0x40).contains(c))
            .map(|i| from + i);
        let stop = match end {
            Some(i) if (0x40..0x7F).contains(&b[i]) => i + 1,
            Some(i) => i,
            None => {
                self.at = b.len();
                if x.last {
                    self.scan = 0;
                    self.mode = Mode::Key;
                    return (b.len() > start).then(|| unknown(start, b.len()));
                }
                self.scan = b.len();
                self.mode = Mode::Drain {
                    deadline: x.drain_deadline,
                };
                return None;
            }
        };
        (self.at, self.scan, self.mode) = (stop, 0, Mode::Key);
        if stop > start {
            Some(unknown(start, stop))
        } else {
            self.key(b, x)
        }
    }

    /// Decodes a key from the bytes set aside and then `tail`.
    pub fn step(&self, tail: &[u8], last: bool, host: bool) -> Option<(Step, usize)> {
        let mut joined;
        let b = if self.saved.is_empty() {
            tail
        } else {
            joined = Few::<u8, { MAX_SAVED + 1 }>::new();
            joined.extend(&self.saved);
            joined.extend(tail);
            &joined
        };
        match b.first() {
            None => None,
            Some(0x1B) => escape(b, last, &self.form, host),
            Some(_) => plain(b, 0, 0, last).map(|(e, n)| (Step::Event(e), n)),
        }
    }

    pub fn take(&mut self, b: &[u8], step: Step, len: usize, x: &Pass) -> Option<Event> {
        let base = self.at;
        let saved = self.saved.len();
        self.saved.drop_first(len.min(saved));
        let end = base + len.saturating_sub(saved);
        if let Step::PasteStart = step {
            // The marker counts as part of a paste that turns out to be too long.
            let deadline = x.now.saturating_add(PASTE_TIMEOUT);
            return self.paste(b, end, deadline, x.last);
        }
        self.at = end;
        match step {
            Step::Drain => {
                let x = Pass {
                    drain_deadline: x.now.saturating_add(REPLY_TIMEOUT),
                    ..*x
                };
                self.drain(b, base, self.at, &x)
            }
            Step::PasteStart => None,
            Step::Event(Event::Unknown { at, .. }) => {
                Some(unknown(base + at.saturating_sub(saved), self.at))
            }
            Step::Event(e) => Some(e),
        }
    }

    /// A reply or report starts at `at`, perhaps inside a key whose bytes are set aside.
    fn interrupt(&mut self, b: &[u8], at: usize, lead: Lead, x: &Pass) -> Option<Event> {
        if at > self.at && self.saved.len() + at - self.at <= MAX_SAVED {
            self.saved.extend(&b[self.at..at]);
        }
        self.at = at;
        match lead {
            Lead::String(reply) => {
                self.mode = Mode::String {
                    reply,
                    deadline: x.now.saturating_add(REPLY_TIMEOUT),
                };
                self.scan = at + reply.prefix_len();
                self.string(b, reply)
            }
            Lead::Report {
                event,
                end,
                resumed,
            } => {
                self.at = end;
                self.resumed |= resumed;
                Some(event)
            }
            _ => None,
        }
    }

    fn key(&mut self, b: &[u8], x: &Pass) -> Option<Event> {
        let start = self.at;
        let end = b.len().min(start + MAX_SAVED + 1 - self.saved.len());
        let mut i = start;
        loop {
            let hit = find(&b[..end], i, b"\x1b");
            if hit >= end {
                let (step, n) = self.step(&b[start..end], x.last, x.host)?;
                return self.take(b, step, n, x);
            }
            if let Some((step, n)) = self.step(&b[start..hit], false, x.host) {
                return self.take(b, step, n, x);
            }
            match lead(b, hit, x.last, &self.form, x.host) {
                Lead::Wait => return None,
                Lead::Key => i = hit + 1,
                other => return self.interrupt(b, hit, other, x),
            }
        }
    }

    /// Gives up on a string or paste whose time is over.
    pub fn expire(&mut self, now: u64) {
        let deadline = self.mode.deadline();
        match self.mode {
            Mode::Key => {}
            _ if now < deadline => {}
            Mode::Paste { seen, .. } => self.end_string(seen),
            _ => self.end_string(self.scan),
        }
    }

    /// The next event in `b`. `last` means that no more bytes are expected soon.
    pub fn next(&mut self, b: &[u8], last: bool, now: u64, host: bool) -> Option<Event> {
        self.resumed = false;
        if let Some(code) = self.text.first().copied() {
            self.text.drop_first(1);
            return Some(Event::Key {
                code,
                mods: self.text_mods,
                kind: self.text_kind,
                key: 0,
                us_key: None,
            });
        }
        // Keys that are one character need none of what follows.
        if self.mode == Mode::Key && self.saved.is_empty() {
            let first = *b.get(self.at)?;
            if first != 0x1B
                && let Some((e, n)) = plain(b, self.at, 0, false)
                && (!matches!(e, Event::Unknown { .. }) || !(0xC2..0xF5).contains(&first))
            {
                self.at = n;
                return Some(e);
            }
        }
        self.expire(now);
        // The caller may have put a shorter buffer in place.
        self.at = self.at.min(b.len());
        let x = Pass {
            last,
            now,
            host,
            drain_deadline: self.mode.deadline(),
        };
        let (start, saved) = (self.at, self.saved);
        let event = match self.mode {
            Mode::Key => self.key(b, &x),
            Mode::String { reply, .. } => self.string(b, reply),
            Mode::Paste { body, deadline, .. } => self.paste(b, body, deadline, last),
            Mode::Drain { .. } => self.drain(b, self.at, self.at, &x),
        };
        self.learn(event?);
        if let Some(Event::Key { mods, kind, .. }) = event
            && self.saved.is_empty()
            && self.at > start
            && b[self.at - 1] == b'u'
        {
            (self.text_mods, self.text_kind) = (mods, kind);
            let mut all = Few::<u8, { MAX_SAVED + 1 }>::new();
            all.extend(&saved);
            all.extend(&b[start..self.at]);
            self.queue_text(&all);
        }
        event
    }

    /// Queues the characters after the first that a Kitty key event typed.
    pub fn queue_text(&mut self, b: &[u8]) {
        let body = &b[..b.len() - 1];
        let Some(text) = body.split(|c| *c == b';').nth(2) else {
            return;
        };
        for part in text.split(|c| *c == b':').skip(1) {
            let digits = part.iter().filter(|c| c.is_ascii_digit());
            let c = digits.fold(0u64, |v, d| {
                if v > 0x10FFFF {
                    v
                } else {
                    v * 10 + (d - b'0') as u64
                }
            });
            if is_text(c) {
                self.text.extend(&[c as u32]);
            }
        }
    }

    /// Keeps the facts in `event` that later input depends on.
    pub fn learn(&mut self, event: Event) {
        let form = &mut self.form;
        match event {
            Event::Mode { mode: 1016, value } => form.pixels = matches!(value, 1 | 3),
            Event::KittyFlags(flags) => {
                form.kitty = flags & 1 != 0;
                form.us_keys = flags & 4 != 0;
            }
            Event::Mouse {
                kind,
                button: button @ 0..3,
                ..
            } => match kind {
                MouseKind::Press => form.held_buttons |= 1 << button,
                MouseKind::Release => form.held_buttons &= !(1 << button),
                _ => {}
            },
            Event::Resize {
                cols,
                rows,
                width,
                height,
                inband,
            } if cols > 0 && rows > 0 => {
                let (cols, rows) = (cols as u32, rows as u32);
                if width >= cols && height >= rows {
                    form.cell = (width / cols, height / rows);
                    self.cell_from_host = !inband;
                } else if inband || self.cell_from_host {
                    form.cell = (0, 0);
                    self.cell_from_host = false;
                }
            }
            _ => {}
        }
    }

    /// When waiting for more input should end, or zero.
    pub fn deadline(&self, len: usize, last: bool, now: u64) -> u64 {
        match self.mode {
            Mode::Key if !last && (self.at < len || !self.saved.is_empty()) => {
                now.saturating_add(ESC_TIMEOUT)
            }
            mode => mode.deadline(),
        }
    }
}

/// How the input is read in one step.
pub(crate) struct Pass {
    pub last: bool,
    pub now: u64,
    pub host: bool,
    pub drain_deadline: u64,
}

/// A decoder with the time at which it gives up waiting.
pub struct InputStream {
    pub(crate) decoder: Decoder,
    /// How many bytes the last call saw.
    pub(crate) observed: usize,
    /// When to call `decode` again without new input, or zero.
    pub deadline: u64,
}

impl Default for InputStream {
    fn default() -> InputStream {
        InputStream::new()
    }
}

impl InputStream {
    pub fn new() -> InputStream {
        InputStream {
            decoder: Decoder::new(),
            observed: 0,
            deadline: 0,
        }
    }

    /// How many of the bytes have been decoded.
    pub fn position(&self) -> usize {
        self.decoder.at
    }

    pub fn form(&self) -> Form {
        self.decoder.form
    }

    /// Whether a lone escape at the end of `b` has to be read as the start of a string.
    pub(crate) fn has_promotable(&self, b: &[u8]) -> bool {
        let d = &self.decoder;
        if d.mode != Mode::Key || d.has_text() || d.at >= b.len() {
            return false;
        }
        let end = b.len().min(d.at + MAX_SAVED + 1 - d.saved.len());
        let mut i = d.at;
        loop {
            let hit = find(&b[..end], i, b"\x1b");
            if hit >= end || d.step(&b[d.at..hit], false, false).is_some() {
                return false;
            }
            match lead(b, hit, false, &d.form, false) {
                Lead::Wait => {
                    return matches!(lead(b, hit, true, &d.form, false), Lead::String(_));
                }
                Lead::Key => i = hit + 1,
                _ => return false,
            }
        }
    }

    /// Ends whatever is open, because a host report follows it. Returns its deadline.
    fn close_mode(&mut self) -> u64 {
        let d = &mut self.decoder;
        let deadline = d.mode.deadline();
        let at = match d.mode {
            Mode::Paste { seen, .. } => seen,
            _ => d.scan,
        };
        d.end_string(at.min(self.observed));
        deadline
    }

    /// Input that was unfinished when a host report arrived is finished first.
    fn before_report(&mut self, b: &[u8], now: u64) -> Option<Event> {
        let seen = self.observed;
        let b = &b[..seen];
        let mut due = self.deadline;
        let mut expired = false;
        for _ in 0..2 {
            let d = &self.decoder;
            if d.mode != Mode::Key {
                due = self.close_mode();
                expired = true;
                continue;
            }
            if d.at >= seen && d.saved.is_empty() {
                return None;
            }
            let escape = d.saved.first() == Some(&0x1B) || b[d.at.min(seen)..].contains(&0x1B);
            if !expired && !escape && (due == 0 || now < due) {
                return None;
            }
            let at = if due != 0 && now >= due { due } else { now };
            let before = d.mode;
            let mut event = self.decoder.next(b, false, at, false);
            if event.is_none() && !self.decoder.mode.differs(&before) {
                event = self.decoder.next(b, true, at, false);
            }
            if event.is_some() {
                return event;
            }
            if self.decoder.mode == Mode::Key {
                return None;
            }
            due = self.close_mode();
            expired = true;
        }
        None
    }

    /// The next event in `b`, which starts where the last `compact` left it. `host` means that
    /// the new bytes are a report that the host made up.
    pub fn decode(&mut self, b: &[u8], now: u64, host: bool) -> Option<Event> {
        let unchanged = self.observed == b.len();
        self.observed = self.observed.min(b.len());
        if self.decoder.has_text() {
            return self.decoder.next(b, false, now, false);
        }
        let d = &self.decoder;
        let pending = d.at < self.observed || !d.saved.is_empty() || d.mode != Mode::Key;
        if host && pending && self.observed < b.len() {
            let report = &b[self.observed..];
            if report.starts_with(b"\x1b[=") && Csi::parse(report, 2).is_host_report() {
                let event = self.before_report(b, now);
                if event.is_some() {
                    let d = &self.decoder;
                    if d.at >= self.observed && d.saved.is_empty() && !d.has_text() {
                        self.deadline = d.deadline(b.len(), false, now);
                        self.observed = b.len();
                    }
                    return event;
                }
            }
        }
        let due = self.deadline != 0 && now >= self.deadline;
        let before = self.decoder.mode;
        if before == Mode::Key && due && self.has_promotable(&b[..self.observed]) {
            // The time for a key is over, so what looks like a string is read as one.
            let deadline = self.deadline;
            self.decoder
                .next(&b[..self.observed], true, deadline, false);
        }
        let expired = unchanged && due;
        let mut event = self.decoder.next(b, false, now, host);
        let changed = self.decoder.mode.differs(&before);
        let flush = expired && event.is_none() && !changed;
        if flush {
            event = self.decoder.next(b, true, now, host);
        }
        if event.is_some() || !unchanged || self.deadline == 0 || expired || changed {
            let done = flush && event.is_none();
            self.deadline = self.decoder.deadline(b.len(), done, now);
        }
        self.observed = b.len();
        event
    }

    /// When to stop waiting for input in a wait that would end at `until`, or never when both
    /// are zero.
    pub fn wait_deadline(&self, until: u64) -> u64 {
        match (self.deadline, until) {
            (0, t) | (t, 0) => t,
            (a, b) => a.min(b),
        }
    }

    /// Records a resize that the system reported.
    pub(crate) fn note_size(&mut self, event: Event) {
        self.decoder.learn(event);
    }

    /// Drops the bytes that have been decoded.
    pub fn compact(&mut self, b: &mut Vec<u8>) {
        let n = self.decoder.compact(b);
        self.observed = self.observed.saturating_sub(n).min(b.len());
    }
}
