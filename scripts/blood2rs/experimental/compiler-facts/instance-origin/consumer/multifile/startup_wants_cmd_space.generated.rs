// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
/// True when startup should try `⌘Space`: explicit `--hotkey` wins; otherwise `resolve_summon_hotkey`.
pub(crate) fn startup_wants_cmd_space(cli_hotkey: SummonHotkey, pref: SummonHotkey, spotlight_active: bool) -> bool { #[cfg(test)] let _b2r_budget_guard__=::heme_rt::testing::AllocBudget::new(0u64); {
match cli_hotkey {SummonHotkey::CmdSpace => {true}, SummonHotkey::OptSpace | SummonHotkey::CtrlSpace | SummonHotkey::Copilot | SummonHotkey::DoubleTap {..} | SummonHotkey::Custom {..} => {false}, SummonHotkey::Auto => {resolve_summon_hotkey(pref, spotlight_active)}}
} }

/// Preferred global summon chord (`overrides.tsv` `K\t<slug>`; `H\t` is already
/// taken by per-item `UserHotkey` rows, and `Auto` omits the `K\t` row).
#[derive(PartialEq, Clone, Copy)]
pub enum SummonHotkey { Auto, CmdSpace, OptSpace, CtrlSpace, Copilot, DoubleTap {
mods: u32
}, Custom {
mac_keycode: u32,
mods: u32,
key_ascii: u32
} }

/// True when startup should register `⌘Space` rather than `⌥Space`: never when `OptSpace` was
/// chosen, and for `Auto` or `CmdSpace` only when macOS Spotlight does not currently hold `⌘Space`.
pub(crate) fn resolve_summon_hotkey(pref: SummonHotkey, spotlight_active: bool) -> bool { #[cfg(test)] let _b2r_budget_guard__=::heme_rt::testing::AllocBudget::new(0u64); {
match pref {SummonHotkey::OptSpace | SummonHotkey::CtrlSpace | SummonHotkey::Copilot | SummonHotkey::DoubleTap {..} | SummonHotkey::Custom {..} => {false}, SummonHotkey::Auto | SummonHotkey::CmdSpace => {(!(spotlight_active))}}
} }

#[cfg(test)]
#[global_allocator]
static B2R_TEST_COUNTING_ALLOCATOR__: ::heme_rt::testing::Counting = ::heme_rt::testing::Counting;
