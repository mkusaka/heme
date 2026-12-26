//! Which language a file name selects.
use super::*;

fn lang(file: impl AsRef<[u8]>) -> Option<&'static str> {
    detect(file.as_ref()).map(|l| LANGS[l].name)
}

#[test]
fn languages_39_resolve_including_exact_filenames_and_case_insensitive_extensions() {
    const { assert!(LANGS.len() >= 30 && LANGS.len() < 64) };
    assert_eq!(lang("main.BLOOD"), Some("Blood"));
    assert_eq!(lang("Makefile"), lang("GNUmakefile"));
    assert_eq!(lang("MAKEFILE"), Some("Makefile"));
    assert_eq!(lang("Makefile"), lang("rules.mk"));
    assert_eq!(lang("Dockerfile"), lang("Dockerfile.prod"));
    assert_eq!(lang("DOCKERFILE"), Some("Dockerfile"));
    assert_eq!(lang("CONTAINERFILE"), Some("Dockerfile"));
    assert_eq!(lang("Gemfile"), lang("app.rb"));
    assert_eq!(lang(".zshrc"), lang("run.sh"));
    assert_eq!(lang(".rs"), None);
    assert_eq!(lang("unknown.xyz123"), None);
}

#[test]
fn langs_rows_follow_langid_order_and_every_listed_extension_resolves_to_its_row() {
    assert_eq!(index("TeX") + 1, LANGS.len());
    for (l, row) in LANGS.iter().enumerate() {
        assert_eq!(index(row.name), l);
        for ext in row.exts {
            assert_eq!(detect(format!("a.{ext}").as_bytes()), Some(l));
        }
    }
}

#[test]
fn langid_names_come_from_langs_and_unknown_extensions_resolve_to_none() {
    for (l, row) in LANGS.iter().enumerate() {
        assert_eq!(index(row.name), l);
    }
    assert_eq!(lang("README"), None);
    assert_eq!(lang("archive.xyz123"), None);
    assert_eq!(lang("a.not-a-real-ext"), None);
}

#[test]
fn packed_ext_lookup_covers_every_extension_case_insensitive_filenames_and_inline_nul_in_comments_strings()
 {
    for (file, want) in [
        ("a.blood", "Blood"),
        ("a.BLOOD", "Blood"),
        ("a.rs", "Rust"),
        ("a.mts", "TypeScript"),
        ("a.cts", "TypeScript"),
        ("a.tsx", "TSX"),
        ("a.mjs", "JavaScript"),
        ("a.cjs", "JavaScript"),
        ("a.jsx", "JSX"),
        ("a.c", "C"),
        ("a.h", "C Header"),
        ("a.cpp", "C++"),
        ("a.hxx", "C++"),
        ("a.mm", "Objective-C"),
        ("a.go", "Go"),
        ("a.pyi", "Python"),
        ("a.zon", "Zig"),
        ("a.swift", "Swift"),
        ("a.java", "Java"),
        ("a.kts", "Kotlin"),
        ("a.scala", "Scala"),
        ("a.sbt", "Scala"),
        ("a.gemspec", "Ruby"),
        ("Rakefile", "Ruby"),
        ("a.fish", "Shell"),
        (".bash_profile", "Shell"),
        ("a.lua", "Lua"),
        ("a.sql", "SQL"),
        ("a.xhtml", "HTML"),
        ("a.plist", "XML"),
        ("a.css", "CSS"),
        ("a.less", "SCSS"),
        ("a.json", "JSON"),
        ("a.yml", "YAML"),
        ("a.toml", "TOML"),
        ("a.markdown", "Markdown"),
        ("a.mdx", "Markdown"),
        ("a.mak", "Makefile"),
        ("a.DOCKERFILE", "Dockerfile"),
        ("Containerfile.dev", "Dockerfile"),
        ("Dockerfile.rs", "Rust"),
        ("a.lhs", "Haskell"),
        ("a.mli", "OCaml"),
        ("a.graphql", "GraphQL"),
        ("a.cls", "TeX"),
    ] {
        assert_eq!(lang(file), Some(want), "{file}");
    }
    assert_eq!(lang(""), None);
    assert_eq!(lang("foo."), None);
    assert_eq!(lang("Dockerfile."), Some("Dockerfile"));
    assert_eq!(lang(b"\xff.rs"), Some("Rust"));
    // A NUL counts everywhere: in comments, strings and indentation.
    for (file, text) in [
        ("a.blood", "// comment \0\nlet x = 1\n"),
        ("a.rs", "/* block \0 */\n"),
        ("a.blood", "let s = \"hi\0\"\n"),
        ("a.blood", "        \0\n"),
    ] {
        assert_eq!(count_bytes(text, spec_of(file)), None);
    }
    // Deep indentation, and a last line of white space only.
    let deep = "                // 16-space comment\n        let x = 1\n          ";
    let deep = count_str("deep.blood", deep);
    assert_eq!(lines_of(Some(deep)), Some([3, 1, 1, 1]));
}
