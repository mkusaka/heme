use std.str
use argv
use bfzf
fn bad() -> str { str.from_byte(255) }
fn scan(args: str) -> i64 { argv.prescan(str.split("hfzf;"+args,";")) }

test "raw FILE operand preserved; invalid query and flags refused" {
    let path = "-cand-"+bad()
    var v = StrVec.new()
    var o: Vec[i64] = Vec.new()
    let words = str.split("hfzf;needle;--;"+path,";")
    assert(bfzf.parse_raw_args_from(words,v,o)==0)
    assert(v.get(0)=="needle" && v.get(1)==path)
    assert(argv.display_safe(path)=="-cand-\\xff")
    assert(scan(bad()) == -1 && scan("--help;"+bad()) == -1 && scan("-V;"+bad()) == -1)
    assert(scan("--"+bad()) == -1 && scan("-f;"+bad()) == -1)
}
test "help and version only count completed query flags" {
    assert(scan("--help;"+bad()+";--filter")==-1)
    assert(scan("--help;"+bad()+";-f")==-1)
    assert(scan("--help;"+bad()+";--query=x")==1)
    assert(scan("-V;"+bad()+";-ifx")==2)
    assert(scan("-V;"+bad()+";-xf")==-1)
}
test "completion prescan preserves raw file and rejects invalid option bytes" {
    assert(scan("--completions;fish;needle;"+bad())==5)
    assert(scan("--completions;fish;"+bad()) == -1)
    assert(scan("--completions="+bad()) == -1)
    assert(scan("--completions;"+bad()) == -1)
}
