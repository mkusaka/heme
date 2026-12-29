use std.str
use regex
use std.io
pub fn hex(x: i64) -> str {
    let digits = "0123456789abcdef"
    let h = x/16
    let l = x%16
    str.slice(digits,h,h+1)+str.slice(digits,l,l+1)
}
pub fn display_safe(path: str) -> str {
    let b = Bytes.from_str(path)
    var out = StringBuilder.new()
    var p = 0
    while p < b.len() {
        let c = regex.scalar(b,p,b.len())
        if c < 0 { out.push_str("\\x"+hex(b[p])) } else {
            for k in 0..regex.width(c) { out.push_byte(b[p+k]) }
        }
        p += regex.width(c)
    }
    out.finish()
}
pub fn invalid_at(b: Bytes) -> i64 {
    var p = 0
    while p < b.len() {
        let c = regex.scalar(b,p,b.len())
        if c < 0 {
            let x = b[p]
            if x < 194 || x > 244 { return p }
            var j = p+1
            if j < b.len() {
                let y = b[j]
                if (x == 224 && y < 160) || (x == 237 && y >= 160) || (x == 240 && y < 144) || (x == 244 && y >= 144) { return j }
            }
            while j < b.len() && b[j] >= 128 && b[j] < 192 { j += 1 }
            return j
        }
        p += regex.width(c)
    }
    -1
}
pub fn distance(a: str, b: str) -> i64 {
    let n = str.len(a); let m = str.len(b)
    if n > m+3 || m > n+3 { return 4 }
    let w = m+1
    var d: Vec[i64] = Vec.zeroed((n+1)*w)
    for i in 0..n+1 { d[i*w] = i }
    for j in 0..w { d[j] = j }
    for i in 1..n+1 {
        for j in 1..w {
            let k = i*w+j
            var x = d[k-w-1]
            if str.byte_at(a,i-1) != str.byte_at(b,j-1) { x += 1 }
            if x > d[k-1]+1 { x = d[k-1]+1 }
            if x > d[k-w]+1 { x = d[k-w]+1 }
            if i > 1 && j > 1 && str.byte_at(a,i-1) == str.byte_at(b,j-2) && str.byte_at(a,i-2) == str.byte_at(b,j-1) && x > d[k-2*w-2]+1 { x = d[k-2*w-2]+1 }
            d[k] = x
        }
    }
    d[n*w+m]
}
pub fn help() { io.print("usage: hsd [OPTIONS] FIND REPLACE [FILES...]\n\nFind and replace text across stdin or files (atomic in-place rename).\nWith no FILE, or when FILE is - before --, read stdin (use -- - for a literal -).\n\nOptions:\n  -F, --fixed-strings         Treat FIND and REPLACE as literal strings (no escape or "+"$"+" expansion)\n  -p, --preview               Print unified diff preview to stdout without modifying files\n  -n, --max-replacements N    Cap replacements per file (0 = unlimited)\n  -f, --flags FLAGS           Match flags: c (case-sensitive), e (disable multi-line), i (ignore-case), m (multi-line, default), s (dot matches newline), w (whole-word)\n      --stdin                 Read from standard input and write to standard output\n      --json                  Print JSON summary {files_scanned, files_changed, replacements, preview?}\n      --completions SHELL     Print shell completion script (bash, zsh, or fish) and exit 0\n  -h, --help                  Show this help and exit 0\n  -V, --version               Show version and exit 0\n\nReplacement syntax (regex mode):\n  \\n, \\r, \\t, \\\\              Newline, carriage return, tab, backslash\n  \\b, \\f, \\', \\\"              Backspace, form feed, single quote, double quote\n  \\xHH, \\uHHHH, \\NN, \\NNN     Hex, Unicode, or octal (UTF-8 output)\n  Invalid escapes keep all backslashes literal.\n  "+"$"+""+"$"+"                          Literal "+"$"+"\n  "+"$"+"0, "+"$"+"{0}                    Entire matched text\n  "+"$"+"1, "+"$"+"{1}                    Numbered capture group (1-based)\n  "+"$"+"name, "+"$"+"{name}              Named capture group ((?P<name>...) or (?<name>...))\n\nExit codes: 0 success (including EPIPE), 2 usage / regex / capture / I/O error.\n") }
