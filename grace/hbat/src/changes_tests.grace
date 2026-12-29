use changes
use colors
use render
use std.str

fn parse(text: str) -> Vec[i64] {
    var m: Vec[i64]=Vec.new()
    changes.parse_git_changes(text,mut m)
    m
}
test "additions and a deletion above line one" {
    let a=parse("@@ -0,0 +1,3 @@\n+a\n+b\n+c\n")
    assert(a.len()==4 && a[0]==0 && a[1]==1 && a[2]==1 && a[3]==1)
    let d=parse("@@ -1,2 +0,0 @@\n-a\n-b\n")
    assert(d.len()==2 && d[1]==4)
}
test "deletion below, replacements and several hunks" {
    let d=parse("@@ -7,1 +6,0 @@\n-x\n")
    assert(d.len()==7 && d[6]==3)
    let m=parse("@@ -1 +1 @@\n-a\n+b\n@@ -10,1 +12,2 @@\n-x\n+y\n+z\n")
    assert(m.len()==14 && m[1]==2 && m[2]==0 && m[12]==2 && m[13]==2)
}
test "count-less addition at EOF" {
    let m=parse("@@ -12,0 +12 @@\n+newline-added\n\\ No newline at end of file\n")
    assert(m.len()==13 && m[0]==0 && m[12]==1)
    let a=parse("@@ -12,0 +12,2 @@\n+\n+newline-added\n")
    assert(a.len()==14 && a[12]==1 && a[13]==1)
}
test "ignore malformed and combined hunks" {
    assert(parse("@@@ -1,2 -1,2 +1,2 @@@\n@@ -x +1 @@\nnot a diff\n").len()==0)
}
test "discard previous hunks on overflow" {
    let first="@@ -1 +1 @@\n-a\n+b\n"
    assert(parse(first+"@@ -2 +4194305 @@\n").len()==0)
    assert(parse(first+"@@ -2 +4194304,2 @@\n").len()==0)
    assert(parse(first+"@@ -2 +2,18446744073709551616 @@\n").len()==0)
    assert(parse(first+"@@ -18446744073709551616 +2 @@\n").len()==0)
    assert(parse(first+"@@ -x +2 @@\n").len()==2)
}
test "validate bounds and closing markers" {
    assert(parse("@@ -1 +18446744073709551615,0 @@\n").len()==0)
    assert(parse("@@ -1 +2,18446744073709551615 @@\n").len()==0)
    assert(parse("@@ -1 +2 @@garbage\n").len()==0)
    assert(parse("@@ -1 +2,1\n").len()==0)
    assert(parse("@@ -1 +2 @@ function\n").len()==3)
    assert(parse("@@ -1 +2,1 @@\r\n").len()==3)
}
test "diff context merges and clamps at EOF" {
    let m=parse("@@ -3,2 +3,2 @@\n-a\n+b\n@@ -6 +5,0 @@\n-x\n@@ -12,0 +12,2 @@\n+\n+newline-added\n")
    var r: Vec[i64]=Vec.new()
    changes.diff_ranges(m,1,12,mut r)
    assert(r.len()==4 && r[0]==2 && r[1]==6 && r[2]==11 && r[3]==12)
    r.clear()
    changes.diff_ranges(m,2,12,mut r)
    assert(r.len()==4 && r[0]==1 && r[1]==7 && r[2]==10 && r[3]==12)
    r.clear()
    changes.diff_ranges(m,9223372036854775807,12,mut r)
    assert(r.len()==2 && r[0]==1 && r[1]==12)
}
fn frame(m: Vec[i64],ctx: i64,style: i64,limit: i64) -> str with fs.Write {
    var c: Vec[i64]=Vec.zeroed(32)
    c[20]=1; c[21]=ctx; c[12]=40; c[3]=style
    if style!=0 { c[7]=1 }
    var r: Vec[i64]=Vec.new()
    if limit!=0 { r.push(1); r.push(limit) }
    let hl: Vec[i64]=Vec.new()
    var s=StrVec.new(); var ids: Vec[i64]=Vec.new()
    colors.bake_theme_sgr(c,mut s,mut ids)
    var out=Bytes.new()
    render.render_bytes(mut out,Bytes.from_str("first\nbefore\nchanged\nafter\nlast\n"),"file.txt",false,mut c,r,hl,s,ids,m)
    out.to_str()
}
test "diff suppresses empty frames and shows marks or context" {
    let m=parse("@@ -3 +3 @@\n")
    assert(frame(parse(""),0,79,0)=="")
    let full=frame(m,0,79,0)
    assert(str.contains(full,"file.txt") && str.contains(full,"~ │ changed") && !str.contains(full,"before"))
    assert(frame(m,0,0,0)=="changed\n")
    assert(frame(m,1,0,0)=="before\nchanged\nafter\n")
}
test "explicit ranges intersect the diff" {
    let m=parse("@@ -3 +3 @@\n")
    assert(frame(m,1,0,2)=="before\n")
    assert(frame(m,0,79,2)=="")
}
