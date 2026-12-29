use std.str
use std.fs
use std.sys
use argv
use lang
use glob
use scan
use ignore
use driver

fn run(args: str,status: i64) -> str with fs.Read {
    let words = str.split("hloc "+args," ")
    var opts: Vec[i64] = Vec.zeroed(9)
    var paths = StrVec.new()
    var excludes = StrVec.new()
    var out = Bytes.new()
    var code = argv.parse_args_bytes(words,paths,excludes,opts)
    if code<0 { code = driver.execute(paths,excludes,opts,out) }
    assert(code==status)
    out.to_str()
}
fn count(name: str,d: Bytes,lines: i64,code: i64,comments: i64) {
    var c: Vec[i64] = Vec.zeroed(6)
    let text = scan.count_bytes(d,lang.detect_lang(name),c)
    if lines<0 { assert(!text); return }
    assert(text && c[0]==1 && c[1]==lines && c[2]==code && c[3]==comments)
    assert(c[4]==lines-code-comments && c[5]==d.len())
}
test "binary files containing NUL byte are skipped" {
    var d = Bytes.from_str("let x = 1\n"); d.push(0); d.push_str("let y = 2\n")
    count("bin.blood",d,-1,0,0)
}
test "39 languages including exact filenames and case-insensitive extensions" {
    assert(lang.detect_lang("main.BLOOD")==0)
    assert(lang.detect_lang("MAKEFILE")==29 && lang.detect_lang("GNUmakefile")==29)
    assert(lang.detect_lang("Dockerfile.prod")==30 && lang.detect_lang("CONTAINERFILE")==30)
    assert(lang.detect_lang("Gemfile")==17 && lang.detect_lang(".zshrc")==18)
    assert(lang.detect_lang(".rs")==-1 && lang.detect_lang("unknown.xyz123")==-1)
}
test "LANGS order and every listed extension" {
    for i in 0..39 {
        let exts = str.split(lang.exts(i),",")
        for j in 0..exts.len() {
            let ext = exts.get(j)
            assert(lang.detect_lang("a."+ext)==i && lang.detect_lang("a."+str.to_upper(ext))==i)
            assert(lang.type_id("."+ext)==i)
        }
    }
}
test "LangId names and unknown extensions" {
    for i in 0..39 { assert(lang.type_id(lang.name(i))==i) }
    assert(lang.name(6)=="C" && lang.name(8)=="C++" && lang.name(38)=="TeX")
    assert(lang.detect_lang("")==-1 && lang.detect_lang("foo.")==-1 && lang.detect_lang("Dockerfile.")==30)
}
test "large files, giant single line and trailing binary NUL" {
    var d = Bytes.from_str(str.repeat("let v: u64 = 1234567890 // c\n",10000))
    d.push_str("// tail"); count("big.blood",d,10001,10000,1)
    d.push(0); count("big.blood",d,-1,0,0)
    count("big.rs",Bytes.from_str(str.repeat("x",300000)),1,1,0)
}
test "BOM skipped at start but included in bytes" {
    var d = Bytes.new(); d.push(239); d.push(187); d.push(191)
    count("f.rs",d,0,0,0); d.push_str("// line\nlet x = 2\n"); count("f.rs",d,2,1,1)
}
test "nested blocks deeper than 65535" {
    let d = Bytes.from_str(str.repeat("/*",65537)+"\n"+str.repeat("*/",65536)+"\nlet still_comment = 1\n*/\nlet real_code = 2\n")
    count("deep.rs",d,5,1,4)
}
test "giant single-line comments and boundary delimiters" {
    for i in 262140..262148 {
        let d = Bytes.from_str("//"+str.repeat("x",i)+"\n"+str.repeat(" ",i)+"/*\ninside\n*/\nfn main() {}")
        count("f.rs",d,5,1,4)
    }
}
test "large BOM, CRLF, block comment and UTF-8 boundaries" {
    var d = Bytes.new(); d.push(239); d.push(187); d.push(191)
    d.push_str("/*"+str.repeat("界",100000)+"\r\n*/\r\n\r\nfoo\r\n")
    count("f.rs",d,4,1,2)
}
test "CLI help, version, all sort keys and invalid flags" {
    let keys = str.split("files lines code comments blanks bytes name"," ")
    for j in 0..7 { assert(argv.parse_sort(keys.get(j))==j) }
    assert(argv.parse_sort("names")==-1)
    assert(run("-V",0)=="" && run("--help",0)=="" && run("-Q",2)=="")
}
test "CLI completions and type validation" {
    assert(run("--completions fish",0)=="")
    assert(run("-t nocount",2)=="" && run("-t rs,",2)=="")
}
test "thread budget parses auto, last-wins and malformed counts" {
    var opts: Vec[i64] = Vec.zeroed(9)
    var paths = StrVec.new(); var ex = StrVec.new()
    assert(argv.parse_args_bytes(str.split("hloc --threads=4 -j 2"," "),paths,ex,opts)==-1 && opts[0]==2)
    assert(argv.number("0")==0 && argv.number("+1")==0 && argv.number("many")!=0)
    assert(argv.number("18446744073709551615")==0 && argv.number("18446744073709551616")==2)
    assert(run("-j",2)=="" && run("-j many",2)=="")
}
test "POSIX display is injective across raw bytes and literal backslashes" {
    var d = Bytes.new(); d.push(128)
    assert(argv.display_safe(d.to_str())=="\\x80")
    assert(argv.display_safe("\\x80")=="\\\\x80")
    assert(argv.display_safe("\\\\")=="\\\\\\\\")
}
test "non-UTF8 sibling paths stay distinct and table escapes controls" {
    var a = Bytes.new(); a.push(128); a.push_str(".rs")
    var b = Bytes.new(); b.push(129); b.push_str(".rs")
    assert(argv.display_safe(a.to_str())!=argv.display_safe(b.to_str()))
    assert(str.contains(run("--files cache/fixtures/control",0),"a\\x09b.rs"))
}
test "real walk: ignore, hidden, exclude, type, JSON, missing" {
    let dir = "cache/fixtures/tree"
    assert(str.contains(run("--json "+dir,0),"\"files\":2,\"lines\":4,\"code\":2,\"comments\":1,\"blanks\":1"))
    assert(str.contains(run("--no-ignore --json "+dir,0),"\"files\":5,\"lines\":9"))
    assert(str.contains(run("--json -H -t py "+dir,0),"\"files\":1"))
    assert(!str.contains(run("--compact -e *.rs "+dir,0),"Rust"))
    assert(run(dir+"/absent",2)=="")
}
test "repeated sort and mixed valid and invalid roots" {
    let dir = "cache/fixtures/tree"
    assert(run("--sort files --sort name "+dir+" absent",2)==run("--sort name "+dir,0))
}
test "nested directories inherit ignore rules without affecting siblings" {
    let dir = "cache/fixtures/nested"
    let text = run("--files --json "+dir,0)
    assert(str.contains(text,"\"files\":9,") && str.contains(text,"sibling/nested/nest.go"))
    assert(!str.contains(text,"a/top.go") && !str.contains(text,"drop.py"))
    assert(str.contains(run("--no-ignore --json "+dir,0),"\"files\":16,"))
}
test "parallel and serial options give identical subtree reports" {
    let args = " --json --files cache/fixtures/subtrees"
    let text = run("-j1"+args,0)
    assert(text==run("-j8"+args,0) && str.contains(text,"\"files\":48,"))
}
test "walk failure preserves readable files: malformed ignore" {
    assert(str.contains(run("--json cache/fixtures/malformed",2),"\"files\":1,"))
}
test "FIFO and device ignore files do not block or suppress sibling files" {
    assert(str.contains(run("--json cache/fixtures/special",0),"\"files\":2,"))
}
test "in-tree symlinks skipped; explicit roots follow and loops fail" {
    let dir = "cache/fixtures/links"
    assert(str.contains(run("--json "+dir,0),"\"files\":2,"))
    assert(str.contains(run("--json "+dir+"/link.rs "+dir+"/dir",0),"\"files\":2,"))
    assert(run(dir+"/loop",2)=="")
}
test "global ignore falls back to USERPROFILE" {
    let home = sys.env("HOME"); let xdg = sys.env("XDG_CONFIG_HOME"); let profile = sys.env("USERPROFILE")
    assert(sys.unset_env("HOME")); assert(sys.unset_env("XDG_CONFIG_HOME"))
    assert(sys.set_env("USERPROFILE","cache/fixtures/profile"))
    assert(ignore.resolve_global_ignore_env()=="cache/fixtures/profile/.config/git/ignore")
    assert(str.contains(run("--json cache/fixtures/global",0),"\"files\":1,"))
    assert(sys.set_env("HOME",home)); assert(sys.set_env("XDG_CONFIG_HOME",xdg)); assert(sys.set_env("USERPROFILE",profile))
}
test "JSON field order, grouping and optional reports" {
    assert(run("--json --files cache/fixtures/report",0)=="{\"total\":{\"files\":2,\"lines\":3,\"code\":2,\"comments\":1,\"blanks\":0,\"bytes\":20},\"languages\":[{\"name\":\"Python\",\"files\":1,\"lines\":2,\"code\":1,\"comments\":1,\"blanks\":0,\"bytes\":10,\"reports\":[{\"path\":\"b.py\",\"lines\":2,\"code\":1,\"comments\":1,\"blanks\":0,\"bytes\":10}]},{\"name\":\"Rust\",\"files\":1,\"lines\":1,\"code\":1,\"comments\":0,\"blanks\":0,\"bytes\":10,\"reports\":[{\"path\":\"a.rs\",\"lines\":1,\"code\":1,\"comments\":0,\"blanks\":0,\"bytes\":10}]}]}\n")
    assert(run("--json cache/fixtures/report",0)=="{\"total\":{\"files\":2,\"lines\":3,\"code\":2,\"comments\":1,\"blanks\":0,\"bytes\":20},\"languages\":[{\"name\":\"Python\",\"files\":1,\"lines\":2,\"code\":1,\"comments\":1,\"blanks\":0,\"bytes\":10},{\"name\":\"Rust\",\"files\":1,\"lines\":1,\"code\":1,\"comments\":0,\"blanks\":0,\"bytes\":10}]}\n")
}
