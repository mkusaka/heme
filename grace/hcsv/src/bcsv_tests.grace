// Adapted from apps/bcsv/bcsv_tests.blood. No subprocess or disk fixture.
use std.str
use std.collections.{StrMap}
use argv
use csv
use ops
use filter
use stream
use jsonout
use utf

fn text(args: str,data: str) -> str {
    let words = str.split("hcsv|"+args,"|")
    var o = argv.defaults()
    var pos = StrVec.new()
    var paths = StrVec.new()
    assert(argv.parse_raw(words,o,pos,paths) == 0)
    var b = Bytes.from_str(data)
    var out = Bytes.new()
    stream.run_stream(b,o,pos,out)
    out.to_str()
}
fn parsed(args: str,mut o: Vec[i64],mut pos: StrVec,mut paths: StrVec) -> i64 {
    let words = str.split("hcsv|"+args,"|")
    argv.parse_raw(words,o,pos,paths)
}
fn matches(s: str,op: str,want: str) -> bool {
    let b = Bytes.from_str(s)
    let w = Bytes.from_str(want)
    filter.field_matches_op(b,0,b.len(),op,w,filter.numeric(w,0,w.len()))
}
test "a number token is a column and a digit-prefixed name is a header" {
    assert(text("select|1st","1st,total\n") == "1st\n")
    assert(text("select|2","1st,total\n") == "total\n")
}
test "a slice window rejects rows before its start without unsigned subtraction" {
    let max = argv.unsigned("18446744073709551615")
    assert(!ops.in_window(0,1,2))
    assert(ops.in_window(1,1,2))
    assert(ops.in_window(2,1,2))
    assert(!ops.in_window(3,1,2))
    assert(ops.in_window(9,0,max))
    assert(!ops.in_window(0,0,0))
    assert(ops.in_window(1,1,max))
    assert(!ops.in_window(0,1,max))
}
test "slice fast-skip does not overflow when start plus len exceeds u64 max" {
    let max = "18446744073709551615"
    let data = "h\na\nb\nc\n"
    assert(text("slice|--start|1|--len|"+max,data) == "h\nb\nc\n")
    assert(text("slice|--start|0|--len|"+max,data) == data)
    assert(text("slice|--start|"+max+"|--len|1",data) == "h\n")
    assert(text("slice|--start|"+max+"|--len|"+max,data) == "h\n")
    assert(text("--no-headers|slice|--start|1|--len|"+max,"a\nb\nc\n") == "b\nc\n")
}
test "repeated headers are preserved deterministically without collisions" {
    assert(text("to-json","a,b,a,c\n1,2,3,4\n") == "{\"a\":\"1\",\"b\":\"2\",\"a_2\":\"3\",\"c\":\"4\"}\n")
    assert(text("to-json","a,a,a_2\n1,2,3\n") == "{\"a\":\"1\",\"a_3\":\"2\",\"a_2\":\"3\"}\n")
}
test "escaped and unescaped spellings disambiguate cleanly" {
    assert(text("to-json","\"a\"\"b\",x,a\"b\n1,2,3\n") == "{\"a\\\"b\":\"1\",\"x\":\"2\",\"a\\\"b_2\":\"3\"}\n")
}
test "a wide header row is disambiguated in one pass" {
    var b = Bytes.new()
    for i in 0..4000 {
        if i > 0 { b.push(44) }
        b.push_str("c"+str.from_i64(i%2000))
    }
    var sp: Vec[i64] = Vec.new()
    var p = 0
    var line = 1
    let o = argv.defaults()
    assert(csv.scan_row(b,mut p,mut line,o,sp,""))
    var keys = StrVec.new()
    var used = StrMap.new()
    jsonout.disambiguate_headers(keys,b,sp,used)
    assert(keys.len() == 4000)
    assert(keys.get(0) == "\"c0\":")
    assert(keys.get(2000) == "\"c0_2\":")
    assert(keys.get(3999) == "\"c1999_2\":")
}
test "double dash ends parsing so arguments and files stay literal" {
    var pos = StrVec.new()
    var paths = StrVec.new()
    var o = argv.defaults()
    assert(parsed("filter|--|score|==|-5|--file.csv",o,pos,paths) == 0)
    assert(pos.get(3) == "-5" && paths.get(0) == "--file.csv")
    assert(text("filter|1|==|--|--unknown","k\n--unknown\n") == "k\n--unknown\n")
}
test "filter exact substring numeric lexical and escaped values" {
    assert(matches("alice","==","alice") && !matches("alice","!=","alice"))
    assert(matches("alice","contains","lic"))
    assert(matches("10",">","2") && !matches("10","<","2"))
    assert(matches("alice","<","bob") && !matches("alice",">","bob"))
    assert(matches("-3","<","0") && matches("-3",">","-10"))
    let row = "alice,10,\"hi \"\"world\"\"\"\n"
    assert(text("--no-headers|filter|3|contains|\"world\"",row+"bob,-3,plain\n") == row)
}
test "no headers keeps the first row as data" {
    assert(text("--no-headers|to-json","1,2\n3,4\n") == "[\"1\",\"2\"]\n[\"3\",\"4\"]\n")
}
test "push_json escapes controls and passes valid UTF-8" {
    assert(text("dump","\"é\t\r\n\\\"\n") == "[\"é\\t\\r\\n\\\\\"]\n")
}
test "push_json rejects invalid UTF-8 at the offending byte" {
    var b = Bytes.from_str("ok")
    b.push(255)
    assert(utf.invalid_at(b,0,b.len()) == 2)
}
test "lone dash is stdin and dash after double dash is a file" {
    var pos = StrVec.new()
    var paths = StrVec.new()
    var o = argv.defaults()
    assert(parsed("count|-",o,pos,paths) == 0 && o[8] == 0)
    pos.clear()
    assert(parsed("count|--|-",o,pos,paths) == 0 && o[8] == 1)
    assert(paths.get(0) == "-")
}
test "stdin filter processes a final unterminated record" {
    assert(text("filter|v|>|2","v\n1\n3") == "v\n3\n")
}
test "contains empty matches missing fields and blank rows" {
    assert(matches("","contains",""))
    assert(matches("foo","contains",""))
    assert(text("filter|2|contains|","a,b\nx\n\n") == "a,b\nx\n\n")
}
test "one-column select quotes empty records on blank and ragged rows" {
    let data = "a,b\n1\n\n"+str.repeat("x,\n",40)
    assert(text("select|2",data) == "b\n"+str.repeat("\"\"\n",42))
}
test "filter accepts negative and dash-prefixed values" {
    assert(text("filter|x|>|-.5","x\n-1\n0\n") == "x\n0\n")
    assert(text("filter|x|==|-h","x\n-h\n-d\n") == "x\n-h\n")
}
test "filter numeric comparisons preserve i64 and lexical dates" {
    assert(matches("9007199254740993",">","9007199254740992.0"))
    assert(matches("9223372036854775807","<","9223372036854775808.0"))
    assert(!matches("abc",">","1.5"))
    assert(matches("2025-01-01",">","2024-12-31"))
}
test "filter greater and less or equal reject non-numeric cells" {
    assert(matches("-1.5",">=","-1.5"))
    assert(matches("-1.5","<=","-1.5"))
    assert(matches("9007199254740993",">=","9007199254740992"))
    assert(!matches("x","<=","10"))
}
test "to-json preserves duplicates and extras but skips blank lines" {
    assert(text("to-json","a,a,_extra_1\n\nx,y,z,w\n") == "{\"a\":\"x\",\"a_2\":\"y\",\"_extra_1\":\"z\",\"_extra_2\":\"w\"}\n")
}
test "UTF-8 BOM is stripped by default and keep-bom preserves bytes" {
    let data = "﻿a,b\n1,2\n"
    assert(text("select|a",data) == "a\n1\n")
    assert(text("--bom|select|a",data) == "a\n1\n")
    assert(text("--keep-bom|slice",data) == data)
}
test "lenient trailing text and bare quotes are literal bytes" {
    assert(text("slice","a\"b,\"c\"d\n") == "\"a\"\"b\",\"\"\"c\"\"d\"\n")
}
test "select remaps spans and clears missing slots" {
    let wide = str.repeat("x",128)
    let data = "a,b\n"+wide+",1\n,2\n"+wide+",3\n,4\n"
    assert(text("select|b,a,b",data) == "b,a,b\n1,"+wide+",1\n2,,2\n3,"+wide+",3\n4,,4\n")
}
test "select recognizes a quote starting at a SIMD boundary" {
    let wide = str.repeat("x",63)
    assert(text("select|2",wide+",\"a,b\"\n") == "\"a,b\"\n")
}
test "select protects only the leading copy of a repeated comment field" {
    let data = "id,note\n#skip\n1,\"#first\"\n2,\"#two\nlines\"\n3,\"\"\n"
    assert(text("--comment|#|select|note,id,note",data) == "note,id,note\n\"#first\",1,#first\n\"#two\nlines\",2,\"#two\nlines\"\n,3,\n")
}
test "strict custom input quotes do not exempt double quotes in TSV" {
    assert(text("--strict|-q|'|-d|;|to-tsv","a;\"b\"\n\"x;z\"\n") == "a\t\"\"\"b\"\"\"\n\"\"\"x\"\t\"z\"\"\"\n")
}
test "stats excludes headers and nonnumbers and decodes quotes" {
    let expected = "count,sum,min,max,mean,stddev\n2,6.0,2.0,4.0,3.0,1.0\n"
    assert(text("stats|n","id,n\n1,2\n2,\"4.0\"\n3,\n4,NaN\n5\n6,\"a\"\"3\"") == expected)
    assert(text("--no-headers|stats|2","first,2\nnext,4") == expected)
    assert(text("stats|x","x\ninf\nabc") == "count,sum,min,max,mean,stddev\n0,0,,,,\n")
}
test "blank header keeps objects; only no-headers emits arrays" {
    let data = "\n1\n2,3\n"
    assert(text("to-json",data) == "{\"_extra_1\":\"1\"}\n{\"_extra_1\":\"2\",\"_extra_2\":\"3\"}\n")
    assert(text("--no-headers|to-json",data) == "[\"1\"]\n[\"2\",\"3\"]\n")
}
test "stats and filter resolve a single decoded header while select parses lists" {
    let data = "a,b,\"a,b\"\n1,2,3\n4,5,6\n"
    assert(text("filter|a,b|==|3",data) == "a,b,\"a,b\"\n1,2,3\n")
    assert(text("select|a,b",data) == "a,b\n1,2\n4,5\n")
    assert(text("select|\"a,b\"",data) == "\"a,b\"\n3\n6\n")
    assert(text("stats|a,b",data) == "count,sum,min,max,mean,stddev\n2,9.0,3.0,6.0,4.5,1.5\n")
}
test "headers with quotes line breaks tabs backslashes numeric and empty names" {
    assert(text("select|\"100\",\"0\"","0,100\n7,9\n") == "100,0\n9,7\n")
    assert(text("select|\"\",b",",b\n7,9\n") == ",b\n7,9\n")
    assert(text("headers","\"a\nb\",t\tx,c\\d\n") == "1\ta\\nb\n2\tt\\tx\n3\tc\\\\d\n")
    assert(text("headers","\"\"\n7\n") == "1\t\n")
}
test "parse_cmd maps each verb once and rejects other words" {
    let verbs = str.split("count index stats headers select filter slice to-tsv to-json dump"," ")
    for i in 0..verbs.len() { assert(argv.file_slot(verbs.get(i)) > 0) }
    assert(argv.file_slot("COUNT") == 0 && argv.file_slot("") == 0)
}
test "predicate owns its slot and later flags still parse" {
    var pos = StrVec.new()
    var paths = StrVec.new()
    var o = argv.defaults()
    assert(parsed("filter|k|==|-d|-d|;|f.csv",o,pos,paths) == 0)
    assert(pos.get(3) == "-d" && o[0] == 59 && paths.get(0) == "f.csv")
}
test "outputs and stride bind to index" {
    var pos = StrVec.new()
    var paths = StrVec.new()
    var o = argv.defaults()
    assert(parsed("index|-oout.idx|--stride=3|f.csv",o,pos,paths) == 0)
    assert(paths.get(0) == "out.idx" && paths.get(1) == "f.csv" && o[7] == 3)
}
test "options cover start len stdin help and version" {
    var pos = StrVec.new()
    var paths = StrVec.new()
    var o = argv.defaults()
    assert(parsed("--help",o,pos,paths) == 1)
    assert(parsed("slice|--start=0|--len|4|-",o,pos,paths) == 0)
    assert(o[5] == 0 && o[6] == 4 && o[8] == 0)
    pos.clear()
    assert(parsed("-V",o,pos,paths) == 2)
}
test "CRLF normalization at all 64 shifts and bare CR bailout" {
    for i in 0..64 {
        let pad = str.repeat("x",i)
        assert(text("slice",pad+",a\r\nb,c\rd,e\r\n") == pad+",a\nb,c\nd,e\n")
    }
}
test "signed decimal boundaries" {
    assert(filter.integer("0") && filter.integer("+42") && filter.integer("-42"))
    assert(filter.integer("9223372036854775807") && filter.integer("-9223372036854775808"))
    assert(!filter.integer("9223372036854775808") && !filter.integer("-9223372036854775809"))
    assert(!filter.integer("") && !filter.integer("-") && !filter.integer("12x"))
}
test "shifted-anchor Welford stays exact at 2^51" {
    let data = "x\n"+str.repeat("2251799813685248\n",4)+str.repeat("2251799813685249\n",4)
    assert(text("stats|x",data) == "count,sum,min,max,mean,stddev\n8,1.8014398509481988e16,2251799813685248.0,2251799813685249.0,2251799813685248.5,0.5\n")
}
test "stats remains free of NaN on sum and delta overflow" {
    let data = "x\n1e308\n1e308\n-1e308\n-1e308\n"
    let result = text("stats|x",data)
    assert(!str.contains(result,"nan"))
    assert(str.ends_with(result,",1e308\n"))
}
test "custom quotes and comments apply to every command" {
    let flags = "--comment|#|-q|'|-d|;|"
    let raw = "#ignored\na;b\r\n1;'x;y'\n#ignored\n2;'z'"
    assert(text(flags+"headers",raw) == "1\ta\n2\tb\n")
    assert(text(flags+"count",raw) == "2\t2\n")
    assert(text(flags+"filter|b|==|x;y",raw) == "a;b\n1;'x;y'\n")
    assert(text(flags+"select|b",raw) == "b\n'x;y'\nz\n")
    assert(text(flags+"slice|--start|1",raw) == "a;b\n2;z\n")
    assert(text(flags+"to-tsv",raw) == "a\tb\n1\tx;y\n2\tz\n")
    assert(str.ends_with(text(flags+"stats|a",raw),"2,3.0,1.0,2.0,1.5,0.5\n"))
    assert(str.contains(text(flags+"to-json",raw),"\"b\":\"x;y\""))
    assert(str.contains(text(flags+"dump",raw),"[\"1\",\"x;y\"]"))
}
test "select sparse columns on wide ragged records" {
    let data = str.repeat("x,",199)+"last\n1,2,3\n"
    assert(text("--no-headers|select|200,1,200",data) == "last,x,last\n,1,\n")
}
test "resolver handles spaces and quotes in wide indexed headers" {
    let data = str.repeat("x,",257)+" pad ,pad,\"a,b\"\n"+str.repeat("1,",257)+"2,3,4\n"
    assert(text("select| pad ,pad,\"a,b\"",data) == " pad ,pad,\"a,b\"\n2,3,4\n")
}
test "raw CLI file paths do not conflate an invalid byte with replacement character" {
    var pos = StrVec.new()
    var paths = StrVec.new()
    var o = argv.defaults()
    var file = Bytes.from_str("a")
    file.push(255)
    assert(parsed("count|"+file.to_str(),o,pos,paths) == 0)
    assert(utf.display_safe(paths.get(0)) == "a\\xff")
    assert(paths.get(0) != "a�")
}
test "stats scales second moment without overflow or underflow" {
    let h = "count,sum,min,max,mean,stddev\n"
    assert(text("stats|v","v\n0\n1e155\n") == h+"2,1e155,0.0,1e155,5e154,5e154\n")
    assert(text("stats|v","v\n0\n1e-200\n") == h+"2,1e-200,0.0,1e-200,5e-201,5e-201\n")
    assert(text("stats|v","v\n0\n1e308\n") == h+"2,1e308,0.0,1e308,5e307,5e307\n")
    assert(text("stats|v","v\n0\n1e-308\n") == h+"2,1e-308,0.0,1e-308,5e-309,5e-309\n")
    assert(text("stats|v","v\n1e308\n1.5e308\n") == h+"2,inf,1e308,1.5e308,1.25e308,2.5e307\n")
    assert(text("stats|v","v\n-1e308\n1e308\n") == h+"2,0.0,-1e308,1e308,0.0,1e308\n")
}
