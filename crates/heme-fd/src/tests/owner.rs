//! `apps/bfd/owner_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_exec::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_pattern::*;
#[allow(unused_imports)]
use crate::tests_tracked::*;
#[allow(unused_imports)]
use crate::tests_walk::*;

/// Whether `v` names no id, matching the `None` side exactly (`== .None` would have to state a
/// type it does not carry).
pub(crate) fn no_id(v: Option<u32>) -> bool {
match v {
Some(_) => false,
None => true,
}
}

#[test]
fn dscl_read_answers_parse_to_the_uniqueid_primarygroupid_they_name() {
rt::testing::check(|| {
// The two attributes `-o` asks for, exactly as `/usr/bin/dscl . -read` prints them.
assert!(parse_dscl_id("UniqueID: 501\n", "UniqueID") == Some(501));
assert!(parse_dscl_id("PrimaryGroupID: 20\n", "PrimaryGroupID") == Some(20));
// The ends of the POSIX id range are ids, not refusals.
assert!(parse_dscl_id("UniqueID: 0\n", "UniqueID") == Some(0));
assert!(parse_dscl_id("UniqueID: 4294967295\n", "UniqueID") == Some(4294967295));
// Padding after the colon or before the newline is not part of the number.
assert!(parse_dscl_id("UniqueID:   501  \n", "UniqueID") == Some(501));
Ok(())
});
}

#[test]
fn a_dscl_answer_only_answers_for_the_attribute_asked_for() {
rt::testing::check(|| {
// A whole record (a `-read` without a key) holds every attribute; only the named one counts.
let record: Str = Str::lit("NFSHomeDirectory: /Users/alice\nUniqueID: 501\nPrimaryGroupID: 20\n");
assert!(parse_dscl_id(&record.clone(), "UniqueID") == Some(501));
assert!(parse_dscl_id(&record.clone(), "PrimaryGroupID") == Some(20));
// A longer attribute name is another attribute, and a group record has no UniqueID.
assert!(no_id(parse_dscl_id("UniqueIDString: 7\n", "UniqueID")));
assert!(no_id(parse_dscl_id("UniqueID: 501\n", "PrimaryGroupID")));
Ok(())
});
}

#[test]
fn a_dscl_answer_that_is_missing_malformed_or_out_of_range_is_not_a_name() {
rt::testing::check(|| {
// A record Directory Services does not hold prints nothing on stdout (`dscl` fails instead).
assert!(no_id(parse_dscl_id("", "UniqueID")));
assert!(no_id(parse_dscl_id("\n", "UniqueID")));
// A line with no ':' names nothing; a following good line still answers.
assert!(parse_dscl_id("broken\nUniqueID: 9\n", "UniqueID") == Some(9));
assert!(no_id(parse_dscl_id("broken\n", "UniqueID")));
// A non-number, a signed one and a trailing letter are all not ids.
assert!(no_id(parse_dscl_id("UniqueID: alice\n", "UniqueID")));
assert!(no_id(parse_dscl_id("UniqueID: -1\n", "UniqueID")));
assert!(no_id(parse_dscl_id("UniqueID: 501x\n", "UniqueID")));
// Past `uid_t`'s own width the value is refused, never truncated to a different id.
assert!(no_id(parse_dscl_id("UniqueID: 4294967296\n", "UniqueID")));
assert!(no_id(parse_dscl_id("UniqueID: 18446744073709551616\n", "UniqueID")));
Ok(())
});
}

#[test]
fn a_dscl_lookup_name_can_only_name_one_record_below_users_or_groups() {
rt::testing::check(|| {
assert!(ds_name_ok(b"alice"));
assert!(ds_name_ok(b"alice smith"));
assert!(ds_name_ok(b"_www"));
// Empty, dot entries, a separator and a NUL would name another record (or end the word).
assert!(!ds_name_ok(b""));
assert!(!ds_name_ok(b"."));
assert!(!ds_name_ok(b".."));
assert!(!ds_name_ok(b"a/b"));
assert!(!ds_name_ok(b"/etc"));
assert!(!ds_name_ok(b"alice/../../System"));
assert!(!ds_name_ok(b"alice\x00x"));
assert!(!ds_name_ok(b"\x00"));
assert!(!ds_name_ok(b"alice\n"));
assert!(!ds_name_ok(b"alice\t"));
assert!(!ds_name_ok(b"alice\x7f"));
Ok(())
});
}

pub struct DenyProcess;
impl DenyProcess {
pub fn provide() -> rt::service::Provided {
rt::sys::PROCESS.provide_fixed(&(&Self as &dyn rt::sys::Process))
}
}
impl rt::sys::Process for DenyProcess {
fn run_status(&self, _cmd: &Command) -> Result<Output, IoError> {
assert!(false);
Err(rt::sys::io(IoKind::Denied, "unexpected process spawn"))
}
fn self_path(&self) -> Result<Str, IoError> {
Err(rt::sys::io(IoKind::Denied, "unexpected"))
}
fn pid(&self) -> u32 {
1
}
fn kill(&self, _pid: u64, _sig: i32) -> Result<(), Errno> {
Ok(())
}
fn ignore_sigpipe(&self) {

}
fn exit(&self, _code: u8) {

}
}

#[test]
fn o_reads_etc_passwd_first_so_a_listed_name_asks_directory_services_nothing() {
rt::testing::check(|| {
{
let _layer_1 = rt::sys::SystemFs::provide();
let _layer_2 = DenyProcess::provide();

assert!(resolve_name(DsSide::User, b"root") == Some(0));
// macOS keeps `staff` at 20 in /etc/group; Linux's own group table is its own fact.
if cfg!(target_os = "macos") {
assert!(resolve_name(DsSide::Group, b"staff") == Some(20));
}
// A name /etc/passwd lacks is exactly where Darwin falls through to `dscl`; elsewhere no
// further database exists, so it is not a name.
if cfg!(target_os = "linux") {
assert!(no_id(resolve_name(DsSide::User, b"bfd-no-such-user-zz")));
};
Ok(())
}
});
}
