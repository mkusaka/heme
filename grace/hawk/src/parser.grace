use std.str
use std.sys
use syntax
use regex_ere
use record
use std.collections.{StrMap}

// Arena: parallel operation and operand tables. Zero denotes an omitted node.
pub struct Program {
    pub src: str,
    pub at: i64,
    pub line: i64,
    pub tok: str,
    pub safe: bool,
    pub posix: bool,
    pub ops: StrVec,
    pub a: Vec[i64],
    pub b: Vec[i64],
    pub c: Vec[i64],
    pub link: Vec[i64],
    pub lines: Vec[i64],
    pub rules: Vec[i64],
    pub funcs: StrMap,
    pub ctx: str,
    pub loops: i64,
    pub files: StrVec,
    pub starts: Vec[i64]
}

pub fn init(src: str, safe: bool, posix: bool, files: StrVec, starts: Vec[i64]) -> Program {
    Program {
        src: src,
        at: 0,
        line: 1,
        tok: "",
        safe: safe,
        posix: posix,
        ops: StrVec.new(),
        a: Vec.new(),
        b: Vec.new(),
        c: Vec.new(),
        link: Vec.new(),
        lines: Vec.new(),
        rules: Vec.new(),
        funcs: StrMap.new(),
        ctx: "",
        loops: 0,
        files: files,
        starts: starts
    }
}

pub fn loc(p: Program, line: i64) -> str {
    var i = p.starts.len()
    while i > 0 {
        i -= 1
        if line >= p.starts[i] {
            return "at source line " + str.from_i64(line - p.starts[i] + 1) + " source file " + p.files.get(i)
        }
    }
    "at source line " + str.from_i64(line)
}

fn err(p: Program, msg: str) {
    var prefix = "hawk: "
    if p.safe {
        prefix = prefix + "safe mode: "
    }
    eprintln(prefix + "syntax error " + loc(p, p.line) + ": " + msg)
    sys.exit(2)
}

fn unsafe_op(p: Program, s: str) {
    if p.safe {
        eprintln("hawk: safe mode: " + s + " is unsafe")
        sys.exit(2)
    }
}

fn node(mut p: Program, op: str, a: i64, b: i64, c: i64) -> i64 {
    let id = p.ops.len()
    p.ops.push(op)
    p.a.push(a)
    p.b.push(b)
    p.c.push(c)
    p.link.push(0)
    p.lines.push(p.line)
    id
}

fn quoted(mut p: Program, end: i64) -> str {
    var b = Bytes.new()
    var cls = false
    while p.at < str.len(p.src) {
        let c = str.byte_at(p.src, p.at)
        p.at += 1
        if c == end && !cls {
            return b.to_str()
        }
        if c == 10 {
            break
        }
        if c == 92 && p.at < str.len(p.src) {
            let d = str.byte_at(p.src, p.at)
            p.at += 1
            if d == 10 {
                p.line += 1
                continue
            }
            b.push(c)
            b.push(d)
            continue
        }
        if end == 47 && c == 91 {
            cls = true
        }
        if c == 93 {
            cls = false
        }
        b.push(c)
    }
    if end == 47 {
        err(p, "non-terminated regular expression")
    }
    err(p, "non-terminated string")
    ""
}

fn lex(mut p: Program) -> str {
    let s = p.src
    let n = str.len(s)
    while p.at < n {
        let a = p.at
        let c = str.byte_at(s, a)
        p.at += 1
        let d = str.byte_at(s, p.at)
        if c == 32 || c == 9 || c == 13 {
            continue
        }
        if c == 92 && d == 10 {
            p.at += 1
            p.line += 1
            continue
        }
        if c == 35 {
            while p.at < n && str.byte_at(s, p.at) != 10 {
                p.at += 1
            }
            continue
        }
        if c == 10 {
            return "\n"
        }
        if syntax.alpha(c) {
            while syntax.alpha(str.byte_at(s, p.at)) || syntax.digit(str.byte_at(s, p.at)) {
                p.at += 1
            }
            return str.slice(s, a, p.at)
        }
        if syntax.digit(c) || (c == 46 && syntax.digit(d)) {
            p.at = syntax.number_end(s, a)
            return "#" + str.slice(s, a, p.at)
        }
        if c == 34 {
            return "\"" + syntax.unescape(quoted(mut p, 34))
        }
        let pair = str.slice(s, a, a + 2)
        if !p.posix && pair == "**" {
            p.at += 1
            if str.byte_at(s, p.at) == 61 {
                p.at += 1
                return "^="
            }
            return "^"
        }
        if str.len(pair) == 2 && syntax.member(pair, "++ -- == != <= >= >> && || !~ += -= *= /= %= ^=") {
            p.at += 1
            return pair
        }
        if c == 38 {
            err(p, "syntax error: unexpected '&'")
        }
        if !str.contains("(){}[],;?:$|+-*/%^<>=!~", str.from_byte(c)) {
            err(p, "syntax error: unexpected character")
        }
        return str.from_byte(c)
    }
    ""
}

fn advance(mut p: Program) {
    if p.tok == "\n" {
        p.line += 1
    }
    let t = lex(mut p)
    p.tok = t
}

fn eat(mut p: Program, t: str) -> bool {
    if p.tok != t {
        return false
    }
    advance(mut p)
    true
}

fn need(mut p: Program, t: str) {
    if !eat(mut p, t) {
        err(p, "syntax error: expected '" + t + "'")
    }
}

fn nl(mut p: Program) {
    while eat(mut p, "\n") {
    }
}

fn sep(mut p: Program) {
    while eat(mut p, "\n") || eat(mut p, ";") {
    }
}

fn term(t: str) -> bool {
    t == "" || t == ";" || t == "\n" || t == "}"
}

fn lv(op: str) -> bool {
    op == "$" || str.starts_with(op, "@") || str.starts_with(op, "[")
}

fn args(mut p: Program, pr: bool) -> i64 {
    var head = expr(mut p, 1, pr)
    var tail = head
    while eat(mut p, ",") {
        nl(mut p)
        let j = expr(mut p, 1, pr)
        p.link[tail] = j
        tail = j
    }
    head
}

fn checkcall(p: Program, t: str, h: i64) {
    var n = 0
    var i = h
    while i != 0 {
        n += 1
        i = p.link[i]
    }
    if t == "system" {
        unsafe_op(p, t)
    }
    if t == "rand" && n != 0 {
        err(p, "function rand takes no arguments")
    }
    if t == "length" && n > 1 {
        err(p, "function length has too many arguments")
    }
    if syntax.member(t, "srand fflush") && n > 1 {
        err(p, "builtin function takes at most 1 argument")
    }
    if syntax.member(t, "sin cos exp log sqrt int tolower toupper system close") && n != 1 {
        err(p, "builtin function expects 1 argument")
    }
    if syntax.member(t, "atan2 index match") && n != 2 {
        err(p, "builtin function expects 2 arguments")
    }
    if t == "index" && str.starts_with(p.ops.get(p.link[h]), "R") {
        err(p, "index() doesn't permit regular expressions")
    }
    if syntax.member(t, "split substr sub gsub") && (n < 2 || n > 3) {
        var name = t
        if t == "sub" || t == "gsub" {
            name = "sub/gsub"
        }
        err(p, name + " expects 2 or 3 arguments")
    }
    if t == "split" && !str.starts_with(p.ops.get(p.link[h]), "@") {
        err(p, "syntax error: second argument of split must be an array name")
    }
    if (t == "sub" || t == "gsub") && n == 3 && !lv(p.ops.get(p.link[p.link[h]])) {
        err(p, "syntax error: third argument of sub/gsub must be an lvalue")
    }
    if t == "sprintf" && n == 0 {
        err(p, "sprintf requires at least 1 argument")
    }
}

fn atom(mut p: Program, pr: bool) -> i64 {
    let t = p.tok
    if t == "\n" || t == "else" {
        err(p, "syntax error: expected expression")
    }
    if t == "/" || t == "/=" {
        if t == "/=" {
            p.at -= 1
        }
        let r = quoted(mut p, 47)
        let msg = regex_ere.error(r, record.utf8(p.posix))
        if msg == "regular expression too deeply nested" {
            err(p, "regular expression nesting too deep")
        }
        if msg != "" {
            err(p, msg)
        }
        advance(mut p)
        return node(mut p, "R" + r, 0, 0, 0)
    }
    let adjacent = str.byte_at(p.src, p.at) == 40
    advance(mut p)
    if str.starts_with(t, "#") || str.starts_with(t, "\"") {
        return node(mut p, t, 0, 0, 0)
    }
    if t == "(" {
        if p.tok == ")" {
            err(p, "syntax error: empty parentheses '()'")
        }
        let x = args(mut p, false)
        need(mut p, ")")
        return node(mut p, "group", x, 0, 0)
    }
    if syntax.member(t, "$ ! + - ++ --") {
        var level = 12
        if t == "$" {
            level = 15
        }
        let x = expr(mut p, level, pr)
        if (t == "++" || t == "--") && !lv(p.ops.get(x)) {
            err(p, "syntax error: invalid increment/decrement operand")
        }
        if t == "$" {
            return node(mut p, t, x, 0, 0)
        }
        return node(mut p, "u" + t, x, 0, 0)
    }
    if t == "getline" {
        var dest = 0
        var src = 0
        if syntax.ident(p.tok) || p.tok == "$" {
            if str.slice(p.src, p.at, p.at + 2) == "[]" {
                err(p, "syntax error: empty subscript in getline")
            }
            dest = atom(mut p, pr)
        }
        if eat(mut p, "<") {
            unsafe_op(p, "getline < file")
            src = expr(mut p, 9, pr)
        }
        return node(mut p, t, dest, src, 0)
    }
    if syntax.ident(t) {
        if (syntax.builtin(t) || adjacent) && eat(mut p, "(") {
            var h = 0
            if p.tok != ")" {
                h = args(mut p, false)
            }
            need(mut p, ")")
            checkcall(p, t, h)
            return node(mut p, "!" + t, h, 0, 0)
        }
        if t == "length" {
            return node(mut p, "!length", 0, 0, 0)
        }
        if syntax.builtin(t) {
            err(p, "syntax error: builtin '" + t + "' requires '('")
        }
        if eat(mut p, "[") {
            if p.tok == "]" {
                err(p, "syntax error: empty subscript")
            }
            let h = args(mut p, false)
            need(mut p, "]")
            return node(mut p, "[" + t, h, 0, 0)
        }
        return node(mut p, "@" + t, 0, 0, 0)
    }
    if t == "" {
        err(p, "syntax error: unexpected end of input in expression")
    }
    err(p, "syntax error: expected expression")
    0
}

fn expr(mut p: Program, minp: i64, pr: bool) -> i64 {
    var x = atom(mut p, pr)
    while true {
        var op = p.tok
        if pr && syntax.member(op, "> >> |") {
            break
        }
        var prec = syntax.precedence(op)
        if prec == 0 && ((syntax.ident(op) && op != "else") || op == "(" || op == "$" || op == "!" || str.starts_with(op, "#") || str.starts_with(op, "\"")) {
            prec = 9
            op = "cat"
        }
        if prec < minp && !(prec == 1 && minp == 8 && lv(p.ops.get(x))) {
            break
        }
        if pr && p.posix && prec == 7 {
            err(p, "syntax error: expected statement terminator")
        }
        if op != "cat" {
            advance(mut p)
        }
        if op == "++" || op == "--" {
            if !lv(p.ops.get(x)) {
                if syntax.member(p.ops.get(x), "++ --") {
                    err(p, "syntax error: expected expression")
                }
                err(p, "syntax error: invalid increment/decrement operand")
            }
            x = node(mut p, op, x, 0, 0)
            continue
        }
        if prec == 1 && !lv(p.ops.get(x)) {
            err(p, "syntax error: invalid assignment target")
        }
        if prec == 7 && syntax.precedence(p.ops.get(x)) == 7 {
            err(p, "syntax error: relational operators cannot be chained")
        }
        if op == "|" {
            unsafe_op(p, "cmd | getline")
        }
        if op == "?" {
            if !p.posix {
                nl(mut p)
            }
            let yes = expr(mut p, 1, pr)
            need(mut p, ":")
            if !p.posix {
                nl(mut p)
            }
            let no = expr(mut p, 1, pr)
            x = node(mut p, op, x, yes, no)
            continue
        }
        if op == "&&" || op == "||" {
            nl(mut p)
        }
        var next = prec + 1
        if prec == 1 || op == "^" {
            next = prec
        }
        let y = expr(mut p, next, pr)
        x = node(mut p, op, x, y, 0)
    }
    x
}

fn statement(mut p: Program) -> i64 {
    let t = p.tok
    if t == "BEGIN" || t == "END" {
        err(p, "syntax error: illegal BEGIN/END inside block")
    }
    if t == "function" {
        err(p, "illegal nested function")
    }
    if t == "}" {
        err(p, "syntax error: unexpected '}'")
    }
    if t == ")" {
        err(p, "syntax error: extra ')'")
    }
    if t == "," {
        err(p, "syntax error: expected statement terminator")
    }
    if eat(mut p, "{") {
        var h = 0
        var last = 0
        sep(mut p)
        while p.tok != "}" {
            if p.tok == "" {
                if h == 0 {
                    err(p, "syntax error: unexpected end of input")
                }
                err(p, "syntax error: unterminated '{'")
            }
            let j = statement(mut p)
            if h == 0 {
                h = j
            } else {
                p.link[last] = j
            }
            last = j
            sep(mut p)
        }
        advance(mut p)
        return node(mut p, "block", h, 0, 0)
    }
    if eat(mut p, ";") {
        return node(mut p, "block", 0, 0, 0)
    }
    if t == "print" || t == "printf" {
        advance(mut p)
        var h = 0
        var dest = 0
        var red = 0
        if p.tok == "(" && str.byte_at(p.src, p.at) == 41 {
            err(p, "syntax error: empty argument list")
        }
        if !term(p.tok) && !syntax.member(p.tok, "> >> |") {
            h = args(mut p, true)
        }
        if h == 0 && t == "printf" {
            err(p, "syntax error: printf requires a format string")
        }
        if syntax.member(p.tok, "> >> |") {
            var q = h
            while q != 0 {
                if syntax.precedence(p.ops.get(q)) == 7 {
                    err(p, "comparison before print redirection requires parentheses")
                }
                q = p.link[q]
            }
            unsafe_op(p, "print " + p.tok)
            red = node(mut p, p.tok, 0, 0, 0)
            advance(mut p)
            dest = expr(mut p, 1, false)
        }
        return node(mut p, t, h, dest, red)
    }
    if t == "if" || t == "while" || t == "for" || t == "do" {
        advance(mut p)
        var cond = 0
        var body = 0
        var other = 0
        if t != "if" {
            p.loops += 1
        }
        if t != "do" {
            need(mut p, "(")
            if p.tok != ";" {
                cond = expr(mut p, 1, false)
            }
            if t == "for" && eat(mut p, ";") {
                nl(mut p)
                var testid = 0
                var step = 0
                if p.tok != ";" {
                    testid = expr(mut p, 1, false)
                }
                need(mut p, ";")
                nl(mut p)
                if p.tok != ")" {
                    step = expr(mut p, 1, false)
                }
                cond = node(mut p, "loop", cond, testid, step)
            }
            need(mut p, ")")
        }
        nl(mut p)
        body = statement(mut p)
        sep(mut p)
        if t == "if" && eat(mut p, "else") {
            nl(mut p)
            other = statement(mut p)
        }
        if t == "do" {
            need(mut p, "while")
            need(mut p, "(")
            cond = expr(mut p, 1, false)
            need(mut p, ")")
            if !term(p.tok) {
                err(p, "syntax error: expected statement terminator")
            }
        }
        if t != "if" {
            p.loops -= 1
        }
        return node(mut p, t, cond, body, other)
    }
    if syntax.member(t, "break continue next nextfile return exit delete") {
        if (t == "next" || t == "nextfile") && syntax.member(p.ctx, "BEGIN END") {
            err(p, "illegal next or nextfile from " + p.ctx)
        }
        if (t == "break" || t == "continue") && p.loops == 0 {
            err(p, t + " illegal outside of loops")
        }
        if t == "return" && p.ctx != "function" {
            err(p, "return not in function")
        }
        advance(mut p)
        var x = 0
        if t == "delete" && str.slice(p.src, p.at, p.at + 2) == "[]" {
            err(p, "syntax error: empty subscript in delete")
        }
        if t == "delete" && !syntax.ident(p.tok) {
            err(p, "syntax error: expected array name after delete")
        }
        if syntax.member(t, "delete exit return") && !term(p.tok) {
            x = expr(mut p, 1, false)
        }
        return node(mut p, t, x, 0, 0)
    }
    let x = expr(mut p, 1, false)
    if p.ops.get(x) == "group" && p.link[p.a[x]] != 0 {
        err(p, "syntax error: expected 'in'")
    }
    x
}

fn function_def(mut p: Program) {
    let name = p.tok
    if !syntax.ident(name) {
        err(p, "syntax error: expected function name")
    }
    if syntax.builtin(name) {
        err(p, "syntax error: can't redefine builtin '" + name + "'")
    }
    if syntax.special(name) {
        err(p, "syntax error: function name '" + name + "' collides with special variable")
    }
    if p.funcs.get_or(name, 0) != 0 {
        err(p, "can't define function '" + name + "' more than once")
    }
    advance(mut p)
    need(mut p, "(")
    var first = 0
    var last = 0
    while p.tok != ")" {
        let s = p.tok
        if !syntax.ident(s) {
            err(p, "syntax error in parameter list of '" + name + "'")
        }
        if s == name {
            err(p, "'" + s + "' is both function name and parameter name")
        }
        if syntax.builtin(s) {
            err(p, "function '" + name + "': cannot use builtin '" + s + "' as parameter")
        }
        if syntax.special(s) {
            err(p, "function '" + name + "': cannot use special variable '" + s + "' as parameter")
        }
        var k = first
        while k != 0 {
            if p.ops.get(k) == s {
                err(p, "function '" + name + "': duplicate argument '" + s + "'")
            }
            k = p.link[k]
        }
        let j = node(mut p, s, 0, 0, 0)
        if first == 0 {
            first = j
        } else {
            p.link[last] = j
        }
        last = j
        advance(mut p)
        if !eat(mut p, ",") {
            break
        }
        nl(mut p)
        if p.tok == ")" {
            err(p, "syntax error in parameter list of '" + name + "'")
        }
    }
    need(mut p, ")")
    nl(mut p)
    p.ctx = "function"
    let body = statement(mut p)
    let id = node(mut p, "function", first, body, 0)
    p.funcs.insert(name, id)
}

pub fn parse(mut p: Program) {
    node(mut p, "", 0, 0, 0)
    advance(mut p)
    sep(mut p)
    while p.tok != "" {
        p.ctx = "rule"
        var x = 0
        var y = 0
        var body = 0
        if eat(mut p, "function") || (!p.posix && eat(mut p, "func")) {
            function_def(mut p)
            sep(mut p)
            continue
        }
        if p.tok == "BEGIN" || p.tok == "END" {
            p.ctx = p.tok
            advance(mut p)
            nl(mut p)
            if p.tok != "{" {
                err(p, "expected '{' after " + p.ctx)
            }
        } else if p.tok != "{" {
            x = expr(mut p, 1, false)
            if eat(mut p, ",") {
                nl(mut p)
                y = expr(mut p, 1, false)
            }
        }
        if p.tok == "{" {
            body = statement(mut p)
        } else {
            body = node(mut p, "print", 0, 0, 0)
        }
        let j = node(mut p, p.ctx, x, y, body)
        p.rules.push(j)
        sep(mut p)
    }
}
