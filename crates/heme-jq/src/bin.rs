//! `hjq`, translated from Blood.
#![cfg_attr(not(test), no_main)]
heme_rt::main!(heme_jq::main, heme_rt::heme_alloc::SmallHeap);
