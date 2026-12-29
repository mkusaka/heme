// std/crypto/sha256.blood. Scalar replacement for crypto_sha256_blocks.
const MASK: i64 = 0xffffffff
fn rotr(x: i64, k: i64) -> i64 { (((x << 32) | x) >> k) & MASK }
fn schedule(old: i64, x: i64, z: i64, y: i64) -> i64 {
    let s0 = rotr(x,7) ^ rotr(x,18) ^ (x>>3)
    let s1 = rotr(y,17) ^ rotr(y,19) ^ (y>>10)
    (old + s0 + z + s1) & MASK
}
fn temp(h: i64, e: i64, f: i64, g: i64, k: i64, w: i64) -> i64 {
    let ch = g ^ (e & (f ^ g))
    h + (rotr(e,6) ^ rotr(e,11) ^ rotr(e,25)) + ch + k + w
}
fn sigma_maj(a: i64, b: i64, c: i64) -> i64 {
    let maj = (a & b) ^ (c & (a ^ b))
    (rotr(a,2) ^ rotr(a,13) ^ rotr(a,22)) + maj
}
fn sha256_blocks(mut st: Vec[i64], data: Bytes) {
    var at = 0
    while at + 64 <= data.len() {

        var a = st[0] & MASK; var b = st[1] & MASK; var c = st[2] & MASK; var d = st[3] & MASK
        var e = st[4] & MASK; var f = st[5] & MASK; var g = st[6] & MASK; var h = st[7] & MASK
        // The 16-word rolling schedule and eight state words stay in locals.
        // Each round overwrites d and h; the next round rotates the names.
        var w0 = data.read_u32_be(at+0)
        let t0 = temp(h,e,f,g,0x428a2f98,w0)
        d = (d+t0) & MASK; h = (t0+sigma_maj(a,b,c)) & MASK
        var w1 = data.read_u32_be(at+4)
        let t1 = temp(g,d,e,f,0x71374491,w1)
        c = (c+t1) & MASK; g = (t1+sigma_maj(h,a,b)) & MASK
        var w2 = data.read_u32_be(at+8)
        let t2 = temp(f,c,d,e,0xb5c0fbcf,w2)
        b = (b+t2) & MASK; f = (t2+sigma_maj(g,h,a)) & MASK
        var w3 = data.read_u32_be(at+12)
        let t3 = temp(e,b,c,d,0xe9b5dba5,w3)
        a = (a+t3) & MASK; e = (t3+sigma_maj(f,g,h)) & MASK
        var w4 = data.read_u32_be(at+16)
        let t4 = temp(d,a,b,c,0x3956c25b,w4)
        h = (h+t4) & MASK; d = (t4+sigma_maj(e,f,g)) & MASK
        var w5 = data.read_u32_be(at+20)
        let t5 = temp(c,h,a,b,0x59f111f1,w5)
        g = (g+t5) & MASK; c = (t5+sigma_maj(d,e,f)) & MASK
        var w6 = data.read_u32_be(at+24)
        let t6 = temp(b,g,h,a,0x923f82a4,w6)
        f = (f+t6) & MASK; b = (t6+sigma_maj(c,d,e)) & MASK
        var w7 = data.read_u32_be(at+28)
        let t7 = temp(a,f,g,h,0xab1c5ed5,w7)
        e = (e+t7) & MASK; a = (t7+sigma_maj(b,c,d)) & MASK
        var w8 = data.read_u32_be(at+32)
        let t8 = temp(h,e,f,g,0xd807aa98,w8)
        d = (d+t8) & MASK; h = (t8+sigma_maj(a,b,c)) & MASK
        var w9 = data.read_u32_be(at+36)
        let t9 = temp(g,d,e,f,0x12835b01,w9)
        c = (c+t9) & MASK; g = (t9+sigma_maj(h,a,b)) & MASK
        var w10 = data.read_u32_be(at+40)
        let t10 = temp(f,c,d,e,0x243185be,w10)
        b = (b+t10) & MASK; f = (t10+sigma_maj(g,h,a)) & MASK
        var w11 = data.read_u32_be(at+44)
        let t11 = temp(e,b,c,d,0x550c7dc3,w11)
        a = (a+t11) & MASK; e = (t11+sigma_maj(f,g,h)) & MASK
        var w12 = data.read_u32_be(at+48)
        let t12 = temp(d,a,b,c,0x72be5d74,w12)
        h = (h+t12) & MASK; d = (t12+sigma_maj(e,f,g)) & MASK
        var w13 = data.read_u32_be(at+52)
        let t13 = temp(c,h,a,b,0x80deb1fe,w13)
        g = (g+t13) & MASK; c = (t13+sigma_maj(d,e,f)) & MASK
        var w14 = data.read_u32_be(at+56)
        let t14 = temp(b,g,h,a,0x9bdc06a7,w14)
        f = (f+t14) & MASK; b = (t14+sigma_maj(c,d,e)) & MASK
        var w15 = data.read_u32_be(at+60)
        let t15 = temp(a,f,g,h,0xc19bf174,w15)
        e = (e+t15) & MASK; a = (t15+sigma_maj(b,c,d)) & MASK
        w0 = schedule(w0,w1,w9,w14)
        let t16 = temp(h,e,f,g,0xe49b69c1,w0)
        d = (d+t16) & MASK; h = (t16+sigma_maj(a,b,c)) & MASK
        w1 = schedule(w1,w2,w10,w15)
        let t17 = temp(g,d,e,f,0xefbe4786,w1)
        c = (c+t17) & MASK; g = (t17+sigma_maj(h,a,b)) & MASK
        w2 = schedule(w2,w3,w11,w0)
        let t18 = temp(f,c,d,e,0x0fc19dc6,w2)
        b = (b+t18) & MASK; f = (t18+sigma_maj(g,h,a)) & MASK
        w3 = schedule(w3,w4,w12,w1)
        let t19 = temp(e,b,c,d,0x240ca1cc,w3)
        a = (a+t19) & MASK; e = (t19+sigma_maj(f,g,h)) & MASK
        w4 = schedule(w4,w5,w13,w2)
        let t20 = temp(d,a,b,c,0x2de92c6f,w4)
        h = (h+t20) & MASK; d = (t20+sigma_maj(e,f,g)) & MASK
        w5 = schedule(w5,w6,w14,w3)
        let t21 = temp(c,h,a,b,0x4a7484aa,w5)
        g = (g+t21) & MASK; c = (t21+sigma_maj(d,e,f)) & MASK
        w6 = schedule(w6,w7,w15,w4)
        let t22 = temp(b,g,h,a,0x5cb0a9dc,w6)
        f = (f+t22) & MASK; b = (t22+sigma_maj(c,d,e)) & MASK
        w7 = schedule(w7,w8,w0,w5)
        let t23 = temp(a,f,g,h,0x76f988da,w7)
        e = (e+t23) & MASK; a = (t23+sigma_maj(b,c,d)) & MASK
        w8 = schedule(w8,w9,w1,w6)
        let t24 = temp(h,e,f,g,0x983e5152,w8)
        d = (d+t24) & MASK; h = (t24+sigma_maj(a,b,c)) & MASK
        w9 = schedule(w9,w10,w2,w7)
        let t25 = temp(g,d,e,f,0xa831c66d,w9)
        c = (c+t25) & MASK; g = (t25+sigma_maj(h,a,b)) & MASK
        w10 = schedule(w10,w11,w3,w8)
        let t26 = temp(f,c,d,e,0xb00327c8,w10)
        b = (b+t26) & MASK; f = (t26+sigma_maj(g,h,a)) & MASK
        w11 = schedule(w11,w12,w4,w9)
        let t27 = temp(e,b,c,d,0xbf597fc7,w11)
        a = (a+t27) & MASK; e = (t27+sigma_maj(f,g,h)) & MASK
        w12 = schedule(w12,w13,w5,w10)
        let t28 = temp(d,a,b,c,0xc6e00bf3,w12)
        h = (h+t28) & MASK; d = (t28+sigma_maj(e,f,g)) & MASK
        w13 = schedule(w13,w14,w6,w11)
        let t29 = temp(c,h,a,b,0xd5a79147,w13)
        g = (g+t29) & MASK; c = (t29+sigma_maj(d,e,f)) & MASK
        w14 = schedule(w14,w15,w7,w12)
        let t30 = temp(b,g,h,a,0x06ca6351,w14)
        f = (f+t30) & MASK; b = (t30+sigma_maj(c,d,e)) & MASK
        w15 = schedule(w15,w0,w8,w13)
        let t31 = temp(a,f,g,h,0x14292967,w15)
        e = (e+t31) & MASK; a = (t31+sigma_maj(b,c,d)) & MASK
        w0 = schedule(w0,w1,w9,w14)
        let t32 = temp(h,e,f,g,0x27b70a85,w0)
        d = (d+t32) & MASK; h = (t32+sigma_maj(a,b,c)) & MASK
        w1 = schedule(w1,w2,w10,w15)
        let t33 = temp(g,d,e,f,0x2e1b2138,w1)
        c = (c+t33) & MASK; g = (t33+sigma_maj(h,a,b)) & MASK
        w2 = schedule(w2,w3,w11,w0)
        let t34 = temp(f,c,d,e,0x4d2c6dfc,w2)
        b = (b+t34) & MASK; f = (t34+sigma_maj(g,h,a)) & MASK
        w3 = schedule(w3,w4,w12,w1)
        let t35 = temp(e,b,c,d,0x53380d13,w3)
        a = (a+t35) & MASK; e = (t35+sigma_maj(f,g,h)) & MASK
        w4 = schedule(w4,w5,w13,w2)
        let t36 = temp(d,a,b,c,0x650a7354,w4)
        h = (h+t36) & MASK; d = (t36+sigma_maj(e,f,g)) & MASK
        w5 = schedule(w5,w6,w14,w3)
        let t37 = temp(c,h,a,b,0x766a0abb,w5)
        g = (g+t37) & MASK; c = (t37+sigma_maj(d,e,f)) & MASK
        w6 = schedule(w6,w7,w15,w4)
        let t38 = temp(b,g,h,a,0x81c2c92e,w6)
        f = (f+t38) & MASK; b = (t38+sigma_maj(c,d,e)) & MASK
        w7 = schedule(w7,w8,w0,w5)
        let t39 = temp(a,f,g,h,0x92722c85,w7)
        e = (e+t39) & MASK; a = (t39+sigma_maj(b,c,d)) & MASK
        w8 = schedule(w8,w9,w1,w6)
        let t40 = temp(h,e,f,g,0xa2bfe8a1,w8)
        d = (d+t40) & MASK; h = (t40+sigma_maj(a,b,c)) & MASK
        w9 = schedule(w9,w10,w2,w7)
        let t41 = temp(g,d,e,f,0xa81a664b,w9)
        c = (c+t41) & MASK; g = (t41+sigma_maj(h,a,b)) & MASK
        w10 = schedule(w10,w11,w3,w8)
        let t42 = temp(f,c,d,e,0xc24b8b70,w10)
        b = (b+t42) & MASK; f = (t42+sigma_maj(g,h,a)) & MASK
        w11 = schedule(w11,w12,w4,w9)
        let t43 = temp(e,b,c,d,0xc76c51a3,w11)
        a = (a+t43) & MASK; e = (t43+sigma_maj(f,g,h)) & MASK
        w12 = schedule(w12,w13,w5,w10)
        let t44 = temp(d,a,b,c,0xd192e819,w12)
        h = (h+t44) & MASK; d = (t44+sigma_maj(e,f,g)) & MASK
        w13 = schedule(w13,w14,w6,w11)
        let t45 = temp(c,h,a,b,0xd6990624,w13)
        g = (g+t45) & MASK; c = (t45+sigma_maj(d,e,f)) & MASK
        w14 = schedule(w14,w15,w7,w12)
        let t46 = temp(b,g,h,a,0xf40e3585,w14)
        f = (f+t46) & MASK; b = (t46+sigma_maj(c,d,e)) & MASK
        w15 = schedule(w15,w0,w8,w13)
        let t47 = temp(a,f,g,h,0x106aa070,w15)
        e = (e+t47) & MASK; a = (t47+sigma_maj(b,c,d)) & MASK
        w0 = schedule(w0,w1,w9,w14)
        let t48 = temp(h,e,f,g,0x19a4c116,w0)
        d = (d+t48) & MASK; h = (t48+sigma_maj(a,b,c)) & MASK
        w1 = schedule(w1,w2,w10,w15)
        let t49 = temp(g,d,e,f,0x1e376c08,w1)
        c = (c+t49) & MASK; g = (t49+sigma_maj(h,a,b)) & MASK
        w2 = schedule(w2,w3,w11,w0)
        let t50 = temp(f,c,d,e,0x2748774c,w2)
        b = (b+t50) & MASK; f = (t50+sigma_maj(g,h,a)) & MASK
        w3 = schedule(w3,w4,w12,w1)
        let t51 = temp(e,b,c,d,0x34b0bcb5,w3)
        a = (a+t51) & MASK; e = (t51+sigma_maj(f,g,h)) & MASK
        w4 = schedule(w4,w5,w13,w2)
        let t52 = temp(d,a,b,c,0x391c0cb3,w4)
        h = (h+t52) & MASK; d = (t52+sigma_maj(e,f,g)) & MASK
        w5 = schedule(w5,w6,w14,w3)
        let t53 = temp(c,h,a,b,0x4ed8aa4a,w5)
        g = (g+t53) & MASK; c = (t53+sigma_maj(d,e,f)) & MASK
        w6 = schedule(w6,w7,w15,w4)
        let t54 = temp(b,g,h,a,0x5b9cca4f,w6)
        f = (f+t54) & MASK; b = (t54+sigma_maj(c,d,e)) & MASK
        w7 = schedule(w7,w8,w0,w5)
        let t55 = temp(a,f,g,h,0x682e6ff3,w7)
        e = (e+t55) & MASK; a = (t55+sigma_maj(b,c,d)) & MASK
        w8 = schedule(w8,w9,w1,w6)
        let t56 = temp(h,e,f,g,0x748f82ee,w8)
        d = (d+t56) & MASK; h = (t56+sigma_maj(a,b,c)) & MASK
        w9 = schedule(w9,w10,w2,w7)
        let t57 = temp(g,d,e,f,0x78a5636f,w9)
        c = (c+t57) & MASK; g = (t57+sigma_maj(h,a,b)) & MASK
        w10 = schedule(w10,w11,w3,w8)
        let t58 = temp(f,c,d,e,0x84c87814,w10)
        b = (b+t58) & MASK; f = (t58+sigma_maj(g,h,a)) & MASK
        w11 = schedule(w11,w12,w4,w9)
        let t59 = temp(e,b,c,d,0x8cc70208,w11)
        a = (a+t59) & MASK; e = (t59+sigma_maj(f,g,h)) & MASK
        w12 = schedule(w12,w13,w5,w10)
        let t60 = temp(d,a,b,c,0x90befffa,w12)
        h = (h+t60) & MASK; d = (t60+sigma_maj(e,f,g)) & MASK
        w13 = schedule(w13,w14,w6,w11)
        let t61 = temp(c,h,a,b,0xa4506ceb,w13)
        g = (g+t61) & MASK; c = (t61+sigma_maj(d,e,f)) & MASK
        w14 = schedule(w14,w15,w7,w12)
        let t62 = temp(b,g,h,a,0xbef9a3f7,w14)
        f = (f+t62) & MASK; b = (t62+sigma_maj(c,d,e)) & MASK
        w15 = schedule(w15,w0,w8,w13)
        let t63 = temp(a,f,g,h,0xc67178f2,w15)
        e = (e+t63) & MASK; a = (t63+sigma_maj(b,c,d)) & MASK
        st[0] = (st[0]+a) & MASK; st[1] = (st[1]+b) & MASK
        st[2] = (st[2]+c) & MASK; st[3] = (st[3]+d) & MASK
        st[4] = (st[4]+e) & MASK; st[5] = (st[5]+f) & MASK
        st[6] = (st[6]+g) & MASK; st[7] = (st[7]+h) & MASK
        at += 64
    }
}
pub fn sha256(data: Bytes) -> Bytes {
    var st: Vec[i64] = Vec.zeroed(8)
    st[0] = 0x6a09e667; st[1] = 0xbb67ae85; st[2] = 0x3c6ef372; st[3] = 0xa54ff53a
    st[4] = 0x510e527f; st[5] = 0x9b05688c; st[6] = 0x1f83d9ab; st[7] = 0x5be0cd19
    let n = data.len()
    sha256_blocks(mut st,data)
    var tail = Bytes.new()
    var p = n - n%64
    while p < n { tail.push(data[p]); p += 1 }
    tail.push(128)
    while tail.len()%64 != 56 { tail.push(0) }
    for i in 0..8 { tail.push(((n<<3) >> (56-i*8)) & 255) }
    sha256_blocks(mut st,tail)
    var out = Bytes.new()
    for i in 0..32 { out.push((st[i/4] >> (24-(i%4)*8)) & 255) }
    out
}
