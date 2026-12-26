//! Functions of `apps/bjq` (`builtins/elementary.blood`, `builtins/special.blood`), which copy what
//! jq prints: its `cbrt` and `exp` differ from the ones at the root in the last digit.
use crate::*;

const ELEM_MANT: u64 = 4_503_599_627_370_495;

const ELEM_HIDDEN: u64 = 4_503_599_627_370_496;

const ELEM_SIGN: u64 = 9_223_372_036_854_775_808;

const ELEM_LN2: f64 = 0.6931471805599453094172321214581766;

fn elem_nan() -> f64 {
    f64::NAN
}

pub fn elem_frexp(x: f64) -> (f64, f64) {
    let u: u64 = x.to_bits();
    let e: u64 = (u >> 52) & 0x7ff;
    if e == 0x7ff {
        return (x, 0.0);
    }
    if (u << 1) == 0 {
        return (x, 0.0);
    }
    let sign: u64 = u & ELEM_SIGN;
    if e != 0 {
        let frac: u64 = sign | (0x3fe << 52) | (u & ELEM_MANT);
        return (f64::from_bits(frac), (((e as i64) - 1022) as f64));
    }
    let mant: u64 = u & ELEM_MANT;
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    let frac: u64 = sign | (0x3fe << 52) | ((mant << (52 - p)) & ELEM_MANT);
    (f64::from_bits(frac), (((p as i64) - 1073) as f64))
}

pub fn elem_modf(x: f64) -> (f64, f64) {
    if x != x {
        return (x, x);
    }
    if f64::is_infinite(x) {
        return (f64::copysign(0.0, x), x);
    }
    if x == 0.0 {
        return (x, x);
    }
    let whole: f64 = f64::trunc(x);
    (f64::copysign(x - whole, x), whole)
}

pub fn elem_logb(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if f64::is_infinite(x) {
        return f64::abs(x);
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    let u: u64 = x.to_bits();
    let e: u64 = (u >> 52) & 0x7ff;
    if e != 0 {
        return ((e as i64) - 1023) as f64;
    }
    let mant: u64 = u & ELEM_MANT;
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    (p as f64) - 1074.0
}

pub fn elem_significand(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if f64::is_infinite(x) {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let (frac, _) = elem_frexp(x);
    frac * 2.0
}

pub fn elem_acosh(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x < 1.0 {
        return elem_nan();
    }
    if f64::is_infinite(x) {
        return x;
    }
    if x == 1.0 {
        return 0.0;
    }
    if x < 2.0 {
        let t: f64 = x - 1.0;
        return log1p(t + f64::sqrt(t * (t + 2.0)));
    }
    if x > 1.0e154 {
        return ln(x) + ELEM_LN2;
    }
    ln(x + f64::sqrt(x * x - 1.0))
}

pub fn elem_asinh(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if f64::is_infinite(x) {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let a: f64 = f64::abs(x);
    let r: f64 = if a < 0.5 {
        log1p(a + (a * a) / (1.0 + f64::sqrt(1.0 + a * a)))
    } else if a > 1.0e154 {
        ln(a) + ELEM_LN2
    } else {
        ln(a + f64::sqrt(a * a + 1.0))
    };
    f64::copysign(r, x)
}

pub fn elem_atanh(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 1.0 {
        return f64::INFINITY;
    }
    if x == -1.0 {
        return f64::NEG_INFINITY;
    }
    if f64::abs(x) > 1.0 {
        return elem_nan();
    }
    if x == 0.0 {
        return x;
    }
    let a: f64 = f64::abs(x);
    let r: f64 = 0.5 * log1p((2.0 * a) / (1.0 - a));
    f64::copysign(r, x)
}

pub fn elem_exp10(x: f64) -> f64 {
    if x > 309.0 {
        return f64::INFINITY;
    }
    if x < -324.0 {
        return 0.0;
    }
    let (h, l) = sp_mul(x, 0.0, 2.302585092994046, -2.1707562233822494e-16);
    sp_exp(h, l)
}

pub fn elem_ldexp(x: f64, n: i64) -> f64 {
    if x != x {
        return x;
    }
    if f64::is_infinite(x) {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if n > 2100 {
        return f64::copysign(f64::INFINITY, x);
    }
    if n < -2200 {
        return 0.0 * x;
    }
    let u: u64 = x.to_bits();
    let sign: u64 = u & ELEM_SIGN;
    let e: u64 = (u >> 52) & 0x7ff;
    if e == 0 {
        return elem_ldexp(x * 4_503_599_627_370_496.0, n - 52);
    }
    let target: i64 = (e as i64) + n;
    if target >= 0x7ff {
        if sign != 0 {
            return f64::NEG_INFINITY;
        }
        return f64::INFINITY;
    }
    if target >= 1 {
        let bits: u64 = sign | ((target as u64) << 52) | (u & ELEM_MANT);
        return f64::from_bits(bits);
    }
    let shift: i64 = 1 - target;
    if shift >= 54 {
        return 0.0 * x;
    }
    let full: u64 = (u & ELEM_MANT) | ELEM_HIDDEN;
    let sh: u64 = shift as u64;
    let kept: u64 = full >> sh;
    let rem: u64 = full & ((1 << sh) - 1);
    let half: u64 = 1 << (sh - 1);
    let rounded: u64 = if rem > half || (rem == half && (kept & 1) == 1) {
        kept + 1
    } else {
        kept
    };
    f64::from_bits(sign | rounded)
}

fn elem_int32(x: f64) -> i32 {
    if x != x {
        return -2_147_483_647 - 1;
    }
    if x >= 2_147_483_648.0 {
        return -2_147_483_647 - 1;
    }
    if x < -2_147_483_648.0 {
        return -2_147_483_647 - 1;
    }
    x as i32
}

pub fn elem_nextafter(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return elem_nan();
    }
    if x == y {
        return y;
    }
    let ux: u64 = x.to_bits();
    if x == 0.0 {
        return f64::from_bits((y.to_bits() & ELEM_SIGN) | 1);
    }
    let up: bool = (x < y) == ((ux & ELEM_SIGN) == 0);
    if up {
        f64::from_bits(ux + 1)
    } else {
        f64::from_bits(ux - 1)
    }
}

pub fn elem_scalb(x: f64, n: f64) -> f64 {
    if x != x || n != n {
        return elem_nan();
    }
    if n == 0.0 {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if f64::is_infinite(x) {
        return x;
    }
    if n >= 2_147_483_648.0 {
        if x > 0.0 {
            return f64::INFINITY;
        }
        return f64::NEG_INFINITY;
    }
    if n < -2_147_483_648.0 {
        return 0.0 * x;
    }
    if f64::trunc(n) != n {
        return elem_nan();
    }
    elem_ldexp(x, elem_int32(n) as i64)
}

pub fn elem_fdim(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return elem_nan();
    }
    if x > y {
        return x - y;
    }
    0.0
}

fn elem_decompose(a: f64) -> (u64, i64) {
    let u: u64 = a.to_bits();
    let e: u64 = (u >> 52) & 0x7ff;
    let mant: u64 = u & ELEM_MANT;
    if e != 0 {
        return (mant | ELEM_HIDDEN, (e as i64) - 1075);
    }
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    (mant << (52 - p), (p as i64) - 1126)
}

pub fn elem_remainder(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return elem_nan();
    }
    if f64::is_infinite(x) || y == 0.0 {
        return elem_nan();
    }
    if f64::is_infinite(y) {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let ax: f64 = f64::abs(x);
    let ay: f64 = f64::abs(y);
    let (mx, ex) = elem_decompose(ax);
    let (my, ey) = elem_decompose(ay);
    if ex < ey {
        let d: i64 = ey - ex;
        if d >= 2 {
            return x;
        }
        if mx <= my {
            return x;
        }
        let diff: u64 = (my << 1) - mx;
        let v: f64 = elem_ldexp(diff as f64, ex);
        if (x.to_bits() & ELEM_SIGN) != 0 {
            return v;
        }
        return -v;
    }
    if ex == ey {
        if mx == my {
            return 0.0 * x;
        }
        if mx < my {
            if (mx << 1) <= my {
                return x;
            }
            let diff: u64 = my - mx;
            let v: f64 = elem_ldexp(diff as f64, ex);
            if (x.to_bits() & ELEM_SIGN) != 0 {
                return v;
            }
            return -v;
        }
    }
    let mut rem: u64 = mx;
    let mut parity: u64 = 0;
    if rem >= my {
        rem -= my;
        parity = 1;
    }
    let steps: u64 = (ex - ey) as u64;
    let mut i: u64 = 0;
    while i < steps {
        rem <<= 1;
        parity = 0;
        if rem >= my {
            rem -= my;
            parity = 1;
        }
        i += 1;
    }
    let twice: u64 = rem << 1;
    let round_up: bool = twice > my || (twice == my && parity == 1);
    let mag: u64 = if round_up { my - rem } else { rem };
    let r: f64 = elem_ldexp(mag as f64, ey);
    let negative: bool = ((x.to_bits() & ELEM_SIGN) != 0) != round_up;
    if negative {
        return -r;
    }
    r
}

fn elem_two_prod(a: f64, b: f64) -> (f64, f64) {
    let mut aa: f64 = a;
    let mut bb: f64 = b;
    let big: f64 = f64::from_bits(0x7c90_0000_0000_0000);
    if f64::abs(aa) > big {
        aa *= f64::from_bits(0x1e60_0000_0000_0000);
        bb *= f64::from_bits(0x6180_0000_0000_0000);
    } else if f64::abs(bb) > big {
        bb *= f64::from_bits(0x1e60_0000_0000_0000);
        aa *= f64::from_bits(0x6180_0000_0000_0000);
    }
    let p: f64 = aa * bb;
    let ca: f64 = aa * 134_217_729.0;
    let ahi: f64 = ca - (ca - aa);
    let alo: f64 = aa - ahi;
    let cb: f64 = bb * 134_217_729.0;
    let bhi: f64 = cb - (cb - bb);
    let blo: f64 = bb - bhi;
    let err: f64 = ((ahi * bhi - p) + ahi * blo + alo * bhi) + alo * blo;
    (p, err)
}

fn elem_two_sum(a: f64, b: f64) -> (f64, f64) {
    let s: f64 = a + b;
    let bb: f64 = s - a;
    let err: f64 = (a - (s - bb)) + (b - bb);
    (s, err)
}

fn sp_add(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let (s, e) = elem_two_sum(ah, bh);
    elem_two_sum(s, e + al + bl)
}

fn sp_mul(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let (p, e) = elem_two_prod(ah, bh);
    elem_two_sum(p, e + ah * bl + al * bh)
}

fn sp_div(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let q1: f64 = ah / bh;
    let (p, e) = elem_two_prod(q1, bh);
    let r: f64 = (ah - p) + (al - e - q1 * bl);
    elem_two_sum(q1, r / bh)
}

fn sp_abs(x: f64) -> f64 {
    if x < 0.0 { 0.0 - x } else { x }
}

fn sp_max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn sp_exp_pair(h: f64, l: f64) -> (f64, f64) {
    if h != h {
        return (h, 0.0);
    }
    if h > 710.0 {
        return (f64::INFINITY, 0.0);
    }
    if h < -746.0 {
        return (0.0, 0.0);
    }
    let k = f64::round(h / ELEM_LN2);
    let (ph, pl) = sp_mul(k, 0.0, ELEM_LN2, 2.3190468138462996e-17);
    let (rh, rl) = sp_add(h, l, -ph, -pl);
    let mut th = 1.0;
    let mut tl = 0.0;
    let mut sh = 1.0;
    let mut sl = 0.0;
    for i in 1..25 {
        let (a, b) = sp_mul(th, tl, rh, rl);
        let (c, d) = sp_div(a, b, i as f64, 0.0);
        let (e, f) = sp_add(sh, sl, c, d);
        sh = e;
        sl = f;
        th = c;
        tl = d;
        if sp_abs(c) < 1e-33 {
            break;
        }
    }
    let n = k as i64;
    (elem_ldexp(sh, n), elem_ldexp(sl, n))
}

pub fn sp_exp(h: f64, l: f64) -> f64 {
    let (a, b) = sp_exp_pair(h, l);
    a + b
}

fn sp_j0_series(x: f64) -> (f64, f64) {
    let h: f64 = 0.5 * x;
    let (h2, h2e) = elem_two_prod(h, h);
    let mut t_h: f64 = 1.0;
    let mut t_l: f64 = 0.0;
    let mut s_h: f64 = 1.0;
    let mut s_l: f64 = 0.0;
    let mut k: u64 = 1;
    while k <= 300 {
        let (a, b) = sp_mul(t_h, t_l, h2, h2e);
        let (c, d) = sp_div(a, b, (k * k) as f64, 0.0);
        let (nh, nl) = sp_add(s_h, s_l, 0.0 - c, 0.0 - d);
        t_h = 0.0 - c;
        t_l = 0.0 - d;
        s_h = nh;
        s_l = nl;
        if sp_abs(c) < 1e-32 * sp_abs(s_h) {
            break;
        }
        k += 1;
    }
    (s_h, s_l)
}

fn sp_j1_series(x: f64) -> (f64, f64) {
    let h: f64 = 0.5 * x;
    let (h2, h2e) = elem_two_prod(h, h);
    let mut t_h: f64 = 1.0;
    let mut t_l: f64 = 0.0;
    let mut s_h: f64 = 1.0;
    let mut s_l: f64 = 0.0;
    let mut k: u64 = 1;
    while k <= 300 {
        let (a, b) = sp_mul(t_h, t_l, h2, h2e);
        let (c, d) = sp_div(a, b, (k * (k + 1)) as f64, 0.0);
        let (nh, nl) = sp_add(s_h, s_l, 0.0 - c, 0.0 - d);
        t_h = 0.0 - c;
        t_l = 0.0 - d;
        s_h = nh;
        s_l = nl;
        if sp_abs(c) < 1e-32 * sp_abs(s_h) {
            break;
        }
        k += 1;
    }
    sp_mul(s_h, s_l, h, 0.0)
}

fn sp_asym_pq(nu: f64, x: f64) -> (f64, f64) {
    let mu: f64 = 4.0 * nu * nu;
    let ix: f64 = 1.0 / x;
    let mut a: f64 = 1.0;
    let mut p: f64 = 1.0;
    let mut q: f64 = 0.0;
    let mut qk: f64 = 1.0;
    let mut prev: f64 = 1.0;
    let mut k: u64 = 1;
    while k <= 120 {
        let kf: f64 = k as f64;
        a *= (mu - (2.0 * kf - 1.0) * (2.0 * kf - 1.0)) / (8.0 * kf);
        qk *= ix;
        let term: f64 = a * qk;
        if sp_abs(term) > sp_abs(prev) && k > 2 {
            break;
        }
        prev = term;
        if k.is_multiple_of(2) {
            let signed: f64 = if (k / 2) % 2 == 1 { 0.0 - term } else { term };
            p += signed;
        } else {
            let signed: f64 = if ((k - 1) / 2) % 2 == 1 {
                0.0 - term
            } else {
                term
            };
            q += signed;
        }
        k += 1;
    }
    (p, q)
}

fn sp_asym(m: u64, x: f64, second: bool) -> f64 {
    let (p, q) = sp_asym_pq(m as f64, x);
    let s = sin(x);
    let c = cos(x);
    let mut a = c + s;
    let mut b = s - c;
    if x < 8.988465674311579e307 {
        let twice = -cos(x + x);
        if s * c < 0.0 {
            a = twice / b
        } else {
            b = twice / a
        }
    }
    let (u, v) = match m & 3 {
        0 => (a, b),
        1 => (b, -a),
        2 => (-a, -b),
        _ => (-b, a),
    };
    let phase = if second { p * v + q * u } else { p * u - q * v };
    (0.5641895835477563 * phase) / f64::sqrt(x)
}

fn sp_y0_series(x: f64) -> f64 {
    let h: f64 = 0.5 * x;
    let (h2, h2e) = elem_two_prod(h, h);
    let (j0h, j0l) = sp_j0_series(x);
    let mut t_h: f64 = 1.0;
    let mut t_l: f64 = 0.0;
    let mut s_h: f64 = 0.0;
    let mut s_l: f64 = 0.0;
    let mut hh: f64 = 0.0;
    let mut hl: f64 = 0.0;
    let mut k: u64 = 1;
    while k <= 300 {
        let (a, b) = sp_div(1.0, 0.0, k as f64, 0.0);
        let (nh, nl) = sp_add(hh, hl, a, b);
        hh = nh;
        hl = nl;
        let (c, d) = sp_mul(t_h, t_l, h2, h2e);
        let (e, f) = sp_div(c, d, (k * k) as f64, 0.0);
        let sign: f64 = if k % 2 == 1 { 1.0 } else { 0.0 - 1.0 };
        let (mh, ml) = sp_mul(e, f, hh, hl);
        let (sh, sl) = sp_add(s_h, s_l, mh * sign, ml * sign);
        t_h = e;
        t_l = f;
        s_h = sh;
        s_l = sl;
        if sp_abs(e) < 1e-32 * sp_max(1.0, sp_abs(s_h)) {
            break;
        }
        k += 1;
    }
    let l: f64 = ln(h) + 0.5772156649015329;
    let (lh, ll) = sp_mul(l, 0.0, j0h, j0l);
    let (rh, rl) = sp_add(lh, ll, s_h, s_l);
    (rh + rl) * 0.6366197723675814
}

fn sp_y1_series(x: f64) -> f64 {
    let h: f64 = 0.5 * x;
    let (h2, h2e) = elem_two_prod(h, h);
    let (j1h, j1l) = sp_j1_series(x);
    let mut t_h: f64 = h;
    let mut t_l: f64 = 0.0;
    let mut s_h: f64 = 0.0;
    let mut s_l: f64 = 0.0;
    let mut hh: f64 = 0.0;
    let mut hl: f64 = 0.0;
    let mut k: u64 = 0;
    while k <= 300 {
        let (a, b) = sp_div(1.0, 0.0, (k + 1) as f64, 0.0);
        let (nh, nl) = sp_add(hh, hl, a, b);
        let (ph, pl) = sp_add(hh, hl, nh, nl);
        let sign: f64 = if k.is_multiple_of(2) { 1.0 } else { 0.0 - 1.0 };
        let (mh, ml) = sp_mul(t_h, t_l, ph, pl);
        let (sh, sl) = sp_add(s_h, s_l, mh * sign, ml * sign);
        s_h = sh;
        s_l = sl;
        if k > 0 && sp_abs(t_h) < 1e-32 * sp_max(1.0, sp_abs(s_h)) {
            break;
        }
        hh = nh;
        hl = nl;
        k += 1;
        let (c, d) = sp_mul(t_h, t_l, h2, h2e);
        let (e, f) = sp_div(c, d, (k * (k + 1)) as f64, 0.0);
        t_h = e;
        t_l = f;
    }
    let l: f64 = ln(h) + 0.5772156649015329;
    let (lh, ll) = sp_mul(l, 0.0, j1h, j1l);
    let (ah, al) = sp_add(
        lh * 0.6366197723675814,
        ll * 0.6366197723675814,
        0.0 - s_h / 3.141592653589793,
        0.0 - s_l / 3.141592653589793,
    );
    let (rh, rl) = sp_add(ah, al, 0.0 - 2.0 / (3.141592653589793 * x), 0.0);
    rh + rl
}

pub fn sp_j0(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        return 1.0;
    }
    if x.is_infinite() {
        return 0.0;
    }
    let ax: f64 = sp_abs(x);
    if ax <= 20.0 {
        let (h, _l) = sp_j0_series(ax);
        h
    } else {
        sp_asym(0, ax, false)
    }
}

pub fn sp_j1(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if x == f64::NEG_INFINITY {
        return f64::from_bits(0x8000_0000_0000_0000);
    }
    let ax: f64 = sp_abs(x);
    let r: f64 = if ax <= 20.0 {
        let (h, _l) = sp_j1_series(ax);
        h
    } else {
        sp_asym(1, ax, false)
    };
    if x > 0.0 { r } else { 0.0 - r }
}

pub fn sp_y0(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if x <= 20.0 {
        sp_y0_series(x)
    } else {
        sp_asym(0, x, true)
    }
}

pub fn sp_y1(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if x <= 20.0 {
        sp_y1_series(x)
    } else {
        sp_asym(1, x, true)
    }
}

fn sp_ln_dd(x: f64) -> (f64, f64) {
    let (mantissa, exponent) = elem_frexp(x);
    let m = 2.0 * mantissa;
    let k = exponent - 1.0;
    let (den, delta) = elem_two_sum(m, 1.0);
    let (u0, u1) = sp_div(m - 1.0, 0.0, den, delta);
    let (u2h, u2l) = sp_mul(u0, u1, u0, u1);
    let mut t_h: f64 = u0;
    let mut t_l: f64 = u1;
    let mut s_h: f64 = u0;
    let mut s_l: f64 = u1;
    let mut j: u64 = 1;
    while j < 100 {
        let (a, b) = sp_mul(t_h, t_l, u2h, u2l);
        j += 2;
        let (c, d) = sp_div(a, b, j as f64, 0.0);
        let (nh, nl) = sp_add(s_h, s_l, c, d);
        t_h = a;
        t_l = b;
        s_h = nh;
        s_l = nl;
        if sp_abs(c) < 1e-34 * sp_abs(s_h) {
            break;
        }
    }
    let (kh, kl) = sp_mul(k, 0.0, ELEM_LN2, 2.3190468138462996e-17);
    sp_add(2.0 * s_h, 2.0 * s_l, kh, kl)
}

const SP_STIRLING: [f64; 7] = [
    0.08333333333333333,
    -0.002777777777777778,
    0.0007936507936507937,
    -0.0005952380952380953,
    0.0008417508417508417,
    -0.0019175269175269176,
    0.00641025641025641,
];

fn sp_lgamma_stirling(x: f64) -> (f64, f64) {
    let (lh, ll) = sp_ln_dd(x);
    let (ah, al) = sp_mul(x - 0.5, 0.0, lh, ll);
    let (bh, bl) = sp_add(ah, al, 0.0 - x, 0.0);
    let (c0, c1) = sp_add(bh, bl, 0.9189385332046727, 2.4132947655615484e-17);
    let ix2: f64 = 1.0 / (x * x);
    let pw0: f64 = 1.0 / x;
    let mut ch: f64 = c0;
    let mut cl: f64 = c1;
    let mut pw: f64 = pw0;
    for i in 0..7 {
        let (nh, nl) = sp_add(ch, cl, SP_STIRLING[(i) as usize] * pw, 0.0);
        ch = nh;
        cl = nl;
        pw *= ix2;
    }
    (ch, cl)
}

const LOG_GAMMA: [(f64, f64); 32] = [
    (0.42278433509846713, 4.942915152430645e-18),
    (0.3224670334241132, 1.520336175199238e-17),
    (-0.0673523010531981, 6.87667631175899e-18),
    (0.020580808427784546, 1.4629392512775695e-18),
    (-0.007385551028673986, 4.1051370891788617e-19),
    (0.0028905103307415234, -7.357950161901912e-20),
    (-0.001192753911703261, 4.1747852352514e-20),
    (0.0005096695247430425, -2.780354175057013e-20),
    (-0.00022315475845357939, 6.032078299350848e-21),
    (0.00009945751278180853, 2.734261130690314e-21),
    (-0.00004492623673813314, 3.4577848248512954e-22),
    (0.00002050721277567069, 4.864174577619616e-22),
    (-0.000009439488275268397, 8.111985879973243e-22),
    (0.000004374866789907488, -3.7021851137962053e-22),
    (-0.000002039215753801366, -4.70891370095011e-23),
    (9.55141213040742e-7, 4.798512617588967e-23),
    (-4.492469198764566e-7, 1.4219340578032317e-23),
    (2.1207184805554665e-7, 1.2243193613787666e-23),
    (-1.0043224823968099e-7, -5.246728062732248e-24),
    (4.7698101693639804e-8, 1.6747349659198183e-24),
    (-2.2711094608943164e-8, -1.406065812811299e-24),
    (1.0838659214896955e-8, -5.018242148804151e-25),
    (-5.183475041970047e-9, -1.0891302535635231e-26),
    (2.4836745438024785e-9, -1.5805048837932932e-25),
    (-1.1921401405860912e-9, -5.269861418993634e-26),
    (5.731367241678862e-10, -2.3810866578223724e-26),
    (-2.7595228851242334e-10, 2.107257883073299e-26),
    (1.330476437424449e-10, 6.614614775208236e-27),
    (-6.4229645638381e-11, -4.232176684861536e-27),
    (3.1044247747322276e-11, -2.8715350933450543e-27),
    (-1.5021384080754142e-11, -5.063470614908766e-28),
    (7.275974480239079e-12, 4.879514445370743e-28),
];

fn sp_lgamma_pair(x: f64) -> (f64, f64) {
    if x >= 10.0 {
        return sp_lgamma_stirling(x);
    }
    let mut a = x;
    let mut h = 0.0;
    let mut l = 0.0;
    while a > 2.5 {
        a -= 1.0;
        let (ah, al) = sp_ln_dd(a);
        let (bh, bl) = sp_add(h, l, ah, al);
        h = bh;
        l = bl;
    }
    let z = if a < 0.5 {
        a
    } else if a < 1.5 {
        a - 1.0
    } else {
        a - 2.0
    };
    let mut ph = 0.0;
    let mut pl = 0.0;
    let mut i = LOG_GAMMA.len() as u64;
    while i > 0 {
        i -= 1;
        let (ch, cl) = LOG_GAMMA[(i) as usize];
        let (dh, dl) = sp_add(ph, pl, ch, cl);
        let (zh, zl) = sp_mul(dh, dl, z, 0.0);
        ph = zh;
        pl = zl;
    }
    if a >= 1.5 {
        return sp_add(h, l, ph, pl);
    }
    let (log_h, log_l) = sp_ln_dd(a);
    let (nh, nl) = sp_add(ph, pl, -log_h, -log_l);
    if a < 0.5 {
        return sp_add(nh, nl, -log1p(a), 0.0);
    }
    (nh, nl)
}

fn sp_sinpi(x: f64) -> f64 {
    if f64::abs(x) >= 4503599627370496.0 {
        return 0.0;
    }
    let n: f64 = f64::round(x);
    let r: f64 = x - n;
    let s: f64 = sin(3.141592653589793 * r);
    if (n as i64) % 2 != 0 { 0.0 - s } else { s }
}

fn sp_log_gamma_negative(x: f64) -> (f64, f64) {
    if x > -16.0 {
        let mut a = x;
        let mut p = 1.0;
        let mut e = 0.0;
        let target = if x < -1.0 { 1.5 } else { 0.0 };
        while a < target {
            let (ph, pl) = sp_mul(p, e, sp_abs(a), 0.0);
            p = ph;
            e = pl;
            a += 1.0;
        }
        let (h, l) = sp_lgamma_pair(a);
        let (ph, pl) = sp_ln_dd(p);
        return sp_add(h, l, -ph, -pl - e / p);
    }
    let (p, e) = elem_two_prod(-x, sp_abs(sp_sinpi(x)));
    let (ph, pl) = sp_ln_dd(p);
    let (h, l) = sp_lgamma_stirling(-x);
    let (ah, al) = sp_add(1.1447298858494002, 1.0265951162707826e-17, -ph, -pl - e / p);
    sp_add(ah, al, -h, -l)
}

fn sp_lgamma_positive(x: f64) -> f64 {
    if x > 1.0e300 {
        return x * (ln(x) - 1.0);
    }
    let (h, l) = sp_lgamma_pair(x);
    h + l
}

pub fn sp_lgamma(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 1.0 || x == 2.0 {
        return 0.0;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x <= 0.0 {
        if x == f64::floor(x) {
            return f64::INFINITY;
        }
        let (h, l) = sp_log_gamma_negative(x);
        return h + l;
    }
    sp_lgamma_positive(x)
}

pub fn sp_gamma_sign(x: f64) -> f64 {
    if x != x {
        return 1.0;
    }
    if x > 0.0 {
        return 1.0;
    }
    if x == 0.0 {
        return f64::copysign(1.0, x);
    }
    if x == f64::floor(x) {
        return 1.0;
    }
    if sp_sinpi(x) < 0.0 { -1.0 } else { 1.0 }
}

fn sp_tgamma_positive(x: f64) -> f64 {
    if x >= 172.0 {
        return f64::INFINITY;
    }
    if x <= 23.0 && x == f64::floor(x) {
        let mut factorial = 1.0;
        let mut k = 2.0;
        while k < x {
            factorial *= k;
            k += 1.0
        }
        return factorial;
    }
    let (h, l) = sp_lgamma_pair(x);
    sp_exp(h, l)
}

pub fn sp_tgamma(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        if (x.to_bits() >> 63) == 1 {
            return f64::NEG_INFINITY;
        }
        return f64::INFINITY;
    }
    if x == 1.0 || x == 2.0 {
        return 1.0;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x < 0.0 {
        if x == f64::floor(x) {
            return f64::NAN;
        }
        let (h, l) = sp_log_gamma_negative(x);
        return f64::copysign(sp_exp(h, l), sp_sinpi(x));
    }
    sp_tgamma_positive(x)
}

fn sp_order(n: f64) -> Option<u64> {
    if n != n {
        return None;
    }
    if n > 2147483647.0 {
        return None;
    }
    if n < -2147483647.0 {
        return None;
    }
    Some(f64::abs(f64::trunc(n)) as u64)
}

fn sp_bessel_j_order(m: u64, x: f64) -> f64 {
    if x == 0.0 {
        if m == 0 {
            return 1.0;
        }
        return 0.0;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if m == 0 {
        return sp_j0(x);
    }
    if m == 1 {
        return sp_j1(x);
    }
    let mf: f64 = m as f64;
    if m > 100_000 && mf * mf < x {
        return sp_asym(m, x, false);
    }
    if mf > x {
        let logest: f64 = mf * ln(x * 0.5) - sp_lgamma((m + 1) as f64);
        if logest < -745.0 {
            return 0.0;
        }
        if m > 100_000 {
            return f64::NAN;
        }
        return sp_jn_miller(m, x);
    }
    if m > 100_000 {
        return f64::NAN;
    }
    let mut p: f64 = sp_j0(x);
    let mut c: f64 = sp_j1(x);
    let mut k: u64 = 1;
    while k < m {
        let next: f64 = (2.0 * (k as f64) / x) * c - p;
        p = c;
        c = next;
        k += 1;
    }
    c
}

fn sp_jn_miller(m: u64, x: f64) -> f64 {
    let start: u64 = m + 40 + 3 * (f64::sqrt(m as f64) as u64);
    let mut jp: f64 = 0.0;
    let mut j: f64 = 1.0;
    let mut target: f64 = 0.0;
    let mut k: u64 = start;
    while k > 0 {
        if f64::abs(j) > 1.0e100 {
            j *= 1.0e-100;
            jp *= 1.0e-100;
            target *= 1.0e-100;
        }
        if k == m {
            target = j
        }
        let jm: f64 = (2.0 * (k as f64) / x) * j - jp;
        jp = j;
        j = jm;
        k -= 1;
    }
    if f64::abs(j) > f64::abs(jp) {
        target * sp_j0(x) / j
    } else {
        target * sp_j1(x) / jp
    }
}

pub fn sp_jn(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return f64::NAN;
    }
    let ord: Option<u64> = sp_order(x);
    let m: u64 = match ord {
        Some(v) => v,
        None => return f64::NAN,
    };
    let ay: f64 = sp_abs(y);
    let r: f64 = sp_bessel_j_order(m, ay);
    let mut out: f64 = r;
    if x < 0.0 && m % 2 == 1 {
        out = 0.0 - out
    }
    if y < 0.0 && m % 2 == 1 {
        out = 0.0 - out
    }
    out
}

fn sp_bessel_y_order(m: u64, x: f64) -> f64 {
    if x == f64::INFINITY {
        return 0.0;
    }
    if m == 0 {
        return sp_y0(x);
    }
    if m == 1 {
        return sp_y1(x);
    }
    let mf: f64 = m as f64;
    if mf > 100000.0 && mf > 2.0 * x {
        return f64::NEG_INFINITY;
    }
    if m > 100_000 && mf * mf < x {
        return sp_asym(m, x, true);
    }
    if m > 100_000 {
        return f64::NAN;
    }
    let mut p: f64 = sp_y0(x);
    let mut c: f64 = sp_y1(x);
    let mut k: u64 = 1;
    while k < m {
        let next: f64 = (2.0 * (k as f64) / x) * c - p;
        p = c;
        c = next;
        if c.is_infinite() {
            break;
        }
        k += 1;
    }
    c
}

pub fn sp_yn(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return f64::NAN;
    }
    if y == 0.0 {
        return f64::NEG_INFINITY;
    }
    if y < 0.0 {
        return f64::NAN;
    }
    if y == f64::INFINITY {
        return 0.0;
    }
    let ord: Option<u64> = sp_order(x);
    let m: u64 = match ord {
        Some(v) => v,
        None => return f64::NAN,
    };
    let r: f64 = sp_bessel_y_order(m, y);
    if x < 0.0 && m % 2 == 1 { 0.0 - r } else { r }
}

pub fn libm_cbrt(x: f64) -> f64 {
    if x != x || x.is_infinite() || x == 0.0 {
        return x + x;
    }
    let (xm, exp) = elem_frexp(f64::abs(x));
    let xe = exp as i64;
    let p0: f64 = 0.784932344976639262 - 0.145263899385486377 * xm;
    let p1: f64 = -1.83469277483613086 + p0 * xm;
    let p2: f64 = 2.44693122563534430 + p1 * xm;
    let p3: f64 = -2.11499494167371287 + p2 * xm;
    let p4: f64 = 1.50819193781584896 + p3 * xm;
    let u: f64 = 0.354895765043919860 + p4 * xm;
    let t2: f64 = u * u * u;
    let rem: i64 = xe - (xe / 3) * 3;
    let fi: u64 = (2 + rem) as u64;
    let f: f64 = if fi == 0 {
        1.0 / 1.5874010519681994748
    } else if fi == 1 {
        1.0 / 1.2599210498948731648
    } else if fi == 2 {
        1.0
    } else if fi == 3 {
        1.2599210498948731648
    } else {
        1.5874010519681994748
    };
    let ym: f64 = u * (t2 + 2.0 * xm) / (2.0 * t2 + xm) * f;
    elem_ldexp(if x > 0.0 { ym } else { 0.0 - ym }, xe / 3)
}
