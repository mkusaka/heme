use std.fs
use std.str
use checks
use exec
use walk

test "extension widths and NUL handling" {
    for i in 1..97 {
        let suffix = str.repeat("A",i)
        assert(walk.has_ext("x."+suffix,str.to_lower(suffix)) && !walk.has_ext("x."+suffix+"b",suffix))
        var b = Bytes.from_str(suffix); b.push(0); b.push_str("tail")
        let paths = exec.split_paths(b)
        assert(paths.len()==2 && paths.get(0)==suffix && paths.get(1)=="tail")
    }
}
test "huge j preserves order across batches and stacked commands" {
    let paths = str.split("alpha beta"," ")
    var out = Bytes.new()
    let one = checks.options("-j 18446744073709551615 -x echo")
    assert(exec.run_many(one,paths,mut out)==0 && out.to_str()=="alpha\nbeta\n")
    out.set_len(0)
    let stacked = checks.options("-x echo a:{} ; -x echo b:{}")
    assert(exec.run_many(stacked,paths,mut out)==0 && out.to_str()=="a:alpha\nb:alpha\na:beta\nb:beta\n")
    out.set_len(0)
    let ten = str.split("p0 p1 p2 p3 p4 p5 p6 p7 p8 p9"," ")
    let batch = checks.options("--batch-size 2 -X echo")
    assert(exec.run_many(batch,ten,mut out)==0 && out.to_str()=="p0 p1\np2 p3\np4 p5\np6 p7\np8 p9\n")
}
