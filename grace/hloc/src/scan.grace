use std.str
use lang

fn ws(b: i64) -> bool { b==32 || (b>=9 && b<=13) }
fn alpha(b: i64) -> bool { (b|32)>=97 && (b|32)<=122 }
// Blood's JS_CLS groups high bytes with identifiers for slash context.
fn js_word_byte(b: i64) -> bool { ident(b) || b==36 || b>=128 }
fn ident(b: i64) -> bool { alpha(b) || b==95 || (b>=48 && b<=57) }
fn at(d: Bytes,i: i64,s: str) -> bool {
    let n = str.len(s)
    if n==0 || i+n>d.len() { return false }
    for k in 0..n { if d[i+k]!=str.byte_at(s,k) { return false } }
    true
}
fn tag(d: Bytes,i: i64,s: str) -> bool {
    let n = str.len(s)
    if i+n>=d.len() { return false }
    for k in 0..n { if (d[i+k]|32)!=str.byte_at(s,k) { return false } }
    let b = d[i+n]
    ws(b) || b==47 || b==62
}
fn skip_char(d: Bytes,i: i64,end: i64) -> i64 {
    if i+2>=end { return i+1 }
    let c = d[i+1]
    if c!=92 && c!=39 && d[i+2]==39 { return i+3 }
    if c==92 || c>=128 {
        var j = i+2
        var lim = i+6
        if c==92 { j += 1; lim = i+13 }
        while j<end && j<lim {
            if d[j]==39 { return j+1 }
            if c==92 && ws(d[j]) { break }
            j += 1
        }
    }
    i+1
}
fn bracket(d: Bytes,i: i64,end: i64,c: i64) -> i64 {
    if i>=end || d[i]!=c { return 0 }
    var j = i+1
    while j<end && d[j]==61 && j-i<=65535 { j += 1 }
    if j<end && d[j]==c { return j-i+1 }
    0
}
fn hashes(d: Bytes,i: i64,lo: i64,swift: bool) -> i64 {
    var j = i
    while j>lo && d[j-1]==35 && i-j<65535 { j -= 1 }
    if swift { if j==i { return -1 }; return i-j }
    if j==lo || d[j-1]!=114 { return -1 }
    if j>lo+1 && ident(d[j-2]) {
        if (d[j-2]!=98 && d[j-2]!=99) || (j>lo+2 && ident(d[j-3])) { return -1 }
    }
    i-j
}
fn cpp_open(d: Bytes,i: i64,lo: i64,end: i64) -> i64 {
    if i==lo || d[i-1]!=82 { return 0 }
    var j = i-1
    if j>lo && (d[j-1]==117 || d[j-1]==85 || d[j-1]==76) { j -= 1 }
    else if j>=lo+2 && d[j-1]==56 && d[j-2]==117 { j -= 2 }
    if j>lo && ident(d[j-1]) { return 0 }
    j = i+1
    while j<end && j<=i+17 {
        if d[j]==40 { return j+1 }
        if d[j]<=32 || d[j]==41 || d[j]==92 { break }
        j += 1
    }
    0
}
fn regex_end(d: Bytes,i: i64,end: i64) -> i64 {
    var j = i+1
    var cls = false
    while j<end {
        let b = d[j]; j += 1
        if b==92 { j += 1 } else if b==91 { cls = true } else if b==93 { cls = false } else if b==47 && !cls { break }
    }
    j
}
// Keyword classes for slash context. Avoid allocating delimited search
// strings (and avoid materializing single-letter names altogether).
fn js_word(d: Bytes,start: i64,n: i64) -> i64 {
    if n<2 || n>10 { return 0 }
    let s = d.slice_str(start,n)
    if s=="return" || s=="throw" || s=="case" || s=="delete" || s=="typeof" || s=="void" || s=="new" || s=="yield" || s=="instanceof" { return 1 }
    if s=="await" { return 2 }
    if s=="in" { return 3 }
    if s=="of" { return 4 }
    if s=="else" || s=="do" { return 5 }
    if s=="default" { return 6 }
    if s=="extends" { return 7 }
    if s=="from" || s=="import" || s=="as" || s=="satisfies" { return 8 }
    if s=="export" { return 9 }
    if s=="function" || s=="class" { return 10 }
    if s=="if" || s=="while" || s=="with" || s=="switch" { return 11 }
    if s=="catch" { return 12 }
    if s=="for" { return 13 }
    if s=="try" || s=="finally" { return 14 }
    if s=="async" { return 15 }
    if s=="let" || s=="const" || s=="var" { return 16 }
    0
}
// YAML node: 0 line start, 1 ready, 2 plain, 3 closed, 4 property,
// 5 after indicator, 6..8 column-zero document dashes.
fn yaml_next(b: i64,n: i64,mut flow: i64) -> i64 {
    if ws(b) { if n<=1 || n==4 || n==5 || n==6 || n==8 { return 1 }; return 2 }
    if b==91 || b==123 { if n<=1 || flow>0 { flow += 1; return 1 } }
    if (b==93 || b==125) && flow>0 { flow -= 1; return 3 }
    if b==44 && flow>0 { return 1 }
    if n==4 { return 4 }
    if b==58 { if n==3 { return 1 }; return 5 }
    if b==45 { if n==0 { return 6 }; if n==6 || n==7 { return n+1 } }
    if n<=1 && (b==45 || b==63) { return 5 }
    if n<=1 && (b==33 || b==38) { return 4 }
    2
}
fn closer(s: str) -> str {
    if s=="/*" { return "*/" }
    if s=="<!--" { return "-->" }
    if s=="{-" { return "-}" }
    if s=="(*" { return "*)" }
    ""
}
// Counts order follows the report columns. Blank physical lines stay blank
// inside strings and block comments; code wins over a comment on the same line.
pub fn count_bytes(d: Bytes,id: i64,mut c: Vec[i64]) -> bool {
    if d.find_byte(0,0)>=0 { return false }
    c[0] = 1; c[5] = d.len()
    let flags = lang.flags(id)
    let line = lang.line(id)
    let block = lang.block(id)
    let close = closer(block)
    let openByte = str.byte_at(block,0)
    let closeByte = str.byte_at(close,0)
    let lineByte = str.byte_at(line,0)
    let lua = id==19
    let yaml = id==26
    let js = id>=2 && id<=5
    let jsx = id==3 || id==5
    let markup = id==21 || id==22
    var depth = 0
    var q = 0
    var triple = false
    var esc = false
    var raw = -1
    var delim = 0
    var size = 0
    var html = 0
    var flow = 0
    var rx = true
    var control = 0
    var member = false
    var statement = true
    var expressionBody = -1
    var afterDecl = false
    var exported = false
    var jsxDepth = 0
    // Group, control, for-LHS, object, block, JSX tag, type args, array.
    var frames: Vec[i64] = Vec.new()
    var level = 0
    var lo = 0
    if d.len()>=3 && d[0]==239 && d[1]==187 && d[2]==191 { lo = 3 }
    while lo<d.len() {
        var end = d.find_byte(10,lo)
        if end<0 { end = d.len() }
        var kind = 4
        var i = lo
        var seg = lo
        var node = 0
        var continued = false
        var kw = false
        while i<end {
            let b = d[i]
            if ws(b) {
                if yaml && q==0 { node = yaml_next(b,node,mut flow) }
                i += 1; continue
            }
            if depth>0 {
                if kind==4 { kind = 3 }
                if lua && b==93 && bracket(d,i,end,93)==size { depth = 0; i += size }
                else if b==closeByte && at(d,i,close) { depth -= 1; i += str.len(close) }
                else if b==openByte && (flags&1)!=0 && at(d,i,block) { depth += 1; i += str.len(block) }
                else { i += 1 }
                continue
            }
            if q!=0 {
                kind = 2
                if esc && b==92 { continued = i+1==end; i += 2; continue }
                if b!=q { i += 1; continue }
                if q==93 {
                    if bracket(d,i,end,93)!=size { i += 1; continue }
                    i += size
                } else if q==41 {
                    if i+size+1>=end || d[i+size+1]!=34 || !d.slice_eq(i+1,size,d,delim) { i += 1; continue }
                    i += size+2
                } else {
                    var len = 1
                    if triple {
                        while len<6 && i+len<end && d[i+len]==q { len += 1 }
                        if len<3 { i += 1; continue }
                        if len==6 || raw>=0 { len = 3 }
                    }
                    if raw>=0 {
                        var k = 0
                        while k<raw && i+len+k<end && d[i+len+k]==35 { k += 1 }
                        if k!=raw { i += 1; continue }
                        len += k
                    }
                    if yaml && q==39 && i+1<end && d[i+1]==39 { i += 2; continue }
                    i += len
                }
                seg = i; q = 0; node = 3; rx = false; statement = false; member = false; continue
            }
            // None of these bytes can start a delimiter in the plain
            // language families. Keep the common ASCII run in one loop.
            if !js && !yaml && !markup && ident(b) {
                kind = 2; i += 1
                while i<end && ident(d[i]) { i += 1 }
                continue
            }
            var prev = 32
            if i>lo { prev = d[i-1] }
            if b==openByte && html==0 && at(d,i,block) {
                var len = str.len(block)
                if lua { size = bracket(d,i+2,end,91); len = size+2 }
                if !lua || size>0 {
                    if kind==4 { kind = 3 }
                    depth = 1; i += len; continue
                }
            }
            if b==lineByte && at(d,i,line) && (!yaml || ws(prev)) && (id!=18 || ws(prev) || str.contains(";&|()<>",str.from_byte(prev))) {
                if kind==4 { kind = 3 }
                break
            }
            kind = 2
            if id==25 || id==28 { break }
            if (flags&32768)!=0 && b==92 { i += 2; continue }
            if markup {
                if b==60 && i+1<end {
                    let a = d[i+1]
                    if html==0 {
                        if tag(d,i+1,"script") { html = 2 } else if tag(d,i+1,"style") { html = 3 }
                        else if alpha(a) || a==47 || a==63 || (a==33 && i+2<end && alpha(d[i+2])) { html = 1 }
                    } else if a==47 && ((html==4 && tag(d,i+2,"script")) || (html==5 && tag(d,i+2,"style"))) { html = 1 }
                }
                if b==62 && html>=1 && html<=3 { if html==1 || prev==47 { html = 0 } else { html += 2 } }
                if html<1 || html>3 || (!ws(prev) && prev!=61) { i += 1; continue }
            }
            if yaml && !((b==34 || b==39) && node<=1) { node = yaml_next(b,node,mut flow); i += 1; continue }
            if lua && b==91 {
                size = bracket(d,i,end,91)
                if size>0 { q = 93; esc = false; i += size; continue }
            }
            if b==39 && (flags&16)!=0 { i = skip_char(d,i,end); continue }
            var top = -1
            if level>0 { top = frames[level-1] }
            if js && js_word_byte(b) {
                let start = i
                while i<end && js_word_byte(d[i]) { i += 1 }
                let word = js_word(d,start,i-start)
                kw = word>=1 && word<=9
                let value = !rx
                let decl = statement || exported || start==lo
                if !member && word==10 && !decl { expressionBody = level }
                if word!=2 || control!=2 { control = 0 }
                if !member && (word==11 || word==12) { control = 1 }
                if !member && word==13 { control = 2 }
                statement = !member && (word==5 || word==9 || word==12 || word==14)
                exported = word==9 || (word==6 && exported) || (word==15 && decl)
                rx = !member && (statement || (word>=1 && word<=6))
                if word==4 { rx = top==2 && value && !afterDecl && !member }
                if top==2 && rx && (word==4 || word==3) { frames[level-1] = 1 }
                afterDecl = top==2 && word==16
                member = false
                continue
            }
            if js && b==47 && rx && !(jsx && top==5) {
                i = regex_end(d,i,end); rx = false; statement = false; continue
            }
            if b==39 && (flags&65536)!=0 && (ident(prev) || (jsx && prev==36)) && !(jsx && kw) { i += 1; continue }
            if (b==34 && (flags&2)!=0) || (b==39 && (flags&4)!=0) || (b==96 && (flags&32)!=0) {
                q = b; raw = -1
                if js { rx = false; statement = false; member = false }
                if b==34 && (flags&2176)!=0 { raw = hashes(d,i,seg,id==13) }
                triple = (flags&256)!=0 && i+2<end && d[i+1]==b && d[i+2]==b
                esc = raw<0 && !(b==34 && (flags&8192)!=0) && !(b==39 && (flags&8)!=0) && !(b==96 && (flags&64)!=0)
                if id==8 {
                    let next = cpp_open(d,i,seg,end)
                    if next>0 { delim = i+1; size = next-delim-1; q = 41; esc = false; i = next; continue }
                }
                if triple { i += 3 } else { i += 1 }
                continue
            }
            if js {
                kw = false
                let allow = rx
                let stmt = statement
                member = b==46 || b==35; afterDecl = false; exported = false
                if b==41 || b==93 || b==59 || b==125 {
                    while top==5 || top==6 {
                        level -= 1; top = -1
                        if level>0 { top = frames[level-1] }
                    }
                }
                statement = b==59 || (b==58 && top!=3)
                // JS_CLS defaults unknown punctuation to Deny.
                rx = b==37 || b==38 || (b>=40 && b<=45) || b==47 || (b>=58 && b<=63) || b==91 || b==94 || b==123 || b==124 || b==126
                var push = -1
                if b==40 { push = control }
                else if b==91 { push = 7 }
                else if b==123 {
                    push = 4
                    if (allow && !stmt) || expressionBody==level || top==2 { push = 3 }
                    if expressionBody==level { expressionBody = -1 }
                    statement = true
                } else if b==41 || b==125 || b==93 {
                    let matched = (b==41 && top>=0 && top<=2) || (b==125 && (top==3 || top==4)) || (b==93 && top==7)
                    if matched { level -= 1 }
                    rx = matched && (top==1 || top==2 || top==4)
                    statement = rx
                } else if b==60 && jsx {
                    // AfterLt survives whitespace, including a line break.
                    var j = i+1
                    while j<d.len() && ws(d[j]) { j += 1 }
                    if top==6 || (top==5 && !allow) { push = 6 }
                    else if prev!=60 && j<d.len() && (alpha(d[j]) || d[j]>=128 || d[j]==95 || d[j]==36 || d[j]==62 || d[j]==47) {
                        if allow || (d[j]==47 && jsxDepth>0) {
                            push = 5
                            if d[j]==47 { jsxDepth -= 1 } else { jsxDepth += 1 }
                        }
                    }
                } else if b==62 && (top==5 || top==6) && prev!=61 {
                    if top==5 && prev==47 && i>lo+1 && d[i-2]!=60 && jsxDepth>0 { jsxDepth -= 1 }
                    level -= 1; rx = false
                } else if b==33 { rx = allow }
                else if (b==43 || b==45) && i+1<end && d[i+1]==b { i += 1; rx = false }
                if top==2 && (b==59 || b==61) { frames[level-1] = 1 }
                if push>=0 {
                    if level==frames.len() { frames.push(push) } else { frames[level] = push }
                    level += 1
                }
                control = 0
            }
            i += 1
        }
        if (flags&16384)!=0 && !continued && (q==34 || q==39) { q = 0 }
        c[1] += 1; c[kind] += 1
        lo = end+1
    }
    true
}
