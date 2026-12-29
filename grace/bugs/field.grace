//! Expected: the memory stays the same with ten times the rounds. Grace 0.2.12 keeps every text that was moved into a field.
use std.str
use std.sys

struct Box { pub text: str }

fn main() -> i64 {
    let rounds = str.parse_i64_or(sys.arg(1), 1000)
    var total = 0
    for i in 0..rounds {
        let b = Box { text: str.repeat("x", 65536 + i % 2) }
        total += b.text.len()
    }
    println(str.from_i64(total))
    0
}
