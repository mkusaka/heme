use std.str
use num

pub fn rand_state(seed: i64) -> Vec[i64] {
    var r: Vec[i64] = Vec.zeroed(35)
    var x = seed & 4294967295
    if seed <= 0 {
        x = 0
    }
    r[0] = x
    if x >= 2147483648 {
        x -= 4294967296
    }
    for i in 1..31 {
        if x == 0 {
            x = 123459876
        }
        x = 16807 * (x % 127773) - 2836 * (x / 127773)
        if x < 0 {
            x += 2147483647
        }
        r[i] = x
    }
    for i in 31..34 {
        r[i] = r[i - 31]
    }
    for j in 34..344 {
        let i = j % 34
        r[i] = (r[(i + 31) % 34] + r[(i + 3) % 34]) & 4294967295
    }
    r[34] = 344
    r
}

pub fn rand(mut r: Vec[i64]) -> f64 {
    let i = r[34] % 34
    r[i] = (r[(i + 31) % 34] + r[(i + 3) % 34]) & 4294967295
    r[34] += 1
    ((r[i] >> 1) as f64) / 2147483648.0
}

pub fn logarithm(x: f64) -> f64 {
    if x == 0.0 {
        return str.parse_f64_or("-inf", 0.0)
    }
    if x < 0.0 {
        return str.parse_f64_or("nan", 0.0)
    }
    if !num.finite(x) {
        return x
    }
    var y = x
    var e = 0
    while y > 1.4142135623730951 {
        y = y * 0.5
        e += 1
    }
    while y < 0.7071067811865475 {
        y = y * 2.0
        e -= 1
    }
    let z = (y - 1.0) / (y + 1.0)
    var t = z
    var s = z
    for i in 1..16 {
        t = t * z * z
        s = s + t / ((2 * i + 1) as f64)
    }
    2.0 * s + (e as f64) * 0.6931471805599453
}

pub fn exponential(x: f64) -> f64 {
    if x > 709.782712893384 {
        return str.parse_f64_or("inf", 0.0)
    }
    if x < (0.0 - 746.0) {
        return 0.0
    }
    var e = num.trunc(x / 0.6931471805599453)
    let r = x - (e as f64) * 0.6931471805599453
    var s = 1.0
    var t = 1.0
    for i in 1..20 {
        t = t * r / (i as f64)
        s = s + t
    }
    while e > 0 {
        s = s * 2.0
        e -= 1
    }
    while e < 0 {
        s = s * 0.5
        e += 1
    }
    s
}

fn atan(x: f64) -> f64 {
    if x < 0.0 {
        return 0.0 - atan(0.0 - x)
    }
    if x > 1.0 {
        return 1.5707963267948966 - atan(1.0 / x)
    }
    if x > 0.414213562373095 {
        return 0.7853981633974483 + atan((x - 1.0) / (x + 1.0))
    }
    var t = x
    var s = x
    for i in 1..25 {
        t = 0.0 - t * x * x
        s = s + t / ((2 * i + 1) as f64)
    }
    s
}

pub fn math(f: str, x: f64, y: f64) -> f64 {
    if f == "exp" {
        if x > 709.782712893384 && num.finite(x) {
            eprintln("hawk: warning: exp result out of range")
        }
        return exponential(x)
    }
    if f == "log" {
        if x <= 0.0 {
            eprintln("hawk: warning: log argument out of domain")
        }
        return logarithm(x)
    }
    if f == "atan2" {
        if y > 0.0 {
            return atan(x / y)
        }
        if y == 0.0 {
            if x == 0.0 {
                return x
            }
            if x < 0.0 {
                return 0.0 - 1.5707963267948966
            }
            return 1.5707963267948966
        }
        if num.bits(x) < 0 {
            return atan(x / y) - 3.141592653589793
        }
        return atan(x / y) + 3.141592653589793
    }
    if f == "sqrt" {
        if x < 0.0 {
            return str.parse_f64_or("nan", 0.0)
        }
        if x == 0.0 {
            return x
        }
        var r = x
        for i in 0..550 {
            let t = (r + x / r) / 2.0
            if r == t {
                break
            }
            r = t
        }
        return r
    }
    let tau = 6.283185307179586
    let z = x - (num.trunc(x / tau) as f64) * tau
    var t = 1.0
    var k = 0
    if f == "sin" {
        t = z
        k = 1
    }
    var s = t
    for i in 1..30 {
        let j = i * 2 + k
        t = 0.0 - t * z * z / ((j * (j - 1)) as f64)
        s = s + t
    }
    s
}
