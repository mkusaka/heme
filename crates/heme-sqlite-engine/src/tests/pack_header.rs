use super::*;

// Frozen public consumer tests, kept verbatim with the same-file helpers they
// (or another public file) use.
#[test]
fn a_wide_header_grows_in_place_between_short_records_without_disturbing_the_page_trailer()
-> TestResult {
    let mut img = bk_header_image(512, 2);
    img[20] = 16;
    for i in 1008u64..1024 {
        img[i as usize] = 0xab;
    }
    let mut vals: Vec<OwnedVal> = Vec::new();
    for i in 0u64..127 {
        vals.push(OwnedVal::Int((i % 2) as i64));
    }
    let rows: Vec<WriteRow> = vec![
        WriteRow {
            id: 1,
            vals: vec![OwnedVal::Int(42)],
        },
        WriteRow { id: 128, vals },
        WriteRow {
            id: 129,
            vals: vec![OwnedVal::Null],
        },
    ];
    pack_tree(
        &mut img,
        512,
        2,
        PayloadKind::Table,
        &rows,
        &Vec::new(),
        &Vec::new(),
    )?;
    let page = &(&img)[512..1024];
    let off = page_cell_off(page, 0, 0)?;
    assert!(&page[off as usize..(off + 5) as usize] == b"\x03\x01\x02\x01\x2a");
    let wide = page_cell_off(page, 0, 1)?;
    assert!(&page[wide as usize..(wide + 6) as usize] == b"\x81\x01\x81\x00\x81\x01");
    for i in 0u64..127 {
        assert_eq!(page[(wide + 6 + i) as usize], (8 + i % 2) as u8);
    }
    let last = page_cell_off(page, 0, 2)?;
    assert!(&page[last as usize..(last + 5) as usize] == b"\x02\x81\x01\x02\x00");
    for i in 496u64..512 {
        assert_eq!(page[i as usize], 0xab);
    }
    Ok(())
}
