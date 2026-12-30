//! `pkg/terminal/input.blood`.
use crate::*;

pub const KEY_TAB: u32 = heme_ui_tokens::KEY_TAB;

pub const KEY_ENTER: u32 = heme_ui_tokens::KEY_ENTER;

pub const KEY_ESCAPE: u32 = heme_ui_tokens::KEY_ESCAPE;

pub const KEY_BACKSPACE: u32 = heme_ui_tokens::KEY_BACKSPACE;

pub const KEY_INSERT: u32 = heme_ui_tokens::KEY_INSERT;

pub const KEY_DELETE: u32 = heme_ui_tokens::KEY_DELETE;

pub const KEY_LEFT: u32 = heme_ui_tokens::KEY_LEFT;

pub const KEY_RIGHT: u32 = heme_ui_tokens::KEY_RIGHT;

pub const KEY_UP: u32 = heme_ui_tokens::KEY_UP;

pub const KEY_DOWN: u32 = heme_ui_tokens::KEY_DOWN;

pub const KEY_PAGE_UP: u32 = heme_ui_tokens::KEY_PAGE_UP;

pub const KEY_PAGE_DOWN: u32 = heme_ui_tokens::KEY_PAGE_DOWN;

pub const KEY_HOME: u32 = heme_ui_tokens::KEY_HOME;

pub const KEY_END: u32 = heme_ui_tokens::KEY_END;

/// Kitty keyboard protocol key code for Menu.
pub const KEY_MENU: u32 = heme_ui_tokens::KEY_MENU;

/// F1; F2..F35 follow in order.
pub const KEY_F1: u32 = heme_ui_tokens::KEY_F1;

/// Kitty keyboard protocol code for keypad Begin (also CSI E / rxvt CSI e).
pub const KEY_KP_BEGIN: u32 = heme_ui_tokens::KEY_KP_BEGIN;

pub const MOD_SHIFT: u8 = heme_ui_tokens::MOD_SHIFT;

pub const MOD_ALT: u8 = heme_ui_tokens::MOD_ALT;

pub const MOD_CTRL: u8 = heme_ui_tokens::MOD_CTRL;

pub const MOD_SUPER: u8 = heme_ui_tokens::MOD_SUPER;

/// Kitty's hyper modifier bit.
pub const MOD_HYPER: u8 = heme_ui_tokens::MOD_HYPER;

/// Kitty's meta modifier bit.
pub const MOD_META: u8 = heme_ui_tokens::MOD_META;

/// Kitty's caps lock modifier bit.
pub const MOD_CAPS_LOCK: u8 = heme_ui_tokens::MOD_CAPS_LOCK;

/// Kitty's num lock modifier bit.
pub const MOD_NUM_LOCK: u8 = heme_ui_tokens::MOD_NUM_LOCK;

pub(crate) const MOD_BASE_MASK: u64 = (MOD_SHIFT | MOD_ALT | MOD_CTRL | MOD_SUPER | MOD_HYPER | MOD_META) as u64;

pub(crate) const MOD_ALL_MASK: u64 = MOD_BASE_MASK | MOD_CAPS_LOCK as u64 | MOD_NUM_LOCK as u64;

/// Set in `Decoder.paste_flags` on the first chunk of a streaming bracketed paste (`0` in bounded mode).
pub const PASTE_START: u8 = 1;

/// Set in `Decoder.paste_flags` on the final chunk of a streaming bracketed paste (`CSI 201 ~` or final input; `0` in bounded mode).
pub const PASTE_END: u8 = 2;

pub const KEY_PRESS: u8 = 1;

pub const KEY_REPEAT: u8 = 2;

pub const KEY_RELEASE: u8 = 3;

pub const MOUSE_PRESS: u8 = 0;

pub const MOUSE_RELEASE: u8 = 1;

pub const MOUSE_DRAG: u8 = 2;

pub const MOUSE_MOVE: u8 = 3;

pub const MOUSE_SCROLL_UP: u8 = 4;

pub const MOUSE_SCROLL_DOWN: u8 = 5;

pub const MOUSE_SCROLL_LEFT: u8 = 6;

pub const MOUSE_SCROLL_RIGHT: u8 = 7;

/// The pointer left the window (kitty, in the pixel form only).
pub const MOUSE_LEAVE: u8 = 8;

/// How long a lone Escape can still become a longer key sequence.
pub(crate) const ESC_TIMEOUT_NS: u64 = 25_000_000;

/// A CSI sequence longer than this is drained through its final byte as `Event.Unknown`.
pub(crate) const TI_CSI_MAX: u64 = 256;

/// Capacity of `Decoder.text` (`[u32; 128]`), matching `TI_CSI_MAX / 2`, which exceeds the at most
/// `(TI_CSI_MAX - 5) / 2` trailing scalars an accepted Kitty CSI can carry.
pub(crate) const TI_TEXT_MAX: u64 = TI_CSI_MAX / 2;

/// Maximum bracketed paste payload kept before draining through `CSI 201 ~` as `Event.Unknown`.
pub(crate) const PASTE_MAX_BYTES: u64 = 4_194_304;

/// Absolute deadline for an unclosed bracketed paste so a missing `CSI 201 ~` cannot hang input.
pub(crate) const PASTE_TIMEOUT_NS: u64 = 5_000_000_000;

/// Parameter values saturate here, so digits never overflow.
pub(crate) const TI_PARAM_MAX: u64 = 1000000000;

/// Maximum terminal dimensions accepted from size reports so untrusted stdin cannot trigger
/// multi-gigabyte grid/frame-buffer allocations.
pub const MAX_TERM_COLS: u32 = 1024;

pub const MAX_TERM_ROWS: u32 = 512;

/// One decoded input event. `Paste` and `Unknown` point into the input, so they stay valid until
/// the caller drops those bytes (`decoder_compact`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
/// Nothing complete yet: read more input (or pass `final = true` when no more is coming), or
/// compact consumed bytes (`decoder_compact` / `compact_input`) and retry when
/// `Decoder.needs_compact` returns `true` (live offsets approaching or past `std.u32.MAX`).
None,
/// `code` is what the key types, a Unicode scalar (`A` for shift+a), or for a key that types
/// nothing a `KEY_*` code or the key's own scalar (`a` for ctrl+a); with
/// `Decoder.Options.preserve_kitty_code`, Kitty keys keep their raw codepoint in `code` and
/// expose associated text via `Decoder.last_text` (or queued `key == 0` events if a reply
/// splits the text field). `key` is the key itself, unshifted (Kitty's key code: `a` for both
/// a and A, 0 for text with no key), so a release, which types nothing, is matched to its
/// press by `key`. `mods` is `MOD_*` bits (lock keys stripped unless
/// `Decoder.Options.keep_lock_mods` is set); `kind` is `KEY_PRESS`, `KEY_REPEAT` or
/// `KEY_RELEASE` (only the Kitty protocol
/// reports the last two, with its event-type flag). `us_key` is the key at the same place on a
/// US layout, whatever this layout types there (Kitty's base-layout key: `w` for the key that
/// types `,` on Dvorak), when the terminal reports it (`InputForm.us_keys`), else `None`.
/// Match a key by what it types with `Event.types` and by where it is with `Event.at_us_key`.
/// A literal may leave out `key` (0) and `us_key` (`None`), and a mouse literal `sub_x` and
/// `sub_y` (128), so an app's events written before those fields still build.
Key { code: u32, mods: u8, kind: u8, key: u32, us_key: Option<u32> },
/// `kind` is `MOUSE_*`; `button` is 0 left, 1 middle, 2 right, 4.. extra buttons (unused for
/// move and wheel); `col` and `row` are 0-based cells; `sub_x` and `sub_y` where in the cell,
/// in 256ths, which the pixel form (DEC mode 1016) gives and the cell form puts at the
/// middle (128), so a canvas of `n` dots a cell takes dot `col * n + sub_x * n / 256` either way.
Mouse { kind: u8, button: u8, col: u32, row: u32, mods: u8, sub_x: u8, sub_y: u8 },
/// Bracketed paste bytes (`CSI 200 ~` .. `CSI 201 ~`). Bounded mode emits one span for the whole
/// paste; with `Decoder.Options.streaming_paste`, emits one or more incremental chunks whose
/// `Decoder.paste_flags` mark the first (`PASTE_START`) and final (`PASTE_END`, on `CSI 201 ~`
/// or `final = true`) chunks. Streaming chunks may be empty and may split a multi-byte UTF-8
/// scalar. Both `Span.len` and `Span.off` are `u32` (at most `std.u32.MAX`): chunks are capped
/// slightly below `std.u32.MAX` bytes so `Decoder.last_span` can also cover the paste delimiters,
/// and if a live buffer offset approaches or exceeds `std.u32.MAX` decoding returns `Event.None`
/// (even with `final = true`) until the caller compacts (`decoder_compact` / `compact_input`)
/// and retries.
Paste(Span),
Focus(bool),
/// A DECRQM reply: DEC private `mode` is 0 unknown, 1 set, 2 reset, 3 always set, 4 always reset.
Mode { mode: u32, value: u8 },
/// The Kitty keyboard flags in effect (reply to `CSI ? u`): the protocol is supported.
KittyFlags(u32),
/// The terminal's ground: `rgb` is its colour (the reply to `OSC 11 ; ?`), or `None` when the
/// terminal said only light or dark (`CSI ? 997 ; 1|2 n`, DEC mode 2031).
Background { light: bool, rgb: Option<u32> },
/// The terminal's default foreground colour (the reply to `OSC 10 ; ?`).
Foreground(u32),
/// What palette slot `slot` holds, 24-bit `rgb` (the reply to `OSC 4 ; slot ; ?`).
Palette { slot: u8, rgb: u32 },
Truecolor,
/// Parsed XTVERSION reply (`DCS >| name version ST`).
TermVersion { kind: Kind, major: u16, minor: u16, patch: u16 },
/// A DA1 reply (`CSI ? .. c`): every terminal answers, so it ends a capability probe.
DeviceAttrs,
/// A sequence or byte the decoder does not know, skipped whole.
Unknown(Span),
/// The text area is now `cols` by `rows` cells, `width` by `height` pixels (0 when unknown).
/// `inband` when the terminal reported it in the input stream itself (DEC mode 2048), which
/// puts it in order with the keys around it; else the host read it at the window-size signal.
Resize { cols: u32, rows: u32, width: u32, height: u32, inband: bool },
/// `CSI = n ; mark w`: under the step clock (`host.blood`), run `n` frames before decoding
/// the rest of the input; a nonzero `mark` names the input so far in the next idle report.
Frames { n: u32, mark: u32 },
}
rt::shown_piece!(Event);
impl std::fmt::Display for Event {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Event::None => f.write_str("Event.None"),
Event::Key { code: v0, mods: v1, kind: v2, key: v3, us_key: v4 } => write!(f, "Event.Key {{ code: {}, mods: {}, kind: {}, key: {}, us_key: {} }}", v0, v1, v2, v3, rt::Shown(v4)),
Event::Mouse { kind: v0, button: v1, col: v2, row: v3, mods: v4, sub_x: v5, sub_y: v6 } => write!(f, "Event.Mouse {{ kind: {}, button: {}, col: {}, row: {}, mods: {}, sub_x: {}, sub_y: {} }}", v0, v1, v2, v3, v4, v5, v6),
Event::Paste(v0) => write!(f, "Event.Paste {{ span: {} }}", rt::Shown(v0)),
Event::Focus(v0) => write!(f, "Event.Focus {{ gained: {} }}", v0),
Event::Mode { mode: v0, value: v1 } => write!(f, "Event.Mode {{ mode: {}, value: {} }}", v0, v1),
Event::KittyFlags(v0) => write!(f, "Event.KittyFlags {{ flags: {} }}", v0),
Event::Background { light: v0, rgb: v1 } => write!(f, "Event.Background {{ light: {}, rgb: {} }}", v0, rt::Shown(v1)),
Event::Foreground(v0) => write!(f, "Event.Foreground {{ rgb: {} }}", v0),
Event::Palette { slot: v0, rgb: v1 } => write!(f, "Event.Palette {{ slot: {}, rgb: {} }}", v0, v1),
Event::Truecolor => f.write_str("Event.Truecolor"),
Event::TermVersion { kind: v0, major: v1, minor: v2, patch: v3 } => write!(f, "Event.TermVersion {{ kind: {}, major: {}, minor: {}, patch: {} }}", v0, v1, v2, v3),
Event::DeviceAttrs => f.write_str("Event.DeviceAttrs"),
Event::Unknown(v0) => write!(f, "Event.Unknown {{ span: {} }}", rt::Shown(v0)),
Event::Resize { cols: v0, rows: v1, width: v2, height: v3, inband: v4 } => write!(f, "Event.Resize {{ cols: {}, rows: {}, width: {}, height: {}, inband: {} }}", v0, v1, v2, v3, v4),
Event::Frames { n: v0, mark: v1 } => write!(f, "Event.Frames {{ n: {}, mark: {} }}", v0, v1),
}
}
}

#[derive(Clone, Copy, Debug)]
pub enum InputMode {
Key,
Paste { body: u64, deadline: u64, seen: u64 },
String { kind: ReplyKind, deadline: u64 },
CsiDrain(u64),
}

/// What form the terminal's reports take, as the stream itself has said. Mouse reports are in
/// pixels (`pixels`) when it last reported DEC mode 1016 set, the cell being `w` by `h` pixels by
/// the last size report (0 when unknown). Keys carry where they are on a US layout (`us_keys`)
/// when its last Kitty flags reply has report-alternate-keys (4) set: then a key with no
/// base-layout key sits where a US keyboard has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputForm {
pub pixels: bool,
pub w: u32,
pub h: u32,
pub us_keys: bool,
pub kitty_active: bool,
pub expect_cpr: bool,
pub held_buttons: u8,
}
rt::shown_piece!(InputForm);
impl std::fmt::Display for InputForm {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "InputForm {{ pixels: {}, w: {}, h: {}, us_keys: {}, kitty_active: {}, expect_cpr: {}, held_buttons: {} }}", self.pixels, self.w, self.h, self.us_keys, self.kitty_active, self.expect_cpr, self.held_buttons)
}
}

/// Escape sequence family that produced the most recently decoded event (`Decoder.last_raw_protocol`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawProtocol {
/// Control Sequence Introducer (`ESC [`).
Csi,
/// Single Shift Three (`ESC O`).
Ss3,
/// Operating System Command (`ESC ]`).
Osc,
/// Device Control String (`ESC P`).
Dcs,
/// Application Program Command / Privacy Message / Start of String (`ESC _`, `ESC ^`, `ESC X`).
Apc,
}
rt::shown_piece!(RawProtocol);
impl std::fmt::Display for RawProtocol {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
RawProtocol::Csi => f.write_str("RawProtocol.Csi"),
RawProtocol::Ss3 => f.write_str("RawProtocol.Ss3"),
RawProtocol::Osc => f.write_str("RawProtocol.Osc"),
RawProtocol::Dcs => f.write_str("RawProtocol.Dcs"),
RawProtocol::Apc => f.write_str("RawProtocol.Apc"),
}
}
}

/// How [[Decoder.reset]] and [[InputStream.reset]] treat an in-progress terminal reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetMode {
/// Drop all pending input, including any unfinished control string or overlong CSI drain.
ClearAll,
/// Preserve an unfinished control string (`InputMode.String`) or overlong CSI drain
/// (`InputMode.CsiDrain`) while resetting pending keys, saved prefixes, and active pastes.
KeepPendingReply,
}
rt::shown_piece!(ResetMode);
impl std::fmt::Display for ResetMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ResetMode::ClearAll => f.write_str("ResetMode.ClearAll"),
ResetMode::KeepPendingReply => f.write_str("ResetMode.KeepPendingReply"),
}
}
}

/// Optional decode behavior. Defaults keep bounded paste, stripped lock modifiers, associated
/// text in `code`, and CSI 29~ as F16.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
/// Ambiguity timeout before finalizing an incomplete Escape or short escape prefix (including
/// 2-byte `ESC [`/`ESC ]`/`ESC O`, parameterized SS3 such as `ESC O 1;`, `ESC [[`, and
/// `ESC [M`). Defaults to `25_000_000` ns (25 ms; clamped >= 1 ns when active). Valid
/// incomplete UTF-8 sequences (including `ESC` + UTF-8) and 3+ byte parameterized/private CSI
/// prefixes wait for at least the 250 ms reply timeout, anchored when first observed; once
/// `esc_timeout_ns` passes, a deferred CSI cuts before an unexpected final or intermediate
/// byte. When an unheld short prefix waits on a trailing `ESC` sequence, or a held prefix
/// waits on a trailing non-CSI or 1-2 byte `ESC` sequence, one `esc_timeout_ns` grace deadline
/// is anchored on first sight and does not restart on appended bytes (unless raised by a
/// caller-extended stream deadline). After a lone `ESC` flushes on timeout, a bare SGR mouse
/// (`[<...M/m`), X10 mouse
/// (`[M...`), or focus (`[I`/`[O`) tail arriving within `max(esc_timeout_ns, 250 ms)` of the
/// expired `ESC` deadline (not a delayed flush timestamp) is recovered (lone `[` and partial
/// `[M` wait `esc_timeout_ns`; valid partial `[<` waits the anchored reply timeout; mismatches
/// and timeouts emit literal `[`). Callers pairing with `Host` should keep
/// `Host.sync_input_deadline` synced with the stream's deadline; `Host`'s internal framing
/// stream always uses the default 25 ms timeout.
pub esc_timeout_ns: u64,
/// Maximum total byte length (including introducer and terminator) retained for a single
/// OSC/DCS/APC/PM/SOS control string before marking it overflowed and draining only its framing.
/// Defaults to `128` bytes; clamped to `std.u32.MAX` so `Decoder.last_span` cannot truncate.
/// `0` is never unlimited: it overflows and discards every control string. Set to `4096` to
/// retain full Kitty graphics APC, `OSC 99`/`1337`/`7501`, and `XTVERSION` replies across split
/// reads (for example when feeding [[Caps.apply_decoded]] or [[parse_kitty_apc_reply]]).
pub max_string_bytes: u64,
/// Stream bracketed paste chunks without the bounded 4 MiB cap, 5 s timeout, or ETX abort.
/// Latched when `CSI 200 ~` opens a paste. If `CSI 201 ~` never arrives, recover via
/// `Decoder.reset(.ClearAll)` / `InputStream.reset(.ClearAll)` or by decoding with
/// `final = true`. Both `Span.len` and `Span.off` fit in `u32`, so if `Decoder.needs_compact`
/// is `true` decoding returns `Event.None` (even with `final = true`) until the caller compacts
/// consumed bytes (`decoder_compact` / `compact_input`) and retries.
pub streaming_paste: bool,
/// Decode invalid UTF-8 and standalone high-bit bytes as Alt+ASCII while preserving valid UTF-8.
pub eight_bit_meta: bool,
/// Keep the raw Kitty codepoint in `Event.Key.code` (0 for text-only keys) and expose contiguous
/// associated text bytes in `Decoder.last_text`. When a terminal reply interrupts the text field
/// so the text is non-contiguous, `Decoder.last_text` is empty and text scalars are queued as
/// follow-up `Event.Key` events with `key == 0`.
pub preserve_kitty_code: bool,
/// Keep Kitty caps-lock and num-lock modifier bits.
pub keep_lock_mods: bool,
/// Decode CSI 29~ as Menu (57363) instead of F16.
pub menu_on_29: bool,
}
rt::shown_piece!(Options);
impl std::fmt::Display for Options {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Options {{ esc_timeout_ns: {}, max_string_bytes: {}, streaming_paste: {}, eight_bit_meta: {}, preserve_kitty_code: {}, keep_lock_mods: {}, menu_on_29: {} }}", self.esc_timeout_ns, self.max_string_bytes, self.streaming_paste, self.eight_bit_meta, self.preserve_kitty_code, self.keep_lock_mods, self.menu_on_29)
}
}

/// `at` is the start of the live token; `scan` is the next byte to inspect inside a paste or
/// control string. Only an interrupted key prefix is stored outside the caller's live buffer;
/// partial `CSI 201 ~` fragments held across out-of-band host reports during streaming paste stay
/// live in the caller's buffer (packed down to at most 5 bytes by `decoder_compact`).
#[derive(Clone, Copy, Debug)]
pub struct Decoder {
pub at: u64,
pub scan: u64,
pub mode: InputMode,
pub overflow: bool,
pub reply_esc: bool,
pub saved: [u8; 256],
pub saved_len: u64,
pub form: InputForm,
/// Queued Kitty associated text scalars (`CSI key ; mods ; t1 : t2 .. u`), handed out one
/// text key at a time (`Event.Key` with key 0) before the next input (`text[text_i..text_n]`,
/// with the key's mods and kind): by default, scalars after the first (`t2..`); when
/// `preserve_kitty_code` is set and a terminal reply splits the text field, all scalars
/// (`t1..`) are queued because the text is no longer one contiguous `last_text` span.
pub text: [u32; 128],
pub text_n: u64,
pub text_i: u64,
pub text_mods: u8,
pub text_kind: u8,
/// Origin of cached `form.w`/`form.h`: 0 none/manual, 1 synthetic host report, 2 in-band report.
pub pixels_source: u8,
/// True when the event just returned came from a synthetic host resume report (`CSI = 49 ; .. t`).
pub resumed: bool,
/// Decode options; see [[Decoder.Options]].
pub options: Options,
/// Span of the most recently decoded event in the caller's input slice. On interrupted,
/// segmented-paste, post-timeout recovered, or overflowing events this covers only the live
/// tail span in the caller's buffer (not saved, flushed, or discarded prefix bytes). Returning
/// `Event.None` leaves `last_*` and `paste_flags` intact, and queued Kitty text events
/// (`key == 0`) keep the parent key's `last_*` metadata.
pub last_span: Span,
/// Escape sequence family of the most recently decoded event, or `.None` for plain keys,
/// legacy two-byte Alt keys, ETX aborts, and streaming paste continuations.
pub last_raw_protocol: Option<RawProtocol>,
/// Whether the most recently decoded event is a cursor-position report (`CSI row ; col R`).
pub last_is_cpr: bool,
/// Whether the most recently decoded event is a discarded/overflowed `Event.Unknown` from a
/// control string exceeding `Decoder.Options.max_string_bytes`, an oversized or ETX-aborted
/// bounded paste, or an overlong CSI/SS3 drain. Unlike `overflow` (cleared when the frame
/// finishes), this stays set for that event until the next decoded event or [[Decoder.reset]];
/// `last_raw_protocol` stays intact, and `last_span` may cover only a truncated tail.
pub last_overflow: bool,
/// Overlong CSI or oversized/malformed SS3 drain entries, overflowing control strings/pastes,
/// or ETX-aborted bounded pastes discarded (cumulative).
pub discarded_count: u64,
/// Paste chunk flags (`PASTE_START` / `PASTE_END`) for the most recently decoded streaming paste event (`0` otherwise).
pub paste_flags: u8,
/// Span of unvalidated raw ASCII decimal/colon bytes from field 2 of a Kitty key sequence when
/// `preserve_kitty_code` is enabled and the text field is contiguous; empty when no text field
/// exists or when a reply interrupted the text field (in which case scalars are queued as
/// `Event.Key` events with `key == 0`).
pub last_text: Span,
/// Latched paste framing policy for the currently open `InputMode.Paste`.
pub(crate) paste_streaming: bool,
/// Whether `PASTE_START` has already been emitted for the active streaming paste.
pub(crate) paste_started: bool,
/// Originating protocol family (`Csi` or `Ss3`) for an active `InputMode.CsiDrain`.
pub(crate) drain_proto: Option<RawProtocol>,
/// Held partial `CSI 201 ~` fragments (start/end offsets in caller buffer) preserved across
/// out-of-band host reports during streaming paste so mismatched or EOF bytes are never lost.
pub(crate) paste_seg_off: [u64; 5],
pub(crate) paste_seg_end: [u64; 5],
pub(crate) paste_seg_n: u8,
pub(crate) paste_seg_len: u8,
pub(crate) paste_resume_at: u64,
pub(crate) paste_seg_flushing: bool,
/// True when ETX aborted a control string past `TI_SPAN_MAX` and must be delivered before any saved key.
pub(crate) deferred_etx: bool,
/// True when a trusted host report during streaming paste was blocked on `observed > TI_SPAN_MAX`.
pub(crate) report_needs_compact: bool,
/// True when `ti_scan_string_payload` stopped on a buffered terminator or ETX while draining queued text.
pub(crate) string_ready: bool,
/// True when `decoder_deadline` returns `key_hold_due` directly instead of waking at
/// `options.esc_timeout_ns` first.
pub(crate) key_deferred: bool,
/// True while holding a bare `[`, `[<...`, or `[M...` prefix during post-timeout `ESC`
/// recovery.
pub(crate) esc_recovering: bool,
/// Absolute monotonic deadline (`0` when unset) for a held incomplete UTF-8, 3+ byte CSI, or
/// recovered `[<` SGR mouse prefix, anchored once on entry so later bytes cannot slide it.
pub(crate) key_hold_due: u64,
/// Absolute monotonic short grace deadline (`0` when unset) anchored once when an incomplete
/// key prefix precedes a waiting trailing `ESC` sequence, so dripped bytes cannot restart
/// `options.esc_timeout_ns`.
pub(crate) trail_wait_due: u64,
/// Absolute monotonic expiry (`0` when inactive) of the post-timeout window armed when a lone
/// `ESC` flushes on timeout; never arms `decoder_deadline` while the buffer is empty.
pub(crate) esc_recover_until: u64,
}

/// A fresh decoder with default options.
pub fn decoder() -> Decoder {
Decoder { at: 0, scan: 0, mode: InputMode::Key, overflow: false, reply_esc: false, saved: [0u8; 256], saved_len: 0, form: InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, text: [0u32; 128], text_n: 0, text_i: 0, text_mods: 0, text_kind: 0, pixels_source: 0, resumed: false, options: Options { esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false }, last_span: Span { off: 0, len: 0 }, last_raw_protocol: None, last_is_cpr: false, last_overflow: false, discarded_count: 0, paste_flags: 0, last_text: Span { off: 0, len: 0 }, paste_streaming: false, paste_started: false, drain_proto: None, paste_seg_off: [0u64; 5], paste_seg_end: [0u64; 5], paste_seg_n: 0, paste_seg_len: 0, paste_resume_at: 0, paste_seg_flushing: false, deferred_etx: false, report_needs_compact: false, string_ready: false, key_deferred: false, esc_recovering: false, key_hold_due: 0, trail_wait_due: 0, esc_recover_until: 0 }
}

impl Decoder {
/// A fresh decoder configured with `options`.
pub fn with_options(options: Options) -> Decoder {
Decoder { at: 0, scan: 0, options, mode: InputMode::Key, overflow: false, reply_esc: false, saved: [0u8; 256], saved_len: 0, form: InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, text: [0u32; 128], text_n: 0, text_i: 0, text_mods: 0, text_kind: 0, pixels_source: 0, resumed: false, last_span: Span { off: 0, len: 0 }, last_raw_protocol: None, last_is_cpr: false, last_overflow: false, discarded_count: 0, paste_flags: 0, last_text: Span { off: 0, len: 0 }, paste_streaming: false, paste_started: false, drain_proto: None, paste_seg_off: [0u64; 5], paste_seg_end: [0u64; 5], paste_seg_n: 0, paste_seg_len: 0, paste_resume_at: 0, paste_seg_flushing: false, deferred_etx: false, report_needs_compact: false, string_ready: false, key_deferred: false, esc_recovering: false, key_hold_due: 0, trail_wait_due: 0, esc_recover_until: 0 }
}
}

impl Decoder {
/// Whether `d`'s live cursor offsets are too close to or past `std.u32.MAX` to represent a
/// `std.bytes.Span`, so decoding returns `Event.None` until the caller compacts with
/// `decoder_compact` / `compact_input` and retries.
pub fn needs_compact(self) -> bool {
ti_at_needs_compact(self)
}
}

impl Decoder {
/// Drops pending input and held mouse state; keeps `options`, `form` (except `held_buttons`),
/// `pixels_source`, and cumulative `discarded_count`.
///
/// Buffer-retention contract:
/// - `ResetMode.ClearAll`: resets `at = 0`, `scan = 0`, and `mode = InputMode.Key`. The caller
///   must discard all buffered pending bytes (dropping only through the prior `d.at` is not
///   enough when held streaming-paste fragments precede already-delivered out-of-band host
///   reports, as those intervening reports would otherwise be reinterpreted as fresh input).
/// - `ResetMode.KeepPendingReply`: when `d.mode` is `InputMode.String { .. }` or
///   `InputMode.CsiDrain { .. }`, retains `mode`, `at`, `scan`, `overflow`, and `reply_esc` so
///   the in-progress reply can finish; the caller must keep `0..d.at` and unread bytes intact
///   (so `d.at`/`d.scan` remain valid offsets) or rebase via `decoder_compact` / `compact_input`
///   until the reply completes or expires. In `InputMode.Key` and `InputMode.Paste`, resets
///   `at = 0` and behaves like `ResetMode.ClearAll`, so callers using `KeepPendingReply` must
///   inspect `d.mode` afterward (`d.mode is .Key`) to know whether to discard their buffer or
///   retain it for the pending reply.
pub fn reset(&mut self, mode: ResetMode) {
let keep_mode = matches!(mode, ResetMode::KeepPendingReply) && (matches!(self.mode, InputMode::String { .. }) || matches!(self.mode, InputMode::CsiDrain(_)));
self.saved_len = 0;
self.text_i = 0;
self.text_n = 0;
ti_clear_paste_state(self);
self.deferred_etx = false;
self.report_needs_compact = false;
clear_key_hold(self);
clear_escape_recovery(self);
if !keep_mode {
self.at = 0;
self.scan = 0;
self.mode = InputMode::Key;
self.overflow = false;
self.reply_esc = false;
self.string_ready = false;
self.drain_proto = None;
}
self.paste_flags = 0;
self.form.held_buttons = 0;
self.last_span = ti_span(0, 0);
self.last_raw_protocol = None;
self.last_is_cpr = false;
self.last_overflow = false;
self.last_text = ti_span(0, 0);
self.resumed = false;
}
}

pub(crate) fn ti_rebase_span(sp: Span, n: u64) -> Span {
let off = sp.off as u64;
if off >= n {
ti_span(off - n, off - n + sp.len as u64)
} else {
ti_span(0, 0)
}
}

/// Drops the bytes the decoder has read from `buf` and rebases it to the start.
/// Invalidates `last_span` and `last_text` when compaction drops their bytes, and packs held
/// streaming-paste terminator fragments together to reclaim already-delivered host report gaps.
pub fn decoder_compact(d: &mut Decoder, buf: &mut Bytes) {
let n: u64 = d.at;
buf.drain(..n as usize);
d.at = 0;
d.scan = if d.scan > n {
d.scan - n
} else {
0
};
d.report_needs_compact = false;
if n > 0 {
d.last_span = ti_rebase_span(d.last_span, n);
d.last_text = ti_rebase_span(d.last_text, n);
let seg_n = (d.paste_seg_n as u64).min(5);
for i in 0..seg_n {
d.paste_seg_off[i as usize] = if d.paste_seg_off[i as usize] > n {
d.paste_seg_off[i as usize] - n
} else {
0
};
d.paste_seg_end[i as usize] = if d.paste_seg_end[i as usize] > n {
d.paste_seg_end[i as usize] - n
} else {
0
};
}
d.paste_resume_at = if d.paste_resume_at > n {
d.paste_resume_at - n
} else {
0
};
}
if d.paste_seg_n > 0 && !d.paste_seg_flushing {
let blen = buf.len() as u64;
let seg_n = (d.paste_seg_n as u64).min(5);
let mut packed: [u8; 5] = [0u8; 5];
let mut held: u64 = 0;
for i in 0..seg_n {
let s0 = d.paste_seg_off[i as usize].min(blen);
let s1 = d.paste_seg_end[i as usize].min(blen);
if s1 > s0 {
for p in s0..s1 {
if held < 5 {
packed[held as usize] = buf[p as usize];
held += 1;
}
}
}
}
let resume = d.paste_resume_at.min(blen);
if held <= resume {
let tail_n = blen - resume;
if held > 0 {
copy_bytes(buf, 0, &packed[..held as usize], 0, held);
}
if tail_n > 0 {
copy_within(buf, held, resume, tail_n);
}
buf.truncate((held + tail_n) as usize);
d.paste_seg_n = 0;
d.paste_seg_len = 0;
d.paste_resume_at = 0;
d.last_span = ti_span(0, 0);
d.last_text = ti_span(0, 0);
d.scan = 0;
if let InputMode::Paste { deadline, .. } = d.mode {
d.mode = InputMode::Paste { body: 0, deadline, seen: held + tail_n };
}
return;
}
}
if let InputMode::Paste { body, deadline, seen } = d.mode {
d.mode = InputMode::Paste { body: if body > n {
body - n
} else {
0
}, deadline, seen: if seen > n {
seen - n
} else {
0
} };
}
}

/// Appends the startup probe: DECRQM for synchronized output (`CSI ? 2026 $ p`), the Kitty flags
/// query (`CSI ? u`) and DA1 (`CSI c`). Replies arrive as `Event.Mode`, `Event.KittyFlags` and
/// `Event.DeviceAttrs {}`; DA1 comes last, so a terminal that skipped the others doesn't support them.
/// The guard's startup probe with every question on: today's behaviour.
pub fn write_probe(out: &mut Bytes) {
write_probe_options(out, HostOptions { mouse: true, kitty: true, probes: true, inline: 0 });
}

/// `opts` gates the mode and flags questions; DA1 always ends whatever was asked.
pub fn write_probe_options(out: &mut Bytes, opts: HostOptions) {
if opts.probes {
rt::push_bytes(out, "\u{1b}[?2026$p".as_bytes());
}
if opts.kitty {
rt::push_bytes(out, "\u{1b}[?u".as_bytes());
}
rt::push_bytes(out, "\u{1b}[c".as_bytes());
}

/// Appends `CSI > flags u` (push Kitty keyboard flags; 1 disambiguates escape codes) or, with
/// `flags == 0`, `CSI < u` (pop them on exit).
pub fn write_kitty_keyboard(out: &mut Bytes, flags: u64) {
if flags == 0 {
rt::push_bytes(out, "\u{1b}[<u".as_bytes());
} else {
rt::push_bytes(out, "\u{1b}[>".as_bytes());
rt::bytes::bytes_::push_u64(out, flags);
rt::push_byte(out, 117);
}
}

/// Marks an in-progress string or paste overflow once and counts it as discarded.
pub(crate) fn ti_discard_over(d: &mut Decoder) {
if !d.overflow {
d.overflow = true;
d.discarded_count += 1;
}
}

/// Maximum offset or length representable in one `std.bytes.Span`.
pub(crate) const TI_SPAN_MAX: u64 = 0xffff_ffff;

pub(crate) fn ti_span(off: u64, end: u64) -> Span {
let o: u64 = off.min(TI_SPAN_MAX);
let l: u64 = if end > off {
(end - off).min(TI_SPAN_MAX)
} else {
0
};
Span { off: o as u32, len: l as u32 }
}

/// Records decoded event metadata directly at a decode site and clears streaming `paste_flags`.
#[inline]
pub(crate) fn ti_set_meta(d: &mut Decoder, span: Span, proto: Option<RawProtocol>, is_cpr: bool, text: Span) {
d.last_span = span;
d.last_raw_protocol = proto;
d.last_is_cpr = is_cpr;
d.last_overflow = false;
d.last_text = text;
d.paste_flags = 0;
}

pub(crate) fn ti_key(code: u32, mods: u8) -> Event {
Event::Key { code, mods, kind: KEY_PRESS, key: code, us_key: None }
}

/// A scalar typed in the legacy encoding: an ASCII capital's key is its small letter, as the
/// Kitty protocol reports it; other keys are unknown to the legacy encoding and stay the scalar.
pub(crate) fn ti_typed(s: u32, mods: u8) -> Event {
Event::Key { code: s, mods, kind: KEY_PRESS, key: if s >= b'A' as u32 && s <= b'Z' as u32 {
s + 32
} else {
s
}, us_key: None }
}

/// Kitty modifier parameter `p` (1 + bits, 0 when absent) as `MOD_*` bits. By default the
/// lock keys (caps 64, num 128) are dropped: they do not make a key a different shortcut, and
/// what they change is in what the key types. Out-of-range parameters become no modifiers.
pub(crate) fn ti_mods(p: u64, opts: Options) -> u8 {
if p > 1 && p <= 256 {
let mask = if opts.keep_lock_mods {
MOD_ALL_MASK
} else {
MOD_BASE_MASK
};
((p - 1) & mask) as u8
} else {
0
}
}

/// The Kitty protocol's keypad Enter and keypad cursor keys as the keys the legacy encoding sends
/// for them, so the two encodings mean the same; the keypad's own code stays in `Event.Key.key`.
pub(crate) fn ti_keypad(k: u32) -> u32 {
if k == 57414 {
KEY_ENTER
} else if k >= 57417 && k <= 57424 {
k - 67
} else if k == 57425 || k == 57426 {
k - 77
} else {
k
}
}

/// Whether `v` is a valid Unicode scalar value (not a UTF-16 surrogate and at most U+10FFFF).
pub(crate) fn ti_is_scalar(v: u64) -> bool {
v <= 0x10ffff && (v < 0xd800 || v > 0xdfff)
}

/// Whether `v` is a printable Unicode scalar permitted in Kitty associated/shifted text.
pub(crate) fn ti_is_text_scalar(v: u64) -> bool {
v >= 32 && v != 127 && (v < 0x80 || v >= 0xa0) && ti_is_scalar(v)
}

/// A key's place on a US layout: the terminal's base-layout key when it sent one, else, where it
/// reports them (`form.us_keys`), the key itself, which a terminal leaves out when the two agree.
pub(crate) fn ti_us_key(key: u32, base: u64, form: InputForm) -> Option<u32> {
if base > 0 && ti_is_scalar(base) {
Some(base as u32)
} else if form.us_keys && key != 0 {
Some(key)
} else {
None
}
}

/// A Kitty `CSI key : shifted : base ; mods : kind ; text u` key. `code` is the associated text's
/// first scalar when there is one (the all-keys and text flags), else the shifted key while shift
/// is held, else the key; key 0 is text alone. `base` is the key's place on a US layout. Text of
/// more than one scalar (`t1 : t2 ..`, a composed character or an emoji sequence) goes on as text
/// keys after it (`ti_queue_kitty_text`), unless `opts.preserve_kitty_code` keeps the raw codepoint and
/// leaves the associated text bytes to the caller.
pub(crate) fn ti_kitty_key(c: TiCsi, form: InputForm, opts: Options) -> Event {
let key = c.p0 as u32;
let mods = ti_mods(c.p1, opts);
if opts.preserve_kitty_code {
Event::Key { code: key, mods, kind: ti_kind(c.sub1), key, us_key: ti_us_key(key, c.base, form) }
} else {
let text: u32 = if ti_is_text_scalar(c.p2) {
c.p2 as u32
} else if (mods & MOD_SHIFT) != 0 && ti_is_text_scalar(c.shifted) {
c.shifted as u32
} else {
0
};
Event::Key { code: if text != 0 {
text
} else {
ti_keypad(key)
}, mods, kind: ti_kind(c.sub1), key, us_key: ti_us_key(key, c.base, form) }
}
}

/// A C0 control or DEL byte as a key: Tab, Enter, Backspace, Escape, or ctrl + the key that sends it.
pub(crate) fn ti_control(b: u8) -> Event {
let c: u32 = b as u32;
if c == b'\t' as u32 {
ti_key(KEY_TAB, 0)
} else if c == b'\r' as u32 {
ti_key(KEY_ENTER, 0)
} else if c == 8 || c == 127 {
ti_key(KEY_BACKSPACE, 0)
} else if c == 27 {
ti_key(KEY_ESCAPE, 0)
} else if c == 0 {
ti_key(32, MOD_CTRL)
} else if c <= 26 {
ti_key(c + 96, MOD_CTRL)
} else {
ti_key(c + 64, MOD_CTRL)
}
}

/// Whether `b1` is a valid first continuation byte after UTF-8 lead `b0` (`0xc2..=0xf4`).
#[inline]
pub(crate) fn ti_utf8_first_cont(b0: u8, b1: u8) -> bool {
let lo: u8 = if b0 == 0xe0 {
0xa0
} else if b0 == 0xf0 {
0x90
} else {
0x80
};
let hi: u8 = if b0 == 0xed {
0x9f
} else if b0 == 0xf4 {
0x8f
} else {
0xbf
};
b1 >= lo && b1 <= hi
}

/// Whether the truncated slice `input[at..]` (`b0` in `0xc2..=0xf4`, fewer bytes than its scalar
/// width) is a valid prefix of an RFC 3629 UTF-8 scalar.
#[inline]
pub(crate) fn ti_utf8_prefix_valid(input: &[u8], at: u64) -> bool {
let avail: u64 = input.len() as u64 - at;
if avail >= 2 && !ti_utf8_first_cont(input[at as usize], input[(at + 1) as usize]) {
return false;
}
if avail >= 3 && (input[(at + 2) as usize] & 0xc0) != 0x80 {
return false;
}
true
}

/// Decodes one validated RFC 3629 UTF-8 scalar at `input[at..]` as `(scalar, byte_len)`, or `None`
/// when the bytes are invalid or truncated, with the same bounds as `std.bytes.utf8_step` and no
/// heap allocations.
#[inline]
pub(crate) fn decode_utf8_scalar(input: &[u8], at: u64) -> Option<(u32, u64)> {
match 'try_4: {
let d: Decoded = match rt::bytes::decode_utf8_at(input, at) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
let cp: u32 = d.c;
Ok(Some((cp, d.len)))
} { Ok(v) => v, Err(Malformed { .. }) => None, }
}

/// The scalar of the `n`-byte UTF-8 sequence at `input[at..]`, or `None` when those bytes are not
/// one `n`-byte UTF-8 scalar.
#[inline]
pub(crate) fn ti_scalar(input: &[u8], at: u64, n: u64) -> Option<u32> {
match decode_utf8_scalar(input, at) {
Some(value) => if value.1 == n {
Some(value.0)
} else {
None
},
None => None,
}
}

/// Decodes a non-UTF-8 high-bit byte as Alt+ASCII for eight-bit Meta mode.
pub(crate) fn ti_alt_ascii(b: u8, mods: u8) -> Event {
let ascii: u8 = b & 0x7f;
let m: u8 = mods | MOD_ALT;
if ascii < 0x20 || ascii == 0x7f {
match ti_control(ascii) {
Event::Key { code, mods: cm, kind, key, us_key } => Event::Key { code, mods: cm | m, kind, key, us_key },
other => other,
}
} else {
ti_typed(ascii as u32, m)
}
}

/// One key from the plain byte or UTF-8 scalar at `at`, with `mods` added; `at` moves past it.
/// `Event.None {}` when the scalar is cut off and more input may come.
pub(crate) fn ti_plain(input: &[u8], at: &mut u64, mods: u8, final_: bool, opts: Options) -> Event {
let b = input[*at as usize];
if b < 0x20 || b == 0x7f {
*at += 1;
match ti_control(b) {
Event::Key { code, mods: m, kind, key, us_key } => Event::Key { code, mods: m | mods, kind, key, us_key },
other => other,
}
} else if b < 0x80 {
*at += 1;
ti_typed(b as u32, mods)
} else if b < 0xc2 || b >= 0xf5 {
*at += 1;
if opts.eight_bit_meta {
ti_alt_ascii(b, mods)
} else {
Event::Unknown(ti_span(*at - 1, *at))
}
} else {
let n = rt::text::scalar_len(b);
if *at + n > input.len() as u64 {
if !ti_utf8_prefix_valid(input, *at) {
*at += 1;
if opts.eight_bit_meta {
ti_alt_ascii(b, mods)
} else {
Event::Unknown(ti_span(*at - 1, *at))
}
} else if final_ {
if opts.eight_bit_meta {
*at += 1;
ti_alt_ascii(b, mods)
} else {
let from = *at;
*at = input.len() as u64;
Event::Unknown(ti_span(from, input.len() as u64))
}
} else {
Event::None
}
} else {
match ti_scalar(input, *at, n) {
None => {
*at += 1;
if opts.eight_bit_meta {
ti_alt_ascii(b, mods)
} else {
Event::Unknown(ti_span(*at - 1, *at))
}
},
Some(s) => {
let from = *at;
*at += n;
if s >= 0x80 && s <= 0x9f {
Event::Unknown(ti_span(from, *at))
} else {
ti_typed(s, mods)
}
},
}
}
}
}
