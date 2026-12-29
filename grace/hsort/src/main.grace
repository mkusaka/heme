use std.sys
use std.io
use cli
use types
use engine
fn main() -> i64 {
    var words = StrVec.new()
    for i in 0..sys.argc() { words.push(sys.arg(i)) }
    var opts: Vec[i64] = Vec.zeroed(10)
    var files = StrVec.new()
    var out = StrVec.new()
    let action = cli.cli_parse_raw_args(words,opts,files,out)
    if action==1 { io.print(types.help()); return 0 }
    if action==2 { println("hsort 0.1.0"); return 0 }
    engine.exec_opts(opts,files,out)
}
