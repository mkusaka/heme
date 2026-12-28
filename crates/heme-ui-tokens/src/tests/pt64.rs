//! `pkg/ui_tokens/pt64_tests.blood`.
use crate::*;

#[test]
fn pt64_quantizes_1_64_pt_values_cleanly_and_handles_non_finite_inputs() {
rt::testing::check(|| {
assert_eq!(Pt64::zero().raw, 0);
assert_eq!(Pt64::from_pt(12).raw, 768);
assert!(Pt64::from_pt(-4).to_f32() == -4.0);
assert_eq!(Pt64::from_f32(1.5).raw, 96);
assert_eq!(Pt64::from_f32(-1.5).raw, -96);
assert_eq!(Pt64::from_f32(1.0 / 64.0).raw, 1);
assert_eq!(Pt64::from_f32(0.5 / 64.0).raw, 1);
assert_eq!(Pt64::from_f32(-0.5 / 64.0).raw, -1);
assert!(Pt64::from_raw(32).to_f64() == 0.5);
let zero: f32 = 0.0;
let nan_v: f32 = zero / zero;
let pos_inf: f32 = 1.0 / zero;
let neg_inf: f32 = -1.0 / zero;
assert_eq!(Pt64::from_f32(nan_v).raw, 0);
assert!(Pt64::from_f32(pos_inf).raw > 0);
assert!(Pt64::from_f32(neg_inf).raw < 0);
Ok(())
});
}
