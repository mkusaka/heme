// pkg/csv/csv_tests.blood, adapted to the contiguous reader and span writer.
use std.str
use argv
use csv
use count

fn rewrite(data: str,n: i64,delim: i64) -> str {
    var b = Bytes.from_str(data)
    var o = argv.defaults()
    o[0] = delim
    var sp: Vec[i64] = Vec.new()
    var cols: Vec[i64] = Vec.new()
    var out = Bytes.new()
    var i = 0
    var line = 1
    var rows = 0
    let fast = count.plain_lf(b,0,o)
    if fast >= 0 { assert(fast == n) }
    while csv.scan_row(b,mut i,mut line,o,sp,"") {
        csv.write_row_for(out,b,sp,cols,o,false)
        rows += 1
    }
    assert(rows == n)
    out.to_str()
}
test "Options defaults match RFC4180 and tsv" {
    let o = argv.defaults()
    assert(o[0] == 44 && o[1] == 34 && o[3] == 16777216 && o[11] == 0)
    assert(rewrite("a\tb\n",1,9) == "a\tb\n")
}
test "bom_len detects only complete UTF-8 BOM prefixes" {
    var b = Bytes.new()
    let o = argv.defaults()
    assert(csv.bom_start(o,b) == 0)
    b.push(239); assert(csv.bom_start(o,b) == 0)
    b.push(187); assert(csv.bom_start(o,b) == 0)
    b.push(190); assert(csv.bom_start(o,b) == 0)
    b[2] = 191
    assert(csv.bom_start(o,b) == 3)
    b.push_str("\"a\",b")
    var sp: Vec[i64] = Vec.new()
    var p = csv.bom_start(o,b)
    var line = 1
    assert(csv.scan_row(b,mut p,mut line,o,sp,""))
    assert(sp.len() == 8 && sp[0] == 4)
}
test "writer quoting dialect and boundary lengths" {
    let data = "plain,\"a,b\",\"say \"\"hi\"\"\",\"two\nlines\"\n"
    assert(rewrite(data,1,44) == data)
    for i in 0..140 {
        let raw = str.repeat("a",i)
        assert(rewrite(raw+",b",1,44) == raw+",b\n")
        assert(rewrite("\""+raw+",\"",1,44) == "\""+raw+",\"\n")
    }
}
test "writer round trips and stays idempotent on seeded rows" {
    var seed = 127
    for i in 0..100 {
        var b = Bytes.new()
        b.push(34)
        for j in 0..i {
            seed = (seed*48271)%2147483647
            let c = 1+seed%126
            b.push(c)
            if c == 34 { b.push(c) }
        }
        b.push(34); b.push(10)
        let canonical = rewrite(b.to_str(),1,44)
        assert(rewrite(canonical,1,44) == canonical)
    }
}
test "collapsed paired quotes from tiny to over 16 KiB fields" {
    for i in 0..16 {
        let field = "\""+str.repeat("\"\"",1 << i)+"\"\n"
        assert(rewrite(field,1,44) == field)
    }
}
test "quote runs closing seams and exact caps across blocks" {
    var o = argv.defaults()
    var sp: Vec[i64] = Vec.new()
    for i in 0..130 {
        var p = 0
        var line = 1
        let raw = str.repeat("x",i)
        var data = Bytes.from_str("\""+raw+"\"\"\r\ny\",a\r\n")
        o[3] = i+5
        assert(csv.scan_row(data,mut p,mut line,o,sp,""))
        assert(sp.len() == 8 && sp[1]-sp[0] == i+4 && line == 3 && p == data.len())
    }
}
test "wide huge-cap CRLF straddling input" {
    let wide = str.repeat("x,",1024)+str.repeat("y",65536)
    assert(rewrite(wide+"\r\n"+wide,2,44) == wide+"\n"+wide+"\n")
}
test "format quoting rewrite and row count match RFC4180 and TSV tables" {
    assert(rewrite("",0,44) == "")
    assert(rewrite("\n",1,44) == "\n")
    assert(rewrite("\r\n",1,44) == "\n")
    assert(rewrite("a,b,c\n",1,44) == "a,b,c\n")
    assert(rewrite("a,b,\n",1,44) == "a,b,\n")
    assert(rewrite(",,\n",1,44) == ",,\n")
    assert(rewrite(",\n",1,44) == ",\n")
    assert(rewrite("a,b\r\nc,d\r\n",2,44) == "a,b\nc,d\n")
    assert(rewrite("a\rb\r",2,44) == "a\nb\n")
    assert(rewrite("a\r\nb",2,44) == "a\nb\n")
    assert(rewrite("\"a,b\",c\n",1,44) == "\"a,b\",c\n")
    assert(rewrite("\"a\nb\",c\n",1,44) == "\"a\nb\",c\n")
    assert(rewrite("\"a\r\nb\",c\n",1,44) == "\"a\r\nb\",c\n")
    assert(rewrite("\"a\nb\",c\nd,e\n",2,44) == "\"a\nb\",c\nd,e\n")
    assert(rewrite("\"a\"\"b\",c\n",1,44) == "\"a\"\"b\",c\n")
    assert(rewrite("\"\"\"\"",1,44) == "\"\"\"\"\n")
    assert(rewrite("\"\"\n",1,44) == "\"\"\n")
    assert(rewrite("\"\"",1,44) == "\"\"\n")
    assert(rewrite("\n\"\"\n\n\"\"\r\n",4,44) == "\n\"\"\n\n\"\"\n")
    assert(rewrite("a\"b\n",1,44) == "\"a\"\"b\"\n")
    let punctuation = "1,hello,\"a,b\",\"say \"\"hi\"\"\",\"x\ny\"\n2,,,\"\"\"\",\n"
    assert(rewrite(punctuation,2,44) == punctuation)
    assert(rewrite("a,b",1,44) == "a,b\n")
    assert(rewrite("a,b\nc",2,44) == "a,b\nc\n")
    assert(rewrite("a,b,,d,",1,44) == "a,b,,d,\n")
    assert(rewrite("\",head\",mid,\"tail,\"",1,44) == "\",head\",mid,\"tail,\"\n")
    assert(rewrite("\"a\"\"b,c\"",1,44) == "\"a\"\"b,c\"\n")
    assert(rewrite("\n\n\n",3,44) == "\n\n\n")
    assert(rewrite("a\tb\nc\td\n",2,9) == "a\tb\nc\td\n")
    assert(rewrite("\"a\tb\"\tc\n",1,9) == "\"a\tb\"\tc\n")
    assert(rewrite("a\nb\nc",3,44) == "a\nb\nc\n")
    assert(rewrite("a\r\n\r\nb",3,44) == "a\n\nb\n")
    assert(rewrite("\"a\r\nb\"\n\n",2,44) == "\"a\r\nb\"\n\n")
}
