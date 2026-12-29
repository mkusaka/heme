use std.str

fn posix(name: str,x: i64) -> bool {
    let digit = x>=48 && x<=57
    let upper = x>=65 && x<=90
    let lower = x>=97 && x<=122
    let alpha = upper || lower
    if name=="alnum" { return alpha || digit }
    if name=="alpha" { return alpha }
    if name=="blank" { return x==9 || x==32 }
    if name=="cntrl" { return x<32 || x==127 }
    if name=="digit" { return digit }
    if name=="graph" { return x>32 && x<=126 }
    if name=="lower" { return lower }
    if name=="print" { return x>=32 && x<=126 }
    if name=="punct" { return x>32 && x<=126 && !alpha && !digit }
    if name=="space" { return x==32 || (x>=9 && x<=13) }
    if name=="upper" { return upper }
    if name=="xdigit" { return digit || ((x|32)>=97 && (x|32)<=102) }
    false
}
fn class_end(p: str,start: i64,n: i64) -> i64 {
    var i = start
    while i<n {
        let b = str.byte_at(p,i)
        if b==93 && i>start { return i }
        if b==92 { i += 1 }
        if b==91 && i+1<n && str.byte_at(p,i+1)==58 {
            let end = str.find_from(p,":]",i+2)
            if end>=0 { i = end+1 }
        }
        i += 1
    }
    -1
}
// Byte-oriented wildcard automaton. A run of stars can cross separators
// only as a whole ** component. The row represents reachable text offsets.
pub fn syntax(s: str) -> str {
    var braces = 0; var i = 0
    let n = str.len(s)
    while i<n {
        let b = str.byte_at(s,i); i += 1
        if b==92 { i += 1; continue }
        if b==123 { braces += 1 }
        if b==125 { braces -= 1; if braces<0 { return "unopened alternate group; missing '{' (escape it with '[}]')" } }
        if b==91 {
            if i<n && (str.byte_at(s,i)==33 || str.byte_at(s,i)==94) { i += 1 }
            let end = class_end(s,i,n)
            if end<0 || end>=n { return "unclosed character class; missing ']'" }
            while i+2<end {
                if str.byte_at(s,i+1)==45 && str.byte_at(s,i)>str.byte_at(s,i+2) { return "invalid range; '"+str.slice(s,i,i+1)+"' > '"+str.slice(s,i+2,i+3)+"'" }
                i += 1
            }
            i = end+1
        }
    }
    if braces>0 { return "unclosed alternate group; missing '}' (escape it with '[{]')" }
    ""
}
pub fn search(p: str,t: str) -> bool {
    var budget = 255
    if str.starts_with(p,"/") { return matches(p,str.strip_prefix(t,"/"),t,0,mut budget) }
    matches(p,t,t,0,mut budget)
}
fn wild(p: str,t: str) -> bool {
    let m = str.len(p); let n = str.len(t)
    if !str.contains(p,"?") && !str.contains(p,"[") && !str.contains(p,"\\") {
        let star = str.find(p,"*")
        if star<0 { return p==t }
        if star==0 && str.rfind(p,"*")==0 && !str.contains(t,"/") { return str.ends_with(t,str.slice(p,1,m)) }
    }
    var row = Bytes.zeroed(n+1)
    row[0] = 1
    var pos = 0
    while pos<m {
        var b = str.byte_at(p,pos)
        pos += 1
        if b==42 {
            let start = pos-1
            while pos<m && str.byte_at(p,pos)==42 { pos += 1 }
            let globstar = pos-start>=2 && (start==0 || str.byte_at(p,start-1)==47) && (pos==m || str.byte_at(p,pos)==47)
            if globstar && pos<m {
                pos += 1
                var reach = false
                for j in 0..n {
                    if row[j]!=0 { reach = true }
                    if reach && str.byte_at(t,j)==47 { row[j+1] = 1 }
                }
            } else {
                for j in 0..n { if row[j]!=0 && (globstar || str.byte_at(t,j)!=47) { row[j+1] = 1 } }
            }
            continue
        }
        var any = b==63
        var cls = false
        var neg = false
        var left = pos
        var right = pos
        if b==92 && pos<m { b = str.byte_at(p,pos); pos += 1 }
        else if b==91 && pos<m {
            neg = str.byte_at(p,pos)==33 || str.byte_at(p,pos)==94
            if neg { left += 1 }
            right = class_end(p,left,m)
            if right>left { cls = true; pos = right+1 }
        }
        var j = n
        while j>0 {
            j -= 1
            let x = str.byte_at(t,j)
            var ok = b==x || (any && x!=47)
            if cls {
                var k = left
                var hit = false
                while k<right {
                    var a = str.byte_at(p,k); k += 1
                    if a==91 && k<right && str.byte_at(p,k)==58 {
                        let end = str.find_from(p,":]",k+1)
                        if end>k && end<right {
                            if posix(str.slice(p,k+1,end),x) { hit = true }
                            k = end+2; continue
                        }
                    }
                    if a==92 && k<right { a = str.byte_at(p,k); k += 1 }
                    if k+1<right && str.byte_at(p,k)==45 {
                        if x>=a && x<=str.byte_at(p,k+1) { hit = true }
                        k += 2
                    } else if a==x { hit = true }
                }
                ok = hit!=neg && x!=47
            }
            if ok { row[j+1] = row[j] } else { row[j+1] = 0 }
        }
        row[0] = 0
    }
    row[n]!=0
}
fn matches(p: str,rel: str,leaf: str,depth: i64,mut budget: i64) -> bool {
    if depth<32 && budget>0 && str.contains(p,"{") {
        var a = -1
        var i = 0
        let n = str.len(p)
        while i<n {
            let c = str.byte_at(p,i)
            if c==92 { i += 2; continue }
            if c==91 { let end = class_end(p,i+1,n); if end>i { i = end+1; continue } }
            if c==123 { a = i }
            if c==125 && a>=0 {
                let parts = str.split(str.slice(p,a+1,i),",")
                if parts.len()>1 && parts.len()<=budget+1 && n<=65536 {
                    budget -= parts.len()-1
                    let pre = str.slice(p,0,a); let post = str.slice(p,i+1,n)
                    for j in 0..parts.len() {
                        if matches(pre+parts.get(j)+post,rel,leaf,depth+1,mut budget) { return true }
                    }
                    return false
                }
                a = -1
            }
            i += 1
        }
    }
    if str.contains(p,"/") { return wild(str.strip_prefix(p,"/"),rel) }
    wild(p,leaf)
}
pub fn verdict(pattern: str,rel: str,leaf: str,dir: bool,cli: bool) -> i64 {
    let neg = str.starts_with(pattern,"!")
    if !dir && str.ends_with(pattern,"/") { return 0 }
    let p = str.strip_suffix(str.strip_prefix(pattern,"!"),"/")
    var budget = 255
    if !cli { budget = 0 }
    if p=="" || !matches(p,rel,leaf,0,mut budget) { return 0 }
    if neg { return -1 }
    1
}
