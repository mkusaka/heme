//! `hjq` lays out `.` without building values and drops the members a query never reads. Binding
//! the input first turns both off, so the two forms must agree on every document, good or bad.
use std::io::Write;
use std::process::{Command, Stdio};

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.next(of.len())]
    }
}

const SCALARS: &[&str] = &[
    "0",
    "-0",
    "-0.0",
    "1.50",
    "1e5",
    "1E-7",
    "123456789012345678901",
    "true",
    "false",
    "null",
    "\"\"",
    "\"é\"",
    "\"a\\\"\\\\\\n\"",
    "\"\\u00e9\\/\"",
    "\"\\ud83d\\ude00\"",
    "\"\x7f\"",
    "[]",
    "{}",
];
const NAMES: &[&str] = &["\"a\"", "\"b\"", "\"c\"", "\"\\u0061\"", "\"é\"", "\"\""];
const BAD: &[&str] = &[
    "nan",
    "tru",
    "01",
    "1.",
    "\"\\x\"",
    "\"\t\"",
    "\"\\ud800\"",
    "}",
    "]",
    ",",
    ":",
    "[1 2]",
    "{\"a\" 1}",
    "{\"a\":1,}",
    "\"open",
];

fn document(r: &mut Rng, depth: usize, bad: bool) -> String {
    let ws = |r: &mut Rng| r.pick(&["", "", " ", "\n", "\t"]).to_string();
    if bad && r.next(12) == 0 {
        return r.pick(BAD).into();
    }
    match r.next(if depth == 0 { 1 } else { 3 }) {
        0 => r.pick(SCALARS).into(),
        1 => {
            let n = r.next(4);
            let items: Vec<_> = (0..n)
                .map(|_| ws(r) + &document(r, depth - 1, bad))
                .collect();
            format!("[{}{}]", items.join(","), ws(r))
        }
        _ => {
            // Past sixteen members the duplicate check changes its method.
            let n = if r.next(20) == 0 { 30 } else { r.next(5) };
            let mut items = vec![];
            for i in 0..n {
                let name = if n == 30 && r.next(30) > 0 {
                    format!("\"k{i}\"")
                } else {
                    r.pick(NAMES).into()
                };
                let (a, b) = (ws(r), ws(r));
                items.push(format!(
                    "{a}{name}{b}:{}{}",
                    ws(r),
                    document(r, depth - 1, bad)
                ));
            }
            format!("{{{}{}}}", items.join(","), ws(r))
        }
    }
}

fn run(args: &[&str], filter: &str, input: &str) -> (Option<i32>, String, String) {
    let mut p = Command::new(env!("CARGO_BIN_EXE_hjq"))
        .args(args)
        .arg(filter)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = p.wait_with_output().unwrap();
    let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn fast_paths_agree_with_the_evaluator() {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let filters = [
        ".",
        ".",
        ".",
        ".a",
        ".a.b",
        ".a?",
        "{a, x: .b.c}",
        "select(.a) | {b}",
        ".a | .b, .c",
        "if .a then .b else .a.c end",
        "[.a, .b.a]",
        "select(.a == 1) | .b",
        ".a.b | length",
        "{(.a | tostring): .b}",
        "-(.a)",
        ".a + .b",
        "select(.b.a)",
        "empty",
        "[.a[]?]",
    ];
    let options = [
        &["-c"][..],
        &["-c"],
        &[],
        &["--tab"],
        &["-e"],
        &["--indent", "1"],
        &["-r"],
    ];
    for round in 0..300 {
        let bad = round % 2 == 0;
        let mut input = String::new();
        for _ in 0..r.next(12) {
            input += &document(&mut r, 3, bad);
            input += r.pick(&["\n", "\n", " ", "\n\n"]);
        }
        let filter = filters[r.next(filters.len())];
        let args = options[r.next(options.len())];
        let fast = run(args, filter, &input);
        let slow = run(args, &format!(". as $doc | {filter}"), &input);
        assert_eq!(fast, slow, "{args:?} {filter} on {input:?}");
    }
}
