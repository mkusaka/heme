//! `pkg/ui_tokens/bidi.blood`.
use crate::*;

// UAX #9 bidirectional classes.
/// Strong left-to-right.
pub const BIDI_L: u8 = 0;

/// Strong right-to-left (Hebrew, NKo, Thaana, RLM).
pub const BIDI_R: u8 = 1;

/// Strong Arabic letter (Arabic, Syriac, ALM).
pub const BIDI_AL: u8 = 2;

/// European number.
pub const BIDI_EN: u8 = 3;

/// Arabic number.
pub const BIDI_AN: u8 = 4;

/// European number separator (`+`, `-`).
pub const BIDI_ES: u8 = 5;

/// European number terminator (`#`, `$`, `%`, currency).
pub const BIDI_ET: u8 = 6;

/// Common number separator (`,`, `.`, `:`, `/`, NBSP).
pub const BIDI_CS: u8 = 7;

/// Non-spacing mark.
pub const BIDI_NSM: u8 = 8;

/// Whitespace.
pub const BIDI_WS: u8 = 9;

/// Other neutral.
pub const BIDI_ON: u8 = 10;

/// Boundary neutral.
pub const BIDI_BN: u8 = 11;

/// The UAX #9 class of `cp` over Latin, Hebrew, Arabic, Syriac, Thaana, NKo, the general
/// punctuation block, combining marks, variation selectors, presentation forms, common symbols,
/// the supplementary RTL planes, `U+180E`, and `U+E0000..=U+E00FF` (Unicode Tags and adjacent
/// reserved default-ignorables); anything else is `L`.
pub fn bidi_class(cp: u32) -> u8 {
if cp < 0x80 {
if (cp >= 0x41 && cp <= 0x5A) || (cp >= 0x61 && cp <= 0x7A) {
return BIDI_L;
}
if cp >= 0x30 && cp <= 0x39 {
return BIDI_EN;
}
if cp == 0x20 || cp == 0x09 || cp == 0x0C {
return BIDI_WS;
}
if cp == 0x2B || cp == 0x2D {
return BIDI_ES;
}
if cp == 0x23 || cp == 0x24 || cp == 0x25 {
return BIDI_ET;
}
if cp == 0x2C || cp == 0x2E || cp == 0x2F || cp == 0x3A {
return BIDI_CS;
}
if cp <= 0x08 || (cp >= 0x0E && cp <= 0x1B) || cp == 0x7F {
return BIDI_BN;
}
return BIDI_ON;
}
// Latin-1 Supplement.
if cp <= 0x00FF {
if cp == 0x00A0 {
return BIDI_CS;
}
if cp == 0x00AD || cp <= 0x0084 || (cp >= 0x0086 && cp <= 0x009F) {
return BIDI_BN;
}
if cp >= 0x00A2 && cp <= 0x00A5 {
return BIDI_ET;
}
if cp == 0x00B0 || cp == 0x00B1 {
return BIDI_ET;
}
if cp == 0x00B2 || cp == 0x00B3 || cp == 0x00B9 {
return BIDI_EN;
}
if cp == 0x00AA || cp == 0x00B5 || cp == 0x00BA || (cp >= 0x00C0 && cp != 0x00D7 && cp != 0x00F7) {
return BIDI_L;
}
return BIDI_ON;
}
// Combining Diacritical Marks.
if cp >= 0x0300 && cp <= 0x036F {
return BIDI_NSM;
}
// Hebrew.
if cp >= 0x0590 && cp <= 0x05FF {
if (cp >= 0x0591 && cp <= 0x05BD) || cp == 0x05BF || cp == 0x05C1 || cp == 0x05C2 || cp == 0x05C4 || cp == 0x05C5 || cp == 0x05C7 {
return BIDI_NSM;
}
return BIDI_R;
}
// Arabic.
if cp >= 0x0600 && cp <= 0x06FF {
if is_an_prepend(cp) || (cp >= 0x0660 && cp <= 0x0669) || cp == 0x066B || cp == 0x066C {
return BIDI_AN;
}
if cp >= 0x06F0 && cp <= 0x06F9 {
return BIDI_EN;
}
if cp == 0x0609 || cp == 0x060A || cp == 0x066A {
return BIDI_ET;
}
if cp == 0x060C {
return BIDI_CS;
}
if (cp >= 0x0610 && cp <= 0x061A) || (cp >= 0x064B && cp <= 0x065F) || cp == 0x0670 || (cp >= 0x06D6 && cp <= 0x06DC) || (cp >= 0x06DF && cp <= 0x06E4) || cp == 0x06E7 || cp == 0x06E8 || (cp >= 0x06EA && cp <= 0x06ED) {
return BIDI_NSM;
}
if cp == 0x0606 || cp == 0x0607 || cp == 0x060E || cp == 0x060F || cp == 0x06DE || cp == 0x06E9 {
return BIDI_ON;
}
return BIDI_AL;
}
// Syriac, Arabic Supplement, Thaana, NKo, Samaritan, Mandaic, Arabic Extended-A/B.
if cp >= 0x0700 && cp <= 0x08FF {
if cp == 0x0711 || (cp >= 0x0730 && cp <= 0x074A) || (cp >= 0x07A6 && cp <= 0x07B0) || (cp >= 0x07EB && cp <= 0x07F3) || cp == 0x07FD || (cp >= 0x0816 && cp <= 0x0819) || (cp >= 0x081B && cp <= 0x0823) || (cp >= 0x0825 && cp <= 0x0827) || (cp >= 0x0829 && cp <= 0x082D) || (cp >= 0x0859 && cp <= 0x085B) || (cp >= 0x0898 && cp <= 0x089F) || (cp >= 0x08CA && cp <= 0x08E1) || cp >= 0x08E3 {
return BIDI_NSM;
}
if cp >= 0x07F6 && cp <= 0x07F9 {
return BIDI_ON;
}
if is_an_prepend(cp) {
return BIDI_AN;
}
if cp <= 0x07BF || cp >= 0x0860 {
return BIDI_AL;
}
return BIDI_R;
}
// Mongolian vowel separator (BN), Mongolian free variation selectors (NSM), and
// Combining Diacritical Marks Supplement (NSM).
if cp == 0x180E {
return BIDI_BN;
}
if (cp >= 0x180B && cp <= 0x180D) || cp == 0x180F || (cp >= 0x1DC0 && cp <= 0x1DFF) {
return BIDI_NSM;
}
// General Punctuation, spaces, bidi marks, super/subscripts, currency.
if cp >= 0x2000 && cp <= 0x20CF {
if cp <= 0x200A || cp == 0x2028 || cp == 0x205F {
return BIDI_WS;
}
if (cp >= 0x200B && cp <= 0x200D) || (cp >= 0x202A && cp <= 0x202E) || (cp >= 0x2060 && cp <= 0x2065) || (cp >= 0x206A && cp <= 0x206F) {
return BIDI_BN;
}
if cp == 0x200E {
return BIDI_L;
}
if cp == 0x200F {
return BIDI_R;
}
if cp >= 0x2066 && cp <= 0x2069 {
return BIDI_ON;
}
if cp == 0x202F || cp == 0x2044 {
return BIDI_CS;
}
if cp == 0x2030 || cp == 0x2031 || (cp >= 0x20A0 && cp <= 0x20CF) {
return BIDI_ET;
}
if cp == 0x207A || cp == 0x207B || cp == 0x208A || cp == 0x208B {
return BIDI_ES;
}
if cp == 0x2070 || (cp >= 0x2074 && cp <= 0x2079) || (cp >= 0x2080 && cp <= 0x2089) {
return BIDI_EN;
}
return BIDI_ON;
}
if cp == 0x2212 {
return BIDI_ES;
}
if cp == 0x3000 {
return BIDI_WS;
}
if cp >= 0x20D0 && cp <= 0x20FF {
return BIDI_NSM;
}
// Hebrew and Arabic presentation forms.
if cp >= 0xFB1D && cp <= 0xFDFF {
if cp == 0xFB1E {
return BIDI_NSM;
}
if cp == 0xFB29 {
return BIDI_ES;
}
if cp >= 0xFDD0 && cp <= 0xFDEF {
return BIDI_BN;
}
if cp == 0xFD3E || cp == 0xFD3F || (cp >= 0xFBC0 && cp <= 0xFBC2) {
return BIDI_ON;
}
if cp <= 0xFB4F {
return BIDI_R;
}
return BIDI_AL;
}
if cp >= 0xFE70 && cp <= 0xFEFE {
return BIDI_AL;
}
if cp == 0xFEFF {
return BIDI_BN;
}
// Variation Selectors and Combining Half Marks (before the 0xFE10..=0xFE6F ON range below).
if (cp >= 0xFE00 && cp <= 0xFE0F) || (cp >= 0xFE20 && cp <= 0xFE2F) {
return BIDI_NSM;
}
// Supplementary right-to-left scripts.
if (cp >= 0x10800 && cp <= 0x10FFF) || (cp >= 0x1E800 && cp <= 0x1EFFF) {
if cp >= 0x1EE00 && cp <= 0x1EEFF {
return BIDI_AL;
}
return BIDI_R;
}
// Common neutral punctuation, symbols and emoji.
if (cp >= 0x2100 && cp <= 0x2BFF) || (cp >= 0x3001 && cp <= 0x303F) || (cp >= 0xFE10 && cp <= 0xFE6F) || (cp >= 0xFF01 && cp <= 0xFF0F) || (cp >= 0xFF1A && cp <= 0xFF20) || (cp >= 0xFF3B && cp <= 0xFF40) || (cp >= 0xFF5B && cp <= 0xFF65) || cp == 0xFFFD || (cp >= 0x1F000 && cp <= 0x1FAFF) {
return BIDI_ON;
}
// Tags and adjacent reserved default-ignorable scalars (U+E0000..=U+E00FF) are `BN`.
if cp >= 0xE0000 && cp <= 0xE00FF {
return BIDI_BN;
}
// Variation Selectors Supplement.
if cp >= 0xE0100 && cp <= 0xE01EF {
return BIDI_NSM;
}
BIDI_L
}

/// Low 7-bit mask selecting the `BIDI_*` class packed inside the caller-owned `levels` scratch
/// buffer passed to `bidi_resolve_implicit_in_place`.
pub const BIDI_CLASS_MASK: u8 = 0x7F;

/// High-bit tag marking an original entry in `levels` that resets to the paragraph embedding level
/// under UAX #9 `L1` (`BIDI_WS`, `BIDI_BN`, paired wide-cell tails, or isolate formatters
/// `U+2066..=U+2069`).
pub const BIDI_ORIG_L1_RESET: u8 = 0x80;

/// Maximum implicit embedding level produced by `bidi_resolve_implicit_in_place` (`I1`/`I2`
/// without explicit embeddings, overrides, or isolates).
pub const MAX_BIDI_LEVEL: u8 = 2;

/// Lowest scalar that `bidi_class` maps to `BIDI_R`, `BIDI_AL`, or `BIDI_AN`
/// (Hebrew starts at `U+0590`, Arabic at `U+0600`).
pub const BIDI_RTL_MIN_CP: u32 = 0x0590;

pub(crate) const BIDI_NONE: u8 = 0xFF;

/// Returns `true` when `cls` is one of the three strong UAX #9 classes (`L`, `R`, or `AL`).
pub(crate) fn is_strong_class(cls: u8) -> bool {
cls == BIDI_L || cls == BIDI_R || cls == BIDI_AL
}

/// Returns `true` when `cp` is one of the 10 UAX #29 `Prepend` scalars mapped to `BIDI_AN`
/// (`U+0600..=U+0605`, `U+06DD`, `U+0890..=U+0891`, `U+08E2`).
pub(crate) fn is_an_prepend(cp: u32) -> bool {
(cp >= 0x0600 && cp <= 0x0605) || cp == 0x06DD || cp == 0x0890 || cp == 0x0891 || cp == 0x08E2
}

/// A contiguous logical slice `[start..start + len)` sharing one resolved embedding level,
/// emitted in visual left-to-right order by `bidi_coalesce_and_reorder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BidiRun {
pub start: u64,
pub len: u64,
pub level: u8,
}
rt::shown_piece!(BidiRun);
impl std::fmt::Display for BidiRun {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "BidiRun {{ start: {}, len: {}, level: {} }}", self.start, self.len, self.level)
}
}
impl rt::Hash for BidiRun {
fn hash(&self) -> u64 {
(((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.start)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.len)).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(&self.level)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

impl BidiRun {
/// Returns `true` when the run has an odd (right-to-left) embedding level.
pub fn is_rtl(self) -> bool {
(self.level & 1) != 0
}
}

/// Returns `true` when `cp` is an explicit isolate formatter (`U+2066..=U+2069`, reset under `L1`).
pub fn bidi_is_isolate_formatter(cp: u32) -> bool {
cp >= 0x2066 && cp <= 0x2069
}

/// Pack a raw `BIDI_*` class and optional `L1`-reset flag for `bidi_resolve_implicit_in_place`.
pub fn bidi_pack_class(raw_cls: u8, l1_reset: bool) -> u8 {
let cls: u8 = raw_cls & BIDI_CLASS_MASK;
if l1_reset || cls == BIDI_WS || cls == BIDI_BN {
cls | BIDI_ORIG_L1_RESET
} else {
cls
}
}

/// Reduces the scalars of one UAX #29 grapheme cluster into a single packed UAX #9 class
/// (`BIDI_*` plus optional `BIDI_ORIG_L1_RESET`) with zero heap allocations. Callers should feed
/// one grapheme cluster at a time (for example from `std.text.cluster_bounded`).
///
/// The first non-`BN`, non-`NSM` scalar sets the base class (carrying the `L1` flag for isolate
/// formatters `U+2066..=U+2069`). A later strong scalar (`L`/`R`/`AL`) promotes the base only when
/// the base is one of the 10 `BIDI_AN` UAX #29 `Prepend` scalars (`U+0600..=U+0605`, `U+06DD`,
/// `U+0890..=U+0891`, `U+08E2`), until any subsequent non-`Prepend` non-`BN`, non-`NSM` scalar is
/// seen (so chained `Prepend` scalars still promote, while non-`Prepend` `BIDI_AN` digits and
/// separators or `Prepend` + digit + `SpacingMark`/`Extend` stay `BIDI_AN`). This keeps `W2`/`W7`
/// aligned with the following letter's strong context without promoting other bases (such as `ON`,
/// `EN`, or Arabic-Indic digits and separators) on trailing `SpacingMark` or `Extend` scalars. Any
/// other non-`BN` scalar after the base (such as an `NSM` mark or a non-`NSM` UAX #29 `Extend`
/// scalar like `U+1F3FB..=U+1F3FF`) demotes `ES`/`CS`/`WS` to `ON` (so `ES`/`CS` do not match `W4`
/// and `WS` does not carry `BIDI_ORIG_L1_RESET` under `L1`) and clears `L1` on isolate formatters.
/// An all-`NSM` cluster returns `BIDI_NSM` (no `L1` reset); an empty or all-`BN` cluster returns
/// `BIDI_BN` with `BIDI_ORIG_L1_RESET`.
#[derive(Clone, Copy, Debug)]
pub struct BidiCluster {
pub(crate) base_cls: u8,
pub(crate) base_l1: bool,
pub(crate) promotable: bool,
pub(crate) seen_nsm: bool,
pub(crate) trailing_non_bn: bool,
}

impl BidiCluster {
/// An empty `BidiCluster` accumulator.
pub fn new() -> BidiCluster {
BidiCluster { base_cls: BIDI_NONE, base_l1: false, promotable: false, seen_nsm: false, trailing_non_bn: false }
}
}

impl BidiCluster {
/// Feeds one Unicode scalar `cp` from the cluster into `c`.
pub fn push(&mut self, cp: u32) {
let bc: u8 = bidi_class(cp);
if bc == BIDI_BN {
return;
}
if bc == BIDI_NSM {
if self.base_cls == BIDI_NONE {
self.seen_nsm = true;
} else {
self.trailing_non_bn = true;
}
return;
}
if self.base_cls == BIDI_NONE {
self.base_cls = bc;
self.base_l1 = bidi_is_isolate_formatter(cp);
self.promotable = is_an_prepend(cp);
return;
}
if self.promotable && is_strong_class(bc) {
self.base_cls = bc;
self.base_l1 = false;
self.promotable = false;
self.trailing_non_bn = false;
} else {
if !is_an_prepend(cp) {
self.promotable = false;
}
self.trailing_non_bn = true;
}
}
}

impl BidiCluster {
/// Returns the packed UAX #9 class for all scalars pushed into `c`.
pub fn finish(self) -> u8 {
if self.base_cls != BIDI_NONE {
let cls: u8 = if self.trailing_non_bn && (self.base_cls == BIDI_ES || self.base_cls == BIDI_CS || self.base_cls == BIDI_WS) {
BIDI_ON
} else {
self.base_cls
};
return bidi_pack_class(cls, self.base_l1 && !self.trailing_non_bn);
}
if self.seen_nsm {
return bidi_pack_class(BIDI_NSM, false);
}
bidi_pack_class(BIDI_BN, true)
}
}

/// Resolve UAX #9 implicit embedding levels (`W1`–`W7`, `N1`–`N2`, `I1`–`I2`, and trailing `L1`)
/// strictly in-place over `levels` with zero heap allocations.
///
/// On entry, each element of `levels` holds a raw `BIDI_*` class (low 7 bits) OR'd with
/// `BIDI_ORIG_L1_RESET` (high bit) whenever that entry is an original `WS`, `BN`, or isolate
/// formatter (see `bidi_pack_class`). `BN` entries are ignored during `W1`–`W7`/`N1`–`N2` per
/// `X9` and inherit the preceding resolved level in `I1`/`I2` (or `para_level` at line start and
/// inside the trailing `L1` reset suffix). On exit, every element holds an embedding level in
/// `0..=MAX_BIDI_LEVEL`.
pub fn bidi_resolve_implicit_in_place(levels: &mut Vec<u8>, base_rtl: bool) {
let sos: u8 = if base_rtl {
BIDI_R
} else {
BIDI_L
};
let _ = bidi_resolve_implicit_from(levels, base_rtl, sos);
}

/// Resolve UAX #9 implicit embedding levels (`W1`–`W7`, `N1`–`N2`, `I1`–`I2`, and trailing `L1`)
/// strictly in-place over `levels`, carrying `prev_strong_in` (`BIDI_L`, `BIDI_R`, or `BIDI_AL`)
/// into `W2`/`W7` across soft-wrapped lines and returning the line's pre-`W3` final strong class
/// (`prev_strong_in` when `n == 0` or when no strong scalar or line-initial `NSM` appears, or `sos` when invalid) while
/// keeping `sos`/`eos` at the paragraph direction for `W1`/`N1`–`N2`/`L1`. Invalid
/// `prev_strong_in` values fall back to `sos`. Because `W1` starts `prev_w1 = sos`, a line-initial
/// `BIDI_NSM` (after optional `BN`) takes `sos` and overwrites the carried strong class for
/// `W2`/`W7`.
pub(crate) fn bidi_resolve_implicit_from(levels: &mut Vec<u8>, base_rtl: bool, prev_strong_in: u8) -> u8 {
let sos: u8 = if base_rtl {
BIDI_R
} else {
BIDI_L
};
let eos: u8 = sos;
let init_strong: u8 = if is_strong_class(prev_strong_in) {
prev_strong_in
} else {
sos
};
let n: u64 = levels.len() as u64;
if n == 0 {
return init_strong;
}
let para_level: u8 = if base_rtl {
1
} else {
0
};
// W1, W2, and W3 in a single forward pass (skipping BN per X9).
let mut prev_w1: u8 = sos;
let mut prev_strong_w2: u8 = init_strong;
let mut i: u64 = 0;
while i < n {
let packed: u8 = levels[i as usize];
let raw_cls: u8 = packed & BIDI_CLASS_MASK;
let flag: u8 = packed & BIDI_ORIG_L1_RESET;
if raw_cls == BIDI_BN {
i += 1;
continue;
}
// W1: NSM takes the class of the previous non-BN character (or `sos`).
let mut cls: u8 = if raw_cls == BIDI_NSM {
prev_w1
} else {
raw_cls
};
prev_w1 = cls;
// W2: EN becomes AN when the most recent strong type (back to `sos`) is AL.
if is_strong_class(cls) {
prev_strong_w2 = cls;
} else if cls == BIDI_EN && prev_strong_w2 == BIDI_AL {
cls = BIDI_AN;
}
// W3: AL becomes R.
if cls == BIDI_AL {
cls = BIDI_R;
}
levels[i as usize] = cls | flag;
i += 1;
}
// W4: a single ES between two EN becomes EN; a single CS between two EN or two AN joins them.
let mut prev_w4: u8 = BIDI_NONE;
let mut wi: u64 = 0;
while wi < n {
let raw: u8 = levels[wi as usize];
let mut cls: u8 = raw & BIDI_CLASS_MASK;
if cls == BIDI_BN {
wi += 1;
continue;
}
if cls == BIDI_ES || cls == BIDI_CS {
let mut nj: u64 = wi + 1;
let mut next_w4: u8 = BIDI_NONE;
while nj < n {
let nc: u8 = levels[nj as usize] & BIDI_CLASS_MASK;
if nc != BIDI_BN {
next_w4 = nc;
break;
}
nj += 1;
}
if cls == BIDI_ES && prev_w4 == BIDI_EN && next_w4 == BIDI_EN {
levels[wi as usize] = BIDI_EN | (raw & BIDI_ORIG_L1_RESET);
cls = BIDI_EN;
} else if cls == BIDI_CS && prev_w4 == next_w4 && (prev_w4 == BIDI_EN || prev_w4 == BIDI_AN) {
levels[wi as usize] = prev_w4 | (raw & BIDI_ORIG_L1_RESET);
cls = prev_w4;
}
}
prev_w4 = cls;
wi += 1;
}
// W5: any sequence of ET adjacent to EN becomes EN (forward pass, then backward pass).
let mut prev_is_en: bool = false;
let mut fi: u64 = 0;
while fi < n {
let raw: u8 = levels[fi as usize];
let cls: u8 = raw & BIDI_CLASS_MASK;
if cls == BIDI_BN {
fi += 1;
continue;
}
if cls == BIDI_EN {
prev_is_en = true;
} else if cls == BIDI_ET && prev_is_en {
levels[fi as usize] = BIDI_EN | (raw & BIDI_ORIG_L1_RESET);
} else {
prev_is_en = false;
}
fi += 1;
}
let mut next_is_en: bool = false;
let mut bi: u64 = n;
while bi > 0 {
bi -= 1;
let raw: u8 = levels[bi as usize];
let cls: u8 = raw & BIDI_CLASS_MASK;
if cls == BIDI_BN {
continue;
}
if cls == BIDI_EN {
next_is_en = true;
} else if cls == BIDI_ET && next_is_en {
levels[bi as usize] = BIDI_EN | (raw & BIDI_ORIG_L1_RESET);
} else {
next_is_en = false;
}
}
// W6: remaining ES, ET, and CS become ON.
// W7: EN becomes L when the previous strong type (back to `sos`) is L.
let mut prev_strong_w7: u8 = if init_strong == BIDI_L {
BIDI_L
} else {
BIDI_R
};
let mut si: u64 = 0;
while si < n {
let raw: u8 = levels[si as usize];
let cls: u8 = raw & BIDI_CLASS_MASK;
if cls == BIDI_ES || cls == BIDI_ET || cls == BIDI_CS {
levels[si as usize] = BIDI_ON | (raw & BIDI_ORIG_L1_RESET);
} else if cls == BIDI_L || cls == BIDI_R {
prev_strong_w7 = cls;
} else if cls == BIDI_EN && prev_strong_w7 == BIDI_L {
levels[si as usize] = BIDI_L | (raw & BIDI_ORIG_L1_RESET);
}
si += 1;
}
// N1/N2: resolve neutral runs against matching flanking strong directions (EN and AN count
// as R for N1), or fall back to the embedding direction (`sos`).
let mut prev_dir: u8 = sos;
let mut ni: u64 = 0;
while ni < n {
let cls: u8 = levels[ni as usize] & BIDI_CLASS_MASK;
if cls == BIDI_L {
prev_dir = BIDI_L;
ni += 1;
} else if cls == BIDI_R || cls == BIDI_EN || cls == BIDI_AN {
prev_dir = BIDI_R;
ni += 1;
} else {
let mut nj: u64 = ni + 1;
while nj < n {
let nc: u8 = levels[nj as usize] & BIDI_CLASS_MASK;
if nc == BIDI_L || nc == BIDI_R || nc == BIDI_EN || nc == BIDI_AN {
break;
}
nj += 1;
}
let next_dir: u8 = if nj < n {
if (levels[nj as usize] & BIDI_CLASS_MASK) == BIDI_L {
BIDI_L
} else {
BIDI_R
}
} else {
eos
};
let resolved: u8 = if prev_dir == next_dir {
prev_dir
} else {
sos
};
let mut nk: u64 = ni;
while nk < nj {
let raw: u8 = levels[nk as usize];
if (raw & BIDI_CLASS_MASK) != BIDI_BN {
levels[nk as usize] = resolved | (raw & BIDI_ORIG_L1_RESET);
}
nk += 1;
}
ni = nj;
}
}
// L1: locate the trailing run of original WS, BN, paired-tail, and isolate-formatter entries
// (`U+2066..=U+2069`) that resets to `para_level`.
let mut l1_start: u64 = n;
while l1_start > 0 && (levels[(l1_start - 1) as usize] & BIDI_ORIG_L1_RESET) != 0 {
l1_start -= 1;
}
// I1/I2: map final classes to implicit embedding levels (BN inherits the preceding level).
let mut prev_level: u8 = para_level;
let mut ki: u64 = 0;
while ki < l1_start {
let cls: u8 = levels[ki as usize] & BIDI_CLASS_MASK;
let lvl: u8 = if cls == BIDI_BN {
prev_level
} else if !base_rtl {
if cls == BIDI_R {
1
} else if cls == BIDI_AN || cls == BIDI_EN {
2
} else {
0
}
} else {
if cls == BIDI_L || cls == BIDI_EN || cls == BIDI_AN {
2
} else {
1
}
};
levels[ki as usize] = lvl;
prev_level = lvl;
ki += 1;
}
while ki < n {
levels[ki as usize] = para_level;
ki += 1;
}
prev_strong_w2
}

/// Reverse the half-open slice `items[from..to]` in place without allocating (no-op if empty,
/// length 1, or out of bounds).
pub(crate) fn reverse_range<T>(items: &mut Vec<T>, from: u64, to: u64) {
if to <= from || to - from <= 1 || to > items.len() as u64 {
return;
}
let mut a: u64 = from;
let mut b: u64 = to - 1;
while a < b {
items.swap(a as usize, b as usize);
a += 1;
b -= 1;
}
}

/// Zero-allocation in-place interface over a reorderable sequence (either `Vec<BidiRun>` or parallel
/// `ParallelLevels<T>`) consumed by `bidi_reorder_l2`.
pub trait BidiL2 {
fn l2_len(&self) -> u64;
fn l2_level(&self, i: u64) -> u8;
fn l2_reverse(&mut self, from: u64, to: u64);
}

impl BidiL2 for Vec<BidiRun> {
fn l2_len(&self) -> u64 {
self.len() as u64
}
fn l2_level(&self, i: u64) -> u8 {
self[i as usize].level
}
fn l2_reverse(&mut self, from: u64, to: u64) {
reverse_range(self, from, to);
}
}

/// Items paired with a parallel embedding-level slice so `L2` reverses them together.
#[derive(Clone, Debug)]
pub(crate) struct ParallelLevels<T> {
pub(crate) items: Vec<T>,
pub(crate) base: u64,
pub(crate) levels: Vec<u8>,
}

impl<T: Sized> BidiL2 for ParallelLevels<T> {
fn l2_len(&self) -> u64 {
self.levels.len() as u64
}
fn l2_level(&self, i: u64) -> u8 {
self.levels[i as usize]
}
fn l2_reverse(&mut self, from: u64, to: u64) {
{ let item_14__ = self.base + from; let item_15__ = self.base + to; reverse_range(&mut self.items, item_14__, item_15__) };
reverse_range(&mut self.levels, from, to);
}
}

/// Single shared UAX #9 `L2` traversal: reverse every contiguous maximal sequence with
/// `level >= lvl` from `max_level` down to the lowest odd level.
pub(crate) fn bidi_reorder_l2<C: BidiL2>(seq: &mut C) {
let n: u64 = seq.l2_len();
if n <= 1 {
return;
}
let mut max_level: u8 = 0;
let mut min_odd: u8 = 0xFF;
for i in 0u64..n {
let lvl: u8 = seq.l2_level(i);
if lvl > max_level {
max_level = lvl;
}
if (lvl & 1) != 0 && lvl < min_odd {
min_odd = lvl;
}
}
if min_odd > max_level {
return;
}
let mut lvl: u8 = max_level;
while lvl >= min_odd {
let mut ri: u64 = 0;
while ri < n {
if seq.l2_level(ri) >= lvl {
let mut rj: u64 = ri + 1;
while rj < n && seq.l2_level(rj) >= lvl {
rj += 1;
}
seq.l2_reverse(ri, rj);
ri = rj;
} else {
ri += 1;
}
}
lvl -= 1;
}
}

/// Reorder `runs` in-place per UAX #9 `L2`, reversing every contiguous maximal sequence with
/// `run.level >= lvl` from `max_level` down to the lowest odd level.
pub fn bidi_reorder_runs_in_place(runs: &mut Vec<BidiRun>) {
bidi_reorder_l2(runs);
}

/// Reorder `items[base..base + levels.len()]` in-place per UAX #9 `L2` using parallel
/// embedding `levels`; `levels` is also permuted into visual order so nested passes stay
/// aligned. Returns silently when `base + levels.len() > items.len()`.
pub(crate) fn bidi_reorder_by_levels<T>(items: &mut Vec<T>, base: u64, levels: &mut Vec<u8>) {
let n: u64 = levels.len() as u64;
if n <= 1 || base > items.len() as u64 || n > items.len() as u64 - base {
return;
}
let mut seq = ParallelLevels::<T> { items: std::mem::replace(items, Vec::new()), base, levels: std::mem::replace(levels, Vec::new()) };
bidi_reorder_l2(&mut seq);
*items = seq.items;
*levels = seq.levels;
}

/// Clear `runs`, append contiguous equal-level `BidiRun` slices from `levels`, and reorder them
/// in-place per UAX #9 `L2` (zero allocations when `runs.cap()` fits the emitted run count).
pub fn bidi_coalesce_and_reorder(levels: &[u8], runs: &mut Vec<BidiRun>) {
runs.clear();
let n: u64 = levels.len() as u64;
let mut i: u64 = 0;
while i < n {
let lvl: u8 = levels[i as usize];
let mut j: u64 = i + 1;
while j < n && levels[j as usize] == lvl {
j += 1;
}
runs.push(BidiRun { start: i, len: j - i, level: lvl });
i = j;
}
bidi_reorder_runs_in_place(runs);
}
