use regex
use regex_ere
use tagged

// Four compiled EREs, each with its own bounded transition cache. The
// decoded subject and result spans are shared across all call sites.
struct Machine {
    pub key: Bytes, pub r: Vec[i64], pub guards: Vec[i64], pub states: Vec[i64],
    pub index: Vec[i64], pub code: Vec[i64], pub seen: Vec[i64], pub dest: Vec[i64],
    pub rows: Vec[i64], pub best: Vec[i64]
}
pub struct Cache {
    pub a: Machine, pub b: Machine, pub c: Machine, pub d: Machine,
    pub next: i64, pub subject: Bytes, pub offsets: Vec[i64], pub spans: Vec[i64]
}
fn machine() -> Machine {
    Machine { key: Bytes.new(), r: Vec.new(), guards: Vec.new(), states: Vec.new(), index: Vec.new(), code: Vec.new(), seen: Vec.new(), dest: Vec.new(), rows: Vec.new(), best: Vec.new() }
}
pub fn init() -> Cache {
    Cache { a: machine(), b: machine(), c: machine(), d: machine(), next: 0, subject: Bytes.new(), offsets: Vec.new(), spans: Vec.new() }
}
fn same(m: Machine,t: Bytes,p: i64,n: i64) -> bool {
    m.r.len() > 0 && m.key.len() == n && t.slice_eq(p,n,m.key,0)
}
fn prepare(mut m: Machine,t: Bytes,p: i64,n: i64,utf: bool) -> str {
    let pat = t.slice_str(p,n)
    let err = regex_ere.error(pat,utf)
    if err != "" { return err }
    let r = regex_ere.compile(pat,utf,false)
    m.r.clear(); for x in r { m.r.push(x) }
    m.key.clear(); m.key.reserve(n); m.key.set_len(n); m.key.copy_from(0,t,p,n)
    m.guards.clear(); var pc = r[15]
    while pc < r.len() { if r[pc] == 24 { m.guards.push(r[pc+1]) }; pc += 6 }
    m.states.clear(); m.states.push(0); m.states.push(0)
    m.code.clear(); m.code.push(0)
    m.index.clear(); for j in 0..4352 { m.index.push(0) }
    m.seen.clear(); m.rows.clear()
    for j in 0..(r.len()-r[15]) {
        m.seen.push(0); for k in 0..4 { m.rows.push(0) }
    }
    ""
}
fn scan(mut m: Machine,t: Bytes,offsets: Vec[i64],all: bool,mut spans: Vec[i64]) {
    var at = 0
    if m.r[3] != 0 { return }
    while at <= t.len() && t.len()-at >= m.r[17] {
        if m.r[6] == 0 {
            let result = regex.find(m.r,t,at,t.len())
            m.best.clear(); for x in result { m.best.push(x) }
        } else {
            tagged.find(m.r,t,at,2,true,m.guards,mut m.states,mut m.index,mut m.code,mut m.seen,mut m.dest,mut m.rows,mut m.best)
        }
        if m.best.len() == 0 { break }
        let lo = m.best[0]; let hi = m.best[1]
        if all && lo == hi { at = hi+1; continue }
        if offsets.len() == 0 { spans.push(lo); spans.push(hi) }
        else { spans.push(offsets[lo]); spans.push(offsets[hi]) }
        if !all { break }; at = hi
    }
}
pub fn search(mut c: Cache,t: Bytes,start: i64,len: i64,p: i64,n: i64,utf: bool,all: bool) -> str {
    var id = 0
    if same(c.a,t,p,n) { id = 1 } else if same(c.b,t,p,n) { id = 2 }
    else if same(c.c,t,p,n) { id = 3 } else if same(c.d,t,p,n) { id = 4 }
    if id == 0 {
        id = c.next+1; c.next = id & 3
        var err = ""
        if id == 1 { err = prepare(mut c.a,t,p,n,utf) }
        if id == 2 { err = prepare(mut c.b,t,p,n,utf) }
        if id == 3 { err = prepare(mut c.c,t,p,n,utf) }
        if id == 4 { err = prepare(mut c.d,t,p,n,utf) }
        if err != "" { return err }
    }
    c.subject.clear(); c.subject.reserve(len); c.subject.set_len(len); c.subject.copy_from(0,t,start,len)
    c.spans.clear(); c.offsets.clear()
    if c.subject.find_byte(192,0) >= 0 {
        c.subject.clear(); var j = 0
        while j < len {
            c.offsets.push(j); let x = t[start+j]; j += 1
            if x == 192 && j < len { c.subject.push((t[start+j]-1)*192); j += 1 } else { c.subject.push(x) }
        }
        c.offsets.push(len)
    }
    if id == 1 { scan(mut c.a,c.subject,c.offsets,all,mut c.spans) }
    if id == 2 { scan(mut c.b,c.subject,c.offsets,all,mut c.spans) }
    if id == 3 { scan(mut c.c,c.subject,c.offsets,all,mut c.spans) }
    if id == 4 { scan(mut c.d,c.subject,c.offsets,all,mut c.spans) }
    ""
}
