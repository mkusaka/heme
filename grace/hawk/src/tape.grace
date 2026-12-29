use std.str
use std.collections.{StrMap}
use parser.{Program}
use syntax
use regex
use regex_ere
use record
use value

// Four words: opcode, destination, left, right. Branches store absolute PCs
// in the destination. Node numbers double as reusable temporary registers.
pub struct Code {
    pub words: Vec[i64], pub entry: Vec[i64], pub phase: Vec[i64], pub slots: StrMap,
    pub globals: Vec[i64], pub literals: Vec[i64], pub regexes: Vec[i64], pub ops: StrVec,
    pub tables: Vec[i64], pub offsets: Vec[i64], pub utf: bool,
    pub arrays: StrMap, pub capacity: i64, pub kinds: StrMap,
    pub scope: i64, pub size: Vec[i64], pub arity: Vec[i64], pub indirect: Vec[i64]
}
fn emit(mut t: Code, op: i64, d: i64, x: i64, y: i64) -> i64 {
    let j = t.words.len()
    t.words.push(op); t.words.push(d); t.words.push(x); t.words.push(y)
    j
}
fn patch(mut t: Code, j: i64) { t.words[j+1] = t.words.len() }
fn slot(mut t: Code, p: Program, i: i64) -> i64 {
    let s = value.raw(p.ops.get(i))
    var param = p.a[t.scope]
    var n = 0
    while param != 0 {
        n += 1
        if p.ops.get(param) == s { return 0-n }
        param = p.link[param]
    }
    let k = t.slots.get_or(s,0)
    if k > 0 { return k }
    t.slots.insert(s,i); t.globals.push(i)
    i
}
fn temp(mut t: Code,i: i64) -> i64 {
    if t.scope == 0 { return i }
    t.size[t.scope] = t.size[t.scope]+1
    0-t.size[t.scope]
}
fn scalar(op: str) -> bool { str.starts_with(op,"@") && !syntax.special(value.raw(op)) }
fn arithmetic(op: str) -> i64 {
    if op == "+" { return 1 }
    if op == "-" { return 2 }
    if op == "*" { return 3 }
    if op == "/" { return 4 }
    if op == "%" { return 5 }
    if op == "^" { return 6 }
    if op == "<" { return 7 }
    if op == "<=" { return 8 }
    if op == ">" { return 9 }
    if op == ">=" { return 10 }
    if op == "==" { return 11 }
    if op == "!=" { return 12 }
    0
}
fn lower(mut t: Code, p: Program, i: i64, stop: i64, again: i64) -> i64 {
    if i == 0 { return 0 }
    let op = p.ops.get(i)
    let a = p.a[i]; let b = p.b[i]; let c = p.c[i]
    let lhs = p.ops.get(a)
    if str.starts_with(op,"#") || str.starts_with(op,"\"") {
        t.literals.push(i); return i
    }
    if scalar(op) { return slot(mut t,p,i) }
    if op == "return" {
        let r = lower(mut t,p,a,stop,again)
        emit(mut t,21,r,0,0); return 0
    }
    let piping = op == "print" && b != 0 && p.ops.get(c) == "|" && str.starts_with(p.ops.get(b),"\"")
    let printing = ((op == "print" || op == "printf") && b == 0) || piping
    var id = 0
    if str.starts_with(op,"!") { id = p.funcs.get_or(value.raw(op),0) }
    if printing || (id > 0 && t.indirect[id] == 0) {
        var h = a
        if printing && lhs == "group" && p.link[a] == 0 { h = p.a[a] }
        var count = 0
        while h != 0 {
            let r = lower(mut t,p,h,stop,again)
            emit(mut t,19,r,0,0); count += 1; h = p.link[h]
        }
        if printing {
            if piping { emit(mut t,324,0,i,count); return 0 }
            var result = 0
            if op == "printf" { result = temp(mut t,i) }
            emit(mut t,22,result,i,count); return 0
        }
        let dst = temp(mut t,i)
        emit(mut t,20,dst,id,count); return dst
    }
    if op == "block" {
        var j = a
        while j != 0 { lower(mut t,p,j,stop,again); j = p.link[j] }
        return 0
    }
    if op == "for" && lhs == "in" && scalar(p.ops.get(p.a[a])) {
        let arr = p.b[a]; let name = value.raw(p.ops.get(arr))
        if !syntax.special(name) {
            let owner = t.arrays.get_or(name,arr); t.arrays.insert(name,owner); t.capacity = 4096
            let key = slot(mut t,p,p.a[a]); let cursor = temp(mut t,i); let limit = temp(mut t,a)
            emit(mut t,318,cursor,owner,limit)
            let start = emit(mut t,14,0,0,0); let end = emit(mut t,14,0,0,0)
            patch(mut t,start); let next = t.words.len()
            emit(mut t,319,cursor,key,limit); emit(mut t,14,end,0,0)
            lower(mut t,p,b,end,next); emit(mut t,14,next,0,0)
            patch(mut t,end); emit(mut t,320,limit,0,0); return 0
        }
    }
    if op == "while" || op == "do" || (op == "for" && lhs != "in") {
        var cond = a; var step = 0
        if op == "for" {
            lower(mut t,p,p.a[a],stop,again)
            cond = p.b[a]; step = p.c[a]
        }
        // Separate labels let break and continue branch before the end and
        // increment addresses are known. Only the initial entry skips them.
        let start = emit(mut t,14,0,0,0)
        let end = emit(mut t,14,0,0,0)
        let next = t.words.len()
        lower(mut t,p,step,end,next)
        if op != "do" { patch(mut t,start) }
        if cond != 0 {
            let guardReg = lower(mut t,p,cond,end,next)
            emit(mut t,15,end,guardReg,0)
        }
        if op == "do" { patch(mut t,start) }
        lower(mut t,p,b,end,next)
        emit(mut t,14,next,0,0); patch(mut t,end)
        return 0
    }
    if op == "break" && stop > 0 { emit(mut t,14,stop,0,0); return 0 }
    if op == "continue" && again > 0 { emit(mut t,14,again,0,0); return 0 }
    let dst = temp(mut t,i)
    if str.starts_with(op,"R") || ((op == "!gsub" || op == "!sub") && str.starts_with(lhs,"R")) {
        var pattern = op
        var kind = 49
        var replacement = 0
        if op == "!gsub" || op == "!sub" {
            pattern = lhs; replacement = p.link[a]; kind = 50
            if op == "!sub" { kind = 51 }
            let rhs = p.ops.get(replacement)
            if p.link[replacement] != 0 || !str.starts_with(rhs,"\"") || str.contains(rhs,"\\") { kind = 0 }
        }
        let pat = value.raw(pattern)
        if kind > 0 && regex_ere.error(pat,t.utf) == "" {
            let table = regex.byteTable(regex_ere.compile(pat,t.utf,false))
            // Internal NUL and C0 escapes use C0 01 and C0 02. Any
            // machine consuming one of 00..02 needs decoded offsets.
            var safe = table.len() > 0
            var row = 257
            while row < table.len()-1 {
                for ch in 0..3 { if table[row+table[ch]] != 0 { safe = false } }
                row += table[table.len()-1]
            }
            if safe {
                t.offsets[i] = t.tables.len()
                for word in table { t.tables.push(word) }
                if replacement > 0 { t.literals.push(replacement) }
                emit(mut t,kind,dst,i,replacement); return dst
            }
        }
    }
    if str.starts_with(op,"R") {
        // Literal cannot share its register with the predicate result.
        let key = p.ops.len()+t.regexes.len(); t.regexes.push(i)
        emit(mut t,326,dst,key,0); return dst
    }
    if op == "!split" {
        let array = p.link[a]
        let name = value.raw(p.ops.get(array))
        let sep = p.ops.get(p.link[array])
        if str.starts_with(sep,"\"") && str.len(sep) == 2 && !syntax.special(name) {
            let owner = t.arrays.get_or(name,array)
            t.arrays.insert(name,owner); t.capacity = 4096
            let arg = lower(mut t,p,a,stop,again)
            emit(mut t,54+str.byte_at(sep,1),dst,owner,arg)
            return dst
        }
    }
    if op == "!length" && a == 0 { emit(mut t,322,dst,0,0); return dst }
    if op == "in" && lhs != "group" && scalar(p.ops.get(b)) {
        let name = value.raw(p.ops.get(b)); let owner = t.arrays.get_or(name,b)
        t.arrays.insert(name,owner); t.capacity = 4096
        let key = lower(mut t,p,a,stop,again)
        emit(mut t,323,dst,owner,key); return dst
    }
    if op == "!length" && scalar(lhs) && t.kinds.get_or(value.raw(lhs),0) == 2 {
        let name = value.raw(lhs); let owner = t.arrays.get_or(name,a)
        t.arrays.insert(name,owner); t.capacity = 4096
        emit(mut t,321,dst,owner,0); return dst
    }
    if op == "@RSTART" || op == "@RLENGTH" {
        return slot(mut t,p,i)
    }
    if op == "!match" || op == "~" || op == "!~" || op == "!split" {
        var pat = b; var owner = 0; var kind = 310
        if op == "!~" { kind = 311 }
        if op == "!match" { pat = p.link[a]; kind = 312 }
        if op == "!split" {
            let array = p.link[a]; pat = p.link[array]
            let name = value.raw(p.ops.get(array))
            if syntax.special(name) { emit(mut t,18,dst,i,0); return dst }
            owner = t.arrays.get_or(name,array); t.arrays.insert(name,owner); t.capacity = 4096
            kind = 313
            if str.starts_with(p.ops.get(pat),"R") { kind = 314 }
        }
        let arg = lower(mut t,p,a,stop,again)
        emit(mut t,19,arg,0,0)
        if pat == 0 && op == "!split" { emit(mut t,325,dst,0,owner); return dst }
        var rx = pat
        if str.starts_with(p.ops.get(pat),"R") { t.literals.push(pat) }
        else { rx = lower(mut t,p,pat,stop,again) }
        emit(mut t,kind,dst,rx,owner); return dst
    }
    if op == "!tolower" || op == "!toupper" || op == "!sprintf" {
        var h = a; var count = 0
        while h != 0 {
            let arg = lower(mut t,p,h,stop,again)
            emit(mut t,19,arg,0,0); count += 1; h = p.link[h]
        }
        var kind = 315
        if op == "!toupper" { kind = 316 }
        if op == "!sprintf" { kind = 317 }
        emit(mut t,kind,dst,0,count); return dst
    }
    if op == "!index" || op == "!substr" {
        var h = a; var count = 0
        while h != 0 {
            let arg = lower(mut t,p,h,stop,again)
            emit(mut t,19,arg,0,0); count += 1; h = p.link[h]
        }
        var kind = 52
        if op == "!substr" { kind = 53 }
        emit(mut t,kind,dst,0,count); return dst
    }
    if op == "$" {
        let r = lower(mut t,p,a,stop,again)
        emit(mut t,43,dst,r,0); return dst
    }
    if op == "@NF" || op == "@NR" || op == "@FNR" {
        var kind = 44
        if op == "@NR" { kind = 45 }
        if op == "@FNR" { kind = 46 }
        emit(mut t,kind,dst,0,0); return dst
    }
    if op == "=" && lhs == "$" {
        let field = lower(mut t,p,p.a[a],stop,again)
        emit(mut t,13,dst,field,0)
        let r = lower(mut t,p,b,stop,again)
        emit(mut t,47,dst,r,0); return dst
    }
    if op == "getline" && b == 0 && scalar(lhs) {
        let r = slot(mut t,p,a)
        emit(mut t,48,dst,r,0); return dst
    }
    if op == "if" || op == "?" {
        let x = lower(mut t,p,a,stop,again)
        let skip = emit(mut t,15,0,x,0)
        let y = lower(mut t,p,b,stop,again)
        if op == "?" { emit(mut t,13,dst,y,0) }
        let done = emit(mut t,14,0,0,0); patch(mut t,skip)
        let z = lower(mut t,p,c,stop,again)
        if op == "?" { emit(mut t,13,dst,z,0) }
        patch(mut t,done); return dst
    }
    if op == "group" { return lower(mut t,p,a,stop,again) }
    if syntax.precedence(op) == 1 && scalar(lhs) {
        let d = slot(mut t,p,a)
        let y = lower(mut t,p,b,stop,again)
        if op == "=" { emit(mut t,13,d,y,0) }
        else { emit(mut t,arithmetic(str.slice(op,0,1)),d,d,y) }
        return d
    }
    if syntax.member(op,"++ -- u++ u--") && scalar(lhs) {
        let d = slot(mut t,p,a)
        var k = 16
        if str.ends_with(op,"--") { k = 17 }
        emit(mut t,k,dst,d,0)
        if str.starts_with(op,"u") { return d }
        return dst
    }
    // A single subscript can be evaluated directly. Composite keys and
    // built-in arrays use the dictionary operations (SUBSEP, ENVIRON).
    var sub = i
    var mode = 23
    if syntax.precedence(op) == 1 {
        sub = a; mode = 24
        if op != "=" { mode += arithmetic(str.slice(op,0,1)) }
    } else if syntax.member(op,"++ -- u++ u--") {
        sub = a; mode = 31
        if str.ends_with(op,"--") { mode += 1 }
        if str.starts_with(op,"u") { mode += 2 }
    }
    let target = p.ops.get(sub)
    if str.starts_with(target,"[") && p.link[p.a[sub]] == 0 && !syntax.special(value.raw(target)) {
        let name = value.raw(target)
        let owner = t.arrays.get_or(name,sub)
        t.arrays.insert(name,owner); t.capacity = 4096
        let key = lower(mut t,p,p.a[sub],stop,again)
        if mode == 23 || mode >= 31 { emit(mut t,mode,dst,owner,key) }
        else {
            emit(mut t,13,dst,key,0)
            let rhs = lower(mut t,p,b,stop,again)
            emit(mut t,mode,dst,owner,rhs)
        }
        return dst
    }
    if op == "&&" || op == "||" {
        let left = lower(mut t,p,a,stop,again)
        emit(mut t,35,dst,left,0)
        var branch = 15
        if op == "||" { branch = 36 }
        let skip = emit(mut t,branch,0,dst,0)
        let right = lower(mut t,p,b,stop,again)
        emit(mut t,35,dst,right,0); patch(mut t,skip); return dst
    }
    if op == "u!" || op == "u+" || op == "u-" || op == "!int" || (op == "!length" && a != 0 && (!str.starts_with(lhs,"@") || t.kinds.get_or(value.raw(lhs),0) != 2)) {
        let r = lower(mut t,p,a,stop,again)
        var kind = 37
        if op == "u+" { kind = 38 }
        if op == "u-" { kind = 39 }
        if op == "!int" { kind = 40 }
        if op == "!length" { kind = 41 }
        emit(mut t,kind,dst,r,0); return dst
    }
    var k = arithmetic(op)
    if op == "cat" { k = 42 }
    if k > 0 {
        var x = lower(mut t,p,a,stop,again)
        // A right operand with side effects can overwrite the left variable.
        let rhs = p.ops.get(b)
        if !scalar(rhs) && !str.starts_with(rhs,"#") && !str.starts_with(rhs,"\"") {
            emit(mut t,13,dst,x,0); x = dst
        }
        let y = lower(mut t,p,b,stop,again)
        emit(mut t,k,dst,x,y); return dst
    }
    emit(mut t,18,dst,i,0)
    dst
}
pub fn compile(p: Program,kinds: StrMap) -> Code {
    let n = p.ops.len()
    var t = Code { phase: Vec.zeroed(n), tables: Vec.new(), offsets: Vec.zeroed(n), utf: record.utf8(p.posix), arrays: StrMap.new(), capacity: 0, kinds: kinds, scope: 0, size: Vec.zeroed(n), arity: Vec.zeroed(n), indirect: Vec.zeroed(n), words: Vec.new(), entry: Vec.zeroed(p.ops.len()), slots: StrMap.new(), globals: Vec.new(), literals: Vec.new(), regexes: Vec.new(), ops: str.split("_ + - * / % ^ < <= > >= == !="," ") }
    for id in 1..n {
        if p.ops.get(id) != "function" { continue }
        var j = p.a[id]
        while j != 0 {
            if kinds.get_or(":" + str.from_i64(j),0) == 2 { t.indirect[id] = 1 }
            t.arity[id] = t.arity[id]+1; j = p.link[j]
        }
        t.size[id] = t.arity[id]
    }
    for id in 1..n {
        if p.ops.get(id) != "function" || t.indirect[id] != 0 { continue }
        t.scope = id; t.entry[id] = t.words.len()
        lower(mut t,p,p.b[id],0,0)
        emit(mut t,21,0,0,0)
    }
    t.scope = 0
    for id in p.rules {
        if p.ops.get(id) == "BEGIN" { t.phase[id] = 1 }
        if p.ops.get(id) == "END" { t.phase[id] = 2 }
        for j in 0..3 {
            var i = p.a[id]
            if j == 1 { i = p.b[id] }
            if j == 2 { i = p.c[id] }
            if i != 0 {
                t.entry[i] = t.words.len()
                let r = lower(mut t,p,i,0,0)
                emit(mut t,0,r,0,0)
            }
        }
    }
    t
}
