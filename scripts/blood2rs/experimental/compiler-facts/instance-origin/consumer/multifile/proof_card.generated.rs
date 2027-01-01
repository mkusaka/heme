// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
/// The card `--headless-card` names, with demo content.
pub(crate) fn proof_card(name: &str) -> PanelCard {
match &*(name) {"ax" => {PanelCard::AxPrimer {copied: "😅".to_owned(), emoji: true, window_mgmt: false}}, "ax-windows" => {PanelCard::AxPrimer {copied: "".to_owned(), emoji: false, window_mgmt: true}}, _ => {PanelCard::None}}
}

/// A modal card over the panel; at most one shows, and while one does it takes every key.
pub enum PanelCard { None, /// Paste found no Accessibility grant, so `copied` went to the clipboard instead; `emoji`
/// means it is a glyph to draw rather than words to read.
AxPrimer {
copied: String,
emoji: bool,
window_mgmt: bool
}, /// The Files `Open In…` picker over `LauncherState.open_with`, `shown` (`0..OPEN_WITH_ROWS`) rows tall.
OpenWith {
shown: u64
} }

