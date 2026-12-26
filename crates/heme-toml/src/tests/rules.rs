//! `pkg/toml/rules_tests.blood`: everything the parser, the editor and the printer promise, checked
//! over generated documents and tables of scalars. Every reader must reach the answer of `Model`,
//! or all must refuse.
use super::model::*;
use super::tape::{SEEDS, Tape};
use super::*;
use crate::cst::{self, Key, Line, Part, Shape};

/// Runs `law` with every seed.
fn for_each_seed(law: impl Fn(u64, &mut Tape)) {
    (0..SEEDS).for_each(|seed| law(seed, &mut Tape::new(seed)));
}

/// Whether `e` points at a place in `src`, counted in lines and scalars from one.
fn placed(src: &[u8], e: &Error) -> bool {
    let Some(before) = src.get(..e.offset) else {
        return false;
    };
    let line = 1 + before.iter().filter(|b| **b == b'\n').count();
    let start = before
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |n| n + 1);
    let scalars = before[start..].iter().filter(|b| **b < 0x80 || **b >= 0xc0);
    (e.line, e.col) == (line, 1 + scalars.count())
}

fn text_of(v: Option<&Value>) -> String {
    v.map_or("nothing".into(), |x| encode_json(x, true))
}

/// What differs from reading the whole of `src` as a value, or nothing when all readers agree.
/// Blood also stops its JSON output at every size here; the output of htoml is one piece.
fn odd_one_out(src: impl AsRef<[u8]>, spec: Spec, segs: &[Seg]) -> Option<String> {
    let src = src.as_ref();
    let whole = parse_with(src, spec);
    let no = whole.as_ref().err().cloned();

    if check_with(src, spec).err() != no {
        return Some("check".into());
    }
    let mut plain = b"P:".to_vec();
    if parse::to_json(src, spec, false, &mut plain).err() != no {
        return Some("to_json".into());
    }
    let mut tagged = b"T:".to_vec();
    if parse::to_json(src, spec, true, &mut tagged).err() != no {
        return Some("to_json tagged".into());
    }
    let mut part = b"S:".to_vec();
    let found = parse::select_json(src, segs, spec, false, &mut part);
    if found.as_ref().err() != no.as_ref() {
        return Some("select_json".into());
    }
    let mut tagged_part = b"S:".to_vec();
    let tagged_found = parse::select_json(src, segs, spec, true, &mut tagged_part);
    if tagged_found != found {
        return Some("select_json tagged".into());
    }
    let hit = testing::select_value(src, segs, spec);
    if hit.as_ref().err() != no.as_ref() {
        return Some("select_value".into());
    }
    let name = |s: &Seg| match s {
        Seg::Key(_) => s.clone(),
        Seg::Index(i) => Seg::Key(i.to_string()),
    };
    let names: Vec<Seg> = segs.iter().map(name).collect();
    let named = testing::select_value(src, &names, spec);
    if named.as_ref().err() != no.as_ref() {
        return Some("select_value by names".into());
    }
    match (edit::edit(src, &[], spec), &no) {
        (Ok(same), None) if same.as_bytes() == src => {}
        (Err(Refusal::Parse(e)), Some(want)) if e == *want => {}
        _ => return Some("edit".into()),
    }
    let style = Style {
        indent: 2,
        sort: false,
    };
    if fmt::format(src, style, spec).err() != no {
        return Some("format".into());
    }
    if let Some(e) = no {
        if !placed(src, &e) {
            return Some(format!("error place {}:{} at {}", e.line, e.col, e.offset));
        }
        let untouched = plain == b"P:" && tagged == b"T:" && part == b"S:";
        return (!untouched).then(|| "a refused read wrote output".into());
    }

    let whole = whole.unwrap();
    if plain != format!("P:{}", encode_json(&whole, false)).as_bytes() {
        return Some("to_json value".into());
    }
    if tagged != format!("T:{}", encode_json(&whole, true)).as_bytes() {
        return Some("to_json tagged value".into());
    }
    let want = walk(&whole, segs);
    let selected = testing::select(whole.clone(), segs);
    if text_of(hit.unwrap().as_ref()) != text_of(want)
        || text_of(selected.as_ref()) != text_of(want)
    {
        return Some("select_value value".into());
    }
    let json = |tagged| want.map_or(String::new(), |w| encode_json(w, tagged));
    if found != Ok(want.is_some()) || part != format!("S:{}", json(false)).as_bytes() {
        return Some("select_json value".into());
    }
    if tagged_part != format!("S:{}", json(true)).as_bytes() {
        return Some("select_json tagged value".into());
    }
    if text_of(named.unwrap().as_ref()) != text_of(walk(&whole, &names)) {
        return Some("select_value by names value".into());
    }
    None
}

#[test]
fn every_reader_gives_the_value_toml_s_rules_give_or_refuses_at_the_statement_that_breaks_one() {
    for_each_seed(|seed, t| {
        for trial in 0..200 {
            let d = draft(t);
            let tree = parse_with(&d.text, d.spec).unwrap_or(Value::Table(vec![]));
            let (_, segs) = target(t, &tree);
            let result = match parse_with(&d.text, d.spec) {
                Ok(_) if !d.want.ok => Some("read a bad document".into()),
                Ok(v) => (encode_json(&v, false) != d.want.json(false)
                    || encode_json(&v, true) != d.want.json(true))
                .then(|| "wrong value".into()),
                Err(e) if d.want.ok => Some(format!("refused a good document: {}", e.msg)),
                Err(e) => {
                    let (from, to) = d.fault.unwrap_or_default();
                    let at = e.offset;
                    (at < from || at > to)
                        .then(|| format!("refused at {at}, not in {from}..{to}: {}", e.msg))
                }
            };
            // The other version reads the same, or refuses what only 1.1 has.
            let other = match d.spec {
                Spec::V1_0 => Spec::V1_1,
                Spec::V1_1 => Spec::V1_0,
            };
            let there = parse_with(&d.text, other).ok();
            let there = there.map(|v| encode_json(&v, true));
            let want_there = (d.want.ok && !d.new).then(|| d.want.json(true));
            let why = odd_one_out(&d.text, d.spec, &segs).or(result).or_else(|| {
                (there != want_there).then(|| format!("the other version gave {there:?}"))
            });
            if let Some(why) = why {
                let want = if d.want.ok {
                    d.want.json(false)
                } else {
                    "a refusal".into()
                };
                panic!(
                    "seed={seed} trial={trial}: {why}\ntext:\n{}\nwant:\n{want}",
                    d.text
                );
            }
        }
    });
}

#[test]
fn a_damaged_document_is_refused_at_one_real_place_or_read_alike_by_every_reader() {
    let dirt = b"[]{}=.,\"'#\n\r\\\t _-+:TZex09a\x00\x7f\xc3\xa9\xff";
    for_each_seed(|seed, t| {
        for trial in 0..200 {
            let d = draft(t);
            let tree = parse_with(&d.text, d.spec).unwrap_or(Value::Table(vec![]));
            let (_, segs) = target(t, &tree);
            let mut src = d.text.into_bytes();
            for _ in 0..1 + t.pick(2) {
                if src.is_empty() {
                    break;
                }
                let at = t.pick(src.len());
                match t.pick(4) {
                    0 => src.truncate(at),
                    1 => {
                        src.remove(at);
                    }
                    2 => src[at] = t.choose(dirt),
                    _ => src.insert(at, t.choose(dirt)),
                }
            }
            let mut why = odd_one_out(&src, d.spec, &segs);
            // Bytes that aren't UTF-8 are refused before anything else is.
            if let Some(at) = first_malformed(&src) {
                let said = check_with(&src, d.spec).unwrap_err();
                if why.is_none() && (said.offset, said.msg) != (at, "input is not valid UTF-8") {
                    why = Some(format!("bad UTF-8 at {at}, but said {said:?}"));
                }
            }
            if let Some(why) = why {
                let text = String::from_utf8_lossy(&src);
                panic!("seed={seed} trial={trial}: {why}\ntext:\n{text}");
            }
        }
    });
}

/// The first byte that cannot continue valid UTF-8. A sequence that is cut short is reported at
/// its start.
fn first_malformed(src: &[u8]) -> Option<usize> {
    let e = std::str::from_utf8(src).err()?;
    Some(crate::cli::first_bad(src, e))
}

#[test]
fn a_path_means_its_segments_however_it_is_spelled_alone_or_before_an_equals_sign() {
    for_each_seed(|seed, t| {
        for trial in 0..200 {
            let d = draft(t);
            let tree = parse_with(&d.text, d.spec).unwrap_or(Value::Table(vec![]));
            let (path, want) = target(t, &tree);
            let place = format!("seed={seed} trial={trial}: {path}");
            let got = path::parse(&path, d.spec);
            assert_eq!(got.as_ref(), Ok(&want), "{place}");
            let assignment = format!("{path} = x=1");
            let split = path::split_assignment(&assignment, d.spec);
            assert_eq!(split, Ok((&*path, " x=1")), "{place}");
            let found = testing::select(tree.clone(), &got.unwrap());
            let want = walk(&tree, &want);
            assert_eq!(text_of(found.as_ref()), text_of(want), "{place}");
        }
    });
    let split = |text: &str| path::split_assignment(text, Spec::V1_1).is_ok();
    for bad in [
        "", ".", "a.", ".a", "a..b", "a b", "a]", "a[", "a[]", "a[0", "a[01]", "a[-0]", "a[+1]",
        "a[x]", "a[0]x", "[0]", "'a", "\"\\z\"",
    ] {
        assert!(parse_segments(bad).is_err(), "{bad}");
        assert!(!split(&format!("{bad}=1")), "{bad}=1");
    }
    assert!(!split("a"));
}

/// Tagged JSON with every table's keys sorted. An empty container on the way to the end of
/// `ancestors` is left out when its kind allows it, so that explicit `[]`, `{}` and `[header]`
/// cannot disappear and a deleted table cannot be taken for an empty array.
fn canon_along(v: &Value, ancestors: &[Seg], containers: &Containers) -> String {
    fn under(v: &Value, way: &[Seg], containers: &Containers, here: &mut Vec<Seg>) -> String {
        let step = way.split_first().filter(|(_, rest)| !rest.is_empty());
        let rest = |seg: &Seg| step.filter(|s| s.0 == seg).map(|s| s.1);
        match v {
            Value::Table(entries) => {
                let mut parts = vec![];
                for (name, value) in entries {
                    let seg = key(name);
                    let on_way = rest(&seg);
                    here.push(seg);
                    let kid = under(value, on_way.unwrap_or_default(), containers, here);
                    if on_way.is_none() || !containers.may_vanish(here, &kid) {
                        parts.push(format!("{name}={kid}"));
                    }
                    here.pop();
                }
                parts.sort();
                format!("{{{}}}", parts.join(","))
            }
            Value::Array(items) => {
                let mut parts = vec![];
                for (i, item) in items.iter().enumerate() {
                    let seg = Seg::Index(i as i64);
                    let on_way = rest(&seg);
                    here.push(seg);
                    parts.push(under(item, on_way.unwrap_or_default(), containers, here));
                    here.pop();
                }
                format!("[{}]", parts.join(","))
            }
            _ => encode_json(v, true),
        }
    }
    under(v, ancestors, containers, &mut vec![])
}

/// Tagged JSON with every table's keys sorted, keeping every empty table and array.
fn canon(v: &Value) -> String {
    canon_along(v, &[], &Containers::default())
}

/// The first comment of `notes` that `text` lost or cut short.
fn lost(notes: &[Note], text: &str) -> Option<String> {
    let lost = notes.iter().find(|n| !text.contains(&*n.text));
    lost.map(|n| format!("lost {}", n.text))
}

fn edited(text: &str, op: &Op, spec: Spec) -> Result<String, Refusal> {
    edit::edit(text.as_bytes(), std::slice::from_ref(op), spec)
}

/// Whether `text` contains a bare `\n` and whether it contains `\r\n`.
fn line_ends(text: &str) -> (bool, bool) {
    let crlf = text.contains("\r\n");
    (text.replace("\r\n", "").contains('\n'), crlf)
}

/// A value drawn for `Set`, whether it is valid TOML, and the comments and tables inside it.
struct DrawnValue {
    raw: String,
    good: bool,
    notes: Vec<Note>,
    containers: Containers,
}

fn new_value(t: &mut Tape, spec: Spec, eol: &'static str, first_note: usize) -> DrawnValue {
    let plain = |raw: String, good| DrawnValue {
        raw,
        good,
        notes: vec![],
        containers: Containers::default(),
    };
    match t.pick(12) {
        11 => {
            let two = format!("1{eol}b = 2");
            let deep = nested("[", "", "]", 65);
            let raw = t.choose(&["", " ", &two, "1 # c", "1, 2", "x", "[1", &deep]);
            plain(raw.into(), false)
        }
        8..=10 => {
            let mut v = Draft::new(eol, spec, DraftStyle::Loose);
            v.first = first_note;
            if t.flip() {
                v.array(t, 1);
            } else {
                v.inline(t, 1);
            }
            DrawnValue {
                raw: v.text,
                good: v.want.ok,
                notes: v.notes,
                containers: v.containers,
            }
        }
        _ => plain(t.choose(&GOOD).0.replace('\n', eol), true),
    }
}

/// A document while it is edited, with what is known about it.
struct Edited {
    text: String,
    tree: Value,
    notes: Vec<Note>,
    containers: Containers,
    spec: Spec,
}

impl Edited {
    /// Applies `op` at `segs`, and says what an edit must not do. The refusal is returned.
    fn step(
        &mut self,
        op: &Op,
        segs: &[Seg],
        drawn: DrawnValue,
    ) -> Result<Option<Refusal>, String> {
        let spec = self.spec;
        let (Op::Set { path, .. } | Op::Del { path, .. }) = op;
        let there = walk(&self.tree, segs);
        let place = normalize(&self.tree, segs);
        let is_set = matches!(op, Op::Set { .. });
        let must_conflict = is_set && there.is_some() && self.containers.kind(&place).is_some();
        let good = drawn.good || matches!(op, Op::Set { string: true, .. });
        let want = match op {
            Op::Del { if_exists, .. } if *if_exists && there.is_none() => Some(self.tree.clone()),
            Op::Del { .. } => put(&self.tree, segs, None),
            Op::Set { value, string, .. } if *string => {
                let text = Value::Str(value.clone().into());
                put(&self.tree, segs, Some(&text))
            }
            Op::Set { value, .. } if drawn.good => {
                let parsed = parse_with(format!("a = {value}"), spec)
                    .map_err(|e| format!("good value {value} does not parse: {}", e.msg))?;
                put(&self.tree, segs, parsed.get("a"))
            }
            Op::Set { .. } => None,
        };
        let text = match edited(&self.text, op, spec) {
            Ok(text) => text,
            Err(e) => {
                let expected = match op {
                    Op::Del { if_exists, .. } => {
                        want.is_none()
                            && (*if_exists || there.is_some() || matches!(e, Refusal::NotFound(_)))
                    }
                    Op::Set { .. } if want.is_some() && !must_conflict => false,
                    Op::Set { .. } if good => matches!(e, Refusal::Conflict { .. }),
                    Op::Set { .. } => matches!(e, Refusal::Parse(_)),
                };
                return if expected {
                    Ok(Some(e))
                } else {
                    Err(format!("unexpected refusal at {path}: {e:?}"))
                };
            }
        };
        if must_conflict {
            return Err(format!("overwrote the section or dotted table {path}"));
        }
        if matches!(
            op,
            Op::Del {
                if_exists: true,
                ..
            }
        ) && there.is_none()
        {
            return if text == self.text {
                Ok(None)
            } else {
                Err(format!("deleting the missing {path} changed the document"))
            };
        }
        let read = |text: &str| parse_with(text, spec).map_err(|_| "wrote what it cannot read");
        let got = read(&text)?;
        let want = want.ok_or_else(|| format!("made an edit no document allows: {path}"))?;
        let along = |v: &Value| canon_along(v, &place, &self.containers);
        let same = if is_set {
            canon(&got) == canon(&want)
        } else {
            along(&got) == along(&want)
        };
        if !same {
            return Err(format!("wrong value after {path}"));
        }
        let raw = match op {
            Op::Set {
                value,
                string: false,
                ..
            } => &**value,
            _ => "",
        };
        if !text.contains(raw) {
            return Err(format!("spelled {raw} another way"));
        }
        let (had, has, brought) = (line_ends(&self.text), line_ends(&text), line_ends(raw));
        if (had.0 || had.1) && (has.0 && !had.0 && !brought.0 || has.1 && !had.1 && !brought.1) {
            return Err("ended a line another way".into());
        }
        let mut containers = self.containers.after(&place, op, &got);
        let (mut notes, dropped) = update_notes(&self.notes, &place, op);
        if is_set {
            let mut first_miss = place.len();
            if there.is_none() && place.len() > 1 {
                let is_missing = |n: &usize| walk(&self.tree, &place[..*n]).is_none();
                first_miss = (1..place.len()).find(is_missing).unwrap_or(place.len());
                containers.record_set(&self.containers, &place, first_miss);
            }
            if matches!(op, Op::Set { string: false, .. }) {
                for (path, kind) in &drawn.containers.0 {
                    containers.set(join(&place, path), *kind);
                }
                notes.extend(drawn.notes.iter().map(|n| Note {
                    owner: join(&place, &n.owner),
                    ..n.clone()
                }));
            }
            if there.is_none() {
                // Deleting it again leaves what was there, except that a new `[table]` stays.
                let back = edited(&text, &del_op(path), spec)
                    .map_err(|e| format!("deleting the new {path} failed: {e:?}"))?;
                let mut round = containers.clone();
                for n in first_miss..place.len() {
                    round.set(place[..n].to_vec(), ContainerKind::Implied);
                }
                let along = |v: &Value| canon_along(v, &place, &round);
                if along(&read(&back)?) != along(&self.tree) {
                    return Err(format!("deleting {path} again leaves another value"));
                }
                if let Some(why) = lost(&self.notes, &back) {
                    return Err(why);
                }
            }
        }
        if let Some(why) = lost(&notes, &text) {
            return Err(why);
        }
        if let Some(note) = dropped.iter().find(|n| text.contains(&***n)) {
            return Err(format!("kept the dropped comment {note}"));
        }
        self.notes = drop_newly_above_header(notes, &self.text, &text);
        self.containers = containers;
        self.tree = got;
        self.text = text;
        Ok(None)
    }
}

fn show(ops: &[Op]) -> String {
    let one = |op: &Op| match op {
        Op::Del { path, .. } => format!("del {path}"),
        Op::Set { path, value, .. } => format!("set {path} {value}"),
    };
    ops.iter().map(one).collect::<Vec<_>>().join(", ")
}

#[test]
fn an_edit_changes_what_it_names_and_nothing_else_and_a_batch_does_what_its_edits_do_in_turn() {
    for_each_seed(|seed, t| {
        let mut accepted = 0;
        for trial in 0..200 {
            let d = draft(t);
            if !d.want.ok {
                continue;
            }
            let tree = parse_with(&d.text, d.spec).unwrap_or_else(|e| {
                panic!("seed={seed} trial={trial}: refused: {}\n{}", e.msg, d.text)
            });
            let mut next_note = d.notes.len() + 1_000;
            let mut now = Edited {
                text: d.text.clone(),
                tree,
                notes: d.notes,
                containers: d.containers,
                spec: d.spec,
            };
            let mut ops: Vec<Op> = vec![];
            let mut stop = None;
            let mut why = None;
            for _ in 0..1 + t.pick(4) {
                let (path, segs) = target(t, &now.tree);
                let eol = if t.pick(8) == 7 {
                    t.choose(&["\n", "\r\n"])
                } else if now.text.contains("\r\n") {
                    "\r\n"
                } else {
                    "\n"
                };
                let drawn = new_value(t, d.spec, eol, next_note);
                next_note += drawn.notes.len();
                ops.push(if t.pick(3) == 2 {
                    Op::Del {
                        path,
                        if_exists: t.pick(3) == 2,
                    }
                } else {
                    Op::Set {
                        path,
                        value: drawn.raw.clone(),
                        string: t.pick(3) == 2,
                    }
                });
                // Once an edit is refused, the rest of a batch changes nothing.
                if stop.is_some() {
                    continue;
                }
                match now.step(ops.last().unwrap(), &segs, drawn) {
                    Ok(refusal) => stop = refusal,
                    Err(e) => {
                        why = Some(e);
                        break;
                    }
                }
            }
            let batch = edit::edit(d.text.as_bytes(), &ops, d.spec);
            let in_turn = match stop {
                Some(e) => Err(e),
                None => Ok(now.text.clone()),
            };
            if why.is_none() && batch != in_turn {
                why = Some("a batch differs from its edits in turn".into());
            }
            if let Some(why) = why {
                panic!(
                    "seed={seed} trial={trial}: {why}\nops: {}\ntext:\n{}\nstep:\n{}\nbatch:\n{batch:?}",
                    show(&ops),
                    d.text,
                    now.text
                );
            }
            accepted += 1;
        }
        assert!(accepted >= 50, "too few valid drafts: {accepted}");
    });
}

/// The path of every scalar in `v`, each after `at`.
fn leaves(v: &Value, at: &str, out: &mut Vec<String>) {
    match v {
        Value::Table(entries) => {
            for (name, value) in entries {
                let name = edit::dotted([&**name]);
                let dot = if at.is_empty() { "" } else { "." };
                leaves(value, &format!("{at}{dot}{name}"), out);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                leaves(item, &format!("{at}[{i}]"), out);
            }
        }
        _ => out.push(at.into()),
    }
}

#[test]
fn many_values_set_at_once_come_out_as_if_set_one_at_a_time() {
    for_each_seed(|seed, t| {
        let mut accepted = 0;
        for trial in 0..40 {
            let d = drawn(t, DraftStyle::Plain);
            if !d.want.ok {
                continue;
            }
            let place = format!("seed={seed} trial={trial}:\n{}", d.text);
            let tree = parse_with(&d.text, d.spec);
            let tree = tree.unwrap_or_else(|e| panic!("refused: {}: {place}", e.msg));
            let mut paths = vec![];
            leaves(&tree, "", &mut paths);
            if paths.len() < 2 {
                continue;
            }
            let from = t.pick(paths.len());
            let count = (2 + t.pick(99)).min(paths.len());
            let mut ops = vec![];
            let mut step = d.text.clone();
            for i in 0..count {
                let raw = t.choose(&["7", "-0.5", "true", "\"x\"", "0x1F", "1_000"]);
                let op = set_op(&paths[(from + i) % paths.len()], raw);
                let next = edited(&step, &op, d.spec);
                step = next.unwrap_or_else(|e| panic!("edit {i} refused: {e:?}: {place}"));
                ops.push(op);
            }
            let batch = edit::edit(d.text.as_bytes(), &ops, d.spec);
            assert_eq!(batch, Ok(step), "{place}");
            accepted += 1;
        }
        assert!(accepted >= 10, "too few batches: {accepted}");
    });
}

/// A document, a change to it, and the document after. `-path` deletes and `path = value` sets.
const EDITS: [(&str, &str, &str); 36] = [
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
    // The comment beside a deleted value goes with it. One on a line of its own stays.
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
    // The comment above a deleted table goes too.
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
    for (before, change, after) in EDITS {
        let got = match change.strip_prefix('-') {
            Some(gone) => delete_path(before, gone),
            None => {
                let (path, raw) = path::split_assignment(change, Spec::V1_1).unwrap();
                set_value(before, path, raw)
            }
        };
        assert_eq!(got.as_deref(), Ok(after), "{change}");
    }
    let one = |text: &str, op: Op| edited(text, &op, Spec::V1_1);
    let ok = |text: &str| Ok(text.to_string());
    assert_eq!(
        one("a = []\nb = 1\n", del_if_op("a[0]")),
        ok("a = []\nb = 1\n")
    );
    assert_eq!(one("a = 1 # drop\nb = 2\n", del_op("a")), ok("b = 2\n"));
    assert_eq!(one("a.b = 1\n", del_op("a.b")), ok(""));
    assert_eq!(one("", set_op("a", "7")), ok("a = 7\n"));
    assert_eq!(one("a = 7\n", set_op("a", "0")), ok("a = 0\n"));
    assert_eq!(one("", set_op("a.b", "1")), ok("[a]\nb = 1\n"));
    assert_eq!(one("[a]\nb = 1\n", del_op("a.b")), ok("[a]\n"));
    assert_eq!(
        one("[a.b]\n", set_op("a.c-1.x", "1")),
        ok("[a.b]\n\n[a.c-1]\nx = 1\n")
    );
    assert_eq!(
        one("[a.b]\n\n[a.c-1]\nx = 1\n", del_op("a.c-1.x")),
        ok("[a.b]\n\n[a.c-1]\n")
    );
    assert_eq!(
        one("[a.b]\nc = 1\n\n[a]\nd = 2\n", del_op("a.d")),
        ok("[a.b]\nc = 1\n\n[a]\n")
    );
    assert_eq!(
        one("a.b = 1\n", set_op("a.c.x", "1")),
        ok("a.b = 1\na.c.x = 1\n")
    );
    assert_eq!(
        one("a.b = 1\na.c.x = 1\n", del_op("a.c.x")),
        ok("a.b = 1\n")
    );
    let ops = [del_op("a.b"), set_op("a", "7"), set_op("a", "0")];
    assert_eq!(edit_text("a.b = 1\n", &ops), ok("a = 0\n"));

    // The bookkeeping of the seeded test above.
    use ContainerKind::*;
    let a = || vec![key("a")];
    let keys = |names: &[&str]| names.iter().map(|n| key(n)).collect::<Vec<_>>();
    let c_imp = Containers(vec![(a(), Implied)]);
    let c_dot = Containers(vec![(a(), Dotted)]);
    let c_items = Containers(vec![(a(), Items)]);
    assert!(c_imp.may_vanish(&a(), "{}"));
    assert!(!c_imp.may_vanish(&a(), "[]"));
    assert!(c_dot.may_vanish(&a(), "{}"));
    assert!(!c_dot.may_vanish(&a(), "[]"));
    assert!(!c_items.may_vanish(&a(), "{}"));
    assert!(c_items.may_vanish(&a(), "[]"));
    let st_note = || {
        vec![Note {
            text: "# n0;".into(),
            owner: vec![key("b")],
            kind: NoteKind::Standalone,
        }]
    };
    let kept = drop_newly_above_header(st_note(), "# n0;\n[b]\na = 1\n", "# n0;\n[b]\na = 2\n");
    assert_eq!(kept.len(), 1);
    let gone = drop_newly_above_header(st_note(), "# n0;\na = 0\n[b]\n", "# n0;\n[b]\n");
    assert!(gone.is_empty());
    let mut r_imp = c_imp.clone();
    r_imp.record_set(&c_imp, &keys(&["a", "c-1", "x"]), 2);
    assert_eq!(r_imp.kind(&keys(&["a", "c-1"])), Some(Header));
    r_imp.record_set(&c_imp, &keys(&["a", "d"]), 2);
    assert_eq!(r_imp.kind(&a()), Some(Header));
    let mut r_dot = c_dot.clone();
    r_dot.record_set(&c_dot, &keys(&["a", "c", "x"]), 2);
    assert_eq!(r_dot.kind(&keys(&["a", "c"])), Some(Dotted));

    // Implied table under a dotted ancestor still inserts dotted in the enclosing section.
    let mixed_doc = "a.b = 1\n[a.c-1.b]\n";
    let mixed_set = "a.b = 1\na.c-1.a.b = 1\n[a.c-1.b]\n";
    assert_eq!(one(mixed_doc, set_op("a.c-1.a.b", "1")), ok(mixed_set));
    assert_eq!(one(mixed_set, del_op("a.c-1.a.b")), ok(mixed_doc));
    assert_eq!(
        one(mixed_doc, set_op("a.c-1.x", "1")),
        ok("a.b = 1\na.c-1.x = 1\n[a.c-1.b]\n")
    );
    let c_mix = Containers(vec![
        (a(), Dotted),
        (keys(&["a", "c-1"]), Implied),
        (keys(&["a", "c-1", "b"]), Header),
    ]);
    let mut r_mix = c_mix.clone();
    r_mix.record_set(&c_mix, &keys(&["a", "c-1", "a", "b"]), 3);
    assert_eq!(r_mix.kind(&keys(&["a", "c-1"])), Some(Dotted));
    assert_eq!(r_mix.kind(&keys(&["a", "c-1", "a"])), Some(Dotted));
    let mut r_mix_dir = c_mix.clone();
    r_mix_dir.record_set(&c_mix, &keys(&["a", "c-1", "x"]), 3);
    assert_eq!(r_mix_dir.kind(&keys(&["a", "c-1"])), Some(Dotted));

    // Deleting the last dotted root entry makes a dotted ancestor that stays implied again.
    assert_eq!(one("a.b = 1\n[a.a]\n", del_op("a.b")), ok("[a.a]\n"));
    assert_eq!(
        one("[a.a]\n", set_op("a.b.a", "1")),
        ok("[a.a]\n\n[a.b]\na = 1\n")
    );
    assert_eq!(
        one("[a.a]\n\n[a.b]\na = 1\n", del_op("a.b.a")),
        ok("[a.a]\n\n[a.b]\n")
    );
    let c_dem = Containers(vec![(a(), Dotted), (keys(&["a", "a"]), Header)]);
    let after_aa = parse("[a.a]\n").unwrap();
    let demoted = c_dem.after(&keys(&["a", "b"]), &del_op("a.b"), &after_aa);
    assert_eq!(demoted.kind(&a()), Some(Implied));
    let mut r_dem = demoted.clone();
    r_dem.record_set(&demoted, &keys(&["a", "b", "a"]), 2);
    assert_eq!(r_dem.kind(&keys(&["a", "b"])), Some(Header));

    // Dotted insertion inside an inline table keeps the inline table replaceable and makes new
    // tables on the way dotted.
    let inl_doc = "a = {}\n";
    let inl_set = "a = { b.c = 1 }\n";
    assert_eq!(one(inl_doc, set_op("a.b.c", "1")), ok(inl_set));
    assert_eq!(one(inl_set, del_op("a.b.c")), ok(inl_doc));
    let is_conflict = |r| matches!(r, Err(Refusal::Conflict { .. }));
    assert!(is_conflict(one(inl_set, set_op("a.b", "7"))));
    assert_eq!(one(inl_set, set_op("a", "7")), ok("a = 7\n"));
    let mut r_inl = Containers::default();
    r_inl.record_set(&Containers::default(), &keys(&["a", "b", "c"]), 2);
    assert_eq!(r_inl.kind(&a()), None);
    assert_eq!(r_inl.kind(&keys(&["a", "b"])), Some(Dotted));
    assert!(r_inl.may_vanish(&keys(&["a", "b"]), "{}"));
    let after_inl = parse(inl_doc).unwrap();
    let left = r_inl.after(&keys(&["a", "b", "c"]), &del_op("a.b.c"), &after_inl);
    assert!(left.0.is_empty());
    for (doc, path) in [
        ("[a]\nx = 1\n", "a"),
        ("a.b = 1\n", "a"),
        ("[[a]]\nx = 1\n", "a[0]"),
    ] {
        assert!(is_conflict(one(doc, set_op(path, "7"))), "{path} in {doc}");
    }
}

/// Whether `prev` may stand before `next`.
fn ordered<'a>(prev: &'a [Key], next: &'a [Key]) -> bool {
    let names = |keys: &'a [Key]| keys.iter().map(|k| &*k.name);
    names(prev).le(names(next))
}

fn sections_ordered(prev: &[Part], next: &[Part]) -> bool {
    fn parts<'a>(addr: &'a [Part]) -> impl Iterator<Item = (&'a str, usize)> {
        addr.iter().map(|p| (&*p.key, p.index.unwrap_or(0)))
    }
    parts(prev).le(parts(next))
}

fn value_keys_sorted(value: &cst::Value) -> bool {
    match &value.shape {
        Shape::Scalar => true,
        Shape::Array(c) => c.items.iter().all(|i| value_keys_sorted(&i.value)),
        Shape::Inline(c) => {
            c.items.windows(2).all(|w| ordered(&w[0].keys, &w[1].keys))
                && c.items.iter().all(|i| value_keys_sorted(&i.value))
        }
    }
}

fn order_error(text: &str, spec: Spec) -> Option<&'static str> {
    if check_with(text, spec).is_err() {
        return Some("invalid toml");
    }
    let doc = cst::parse(text, spec);
    for (i, section) in doc.sections.iter().enumerate() {
        if i > 1 && !sections_ordered(&doc.sections[i - 1].addr, &section.addr) {
            return Some("sections out of order");
        }
        let mut prev: Option<&[Key]> = None;
        for line in &section.lines {
            let Line::Entry(entry) = line else { continue };
            if prev.is_some_and(|p| !ordered(p, &entry.keys)) {
                return Some("keys out of order");
            }
            if !value_keys_sorted(&entry.value) {
                return Some("inline table keys out of order");
            }
            prev = Some(&entry.keys);
        }
    }
    None
}

/// The rule of layout that formatted `text` breaks.
fn untidy(text: &str, sorted: bool, spec: Spec) -> Option<&'static str> {
    let mut blank = true;
    // The quote of a string on several lines that is still open.
    let mut open = None;
    for row in text.split_terminator('\n') {
        if open.is_none() {
            if row.is_empty() && blank {
                return Some("two blank lines");
            }
            blank = row.is_empty();
        } else {
            blank = false;
        }
        let b = row.as_bytes();
        let mut j = 0;
        let mut quote = None;
        while j < b.len() {
            let c = b[j];
            let triple = b.get(j + 1) == Some(&c) && b.get(j + 2) == Some(&c);
            if open.or(quote) == Some(b'"') && c == b'\\' && j + 1 < b.len() {
                j += 2;
                continue;
            }
            if open.is_some() {
                if open == Some(c) && triple {
                    while b.get(j + 3) == Some(&c) {
                        j += 1;
                    }
                    open = None;
                    j += 3;
                    continue;
                }
            } else if quote.is_some() {
                if quote == Some(c) {
                    quote = None;
                }
            } else if c == b'#' {
                break;
            } else if matches!(c, b'"' | b'\'') {
                if triple {
                    open = Some(c);
                    j += 3;
                    continue;
                }
                quote = Some(c);
            }
            j += 1;
        }
        if open.is_none() && row.ends_with([' ', '\t', '\r']) {
            return Some("space at the end of a line");
        }
    }
    if !text.is_empty() && (blank || !text.ends_with('\n')) {
        return Some("does not end with one line end");
    }
    if sorted {
        order_error(text, spec)
    } else {
        None
    }
}

#[test]
fn formatting_keeps_the_value_and_every_comment_is_tidy_and_formatting_again_changes_nothing() {
    for_each_seed(|seed, t| {
        for trial in 0..200 {
            let d = draft(t);
            let style = Style {
                indent: t.pick(9),
                sort: t.flip(),
            };
            let format = |text: &str| fmt::format(text.as_bytes(), style, d.spec).ok();
            let first = format(&d.text);
            let again = first.as_deref().and_then(format);
            let why = match &first {
                None => d.want.ok.then(|| "refused a good document".to_string()),
                Some(_) if !d.want.ok => Some("formatted a bad document".into()),
                Some(text) => {
                    let before = parse_with(&d.text, d.spec).unwrap();
                    let after = parse_with(text, d.spec).unwrap_or(Value::Bool(true));
                    if canon(&before) != canon(&after) {
                        Some("changed the value".into())
                    } else if !style.sort && encode_json(&before, true) != encode_json(&after, true)
                    {
                        Some("changed the order".into())
                    } else if first != again {
                        Some("not the same twice".into())
                    } else {
                        let untidy = || untidy(text, style.sort, d.spec).map(String::from);
                        lost(&d.notes, text).or_else(untidy)
                    }
                }
            };
            if let Some(why) = why {
                panic!(
                    "seed={seed} trial={trial}: {why}\ntext:\n{}\nfirst:\n{first:?}\nagain:\n{again:?}",
                    d.text
                );
            }
        }
    });
}

/// How far to indent, whether to sort, a document, and the document formatted.
const LAYOUTS: [(usize, bool, &str, &str); 12] = [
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
    for (indent, sort, before, after) in LAYOUTS {
        assert_eq!(format_with(before, indent, sort).as_deref(), Ok(after));
    }
    // TOML 1.0 has no room for a line end between an inline table's members, only inside their
    // values.
    let style = Style {
        indent: 2,
        sort: false,
    };
    assert_eq!(
        fmt::format(b"t = {a = [\n1,\n2\n], b = 3}\n", style, Spec::V1_0).as_deref(),
        Ok("t = { a = [\n  1,\n  2,\n], b = 3 }\n")
    );
    let sorted = |text| untidy(text, true, Spec::V1_1);
    assert_eq!(sorted("k1 = {\nk0 = 1,\n}\n"), None);
    let keys = Some("keys out of order");
    assert_eq!(sorted("k1 = 1\nk0 = 1\n"), keys);
    assert_eq!(sorted("k1 = 1 # n0; = \"\"\"\nk0 = 0\n"), keys);
    assert_eq!(sorted("k1 = \"\"\"\nk0 = 0\n\"\"\"\n"), None);
    let kept = untidy("k1 = 1\r\n", false, Spec::V1_1);
    assert_eq!(kept, Some("space at the end of a line"));
    assert_eq!(sorted("b = 1\na = 2\n"), keys);
    assert_eq!(sorted("a = 1\nb = 2\n"), None);
    assert_eq!(sorted("'b' = 1\na = 2\n"), keys);
    assert_eq!(sorted("\"a-1\" = 1\na.b = 2\n"), keys);
    assert_eq!(sorted("a.b = 1\n\"a-1\" = 2\n"), None);
    assert_eq!(sorted("\"\\u00e9\" = 1\n\"\\u0061\" = 2\n"), keys);
    let inline = Some("inline table keys out of order");
    assert_eq!(sorted("t = { b = 1, a = 2 }\n"), inline);
    assert_eq!(sorted("t = {\nb = 1,\na = 2,\n}\n"), inline);
    assert_eq!(sorted("t = [{ b = 1, a = 2 }]\n"), inline);
    assert_eq!(sorted("t = { a = 1, b = 2 }\n"), None);
    let sections = Some("sections out of order");
    assert_eq!(sorted("[z]\na = 1\n\n[a]\nb = 1\n"), sections);
    assert_eq!(sorted("[c]\n\n[[l]]\n\n[l.t]\n\n[[l]]\n\n[z]\n"), None);
}

/// Nested arrays of tables, for the readers that follow a path and those that do not.
const NESTED_AOT_DOC: &str = "[[a]]\n[[a.b]]\nx = 1\n[[a.b]]\nx = 2\n[[a.b.c]]\nz = 9\n[[a]]\n[[a.b]]\nx = 3\n[[a.b]]\nx = 4\n";
const NESTED_AOT_JSON: &str =
    "{\"a\":[{\"b\":[{\"x\":1},{\"x\":2,\"c\":[{\"z\":9}]}]},{\"b\":[{\"x\":3},{\"x\":4}]}]}";

/// Small documents, and what reading each gives: its value, or where its mistake is and what it
/// is.
const SMALL: [(&str, &str); 65] = [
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
    for (text, want) in SMALL {
        let got = match parse(text) {
            Ok(v) => encode_json(&v, false),
            Err(e) => format!("{}:{} {}", e.line, e.col, e.msg),
        };
        assert_eq!(got, want, "{text}");
        assert_eq!(odd_one_out(text, Spec::V1_1, &[]), None, "{text}");
    }
}

/// Every reader and `edit` refuse `a = bad` as many bytes into `bad` as its row says.
#[track_caller]
fn refused(rows: &[(&str, usize)], spec: Spec) {
    for &(bad, at) in rows {
        let src = format!("a = {bad}");
        let got = parse_with(&src, spec).err().map(|e| e.offset);
        assert_eq!(got, Some(at + 4), "{bad}");
        assert_eq!(odd_one_out(&src, spec, &[]), None, "{bad}");
        let want_set = if bad.is_empty() { 0 } else { at + 2 };
        match edited("a = 0", &set_op("b", &format!("  {bad}")), spec) {
            Err(Refusal::Parse(e)) => assert_eq!(e.offset, want_set, "{bad}"),
            other => panic!("{bad}: {other:?}"),
        }
    }
}

#[test]
fn each_scalar_reads_as_its_row_says_and_the_rest_are_refused_where_their_row_says() {
    for spec in [Spec::V1_0, Spec::V1_1] {
        for (raw, kind, value) in GOOD {
            let (_, tagged) = shown(kind, value);
            let doc = parse_with(format!("a = {raw}"), spec).unwrap();
            assert_eq!(encode_json(&doc, true), format!("{{\"a\":{tagged}}}"));
            // Of the getters, only the one for its type gives the value back.
            let got = [
                doc.get_str("a").map(|v| Value::Str(v.to_owned().into())),
                doc.get_int("a").map(Value::Int),
                doc.get_float("a").map(Value::Float),
                doc.get_bool("a").map(Value::Bool),
                doc.get_time("a").map(|(raw, kind)| Value::Time {
                    raw: raw.to_owned().into(),
                    kind,
                }),
            ];
            let got: String = got.iter().flatten().map(|v| encode_json(v, true)).collect();
            assert_eq!(got, tagged);
            assert_eq!(doc.get_table("a"), None);
            assert_eq!(doc.get_array("a"), None);
        }
        for (raw, kind, value) in NEW {
            let (_, tagged) = shown(kind, value);
            let got = parse_with(format!("a = {raw}"), spec).ok();
            let want = (spec == Spec::V1_1).then(|| format!("{{\"a\":{tagged}}}"));
            assert_eq!(got.map(|v| encode_json(&v, true)), want);
        }
        refused(&BAD, spec);
        refused(&OPEN, spec);
    }
    let nest = parse("t = {a = 1}\nl = [1]").unwrap();
    assert_eq!(
        text_of(nest.get_table("t")),
        "{\"a\":{\"type\":\"integer\",\"value\":\"1\"}}"
    );
    assert_eq!(nest.get_table("l"), None);
    assert_eq!(nest.get_array("l"), Some(&[Value::Int(1)][..]));
    assert_eq!(nest.get_array("t"), None);
}

/// `core` inside `n` pairs of `open` and `shut`.
fn nested(open: &str, core: &str, shut: &str, n: usize) -> String {
    format!("{}{core}{}", open.repeat(n), shut.repeat(n))
}

#[test]
fn documents_and_paths_nest_64_levels_deep_and_no_deeper() {
    for n in 60..70 {
        // An array of tables is two levels: the array, and the table in it.
        let header = |i| format!("[[{}]]\n", nested("a.", "a", "", i));
        let lists: String = (0..n / 2).map(header).collect();
        let dotted = format!("{{{}}}", nested("a.", "a = 1", "", 30));
        for (text, deep) in [
            (format!("a = {}", nested("[", "", "]", n)), n),
            (format!("a = {}", nested("[", "1", "]", n)), n),
            (format!("a = {}", nested("{a=", "1", "}", n)), n),
            (format!("a = {}", nested("{a=", &dotted, "}", n - 31)), n),
            (format!("{} = 1", nested("a.", "a", "", n - 1)), n),
            (format!("[{}]", nested("a.", "a", "", n - 1)), n),
            (format!("[[{}]]", nested("a.", "a", "", n - 2)), n),
            (format!("{lists}k = 1"), n / 2 * 2),
        ] {
            assert_eq!(parse(&text).is_ok(), deep <= 64, "{text}");
            assert_eq!(odd_one_out(&text, Spec::V1_1, &[]), None, "{text}");
        }
        for path in [nested("a.", "a", "", n), format!("a{}", "[0]".repeat(n))] {
            let assignment = format!("{path}=1");
            let split = path::split_assignment(&assignment, Spec::V1_1);
            if n > 64 {
                assert!(parse_segments(&path).is_err(), "depth {n}: {path}");
                assert_eq!(split.unwrap_err().msg, "path is too deep");
            } else {
                assert_eq!(segs(&path).len(), n + 1);
                assert_eq!(split, Ok((&*path, "1")));
            }
        }
    }
}

/// `a = raw` reads as `want` in every reader, or is refused by all where `want` is None.
fn misread(raw: &str, spec: Spec, want: Option<String>) -> Option<String> {
    let text = format!("a = {raw}");
    let got = parse_with(&text, spec).ok().map(|v| encode_json(&v, true));
    if got != want {
        return Some(format!("read {got:?}, not {want:?}"));
    }
    odd_one_out(&text, spec, &[])
}

#[test]
fn a_date_a_time_or_both_reads_exactly_when_its_fields_are_on_the_calendar_and_the_clock() {
    for_each_seed(|seed, t| {
        for trial in 0..500 {
            let spec = if t.flip() { Spec::V1_0 } else { Spec::V1_1 };
            let year = t.choose(&["2023", "0000", "0004", "1900", "2000", "9999"]);
            let y: u32 = year.parse().unwrap();
            let m = if t.flip() { t.pick(14) } else { 2 };
            let d = t.choose(&[1, 0, 28, 29, 30, 31, 32]);
            let h = t.choose(&[12, 0, 23, 24]);
            let n = t.choose(&[30, 0, 59, 60]);
            let s = t.choose(&[30, 0, 59, 60, 61]);
            let (oh, om) = (t.choose(&[7, 0, 14, 23, 24]), t.choose(&[30, 0, 59, 60]));
            let (plus, minus) = (format!("+{oh:02}:{om:02}"), format!("-{oh:02}:{om:02}"));
            let zone = t.choose(&["", "Z", "z", &plus, &minus]);
            let part = t.choose(&["", ".5", ".123456789012", "."]);
            let short = t.pick(8) == 7;
            let what = t.pick(6);
            let (dated, timed) = (what != 5, what != 4);
            let mut head = String::new();
            if dated {
                head = format!("{year}-{m:02}-{d:02}");
            }
            if dated && timed {
                head.push_str(t.choose(&["T", "t", " "]));
            }
            if timed {
                head.push_str(&format!("{h:02}:{n:02}"));
            }
            let tail = match (timed, short) {
                (false, _) => String::new(),
                (true, true) => part.into(),
                (true, false) => format!(":{s:02}{part}"),
            };

            let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
            let last = match m {
                2 => 28 + i32::from(leap),
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            let far = zone.len() > 1;
            // Second 60 ends a month in UTC. Without a date or an offset, some date or offset
            // could make it so.
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let utc = h * 60 + n - if far { sign * (oh * 60 + om) } else { 0 };
            let ends = if !dated {
                true
            } else if zone.is_empty() {
                d == 1 || d == last
            } else {
                (d == last && utc == 1439) || (d == 1 && utc == -1)
            };
            let day = (1..=12).contains(&m) && (1..=last).contains(&d);
            let seconds = if short {
                spec == Spec::V1_1 && part.is_empty()
            } else {
                part != "." && (s < 60 || (s == 60 && ends))
            };
            let clock = h < 24 && n < 60 && seconds;
            let zoned = zone.is_empty() || (dated && timed && (!far || (oh < 24 && om < 60)));
            let good = (!dated || day) && (!timed || clock) && zoned;
            let kind = match (dated, timed, zone) {
                (_, false, _) => "date-local",
                (false, ..) => "time-local",
                (_, _, "") => "datetime-local",
                _ => "datetime",
            };
            let raw = format!("{head}{tail}{zone}");
            let value = if timed && short {
                format!("{head}:00{zone}")
            } else {
                raw.clone()
            };
            let want = good.then(|| format!("{{\"a\":{}}}", shown(kind, &value).1));
            if let Some(why) = misread(&raw, spec, want) {
                panic!("seed={seed} trial={trial}: {why}\nraw: {raw}");
            }
        }
    });
}

/// Where digits, each pair with at most one underscore between, stop. None where no digit stands.
fn digits(s: &[u8], from: usize, base: u32) -> Option<usize> {
    let digit = |at: usize| s.get(at).is_some_and(|b| char::from(*b).is_digit(base));
    if !digit(from) {
        return None;
    }
    let mut at = from + 1;
    loop {
        if digit(at) {
            at += 1;
        } else if s.get(at) == Some(&b'_') && digit(at + 1) {
            at += 2;
        } else {
            return Some(at);
        }
    }
}

/// The type and value TOML gives `text`, by its grammar for numbers. None where it has none.
fn number(text: &str) -> Option<(&'static str, String)> {
    let s = text.as_bytes();
    let clean = text.replace('_', "");
    for (head, base) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if text.starts_with(head) {
            if digits(s, 2, base)? != s.len() {
                return None;
            }
            let v = i64::from_str_radix(&clean[2..], base).ok()?;
            return Some(("integer", v.to_string()));
        }
    }
    let from = usize::from(text.starts_with(['+', '-']));
    let mut at = digits(s, from, 10)?;
    if s[from] == b'0' && at > from + 1 {
        return None;
    }
    let whole = at == s.len();
    if s.get(at) == Some(&b'.') {
        at = digits(s, at + 1, 10)?;
    }
    if matches!(s.get(at), Some(b'e' | b'E')) {
        at += 1;
        at += usize::from(matches!(s.get(at), Some(b'+' | b'-')));
        at = digits(s, at, 10)?;
    }
    if at != s.len() {
        return None;
    }
    let bare = clean.strip_prefix('+').unwrap_or(&clean);
    if whole {
        let v: i64 = bare.parse().ok()?;
        return Some(("integer", v.to_string()));
    }
    let x: f64 = bare.parse().ok()?;
    Some(("float", encode_json(&Value::Float(x), false)))
}

#[test]
fn a_number_reads_exactly_when_toml_s_grammar_gives_it_a_value_and_as_that_value() {
    let bits = [
        "1",
        "0",
        "9",
        "_",
        ".",
        "e",
        "E",
        "+",
        "-",
        "0x",
        "0o",
        "0b",
        "a",
        "F",
        "7",
        "x",
        "00",
        "123456789",
        "9223372036854775807",
        "9223372036854775808",
        "7fffffffffffffff",
        "8000000000000000",
        "e-3",
        ".25",
    ];
    for_each_seed(|seed, t| {
        for trial in 0..750 {
            let mut raw = t.choose(&["", "+", "-", ""]).to_string();
            if t.pick(3) == 2 {
                // A float long and large enough for a quick way of reading it to round wrong.
                raw.push_str(&format!("{}.", t.pick(10)));
                for _ in 0..1 + t.pick(18) {
                    raw.push_str(&t.pick(10).to_string());
                }
                raw.push_str(&format!("e{}", t.span(-45, 45)));
            } else {
                for _ in 0..1 + t.pick(6) {
                    raw.push_str(t.choose(&bits));
                }
            }
            let want = number(&raw).map(|(kind, value)| {
                let (_, tagged) = shown(kind, &value.replace('"', ""));
                format!("{{\"a\":{tagged}}}")
            });
            if let Some(why) = misread(&raw, Spec::V1_1, want) {
                panic!("seed={seed} trial={trial}: {why}\nraw: {raw}");
            }
        }
    });
}

#[test]
fn the_short_forms_read_toml_1_1_with_default_options() {
    let text = "b = 12:30\na = [1, {c = 'x'}]\n";
    let whole = encode_json(&parse_with(text, Spec::V1_1).unwrap(), true);
    let item = "{\"type\":\"string\",\"value\":\"x\"}";
    assert_eq!(encode_json(&parse(text).unwrap(), true), whole);
    check(text).unwrap();
    assert!(check("a =").is_err());
    assert_eq!(select_segments(text, &[key("a"), key("9")]), None);
    let first = [key("a"), Seg::Index(i64::MIN)];
    assert_eq!(select_segments(text, &first), None);
    let path = segs("a[1].c");
    let by_names = select_segments(text, &segs("a.1.c"));
    assert_eq!(text_of(by_names.as_ref()), item);
    assert_eq!(text_of(select_segments(text, &path).as_ref()), item);
    let queried = query(&parse(text).unwrap(), "a[-1].c");
    assert_eq!(text_of(queried.as_ref()), item);
    let mut out = vec![];
    let found = parse::select_json(text.as_bytes(), &path, Spec::V1_1, false, &mut out);
    assert_eq!(found, Ok(true));
    parse::to_json(text.as_bytes(), Spec::V1_1, false, &mut out).unwrap();
    let json = encode_json(&parse(text).unwrap(), false);
    assert_eq!(String::from_utf8(out).unwrap(), format!("\"x\"{json}"));
    let set = Ok("b = 12:30\na = [1, {c = \"y\"}]\n".to_string());
    assert_eq!(set_value(text, "a[1].c", "\"y\""), set);
    assert_eq!(edit_text(text, &[set_string_op("a[1].c", "y")]), set);
    let without = delete_path(text, "b");
    assert_eq!(without.as_deref(), Ok("a = [1, {c = 'x'}]\n"));
    assert_eq!(edit_text(text, &[del_if_op("z")]).as_deref(), Ok(text));
    assert_eq!(format(text), format_with(text, 2, false));
    assert!(format_with(text, 64, false).is_ok());
    let _world = world::enter(world::Stdout::Capture);
    world::feed(text);
    assert_eq!(exec(&["fmt", "--indent", "65"]), 2);
    // Invalid input is reported before the malformed path `a[` (the value `1` is valid).
    match set_value("a = [", "a[", "1") {
        Err(Refusal::Parse(e)) => assert_eq!(e.msg, "unterminated array"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn seeking_a_selected_path_agrees_with_reading_the_whole_document() {
    for (text, path) in [
        ("[[items]]\nname =", "items[-1].name"),
        (
            "[[items]]\nname = 1\n[[items]]\nname = \"plain\"\n",
            "items[-1].name",
        ),
        ("a = []\n[[a]]\n", "a"),
    ] {
        assert_eq!(odd_one_out(text, Spec::V1_1, &segs(path)), None);
    }
    check(NESTED_AOT_DOC).unwrap();
    assert_eq!(json_of(NESTED_AOT_DOC), NESTED_AOT_JSON);
    for path in ["a[1].b[1].x", "a[0].b[-1].x"] {
        assert_eq!(odd_one_out(NESTED_AOT_DOC, Spec::V1_1, &segs(path)), None);
    }
}
