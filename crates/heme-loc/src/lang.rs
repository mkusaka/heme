//! `apps/blood-loc/lang.blood`.
use crate::*;

/// Every language `blood-loc` counts, in `LANGS` row order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangId {
    Blood,
    Rust,
    TypeScript,
    Tsx,
    JavaScript,
    Jsx,
    C,
    CHeader,
    Cpp,
    ObjectiveC,
    Go,
    Python,
    Zig,
    Swift,
    Java,
    Kotlin,
    Scala,
    Ruby,
    Shell,
    Lua,
    Sql,
    Html,
    Xml,
    Css,
    Scss,
    Json,
    Yaml,
    Toml,
    Markdown,
    Makefile,
    Dockerfile,
    Haskell,
    OCaml,
    Elixir,
    LlvmIr,
    Nix,
    Protobuf,
    GraphQl,
    Tex,
}

pub const LANG_COUNT: u64 = 39;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineStyle {
    None,
    Slash,
    Hash,
    Dash,
    Semi,
    Percent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockStyle {
    None,
    SlashStar,
    Html,
    BraceDash,
    ParenStar,
    Lua,
}

// Lexical flags (`LangSpec.flags`): nested blocks, quotes, escapes, raw/triple strings, and line bounds.
pub const F_NEST: u32 = 1;

pub const F_DQ: u32 = 2;

pub const F_SQ: u32 = 4;

pub const F_SQ_RAW: u32 = 8;

pub const F_CHAR: u32 = 16;

pub const F_BT: u32 = 32;

pub const F_BT_RAW: u32 = 64;

pub const F_RAW_H: u32 = 128;

pub const F_TRIPLE: u32 = 256;

pub const F_HASH_WORD: u32 = 512;

pub const F_CPP_RAW: u32 = 1024;

pub const F_SWIFT_RAW: u32 = 2048;

pub const F_LUA_LONG: u32 = 4096;

/// Double quotes treat `\` as a literal byte (no escape sequence; e.g. HTML/XML attributes).
pub const F_DQ_RAW: u32 = 8192;

/// Unescaped `\n` terminates single- and double-quoted strings (multiline forms still cross lines).
pub const F_STR_NO_NL: u32 = 16384;

/// Backslash outside quotes escapes the following byte (e.g. `it\'s` in Shell/Ruby/Nix).
pub const F_CODE_ESC: u32 = 32768;

/// `'` immediately after an identifier byte is an apostrophe, not a string opener.
pub const F_SQ_NO_IDENT: u32 = 65536;

/// `"` and `'` only open strings at YAML node start (line start, after `:`/`-`/`?` + whitespace,
/// after `:` following a closed node, inside flow `[...]`/`{...}` after `[`, `{`, `,`, or after
/// a tag/anchor + whitespace), and `#` only starts a comment after whitespace.
pub const F_QUOTE_YAML: u32 = 131072;

/// With `F_SQ_NO_IDENT`, allow `'` directly after JS/TS keywords that can precede a string literal.
pub const F_SQ_JS_KW: u32 = 262144;

/// `"` and `'` only open strings inside HTML/XML tags (`<...>`) after `=` or whitespace.
pub const F_MARKUP: u32 = 524288;

/// `/` (when not `//` or `/*`) opens a regex literal (with `\` escapes and `[...]` classes,
/// terminated at `\n`) in JS/TS expression-start positions; with `F_SQ_JS_KW`, skip JSX `</` and `/>`.
pub const F_JS_REGEX: u32 = 1048576;

/// XML `<![CDATA[...]]>` raw character data sections (with `F_MARKUP`).
pub(crate) const F_CDATA: u32 = 2097152;

/// Blood `${...}` string interpolation (with `$$` escape), non-interpolating `b"`/`c"` literals,
/// and Blood-only `r#*"` raw prefixes (no `br`/`cr`, skipping `r#` escaped-identifier tags).
pub(crate) const F_BLOOD_STR: u32 = 4194304;

/// Ruby column-zero `=begin`..`=end` embedded documentation blocks.
pub(crate) const F_RUBY_DOC: u32 = 8388608;

/// Nix `''...''` indented strings (`'''`, `''$`, `''\` escapes) and `${...}` interpolation holes.
pub(crate) const F_NIX_STR: u32 = 16777216;

/// Triple-double-quoted strings (`"""..."""`) treat `\` as a literal byte (e.g. Kotlin).
pub(crate) const F_TRIPLE_RAW: u32 = 33554432;

/// Trailing `\` before `\n` or `\r\n` splices a `//` line comment onto the next line (C/C++).
pub(crate) const F_LINE_SPLICE: u32 = 67108864;

// Literal sets shared by a family: `"` and `'` strings, C `"` strings with `'c'` chars,
// strings whose `'...'` form has no escapes (shell, SQL, YAML), and markup attributes.
pub(crate) const QUOTES: u32 = F_DQ | F_SQ;

pub(crate) const C_LIT: u32 = F_DQ | F_CHAR;

pub(crate) const SH_LIT: u32 = F_DQ | F_SQ | F_SQ_RAW;

pub(crate) const MARKUP_LIT: u32 = SH_LIT | F_DQ_RAW | F_MARKUP;

/// Copyable lexical specification passed in registers into the byte scanner.
#[derive(Clone, Copy, Debug)]
pub struct LangSpec {
    pub line: LineStyle,
    pub block: BlockStyle,
    pub flags: u32,
}

/// One language: its display name, the extensions `-t` matches (comma-separated, lowercase),
/// an extra `-t` name, and how its comments and strings lex.
#[derive(Debug)]
pub struct LangDef {
    pub id: LangId,
    pub name: &'static str,
    pub exts: &'static str,
    pub alias: &'static str,
    pub spec: LangSpec,
}

pub const LANGS: [LangDef; 39] = [
    LangDef {
        id: LangId::Blood,
        name: "Blood",
        exts: "blood",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::None,
            flags: C_LIT | F_RAW_H | F_TRIPLE | F_BLOOD_STR,
        },
    },
    LangDef {
        id: LangId::Rust,
        name: "Rust",
        exts: "rs",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_NEST | F_RAW_H,
        },
    },
    LangDef {
        id: LangId::TypeScript,
        name: "TypeScript",
        exts: "ts,mts,cts",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: QUOTES | F_BT | F_JS_REGEX,
        },
    },
    LangDef {
        id: LangId::Tsx,
        name: "TSX",
        exts: "tsx",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: QUOTES | F_BT | F_STR_NO_NL | F_SQ_NO_IDENT | F_SQ_JS_KW | F_JS_REGEX,
        },
    },
    LangDef {
        id: LangId::JavaScript,
        name: "JavaScript",
        exts: "js,mjs,cjs",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: QUOTES | F_BT | F_JS_REGEX,
        },
    },
    LangDef {
        id: LangId::Jsx,
        name: "JSX",
        exts: "jsx",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: QUOTES | F_BT | F_STR_NO_NL | F_SQ_NO_IDENT | F_SQ_JS_KW | F_JS_REGEX,
        },
    },
    LangDef {
        id: LangId::C,
        name: "C",
        exts: "c",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_LINE_SPLICE,
        },
    },
    LangDef {
        id: LangId::CHeader,
        name: "C Header",
        exts: "h",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_LINE_SPLICE,
        },
    },
    LangDef {
        id: LangId::Cpp,
        name: "C++",
        exts: "cpp,cc,cxx,hpp,hh,hxx",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_CPP_RAW | F_LINE_SPLICE,
        },
    },
    LangDef {
        id: LangId::ObjectiveC,
        name: "Objective-C",
        exts: "m,mm",
        alias: "objc",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT,
        },
    },
    LangDef {
        id: LangId::Go,
        name: "Go",
        exts: "go",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_BT | F_BT_RAW,
        },
    },
    LangDef {
        id: LangId::Python,
        name: "Python",
        exts: "py,pyi,pyw",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: QUOTES | F_TRIPLE,
        },
    },
    LangDef {
        id: LangId::Zig,
        name: "Zig",
        exts: "zig,zon",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::None,
            flags: C_LIT,
        },
    },
    LangDef {
        id: LangId::Swift,
        name: "Swift",
        exts: "swift",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_NEST | F_TRIPLE | F_SWIFT_RAW,
        },
    },
    LangDef {
        id: LangId::Java,
        name: "Java",
        exts: "java",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_TRIPLE,
        },
    },
    LangDef {
        id: LangId::Kotlin,
        name: "Kotlin",
        exts: "kt,kts",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_NEST | F_TRIPLE | F_TRIPLE_RAW,
        },
    },
    LangDef {
        id: LangId::Scala,
        name: "Scala",
        exts: "scala,sc,sbt",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: C_LIT | F_NEST | F_TRIPLE,
        },
    },
    LangDef {
        id: LangId::Ruby,
        name: "Ruby",
        exts: "rb,rake,gemspec",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: QUOTES | F_CODE_ESC | F_RUBY_DOC,
        },
    },
    LangDef {
        id: LangId::Shell,
        name: "Shell",
        exts: "sh,bash,zsh,ksh,fish",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: SH_LIT | F_HASH_WORD | F_CODE_ESC,
        },
    },
    LangDef {
        id: LangId::Lua,
        name: "Lua",
        exts: "lua",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Dash,
            block: BlockStyle::Lua,
            flags: QUOTES | F_LUA_LONG,
        },
    },
    LangDef {
        id: LangId::Sql,
        name: "SQL",
        exts: "sql",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Dash,
            block: BlockStyle::SlashStar,
            flags: SH_LIT,
        },
    },
    LangDef {
        id: LangId::Html,
        name: "HTML",
        exts: "html,htm,xhtml",
        alias: "",
        spec: LangSpec {
            line: LineStyle::None,
            block: BlockStyle::Html,
            flags: MARKUP_LIT,
        },
    },
    LangDef {
        id: LangId::Xml,
        name: "XML",
        exts: "xml,svg,plist",
        alias: "",
        spec: LangSpec {
            line: LineStyle::None,
            block: BlockStyle::Html,
            flags: MARKUP_LIT | F_CDATA,
        },
    },
    LangDef {
        id: LangId::Css,
        name: "CSS",
        exts: "css",
        alias: "",
        spec: LangSpec {
            line: LineStyle::None,
            block: BlockStyle::SlashStar,
            flags: QUOTES,
        },
    },
    LangDef {
        id: LangId::Scss,
        name: "SCSS",
        exts: "scss,sass,less",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: QUOTES,
        },
    },
    LangDef {
        id: LangId::Json,
        name: "JSON",
        exts: "json",
        alias: "",
        spec: LangSpec {
            line: LineStyle::None,
            block: BlockStyle::None,
            flags: F_DQ,
        },
    },
    LangDef {
        id: LangId::Yaml,
        name: "YAML",
        exts: "yaml,yml",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: SH_LIT | F_QUOTE_YAML,
        },
    },
    LangDef {
        id: LangId::Toml,
        name: "TOML",
        exts: "toml",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: SH_LIT | F_TRIPLE,
        },
    },
    LangDef {
        id: LangId::Markdown,
        name: "Markdown",
        exts: "md,markdown,mdx",
        alias: "",
        spec: LangSpec {
            line: LineStyle::None,
            block: BlockStyle::None,
            flags: 0,
        },
    },
    LangDef {
        id: LangId::Makefile,
        name: "Makefile",
        exts: "mk,mak",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: SH_LIT | F_STR_NO_NL | F_SQ_NO_IDENT,
        },
    },
    LangDef {
        id: LangId::Dockerfile,
        name: "Dockerfile",
        exts: "dockerfile",
        alias: "containerfile",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: SH_LIT | F_CODE_ESC,
        },
    },
    LangDef {
        id: LangId::Haskell,
        name: "Haskell",
        exts: "hs,lhs",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Dash,
            block: BlockStyle::BraceDash,
            flags: C_LIT | F_NEST,
        },
    },
    LangDef {
        id: LangId::OCaml,
        name: "OCaml",
        exts: "ml,mli",
        alias: "",
        spec: LangSpec {
            line: LineStyle::None,
            block: BlockStyle::ParenStar,
            flags: C_LIT | F_NEST,
        },
    },
    LangDef {
        id: LangId::Elixir,
        name: "Elixir",
        exts: "ex,exs",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: QUOTES | F_TRIPLE,
        },
    },
    LangDef {
        id: LangId::LlvmIr,
        name: "LLVM IR",
        exts: "ll",
        alias: "llvm",
        spec: LangSpec {
            line: LineStyle::Semi,
            block: BlockStyle::None,
            flags: F_DQ,
        },
    },
    LangDef {
        id: LangId::Nix,
        name: "Nix",
        exts: "nix",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::SlashStar,
            flags: F_DQ | F_CODE_ESC | F_NIX_STR,
        },
    },
    LangDef {
        id: LangId::Protobuf,
        name: "Protobuf",
        exts: "proto",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Slash,
            block: BlockStyle::SlashStar,
            flags: QUOTES,
        },
    },
    LangDef {
        id: LangId::GraphQl,
        name: "GraphQL",
        exts: "graphql,gql",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Hash,
            block: BlockStyle::None,
            flags: F_DQ | F_TRIPLE,
        },
    },
    LangDef {
        id: LangId::Tex,
        name: "TeX",
        exts: "tex,sty,cls",
        alias: "",
        spec: LangSpec {
            line: LineStyle::Percent,
            block: BlockStyle::None,
            flags: 0,
        },
    },
];

impl LangId {
    /// Display name of language `id`.
    pub fn name(self) -> Str {
        Str::from(&*LANGS[self.index() as usize].name)
    }
}

impl LangId {
    /// Lexical rules of language `id`.
    #[inline]
    pub fn spec(self) -> LangSpec {
        LANGS[self.index() as usize].spec
    }
}

pub(crate) fn is_dockerfile_prefix(leaf: &[u8]) -> bool {
    (leaf.len() >= 11 && rt::bytes::eq_ignore_ascii_case(leaf, 0, 11, "dockerfile."))
        || (leaf.len() >= 14 && rt::bytes::eq_ignore_ascii_case(leaf, 0, 14, "containerfile."))
}

pub(crate) fn csv_has_icase(csv: &str, token: &str) -> bool {
    let mut s: u64 = 0;
    for i in 0..(csv.len() as u64 + 1) {
        if i == csv.len() as u64 || csv.as_bytes()[i as usize] == 44 {
            if i > s && rt::bytes::eq_ignore_ascii_case(csv.as_bytes(), s, i, token) {
                return true;
            }
            s = i + 1;
        }
    }
    false
}

/// Packs 1..=8 ASCII-lowercased extension bytes into a big-endian `u64` key (no extension has NUL).
#[inline]
pub(crate) fn pack_ext_lower(leaf: &[u8], from: u64, to: u64) -> u64 {
    let mut key: u64 = 0;
    let mut i: u64 = from;
    while i < to {
        let b: u8 = leaf[i as usize];
        let lo: u8 = if b >= b'A' && b <= b'Z' { b | 32 } else { b };
        key = (key << 8u64) | lo as u64;
        i = i + 1;
    }
    key
}

/// The language of a 1..=8-byte extension packed by `pack_ext_lower`. Each arm restates `LANGS`
/// extensions as keys so lookup is one jump; the registry test checks every extension resolves.
pub(crate) fn match_ext_key(key: u64) -> Option<LangId> {
    let id: LangId = match key {
        0x626c6f6f64 => LangId::Blood,                      // blood
        0x7273 => LangId::Rust,                             // rs
        0x7473 | 0x6d7473 | 0x637473 => LangId::TypeScript, // ts, mts, cts
        0x747378 => LangId::Tsx,                            // tsx
        0x6a73 | 0x6d6a73 | 0x636a73 => LangId::JavaScript, // js, mjs, cjs
        0x6a7378 => LangId::Jsx,                            // jsx
        0x63 => LangId::C,                                  // c
        0x68 => LangId::CHeader,                            // h
        0x637070 | 0x6363 | 0x637878 | 0x687070 | 0x6868 | 0x687878 => LangId::Cpp, // cpp, cc, cxx, hpp, hh, hxx
        0x6d | 0x6d6d => LangId::ObjectiveC,                                        // m, mm
        0x676f => LangId::Go,                                                       // go
        0x7079 | 0x707969 | 0x707977 => LangId::Python,                             // py, pyi, pyw
        0x7a6967 | 0x7a6f6e => LangId::Zig,                                         // zig, zon
        0x7377696674 => LangId::Swift,                                              // swift
        0x6a617661 => LangId::Java,                                                 // java
        0x6b74 | 0x6b7473 => LangId::Kotlin,                                        // kt, kts
        0x7363616c61 | 0x7363 | 0x736274 => LangId::Scala, // scala, sc, sbt
        0x7262 | 0x72616b65 | 0x67656d73706563 => LangId::Ruby, // rb, rake, gemspec
        0x7368 | 0x62617368 | 0x7a7368 | 0x6b7368 | 0x66697368 => LangId::Shell, // sh, bash, zsh, ksh, fish
        0x6c7561 => LangId::Lua,                                                 // lua
        0x73716c => LangId::Sql,                                                 // sql
        0x68746d6c | 0x68746d | 0x7868746d6c => LangId::Html,                    // html, htm, xhtml
        0x786d6c | 0x737667 | 0x706c697374 => LangId::Xml,                       // xml, svg, plist
        0x637373 => LangId::Css,                                                 // css
        0x73637373 | 0x73617373 | 0x6c657373 => LangId::Scss,                    // scss, sass, less
        0x6a736f6e => LangId::Json,                                              // json
        0x79616d6c | 0x796d6c => LangId::Yaml,                                   // yaml, yml
        0x746f6d6c => LangId::Toml,                                              // toml
        0x6d64 | 0x6d61726b646f776e | 0x6d6478 => LangId::Markdown, // md, markdown, mdx
        0x6d6b | 0x6d616b => LangId::Makefile,                      // mk, mak
        0x6873 | 0x6c6873 => LangId::Haskell,                       // hs, lhs
        0x6d6c | 0x6d6c69 => LangId::OCaml,                         // ml, mli
        0x6578 | 0x657873 => LangId::Elixir,                        // ex, exs
        0x6c6c => LangId::LlvmIr,                                   // ll
        0x6e6978 => LangId::Nix,                                    // nix
        0x70726f746f => LangId::Protobuf,                           // proto
        0x6772617068716c | 0x67716c => LangId::GraphQl,             // graphql, gql
        0x746578 | 0x737479 | 0x636c73 => LangId::Tex,              // tex, sty, cls
        _ => return None,
    };
    Some(id)
}

/// The language of leaf filename bytes `leaf` (accepts `str` or `[u8]`), or `None` when uncounted.
pub fn detect_lang(leaf: &[u8]) -> Option<LangId> {
    let len: u64 = leaf.len() as u64;
    if len == 0 {
        return None;
    }
    let mut dot: u64 = len;
    let mut i: u64 = len;
    while i > 0 {
        i = i - 1;
        if leaf[i as usize] == 46 {
            dot = i;
            break;
        }
    }
    if dot > 0 && dot + 1 < len {
        let elen: u64 = len - dot - 1;
        if elen <= 8 {
            let hit: Option<LangId> = match_ext_key(pack_ext_lower(leaf, dot + 1, len));
            if matches!(hit, Some(..)) {
                return hit;
            }
        } else if elen == 10 && rt::bytes::eq_ignore_ascii_case(leaf, dot + 1, len, "dockerfile") {
            return Some(LangId::Dockerfile);
        }
        let b0: u8 = leaf[0] | 32;
        if (b0 == 100 || b0 == 99) && is_dockerfile_prefix(leaf) {
            return Some(LangId::Dockerfile);
        }
        return None;
    }
    let id: LangId = if dot == len {
        if rt::bytes::eq_ignore_ascii_case(leaf, 0, len, "makefile")
            || rt::bytes::eq(leaf, b"GNUmakefile")
        {
            LangId::Makefile
        } else if rt::bytes::eq_ignore_ascii_case(leaf, 0, len, "dockerfile")
            || rt::bytes::eq_ignore_ascii_case(leaf, 0, len, "containerfile")
        {
            LangId::Dockerfile
        } else if rt::bytes::eq(leaf, b"Rakefile") || rt::bytes::eq(leaf, b"Gemfile") {
            LangId::Ruby
        } else {
            return None;
        }
    } else if dot == 0 {
        if rt::bytes::eq(leaf, b".bashrc")
            || rt::bytes::eq(leaf, b".zshrc")
            || rt::bytes::eq(leaf, b".profile")
            || rt::bytes::eq(leaf, b".bash_profile")
        {
            LangId::Shell
        } else {
            return None;
        }
    } else if is_dockerfile_prefix(leaf) {
        LangId::Dockerfile
    } else {
        return None;
    };
    Some(id)
}

/// Whether language `def` matches a `-t`/`--type` filter token (name, alias, or extension).
pub fn lang_matches_type(def: &LangDef, filt: &str, from: u64, to: u64) -> bool {
    let f: u64 = if from < to && to <= filt.len() as u64 && filt.as_bytes()[from as usize] == b'.' {
        from + 1
    } else {
        from
    };
    if to > filt.len() as u64 || f >= to {
        return false;
    }
    let tok = &filt[f as usize..to as usize];
    rt::bytes::eq_ignore_ascii_case(filt.as_bytes(), f, to, def.name)
        || csv_has_icase(def.alias, tok)
        || csv_has_icase(def.exts, tok)
}
