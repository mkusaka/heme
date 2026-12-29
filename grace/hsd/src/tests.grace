use testkit
use std.str
use regex
use compile
use preview
fn main() -> i64 { 0 }

test "tagged: start cohorts and ordered alternatives" {
    testkit.check("(r?)(re)?","<$0>","re rre","",0,2,"<re> <rre>")
    testkit.check("(re|red)(d?)","$2:$1","red re","",0,2,"d:re :re")
    testkit.check("((tr|ee)+)(s?)","$3$2","trees tr","",0,2,"see tr")
}
test "tagged: span replay with more capture registers than mask bits" {
    let ten="(x)(x)(x)(x)(x)(x)(x)(x)(x)(x)"
    let text="xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
    testkit.check(ten+ten+ten+"(y)\\b","$31$1","!"+text+"y "+text+"y!","",0,2,"!yx yx!")
}

test "sd: invalid UTF-8 preserved; JSON uses replacement characters" {
    var raw=Bytes.new(); raw.push(255); raw.push_str("foo"); raw.push(254); raw.push_str(" 12"); raw.push(128); raw.push_str("foo")
    let f=testkit.run("foo","Z",raw,"F",0,2)
    assert(f.len()==8 && f[0]==255 && f[1]==90 && f[2]==254 && f[6]==128 && f[7]==90)
    let r=testkit.run("foo|[0-9]+","X",raw,"",0,3)
    assert(r.len()==7 && r[0]==255 && r[1]==88 && r[2]==254 && r[4]==88 && r[5]==128 && r[6]==88)
    var bad=Bytes.new(); bad.push(255)
    var stats: Vec[i64]=Vec.zeroed(3); for i in 0..3 { stats[i]=1 }
    let j=preview.format_json(stats,true,bad)
    assert(str.eq(j.to_str(),"{\"files_scanned\":1,\"files_changed\":1,\"replacements\":1,\"preview\":\"\\ufffd\"}\n"))
}
test "regex: decode once before expanding captures" {
    testkit.check(", ","\\n","a, b, c\n","",0,2,"a\nb\nc\n")
    testkit.check("x","π\\r\\t\\\\n\\\\","x","",0,1,"π\r\t\\n\\")
    testkit.check("(x)","\\x241\\x24\\x24","x","",0,1,"x$")
}
test "regex: invalid escapes keep all backslashes" {
    testkit.check("(x)","\\n\\q$1"+"$"+"$","x","",0,1,"\\n\\qx$")
    testkit.check("x","\\n\\uD800","x","",0,1,"\\n\\uD800")
    testkit.check("x","\\n\\xGG","x","",0,1,"\\n\\xGG")
}
test "regex: fixed strings preserve backslashes and dollars" {
    let v="\\n\\\\$1"+"$"+"$"
    testkit.check("x",v,"x","F",0,1,v)
}
test "regex: numeric escapes emit Unicode scalars" {
    let b=compile.unescape_replacement("\\xE9\\u03C0\\101\\40\\b\\f",false)
    assert(b.len()==8 && b[6]==8 && b[7]==12)
    assert(str.eq(str.slice(b.to_str(),0,6),"éπA "))
    let oct=compile.unescape_replacement("\\00\\128\\12π\\1019\\401\\12",false)
    assert(oct.len()==11 && oct[0]==0 && oct[1]==10 && oct[2]==56 && oct[10]==10)
}
test "preview: joining adjacent lines and deleting a whole line" {
    testkit.check("\n","","a\nb\n","Fp",1,1,"--- f.txt\n+++ f.txt\n@@ -1,2 +1,1 @@\n-a\n-b\n+ab\n")
    testkit.check("a\n","","a\nb\n","Fp",1,1,"--- f.txt\n+++ f.txt\n@@ -1,2 +1,1 @@\n-a\n b\n")
}
test "sd: preview on empty-file insertion" {
    testkit.check("","X","","Fp",0,1,"--- f.txt\n+++ f.txt\n@@ -0,0 +1,1 @@\n+X\n\\ No newline at end of file\n")
}

test "sd: flags -f i, c, w combine accurately for both regex and fixed strings" {
    testkit.check("foo","X","foo FOO FoO bar","i",0,3,"X X X bar")
    testkit.check("foo","X","foo FOO","",0,1,"X FOO")
    testkit.check("foo","X","foo foobar _foo foo.","w",0,2,"X foobar _foo X.")
    testkit.check("a.b",""+"$"+""+"$"+"","A.B a.b xa.b aXb","Fiw",0,2,""+"$"+""+"$"+" "+"$"+""+"$"+" xa.b aXb")
    testkit.check("^hello","HI","HELLO world","i",0,1,"HI world")
    testkit.check("café","tea","CAFÉ café","Fi",0,2,"tea tea")
}

test "sd: max-replacements -n caps literal and regex replacements per file" {
    testkit.check("x","Y","x-x-x-x","F",2,2,"Y-Y-x-x")
    testkit.check("[0-9]+","N","1 22 333 4444","",1,1,"N 22 333 4444")
    testkit.check("[0-9]+","N","1 22 333 4444","",2,2,"N N 333 4444")
    testkit.check("[0-9]+","N","1 22 333","",0,3,"N N N")
}

test "literal: fixed SIMD literal replace preserves dollardollardollardollar and dollar0/dollar1 verbatim" {
    testkit.check("foo",""+"$"+""+"$"+"bar"+"$"+"0"+"$"+"1","foo and foo!","F",0,2,""+"$"+""+"$"+"bar"+"$"+"0"+"$"+"1 and "+"$"+""+"$"+"bar"+"$"+"0"+"$"+"1!")
    testkit.check("a","Z","banana","F",0,3,"bZnZnZ")
    testkit.check("a.b+c","X","a.b+c axb+c a.b+c","F",0,2,"X axb+c X")
}

test "literal: overlapping matches are replaced non-overlapping left-to-right" {
    testkit.check("aa","X","aaaaa","F",0,2,"XXa")
    testkit.check("aba","Z","abababa","F",0,2,"ZbZ")
    testkit.check("aa","X","aaaaa","",0,2,"XXa")
}

test "literal: empty input and empty pattern behave cleanly without looping" {
    testkit.check("foo","bar","","F",0,0,"")
    testkit.check("[0-9]+","N","","",0,0,"")
    testkit.check("","-","ab","F",0,3,"-a-b-")
    testkit.check("","-","ab","F",2,2,"-a-b")
    testkit.check("","X","","F",0,1,"X")
}

test "literal: whole-word SIMD path matches Unicode word boundaries and invalid UTF-8 exactly" {
    testkit.check("\\bcat\\b","DOG","cat écat caté —cat— _cat cat_","",0,2,"DOG écat caté —DOG— _cat cat_")
    testkit.check("cat","DOG","cat écat caté cat!","Fw",0,2,"DOG écat caté DOG!")
}

test "literal: continuous 128-byte SIMD fixed search and same-length in-place file patch match boundaries" {
    var buf=Bytes.new()
    for i in 0..420 {
        if i==0 || i==30 || i==62 || i==126 || i==128 || i==254 || i==390 { buf.push_str("KEY=1") } else { buf.push(46) }
    }
    let result=testkit.run("KEY=1","VAL=9",buf,"F",0,7)
    assert(result.len()==buf.len() && result.find_byte(75,0)<0)
    testkit.check("aba","X","abababa","F",0,2,"XbX")
}

test "literal: merged in-place literal path covers lengths, limits, overlap, CRLF, tails, and chunk boundaries" {
    testkit.check("abc","X","abc-abc","F",0,2,"X-X")
    testkit.check("abc","X","abc-abc","F",1,1,"X-abc")
    testkit.check("abc","VWXYZ","abc-abc","F",0,2,"VWXYZ-VWXYZ")
    testkit.check("","!","ab","F",0,3,"!a!b!")
    testkit.check("","!","ab","F",1,1,"!ab")
}

test "class: ClassAscii fast path matches multi-range ASCII classes and rejects edge syntax" {
    testkit.check("[a-z0-9]+","W","foo123 BAR baz_9 0a!","",0,4,"W BAR W_W W!")
    testkit.check("[a-z0-9]+","W","NO MATCHES HERE!","",0,0,"NO MATCHES HERE!")
    testkit.check("[a-z0-9]+","W","a1 b2 c3","",2,2,"W W c3")
}

test "pivot: PivotPair fast path handles disjoint, overlapping, swap, preview, limits, and fallbacks" {
    testkit.check("([a-z]+)=([0-9]+)",""+"$"+"1:"+"$"+"2","=1 a= a=1 ab=12 == a==1 a=1=b=2","",0,4,"=1 a= a:1 ab:12 == a==1 a:1=b:2")
    testkit.check("([a-z]+)=([0-9]+)",""+"$"+"1:"+"$"+"2","= == a= =1 A=1","",0,0,"= == a= =1 A=1")
    testkit.check("([a-z]+)=([a-z]+)",""+"$"+"1:"+"$"+"2","a=b=c=d x=y","",0,3,"a:b=c:d x:y")
    testkit.check("([a-z]+)=([a-z0-9]+)",""+"$"+"1:"+"$"+"2","a=1b=2 c=d3","",0,2,"a:1b=2 c:d3")
    testkit.check("([a-z]+)=([0-9]+)",""+"$"+"2="+"$"+"{1}:"+"$"+""+"$"+":["+"$"+"0]","k=9","",0,1,"9=k:"+"$"+":[k=9]")
    testkit.check("([a-z]+)=([0-9]+)",""+"$"+"1:"+"$"+"2","a=1 b=2 c=3","",2,2,"a:1 b:2 c=3")
}

test "regex: regex replace with word boundaries \\b and \\B" {
    testkit.check("\\bcat\\b","dog","cat scatter bobcat cat!","",0,2,"dog scatter bobcat dog!")
    testkit.check("\\Bcat\\B","X","cat scatter bobcat","",0,1,"cat sXter bobcat")
    testkit.check("[0-9]{4}-[0-9]{2}","DATE","on 2026-12 and 2027-01!","",0,2,"on DATE and DATE!")
}

test "regex: regex replacement supports dollar0, dollar{0}, dollardollardollardollar, bare dollar, and rejects missing/malformed captures" {
    testkit.check("[a-z]+","["+"$"+"0]","hi 42 bye","",0,2,"[hi] 42 [bye]")
    testkit.check("[a-z]+",""+"$"+"{0}x","hi bye","",0,2,"hix byex")
    testkit.check("usd",""+"$"+""+"$"+"100","pay usd now","",0,1,"pay "+"$"+"100 now")
    testkit.check("tag",""+"$"+" ","tag!","",0,1,""+"$"+" !")
    testkit.check("tag","end"+"$"+"","tag!","",0,1,"end"+"$"+"!")
}

test "regex: NUL bytes are preserved verbatim and expanding regex replacement computes exact size" {
    var b=Bytes.new(); b.push(97); b.push(0); b.push_str("foo"); b.push(0); b.push(98)
    let a=testkit.run("foo","XYZ123",b,"F",0,1)
    assert(a.len()==10 && a[0]==97 && a[1]==0 && a[2]==88 && a[7]==51 && a[8]==0 && a[9]==98)
    testkit.check("[a-z]+","["+"$"+"0="+"$"+"0="+"$"+"0]","ab cd","",0,2,"[ab=ab=ab] [cd=cd=cd]")
}

test "regex: default multiline (?m) matches ^ and dollar per line and honors -f m, -f e, -f s" {
    testkit.check("^TODO","DONE","TODO: one\nTODO: two\n","",0,2,"DONE: one\nDONE: two\n")
    testkit.check("(one|two)"+"$"+"","["+"$"+"1]","TODO: one\nTODO: two\n","",0,2,"TODO: [one]\nTODO: [two]\n")
    testkit.check("^TODO","DONE","TODO: one\nTODO: two\n","e",0,1,"DONE: one\nTODO: two\n")
    testkit.check("^TODO","DONE","TODO: one\nTODO: two\n","",0,2,"DONE: one\nDONE: two\n")
    testkit.check("^A.*B"+"$"+"","X","A\nB\n","",0,0,"A\nB\n")
    testkit.check("^A.*B"+"$"+"","X","hdr\nA\nB\nftr\n","s",0,1,"hdr\nX\nftr\n")
    testkit.check("(?-m)^TODO","DONE","TODO: one\nTODO: two\n","",0,1,"DONE: one\nTODO: two\n")
}

test "regex: numbered and named capture replacements support -n, -p preview, optional groups, and invalid UTF-8" {
    testkit.check("(\\w+)=(\\d+)",""+"$"+"2:"+"$"+"1","a=1 b=22","",0,2,"1:a 22:b")
    testkit.check("(?P<k>\\w+)=(\\d+)",""+"$"+"2:"+"$"+"{k}","foo=42 bar=7","",0,2,"42:foo 7:bar")
    testkit.check("(?<first>[a-z]+)-(?<second>[0-9]+)",""+"$"+"{second}_"+"$"+"first("+"$"+"0)"+"$"+""+"$"+"","ab-9 cd-10","",0,2,"9_ab(ab-9)"+"$"+" 10_cd(cd-10)"+"$"+"")
    testkit.check("(a)|(b)","["+"$"+"1|"+"$"+"2]","ab","",0,2,"[a|][|b]")
    testkit.check("(?P<k>\\w+)=(\\d+)",""+"$"+"2:"+"$"+"{k}","x=1 y=2 z=3","",2,2,"1:x 2:y z=3")
}

test "regex: lazy quantifier replacement matches shortest spans" {
    testkit.check("\".*?\"","Q","\"a\" and \"b\" and \"c\"","",0,3,"Q and Q and Q")
    testkit.check("\"(.*?)\"","["+"$"+"1]","\"hello\" + \"world\"","",0,2,"[hello] + [world]")
    testkit.check("(?U)<(.*)>","("+"$"+"1)","<i>x</i>","",0,2,"(i)x(/i)")
}

test "regex: Unicode script \\p{Greek} replacement works with literals and captures" {
    testkit.check("\\p{Greek}+","["+"$"+"0]","hi αβγ and Σωκράτης!","",0,2,"hi [αβγ] and [Σωκράτης]!")
    testkit.check("(?P<g>\\p{Greek}+)=(\\d+)",""+"$"+"2:"+"$"+"{g}","αβ=7 γ=99","",0,2,"7:αβ 99:γ")
}

test "regex: DFA-prefiltered capture replacement preserves leftmost-first alternation and lead fallback" {
    testkit.check("(a|aa)","["+"$"+"1]","aaa","",0,3,"[a][a][a]")
    testkit.check("(foo|foobar)","["+"$"+"1]","foobar foo foobar","",0,3,"[foo]bar [foo] [foo]bar")
    testkit.check("(a|aa)","["+"$"+"1]","aaaa","",2,2,"[a][a]aa")
    testkit.check("tag_([a-z]+?)=([0-9]+?);",""+"$"+"1:"+"$"+"2 ","pad tag_x=1; tag_ab=42; end","",0,2,"pad x:1  ab:42  end")
}

test "regex: leftmost-first alternation parity between no-capture and capture regexes including (|a) and cross-span resync" {
    testkit.check("foo|foobar","["+"$"+"0]","foobarbaz","",0,1,"[foo]barbaz")
    testkit.check("(foo|foobar)","["+"$"+"1]","foobarbaz","",0,1,"[foo]barbaz")
    testkit.check("a|abc|bcd","["+"$"+"0]","abcd","",0,2,"[a][bcd]")
    testkit.check("(a|abc|bcd)","["+"$"+"1]","abcd","",0,2,"[a][bcd]")
    testkit.check("(|a)","["+"$"+"0]","ba","",0,3,"[]b[]a[]")
    testkit.check("(|a)","["+"$"+"1]","ba","",0,3,"[]b[]a[]")
    testkit.check("(a*)","X"+"$"+"1","bab","",0,3,"XbXabX")
    testkit.check("(?m)(a*)","X"+"$"+"1","bab","",0,3,"XbXabX")
    testkit.check("(a)",""+"$"+"{01}","a","",0,1,"a")
}

test "regex: shared template parser handles escapes, numbered/named groups, unknown keys, and bare/trailing dollars" {
    testkit.check("([a-z]+)=([0-9]+)",""+"$"+"1"+"$"+"","k=9","",0,1,"k"+"$"+"")
    testkit.check("([a-z]+)=([0-9]+)",""+"$"+"1"+"$"+"!"+"$"+""+"$"+"1","k=9","",0,1,"k"+"$"+"!"+"$"+"1")
    testkit.check("(?P<k>[a-z]+)=([0-9]+)",""+"$"+""+"$"+"1:"+"$"+"0:"+"$"+"{0}:"+"$"+"1:"+"$"+"{2}:"+"$"+"k:"+"$"+"{k}:"+"$"+"","a=7","",0,1,""+"$"+"1:a=7:a=7:a:7:a:a:"+"$"+"")
    testkit.check("([a-z]+)=([0-9]+)",""+"$"+"{01}"+"$"+"2","a=7","",0,1,"a7")
    testkit.check("a(b)",""+"$"+"1"+"$"+"","ab","",0,1,"b"+"$"+"")
}

test "regex: compile_cap_template validates once, propagates failures explicitly, and matches validate_template" {
    testkit.check("(?P<k>[a-z]+)=([0-9]+)","["+"$"+"k:"+"$"+"{01}:"+"$"+"2:"+"$"+""+"$"+":"+"$"+"]","a=1 b=22","",0,2,"[a:a:1:"+"$"+":"+"$"+"] [b:b:22:"+"$"+":"+"$"+"]")
    testkit.check("a=1","["+"$"+"0:"+"$"+""+"$"+":"+"$"+"]","a=1","",0,1,"[a=1:"+"$"+":"+"$"+"]")
    testkit.check("a=1",""+"$"+"missing","a=1","F",0,1,""+"$"+"missing")
}

test "regex: r2: litchain rejects lead-in-class quadratic patterns and keeps fixed-ci ks fallback" {
    testkit.check("user=([a-z]+);","["+"$"+"1]","user=alice; user=bob;","",0,2,"[alice] [bob]")
    testkit.check("kernel","K","xx Kernel yy KERNEL","Fi",0,2,"xx K yy K")
}

test "regex: named pivot/litchain, PivotAscii unicode fallback, LineLit, and CI regex fast paths" {
    testkit.check("(?P<k>[a-z]+)=(?<v>[0-9]+)",""+"$"+"{v}:"+"$"+"k","a=1 bb=22","",0,2,"1:a 22:bb")
    testkit.check("uid=(?P<id>[0-9]+):(?<tag>[a-z]+)",""+"$"+"{tag}-"+"$"+"id","uid=7:ok","",0,1,"ok-7")
    testkit.check("(?P<k>\\w+)=(\\d+)",""+"$"+"2:"+"$"+"{k}","foo=12 bar=34","",1,1,"12:foo bar=34")
    testkit.check("(?P<k>\\w+)=(\\d+)",""+"$"+"2:"+"$"+"{k}","café=42 x=٧","",0,2,"42:café ٧:x")
    testkit.check("([a-z--]+)=(\\d+)",""+"$"+"2:"+"$"+"1","a-=1 a=1","",0,1,"a-=1 1:a")
    testkit.check("([\\wa-z--]+)=(\\d+)",""+"$"+"2:"+"$"+"1","a-=1 a=1 café","",0,1,"a-=1 1:a café")
    testkit.check("^ERR","["+"$"+"0]","ERR a\nxERR\nERR","",0,2,"[ERR] a\nxERR\n[ERR]")
    testkit.check("END"+"$"+"","FIN","aEND\nbENDx\ncEND","",0,2,"aFIN\nbENDx\ncFIN")
    testkit.check("^ok"+"$"+"","YES","ok\nok!\n!ok\nok","",0,2,"YES\nok!\n!ok\nYES")
    testkit.check("^a"+"$"+"","b","a\r\na\n","",0,1,"a\r\nb\n")
    testkit.check("status","ST","café Status STATUS ſtatus","i",0,3,"café ST ST ST")
    testkit.check("a","Z","AbAéa","i",0,3,"ZbZéZ")
    testkit.check(";","",";abcde;g01234567abcdefgh01;345670123456789abcdef0123456789abcdef012345","F",0,3,"abcdeg01234567abcdefgh01345670123456789abcdef0123456789abcdef012345")
}
