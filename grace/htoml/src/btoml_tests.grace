use std.str
use cli
use cli.{Options}
use core
use doc
use edit
use path
use argv
use spec
use testkit.{query,shown,offset,layout}
fn parse(mut o: Options, args: str) -> i64 {
    let words = str.split("htoml "+args," ")
    cli.parse_words(mut o,words)
}
fn refused(args: str) -> bool {
    var o = cli.init(); parse(mut o,args) == 2
}
test "parse_words handles flags, --get forms, dash and --" {
    var opts = cli.init(); assert(parse(mut opts,"--check cfg.toml") == 0)
    assert(opts.check == 1 && opts.files.get(0) == "cfg.toml")
    var get = cli.init(); assert(parse(mut get,"--tagged --get a.b.0 cfg.toml") == 0)
    assert(get.tagged == 1 && get.get.get(0) == "a.b.0")
    var eq = cli.init(); assert(parse(mut eq,"--get=pkg.name -") == 0)
    assert(eq.get.get(0) == "pkg.name" && cli.stdin_at(eq,0))
    var lit = cli.init(); assert(parse(mut lit,"--get - -- -") == 0)
    assert(lit.get.get(0) == "-" && !cli.stdin_at(lit,0))
}
test "subcommands vs literal filenames after --" {
    var fmt = cli.init(); assert(parse(mut fmt,"fmt --check cfg.toml") == 0 && fmt.cmd == 1 && fmt.check == 1)
    var file = cli.init(); assert(parse(mut file,"-- fmt") == 0 && file.cmd == 0 && file.files.get(0) == "fmt")
    var get = cli.init(); assert(parse(mut get,"--get a.b -- set") == 0 && get.files.get(0) == "set")
}
test "parse_words rejects empty query, missing argument, unknown flags and extra files" {
    assert(refused("--get=")); assert(refused("--get")); assert(refused("--unknown")); assert(refused("-z"))
    assert(refused("a.toml b.toml")); assert(refused("- b.toml")); assert(refused("--check --get a"))
}
test "query walks nested tables and array indices" {
    let s = "[pkg]\nname='blood'\nnums=[10,20,30]"
    assert(query(s,"pkg.name",false,false) == "\"blood\"")
    assert(query(s,"pkg.nums.1",false,false) == "20")
    assert(query(s,"pkg.nums.9",false,false) == "missing")
}
test "invalid UTF-8 reaches parser with byte coordinates" {
    var b = Bytes.from_str("a=1\nx='"); b.push(255); b.push(39)
    var p = core.init(b,false); doc.parse(mut p)
    assert(p.err == 7 && p.msg == "input is not valid UTF-8" && core.location(b,p.err,false) == "2:4")
}
test "tagged encoding through htoml" {
    assert(query("x=[1,true]","x",true,false) == "[{\"type\":\"integer\",\"value\":\"1\"},{\"type\":\"bool\",\"value\":\"true\"}]")
}
test "TOML quoted dotted keys and canonical indices" {
    let text = "[pkg]\n'a.b'=[1,2,3]"
    assert(query(text,"pkg.\"a.b\".0",false,false) == "1")
    assert(query(text,"pkg.'a.b'.01",false,false) == "missing")
    assert(query(text,"pkg.'a.b'.+0",false,false) == "missing")
}
test "escaped keys select the same JSON across output buffer boundaries" {
    let large = str.repeat("a",65536)
    let text = "\"a\\u002eb\"=['"+large+"']"
    let a = query(text,"'a.b'.0",false,false)
    assert(str.len(a) == 65538 && a == query(text,"\"a\\u002eb\"[0]",false,false))
}
test "empty bare segments refused but quoted empty keys select" {
    assert(refused("--get .a")); assert(refused("--get a..b")); assert(refused("--get a."))
    assert(query("''=1","''",false,false) == "1")
}
test "help usage separates FILE from COMMAND" {
    assert(spec.usage(0) == "Usage: htoml [OPTIONS] [FILE]...\n       htoml [OPTIONS] <COMMAND>")
}
test "subcommand options do not include default-action flags" {
    for j in 1..4 {
        let options = spec.options(j)
        for i in 0..options.len() { assert(options.get(i) != "get" && options.get(i) != "tagged") }
    }
}
test "bad queries stop during argument validation" {
    assert(refused("--get x[0")); assert(refused("--get a[-0]")); assert(refused("--get x[01]"))
}
test "spec gates time and string shortcuts" {
    var a = cli.init(); assert(parse(mut a,"--toml 1.0 --check") == 0 && a.old == 1)
    var b = cli.init(); assert(parse(mut b,"--toml 1.1.0 --tagged") == 0 && b.old == 0)
    assert(refused("--toml 1.2")); assert(refused("--toml 1.0 --get \"\\x41\""))
    assert(offset(Bytes.from_str("t=07:32"),true) == 3)
}
test "set, set-str and del preserve comments and execute in argv order" {
    var o = cli.init(); assert(parse(mut o,"--set x=7 --del n --set-str x=abc --del missing --if-exists") == 0)
    var p = core.init(Bytes.from_str("x=3 # keep\nn=8\n"),false); doc.parse(mut p)
    var out = Bytes.new(); assert(edit.edit_bytes(p,o,"test",mut out) == 0)
    assert(out.to_str() == "x=\"abc\" # keep\n")
}
test "fmt options: stdin, check, indent, sorting and output" {
    var o = cli.init(); assert(parse(mut o,"fmt --indent 4 --sort-keys -o result") == 0)
    assert(o.indent == 4 && o.sort == 1 && o.dest.get(0) == "result" && cli.stdin_at(o,0))
    assert(layout("b=1\na=[\n2]",o.indent,o.sort == 1) == "a = [\n    2,\n]\nb = 1\n")
}
test "set subcommand accepts PATH=VALUE FILE and PATH VALUE FILE" {
    var a = cli.init(); var b = cli.init()
    assert(parse(mut a,"set a=1 f") == 0 && parse(mut b,"set a 1 f") == 0)
    assert(a.expr.get(0) == b.expr.get(0) && a.files.get(a.first) == b.files.get(b.first))
}
test "fmt parse errors name file and coordinates" {
    var p = core.init(Bytes.from_str("a=1\nb=\n"),false); doc.parse(mut p)
    assert(core.diagnostic(p,"x") == "htoml: x:2:3: expected a value (byte 6)")
}
test "incompatible edit and fmt flags" {
    assert(refused("-i")); assert(refused("--tagged --set a=1")); assert(refused("--get a --del b"))
    assert(refused("fmt --check -i f")); assert(refused("fmt -i -o x f")); assert(refused("fmt --indent 65"))
}
test "unused string and if-exists modifiers" {
    assert(refused("--del a --string")); assert(refused("--set a=1 --if-exists"))
}
test "bracket lookup, last item and invalid documents after hit" {
    let s = "[[x]]\na=1\n[[x]]\nb=2"
    assert(query(s,"x[-1].a",false,false) == "missing")
    assert(query(s,"x[-1].b",false,false) == "2")
    assert(query(s+"\nz=","x[0].a",false,false) == "5:3 expected a value")
}
test "check accepts multiple targets including stdin" {
    var o = cli.init(); assert(parse(mut o,"--check a - b") == 0 && o.files.len() == 3 && cli.stdin_at(o,1))
}
test "raw argv preserves non-UTF-8 file, rejects malformed get, isolates replacement character" {
    let bad = "x"+str.from_byte(255)
    var words = StrVec.new(); words.push("htoml"); words.push(bad)
    var o = cli.init(); assert(cli.parse_words(mut o,words) == 0)
    assert(argv.display_safe(o.files.get(0)) == "x\\xff" && o.files.get(0) != "x�")
    var get = StrVec.new(); get.push("htoml"); get.push("--get"); get.push(bad)
    var x = cli.init(); assert(cli.parse_words(mut x,get) == 2)
}
