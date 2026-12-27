//! The recorded choice stream behind the property tests (`std.Tape`, `verify.property`).
pub use heme_rt::Tape;
pub use heme_rt::testing::property;

/// The values come from a Blood program that calls the same functions of its `std`: the seed of a
/// run, the trial, the seed of the trial, and what a fresh tape gives for `pick(1000)` and then
/// `uint_span(5, 90)`.
#[test]
fn property_draws_what_blood_draws() {
    let want = [
        (5, 0, 7_687_626_429_108_956_431, 704, 86),
        (5, 1, 9_893_497_053_500_765_580, 547, 63),
        (5, 2, 14_449_662_404_081_437_896, 355, 40),
        (
            1_311_768_467_463_790_321,
            0,
            16_431_377_225_426_611_534,
            874,
            16,
        ),
        (
            1_311_768_467_463_790_321,
            1,
            3_943_967_015_477_376_802,
            80,
            14,
        ),
        (
            1_311_768_467_463_790_321,
            2,
            15_030_693_473_877_699_472,
            576,
            47,
        ),
    ];
    for (_, _, derived, picked, spanned) in want {
        let mut t = Tape::fresh(derived);
        assert_eq!((t.pick(1000), t.uint_span(5, 90)), (picked, spanned));
    }
    for run in want.chunks(3) {
        let mut drawn = Vec::new();
        property("drawn", run[0].0, 3, |t| {
            drawn.push((t.pick(1000), t.uint_span(5, 90)));
            true
        });
        let expected: Vec<(u64, u64)> = run.iter().map(|w| (w.3, w.4)).collect();
        assert_eq!(drawn, expected);
    }
    // The seed 0 stands for the hash of the name.
    let draws = |seed| {
        let mut all = Vec::new();
        property("property", seed, 3, |t| {
            all.push(t.pick_any());
            true
        });
        all
    };
    assert_eq!(draws(0), draws(6_402_547_591_711_310_984));
    assert_ne!(draws(0), draws(7));
}
