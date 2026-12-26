use super::*;

#[test]
fn hot_core_bsqlite_structs_stay_within_size_ceilings() -> TestResult {
    // Zero-slack ceilings: inline growth in Database or Session fails here.
    assert!((std::mem::size_of::<Database>() as u64) <= 7352);
    assert!((std::mem::size_of::<Session>() as u64) <= 7200);
    assert!((std::mem::size_of::<Statement>() as u64) <= 944);
    assert!((std::mem::size_of::<Pager>() as u64) <= 3208);
    assert!((std::mem::size_of::<Cursor>() as u64) <= 136);
    Ok(())
}
