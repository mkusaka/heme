use std.str
use std.fs
use std.json.{JsonDoc}
use grep_tests
use regex
fn run(d: str,p: str,f: str) -> str with fs.Read { grep_tests.run(d,p,f) }
test "human and JSON renderers carry the line text and offsets" {
    let data = "x\nfoo foo\n"
    assert(run(data,"foo","-Hn")=="a.txt:2:foo foo\n")
    let json = run(data,"foo","--json")
    assert(str.contains(json,"\"type\":\"begin\""))
    assert(str.contains(json,"\"lines\":{\"text\":\"foo foo\\n\"}"))
    assert(str.contains(json,"\"line_number\":2")); assert(str.contains(json,"\"absolute_offset\":2"))
    assert(str.contains(json,"\"submatches\":[{\"match\":{\"text\":\"foo\"},\"start\":0,\"end\":3}"))
    assert(str.contains(json,"\"type\":\"end\""))
    let rows = str.lines(json)
    for j in 0..rows.len() { let doc = JsonDoc.parse(rows.get(j)); assert(doc.is_valid()) }
}
test "context merges overlapping and adjacent groups and separates the rest" {
    let d = "l1\nl2\nfoo l3\nl4\nl5\nl6\nl7\nfoo l8\nl9\nl10\nl11\nl12\nfoo l13\n"
    assert(run(d,"foo","-HnC2")=="a.txt-1-l1\na.txt-2-l2\na.txt:3:foo l3\na.txt-4-l4\na.txt-5-l5\na.txt-6-l6\na.txt-7-l7\na.txt:8:foo l8\na.txt-9-l9\na.txt-10-l10\na.txt-11-l11\na.txt-12-l12\na.txt:13:foo l13\n")
    assert(run(d,"foo","-HnA2")=="a.txt:3:foo l3\na.txt-4-l4\na.txt-5-l5\n--\na.txt:8:foo l8\na.txt-9-l9\na.txt-10-l10\n--\na.txt:13:foo l13\n")
    assert(run(d,"foo","-HnB2")=="a.txt-1-l1\na.txt-2-l2\na.txt:3:foo l3\n--\na.txt-6-l6\na.txt-7-l7\na.txt:8:foo l8\n--\na.txt-11-l11\na.txt-12-l12\na.txt:13:foo l13\n")
}
test "context stops after the last match a budget needs" {
    assert(run("a\nb\nfoo c\nd\ne\nf\ng\n","foo","-HnA2")=="a.txt:3:foo c\na.txt-4-d\na.txt-5-e\n")
}
test "after max-count hits inside context keep match labels but cannot extend it" {
    assert(run("a\na\na\na\na\na\n","a","-HnFm2 -A2")=="a.txt:1:a\na.txt:2:a\na.txt:3:a\na.txt:4:a\n")
    assert(run("1\na A\na B\n4\n5\n","a","-HnFm1 -A2")=="a.txt:2:a A\na.txt:3:a B\na.txt-4-4\n")
    assert(run("a\na\na\n","a","-HnFm1")=="a.txt:1:a\n")
}
test "after max-count multiline context tests each remaining line independently" {
    let data = "import a\nimport b\nimport c\nimport d\nimport e\n"
    let fast = "1:import a\n2:import b\n3:import c\n4:import d\n"
    assert(run(data,"^import","-Unm1 -A3")==fast)
    assert(run(data,"^import(?= )","-PUnm1 -A3")==fast)
    assert(run(data,"\\Aimport","-Unom1 -A3")=="1:import\n2:import b\n3:import c\n4:import d\n")
    assert(run(data,"^import","-Ucm1 -A3")=="4\n")
    let pairs = "a\nb\na\nb\na\nb\n"
    assert(run(pairs,"a\\nb","-Unm1 -A3")=="1:a\n2:b\n3-a\n4-b\n5-a\n")
    assert(run(pairs,"a\\nb|a","-Unm1 -A3")=="1:a\n2:b\n3:a\n4-b\n5:a\n")
    assert(run(pairs,"a\\nb|a","-Ucm1 -A3")=="3\n")
}
test "multiline raw spans include terminators and adjacent replacements" {
    assert(run("a  b\nc\n","\\s","-U -r <$0>")=="a< >< >b<\n>c<\n>\n")
    assert(run("a\nb\n","[^a]","-U --vimgrep -P -Hn --column")=="a.txt:1:2:a\na.txt:2:1:b\na.txt:2:2:b\n")
    let j = run("a\n\nb","\\s+","-U --json -n")
    assert(str.contains(j,"\"match\":{\"text\":\"\\n\\n\"},\"start\":1,\"end\":3"))
    assert(str.contains(j,"\"matched_lines\":2,\"matches\":1"))
}
test "count and list modes never print context" {
    assert(run("a\nfoo\nb\n","foo","-cC1")=="1\n")
    assert(run("a\nfoo\nb\n","foo","-lC1")=="a.txt\n")
}
test "count mode counts matches inside the after-context window" {
    assert(run("a\na\na\na\na\n","a","-cm1 -A2")=="3\n")
}
test "smart-case folds lowercase but not uppercase, last flag wins" {
    let s = "Foo\nfoo\nFOO\n"
    assert(run(s,"foo","-Sc")=="3\n"); assert(run(s,"Foo","-Sc")=="1\n")
    assert(run(s,"foo","-Ssc")=="1\n"); assert(run(s,"Foo","-Sic")=="3\n")
}
test "trim leading whitespace on match, context, only-match and passthru lines" {
    assert(run("   alpha one\n\t beta two\nno indent alpha\n","alpha","--trim")=="alpha one\nno indent alpha\n")
    assert(run("  a\n\t ctx\n  a\n","a","--trim -A1")=="a\nctx\na\n")
    assert(run("   alpha beta\n"," alpha","--trim -o")=="alpha\n")
    assert(run("  a\n  other\n","a","--trim --passthru")=="a\nother\n")
    assert(run("   alpha\n","alpha","--column --trim")=="1:4:alpha\n")
}
test "context-separator controls only group separators" {
    let d = "a\nx\ny\nb\n"
    assert(run(d,"a|b","-A1")=="a\nx\n--\nb\n")
    assert(run(d,"a|b","-A1 --context-separator=~~")=="a\nx\n~~\nb\n")
    assert(run(d,"a|b","-A1 --context-separator=")=="a\nx\n\nb\n")
    assert(run(d,"a|b","-A1 --no-context-separator")=="a\nx\nb\n")
    assert(run(d,"a|b","-A1 --no-context-separator --context-separator=%%")=="a\nx\n%%\nb\n")
    assert(run(d,"a|b","-A1 --context-separator=%% --no-context-separator")=="a\nx\nb\n")
}
test "trim after replacement" {
    assert(run("   alpha beta\n","^\\s+(\\w+)","--trim -r $1")=="alpha beta\n")
    assert(run("   alpha\n","alpha","--trim -r abcdef -M7")=="abcdef\n")
}
test "trim vimgrep before measuring max-columns" {
    assert(run("   abcdef\n","abcdef","--trim --vimgrep")=="a.txt:1:4:abcdef\n")
    assert(run("   abcdef\n","abcdef","--trim --vimgrep -M7")=="a.txt:1:4:abcdef\n")
    assert(run("   abcdef\n","abcdef","--trim --vimgrep -M5 --max-columns-preview")=="a.txt:1:4:abcde [... 0 more matches]\n")
}
test "trim multi-line segments before measuring columns" {
    assert(run("   alpha\n   beta\n","alpha\n +beta","-Uo --trim")=="alpha\nbeta\n")
    assert(run("   alpha\n   beta\n","alpha\n +beta","-Uo --trim -M5")=="alpha\nbeta\n")
}
test "-Uo trim emits whitespace-only segments" {
    assert(run("   foo\n","   ","-Uo --trim")=="\n")
    assert(run("foo\n   \nbar\n","   ","-Uon --trim")=="2:\n")
    assert(run("foo\nbar\n","\\n","-Uo --trim")=="")
}
test "CRLF terminates counts and list records" {
    let d = "x\r\nneedle\r\n"
    assert(run(d,"needle","--crlf -c")=="1\r\n")
    assert(run(d,"needle","--crlf --count-matches")=="1\r\n")
    assert(run(d,"needle","--crlf -l")=="a.txt\r\n")
}
test "PCRE lookaround, backreferences, fold, capture replacement and engine selection" {
    let d = "foo123 fooabc\n"
    assert(run(d,"foo(?=\\d+)","-Po")=="foo\n")
    assert(run(d,"foo(?!\\d+)","-Po")=="foo\n")
    assert(run("foo123 bar456\n","(?<=foo)\\d+","-Po")=="123\n")
    assert(run("foo123 bar456\n","(?<!foo)\\d+","-Po")=="23\n456\n")
    assert(run("hello hello world world!\n","(\\w+) \\1","-Po")=="hello hello\nworld world\n")
    assert(run("Hello hello\n","(\\w+) \\1","-Pio")=="Hello hello\n")
    assert(run("FOO123\n","foo(?=\\d+)","-PSo")=="FOO\n")
    assert(run("foo123 bar456\n","([a-z]+)(\\d+)(?=\\s|$)","-Pr $1=$2")=="foo=123 bar=456\n")
    assert(run("foo\nbar\nbaz\n","foo(?=\\nbar)","-PUn")=="1:foo\n")
    assert(run("FOO\nbar\n","foo(?=\\nbar)","-PiUn")=="1:FOO\n")
    assert(run("foo123\n","foo(?=\\d+)","--no-config --auto-hybrid-regex -o")=="foo\n")
    assert(run("foo99\n","(?<=foo)\\d+","--engine auto -o")=="99\n")
}
test "include zero under count, count-matches and multiline" {
    assert(run("hello\nworld\n","zzzz","-c --include-zero")=="0\n")
    assert(run("hello\n","zzzz","-Hc --include-zero")=="a.txt:0\n")
    assert(run("hello\n","zzzz","-H --count-matches --include-zero")=="a.txt:0\n")
    assert(run("hi hi\n","hi","-H --count-matches --include-zero")=="a.txt:2\n")
    assert(run("hello\nworld\n","foo\\nbar","-HUc --include-zero")=="a.txt:0\n")
}
test "no-unicode makes word classes ASCII only" {
    assert(run("éx\n","\\w+","--no-unicode -o")=="x\n")
    assert(run("éx\n","\\w+","-o")=="éx\n")
}
test "fixed strings stay literal under byte-mode word" {
    let f = "--no-unicode -wF --count-matches"
    assert(run("axb\n","a.b",f)==""); assert(run("a.b\n","a.b",f)=="1\n")
    assert(run("a[0\n","a[0",f)=="1\n")
    assert(run("(?i)ABC\n(?i)abc\n","(?i)ABC",f+" -s")=="1\n")
    assert(run("(?i)ABC\n(?i)abc\n","(?i)ABC",f+" -i")=="2\n")
}
test "ill-formed neighbouring bytes in ASCII word mode" {
    var d = Bytes.new(); d.push(255); d.push_str("foo\nfoo"); d.push(255); d.push(10)
    let result = grep_tests.scan(d,"foo","--no-unicode -aw --count-matches")
    assert(result.to_str()=="2\n")
}
test "CRLF fallback validates byte dialect" {
    let r = regex.compile(Bytes.from_str("[é]"),"bRm"); assert(r[3]!=0)
}
test "byte-mode empty matches advance by byte" {
    assert(run("é\n","a*?","--no-unicode --count-matches")=="3\n")
    let d = grep_tests.scan(Bytes.from_str("é\n"),"a*","--no-unicode -r X")
    assert(d.len()==6 && d[0]==88 && d[1]==195 && d[2]==88 && d[3]==169 && d[4]==88 && d[5]==10)
}
