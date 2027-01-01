// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
pub fn parse_next(args: &Vec<String>, i: u64) -> u64 {
match ::heme_rt::made::num::parse_u64(&*((&*((args)[usize::try_from((i).checked_add(1u64).expect("Blood integer arithmetic trap")).expect("Blood index conversion")])))) { Ok(b2r_value__) => b2r_value__, Err(_) => {0u64} }
}

