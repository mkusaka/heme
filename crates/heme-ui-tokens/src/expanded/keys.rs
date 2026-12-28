//! `pkg/ui_tokens/expanded/keys.blood`.
use crate::*;

impl Key {
// Defined in pkg/ui/tokens/keys.blood:14 as
//     @derive(std.Eq, std.Ord, std.Hash, std.Show, std.Enum, Copy)
//     pub enum Key {
//         Tab,
//         Space,
//         Enter,
//         Backspace,
//         /// Forward delete.
//         Delete,
//         Left,
//         Right,
//         Up,
//         Down,
//         Home,
//         End,
//         @std.Name(text: "pageup")
//         PageUp,
//         @std.Name(text: "pagedown")
//         PageDown,
//         @std.Name(text: "esc")
//         Escape,
//     }
pub fn from_name(v0: &str) -> Option<Key> {
match v0 {
"tab" => Some(Key::Tab),
"space" => Some(Key::Space),
"enter" => Some(Key::Enter),
"backspace" => Some(Key::Backspace),
"delete" => Some(Key::Delete),
"left" => Some(Key::Left),
"right" => Some(Key::Right),
"up" => Some(Key::Up),
"down" => Some(Key::Down),
"home" => Some(Key::Home),
"end" => Some(Key::End),
"pageup" => Some(Key::PageUp),
"pagedown" => Some(Key::PageDown),
"esc" => Some(Key::Escape),
_ => None,
}
}
}

impl Key {
pub fn name(self) -> Str {
match self {
Key::Tab => Str::lit("tab"),
Key::Space => Str::lit("space"),
Key::Enter => Str::lit("enter"),
Key::Backspace => Str::lit("backspace"),
Key::Delete => Str::lit("delete"),
Key::Left => Str::lit("left"),
Key::Right => Str::lit("right"),
Key::Up => Str::lit("up"),
Key::Down => Str::lit("down"),
Key::Home => Str::lit("home"),
Key::End => Str::lit("end"),
Key::PageUp => Str::lit("pageup"),
Key::PageDown => Str::lit("pagedown"),
Key::Escape => Str::lit("esc"),
}
}
}

impl Key {
pub fn index(self) -> u64 {
match self {
Key::Tab => 0,
Key::Space => 1,
Key::Enter => 2,
Key::Backspace => 3,
Key::Delete => 4,
Key::Left => 5,
Key::Right => 6,
Key::Up => 7,
Key::Down => 8,
Key::Home => 9,
Key::End => 10,
Key::PageUp => 11,
Key::PageDown => 12,
Key::Escape => 13,
}
}
}

impl Key {
pub fn of(v0: u64) -> Key {
assert!(v0 < 14);
match v0 {
0 => Key::Tab,
1 => Key::Space,
2 => Key::Enter,
3 => Key::Backspace,
4 => Key::Delete,
5 => Key::Left,
6 => Key::Right,
7 => Key::Up,
8 => Key::Down,
9 => Key::Home,
10 => Key::End,
11 => Key::PageUp,
12 => Key::PageDown,
13 => Key::Escape,
_ => Key::Tab,
}
}
}

impl Key {
pub fn at(v0: u64) -> Option<Key> {
match v0 {
0 => Some(Key::Tab),
1 => Some(Key::Space),
2 => Some(Key::Enter),
3 => Some(Key::Backspace),
4 => Some(Key::Delete),
5 => Some(Key::Left),
6 => Some(Key::Right),
7 => Some(Key::Up),
8 => Some(Key::Down),
9 => Some(Key::Home),
10 => Some(Key::End),
11 => Some(Key::PageUp),
12 => Some(Key::PageDown),
13 => Some(Key::Escape),
_ => None,
}
}
}

impl Key {
pub fn count() -> u64 {
14
}
}

impl Key {
pub fn values() -> Vec<Key> {
vec![Key::Tab, Key::Space, Key::Enter, Key::Backspace, Key::Delete, Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Escape]
}
}
