// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
/// The accent `--accent` names, by its lowercase name or `mono`.
pub(crate) fn accent_preset_from_cli(v: &str) -> Option<AccentPreset> {
{ let mut lower: String = String::from(::heme_rt::made::text::lower(&*((v).trim_matches(|c: char| matches!(c as u32, 32 | 9 | 10 | 12 | 13)).to_owned()))); { let mut hit: Option<AccentPreset> = if (((&*(lower)) == (&*("mono")))) {
Some(AccentPreset::Monochrome)
} else {
None
}; {
for mut i in (0u64)..(ACCENT_PRESET_COUNT) {{
{ let mut acc: AccentPreset = AccentPreset__from_ix(i); if (((&*(String::from(::heme_rt::made::text::lower(&*(AccentPreset__name(acc)))))) == (&*(lower)))) {
hit = Some(acc)
} }
}};
hit
} } }
}

#[derive(PartialEq, Clone, Copy)]
pub enum AccentPreset { Sapphire, Monochrome, Copper, Teal }

pub(crate) const ACCENT_PRESET_COUNT: u64 = 4u64;

/// The preset at index `i`; an unknown index reads as the first.
pub fn AccentPreset__from_ix(i: u64) -> AccentPreset { #[cfg(test)] let _b2r_budget_guard__=::heme_rt::testing::AllocBudget::new(0u64); {
if (((i) == (1u64))) {
AccentPreset::Monochrome
} else {
if (((i) == (2u64))) {
AccentPreset::Copper
} else {
if (((i) == (3u64))) {
AccentPreset::Teal
} else {
AccentPreset::Sapphire
}
}
}
} }

pub fn AccentPreset__name(a: AccentPreset) -> String {
match a {AccentPreset::Sapphire => {"Sapphire".to_owned()}, AccentPreset::Monochrome => {"Monochrome".to_owned()}, AccentPreset::Copper => {"Copper".to_owned()}, AccentPreset::Teal => {"Teal".to_owned()}}
}

#[cfg(test)]
#[global_allocator]
static B2R_TEST_COUNTING_ALLOCATOR__: ::heme_rt::testing::Counting = ::heme_rt::testing::Counting;
