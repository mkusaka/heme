use std.str
use std.math
use std.simd.{u8x16,u8x32}
use std.collections.{StrMap}
use utf
use csv
use argv

fn out_push_json_range(mut out: Bytes,b: Bytes,a: i64,z: i64,first: i64) {
    out.push(34)
    var start = a
    for i in a..z {
        let c = b[i]
        if c >= 32 && c != 34 && c != 92 { continue }
        csv.append(out,b,start,i); start = i+1
        out.push(92)
        if c == 34 || c == 92 { out.push(c) } else if c == 10 { out.push(110) } else if c == 13 { out.push(114) } else if c == 9 { out.push(116) } else if c == 8 { out.push(98) } else if c == 12 { out.push(102) } else { out.push_str("u00"+utf.hex(c)) }
    }
    csv.append(out,b,start,z); out.push(34)
}
// Intern escaped keys, so even embedded NUL bytes survive StrVec storage.
pub fn disambiguate_headers(mut keys: StrVec,b: Bytes,sp: Vec[i64],mut reserved: StrMap) {
    var used = StrMap.new()
    var seen = StrMap.new()
    var tmp = Bytes.new()
    for j in 0..sp.len()/4 {
        let k = j*4
        csv.validate_field(b,sp[k],sp[k+1],sp[k+2])
        tmp.clear()
        out_push_json_range(tmp,b,sp[k],sp[k+1],sp[k+2])
        let name = tmp.slice_str(1,tmp.len()-2)
        keys.push(name); used.insert(name,1)
    }
    for j in 0..keys.len() {
        let name = keys.get(j)
        var n = seen.get_or(name,1)
        var cand = name
        if n > 1 {
            cand = name+"_"+str.from_i64(n)
            while used.get_or(cand,0) != 0 { n += 1; cand = name+"_"+str.from_i64(n) }
            used.insert(cand,1)
        }
        seen.insert(name,n+1)
        if str.starts_with(cand,"_extra_") { reserved.insert(cand,1) }
        keys.set(j,"\""+cand+"\":")
    }
}
// Fixed-width objects with JSON-ready value spans. Pack all punctuation
// between values with the escaped keys and allocate one row at a time.
fn object_line(mut out: Bytes,b: Bytes,keys: Bytes,offsets: Vec[i64],ends: Vec[i64],start: i64,width: i64) {
    var at = out.len()
    let size = ends[width-1]-start-(width-1)+offsets[width]+3
    // Overlapping stores: subsequent fragments overwrite the excess.
    out.reserve(size+32); out.set_len(at+size+32)
    var a = start
    for j in 0..width {
        let k = offsets[j]
        let len = offsets[j+1]-k
        if len <= 16 { u8x16.load(keys,k).store(out,at) } else { out.copy_from(at,keys,k,len) }
        at += len
        let z = ends[j]
        let quoted = b[a] == 34
        var end = z
        if quoted { a += 1; end -= 1 }
        if end-a <= 32 { u8x32.load(b,a).store(out,at) } else { out.copy_from(at,b,a,end-a) }
        at += end-a
        a = z+1
    }
    out[at] = 34; out[at+1] = 125; out[at+2] = 10
    out.set_len(at+3)
}
pub fn plain_objects(mut out: Bytes,mut b: Bytes,mut p: i64,mut line: i64,o: Vec[i64],names: StrVec) {
    let width = names.len()
    if width == 0 || o[19] != 0 || o[1] != 34 { return }
    var keys = Bytes.new()
    var offsets: Vec[i64] = Vec.new()
    var ends: Vec[i64] = Vec.zeroed(width)
    for j in 0..width {
        offsets.push(keys.len())
        if j == 0 { keys.push(123) } else { keys.push(34); keys.push(44) }
        keys.push_str(names.get(j)); keys.push(34)
    }
    offsets.push(keys.len())
    for i in 0..16 { keys.push(0) }
    let d = o[0]
    let limit = o[3]
    if d >= 128 { return }
    // Keep the simple scanner free of per-event quote transitions.
    // Restart the first non-ASCII or quoted record, not the whole file.
    var block = p
    var field = p
    var count = 0
    while block+64 <= b.len() {
        let x = u8x32.load(b,block)
        let lf = x.eq(u8x32.splat(10)).bitmask()
        if x.movemask() != 0 || x.eq(u8x32.splat(34)).any() { break }
        if x.lt(u8x32.splat(32)).bitmask() != lf || x.eq(u8x32.splat(92)).any() { return }
        var mask = x.eq(u8x32.splat(d)).bitmask() | lf
        while mask != 0 {
            let i = block+math.ctz(mask)
            mask = mask & (mask-1)
            if count >= width || i-field > limit { return }
            ends[count] = i; count += 1; field = i+1
            if b[i] == d { continue }
            if count != width || i == p { return }
            object_line(out,b,keys,offsets,ends,p,width)
            p = field; line += 1; count = 0
        }
        block += 32
    }
    if block+64 > b.len() { return }
    var pairs: Vec[i64] = Vec.new()
    var skip = -1
    var inside = false
    var validated = p
    var base = p
    var a = p
    var n = 0
    // Leave at least a vector readable beyond the last field start.
    while base+64 <= b.len() {
        let x = u8x32.load(b,base)
        let lf = x.eq(u8x32.splat(10)).bitmask()
        if x.lt(u8x32.splat(32)).bitmask() != lf || x.eq(u8x32.splat(92)).any() { return }
        // ASCII boundaries cannot split a valid multibyte unit.
        var high = x.movemask()
        while high != 0 {
            let pos = base+math.ctz(high)
            high = high & (high-1)
            if pos < validated { continue }
            let cp = utf.decode_utf8_unit(b,pos,b.len())
            if cp > 1114111 { return }
            validated = pos+utf.width(cp)
        }
        var mask = x.eq(u8x32.splat(d)).bitmask() | lf | x.eq(u8x32.splat(34)).bitmask()
        while mask != 0 {
            let i = base+math.ctz(mask)
            mask = mask & (mask-1)
            if b[i] == 34 {
                if i == skip { continue }
                if !inside {
                    if i != a { return }
                    inside = true
                } else if b[i+1] == 34 {
                    pairs.push(i); skip = i+1
                } else if b[i+1] == d || b[i+1] == 10 { inside = false }
                else { return }
                continue
            }
            if inside {
                if b[i] == 10 { return }
                continue
            }
            if n >= width || i-a > limit { return }
            ends[n] = i; n += 1; a = i+1
            if b[i] == d { continue }
            if n != width || i == p { return }
            // Only mutate committed rows: a CSV doubled quote and a
            // JSON escaped quote have the same length.
            for j in 0..pairs.len() { let at = pairs[j]; b[at] = 92 }
            pairs.clear()
            object_line(out,b,keys,offsets,ends,p,width)
            p = a; line += 1; n = 0
        }
        base += 32
    }
}
pub fn row(mut out: Bytes,b: Bytes,sp: Vec[i64],keys: StrVec,object: bool,reserved: StrMap) {
    var extra = 0
    var n = sp.len()/4
    if object { out.push(123); if keys.len() > n { n = keys.len() } } else { out.push(91) }
    for j in 0..n {
        if j > 0 { out.push(44) }
        if object {
            if j < keys.len() { out.push_str(keys.get(j)) } else {
                extra += 1
                while reserved.get_or("_extra_"+str.from_i64(extra),0) == 1 { extra += 1 }
                out.push_str("\"_extra_"+str.from_i64(extra)+"\":")
            }
        }
        let k = j*4
        if k < sp.len() { out_push_json_range(out,b,sp[k],sp[k+1],sp[k+2]) } else { out.push_str("\"\"") }
    }
    if object { out.push(125) } else { out.push(93) }
    out.push(10)
}
