//! Runs one operation over a file, for timing from outside:
//! `throughput compile|find|replace|lines FILE PATTERN TEMPLATE`.
//!
//! `replace` is what `bsed` and `blood-sd` do for a pattern with groups: the DFA finds the spans
//! and the ordered engine recovers the groups of each. `lines` asks for each line whether it
//! matches.
use heme_regex::{
    CompileOptions, Matcher, Scratch, captures_bytes, expand_template_into, parse_unicode,
    pike_from_parsed,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mode, file, pattern, template] = &args[..] else {
        eprintln!("usage: throughput compile|find|replace|lines FILE PATTERN TEMPLATE");
        std::process::exit(2);
    };
    let text = std::fs::read(file).unwrap();
    let parsed = parse_unicode(pattern).unwrap();
    let options = CompileOptions::default();
    let matcher = Matcher::from_parsed(&parsed, options).unwrap();
    let (mut spans, mut sc) = (vec![], Scratch::new());
    let n = match &mode[..] {
        "compile" => (0..1000)
            .filter(|_| {
                let p = parse_unicode(pattern).unwrap();
                Matcher::from_parsed(&p, options).is_ok()
            })
            .count(),
        "find" => {
            matcher.find_all_bytes_into_scratch(&text, &mut sc, &mut spans);
            spans.len()
        }
        "replace" => {
            matcher.find_all_bytes_into_scratch(&text, &mut sc, &mut spans);
            let pike = pike_from_parsed(&parsed).unwrap();
            let mut work = pike.work();
            let mut out = Vec::with_capacity(text.len() * 2);
            let mut at = 0;
            for s in &spans {
                out.extend_from_slice(&text[at..s.lo]);
                let caps = captures_bytes(&pike, &mut work, &text, s.lo).unwrap();
                expand_template_into(template, &text, &caps, &mut out);
                at = s.hi;
            }
            out.extend_from_slice(&text[at..]);
            out.len()
        }
        _ => text
            .split(|b| *b == b'\n')
            .filter(|l| matcher.is_match_bytes_at_scratch(l, 0, &mut sc))
            .count(),
    };
    println!("{n}");
}
