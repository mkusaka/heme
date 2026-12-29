use std.simd.{u8x32}
use std.bits
use std.str
use std.collections.{Dict}
use rank
use regex
use output
use tagged

pub fn find_pair_offsets(p: Bytes,mut first: i64,mut second: i64) {
    first = 0; second = p.len()-1
    var a = rank.byte_rank(p[0]); var b = 256
    for j in 1..p.len() {
        let cost = rank.byte_rank(p[j])
        if cost<a { second = first; b = a; first = j; a = cost }
        else if cost<b && p[j]!=p[first] { b = cost; second = j }
    }
}
pub fn find(d: Bytes,start: i64,p: Bytes,a: i64,b: i64) -> i64 {
    let n = p.len()
    if n==1 { return d.find_byte(p[0],start) }
    let x = u8x32.splat(p[a]); let y = u8x32.splat(p[b])
    var i = start; let stop = d.len()-n+1
    while i+32<=stop {
        var mask = u8x32.load(d,i+a).eq(x).bitmask() & u8x32.load(d,i+b).eq(y).bitmask()
        while mask!=0 {
            let candidate = i+bits.ctz(mask)
            if d.slice_eq(candidate,n,p,0) { return candidate }
            mask = mask & (mask-1)
        }
        i += 32
    }
    while i<stop {
        if d[i+a]==p[a] && d[i+b]==p[b] && d.slice_eq(i,n,p,0) { return i }
        i += 1
    }
    -1
}
// Extract an exact UTF-8 chain (including escaped scalars and line breaks).
// Reject folding, byte-mode high values, assertions, branches and repeats.
fn encode(mut p: Bytes,x: i64) {
    if x<128 { p.push(x); return }
    if x<2048 { p.push(192+(x>>6)) }
    else {
        if x<65536 { p.push(224+(x>>12)) }
        else { p.push(240+(x>>18)); p.push(128+((x>>12)&63)) }
        p.push(128+((x>>6)&63))
    }
    p.push(128+(x&63))
}
pub fn multiline(r: Vec[i64],d: Bytes,mut out: Bytes) -> i64 {
    var p = Bytes.new(); var pc = r[6]
    while pc!=0 && r[pc]==21 {
        let n = r[pc+1]; let x = r[n+1]
        if r[n]!=1 || x!=r[n+2] || (r[n+5]&9)!=8 { return -1 }
        encode(p,x); pc = r[pc+2]
    }
    if p.len()==0 || r[pc]!=25 { return -1 }
    var a = 0; var b = 0; find_pair_offsets(p,a,b)
    var at = 0; var printed = 0
    while at<d.len() {
        let hit = find(d,at,p,a,b); if hit<0 { break }
        at = hit+p.len()
        if at<=printed { continue }
        var lo = hit
        while lo>printed && d[lo-1]!=10 { lo -= 1 }
        if lo<printed { lo = printed }
        var hi = at
        if d[hi-1]!=10 {
            hi = d.find_byte(10,hi)
            if hi<0 { hi = d.len() } else { hi += 1 }
        }
        output.append(out,d,lo,hi); if d[hi-1]!=10 { out.push(10) }
        printed = hi
    }
    if printed>0 { return 1 }; 0
}
fn next(r: Vec[i64],d: Bytes,start: i64,p: Bytes,a: i64,b: i64,mut stop: i64,hits: Vec[i64],mut cursor: i64) -> i64 {
    if r[23]==0 && r[21]==0 {
        while cursor<hits.len() && hits[cursor]<start { cursor += 2 }
        if cursor==hits.len() { return -1 }
        stop = hits[cursor+1]; return hits[cursor]
    }
    if r[23]!=0 { return regex.next_span(r,d,start,stop) }
    let hit = find(d,start,p,a,b); stop = hit+p.len(); hit
}
// Literal-only programs have a chain of byte transitions ending at Accept.
// Search the whole file, retaining the next occurrence across line breaks.
pub fn scan(r: Vec[i64],d: Bytes,o: Dict,label: str,limit: i64,mut out: Bytes) -> bool {
    var p = Bytes.with_capacity(r[20]); var pc = r[19]
    for j in 0..r[20] { p.push(r[r[pc+1]+1]); pc = r[pc+2] }
    var a = 0; var b = 0; if r[21]!=0 { find_pair_offsets(p,a,b) }
    let number = o.contains("line-number"); let byte = o.contains("byte-offset")
    let show = o.contains("show"); let column = o.contains("column")
    let invert = o.contains("invert-match"); let quiet = o.contains("quiet")
    let mode = o.get("mode"); let only = o.contains("only-matching") && !invert
    let tally = mode=="count-matches" || (mode=="count" && only)
    var hits: Vec[i64] = Vec.new(); var cursor = 0
    if r[23]==0 && r[21]==0 { tagged.scan(r,d,only || tally,column,hits) }
    var finish = 0; var hit = next(r,d,0,p,a,b,finish,hits,cursor); var line = 1; var lo = 0
    var lines = 0; var matches = 0
    while lo<d.len() && lines<limit {
        if hit<0 && !invert { break }
        if !invert && hit-lo>=96 {
            var cursor = lo
            if number {
                let lf = u8x32.splat(10)
                while cursor+32<=hit {
                    let mask = u8x32.load(d,cursor).eq(lf).bitmask()
                    line += bits.popcnt(mask); cursor += 32
                }
                while cursor<hit { if d[cursor]==10 { line += 1 }; cursor += 1 }
            }
            var begin = hit
            while begin>lo && d[begin-1]!=10 { begin -= 1 }
            lo = begin
        }
        var end = d.find_byte(10,lo); if end<0 { end = d.len() }
        let selected = hit>=0 && hit<end
        if selected!=invert {
            lines += 1
            if quiet { return mode!="files-without-match" }
            if mode=="files-with-matches" || mode=="files-without-match" { break }
            while true {
                matches += 1
                if mode=="" {
                    var start = lo; var stop = end
                    if only { start = hit; stop = finish }
                    if show { output.path(out,o,label,":") }
                    if number { out.push_str(str.from_i64(line)); out.push(58) }
                    if column && selected { out.push_str(str.from_i64(hit-lo+1)); out.push(58) }
                    if byte { out.push_str(str.from_i64(start)); out.push(58) }
                    output.append(out,d,start,stop); out.push(10)
                }
                if invert || !(only || tally) { break }
                let from = finish; hit = next(r,d,from,p,a,b,finish,hits,cursor)
                if hit<0 || hit>=end { break }
            }
        }
        lo = end+1; line += 1
        if hit>=0 && hit<lo { hit = next(r,d,lo,p,a,b,finish,hits,cursor) }
    }
    if quiet { return mode=="files-without-match" }
    if mode=="files-with-matches" || mode=="files-without-match" {
        let list = (lines>0)==(mode=="files-with-matches")
        if list { output.path(out,o,label,"\n") }; return list
    }
    if (mode=="count" || mode=="count-matches") && (lines>0 || o.contains("include-zero")) {
        if show { output.path(out,o,label,":") }
        if tally { out.push_str(str.from_i64(matches)) } else { out.push_str(str.from_i64(lines)) }
        out.push(10)
    }
    lines>0
}
