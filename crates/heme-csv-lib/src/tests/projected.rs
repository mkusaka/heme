//! `pkg/csv/projected_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_count::*;
#[allow(unused_imports)]
use crate::tests_csv::*;
#[allow(unused_imports)]
use crate::tests_escape::*;
#[allow(unused_imports)]
use crate::tests_grammar::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
Generic,
Plain,
Quoted,
}
rt::shown_piece!(Route);
impl std::fmt::Display for Route {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Route::Generic => f.write_str("Route.Generic"),
Route::Plain => f.write_str("Route.Plain"),
Route::Quoted => f.write_str("Route.Quoted"),
}
}
}

#[derive(Clone, Debug)]
pub(crate) enum Selection {
All,
Pick(Vec<u64>),
}

#[derive(Clone, Debug)]
pub(crate) struct Projector {
pub(crate) route: Route,
pub(crate) selection: Selection,
pub(crate) staged: Vec<FieldSpan>,
pub(crate) tags: Vec<Quoting>,
pub(crate) decode: bool,
pub(crate) flip: bool,
pub(crate) col: u64,
pub(crate) pending: Vec<Vec<u8>>,
pub(crate) cells: Vec<Vec<Vec<u8>>>,
pub(crate) lines: Vec<u64>,
pub(crate) widths: Vec<u64>,
pub(crate) raw: Vec<Vec<u8>>,
pub(crate) flags: Vec<bool>,
pub(crate) plain: u64,
pub(crate) quoted: u64,
pub(crate) fallback: u64,
pub(crate) rollbacks: u64,
pub(crate) staged_rollbacks: u64,
pub(crate) invalid: bool,
}

pub(crate) fn selected(p: &Projector) -> Option<u64> {
let i = p.pending.len() as u64;
match &p.selection {
Selection::All => Some(i),
Selection::Pick(cols) => if i < cols.len() as u64 {
Some(cols[i as usize])
} else {
None
},
}
}

pub(crate) fn publish(p: &mut Projector, row: Row) {
p.lines.push(row.line);
p.widths.push(row.fields);
p.cells.push(rt::clone_vec(&p.pending));
p.pending.clear();
p.col = 0;
}

impl FieldSink for Projector {
fn unescape(&self) -> bool {
self.decode
}
fn on_field(&mut self, cell: &[u8], _o: Options, _sp: FieldSpan) {
if let Some(k) = selected(self) && k == self.col {
self.pending.push(cell.to_vec());
}
if self.flip {
self.decode = !self.decode;
self.flip = false;
}
self.col += 1;
}
fn on_row(&mut self, row: Row) {
if self.col != row.fields {
self.invalid = true;
}
self.fallback += 1;
self.raw.push(Vec::new());
publish(self, row);
}
}

impl PlainSink for Projector {
fn accepts(&self) -> bool {
matches!(self.route, Route::Plain)
}
fn next_column(&self) -> Option<u64> {
selected(self)
}
fn on_plain_field(&mut self, field: &[u8]) {
self.pending.push(field.to_vec());
}
fn on_plain_row(&mut self, raw: &[u8], row: Row) {
if raw.is_empty() {
self.invalid = true;
}
self.plain += 1;
self.raw.push(raw.to_vec());
publish(self, row);
}
}

impl QuotedSink for Projector {
fn accepts_quoted(&self) -> bool {
matches!(self.route, Route::Quoted)
}
fn next_quoted_col(&self) -> Option<u64> {
selected(self)
}
fn on_quoted_field(&mut self, field: &[u8], sp: FieldSpan, need_quotes: bool) {
if sp.end - sp.start != field.len() as u64 || need_quotes != needs_quotes(field, RFC) {
self.invalid = true;
}
self.staged.push(sp);
self.pending.push(field.to_vec());
}
fn on_quoted_row(&mut self, raw: &[u8], flag: bool, row: Row) {
if raw.is_empty() {
self.invalid = true;
}
for i in 0..self.staged.len() as u64 {
let sp = self.staged[i as usize];
if sp.end > raw.len() as u64 || !(sp.slice(raw) == &self.pending[i as usize]) {
self.invalid = true;
}
self.tags.push(sp.quoting);
}
self.staged.clear();
if self.flip {
self.decode = !self.decode;
self.flip = false;
}
self.quoted += 1;
self.raw.push(raw.to_vec());
self.flags.push(flag);
publish(self, row);
}
fn rollback_row(&mut self) {
if !self.pending.is_empty() {
self.staged_rollbacks += 1;
}
self.rollbacks += 1;
self.staged.clear();
self.pending.clear();
}
}

pub(crate) fn projection(data: &[u8], route: Route, selection: Selection, chunks: Chunks, o: Options) -> Result<Projector, Error> {
let mut p = Projector { route, selection, staged: Vec::new(), tags: Vec::new(), decode: false, flip: false, col: 0, pending: Vec::new(), cells: Vec::new(), lines: Vec::new(), widths: Vec::new(), raw: Vec::new(), flags: Vec::new(), plain: 0, quoted: 0, fallback: 0, rollbacks: 0, staged_rollbacks: 0, invalid: false };
let mut a = StreamReader::new(o);
let mut b = StreamReader::new(o);
let mut generic = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
assert!(a.feed_projected(b"", &mut p)? == b.feed_sink(b"", &mut generic)?);
let mut at: u64 = 0;
for &end in chunk_ends(data.len() as u64, chunks).iter() {
let part = &data[at as usize..end as usize];
let stats = a.feed_projected(part, &mut p)?;
assert!(stats == b.feed_sink(part, &mut generic)?);
assert_eq!(a.buffered_bytes(), b.buffered_bytes());
assert_eq!(a.consumed_bytes(), b.consumed_bytes());
assert_eq!(a.line(), b.line());
assert_eq!(p.lines.len() as u64, generic.rows.len() as u64);
assert_eq!(p.pending.len() as u64, 0);
at = end;
}
assert!(a.feed_projected(b"", &mut p)? == b.feed_sink(b"", &mut generic)?);
assert!(a.finish_sink(&mut p)? == b.finish_sink(&mut generic)?);
assert!(a.finish_sink(&mut p)? == b.finish_sink(&mut generic)?);
assert!(a.is_finished());
assert_eq!(a.buffered_bytes(), 0);
assert_eq!(a.consumed_bytes(), data.len() as u64);
assert!(!p.invalid);
let mut want = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let stats = scan_all(data, o, &mut want)?;
if !o.track_lines {
let mut prev: u64 = 0;
let mut line: u64 = 1;
for row in want.rows.iter_mut() {
line += physical_breaks(&data[prev as usize..row.next as usize]);
row.line = line;
prev = row.next;
}
}
let mut tag: u64 = 0;
same_stream(&generic, &want);
assert_eq!(p.plain + p.quoted + p.fallback, stats.rows);
assert_eq!(p.cells.len() as u64, stats.rows);
assert_eq!(p.pending.len() as u64, 0);
let mut base: u64 = 0;
let mut start: u64 = 0;
let mut flag: u64 = 0;
for i in 0..stats.rows {
let row = want.rows[i as usize];
assert_eq!(p.widths[i as usize], row.fields);
assert_eq!(p.lines[i as usize], row.line);
let raw = &data[start as usize..row.next as usize];
if !p.raw[i as usize].is_empty() {
assert!(&p.raw[i as usize] == raw);
assert_eq!(raw[raw.len() - 1], b'\n');
let hit = rt::bytes::find_byte(raw, 0, raw.len() as u64, o.quote);
if matches!(route, Route::Quoted) {
assert!(p.flags[flag as usize] == (hit < raw.len() as u64));
flag += 1;
} else {
assert_eq!(hit, raw.len() as u64);
}
}
let mut picks: u64 = 0;
for j in 0..row.fields {
let keep = match &p.selection {
Selection::All => true,
Selection::Pick(cols) => picks < cols.len() as u64 && cols[picks as usize] == j,
};
if keep {
assert!(p.cells[i as usize][picks as usize] == want.cells[(base + j) as usize]);
if matches!(route, Route::Quoted) && !p.raw[i as usize].is_empty() {
assert!(p.tags[tag as usize] == want.spans[(base + j) as usize].quoting);
tag += 1;
}
picks += 1;
}
}
assert_eq!(p.cells[i as usize].len() as u64, picks);
start = row.next;
base += row.fields;
}
assert_eq!(tag, p.tags.len() as u64);
assert_eq!(flag, p.quoted);
assert_eq!(base, stats.fields);
Ok(p)
}

pub(crate) const SIZES: [u64; 17] = [1, 7, 16, 17, 31, 32, 63, 64, 65, 127, 128, 129, 191, 192, 193, 256, 1024];

#[test]
fn plain_projection_preserves_selected_columns_blank_rows_and_raw_lf_slices() {
rt::testing::check(|| {
let mut data = rt::text::repeat("a,b,c,d,e,f\n\n", 12).as_bytes().to_vec();
for j in 0u64..72 {
if j > 0 {
data.push(b',');
}
data.extend_from_slice(&rt::text(&[&"col", &j]).as_bytes().to_vec());
}
data.extend_from_slice(b"\n,\n\nlast,\n");
for &size in SIZES.iter() {
let selections: Vec<Selection> = vec![Selection::All, Selection::Pick(Vec::new()), Selection::Pick(vec![0]), Selection::Pick(vec![2]), Selection::Pick(vec![1]), Selection::Pick(vec![5]), Selection::Pick(vec![71]), Selection::Pick(vec![0, 5]), Selection::Pick(vec![0, 2, 5, 11]), Selection::Pick(vec![70]), Selection::Pick(vec![0, 3, 5]), Selection::Pick(vec![0, 1, 64, 70])];
for selection in selections {
let p = projection(&data, Route::Plain, selection, Chunks::Every(size), RFC)?;
if size == 1024 {
assert_eq!(p.plain, 28);
assert_eq!(p.fallback, 0);
}
if size < 128 {
assert_eq!(p.plain, 0);
} else {
assert!(p.plain > 0);
}
}
}
let a = rt::text::repeat("a", 63);
let c = rt::text::repeat("c", 62);
let x = rt::text::repeat("x", 72);
let y = rt::text::repeat("y", 66);
let rows = rt::text(&[&"a,b\n", &a, &",\n", &c, &",x\n", &x, &",", &y, &"\n1,2,3,4,5,6,7,8,9,10,11,12\n"]);
for n in 0u64..80 {
let bytes = rt::str_concat(&rt::text::repeat("p", n), &rows).as_bytes().to_vec();
let picks: Vec<Selection> = vec![Selection::All, Selection::Pick(Vec::new()), Selection::Pick(vec![1]), Selection::Pick(vec![0, 2, 5, 11])];
for pick in picks {
let p = projection(&bytes, Route::Plain, pick, Chunks::Every(bytes.len() as u64), RFC)?;
assert_eq!(p.plain, 5);
}
}
let corpus = rt::text::repeat("alpha,beta,gamma\n", 20).as_bytes().to_vec();
for &o in [TSV, SEMI, LAZY].iter() {
let bytes = dialect_bytes(&corpus, o);
let p = projection(&bytes, Route::Plain, Selection::Pick(vec![1]), Chunks::Every(bytes.len() as u64), o)?;
assert_eq!(p.plain, 20);
assert_eq!(p.lines[19], 21);
}
let caps = Options { max_field_bytes: 128, max_fields_per_row: 128, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
let fast = projection(&corpus, Route::Plain, Selection::All, Chunks::Every(1024), caps)?;
assert_eq!(fast.fallback, 0);
assert_eq!(fast.plain, 20);
let low = Options { max_field_bytes: 64, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
let slow = projection(&corpus, Route::Plain, Selection::All, Chunks::Every(1024), low)?;
assert_eq!(slow.plain, 0);
assert_eq!(slow.fallback, 20);
Ok(())
});
}

#[test]
fn projection_buffers_unterminated_fields_and_falls_back_for_quotes_and_cr() {
rt::testing::check(|| {
let mut r = StreamReader::new(RFC);
let mut p = Projector { route: Route::Plain, selection: Selection::All, staged: Vec::new(), tags: Vec::new(), decode: false, flip: false, col: 0, pending: Vec::new(), cells: Vec::new(), lines: Vec::new(), widths: Vec::new(), raw: Vec::new(), flags: Vec::new(), plain: 0, quoted: 0, fallback: 0, rollbacks: 0, staged_rollbacks: 0, invalid: false };
let pad = rt::text::repeat("p", 140);
let data = rt::text(&[&"a,b\n", &pad]).as_bytes().to_vec();
let stats = r.feed_projected(&data, &mut p)?;
assert!(stats == (ScanStats { rows: 1, fields: 2, line: 2 }));
assert_eq!(p.plain, 1);
assert_eq!(p.cells.len() as u64, 1);
assert_eq!(r.buffered_bytes(), 140);
assert_eq!(r.consumed_bytes(), 4);
assert_eq!(r.feed_projected(b"\n", &mut p)?.rows, 1);
assert!(&p.cells[1][0] == &pad.as_bytes().to_vec());
for &ending in ["\"a,b\",z\n", "x,y\rz\n", "x,y\r\n", "pending\"tail", "pending\rtail"].iter() {
let corpus = rt::str_concat(&rt::text::repeat("a,b,c\n", 56), ending).as_bytes().to_vec();
for &size in SIZES.iter() {
let result = projection(&corpus, Route::Plain, Selection::All, Chunks::Every(size), RFC)?;
assert!(result.fallback > 0);
if size >= corpus.len() as u64 {
assert_eq!(result.plain, 0);
}
}
}
let plain = rt::text::repeat("abc,def,ghi\n", 14).as_bytes().to_vec();
let mut mix = StreamReader::new(RFC);
let mut pick = Projector { route: Route::Plain, selection: Selection::All, staged: Vec::new(), tags: Vec::new(), decode: false, flip: false, col: 0, pending: Vec::new(), cells: Vec::new(), lines: Vec::new(), widths: Vec::new(), raw: Vec::new(), flags: Vec::new(), plain: 0, quoted: 0, fallback: 0, rollbacks: 0, staged_rollbacks: 0, invalid: false };
for &route in [Route::Plain, Route::Generic, Route::Plain].iter() {
pick.route = route;
assert_eq!(mix.feed_projected(&plain, &mut pick)?.rows, 14);
}
assert_eq!(pick.plain, 28);
assert_eq!(pick.fallback, 14);
let mut carried = StreamReader::new(RFC);
let mut all = Projector { route: Route::Plain, selection: Selection::All, staged: Vec::new(), tags: Vec::new(), decode: false, flip: false, col: 0, pending: Vec::new(), cells: Vec::new(), lines: Vec::new(), widths: Vec::new(), raw: Vec::new(), flags: Vec::new(), plain: 0, quoted: 0, fallback: 0, rollbacks: 0, staged_rollbacks: 0, invalid: false };
assert_eq!(carried.feed_projected(&pad.as_bytes().to_vec(), &mut all)?.rows, 0);
let mut next = b",done\n".to_vec();
next.extend_from_slice(&plain);
assert_eq!(carried.feed_projected(&next, &mut all)?.rows, 15);
assert_eq!(all.fallback, 1);
assert_eq!(all.plain, 14);
assert!(&all.cells[0][0] == &pad.as_bytes().to_vec());
assert!(&all.cells[0][1] == b"done");
let pending = projection(&pad.as_bytes().to_vec(), Route::Plain, Selection::All, Chunks::Every(140), RFC)?;
assert_eq!(pending.plain, 0);
assert_eq!(pending.fallback, 1);
Ok(())
});
}

pub(crate) fn projected_error(data: &[u8], o: Options, cut: u64, route: Route) -> Result<(), Error> {
let mut r = StreamReader::new(o);
let mut p = Projector { route, selection: Selection::All, staged: Vec::new(), tags: Vec::new(), decode: false, flip: false, col: 0, pending: Vec::new(), cells: Vec::new(), lines: Vec::new(), widths: Vec::new(), raw: Vec::new(), flags: Vec::new(), plain: 0, quoted: 0, fallback: 0, rollbacks: 0, staged_rollbacks: 0, invalid: false };
for &(start, end) in [(0u64, cut), (cut, data.len() as u64)].iter() {
let part = &data[start as usize..end as usize];
if matches!(route, Route::Generic) {
let _head = r.feed_sink(part, &mut p)?;
} else {
let _head = r.feed_projected(part, &mut p)?;
}
}
let _tail = r.finish_sink(&mut p)?;
Ok(())
}

pub(crate) fn projection_fault(data: &[u8], o: Options, cut: u64, want: Error) {
for &route in [Route::Generic, Route::Plain, Route::Quoted].iter() {
for &split in [0u64, cut].iter() {
assert!(matches!(projected_error(data, o, split, route), Err(e) if e == want));
}
}
}

#[test]
fn projection_errors_preserve_offsets_with_direct_input_and_carried_tails() {
rt::testing::check(|| {
let prefix = rt::text::repeat("a,b\n", 40);
projection_fault(&rt::text(&[&prefix, &"\"q\",z\na\"b\n"]).as_bytes().to_vec(), STRICT, 167, Error::BareQuote { line: 42, offset: 168 });
projection_fault(&rt::text(&[&prefix, &"\"x\"tail\n"]).as_bytes().to_vec(), STRICT, 163, Error::TrailingAfterQuote { line: 41, offset: 164 });
projection_fault(&rt::text(&[&prefix, &"\"pending"]).as_bytes().to_vec(), STRICT, 165, Error::UnclosedQuote { line: 41, offset: 161 });
let field = rt::str_concat(&rt::str_concat(&prefix, &rt::text::repeat("z", 129)), "\n").as_bytes().to_vec();
projection_fault(&field, Options { max_field_bytes: 128, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, 288, Error::FieldTooLarge { line: 41, offset: 161 });
let cols = rt::str_concat(&rt::str_concat(&prefix, &rt::text::repeat(",", 128)), "\n").as_bytes().to_vec();
projection_fault(&cols, Options { max_fields_per_row: 128, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }, 287, Error::TooManyFields { line: 41, offset: 289 });
let bad = rt::str_concat(&prefix, "pending\"tail").as_bytes().to_vec();
let mut a = StreamReader::new(STRICT);
let mut b = StreamReader::new(STRICT);
let mut p = Projector { route: Route::Plain, selection: Selection::All, staged: Vec::new(), tags: Vec::new(), decode: false, flip: false, col: 0, pending: Vec::new(), cells: Vec::new(), lines: Vec::new(), widths: Vec::new(), raw: Vec::new(), flags: Vec::new(), plain: 0, quoted: 0, fallback: 0, rollbacks: 0, staged_rollbacks: 0, invalid: false };
let mut log = Log { cells: Vec::new(), spans: Vec::new(), rows: Vec::new(), options: Vec::new(), in_row: 0, bad_width: false, decode: false, flip: false };
let generic = b.feed_sink(&bad, &mut log);
let projected = a.feed_projected(&bad, &mut p);
assert!(matches!(generic, Err(Error::BareQuote { line: 41, offset: 168 })));
assert!(projected == generic);
assert_eq!(p.plain, 0);
Ok(())
});
}

#[test]
fn quoted_projection_rolls_back_partial_rows_without_leaking_fields_or_flags() {
rt::testing::check(|| {
let group = "a,b,c\nx,\"a\"\"b\",z\n\"\",p,q\nk,\"a\nb\",m\n";
let rows = rt::text::repeat(group, 3);
let tail = rt::text::repeat("t", 130);
let mut staged: u64 = 0;
for n in 0u64..80 {
let pad = rt::text::repeat("p", n);
let data = rt::text(&[&pad, &rows, &"\n"]).as_bytes().to_vec();
let split = 65 + n;
let small = projection(&data, Route::Quoted, Selection::All, Chunks::Split(split), RFC)?;
assert_eq!(small.lines.len() as u64, 13);
let full = rt::text(&[&pad, &rows, &",", &tail]).as_bytes().to_vec();
let p = projection(&full, Route::Quoted, Selection::All, Chunks::Every(full.len() as u64), RFC)?;
let sparse = projection(&full, Route::Quoted, Selection::Pick(vec![1]), Chunks::Every(full.len() as u64), RFC)?;
assert_eq!(sparse.quoted, 12);
assert_eq!(p.quoted, 12);
assert_eq!(p.fallback, 1);
assert!(p.rollbacks > 0);
staged += p.staged_rollbacks;
for i in 0u64..12 {
assert!(p.flags[i as usize] == (i % 4 != 0));
}
}
assert!(staged > 0);
let fill = rt::text::repeat("t", 90);
let z = rt::text::repeat("z", 70);
let x = rt::text::repeat("x", 60);
for row in [rt::text(&[&"\"lead\",", &fill]), rt::text(&[&"p,\"", &x, &"\"\"esc\"\"yyy\""]), rt::text(&[&"p,\"a,", &fill, &"\""]), rt::text(&[&"p,\"a\n", &fill, &"\""])].iter() {
let bytes = rt::text(&[&row, &"\n", &z, &"\n"]).as_bytes().to_vec();
let picks: Vec<Selection> = vec![Selection::All, Selection::Pick(vec![1])];
for pick in picks {
let p = projection(&bytes, Route::Quoted, pick, Chunks::Every(bytes.len() as u64), RFC)?;
assert!(p.quoted >= 1);
assert!(p.flags[0]);
}
}
let a = rt::text::repeat("a", 62);
let seam = rt::text(&[&"\"", &a, &"\"\nplain,row\n", &z, &"\n"]).as_bytes().to_vec();
let via = projection(&seam, Route::Quoted, Selection::All, Chunks::Every(seam.len() as u64), RFC)?;
assert!(via.quoted >= 2);
assert!(via.flags[0]);
assert!(!via.flags[1]);
// The field opens at byte 64 and escapes at 125–126, with no separator until byte 138.
let prefix = rt::text::repeat("p", 63);
let y = rt::text::repeat("y", 10);
let data = rt::text(&[&prefix, &",\"", &x, &"\"\"", &y, &"\"\n\n", &z, &"\n"]).as_bytes().to_vec();
let p = projection(&data, Route::Quoted, Selection::All, Chunks::Every(data.len() as u64), RFC)?;
assert!(p.quoted >= 2);
assert!(matches!(p.tags[1], Quoting::Escaped));
assert_eq!(p.widths.len() as u64, 3);
assert_eq!(p.widths[1], 0);
Ok(())
});
}

#[test]
fn generic_plain_and_quoted_routes_account_for_every_empty_selection() {
rt::testing::check(|| {
let plain = rt::text::repeat("abcd,efgh,ijk\n", 16).as_bytes().to_vec();
let quoted = rt::text::repeat("aa,\"bb\",ccccc\n", 16).as_bytes().to_vec();
for &route in [Route::Generic, Route::Plain, Route::Quoted].iter() {
let data = if matches!(route, Route::Quoted) {
&quoted
} else {
&plain
};
let p = projection(data, route, Selection::Pick(Vec::new()), Chunks::Every(data.len() as u64), RFC)?;
assert_eq!(p.lines.len() as u64, 16);
match route {
Route::Generic => { assert_eq!(p.fallback, 16); },
Route::Plain => { assert_eq!(p.plain, 16); },
Route::Quoted => {
assert_eq!(p.quoted, 13);
assert_eq!(p.fallback, 3);
for &flag in p.flags.iter() {
assert!(flag);
}
},
}
}
let via_quotes = projection(&plain, Route::Quoted, Selection::Pick(Vec::new()), Chunks::Every(plain.len() as u64), RFC)?;
assert_eq!(via_quotes.quoted, 13);
assert_eq!(via_quotes.fallback, 3);
for &flag in via_quotes.flags.iter() {
assert!(!flag);
}
let repeated = rt::text::repeat("abcd,efgh,ijk\n", 32).as_bytes().to_vec();
let twice = projection(&repeated, Route::Plain, Selection::Pick(Vec::new()), Chunks::Split(plain.len() as u64), RFC)?;
assert_eq!(twice.plain, 32);
assert_eq!(twice.fallback, 0);
Ok(())
});
}

#[test]
fn projected_feeds_keep_the_entry_decode_setting_across_fallback_rows() {
rt::testing::check(|| {
for &mode in [Unescape::Raw, Unescape::Decode].iter() {
for &route in [Route::Plain, Route::Quoted].iter() {
let mut r = StreamReader::new(RFC);
let mut p = Projector { route, selection: Selection::All, decode: matches!(mode, Unescape::Decode), flip: true, staged: Vec::new(), tags: Vec::new(), col: 0, pending: Vec::new(), cells: Vec::new(), lines: Vec::new(), widths: Vec::new(), raw: Vec::new(), flags: Vec::new(), plain: 0, quoted: 0, fallback: 0, rollbacks: 0, staged_rollbacks: 0, invalid: false };
if matches!(route, Route::Plain) {
assert_eq!(r.feed_projected(b"p", &mut p)?.rows, 0);
assert_eq!(r.feed_projected(b"\nx,\"a\"\"b\"\n", &mut p)?.rows, 2);
assert_eq!(p.fallback, 2);
} else {
let head = rt::text::repeat("\"abc\",d\n", 17);
let chunk = rt::text(&[&head, &"x,\"a\"\"b\"\n"]).as_bytes().to_vec();
assert_eq!(r.feed_projected(&chunk, &mut p)?.rows, 18);
assert_eq!(p.quoted, 16);
assert_eq!(p.fallback, 2);
}
assert!(!p.invalid);
assert!(p.decode == matches!(mode, Unescape::Raw));
let last = &p.cells[p.cells.len() - 1][1];
if matches!(mode, Unescape::Decode) {
assert!(last == b"a\"b");
} else {
assert!(last == b"a\"\"b");
}
}
}
Ok(())
});
}
