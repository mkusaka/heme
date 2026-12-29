use std.str
use fuzzy
use fuzzy_query
use bfzf
use ucd
const MISS: i64 = -1152921504606846976
fn score(term: str, line: str, mode: i64) -> i64 {
    let q = fuzzy_query.parse_query_groups(term,false,mode)
    var marks = Bytes.new()
    fuzzy_query.score_compiled(q,Bytes.from_str(line),0,str.len(line),true,marks)
}
fn rank(term: str, lines: str, limit: i64) -> str {
    let q = fuzzy_query.parse_query_groups(term,false,0)
    var out = Bytes.new()
    let status = bfzf.filter_text(Bytes.from_str(lines),q,limit,true,false,false,10,10,out)
    out.to_str()
}
test "ASCII exhaustive pair oracle across modes and widths" {
    for n in 1..73 {
        let line = str.repeat("aA-",n)+"a"
        let m = str.len(line)
        for mode in 0..3 {
            var best = MISS
            for i in 0..m {
                if i%3 == 2 || (mode == 2 && i%3 == 1) { continue }
                var first = 24
                if i == 0 { first = 32 } else if i%3 == 1 { first = 24 }
                for j in (i+1)..m {
                    if j%3 == 2 || (mode == 2 && j%3 == 1) { continue }
                    var s = first+24-2-(j-i-1)
                    if j == i+1 { s = first+27 }
                    if s > best { best = s }
                }
            }
            assert(score("aa",line,mode)==best)
        }
    }
}
test "scoring order, exact baselines, negative scores" {
    assert(rank("abc","aXXXXXXXXbXXXXXXXXc\nxabc\n/abc\nabc",4)=="abc\n/abc\nxabc\naXXXXXXXXbXXXXXXXXc\n")
    assert(score("abc","abc",0)==88 && score("foo","FOO",0)==85)
    assert(score("Foo","foo",1)==86+1)
    assert(score("ab","a"+str.repeat("x",100)+"b",0)==-54)
    assert(rank("dd","index.ts\ncode.txt",1)=="")
}
test "multi-script, cross-width and reverse fold" {
    assert(score("あ","日本語/あいう",0)==82)
    assert(score("🦀","rust🦀/🦀",0)==110)
    assert(score("café","CAFÉ",0)!=MISS && score("café","CAFÉ",2)==MISS)
    assert(score("über","ÜBER",0)!=MISS && score("привет","ПРИВЕТ",0)!=MISS)
    assert(score("αβγ","ΑΒΓ",0)!=MISS && score("Привет","привет",0)==MISS)
    assert(score("cafÉ","café",0)==MISS && score("cafÉ","café",1)!=MISS)
    assert(score("ϒa","ϒA",0)==MISS && score("ß","ẞ",0)!=MISS)
    assert(score("k","K",0)==31 && score("ſ","s",1)==59)
}
test "DP caps and greedy fallback" {
    let n = str.repeat("a",257)
    assert(score(n,n,0)==257*28+4)
    assert(score("ab","a"+str.repeat("x",4097)+"/ab",0)==54)
}
test "delimiter bonus, case fold and bad UTF8" {
    for i in 1..128 {
        let p = str.from_byte(i)
        var bonus = 0
        if i==47 || i==92 { bonus = 10 }
        if i==95 || i==45 || i==46 || i==58 || i==32 || i==9 { bonus = 8 }
        if i!=97 { assert(score("a",p+"a",2)==16+bonus) }
    }
    var raw = Bytes.new()
    raw.push(224); raw.push(128); raw.push(128)
    assert(fuzzy.decode_utf8_unit(raw,0,3)==2147483872)
    assert(fuzzy.decode_utf8_unit(raw,1,3)==2147483776)
}
test "UCD 18 property cardinalities and property-only scalars" {
    var lo = 0
    var hi = 0
    var al = 0
    for c in 0..1114112 {
        lo += ucd.lowercase(c)
        hi += ucd.uppercase(c)
        al += ucd.alnum(c)
    }
    assert(lo==2740 && hi==2026 && al==160419)
    assert(ucd.lowercase(0x295)==0 && ucd.uppercase(0x295)==0)
    assert(ucd.lowercase(0x1df1f)==1 && ucd.uppercase(0x1f88)==0)
}
test "query syntax and escaping" {
    assert(fuzzy_query.parse_query_groups("   \t\n  ! ^ ' ^$ !' !^ !^$ '$ !'$  ",false,0).len()==0)
    let q = fuzzy_query.parse_query_groups("^é\\ é$",false,0)
    assert(q[1]==4 && q[4]==3 && q[6]==32)
    assert(score("\\","\\",0)==32)
    assert(score("'foo'$","xfoo",0)==MISS && score("'foo'$","_foo_",0)!=MISS)
}
test "anchored slot lengths and boundary tables" {
    for n in 1..132 {
        let needle = str.repeat("a",n)
        assert(score("^"+needle+"$",needle,0)==28*n+36)
        assert(score("'"+needle,"x/"+needle,0)==28*n+30)
        assert(score("'"+needle+"'","x"+needle,0)==MISS)
    }
}
test "KMP cut, near misses and repeated boundaries" {
    for n in 63..67 {
        let a = str.repeat("a",n)
        assert(score("'"+a+"b",a+a+"b",0)==28*(n+1)+20)
        assert(score("'"+a+"'",a+"a/"+a,0)==28*n+30)
        assert(score("'"+a+"' !b",a+"b/"+a,0)==MISS)
    }
}
test "ranking ties, limits, anchors, negation" {
    let lines = "src/fuzzy/fuzzy.txt\ntests/fuzzy_test.md\nblood\nsrv/blood"
    assert(rank("a","b/a/deep/path\na/b\na/c",2)=="a/b\na/c\n")
    assert(rank("^src",lines,4)=="src/fuzzy/fuzzy.txt\n")
    assert(rank("blood$",lines,4)=="blood\nsrv/blood\n")
    assert(rank("^blood$",lines,4)=="blood\n")
    assert(rank("blood !test","compiler blood\ncompiler test\nblood test",3)=="compiler blood\n")
}
test "rank lines trims Unicode whitespace at anchor edges" {
    assert(rank("^foo$","　foo \nfoo\n foo \nfoo bar",3)=="foo\n foo \n　foo \n")
}
test "twenty thousand terms" {
    assert(score(str.repeat("a ",20000),"a",0)==640000)
}
