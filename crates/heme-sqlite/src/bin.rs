//! `hsqlite`, translated from Blood.
#![cfg_attr(not(test), no_main)]
heme_rt::main!(heme_sqlite::main, heme_rt::heme_alloc::SmallHeap);
