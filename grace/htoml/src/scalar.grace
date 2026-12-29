use std.str
use core.{Parser,bad,hex}
use decimal

// Keep scalar lookahead and digit tests local: Grace does not inline imports.
fn ch(p: Parser, k: i64) -> i64 {
    let i = p.at+k
    if i >= p.b.len() { return -1 }
    p.b[i]
}
fn digit(c: i64) -> bool { c >= 48 && c <= 57 }

fn starts_time(p: Parser, i: i64) -> bool {
    digit(ch(p,i)) && digit(ch(p,i+1)) && ch(p,i+2) == 58 && digit(ch(p,i+3)) && digit(ch(p,i+4)) && (p.old == 0 || ch(p,i+5) == 58)
}
fn pair(mut p: Parser) -> i64 {
    var x = 0
    for i in 0..2 {
        if !digit(ch(p,0)) { bad(mut p,p.at,"expected a decimal digit in a date or time"); return 0 }
        x = x*10+ch(p,0)-48; p.at += 1
    }
    x
}
fn days(y: i64, m: i64) -> i64 {
    if m == 2 {
        if y%4 == 0 && (y%100 != 0 || y%400 == 0) { return 29 }
        return 28
    }
    if m == 4 || m == 6 || m == 9 || m == 11 { return 30 }
    31
}
fn datetime(mut p: Parser, date: bool, mut kind: i64) -> str {
    let start = p.at
    var last = 0
    var day = 0
    kind = 10
    if date {
        kind = 11
        let century = pair(mut p)
        let year = century*100+pair(mut p)
        p.at += 1
        let month = pair(mut p)
        if p.err >= 0 { return "" }
        if month < 1 || month > 12 { bad(mut p,p.at-2,"month must be in 01..12"); return "" }
        if ch(p,0) != 45 { bad(mut p,p.at,"expected '-' in a date"); return "" }
        p.at += 1; day = pair(mut p); last = days(year,month)
        if day < 1 || day > last { bad(mut p,p.at-2,"day is out of range for this month"); return "" }
        let sep = ch(p,0)
        if sep != 84 && sep != 116 && !(sep == 32 && starts_time(p,1)) { return p.b.slice_str(start,p.at-start) }
        p.at += 1; kind = 12
    }
    let h = pair(mut p)
    if h > 23 { bad(mut p,p.at-2,"hour must be in 00..23") }
    if ch(p,0) != 58 { bad(mut p,p.at,"expected ':' in a time"); return "" }
    p.at += 1
    let m = pair(mut p)
    if m > 59 { bad(mut p,p.at-2,"minute must be in 00..59") }
    var insert = 0
    let sec = p.at+1
    var leap = false
    if ch(p,0) == 58 {
        p.at += 1
        let s = pair(mut p)
        if s > 60 { bad(mut p,sec,"second must be in 00..60") }
        leap = s == 60
        if ch(p,0) == 46 {
            p.at += 1
            if !digit(ch(p,0)) { bad(mut p,p.at,"expected a digit after the decimal point") }
            while digit(ch(p,0)) { p.at += 1 }
        }
    } else if p.old == 1 { bad(mut p,p.at,"expected ':' before seconds") }
    else if ch(p,0) == 46 { bad(mut p,p.at,"fractional seconds require seconds") }
    else { insert = p.at }
    if date {
        let c = ch(p,0)
        var east = 10000
        if c == 90 || c == 122 { east = 0; p.at += 1 }
        if c == 43 || c == 45 {
            p.at += 1
            let oh = pair(mut p)
            if oh > 23 { bad(mut p,p.at-2,"offset hour must be in 00..23") }
            if ch(p,0) != 58 { bad(mut p,p.at,"expected ':' in a time offset"); return "" }
            p.at += 1
            let om = pair(mut p)
            if om > 59 { bad(mut p,p.at-2,"offset minute must be in 00..59") }
            east = oh*60+om
            if c == 45 { east = 0-east }
        }
        if east != 10000 { kind = 13 }
        let utc = h*60+m-east
        if leap && !(day == last && (east == 10000 || utc == 1439)) && !(day == 1 && (east == 10000 || utc == -1)) { bad(mut p,sec,"a leap second must end a UTC month") }
    }
    if insert > 0 { return p.b.slice_str(start,insert-start)+":00"+p.b.slice_str(insert,p.at-insert) }
    p.b.slice_str(start,p.at-start)
}
fn fraction(mut p: Parser) {
    if !digit(ch(p,0)) { bad(mut p,p.at,"expected a digit"); return }
    while digit(ch(p,0)) {
        p.at += 1
        if ch(p,0) == 95 {
            if !digit(ch(p,1)) { bad(mut p,p.at,"an underscore must sit between digits"); return }
            p.at += 1
        }
    }
}
fn number(mut p: Parser, mut kind: i64) -> str {
    kind = 8
    let start = p.at
    let neg = ch(p,0) == 45
    let signed = neg || ch(p,0) == 43
    if signed { p.at += 1 }
    if ch(p,0) < 0 { bad(mut p,p.at,"expected a number"); return "" }
    if !digit(ch(p,0)) { bad(mut p,p.at,"invalid number"); return "" }
    var base = 10
    if !signed && ch(p,0) == 48 {
        let t = ch(p,1)
        if t == 120 { base = 16 } else if t == 111 { base = 8 } else if t == 98 { base = 2 }
        if base != 10 { p.at += 2 }
    }
    let first = p.at
    let zero = ch(p,0) == 48
    var v = 0
    var over = false
    // Accumulate negatively to include the asymmetric lower bound.
    let min = 1 << 63
    while p.at < p.b.len() {
        let c = ch(p,0)
        if c == 95 {
            if zero && base == 10 { bad(mut p,p.at,"a decimal integer cannot have a leading zero"); return "" }
            if p.at == first { bad(mut p,p.at,"an underscore cannot start a number"); return "" }
            if hex(ch(p,1)) >= base { bad(mut p,p.at,"an underscore must sit between digits"); return "" }
        } else {
            let d = hex(c)
            if d >= base { break }
            if zero && base == 10 && p.at > first { bad(mut p,first+1,"a decimal integer cannot have a leading zero"); return "" }
            if v < (min+d)/base { over = true } else { v = v*base-d }
        }
        p.at += 1
    }
    if p.at == first { bad(mut p,p.at,"expected a digit"); return "" }
    if base == 10 && ch(p,0) == 46 {
        kind = 9; p.at += 1
        if !digit(ch(p,0)) { bad(mut p,p.at-1,"a decimal point must be followed by a digit"); return "" }
        fraction(mut p)
    }
    if base == 10 && (ch(p,0) == 101 || ch(p,0) == 69) {
        kind = 9; p.at += 1
        if ch(p,0) == 43 || ch(p,0) == 45 { p.at += 1 }
        fraction(mut p)
    }
    if p.err >= 0 { return "" }
    if kind == 9 && p.spans_only == 1 { return "" }
    if kind == 9 { return decimal.shortest(str.replace_all(p.b.slice_str(start,p.at-start),"_","")) }
    if over || (!neg && v == min) { bad(mut p,p.at,"integer out of range for i64"); return "" }
    if p.spans_only == 1 { return "" }
    if neg { return str.from_i64(v) }
    str.from_i64(0-v)
}
pub fn scan_scalar(mut p: Parser, mut kind: i64) -> str {
    let c = ch(p,0)
    if digit(c) {
        let date = ch(p,4) == 45 && digit(ch(p,1)) && digit(ch(p,2)) && digit(ch(p,3))
        if date || starts_time(p,0) { return datetime(mut p,date,mut kind) }
        return number(mut p,mut kind)
    }
    kind = 7
    if c == 116 && p.b.slice_str(p.at,4) == "true" { p.at += 4; return "true" }
    if c == 102 && p.b.slice_str(p.at,5) == "false" { p.at += 5; return "false" }
    var i = p.at
    if c == 43 || c == 45 { i += 1 }
    let word = p.b.slice_str(i,3)
    kind = 9
    if word == "inf" || word == "nan" {
        p.at = i+3
        if c == 45 && word == "inf" { return "-inf" }
        return word
    }
    if i != p.at { return number(mut p,mut kind) }
    bad(mut p,p.at,"expected a value")
    ""
}
