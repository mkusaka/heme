use parser.{Program}
use parser
use syntax
use value
use std.str
use std.sys
use std.collections.{StrMap}

fn diagnostic(p: Program, i: i64, s: str) {
    eprintln("hawk: " + s + " " + parser.loc(p, p.lines[i]))
    sys.exit(2)
}

fn symbol(p: Program, scopes: Vec[i64], i: i64) -> str {
    let s = value.raw(p.ops.get(i))
    var k = scopes[i]
    while k != 0 {
        if p.ops.get(k) == s {
            return ":" + str.from_i64(k)
        }
        k = p.link[k]
    }
    s
}

// Compute scalar and array constraints before BEGIN, propagating formal/actual
// pairs in both directions until calls no longer change any variable's role.
pub fn analyze(p: Program) -> StrMap {
    var kinds = StrMap.new()
    kinds.insert("ARGV", 2)
    kinds.insert("ENVIRON", 2)
    let n = p.ops.len()
    var role: Vec[i64] = Vec.zeroed(n)
    var scopes: Vec[i64] = Vec.zeroed(n)
    var calls: Vec[i64] = Vec.new()
    for i in 1..n {
        let op = p.ops.get(i)
        let a = p.a[i]
        let b = p.b[i]
        if op == "function" {
            var j = a
            while j != 0 {
                role[j] = 9
                j = p.link[j]
            }
            if a > 0 {
                for q in a..i {
                    scopes[q] = a
                }
            }
        }
        if op == "in" {
            role[b] = 2
        }
        if op == "delete" {
            role[a] = 2
        }
        if op == "!length" {
            role[a] = 3
        }
        if op == "!split" {
            role[p.link[a]] = 2
        }
        if syntax.precedence(op) == 1 {
            role[a] = 4
        }
        if op == "for" && p.ops.get(a) == "in" {
            role[p.a[a]] = 5
        }
        if str.starts_with(op, "!") && op != "!=" && op != "!~" && !syntax.builtin(value.raw(op)) {
            let f = value.raw(op)
            let id = p.funcs.get_or(f, 0)
            if id == 0 {
                diagnostic(p, i, "calling undefined function " + f)
            }
            calls.push(i)
            var j = a
            while j != 0 {
                if str.starts_with(p.ops.get(j), "@") {
                    role[j] = 3
                }
                j = p.link[j]
            }
        }
    }
    for i in 1..n {
        let op = p.ops.get(i)
        if role[i] == 9 || (!str.starts_with(op, "@") && !str.starts_with(op, "[")) {
            continue
        }
        let s = symbol(p, scopes, i)
        var kind = 1
        if str.starts_with(op, "[") || role[i] == 2 {
            kind = 2
        } else if role[i] == 3 {
            continue
        }
        if p.funcs.get_or(s, 0) > 0 {
            diagnostic(p, i, "cannot use function name as variable")
        }
        if s == "ARGV" || s == "ENVIRON" {
            if kind == 1 {
                if role[i] == 4 {
                    diagnostic(p, i, "cannot assign to built-in array")
                }
                diagnostic(p, i, "cannot use built-in array in scalar context")
            }
        }
        else if syntax.special(s) && kind == 2 {
            diagnostic(p, i, "cannot index special scalar variable as array")
        }
        let old = kinds.get_or(s, 0)
        if role[i] == 5 {
            kinds.insert("?" + s, i)
            if old == 2 {
                diagnostic(p, i, "for-in loop variable cannot be an array")
            }
        }
        if old != 0 && old != kind {
            if kinds.get_or("?" + s, 0) != 0 {
                diagnostic(p, i, "for-in loop variable cannot be an array")
            }
            if role[i] == 4 && kind == 1 {
                diagnostic(p, i, "cannot assign to array as scalar")
            }
            if str.starts_with(s, ":") {
                diagnostic(p, i, "parameter used as both scalar and array")
            }
            diagnostic(p, i, "global variable used as both scalar and array")
        }
        kinds.insert(s, kind)
    }
    var changed = true
    while changed {
        changed = false
        for i in calls {
            let id = p.funcs.get_or(value.raw(p.ops.get(i)), 0)
            var param = p.a[id]
            var arg = p.a[i]
            while param != 0 && arg != 0 {
                let formal = ":" + str.from_i64(param)
                let actual = symbol(p, scopes, arg)
                let x = kinds.get_or(formal, 0)
                var y = 1
                if str.starts_with(p.ops.get(arg), "@") {
                    y = kinds.get_or(actual, 0)
                }
                if x == 0 && y == 2 {
                    kinds.insert(formal, y)
                    changed = true
                } else if y == 0 && x != 0 {
                    kinds.insert(actual, x)
                    changed = true
                } else if x != 0 && y != 0 && x != y {
                    diagnostic(p, i, "variable or parameter used as both scalar and array across call")
                }
                param = p.link[param]
                arg = p.link[arg]
            }
        }
    }
    kinds
}
