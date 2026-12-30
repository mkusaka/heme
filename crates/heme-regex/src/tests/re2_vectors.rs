//! `pkg/regex/re2_vectors_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
#[allow(unused_imports)]
use crate::tests_aho_word_list::*;
#[allow(unused_imports)]
use crate::tests_bitstate::*;
#[allow(unused_imports)]
use crate::tests_compile_options::*;
#[allow(unused_imports)]
use crate::tests_fast_lit::*;
#[allow(unused_imports)]
use crate::tests_l2_regex_fast::*;
#[allow(unused_imports)]
use crate::tests_parse_bounds::*;
#[allow(unused_imports)]
use crate::tests_pcre_parse::*;
#[allow(unused_imports)]
use crate::tests_pcre_prefilter::*;
#[allow(unused_imports)]
use crate::tests_pike_perf::*;
#[allow(unused_imports)]
use crate::tests_posix_dialect::*;
#[allow(unused_imports)]
use crate::tests_regex_literal::*;
#[allow(unused_imports)]
use crate::tests_regex_offset_sink::*;
#[allow(unused_imports)]
use crate::tests_regex_pcre::*;
#[allow(unused_imports)]
use crate::tests_regex_pike::*;
#[allow(unused_imports)]
use crate::tests_regex_prefilter::*;
#[allow(unused_imports)]
use crate::tests_regex_run::*;
#[allow(unused_imports)]
use crate::tests_regex_teddy::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_ucd_scripts::*;
#[allow(unused_imports)]
use crate::tests_unicode16_props::*;
#[allow(unused_imports)]
use crate::tests_v014_parity::*;
#[allow(unused_imports)]
use crate::tests_v015_regex_parity::*;
#[allow(unused_imports)]
use crate::tests_v016_bytes::*;
#[allow(unused_imports)]
use crate::tests_v016_pcre_regex::*;
#[allow(unused_imports)]
use crate::tests_v017_issue250::*;
#[allow(unused_imports)]
use crate::tests_v018_regex_fix::*;
#[allow(unused_imports)]
use crate::tests_word_boundary::*;

#[derive(Clone, Debug)]
pub(crate) struct Re2StrCase {
pub(crate) input: Str,
pub(crate) want: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Re2SpanCase {
pub(crate) input: Str,
pub(crate) want: Str,
}

pub(crate) fn assert_full(pattern: &str, cases: &[Re2StrCase]) -> Result<(), Refused> {
let m: Matcher = Matcher::compile(pattern, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for c in cases.iter() {
assert!(matches_bytes(&m, c.input.as_bytes()) == c.want);
}
Ok(())
}

pub(crate) fn assert_search(pattern: &str, cases: &[Re2StrCase]) -> Result<(), Refused> {
let m: Matcher = Matcher::compile(pattern, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for c in cases.iter() {
assert!(is_match(&m, &c.input) == c.want);
}
Ok(())
}

pub(crate) fn assert_pike_spans(pattern: &str, cases: &[Re2SpanCase]) -> Result<(), Refused> {
let m: Matcher = Matcher::compile(pattern, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for c in cases.iter() {
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes(&m, c.input.as_bytes())), &*c.want);
}
Ok(())
}

pub(crate) fn dns_label_oracle(d: &[u8]) -> bool {
if d.is_empty() || d.len() > 63 {
return false;
}
let first: u8 = d[0];
if !((first >= b'a' && first <= b'z') || (first >= b'0' && first <= b'9')) {
return false;
}
for i in 1..d.len() as u64 {
let b: u8 = d[i as usize];
if !((b >= b'a' && b <= b'z') || (b >= b'0' && b <= b'9') || b == b'-') {
return false;
}
}
true
}

#[test]
fn re2_full_input_matching_anchors_the_whole_input_without_crossing_lf() {
rt::testing::check(|| {
assert_full("alpha.*", &[Re2StrCase { input: Str::lit("alpha"), want: true }, Re2StrCase { input: Str::lit("alphabet"), want: true }, Re2StrCase { input: Str::lit("beta"), want: false }, Re2StrCase { input: Str::lit("xalphabet"), want: false }, Re2StrCase { input: Str::lit("alpha\n"), want: false }])?;
assert_full(".*token.*", &[Re2StrCase { input: Str::lit("token"), want: true }, Re2StrCase { input: Str::lit("one token here"), want: true }, Re2StrCase { input: Str::lit("tokn"), want: false }, Re2StrCase { input: Str::lit("token\n"), want: false }])?;
assert_full(".*", &[Re2StrCase { input: Str::new(), want: true }, Re2StrCase { input: Str::lit("/"), want: true }, Re2StrCase { input: Str::lit("a\nb"), want: false }])?;
assert_full("^/$", &[Re2StrCase { input: Str::lit("/"), want: true }, Re2StrCase {
input: Str::lit("//"),
want: false
}])?;
assert_full("^/items$", &[Re2StrCase { input: Str::lit("/items"), want: true }, Re2StrCase { input: Str::lit("/items/"), want: false }])?;
assert_full("^/docs/my%20file%20v2$", &[Re2StrCase { input: Str::lit("/docs/my%20file%20v2"), want: true }, Re2StrCase { input: Str::lit("/docs/my file v2"), want: false }, Re2StrCase { input: Str::lit("x/docs/my%20file%20v2"), want: false }])?;
Ok(())
});
}

#[test]
fn re2_header_metric_label_and_route_prefix_and_exact_vectors() {
rt::testing::check(|| {
assert_search("^x-example-", &[Re2StrCase { input: Str::lit("x-example-"), want: true }, Re2StrCase { input: Str::lit("x-example-tier"), want: true }, Re2StrCase { input: Str::lit("x-example-trace-id"), want: true }, Re2StrCase { input: Str::lit("x-example"), want: false }, Re2StrCase { input: Str::lit("X-EXAMPLE-tier"), want: false }, Re2StrCase { input: Str::lit("prefix-x-example-tier"), want: false }])?;
assert_full(r"^svc\.(edge|core)\.requests_open$", &[Re2StrCase { input: Str::lit("svc.edge.requests_open"), want: true }, Re2StrCase { input: Str::lit("svc.core.requests_open"), want: true }, Re2StrCase { input: Str::lit("svcXedge.requests_open"), want: false }, Re2StrCase { input: Str::lit("svc.edgeXrequests_open"), want: false }, Re2StrCase { input: Str::lit("svc.batch.requests_open"), want: false }, Re2StrCase { input: Str::lit("svc.edge.requests_done"), want: false }, Re2StrCase { input: Str::lit("xsvc.edge.requests_open"), want: false }, Re2StrCase { input: Str::lit("svc.edge.requests_open.extra"), want: false }])?;
assert_search(r"^(cache|queue|worker|store)\.", &[Re2StrCase { input: Str::lit("cache.hits_total"), want: true }, Re2StrCase { input: Str::lit("queue.depth"), want: true }, Re2StrCase { input: Str::lit("worker."), want: true }, Re2StrCase { input: Str::lit("store.bytes"), want: true }, Re2StrCase { input: Str::lit("cacheXhits_total"), want: false }, Re2StrCase { input: Str::lit("timer.ticks_total"), want: false }, Re2StrCase { input: Str::lit("xcache.hits_total"), want: false }, Re2StrCase { input: Str::lit("cache"), want: false }, Re2StrCase { input: Str::lit("Store.bytes"), want: false }])?;
assert_full("^[a-z0-9][a-z0-9-]{0,62}$", &[Re2StrCase { input: Str::lit("a"), want: true }, Re2StrCase { input: Str::lit("0"), want: true }, Re2StrCase { input: Str::lit("a-b"), want: true }, Re2StrCase { input: Str::lit("a-"), want: true }, Re2StrCase { input: Str::new(), want: false }, Re2StrCase { input: Str::lit("-a"), want: false }, Re2StrCase { input: Str::lit("A"), want: false }, Re2StrCase { input: Str::lit("a_b"), want: false }, Re2StrCase { input: Str::lit("a.b"), want: false }])?;
assert_full("^pool-example-(n[0-9]{1,2}|node[0-9])$", &[Re2StrCase { input: Str::lit("pool-example-n0"), want: true }, Re2StrCase { input: Str::lit("pool-example-n01"), want: true }, Re2StrCase { input: Str::lit("pool-example-n16"), want: true }, Re2StrCase { input: Str::lit("pool-example-n99"), want: true }, Re2StrCase { input: Str::lit("pool-example-node1"), want: true }, Re2StrCase { input: Str::lit("pool-example-node9"), want: true }, Re2StrCase { input: Str::lit("pool-example-n100"), want: false }, Re2StrCase { input: Str::lit("pool-example-node10"), want: false }, Re2StrCase { input: Str::lit("pool-other-n1"), want: false }, Re2StrCase { input: Str::lit("xpool-example-n1"), want: false }, Re2StrCase { input: Str::lit("pool-example-n1x"), want: false }])?;
assert_full(r"^/[^/]+/[^/]+\.tar/meta/sum$", &[Re2StrCase { input: Str::lit("/team/pkg.tar/meta/sum"), want: true }, Re2StrCase { input: Str::lit("/a/b.tar/meta/sum"), want: true }, Re2StrCase { input: Str::lit("/team/pkgXtar/meta/sum"), want: false }, Re2StrCase { input: Str::lit("/team/pkg.tar/meta/sum?fmt=hex"), want: false }, Re2StrCase { input: Str::lit("/team/pkg/meta/sum"), want: false }, Re2StrCase { input: Str::lit("/team/a/b.tar/meta/sum"), want: false }, Re2StrCase {
input: Str::lit("//pkg.tar/meta/sum"),
want: false
}, Re2StrCase { input: Str::lit("/team/.tar/meta/sum"), want: false }, Re2StrCase { input: Str::lit("/team/tar/meta/sum"), want: false }])?;
Ok(())
});
}

#[test]
fn re2_unanchored_and_start_anchored_path_presence_search() {
rt::testing::check(|| {
assert_search(r"/media/.*\.txt", &[Re2StrCase { input: Str::lit("/media/note.txt"), want: true }, Re2StrCase { input: Str::lit("/cdn/media/note.txt"), want: true }, Re2StrCase { input: Str::lit("/media/note.txt.bak"), want: true }, Re2StrCase { input: Str::lit("/media/noteXtxt"), want: false }, Re2StrCase { input: Str::lit("/media/"), want: false }, Re2StrCase { input: Str::lit("/media/note.tx"), want: false }, Re2StrCase { input: Str::lit("/media/a\n.txt"), want: false }])?;
assert_search("^/console", &[Re2StrCase { input: Str::lit("/console"), want: true }, Re2StrCase { input: Str::lit("/console/jobs"), want: true }, Re2StrCase { input: Str::lit("/open/../console"), want: false }, Re2StrCase { input: Str::lit("/open/console"), want: false }])?;
assert_search("/ping", &[Re2StrCase { input: Str::lit("/ping"), want: true }, Re2StrCase { input: Str::lit("/v2/ping/now"), want: true }, Re2StrCase { input: Str::lit("/Ping"), want: false }])?;
assert_search("", &[Re2StrCase { input: Str::new(), want: true }, Re2StrCase { input: Str::lit("/"), want: true }, Re2StrCase { input: Str::lit("/sample"), want: true }])?;
Ok(())
});
}

#[test]
fn re2_anchors_alternation_lazy_repeats_and_empty_match_iteration() {
rt::testing::check(|| {
assert_pike_spans("a|ab", &[Re2SpanCase { input: Str::lit("ab"), want: Str::lit("0-1") }])?;
assert_pike_spans("ab|a", &[Re2SpanCase { input: Str::lit("ab"), want: Str::lit("0-2") }])?;
assert_pike_spans("(?:foo|foobar)", &[Re2SpanCase { input: Str::lit("foobar"), want: Str::lit("0-3") }])?;
assert_pike_spans("(?:foobar|foo)", &[Re2SpanCase { input: Str::lit("foobar"), want: Str::lit("0-6") }])?;
assert_pike_spans("a+?", &[Re2SpanCase { input: Str::lit("aaa"), want: Str::lit("0-1,1-2,2-3") }])?;
assert_pike_spans("<.+?>", &[Re2SpanCase { input: Str::lit("<a><b>"), want: Str::lit("0-3,3-6") }])?;
assert_pike_spans("a{2,4}?", &[Re2SpanCase { input: Str::lit("aaaaa"), want: Str::lit("0-2,2-4") }])?;
assert_pike_spans("x*", &[Re2SpanCase { input: Str::lit("aé"), want: Str::lit("0-0,1-1,3-3") }])?;
assert_pike_spans("a*", &[Re2SpanCase { input: Str::lit("ba"), want: Str::lit("0-0,1-2") }])?;
assert_pike_spans("b|", &[Re2SpanCase { input: Str::lit("ab"), want: Str::lit("0-0,1-2") }])?;
assert_pike_spans("()*", &[Re2SpanCase { input: Str::lit("é"), want: Str::lit("0-0,2-2") }])?;
assert_pike_spans("(?m)^foo$", &[Re2SpanCase { input: Str::lit("bar\nfoo\nbaz"), want: Str::lit("4-7") }])?;
assert_pike_spans("^foo|bar$", &[Re2SpanCase { input: Str::lit("foo\nbar"), want: Str::lit("0-3,4-7") }])?;
assert_search(r"\Afoo\z", &[Re2StrCase { input: Str::lit("foo"), want: true }, Re2StrCase { input: Str::lit("foo\n"), want: false }, Re2StrCase { input: Str::lit("xfoo"), want: false }])?;
Ok(())
});
}

#[test]
fn re2_unicode_dot_and_negated_classes_step_validated_utf_8_scalars() {
rt::testing::check(|| {
assert_full(".", &[Re2StrCase { input: Str::lit("a"), want: true }, Re2StrCase { input: Str::lit("é"), want: true }, Re2StrCase { input: Str::lit("😀"), want: true }, Re2StrCase { input: Str::lit("aé"), want: false }, Re2StrCase { input: Str::lit("\n"), want: false }, Re2StrCase { input: Str::new(), want: false }])?;
assert_full("(?s).", &[Re2StrCase { input: Str::lit("\n"), want: true }, Re2StrCase { input: Str::lit("é"), want: true }])?;
assert_full("[^a]", &[Re2StrCase { input: Str::lit("é"), want: true }, Re2StrCase { input: Str::lit("\n"), want: true }, Re2StrCase { input: Str::lit("a"), want: false }, Re2StrCase { input: Str::lit("aa"), want: false }, Re2StrCase { input: Str::new(), want: false }])?;
assert_pike_spans("(?s).", &[Re2SpanCase { input: Str::lit("aé😀"), want: Str::lit("0-1,1-3,3-7") }])?;
assert_pike_spans("[^x]", &[Re2SpanCase { input: Str::lit("aé"), want: Str::lit("0-1,1-3") }])?;
let m: Matcher = Matcher::from_parsed(&parse_runtime("(.)+")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let caps: Vec<Captures> = pike_captures_all_bytes(&m, "aé😀".as_bytes());
assert_eq!(caps.len() as u64, 1);
assert!(matches!(caps[0].group(0), Some((0, 7))));
assert!(matches!(caps[0].group(1), Some((3, 7))));
Ok(())
});
}

#[test]
fn re2_utf_8_and_latin1_invalid_byte_matching() {
rt::testing::check(|| {
let pattern: Str = Str::lit(".*key=val.*");
let strict: Matcher = Matcher::compile(&pattern, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let latin1: Matcher = Matcher::compile(&pattern, CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let valid: Str = Str::lit("key=val;tag=é");
assert!(matches_bytes(&strict, valid.as_bytes()));
assert!(matches_bytes(&latin1, valid.as_bytes()));
let mut bad: Vec<u8> = Vec::new();
rt::push_bytes(&mut bad, "key=val;tag=".as_bytes());
rt::push_byte(&mut bad, 0xff);
assert!(!matches_bytes(&strict, &bad));
assert!(matches_bytes(&latin1, &bad));
let mut miss: Vec<u8> = Vec::new();
rt::push_bytes(&mut miss, "other=val;tag=".as_bytes());
rt::push_byte(&mut miss, 0xff);
assert!(!matches_bytes(&strict, &miss));
assert!(!matches_bytes(&latin1, &miss));
let dot: Matcher = Matcher::compile(".", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let negated: Matcher = Matcher::compile("[^a]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!matches_bytes(&dot, b"\xff"));
assert!(!matches_bytes(&dot, b"\xc0\xaf"));
assert!(!matches_bytes(&dot, b"\xed\xa0\x80"));
assert!(!matches_bytes(&dot, b"\xf4\x90\x80\x80"));
assert!(!matches_bytes(&negated, b"\x80"));
let byte_dot: Matcher = Matcher::compile("(?s).", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let byte_negated: Matcher = Matcher::compile("[^a]", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches_bytes(&byte_dot, b"\xff"));
assert!(matches_bytes(&byte_negated, b"\x80"));
Ok(())
});
}

#[test]
fn deterministic_fuzz_dns_label_and_metric_expressions_agree_with_byte_oracles() {
rt::testing::check(|| {
let dns: Matcher = Matcher::compile("^[a-z0-9][a-z0-9-]{0,62}$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let stat: Matcher = Matcher::compile(r"^svc\.(edge|core)\.requests_open$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let prefix: Matcher = Matcher::compile(r"^(cache|queue|worker|store)\.", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut rng: Rng = rt::rand::seeded(0x5245_3253_4146_4501);
let mut choices_seen: u64 = 0;
let mut coverage: u64 = 0;
let mut dns_hits: u64 = 0;
let mut dns_max_len: u64 = 0;
for case_idx in 0u64..640 {
let mut b: Vec<u8> = Vec::with_capacity(96);
if case_idx % 2 == 0 {
// Label-focused lane covering the full 0..=66 length range and single-byte faults.
let target: u64 = rng.below(67);
let fault_at: u64 = if rng.below(4) == 0 {
rng.below(target + 1)
} else {
99
};
for i in 0..target {
if i == fault_at {
let bad: u64 = rng.below(4);
if bad == 0 {
rt::push_byte(&mut b, b'_');
} else if bad == 1 {
rt::push_byte(&mut b, b'Z');
} else if bad == 2 {
rt::push_byte(&mut b, b'.');
} else {
rt::push_byte(&mut b, 0xff);
}
} else {
let pick: u64 = rng.below(37);
if pick < 26 {
rt::push_byte(&mut b, b'a' + pick as u8);
} else if pick < 36 {
rt::push_byte(&mut b, b'0' + (pick - 26) as u8);
} else {
rt::push_byte(&mut b, b'-');
}
}
}
} else {
let target: u64 = rng.below(80);
while (b.len() as u64) < target {
let choice: u64 = rng.below(22);
choices_seen = choices_seen | (1u64 << choice);
if choice < 6 {
rt::push_byte(&mut b, b'a' + choice as u8);
} else if choice < 10 {
rt::push_byte(&mut b, b'0' + (choice - 6) as u8);
} else if choice == 10 {
rt::push_byte(&mut b, b'-');
} else if choice == 11 {
rt::push_byte(&mut b, b'.');
} else if choice == 12 {
rt::push_byte(&mut b, b'_');
} else if choice == 13 {
rt::push_byte(&mut b, b'A');
} else if choice == 14 {
rt::push_bytes(&mut b, "é".as_bytes());
} else if choice == 15 {
rt::push_byte(&mut b, 0xff);
} else if choice == 16 {
rt::push_bytes(&mut b, "svc.edge.requests_open".as_bytes());
} else if choice == 17 {
rt::push_bytes(&mut b, "svc.core.requests_open".as_bytes());
} else if choice == 18 {
rt::push_bytes(&mut b, "cache.".as_bytes());
} else if choice == 19 {
rt::push_bytes(&mut b, "queue.".as_bytes());
} else if choice == 20 {
rt::push_bytes(&mut b, "worker.".as_bytes());
} else {
rt::push_bytes(&mut b, "store.".as_bytes());
}
}
}
let d = &b[..];
let dns_want: bool = dns_label_oracle(d);
assert!(matches_bytes(&dns, d) == dns_want);
if dns_want {
coverage = coverage | 0x01;
dns_hits += 1;
if d.len() as u64 > dns_max_len {
dns_max_len = d.len() as u64;
}
} else {
coverage = coverage | 0x02;
}
let edge_want: bool = d == b"svc.edge.requests_open";
let core_want: bool = d == b"svc.core.requests_open";
assert!(matches_bytes(&stat, d) == (edge_want || core_want));
if edge_want {
coverage = coverage | 0x04;
}
if core_want {
coverage = coverage | 0x08;
}
let cache_want: bool = d.starts_with(b"cache.");
let queue_want: bool = d.starts_with(b"queue.");
let worker_want: bool = d.starts_with(b"worker.");
let store_want: bool = d.starts_with(b"store.");
assert!(is_match_bytes(&prefix, d) == (cache_want || queue_want || worker_want || store_want));
if cache_want {
coverage = coverage | 0x10;
}
if queue_want {
coverage = coverage | 0x20;
}
if worker_want {
coverage = coverage | 0x40;
}
if store_want {
coverage = coverage | 0x80;
}
}
assert_eq!(choices_seen, 0x3f_ffff);
assert_eq!(coverage, 0xff);
assert!(dns_hits >= 100 && dns_max_len >= 60);
let mut label63: Str = Str::new();
for _i in 0u64..63 {
label63.push_str("a");
}
let label64: Str = rt::text(&[&label63, &"a"]);
assert!(dns.matches(&label63));
assert!(!dns.matches(&label64));
Ok(())
});
}
