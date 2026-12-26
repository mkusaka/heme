//! `decode_tests.blood`.
use super::support::*;
use crate::input::*;

fn dt_decode(d: &mut InputStream, rx: &[u8], now: u64) -> Option<Event> {
    d.decode(rx, now, false)
}

fn read_escape(d: &mut InputStream, now: u64) -> Option<Event> {
    dt_decode(d, &[27], now)
}

#[test]
fn intervening_frame_wakes_never_postpone_a_pending_escape() {
    let mut d = InputStream::new();
    assert!(read_escape(&mut d, 100).is_none());
    assert_eq!(d.deadline, 25_000_100);
    assert!(read_escape(&mut d, 20_000_100).is_none());
    assert_eq!(d.deadline, 25_000_100);
    assert_eq!(read_escape(&mut d, 25_000_100), k(KEY_ESCAPE, 0));
    assert_eq!(d.deadline, 0);
}

#[test]
fn inputstream_wait_deadline_caps_infinite_and_idle_waits_to_pending_escape_and_flushes_at_25_ms() {
    let mut d = InputStream::new();
    assert_eq!(d.wait_deadline(0), 0);
    assert_eq!(d.wait_deadline(900_000_000), 900_000_000);
    let rx = vec![27];
    assert!(dt_decode(&mut d, &rx, 100).is_none());
    assert_eq!(d.deadline, 100 + ESC_TIMEOUT);
    assert_eq!(d.wait_deadline(0), 100 + ESC_TIMEOUT);
    assert_eq!(d.wait_deadline(1_000_000_000), 100 + ESC_TIMEOUT);
    assert_eq!(d.wait_deadline(10_000_100), 10_000_100);
    // Still pending at 20 ms; flushes deterministically at 25 ms with no further input.
    assert!(dt_decode(&mut d, &rx, 20_000_100).is_none());
    assert_eq!(d.wait_deadline(0), 25_000_100);
    assert_eq!(dt_decode(&mut d, &rx, 25_000_100), k(KEY_ESCAPE, 0));
    assert_eq!(d.deadline, 0);
    assert_eq!(d.wait_deadline(0), 0);
}

#[test]
fn inputstream_split_csi_ss3_and_alt_arriving_within_20_ms_decode_whole_without_splitting() {
    // One-read CSI decodes immediately with zero deadline.
    let mut s0 = InputStream::new();
    let mut b0 = Vec::<u8>::new();
    b0.push_str("\x1b[A");
    assert_eq!(dt_decode(&mut s0, &b0, 100), k(KEY_UP, 0));
    assert_eq!(s0.deadline, 0);

    // Split CSI: ESC at t=100, "[A" at t=20_000_100 (20 ms later).
    let mut s1 = InputStream::new();
    let mut b1 = vec![27];
    assert!(dt_decode(&mut s1, &b1, 100).is_none());
    assert_eq!(s1.wait_deadline(0), 25_000_100);
    b1.push_str("[A");
    assert_eq!(dt_decode(&mut s1, &b1, 20_000_100), k(KEY_UP, 0));
    assert_eq!(s1.deadline, 0);
    assert!(dt_decode(&mut s1, &b1, 20_000_100).is_none());

    // Three-chunk split CSI: ESC -> b'[' -> b'B' within 20 ms.
    let mut s2 = InputStream::new();
    let mut b2 = vec![27];
    assert!(dt_decode(&mut s2, &b2, 100).is_none());
    b2.push(b'[');
    assert!(dt_decode(&mut s2, &b2, 10_000_100).is_none());
    b2.push(b'B');
    assert_eq!(dt_decode(&mut s2, &b2, 20_000_100), k(KEY_DOWN, 0));
    assert_eq!(s2.deadline, 0);

    // Split SS3: ESC -> b'O' -> b'P' (F1).
    let mut s3 = InputStream::new();
    let mut b3 = vec![27];
    assert!(dt_decode(&mut s3, &b3, 100).is_none());
    b3.push(b'O');
    assert!(dt_decode(&mut s3, &b3, 10_000_100).is_none());
    b3.push(b'P');
    assert_eq!(dt_decode(&mut s3, &b3, 20_000_100), k(KEY_F1, 0));
    assert_eq!(s3.deadline, 0);

    // Split Alt: ESC at t=100, b'x' at t=20_000_100.
    let mut s4 = InputStream::new();
    let mut b4 = vec![27];
    assert!(dt_decode(&mut s4, &b4, 100).is_none());
    b4.push(b'x');
    assert_eq!(dt_decode(&mut s4, &b4, 20_000_100), k(b'x', MOD_ALT));
    assert_eq!(s4.deadline, 0);
}

#[test]
fn inputstream_key_plus_trailing_esc_and_expired_prefix_plus_trailing_esc_both_arm_deadline() {
    // "a" + lone ESC in one read: returning b'a' immediately arms the ESC deadline and survives compact_input.
    let mut s1 = InputStream::new();
    let mut b1 = Vec::<u8>::new();
    b1.push_str("a\x1b");
    assert_eq!(dt_decode(&mut s1, &b1, 100), k(b'a', 0));
    assert_eq!(s1.wait_deadline(0), 25_000_100);
    assert!(dt_decode(&mut s1, &b1, 100).is_none());
    s1.compact(&mut b1);
    assert_eq!(b1.len(), 1);
    assert_eq!(s1.wait_deadline(0), 25_000_100);
    assert_eq!(dt_decode(&mut s1, &b1, 25_000_100), k(KEY_ESCAPE, 0));
    assert_eq!(s1.deadline, 0);

    // Interrupted incomplete CSI followed by lone ESC: expiring the prefix still arms a deadline for the trailing ESC.
    let mut s2 = InputStream::new();
    let mut b2 = Vec::<u8>::new();
    b2.push_str("\x1b[\x1b");
    assert!(dt_decode(&mut s2, &b2, 100).is_none());
    assert_eq!(s2.wait_deadline(0), 25_000_100);
    assert!(is_unknown(dt_decode(&mut s2, &b2, 25_000_100)));
    assert_eq!(s2.wait_deadline(0), 50_000_100);
    assert!(dt_decode(&mut s2, &b2, 45_000_100).is_none());
    assert_eq!(dt_decode(&mut s2, &b2, 50_000_100), k(KEY_ESCAPE, 0));
    assert_eq!(s2.deadline, 0);
}
