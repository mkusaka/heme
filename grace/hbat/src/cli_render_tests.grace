use std.str
use theme
use detect
use options
use render
use colors
use chrome
use scan

fn config(flags: str) -> Vec[i64] {
    var c: Vec[i64]=Vec.zeroed(32)
    var files=StrVec.new(); var names=StrVec.new(); var page=StrVec.new()
    var ranges: Vec[i64]=Vec.new(); var hl: Vec[i64]=Vec.new()
    let words=str.split("hbat "+flags," ")
    options.parse_cli_args(words,mut c,mut files,mut names,mut ranges,mut hl,mut page)
    c
}
fn rendered(flags: str,text: str) -> str with fs.Write {
    var c: Vec[i64]=Vec.zeroed(32)
    var files=StrVec.new(); var names=StrVec.new(); var page=StrVec.new()
    var ranges: Vec[i64]=Vec.new(); var hl: Vec[i64]=Vec.new()
    let words=str.split("hbat --color=never "+flags," ")
    options.parse_cli_args(words,mut c,mut files,mut names,mut ranges,mut hl,mut page)
    var s=StrVec.new(); var ids: Vec[i64]=Vec.new()
    colors.bake_theme_sgr(c,mut s,mut ids)
    var out=Bytes.new()
    let marks: Vec[i64]=Vec.new()
    render.render_bytes(mut out,Bytes.from_str(text),"test.txt",false,mut c,ranges,hl,s,ids,marks)
    out.to_str()
}
test "-p counts once and -pp counts twice, disabling paging" {
    let a=config("-p"); let b=config("-pp")
    assert(a[2]==1 && a[3]==0 && a[18]==0)
    assert(b[2]==2 && b[3]==0 && b[18]==2)
}
test "-n cancels an earlier plain count and restores paging" {
    let a=config("--paging=always -ppn")
    assert(a[2]==0 && a[3]==1 && a[18]==1)
    assert(config("-ppnp")[2]==1)
    assert(config("-ppn")[18]==0)
}
test "--style cannot replace the style forced by -n or -p" {
    assert(config("-n --style=full")[3]==1)
    assert(config("-p --style=numbers")[3]==0)
}
test "full and plain replace all components" {
    assert(config("--style=full")[3]==95)
    assert(config("--style=plain")[3]==0)
}
test "numbers,grid starts from plain" { assert(config("--style=numbers,grid")[3]==5) }
test "header is an alias for header-filename only" {
    assert(config("--style=header")[3]==8)
    assert(config("--style=default,+header")[3]==79)
    assert(config("--style=full,-header")[3]==87)
    assert(config("--style=header-filesize")[3]==16)
}
test "style resets, removes and adds in order" { assert(config("--style=default,-grid,+header-filesize")[3]==91) }
test "bundled short flags parse left to right" {
    let np=config("-np"); let na=config("-nA"); let sa=config("-sA")
    assert(np[2]==1 && np[3]==0)
    assert(na[3]==1 && na[4]==1)
    assert(sa[22]==1 && sa[4]==1)
    assert(config("-lrs")[14]==1)
}
test "display flags, notation, tabs, wrap and terminal width" {
    let a=config("-A --nonprintable-notation=caret --tabs=4 --wrap=character")
    assert(a[4]==1 && a[5]==1 && a[9]==4 && a[10]==1)
    assert(config("--nonprintable-notation=unicode")[5]==0)
    assert(config("-S")[10]==2)
    assert(config("--terminal-width=60")[12]==60)
    assert(config("--terminal-width=-10")[12]==70)
    assert(config("--terminal-width=+5")[12]==85)
}
test "ranges: absolute, open, relative, and repeated" {
    var r: Vec[i64]=Vec.new()
    options.parse_range_str("2:5",mut r); options.parse_range_str(":10",mut r)
    options.parse_range_str("5:",mut r); options.parse_range_str("10:+5",mut r)
    options.parse_range_str("3:+0",mut r); options.parse_range_str("3",mut r)
    assert(r.len()==12 && r[0]==2 && r[1]==5 && r[2]==1 && r[3]==10)
    assert(r[4]==5 && r[5]==0 && r[6]==10 && r[7]==15 && r[8]==3 && r[9]==3)
    assert(r[10]==3 && r[11]==3)
    assert(rendered("-r1:2 -r7:9","a\nb\nc\nd\ne\nf\ng\nh\ni")=="a\nb\ng\nh\ni")
}
test "-n prints numbers only, plain prints bare text" {
    assert(rendered("-n","a\nb")=="   1 a\n   2 b\n")
    assert(rendered("-p","a\nb")=="a\nb")
}
test "two ranges with a gap show a snip and snip can be disabled" {
    assert(str.contains(rendered("--style=snip --decorations=always -r1 -r3","a\nb\nc\n"),"8<"))
    assert(rendered("--style=plain --decorations=always -r1 -r3","a\nb\nc\n")=="a\nc\n")
}
test "full style draws a frame, File and Size" {
    let s=rendered("--style=full --decorations=always --terminal-width=20","hi\n")
    assert(s=="─────┬──────────────\n     │ File: test.txt\n     │ Size: 3 B\n─────┼──────────────\n   1 │ hi\n─────┴──────────────\n")
}
test "decorated CRLF trims CR; plain preserves it" {
    assert(rendered("-n","x\r\n")=="   1 x\n")
    assert(rendered("-p","x\r\n")=="x\r\n")
}
test "squeeze blank lines up to the limit" {
    assert(rendered("-s","a\n\n\n\nb")=="a\n\nb")
    assert(rendered("-s --squeeze-limit=2","a\n\n\n\nb")=="a\n\n\nb")
}
test "wrap blanks the continuation panel" {
    assert(rendered("-n --wrap=character --terminal-width=12","abcdefgh")=="   1 abcdefg\n     h\n")
}
test "tab stops expand at the configured width" {
    assert(rendered("--tabs=4","ab\tx\ty")=="ab  x   y")
}
test "-A shows unicode pictures including NUL" {
    let b=Bytes.zeroed(1); var out=Bytes.new()
    var c=config("-A --color=never"); var s=StrVec.new(); var ids: Vec[i64]=Vec.new()
    colors.bake_theme_sgr(c,mut s,mut ids)
    let r: Vec[i64]=Vec.new()
    render.render_bytes(mut out,b,"",true,mut c,r,r,s,ids,r)
    assert(out.to_str()=="␀")
    assert(rendered("-A"," \t\r\n")=="·├─┤␍␊\n")
}
test "empty files only show a tag with a header" {
    assert(rendered("-n","")=="")
    assert(rendered("--style=header --decorations=always","")=="File: test.txt   <EMPTY>\n")
}
test "binary probe covers 8192 bytes and UTF-16 BOM" {
    var b=Bytes.zeroed(9000); b.fill(97)
    b[8192]=0; b[8999]=0; assert(!chrome.is_binary_chunk(b))
    b[8191]=0; assert(chrome.is_binary_chunk(b))
    b[8191]=97; b[0]=0; assert(chrome.is_binary_chunk(b))
    b[0]=255; b[1]=254; assert(chrome.is_binary_chunk(b))
    b[0]=254; b[1]=255; assert(chrome.is_binary_chunk(b))
    assert(!chrome.is_binary_chunk(Bytes.new()))
    assert(!chrome.is_binary_chunk(Bytes.from_str("hello, world\n")))
}
test "malformed UTF-8 cannot splice into a C1 control" {
    let s="\xc2\x1b[0m\x9b2J|\xc2\xc2\x9b0m\x1bc\x9d52"
    let clean=rendered("--strip-ansi=always",s)
    assert(clean=="�\x9b2J|�\x9d52")
    assert(rendered("--strip-ansi=always",clean)==clean)
}
test "C1 strings have the same boundaries when stripping or retaining tab stops" {
    let ctrl="\xc2\x90q\xc2\x9c\xc2\x98sos\xc2\x9c\xc2\x9epm\xc2\x9c\xc2\x9fapc\xc2\x9c\xc2\x9b31m\xc2\x9dosc\xc2\x9c"
    assert(rendered("--strip-ansi=always","Д"+ctrl+"界 🚀")=="Д界 🚀")
    assert(rendered("--strip-ansi=never --tabs=4","ab"+ctrl+"\tx\n")=="ab"+ctrl+"  x\n")
}
