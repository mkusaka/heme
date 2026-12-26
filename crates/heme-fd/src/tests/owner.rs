//! `owner_tests.blood`: the names of `-o`.

use super::support::deny_processes;
use crate::filter::{GROUP, USER, id_of, is_record_name, parse_directory_id};

/// dscl -read answers parse to the UniqueID / PrimaryGroupID they name
#[test]
fn dscl_read_answers_parse_to_the_uniqueid_primarygroupid_they_name() {
    // The two attributes `-o` asks for, exactly as `/usr/bin/dscl . -read` prints them.
    assert_eq!(parse_directory_id("UniqueID: 501\n", "UniqueID"), Some(501));
    assert_eq!(
        parse_directory_id("PrimaryGroupID: 20\n", "PrimaryGroupID"),
        Some(20)
    );
    // The ends of the POSIX id range are ids, not refusals.
    assert_eq!(parse_directory_id("UniqueID: 0\n", "UniqueID"), Some(0));
    assert_eq!(
        parse_directory_id("UniqueID: 4294967295\n", "UniqueID"),
        Some(4294967295)
    );
    // Padding after the colon or before the newline is not part of the number.
    assert_eq!(
        parse_directory_id("UniqueID:   501  \n", "UniqueID"),
        Some(501)
    );
}

/// a dscl answer only answers for the attribute asked for
#[test]
fn a_dscl_answer_only_answers_for_the_attribute_asked_for() {
    // A whole record (a `-read` without a key) holds every attribute; only the named one counts.
    let record = "NFSHomeDirectory: /Users/alice\nUniqueID: 501\nPrimaryGroupID: 20\n";
    assert_eq!(parse_directory_id(record, "UniqueID"), Some(501));
    assert_eq!(parse_directory_id(record, "PrimaryGroupID"), Some(20));
    // A longer attribute name is another attribute, and a group record has no UniqueID.
    assert_eq!(parse_directory_id("UniqueIDString: 7\n", "UniqueID"), None);
    assert_eq!(
        parse_directory_id("UniqueID: 501\n", "PrimaryGroupID"),
        None
    );
}

/// a dscl answer that is missing, malformed or out of range is not a name
#[test]
fn a_dscl_answer_that_is_missing_malformed_or_out_of_range_is_not_a_name() {
    // A record Directory Services does not hold prints nothing on stdout (`dscl` fails instead).
    assert_eq!(parse_directory_id("", "UniqueID"), None);
    assert_eq!(parse_directory_id("\n", "UniqueID"), None);
    // A line with no ':' names nothing; a following good line still answers.
    assert_eq!(
        parse_directory_id("broken\nUniqueID: 9\n", "UniqueID"),
        Some(9)
    );
    assert_eq!(parse_directory_id("broken\n", "UniqueID"), None);
    // A non-number, a signed one and a trailing letter are all not ids.
    assert_eq!(parse_directory_id("UniqueID: alice\n", "UniqueID"), None);
    assert_eq!(parse_directory_id("UniqueID: -1\n", "UniqueID"), None);
    assert_eq!(parse_directory_id("UniqueID: 501x\n", "UniqueID"), None);
    // Past `uid_t`'s own width the value is refused, never truncated to a different id.
    assert_eq!(
        parse_directory_id("UniqueID: 4294967296\n", "UniqueID"),
        None
    );
    assert_eq!(
        parse_directory_id("UniqueID: 18446744073709551616\n", "UniqueID"),
        None
    );
}

/// a dscl lookup name can only name one record below /Users or /Groups
#[test]
fn a_dscl_lookup_name_can_only_name_one_record_below_users_or_groups() {
    assert!(is_record_name("alice"));
    assert!(is_record_name("alice smith"));
    assert!(is_record_name("_www"));
    // Empty, dot entries, a separator and a NUL would name another record (or end the word).
    assert!(!is_record_name(""));
    assert!(!is_record_name("."));
    assert!(!is_record_name(".."));
    assert!(!is_record_name("a/b"));
    assert!(!is_record_name("/etc"));
    assert!(!is_record_name("alice/../../System"));
    assert!(!is_record_name("alice\x00x"));
    assert!(!is_record_name("\x00"));
    assert!(!is_record_name("alice\n"));
    assert!(!is_record_name("alice\t"));
    assert!(!is_record_name("alice\x7f"));
}

/// -o reads /etc/passwd first, so a listed name asks Directory Services nothing
#[test]
fn o_reads_etc_passwd_first_so_a_listed_name_asks_directory_services_nothing() {
    deny_processes();
    assert_eq!(id_of("root", &USER), Some(0));
    // macOS keeps `staff` at 20 in /etc/group; Linux's own group table is its own fact.
    if cfg!(target_os = "macos") {
        assert_eq!(id_of("staff", &GROUP), Some(20));
    }
    // Only macOS has another place to look for a name that /etc/passwd lacks.
    if cfg!(target_os = "linux") {
        assert_eq!(id_of("bfd-no-such-user-zz", &USER), None);
    }
}
