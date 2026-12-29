use bfzf
use std.str
use fuzzy_query
use argv

fn parsed(args: str, mut v: StrVec, mut o: Vec[i64]) -> i64 {
    let words = str.split("hfzf;"+args,";")
    bfzf.parse_raw_args_from(words,v,o)
}
fn task(args: str) -> i64 {
    var v = StrVec.new()
    var o: Vec[i64] = Vec.new()
    parsed(args,v,o)
}
fn query(args: str) -> str {
    var v = StrVec.new()
    var o: Vec[i64] = Vec.new()
    assert(parsed(args,v,o) == 0)
    v.get(0)
}
fn run_filter(text: str, args: str) -> str {
    var v = StrVec.new()
    var o: Vec[i64] = Vec.new()
    assert(parsed(args,v,o) == 0)
    let q = fuzzy_query.parse_query_groups(v.get(0),(o[4]&1)!=0,o[0])
    var out = Bytes.new()
    let b = Bytes.from_str(text)
    let result = bfzf.filter_text(b,q,o[1],(o[4]&2)!=0,(o[4]&4)!=0,(o[4]&8)!=0,o[2],o[3],out)
    out.to_str()
}
test "count beyond u64 is a usage error, not an overflow trap" {
    assert(bfzf.count_opt("0") == 0)
    assert(bfzf.count_opt("42") == 42)
    assert(bfzf.count_opt("18446744073709551614") > 0)
    assert(bfzf.count_opt("18446744073709551615") > 0)
    assert(bfzf.count_opt("18446744073709551616") == -1)
    assert(bfzf.count_opt("999999999999999999999999") == -1)
    assert(bfzf.count_opt("12x") == -1)
    assert(bfzf.count_opt("") == -1)
}
test "CRLF, bare CR and blank records" {
    assert(run_filter("a\r\n\r\nb\n","--no-sort;^a$") == "a\r\n")
    assert(run_filter("abc\r","--no-sort") == "abc\r\n")
    assert(run_filter("\r\n\n","--no-sort") == "\r\n\n")
}
test "exact inverts a quoted term but not an anchor" {
    let q = fuzzy_query.parse_query_groups("foo bar | baz",true,0)
    assert(q.len()==24 && q[0]==1 && q[8]==2 && q[16]==2)
    assert(q[1]==1 && q[9]==1 && q[17]==1)
    let t = fuzzy_query.parse_query_groups("'foo !foo ^foo",true,0)
    assert(t[1]==0 && t[9]==1 && t[10]==1 && t[17]==2)
}
test "color accepts always and never only" {
    assert(task("--color;always")==0 && task("--color=never")==0 && task("--color;auto")==-2)
}
test "paint a multibyte scalar whole" {
    let esc = str.from_byte(27)
    assert(run_filter("café","--highlight;é")=="caf"+esc+"[1;32mé"+esc+"[0m\n")
}
test "parse_raw_args_from flags, positionals and literal dash-dash" {
    assert(query("-iffoo;file")=="foo")
    assert(query("-f=aa")=="=aa" && task("-j=1")==-2)
    assert(task("-j0;-j1")==0)
    assert(query("--;--filter")=="--filter")
    assert(task("a;b;c")==-2 && task("--query")==-2 && task("--threads;9")==-2)
    assert(task("-j;0")==-2 && task("--limit;+1")==-2 && task("-j8")==0)
}
test "filter aliases query and last flag wins" {
    assert(query("--filter;needle;items.txt")=="needle" && query("--filter=needle;-")=="needle")
    assert(query("--filter=")=="" && query("--filter;+i")=="+i")
    assert(query("-f;first;--filter;second")=="second" && query("--filter=first;--query=second")=="second")
    assert(task("--filter")==-2)
}
test "explicit - operand selects stdin" {
    var v = StrVec.new()
    var o: Vec[i64] = Vec.new()
    assert(parsed("foo;-",v,o)==0 && v.len()==1)
}
test "FILE before filter and literal dash path" {
    var v = StrVec.new()
    var o: Vec[i64] = Vec.new()
    assert(parsed("file;--filter;needle",v,o)==0 && v.get(1)=="file")
    var d = StrVec.new()
    assert(parsed("--;a;-",d,o)==0 && d.get(1)=="-")
}
test "contiguous beats delimiter and camelCase scatter" {
    assert(str.starts_with(run_filter("a/b/c\na-b-c\naBc\nabc\n","abc"),"abc\n"))
    assert(str.starts_with(run_filter("f_o_o_b_a_r\nfoo_bar_baz\nfoobar\n","foobar"),"foobar\n"))
}
test "non-UTF-8 candidate bytes survive" {
    var b = Bytes.new()
    b.push(255); b.push(97)
    var out = Bytes.new()
    let q = fuzzy_query.parse_query_groups("a",false,0)
    assert(bfzf.filter_text(b,q,1,true,false,true,10,10,out)==0)
    assert(out[0]==255 && out[1]==27 && out[8]==97)
}
test "s/k scores independent of unrelated non-ASCII records" {
    let line = "s"+str.repeat("é",2048)+"/skxsxk\n"
    let args = "--score;--limit;1;sk"
    assert(run_filter(line+"xsk\n",args)=="54\t"+line)
    assert(run_filter(line+"xsk\nſ\n",args)=="54\t"+line)
}
test "case sensitive long exact query past 64 bytes" {
    let a = str.repeat("a",65)
    let miss = str.repeat("a",64)
    let text = miss+"\nxx"+a+"yy\n"+a+"\n"+miss+"b\n"
    assert(run_filter(text,"+i;--exact;--no-sort;"+a)=="xx"+a+"yy\n"+a+"\n")
    assert(run_filter(a,"+i;--exact;!"+a)=="")
}
test "removed short flags before -- under help/version" {
    assert(task("--help;-0")==-2 && task("-V;-in")==-2)
    assert(task("--help;-f;-0")==1 && task("-V;--;-n")==2)
}
test "unknown short stops cluster scan under help" { assert(task("--help;-x0")==1) }
test "unknown short stops cluster scan under version" { assert(task("-V;-xn")==2) }
test "completion shell selection" {
    assert(task("--completions;bash")==3 && task("--completions=zsh")==4)
    assert(task("--completions;fish")==5 && task("--completions;bad")==-2)
}
test "bounded top-K agrees with unlimited order across ties and limits" {
    let lines = str.repeat("qaa\nq\n/q\nqxx\n",1600)
    let full = run_filter(lines,"q")
    for i in 1..20 {
        let top = run_filter(lines,"--limit;"+str.from_i64(i)+";q")
        assert(top == str.repeat("q\n",i))
    }
    let cap = run_filter(lines,"--limit=4100;q")
    assert(str.starts_with(full,cap) && str.count_byte(cap,10)==4100)
}
test "filter exit status for match, no match, empty and bad arguments" {
    let q = fuzzy_query.parse_query_groups("a",false,0)
    var out = Bytes.new()
    assert(bfzf.filter_text(Bytes.from_str("a"),q,1,true,false,false,10,10,out)==0)
    assert(bfzf.filter_text(Bytes.from_str("b"),q,1,true,false,false,10,10,out)==1)
    assert(bfzf.filter_text(Bytes.new(),q,1,true,false,false,10,10,out)==1)
    assert(task("--unknown")==-2 && task("--help")==1)
}
test "record start across 64-byte boundaries" {
    for i in 60..69 {
        let line = str.repeat("x",i)+"Z"
        assert(run_filter(str.repeat("a",i)+"\n"+line+"\nx\n","Z")==line+"\n")
    }
}
test "empty path remains a FILE, never stdout or stdin" {
    var v = StrVec.new()
    var o: Vec[i64] = Vec.new()
    assert(parsed("a;",v,o)==0 && v.len()==2 && v.get(1)=="")
}
