use std.str
use std.fs
use std.enc
use std.collections.{Dict}
use glob
use argv
use spec
use walk
use pattern
use search
use decompress
use gzip
use file
use cli

fn parse(args: str,mut o: Dict,mut pats: StrVec,mut roots: StrVec,mut filters: StrVec,mut types: Dict) with fs.Read {
    let words = str.split("hgrep "+args," ")
    spec.types(types); argv.parse_words(words,o,pats,roots,filters,types)
}
fn allows(args: str,leaf: str) -> bool with fs.Read {
    var o = Dict.new(); var pats = StrVec.new(); var roots = StrVec.new(); var filters = StrVec.new(); var types = Dict.new()
    parse(args+" needle dir",o,pats,roots,filters,types)
    walk.allowed(o,filters,types,leaf,leaf,false)>=0
}
fn matches(p: str,t: str) -> bool { glob.verdict(p,t,str.slice(t,str.rfind(t,"/")+1,str.len(t)),false,true)>0 }
test "gitignore ** prefix at any depth" {
    assert(matches("**/*.log","x.log")); assert(matches("**/*.log","a/x.log")); assert(matches("**/*.log","a/b/x.log")); assert(matches("**/*.log","a/b/c/x.log"))
    assert(!matches("**/*.log","x.log/y")); assert(!matches("**/*.log","a/b/x.log.keep"))
    assert(matches("**/foo","foo")); assert(matches("**/foo","a/foo")); assert(matches("**/foo","a/b/foo")); assert(!matches("**/foo","a/xfoo"))
    assert(matches("a/**/b","a/b")); assert(matches("a/**/b","a/x/b")); assert(matches("a/**/b","a/x/y/b"))
    assert(!matches("a/**/b","a/b/c")); assert(!matches("a/**/b","ab")); assert(matches("a/**","a/b")); assert(!matches("a/**","a")); assert(matches("**","anything/at/all"))
}
test "empty negation and slash lines are skipped" {
    assert(glob.verdict("!","a","a",false,true)==0); assert(glob.verdict("/","a","a",false,true)==0)
    assert(glob.verdict("!/","a","a",false,true)==0); assert(matches("**/*.log","a/b/x.log")); assert(!matches("**/*.log","a/b/x.txt"))
}
test "all spellings of glob" {
    var o = Dict.new(); var pats = StrVec.new(); var roots = StrVec.new(); var f = StrVec.new(); var t = Dict.new()
    parse("-g *.blood -g!*.tmp --glob src/** --glob=!target/** needle dir",o,pats,roots,f,t)
    assert(pats.get(0)=="needle" && roots.get(0)=="dir")
    assert(f.len()==8 && f.get(1)=="*.blood" && f.get(3)=="!*.tmp" && f.get(5)=="src/**" && f.get(7)=="!target/**")
}
test "glob-not supports -G, attached, long, and equals" {
    var o = Dict.new(); var pats = StrVec.new(); var roots = StrVec.new(); var f = StrVec.new(); var t = Dict.new()
    parse("-G *.tmp -G*.log --glob-not target/** --glob-not=!keep.tmp needle dir",o,pats,roots,f,t)
    assert(pats.get(0)=="needle" && roots.get(0)=="dir" && f.len()==8)
    assert(walk.allowed(o,f,t,"keep.tmp","keep.tmp",false)>0)
    assert(walk.allowed(o,f,t,"test.log","test.log",false)<0)
    assert(walk.allowed(o,f,t,"target/out","out",false)<0)
    assert(allows("-G !*.txt","file.txt")); assert(!allows("-G !!*.txt","file.txt"))
}
test "glob-case-insensitive applies regardless of flag order" {
    assert(allows("-g *.RS --glob-case-insensitive","a.rs")); assert(allows("--glob-case-insensitive -g *.RS","a.rs"))
    assert(!allows("--glob-case-insensitive -g *.RS --no-glob-case-insensitive","a.rs"))
}
test "-e and --regexp collect patterns and preserve positionals as paths" {
    var o = Dict.new(); var pats = StrVec.new(); var roots = StrVec.new(); var f = StrVec.new(); var t = Dict.new()
    parse("dir1 -e foo -ebar --regexp baz --regexp=qux dir2",o,pats,roots,f,t)
    assert(pats.join(" ")=="foo bar baz qux"); assert(roots.join(" ")=="dir1 dir2")
    var scoped = StrVec.new(); scoped.push("(?i)foo"); scoped.push("bar")
    let r = pattern.compile(o,scoped); var out = Bytes.new()
    search.search(Bytes.from_str("FOO\nBAR\nbar\n"),"file",false,false,o,r,out)
    assert(out.to_str()=="FOO\nbar\n")
}
test "last matching type filter wins" {
    assert(allows("-Tmd -tmd","a.md")); assert(allows("-T md -t md",".h.md"))
    assert(!allows("--type-not=md --type=md","a.rs")); assert(!allows("-Tmd -tmd","plain"))
    assert(!allows("-tmd -Tmd","a.md")); assert(!allows("-Tmd -tmd -Tmd","a.md")); assert(allows("-tmd -Tmd -tmd","a.md"))
}
test "type all participates in precedence" {
    assert(allows("-Tc -tall","a.c")); assert(!allows("-tall -Tc","a.c")); assert(allows("-tall -Tc","c.rs")); assert(!allows("-tall","d.unknownext"))
}
test "context separator consumes a following no-config" {
    var o = Dict.new(); var pats = StrVec.new(); var roots = StrVec.new(); var f = StrVec.new(); var t = Dict.new()
    parse("--context-separator --no-config pat",o,pats,roots,f,t)
    assert(o.get("context-separator")=="--no-config" && !o.contains("no-config"))
}
test "help text documents declared flags" {
    var flags = Dict.new(); spec.flags(flags)
    let keys = flags.keys(); let text = spec.help()
    for j in 0..keys.len() { let key = keys.get(j); assert(str.contains(text,key)) }
}
test "search-zip in every spelling and negative reset" {
    let variants = str.split("-z --search-zip -nz"," ")
    for j in 0..variants.len() {
        var o = Dict.new(); var pats = StrVec.new(); var roots = StrVec.new(); var f = StrVec.new(); var t = Dict.new()
        parse(variants.get(j)+" pat",o,pats,roots,f,t); assert(o.contains("search-zip"))
    }
    var o = Dict.new(); var pats = StrVec.new(); var roots = StrVec.new(); var f = StrVec.new(); var t = Dict.new()
    parse("-z --no-search-zip pat",o,pats,roots,f,t); assert(!o.contains("search-zip"))
}
fn hello() -> Bytes { enc.hex_decode("1f8b0800000000000003cb48cdc9c95748afca2ce00200397c63560b000000") }
test "detect compressed formats by magic and suffix" {
    assert(decompress.detect_compression("a.xz",hello())=="gzip")
    assert(decompress.detect_compression("a",enc.hex_decode("28b52ffd"))=="zstd")
    assert(decompress.detect_compression("a",enc.hex_decode("fd377a585a00"))=="xz")
    assert(decompress.detect_compression("a",enc.hex_decode("04224d18"))=="lz4")
    assert(decompress.detect_compression("a",enc.hex_decode("1f9d"))=="compress")
    assert(decompress.detect_compression("a",Bytes.from_str("BZh9"))=="bzip2")
    assert(decompress.detect_compression("a.GZ",Bytes.new())=="bad-gzip")
}
test "gzip is decoded in process" {
    var out = Bytes.new(); assert(gzip.decompress(hello(),out)==""); assert(out.to_str()=="hello gzip\n")
}
test "gzip concatenated members" {
    let d = enc.hex_decode("1f8b08000000000000034bcb2c2a2e5148afe202008ba56824090000001f8b08000000000000032b4e4dcecf4b5148afe202000cbc794d0a000000")
    var out = Bytes.new(); assert(gzip.decompress(d,out)==""); assert(out.to_str()=="first gz\nsecond gz\n")
}
test "gzip tolerates zero padding after a member" {
    var d = hello(); d.push(0); d.push(0); var out = Bytes.new()
    assert(gzip.decompress(d,out)==""); assert(out.to_str()=="hello gzip\n")
}
test "gzip keeps prefix on late checksum or truncation error" {
    var d = hello(); d[26] = 169; var out = Bytes.new()
    assert(gzip.decompress(d,out)=="compressed file checksum mismatch"); assert(out.to_str()=="hello gzip\n")
    var out2 = Bytes.new(); d.set_len(26)
    assert(gzip.decompress(d,out2)=="truncated compressed file"); assert(out2.to_str()=="hello gzip\n")
}
test "plain bytes pass through" {
    var out = Bytes.new(); let data = Bytes.from_str("plain file\n")
    assert(decompress.decode("file",data,out)==""); assert(data.slice_eq(0,data.len(),out,0))
}
test "corrupt compressed inputs report a failure" {
    var out = Bytes.new(); assert(decompress.decode("a",Bytes.from_str("BZh9"),out)!="")
    assert(decompress.decode("a",enc.hex_decode("fd377a585a00"),out)!=""); assert(out.len()==0)
}
test "in-process bzip2 and xz decoding" {
    let bz = enc.hex_decode("425a6839314159265359ab6ba1f1000002d9800010400010001264c01020003100d34d04001ea3ef4e51a2078bb9229c284855b5d0f880")
    let xz = enc.hex_decode("fd377a585a000004e6d6b44604c00d092101160000000000000000005f4f33e401000868656c6c6f20787a0a00000000c1493afa6352145a0001290964921c1d1fb6f37d010000000004595a")
    var a = Bytes.new(); var b = Bytes.new()
    let ra = decompress.decode("a.bz2",bz,a); let rb = decompress.decode("a.xz",xz,b)
    assert(ra=="" && a.to_str()=="hello bzip2\n")
    assert(rb=="" && b.to_str()=="hello xz\n")
}
test "LZ4 and UNIX compress preserve arbitrary bytes" {
    let frame = enc.hex_decode("04224d186440a7150000806162630061626320666f6f0a7878ff0a666f6f800a000000000f25de49")
    let codes = enc.hex_decode("1f9d9061c48c0110700c08336fde28c083e79f02846f002900")
    let expected = enc.hex_decode("6162630061626320666f6f0a7878ff0a666f6f800a")
    var a = Bytes.new(); var b = Bytes.new()
    assert(decompress.decode("file",frame,a)=="")
    assert(decompress.decode("file",codes,b)=="")
    assert(a.len()==expected.len() && a.slice_eq(0,a.len(),expected,0))
    assert(b.len()==expected.len() && b.slice_eq(0,b.len(),expected,0))
}
