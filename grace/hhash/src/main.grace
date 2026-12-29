use std.sys
use command
fn main() -> i64 {
    var words = StrVec.new()
    for i in 1..sys.argc() { words.push(sys.arg(i)) }
    command.exec_raw_words(words)
}
