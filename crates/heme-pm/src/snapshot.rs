//! `apps/bpm/snapshot.blood`.
use crate::*;

/// The plain table: one header line, then one line per shown row, the command last and whole.
pub fn render_plain(rows: &[Row], lines: &[Line], out: &mut Bytes) {
let mut pid_w: u64 = 3;
let mut user_w: u64 = 4;
for l in lines.iter() {
let r = &rows[l.row as usize];
let pw: u64 = rt::text(&[&r.pid]).len() as u64;
if pw > pid_w {
pid_w = pw;
}
let uw: u64 = rt::text::str_width(&visible(&r.user));
if uw > user_w {
user_w = uw;
}
}
push_pad(out, "PID", pid_w, true);
rt::push_byte(out, b' ');
push_pad(out, "USER", user_w, false);
rt::push_bytes(out, "   CPU%  MEM%   RSS  THR S     ELAPSED COMMAND\n".as_bytes());
for l in lines.iter() {
let r = &rows[l.row as usize];
push_pad(out, &rt::text(&[&r.pid]), pid_w, true);
rt::push_byte(out, b' ');
push_pad(out, &visible(&r.user), user_w, false);
rt::push_byte(out, b' ');
push_pad(out, &tenths_str(r.cpu_tenths), 6, true);
rt::push_byte(out, b' ');
push_pad(out, &tenths_str(r.mem_tenths), 5, true);
rt::push_byte(out, b' ');
push_pad(out, &bytes_str(r.rss_bytes), 5, true);
rt::push_byte(out, b' ');
push_pad(out, &rt::text(&[&r.threads]), 4, true);
rt::push_byte(out, b' ');
rt::push_byte(out, r.state.letter());
rt::push_byte(out, b' ');
push_pad(out, &elapsed_str(r.elapsed_secs), 11, true);
rt::push_byte(out, b' ');
rt::push_bytes(out, l.guide.as_bytes());
heme_terminal::push_visible(out, &command_of(r));
rt::push_byte(out, b'\n');
}
}

pub(crate) fn push_json_tenths(out: &mut Bytes, key: &str, t: u64) {
rt::push_bytes(out, rt::text(&[&",\"", &key, &"\":"]).as_bytes());
push_tenths(out, t);
}

/// The JSON snapshot: an array of objects with stable field names. `cpu_percent` is of one
/// core, `mem_percent` of physical memory, `start_time` Unix seconds, `depth` the tree depth
/// (0 in a flat list). Names and arguments are JSON-escaped, controls and bidi marks included.
pub fn render_json(rows: &[Row], lines: &[Line], out: &mut Bytes) {
rt::push_byte(out, b'[');
for k in 0..lines.len() as u64 {
let l = &lines[k as usize];
let r = &rows[l.row as usize];
rt::push_bytes(out, (if k == 0 {
"\n  {"
} else {
",\n  {"
}).as_bytes());
rt::push_bytes(out, "\"pid\":".as_bytes());
rt::bytes::bytes_::push_u64(out, r.pid as u64);
rt::push_bytes(out, ",\"ppid\":".as_bytes());
rt::bytes::bytes_::push_u64(out, r.ppid as u64);
rt::push_bytes(out, ",\"user\":".as_bytes());
push_json_str(out, &r.user);
rt::push_bytes(out, ",\"uid\":".as_bytes());
rt::bytes::bytes_::push_u64(out, r.uid as u64);
rt::push_bytes(out, ",\"ruid\":".as_bytes());
rt::bytes::bytes_::push_u64(out, r.ruid as u64);
rt::push_bytes(out, (if matches!(r.kind, Kind::Kernel) {
",\"kernel\":true"
} else {
",\"kernel\":false"
}).as_bytes());
rt::push_bytes(out, ",\"state\":".as_bytes());
push_json_str(out, &r.state.name());
rt::push_bytes(out, ",\"threads\":".as_bytes());
rt::bytes::bytes_::push_u64(out, r.threads as u64);
push_json_tenths(out, "cpu_percent", r.cpu_tenths);
rt::push_bytes(out, ",\"rss_bytes\":".as_bytes());
rt::bytes::bytes_::push_u64(out, r.rss_bytes);
push_json_tenths(out, "mem_percent", r.mem_tenths);
rt::push_bytes(out, ",\"start_time\":".as_bytes());
rt::bytes::bytes_::push_i64(out, r.start_unix);
rt::push_bytes(out, ",\"elapsed_secs\":".as_bytes());
rt::bytes::bytes_::push_u64(out, r.elapsed_secs);
rt::push_bytes(out, ",\"depth\":".as_bytes());
rt::bytes::bytes_::push_u64(out, l.depth);
rt::push_bytes(out, ",\"name\":".as_bytes());
push_json_str(out, &r.name);
rt::push_bytes(out, ",\"command\":".as_bytes());
push_json_str(out, &command_of(r));
rt::push_bytes(out, ",\"args\":[".as_bytes());
for a in 0..r.args.len() as u64 {
if a > 0 {
rt::push_byte(out, b',');
}
push_json_str(out, &r.args[a as usize]);
}
rt::push_bytes(out, "]}".as_bytes());
}
rt::push_bytes(out, (if lines.is_empty() {
"]\n"
} else {
"\n]\n"
}).as_bytes());
}
