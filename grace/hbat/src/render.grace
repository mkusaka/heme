use std.str
use scan
use chrome
use lines
use lex
use changes
use io_pager
pub fn in_ranges(num: i64,r: Vec[i64],empty: bool) -> bool {
    if r.len()==0 { return empty }
    var i=0
    while i<r.len() {
        if num>=r[i] && (r[i+1]==0 || num<=r[i+1]) { return true }
        i+=2
    }
    false
}
pub fn line_count(b: Bytes) -> i64 {
    var count=b.count_byte(10)
    if b.len()>0 && b[b.len()-1]!=10 { count+=1 }
    count
}
// Render-only slots 24..27: left panel width, grid bar, available content,
// wrapping enabled. Slots 29 and 30 track printed files and ANSI candidates.
fn panel(mut c: Vec[i64],b: Bytes,maxEnd: i64,hasChanges: bool) {
    c[24]=0; c[25]=0
    if c[7]==1 && c[12]>=12 && (c[3] & 1)!=0 {
        c[24]=5
        if b.len()>=10000 && (maxEnd==0 || maxEnd>=10000) {
            var last=line_count(b)
            if maxEnd!=0 && last>maxEnd { last=maxEnd }
            if last>=10000 { c[24]=str.len(str.from_i64(last))+1 }
        }
    }
    c[31]=-1 // marker disabled; otherwise current row's change kind
    if hasChanges && c[7]==1 && (c[3] & 2)!=0 && (c[12]>=12 || (c[3] & 5)==0) {
        c[24]+=2; c[31]=0
    }
    if c[24]>0 && (c[3] & 4)!=0 { c[25]=1 }
    c[26]=c[12]-c[24]-c[25]*2
    c[27]=0
    if c[26]>=4 {
        if c[10]==1 && (c[6]==1 || c[7]==1 || c[0]==1) { c[27]=1 }
        if c[10]==0 && c[7]==1 && (c[0]==1 || (c[3] & 4)!=0) { c[27]=1 }
    }
}
fn cut(b: Bytes,p: i64,n: i64) -> Bytes {
    var dst=Bytes.zeroed(n)
    if n>0 { dst.copy_from(0,b,p,n) }
    dst
}
fn load_line(mut dst: Bytes,b: Bytes,p: i64,n: i64) {
    dst.clear(); dst.reserve(n); dst.set_len(n)
    dst.copy_from(0,b,p,n)
}
fn tokenize(lang: i64,b: Bytes,show: bool,mut state: Vec[i64],mut spans: Vec[i64]) {
    if show { lex.lex_line(lang,b,mut state,mut spans) } else { lex.scan_state_only(lang,b,mut state,mut spans) }
}
pub fn can_passthrough(c: Vec[i64],ranges: Vec[i64],hl: Vec[i64]) -> bool {
    c[20]==0 && c[6]!=1 && c[7]!=1 && c[4]==0 && c[9]==0 && c[22]==0 && ranges.len()==0 && hl.len()==0 && c[8]!=1 && (c[0]==0 || c[10]!=1)
}
pub fn render_bytes(mut out: Bytes,b: Bytes,name: str,stdin: bool,mut c: Vec[i64],ranges: Vec[i64],hl: Vec[i64],s: StrVec,ids: Vec[i64],marks: Vec[i64]) with fs.Write {
    var diff: Vec[i64]=Vec.new()
    if c[20]==1 {
        if marks.len()==0 { return }
        changes.diff_ranges(marks,c[21],line_count(b),mut diff)
        if diff.len()==0 { return }
    }
    if can_passthrough(c,ranges,hl) {
        lines.append(mut out,b,0,b.len()); return
    }
    let lang=if c[14]>=0 { c[14] } else { scan.detect_lang(name,b) }
    let strip=c[8]==1 || (c[8]==0 && lang!=0)
    c[30]=0
    if b.find_byte(27,0)>=0 || b.find_byte(194,0)>=0 { c[30]=1 }
    var maxEnd=0; var k=1
    while k<ranges.len() {
        if ranges[k]==0 { maxEnd=0; break }
        if ranges[k]>maxEnd { maxEnd=ranges[k] }
        k+=2
    }
    if diff.len()>0 && (maxEnd==0 || diff[diff.len()-1]<maxEnd) { maxEnd=diff[diff.len()-1] }
    panel(mut c,b,maxEnd,marks.len()>0)
    if c[20]==0 && chrome.head(mut out,c,s,b,name,stdin) { return }
    let trim=c[7]==1 && c[4]==0 && c[3]!=0
    var state: Vec[i64]=Vec.zeroed(16)
    var spans: Vec[i64]=Vec.with_capacity(128)
    // Cache SGR byte ranges to avoid StrVec.get and strlen per token.
    var codes=Bytes.with_capacity(1024)
    var offsets: Vec[i64]=Vec.with_capacity(s.len()+2)
    var longest=0
    for i in 0..s.len() {
        let code=s.get(i)
        offsets.push(codes.len()); codes.push_str(code)
        if str.len(code)>longest { longest=str.len(code) }
    }
    offsets.push(codes.len()); offsets.push(longest)
    var src=Bytes.with_capacity(256)
    var pending=0; var pos=0; var num=0; var blanks=0
    var printed=false; var skipped=false
    // With no transformations a numbered/ranged line can use the file directly.
    let rawRows=c[6]!=1 && c[27]==0 && c[4]==0 && c[9]==0 && !(strip && c[30]!=0)
    let direct=c.len()>32 && c[32]==1
    var cursor=0
    while pos<b.len() && (maxEnd==0 || num<maxEnd) {
        num+=1
        let p=pos
        let nl=b.find_byte(10,p)
        let n=if nl<0 { b.len()-p } else { nl-p }
        pos=if nl<0 { b.len() } else { nl+1 }
        var show=in_ranges(num,ranges,true)
        if c[20]==1 {
            while cursor<diff.len() && num>diff[cursor+1] { cursor+=2 }
            show=show && cursor<diff.len() && num>=diff[cursor]
        }
        if !show { skipped=true } else if c[22]==1 && (n==0 || (n==1 && b[p]==13)) {
            blanks+=1; show=blanks<=c[23]
        } else { blanks=0 }
        if !show && c[6]!=1 && !(strip && c[30]==1) { continue }
        if rawRows {
            // No line scratch or lexer needed.
        } else if strip && c[30]!=0 {
            let raw=cut(b,p,n)
            let clean=scan.strip_into(raw,mut pending)
            load_line(mut src,clean,0,clean.len())
        } else { load_line(mut src,b,p,n) }
        let cr=src.len()>0 && src[src.len()-1]==13
        let length=if cr { src.len()-1 } else { src.len() }
        if c[6]==1 && lang!=0 {
            if cr { let short=cut(src,0,length); tokenize(lang,short,show,mut state,mut spans) } else { tokenize(lang,src,show,mut state,mut spans) }
        }
        if !show { continue }
        if c[20]==1 && !printed && chrome.head(mut out,c,s,b,name,stdin) { return }
        if c[31]>=0 { c[31]=if num<marks.len() { marks[num] } else { 0 } }
        if skipped && printed && c[7]==1 && (c[3] & 64)!=0 { chrome.snip(mut out,c,s) }
        skipped=false; printed=true
        if rawRows {
            chrome.prefix(mut out,c,s,num)
            let end=p+n
            lines.append(mut out,b,p,if trim && n>0 && b[end-1]==13 { end-1 } else { end })
            if nl>=0 || trim { out.push(10) }
        } else {
            lines.render_line(mut out,src,if trim { length } else { src.len() },num,nl>=0,c,s,codes,offsets,ids,spans,c[6]==1 && in_ranges(num,hl,false))
        }
        if direct && out.len()>=4194304 {
            if io_pager.write(out)!=0 { c[32]=-1; return }
            out.clear()
        }
    }
    if (c[20]==0 || printed) && c[7]==1 && (c[3] & 4)!=0 { chrome.rule(mut out,c,s,"┴") }
}
