// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
pub fn main() -> bool {
{ let mut source: Vec<String> = vec!["".to_owned(), "a b".to_owned(), "雪".to_owned()]; { let mut empty: Observation = observe(&(source), 0u64); { let mut spaced: Observation = observe(&(source), 1u64); { let mut marked: Observation = observe(&(source), 2u64); { let mut retained: Observation = owned_after_scope(); (((!((empty).matches_words))) && ((!((empty).matches_marker))) && (((&*((empty).owned)) == (&*("")))) && ((spaced).matches_words) && ((!((spaced).matches_marker))) && (((&*((spaced).owned)) == (&*("a b")))) && ((!((marked).matches_words))) && ((marked).matches_marker) && (((&*((marked).owned)) == (&*("雪")))) && ((!((retained).matches_words))) && ((retained).matches_marker) && (((&*((retained).owned)) == (&*("雪")))) && (((&*((&*((source)[usize::try_from(0u64).expect("Blood index conversion")])))) == (&*("")))) && (((&*((&*((source)[usize::try_from(1u64).expect("Blood index conversion")])))) == (&*("a b")))) && (((&*((&*((source)[usize::try_from(2u64).expect("Blood index conversion")])))) == (&*("雪"))))) } } } } }
}

#[test]
#[doc = "app.local indexed text is borrowed until explicit clone and can return owned data"]
fn b2r_test_5() {
assert!(main(), "Blood assertion")
}

pub fn observe(items: &Vec<String>, position: u64) -> Observation {
{ let mut held: &str = (&*((items)[usize::try_from(position).expect("Blood index conversion")])); Observation {matches_words: ((&*(held)) == (&*("a b"))), matches_marker: marker(&(held)), owned: String::from(&*(held))} }
}

pub fn owned_after_scope() -> Observation {
{ let mut temporary: Vec<String> = vec!["雪".to_owned()]; observe(&(temporary), 0u64) }
}

pub struct Observation { pub matches_words: bool,
pub matches_marker: bool,
pub owned: String }

pub fn marker(t: &str) -> bool {
((&*(t)) == (&*("雪")))
}

