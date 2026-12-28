//! `apps/bfd/owner.blood`.
use crate::*;

/// One side of an owner constraint.
#[derive(Clone, Copy, Debug)]
pub enum OwnerCheck {
/// This side was not given (or was empty), so it never narrows the filter.
Ignore,
Equal(u32),
NotEq(u32),
}

/// fd's owner filter: a uid check and a gid check, both of which must accept an entry.
#[derive(Clone, Copy, Debug)]
pub struct OwnerFilter {
pub(crate) uid: OwnerCheck,
pub(crate) gid: OwnerCheck,
}

/// The largest id a POSIX `uid_t`/`gid_t` can name.
pub(crate) const OWNER_ID_MAX: u64 = 4294967295;

impl OwnerFilter {
/// Whether the filter narrows anything at all (`-o :` is a no-op, as fd treats it).
pub fn is_noop(self) -> bool {
matches!(self.uid, OwnerCheck::Ignore) && matches!(self.gid, OwnerCheck::Ignore)
}
}

impl OwnerFilter {
/// Whether `st`'s own uid and gid satisfy the filter.
pub fn matches(self, st: CStat) -> bool {
check_matches(self.uid, rt::sys::stat_uid(st)) && check_matches(self.gid, rt::sys::stat_gid(st))
}
}

#[inline]
pub(crate) fn check_matches(c: OwnerCheck, v: u32) -> bool {
match c {
OwnerCheck::Ignore => true,
OwnerCheck::Equal(want) => v == want,
OwnerCheck::NotEq(want) => v != want,
}
}

/// Which side of `-o` a name is resolved for. Each side states its four facts once: the `/etc`
/// table that answers flat names, the flag word a refusal names, and the Darwin Directory Services
/// record and attribute that answer a name the table does not hold.
#[derive(Clone, Copy, Debug)]
pub(crate) enum DsSide {
User,
Group,
}

impl DsSide {
/// `side`'s flat table: `/etc/passwd` for a user, `/etc/group` for a group.
pub(crate) fn table(self) -> Str {
match self {
DsSide::User => Str::lit("/etc/passwd"),
DsSide::Group => Str::lit("/etc/group"),
}
}
}

impl DsSide {
/// The word a refusal names `side` with, as `fd`'s own message does.
pub(crate) fn flag(self) -> Str {
match self {
DsSide::User => Str::lit("user"),
DsSide::Group => Str::lit("group"),
}
}
}

impl DsSide {
/// The Directory Services node `side`'s record lives under.
pub(crate) fn record_root(self) -> Str {
match self {
DsSide::User => Str::lit("/Users"),
DsSide::Group => Str::lit("/Groups"),
}
}
}

impl DsSide {
/// The Directory Services attribute that holds `side`'s id.
pub(crate) fn record_attr(self) -> Str {
match self {
DsSide::User => Str::lit("UniqueID"),
DsSide::Group => Str::lit("PrimaryGroupID"),
}
}
}

/// Whether `name` can be one Directory Services record name: a non-empty path component that is
/// neither `.` nor `..` and holds no `/` or NUL. Every lookup joins it under `/Users` or
/// `/Groups`, so this check is what keeps `-o ../..` from naming a record outside them.
pub fn ds_name_ok(name: &[u8]) -> bool {
if name.is_empty() {
return false;
}
if rt::bytes::eq(name, b".") || rt::bytes::eq(name, b"..") {
return false;
}
for i in 0..name.len() as u64 {
let b: u8 = name[i as usize];
if b == b'/' || b < 0x20 || b == 0x7f {
return false;
}
}
true
}

/// The id `dscl . -read <record> <attr>` answers: `UniqueID: 501` is `Some(501)`, while a
/// record Directory Services does not hold prints no such line and is `None` (as is a value
/// outside a POSIX id, refused rather than truncated). Only the attribute asked for answers:
/// `NFSHomeDirectory: /Users/x` and `UniqueIDString: 7` never stand in for `UniqueID`.
pub fn parse_dscl_id(text: &str, attr: &str) -> Option<u32> {
let lines: Vec<Str> = rt::text::split(text, "\n");
for i in 0..lines.len() as u64 {
let pair: Pair = match rt::text::split_once(&lines[i as usize].clone(), ":") { Ok(v) => v, Err(NotFound {  }) => continue, };
if pair.before.trim_ascii() != attr {
continue;
}
let body = pair.after.trim_ascii();
let n: u64 = match rt::num::parse_u64(body) { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. })) => continue, Err(rt::OneOf2::B(Overflow {  })) => continue, };
if n <= OWNER_ID_MAX {
return Some(n as u32);
}
}
None
}

/// The id `name` has in Darwin's Directory Services (asked on macOS only), one record at a time:
/// `/usr/bin/dscl . -read` of `UniqueID` under `/Users/<name>` for a user, and of
/// `PrimaryGroupID` under `/Groups/<name>` for a group. The name is validated first
/// ([[ds_name_ok]]), so it can only name one record below that node, and a query that fails (no
/// such record, no Directory Services at all) is simply not a name rather than an error.
pub(crate) fn resolve_dscl(name: &[u8], side: DsSide) -> Option<u32> {
// Only Darwin keeps accounts in Directory Services; on Linux the flat tables are the whole
// database, so a miss there costs no subprocess at all.
if !cfg!(target_os = "macos") {
return None;
}
if !ds_name_ok(name) {
return None;
}
let text: Str = match bytes_to_str(name) { Ok(v) => v, Err(Malformed { .. }) => return None, };
let record: Str = rt::text(&[&DsSide::record_root(side), &"/", &text]);
let mut cmd: Command = rt::sys::command("/usr/bin/dscl");
rt::sys::arg(&mut cmd, ".");
rt::sys::arg(&mut cmd, "-read");
rt::sys::arg(&mut cmd, &record);
rt::sys::arg(&mut cmd, &DsSide::record_attr(side));
// Directory Services reads the local node whatever the search cwd is, and a cwd a search
// removed must not fail the lookup.
cmd.cwd = Str::lit("/");
cmd.stderr = Stream::Null;
cmd.timeout_ns = 5_000_000_000;
let answer: Str = match 'try_3: {
Ok((match rt::sys::process::run(&cmd) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }).stdout)
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => return None, Err(rt::OneOf2::B(Nonzero { .. })) => return None, };
parse_dscl_id(&answer, &DsSide::record_attr(side))
}

/// The id `name` maps to in `side`'s `/etc` table (a `/etc/passwd` or `/etc/group` line list,
/// whose first colon-separated field is the name and whose third is the id). A miss asks Darwin's
/// Directory Services, the database a local account is in when `/etc/passwd` does not list it.
pub(crate) fn resolve_name(side: DsSide, name: &[u8]) -> Option<u32> {
let text: Str = match rt::sys::fs::read_text(&DsSide::table(side)) { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => return resolve_dscl(name, side), Err(rt::OneOf2::B(Malformed { .. })) => return resolve_dscl(name, side), };
let lines: Vec<Str> = rt::text::split(&text, "\n");
for i in 0..lines.len() as u64 {
let fields: Vec<Str> = rt::text::split(&lines[i as usize].clone(), ":");
if fields.len() < 3 {
continue;
}
if rt::bytes::eq(&bytes_from_slice(fields[0].clone().as_bytes()), name) {
let n: u64 = match rt::num::parse_u64(&fields[2].clone()) { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. })) => continue, Err(rt::OneOf2::B(Overflow {  })) => continue, };
if n <= OWNER_ID_MAX {
return Some(n as u32);
}
}
}
resolve_dscl(name, side)
}

/// One side of the constraint from `text`: empty means "ignore this side", a leading `!` means
/// "exclude", and the rest is a numeric id or a name `side` answers (its `/etc` table, or on macOS
/// Directory Services when that table misses it).
pub(crate) fn owner_side(text: &str, side: DsSide) -> Result<OwnerCheck, Fault> {
if text.is_empty() {
return Ok(OwnerCheck::Ignore);
}
let negate: bool = text.as_bytes()[0] == b'!';
let body: Str = if negate {
Str::from(&text[1..text.len()])
} else {
rt::owned(&text)
};
if body.is_empty() {
return Err(Fault::Message(rt::text(&[&"invalid value '", &text, &"' for '--owner <user:group>'"])));
}
let flag: Str = DsSide::flag(side);
let id: u64 = match rt::num::parse_u64(&body.clone()) { Ok(v) => v, Err(_) => match resolve_name(side, &bytes_from_slice(body.clone().as_bytes())) {
Some(v) => return Ok(if negate {
OwnerCheck::NotEq(v)
} else {
OwnerCheck::Equal(v)
}),
None => return Err(Fault::Message(rt::text(&[&"'", &body, &"' is not a recognized ", &flag, &" name"]))),
}, };
if id > OWNER_ID_MAX {
return Err(Fault::Message(rt::text(&[&"invalid value '", &text, &"' for '--owner <user:group>'"])));
}
if negate {
Ok(OwnerCheck::NotEq(id as u32))
} else {
Ok(OwnerCheck::Equal(id as u32))
}
}

/// Parses fd's `[(user|uid)][:(group|gid)]` owner string. `None` is `-o :`: a constraint that
/// names nothing, which fd treats as no filter at all. A name costs one `/etc` read, and on
/// macOS only a name that read misses costs the one `dscl` query that resolves it.
pub fn owner_of(spec: &str) -> Result<Option<OwnerFilter>, Fault> {
let fields: Vec<Str> = rt::text::split(&rt::owned(&spec), ":");
if fields.len() > 2 {
return Err(Fault::Message(rt::text(&[&"more than one ':' present in owner string '", &spec, &"'. See 'hfd --help'."])));
}
let uid: OwnerCheck = owner_side(&fields[0].clone(), DsSide::User)?;
let gid: OwnerCheck = if fields.len() == 2 {
owner_side(&fields[1].clone(), DsSide::Group)?
} else {
OwnerCheck::Ignore
};
let f: OwnerFilter = OwnerFilter { uid, gid };
if OwnerFilter::is_noop(f) {
return Ok(None);
}
Ok(Some(f))
}
