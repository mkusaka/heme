use std.str
fn main() -> i64 { var b = Bytes.new()
 b.push(65)
 b.push(0)
 b.push(66)
 println(str.from_i64(b.len()) + " " + str.from_i64(b.to_str().len()))
 0 }
