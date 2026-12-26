//! The state between a `Host` and a program that draws a whole screen: it learns from the
//! terminal's replies, follows its size, and encodes frames.
use crate::caps::Caps;
use crate::encode::Encoder;
use crate::grid::Grid;
use crate::host::{Host, Modes};
use crate::input::{Event, InputStream, MAX_COLS, MAX_ROWS, size_event};

/// Every enhancement of the Kitty keyboard protocol.
const KITTY_ALL: u8 = 31;

pub struct Runtime {
    pub grid: Grid,
    pub(crate) encoder: Encoder,
    pub caps: Caps,
    pub modes: Modes,
    pub(crate) keys: InputStream,
    input: Vec<u8>,
    /// Ends of the parts of `input` that are not decoded yet, and whether each is a host report.
    pub(crate) parts: Vec<(usize, bool)>,
    /// The last size came from the terminal, which then sends all others too.
    inband: bool,
    resumed: bool,
    /// The screen has to be drawn again.
    pub dirty: bool,
}

impl Runtime {
    /// `size` holds columns, rows, and then both in pixels.
    pub fn new(size: (u16, u16, u16, u16), caps: Caps) -> Runtime {
        let cells = |n: u16, max: usize| (n as usize).clamp(1, max);
        let mut grid = Grid::new(cells(size.0, MAX_COLS), cells(size.1, MAX_ROWS));
        grid.glyphs = caps.glyphs;
        grid.width_method = caps.width_method;
        let mut encoder = Encoder::new(false);
        encoder.follow(&caps);
        encoder.rows_clamped = size.1 as usize > MAX_ROWS;
        let mut rt = Runtime {
            grid,
            encoder,
            modes: Modes::new(if caps.kitty_keyboard { KITTY_ALL } else { 0 }),
            caps,
            keys: InputStream::new(),
            input: vec![],
            parts: vec![],
            inband: false,
            resumed: false,
            dirty: true,
        };
        let event = size_event(size);
        rt.keys.note_size(event);
        rt.modes.hear(event, rt.keys.form());
        rt
    }

    /// What the input so far says about how to read more of it.
    pub fn form(&self) -> crate::input::Form {
        self.keys.form()
    }

    /// Whether frames are wrapped in a synchronized update.
    pub fn is_synchronized(&self) -> bool {
        self.encoder.sync
    }

    /// When `decode` has to be called again even without new input, or zero.
    pub fn deadline(&self) -> u64 {
        self.keys.deadline
    }

    /// When to stop waiting for input in a wait that would end at `until`.
    pub fn wait_deadline(&self, until: u64) -> u64 {
        self.keys.wait_deadline(until)
    }

    /// Decodes `bytes` after what was left over before.
    pub fn decode(&mut self, bytes: &[u8], report: bool, now: u64) -> Vec<Event> {
        self.append(bytes, report);
        self.drain(now)
    }

    pub(crate) fn append(&mut self, bytes: &[u8], report: bool) {
        let before = self.input.len();
        self.keys.compact(&mut self.input);
        let dropped = before - self.input.len();
        self.parts.retain_mut(|p| {
            p.0 = p.0.saturating_sub(dropped);
            p.0 > 0
        });
        let old = self.input.len();
        self.input.extend_from_slice(bytes);
        if !bytes.is_empty() && (report || !self.parts.is_empty()) {
            if old > self.parts.last().map_or(self.keys.observed, |p| p.0) {
                self.parts.push((old, false));
            }
            match self.parts.last_mut() {
                Some(p) if p.1 == report => p.0 = self.input.len(),
                _ => self.parts.push((self.input.len(), report)),
            }
        }
    }

    pub(crate) fn drain(&mut self, now: u64) -> Vec<Event> {
        let mut parts = std::mem::take(&mut self.parts);
        if parts.last().is_none_or(|p| p.0 < self.input.len()) {
            parts.push((self.input.len(), false));
        }
        let mut events = vec![];
        for (end, report) in parts {
            while let Some(e) = self.keys.decode(&self.input[..end], now, report) {
                self.resumed |= self.keys.decoder.resumed;
                events.push(e);
            }
        }
        events
    }

    fn resize(&mut self, cols: usize, rows: usize, clamped: bool) {
        self.grid.resize(cols, rows);
        self.encoder.rows_clamped = clamped;
        self.encoder.forget();
        self.dirty = true;
    }

    /// Learns from an event before the program sees it.
    pub fn route(&mut self, event: Event) {
        if !matches!(event, Event::Background { .. }) {
            self.modes.hear(event, self.keys.form());
        }
        match event {
            Event::Resize {
                cols, rows, inband, ..
            } => {
                let resumed = std::mem::take(&mut self.resumed);
                let clamped = rows > MAX_ROWS;
                let same = (cols, rows) == (self.grid.cols, self.grid.rows);
                if cols == 0 || rows == 0 {
                    if resumed {
                        let clamped = self.encoder.rows_clamped;
                        self.resize(self.grid.cols, self.grid.rows, clamped);
                    }
                } else if !same {
                    self.resize(cols, rows, clamped);
                    self.inband = inband;
                } else if inband && !resumed {
                    self.encoder.rows_clamped = clamped;
                    self.inband = true;
                } else if resumed || !self.inband {
                    // The terminal may have been cleared even though its size is the same.
                    self.resize(cols, rows, clamped);
                    self.inband |= inband;
                }
            }
            Event::Focus(_) => self.dirty = true,
            _ => {
                if let Event::Mode { mode: 2026, value } = event {
                    self.encoder.sync = (1..=3).contains(&value);
                }
                if self.caps.hear(event) {
                    self.grid.glyphs = self.caps.glyphs;
                    self.grid.width_method = self.caps.width_method;
                    self.encoder.follow(&self.caps);
                    self.encoder.redraw(&mut self.grid);
                    self.dirty = true;
                }
                if !self.caps.kitty_keyboard {
                    self.modes.kitty = 0;
                }
            }
        }
    }

    /// The bytes that show the grid.
    pub fn frame(&mut self) -> Vec<u8> {
        self.dirty = false;
        let mut frame = vec![];
        self.encoder.diff(&mut self.grid, &mut frame);
        frame
    }

    /// Shows the grid. Returns false when the terminal is gone.
    pub fn flush(&mut self, host: &mut Host) -> bool {
        let frame = self.frame();
        self.modes.apply(host) && host.write(&frame)
    }
}
