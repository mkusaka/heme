//! Documents drawn at random, with their meaning beside them (`pkg/toml/rules_tests.blood`).
//!
//! `Model` is TOML's table rules written the slow, obvious way over statements, never over text,
//! so it cannot share a bug with the parser.
use super::tape::Tape;
use super::*;

// What a document means.

/// Who made a table. A header may claim a table only a longer header implied, and dots may extend
/// a table only inside the section that made it.
#[derive(Clone, Copy, PartialEq)]
enum Maker {
    Header,
    Implied,
    Dots(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Leaf,
    Table,
    Items,
}

struct Made {
    kind: Shape,
    by: Maker,
    plain: String,
    tagged: String,
    keys: Vec<String>,
    kids: Vec<usize>,
}

impl Made {
    fn new(kind: Shape, by: Maker) -> Made {
        Made {
            kind,
            by,
            plain: String::new(),
            tagged: String::new(),
            keys: vec![],
            kids: vec![],
        }
    }
}

pub struct Model {
    nodes: Vec<Made>,
    here: usize,
    pub ok: bool,
}

impl Model {
    pub fn new() -> Model {
        Model {
            nodes: vec![Made::new(Shape::Table, Maker::Header)],
            here: 0,
            ok: true,
        }
    }

    fn find(&self, at: usize, key: &str) -> Option<usize> {
        let node = &self.nodes[at];
        let i = node.keys.iter().position(|k| k == key)?;
        Some(node.kids[i])
    }

    fn add(&mut self, at: usize, key: &str, made: Made) -> usize {
        let id = self.nodes.len();
        self.nodes.push(made);
        self.nodes[at].keys.push(key.into());
        self.nodes[at].kids.push(id);
        id
    }

    /// `[path]`, or `[[path]]` for `items`.
    fn header(&mut self, path: &[String], items: bool) {
        let mut at = 0;
        for (i, key) in path.iter().enumerate() {
            let last = i + 1 == path.len();
            let Some(id) = self.find(at, key) else {
                let kind = if last && items {
                    Shape::Items
                } else {
                    Shape::Table
                };
                let by = if last { Maker::Header } else { Maker::Implied };
                at = self.add(at, key, Made::new(kind, by));
                if last && items {
                    at = self.add(at, "", Made::new(Shape::Table, Maker::Header));
                }
                continue;
            };
            match self.nodes[id].kind {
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
                        self.add(id, "", Made::new(Shape::Table, Maker::Header))
                    } else {
                        *self.nodes[id].kids.last().unwrap()
                    };
                }
                Shape::Table => {
                    if last && (items || self.nodes[id].by != Maker::Implied) {
                        self.ok = false;
                        return;
                    }
                    if last {
                        self.nodes[id].by = Maker::Header;
                    }
                    at = id;
                }
            }
        }
        self.here = at;
    }

    /// `path = value`, written inside the open section.
    fn assign(&mut self, path: &[String], (plain, tagged): (String, String)) {
        let here = self.here;
        let mut at = here;
        for (i, key) in path.iter().enumerate() {
            let last = i + 1 == path.len();
            let Some(id) = self.find(at, key) else {
                let made = if last {
                    Made {
                        plain: plain.clone(),
                        tagged: tagged.clone(),
                        ..Made::new(Shape::Leaf, Maker::Header)
                    }
                } else {
                    Made::new(Shape::Table, Maker::Dots(here))
                };
                at = self.add(at, key, made);
                continue;
            };
            let mine = match self.nodes[id].by {
                Maker::Header => false,
                Maker::Implied => true,
                Maker::Dots(s) => s == here,
            };
            if last || !mine || self.nodes[id].kind != Shape::Table {
                self.ok = false;
                return;
            }
            self.nodes[id].by = Maker::Dots(here);
            at = id;
        }
    }

    pub fn json(&self, tagged: bool) -> String {
        self.json_at(0, tagged)
    }

    fn json_at(&self, at: usize, tagged: bool) -> String {
        let node = &self.nodes[at];
        let kids = || node.kids.iter().map(|k| self.json_at(*k, tagged));
        match node.kind {
            Shape::Leaf if tagged => node.tagged.clone(),
            Shape::Leaf => node.plain.clone(),
            Shape::Items => format!("[{}]", kids().collect::<Vec<_>>().join(",")),
            Shape::Table => {
                let members = node.keys.iter().zip(kids());
                let members: Vec<_> = members.map(|(k, v)| format!("\"{k}\":{v}")).collect();
                format!("{{{}}}", members.join(","))
            }
        }
    }

    /// The address of the header `path` right after `header` succeeded for it.
    fn header_path(&self, path: &[String]) -> Vec<Seg> {
        let mut out = vec![];
        let mut at = 0;
        for k in path {
            out.push(Seg::Key(raw_key(k)));
            let Some(id) = self.find(at, k) else {
                return out;
            };
            at = id;
            if self.nodes[id].kind == Shape::Items
                && let Some(last) = self.nodes[id].kids.last()
            {
                out.push(Seg::Index(self.nodes[id].kids.len() as i64 - 1));
                at = *last;
            }
        }
        out
    }

    /// Notes every container of the model, below `prefix`, that is not an inline value.
    fn collect(&self, out: &mut Containers, at: usize, prefix: &mut Vec<Seg>) {
        let node = &self.nodes[at];
        let kind = match (node.kind, node.by) {
            (Shape::Leaf, _) => return,
            (Shape::Items, _) => ContainerKind::Items,
            (_, Maker::Header) => ContainerKind::Header,
            (_, Maker::Implied) => ContainerKind::Implied,
            (_, Maker::Dots(_)) => ContainerKind::Dotted,
        };
        if !prefix.is_empty() {
            out.set(prefix.clone(), kind);
        }
        for (i, kid) in node.kids.iter().enumerate() {
            prefix.push(match node.kind {
                Shape::Items => Seg::Index(i as i64),
                _ => Seg::Key(raw_key(&node.keys[i])),
            });
            self.collect(out, *kid, prefix);
            prefix.pop();
        }
    }
}

// Scalars: the source, its `toml-test` type, and its value as JSON prints it.

pub const GOOD: [(&str, &str, &str); 55] = [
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
pub const NEW: [(&str, &str, &str); 4] = [
    ("12:34", "time-local", "12:34:00"),
    ("2024-01-01 12:34Z", "datetime", "2024-01-01 12:34:00Z"),
    ("2024-01-01T12:34", "datetime-local", "2024-01-01T12:34:00"),
    ("\"\\e\\x41\\xe9\"", "string", "\\u001bAé"),
];

/// Neither version reads these. Each comes with how many bytes into it the mistake is.
pub const BAD: [(&str, usize); 154] = [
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
pub const OPEN: [(&str, usize); 10] = [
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

/// The plain and the tagged JSON of a scalar.
pub fn shown(kind: &str, value: &str) -> (String, String) {
    let bare =
        matches!(kind, "integer" | "bool") || (kind == "float" && !value.ends_with(['n', 'f']));
    let plain = if bare {
        value.into()
    } else {
        format!("\"{value}\"")
    };
    (
        plain,
        format!("{{\"type\":\"{kind}\",\"value\":\"{value}\"}}"),
    )
}

// Drawing a document, with its meaning beside it.

/// `Loose` puts any gap, comment and spelling where TOML allows one. `Wide` does so in tables too
/// big for a fast path to hold. `Plain` is what tools write, which the fast paths are made for.
#[derive(Clone, Copy, PartialEq)]
pub enum DraftStyle {
    Loose,
    Wide,
    Plain,
}

/// Keys as JSON prints them, and three ways TOML may spell each.
pub const NAMES: [(&str, [&str; 3]); 11] = [
    ("a", ["a", "'a'", "\"\\u0061\""]),
    ("b", ["b", "\"b\"", "'b'"]),
    ("c-1", ["c-1", "\"c-1\"", "'c-1'"]),
    ("", ["\"\"", "''", "\"\""]),
    ("a.b", ["\"a.b\"", "'a.b'", "\"a\\u002eb\""]),
    ("é", ["\"é\"", "'é'", "\"\\u00E9\""]),
    ("0", ["0", "\"0\"", "'0'"]),
    ("-1", ["-1", "'-1'", "\"-\\u0031\""]),
    ("01", ["01", "\"01\"", "'01'"]),
    ("x=y", ["\"x=y\"", "'x=y'", "\"x\\u003dy\""]),
    (
        "q\\\"\\\\\\n",
        [
            "\"q\\\"\\\\\\n\"",
            "\"q\\u0022\\u005c\\u000a\"",
            "\"\\u0071\\\"\\\\\\n\"",
        ],
    ),
];

#[derive(Clone, Copy, PartialEq)]
pub enum NoteKind {
    Standalone,
    LineEnd,
    InValue,
}

/// A comment of a draft, with all of its text and the path of what it belongs to.
#[derive(Clone)]
pub struct Note {
    pub text: String,
    pub owner: Vec<Seg>,
    pub kind: NoteKind,
}

/// Decodes the JSON escapes in `NAMES` (only `\"`, `\\` and `\n`).
fn raw_key(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next().unwrap() {
                'n' => '\n',
                other => other,
            },
            c => c,
        });
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ContainerKind {
    Header,
    Implied,
    Dotted,
    Items,
}

/// The containers that are not inline values, by path. What may disappear when it is empty, what
/// `--set` may not replace, and how a new key is written all follow from their kind.
#[derive(Clone, Default)]
pub struct Containers(pub Vec<(Vec<Seg>, ContainerKind)>);

impl Containers {
    pub fn kind(&self, path: &[Seg]) -> Option<ContainerKind> {
        self.0.iter().find(|c| c.0 == path).map(|c| c.1)
    }

    pub fn set(&mut self, path: Vec<Seg>, kind: ContainerKind) {
        match self.0.iter_mut().find(|c| c.0 == path) {
            Some(c) => c.1 = kind,
            None => self.0.push((path, kind)),
        }
    }

    /// Whether what is at `path`, written `rendered`, is empty in a way that may be left out.
    pub fn may_vanish(&self, path: &[Seg], rendered: &str) -> bool {
        match self.kind(path) {
            Some(ContainerKind::Implied | ContainerKind::Dotted) => rendered == "{}",
            Some(ContainerKind::Items) => rendered == "[]",
            _ => false,
        }
    }

    /// Whether the dotted table at `path` still holds an assignment with dots in `v`.
    fn has_dotted_leaf(&self, v: &Value, path: &[Seg]) -> bool {
        let Some(Value::Table(entries)) = walk(v, path) else {
            return false;
        };
        entries.iter().any(|(name, _)| {
            let child = join(path, &[key(name)]);
            match self.kind(&child) {
                None => true,
                Some(ContainerKind::Dotted) => self.has_dotted_leaf(v, &child),
                Some(_) => false,
            }
        })
    }

    /// The containers after `op` at `target` succeeded and left `got`. A dotted table without
    /// dotted assignments is only implied.
    pub fn after(&self, target: &[Seg], op: &Op, got: &Value) -> Containers {
        let is_del = matches!(op, Op::Del { .. });
        let mut out = Containers::default();
        for (path, kind) in &self.0 {
            if let Some(next) = survivor(path, target, op, true)
                && (!is_del || walk(got, &next).is_some())
            {
                out.0.push((next, *kind));
            }
        }
        if is_del {
            let before = out.clone();
            for (path, kind) in &mut out.0 {
                if *kind == ContainerKind::Dotted && !before.has_dotted_leaf(got, path) {
                    *kind = ContainerKind::Implied;
                }
            }
        }
        out
    }

    /// Notes the containers that `--set` made for the new path `segs`, of which `first_miss` is
    /// the first segment that was missing. `before` holds the containers before the edit.
    ///
    /// Inside an inline table everything new is dotted. Elsewhere the deepest section with a
    /// header takes a dotted assignment only when the next segment is dotted already; otherwise a
    /// new `[parent]` is made.
    pub fn record_set(&mut self, before: &Containers, segs: &[Seg], first_miss: usize) {
        if (1..first_miss).any(|n| before.kind(&segs[..n]).is_none()) {
            for n in first_miss..segs.len() {
                self.set(segs[..n].to_vec(), ContainerKind::Dotted);
            }
            return;
        }
        let is_header = |n: &usize| before.kind(&segs[..*n]) == Some(ContainerKind::Header);
        let section = (1..segs.len()).rev().find(is_header).unwrap_or(0);
        if segs.len() - section <= 1 {
            return;
        }
        if before.kind(&segs[..section + 1]) == Some(ContainerKind::Dotted) {
            for n in section + 1..segs.len() {
                self.set(segs[..n].to_vec(), ContainerKind::Dotted);
            }
            return;
        }
        for n in first_miss..segs.len() - 1 {
            self.set(segs[..n].to_vec(), ContainerKind::Implied);
        }
        self.set(segs[..segs.len() - 1].to_vec(), ContainerKind::Header);
    }
}

pub fn join(prefix: &[Seg], tail: &[Seg]) -> Vec<Seg> {
    [prefix, tail].concat()
}

/// `segs` with every step into an array of `v` as an index from the front.
pub fn normalize(v: &Value, segs: &[Seg]) -> Vec<Seg> {
    let mut at = Some(v);
    let step = |seg: &Seg| match (at, seg) {
        (Some(Value::Array(items)), _) => {
            let i = place(seg, items.len());
            at = i.map(|i| &items[i]);
            i.map_or_else(|| seg.clone(), |i| Seg::Index(i as i64))
        }
        (Some(table), Seg::Key(name)) => {
            at = table.get(name);
            seg.clone()
        }
        _ => {
            at = None;
            seg.clone()
        }
    };
    segs.iter().map(step).collect()
}

/// Where `owner` is after `op` at `target`, or nothing when it is gone. With `exact`, setting the
/// owner itself replaces it.
fn survivor(owner: &[Seg], target: &[Seg], op: &Op, exact: bool) -> Option<Vec<Seg>> {
    let inside = owner.starts_with(target);
    let mut out = owner.to_vec();
    match op {
        Op::Del { .. } => {
            if inside {
                return None;
            }
            if let Some((Seg::Index(gone), array)) = target.split_last()
                && owner.starts_with(array)
                && let Some(Seg::Index(i)) = out.get_mut(array.len())
                && *i > *gone
            {
                *i -= 1;
            }
        }
        Op::Set { .. } => {
            if inside && (owner.len() > target.len() || exact) {
                return None;
            }
        }
    }
    Some(out)
}

/// The comments that stay after `op`, and the texts of those that have to go.
pub fn update_notes(notes: &[Note], target: &[Seg], op: &Op) -> (Vec<Note>, Vec<String>) {
    let mut kept = vec![];
    let mut dropped = vec![];
    for n in notes {
        match survivor(&n.owner, target, op, n.kind == NoteKind::InValue) {
            Some(owner) => kept.push(Note { owner, ..n.clone() }),
            None if n.kind != NoteKind::Standalone => dropped.push(n.text.clone()),
            None => {}
        }
    }
    (kept, dropped)
}

/// The comment lines right above a header.
fn header_comments(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut block = vec![];
    for row in text.lines().map(str::trim) {
        if row.starts_with('#') {
            block.push(row);
            continue;
        }
        if row.starts_with('[') {
            out.append(&mut block);
        }
        block.clear();
    }
    out
}

/// Drops the standalone comments that an edit moved right above a header: they belong to the
/// section from then on.
pub fn drop_newly_above_header(notes: Vec<Note>, before: &str, after: &str) -> Vec<Note> {
    let was = header_comments(before);
    let now = header_comments(after);
    let stays = |n: &Note| {
        let text = &*n.text;
        n.kind != NoteKind::Standalone || !now.contains(&text) || was.contains(&text)
    };
    notes.into_iter().filter(stays).collect()
}

/// A text with its meaning beside it.
pub struct Draft {
    pub text: String,
    /// The number of the first comment.
    pub first: usize,
    pub notes: Vec<Note>,
    section: Vec<Seg>,
    scope: Vec<Seg>,
    note_kind: NoteKind,
    pub containers: Containers,
    pub want: Model,
    /// The bytes that the first mistake is among.
    pub fault: Option<(usize, usize)>,
    pub eol: &'static str,
    pub spec: Spec,
    style: DraftStyle,
    /// Whether it uses anything only TOML 1.1 has.
    pub new: bool,
    keys: usize,
    /// How many arrays of tables a tidy document has.
    lists: usize,
}

impl Draft {
    pub fn new(eol: &'static str, spec: Spec, style: DraftStyle) -> Draft {
        Draft {
            text: String::new(),
            first: 0,
            notes: vec![],
            section: vec![],
            scope: vec![],
            note_kind: NoteKind::Standalone,
            containers: Containers::default(),
            want: Model::new(),
            fault: None,
            eol,
            spec,
            style,
            new: false,
            keys: 0,
            lists: 2,
        }
    }

    fn plain(&self) -> bool {
        self.style == DraftStyle::Plain
    }

    fn loose(&self) -> bool {
        self.style == DraftStyle::Loose
    }

    fn gap(&mut self, t: &mut Tape) {
        if !self.plain() {
            self.text.push_str(t.choose(&["", " ", "\t", " \t "]));
        }
    }

    /// The rest of a line: sometimes a comment, always a line end.
    fn end(&mut self, t: &mut Tape) {
        self.gap(t);
        if t.pick(if self.plain() { 30 } else { 3 }) == 2 {
            let mut note = format!("# n{};", self.first + self.notes.len());
            note.push_str(t.choose(&["", " [x]", " = \"\"\"", " é'", " }, #", " k1 = 0"]));
            if t.pick(10) == 9 {
                note.push_str(&"é-".repeat(t.pick(80)));
            }
            self.text.push_str(&note);
            self.notes.push(Note {
                text: note,
                owner: self.scope.clone(),
                kind: self.note_kind,
            });
        }
        self.text.push_str(self.eol);
    }

    /// Space inside brackets, over several `lines` or not.
    fn room(&mut self, t: &mut Tape, lines: bool) {
        if lines && (self.plain() || t.pick(4) == 3) {
            self.end(t);
        }
        if self.plain() {
            self.text.push_str(if lines { "  " } else { " " });
        } else {
            self.gap(t);
        }
    }

    fn equals(&mut self, t: &mut Tape) {
        self.gap(t);
        self.text.push_str(if self.plain() { " = " } else { "=" });
        self.gap(t);
    }

    /// A key no other statement has, so that a long document stays a good one.
    fn fresh(&mut self, t: &mut Tape) -> String {
        self.keys += 1;
        format!("k{}{}", self.keys, "_".repeat(t.choose(&[0, 7, 14, 60])))
    }

    /// A dotted key. Returns the names it means.
    fn path(&mut self, t: &mut Tape) -> Vec<String> {
        let mut out = vec![];
        if !self.loose() && t.pick(40) != 39 {
            if t.pick(5) == 4 {
                out.push(format!("d{}", t.pick(3)));
            }
            out.push(if t.pick(100) == 99 {
                format!("k{}", t.pick(self.keys + 1))
            } else {
                self.fresh(t)
            });
            self.text.push_str(&out.join("."));
            return out;
        }
        for i in 0..1 + t.pick(3) {
            if i > 0 {
                self.gap(t);
                self.text.push('.');
                self.gap(t);
            }
            let (name, spellings) = t.choose(&NAMES);
            self.text.push_str(t.choose(&spellings));
            out.push(name.into());
        }
        out
    }

    /// A string whose odd parts may sit at any offset, so they cross every block boundary.
    fn long(&mut self, t: &mut Tape) -> (String, String) {
        let quote = t.choose(&["\"", "'", "\"\"\"", "'''"]);
        let escapes = quote.starts_with('"');
        let lines = quote.len() == 3;
        let eol = self.eol;
        self.text.push_str(quote);
        self.text.push('x');
        let mut json = "x".to_string();
        for _ in 0..1 + t.pick(3) {
            let most = t.choose(&[70, 70, 70, 700]);
            let run = "x".repeat(t.pick(most));
            // Lines that would mean something outside the string.
            let statements = format!("{eol}[p0]{eol}k1 = 0{eol}");
            let (raw, value) = match t.pick(9) {
                0 => ("é", "é"),
                1 => ("日", "日"),
                2 => ("😀", "😀"),
                3 => ("#", "#"),
                4 => ("\\t", if escapes { "\\t" } else { "\\\\t" }),
                5 if escapes => ("'", "'"),
                5 => ("\"", "\\\""),
                6 if lines => (eol, "\\n"),
                6 => ("\t", "\\t"),
                7 if lines => (&*statements, "\\n[p0]\\nk1 = 0\\n"),
                7 => ("[p0]", "[p0]"),
                _ => ("", ""),
            };
            self.text.push_str(&format!("{run}{raw}x"));
            json.push_str(&format!("{run}{value}x"));
        }
        self.text.push_str(quote);
        shown("string", &json)
    }

    fn scalar(&mut self, t: &mut Tape) -> (String, String) {
        if t.pick(if self.loose() { 60 } else { 2000 }) == 59 {
            let (bad, at) = t.choose(&BAD);
            let place = self.text.len() + bad[..at].replace('\n', self.eol).len();
            if self.want.ok {
                self.fault = Some((place, place));
            }
            self.want.ok = false;
            self.text.push_str(&bad.replace('\n', self.eol));
            return Default::default();
        }
        if t.pick(6) == 5 {
            return self.long(t);
        }
        let new = self.spec == Spec::V1_1 && t.pick(8) == 7;
        self.new |= new;
        let (raw, kind, value) = if new { t.choose(&NEW) } else { t.choose(&GOOD) };
        self.text.push_str(&raw.replace('\n', self.eol));
        shown(kind, value)
    }

    /// A value of any shape. Returns what it must print, plain and tagged.
    fn value(&mut self, t: &mut Tape, depth: usize) -> (String, String) {
        let roll = t.pick(if depth < 3 { 8 } else { 1 });
        let wide = self.style == DraftStyle::Wide && depth < 3;
        match if wide { 4 + roll / 2 } else { roll } {
            6 => self.array(t, depth),
            7 => self.inline(t, depth),
            _ => self.scalar(t),
        }
    }

    fn count(&self, t: &mut Tape, depth: usize) -> usize {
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

    pub fn array(&mut self, t: &mut Tape, depth: usize) -> (String, String) {
        let (mut plain, mut tagged) = ("[".to_string(), "[".to_string());
        let lines = !self.plain() || t.pick(4) == 3;
        let n = self.count(t, depth);
        self.text.push('[');
        let before = std::mem::replace(&mut self.note_kind, NoteKind::InValue);
        if lines {
            self.room(t, lines);
        }
        for i in 0..n {
            self.scope.push(Seg::Index(i as i64));
            self.note_kind = NoteKind::InValue;
            let (p, g) = self.value(t, depth + 1);
            if i > 0 {
                plain.push(',');
                tagged.push(',');
            }
            plain.push_str(&p);
            tagged.push_str(&g);
            self.note_kind = NoteKind::LineEnd;
            if !self.plain() {
                self.room(t, lines);
            }
            if i + 1 < n || (lines && t.flip()) {
                self.text.push(',');
                self.room(t, lines);
            }
            self.scope.pop();
        }
        self.note_kind = before;
        self.text.push(']');
        (plain + "]", tagged + "]")
    }

    pub fn inline(&mut self, t: &mut Tape, depth: usize) -> (String, String) {
        let mut inner = Model::new();
        let lines = self.spec == Spec::V1_1 && (!self.plain() || t.pick(4) == 3);
        let n = self.count(t, depth);
        self.text.push('{');
        let before = std::mem::replace(&mut self.note_kind, NoteKind::InValue);
        self.space(t, lines);
        for i in 0..n {
            let path = self.path(t);
            let names = path.iter().map(|k| Seg::Key(raw_key(k)));
            self.scope.extend(names);
            self.equals(t);
            let good = self.want.ok;
            self.note_kind = NoteKind::InValue;
            let value = self.value(t, depth + 1);
            inner.assign(&path, value);
            if !inner.ok {
                self.want.ok = false;
                if good {
                    self.fault = None;
                }
            }
            self.note_kind = NoteKind::LineEnd;
            if !self.plain() {
                self.space(t, lines);
            }
            let more = i + 1 < n;
            if more || (lines && t.flip()) {
                self.text.push(',');
                self.new |= !more;
                self.space(t, lines);
            }
            self.scope.truncate(self.scope.len() - path.len());
        }
        if inner.ok {
            let mut prefix = self.scope.clone();
            for (k, kid) in inner.nodes[0].keys.iter().zip(&inner.nodes[0].kids) {
                prefix.push(Seg::Key(raw_key(k)));
                inner.collect(&mut self.containers, *kid, &mut prefix);
                prefix.pop();
            }
        }
        self.note_kind = before;
        self.text.push('}');
        (inner.json(false), inner.json(true))
    }

    /// Space in an inline table, where TOML 1.0 has no room for a line end.
    fn space(&mut self, t: &mut Tape, lines: bool) {
        let from = self.text.len();
        self.room(t, lines);
        self.new |= self.text[from..].contains('\n');
    }

    fn header(&mut self, t: &mut Tape, items: bool) {
        self.text.push_str(if items { "[[" } else { "[" });
        self.gap(t);
        let path = if self.loose() {
            self.path(t)
        } else {
            let mut path = vec![];
            let list = format!("p{}", t.pick(self.lists));
            if items || self.want.find(0, &list).is_some() {
                path.push(list);
            }
            if !items {
                path.push(if t.pick(60) == 59 {
                    format!("d{}", t.pick(3))
                } else {
                    self.fresh(t)
                });
            }
            self.text.push_str(&path.join("."));
            path
        };
        self.gap(t);
        self.text.push_str(if items { "]]" } else { "]" });
        self.want.header(&path, items);
        if self.want.ok {
            self.section = self.want.header_path(&path);
        }
    }

    fn assignment(&mut self, t: &mut Tape) {
        let good = self.want.ok;
        let path = self.path(t);
        let names = path.iter().map(|k| Seg::Key(raw_key(k)));
        self.scope = self.section.iter().cloned().chain(names).collect();
        self.equals(t);
        self.note_kind = NoteKind::InValue;
        let value = self.value(t, 0);
        self.note_kind = NoteKind::LineEnd;
        let fine = std::mem::replace(&mut self.want.ok, true);
        self.want.assign(&path, value);
        // When the key is a mistake too, either may be the one reported.
        if good && !self.want.ok {
            self.fault = None;
        }
        self.want.ok &= fine;
    }
}

pub fn draft(t: &mut Tape) -> Draft {
    let style = match t.pick(8) {
        5 => DraftStyle::Wide,
        6 | 7 => DraftStyle::Plain,
        _ => DraftStyle::Loose,
    };
    drawn(t, style)
}

pub fn drawn(t: &mut Tape, style: DraftStyle) -> Draft {
    let spec = if t.pick(4) == 3 {
        Spec::V1_0
    } else {
        Spec::V1_1
    };
    let mut d = Draft::new(t.choose(&["\n", "\r\n"]), spec, style);
    d.lists = t.choose(&[2, 40]);
    let statements = match style {
        DraftStyle::Loose => 10,
        DraftStyle::Wide => 30,
        DraftStyle::Plain => 100,
    };
    for _ in 0..t.pick(statements) {
        d.scope = d.section.clone();
        d.note_kind = NoteKind::Standalone;
        let mut lead = d.notes.len();
        while t.pick(5) == 4 {
            let before = d.notes.len();
            d.end(t);
            if d.notes.len() == before {
                lead = before;
            }
        }
        d.gap(t);
        let from = d.text.len();
        let kind = t.pick(6);
        if kind < 4 {
            d.assignment(t);
        } else {
            d.header(t, kind == 5);
            d.scope = d.section.clone();
            d.note_kind = NoteKind::LineEnd;
            // Comments right above a header (with no blank line) belong to that section.
            for n in &mut d.notes[lead..] {
                n.owner = d.section.clone();
            }
        }
        d.end(t);
        if !d.want.ok && d.fault.is_none() {
            d.fault = Some((from, d.text.len()));
        }
    }
    d.scope = d.section.clone();
    d.note_kind = NoteKind::Standalone;
    while t.pick(5) == 4 {
        d.end(t);
    }
    if d.want.ok {
        d.want.collect(&mut d.containers, 0, &mut vec![]);
        if t.pick(4) == 3 && d.text.ends_with(d.eol) {
            d.text.truncate(d.text.len() - d.eol.len());
        }
    }
    d
}

// Paths.

/// The item `seg` names in an array of `len`, counted from the back when negative. A key names one
/// only when it is a number spelled the usual way.
pub fn place(seg: &Seg, len: usize) -> Option<usize> {
    let raw = match seg {
        Seg::Index(i) => *i,
        Seg::Key(name) if name.len() > 1 && name.starts_with('0') => return None,
        Seg::Key(name) if !name.bytes().all(|b| b.is_ascii_digit()) => return None,
        Seg::Key(name) => name.parse().ok()?,
    };
    let at = if raw < 0 { raw + len as i64 } else { raw };
    usize::try_from(at).ok().filter(|i| *i < len)
}

/// What `segs` name in `v`.
pub fn walk<'v>(v: &'v Value, segs: &[Seg]) -> Option<&'v Value> {
    let Some((seg, rest)) = segs.split_first() else {
        return Some(v);
    };
    let next = match (v, seg) {
        (Value::Table(_), Seg::Key(name)) => v.get(name)?,
        (Value::Array(items), _) => &items[place(seg, items.len())?],
        _ => return None,
    };
    walk(next, rest)
}

/// `v` with `value` put at `segs`, or with that place removed. None where nothing can be put.
pub fn put(v: &Value, segs: &[Seg], value: Option<&Value>) -> Option<Value> {
    let (seg, rest) = segs.split_first()?;
    let last = rest.is_empty();
    match v {
        Value::Table(entries) => {
            let Seg::Key(name) = seg else { return None };
            let mut out = entries.clone();
            match (entries.iter().position(|e| e.0 == *name), value) {
                (Some(i), _) if !last => out[i].1 = put(&entries[i].1, rest, value)?,
                (Some(i), Some(x)) => out[i].1 = x.clone(),
                (Some(i), None) => {
                    out.remove(i);
                }
                (None, x) => {
                    let fresh = match last {
                        true => x?.clone(),
                        false => put(&Value::Table(vec![]), rest, Some(x?))?,
                    };
                    out.push((name.clone().into(), fresh));
                }
            }
            Some(Value::Table(out))
        }
        Value::Array(items) => {
            let at = place(seg, items.len())?;
            let mut out = items.clone();
            match value {
                _ if !last => out[at] = put(&items[at], rest, value)?,
                Some(x) => out[at] = x.clone(),
                None => {
                    out.remove(at);
                }
            }
            Some(Value::Array(out))
        }
        _ => None,
    }
}

/// A path as a user may write it, with the segments it means. Most of them name something in `v`.
pub fn target(t: &mut Tape, v: &Value) -> (String, Vec<Seg>) {
    let mut text = String::new();
    let mut segs: Vec<Seg> = vec![];
    let nothing = Value::Table(vec![]);
    for depth in 0..1 + t.pick(6) {
        let seg = match walk(v, &segs).unwrap_or(&nothing) {
            Value::Array(items) => {
                let i = t.span(-3, items.len() as i64 + 1);
                if i >= 0 && t.flip() {
                    let zero = if t.pick(10) == 9 { "0" } else { "" };
                    Seg::Key(format!("{zero}{i}"))
                } else {
                    Seg::Index(i)
                }
            }
            Value::Table(entries) => {
                if !entries.is_empty() && t.pick(6) != 5 {
                    let i = t.pick(entries.len());
                    let deep = t.flip();
                    let order = (0..entries.len()).map(|j| (i + j) % entries.len());
                    let mut deeper = order.filter(|k| deep && entries[*k].1.is_composite());
                    key(&entries[deeper.next().unwrap_or(i)].0)
                } else if depth > 0 && t.pick(4) == 3 {
                    Seg::Index(t.span(-2, 2))
                } else {
                    key(t.choose(&NAMES).0)
                }
            }
            _ if t.pick(4) == 3 => key("a"),
            _ => break,
        };
        let gap = t.choose(&["", "", " "]);
        match &seg {
            Seg::Key(name) => {
                if depth > 0 {
                    text.push_str(&format!("{gap}.{gap}"));
                }
                text.push_str(&if edit::dotted([&**name]) == *name && t.flip() {
                    name.clone()
                } else if t.flip() && !name.contains(['\n', '\'']) {
                    format!("'{name}'")
                } else {
                    quoted(name)
                });
            }
            Seg::Index(i) => text.push_str(&format!("[{gap}{i}{gap}]")),
        }
        segs.push(seg);
    }
    (text, segs)
}
