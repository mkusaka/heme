use std.str
trait Score { fn score(self) -> i64 }
struct P { pub a: i64 }
impl Score for P { fn score(self) -> i64 { self.a } }
fn get[T: Score](p: T) -> i64 { p.score() }
fn main() -> i64 { println(str.from_i64(get(P { a: 7 })))
 0 }
