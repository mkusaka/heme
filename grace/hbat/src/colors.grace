use std.sys
use std.str
use theme
fn truecolor(s: str) -> bool { str.contains(s,"truecolor") || str.contains(s,"24bit") }
fn detect_color_depth(tty: bool) -> i64 {
    let term=sys.env("TERM")
    if truecolor(sys.env("COLORTERM")) { return 24 }
    if term=="dumb" { return 16 }
    if truecolor(term) { return 24 }
    if str.contains(term,"256color") || (!tty && term=="") { return 256 }
    24
}
fn ansi16_fg(r: i64,g: i64,b: i64) -> i64 {
    var best=0; var dist=999999
    for i in 0..16 {
        let val=if i<8 { 128 } else { 255 }
        let gray=if i==7 { 192 } else if i==8 { 128 } else { -1 }
        let dr=r-(if gray>=0 { gray } else { val*(i & 1) })
        let dg=g-(if gray>=0 { gray } else { val*((i>>1) & 1) })
        let db=b-(if gray>=0 { gray } else { val*((i>>2) & 1) })
        let d=dr*dr+dg*dg+db*db
        if d<dist { best=i; dist=d }
    }
    if best<8 { 30+best } else { 82+best }
}
fn params(a: Vec[i64],p: i64,d: i64,bg: bool) -> str {
    let add=if bg { 10 } else { 0 }
    if d==0 { return str.from_i64(a[p+3]+add) }
    if d==16 { return str.from_i64(ansi16_fg(a[p],a[p+1],a[p+2])+add) }
    let base=if bg { "48;" } else { "38;" }
    if d==24 { return base+"2;"+str.from_i64(a[p])+";"+str.from_i64(a[p+1])+";"+str.from_i64(a[p+2]) }
    base+"5;"+str.from_i64(a[p+3])
}
fn attrs(flags: i64) -> str {
    var s=StringBuilder.new()
    if (flags & 1)!=0 { s.push_str("1;") }
    if (flags & 2)!=0 { s.push_str("3;") }
    if (flags & 4)!=0 { s.push_str("4;") }
    s.finish()
}
// Normal and highlighted tokens, gutter, header label/value, size, background, reset.
pub fn bake_theme_sgr(c: Vec[i64],mut sgr: StrVec,mut ids: Vec[i64]) {
    if c[6]!=1 { for i in 0..53 { sgr.push("") }; return }
    let values=str.split(theme.palette(c[15]),",")
    var a: Vec[i64]=Vec.new()
    for i in 0..values.len() { a.push(str.parse_i64_or(values.get(i),0)) }
    let d=if c[15]==10 { 0 } else { detect_color_depth(c[0]==1) }
    let bg=if d==0 { "4" } else { params(a,110,d,true) }
    for round in 0..2 {
        for i in 0..21 {
            let p=i*5
            if round==0 {
                var id=i
                for j in 0..i {
                    var same=true
                    for k in 0..5 { if a[p+k]!=a[j*5+k] { same=false } }
                    if same { id=j; break }
                }
                ids.push(id+32*(a[p+4] & 4))
            }
            let prefix=if round==0 { "\x1b[0;" } else { "\x1b[0;"+bg+";" }
            sgr.push(prefix+attrs(a[p+4])+params(a,p,d,false)+"m")
        }
    }
    let gut=params(a,105,d,false)+"m"
    let val=params(a,0,d,false)+"m"
    sgr.push("\x1b["+gut)
    let label=if c[15]==4 { params(a,5,d,false)+"m" } else { gut }
    sgr.push("\x1b[1;"+label)
    sgr.push("\x1b[1;"+val); sgr.push("\x1b[0;1;"+val)
    sgr.push("\x1b["+bg+"m"); sgr.push("\x1b[0m")
    // Gutter, addition, modification, deletion below/above.
    for i in 0..5 {
        let p=match i { 0 => 105, 1 => 80, 2 => 115, _ => 85 }
        sgr.push("\x1b["+attrs(a[p+4])+params(a,p,d,false)+"m")
    }
}
