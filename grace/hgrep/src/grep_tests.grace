// Ports from apps/bgrep/matching_tests.blood and shared test helpers.
// Assert spans via the same -n, -b, --column and -o renderer the CLI uses.
use std.str
use std.fs
use std.collections.{Dict}
use std.json.{JsonDoc}
use argv
use spec
use pattern
use search
use regex
use literal
use glob
use walk
use file
use gzip
use cli
use output

pub fn scan(data: Bytes,p: str,flags: str) -> Bytes with fs.Read {
    var o = Dict.new(); var types = Dict.new(); var pats = StrVec.new()
    var paths = StrVec.new(); var filters = StrVec.new()
    var words = StrVec.new(); words.push("hgrep")
    if flags!="" {
        let args = str.split(flags," ")
        for i in 0..args.len() { words.push(args.get(i)) }
    }
    words.push("-e"); words.push(p)
    argv.parse_words(words,o,pats,paths,filters,types)
    if o.contains("with-filename") { o.set("show","1") }
    let r = pattern.compile(o,pats); var out = Bytes.new()
    if argv.number(o,"max-count",-1)!=0 { search.search(data,"a.txt",false,false,o,r,out) }
    out
}
pub fn run(s: str,p: str,flags: str) -> str with fs.Read { let d = scan(Bytes.from_str(s),p,flags); d.to_str() }
fn refused(p: str) -> bool { let r = regex.compile(Bytes.from_str(p),""); r[3]!=0 }

test "scan reports relative submatches and byte offsets" {
    let s = "zero\nfoo bar foo\nfoo\n"
    assert(run(s,"foo","-nbo --column")=="2:1:5:foo\n2:9:13:foo\n3:1:17:foo\n")
    assert(run(s,"foo","--count-matches")=="3\n")
}
test "scan folds ASCII case only when asked" {
    assert(run("Foo fOO FOO\n","foo","")=="")
    assert(run("Foo fOO FOO\n","foo","-i --count-matches")=="3\n")
}
test "empty files and a last line without a newline" {
    assert(run("","x","")=="")
    assert(run("foo\nbar","bar","-nb")=="2:4:bar\n")
}
test "scan counts the lines a skipped file body passed" {
    assert(run("a\nb\nc\nd\ne\ntarget\nf\n","target","-nb")=="6:10:target\n")
}
test "one line per hit even for repeated needle" {
    let s = "x\nfn a fn b fn c\nfn d\n"
    assert(run(s,"fn ","-c")=="2\n")
    assert(run(s,"fn ","-o --column")=="2:1:fn \n2:6:fn \n2:11:fn \n3:1:fn \n")
}
test "empty line matches a regex" {
    assert(run("\n\nx\n",".*","-n")=="1:\n2:\n3:x\n")
    assert(run("\n\nx\n","^$","-n")=="1:\n2:\n")
}
test "metacharacter inside a class does not hide an alternation" {
    assert(run("c\na[(]b\n","a[(]b|c","-n")=="1:c\n")
    assert(run("a[b\nc\n","a[\\[]b|c","-c")=="2\n")
}
test "inline case flag does not lose hits" {
    assert(run("BAR\nbar\nfoo\n","foo(?i)|bar","-c")=="3\n")
}
test "invert selects every nonmatching line" {
    assert(run("foo\nbar\n\nbaz","foo","-vn")=="2:bar\n3:\n4:baz\n")
    assert(run("","foo","-v")=="")
}
test "word matching requires bounded edges" {
    let d = "foo foobar x_foo _foo_ -foo- a-foo-b foo-foo\n"
    assert(run(d,"foo","--count-matches")=="8\n")
    assert(run(d,"foo","-w --count-matches")=="5\n")
}
test "max-count keeps all submatches on the last selected line" {
    let d = "foo foo foo\nbar\nfoo\nbaz\n"
    assert(run(d,"foo","-m1 -no")=="1:foo\n1:foo\n1:foo\n")
    assert(run(d,"foo","-m0")=="")
}
test "class expression finds exact spans" {
    assert(run("fn foo(x)\nfn _bar_(\nstruct S {}\n","fn [a-z_]+\\(","-no")=="1:fn foo(\n2:fn _bar_(\n")
}
test "alternation matches either branch" {
    assert(run("struct S {}\nenum E {}\nfn structish()\n","struct|enum","-o --column")=="1:1:struct\n2:1:enum\n3:4:struct\n")
}
test "line anchors keep their positions" {
    let d = "fn a\nx fn b\nfn c;\n"
    assert(run(d,"^fn ","-no")=="1:fn \n3:fn \n")
    assert(run(d,";$","-o --column")=="3:5:;\n")
}
test "fixed strings treat regex syntax literally" {
    assert(run("x[abc]z\nabc\n","[abc]","-Fbo")=="1:[abc]\n")
}
test "default engine refusals and lazy quantifiers" {
    assert(refused("(?<=a)b")); assert(refused("(a)\\1")); assert(refused("\\p{NotAProperty}"))
    assert(!refused("a*?")); assert(!refused("fn [a-z_]+\\("))
    assert(run("\"one\" and \"two\"\n","\".*?\"","-o")=="\"one\"\n\"two\"\n")
    assert(run("axb ayb\n","a.+?b","-o")=="axb\nayb\n")
    assert(run("aab ab\n","a*?b","-o")=="aab\nab\n")
    assert(run("ab\n","a*?","-o")=="\n\n\n")
    assert(run("\"x\" \"y\"\n","(?U)\".*\"","-o")=="\"x\"\n\"y\"\n")
}
test "every non-overlapping match on a line" {
    assert(run("fn a( fn b(\n","fn [a-z_]+\\(","-ob")=="0:fn a(\n6:fn b(\n")
}
test "ignore-case folds the required literal" {
    assert(run("FN MAIN(REQ)\nFN MAIN(OTHER)\n","fn main\\(req\\)","-iHn")=="a.txt:1:FN MAIN(REQ)\n")
}
test "word matching steps whole scalars and preserves anchors" {
    assert(run("éx\n",".","-w")=="")
    assert(run("—x\n",".","-wob")=="3:x\n")
    assert(run("abc ab\n","^.{2}","-w")=="")
    assert(run("foo foo\n","^foo","-wo")=="foo\n")
}
test "two distinct rare bytes" {
    let p = Bytes.from_str("\"status\":500"); var a = 0; var b = 0
    literal.find_pair_offsets(p,a,b); assert(p[a]!=p[b])
    let d = Bytes.from_str("{\"status\":200}\n{\"status\":500}\n{\"status\":500}\n")
    assert(literal.find(d,0,p,a,b)==16)
    assert(literal.find(d,0,Bytes.from_str("\"status\":501"),a,b)== -1)
}
test "distinct-pair scan finds a needle past its first mask block" {
    let d = str.repeat("x",300)+"\n\"status\":500\n"
    assert(run(d,"\"status\":500","-nb")=="2:301:\"status\":500\n")
    let big = str.repeat("x",700000)+"nn{\"status\":500}\n"
    assert(run(big,"\"status\":500","-ob")=="700003:\"status\":500\n")
}
test "repeated byte needle matches once per run" {
    assert(run("xxaaaaxx\n","aaaa","-ob")=="2:aaaa\n")
    assert(run("xa\n","a","-c")=="1\n")
}
test "eight-way alternation reports every branch" {
    let s = "INFO ok\nWARN low\nERROR bad\nFATAL dead\nPANIC now\nTIMEOUT slow\nREFUSED no\nCORRUPT bits\nDENIED sure\nplain\n"
    assert(run(s,"ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED","-no")=="2:WARN\n3:ERR\n4:FATAL\n5:PANIC\n6:TIMEOUT\n7:REFUSED\n8:CORRUPT\n9:DENIED\n")
}
test "alternation takes leftmost-first branch" {
    assert(run("foobar\nfoo\n","foo|foobar","-o")=="foo\nfoo\n")
    assert(run("foobar\nfoo\n","foobar|foo","-o")=="foobar\nfoo\n")
}
test "one line reports every branch occurrence" { assert(run("WARN then ERR\n","ERR|WARN","-ob")=="0:WARN\n10:ERR\n") }
test "alternation folds both cases" { assert(run("warn\nWARN\nError\nok\n","err|warn","-io")=="warn\nWARN\nErr\n") }
test "alternation drops a branch inside a word" { assert(run("error\nwarned\nthe warn\nERROR\n","err|warn","-wo --column")=="3:5:warn\n") }
test "alternation sweeps past its first mask block" { assert(run(str.repeat("0123456789",10)+"\nWARN here\n","ERR|WARN","-no")=="2:WARN\n") }
test "alternation respects max-count" { assert(run("WARN one\nERR two\nWARN three\n","ERR|WARN","-m1")=="WARN one\n") }
