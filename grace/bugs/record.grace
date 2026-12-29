use std.str
struct R { pub n: i64, pub s: str, pub b: bool, pub x: f64 }
fn make() -> R { R { n: 1, s: "a", b: true, x: 1.5 } }
fn main() -> i64 { let r = make()
 println(r.s + str.from_i64(r.n))
 0 }
