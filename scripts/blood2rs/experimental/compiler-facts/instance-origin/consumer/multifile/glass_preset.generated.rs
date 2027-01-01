// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
pub(crate) fn glass_preset_from_cli(v: &str) -> Option<GlassPreset> {
match &*(String::from(::heme_rt::made::text::lower(&*((v).trim_matches(|c: char| matches!(c as u32, 32 | 9 | 10 | 12 | 13)).to_owned())))) {"1" | "dusk" | "smoked" | "soft" => {Some(GlassPreset::Dusk)}, "2" | "obsidian" => {Some(GlassPreset::Obsidian)}, "3" | "carbon" | "matte" => {Some(GlassPreset::Carbon)}, "4" | "custom1" => {Some(GlassPreset::Custom1)}, "5" | "custom2" => {Some(GlassPreset::Custom2)}, "6" | "custom3" => {Some(GlassPreset::Custom3)}, "7" | "custom4" => {Some(GlassPreset::Custom4)}, "8" | "custom5" => {Some(GlassPreset::Custom5)}, "9" | "custom6" => {Some(GlassPreset::Custom6)}, "10" | "mist" | "airy" => {Some(GlassPreset::Mist)}, "11" | "solid" | "opaque" | "void" | "oled" => {Some(GlassPreset::Solid)}, _ => {None}}
}

pub(crate) fn glass_preset_id(p: GlassPreset) -> u64 { #[cfg(test)] let _b2r_budget_guard__=::heme_rt::testing::AllocBudget::new(0u64); {
match p {GlassPreset::Dusk => {1u64}, GlassPreset::Obsidian => {2u64}, GlassPreset::Carbon => {3u64}, GlassPreset::Custom1 => {4u64}, GlassPreset::Custom2 => {5u64}, GlassPreset::Custom3 => {6u64}, GlassPreset::Custom4 => {7u64}, GlassPreset::Custom5 => {8u64}, GlassPreset::Custom6 => {9u64}, GlassPreset::Mist => {10u64}, GlassPreset::Solid => {11u64}, GlassPreset::Custom => {0u64}}
} }

#[derive(PartialEq, Clone, Copy)]
pub enum GlassPreset { Dusk, Obsidian, Carbon, Mist, Solid, Custom1, Custom2, Custom3, Custom4, Custom5, Custom6, Custom }

#[cfg(test)]
#[global_allocator]
static B2R_TEST_COUNTING_ALLOCATOR__: ::heme_rt::testing::Counting = ::heme_rt::testing::Counting;
