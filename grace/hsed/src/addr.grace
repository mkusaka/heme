use types.{Cmd, Pattern, Addr, bad}
use regex
use span

pub fn resolve(id: i64, mut last: i64) -> i64 {
    if id >= 0 { last = id }
    if last < 0 { bad("no previous regular expression") }
    last
}

fn single(a: Addr, line: i64, eof: bool, ps: Bytes, table: Vec[Pattern], mut last: i64, mut edges: Vec[i64]) -> bool {
    if a.kind == 1 { return line == a.n }
    if a.kind == 2 { return eof }
    if a.kind == 3 { return line >= a.n && (line - a.n)%a.step == 0 }
    if a.kind == 4 {
        let id = resolve(a.n, mut last)
        var p: Pattern = table[id]
        // Addresses only need reachability. Backreferences still need
        // captures and their explicit step-budget error.
        if !regex.ready(mut p.code,ps.len()) { return false }
        if p.code[12] != 2 {
            if p.code[7] != 0 || p.code.len()-p.code[15] > 360 {
                if p.cap.len() < 2 { p.cap.push(0); p.cap.push(0) }
                return span.locate(p.code,ps,0,0,ps.len(),false,mut p.cache,mut p.cap) != 0
            }
            return regex.address_match(p.code, ps, 0, ps.len(), id, mut edges)
        }
        let result = regex.referenced(p.code,ps,0,0,ps.len(),mut p.cap,mut p.queue)
        if result < 0 { bad("regex match step limit exceeded") }
        return result > 0
    }
    true
}

// 0 miss, 1 interior, 2 final. Each PC has an active/end slot and a started bit.
fn eval(mut edges: Vec[i64], cmd: Cmd, line: i64, eof: bool, ps: Bytes, table: Vec[Pattern], mut last: i64, mut ranges: Vec[i64], pc: i64) -> i64 {
    let a = cmd.a
    let b = cmd.b
    let j = 2*pc
    if b.kind == 0 {
        if single(a, line, eof, ps, table, mut last, mut edges) { return 2 }
        return 0
    }
    if ranges[j] == 0 {
        if a.kind == 1 {
            if ranges[j + 1] != 0 || line < a.n { return 0 }
            ranges[j + 1] = 1
            if line > a.n && b.kind == 1 && line > b.n { return 0 }
        } else if !single(a, line, eof, ps, table, mut last, mut edges) { return 0 }
        ranges[j] = 1
        if b.kind == 4 && !(a.kind == 1 && a.n == 0) { return 1 }
        if b.kind == 1 {
            if line >= b.n {
                ranges[j] = 0
                return 2
            }
            ranges[j] = b.n
            return 1
        }
        if b.kind >= 5 {
            if b.n == 0 {
                ranges[j] = 0
                return 2
            }
            var off = b.n
            if b.kind == 6 { off -= line%b.n }
            ranges[j] = if off > 9223372036854775807 - line { 9223372036854775807 } else { line + off }
            return 1
        }
    }
    if b.kind == 1 || b.kind >= 5 {
        if line < ranges[j] { return 1 }
        let over = line > ranges[j]
        ranges[j] = 0
        if over && b.kind == 1 { return 0 }
        return 2
    }
    if single(b, line, eof, ps, table, mut last, mut edges) {
        ranges[j] = 0
        return 2
    }
    1
}

pub fn matches(mut edges: Vec[i64], cmd: Cmd, line: i64, eof: bool, ps: Bytes, table: Vec[Pattern], mut last: i64, mut ranges: Vec[i64], pc: i64) -> i64 {
    let mk = eval(mut edges, cmd, line, eof, ps, table, mut last, mut ranges, pc)
    if cmd.neg == 0 { return mk }
    if mk == 0 { return 2 }
    0
}
