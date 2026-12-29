use std.str
pub fn format_file_size(n: i64) -> str {
    if n>=0 && n<1000 { return str.from_i64(n)+" B" }
    var step=100; var suffix=" KB"
    if n<0 || n>1073741824 { step=100000000; suffix=" GB" } else if n>1048576 { step=100000; suffix=" MB" }
    let half=(n>>1) & 9223372036854775807
    var x=half/(step/2)
    if half%(step/2)>=step/4 { x+=1 }
    str.from_i64(x/10)+"."+str.from_i64(x%10)+suffix
}
pub fn prefix(mut out: Bytes,c: Vec[i64],s: StrVec,num: i64) {
    let w=c[24]
    if w==0 { return }
    if num>0 {
        out.push_str(s.get(42))
        let kind=c[31]
        let numbers=if kind<0 { w } else { w-2 }
        if numbers>0 { out.push_str(str.pad_left(str.from_i64(num),numbers-1," ")); out.push(32) }
        if kind>=0 {
            out.push_str(s.get(48+kind))
            out.push_str(match kind { 1 => "+ ", 2 => "~ ", 3 => "_ ", 4 => "‾ ", _ => "  " })
            out.push_str(s.get(47))
        }
        out.push_str(s.get(47))
    } else { out.push_str(str.repeat(" ",w)) }
    if c[25]!=0 { out.push_str(s.get(42)); out.push_str("│"); out.push_str(s.get(47)); out.push(32) }
}
pub fn rule(mut out: Bytes,c: Vec[i64],s: StrVec,mid: str) {
    var w=c[12]
    out.push_str(s.get(42))
    if c[24]>0 && mid!="" { out.push_str(str.repeat("─",c[24])); out.push_str(mid); w-=c[24]+1 }
    out.push_str(str.repeat("─",w)); out.push_str(s.get(47)); out.push(10)
}
pub fn snip(mut out: Bytes,c: Vec[i64],s: StrVec) {
    var w=c[12]-2
    out.push_str(s.get(42))
    if c[24]>0 {
        let pad=c[24]-1+c[25]
        if pad<4 { out.push_str(str.slice(" ...",0,pad)) } else { out.push_str(" ..."+str.repeat(" ",pad-4)) }
        w-=pad
        if c[25]==1 { out.push_str("│ "); w-=2 }
    }
    if w<0 { w=0 }
    let left=(w+1)/4
    out.push_str(str.repeat("─ ",left)); out.push_str("8<"); out.push_str(str.repeat(" ─",(w-left*2)/2)); out.push_str(s.get(47)); out.push(10)
}
fn utf16(b: Bytes) -> bool {
    b.len()>=2 && ((b[0]==255 && b[1]==254) || (b[0]==254 && b[1]==255))
}
pub fn is_binary_chunk(b: Bytes) -> bool {
    if utf16(b) { return true }
    let limit=if b.len()<8192 { b.len() } else { 8192 }
    for i in 0..limit { if b[i]==0 { return true } }
    false
}
pub fn head(mut out: Bytes,c: Vec[i64],s: StrVec,b: Bytes,name: str,stdin: bool) -> bool {
    let style=c[3]
    let grid=(style & 4)!=0
    let header=(style & 24)!=0
    if c[29]>0 && !grid {
        if (style & 32)!=0 { rule(mut out,c,s,"") } else if header { out.push(10) }
    }
    let bom=utf16(b)
    let binary=c[4]==0 && (c[6]==1 || c[7]==1) && is_binary_chunk(b)
    let done=binary || b.len()==0
    if done && (!header || c[7]!=1) {
        if binary {
            if c[6]==1 { out.push_str("\x1b[33m") }
            out.push_str("[hbat warning]"); out.push_str(s.get(47))
            out.push_str(": Binary content from file '"+name+"' will not be printed to the terminal (but will be present if the output of 'hbat' is piped). You can use 'hbat -A' to show the binary file contents.\n")
        }
        return true
    }
    if c[7]==1 {
        if grid { rule(mut out,c,s,"┬") }
        if (style & 8)!=0 {
            prefix(mut out,c,s,0); out.push_str(s.get(43)); out.push_str("File: "); out.push_str(s.get(44)); out.push_str(name)
            if done {
                out.push_str(s.get(43))
                if bom { out.push_str("   <UTF-16>") } else if binary { out.push_str("   <BINARY>") } else { out.push_str("   <EMPTY>") }
            }
            out.push_str(s.get(47)); out.push(10)
        }
        if (style & 16)!=0 && !stdin {
            prefix(mut out,c,s,0); out.push_str(s.get(43)); out.push_str("Size: "); out.push_str(s.get(45)); out.push_str(format_file_size(b.len())); out.push_str(s.get(47)); out.push(10)
        }
        if grid && header { rule(mut out,c,s,if done { "┴" } else { "┼" }) }
    }
    done
}
