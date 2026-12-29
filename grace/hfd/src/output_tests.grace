use std.fs
use std.str
use std.collections.{Dict}
use checks
use driver
use argv
use exec
use format
use template

fn run(args: str) -> str with fs.Read { checks.run("cmd",args) }
test "print0 ends paths with NUL, quiet keeps nothing" {
    var b = Bytes.new(); checks.raw("cmd","-0 ^a[bq]$",0,mut b)
    assert(b.count_byte(0)==2 && b[b.len()-1]==0 && run("-q ab")=="")
}
test "bad root beside good root, no-match exits one only when quiet" {
    checks.rejected("cmd","'' missing",1); assert(run("file missing sub")=="sub/file.tar.gz\n")
    assert(run("nomatch")==""); checks.rejected("cmd","-q nomatch",1)
}
test "raw non-UTF8 argv never aliases replacement characters" {
    let raw = str.from_byte(255)
    assert(run("-HIe"+raw)=="")
    checks.rejected("cmd","-g "+raw,2); checks.rejected("cmd","--regex "+raw,2); checks.rejected("cmd","-E "+raw,2)
}
test "batch splitter enforces byte and argument caps while admitting at least one" {
    let words = str.split("echo {}"," "); let paths = str.split("abc def ghi jkl"," ")
    assert(exec.batch_end_with(words,paths,0,1,4)==1)
    assert(exec.batch_end_with(words,paths,0,14,4)==2)
    assert(exec.batch_end_with(words,paths,2,100,1)==3)
}
test "batch covers every result over multiple batches" {
    assert(run("--batch-size 1 ^a[bq]$ -X echo")=="./ab\n./aq\n")
}
test "invalid-non-utf8 marker name ordinary after double dash" {
    assert(run("-- --__invalid_non_utf8__")=="./--__invalid_non_utf8__\n")
}
test "live ANSI path span across separator after multibyte UTF-8" {
    let esc = str.from_byte(27)
    assert(checks.run("unicode","-j1 -p -c always 語/caf")=="日本"+esc+"[1;32m語/caf"+esc+"[0mé.rs\n")
}
test "stripping cwd keeps dash-leading filename safe" { assert(checks.run("flags","weird")=="./-weird.txt\n") }
test "command placeholders escaped braces and batch shape" {
    assert(format.generate("{/}|{//}|{.}|{/.}|{}","./a.tar.gz","/")=="a.tar.gz|.|a.tar|a.tar|./a.tar.gz")
    assert(format.generate("{.}","./sub/deep/f.rs","/")=="sub/deep/f")
    assert(format.generate("{{}}|{.}}|X{}Y","name","/")=="{}|{.}|XnameY")
    assert(checks.status("-X {} ")==2 && checks.status("-X echo {} {/}")==2)
}
test "per result and batch path forms and exit codes" {
    assert(run("^a[bq]$ -x echo {/}")=="ab\naq\n")
    assert(run("^a[bq]$ -X echo {/}")=="ab aq\n")
    checks.rejected("cmd","ab -x false",1); checks.rejected("cmd","ab -X false",1)
}
test "command parsing and conflicts" {
    assert(checks.options("--exec=echo {}").get("exec")=="each")
    assert(checks.options("--exec-batch echo {}").get("exec")=="batch")
    assert(!argv.on(checks.options("-x echo -H {}"),"hidden"))
    assert(checks.status("-x echo ; -X echo")==2 && checks.status("-q -x echo")==2)
}
test "repeated x stacks and dangling x errors" {
    assert(argv.count(checks.options("-x echo a ; -x echo b"),"commands")==2)
    assert(checks.status("-x echo a ; -x")==2 && checks.status("-x echo ; -x ;")==2)
}
test "threads do not change colored path span" {
    assert(run("-p -c always -j1 sub/file")==run("-p -c always -j4 sub/file"))
}
test "print0 leaves exec argv intact" { assert(run("-0 file -x echo {}")=="./sub/file.tar.gz\n") }
test "raw leaf expansion preserves bytes" {
    let leaf = str.from_byte(255)+".txt"; assert(format.generate("{/}","./sub/"+leaf,"/")==leaf)
}
test "cannot start reports failure" { checks.rejected("cmd","^ab$ -x ./missing",1) }
test "multi-byte and raw command words" {
    let raw = str.from_byte(255)+str.from_byte(254)
    assert(run("ab -x echo λ"+raw+"{/}")=="λ"+raw+"ab\n")
    assert(run("ab -X echo λ"+raw+"{/}")=="λ"+raw+"ab\n")
}
test "template placeholder adjacent to FF" {
    let raw = str.from_byte(255); assert(format.generate(raw+"{}","a.txt","/")==raw+"a.txt")
}
test "raw templates no match" {
    let raw = str.from_byte(255); assert(run("nomatch -x echo "+raw+"{}")=="" && run("nomatch -X echo "+raw+"{}")=="")
}
test "stacked commands run result-major and stop on first failure" {
    assert(run("^a[bq]$ -x echo A ; -x echo B")=="A ./ab\nB ./ab\nA ./aq\nB ./aq\n")
    checks.rejected("cmd","ab -x false ; -x echo no",1)
}
test "path separator rewrites printed separators" { assert(run("--path-separator :: file")=="sub::file.tar.gz\n") }
test "format expands path components and braces" {
    assert(run("--format {/}|{//}|{.}|{/.}|{{x}} file")=="file.tar.gz|sub|sub/file.tar|file.tar|{x}\n")
    assert(run("-td --format X{}X")=="XsubX\n")
}
test "batch size caps results" {
    assert(run("^a[bq]$ --batch-size=2 -X echo pre {/} post")=="pre ab aq post\n")
    assert(run("^a[bq]$ --batch-size=1 -X echo pre {/} post")=="pre ab post\npre aq post\n")
}
test "hyperlink wraps each record and URL encodes spaces" {
    let s = run("--hyperlink=always ^a.b$")
    assert(str.contains(s,"]8;;file:///") && str.contains(s,"a%20b"))
}
test "hyperlink strips the dot slash from URL" {
    let s = run("--hyperlink=always --strip-cwd-prefix=never file")
    assert(str.contains(s,"/cmd/sub/file.tar.gz") && str.contains(s,"./sub/file.tar.gz"))
}
test "format and exec share placeholder parser" {
    let w = str.split("echo pre{/.}post"," "); var paths = StrVec.new(); paths.push("./d/a.b.c")
    let a = exec.argv_batch(w,paths,0,1)
    assert(a.get(1)==format.generate(w.get(1),paths.get(0),"/"))
    assert(!template.tokens("{{}}") && template.tokens("prefix{}"))
}
