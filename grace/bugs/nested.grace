use std.str
fn main() -> i64 { var m: Vec[Vec[i64]] = Vec.new()
 var r: Vec[i64] = Vec.new()
 r.push(7)
 r.push(8)
 m.push(r)
 println(str.from_i64(m[0][1]))
 0 }
