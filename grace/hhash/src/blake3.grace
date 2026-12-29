// BLAKE3. Four independent chunks per batch, one word per i32 lane.
use std.simd.{i32x4}
fn reset_cv(mut cv: Vec[i64]) {
    cv[0] = 0x6a09e667; cv[1] = 0xbb67ae85; cv[2] = 0x3c6ef372; cv[3] = 0xa54ff53a
    cv[4] = 0x510e527f; cv[5] = 0x9b05688c; cv[6] = 0x1f83d9ab; cv[7] = 0x5be0cd19
}

fn rotr(x: i64, k: i64) -> i64 { ((x >> k) | (x << (32-k))) & 0xffffffff }
fn compress_cv(mut cv: Vec[i64], m: Vec[i64], counter: i64, n: i64, flags: i64) {
    var m0 = m[0]
    var m1 = m[1]
    var m2 = m[2]
    var m3 = m[3]
    var m4 = m[4]
    var m5 = m[5]
    var m6 = m[6]
    var m7 = m[7]
    var m8 = m[8]
    var m9 = m[9]
    var m10 = m[10]
    var m11 = m[11]
    var m12 = m[12]
    var m13 = m[13]
    var m14 = m[14]
    var m15 = m[15]
    var v0 = cv[0]
    var v1 = cv[1]
    var v2 = cv[2]
    var v3 = cv[3]
    var v4 = cv[4]
    var v5 = cv[5]
    var v6 = cv[6]
    var v7 = cv[7]
    var v8 = 0x6a09e667
    var v9 = 0xbb67ae85
    var v10 = 0x3c6ef372
    var v11 = 0xa54ff53a
    var v12 = counter & 0xffffffff
    var v13 = counter >> 32
    var v14 = n
    var v15 = flags
    for r in 0..7 {
        // column 0
        v0 = (v0+v4+m0) & 0xffffffff
        v12 = rotr(v12^v0,16)
        v8 = (v8+v12) & 0xffffffff
        v4 = rotr(v4^v8,12)
        v0 = (v0+v4+m1) & 0xffffffff
        v12 = rotr(v12^v0,8)
        v8 = (v8+v12) & 0xffffffff
        v4 = rotr(v4^v8,7)
        // column 1
        v1 = (v1+v5+m2) & 0xffffffff
        v13 = rotr(v13^v1,16)
        v9 = (v9+v13) & 0xffffffff
        v5 = rotr(v5^v9,12)
        v1 = (v1+v5+m3) & 0xffffffff
        v13 = rotr(v13^v1,8)
        v9 = (v9+v13) & 0xffffffff
        v5 = rotr(v5^v9,7)
        // column 2
        v2 = (v2+v6+m4) & 0xffffffff
        v14 = rotr(v14^v2,16)
        v10 = (v10+v14) & 0xffffffff
        v6 = rotr(v6^v10,12)
        v2 = (v2+v6+m5) & 0xffffffff
        v14 = rotr(v14^v2,8)
        v10 = (v10+v14) & 0xffffffff
        v6 = rotr(v6^v10,7)
        // column 3
        v3 = (v3+v7+m6) & 0xffffffff
        v15 = rotr(v15^v3,16)
        v11 = (v11+v15) & 0xffffffff
        v7 = rotr(v7^v11,12)
        v3 = (v3+v7+m7) & 0xffffffff
        v15 = rotr(v15^v3,8)
        v11 = (v11+v15) & 0xffffffff
        v7 = rotr(v7^v11,7)
        // diagonal 0
        v0 = (v0+v5+m8) & 0xffffffff
        v15 = rotr(v15^v0,16)
        v10 = (v10+v15) & 0xffffffff
        v5 = rotr(v5^v10,12)
        v0 = (v0+v5+m9) & 0xffffffff
        v15 = rotr(v15^v0,8)
        v10 = (v10+v15) & 0xffffffff
        v5 = rotr(v5^v10,7)
        // diagonal 1
        v1 = (v1+v6+m10) & 0xffffffff
        v12 = rotr(v12^v1,16)
        v11 = (v11+v12) & 0xffffffff
        v6 = rotr(v6^v11,12)
        v1 = (v1+v6+m11) & 0xffffffff
        v12 = rotr(v12^v1,8)
        v11 = (v11+v12) & 0xffffffff
        v6 = rotr(v6^v11,7)
        // diagonal 2
        v2 = (v2+v7+m12) & 0xffffffff
        v13 = rotr(v13^v2,16)
        v8 = (v8+v13) & 0xffffffff
        v7 = rotr(v7^v8,12)
        v2 = (v2+v7+m13) & 0xffffffff
        v13 = rotr(v13^v2,8)
        v8 = (v8+v13) & 0xffffffff
        v7 = rotr(v7^v8,7)
        // diagonal 3
        v3 = (v3+v4+m14) & 0xffffffff
        v14 = rotr(v14^v3,16)
        v9 = (v9+v14) & 0xffffffff
        v4 = rotr(v4^v9,12)
        v3 = (v3+v4+m15) & 0xffffffff
        v14 = rotr(v14^v3,8)
        v9 = (v9+v14) & 0xffffffff
        v4 = rotr(v4^v9,7)
        let tmp0 = m0
        m0 = m2
        m2 = m3
        m3 = m10
        m10 = m12
        m12 = m9
        m9 = m11
        m11 = m5
        m5 = tmp0
        let tmp1 = m1
        m1 = m6
        m6 = m4
        m4 = m7
        m7 = m13
        m13 = m14
        m14 = m15
        m15 = m8
        m8 = tmp1
    }
    cv[0] = v0 ^ v8
    cv[1] = v1 ^ v9
    cv[2] = v2 ^ v10
    cv[3] = v3 ^ v11
    cv[4] = v4 ^ v12
    cv[5] = v5 ^ v13
    cv[6] = v6 ^ v14
    cv[7] = v7 ^ v15
}
// >> is arithmetic; clear sign extension for logical rotation.
fn rotate(x: i32x4, k: i64) -> i32x4 {
    ((x >> k) & i32x4.splat(0xffffffff >> k)) | (x << (32-k))
}
fn batch(data: Bytes, counter: i64, mut result: Vec[i64]) {
    var h0 = i32x4.splat(0x6a09e667)
    var h1 = i32x4.splat(0xbb67ae85)
    var h2 = i32x4.splat(0x3c6ef372)
    var h3 = i32x4.splat(0xa54ff53a)
    var h4 = i32x4.splat(0x510e527f)
    var h5 = i32x4.splat(0x9b05688c)
    var h6 = i32x4.splat(0x1f83d9ab)
    var h7 = i32x4.splat(0x5be0cd19)
    var counts = i32x4.splat(counter)
    counts = counts.with_lane(1,counter+1).with_lane(2,counter+2).with_lane(3,counter+3)
    for block in 0..16 {
        let pos = counter*1024 + block*64
        let flags = if block == 0 { 1 } else if block == 15 { 2 } else { 0 }
        var m0 = i32x4.splat(data.read_u32_le(pos+0))
        m0 = m0.with_lane(1,data.read_u32_le(pos+1024)).with_lane(2,data.read_u32_le(pos+2048)).with_lane(3,data.read_u32_le(pos+3072))
        var m1 = i32x4.splat(data.read_u32_le(pos+4))
        m1 = m1.with_lane(1,data.read_u32_le(pos+1028)).with_lane(2,data.read_u32_le(pos+2052)).with_lane(3,data.read_u32_le(pos+3076))
        var m2 = i32x4.splat(data.read_u32_le(pos+8))
        m2 = m2.with_lane(1,data.read_u32_le(pos+1032)).with_lane(2,data.read_u32_le(pos+2056)).with_lane(3,data.read_u32_le(pos+3080))
        var m3 = i32x4.splat(data.read_u32_le(pos+12))
        m3 = m3.with_lane(1,data.read_u32_le(pos+1036)).with_lane(2,data.read_u32_le(pos+2060)).with_lane(3,data.read_u32_le(pos+3084))
        var m4 = i32x4.splat(data.read_u32_le(pos+16))
        m4 = m4.with_lane(1,data.read_u32_le(pos+1040)).with_lane(2,data.read_u32_le(pos+2064)).with_lane(3,data.read_u32_le(pos+3088))
        var m5 = i32x4.splat(data.read_u32_le(pos+20))
        m5 = m5.with_lane(1,data.read_u32_le(pos+1044)).with_lane(2,data.read_u32_le(pos+2068)).with_lane(3,data.read_u32_le(pos+3092))
        var m6 = i32x4.splat(data.read_u32_le(pos+24))
        m6 = m6.with_lane(1,data.read_u32_le(pos+1048)).with_lane(2,data.read_u32_le(pos+2072)).with_lane(3,data.read_u32_le(pos+3096))
        var m7 = i32x4.splat(data.read_u32_le(pos+28))
        m7 = m7.with_lane(1,data.read_u32_le(pos+1052)).with_lane(2,data.read_u32_le(pos+2076)).with_lane(3,data.read_u32_le(pos+3100))
        var m8 = i32x4.splat(data.read_u32_le(pos+32))
        m8 = m8.with_lane(1,data.read_u32_le(pos+1056)).with_lane(2,data.read_u32_le(pos+2080)).with_lane(3,data.read_u32_le(pos+3104))
        var m9 = i32x4.splat(data.read_u32_le(pos+36))
        m9 = m9.with_lane(1,data.read_u32_le(pos+1060)).with_lane(2,data.read_u32_le(pos+2084)).with_lane(3,data.read_u32_le(pos+3108))
        var m10 = i32x4.splat(data.read_u32_le(pos+40))
        m10 = m10.with_lane(1,data.read_u32_le(pos+1064)).with_lane(2,data.read_u32_le(pos+2088)).with_lane(3,data.read_u32_le(pos+3112))
        var m11 = i32x4.splat(data.read_u32_le(pos+44))
        m11 = m11.with_lane(1,data.read_u32_le(pos+1068)).with_lane(2,data.read_u32_le(pos+2092)).with_lane(3,data.read_u32_le(pos+3116))
        var m12 = i32x4.splat(data.read_u32_le(pos+48))
        m12 = m12.with_lane(1,data.read_u32_le(pos+1072)).with_lane(2,data.read_u32_le(pos+2096)).with_lane(3,data.read_u32_le(pos+3120))
        var m13 = i32x4.splat(data.read_u32_le(pos+52))
        m13 = m13.with_lane(1,data.read_u32_le(pos+1076)).with_lane(2,data.read_u32_le(pos+2100)).with_lane(3,data.read_u32_le(pos+3124))
        var m14 = i32x4.splat(data.read_u32_le(pos+56))
        m14 = m14.with_lane(1,data.read_u32_le(pos+1080)).with_lane(2,data.read_u32_le(pos+2104)).with_lane(3,data.read_u32_le(pos+3128))
        var m15 = i32x4.splat(data.read_u32_le(pos+60))
        m15 = m15.with_lane(1,data.read_u32_le(pos+1084)).with_lane(2,data.read_u32_le(pos+2108)).with_lane(3,data.read_u32_le(pos+3132))
        var v0 = h0
        var v1 = h1
        var v2 = h2
        var v3 = h3
        var v4 = h4
        var v5 = h5
        var v6 = h6
        var v7 = h7
        var v8 = i32x4.splat(0x6a09e667)
        var v9 = i32x4.splat(0xbb67ae85)
        var v10 = i32x4.splat(0x3c6ef372)
        var v11 = i32x4.splat(0xa54ff53a)
        var v12 = counts
        var v13 = i32x4.splat(counter >> 32)
        var v14 = i32x4.splat(64)
        var v15 = i32x4.splat(flags)
        for r in 0..7 {
            // column 0
            v0 = v0+v4+m0
            v12 = rotate(v12^v0,16)
            v8 = v8+v12
            v4 = rotate(v4^v8,12)
            v0 = v0+v4+m1
            v12 = rotate(v12^v0,8)
            v8 = v8+v12
            v4 = rotate(v4^v8,7)
            // column 1
            v1 = v1+v5+m2
            v13 = rotate(v13^v1,16)
            v9 = v9+v13
            v5 = rotate(v5^v9,12)
            v1 = v1+v5+m3
            v13 = rotate(v13^v1,8)
            v9 = v9+v13
            v5 = rotate(v5^v9,7)
            // column 2
            v2 = v2+v6+m4
            v14 = rotate(v14^v2,16)
            v10 = v10+v14
            v6 = rotate(v6^v10,12)
            v2 = v2+v6+m5
            v14 = rotate(v14^v2,8)
            v10 = v10+v14
            v6 = rotate(v6^v10,7)
            // column 3
            v3 = v3+v7+m6
            v15 = rotate(v15^v3,16)
            v11 = v11+v15
            v7 = rotate(v7^v11,12)
            v3 = v3+v7+m7
            v15 = rotate(v15^v3,8)
            v11 = v11+v15
            v7 = rotate(v7^v11,7)
            // diagonal 0
            v0 = v0+v5+m8
            v15 = rotate(v15^v0,16)
            v10 = v10+v15
            v5 = rotate(v5^v10,12)
            v0 = v0+v5+m9
            v15 = rotate(v15^v0,8)
            v10 = v10+v15
            v5 = rotate(v5^v10,7)
            // diagonal 1
            v1 = v1+v6+m10
            v12 = rotate(v12^v1,16)
            v11 = v11+v12
            v6 = rotate(v6^v11,12)
            v1 = v1+v6+m11
            v12 = rotate(v12^v1,8)
            v11 = v11+v12
            v6 = rotate(v6^v11,7)
            // diagonal 2
            v2 = v2+v7+m12
            v13 = rotate(v13^v2,16)
            v8 = v8+v13
            v7 = rotate(v7^v8,12)
            v2 = v2+v7+m13
            v13 = rotate(v13^v2,8)
            v8 = v8+v13
            v7 = rotate(v7^v8,7)
            // diagonal 3
            v3 = v3+v4+m14
            v14 = rotate(v14^v3,16)
            v9 = v9+v14
            v4 = rotate(v4^v9,12)
            v3 = v3+v4+m15
            v14 = rotate(v14^v3,8)
            v9 = v9+v14
            v4 = rotate(v4^v9,7)
            let tmp0 = m0
            m0 = m2
            m2 = m3
            m3 = m10
            m10 = m12
            m12 = m9
            m9 = m11
            m11 = m5
            m5 = tmp0
            let tmp1 = m1
            m1 = m6
            m6 = m4
            m4 = m7
            m7 = m13
            m13 = m14
            m14 = m15
            m15 = m8
            m8 = tmp1
        }
        h0 = v0 ^ v8
        h1 = v1 ^ v9
        h2 = v2 ^ v10
        h3 = v3 ^ v11
        h4 = v4 ^ v12
        h5 = v5 ^ v13
        h6 = v6 ^ v14
        h7 = v7 ^ v15
    }
    for lane in 0..4 {
        result[lane*8+0] = h0.lane(lane) & 0xffffffff
        result[lane*8+1] = h1.lane(lane) & 0xffffffff
        result[lane*8+2] = h2.lane(lane) & 0xffffffff
        result[lane*8+3] = h3.lane(lane) & 0xffffffff
        result[lane*8+4] = h4.lane(lane) & 0xffffffff
        result[lane*8+5] = h5.lane(lane) & 0xffffffff
        result[lane*8+6] = h6.lane(lane) & 0xffffffff
        result[lane*8+7] = h7.lane(lane) & 0xffffffff
    }
}
fn blake3_chunk_cv(data: Bytes, counter: i64, end: i64, root: i64, mut cv: Vec[i64], mut m: Vec[i64]) {
    reset_cv(mut cv)
    var pos = counter * 1024
    var flags = 1
    loop {
        var n = end - pos
        if n > 64 { n = 64 } else { flags = flags | 2 | root }
        if n == 64 {
            for j in 0..16 { m[j] = data.read_u32_le(pos + j*4) }
        } else {
            for j in 0..16 { m[j] = 0 }
            for j in 0..n { m[j/4] = m[j/4] | (data[pos+j] << ((j%4)*8)) }
        }
        compress_cv(mut cv,m,counter,n,flags)
        pos += n
        if pos == end { break }
        flags = 0
    }
}
fn blake3_parent_cv(stack: Vec[i64], depth: i64, root: i64, mut cv: Vec[i64], mut m: Vec[i64]) {
    for j in 0..8 { m[j] = stack[depth*8+j]; m[8+j] = cv[j] }
    reset_cv(mut cv)
    compress_cv(mut cv,m,0,64,4 | root)
}
pub fn blake3(data: Bytes) -> Bytes {
    var cv: Vec[i64] = Vec.zeroed(8)
    var m: Vec[i64] = Vec.zeroed(16)
    var group: Vec[i64] = Vec.zeroed(32)
    var lane = 4
    var stack: Vec[i64] = Vec.zeroed(432)
    var depth = 0
    var counter = 0
    // b3_tree_push: merge equal subtrees on each carry in the chunk count.
    while (counter+1)*1024 < data.len() {
        // Leave the final (possibly full) chunk for ROOT handling.
        if lane == 4 && (counter+4)*1024 < data.len() {
            batch(data,counter,mut group)
            lane = 0
        }
        if lane < 4 {
            for j in 0..8 { cv[j] = group[lane*8+j] }
            lane += 1
        } else {
            blake3_chunk_cv(data,counter,(counter+1)*1024,0,mut cv,mut m)
        }
        counter += 1
        var size = counter
        while (size & 1) == 0 {
            depth -= 1
            blake3_parent_cv(stack,depth,0,mut cv,mut m)
            size = size >> 1
        }
        for j in 0..8 { stack[depth*8+j] = cv[j] }
        depth += 1
    }
    // Only the last compression gets ROOT.
    blake3_chunk_cv(data,counter,data.len(),if depth == 0 { 8 } else { 0 },mut cv,mut m)
    while depth > 0 {
        depth -= 1
        blake3_parent_cv(stack,depth,if depth == 0 { 8 } else { 0 },mut cv,mut m)
    }
    var out = Bytes.new()
    for i in 0..32 { out.push((cv[i/4] >> ((i%4)*8)) & 255) }
    out
}
