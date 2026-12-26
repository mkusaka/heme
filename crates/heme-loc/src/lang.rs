//! The languages hloc counts, and how a file name selects one.

/// How a line comment starts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Line {
    None,
    Slash,
    Hash,
    Dash,
    Semi,
    Percent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Block {
    None,
    /// `/* */`
    SlashStar,
    /// `<!-- -->`
    Html,
    /// `{- -}`
    BraceDash,
    /// `(* *)`
    ParenStar,
    /// `--[==[ ]==]`
    Lua,
}

/// Lexical flags.
pub mod flag {
    /// Block comments nest.
    pub const NEST: u32 = 1;
    /// `"` opens a string.
    pub const DQ: u32 = 1 << 1;
    /// `'` opens a string.
    pub const SQ: u32 = 1 << 2;
    /// No escapes in a `'` string.
    pub const SQ_RAW: u32 = 1 << 3;
    /// `'c'` is a character.
    pub const CHAR: u32 = 1 << 4;
    /// A backtick opens a string.
    pub const BT: u32 = 1 << 5;
    /// No escapes in a backtick string.
    pub const BT_RAW: u32 = 1 << 6;
    /// `r#"..."#`
    pub const RAW_HASH: u32 = 1 << 7;
    /// Tripled quotes open a string that crosses lines.
    pub const TRIPLE: u32 = 1 << 8;
    /// `#` opens a comment only at the start of a word.
    pub const HASH_WORD: u32 = 1 << 9;
    /// `R"delim(...)delim"`
    pub const CPP_RAW: u32 = 1 << 10;
    /// `#"..."#`
    pub const SWIFT_RAW: u32 = 1 << 11;
    /// `[==[...]==]`
    pub const LUA_LONG: u32 = 1 << 12;
    /// No escapes in a `"` string.
    pub const DQ_RAW: u32 = 1 << 13;
    /// A newline ends a quoted string.
    pub const STR_NO_NL: u32 = 1 << 14;
    /// A backslash outside strings escapes the next byte.
    pub const CODE_ESC: u32 = 1 << 15;
    /// `'` after an identifier byte is an apostrophe.
    pub const SQ_NO_IDENT: u32 = 1 << 16;
    /// Quotes open strings only where a YAML node starts.
    pub const YAML: u32 = 1 << 17;
    /// JSX: `'` may follow a keyword such as `return`, and tags are tracked.
    pub const JSX: u32 = 1 << 18;
    /// Quotes open strings only inside HTML and XML tags.
    pub const MARKUP: u32 = 1 << 19;
    /// `/` can open a regular expression.
    pub const JS_REGEX: u32 = 1 << 20;
}
use flag::*;

#[derive(Clone, Copy)]
pub struct Spec {
    pub line: Line,
    pub block: Block,
    pub flags: u32,
}

pub struct Lang {
    pub name: &'static str,
    /// Lowercase; an extension of a file name matches in any case.
    pub exts: &'static [&'static str],
    /// One more name `-t` accepts.
    pub alias: &'static str,
    pub spec: Spec,
}

const fn lang(
    name: &'static str,
    exts: &'static [&'static str],
    alias: &'static str,
    line: Line,
    block: Block,
    flags: u32,
) -> Lang {
    Lang {
        name,
        exts,
        alias,
        spec: Spec { line, block, flags },
    }
}

pub const LANGS: [Lang; 39] = [
    lang(
        "Blood",
        &["blood"],
        "",
        Line::Slash,
        Block::None,
        DQ | CHAR | RAW_HASH,
    ),
    lang(
        "Rust",
        &["rs"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR | NEST | RAW_HASH,
    ),
    lang(
        "TypeScript",
        &["ts", "mts", "cts"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | SQ | BT | JS_REGEX,
    ),
    lang(
        "TSX",
        &["tsx"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | SQ | BT | STR_NO_NL | SQ_NO_IDENT | JSX | JS_REGEX,
    ),
    lang(
        "JavaScript",
        &["js", "mjs", "cjs"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | SQ | BT | JS_REGEX,
    ),
    lang(
        "JSX",
        &["jsx"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | SQ | BT | STR_NO_NL | SQ_NO_IDENT | JSX | JS_REGEX,
    ),
    lang("C", &["c"], "", Line::Slash, Block::SlashStar, DQ | CHAR),
    lang(
        "C Header",
        &["h"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR,
    ),
    lang(
        "C++",
        &["cpp", "cc", "cxx", "hpp", "hh", "hxx"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR | CPP_RAW,
    ),
    lang(
        "Objective-C",
        &["m", "mm"],
        "objc",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR,
    ),
    lang(
        "Go",
        &["go"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR | BT | BT_RAW,
    ),
    lang(
        "Python",
        &["py", "pyi", "pyw"],
        "",
        Line::Hash,
        Block::None,
        DQ | SQ | TRIPLE,
    ),
    lang(
        "Zig",
        &["zig", "zon"],
        "",
        Line::Slash,
        Block::None,
        DQ | CHAR,
    ),
    lang(
        "Swift",
        &["swift"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR | NEST | TRIPLE | SWIFT_RAW,
    ),
    lang(
        "Java",
        &["java"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR | TRIPLE,
    ),
    lang(
        "Kotlin",
        &["kt", "kts"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR | NEST | TRIPLE,
    ),
    lang(
        "Scala",
        &["scala", "sc", "sbt"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | CHAR | NEST | TRIPLE,
    ),
    lang(
        "Ruby",
        &["rb", "rake", "gemspec"],
        "",
        Line::Hash,
        Block::None,
        DQ | SQ | CODE_ESC,
    ),
    lang(
        "Shell",
        &["sh", "bash", "zsh", "ksh", "fish"],
        "",
        Line::Hash,
        Block::None,
        DQ | SQ | SQ_RAW | HASH_WORD | CODE_ESC,
    ),
    lang(
        "Lua",
        &["lua"],
        "",
        Line::Dash,
        Block::Lua,
        DQ | SQ | LUA_LONG,
    ),
    lang(
        "SQL",
        &["sql"],
        "",
        Line::Dash,
        Block::SlashStar,
        DQ | SQ | SQ_RAW,
    ),
    lang(
        "HTML",
        &["html", "htm", "xhtml"],
        "",
        Line::None,
        Block::Html,
        DQ | SQ | SQ_RAW | DQ_RAW | MARKUP,
    ),
    lang(
        "XML",
        &["xml", "svg", "plist"],
        "",
        Line::None,
        Block::Html,
        DQ | SQ | SQ_RAW | DQ_RAW | MARKUP,
    ),
    lang("CSS", &["css"], "", Line::None, Block::SlashStar, DQ | SQ),
    lang(
        "SCSS",
        &["scss", "sass", "less"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | SQ,
    ),
    lang("JSON", &["json"], "", Line::None, Block::None, DQ),
    lang(
        "YAML",
        &["yaml", "yml"],
        "",
        Line::Hash,
        Block::None,
        DQ | SQ | SQ_RAW | YAML,
    ),
    lang(
        "TOML",
        &["toml"],
        "",
        Line::Hash,
        Block::None,
        DQ | SQ | SQ_RAW | TRIPLE,
    ),
    lang(
        "Markdown",
        &["md", "markdown", "mdx"],
        "",
        Line::None,
        Block::None,
        0,
    ),
    lang(
        "Makefile",
        &["mk", "mak"],
        "",
        Line::Hash,
        Block::None,
        DQ | SQ | SQ_RAW | STR_NO_NL | SQ_NO_IDENT,
    ),
    lang(
        "Dockerfile",
        &["dockerfile"],
        "containerfile",
        Line::Hash,
        Block::None,
        DQ | SQ | SQ_RAW,
    ),
    lang(
        "Haskell",
        &["hs", "lhs"],
        "",
        Line::Dash,
        Block::BraceDash,
        DQ | CHAR | NEST,
    ),
    lang(
        "OCaml",
        &["ml", "mli"],
        "",
        Line::None,
        Block::ParenStar,
        DQ | CHAR | NEST,
    ),
    lang(
        "Elixir",
        &["ex", "exs"],
        "",
        Line::Hash,
        Block::None,
        DQ | SQ | TRIPLE,
    ),
    lang("LLVM IR", &["ll"], "llvm", Line::Semi, Block::None, DQ),
    lang(
        "Nix",
        &["nix"],
        "",
        Line::Hash,
        Block::SlashStar,
        DQ | CODE_ESC,
    ),
    lang(
        "Protobuf",
        &["proto"],
        "",
        Line::Slash,
        Block::SlashStar,
        DQ | SQ,
    ),
    lang(
        "GraphQL",
        &["graphql", "gql"],
        "",
        Line::Hash,
        Block::None,
        DQ | TRIPLE,
    ),
    lang(
        "TeX",
        &["tex", "sty", "cls"],
        "",
        Line::Percent,
        Block::None,
        0,
    ),
];

fn position(name: &str) -> Option<usize> {
    LANGS.iter().position(|l| l.name == name)
}

fn is_container_file(leaf: &[u8]) -> bool {
    [&b"dockerfile."[..], b"containerfile."]
        .iter()
        .any(|p| leaf.len() >= p.len() && leaf[..p.len()].eq_ignore_ascii_case(p))
}

/// The index in [`LANGS`] of the language a file name belongs to.
pub fn detect(leaf: &[u8]) -> Option<usize> {
    let name = match memchr::memrchr(b'.', leaf) {
        None if leaf.eq_ignore_ascii_case(b"makefile") || leaf == b"GNUmakefile" => "Makefile",
        None if leaf.eq_ignore_ascii_case(b"dockerfile")
            || leaf.eq_ignore_ascii_case(b"containerfile") =>
        {
            "Dockerfile"
        }
        None if leaf == b"Rakefile" || leaf == b"Gemfile" => "Ruby",
        None => return None,
        Some(0) => match leaf {
            b".bashrc" | b".zshrc" | b".profile" | b".bash_profile" => "Shell",
            _ => return None,
        },
        Some(dot) => {
            let ext = &leaf[dot + 1..];
            let hit = LANGS.iter().position(|l| {
                l.exts
                    .iter()
                    .any(|e| ext.eq_ignore_ascii_case(e.as_bytes()))
            });
            if hit.is_some() || !is_container_file(leaf) {
                return hit;
            }
            "Dockerfile"
        }
    };
    position(name)
}

/// Whether `token` of `-t` names language `l`: its name, alias or an extension, with or without
/// a leading dot.
pub fn matches_type(l: &Lang, token: &str) -> bool {
    let t = token.strip_prefix('.').unwrap_or(token);
    !t.is_empty()
        && (t.eq_ignore_ascii_case(l.name)
            || t.eq_ignore_ascii_case(l.alias)
            || l.exts.iter().any(|e| t.eq_ignore_ascii_case(e)))
}
