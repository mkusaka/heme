use std.time
use std.str
use std.collections.{Dict}

const INVALID: i64 = -9223372036854775807
fn at(s: str,i: i64) -> i64 { if i>=str.len(s) { return -1 }; str.byte_at(s,i) }
fn digit(x: i64) -> bool { x>=48 && x<=57 }
fn number(s: str,i: i64,n: i64) -> i64 {
    if n<1 || i+n>str.len(s) { return -1 }
    var v = 0
    for j in i..i+n {
        let c = at(s,j)-48
        if c<0 || c>9 || v>(9223372036854775807-c)/10 { return -1 }
        v = v*10+c
    }
    v
}
fn month_len(y: i64,m: i64) -> i64 {
    if m==2 { if y%4==0 && (y%100!=0 || y%400==0) { return 29 }; return 28 }
    if m==4 || m==6 || m==9 || m==11 { return 30 }; 31
}
fn civil(y: i64,m: i64,d: i64) -> i64 {
    var year = y; var month = m-3
    if m<=2 { year -= 1; month += 12 }
    let era = (year+12000)/400-30
    let off = year-era*400
    era*146097+off*365+off/4-off/100+(153*month+2)/5+d-719469
}
pub fn parse_date(s: str) -> i64 {
    let year = number(s,0,4)
    var i = 4
    let dashed = at(s,i)==45
    if dashed { i += 1 }
    let month = number(s,i,2); i += 2
    if dashed { if at(s,i)!=45 { return INVALID }; i += 1 }
    let day = number(s,i,2); i += 2
    if year<0 || month<1 || month>12 || day<1 || day>month_len(year,month) { return INVALID }
    var secs = civil(year,month,day)*86400
    if at(s,i)==32 || (at(s,i)|32)==116 {
        i += 1
        let h = number(s,i,2); i += 2
        if at(s,i)==58 { i += 1 }
        let m = number(s,i,2); i += 2
        var sec = 0
        if at(s,i)==58 || digit(at(s,i)) {
            if at(s,i)==58 { i += 1 }
            sec = number(s,i,2); i += 2
            if at(s,i)==46 {
                i += 1; let start = i
                while digit(at(s,i)) { i += 1 }
                if i==start || i-start>9 { return INVALID }
            }
        }
        if h<0 || m<0 || sec<0 || h>23 || m>59 || sec>59 { return INVALID }
        secs += h*3600+m*60+sec
    }
    if (at(s,i)|32)==122 { i += 1 }
    else if at(s,i)==43 || at(s,i)==45 {
        var sign = 1; if at(s,i)==45 { sign = -1 }; i += 1
        let h = number(s,i,2); i += 2
        if at(s,i)==58 { i += 1 }
        let m = number(s,i,2); i += 2
        if h<0 || m<0 || h>23 || m>59 { return INVALID }
        secs -= sign*(h*3600+m*60)
    }
    if i!=str.len(s) || secs< -9223372037 || secs>9223372036 { return INVALID }
    secs
}
fn unit(u: str) -> i64 {
    if u=="ns" { return 1 }
    if u=="us" { return 1000 }
    if u=="ms" { return 1000000 }
    if u=="s" || u=="sec" || u=="secs" || u=="second" || u=="seconds" { return 1000000000 }
    if u=="m" || u=="min" || u=="mins" || u=="minute" || u=="minutes" { return 60000000000 }
    if u=="h" || u=="hr" || u=="hrs" || u=="hour" || u=="hours" { return 3600000000000 }
    if u=="d" || u=="day" || u=="days" { return -1 }
    if u=="w" || u=="wk" || u=="wks" || u=="week" || u=="weeks" { return -7 }
    if u=="mo" || u=="mos" || u=="month" || u=="months" { return -30 }
    if u=="y" || u=="yr" || u=="yrs" || u=="year" || u=="years" { return -365 }
    0
}
pub fn cutoff(text: str,now: i64) -> i64 {
    let s = str.trim(text); let n = str.len(s)
    if n==0 { return INVALID }
    if at(s,0)==64 {
        var start = 1; if at(s,1)==43 { start = 2 }
        let x = number(s,start,n-start)
        if x<0 { return INVALID }; if x>9223372036 { return 9223372036 }; return x
    }
    if n>=8 && (at(s,4)==45 || number(s,0,8)>=0) { return parse_date(s) }
    var i = 0; var months = 0; var days = 0; var nanos = 0
    while i<n {
        let start = i
        while digit(at(s,i)) { i += 1 }
        let v = number(s,start,i-start)
        if v<0 { return INVALID }
        var frac = 0; var denom = 1
        if at(s,i)==46 {
            i += 1; let f = i
            while digit(at(s,i)) && i-f<9 { i += 1; denom *= 10 }
            frac = number(s,f,i-f); if frac<0 { return INVALID }
        }
        while at(s,i)==32 { i += 1 }
        let a = i
        while at(s,i)>=97 && at(s,i)<=122 { i += 1 }
        let scale = unit(str.slice(s,a,i))
        while at(s,i)==32 { i += 1 }
        if scale==0 || (denom>1 && (i<n || scale<0 || scale%denom!=0)) { return INVALID }
        if scale<0 {
            if v>8000000 { return INVALID }
            if scale== -30 { months += v } else if scale== -365 { months += v*12 } else { days -= v*scale }
            if days>8000000 || months>240000 { return INVALID }
        } else {
            let part = frac*(scale/denom)
            if v>(9223372036854775807-nanos-part)/scale || nanos>9223372036854775807-part { return INVALID }
            nanos += v*scale+part
        }
    }
    var base = now
    if months>0 {
        let iso = time.format_iso8601(now)
        let total = number(iso,0,4)*12+number(iso,5,2)-1-months
        let y = (total+240000)/12-20000; let m = total-y*12+1
        var d = number(iso,8,2); if d>month_len(y,m) { d = month_len(y,m) }
        base = civil(y,m,d)*86400+now%86400
    }
    base -= days*86400
    if base<civil(-9999,1,1)*86400 { return INVALID }
    let result = base-nanos/1000000000
    if result< -9223372037 { return -9223372037 }
    result
}
pub fn resolve(mut o: Dict) -> bool {
    let now = time.unix_sec()
    for i in 0..2 {
        var key = "changed-within"; var dest = "since"
        if i==1 { key = "changed-before"; dest = "until" }
        if o.contains(key) {
            let s = o.get(key); let t = cutoff(s,now)
            if t==INVALID { eprintln("hfd: '"+s+"' is not a valid date or duration"); return false }
            o.set(dest,str.from_i64(t))
        }
    }
    true
}
