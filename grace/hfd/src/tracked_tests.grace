use std.str
use std.fs
use checks
use cli
use argv
use index
use tracked
use driver

fn ls(args: str) -> str with fs.Read { checks.run("ix","--tracked "+args) }
test "tracked index only: no untracked, hidden unless H" {
    assert(checks.count("ix","--tracked")==7 && checks.count("ix","-H --tracked")==8)
    assert(!str.contains(ls("-H"),"untracked"))
}
test "tracked extension depth and path pattern" {
    assert(ls("-e rs -d2")=="sub/b.rs\n" && ls("--min-depth=3")=="sub/deep/c.rs\n")
    assert(ls("--exact-depth=3 -p sub/deep")=="sub/deep/c.rs\n")
}
test "tracked subtree named under root given" { assert(ls("'' sub")=="sub/b.rs\nsub/deep/c.rs\n") }
test "deleted path listed until filter requires stat" {
    assert(ls("deleted")=="deleted\n" && ls("deleted -S +0b")=="")
}
test "tracked mode and metadata gates" {
    assert(ls("-td")=="mod/\n" && ls("-tl")=="link\n" && ls("-tf -te")=="sub/b.rs\n")
    assert(ls("-tx -e rs")=="sub/deep/c.rs\n")
}
test "tracked executable beyond 256-byte worktree path" {
    assert(ls("-tx tool")==str.repeat("x",236)+"/tool\n")
}
test "tracked NUL limit quiet and prefix controls" {
    var out = Bytes.new(); checks.raw("ix","--tracked -01",0,mut out)
    assert(out.len()==8 && out[7]==0 && out.slice_str(0,7)=="./a.txt")
    assert(ls("--max-results=2")=="a.txt\ndeleted\n" && ls("-q deleted")=="")
    assert(str.starts_with(ls("-a -1"),"/") && ls("--strip-cwd-prefix=never -1")=="./a.txt\n")
    checks.rejected("ix","--tracked -q nonexistent",1)
}
test "tracked change cutoffs consult worktree" {
    assert(ls("--changed-within 2h -e rs")=="sub/b.rs\nsub/deep/c.rs\n" && ls("--older @0")=="")
}
test "tracked per-result command" { assert(ls("-e rs -x echo")=="./sub/b.rs\n./sub/deep/c.rs\n") }
test "tracked outside repository" { checks.rejected("a","--tracked",1) }
test "exec outside repository and empty batch" {
    checks.rejected("a","--tracked -x echo",1); checks.rejected("a","--tracked -X echo",1)
    assert(ls("nomatch -X false")=="" && ls("nomatch -x false")=="")
}
test "tracked CLI and help" {
    assert(argv.on(checks.options("--tracked"),"tracked") && str.contains(cli.help(),"--tracked"))
}
test "tracked exclusions apply to parent directories" {
    assert(ls("-E sub/ -e rs")=="" && ls("-E sub/b.rs -e rs")=="sub/deep/c.rs\n")
}
test "tracked follows symlinked root" { assert(checks.run("ix-alias","--tracked")=="b.rs\ndeep/c.rs\n") }
test "tracked path matching prints relative record" { assert(ls("-p /sub/b")=="sub/b.rs\n") }
test "tracked base below repository" { assert(checks.run("ix/sub","--tracked")=="b.rs\ndeep/c.rs\n") }
test "tracked command capture beyond 64 KiB and stacked stages" {
    var words = str.split("-C cache/fd-tests/ix --tracked -e rs -x echo"," ")
    words.push(str.repeat("z",33000)); words.push(";"); words.push("-x"); words.push("echo"); words.push("{/}")
    var out = Bytes.new(); assert(driver.run_raw_words(words,mut out)==0)
    assert(out.len()>65536 && out.count_byte(10)==4 && str.ends_with(out.to_str(),"c.rs\n"))
}
