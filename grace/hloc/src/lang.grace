use std.str

pub const F_NEST: i64 = 1
pub const F_DQ: i64 = 2
pub const F_SQ: i64 = 4
pub const F_SQ_RAW: i64 = 8
pub const F_CHAR: i64 = 16
pub const F_BT: i64 = 32
pub const F_BT_RAW: i64 = 64
pub const F_RAW_H: i64 = 128
pub const F_TRIPLE: i64 = 256
pub const F_HASH_WORD: i64 = 512
pub const F_CPP_RAW: i64 = 1024
pub const F_SWIFT_RAW: i64 = 2048
pub const F_LUA_LONG: i64 = 4096
pub const F_DQ_RAW: i64 = 8192
pub const F_STR_NO_NL: i64 = 16384
pub const F_CODE_ESC: i64 = 32768
pub const F_SQ_NO_IDENT: i64 = 65536
pub const F_QUOTE_YAML: i64 = 131072
pub const F_SQ_JS_KW: i64 = 262144
pub const F_MARKUP: i64 = 524288
pub const F_JS_REGEX: i64 = 1048576
pub const QUOTES: i64 = F_DQ | F_SQ
pub const C_LIT: i64 = F_DQ | F_CHAR
pub const SH_LIT: i64 = F_DQ | F_SQ | F_SQ_RAW
pub const MARKUP_LIT: i64 = SH_LIT | F_DQ_RAW | F_MARKUP

pub fn name(id: i64) -> str {
    match id {
        0 => "Blood",
        1 => "Rust",
        2 => "TypeScript",
        3 => "TSX",
        4 => "JavaScript",
        5 => "JSX",
        6 => "C",
        7 => "C Header",
        8 => "C++",
        9 => "Objective-C",
        10 => "Go",
        11 => "Python",
        12 => "Zig",
        13 => "Swift",
        14 => "Java",
        15 => "Kotlin",
        16 => "Scala",
        17 => "Ruby",
        18 => "Shell",
        19 => "Lua",
        20 => "SQL",
        21 => "HTML",
        22 => "XML",
        23 => "CSS",
        24 => "SCSS",
        25 => "JSON",
        26 => "YAML",
        27 => "TOML",
        28 => "Markdown",
        29 => "Makefile",
        30 => "Dockerfile",
        31 => "Haskell",
        32 => "OCaml",
        33 => "Elixir",
        34 => "LLVM IR",
        35 => "Nix",
        36 => "Protobuf",
        37 => "GraphQL",
        38 => "TeX",
        _ => ""
    }
}

pub fn exts(id: i64) -> str {
    match id {
        0 => "blood",
        1 => "rs",
        2 => "ts,mts,cts",
        3 => "tsx",
        4 => "js,mjs,cjs",
        5 => "jsx",
        6 => "c",
        7 => "h",
        8 => "cpp,cc,cxx,hpp,hh,hxx",
        9 => "m,mm",
        10 => "go",
        11 => "py,pyi,pyw",
        12 => "zig,zon",
        13 => "swift",
        14 => "java",
        15 => "kt,kts",
        16 => "scala,sc,sbt",
        17 => "rb,rake,gemspec",
        18 => "sh,bash,zsh,ksh,fish",
        19 => "lua",
        20 => "sql",
        21 => "html,htm,xhtml",
        22 => "xml,svg,plist",
        23 => "css",
        24 => "scss,sass,less",
        25 => "json",
        26 => "yaml,yml",
        27 => "toml",
        28 => "md,markdown,mdx",
        29 => "mk,mak",
        30 => "dockerfile",
        31 => "hs,lhs",
        32 => "ml,mli",
        33 => "ex,exs",
        34 => "ll",
        35 => "nix",
        36 => "proto",
        37 => "graphql,gql",
        38 => "tex,sty,cls",
        _ => ""
    }
}

pub fn alias(id: i64) -> str {
    match id {
        9 => "objc",
        30 => "containerfile",
        34 => "llvm",
        _ => ""
    }
}

pub fn line(id: i64) -> str {
    match id {
        0 => "//",
        1 => "//",
        2 => "//",
        3 => "//",
        4 => "//",
        5 => "//",
        6 => "//",
        7 => "//",
        8 => "//",
        9 => "//",
        10 => "//",
        11 => "#",
        12 => "//",
        13 => "//",
        14 => "//",
        15 => "//",
        16 => "//",
        17 => "#",
        18 => "#",
        19 => "--",
        20 => "--",
        24 => "//",
        26 => "#",
        27 => "#",
        29 => "#",
        30 => "#",
        31 => "--",
        33 => "#",
        34 => ";",
        35 => "#",
        36 => "//",
        37 => "#",
        38 => "%",
        _ => ""
    }
}

pub fn block(id: i64) -> str {
    match id {
        1 => "/*",
        2 => "/*",
        3 => "/*",
        4 => "/*",
        5 => "/*",
        6 => "/*",
        7 => "/*",
        8 => "/*",
        9 => "/*",
        10 => "/*",
        13 => "/*",
        14 => "/*",
        15 => "/*",
        16 => "/*",
        19 => "--[",
        20 => "/*",
        21 => "<!--",
        22 => "<!--",
        23 => "/*",
        24 => "/*",
        31 => "{-",
        32 => "(*",
        35 => "/*",
        36 => "/*",
        _ => ""
    }
}

pub fn flags(id: i64) -> i64 {
    match id {
        0 => C_LIT | F_RAW_H,
        1 => C_LIT | F_NEST | F_RAW_H,
        2 => QUOTES | F_BT | F_JS_REGEX,
        3 => QUOTES | F_BT | F_STR_NO_NL | F_SQ_NO_IDENT | F_SQ_JS_KW | F_JS_REGEX,
        4 => QUOTES | F_BT | F_JS_REGEX,
        5 => QUOTES | F_BT | F_STR_NO_NL | F_SQ_NO_IDENT | F_SQ_JS_KW | F_JS_REGEX,
        6 => C_LIT,
        7 => C_LIT,
        8 => C_LIT | F_CPP_RAW,
        9 => C_LIT,
        10 => C_LIT | F_BT | F_BT_RAW,
        11 => QUOTES | F_TRIPLE,
        12 => C_LIT,
        13 => C_LIT | F_NEST | F_TRIPLE | F_SWIFT_RAW,
        14 => C_LIT | F_TRIPLE,
        15 => C_LIT | F_NEST | F_TRIPLE,
        16 => C_LIT | F_NEST | F_TRIPLE,
        17 => QUOTES | F_CODE_ESC,
        18 => SH_LIT | F_HASH_WORD | F_CODE_ESC,
        19 => QUOTES | F_LUA_LONG,
        20 => SH_LIT,
        21 => MARKUP_LIT,
        22 => MARKUP_LIT,
        23 => QUOTES,
        24 => QUOTES,
        25 => F_DQ,
        26 => SH_LIT | F_QUOTE_YAML,
        27 => SH_LIT | F_TRIPLE,
        28 => 0,
        29 => SH_LIT | F_STR_NO_NL | F_SQ_NO_IDENT,
        30 => SH_LIT,
        31 => C_LIT | F_NEST,
        32 => C_LIT | F_NEST,
        33 => QUOTES | F_TRIPLE,
        34 => F_DQ,
        35 => F_DQ | F_CODE_ESC,
        36 => QUOTES,
        37 => F_DQ | F_TRIPLE,
        38 => 0,
        _ => 0
    }
}

fn match_ext_key(key: i64) -> i64 {
    match key {
        422726037348 => 0, // blood
        29299 => 1, // rs
        29811 => 2, // ts
        7173235 => 2, // mts
        6517875 => 2, // cts
        7631736 => 3, // tsx
        27251 => 4, // js
        7170675 => 4, // mjs
        6515315 => 4, // cjs
        6976376 => 5, // jsx
        99 => 6, // c
        104 => 7, // h
        6516848 => 8, // cpp
        25443 => 8, // cc
        6518904 => 8, // cxx
        6844528 => 8, // hpp
        26728 => 8, // hh
        6846584 => 8, // hxx
        109 => 9, // m
        28013 => 9, // mm
        26479 => 10, // go
        28793 => 11, // py
        7371113 => 11, // pyi
        7371127 => 11, // pyw
        8022375 => 12, // zig
        8023918 => 12, // zon
        495924635252 => 13, // swift
        1784772193 => 14, // java
        27508 => 15, // kt
        7042163 => 15, // kts
        495588568161 => 16, // scala
        29539 => 16, // sc
        7561844 => 16, // sbt
        29282 => 17, // rb
        1918987109 => 17, // rake
        29103443363784035 => 17, // gemspec
        29544 => 18, // sh
        1650553704 => 18, // bash
        8024936 => 18, // zsh
        7041896 => 18, // ksh
        1718186856 => 18, // fish
        7107937 => 19, // lua
        7565676 => 20, // sql
        1752460652 => 21, // html
        6845549 => 21, // htm
        517148536172 => 21, // xhtml
        7892332 => 22, // xml
        7566951 => 22, // svg
        482855187316 => 22, // plist
        6517619 => 23, // css
        1935897459 => 24, // scss
        1935766387 => 24, // sass
        1818588019 => 24, // less
        1785950062 => 25, // json
        2036428140 => 26, // yaml
        7957868 => 26, // yml
        1953459564 => 27, // toml
        28004 => 28, // md
        7881706628447172462 => 28, // markdown
        7169144 => 28, // mdx
        28011 => 29, // mk
        7168363 => 29, // mak
        26739 => 31, // hs
        7104627 => 31, // lhs
        28012 => 32, // ml
        7171177 => 32, // mli
        25976 => 33, // ex
        6649971 => 33, // exs
        27756 => 34, // ll
        7235960 => 35, // nix
        482956244079 => 36, // proto
        29117685424484716 => 37, // graphql
        6779244 => 37, // gql
        7628152 => 38, // tex
        7566457 => 38, // sty
        6515827 => 38, // cls
        _ => -1
    }
}

pub fn detect_lang(leaf: str) -> i64 {
    let dot = str.rfind(leaf,".")
    let n = str.len(leaf)
    if dot > 0 && n-dot <= 9 {
        var key = 0
        for i in dot+1..n {
            var b = str.byte_at(leaf,i)
            if b >= 65 && b <= 90 { b += 32 }
            key = (key << 8) | b
        }
        let id = match_ext_key(key)
        if id >= 0 { return id }
    }
    let l = str.to_lower(leaf)
    if dot < 0 {
        if l == "makefile" || leaf == "GNUmakefile" { return 29 }
        if leaf == "Rakefile" || leaf == "Gemfile" { return 17 }
        if l == "dockerfile" || l == "containerfile" { return 30 }
    } else if dot == 0 {
        if leaf == ".profile" || leaf == ".bashrc" || leaf == ".bash_profile" || leaf == ".zshrc" { return 18 }
    } else if str.starts_with(l,"dockerfile.") || str.starts_with(l,"containerfile.") || str.ends_with(l,".dockerfile") { return 30 }
    -1
}
pub fn type_id(token: str) -> i64 {
    let t = str.to_lower(str.strip_prefix(token,"."))
    if t == "" || str.contains(t,",") { return -1 }
    for i in 0..39 {
        if str.to_lower(name(i)) == t || alias(i) == t || str.contains(","+exts(i)+",",","+t+",") { return i }
    }
    -1
}
