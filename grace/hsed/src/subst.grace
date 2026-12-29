use types.{Cmd, Pattern, append, upper, bad, find}
use span
use regex

fn emit(mut out: Bytes, c: i64, perm: i64, mut next: i64) {
    let mode = if next != 0 { next } else { perm }
    next = 0
    if mode == 85 { out.push(upper(c)) } else if mode == 76 && c >= 65 && c <= 90 { out.push(c + 32) } else { out.push(c) }
}

fn expand_replacement(cmd: Cmd, ps: Bytes, cap: Vec[i64], mut out: Bytes) {
    var perm = 0
    var next = 0
    for j in 0..cmd.parts.len() {
        let v = cmd.parts[j]
        if v < 256 { emit(mut out, v, perm, mut next) }
        else if v >= 512 {
            let c = v - 512
            if c == 117 || c == 108 { next = c - 32 } else {
                perm = c
                next = 0
            }
        }
        else {
            let g = (v - 256)*2
            if g + 1 < cap.len() && cap[g] >= 0 {
                if perm == 0 && next == 0 { append(mut out, ps, cap[g], cap[g + 1]) }
                else {
                    for k in cap[g]..cap[g + 1] { emit(mut out, ps[k], perm, mut next) }
                }
            }
        }
    }
}

// Negative separator denotes a VM pattern space, including the empty one.
// Otherwise leave all coordinates absolute and copy gaps across records.
pub fn stream(cmd: Cmd, mut pat: Pattern, ps: Bytes, sep: i64, mut out: Bytes) -> i64 {
    let r = pat.code
    var groups = false
    for i in 0..cmd.parts.len() {
        let p = cmd.parts[i]
        if p > 256 && p < 512 && p <= 256+r[2] { groups = true }
    }
    pat.cap.clear()
    var slots = 2
    if groups { slots += 2*r[2] }
    for i in 0..slots { pat.cap.push(-1) }
    var copied = 0; var begin = 0; var hit = 0
    while begin < ps.len() || sep < 0 {
        var end = ps.len()
        if sep >= 0 { end = find(ps,sep,begin) }
        var from = begin; var seen = 0; var last = -1
        if r[6] == 0 && !regex.ready(mut pat.code,end-begin) { from = end+1 }
        while from <= end {
            var result = 0
            if r[12] == 2 {
                result = regex.referenced(r,ps,begin,from,end,mut pat.cap,mut pat.queue)
                if result < 0 { bad("regex match step limit exceeded") }
            } else {
                result = span.locate(r,ps,begin,from,end,groups,mut pat.cache,mut pat.cap)
            }
            if result == 0 { break }
            let a = pat.cap[0]; let b = pat.cap[1]
            from = b
            if a == b {
                from += 1
                if b == last { continue }
            } else { last = b }
            seen += 1
            if seen < cmd.nth { continue }
            if result == 2 { span.replay(r,ps,begin,end,mut pat.cap,mut pat.marks,mut pat.queue,mut pat.next) }
            append(mut out,ps,copied,a)
            expand_replacement(cmd,ps,pat.cap,mut out)
            copied = b; hit = 1
            if cmd.global == 0 { break }
        }
        if sep < 0 { break }
        begin = end+1
    }
    if hit != 0 || sep >= 0 { append(mut out,ps,copied,ps.len()) }
    hit
}

pub fn apply(cmd: Cmd, mut pat: Pattern, mut ps: Bytes, mut out: Bytes) -> bool {
    out.set_len(0)
    let result = stream(cmd,mut pat,ps,-1,mut out)
    if result > 0 { ps.set_len(0); append(mut ps,out,0,out.len()) }
    result > 0
}
