use std.str
use cli
pub fn parse_size(spec: str) -> i64 {
    let s = str.to_lower(spec)
    var i = 0
    if str.starts_with(s,"+") || str.starts_with(s,"-") { i = 1 }
    let start = i
    while i<str.len(s) && str.byte_at(s,i)>=48 && str.byte_at(s,i)<=57 { i += 1 }
    let digits = str.slice(s,start,i)
    if cli.number(digits)!=0 { return -1 }
    let unit = str.slice(s,i,str.len(s))
    var mul = 1
    if unit!="b" {
        let u = str.strip_suffix(unit,"b")
        let k = str.strip_suffix(u,"i")
        let p = str.find("kmgt",k)
        if str.len(k)!=1 || p<0 { return -1 }
        var base = 1000
        if k!=u { base = 1024 }
        for j in 0..p+1 { mul *= base }
    }
    // Accumulate the unsigned product in two 32-bit limbs.
    var lo = 0; var hi = 0
    for j in start..i {
        lo = lo*10+(str.byte_at(s,j)-48)*mul
        hi = hi*10+(lo>>32); lo = lo&4294967295
        if hi>4294967295 { return -1 }
    }
    if hi>2147483647 { return 9223372036854775807 }
    (hi<<32)|lo
}
pub fn admits(s: str,n: i64) -> bool {
    let x = parse_size(s)
    if str.starts_with(s,"+") { return n>=x }
    if str.starts_with(s,"-") { return n<=x }
    n==x
}
