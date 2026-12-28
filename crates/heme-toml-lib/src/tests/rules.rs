//! `pkg/toml/rules_tests.blood`.
#[allow(unused_imports)]
use crate::tests_cst_path::*;
#[allow(unused_imports)]
use crate::tests_edit_fmt::*;
#[allow(unused_imports)]
use crate::tests_toml::*;
use crate::*;

// ---- What a document means -----------------------------------------------------------------------
/// Who made a table. A header may claim a table only a longer header implied, and dots may extend a
/// table only inside the section that made it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Maker {
    Header,
    Implied,
    Dots(u64),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape {
    Leaf,
    Table,
    Items,
}

#[derive(Clone, Debug)]
pub(crate) struct Made {
    pub(crate) kind: Shape,
    pub(crate) by: Maker,
    pub(crate) plain: Str,
    pub(crate) tagged: Str,
    pub(crate) keys: Vec<Str>,
    pub(crate) kids: Vec<u64>,
}

#[derive(Clone, Debug)]
pub(crate) struct Model {
    pub(crate) nodes: Vec<Made>,
    pub(crate) here: u64,
    pub(crate) ok: bool,
}

impl Model {
    pub(crate) fn new() -> Model {
        Model {
            nodes: vec![Made {
                kind: Shape::Table,
                by: Maker::Header,
                plain: Str::new(),
                tagged: Str::new(),
                keys: Vec::new(),
                kids: Vec::new(),
            }],
            here: 0,
            ok: true,
        }
    }
}

impl Model {
    pub(crate) fn find(&self, at: u64, key: &str) -> Option<u64> {
        for i in 0..self.nodes[at as usize].keys.len() as u64 {
            if self.nodes[at as usize].keys[i as usize] == *key {
                return Some(self.nodes[at as usize].kids[i as usize]);
            }
        }
        None
    }
}

impl Model {
    pub(crate) fn add(&mut self, at: u64, key: &str, n: Made) -> u64 {
        let id: u64 = self.nodes.len() as u64;
        self.nodes.push_grown(n);
        self.nodes[at as usize].keys.push_grown(rt::owned(&key));
        self.nodes[at as usize].kids.push_grown(id);
        id
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ModelHeaderKind {
    Table,
    Items,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum JsonForm {
    Plain,
    Tagged,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum GapKind {
    Inline,
    Lines,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum KeyOrder {
    Keep,
    Sorted,
}

impl Model {
    /// `[path]` for `.Table`, or `[[path]]` for `.Items`.
    pub(crate) fn header(&mut self, path: &[Str], hkind: ModelHeaderKind) {
        let items: bool = matches!(hkind, ModelHeaderKind::Items);
        let mut at: u64 = 0;
        for i in 0..path.len() as u64 {
            let last: bool = i + 1 == path.len() as u64;
            match self.find(at, &path[i as usize]) {
                None => {
                    let kind: Shape = if last && items {
                        Shape::Items
                    } else {
                        Shape::Table
                    };
                    let by: Maker = if last { Maker::Header } else { Maker::Implied };
                    at = self.add(
                        at,
                        &path[i as usize],
                        Made {
                            kind,
                            by,
                            plain: Str::new(),
                            tagged: Str::new(),
                            keys: Vec::new(),
                            kids: Vec::new(),
                        },
                    );
                    if last && items {
                        at = self.add(
                            at,
                            "",
                            Made {
                                kind: Shape::Table,
                                by: Maker::Header,
                                plain: Str::new(),
                                tagged: Str::new(),
                                keys: Vec::new(),
                                kids: Vec::new(),
                            },
                        );
                    }
                }
                Some(id) => match self.nodes[id as usize].kind {
                    Shape::Leaf => {
                        self.ok = false;
                        return;
                    }
                    Shape::Items => {
                        if last && !items {
                            self.ok = false;
                            return;
                        }
                        at = if last {
                            self.add(
                                id,
                                "",
                                Made {
                                    kind: Shape::Table,
                                    by: Maker::Header,
                                    plain: Str::new(),
                                    tagged: Str::new(),
                                    keys: Vec::new(),
                                    kids: Vec::new(),
                                },
                            )
                        } else {
                            self.nodes[id as usize].kids[self.nodes[id as usize].kids.len() - 1]
                        };
                    }
                    Shape::Table => {
                        if last && (items || !matches!(self.nodes[id as usize].by, Maker::Implied))
                        {
                            self.ok = false;
                            return;
                        }
                        if last {
                            self.nodes[id as usize].by = Maker::Header;
                        }
                        at = id;
                    }
                },
            }
        }
        self.here = at;
    }
}

impl Model {
    /// `path = value`, written inside the open section.
    pub(crate) fn assign(&mut self, path: &[Str], plain: &str, tagged: &str) {
        let mut at: u64 = self.here;
        let here: u64 = self.here;
        for i in 0..path.len() as u64 {
            let last: bool = i + 1 == path.len() as u64;
            match self.find(at, &path[i as usize]) {
                None => {
                    at = if last {
                        self.add(
                            at,
                            &path[i as usize],
                            Made {
                                kind: Shape::Leaf,
                                by: Maker::Header,
                                plain: rt::owned(&plain),
                                tagged: rt::owned(&tagged),
                                keys: Vec::new(),
                                kids: Vec::new(),
                            },
                        )
                    } else {
                        self.add(
                            at,
                            &path[i as usize],
                            Made {
                                kind: Shape::Table,
                                by: Maker::Dots(here),
                                plain: Str::new(),
                                tagged: Str::new(),
                                keys: Vec::new(),
                                kids: Vec::new(),
                            },
                        )
                    };
                }
                Some(id) => {
                    let mine: bool = match self.nodes[id as usize].by {
                        Maker::Header => false,
                        Maker::Implied => true,
                        Maker::Dots(s) => s == here,
                    };
                    if last || !mine || !matches!(self.nodes[id as usize].kind, Shape::Table) {
                        self.ok = false;
                        return;
                    }
                    self.nodes[id as usize].by = Maker::Dots(here);
                    at = id;
                }
            }
        }
    }
}

impl Model {
    pub(crate) fn json(&self, at: u64, form: JsonForm) -> Str {
        if matches!(self.nodes[at as usize].kind, Shape::Leaf) {
            return if matches!(form, JsonForm::Tagged) {
                self.nodes[at as usize].tagged.clone()
            } else {
                self.nodes[at as usize].plain.clone()
            };
        }
        let table: bool = matches!(self.nodes[at as usize].kind, Shape::Table);
        let mut out: Str = if table { Str::lit("{") } else { Str::lit("[") };
        for i in 0..self.nodes[at as usize].kids.len() as u64 {
            if i > 0 {
                out.push_str(",");
            }
            if table {
                out.push_str(&rt::text(&[
                    &"\"",
                    &self.nodes[at as usize].keys[i as usize],
                    &"\":",
                ]));
            }
            out.push_str(&self.json(self.nodes[at as usize].kids[i as usize], form));
        }
        out.push_str(if table { "}" } else { "]" });
        out
    }
}

// ---- Scalars: the source, its `toml-test` type, and its value as JSON prints it ------------------
pub(crate) const GOOD: [(&str, &str, &str); 55] = [
    ("0", "integer", "0"),
    ("-0", "integer", "0"),
    ("+0", "integer", "0"),
    ("+9_001", "integer", "9001"),
    ("-17", "integer", "-17"),
    ("0xdead_BEEF", "integer", "3735928559"),
    ("0x0F", "integer", "15"),
    ("0o755", "integer", "493"),
    ("0o0007", "integer", "7"),
    ("0b1010_0101", "integer", "165"),
    ("0x0000_0000_0000_0000_0001", "integer", "1"),
    ("9223372036854775807", "integer", "9223372036854775807"),
    ("-9223372036854775808", "integer", "-9223372036854775808"),
    ("0x7fffffffffffffff", "integer", "9223372036854775807"),
    ("0o777777777777777777777", "integer", "9223372036854775807"),
    (
        "0b111111111111111111111111111111111111111111111111111111111111111",
        "integer",
        "9223372036854775807",
    ),
    ("true", "bool", "true"),
    ("false", "bool", "false"),
    ("1.5", "float", "1.5"),
    ("1e3", "float", "1000.0"),
    ("1E+00", "float", "1.0"),
    ("-0.0", "float", "-0.0"),
    ("+0.0", "float", "0.0"),
    ("1_000.5_0", "float", "1000.5"),
    ("+3.25E-0_2", "float", "0.0325"),
    ("0.1", "float", "0.1"),
    ("123456789.125", "float", "123456789.125"),
    ("1.7976931348623157e+308", "float", "1.7976931348623157e308"),
    ("5e-324", "float", "5e-324"),
    ("1e500", "float", "inf"),
    ("-1e500", "float", "-inf"),
    ("-1e-500", "float", "-0.0"),
    ("inf", "float", "inf"),
    ("+inf", "float", "inf"),
    ("-inf", "float", "-inf"),
    ("nan", "float", "nan"),
    ("+nan", "float", "nan"),
    ("-nan", "float", "nan"),
    ("\"\"", "string", ""),
    ("''", "string", ""),
    (
        "\"q\\\"\\\\\\b\\t\\n\\f\\r\"",
        "string",
        "q\\\"\\\\\\b\\t\\n\\f\\r",
    ),
    (
        "\"\\u00E9\\U0001F600\\u0000\\u0007\\u000b\\u001F\"",
        "string",
        "é😀\\u0000\\u0007\\u000b\\u001f",
    ),
    (
        "\"\\u007F\\u0080\\u07FF\\u0800\\uFFFF\\U00010000\\U0010FFFF\"",
        "string",
        "\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}",
    ),
    ("'raw\\n\"q\"'", "string", "raw\\\\n\\\"q\\\""),
    ("\"\"\"\nx \\ \n\n   y\"\"\"\"\"", "string", "x y\\\"\\\""),
    ("\"\"\"\"\"a\n\nb\"\"\"", "string", "\\\"\\\"a\\n\\nb"),
    ("'''\n'a''b''''", "string", "'a''b'"),
    ("1979-05-27T07:32:00Z", "datetime", "1979-05-27T07:32:00Z"),
    (
        "1979-05-27 07:32:00.5-07:30",
        "datetime",
        "1979-05-27 07:32:00.5-07:30",
    ),
    (
        "2024-06-30t23:59:60+00:00",
        "datetime",
        "2024-06-30t23:59:60+00:00",
    ),
    (
        "2017-01-01T05:29:60+05:30",
        "datetime",
        "2017-01-01T05:29:60+05:30",
    ),
    (
        "2024-06-30T23:59:60",
        "datetime-local",
        "2024-06-30T23:59:60",
    ),
    ("0000-02-29", "date-local", "0000-02-29"),
    ("9999-12-31", "date-local", "9999-12-31"),
    ("23:59:60.25", "time-local", "23:59:60.25"),
];

/// Only TOML 1.1 reads these.
pub(crate) const NEW: [(&str, &str, &str); 4] = [
    ("12:34", "time-local", "12:34:00"),
    ("2024-01-01 12:34Z", "datetime", "2024-01-01 12:34:00Z"),
    ("2024-01-01T12:34", "datetime-local", "2024-01-01T12:34:00"),
    ("\"\\e\\x41\\xe9\"", "string", "\\u001bAé"),
];

/// Neither version reads these. Each comes with how many bytes into it the mistake is.
pub(crate) const BAD: [(&str, u64); 154] = [
    ("00", 1),
    ("+01", 2),
    ("-00", 2),
    ("0_0", 1),
    ("1__0", 1),
    ("_1", 0),
    ("1_", 1),
    ("+0x1", 2),
    ("-0x1", 2),
    ("0X1", 1),
    ("0O1", 1),
    ("0B1", 1),
    ("0x", 2),
    ("0o", 2),
    ("0b", 2),
    ("0x_1", 2),
    ("0x1_", 3),
    ("0x1__2", 3),
    ("0xg", 2),
    ("0o8", 2),
    ("0b2", 2),
    ("0x1.0", 3),
    ("0x1p2", 3),
    ("+", 1),
    ("+-1", 1),
    ("9223372036854775808", 19),
    ("-9223372036854775809", 20),
    ("18446744073709551615", 20),
    ("0x8000000000000000", 18),
    ("0o1000000000000000000000", 24),
    (
        "0b1000000000000000000000000000000000000000000000000000000000000000",
        66,
    ),
    ("1.", 1),
    (".5", 0),
    ("+.5", 1),
    ("1.e2", 1),
    ("1e", 2),
    ("1e+", 3),
    ("01.5", 1),
    ("1._0", 1),
    ("1_.0", 1),
    ("1_e2", 1),
    ("1e_2", 2),
    ("1e+_2", 3),
    ("1e2_", 3),
    ("1.0_", 3),
    ("1.0__2", 3),
    ("1.2.3", 3),
    ("1e2.3", 3),
    ("1e2e3", 3),
    ("Inf", 0),
    ("INF", 0),
    ("+INF", 1),
    ("NaN", 0),
    ("inf_0", 3),
    ("nan0", 3),
    ("infinity", 3),
    ("True", 0),
    ("tru", 0),
    ("truee", 4),
    ("x", 0),
    ("1 2", 2),
    ("1;", 1),
    ("1\r2", 1),
    ("1\u{b}", 1),
    ("\u{b}1", 0),
    ("= 1", 0),
    ("\"\\uD800\"", 3),
    ("\"\\uDFFF\"", 3),
    ("\"\\U00110000\"", 3),
    ("\"\\u123\"", 6),
    ("\"\\q\"", 2),
    ("\"\\ \"", 2),
    ("\"a\nb\"", 2),
    ("'a\nb'", 2),
    ("'a''", 3),
    ("\"\\", 2),
    ("\"\"\"x\"\"\"\"\"\"", 9),
    ("'''x''''''", 9),
    ("\"\"\"a \\ b\"\"\"", 7),
    ("\"\u{0}\"", 1),
    ("\"\u{7f}\"", 1),
    ("'\u{1}'", 1),
    ("'\u{7f}'", 1),
    ("\"\"\"a\u{0}\"\"\"", 4),
    ("'''\u{1f}'''", 3),
    ("\"\"\"a\rb\"\"\"", 4),
    ("'''a\rb'''", 4),
    ("\"\"\"a\\\n\rb\"\"\"", 6),
    ("\"\"\"a\\ \rb\"\"\"", 6),
    ("2023-02-29", 8),
    ("1900-02-29", 8),
    ("2024-04-31", 8),
    ("2024-13-01", 5),
    ("2024-00-01", 5),
    ("2024-01-00", 8),
    ("999-01-01", 3),
    ("10000-01-01", 5),
    ("2024-1-01", 6),
    ("2024-01-1", 9),
    ("2024--1-01", 5),
    ("2024-01- 1", 8),
    ("2024-01", 7),
    ("2024-01-01T24:00:00", 11),
    ("2024-01-01T00:60:00", 14),
    ("2024-01-01T1:00:00", 12),
    ("00:00:61", 6),
    ("1:00:00", 1),
    ("12:3", 2),
    ("2024-01-01T00:00:00+24:00", 20),
    ("2024-01-01T00:00:00+0100", 22),
    ("2024-01-01T00:00:00+01", 22),
    ("2024-01-01T00:00:00Z+01:00", 20),
    ("2024-01-01T00:00:00+01:00Z", 25),
    ("2024-01-01T00:00:00.Z", 20),
    ("2024-01-01T00:00:00.1_2Z", 21),
    ("2024-01-01T", 11),
    ("2024-01-01  00:00:00", 12),
    ("2024-01-01\t00:00:00", 11),
    ("2024-01-01Z", 10),
    ("2024-01-01+01:00", 10),
    ("00:00:00Z", 8),
    ("00:00:00+01:00", 8),
    ("2024-01-01T23:59:60Z", 17),
    ("2017-01-02T05:29:60+05:30", 17),
    ("[1 2]", 3),
    ("[1,,2]", 3),
    ("[1, 2,,]", 6),
    ("[,]", 1),
    ("[, 1]", 1),
    ("[,,]", 1),
    ("[1, 01]", 5),
    ("[1, :x]", 4),
    ("[1, 2] x", 7),
    ("[1\r]", 2),
    ("[1}", 2),
    ("{,}", 1),
    ("{, a = 1}", 1),
    ("{a = 1,, b = 2}", 7),
    ("{a = 1 b = 2}", 7),
    ("{a = 1\r}", 6),
    ("{a = 1]", 6),
    ("{a}", 2),
    ("{= 1}", 1),
    ("{a = }", 5),
    ("{a = 1, a = 2}", 8),
    ("{a.b = 1, a = 2}", 10),
    ("{a = 1, a.b = 1}", 8),
    ("{a = {}, a.b = 1}", 9),
    ("{a = [], a.b = 1}", 9),
    ("{a = {b = 1}, a.c = 2}", 14),
    ("{b.c = 1, b = {d = 2}}", 10),
    ("1\u{0}", 1),
    ("[1\u{0}]", 2),
    ("{a\u{0} = 1}", 2),
];

/// As `BAD`, but what follows in a document may mend these.
pub(crate) const OPEN: [(&str, u64); 10] = [
    ("", 0),
    ("# 1", 0),
    ("1,", 1),
    ("\"open", 5),
    ("'open", 5),
    ("\"\"\"open", 7),
    ("'''open", 7),
    ("[1", 2),
    ("[1 #]", 5),
    ("{a = 1", 6),
];

pub(crate) fn shown(kind: &str, value: &str) -> (Str, Str) {
    let bare: bool = kind == "integer"
        || kind == "bool"
        || (kind == "float" && !value.ends_with("n") && !value.ends_with("f"));
    (
        if bare {
            rt::owned(&value)
        } else {
            rt::text(&[&"\"", &value, &"\""])
        },
        rt::text(&[&"{\"type\":\"", &kind, &"\",\"value\":\"", &value, &"\"}"]),
    )
}

// ---- Drawing a document, with its meaning beside it ----------------------------------------------
/// `Loose` puts any gap, comment and spelling where TOML allows one. `Wide` does so in tables too
/// big for a fast path to hold. `Plain` is what tools write, which the fast paths are made for.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Style {
    Loose,
    Wide,
    Plain,
}

/// Keys as JSON prints them, and three ways TOML may spell each.
pub(crate) static NAMES: std::sync::LazyLock<[(Str, [Str; 3]); 11]> =
    std::sync::LazyLock::new(|| {
        [
            (
                Str::lit("a"),
                [Str::lit("a"), Str::lit("'a'"), Str::lit("\"\\u0061\"")],
            ),
            (
                Str::lit("b"),
                [Str::lit("b"), Str::lit("\"b\""), Str::lit("'b'")],
            ),
            (
                Str::lit("c-1"),
                [Str::lit("c-1"), Str::lit("\"c-1\""), Str::lit("'c-1'")],
            ),
            (
                Str::new(),
                [Str::lit("\"\""), Str::lit("''"), Str::lit("\"\"")],
            ),
            (
                Str::lit("a.b"),
                [
                    Str::lit("\"a.b\""),
                    Str::lit("'a.b'"),
                    Str::lit("\"a\\u002eb\""),
                ],
            ),
            (
                Str::lit("é"),
                [Str::lit("\"é\""), Str::lit("'é'"), Str::lit("\"\\u00E9\"")],
            ),
            (
                Str::lit("0"),
                [Str::lit("0"), Str::lit("\"0\""), Str::lit("'0'")],
            ),
            (
                Str::lit("-1"),
                [Str::lit("-1"), Str::lit("'-1'"), Str::lit("\"-\\u0031\"")],
            ),
            (
                Str::lit("01"),
                [Str::lit("01"), Str::lit("\"01\""), Str::lit("'01'")],
            ),
            (
                Str::lit("x=y"),
                [
                    Str::lit("\"x=y\""),
                    Str::lit("'x=y'"),
                    Str::lit("\"x\\u003dy\""),
                ],
            ),
            (
                Str::lit("q\\\"\\\\\\n"),
                [
                    Str::lit("\"q\\\"\\\\\\n\""),
                    Str::lit("\"q\\u0022\\u005c\\u000a\""),
                    Str::lit("\"\\u0071\\\"\\\\\\n\""),
                ],
            ),
        ]
    });

#[derive(Clone, Copy, Debug)]
pub(crate) enum NoteKind {
    Standalone,
    LineEnd,
    InValue,
}

/// A comment emitted by `Draft`, kept with its full text (including `#`) and logical owner path.
#[derive(Clone, Debug)]
pub(crate) struct Note {
    pub(crate) text: Str,
    pub(crate) owner: Vec<PathSeg>,
    pub(crate) kind: NoteKind,
}

/// Decode the JSON-escaped key strings stored in `NAMES` (only `\"`, `\\`, `\n`) into raw keys.
pub(crate) fn raw_key(s: &str) -> Str {
    if !s.contains("\\") {
        return rt::owned(&s);
    }
    let mut out: Str = Str::new();
    let b = s.as_bytes();
    let mut i: u64 = 0;
    while i < b.len() as u64 {
        if b[i as usize] == b'\\' && i + 1 < b.len() as u64 {
            let nxt: u8 = b[(i + 1) as usize];
            if nxt == b'n' {
                out.push_str("\n");
            } else if nxt == b'"' {
                out.push_str("\"");
            } else if nxt == b'\\' {
                out.push_str("\\");
            } else {
                out.push_str("\\");
                out.push_str(&s[(i + 1) as usize..(i + 2) as usize]);
            }
            i += 2;
        } else {
            out.push_str(&s[i as usize..(i + 1) as usize]);
            i += 1;
        }
    }
    out
}

pub(crate) fn clone_segs(segs: &[PathSeg]) -> Vec<PathSeg> {
    segs.iter().map(|s| s.clone()).collect::<Vec<_>>()
}

pub(crate) fn join_segs(prefix: &[PathSeg], tail: &[PathSeg]) -> Vec<PathSeg> {
    let mut out: Vec<PathSeg> = clone_segs(prefix);
    for s in tail.iter() {
        out.push_grown(s.clone());
    }
    out
}

/// Compares two slices element-by-element to avoid `std.slice.eq` calling `std.mem.size_of<T>`,
/// which marks the enclosing test `TargetPure` instead of `Pure` (required by `smoke-real-pkg.sh`).
pub(crate) fn slices_eq<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize] != b[i as usize] {
            return false;
        }
    }
    true
}

pub(crate) fn path_prefix(prefix: &[PathSeg], full: &[PathSeg]) -> bool {
    prefix.len() <= full.len() && slices_eq(prefix, &full[..prefix.len()])
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ContainerKind {
    Header,
    Implied,
    Dotted,
    Items,
}

/// One non-inline-value container tracked by logical path; soft-disappearance, non-replaceability
/// on `Set`, and header-vs-dotted insertion provenance all derive from this single classification.
#[derive(Clone, Debug)]
pub(crate) struct Container {
    pub(crate) path: Vec<PathSeg>,
    pub(crate) kind: ContainerKind,
}

pub(crate) fn container_kind(list: &[Container], path: &[PathSeg]) -> Option<ContainerKind> {
    for i in 0..list.len() as u64 {
        if slices_eq(&list[i as usize].path, path) {
            return Some(list[i as usize].kind);
        }
    }
    None
}

pub(crate) fn set_container(out: &mut Vec<Container>, path: Vec<PathSeg>, kind: ContainerKind) {
    for i in 0..out.len() as u64 {
        if slices_eq(&out[i as usize].path, &path) {
            out[i as usize].kind = kind;
            return;
        }
    }
    out.push_grown(Container { path, kind });
}

pub(crate) fn soft_empty_matches(list: &[Container], path: &[PathSeg], rendered: &str) -> bool {
    match container_kind(list, path) {
        Some(ContainerKind::Implied) | Some(ContainerKind::Dotted) => rendered == "{}",
        Some(ContainerKind::Items) => rendered == "[]",
        _ => false,
    }
}

impl Model {
    /// Logical address of the header `path` in `m` right after `m.header(path, hkind)` succeeds.
    pub(crate) fn header_path(&self, path: &[Str]) -> Vec<PathSeg> {
        let mut out: Vec<PathSeg> = Vec::new();
        let mut at: u64 = 0;
        for k in path.iter() {
            out.push_grown(PathSeg::Key(raw_key(k)));
            let Some(id) = self.find(at, k) else {
                return out;
            };
            if matches!(self.nodes[id as usize].kind, Shape::Items)
                && !self.nodes[id as usize].kids.is_empty()
            {
                let last: u64 = self.nodes[id as usize].kids.len() as u64 - 1;
                out.push_grown(PathSeg::Index(last as i64));
                at = self.nodes[id as usize].kids[last as usize];
            } else {
                at = id;
            }
        }
        out
    }
}

/// Record non-inline containers from `m` (rooted at `prefix`) with their single `ContainerKind`.
pub(crate) fn collect_containers(
    out: &mut Vec<Container>,
    m: &Model,
    at: u64,
    prefix: &mut Vec<PathSeg>,
) {
    match m.nodes[at as usize].kind {
        Shape::Leaf => {}
        Shape::Items => {
            if !prefix.is_empty() {
                set_container(out, clone_segs(prefix), ContainerKind::Items);
            }
            for i in 0..m.nodes[at as usize].kids.len() as u64 {
                prefix.push_grown(PathSeg::Index(i as i64));
                collect_containers(out, m, m.nodes[at as usize].kids[i as usize], prefix);
                let _ = prefix.pop();
            }
        }
        Shape::Table => {
            if !prefix.is_empty() {
                let ck: ContainerKind = match m.nodes[at as usize].by {
                    Maker::Header => ContainerKind::Header,
                    Maker::Implied => ContainerKind::Implied,
                    Maker::Dots(_) => ContainerKind::Dotted,
                };
                set_container(out, clone_segs(prefix), ck);
            }
            for i in 0..m.nodes[at as usize].keys.len() as u64 {
                prefix.push_grown(PathSeg::Key(raw_key(
                    &m.nodes[at as usize].keys[i as usize],
                )));
                collect_containers(out, m, m.nodes[at as usize].kids[i as usize], prefix);
                let _ = prefix.pop();
            }
        }
    }
}

/// Resolve `segs` against `v` so array steps (including negative indices or numeric keys) become
/// canonical non-negative `.Index(i)` segments matching `Draft` ownership paths.
pub(crate) fn normalize_segs(v: &Value, segs: &[PathSeg]) -> Vec<PathSeg> {
    let mut out: Vec<PathSeg> = Vec::new();
    let mut cur: Value = v.clone();
    for s in segs.iter() {
        match &mut cur.clone() {
            Value::Array(items) => {
                let items = rt::deep::take(items);
                match place(s, items.len() as u64) {
                    Some(at) => {
                        out.push_grown(PathSeg::Index(at as i64));
                        cur = items[at as usize].clone();
                    }
                    None => {
                        out.push_grown(s.clone());
                        cur = Value::Bool(false);
                    }
                }
            }
            Value::Table(entries) => {
                let entries = rt::deep::take(entries);
                out.push_grown(s.clone());
                let mut next: Value = Value::Bool(false);
                if let PathSeg::Key(name) = s {
                    for i in 0..entries.len() as u64 {
                        if entries[i as usize].key == *name {
                            next = entries[i as usize].value.clone();
                            break;
                        }
                    }
                }
                cur = next;
            }
            _ => {
                out.push_grown(s.clone());
                cur = Value::Bool(false);
            }
        }
    }
    out
}

/// Adjust `path` after deleting an array element at `norm_segs` (whose last segment is `.Index`).
pub(crate) fn shift_path_after_del(
    path: &[PathSeg],
    del: &[PathSeg],
    del_idx: i64,
) -> Vec<PathSeg> {
    let mut out: Vec<PathSeg> = clone_segs(path);
    let k: u64 = del.len() as u64 - 1;
    if out.len() as u64 > k && path_prefix(&del[..k as usize], &out) {
        if let PathSeg::Index(j) = out[k as usize]
            && j > del_idx
        {
            out[k as usize] = PathSeg::Index(j - 1);
        }
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExactSet {
    Keep,
    Drop,
}

/// Shared delete/replace/shift transition for one owned path under `op` at `target`.
pub(crate) fn survivor_path(
    owner: &[PathSeg],
    target: &[PathSeg],
    op: &EditOp,
    exact_set: ExactSet,
) -> Option<Vec<PathSeg>> {
    match op {
        EditOp::Del { .. } => {
            if path_prefix(target, owner) {
                return None;
            }
            if !target.is_empty()
                && let PathSeg::Index(di) = &target[target.len() - 1]
            {
                Some(shift_path_after_del(owner, target, *di))
            } else {
                Some(clone_segs(owner))
            }
        }
        EditOp::Set { .. } => {
            if path_prefix(target, owner)
                && (owner.len() > target.len() || matches!(exact_set, ExactSet::Drop))
            {
                None
            } else {
                Some(clone_segs(owner))
            }
        }
    }
}

/// True when `path` (a `.Dotted` table) still owns at least one direct or nested dotted-key
/// assignment in `v` (stopping at nested explicit `.Header`, `.Implied`, or `.Items` boundaries).
pub(crate) fn has_dotted_leaf(v: &Value, list: &[Container], path: &[PathSeg]) -> bool {
    let mut whole_15__ = walk(v, path);
    let Some(Value::Table(entries)) = &mut whole_15__ else {
        return false;
    };
    let entries = rt::deep::take(entries);
    for i in 0..entries.len() as u64 {
        let mut child: Vec<PathSeg> = clone_segs(path);
        child.push_grown(PathSeg::Key(entries[i as usize].key.clone()));
        match container_kind(list, &child) {
            None => return true,
            Some(ContainerKind::Dotted) => {
                if has_dotted_leaf(v, list, &child) {
                    return true;
                }
            }
            Some(ContainerKind::Header)
            | Some(ContainerKind::Implied)
            | Some(ContainerKind::Items) => {}
        }
    }
    false
}

/// Transition container classifications across a successful `op`, pruning vanished ancestors on `Del`
/// and demoting surviving `.Dotted` ancestors to `.Implied` once their last dotted assignment is gone.
pub(crate) fn update_containers(
    list: &[Container],
    target: &[PathSeg],
    op: &EditOp,
    got: &Value,
) -> Vec<Container> {
    let mut out: Vec<Container> = Vec::new();
    for i in 0..list.len() as u64 {
        let Some(next_path) = survivor_path(&list[i as usize].path, target, op, ExactSet::Drop)
        else {
            continue;
        };
        if matches!(op, EditOp::Del { .. }) && matches!(walk(got, &next_path), None) {
            continue;
        }
        out.push_grown(Container {
            path: next_path,
            kind: list[i as usize].kind,
        });
    }
    if matches!(op, EditOp::Del { .. }) {
        let snap: Vec<Container> = clone_containers(&out);
        for i in 0..out.len() as u64 {
            if matches!(out[i as usize].kind, ContainerKind::Dotted)
                && !has_dotted_leaf(got, &snap, &out[i as usize].path)
            {
                out[i as usize].kind = ContainerKind::Implied;
            }
        }
    }
    out
}

/// Record container provenance created or promoted when `Set` inserts a new path `norm_segs`
/// (starting at the first missing segment `first_miss`). Inside an existing inline table/array
/// (a prefix absent from `before`), keep the inline container replaceable and record newly missing
/// intermediate segments as `.Dotted`. Otherwise mirror section insertion: find the deepest
/// enclosing explicit `.Header` (or root), and write a dotted assignment iff its first remaining
/// segment is `.Dotted`; otherwise create/promote the parent `[header]` section.
pub(crate) fn record_set_ancestors(
    out: &mut Vec<Container>,
    before: &[Container],
    norm_segs: &[PathSeg],
    first_miss: u64,
) {
    for pi in 1..first_miss {
        if matches!(container_kind(before, &norm_segs[..pi as usize]), None) {
            for mi in first_miss..norm_segs.len() as u64 {
                set_container(
                    out,
                    clone_segs(&norm_segs[..mi as usize]),
                    ContainerKind::Dotted,
                );
            }
            return;
        }
    }
    let mut sec_len: u64 = 0;
    for pi in 1..norm_segs.len() as u64 {
        if matches!(
            container_kind(before, &norm_segs[..pi as usize]),
            Some(ContainerKind::Header)
        ) {
            sec_len = pi;
        }
    }
    if norm_segs.len() as u64 - sec_len <= 1 {
        return;
    }
    if matches!(
        container_kind(before, &norm_segs[..(sec_len + 1) as usize]),
        Some(ContainerKind::Dotted)
    ) {
        for pi in sec_len + 1..norm_segs.len() as u64 {
            set_container(
                out,
                clone_segs(&norm_segs[..pi as usize]),
                ContainerKind::Dotted,
            );
        }
    } else {
        if first_miss < norm_segs.len() as u64 {
            for pi in first_miss..norm_segs.len() as u64 - 1 {
                set_container(
                    out,
                    clone_segs(&norm_segs[..pi as usize]),
                    ContainerKind::Implied,
                );
            }
        }
        set_container(
            out,
            clone_segs(&norm_segs[..norm_segs.len() - 1]),
            ContainerKind::Header,
        );
    }
}

/// Split `notes` into surviving notes (with shifted paths) and dropped non-standalone note texts.
pub(crate) fn update_notes(
    notes: &[Note],
    target: &[PathSeg],
    op: &EditOp,
) -> (Vec<Note>, Vec<Str>) {
    let mut kept: Vec<Note> = Vec::new();
    let mut dropped: Vec<Str> = Vec::new();
    for i in 0..notes.len() as u64 {
        let n = &notes[i as usize];
        let exact_set: ExactSet = if matches!(n.kind, NoteKind::InValue) {
            ExactSet::Drop
        } else {
            ExactSet::Keep
        };
        match survivor_path(&n.owner, target, op, exact_set) {
            Some(owner) => kept.push_grown(Note {
                text: n.text.clone(),
                owner,
                kind: n.kind,
            }),
            None => {
                if !matches!(n.kind, NoteKind::Standalone) {
                    dropped.push_grown(n.text.clone());
                }
            }
        }
    }
    (kept, dropped)
}

pub(crate) fn header_adjacent_lines(text: &str) -> Vec<Str> {
    let rows: Vec<Str> = rt::text::lines(text);
    let mut attached: Vec<Str> = Vec::new();
    let mut i: u64 = 0;
    while i < rows.len() as u64 {
        if rows[i as usize].trim_ascii().starts_with("#") {
            let start: u64 = i;
            while i < rows.len() as u64 && rows[i as usize].trim_ascii().starts_with("#") {
                i += 1;
            }
            if i < rows.len() as u64 && rows[i as usize].trim_ascii().starts_with("[") {
                for k in start..i {
                    attached.push_grown(Str::from(&*rows[k as usize].trim_ascii()));
                }
            }
        } else {
            i += 1;
        }
    }
    attached
}

/// Drop standalone comments that *newly* sit in a contiguous comment block directly above a header
/// line after an edit (keeping comments that were already directly above and owned by a header).
pub(crate) fn drop_newly_header_adjacent(notes: &[Note], before: &str, after: &str) -> Vec<Note> {
    let was: Vec<Str> = header_adjacent_lines(before);
    let now: Vec<Str> = header_adjacent_lines(after);
    let mut out: Vec<Note> = Vec::new();
    for n in notes.iter() {
        let newly_attached: bool = matches!(n.kind, NoteKind::Standalone)
            && now.iter().any(|item__| item__ == &n.text)
            && !was.iter().any(|item__| item__ == &n.text);
        if !newly_attached {
            out.push_grown(Note {
                text: n.text.clone(),
                owner: clone_segs(&n.owner),
                kind: n.kind,
            });
        }
    }
    out
}

/// `text` with its meaning in `want`, every full comment it holds in `notes` (with owner paths),
/// non-inline container classifications in `containers`,
/// the bytes its first mistake is among in `fault`, and whether it uses anything only TOML 1.1 has.
#[derive(Clone, Debug)]
pub(crate) struct Draft {
    pub(crate) text: Str,
    /// The number of the first comment.
    pub(crate) first: u64,
    pub(crate) notes: Vec<Note>,
    pub(crate) section: Vec<PathSeg>,
    pub(crate) scope: Vec<PathSeg>,
    pub(crate) note_kind: NoteKind,
    pub(crate) containers: Vec<Container>,
    pub(crate) want: Model,
    pub(crate) fault: Option<(u64, u64)>,
    pub(crate) eol: Str,
    pub(crate) spec: Spec,
    pub(crate) style: Style,
    pub(crate) new: bool,
    pub(crate) keys: u64,
    /// How many arrays of tables a tidy document has.
    pub(crate) lists: u64,
}

pub(crate) fn one(t: &mut Tape, xs: &[Str]) -> Str {
    xs[t.pick(xs.len() as u64) as usize].clone()
}

impl Draft {
    pub(crate) fn plain(&self) -> bool {
        matches!(self.style, Style::Plain)
    }
}

impl Draft {
    pub(crate) fn loose(&self) -> bool {
        matches!(self.style, Style::Loose)
    }
}

impl Draft {
    pub(crate) fn gap(&mut self, t: &mut Tape) {
        if !self.plain() {
            self.text.push_str(&one(
                t,
                &[Str::new(), Str::lit(" "), Str::lit("\t"), Str::lit(" \t ")],
            ));
        }
    }
}

impl Draft {
    /// The rest of a line: sometimes a comment, always a line end.
    pub(crate) fn end(&mut self, t: &mut Tape) {
        self.gap(t);
        if t.pick(if self.plain() { 30 } else { 3 }) == 2 {
            let mut note: Str = rt::text(&[&"# n", &(self.first + self.notes.len() as u64), &";"]);
            note.push_str(&one(
                t,
                &[
                    Str::new(),
                    Str::lit(" [x]"),
                    Str::lit(" = \"\"\""),
                    Str::lit(" é'"),
                    Str::lit(" }, #"),
                    Str::lit(" k1 = 0"),
                ],
            ));
            if t.pick(10) == 9 {
                note.push_str(&rt::text::repeat("é-", t.pick(80)));
            }
            self.text.push_str(&note);
            self.notes.push_grown(Note {
                text: note,
                owner: clone_segs(&self.scope),
                kind: self.note_kind,
            });
        }
        self.text.push_str(&self.eol);
    }
}

impl Draft {
    /// Space inside brackets, over several lines for `.Lines`.
    pub(crate) fn room(&mut self, t: &mut Tape, gap: GapKind) {
        let lines: bool = matches!(gap, GapKind::Lines);
        if lines && (self.plain() || t.pick(4) == 3) {
            self.end(t);
        }
        if self.plain() {
            self.text.push_str(if lines { "  " } else { " " });
        } else {
            self.gap(t);
        }
    }
}

impl Draft {
    pub(crate) fn equals(&mut self, t: &mut Tape) {
        self.gap(t);
        self.text.push_str(if self.plain() { " = " } else { "=" });
        self.gap(t);
    }
}

impl Draft {
    /// A key no other statement has, so that a long document stays a good one.
    pub(crate) fn fresh(&mut self, t: &mut Tape) -> Str {
        self.keys += 1;
        rt::text(&[
            &"k",
            &self.keys,
            &rt::text::repeat("_", [0u64, 7, 14, 60][t.pick(4) as usize]),
        ])
    }
}

impl Draft {
    /// A dotted key. Returns the names it means.
    pub(crate) fn path(&mut self, t: &mut Tape) -> Vec<Str> {
        let mut out: Vec<Str> = Vec::new();
        if !self.loose() && t.pick(40) != 39 {
            if t.pick(5) == 4 {
                out.push_grown(rt::text(&[&"d", &t.pick(3)]));
            }
            let name: Str = if t.pick(100) == 99 {
                rt::text(&[&"k", &t.pick(self.keys + 1)])
            } else {
                self.fresh(t)
            };
            out.push_grown(name);
            self.text.push_str(&rt::text::join(&out, "."));
            return out;
        }
        for i in 0..1 + t.pick(3) {
            if i > 0 {
                self.gap(t);
                self.text.push_str(".");
                self.gap(t);
            }
            let (name, spellings) = &(*NAMES)[t.pick((*NAMES).len() as u64) as usize];
            self.text.push_str(&one(t, spellings));
            out.push_grown(rt::owned(&name));
        }
        out
    }
}

impl Draft {
    /// A string whose odd parts may sit at any offset, so they cross every block boundary.
    pub(crate) fn long(&mut self, t: &mut Tape) -> (Str, Str) {
        let quote: Str = one(
            t,
            &[
                Str::lit("\""),
                Str::lit("'"),
                Str::lit("\"\"\""),
                Str::lit("'''"),
            ],
        );
        let escapes: bool = quote.starts_with("\"");
        let lines: bool = quote.len() == 3;
        self.text.push_str(&rt::text(&[&quote, &"x"]));
        let mut json: Str = Str::lit("x");
        for _ in 0..1 + t.pick(3) {
            let run: Str = rt::text::repeat("x", {
                let draw_0__ = [70u64, 70, 70, 700][t.pick(4) as usize];
                t.pick(draw_0__)
            });
            let (raw, value) = match t.pick(9) {
                0 => (Str::lit("é"), Str::lit("é")),
                1 => (Str::lit("日"), Str::lit("日")),
                2 => (Str::lit("😀"), Str::lit("😀")),
                3 => (Str::lit("#"), Str::lit("#")),
                4 => (
                    Str::lit("\\t"),
                    if escapes {
                        Str::lit("\\t")
                    } else {
                        Str::lit("\\\\t")
                    },
                ),
                5 => {
                    if escapes {
                        (Str::lit("'"), Str::lit("'"))
                    } else {
                        (Str::lit("\""), Str::lit("\\\""))
                    }
                }
                6 => {
                    if lines {
                        (self.eol.clone(), Str::lit("\\n"))
                    } else {
                        (Str::lit("\t"), Str::lit("\\t"))
                    }
                }
                // Lines that would mean something outside the string.
                7 => {
                    if lines {
                        (
                            rt::text(&[&self.eol, &"[p0]", &self.eol, &"k1 = 0", &self.eol]),
                            Str::lit("\\n[p0]\\nk1 = 0\\n"),
                        )
                    } else {
                        (Str::lit("[p0]"), Str::lit("[p0]"))
                    }
                }
                _ => (Str::new(), Str::new()),
            };
            self.text.push_str(&rt::text(&[&run, &raw, &"x"]));
            json.push_str(&rt::text(&[&run, &value, &"x"]));
        }
        self.text.push_str(&quote);
        shown("string", &json)
    }
}

impl Draft {
    pub(crate) fn scalar(&mut self, t: &mut Tape) -> (Str, Str) {
        if t.pick(if self.loose() { 60 } else { 2000 }) == 59 {
            let (bad, at) = &BAD[t.pick(BAD.len() as u64) as usize];
            let before: Str = Str::from(&bad[..*at as usize]);
            let place: u64 =
                self.text.len() as u64 + rt::text::replace(&before, "\n", &self.eol).len() as u64;
            if self.want.ok {
                self.fault = Some((place, place));
            }
            self.want.ok = false;
            self.text.push_str(&rt::text::replace(bad, "\n", &self.eol));
            return (Str::new(), Str::new());
        }
        if t.pick(6) == 5 {
            return self.long(t);
        }
        let new: bool = matches!(self.spec, Spec::V1_1) && t.pick(8) == 7;
        if new {
            self.new = true;
        }
        let (raw, kind, value) = if new {
            NEW[t.pick(NEW.len() as u64) as usize]
        } else {
            GOOD[t.pick(GOOD.len() as u64) as usize]
        };
        self.text
            .push_str(&rt::text::replace(&raw, "\n", &self.eol));
        shown(&kind, &value)
    }
}

impl Draft {
    /// A value of any shape. Returns what it must print, plain and tagged.
    pub(crate) fn value(&mut self, t: &mut Tape, depth: u64) -> (Str, Str) {
        let roll: u64 = t.pick(if depth < 3 { 8 } else { 1 });
        match if matches!(self.style, Style::Wide) && depth < 3 {
            4 + roll / 2
        } else {
            roll
        } {
            6 => self.array(t, depth),
            7 => self.inline(t, depth),
            _ => self.scalar(t),
        }
    }
}

impl Draft {
    pub(crate) fn count(&self, t: &mut Tape, depth: u64) -> u64 {
        if self.loose() || depth > 0 {
            t.pick(4)
        } else if t.pick(200) == 199 {
            2_000
        } else if t.pick(16) == 15 {
            64 + t.pick(2)
        } else {
            t.pick(40)
        }
    }
}

impl Draft {
    pub(crate) fn array(&mut self, t: &mut Tape, depth: u64) -> (Str, Str) {
        let mut plain: Str = Str::lit("[");
        let mut tagged: Str = Str::lit("[");
        let lines: bool = !self.plain() || t.pick(4) == 3;
        let gap: GapKind = if lines {
            GapKind::Lines
        } else {
            GapKind::Inline
        };
        let n: u64 = self.count(t, depth);
        self.text.push_str("[");
        let prev_kind: NoteKind = self.note_kind;
        self.note_kind = NoteKind::InValue;
        if lines {
            self.room(t, gap);
        }
        for i in 0..n {
            self.scope.push_grown(PathSeg::Index(i as i64));
            self.note_kind = NoteKind::InValue;
            let (p, g) = self.value(t, depth + 1);
            if i > 0 {
                plain.push_str(",");
                tagged.push_str(",");
            }
            plain.push_str(&p);
            tagged.push_str(&g);
            self.note_kind = NoteKind::LineEnd;
            if !self.plain() {
                self.room(t, gap);
            }
            if i + 1 < n || (lines && t.bool()) {
                self.text.push_str(",");
                self.room(t, gap);
            }
            let _ = self.scope.pop();
        }
        self.note_kind = prev_kind;
        self.text.push_str("]");
        (rt::text(&[&plain, &"]"]), rt::text(&[&tagged, &"]"]))
    }
}

impl Draft {
    pub(crate) fn inline(&mut self, t: &mut Tape, depth: u64) -> (Str, Str) {
        let mut inner: Model = Model::new();
        let lines: bool = matches!(self.spec, Spec::V1_1) && (!self.plain() || t.pick(4) == 3);
        let gap: GapKind = if lines {
            GapKind::Lines
        } else {
            GapKind::Inline
        };
        let n: u64 = self.count(t, depth);
        self.text.push_str("{");
        let prev_kind: NoteKind = self.note_kind;
        self.note_kind = NoteKind::InValue;
        self.space(t, gap);
        for i in 0..n {
            let path: Vec<Str> = self.path(t);
            for k in path.iter() {
                self.scope.push_grown(PathSeg::Key(raw_key(k)));
            }
            self.equals(t);
            let good: bool = self.want.ok;
            self.note_kind = NoteKind::InValue;
            let (p, g) = self.value(t, depth + 1);
            inner.assign(&path, &p, &g);
            if !inner.ok {
                self.want.ok = false;
                if good {
                    self.fault = None;
                }
            }
            self.note_kind = NoteKind::LineEnd;
            if !self.plain() {
                self.space(t, gap);
            }
            let more: bool = i + 1 < n;
            if more || (lines && t.bool()) {
                self.text.push_str(",");
                if !more {
                    self.new = true;
                }
                self.space(t, gap);
            }
            for _ in 0..path.len() as u64 {
                let _ = self.scope.pop();
            }
        }
        if inner.ok {
            let mut prefix: Vec<PathSeg> = clone_segs(&self.scope);
            for ci in 0..inner.nodes[0].keys.len() as u64 {
                prefix.push_grown(PathSeg::Key(raw_key(&inner.nodes[0].keys[ci as usize])));
                collect_containers(
                    &mut self.containers,
                    &inner,
                    inner.nodes[0].kids[ci as usize],
                    &mut prefix,
                );
                let _ = prefix.pop();
            }
        }
        self.note_kind = prev_kind;
        self.text.push_str("}");
        (
            inner.json(0, JsonForm::Plain),
            inner.json(0, JsonForm::Tagged),
        )
    }
}

impl Draft {
    /// Space in an inline table, where TOML 1.0 has no room for a line end.
    pub(crate) fn space(&mut self, t: &mut Tape, gap: GapKind) {
        let from: u64 = self.text.len() as u64;
        self.room(t, gap);
        if self.text[from as usize..self.text.len()].contains("\n") {
            self.new = true;
        }
    }
}

impl Draft {
    pub(crate) fn header(&mut self, t: &mut Tape, hkind: ModelHeaderKind) {
        let items: bool = matches!(hkind, ModelHeaderKind::Items);
        self.text.push_str(if items { "[[" } else { "[" });
        self.gap(t);
        let mut path: Vec<Str> = Vec::new();
        if self.loose() {
            path = self.path(t);
        } else {
            let list: Str = rt::text(&[&"p", &t.pick(self.lists)]);
            if items || matches!(self.want.find(0, &list), Some(_)) {
                path.push_grown(list);
            }
            if !items {
                let name: Str = if t.pick(60) == 59 {
                    rt::text(&[&"d", &t.pick(3)])
                } else {
                    self.fresh(t)
                };
                path.push_grown(name);
            }
            self.text.push_str(&rt::text::join(&path, "."));
        }
        self.gap(t);
        self.text.push_str(if items { "]]" } else { "]" });
        self.want.header(&path, hkind);
        if self.want.ok {
            self.section = self.want.header_path(&path);
        }
    }
}

pub(crate) fn draft(t: &mut Tape) -> Draft {
    let style: Style = match t.pick(8) {
        5 => Style::Wide,
        6 => Style::Plain,
        7 => Style::Plain,
        _ => Style::Loose,
    };
    drawn(t, style)
}

pub(crate) fn drawn(t: &mut Tape, style: Style) -> Draft {
    let spec: Spec = if t.pick(4) == 3 {
        Spec::V1_0
    } else {
        Spec::V1_1
    };
    let mut d = Draft {
        want: Model::new(),
        eol: one(t, &[Str::lit("\n"), Str::lit("\r\n")]),
        spec,
        style,
        lists: [2u64, 40][t.pick(2) as usize],
        text: Str::new(),
        first: 0,
        notes: Vec::new(),
        section: Vec::new(),
        scope: Vec::new(),
        note_kind: NoteKind::Standalone,
        containers: Vec::new(),
        fault: None,
        new: false,
        keys: 0,
    };
    for _ in 0..t.pick(match style {
        Style::Loose => 10,
        Style::Wide => 30,
        Style::Plain => 100,
    }) {
        d.scope = clone_segs(&d.section);
        d.note_kind = NoteKind::Standalone;
        let mut lead_start: u64 = d.notes.len() as u64;
        while t.pick(5) == 4 {
            let before: u64 = d.notes.len() as u64;
            d.end(t);
            if d.notes.len() as u64 == before {
                lead_start = d.notes.len() as u64;
            }
        }
        d.gap(t);
        let from: u64 = d.text.len() as u64;
        let good: bool = d.want.ok;
        let kind: u64 = t.pick(6);
        if kind < 4 {
            let path: Vec<Str> = d.path(t);
            d.scope = clone_segs(&d.section);
            for k in path.iter() {
                d.scope.push_grown(PathSeg::Key(raw_key(k)));
            }
            d.equals(t);
            d.note_kind = NoteKind::InValue;
            let (p, g) = d.value(t, 0);
            d.note_kind = NoteKind::LineEnd;
            let fine: bool = d.want.ok;
            d.want.ok = true;
            d.want.assign(&path, &p, &g);
            // When the key is a mistake too, either may be the one reported.
            if good && !d.want.ok {
                d.fault = None;
            }
            d.want.ok = d.want.ok && fine;
        } else {
            d.header(
                t,
                if kind == 5 {
                    ModelHeaderKind::Items
                } else {
                    ModelHeaderKind::Table
                },
            );
            d.scope = clone_segs(&d.section);
            d.note_kind = NoteKind::LineEnd;
            // Comments right above a header (with no blank line) belong to that section.
            for li in lead_start..d.notes.len() as u64 {
                d.notes[li as usize].owner = clone_segs(&d.section);
            }
        }
        d.end(t);
        if !d.want.ok && matches!(d.fault, None) {
            d.fault = Some((from, d.text.len() as u64));
        }
    }
    d.scope = clone_segs(&d.section);
    d.note_kind = NoteKind::Standalone;
    while t.pick(5) == 4 {
        d.end(t);
    }
    if d.want.ok {
        let mut root: Vec<PathSeg> = Vec::new();
        collect_containers(&mut d.containers, &d.want, 0, &mut root);
    }
    if d.want.ok && t.pick(4) == 3 && d.text.ends_with(&*d.eol) {
        d.text = Str::from(&d.text[..d.text.len() - d.eol.len()]);
    }
    d
}

// ---- Paths ---------------------------------------------------------------------------------------
/// The item `seg` names in an array of `len`, counted from the back when negative. A key names one
/// only when it is a number spelled the usual way.
pub(crate) fn place(seg: &PathSeg, len: u64) -> Option<u64> {
    let raw: i64 = match seg {
        PathSeg::Index(i) => *i,
        PathSeg::Key(name) => {
            if name.len() > 1 && name.starts_with("0") {
                return None;
            }
            (match rt::num::parse_u64(name) {
                Ok(v) => v,
                Err(_) => {
                    return None;
                }
            }) as i64
        }
    };
    let at: i64 = if raw < 0 { raw + len as i64 } else { raw };
    if at < 0 || at >= len as i64 {
        None
    } else {
        Some(at as u64)
    }
}

/// What `segs` name in `v`.
pub(crate) fn walk(v: &Value, segs: &[PathSeg]) -> Option<Value> {
    if segs.is_empty() {
        return Some(v.clone());
    }
    let rest = &segs[1..segs.len()];
    match v {
        Value::Table(entries) => {
            let PathSeg::Key(name) = &segs[0] else {
                return None;
            };
            for i in 0..entries.len() as u64 {
                if entries[i as usize].key == *name {
                    return walk(&entries[i as usize].value, rest);
                }
            }
            None
        }
        Value::Array(items) => walk(&items[place(&segs[0], items.len() as u64)? as usize], rest),
        _ => None,
    }
}

/// `v` with `value` put at `segs`, or with that place removed. None where nothing can be put there.
pub(crate) fn put(v: &Value, segs: &[PathSeg], value: &Option<Value>) -> Option<Value> {
    let last: bool = segs.len() == 1;
    let rest = &segs[1..segs.len()];
    match v {
        Value::Table(entries) => {
            let PathSeg::Key(name) = &segs[0] else {
                return None;
            };
            let mut out: Vec<Entry> = Vec::new();
            let mut hit: bool = false;
            for i in 0..entries.len() as u64 {
                if entries[i as usize].key != *name {
                    out.push_grown(entries[i as usize].clone());
                    continue;
                }
                hit = true;
                if !last {
                    out.push_grown(Entry {
                        key: rt::owned(&name),
                        value: put(&entries[i as usize].value, rest, value)?,
                    });
                } else if let Some(x) = value {
                    out.push_grown(Entry {
                        key: rt::owned(&name),
                        value: x.clone(),
                    });
                }
            }
            if !hit {
                let Some(x) = value else {
                    return None;
                };
                let fresh: Value = if last {
                    x.clone()
                } else {
                    put(&Value::Table(Vec::new()), rest, value)?
                };
                out.push_grown(Entry {
                    key: rt::owned(&name),
                    value: fresh,
                });
            }
            Some(Value::Table(out))
        }
        Value::Array(items) => {
            let at: u64 = place(&segs[0], items.len() as u64)?;
            let mut out: Vec<Value> = Vec::new();
            for i in 0..items.len() as u64 {
                if i != at {
                    out.push_grown(items[i as usize].clone());
                    continue;
                }
                if !last {
                    out.push_grown(put(&items[i as usize], rest, value)?);
                } else if let Some(x) = value {
                    out.push_grown(x.clone());
                }
            }
            Some(Value::Array(out))
        }
        _ => None,
    }
}

/// A path as a user may write it, with the segments it means. Most of them name something in `v`.
pub(crate) fn target(t: &mut Tape, v: &Value) -> (Str, Vec<PathSeg>) {
    let mut text: Str = Str::new();
    let mut segs: Vec<PathSeg> = Vec::new();
    for depth in 0..1 + t.pick(6) {
        let at: Value = walk(v, &segs).unwrap_or_else(|| Value::Table(Vec::new()));
        let seg: PathSeg = match &at {
            Value::Array(items) => {
                let i: i64 = t.int_span(-3, items.len() as u64 as i64 + 1);
                if i >= 0 && t.bool() {
                    PathSeg::Key(if t.pick(10) == 9 {
                        rt::text(&[&"0", &i])
                    } else {
                        rt::text(&[&i])
                    })
                } else {
                    PathSeg::Index(i)
                }
            }
            Value::Table(entries) => {
                if !entries.is_empty() && t.pick(6) != 5 {
                    let mut i: u64 = t.pick(entries.len() as u64);
                    let deep: bool = t.bool();
                    for j in 0..entries.len() as u64 {
                        let k: u64 = (i + j) % entries.len() as u64;
                        if deep
                            && (matches!(entries[k as usize].value, Value::Table(_))
                                || matches!(entries[k as usize].value, Value::Array(_)))
                        {
                            i = k;
                            break;
                        }
                    }
                    PathSeg::Key(entries[i as usize].key.clone())
                } else {
                    if depth > 0 && t.pick(4) == 3 {
                        PathSeg::Index(t.int_span(-2, 2))
                    } else {
                        let (name, _) = &(*NAMES)[t.pick((*NAMES).len() as u64) as usize];
                        PathSeg::Key(rt::owned(&name))
                    }
                }
            }
            _ => {
                if t.pick(4) == 3 {
                    PathSeg::Key(Str::lit("a"))
                } else {
                    break;
                }
            }
        };
        let gap: Str = one(t, &[Str::new(), Str::new(), Str::lit(" ")]);
        match &seg {
            PathSeg::Key(name) => {
                if depth > 0 {
                    text.push_str(&rt::text(&[&gap, &".", &gap]));
                }
                text.push_str(
                    &(if is_valid_bare_key(name) && t.bool() {
                        rt::owned(&name)
                    } else if t.bool() && !name.contains("\n") {
                        rt::text(&[&"'", &name, &"'"])
                    } else {
                        format_toml_string(name)
                    }),
                );
            }
            PathSeg::Index(i) => text.push_str(&rt::text(&[&"[", &gap, &i, &gap, &"]"])),
        }
        segs.push_grown(seg);
    }
    (text, segs)
}

/// `segs` as plain names.
pub(crate) fn names_of(segs: &[PathSeg]) -> Vec<Str> {
    segs.iter()
        .map(|s| match s {
            PathSeg::Key(name) => rt::owned(&name),
            PathSeg::Index(at) => rt::text(&[&at]),
        })
        .collect::<Vec<_>>()
}

// ---- The laws ------------------------------------------------------------------------------------
/// Where `e` points must be a place in `src`, counted in lines and scalars from one.
pub(crate) fn placed(src: &[u8], e: &Error) -> bool {
    if e.offset > src.len() as u64 {
        return false;
    }
    let mut line: u64 = 1;
    let mut col: u64 = 1;
    for i in 0..e.offset {
        if src[i as usize] == b'\n' {
            line += 1;
            col = 1;
        } else if src[i as usize] < 0x80 || src[i as usize] >= 0xc0 {
            col += 1;
        }
    }
    e.line == line && e.col == col
}

pub(crate) fn text_of(v: &Option<Value>) -> Str {
    match v {
        Some(x) => encode_json(x, true),
        None => Str::lit("nothing"),
    }
}

/// What went wrong when `src` was edited in no way at all, and whether that changed it.
pub(crate) fn untouched(src: &[u8], spec: Spec) -> (Option<Error>, bool) {
    match 'try_47: {
        Ok((
            None,
            &match edit_bytes_with(src, &[], spec) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            } == src,
        ))
    } {
        Ok(v) => v,
        Err(e) => match e {
            EditError::Parse(error) => (Some(error), true),
            EditError::NotFound(_) | EditError::Conflict { .. } => (None, false),
        },
    }
}

/// The first reader that differs from `parse_bytes_with` on `src`, or "" when all agree.
pub(crate) fn odd_one_out(src: &[u8], spec: Spec, segs: &[PathSeg], step: u64) -> Str {
    let mut no: Option<Error> = None;
    let mut whole: Value = Value::Bool(false);
    if let Err(e) = 'try_48: {
        whole = match parse_bytes_with(src, spec) {
            Ok(v) => v,
            Err(e) => break 'try_48 Err(e),
        };
        Ok(())
    } {
        no = Some(e.clone());
    }
    let check: Option<Error> = match 'try_49: {
        match check_bytes_with(src, spec) {
            Ok(v) => v,
            Err(e) => break 'try_49 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if check != no {
        return Str::lit("check");
    }
    let mut plain: Bytes = Bytes::new();
    rt::push_bytes(&mut plain, "P:".as_bytes());
    let json: Option<Error> = match 'try_50: {
        match json_into_with(src, &mut plain, spec) {
            Ok(v) => v,
            Err(e) => break 'try_50 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if json != no {
        return Str::lit("json_into");
    }
    let mut tagged: Bytes = Bytes::new();
    rt::push_bytes(&mut tagged, "T:".as_bytes());
    let tags: Option<Error> = match 'try_51: {
        match tagged_json_into_with(src, spec, &mut tagged) {
            Ok(v) => v,
            Err(e) => break 'try_51 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if tags != no {
        return Str::lit("tagged_json_into");
    }
    let mut part: Bytes = Bytes::new();
    rt::push_bytes(&mut part, "S:".as_bytes());
    let mut found: bool = false;
    let sel: Option<Error> = match 'try_52: {
        found = matches!(
            match select_json_into_with(src, segs, &mut part, spec) {
                Ok(v) => v,
                Err(e) => break 'try_52 Err(e),
            },
            SelectResult::Found
        );
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if sel != no {
        return Str::lit("select_json_into");
    }
    let mut hit: Option<Value> = None;
    let seg: Option<Error> = match 'try_53: {
        hit = match select_segments_bytes_with(src, segs, spec) {
            Ok(v) => v,
            Err(e) => break 'try_53 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if seg != no {
        return Str::lit("select_segments");
    }
    let names: Vec<Str> = names_of(segs);
    let mut named: Option<Value> = None;
    let nam: Option<Error> = match 'try_54: {
        named = match select_bytes_with(src, &names, spec) {
            Ok(v) => v,
            Err(e) => break 'try_54 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if nam != no {
        return Str::lit("select_bytes");
    }
    let (edit, same) = untouched(src, spec);
    if edit != no || !same {
        return Str::lit("edit");
    }
    let tidy: Option<Error> = match 'try_55: {
        let _ = match format_bytes_with(
            src,
            FmtOptions {
                spec,
                indent: 2,
                sort_keys: false,
            },
        ) {
            Ok(v) => v,
            Err(e) => break 'try_55 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if tidy != no {
        return Str::lit("format");
    }
    if let Some(e) = &no {
        if !placed(src, e) {
            return rt::text(&[&"error place ", &e.line, &":", &e.col, &" at ", &e.offset]);
        }
        return if &plain == b"P:" && &tagged == b"T:" && &part == b"S:" {
            Str::new()
        } else {
            Str::lit("a refused read wrote output")
        };
    }
    if bytes_to_str(&plain).unwrap_or_default() != rt::text(&[&"P:", &encode_json(&whole, false)]) {
        return Str::lit("json_into value");
    }
    if bytes_to_str(&tagged).unwrap_or_default() != rt::text(&[&"T:", &encode_json(&whole, true)]) {
        return Str::lit("tagged_json_into value");
    }
    let want: Option<Value> = walk(&whole, segs);
    if text_of(&hit) != text_of(&want)
        || text_of(&Value::select_segments(whole.clone(), segs)) != text_of(&want)
    {
        return Str::lit("select_segments value");
    }
    let selected: Str = match &want {
        Some(w) => encode_json(w, false),
        None => Str::new(),
    };
    if found != matches!(want, Some(_))
        || bytes_to_str(&part).unwrap_or_default() != rt::text(&[&"S:", &selected])
    {
        return Str::lit("select_json_into value");
    }
    let keys: Vec<PathSeg> = names
        .iter()
        .map(|name| PathSeg::Key(rt::owned(&name)))
        .collect::<Vec<_>>();
    if text_of(&named) != text_of(&walk(&whole, &keys)) {
        return Str::lit("select_bytes value");
    }
    // In parts of at least `step` bytes, but for the last.
    let whole: Value = want.unwrap_or(whole.clone());
    for &tag in [false, true].iter() {
        let mut cursor: JsonCursor = JsonCursor::new(tag);
        let mut all: Str = Str::new();
        loop {
            let mut out: Bytes = Bytes::new();
            let done: bool = cursor.fill(&whole, step, &mut out);
            all.push_str(&bytes_to_str(&out).unwrap_or_else(|_| Str::lit("?")));
            if done {
                break;
            }
            if (out.len() as u64) < step {
                return rt::text(&[
                    &"cursor stopped at ",
                    &(out.len() as u64),
                    &" bytes, not ",
                    &step,
                ]);
            }
        }
        if all != encode_json(&whole, tag) {
            return Str::lit("cursor");
        }
    }
    Str::new()
}

#[test]
fn every_reader_gives_the_value_toml_s_rules_give_or_refuses_at_the_statement_that_breaks_one() {
    fn run(seed: u64) -> TestResult {
        let mut t: Tape = Tape::fresh_biased(seed);
        for trial in 0u64..200 {
            let d: Draft = draft(&mut t);
            let (_, segs) = target(
                &mut t,
                &parse_with(&d.text, d.spec).unwrap_or_else(|_| Value::Table(Vec::new())),
            );
            let mut why: Str = odd_one_out(
                d.text.as_bytes(),
                d.spec,
                &segs,
                1 + {
                    let draw_0__ = [80u64, 80, 1_600][t.pick(3) as usize];
                    t.pick(draw_0__)
                },
            );
            if why == "" {
                why = match 'try_59: {
                    let v: Value = match parse_with(&d.text, d.spec) {
                        Ok(v) => v,
                        Err(e) => break 'try_59 Err(e),
                    };
                    Ok(if !d.want.ok {
                        Str::lit("read a bad document")
                    } else if encode_json(&v, false) != d.want.json(0, JsonForm::Plain)
                        || encode_json(&v, true) != d.want.json(0, JsonForm::Tagged)
                    {
                        Str::lit("wrong value")
                    } else {
                        Str::new()
                    })
                } {
                    Ok(v) => v,
                    Err(e) => {
                        if d.want.ok {
                            rt::text(&[&"refused a good document: ", &e.msg])
                        } else {
                            let (from, to): (u64, u64) = d.fault.unwrap_or_else(|| (0, 0));
                            if e.offset < from || e.offset > to {
                                rt::text(&[
                                    &"refused at ",
                                    &e.offset,
                                    &", not in ",
                                    &from,
                                    &"..",
                                    &to,
                                    &": ",
                                    &e.msg,
                                ])
                            } else {
                                Str::new()
                            }
                        }
                    }
                };
            }
            // The other version reads the same, or refuses what only 1.1 has.
            let other: Spec = if matches!(d.spec, Spec::V1_0) {
                Spec::V1_1
            } else {
                Spec::V1_0
            };
            let there: Str = match 'try_60: {
                Ok(encode_json(
                    &(match parse_with(&d.text, other) {
                        Ok(v) => v,
                        Err(e) => break 'try_60 Err(e),
                    }),
                    true,
                ))
            } {
                Ok(v) => v,
                Err(Error { .. }) => Str::lit("refused"),
            };
            if why == ""
                && there
                    != (if d.want.ok && !d.new {
                        d.want.json(0, JsonForm::Tagged)
                    } else {
                        Str::lit("refused")
                    })
            {
                why = rt::text(&[&"the other version gave ", &there]);
            }
            if why != "" {
                let want: Str = if d.want.ok {
                    d.want.json(0, JsonForm::Plain)
                } else {
                    Str::lit("a refusal")
                };
                assert!(
                    false,
                    "{}",
                    rt::text(&[
                        &"seed=",
                        &seed,
                        &" trial=",
                        &trial,
                        &": ",
                        &why,
                        &"\ntext:\n",
                        &d.text,
                        &"\nwant:\n",
                        &want
                    ])
                );
                return Ok(());
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn a_damaged_document_is_refused_at_one_real_place_or_read_alike_by_every_reader() {
    fn run(seed: u64) -> TestResult {
        let dirt: &[u8] = b"[]{}=.,\"'#\n\r\\\t _-+:TZex09a\x00\x7f\xc3\xa9\xff";
        let mut t: Tape = Tape::fresh_biased(seed);
        for trial in 0u64..200 {
            let d: Draft = draft(&mut t);
            let (_, segs) = target(
                &mut t,
                &parse_with(&d.text, d.spec).unwrap_or_else(|_| Value::Table(Vec::new())),
            );
            let whole = d.text.as_bytes();
            let mut src: Vec<u8> = whole.to_vec();
            for _ in 0..1 + t.pick(2) {
                if src.is_empty() {
                    break;
                }
                let at: u64 = t.pick(src.len() as u64);
                match t.pick(4) {
                    0 => src.truncate(at as usize),
                    1 => {
                        let _ = remove_at(&mut src, at).unwrap_or(0);
                    }
                    2 => {
                        src[at as usize] = dirt[t.pick(dirt.len() as u64) as usize];
                    }
                    _ => insert_at(&mut src, at, dirt[t.pick(dirt.len() as u64) as usize])
                        .unwrap_or_else(|_| ()),
                }
            }
            let mut why: Str = odd_one_out(
                &src,
                d.spec,
                &segs,
                1 + {
                    let draw_0__ = [80u64, 80, 1_600][t.pick(3) as usize];
                    t.pick(draw_0__)
                },
            );
            // Bytes that aren't UTF-8 are refused before anything else is.
            let bad: Option<u64> = match 'try_63: {
                match rt::bytes::validate_utf8(&src) {
                    Ok(v) => v,
                    Err(e) => break 'try_63 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => Some(at),
            };
            if let Some(at) = bad {
                let said: Str = match 'try_64: {
                    match check_bytes_with(&src, d.spec) {
                        Ok(v) => v,
                        Err(e) => break 'try_64 Err(e),
                    };
                    Ok(Str::lit("nothing"))
                } {
                    Ok(v) => v,
                    Err(e) => rt::text(&[&e.offset, &" ", &e.msg]),
                };
                if why == "" && said != rt::text(&[&at, &" input is not valid UTF-8"]) {
                    why = rt::text(&[&"bad UTF-8 at ", &at, &", but said ", &said]);
                }
            }
            if why != "" {
                assert!(
                    false,
                    "{}",
                    rt::text(&[
                        &"seed=",
                        &seed,
                        &" trial=",
                        &trial,
                        &": ",
                        &why,
                        &"\ntext:\n",
                        &rt::text::from_utf8_lossy(&src)
                    ])
                );
                return Ok(());
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn a_path_means_its_segments_however_it_is_spelled_alone_or_before_an_equals_sign() {
    fn run(seed: u64) -> TestResult {
        let mut t: Tape = Tape::fresh_biased(seed);
        for trial in 0u64..200 {
            let d: Draft = draft(&mut t);
            let tree: Value =
                parse_with(&d.text, d.spec).unwrap_or_else(|_| Value::Table(Vec::new()));
            let (path, segs) = target(&mut t, &tree);
            // A name can't count from the back.
            let mut back: bool = false;
            for s in segs.iter() {
                if let PathSeg::Index(at) = s
                    && *at < 0
                {
                    back = true;
                }
            }
            let mut why: Str = Str::new();
            if let Err(e) = 'try_67: {
                let parsed: Vec<PathSeg> = match parse_segments_with(&path, d.spec) {
                    Ok(v) => v,
                    Err(e) => break 'try_67 Err(e),
                };
                if !slices_eq(&parsed, &segs) {
                    why = Str::lit("parse_segments_with mismatch");
                }
                Ok(())
            } {
                why = rt::text(&[&"parse_segments_with failed: ", &e.msg]);
            }
            if why == "" {
                if let Err(e) = 'try_68: {
                    let (left, right) =
                        match split_assignment_with(&rt::text(&[&path, &" = x=1"]), d.spec) {
                            Ok(v) => v,
                            Err(e) => break 'try_68 Err(e),
                        };
                    if left != path || right != " x=1" {
                        why = rt::text(&[
                            &"split_assignment_with gave (",
                            &left,
                            &", ",
                            &right,
                            &")",
                        ]);
                    }
                    Ok(())
                } {
                    why = rt::text(&[&"split_assignment_with failed: ", &e.msg]);
                }
            }
            if why == "" {
                let got: Option<Vec<Str>> = parse_path_with(&path, d.spec).ok();
                let path_ok: bool = match &got {
                    Some(xs) => !back && slices_eq(xs, &names_of(&segs)),
                    None => back,
                };
                if !path_ok {
                    why = rt::text(&[&"parse_path_with disagreed (back=", &back, &")"]);
                }
            }
            if why == "" {
                if let Err(e) = 'try_69: {
                    let found: Option<Value> = match Value::query(tree.clone(), &path) {
                        Ok(v) => v,
                        Err(e) => break 'try_69 Err(e),
                    };
                    if text_of(&found) != text_of(&walk(&tree, &segs)) {
                        why = Str::lit("Value.query mismatch");
                    }
                    Ok(())
                } {
                    why = rt::text(&[&"Value.query failed: ", &e.msg]);
                }
            }
            if why != "" {
                assert!(
                    false,
                    "{}",
                    rt::text(&[
                        &"seed=",
                        &seed,
                        &" trial=",
                        &trial,
                        &": ",
                        &why,
                        &"\npath: ",
                        &path
                    ])
                );
                return Ok(());
            }
        }
        for &bad in [
            "", ".", "a.", ".a", "a..b", "a b", "a]", "a[", "a[]", "a[0", "a[01]", "a[-0]",
            "a[+1]", "a[x]", "a[0]x", "[0]", "'a", "\"\\z\"",
        ]
        .iter()
        {
            let seg_refused: bool = match 'try_71: {
                let _ = match parse_segments(bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_71 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error { .. }) => true,
            };
            assert!(
                seg_refused,
                "{}",
                rt::text(&[&"expected parse_segments to refuse: ", &bad])
            );
            let split_refused: bool = match 'try_72: {
                let _ = match split_assignment_with(&rt::text(&[&bad, &"=1"]), Spec::V1_1) {
                    Ok(v) => v,
                    Err(e) => break 'try_72 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error { .. }) => true,
            };
            assert!(
                split_refused,
                "{}",
                rt::text(&[&"expected split_assignment_with to refuse: ", &bad, &"=1"])
            );
        }
        let no_eq_refused: bool = match 'try_73: {
            let _ = match split_assignment_with("a", Spec::V1_1) {
                Ok(v) => v,
                Err(e) => break 'try_73 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error { .. }) => true,
        };
        assert!(
            no_eq_refused,
            "{}",
            "expected split_assignment_with to refuse missing '='"
        );
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

/// Tagged JSON with every table's keys sorted. When `ancestors` has more than one segment, an empty
/// container at a strict ancestor is omitted only when its recorded kind matches its empty shape
/// (`.Implied`/`.Dotted` -> `{}`, `.Items` -> `[]`), so explicit `[]`, `{}`, and `[header]`
/// containers cannot disappear and a deleted table cannot swap with an empty array.
pub(crate) fn canon_under(
    v: &Value,
    ancestors: &[PathSeg],
    containers: &[Container],
    here: &mut Vec<PathSeg>,
) -> Str {
    let mut parts: Vec<Str> = Vec::new();
    let deep: bool = ancestors.len() > 1;
    match v {
        Value::Table(entries) => {
            for i in 0..entries.len() as u64 {
                let on_path: bool = deep
                    && matches!(&ancestors[0], PathSeg::Key(name) if entries[i as usize].key == *name);
                let rest = if on_path {
                    &ancestors[1..ancestors.len()]
                } else {
                    &ancestors[..0]
                };
                here.push_grown(PathSeg::Key(entries[i as usize].key.clone()));
                let kid: Str = canon_under(&entries[i as usize].value, rest, containers, here);
                let may_drop: bool = on_path && soft_empty_matches(containers, here, &kid);
                let _ = here.pop();
                if !may_drop {
                    parts.push_grown(rt::text(&[&entries[i as usize].key, &"=", &kid]));
                }
            }
            rt::vec_::sort(&mut parts);
            rt::text(&[&"{", &rt::text::join(&parts, ","), &"}"])
        }
        Value::Array(items) => {
            let hit: Option<u64> = if deep
                && let PathSeg::Index(at) = &ancestors[0]
                && *at >= 0
            {
                Some(*at as u64)
            } else {
                None
            };
            for i in 0..items.len() as u64 {
                let on_path: bool = matches!(hit, Some(at) if at == i);
                let rest = if on_path {
                    &ancestors[1..ancestors.len()]
                } else {
                    &ancestors[..0]
                };
                here.push_grown(PathSeg::Index(i as i64));
                parts.push_grown(canon_under(&items[i as usize], rest, containers, here));
                let _ = here.pop();
            }
            rt::text(&[&"[", &rt::text::join(&parts, ","), &"]"])
        }
        _ => encode_json(v, true),
    }
}

pub(crate) fn canon_along(v: &Value, ancestors: &[PathSeg], containers: &[Container]) -> Str {
    let mut here: Vec<PathSeg> = Vec::new();
    canon_under(v, ancestors, containers, &mut here)
}

/// Tagged JSON with every table's keys sorted, keeping every empty table and array.
pub(crate) fn canon(v: &Value) -> Str {
    canon_along(v, &[], &[])
}

/// The first comment of `notes` that `text` lost (or truncated), or "".
pub(crate) fn lost(notes: &[Note], text: &str) -> Str {
    for i in 0..notes.len() as u64 {
        if !text.contains(&*notes[i as usize].text) {
            return rt::text(&[&"lost ", &notes[i as usize].text]);
        }
    }
    Str::new()
}

pub(crate) fn edited(text: &str, ops: &[EditOp], spec: Spec) -> Result<Str, EditError> {
    match 'try_77: {
        Ok(Ok(match edit_with(text, ops, spec) {
            Ok(v) => v,
            Err(e) => break 'try_77 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    }
}

/// Whether `text` contains a bare `\n` and whether it contains `\r\n`.
pub(crate) fn line_ends(text: &str) -> (bool, bool) {
    let crlf: bool = text.contains("\r\n");
    (rt::text::replace(text, "\r\n", "").contains("\n"), crlf)
}

/// A value drawn for `Set`, whether it is valid TOML, and any relative comments/metadata inside it.
#[derive(Clone, Debug)]
pub(crate) struct DrawnValue {
    pub(crate) raw: Str,
    pub(crate) good: bool,
    pub(crate) notes: Vec<Note>,
    pub(crate) containers: Vec<Container>,
}

pub(crate) fn new_value(t: &mut Tape, spec: Spec, eol: &str, first_note: u64) -> DrawnValue {
    match t.pick(12) {
        11 => DrawnValue {
            raw: one(
                t,
                &[
                    Str::new(),
                    Str::lit(" "),
                    rt::text(&[&"1", &eol, &"b = 2"]),
                    Str::lit("1 # c"),
                    Str::lit("1, 2"),
                    Str::lit("x"),
                    Str::lit("[1"),
                    nested("[", "", "]", 65),
                ],
            ),
            good: false,
            notes: Vec::new(),
            containers: Vec::new(),
        },
        10 | 9 | 8 => {
            let mut v = Draft {
                first: first_note,
                want: Model::new(),
                eol: rt::owned(&eol),
                spec,
                style: Style::Loose,
                text: Str::new(),
                notes: Vec::new(),
                section: Vec::new(),
                scope: Vec::new(),
                note_kind: NoteKind::Standalone,
                containers: Vec::new(),
                fault: None,
                new: false,
                keys: 0,
                lists: 2,
            };
            let _ = if t.bool() {
                v.array(t, 1)
            } else {
                v.inline(t, 1)
            };
            DrawnValue {
                raw: v.text,
                good: v.want.ok,
                notes: v.notes,
                containers: v.containers,
            }
        }
        _ => {
            let (raw, _, _) = &GOOD[t.pick(GOOD.len() as u64) as usize];
            DrawnValue {
                raw: rt::text::replace(raw, "\n", eol),
                good: true,
                notes: Vec::new(),
                containers: Vec::new(),
            }
        }
    }
}

pub(crate) fn clone_notes(notes: &[Note]) -> Vec<Note> {
    notes
        .iter()
        .map(|n| Note {
            text: n.text.clone(),
            owner: clone_segs(&n.owner),
            kind: n.kind,
        })
        .collect::<Vec<_>>()
}

pub(crate) fn clone_containers(list: &[Container]) -> Vec<Container> {
    list.iter()
        .map(|c| Container {
            path: clone_segs(&c.path),
            kind: c.kind,
        })
        .collect::<Vec<_>>()
}

#[test]
fn an_edit_changes_what_it_names_and_nothing_else_and_a_batch_does_what_its_edits_do_in_turn() {
    fn run(seed: u64) -> TestResult {
        let mut t: Tape = Tape::fresh_biased(seed);
        let mut accepted: u64 = 0;
        for trial in 0u64..200 {
            let d: Draft = draft(&mut t);
            if !d.want.ok {
                continue;
            }
            let mut tree: Value = match parse_with(&d.text, d.spec) {
                Ok(v) => v,
                Err(e) => {
                    assert!(
                        false,
                        "{}",
                        rt::text(&[
                            &"seed=",
                            &seed,
                            &" trial=",
                            &trial,
                            &": model-valid draft refused: ",
                            &e.msg,
                            &"\ntext:\n",
                            &d.text
                        ])
                    );
                    return Ok(());
                }
            };
            let mut ops: Vec<EditOp> = Vec::new();
            let mut step: Str = d.text.clone();
            let mut stop: Option<EditError> = None;
            let mut live: Vec<Note> = clone_notes(&d.notes);
            let mut containers: Vec<Container> = clone_containers(&d.containers);
            let mut next_note: u64 = d.notes.len() as u64 + 1_000;
            let mut why: Str = Str::new();
            for _ in 0..1 + t.pick(4) {
                let (path, segs) = target(&mut t, &tree);
                let raw_eol: Str = if t.pick(8) == 7 {
                    one(&mut t, &[Str::lit("\n"), Str::lit("\r\n")])
                } else if step.contains("\r\n") {
                    Str::lit("\r\n")
                } else {
                    Str::lit("\n")
                };
                let drawn_val: DrawnValue = new_value(&mut t, d.spec, &raw_eol, next_note);
                next_note += drawn_val.notes.len() as u64;
                let op: EditOp = if t.pick(3) == 2 {
                    EditOp::Del {
                        path: path.clone(),
                        if_exists: t.pick(3) == 2,
                    }
                } else {
                    EditOp::Set {
                        path: path.clone(),
                        raw_value: drawn_val.raw.clone(),
                        as_string: t.pick(3) == 2,
                    }
                };
                let last_op: u64 = ops.len() as u64;
                ops.push_grown(op);
                // Once an edit is refused, the rest of a batch changes nothing.
                if matches!(stop, Some(_)) {
                    continue;
                }
                let cur_op = &ops[last_op as usize];
                let there: Option<Value> = walk(&tree, &segs);
                let norm_segs: Vec<PathSeg> = normalize_segs(&tree, &segs);
                let must_conflict: bool = match cur_op {
                    EditOp::Set { .. } => {
                        matches!(there, Some(_))
                            && matches!(container_kind(&containers, &norm_segs), Some(_))
                    }
                    EditOp::Del { .. } => false,
                };
                let want: Option<Value> = match cur_op {
                    EditOp::Del { if_exists, .. } => {
                        if *if_exists && matches!(there, None) {
                            Some(tree.clone())
                        } else {
                            put(&tree, &segs, &None)
                        }
                    }
                    EditOp::Set {
                        raw_value,
                        as_string,
                        ..
                    } => {
                        if *as_string {
                            put(&tree, &segs, &Some(Value::Str(rt::owned(&raw_value))))
                        } else if drawn_val.good {
                            let parsed: Option<Value> = match 'try_80: {
                                Ok(
                                    (match parse_with(&rt::text(&[&"a = ", &raw_value]), d.spec) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_80 Err(e),
                                    })
                                    .get("a"),
                                )
                            } {
                                Ok(v) => v,
                                Err(e) => {
                                    why = rt::text(&[
                                        &"good value ",
                                        &raw_value,
                                        &" does not parse: ",
                                        &e.msg,
                                    ]);
                                    break;
                                }
                            };
                            let Some(pv) = &parsed else {
                                why = rt::text(&[
                                    &"good value ",
                                    &raw_value,
                                    &" parsed without key a",
                                ]);
                                break;
                            };
                            put(&tree, &segs, &Some(pv.clone()))
                        } else {
                            None
                        }
                    }
                };
                match edited(&step, &(&ops)[last_op as usize..ops.len()], d.spec) {
                    Err(e) => {
                        match cur_op {
                            EditOp::Del { if_exists, .. } => {
                                if matches!(want, Some(_)) {
                                    why = rt::text(&[
                                        &"refused a valid delete (",
                                        &path,
                                        &"): ",
                                        &rt::shown_text(&e),
                                    ]);
                                    break;
                                }
                                if !*if_exists
                                    && matches!(there, None)
                                    && !matches!(e, EditError::NotFound(_))
                                {
                                    why = rt::text(&[
                                        &"deleting missing ",
                                        &path,
                                        &" gave unexpected error: ",
                                        &rt::shown_text(&e),
                                    ]);
                                    break;
                                }
                            }
                            EditOp::Set { as_string, .. } => {
                                if matches!(want, Some(_)) && !must_conflict {
                                    why = rt::text(&[
                                        &"refused a valid set (",
                                        &path,
                                        &"): ",
                                        &rt::shown_text(&e),
                                    ]);
                                    break;
                                }
                                if !*as_string
                                    && !drawn_val.good
                                    && !matches!(e, EditError::Parse(_))
                                {
                                    why = rt::text(&[
                                        &"setting invalid value at ",
                                        &path,
                                        &" gave unexpected error: ",
                                        &rt::shown_text(&e),
                                    ]);
                                    break;
                                }
                                if (*as_string || drawn_val.good)
                                    && !matches!(e, EditError::Conflict { .. })
                                {
                                    why = rt::text(&[
                                        &"setting conflicting target ",
                                        &path,
                                        &" gave unexpected error: ",
                                        &rt::shown_text(&e),
                                    ]);
                                    break;
                                }
                            }
                        }
                        stop = Some(e);
                    }
                    Ok(text) => {
                        if must_conflict {
                            why = rt::text(&[
                                &"overwrote non-value section or dotted table ",
                                &path,
                                &" instead of failing with Conflict",
                            ]);
                            break;
                        }
                        if matches!(
                            cur_op,
                            EditOp::Del {
                                if_exists: true,
                                ..
                            }
                        ) && matches!(there, None)
                        {
                            if text != step {
                                why = rt::text(&[
                                    &"if_exists delete of missing ",
                                    &path,
                                    &" changed the document",
                                ]);
                                break;
                            }
                            continue;
                        }
                        let got: Value = match parse_with(&text, d.spec) {
                            Ok(v) => v,
                            Err(_) => {
                                why = Str::lit("wrote a document it cannot read");
                                break;
                            }
                        };
                        let Some(w) = &want else {
                            why = rt::text(&[&"made an edit no document allows: ", &path]);
                            break;
                        };
                        let same_val: bool = match cur_op {
                            EditOp::Del { .. } => {
                                canon_along(&got, &norm_segs, &containers)
                                    == canon_along(w, &norm_segs, &containers)
                            }
                            EditOp::Set { .. } => canon(&got) == canon(w),
                        };
                        if !same_val {
                            why = rt::text(&[&"wrong value after ", &path]);
                            break;
                        }
                        match cur_op {
                            EditOp::Set {
                                raw_value,
                                as_string: false,
                                ..
                            } => {
                                if !text.contains(&**raw_value) {
                                    why = rt::text(&[&"spelled ", &raw_value, &" another way"]);
                                    break;
                                }
                            }
                            _ => {}
                        }
                        let (had_lf, had_crlf): (bool, bool) = line_ends(&step);
                        let (got_lf, got_crlf): (bool, bool) = line_ends(&text);
                        let (raw_lf, raw_crlf): (bool, bool) = match cur_op {
                            EditOp::Set {
                                raw_value,
                                as_string: false,
                                ..
                            } => line_ends(raw_value),
                            _ => (false, false),
                        };
                        if (had_lf || had_crlf)
                            && ((got_lf && !had_lf && !raw_lf)
                                || (got_crlf && !had_crlf && !raw_crlf))
                        {
                            why = Str::lit("ended a line another way");
                            break;
                        }
                        let mut next_containers: Vec<Container> =
                            update_containers(&containers, &norm_segs, cur_op, &got);
                        let (mut next_live, dropped_notes) =
                            update_notes(&live, &norm_segs, cur_op);
                        let mut first_miss: u64 = norm_segs.len() as u64;
                        match cur_op {
                            EditOp::Set { as_string, .. } => {
                                if matches!(there, None) && norm_segs.len() > 1 {
                                    first_miss = ('find_81: {
                                        for pi in 1..norm_segs.len() as u64 {
                                            if matches!(
                                                walk(&tree, &norm_segs[..pi as usize]),
                                                None
                                            ) {
                                                break 'find_81 pi;
                                            }
                                        }
                                        norm_segs.len() as u64
                                    });
                                    record_set_ancestors(
                                        &mut next_containers,
                                        &containers,
                                        &norm_segs,
                                        first_miss,
                                    );
                                }
                                if !*as_string {
                                    for c in drawn_val.containers.iter() {
                                        set_container(
                                            &mut next_containers,
                                            join_segs(&norm_segs, &c.path),
                                            c.kind,
                                        );
                                    }
                                    for vn in drawn_val.notes.iter() {
                                        next_live.push_grown(Note {
                                            text: vn.text.clone(),
                                            owner: join_segs(&norm_segs, &vn.owner),
                                            kind: vn.kind,
                                        });
                                    }
                                }
                                if matches!(there, None) {
                                    match edited(
                                        &text,
                                        &[EditOp::Del {
                                            path: path.clone(),
                                            if_exists: false,
                                        }],
                                        d.spec,
                                    ) {
                                        Err(e) => {
                                            why = rt::text(&[
                                                &"deleting inserted ",
                                                &path,
                                                &" failed: ",
                                                &rt::shown_text(&e),
                                            ]);
                                            break;
                                        }
                                        Ok(back) => {
                                            let back_val: Value = match parse_with(&back, d.spec) {
                                                Ok(v) => v,
                                                Err(_) => {
                                                    why = rt::text(&[
                                                        &"deleting inserted ",
                                                        &path,
                                                        &" wrote a document it cannot read",
                                                    ]);
                                                    break;
                                                }
                                            };
                                            // Round-trip allowance only: deleting a newly inserted key keeps an explicit `[table]` header.
                                            let mut rt_containers: Vec<Container> =
                                                clone_containers(&next_containers);
                                            for pi in first_miss..norm_segs.len() as u64 {
                                                set_container(
                                                    &mut rt_containers,
                                                    clone_segs(&norm_segs[..pi as usize]),
                                                    ContainerKind::Implied,
                                                );
                                            }
                                            if canon_along(&back_val, &norm_segs, &rt_containers)
                                                != canon_along(&tree, &norm_segs, &rt_containers)
                                            {
                                                why = rt::text(&[
                                                    &"deleting ",
                                                    &path,
                                                    &" again leaves another value",
                                                ]);
                                                break;
                                            }
                                            let back_miss: Str = lost(&live, &back);
                                            if back_miss != "" {
                                                why = back_miss;
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                            EditOp::Del { .. } => {}
                        }
                        let miss: Str = lost(&next_live, &text);
                        if miss != "" {
                            why = miss;
                            break;
                        }
                        for dn in dropped_notes.iter() {
                            if text.contains(&**dn) {
                                why = rt::text(&[&"kept dropped comment ", &dn]);
                                break;
                            }
                        }
                        if why != "" {
                            break;
                        }
                        live = drop_newly_header_adjacent(&next_live, &step, &text);
                        containers = next_containers;
                        tree = got;
                        step = text;
                    }
                }
            }
            let batch: Result<Str, EditError> = edited(&d.text, &ops, d.spec);
            let same: bool = match &batch {
                Ok(text) => matches!(stop, None) && *text == step,
                Err(e) => matches!(&stop, Some(s) if s == e),
            };
            if why == "" && !same {
                why = Str::lit("a batch differs from its edits in turn");
            }
            if why != "" {
                let op_list: Str = rt::text::join(
                    &ops.iter()
                        .map(|o| match o {
                            EditOp::Del { path, .. } => rt::text(&[&"del ", &path]),
                            EditOp::Set {
                                path, raw_value, ..
                            } => rt::text(&[&"set ", &path, &" ", &raw_value]),
                        })
                        .collect::<Vec<_>>(),
                    ", ",
                );
                let batch_text: Str = match &batch {
                    Ok(text) => rt::owned(&text),
                    Err(e) => rt::shown_text(e),
                };
                assert!(
                    false,
                    "{}",
                    rt::text(&[
                        &"seed=",
                        &seed,
                        &" trial=",
                        &trial,
                        &": ",
                        &why,
                        &"\nops: ",
                        &op_list,
                        &"\ntext:\n",
                        &d.text,
                        &"\nstep:\n",
                        &step,
                        &"\nbatch:\n",
                        &batch_text
                    ])
                );
                return Ok(());
            }
            accepted += 1;
        }
        assert!(
            accepted >= 50,
            "{}",
            rt::text(&[&"too few valid drafts for edits rule: ", &accepted])
        );
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

/// The path of every scalar in `v`, each after `at`.
pub(crate) fn leaves(v: &Value, at: &str, out: &mut Vec<Str>) {
    match v {
        Value::Table(entries) => {
            for i in 0..entries.len() as u64 {
                let key: Str = if is_valid_bare_key(&entries[i as usize].key) {
                    entries[i as usize].key.clone()
                } else {
                    format_toml_string(&entries[i as usize].key)
                };
                leaves(
                    &entries[i as usize].value,
                    &(if at == "" {
                        key
                    } else {
                        rt::text(&[&at, &".", &key])
                    }),
                    out,
                );
            }
        }
        Value::Array(items) => {
            for i in 0..items.len() as u64 {
                leaves(&items[i as usize], &rt::text(&[&at, &"[", &i, &"]"]), out);
            }
        }
        _ => out.push_grown(rt::owned(&at)),
    }
}

#[test]
fn many_values_set_at_once_come_out_as_if_set_one_at_a_time() {
    fn run(seed: u64) -> TestResult {
        let mut t: Tape = Tape::fresh_biased(seed);
        let mut accepted: u64 = 0;
        for trial in 0u64..40 {
            let d: Draft = drawn(&mut t, Style::Plain);
            if !d.want.ok {
                continue;
            }
            let tree: Value = match parse_with(&d.text, d.spec) {
                Ok(v) => v,
                Err(e) => {
                    assert!(
                        false,
                        "{}",
                        rt::text(&[
                            &"seed=",
                            &seed,
                            &" trial=",
                            &trial,
                            &": model-valid draft refused: ",
                            &e.msg,
                            &"\ntext:\n",
                            &d.text
                        ])
                    );
                    return Ok(());
                }
            };
            let mut paths: Vec<Str> = Vec::new();
            leaves(&tree, "", &mut paths);
            if paths.len() < 2 {
                continue;
            }
            let from: u64 = t.pick(paths.len() as u64);
            let count: u64 = (2 + t.pick(99)).min(paths.len() as u64);
            let mut ops: Vec<EditOp> = Vec::new();
            let mut step: Str = d.text.clone();
            for i in 0..count {
                let path: Str = paths[((from + i) % paths.len() as u64) as usize].clone();
                let raw: Str = one(
                    &mut t,
                    &[
                        Str::lit("7"),
                        Str::lit("-0.5"),
                        Str::lit("true"),
                        Str::lit("\"x\""),
                        Str::lit("0x1F"),
                        Str::lit("1_000"),
                    ],
                );
                let last_op: u64 = ops.len() as u64;
                ops.push_grown(EditOp::Set {
                    path,
                    raw_value: raw,
                    as_string: false,
                });
                match edited(&step, &(&ops)[last_op as usize..ops.len()], d.spec) {
                    Ok(next) => {
                        step = next;
                    }
                    Err(e) => {
                        assert!(
                            false,
                            "{}",
                            rt::text(&[
                                &"seed=",
                                &seed,
                                &" trial=",
                                &trial,
                                &": step edit ",
                                &i,
                                &" refused: ",
                                &rt::shown_text(&e),
                                &"\ntext:\n",
                                &d.text
                            ])
                        );
                        return Ok(());
                    }
                }
            }
            match edited(&d.text, &ops, d.spec) {
                Ok(batch) => {
                    if batch != step {
                        assert!(
                            false,
                            "{}",
                            rt::text(&[
                                &"seed=",
                                &seed,
                                &" trial=",
                                &trial,
                                &": batch differs from step edits\ntext:\n",
                                &d.text,
                                &"\nstep:\n",
                                &step,
                                &"\nbatch:\n",
                                &batch
                            ])
                        );
                        return Ok(());
                    }
                }
                Err(e) => {
                    assert!(
                        false,
                        "{}",
                        rt::text(&[
                            &"seed=",
                            &seed,
                            &" trial=",
                            &trial,
                            &": batch refused: ",
                            &rt::shown_text(&e),
                            &"\ntext:\n",
                            &d.text
                        ])
                    );
                    return Ok(());
                }
            }
            accepted += 1;
        }
        assert!(
            accepted >= 10,
            "{}",
            rt::text(&[&"too few multi-op batches for batches rule: ", &accepted])
        );
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

/// A document, a change to it, and the document after. `-path` deletes and `path = value` sets.
pub(crate) const EDITS: [(&str, &str, &str); 36] = [
    ("a = [1, 2, 3]\n", "-a[0]", "a = [2, 3]\n"),
    ("a = [1, 2, 3]\n", "-a[1]", "a = [1, 3]\n"),
    ("a = [1, 2, 3]\n", "-a[-1]", "a = [1, 2]\n"),
    ("a = [1]\n", "-a[0]", "a = []\n"),
    ("a = []\nb = 1\n", "-a", "b = 1\n"),
    (
        "t = { a = 1, b = 2, c = 3 }\n",
        "-t.a",
        "t = { b = 2, c = 3 }\n",
    ),
    (
        "t = { a = 1, b = 2, c = 3 }\n",
        "-t.b",
        "t = { a = 1, c = 3 }\n",
    ),
    (
        "t = { a = 1, b = 2, c = 3 }\n",
        "-t.c",
        "t = { a = 1, b = 2 }\n",
    ),
    ("t = { a = 1 }\n", "-t.a", "t = {}\n"),
    (
        "t = { a.b = 1, a.c = 2, d = 3 }\n",
        "-t.a",
        "t = { d = 3 }\n",
    ),
    (
        "a = [\n  1, # one\n  # next\n  2, # two\n  3, # three\n]\n",
        "-a[1]",
        "a = [\n  1, # one\n  # next\n  3, # three\n]\n",
    ),
    (
        "a = [\n  1, # one\n  2,\n  # last\n  3]\n",
        "-a[2]",
        "a = [\n  1, # one\n  2,\n  # last\n]\n",
    ),
    (
        "a = [1,\n  # next\n  2,\n  3, # three\n]\n",
        "-a[1]",
        "a = [1,\n  # next\n  3, # three\n]\n",
    ),
    (
        "t = {\n  a = 1, # one\n  # next\n  b = 2, # two\n  c = 3 }\n",
        "-t.b",
        "t = {\n  a = 1, # one\n  # next\n  c = 3 }\n",
    ),
    (
        "# note\na = 1 # one\nb = 2 # two\n",
        "-a",
        "# note\nb = 2 # two\n",
    ),
    (
        "[s]\nd.a = 1 # one\nd.b = 2\nc = 3 # three\n",
        "-s.d",
        "[s]\nc = 3 # three\n",
    ),
    (
        "a = 1\n\n# gone\n[s]\nb = 2\n[s.t]\nc = 3\n\n# stays\n[u]\n",
        "-s",
        "a = 1\n\n# stays\n[u]\n",
    ),
    (
        "[[w]]\na = 1 # one\n[w.t]\nb = 2\n\n# second\n[[w]]\na = 3 # three\n",
        "-w[0]",
        "# second\n[[w]]\na = 3 # three\n",
    ),
    ("a = 1\n\nb = 2\n\nc = 3\n", "-b", "a = 1\n\nc = 3\n"),
    ("[s]\na = 1\n", "-s.a", "[s]\n"),
    (
        "[s]\r\na = 1 # one\r\n",
        "s.b = 2",
        "[s]\r\na = 1 # one\r\nb = 2\r\n",
    ),
    (
        "[s]\r\na = 1 # one\r\n",
        "t.b = 2",
        "[s]\r\na = 1 # one\r\n\r\n[t]\r\nb = 2\r\n",
    ),
    ("[s]\n  a = 1", "s.b = 2", "[s]\n  a = 1\n  b = 2\n"),
    ("# note", "a = 1", "# note\na = 1\n"),
    ("", "a.b.c = 1", "[a.b]\nc = 1\n"),
    ("a.b = 1\n", "a.c = 2", "a.b = 1\na.c = 2\n"),
    ("[a.b]\nc = 1\n", "a.d = 2", "[a.b]\nc = 1\n\n[a]\nd = 2\n"),
    ("t = {}\n", "t.a = 1", "t = { a = 1 }\n"),
    ("t = { a = 1 }\n", "t.b = 2", "t = { a = 1, b = 2 }\n"),
    (
        "t = {\n  a = 1, # one\n}\n",
        "t.b = 2",
        "t = {\n  a = 1, # one\n  b = 2,\n}\n",
    ),
    (
        "[[w]]\na = 1\n",
        "w[0].t.b = 2",
        "[[w]]\na = 1\n\n[w.t]\nb = 2\n",
    ),
    ("a = 1 # one\n", "a =  2 ", "a = 2 # one\n"),
    ("a = [1]\n", "a = 7", "a = 7\n"),
    ("a = { x = 1 }\n", "a = 7", "a = 7\n"),
    ("a = 1\r\nb = 2\r\n", "-a", "b = 2\r\n"),
    ("a = 1\r\nb = 2\r\n", "a = 9", "a = 9\r\nb = 2\r\n"),
];

#[test]
fn an_edit_leaves_the_text_around_it_as_it_was() {
    rt::testing::check(|| {
        for (before, change, after) in EDITS.iter() {
            let gone: Str = rt::text::strip_prefix(change, "-").unwrap_or_default();
            let got: Str = if gone != "" {
                delete_path(before, &gone)?
            } else {
                let (path, raw) = split_assignment_with(change, Spec::V1_1)?;
                set_value(before, &path, &raw)?
            };
            assert_eq!(
                &*rt::text(&[&change, &": ", &got]),
                &*rt::text(&[&change, &": ", &after])
            );
        }
        assert!(
            edited(
                "a = []\nb = 1\n",
                &[EditOp::Del {
                    path: Str::lit("a[0]"),
                    if_exists: true
                }],
                Spec::V1_1
            ) == Ok(Str::lit("a = []\nb = 1\n"))
        );
        assert!(
            edited(
                "a = 1 # drop\nb = 2\n",
                &[EditOp::Del {
                    path: Str::lit("a"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("b = 2\n"))
        );
        assert!(
            edited(
                "a.b = 1\n",
                &[EditOp::Del {
                    path: Str::lit("a.b"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(Str::new())
        );
        assert!(
            edited(
                "",
                &[EditOp::Set {
                    path: Str::lit("a"),
                    raw_value: Str::lit("7"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("a = 7\n"))
        );
        assert!(
            edited(
                "a = 7\n",
                &[EditOp::Set {
                    path: Str::lit("a"),
                    raw_value: Str::lit("0"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("a = 0\n"))
        );
        assert!(
            edited(
                "",
                &[EditOp::Set {
                    path: Str::lit("a.b"),
                    raw_value: Str::lit("1"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("[a]\nb = 1\n"))
        );
        assert!(
            edited(
                "[a]\nb = 1\n",
                &[EditOp::Del {
                    path: Str::lit("a.b"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("[a]\n"))
        );
        assert!(
            edited(
                "[a.b]\n",
                &[EditOp::Set {
                    path: Str::lit("a.c-1.x"),
                    raw_value: Str::lit("1"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("[a.b]\n\n[a.c-1]\nx = 1\n"))
        );
        assert!(
            edited(
                "[a.b]\n\n[a.c-1]\nx = 1\n",
                &[EditOp::Del {
                    path: Str::lit("a.c-1.x"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("[a.b]\n\n[a.c-1]\n"))
        );
        assert!(
            edited(
                "[a.b]\nc = 1\n\n[a]\nd = 2\n",
                &[EditOp::Del {
                    path: Str::lit("a.d"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("[a.b]\nc = 1\n\n[a]\n"))
        );
        assert!(
            edited(
                "a.b = 1\n",
                &[EditOp::Set {
                    path: Str::lit("a.c.x"),
                    raw_value: Str::lit("1"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("a.b = 1\na.c.x = 1\n"))
        );
        assert!(
            edited(
                "a.b = 1\na.c.x = 1\n",
                &[EditOp::Del {
                    path: Str::lit("a.c.x"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("a.b = 1\n"))
        );
        assert!(
            edited(
                "a.b = 1\n",
                &[
                    EditOp::Del {
                        path: Str::lit("a.b"),
                        if_exists: false
                    },
                    EditOp::Set {
                        path: Str::lit("a"),
                        raw_value: Str::lit("7"),
                        as_string: false
                    },
                    EditOp::Set {
                        path: Str::lit("a"),
                        raw_value: Str::lit("0"),
                        as_string: false
                    }
                ],
                Spec::V1_1
            ) == Ok(Str::lit("a = 0\n"))
        );
        let c_imp: Vec<Container> = vec![Container {
            path: vec![PathSeg::Key(Str::lit("a"))],
            kind: ContainerKind::Implied,
        }];
        let c_dot: Vec<Container> = vec![Container {
            path: vec![PathSeg::Key(Str::lit("a"))],
            kind: ContainerKind::Dotted,
        }];
        assert!(soft_empty_matches(
            &c_imp,
            &[PathSeg::Key(Str::lit("a"))],
            "{}"
        ));
        assert!(!soft_empty_matches(
            &c_imp,
            &[PathSeg::Key(Str::lit("a"))],
            "[]"
        ));
        assert!(soft_empty_matches(
            &c_dot,
            &[PathSeg::Key(Str::lit("a"))],
            "{}"
        ));
        assert!(!soft_empty_matches(
            &c_dot,
            &[PathSeg::Key(Str::lit("a"))],
            "[]"
        ));
        assert!(!soft_empty_matches(
            &[Container {
                path: vec![PathSeg::Key(Str::lit("a"))],
                kind: ContainerKind::Items
            }],
            &[PathSeg::Key(Str::lit("a"))],
            "{}"
        ));
        assert!(soft_empty_matches(
            &[Container {
                path: vec![PathSeg::Key(Str::lit("a"))],
                kind: ContainerKind::Items
            }],
            &[PathSeg::Key(Str::lit("a"))],
            "[]"
        ));
        let st_note: Vec<Note> = vec![Note {
            text: Str::lit("# n0;"),
            owner: vec![PathSeg::Key(Str::lit("b"))],
            kind: NoteKind::Standalone,
        }];
        assert_eq!(
            drop_newly_header_adjacent(&st_note, "# n0;\n[b]\na = 1\n", "# n0;\n[b]\na = 2\n").len()
                as u64,
            1
        );
        assert!(
            drop_newly_header_adjacent(&st_note, "# n0;\na = 0\n[b]\n", "# n0;\n[b]\n").is_empty()
        );
        let mut r_imp: Vec<Container> = clone_containers(&c_imp);
        record_set_ancestors(
            &mut r_imp,
            &c_imp,
            &[
                PathSeg::Key(Str::lit("a")),
                PathSeg::Key(Str::lit("c-1")),
                PathSeg::Key(Str::lit("x")),
            ],
            2,
        );
        assert!(matches!(
            container_kind(
                &r_imp,
                &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("c-1"))]
            ),
            Some(ContainerKind::Header)
        ));
        record_set_ancestors(
            &mut r_imp,
            &c_imp,
            &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("d"))],
            2,
        );
        assert!(matches!(
            container_kind(&r_imp, &[PathSeg::Key(Str::lit("a"))]),
            Some(ContainerKind::Header)
        ));
        let mut r_dot: Vec<Container> = clone_containers(&c_dot);
        record_set_ancestors(
            &mut r_dot,
            &c_dot,
            &[
                PathSeg::Key(Str::lit("a")),
                PathSeg::Key(Str::lit("c")),
                PathSeg::Key(Str::lit("x")),
            ],
            2,
        );
        assert!(matches!(
            container_kind(
                &r_dot,
                &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("c"))]
            ),
            Some(ContainerKind::Dotted)
        ));
        // Implied table under a dotted ancestor still inserts dotted in the enclosing section.
        let mixed_doc: Str = Str::lit("a.b = 1\n[a.c-1.b]\n");
        let mixed_set: Str = Str::lit("a.b = 1\na.c-1.a.b = 1\n[a.c-1.b]\n");
        assert!(
            edited(
                &mixed_doc,
                &[EditOp::Set {
                    path: Str::lit("a.c-1.a.b"),
                    raw_value: Str::lit("1"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(mixed_set.clone())
        );
        assert!(
            edited(
                &mixed_set,
                &[EditOp::Del {
                    path: Str::lit("a.c-1.a.b"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(mixed_doc.clone())
        );
        assert!(
            edited(
                &mixed_doc,
                &[EditOp::Set {
                    path: Str::lit("a.c-1.x"),
                    raw_value: Str::lit("1"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("a.b = 1\na.c-1.x = 1\n[a.c-1.b]\n"))
        );
        let c_mix: Vec<Container> = vec![
            Container {
                path: vec![PathSeg::Key(Str::lit("a"))],
                kind: ContainerKind::Dotted,
            },
            Container {
                path: vec![PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("c-1"))],
                kind: ContainerKind::Implied,
            },
            Container {
                path: vec![
                    PathSeg::Key(Str::lit("a")),
                    PathSeg::Key(Str::lit("c-1")),
                    PathSeg::Key(Str::lit("b")),
                ],
                kind: ContainerKind::Header,
            },
        ];
        let mut r_mix: Vec<Container> = clone_containers(&c_mix);
        record_set_ancestors(
            &mut r_mix,
            &c_mix,
            &[
                PathSeg::Key(Str::lit("a")),
                PathSeg::Key(Str::lit("c-1")),
                PathSeg::Key(Str::lit("a")),
                PathSeg::Key(Str::lit("b")),
            ],
            3,
        );
        assert!(matches!(
            container_kind(
                &r_mix,
                &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("c-1"))]
            ),
            Some(ContainerKind::Dotted)
        ));
        assert!(matches!(
            container_kind(
                &r_mix,
                &[
                    PathSeg::Key(Str::lit("a")),
                    PathSeg::Key(Str::lit("c-1")),
                    PathSeg::Key(Str::lit("a"))
                ]
            ),
            Some(ContainerKind::Dotted)
        ));
        let mut r_mix_dir: Vec<Container> = clone_containers(&c_mix);
        record_set_ancestors(
            &mut r_mix_dir,
            &c_mix,
            &[
                PathSeg::Key(Str::lit("a")),
                PathSeg::Key(Str::lit("c-1")),
                PathSeg::Key(Str::lit("x")),
            ],
            3,
        );
        assert!(matches!(
            container_kind(
                &r_mix_dir,
                &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("c-1"))]
            ),
            Some(ContainerKind::Dotted)
        ));
        // Deleting the last dotted root entry demotes a surviving dotted ancestor back to .Implied.
        assert!(
            edited(
                "a.b = 1\n[a.a]\n",
                &[EditOp::Del {
                    path: Str::lit("a.b"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("[a.a]\n"))
        );
        assert!(
            edited(
                "[a.a]\n",
                &[EditOp::Set {
                    path: Str::lit("a.b.a"),
                    raw_value: Str::lit("1"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("[a.a]\n\n[a.b]\na = 1\n"))
        );
        assert!(
            edited(
                "[a.a]\n\n[a.b]\na = 1\n",
                &[EditOp::Del {
                    path: Str::lit("a.b.a"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("[a.a]\n\n[a.b]\n"))
        );
        let c_dem: Vec<Container> = vec![
            Container {
                path: vec![PathSeg::Key(Str::lit("a"))],
                kind: ContainerKind::Dotted,
            },
            Container {
                path: vec![PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("a"))],
                kind: ContainerKind::Header,
            },
        ];
        let after_aa: Value = parse_with("[a.a]\n", Spec::V1_1)?;
        let demoted: Vec<Container> = update_containers(
            &c_dem,
            &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("b"))],
            &EditOp::Del {
                path: Str::lit("a.b"),
                if_exists: false,
            },
            &after_aa,
        );
        assert!(matches!(
            container_kind(&demoted, &[PathSeg::Key(Str::lit("a"))]),
            Some(ContainerKind::Implied)
        ));
        let mut r_dem: Vec<Container> = clone_containers(&demoted);
        record_set_ancestors(
            &mut r_dem,
            &demoted,
            &[
                PathSeg::Key(Str::lit("a")),
                PathSeg::Key(Str::lit("b")),
                PathSeg::Key(Str::lit("a")),
            ],
            2,
        );
        assert!(matches!(
            container_kind(
                &r_dem,
                &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("b"))]
            ),
            Some(ContainerKind::Header)
        ));
        // Dotted insertion inside an inline table keeps the inline table replaceable and marks new intermediates .Dotted.
        let inl_doc: Str = Str::lit("a = {}\n");
        let inl_set: Str = Str::lit("a = { b.c = 1 }\n");
        assert!(
            edited(
                &inl_doc,
                &[EditOp::Set {
                    path: Str::lit("a.b.c"),
                    raw_value: Str::lit("1"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(inl_set.clone())
        );
        assert!(
            edited(
                &inl_set,
                &[EditOp::Del {
                    path: Str::lit("a.b.c"),
                    if_exists: false
                }],
                Spec::V1_1
            ) == Ok(inl_doc.clone())
        );
        assert!(matches!(
            edited(
                &inl_set,
                &[EditOp::Set {
                    path: Str::lit("a.b"),
                    raw_value: Str::lit("7"),
                    as_string: false
                }],
                Spec::V1_1
            ),
            Err(EditError::Conflict { .. })
        ));
        assert!(
            edited(
                &inl_set,
                &[EditOp::Set {
                    path: Str::lit("a"),
                    raw_value: Str::lit("7"),
                    as_string: false
                }],
                Spec::V1_1
            ) == Ok(Str::lit("a = 7\n"))
        );
        let mut r_inl: Vec<Container> = Vec::new();
        record_set_ancestors(
            &mut r_inl,
            &[],
            &[
                PathSeg::Key(Str::lit("a")),
                PathSeg::Key(Str::lit("b")),
                PathSeg::Key(Str::lit("c")),
            ],
            2,
        );
        assert!(matches!(
            container_kind(&r_inl, &[PathSeg::Key(Str::lit("a"))]),
            None
        ));
        assert!(matches!(
            container_kind(
                &r_inl,
                &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("b"))]
            ),
            Some(ContainerKind::Dotted)
        ));
        assert!(soft_empty_matches(
            &r_inl,
            &[PathSeg::Key(Str::lit("a")), PathSeg::Key(Str::lit("b"))],
            "{}"
        ));
        let after_inl: Value = parse_with(&inl_doc, Spec::V1_1)?;
        assert!(
            update_containers(
                &r_inl,
                &[
                    PathSeg::Key(Str::lit("a")),
                    PathSeg::Key(Str::lit("b")),
                    PathSeg::Key(Str::lit("c"))
                ],
                &EditOp::Del {
                    path: Str::lit("a.b.c"),
                    if_exists: false
                },
                &after_inl
            )
            .is_empty()
        );
        for (doc, path) in [
            (Str::lit("[a]\nx = 1\n"), Str::lit("a")),
            (Str::lit("a.b = 1\n"), Str::lit("a")),
            (Str::lit("[[a]]\nx = 1\n"), Str::lit("a[0]")),
        ]
        .iter()
        {
            let res: Result<Str, EditError> = edited(
                doc,
                &[EditOp::Set {
                    path: rt::owned(&path),
                    raw_value: Str::lit("7"),
                    as_string: false,
                }],
                Spec::V1_1,
            );
            assert!(
                matches!(res, Err(EditError::Conflict { .. })),
                "{}",
                rt::text(&[&"expected Conflict setting ", &path, &" on ", &doc])
            );
        }
        Ok(())
    });
}

pub(crate) fn key_segs_ordered(prev: &[KeySegment], next: &[KeySegment]) -> bool {
    let min_len: u64 = if prev.len() < next.len() {
        prev.len() as u64
    } else {
        next.len() as u64
    };
    for i in 0..min_len {
        if prev[i as usize].name != next[i as usize].name {
            return &*prev[i as usize].name < &*next[i as usize].name;
        }
    }
    prev.len() <= next.len()
}

pub(crate) fn section_addr_ordered(prev: &[AddrPart], next: &[AddrPart]) -> bool {
    let min_len: u64 = if prev.len() < next.len() {
        prev.len() as u64
    } else {
        next.len() as u64
    };
    for i in 0..min_len {
        if prev[i as usize].key != next[i as usize].key {
            return &*prev[i as usize].key < &*next[i as usize].key;
        }
        let pi: u64 = prev[i as usize].aot_index.unwrap_or(0);
        let ni: u64 = next[i as usize].aot_index.unwrap_or(0);
        if pi != ni {
            return pi < ni;
        }
    }
    prev.len() <= next.len()
}

pub(crate) fn value_keys_sorted(val: &CstValue) -> bool {
    match val {
        CstValue::Scalar(_) => true,
        CstValue::Array(arr) => {
            for item in arr.items.iter() {
                if !value_keys_sorted(&item.value) {
                    return false;
                }
            }
            true
        }
        CstValue::InlineTable(table) => {
            for i in 0..table.entries.len() as u64 {
                if i > 0
                    && !key_segs_ordered(
                        &table.entries[(i - 1) as usize].keys,
                        &table.entries[i as usize].keys,
                    )
                {
                    return false;
                }
                if !value_keys_sorted(&table.entries[i as usize].value) {
                    return false;
                }
            }
            true
        }
    }
}

pub(crate) fn cst_order_error(text: &str, spec: Spec) -> Str {
    let doc: CstDoc = match parse_cst_bytes_with(text.as_bytes(), spec) {
        Ok(v) => v,
        Err(Error { .. }) => return Str::lit("invalid toml"),
    };
    for si in 0..doc.sections.len() as u64 {
        if si > 1
            && !section_addr_ordered(
                &doc.sections[(si - 1) as usize].addr,
                &doc.sections[si as usize].addr,
            )
        {
            return Str::lit("sections out of order");
        }
        let mut prev_entry: Option<u64> = None;
        let items = &doc.sections[si as usize].items;
        for ii in 0..items.len() as u64 {
            let Item::Entry(entry) = &items[ii as usize] else {
                continue;
            };
            if let Some(pi) = prev_entry {
                if let Item::Entry(prev) = &items[pi as usize]
                    && !key_segs_ordered(&prev.keys, &entry.keys)
                {
                    return Str::lit("keys out of order");
                }
            }
            if !value_keys_sorted(&entry.value) {
                return Str::lit("inline table keys out of order");
            }
            prev_entry = Some(ii);
        }
    }
    Str::new()
}

/// The rule of layout that formatted `text` breaks, or "".
pub(crate) fn untidy(text: &str, order: KeyOrder, spec: Spec) -> Str {
    let mut blank: bool = true;
    let mut ml_quote: u8 = 0;
    let rows: Vec<Str> = rt::text::split(text, "\n");
    let row_count: u64 = if text == "" {
        0
    } else if text.ends_with("\n") {
        rows.len() as u64 - 1
    } else {
        rows.len() as u64
    };
    for i in 0..row_count {
        let row: Str = rows[i as usize].clone();
        let started_in_ml: bool = ml_quote != 0;
        if !started_in_ml {
            if row == "" && blank {
                return Str::lit("two blank lines");
            }
            blank = row == "";
        } else {
            blank = false;
        }
        let b = row.as_bytes();
        let mut j: u64 = 0;
        let mut in_dq: bool = false;
        let mut in_sq: bool = false;
        while j < b.len() as u64 {
            let c: u8 = b[j as usize];
            if ml_quote != 0 {
                if ml_quote == b'"' && c == b'\\' && j + 1 < b.len() as u64 {
                    j += 2;
                    continue;
                }
                if c == ml_quote
                    && j + 2 < b.len() as u64
                    && b[(j + 1) as usize] == ml_quote
                    && b[(j + 2) as usize] == ml_quote
                {
                    while j + 3 < b.len() as u64 && b[(j + 3) as usize] == ml_quote {
                        j += 1;
                    }
                    ml_quote = 0;
                    j += 3;
                    continue;
                }
            } else if in_dq {
                if c == b'\\' && j + 1 < b.len() as u64 {
                    j += 2;
                    continue;
                }
                if c == b'"' {
                    in_dq = false;
                }
            } else if in_sq {
                if c == b'\'' {
                    in_sq = false;
                }
            } else if c == b'#' {
                break;
            } else if (c == b'"' || c == b'\'')
                && j + 2 < b.len() as u64
                && b[(j + 1) as usize] == c
                && b[(j + 2) as usize] == c
            {
                ml_quote = c;
                j += 3;
                continue;
            } else if c == b'"' {
                in_dq = true;
            } else if c == b'\'' {
                in_sq = true;
            }
            j += 1;
        }
        if ml_quote == 0 && (row.ends_with(" ") || row.ends_with("\t") || row.ends_with("\r")) {
            return Str::lit("space at the end of a line");
        }
    }
    if text != "" && (blank || !text.ends_with("\n")) {
        return Str::lit("does not end with one line end");
    }
    if matches!(order, KeyOrder::Sorted) {
        cst_order_error(text, spec)
    } else {
        Str::new()
    }
}

#[test]
fn formatting_keeps_the_value_and_every_comment_is_tidy_and_formatting_again_changes_nothing() {
    fn run(seed: u64) -> TestResult {
        let mut t: Tape = Tape::fresh_biased(seed);
        let mut failure: Str = Str::new();
        for trial in 0u64..200 {
            let d: Draft = draft(&mut t);
            let opts = FmtOptions {
                indent: t.pick(9),
                sort_keys: t.bool(),
                spec: d.spec,
            };
            let first: Str = format_with(&d.text, opts).unwrap_or_else(|_| Str::lit("refused"));
            let again: Str =
                format_with(&first, opts).unwrap_or_else(|_| Str::lit("refused twice"));
            let why: Str = if !d.want.ok {
                if first == "refused" {
                    Str::new()
                } else {
                    Str::lit("formatted a bad document")
                }
            } else {
                let before: Value =
                    parse_with(&d.text, d.spec).unwrap_or_else(|_| Value::Bool(false));
                let after: Value = parse_with(&first, d.spec).unwrap_or_else(|_| Value::Bool(true));
                let miss: Str = lost(&d.notes, &first);
                if first == "refused" {
                    Str::lit("refused a good document")
                } else if canon(&before) != canon(&after) {
                    Str::lit("changed the value")
                } else if !opts.sort_keys && encode_json(&before, true) != encode_json(&after, true)
                {
                    Str::lit("changed the order")
                } else if first != again {
                    Str::lit("not the same twice")
                } else if miss != "" {
                    miss
                } else {
                    untidy(
                        &first,
                        if opts.sort_keys {
                            KeyOrder::Sorted
                        } else {
                            KeyOrder::Keep
                        },
                        d.spec,
                    )
                }
            };
            if why != "" {
                failure = rt::text(&[
                    &"seed=",
                    &seed,
                    &" trial=",
                    &trial,
                    &": ",
                    &why,
                    &"\ntext:\n",
                    &d.text,
                    &"\nfirst:\n",
                    &first,
                    &"\nagain:\n",
                    &again,
                ]);
                break;
            }
        }
        assert!(failure == "", "{}", failure);
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

/// How far to indent, whether to sort, a document, and the document formatted.
pub(crate) const LAYOUTS: [(u64, bool, &str, &str); 12] = [
    (2, false, " \n\t\n", ""),
    (
        2,
        false,
        "# one  \r\n\r\n\r\n# two\r\n\r\n",
        "# one\n\n# two\n",
    ),
    (
        2,
        false,
        "\n a=1   # one \n\n\n\nb . 'c' =   [1,2,]\n# about s\n [ s . t ]  # s\n\n  d='x'\n",
        "a = 1 # one\n\nb.'c' = [1, 2]\n\n# about s\n[s.t] # s\nd = 'x'\n",
    ),
    (
        2,
        false,
        "a = [\n # first\n1 , # one\n\n\n 2\n# last\n]\n",
        "a = [\n  # first\n  1, # one\n\n  2,\n  # last\n]\n",
    ),
    (
        2,
        false,
        "t = {\n # first\na=1 , # one\n b=2\n}\n",
        "t = {\n  # first\n  a = 1, # one\n  b = 2,\n}\n",
    ),
    (
        4,
        false,
        "a = [\n1,\n[\n2,\n],\n]\n",
        "a = [\n    1,\n    [\n        2,\n    ],\n]\n",
    ),
    (
        2,
        false,
        "t={a=1,b={c=2}}\ne={}\nl=[ ]\n[[ x . y ]]\n[z]",
        "t = { a = 1, b = { c = 2 } }\ne = {}\nl = []\n\n[[x.y]]\n\n[z]\n",
    ),
    (
        2,
        false,
        "a = \"\\u00e9\"\nb = \"\"\"\n  x  \n\"\"\"\nc = '''\n[no]\n'''\n",
        "a = \"\\u00e9\"\nb = \"\"\"\n  x  \n\"\"\"\nc = '''\n[no]\n'''\n",
    ),
    (
        2,
        true,
        "# top\n\n# about b\nb = { d = 2, c = 1 }\n# about a\na = 1\n",
        "# top\n\n# about a\na = 1\n# about b\nb = { c = 1, d = 2 }\n",
    ),
    (
        2,
        true,
        "[z]\n[[l]]\nb = 1\na = 2\n[l.t]\n[[l]]\n[c]\n",
        "[c]\n\n[[l]]\na = 2\nb = 1\n\n[l.t]\n\n[[l]]\n\n[z]\n",
    ),
    (2, false, "# top\n\n[a]\n", "# top\n\n[a]\n"),
    (2, true, "# note\t\n", "# note\n"),
];

#[test]
fn formatting_lays_a_document_out_one_way() {
    rt::testing::check(|| {
        for (indent, sort_keys, before, after) in LAYOUTS.iter() {
            assert_eq!(
                &*format_with(
                    before,
                    FmtOptions {
                        indent: *indent,
                        sort_keys: *sort_keys,
                        spec: Spec::V1_1
                    }
                )?,
                AsRef::<str>::as_ref(&after)
            );
        }
        // TOML 1.0 has no room for a line end between an inline table's members, only inside their values.
        assert_eq!(
            &*format_with(
                "t = {a = [\n1,\n2\n], b = 3}\n",
                FmtOptions {
                    spec: Spec::V1_0,
                    indent: 2,
                    sort_keys: false
                }
            )?,
            "t = { a = [\n  1,\n  2,\n], b = 3 }\n"
        );
        assert_eq!(
            &*untidy("k1 = {\nk0 = 1,\n}\n", KeyOrder::Sorted, Spec::V1_1),
            ""
        );
        assert_eq!(
            &*untidy("k1 = 1\nk0 = 1\n", KeyOrder::Sorted, Spec::V1_1),
            "keys out of order"
        );
        assert_eq!(
            &*untidy(
                "k1 = 1 # n0; = \"\"\"\nk0 = 0\n",
                KeyOrder::Sorted,
                Spec::V1_1
            ),
            "keys out of order"
        );
        assert_eq!(
            &*untidy(
                "k1 = \"\"\"\nk0 = 0\n\"\"\"\n",
                KeyOrder::Sorted,
                Spec::V1_1
            ),
            ""
        );
        assert_eq!(
            &*untidy("k1 = 1\r\n", KeyOrder::Keep, Spec::V1_1),
            "space at the end of a line"
        );
        assert_eq!(
            &*untidy("b = 1\na = 2\n", KeyOrder::Sorted, Spec::V1_1),
            "keys out of order"
        );
        assert_eq!(&*untidy("a = 1\nb = 2\n", KeyOrder::Sorted, Spec::V1_1), "");
        assert_eq!(
            &*untidy("'b' = 1\na = 2\n", KeyOrder::Sorted, Spec::V1_1),
            "keys out of order"
        );
        assert_eq!(
            &*untidy("\"a-1\" = 1\na.b = 2\n", KeyOrder::Sorted, Spec::V1_1),
            "keys out of order"
        );
        assert_eq!(
            &*untidy("a.b = 1\n\"a-1\" = 2\n", KeyOrder::Sorted, Spec::V1_1),
            ""
        );
        assert_eq!(
            &*untidy(
                "\"\\u00e9\" = 1\n\"\\u0061\" = 2\n",
                KeyOrder::Sorted,
                Spec::V1_1
            ),
            "keys out of order"
        );
        assert_eq!(
            &*untidy("t = { b = 1, a = 2 }\n", KeyOrder::Sorted, Spec::V1_1),
            "inline table keys out of order"
        );
        assert_eq!(
            &*untidy("t = {\nb = 1,\na = 2,\n}\n", KeyOrder::Sorted, Spec::V1_1),
            "inline table keys out of order"
        );
        assert_eq!(
            &*untidy("t = [{ b = 1, a = 2 }]\n", KeyOrder::Sorted, Spec::V1_1),
            "inline table keys out of order"
        );
        assert_eq!(
            &*untidy("t = { a = 1, b = 2 }\n", KeyOrder::Sorted, Spec::V1_1),
            ""
        );
        assert_eq!(
            &*untidy("[z]\na = 1\n\n[a]\nb = 1\n", KeyOrder::Sorted, Spec::V1_1),
            "sections out of order"
        );
        assert_eq!(
            &*untidy(
                "[c]\n\n[[l]]\n\n[l.t]\n\n[[l]]\n\n[z]\n",
                KeyOrder::Sorted,
                Spec::V1_1
            ),
            ""
        );
        Ok(())
    });
}

/// Nested array-of-tables fixture shared by error-free parse checks and path-seek checks.
pub(crate) const NESTED_AOT_DOC: &str = "[[a]]\n[[a.b]]\nx = 1\n[[a.b]]\nx = 2\n[[a.b.c]]\nz = 9\n[[a]]\n[[a.b]]\nx = 3\n[[a.b]]\nx = 4\n";

pub(crate) const NESTED_AOT_JSON: &str =
    "{\"a\":[{\"b\":[{\"x\":1},{\"x\":2,\"c\":[{\"z\":9}]}]},{\"b\":[{\"x\":3},{\"x\":4}]}]}";

/// Small documents, and what reading each gives: its value, or where its mistake is and what it is.
pub(crate) const SMALL: [(&str, &str); 65] = [
    ("", "{}"),
    (" \t ", "{}"),
    ("\n\r\n\n", "{}"),
    ("# only\ta note", "{}"),
    ("[a]#ok\nb = 1#ok", "{\"a\":{\"b\":1}}"),
    (
        "\u{feff}a = 1",
        "1:1 invalid character at the start of a key",
    ),
    ("a = 1\r", "1:6 expected a newline after the statement"),
    ("a", "1:2 expected '=' after a key"),
    ("a \t", "1:4 expected '=' after a key"),
    ("a\n= 1", "1:2 expected '=' after a key"),
    ("a\r= 1", "1:2 expected '=' after a key"),
    ("a\u{b}= 1", "1:2 expected '=' after a key"),
    ("a # b", "1:3 expected '=' after a key"),
    ("a b = 1", "1:3 expected '=' after a key"),
    ("\"a\"b = 1", "1:4 expected '=' after a key"),
    ("\"\"\"a\"\"\" = 1", "1:3 expected '=' after a key"),
    ("a =\n1", "1:4 expected a value"),
    ("a =\r1", "1:4 expected a value"),
    ("= 1", "1:1 invalid character at the start of a key"),
    ("a. = 1", "1:4 invalid character at the start of a key"),
    ("a..b = 1", "1:3 invalid character at the start of a key"),
    ("é = 1", "1:1 invalid character at the start of a key"),
    ("\"a = 1", "1:7 unterminated string"),
    ("# a\rb", "1:4 control character in a comment"),
    ("#\u{7f}", "1:2 control character in a comment"),
    ("'é' = 1 # é\u{1}", "1:12 control character in a comment"),
    ("[a", "1:3 expected ']' to close the table header"),
    ("[a]]", "1:4 expected a newline after the statement"),
    (
        "[[a]",
        "1:5 expected ']]' to close the array-of-tables header",
    ),
    (
        "[[a] ]",
        "1:5 expected ']]' to close the array-of-tables header",
    ),
    ("[ [a]]", "1:3 invalid character at the start of a key"),
    ("[]", "1:2 invalid character at the start of a key"),
    ("[a] b", "1:5 expected a newline after the statement"),
    ("a = 1\r\nb = 2\r\na = [3]\r\n", "3:1 duplicate key"),
    ("a = 1\na = 2 x", "2:1 duplicate key"),
    ("a = 1\na = [2\n", "3:1 unterminated array"),
    ("a.b = 1\na = 2", "2:1 duplicate key"),
    (
        "a = 1\na.b = 2",
        "2:1 cannot open a table under a plain value",
    ),
    (
        "a = 1\n[a.b]",
        "2:2 cannot open a table under a plain value",
    ),
    (
        "a = {}\na.b = 2",
        "2:1 cannot extend an inline table or array",
    ),
    (
        "a = [{}]\n[a.b]",
        "2:2 cannot extend an inline table or array",
    ),
    (
        "a = []\n[[a]]",
        "2:3 cannot extend an inline table or array",
    ),
    ("[a]\n[a]", "2:2 table is defined more than once"),
    ("a.b.c = 1\n[a.b]", "2:4 table is defined more than once"),
    ("[a]\n[[a]]", "2:3 table is defined more than once"),
    ("[a.b]\n[[a]]", "2:3 table is defined more than once"),
    (
        "[[a]]\n[a]",
        "2:2 cannot redefine an array of tables as a table",
    ),
    (
        "[a.b]\nc = 1\n[a]\nb.d = 2",
        "4:1 cannot extend an already-defined table with a dotted key",
    ),
    (
        "[[a.b]]\n[a]\nb.c = 1",
        "3:1 cannot extend an array of tables with a dotted key",
    ),
    (
        "a = 9223372036854775808",
        "1:24 integer out of range for i64",
    ),
    ("a = [\n1,\n2", "3:2 unterminated array"),
    ("a = {b = 1", "1:11 unterminated inline table"),
    (
        "a = \"\\uD800\"",
        "1:8 escape is not a Unicode scalar value",
    ),
    ("a = \"\\z\"", "1:7 invalid escape in a string"),
    ("a = 1_", "1:6 an underscore must sit between digits"),
    ("a = 01", "1:6 a decimal integer cannot have a leading zero"),
    ("a = 2024-02-30", "1:13 day is out of range for this month"),
    (
        "a = 2024-01-01T23:58:60Z",
        "1:22 a leap second must end a UTC month",
    ),
    ("a = 12:34.5", "1:10 fractional seconds require seconds"),
    ("a = 24:00", "1:5 hour must be in 00..23"),
    ("a = 07:60", "1:8 minute must be in 00..59"),
    ("a = 01:02:61", "1:11 second must be in 00..60"),
    ("t = { a = 1,  b = 2 }", "{\"t\":{\"a\":1,\"b\":2}}"),
    (
        "[a.b.c]\nz = 1\n[a]\nb.d = 2\n",
        "{\"a\":{\"b\":{\"c\":{\"z\":1},\"d\":2}}}",
    ),
    (NESTED_AOT_DOC, NESTED_AOT_JSON),
];

#[test]
fn a_mistake_is_reported_where_it_is_in_words_that_say_what_it_is() {
    rt::testing::check(|| {
        for (text, want) in SMALL.iter() {
            let got: Str = match 'try_105: {
                Ok(encode_json(
                    &(match parse(text) {
                        Ok(v) => v,
                        Err(e) => break 'try_105 Err(e),
                    }),
                    false,
                ))
            } {
                Ok(v) => v,
                Err(e) => rt::text(&[&e.line, &":", &e.col, &" ", &e.msg]),
            };
            assert_eq!(
                &*rt::text(&[&text, &" gives ", &got]),
                &*rt::text(&[&text, &" gives ", &want])
            );
            assert_eq!(&*odd_one_out(text.as_bytes(), Spec::V1_1, &[], 7), "");
        }
        Ok(())
    });
}

/// Asserts that every reader and `edit` refuse `a = bad` as many bytes into `bad` as its row says.
pub(crate) fn refused(rows: &[(Str, u64)], spec: Spec) {
    for (bad, at) in rows.iter() {
        let src: Str = rt::text(&[&"a = ", &bad]);
        let got: Option<u64> = match 'try_107: {
            let _ = match parse_with(&src, spec) {
                Ok(v) => v,
                Err(e) => break 'try_107 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e.offset),
        };
        match got {
            Some(off) => assert!(
                off == *at + 4,
                "{}",
                rt::text(&[
                    &bad,
                    &": parse_with failed at ",
                    &off,
                    &", expected ",
                    &(*at + 4)
                ])
            ),
            None => assert!(
                false,
                "{}",
                rt::text(&[&"expected parse_with to refuse: ", &bad])
            ),
        }
        let why: Str = odd_one_out(src.as_bytes(), spec, &[], 7);
        if why != "" {
            assert!(false, "{}", rt::text(&[&bad, &": ", &why]));
        }
        let want_set: u64 = if bad == "" { 0 } else { *at + 2 };
        match edited(
            "a = 0",
            &[EditOp::Set {
                path: Str::lit("b"),
                raw_value: rt::text(&[&"  ", &bad]),
                as_string: false,
            }],
            spec,
        ) {
            Err(EditError::Parse(error)) => assert!(
                error.offset == want_set,
                "{}",
                rt::text(&[
                    &bad,
                    &": edit failed at ",
                    &error.offset,
                    &", expected ",
                    &want_set
                ])
            ),
            Err(other) => assert!(
                false,
                "{}",
                rt::text(&[
                    &bad,
                    &": expected edit Parse error, got ",
                    &rt::shown_text(&other)
                ])
            ),
            Ok(_) => assert!(false, "{}", rt::text(&[&"expected edit to refuse: ", &bad])),
        }
    }
}

#[test]
fn each_scalar_reads_as_its_row_says_and_the_rest_are_refused_where_their_row_says() {
    rt::testing::check(|| {
        for &spec in [Spec::V1_0, Spec::V1_1].iter() {
            for (raw, kind, value) in GOOD.iter() {
                let (_, tagged) = shown(kind, value);
                let doc: Value = parse_with(&rt::text(&[&"a = ", &raw]), spec)?;
                assert_eq!(
                    &*encode_json(&doc, true),
                    &*rt::text(&[&"{\"a\":", &tagged, &"}"])
                );
                // Of the getters, only the one for its type gives the value back.
                let mut got: Str = Str::new();
                if let Some(v) = doc.get_str("a") {
                    got.push_str(&encode_json(&Value::Str(v.clone()), true));
                }
                if let Some(v) = doc.get_int("a") {
                    got.push_str(&encode_json(&Value::Int(v), true));
                }
                if let Some(v) = doc.get_float("a") {
                    got.push_str(&encode_json(&Value::Float(v), true));
                }
                if let Some(v) = doc.get_bool("a") {
                    got.push_str(&encode_json(&Value::Bool(v), true));
                }
                if let Some((raw, kind)) = doc.get_datetime("a") {
                    got.push_str(&encode_json(
                        &Value::DateTime {
                            raw: raw.clone(),
                            kind,
                        },
                        true,
                    ));
                }
                assert_eq!(&*got, &*tagged);
                assert!(matches!(doc.get_table("a"), None));
                assert!(matches!(doc.get_array("a"), None));
            }
            for (raw, kind, value) in NEW.iter() {
                let (_, tagged) = shown(kind, value);
                let got: Str = match 'try_111: {
                    Ok(encode_json(
                        &(match parse_with(&rt::text(&[&"a = ", &raw]), spec) {
                            Ok(v) => v,
                            Err(e) => break 'try_111 Err(e),
                        }),
                        true,
                    ))
                } {
                    Ok(v) => v,
                    Err(Error { .. }) => Str::lit("refused"),
                };
                assert_eq!(
                    &*got,
                    &*(if matches!(spec, Spec::V1_1) {
                        rt::text(&[&"{\"a\":", &tagged, &"}"])
                    } else {
                        Str::lit("refused")
                    })
                );
            }
            refused(&BAD.map(|(x0, x1)| (Str::from(x0), x1)), spec);
            refused(&OPEN.map(|(x0, x1)| (Str::from(x0), x1)), spec);
        }
        let nest: Value = parse("t = {a = 1}\nl = [1]")?;
        assert_eq!(
            &*text_of(&nest.get_table("t")),
            "{\"a\":{\"type\":\"integer\",\"value\":\"1\"}}"
        );
        assert!(matches!(nest.get_table("l"), None));
        let arr_l = nest.get_array("l");
        assert!(matches!(arr_l, Some(_)));
        if let Some(items) = &arr_l {
            assert_eq!(items.len() as u64, 1);
            assert!(matches!(items[0], Value::Int(1)));
        }
        assert!(matches!(nest.get_array("t"), None));
        Ok(())
    });
}

/// `core` inside `n` pairs of `open` and `shut`.
pub(crate) fn nested(open: &str, core: &str, shut: &str, n: u64) -> Str {
    rt::text(&[
        &rt::text::repeat(open, n),
        &core,
        &rt::text::repeat(shut, n),
    ])
}

#[test]
fn documents_and_paths_nest_64_levels_deep_and_no_deeper() {
    rt::testing::check(|| {
        for n in 60u64..70 {
            // An array of tables is two levels: the array, and the table in it.
            let mut lists: Str = Str::new();
            for i in 0..n / 2 {
                lists.push_str(&rt::text(&[&"[[", &nested("a.", "a", "", i), &"]]\n"]));
            }
            for (text, deep) in [
                (rt::text(&[&"a = ", &nested("[", "", "]", n)]), n),
                (rt::text(&[&"a = ", &nested("[", "1", "]", n)]), n),
                (rt::text(&[&"a = ", &nested("{a=", "1", "}", n)]), n),
                (
                    rt::text(&[
                        &"a = ",
                        &nested(
                            "{a=",
                            &rt::text(&[&"{", &nested("a.", "a = 1", "", 30), &"}"]),
                            "}",
                            n - 31,
                        ),
                    ]),
                    n,
                ),
                (rt::text(&[&nested("a.", "a", "", n - 1), &" = 1"]), n),
                (rt::text(&[&"[", &nested("a.", "a", "", n - 1), &"]"]), n),
                (rt::text(&[&"[[", &nested("a.", "a", "", n - 2), &"]]"]), n),
                (rt::text(&[&lists, &"k = 1"]), n / 2 * 2),
            ]
            .iter()
            {
                let ok: bool = match 'try_115: {
                    let _ = match parse(text) {
                        Ok(v) => v,
                        Err(e) => break 'try_115 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(Error { .. }) => false,
                };
                assert_eq!(
                    &*rt::text(&[&text, &" ", &ok]),
                    &*rt::text(&[&text, &" ", &(*deep <= 64)])
                );
                assert_eq!(&*odd_one_out(text.as_bytes(), Spec::V1_1, &[], 7), "");
            }
            for path in [
                nested("a.", "a", "", n),
                rt::text(&[&"a", &rt::text::repeat("[0]", n)]),
            ]
            .iter()
            {
                if n > 64 {
                    let seg_refused: bool = match 'try_117: {
                        let _ = match parse_segments(path) {
                            Ok(v) => v,
                            Err(e) => break 'try_117 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(Error { .. }) => true,
                    };
                    assert!(
                        seg_refused,
                        "{}",
                        rt::text(&[
                            &"expected parse_segments to refuse depth ",
                            &n,
                            &": ",
                            &path
                        ])
                    );
                    let split_err: Option<Str> = match 'try_118: {
                        let _ = match split_assignment_with(&rt::text(&[&path, &"=1"]), Spec::V1_1)
                        {
                            Ok(v) => v,
                            Err(e) => break 'try_118 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(Error { msg, .. }) => Some(msg),
                    };
                    assert!(split_err == Some(Str::lit("path is too deep")));
                } else {
                    assert_eq!(parse_segments(path)?.len() as u64, n + 1);
                    assert!(
                        split_assignment_with(&rt::text(&[&path, &"=1"]), Spec::V1_1)?
                            == (rt::owned(&path), Str::lit("1"))
                    );
                }
            }
        }
        Ok(())
    });
}

/// `a = raw` reads as `want` in every reader, or is refused by all where `want` is None.
pub(crate) fn misread(raw: &str, spec: Spec, want: &Option<Str>) -> Str {
    let text: Str = rt::text(&[&"a = ", &raw]);
    let got: Option<Str> = match 'try_119: {
        Ok(Some(encode_json(
            &(match parse_with(&text, spec) {
                Ok(v) => v,
                Err(e) => break 'try_119 Err(e),
            }),
            true,
        )))
    } {
        Ok(v) => v,
        Err(Error { .. }) => None,
    };
    if got != *want {
        rt::text(&[
            &"read ",
            &got.unwrap_or_else(|| Str::lit("nothing")),
            &", not ",
            &want.as_deref().unwrap_or("nothing"),
        ])
    } else {
        odd_one_out(text.as_bytes(), spec, &[], 7)
    }
}

pub(crate) fn two(n: u64) -> Str {
    if n < 10 {
        rt::text(&[&"0", &n])
    } else {
        rt::text(&[&n])
    }
}

#[test]
fn a_date_a_time_or_both_reads_exactly_when_its_fields_are_on_the_calendar_and_the_clock() {
    fn run(seed: u64) -> TestResult {
        let mut t: Tape = Tape::fresh_biased(seed);
        for trial in 0u64..500 {
            let spec: Spec = if t.bool() { Spec::V1_0 } else { Spec::V1_1 };
            let year: Str = one(
                &mut t,
                &[
                    Str::lit("2023"),
                    Str::lit("0000"),
                    Str::lit("0004"),
                    Str::lit("1900"),
                    Str::lit("2000"),
                    Str::lit("9999"),
                ],
            );
            let y: u64 = rt::num::parse_u64(&year).unwrap_or(1);
            let m: u64 = if t.bool() { t.pick(14) } else { 2 };
            let d: u64 = [1u64, 0, 28, 29, 30, 31, 32][t.pick(7) as usize];
            let (h, n, s): (u64, u64, u64) = (
                [12u64, 0, 23, 24][t.pick(4) as usize],
                [30u64, 0, 59, 60][t.pick(4) as usize],
                [30u64, 0, 59, 60, 61][t.pick(5) as usize],
            );
            let (oh, om): (u64, u64) = (
                [7u64, 0, 14, 23, 24][t.pick(5) as usize],
                [30u64, 0, 59, 60][t.pick(4) as usize],
            );
            let zone: Str = one(
                &mut t,
                &[
                    Str::new(),
                    Str::lit("Z"),
                    Str::lit("z"),
                    rt::text(&[&"+", &two(oh), &":", &two(om)]),
                    rt::text(&[&"-", &two(oh), &":", &two(om)]),
                ],
            );
            let part: Str = one(
                &mut t,
                &[
                    Str::new(),
                    Str::lit(".5"),
                    Str::lit(".123456789012"),
                    Str::lit("."),
                ],
            );
            let short: bool = t.pick(8) == 7;
            let what: u64 = t.pick(6);
            let (dated, timed): (bool, bool) = (what != 5, what != 4);
            let date: Str = if dated {
                rt::text(&[&year, &"-", &two(m), &"-", &two(d)])
            } else {
                Str::new()
            };
            let gap: Str = if dated && timed {
                one(&mut t, &[Str::lit("T"), Str::lit("t"), Str::lit(" ")])
            } else {
                Str::new()
            };
            let head: Str = if timed {
                rt::text(&[&date, &gap, &two(h), &":", &two(n)])
            } else {
                date
            };
            let tail: Str = if !timed {
                Str::new()
            } else if short {
                part.clone()
            } else {
                rt::text(&[&":", &two(s), &part])
            };
            let leap: bool = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
            let last: u64 = match m {
                2 => {
                    if leap {
                        29
                    } else {
                        28
                    }
                }
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            let far: bool = zone.len() > 1;
            // Second 60 ends a month in UTC. Without a date or an offset, some date or offset could make it so.
            let utc: i64 = (h * 60 + n) as i64
                - (if far {
                    (oh * 60 + om) as i64 * (if zone.starts_with("-") { -1 } else { 1 })
                } else {
                    0
                });
            let ends: bool = !dated
                || (if zone == "" {
                    d == 1 || d == last
                } else {
                    (d == last && utc == 1439) || (d == 1 && utc == -1)
                });
            let day: bool = m >= 1 && m <= 12 && d >= 1 && d <= last;
            let clock: bool = h < 24
                && n < 60
                && (if short {
                    matches!(spec, Spec::V1_1) && part == ""
                } else {
                    part != "." && (s < 60 || (s == 60 && ends))
                });
            let zoned: bool = zone == "" || (dated && timed && (!far || (oh < 24 && om < 60)));
            let good: bool = (!dated || day) && (!timed || clock) && zoned;
            let kind: Str = if !timed {
                Str::lit("date-local")
            } else if !dated {
                Str::lit("time-local")
            } else if zone == "" {
                Str::lit("datetime-local")
            } else {
                Str::lit("datetime")
            };
            let raw: Str = rt::text(&[&head, &tail, &zone]);
            let (_, want) = shown(
                &kind,
                &(if timed && short {
                    rt::text(&[&head, &":00", &zone])
                } else {
                    raw.clone()
                }),
            );
            let why: Str = misread(
                &raw,
                spec,
                &(if good {
                    Some(rt::text(&[&"{\"a\":", &want, &"}"]))
                } else {
                    None
                }),
            );
            if why != "" {
                assert!(
                    false,
                    "{}",
                    rt::text(&[
                        &"seed=", &seed, &" trial=", &trial, &": ", &why, &"\nraw: ", &raw
                    ])
                );
                return Ok(());
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

/// Whether the byte at `at` in `s` is a valid digit in radix `base`.
pub(crate) fn digit(s: &str, at: u64, base: u64) -> bool {
    if at >= s.len() as u64 {
        return false;
    }
    let c: u64 = s.as_bytes()[at as usize] as u64;
    let v: u64 = if c >= 48 && c < 58 {
        c - 48
    } else if c >= 97 && c < 103 {
        c - 87
    } else if c >= 65 && c < 71 {
        c - 55
    } else {
        99
    };
    v < base
}

/// Where digits, each pair with at most one underscore between, stop. None where no digit stands.
pub(crate) fn digits(s: &str, from: u64, base: u64) -> Option<u64> {
    if !digit(s, from, base) {
        return None;
    }
    let mut at: u64 = from + 1;
    loop {
        if digit(s, at, base) {
            at += 1;
        } else if at < s.len() as u64 && s.as_bytes()[at as usize] == b'_' && digit(s, at + 1, base)
        {
            at += 2;
        } else {
            return Some(at);
        }
    }
}

/// The type and value TOML gives `s`, by its grammar for numbers. None where it has none.
pub(crate) fn number(s: &str) -> Option<(Str, Str)> {
    let clean: Str = rt::text::replace(s, "_", "");
    for (head, base) in [
        (Str::lit("0x"), 16u8),
        (Str::lit("0o"), 8u8),
        (Str::lit("0b"), 2u8),
    ]
    .iter()
    {
        if s.starts_with(&**head) {
            if digits(s, 2, *base as u64)? != s.len() as u64 {
                return None;
            }
            let v: u64 = match rt::num::parse_u64_radix(&clean[2..clean.len()], *base) {
                Ok(v) => v,
                Err(_) => {
                    return None;
                }
            };
            return if v > i64::MAX as u64 {
                None
            } else {
                Some((Str::lit("integer"), rt::text(&[&v])))
            };
        }
    }
    let from: u64 = if s.starts_with("+") || s.starts_with("-") {
        1
    } else {
        0
    };
    let mut at: u64 = digits(s, from, 10)?;
    if s.as_bytes()[from as usize] == b'0' && at > from + 1 {
        return None;
    }
    let whole: bool = at == s.len() as u64;
    if at < s.len() as u64 && s.as_bytes()[at as usize] == b'.' {
        at = digits(s, at + 1, 10)?;
    }
    if at < s.len() as u64
        && (s.as_bytes()[at as usize] == b'e' || s.as_bytes()[at as usize] == b'E')
    {
        at += 1;
        if at < s.len() as u64
            && (s.as_bytes()[at as usize] == b'+' || s.as_bytes()[at as usize] == b'-')
        {
            at += 1;
        }
        at = digits(s, at, 10)?;
    }
    if at != s.len() as u64 {
        return None;
    }
    let bare: Str = if s.starts_with("+") {
        Str::from(&clean[1..clean.len()])
    } else {
        clean.clone()
    };
    if whole {
        return Some((
            Str::lit("integer"),
            rt::text(&[&(match rt::num::parse_i64(&bare) {
                Ok(v) => v,
                Err(_) => {
                    return None;
                }
            })]),
        ));
    }
    Some((
        Str::lit("float"),
        encode_json(
            &Value::Float(match rt::num::parse_f64(&bare) {
                Ok(v) => v,
                Err(_) => {
                    return None;
                }
            }),
            false,
        ),
    ))
}

#[test]
fn a_number_reads_exactly_when_toml_s_grammar_gives_it_a_value_and_as_that_value() {
    fn run(seed: u64) -> TestResult {
        let bits: [Str; 24] = [
            Str::lit("1"),
            Str::lit("0"),
            Str::lit("9"),
            Str::lit("_"),
            Str::lit("."),
            Str::lit("e"),
            Str::lit("E"),
            Str::lit("+"),
            Str::lit("-"),
            Str::lit("0x"),
            Str::lit("0o"),
            Str::lit("0b"),
            Str::lit("a"),
            Str::lit("F"),
            Str::lit("7"),
            Str::lit("x"),
            Str::lit("00"),
            Str::lit("123456789"),
            Str::lit("9223372036854775807"),
            Str::lit("9223372036854775808"),
            Str::lit("7fffffffffffffff"),
            Str::lit("8000000000000000"),
            Str::lit("e-3"),
            Str::lit(".25"),
        ];
        let mut t: Tape = Tape::fresh_biased(seed);
        for trial in 0u64..750 {
            let mut raw: Str = one(
                &mut t,
                &[Str::new(), Str::lit("+"), Str::lit("-"), Str::new()],
            );
            if t.pick(3) == 2 {
                // A float long and large enough for a quick way of reading it to round wrong.
                raw.push_str(&rt::text(&[&t.pick(10), &"."]));
                for _ in 0..1 + t.pick(18) {
                    raw.push_str(&rt::text(&[&t.pick(10)]));
                }
                raw.push_str(&rt::text(&[&"e", &t.int_span(-45, 45)]));
            } else {
                for _ in 0..1 + t.pick(6) {
                    raw.push_str(&one(&mut t, &bits));
                }
            }
            let want: Option<Str> = match number(&raw) {
                Some((kind, value)) => {
                    let (_, tagged) = shown(&kind, &rt::text::replace(&value, "\"", ""));
                    Some(rt::text(&[&"{\"a\":", &tagged, &"}"]))
                }
                None => None,
            };
            let why: Str = misread(&raw, Spec::V1_1, &want);
            if why != "" {
                assert!(
                    false,
                    "{}",
                    rt::text(&[
                        &"seed=", &seed, &" trial=", &trial, &": ", &why, &"\nraw: ", &raw
                    ])
                );
                return Ok(());
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn the_short_forms_read_toml_1_1_with_default_options() {
    rt::testing::check(|| {
        let text: Str = Str::lit("b = 12:30\na = [1, {c = 'x'}]\n");
        let src = text.as_bytes();
        let whole: Str = encode_json(&parse_with(&text, Spec::V1_1)?, true);
        let item: Str = Str::lit("{\"type\":\"string\",\"value\":\"x\"}");
        assert_eq!(&*encode_json(&parse(&text)?, true), &*whole);
        assert_eq!(&*encode_json(&parse_bytes(src)?, true), &*whole);
        check(&text)?;
        check_with(&text, Spec::V1_1)?;
        check_bytes(src)?;
        assert!(
            (match 'try_126: {
                match check("a =") {
                    Ok(v) => v,
                    Err(e) => break 'try_126 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error { .. }) => true,
            })
        );
        assert!(matches!(
            select_bytes(src, &[Str::lit("a"), Str::lit("9")])?,
            None
        ));
        assert!(matches!(
            select_segments_bytes(
                src,
                &[PathSeg::Key(Str::lit("a")), PathSeg::Index(i64::MIN)]
            )?,
            None
        ));
        let segs: Vec<PathSeg> = parse_segments("a[1].c")?;
        assert_eq!(
            &*text_of(&select_bytes(src, &parse_path("a.1.c")?)?),
            &*item
        );
        assert_eq!(&*text_of(&select_segments_bytes(src, &segs)?), &*item);
        assert_eq!(&*text_of(&Value::query(parse(&text)?, "a[-1].c")?), &*item);
        let mut out: Bytes = Bytes::new();
        assert!(matches!(
            select_json_into(src, &segs, &mut out)?,
            SelectResult::Found
        ));
        json_into(src, &mut out)?;
        assert_eq!(
            &*bytes_to_str(&out)?,
            &*rt::text(&[&"\"x\"", &encode_json(&parse(&text)?, false)])
        );
        let set: Str = Str::lit("b = 12:30\na = [1, {c = \"y\"}]\n");
        assert_eq!(&*set_value(&text, "a[1].c", "\"y\"")?, &*set);
        assert_eq!(
            &*set_value_with(&text, "a[1].c", "\"y\"", Spec::V1_1)?,
            &*set
        );
        assert_eq!(&*set_string_with(&text, "a[1].c", "y", Spec::V1_1)?, &*set);
        assert_eq!(
            &*edit(
                &text,
                &[EditOp::Set {
                    path: Str::lit("a[1].c"),
                    raw_value: Str::lit("y"),
                    as_string: true
                }]
            )?,
            &*set
        );
        assert_eq!(&*delete_path(&text, "b")?, "a = [1, {c = 'x'}]\n");
        assert_eq!(&*delete_path_with(&text, "z", true, Spec::V1_1)?, &*text);
        assert_eq!(
            &*format(&text)?,
            &*format_with(
                &text,
                FmtOptions {
                    indent: 2,
                    sort_keys: false,
                    spec: Spec::V1_1
                }
            )?
        );
        assert!(
            (match 'try_127: {
                match format_with(
                    &text,
                    FmtOptions {
                        indent: 64,
                        sort_keys: false,
                        spec: Spec::V1_1,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_127 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(Error { .. }) => false,
            })
        );
        assert!(
            (match 'try_128: {
                match format_with(
                    &text,
                    FmtOptions {
                        indent: 65,
                        sort_keys: false,
                        spec: Spec::V1_1,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_128 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error { .. }) => true,
            })
        );
        // Invalid input is reported before malformed path `a[` is validated (value `1` is valid).
        let input_err: bool = match 'try_129: {
            let _ = match set_value("a = [", "a[", "1") {
                Ok(v) => v,
                Err(e) => break 'try_129 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => match e {
                EditError::Parse(error) => error.msg == "unterminated array",
                EditError::Conflict { .. } | EditError::NotFound(_) => false,
            },
        };
        assert!(input_err);
        Ok(())
    });
}

#[test]
fn seeking_a_selected_path_agrees_with_reading_the_whole_document() {
    rt::testing::check(|| {
        let cases: [(Str, Str); 3] = [
            (Str::lit("[[items]]\nname ="), Str::lit("items[-1].name")),
            (
                Str::lit("[[items]]\nname = 1\n[[items]]\nname = \"plain\"\n"),
                Str::lit("items[-1].name"),
            ),
            (Str::lit("a = []\n[[a]]\n"), Str::lit("a")),
        ];
        for (text, path) in cases.iter() {
            let segs: Vec<PathSeg> = parse_segments(path)?;
            assert_eq!(&*odd_one_out(text.as_bytes(), Spec::V1_1, &segs, 7), "");
        }
        check(NESTED_AOT_DOC)?;
        let mut dj: Bytes = Bytes::new();
        json_into(NESTED_AOT_DOC.as_bytes(), &mut dj)?;
        assert!(&dj == NESTED_AOT_JSON.as_bytes());
        for &path in ["a[1].b[1].x", "a[0].b[-1].x"].iter() {
            let segs: Vec<PathSeg> = parse_segments(path)?;
            assert_eq!(
                &*odd_one_out(NESTED_AOT_DOC.as_bytes(), Spec::V1_1, &segs, 7),
                ""
            );
        }
        Ok(())
    });
}
