//! Translated from `std.tests.mem`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn u8_has_the_same_size_and_alignment_at_runtime_and_in_const() {
    rt::testing::check(|| {
        assert_eq!(rt::mem_tests::BYTE_SIZE, 1);
        assert_eq!(rt::mem_tests::BYTE_ALIGN, 1);
        assert_eq!(std::mem::size_of::<u8>() as u64, 1);
        assert_eq!(std::mem::align_of::<u8>() as u64, 1);
        assert_eq!(rt::mem_tests::generic_size::<u8>(), 1);
        assert_eq!(rt::mem_tests::generic_align::<u8>(), 1);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn f32_has_the_same_size_and_alignment_at_runtime_and_in_const() {
    rt::testing::check(|| {
        assert_eq!(rt::mem_tests::FLOAT_SIZE, 4);
        assert_eq!(rt::mem_tests::FLOAT_ALIGN, 4);
        assert_eq!(std::mem::size_of::<f32>() as u64, 4);
        assert_eq!(std::mem::align_of::<f32>() as u64, 4);
        assert_eq!(rt::mem_tests::generic_size::<f32>(), 4);
        assert_eq!(rt::mem_tests::generic_align::<f32>(), 4);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn u64_has_the_same_size_and_alignment_at_runtime_and_in_const() {
    rt::testing::check(|| {
        assert_eq!(rt::mem_tests::WORD_SIZE, 8);
        assert_eq!(rt::mem_tests::WORD_ALIGN, 8);
        assert_eq!(std::mem::size_of::<u64>() as u64, 8);
        assert_eq!(std::mem::align_of::<u64>() as u64, 8);
        assert_eq!(rt::mem_tests::generic_size::<u64>(), 8);
        assert_eq!(rt::mem_tests::generic_align::<u64>(), 8);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn nopad_has_the_same_size_and_alignment_at_runtime_and_in_const() {
    rt::testing::check(|| {
        assert_eq!(rt::mem_tests::NOPAD_SIZE, 8);
        assert_eq!(rt::mem_tests::NOPAD_ALIGN, 4);
        assert_eq!(std::mem::size_of::<NoPad>() as u64, 8);
        assert_eq!(std::mem::align_of::<NoPad>() as u64, 4);
        assert_eq!(rt::mem_tests::generic_size::<NoPad>(), 8);
        assert_eq!(rt::mem_tests::generic_align::<NoPad>(), 4);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn aligned_has_the_same_size_and_alignment_at_runtime_and_in_const() {
    rt::testing::check(|| {
        assert_eq!(rt::mem_tests::ALIGNED_SIZE, 16);
        assert_eq!(rt::mem_tests::ALIGNED_ALIGN, 16);
        assert_eq!(std::mem::size_of::<Aligned>() as u64, 16);
        assert_eq!(std::mem::align_of::<Aligned>() as u64, 16);
        assert_eq!(rt::mem_tests::generic_size::<Aligned>(), 16);
        assert_eq!(rt::mem_tests::generic_align::<Aligned>(), 16);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn wrapped_has_the_same_size_and_alignment_at_runtime_and_in_const() {
    rt::testing::check(|| {
        assert_eq!(rt::mem_tests::WRAPPED_SIZE, 8);
        assert_eq!(rt::mem_tests::WRAPPED_ALIGN, 8);
        assert_eq!(std::mem::size_of::<Wrapped>() as u64, 8);
        assert_eq!(std::mem::align_of::<Wrapped>() as u64, 8);
        assert_eq!(rt::mem_tests::generic_size::<Wrapped>(), 8);
        assert_eq!(rt::mem_tests::generic_align::<Wrapped>(), 8);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn tag_has_the_same_size_and_alignment_at_runtime_and_in_const() {
    rt::testing::check(|| {
        assert_eq!(rt::mem_tests::TAG_SIZE, 4);
        assert_eq!(rt::mem_tests::TAG_ALIGN, 4);
        assert_eq!(std::mem::size_of::<rt::mem_tests::Tag>() as u64, 4);
        assert_eq!(std::mem::align_of::<rt::mem_tests::Tag>() as u64, 4);
        assert_eq!(rt::mem_tests::generic_size::<rt::mem_tests::Tag>(), 4);
        assert_eq!(rt::mem_tests::generic_align::<rt::mem_tests::Tag>(), 4);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn volatile_zero_wipes_0_1_32_subslice_preserving_neighbors_and_4096_byte_slices() {
    rt::testing::check(|| {
        {
            let empty = &mut rt::filled::<u8>(0, 0)[..];
            rt::volatile_zero(empty);
            assert_eq!(empty.len() as u64, 0);
            let one = &mut rt::filled::<u8>(0xA5, 1)[..];
            rt::volatile_zero(one);
            assert_eq!(one[0], 0);
            let key = &mut rt::filled::<u8>(0, 32)[..];
            for i in 0..32u64 {
                key[i as usize] = (i + 1) as u8;
            }
            rt::volatile_zero(key);
            for i in 0..32u64 {
                assert_eq!(key[i as usize], 0);
            }
            let big = &mut rt::filled::<u8>(0x5A, 4096)[..];
            rt::volatile_zero(big);
            assert!(big[0] == 0 && big[2048] == 0 && big[4095] == 0);
        }
        let mut backing: Vec<u8> = vec![0xCC; 16];
        let mid = &mut backing[4..12];
        rt::volatile_zero(mid);
        for i in 0..4u64 {
            assert_eq!(backing[i as usize], 0xCC);
        }
        for i in 4..12u64 {
            assert_eq!(backing[i as usize], 0);
        }
        for i in 12..16u64 {
            assert_eq!(backing[i as usize], 0xCC);
        }
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn mem_replace_moves_a_vec_field_out_of_a_vec_element_and_leaves_the_new_value_in_place() {
    rt::testing::check(|| {
        let mut ts: Vec<Track> = rt::mem_tests::tracks();
        let mut got: Vec<Str> = std::mem::replace(&mut ts[0].notes, vec![Str::lit("fresh")]);
        got.push(Str::lit("more"));
        ts[0].notes.push(Str::lit("again"));
        assert!(got.len() == 3 && got[0] == "x" && got[2] == "more");
        assert!(ts[0].notes.len() == 2 && ts[0].notes[0] == "fresh" && ts[0].notes[1] == "again");
        assert!(ts[1].notes.len() == 1 && ts[1].notes[0] == "z");
        let mut s: Str = Str::lit("one");
        let old: Str = std::mem::replace(&mut s, Str::lit("two"));
        s.push_str("!");
        assert!(old == "one" && s == "two!");
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn mem_swap_exchanges_two_locals_and_a_local_with_a_vec_element_s_field() {
    rt::testing::check(|| {
        let mut a: Str = Str::lit("left");
        let mut b: Str = Str::lit("right");
        std::mem::swap(&mut a, &mut b);
        assert!(a == "right" && b == "left");
        let mut ts: Vec<Track> = rt::mem_tests::tracks();
        let mut mine: Vec<Str> = vec![Str::lit("w")];
        std::mem::swap(&mut ts[1].notes, &mut mine);
        assert!(mine.len() == 1 && mine[0] == "z");
        assert!(ts[1].notes.len() == 1 && ts[1].notes[0] == "w");
        let mut n: u64 = 1;
        let mut m: u64 = 2;
        std::mem::swap(&mut n, &mut m);
        assert!(n == 2 && m == 1);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn mem_take_leaves_the_default_behind_one_element_at_a_time() {
    rt::testing::check(|| {
        let mut ts: Vec<Track> = rt::mem_tests::tracks();
        let all: Vec<Vec<Str>> = rt::mem_tests::drain_notes(&mut ts);
        assert!(all.len() == 2 && all[0].len() == 2 && all[0][1] == "y" && all[1][0] == "z");
        assert!(ts[0].notes.is_empty() && ts[1].notes.is_empty());
        let name: Str = std::mem::take(&mut ts[1].name);
        assert!(name == "b" && ts[1].name == "" && ts[0].name == "a");
        let mut o: Option<Str> = Some(Str::lit("held"));
        let was: Option<Str> = std::mem::take(&mut o);
        assert!(matches!(was, Some(_)) && matches!(o, None));
        let back: Option<Str> = std::mem::replace(&mut o, Some(Str::lit("again")));
        assert!(matches!(back, None) && matches!(o, Some(_)));
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn replace_and_swap_move_linear_values_without_dropping_either_one() {
    rt::testing::check(|| {
        let mut wallet = Wallet {
            ticket: Ticket { id: 1 },
        };
        let mut current = Ticket { id: 2 };
        std::mem::swap(&mut wallet.ticket, &mut current);
        let previous = std::mem::replace(&mut wallet.ticket, Ticket { id: 3 });
        let Wallet { ticket } = wallet;
        assert_eq!(rt::mem_tests::redeem(current), 1);
        assert_eq!(rt::mem_tests::redeem(previous), 2);
        assert_eq!(rt::mem_tests::redeem(ticket), 3);
        let mut left: Option<Ticket> = Some(Ticket { id: 4 });
        let mut right: Option<Ticket> = None;
        std::mem::swap(&mut left, &mut right);
        let old = std::mem::replace(&mut right, None);
        assert_eq!(rt::mem_tests::redeem_if_present(left), 0);
        assert_eq!(rt::mem_tests::redeem_if_present(right), 0);
        assert_eq!(rt::mem_tests::redeem_if_present(old), 4);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn mem_operations_move_an_owned_element_through_an_index_a_slice_or_a_loop() {
    rt::testing::check(|| {
        let mut names: Vec<Str> = vec![Str::lit("one"), Str::lit("two")];
        assert_eq!(&*std::mem::replace(&mut names[0], Str::lit("first")), "one");
        let second = &mut names[1..2];
        assert_eq!(&*rt::mem_tests::take_first(second), "two");
        assert!(names[0] == "first" && names[1] == "");
        let mut pair: [Str; 2] = [Str::lit("a"), Str::lit("b")];
        std::mem::swap(&mut pair[1], &mut names[0]);
        assert!(pair[0] == "a" && pair[1] == "first");
        let mut taken: Vec<Str> = Vec::new();
        for name in names.iter_mut() {
            taken.push(std::mem::take(name));
        }
        assert!(taken.len() == 2 && taken[0] == "b" && taken[1] == "");
        assert!(names[0] == "" && names[1] == "");
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn defer_restores_a_taken_value_with_its_edits_when_a_later_call_fails() {
    rt::testing::check(|| {
        let mut slot: Option<Vec<u64>> = Some(vec![1]);
        assert!(rt::mem_tests::record_then_stop(&mut slot).is_err());
        assert!(matches!(&slot, Some(draws) if draws.len() == 2 && draws[0] == 1 && draws[1] == 2));
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn mem_take_moves_a_linear_option_out_and_leaves_default_none_behind() {
    rt::testing::check(|| {
        let mut slot: Option<Ticket> = Default::default();
        assert!(slot.is_none());
        let empty = std::mem::take(&mut slot);
        assert!(slot.is_none());
        assert_eq!(rt::mem_tests::redeem_if_present(empty), 0);
        assert_eq!(rt::mem_tests::redeem_if_present(slot), 0);
        let mut held: Option<Ticket> = Some(Ticket { id: 17 });
        let taken = std::mem::take(&mut held);
        assert!(held.is_none());
        assert_eq!(rt::mem_tests::redeem_if_present(taken), 17);
        assert_eq!(rt::mem_tests::redeem_if_present(held), 0);
        let mut holder = TicketSlot {
            ticket: Some(Ticket { id: 29 }),
        };
        let from_field = std::mem::take(&mut holder.ticket);
        let TicketSlot { ticket: leftover } = holder;
        assert!(leftover.is_none());
        assert_eq!(rt::mem_tests::redeem_if_present(from_field), 29);
        assert_eq!(rt::mem_tests::redeem_if_present(leftover), 0);
        Ok(())
    });
}

// std/mem_tests.blood
#[test]
#[cfg(test)]
fn volatile_zero_slice_handles_empty_single_odd_large_vec_array_generic_and_subslice_neighbors() {
    rt::testing::check(|| {
        let mut empty_arr: [u64; 0] = [];
        rt::volatile_zero(&mut empty_arr);
        let mut empty_vec: Vec<u32> = Vec::new();
        rt::volatile_zero(&mut empty_vec);
        assert_eq!(empty_vec.len() as u64, 0);
        let mut one: [u64; 1] = [0xFEED_FACE_CAFE_BEEF];
        rt::volatile_zero(&mut one);
        assert_eq!(one[0], 0);
        let mut odd: [u32; 17] = [0xA5A5_5A5A; 17];
        rt::volatile_zero(&mut odd);
        for i in 0..17u64 {
            assert_eq!(odd[i as usize], 0);
        }
        let mut arr: [u64; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
        rt::volatile_zero(&mut arr[2..2]);
        for i in 0..8u64 {
            assert_eq!(arr[i as usize], i + 1);
        }
        rt::volatile_zero(&mut arr[2..6]);
        assert!(arr[0] == 1 && arr[1] == 2);
        for i in 2..6u64 {
            assert_eq!(arr[i as usize], 0);
        }
        assert!(arr[6] == 7 && arr[7] == 8);
        let mut vec_u64: Vec<u64> = vec![10, 20, 30, 40, 50];
        rt::volatile_zero(&mut vec_u64[1..4]);
        assert!(
            vec_u64[0] == 10
                && vec_u64[1] == 0
                && vec_u64[2] == 0
                && vec_u64[3] == 0
                && vec_u64[4] == 50
        );
        rt::volatile_zero(&mut vec_u64);
        assert_eq!(vec_u64.len() as u64, 5);
        for i in 0..5u64 {
            assert_eq!(vec_u64[i as usize], 0);
        }
        let mut gen_i32: [i32; 3] = [-1, 2, -3];
        rt::mem_tests::wipe_zero_alloc_generic(&mut gen_i32);
        for i in 0..3u64 {
            assert_eq!(gen_i32[i as usize], 0);
        }
        let mut sl_backing: [u64; 6] = [100, 200, 300, 400, 500, 600];
        rt::mem_tests::wipe_slice_sub(&mut sl_backing);
        assert!(
            sl_backing[0] == 100
                && sl_backing[1] == 0
                && sl_backing[2] == 0
                && sl_backing[3] == 0
                && sl_backing[4] == 500
                && sl_backing[5] == 600
        );
        {
            let empty_sl = &mut rt::filled::<u64>(0, 0)[..];
            rt::volatile_zero(empty_sl);
            assert_eq!(empty_sl.len() as u64, 0);
            let big64 = &mut rt::filled::<u64>(0x55AA_55AA_55AA_55AA, 1024)[..];
            rt::volatile_zero(big64);
            assert!(big64[0] == 0 && big64[511] == 0 && big64[1023] == 0);
            let big32 = &mut rt::filled::<u32>(0xC3C3_C3C3, 1025)[..];
            rt::volatile_zero(big32);
            assert!(big32[0] == 0 && big32[512] == 0 && big32[1024] == 0);
            Ok(())
        }
    });
}
