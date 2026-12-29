use sort_io
use compare
use std.hint
use std.bits
use std.simd.{u8x16,u8x32}
use std.fs
// Stable LSD: a biased unsigned key in the high word, row location below.
// Build all three histograms together; the last pass consumes only ten bits.
fn scatter(a: Vec[i64], mut b: Vec[i64], mut counts: Vec[i64], shift: i64, base: i64, mask: i64) {
    var sum = 0
    for j in base..(base+mask+1) {
        let n = counts[j]
        counts[j] = sum
        sum += n
    }
    for i in 0..a.len() {
        let v = a[i]
        let j = base+((v >> shift) & mask)
        let at = counts[j]
        b[at] = v
        counts[j] = at+1
    }
}
fn distribute(mut a: Vec[i64], mut b: Vec[i64]) {
    var counts: Vec[i64] = Vec.zeroed(5120)
    for i in 0..a.len() {
        let v = a[i]
        counts[(v >> 32) & 2047] += 1
        counts[2048+((v >> 43) & 2047)] += 1
        counts[4096+((v >> 54) & 1023)] += 1
    }
    scatter(a,b,counts,32,0,2047)
    scatter(b,a,counts,43,2048,2047)
    scatter(a,b,counts,54,4096,1023)
}
// Only canonical integers: then numeric equality implies byte equality too.
fn integers(d: Bytes, term: i64, mut a: Vec[i64]) -> bool {
    var p = 0
    while p<d.len() {
        let start = p
        var minus = 0
        if d[p]==45 { minus = 1 }
        p += minus
        if d[p]==48 && (minus!=0 || d[p+1]!=term) { return false }
        var val = 0
        if p+8<d.len() {
            // A non-digit differs in the high nibble or carries when
            // adding 6 to the low nibble. Zero-pad to eight digits.
            let word = d.read_u64_le(p)
            let low = word & 0x0f0f0f0f0f0f0f0f
            let bad = ((word ^ 0x3030303030303030) | (low+0x0606060606060606)) & 0xf0f0f0f0f0f0f0f0
            let n = bits.ctz(bad)>>3
            if n==0 { return false }
            p += n
            let x = low<<((8-n)*8)
            let pairs = (x & 0x000f000f000f000f)*10+((x>>8) & 0x000f000f000f000f)
            let quads = (pairs & 0x000000ff000000ff)*100+((pairs>>16) & 0x000000ff000000ff)
            val = (quads & 65535)*10000+(quads>>32)
        } else {
            let digits = p
            while d[p]>=48 && d[p]<=57 { val = val*10+d[p]-48; p += 1 }
            if digits==p { return false }
        }
        if d[p]!=term { return false }
        p += 1
        val = (val ^ (0-minus))+minus
        a.push(((val+2147483648)<<32) | (start<<4) | (p-start))
    }
    true
}
fn emit(d: Bytes, rows: Vec[i64], shift: i64, out: StrVec) with fs.Read + fs.Write {
    // Overlap the next destination. Reserve a tail for the last store;
    // never read past the input.
    var result = Bytes.with_capacity(d.len()+32)
    result.set_len(d.len()+32)
    let mask = (1<<shift)-1
    var at = 0
    for i in 0..rows.len() {
        if i+24<rows.len() { hint.prefetch_read(d,(rows[i+24] & 4294967295)>>shift) }
        let v = rows[i]
        let n = v & mask
        let p = (v & 4294967295)>>shift
        if shift==4 && p+16<=d.len() {
            u8x16.load(d,p).store(result,at)
        } else if n<=32 && p+32<=d.len() {
            u8x32.load(d,p).store(result,at)
        } else { result.copy_from(at,d,p,n) }
        at += n
    }
    result.set_len(at)
    sort_io.io_sink_finish(out,result)
}
// Refine equal packed keys in input order. Bail out to MSD on large
// collision chains rather than admitting quadratic insertion cost.
fn refine(d: Bytes, mut rows: Vec[i64], shift: i64, skip: i64, numeric: bool) -> bool {
    let mask = (1<<shift)-1
    var lo = 0
    for i in 1..rows.len() {
        let x = rows[i]
        if (x>>32)!=(rows[i-1]>>32) { lo = i; continue }
        // Long runs of identical records are cheap; bound shifts, not ties.
        let p = (x & 4294967295)>>shift
        var j = i
        while j>lo {
            let y = rows[j-1]
            let q = (y & 4294967295)>>shift
            var r = compare.cmp_bytes_fast(d,p+skip,p+(x & mask)-1,q+skip,q+(y & mask)-1)
            if numeric && d[p]==45 { r = 0-r }
            if r>=0 { break }
            if i-j>=64 { return false }
            rows[j] = y
            j -= 1
        }
        rows[j] = x
    }
    true
}
// Canonical fixed-point records: sign, integer width, then six leading
// bytes (nibbles suffice for digits and the point). Within a sign/width
// bucket the point is fixed, so full byte order resolves all collisions.
// 18 decimal digits have spacing > 1e-18 relative, wider than a 64-bit
// significand's rounding cell. Longer -g inputs need the exact converter.
fn decimals(d: Bytes, term: i64, general: bool, mut a: Vec[i64]) -> bool {
    var scale = 0
    let first = d.find_byte(term,0)
    var i = first
    while i>0 && d[i-1]!=46 { i -= 1 }
    if i>0 { scale = first-i+1 }
    var start = 0
    while start<d.len() {
        let end = d.find_byte(term,start)
        let n = end-start+1
        let neg = d[start]==45
        var p = start
        if neg { p += 1 }
        let point = end-scale
        let width = point-p
        if n>127 || width<1 || (scale>0 && d[point]!=46) { return false }
        var digits = end-p
        if scale>0 { digits -= 1 }
        if general && digits>18 { return false }
        if d[p]==48 {
            if width>1 { return false }
            if neg {
                var z = point+1
                while z<end && d[z]==48 { z += 1 }
                if z>=end { return false }
            }
        }
        var j = p
        while j<end {
            if j==point { j += 1; continue }
            if j+8<=point || (j>point && j+8<=end) {
                let w = d.read_u64_le(j)
                let low = w & 0x0f0f0f0f0f0f0f0f
                if (((w ^ 0x3030303030303030) | (low+0x0606060606060606)) & 0xf0f0f0f0f0f0f0f0)!=0 { return false }
                j += 8
            } else {
                if d[j]<48 || d[j]>57 { return false }
                j += 1
            }
        }
        var key = width
        for k in 0..6 {
            key = key<<4
            if p+k<end { key = key | (d[p+k] & 15) }
        }
        if neg { key = 0-key }
        a.push(((key+2147483648)<<32) | (start<<7) | n)
        start = end+1
    }
    true
}
// Adjacent fields: primary text with distinct initials, secondary signed
// decimal immediately before it. Check that initials identify whole keys.
fn fields(d: Bytes, o: Vec[i64], mut a: Vec[i64]) -> bool {
    let sep = o[1]
    let term = o[2]
    if sep<0 || sep==45 || sep==46 || (sep>=48 && sep<=57) { return false }
    var seen: Vec[i64] = Vec.zeroed(256)
    var start = 0
    while start<d.len() {
        var end = start
        var p = start
        var fieldEnd = start
        if start+32<=d.len() {
            let block = u8x32.load(d,start)
            let lines = block.eq(u8x32.splat(term)).bitmask()
            if lines==0 { return false }
            let width = bits.ctz(lines)
            end = start+width
            var separators = block.eq(u8x32.splat(sep)).bitmask() & ((1<<width)-1)
            for j in 1..o[15] {
                if separators==0 { return false }
                p = start+bits.ctz(separators)+1
                separators = separators & (separators-1)
            }
            if separators==0 { return false }
            fieldEnd = start+bits.ctz(separators)
            if (separators & (separators-1))!=0 { return false }
        } else {
            end = d.find_byte(term,start)
            for j in 1..o[15] {
                while p<end && d[p]!=sep { p += 1 }
                if p==end { return false }
                p += 1
            }
            fieldEnd = p
            while fieldEnd<end && d[fieldEnd]!=sep { fieldEnd += 1 }
        }
        let n = end+1-start
        let neg = d[p]==45
        if neg { p += 1 }
        // Fixed scale: align the point at byte four, remove it and
        // validate all seven remaining positions in parallel.
        let size = fieldEnd-p
        if size<5 || size>8 || fieldEnd+1>=end || d[fieldEnd-4]!=46 { return false }
        let aligned = (d.read_u64_le(p) ^ 0x3030303030303030)<<((8-size)*8)
        let x = (aligned & 0xffffff0000000000) | ((aligned & 4294967295)<<8)
        let low = x & 0x0f0f0f0f0f0f0f0f
        if ((x | (low+0x0606060606060606)) & 0xf0f0f0f0f0f0f0f0)!=0 { return false }
        let pairs = (x & 0x000f000f000f000f)*10+((x>>8) & 0x000f000f000f000f)
        let quads = (pairs & 0x000000ff000000ff)*100+((pairs>>16) & 0x000000ff000000ff)
        var v = (quads & 65535)*10000+(quads>>32)
        if v>8388607 { return false }
        if neg { v = 0-v }
        p = fieldEnd+1
        let c = d[p]
        if c==sep { return false }
        if start+32>d.len() {
            for j in p..end { if d[j]==sep { return false } }
        }
        let len = end-p
        if len>7 || end<8 { return false }
        let label = (d.read_u64_le(end-8) & (-1<<((8-len)*8))) | len
        let prior = seen[c]
        if prior==0 { seen[c] = label }
        else if prior!=label { return false }
        a.push((c<<56) | ((v+8388608)<<32) | (start<<6) | n)
        start = end+1
    }
    true
}
// Skip common whole words, then pack eight varying low nibbles. Validate
// both the prefix and all omitted high nibbles on every line.
fn prefixes(d: Bytes, term: i64, mut a: Vec[i64]) -> i64 {
    let second = d.find_byte(term,0)+1
    var off = 0
    while off+8<second && off<64 && d.read_u64_le(off)==d.read_u64_le(second+off) { off += 8 }
    // Sample for constant columns (e.g. punctuation) to save key bits.
    // Validate the inferred layout with two masked loads per record.
    var sample = 0
    var diff1 = 0
    var diff2 = 0
    for i in 0..64 {
        let end = d.find_byte(term,sample)
        if end-sample<off+16 { return -1 }
        diff1 = diff1 | (d.read_u64_le(sample+off) ^ d.read_u64_le(off))
        diff2 = diff2 | (d.read_u64_le(sample+off+8) ^ d.read_u64_le(off+8))
        sample = end+1
    }
    var mask1 = -1
    var mask2 = -1
    var cols: Vec[i64] = Vec.with_capacity(8)
    var skip = off
    for k in 0..16 {
        let shift = (k & 7)*8
        var diff = diff1
        if k>=8 { diff = diff2 }
        if ((diff>>shift) & 255)!=0 {
            cols.push(off+k)
            if k<8 { mask1 = mask1 ^ (15<<shift) } else { mask2 = mask2 ^ (15<<shift) }
            skip = off+k+1
            if cols.len()==8 { break }
        }
    }
    if cols.len()<8 { return -1 }
    if skip-off<=8 { mask2 = 0 }
    else if skip-off<16 { mask2 = mask2 & ((1<<((skip-off-8)*8))-1) }
    let first = d.read_u64_le(off) & mask1
    let secondWord = d.read_u64_le(off+8) & mask2
    var start = 0
    while start<d.len() {
        let end = d.find_byte(term,start)
        let n = end+1-start
        if n>127 || n<=off+16 { return -1 }
        var j = 0
        while j<off {
            if d.read_u64_le(j)!=d.read_u64_le(start+j) { return -1 }
            j += 8
        }
        if (d.read_u64_le(start+off) & mask1)!=first || (d.read_u64_le(start+off+8) & mask2)!=secondWord { return -1 }
        var key = 0
        for k in 0..8 {
            // Keep the Vec subscript separate from the Bytes load.
            let at = start+cols[k]
            key = (key<<4) | (d[at] & 15)
        }
        a.push((key<<32) | (start<<7) | n)
        start = end+1
    }
    skip
}
// Unseen transitions or a large alphabet: use raw big-endian prefixes.
// Zero padding may collide with a literal NUL; refinement includes length.
fn raw_keys(d: Bytes, term: i64, mut a: Vec[i64]) -> bool {
    var start = 0
    var i = 0
    while start<d.len() {
        let end = d.find_byte(term,start)
        let n = end-start+1
        if n>127 { return false }
        var k = 0
        if n>4 { k = bits.bswap32(d.read_u32_le(start)) }
        else {
            for j in start..end { k = (k<<8) | d[j] }
            k = k<<((5-n)*8)
        }
        let row = (k<<32) | (start<<7) | n
        if i<a.len() { a[i] = row } else { a.push(row) }
        i += 1
        start = end+1
    }
    true
}
// Learn a small alphabet for each preceding byte. Give end-of-record
// rank zero; code widths are identical up to the first differing byte.
// Missing transitions invalidate the guess, never the ordering.
fn bytes_key(d: Bytes, term: i64, mut a: Vec[i64]) -> bool {
    var table: Vec[i64] = Vec.zeroed(65536)
    var prev = term<<8
    var sample = d.len()
    if sample>32768 { sample = 32768 }
    for i in 0..sample {
        let c = d[i]
        table[prev+c] = 1
        prev = c<<8
    }
    for row in 0..256 {
        let base = row<<8
        var rank = 0
        for c in 0..256 {
            if c!=term && table[base+c]!=0 { rank += 1; table[base+c] = rank }
        }
        if rank>127 { return raw_keys(d,term,a) }
        let width = 64-bits.clz(rank)
        for c in 0..256 {
            if table[base+c]!=0 { table[base+c] = (width<<8) | table[base+c] }
        }
    }
    var start = 0
    while start<d.len() {
        let end = d.find_byte(term,start)
        let n = end-start+1
        if n>127 { return false }
        prev = term<<8
        var k = 0
        var left = 32
        var p = start
        while p<end && left>0 {
            let c = d[p]
            let item = table[prev+c]
            if item==0 { return raw_keys(d,term,a) }
            let width = item>>8
            k = (k<<width) | (item & 255)
            left -= width
            prev = c<<8
            p += 1
        }
        if left<0 { k = k>>(0-left) } else { k = k<<left }
        a.push((k<<32) | (start<<7) | n)
        start = end+1
    }
    true
}
// These encodings admit only rows for which equal keys after refinement
// imply identical records. Hence reversing ties and dropping copies is safe.
pub fn whole(d: Bytes, o: Vec[i64], count: i64, out: StrVec) -> bool with fs.Read + fs.Write {
    if count<4096 || d.len()>33554432 || o[3]!=0 || o[6]!=0 || o.len()!=15 { return false }
    if o[10]!=1 || o[11]!=0 || o[12]!=0 { return false }
    let mode = o[14] & -513
    var a: Vec[i64] = Vec.with_capacity(count)
    if mode==4 || mode==64 {
        if !decimals(d,o[2],mode==4,a) { return false }
    } else if mode==0 {
        if !bytes_key(d,o[2],a) { return false }
    } else { return false }
    var b: Vec[i64] = Vec.zeroed(count)
    distribute(a,b)
    if !refine(d,b,7,0,mode!=0) { return false }
    if o[5]==0 && (o[14] & 512)==0 { emit(d,b,7,out); return true }
    var ordered: Vec[i64] = Vec.with_capacity(count)
    var prior = 0
    for i in 0..count {
        var j = i
        if (o[14] & 512)!=0 { j = count-1-i }
        let x = b[j]
        if o[5]!=0 && i>0 && (prior>>32)==(x>>32) && (prior & 127)==(x & 127) {
            let p = (x & 4294967295)>>7
            let q = (prior & 4294967295)>>7
            let size = x & 127
            if compare.cmp_bytes_fast(d,p,p+size,q,q+size)==0 { continue }
        }
        ordered.push(x)
        prior = x
    }
    emit(d,ordered,7,out)
    true
}
pub fn attempt(d: Bytes, o: Vec[i64], count: i64, out: StrVec) -> bool with fs.Read + fs.Write {
    if count<4096 || o[3]!=0 || o[5]!=0 || o[6]!=0 { return false }
    var shift = 4
    var skip = 0
    var a: Vec[i64] = Vec.with_capacity(count)
    if o.len()==15 && o[0]==64 && o[10]==1 && o[11]==0 && o[12]==0 && o[14]==64 && d.len()<=268435456 {
        if !integers(d,o[2],a) { return false }
    } else if o.len()==20 && o[0]==0 && d.len()<=67108864 {
        if o[10]-1!=o[15] || o[12]!=o[10] || o[17]!=o[15] || o[14]!=0 || o[19]!=64 { return false }
        if (o[11] | o[13] | o[16] | o[18])!=0 || !fields(d,o,a) { return false }
        shift = 6
    } else if o.len()==15 && o[0]==0 && o[10]==1 && o[11]==0 && o[12]==0 && o[14]==0 && d.len()<=33554432 {
        shift = 7
        skip = prefixes(d,o[2],a)
        if skip<0 { return false }
    } else { return false }
    var b: Vec[i64] = Vec.zeroed(count)
    distribute(a,b)
    if (shift==7 || (shift==6 && o[4]==0)) && !refine(d,b,shift,skip,false) { return false }
    emit(d,b,shift,out)
    true
}
