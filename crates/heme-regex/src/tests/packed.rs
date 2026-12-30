//! `pkg/regex/ucd/packed_tests.blood`.
use crate::*;

#[test]
fn packed_ucd_tables_match_every_source_script_binary_gc_and_age_entry() {
rt::testing::check(|| {
for i in 0u64..UCD_SCRIPTS.len() as u64 {
let row = &UCD_SCRIPTS[i as usize];
let sc: PackedSpan = PACKED_PROPS.script_tables[i as usize];
let scx: PackedSpan = PACKED_PROPS.script_ext_tables[i as usize];
assert!(row.table.len() as u64 == sc.len as u64 && rt::text::matches_at(&PACKED_PROPS.tables, sc.off as u64, row.table));
assert!(row.scx.len() as u64 == scx.len as u64 && rt::text::matches_at(&PACKED_PROPS.tables, scx.off as u64, row.scx));
assert!(matches!(ucd_sc_find_script(row.long, 0, row.long.len() as u64), Some(g1) if g1.off == sc.off && g1.len == sc.len));
assert!(matches!(ucd_sc_find_script(row.code, 0, row.code.len() as u64), Some(g2) if g2.off == sc.off && g2.len == sc.len));
assert!(matches!(ucd_sc_find_scx(row.code, 0, row.code.len() as u64), Some(g3) if g3.off == scx.off && g3.len == scx.len));
let norm: Str = normalize_prop_name(row.long);
assert!(script_table(&norm) == Some(Str::from(&*row.table)));
}
for i in 0u64..UCD_BINARY_ALIASES.len() as u64 {
let entry = &UCD_BINARY_ALIASES[i as usize];
let sp: PackedSpan = PACKED_PROPS.binary_tables[i as usize];
assert!(entry.table.len() as u64 == sp.len as u64 && rt::text::matches_at(&PACKED_PROPS.tables, sp.off as u64, entry.table));
assert!(matches!(ucd_sc_find_binary(entry.alias, 0, entry.alias.len() as u64), Some(got) if got.off == sp.off && got.len == sp.len));
assert!(script_table(entry.alias) == Some(Str::from(&*entry.table)));
}
for i in 0u64..UCD_GC_LONG_ALIASES.len() as u64 {
let entry = &UCD_GC_LONG_ALIASES[i as usize];
assert_eq!(gc_mask_long(entry.alias), entry.mask);
}
for i in 0u64..UCD_AGE_ALIASES.len() as u64 {
let lo: u64 = PACKED_AGE_ALIASES.offsets[i as usize] as u64;
let hi: u64 = PACKED_AGE_ALIASES.offsets[(i + 1) as usize] as u64;
assert!(UCD_AGE_ALIASES[i as usize].len() as u64 == hi - lo && rt::text::matches_at(&PACKED_AGE_ALIASES.data, lo, UCD_AGE_ALIASES[i as usize]));
let mut q: Str = Str::lit("age=");
q.push_str(UCD_AGE_ALIASES[i as usize]);
assert!(matches!(lookup_age_chars(&q), Some(_)));
}
Ok(())
});
}
