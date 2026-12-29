use std.str
pub fn command(i: i64) -> str { match i { 1 => "fmt", 2 => "set", 3 => "del", _ => "" } }
pub fn title(i: i64) -> str {
    match i {
        1 => "Format TOML canonically while preserving all comments",
        2 => "Set a TOML value at PATH while preserving comments",
        3 => "Delete a key, table, or array element at PATH while preserving comments",
        _ => "Read, query, or edit TOML (default: write compact JSON)"
    }
}
pub fn usage(c: i64) -> str {
    match c {
        1 => "Usage: htoml fmt [OPTIONS] [FILE]...",
        2 => "Usage: htoml set [OPTIONS] [ARG]...",
        3 => "Usage: htoml del [OPTIONS] <PATH> [FILE]",
        _ => "Usage: htoml [OPTIONS] [FILE]...\n       htoml [OPTIONS] <COMMAND>"
    }
}
pub fn options(c: i64) -> StrVec {
    if c == 1 { return str.split("check in-place output indent sort-keys"," ") }
    if c == 2 { return str.split("string raw in-place output"," ") }
    if c == 3 { return str.split("if-exists in-place output"," ") }
    str.split("toml check tagged get set set-str del string raw if-exists in-place output"," ")
}
pub fn short(s: str) -> str {
    if s == "in-place" { return "i" }
    if s == "output" { return "o" }
    if s == "help" { return "h" }
    if s == "version" { return "V" }
    ""
}
pub fn label(s: str) -> str {
    if s == "toml" { return "VER" }
    if s == "indent" { return "N" }
    if s == "set" { return "PATH=VALUE" }
    if s == "set-str" { return "PATH=TEXT" }
    if s == "get" || s == "del" || s == "output" { return "PATH" }
    ""
}
pub fn desc(c: i64, s: str) -> str {
    if s == "toml" { return "TOML specification version: 1.0 or 1.1 (default: 1.1)" }
    if s == "check" {
        if c == 1 { return "Check whether input is already formatted (exit 0 if formatted, 1 if changes needed)" }
        return "Validate one or more files (or stdin); print nothing on success"
    }
    if s == "tagged" { return "Tag scalars with their TOML types (toml-test JSON; exits 1 on invalid TOML without --get/--check)" }
    if s == "get" { return "Select a path: pkg.\"a.b\".0, arr[0].name, items[-1]" }
    if s == "set" { return "Set a TOML value at PATH, preserving comments (repeatable)" }
    if s == "set-str" { return "Set a raw string value at PATH without TOML quotes (repeatable)" }
    if s == "del" { return "Delete a key, table, or array element at PATH, preserving comments (repeatable)" }
    if s == "string" || s == "raw" {
        if c == 2 { return "Treat VALUE as a raw string instead of a TOML literal" }
        return "Treat --set values as raw strings instead of TOML literals"
    }
    if s == "if-exists" {
        if c == 3 { return "Ignore missing path instead of exiting 1" }
        return "Ignore missing paths when using --del"
    }
    if s == "in-place" {
        if c == 1 { return "Format FILE(s) in place atomically (preserves permissions)" }
        return "Edit FILE in place atomically (preserves permissions)"
    }
    if s == "output" {
        if c == 1 { return "Write formatted output to PATH instead of stdout" }
        return "Write output to PATH instead of stdout"
    }
    if s == "indent" { return "Spaces per indent level in multiline arrays and inline tables (default: 2)" }
    if s == "sort-keys" { return "Sort keys and tables alphabetically" }
    if s == "help" { return "Print help" }
    "Print version"
}
fn row(prefix: str, width: i64, text: str) {
    var line = StringBuilder.new()
    line.push_str(prefix+str.repeat(" ",width-str.len(prefix)))
    let words = str.split(text," ")
    for j in 0..words.len() {
        let w = words.get(j)
        if line.len()+1+str.len(w) > 100 {
            println(line.finish()); line = StringBuilder.new(); line.push_str(str.repeat(" ",width))
        } else if j > 0 { line.push_byte(32) }
        line.push_str(w)
    }
    println(line.finish())
}
pub fn help(c: i64) {
    println(title(c)+"\n\n"+usage(c))
    var width = 23
    if c == 0 {
        println("\nCommands:")
        for j in 1..4 { println("  "+command(j)+"  "+title(j)) }
        width = 29
    }
    println("\nArguments:")
    if c == 0 { row("  [FILE]...",13,"Read FILE (multiple require --check), or stdin when omitted or -; use -- - for a file named -") }
    if c == 1 { println("  [FILE]...  Files to format (stdin when omitted or -)") }
    if c == 2 { println("  [ARG]...  PATH=VALUE [FILE], or PATH VALUE [FILE]") }
    if c == 3 { println("  <PATH>  Path to delete\n  [FILE]  Read FILE, or stdin when omitted or -") }
    println("\nOptions:")
    var opts = options(c)
    opts.push("help"); if c == 0 { opts.push("version") }
    for j in 0..opts.len() {
        let s = opts.get(j)
        if s == "raw" { continue }
        var pre = StringBuilder.new()
        if short(s) == "" { pre.push_str("      ") } else { pre.push_str("  -"+short(s)+", ") }
        pre.push_str("--"+s)
        if label(s) != "" { pre.push_str(" <"+label(s)+">") }
        if s == "string" { pre.push_str(", --raw") }
        row(pre.finish(),width,desc(c,s))
        if s == "indent" { println(str.repeat(" ",width)+"[default: 2]") }
    }
    if c == 0 { println("\nRead, query, edit (--set/--del), or format (fmt) TOML 1.1 (or 1.0 with --toml 1.0). Exit 0 on success, 1 for missing key, fmt --check mismatch, or invalid TOML in --tagged decoder mode, 2 for other errors.") }
    else { println("\nGlobal Options:\n      --toml <VER>  "+desc(c,"toml")) }
}
