use std.str
use std.fs
use std.sys
use lines
use align
use options
use read
use title
use spec
use patch
use directory

fn parse(args:str,mut o:Vec[i64],mut names:StrVec,mut files:StrVec) {
    let words=str.split(args," ")
    options.parse_raw_words(words,mut o,mut names,mut files)
}
fn capture(mut a:Bytes,mut b:Bytes,args:str,mut out:Bytes) -> i64 with fs.Read {
    var o=Vec[i64].new(); var names=StrVec.new(); var files=StrVec.new()
    parse(args+" a b",mut o,mut names,mut files)
    read.loaded(mut out,mut a,mut b,"a","b",names,o,false)
}
fn rendered(x:str,y:str,args:str) -> str with fs.Read {
    var a=Bytes.from_str(x); var b=Bytes.from_str(y); var out=Bytes.new()
    capture(mut a,mut b,args,mut out)
    out.slice_str(0,out.len())
}
fn apply(base:str,d:str) -> i64 {
    var out=Bytes.new()
    patch.apply_unified(mut out,Bytes.from_str(base),Bytes.from_str(d))
}
test "attached context, flags, color and labels" {
    var o=Vec[i64].new(); var names=StrVec.new(); var files=StrVec.new()
    parse("-u -U5 --label old --label new -q -a --color=always a.txt b.txt",mut o,mut names,mut files)
    assert(o[1]==5 && o[117]==1 && o[155]==1 && o[113]==1 && o[97]==1)
    assert(names.get(2)=="old" && names.get(3)=="new" && files.get(0)=="a.txt")
}
test "normal and clustered ignores" {
    var o=Vec[i64].new(); var names=StrVec.new(); var files=StrVec.new()
    parse("-iwbB --normal a b",mut o,mut names,mut files)
    assert(o[0]==0 && o[105]==1 && o[3]==3 && o[66]==1)
}
test "literal dash-prefixed filenames" {
    var o=Vec[i64].new(); var names=StrVec.new(); var files=StrVec.new()
    parse("-U 2 -- -left.txt --right.txt",mut o,mut names,mut files)
    assert(o[1]==2 && files.get(0)=="-left.txt" && files.get(1)=="--right.txt")
}
test "header-shaped edit stays red and green" {
    var esc=Bytes.new(); esc.push(27); let z=esc.slice_str(0,1)
    let got=rendered("  same\n-- old","  same\n++ new","-u -La -Lb --color=always")
    assert(str.contains(got,z+"[31m--- old"+z+"[0m\n\\ No newline at end of file\n"))
    assert(str.contains(got,z+"[32m+++ new"+z+"[0m\n"))
}
test "normal default and zero-context ranges" {
    assert(rendered("a\n","b\n","--")=="1c1\n< a\n---\n> b\n")
    assert(rendered("a\nb\n","x\nb\n","-C0 -LO -LN")=="*** O\n--- N\n***************\n*** 1 ****\n! a\n--- 1 ----\n! x\n")
}
test "reverse ed escapes dot and RCS preserves incomplete last row" {
    assert(rendered("a\nb\nc\n","x\nb\n.\ntail\n","-e")=="3c\n..\n.\ns/.//\na\ntail\n.\n1c\nx\n.\n")
    assert(rendered("a\nb\nc\n","x\nb\ny","-n")=="d1 1\na1 1\nx\nd3 1\na3 1\ny")
}
test "apply_quiet distinguishes all four outcomes" {
    let p="--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+B\n"
    var out=Bytes.new()
    assert(patch.apply_unified(mut out,Bytes.from_str("a\nb\n"),Bytes.from_str(p))==0)
    assert(out.slice_str(0,out.len())=="a\nB\n")
    assert(apply("x\ny\n",p)==1 && apply("a\n","not a patch at all\n")==2)
    assert(apply("a\n","@@ -1 +1\n-a\n+b\n")==2 && apply("a\nb\n",p+p)==3)
}
test "binary notices, brief and text" {
    var a=Bytes.zeroed(4); var b=Bytes.zeroed(4); a[2]=2; b[2]=3; a[3]=255; b[3]=255
    var out=Bytes.new(); var q=Bytes.new(); var raw=Bytes.new()
    assert(capture(mut a,mut b,"--normal",mut out)==1 && out.slice_str(0,out.len())=="Binary files a and b differ\n")
    assert(capture(mut a,mut b,"-q",mut q)==1 && q.slice_str(0,q.len())=="Files a and b differ\n")
    assert(capture(mut a,mut b,"-a",mut raw)==1 && raw.slice_eq(6,4,a,0))
}
test "empty labels are present" {
    assert(rendered("","x\n","-u --label= --label=")=="--- \n+++ \n@@ -0,0 +1 @@\n+x\n")
}
test "normalized alignment prints original bytes" {
    assert(rendered("A\nX\n","a\nY\n","-ui -La -Lb")=="--- a\n+++ b\n@@ -1,2 +1,2 @@\n A\n-X\n+Y\n")
    assert(rendered("a b\n","a\tb\n","-w")=="")
    assert(rendered("a \n","a\n","-b")=="" && rendered("A\n"," A\n","-b")!="")
    assert(rendered("a\n\nb\n","a\nb\n","-B")=="")
    assert(rendered("a\n\nb\n","a\nx\nb\n","-B")=="2c2\n< \n---\n> x\n")
    assert(rendered("a","a\n","-b")=="" && rendered("a","a\n","-i")!="")
    assert(rendered("a\n","x\na\n","--normal")=="0a1\n> x\n")
}
test "stat ignores only wholly blank changes" {
    let a="top\n\nhere\nold\nkeep\nend\n"; let b="top\nhere\nnew\nkeep\n\nend\n"
    assert(rendered(a,b,"-B --stat")=="a -> b: +1 -1 (5 unchanged)\n")
    assert(rendered(a,b,"--stat")=="a -> b: +2 -2 (4 unchanged)\n")
    assert(rendered("a\n \t\nb\n","a\nb\n","-bB --stat")=="a -> b: +0 -0 (3 unchanged)\n")
}
test "recursive comparison merges sorted names and missing files" {
    let root="cache/unit-tree"
    assert(!fs.exists(root))
    let x=root+"/a"; let y=root+"/b"
    assert(fs.mkdir_all(x+"/sub") && fs.mkdir_all(y+"/sub"))
    assert(fs.write_text(x+"/sub/z","old\n") && fs.write_text(y+"/sub/z","new\n"))
    assert(fs.write_text(x+"/first","gone\n") && fs.write_text(y+"/z","new\n"))
    var o=Vec[i64].new(); var names=StrVec.new(); var files=StrVec.new(); var out=Bytes.new()
    parse("-rN -L A -L B a b",mut o,mut names,mut files)
    let status=directory.diff_run(mut out,x,y,names,o)
    assert(fs.remove_all(root))
    assert(status==1 && out.slice_str(0,out.len())=="diff -rN -L A -L B A B\n1d0\n< gone\ndiff -rN -L A -L B A B\n1c1\n< old\n---\n> new\ndiff -rN -L A -L B A B\n0a1\n> new\n")
}
test "apply rejects EOF append on unterminated base and check documents exits" {
    assert(str.contains(spec.usage(),"exit 0, 1, or 2"))
    assert(apply("a","--- a\n+++ b\n@@ -1,0 +2 @@\n+b\n")==2)
}
test "columns clip, preserve tabs and mark mismatched terminators" {
    assert(rendered("a\nabcdefghij\n\n","a\nABCDEFGHIJ\n\n","-yW20")=="a\ta\nabcde |\tABCDE\n\n")
    assert(rendered("x\n","y","-yW20")=="x     /\ty\n")
    assert(rendered("x","y\n","-yW20")=="x     \\\ty\n")
    assert(rendered("abcdefg\tX\n","abcdefg\tY\n","-ytW20")=="abcdefg  |  abcdefg \n")
    assert(rendered("abc\n","abc\n","-yW20 --left-column")=="abc   (\n")
}
test "raw label byte and POSIX quoting" {
    var b=Bytes.new(); b.push(255); let label=b.slice_str(0,1)
    assert(title.quote(label,true)==label && title.quote(label,false)=="\"\\377\"")
    assert(title.quote("a\\b",false)=="\"a\\\\b\"")
}
test "color respects NO_COLOR and FORCE_COLOR" {
    sys.set_env("NO_COLOR","1"); sys.set_env("FORCE_COLOR","1")
    assert(!options.auto_color(true)); sys.unset_env("NO_COLOR")
    assert(options.auto_color(false)); sys.unset_env("FORCE_COLOR")
}
test "brief unequal length past probe" {
    var b=Bytes.new(); for k in 0..8192 { b.push(10) }
    let x=b.slice_str(0,b.len())
    assert(rendered(x,x+"\n","-qi")=="Files a and b differ\n")
    assert(rendered(x+"\n",x,"-qi")=="Files a and b differ\n")
}
test "CRLF preparation and whitespace helpers" {
    assert(rendered("a\r\nb\r","a\nb\r","--strip-trailing-cr")=="")
    assert(lines.white(11) && !lines.white(10) && lines.white(13))
}
test "context sets the last legal alignment of trailing blanks" {
    let a="x\n\nA\n\n"; let b="x\n\n\nA\n\n\n"
    assert(rendered(a,b,"-U0 -LA -LB")=="--- A\n+++ B\n@@ -2,0 +3 @@\n+\n@@ -3,0 +5 @@\n+\n")
    assert(rendered(a,b,"-U1 -LA -LB")=="--- A\n+++ B\n@@ -2,3 +2,5 @@\n \n+\n A\n \n+\n")
}
test "frequent singleton is noise except in minimal mode" {
    let a="x\nx\nx\na\ny\ny\ny\n"; let b="a\na\na\na\na\na\na\na\n"
    assert(str.contains(rendered(a,b,"--stat"),"0 unchanged"))
    assert(str.contains(rendered(a,b,"--stat -d"),"1 unchanged"))
}
test "suppressed empty context round trips" {
    let a="a\n\nb\n"; let b="a\n\nc\n"
    let d=rendered(a,b,"-u -La -Lb --suppress-blank-empty")
    assert(apply(a,d)==0 && apply("a\nx\nb\n",d)==1)
}
test "base scanner crosses byte 64 and checks missing newline" {
    var base=Bytes.new()
    for i in 0..20 { base.push_str("0123456789abcd\n") }; base.push_str("last_no_newline")
    let v=lines.split_starts(base)
    assert(v[4]==60 && v[21]==base.len())
    assert(apply(base.slice_str(0,base.len()),"@@ -21 +21 @@\n-last_no_newline\n+x\n")==1)
}
test "unterminated line ending at byte 64" {
    let base=Bytes.from_str("a\nb\nc\nxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx")
    let v=lines.split_starts(base)
    assert(v.len()==5 && v[4]==64)
}
test "large identical file and late mismatch beyond 128 KiB" {
    let s=str.repeat("same line padding across 128 KiB streaming chunk boundary 0123456789\n",2000)
    assert(str.len(s)>131072 && rendered(s,s,"-q")=="")
    assert(rendered(s,s+"end\n","--normal")=="2000a2001\n> end\n")
}
test "report identical and stat on large inputs" {
    let a=str.repeat("row\n",40000)
    assert(rendered(a,a,"-qs")=="Files a and b are identical\n")
    assert(rendered(a,a+"b\n","--stat")=="a -> b: +1 -0 (40000 unchanged)\n")
}
fn rows(mut b:Bytes,l:i64,r:i64) {
    for k in l..r { b.push_str("unique_row_"+str.from_i64(k)+"_payload\n") }
}
fn round_trip(mut a:Bytes,mut b:Bytes,args:str) with fs.Read {
    var d=Bytes.new(); var result=Bytes.new()
    assert(capture(mut a,mut b,args,mut d)==1)
    assert(patch.apply_unified(mut result,a,d)==0)
    assert(result.len()==b.len() && result.slice_eq(0,result.len(),b,0))
}
test "Patience keeps unmoved rows on a 400 line block move" {
    var a=Bytes.new(); var b=Bytes.new(); var out=Bytes.new()
    rows(mut a,0,5000); rows(mut b,0,1000); rows(mut b,1400,3800); rows(mut b,1000,1400); rows(mut b,3800,5000)
    assert(capture(mut a,mut b,"--stat",mut out)==1)
    assert(out.slice_str(0,out.len())=="a -> b: +400 -400 (4600 unchanged)\n")
    round_trip(mut a,mut b,"-u -La -Lb")
}
test "histogram sub-box with no unique rows" {
    var a=Bytes.new(); var b=Bytes.new()
    rows(mut a,0,300); rows(mut a,0,300)
    rows(mut b,0,100); rows(mut b,160,300); rows(mut b,100,160); rows(mut b,0,300)
    round_trip(mut a,mut b,"-u -La -Lb")
}
test "sync_range with scattered edits and missing newline beyond 4096 lines" {
    var a=Bytes.new(); var b=Bytes.new()
    for i in 0..4500 {
        let text="line_"+str.from_i64(i)+"_content_data"
        a.push_str(text); if i!=4499 { a.push(10) }
        if i==100 || i==2200 || i==4300 { b.push_str("edited\nextra\n") }
        else if i!=1500 { b.push_str(text); b.push(10) }
    }
    round_trip(mut a,mut b,"-u -La -Lb")
}
test "trailing context before repeated suffix" {
    var a=Bytes.new(); var b=Bytes.new()
    rows(mut a,0,1600); rows(mut b,0,1600); a.push_str("old\n"); b.push_str("new\n")
    rows(mut a,1601,1650); rows(mut b,1601,1650)
    a.push_str(str.repeat("rep\n",200)); b.push_str(str.repeat("rep\n",227))
    rows(mut a,0,200); rows(mut b,0,200)
    round_trip(mut a,mut b,"-u -La -Lb"); round_trip(mut a,mut b,"-ud -La -Lb")
}
fn document(mut seed:i64,n:i64) -> Bytes {
    var b=Bytes.new()
    for k in 0..n { seed=(seed*48271)%2147483647; b.push(97+seed%3); b.push(10) }
    b
}
fn lcs_length(a:Bytes,b:Bytes) -> i64 {
    var row=Vec[i64].new()
    for j in 0..(b.len()/2+1) { row.push(0) }
    for i in 0..(a.len()/2) {
        var prev=0
        for j in 0..(b.len()/2) {
            let old=row[j+1]
            if a[i*2]==b[j*2] { row[j+1]=prev+1 } else if row[j]>old { row[j+1]=row[j] }
            prev=old
        }
    }
    row[b.len()/2]
}
test "minimal crossings match independent LCS on skewed rectangles and duplicates" {
    var seed=43579
    for k in 0..160 {
        let a=document(mut seed,seed%47+1); let b=document(mut seed,seed%53+1)
        var o=Vec[i64].new(); var names=StrVec.new(); var files=StrVec.new()
        parse("-d -U"+str.from_i64(k%8)+" a b",mut o,mut names,mut files)
        let e=align.compare(a,b,lines.split_starts(a),lines.split_starts(b),o)
        var same=a.len()/2
        for j in 0..(e.len()/5) { same-=e[5*j+1]-e[5*j] }
        assert(same==lcs_length(a,b))
    }
}
