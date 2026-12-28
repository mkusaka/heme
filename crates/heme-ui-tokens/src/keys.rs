//! `pkg/ui_tokens/keys.blood`.
use crate::*;

/// Navigation, activation, and editing keys delivered by the host (`Event.Press`).
/// Printable character input arrives separately as `Event.Type { text }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
Tab,
Space,
Enter,
Backspace,
/// Forward delete.
Delete,
Left,
Right,
Up,
Down,
Home,
End,
PageUp,
PageDown,
Escape,
}
rt::shown_piece!(Key);
impl std::fmt::Display for Key {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Key::Tab => f.write_str("Key.Tab"),
Key::Space => f.write_str("Key.Space"),
Key::Enter => f.write_str("Key.Enter"),
Key::Backspace => f.write_str("Key.Backspace"),
Key::Delete => f.write_str("Key.Delete"),
Key::Left => f.write_str("Key.Left"),
Key::Right => f.write_str("Key.Right"),
Key::Up => f.write_str("Key.Up"),
Key::Down => f.write_str("Key.Down"),
Key::Home => f.write_str("Key.Home"),
Key::End => f.write_str("Key.End"),
Key::PageUp => f.write_str("Key.PageUp"),
Key::PageDown => f.write_str("Key.PageDown"),
Key::Escape => f.write_str("Key.Escape"),
}
}
}
impl rt::Hash for Key {
fn hash(&self) -> u64 {
match self {
Key::Tab => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Key::Space => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Key::Enter => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Key::Backspace => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
Key::Delete => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
Key::Left => (0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3),
Key::Right => (0xcbf2_9ce4_8422_2325u64 ^ 6).wrapping_mul(0x0000_0100_0000_01b3),
Key::Up => (0xcbf2_9ce4_8422_2325u64 ^ 7).wrapping_mul(0x0000_0100_0000_01b3),
Key::Down => (0xcbf2_9ce4_8422_2325u64 ^ 8).wrapping_mul(0x0000_0100_0000_01b3),
Key::Home => (0xcbf2_9ce4_8422_2325u64 ^ 9).wrapping_mul(0x0000_0100_0000_01b3),
Key::End => (0xcbf2_9ce4_8422_2325u64 ^ 10).wrapping_mul(0x0000_0100_0000_01b3),
Key::PageUp => (0xcbf2_9ce4_8422_2325u64 ^ 11).wrapping_mul(0x0000_0100_0000_01b3),
Key::PageDown => (0xcbf2_9ce4_8422_2325u64 ^ 12).wrapping_mul(0x0000_0100_0000_01b3),
Key::Escape => (0xcbf2_9ce4_8422_2325u64 ^ 13).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// A key's code is a Unicode scalar or a `KEY_*` functional code (Kitty's private-use block).
pub const KEY_TAB: u32 = 9;

pub const KEY_ENTER: u32 = 13;

pub const KEY_ESCAPE: u32 = 27;

pub const KEY_BACKSPACE: u32 = 127;

pub const KEY_INSERT: u32 = 57348;

pub const KEY_DELETE: u32 = 57349;

pub const KEY_LEFT: u32 = 57350;

pub const KEY_RIGHT: u32 = 57351;

pub const KEY_UP: u32 = 57352;

pub const KEY_DOWN: u32 = 57353;

pub const KEY_PAGE_UP: u32 = 57354;

pub const KEY_PAGE_DOWN: u32 = 57355;

pub const KEY_HOME: u32 = 57356;

pub const KEY_END: u32 = 57357;

/// F1; F2..F35 follow in order.
pub const KEY_F1: u32 = 57364;

pub const MOD_SHIFT: u8 = 1;

pub const MOD_ALT: u8 = 2;

pub const MOD_CTRL: u8 = 4;

pub const MOD_SUPER: u8 = 8;

/// Every `Key`, for constant-table iteration. Verified 1:1 against the derived `std.Variants` count
/// and variant list in `tokens_tests.blood`.
pub const KEYS: [Key; 14] = [Key::Tab, Key::Space, Key::Enter, Key::Backspace, Key::Delete, Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Escape];

impl Key {
/// The `Key` whose name is bytes `a..b` of `s`, or `None`.
pub fn named_in(s: &str, a: u64, b: u64) -> Option<Key> {
let n: u64 = Key::count();
{
let mut i: u64 = 0;
loop {
if i >= n {
break None;
}
let Some(k) = Key::at(i) else {
break None;
};
let nm: Str = k.name();
if b >= a && b - a == nm.len() as u64 && rt::text::matches_at(s, a, &nm) {
break Some(k);
}
{
i = i + 1;
continue;
};
}
}
}
}

impl Key {
/// The `Key` named `name`, or `None`.
pub fn named(name: &str) -> Option<Key> {
Key::from_name(name)
}
}
