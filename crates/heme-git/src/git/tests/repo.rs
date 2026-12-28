//! `pkg/git/repo_tests.blood`.
use super::*;

/// `parse_config_object_format`'s result for config text `s`.
pub(crate) fn cfg_format(s: &str) -> Result<ObjectFormat, Error> {
    let raw: Vec<u8> = s.as_bytes().to_vec();
    parse_config_object_format(&raw)
}

/// `parse_config_object_format`'s failure for config text `s`, or `.None` on success.
pub(crate) fn cfg_error(s: &str) -> Option<Error> {
    let raw: Vec<u8> = s.as_bytes().to_vec();
    match 'try_1: {
        let _ = match parse_config_object_format(&raw) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

/// `prefix` followed by config text `s` as raw bytes.
pub(crate) fn cfg_prefixed_bytes(prefix: &[u8], s: &str) -> Vec<u8> {
    let src: Vec<u8> = s.as_bytes().to_vec();
    let mut raw: Vec<u8> = Vec::new();
    for k in 0u64..prefix.len() as u64 {
        raw.push(prefix[k as usize]);
    }
    let body = &src[..];
    for k in 0u64..body.len() as u64 {
        raw.push(body[k as usize]);
    }
    raw
}

/// `parse_config_object_format`'s result for raw `prefix` bytes followed by config text `s`.
pub(crate) fn cfg_format_with_prefix(prefix: &[u8], s: &str) -> Result<ObjectFormat, Error> {
    let raw: Vec<u8> = cfg_prefixed_bytes(prefix, s);
    parse_config_object_format(&raw)
}

/// `parse_config_object_format`'s failure for raw `prefix` bytes followed by config text `s`.
pub(crate) fn cfg_error_with_prefix(prefix: &[u8], s: &str) -> Option<Error> {
    let raw: Vec<u8> = cfg_prefixed_bytes(prefix, s);
    match 'try_4: {
        let _ = match parse_config_object_format(&raw) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

/// `parse_config_object_format`'s failure with each `@` in `s` replaced by a NUL byte.
pub(crate) fn cfg_error_with_nul(s: &str) -> Option<Error> {
    let src: Vec<u8> = s.as_bytes().to_vec();
    let mut raw: Vec<u8> = Vec::new();
    let body = &src[..];
    for k in 0u64..body.len() as u64 {
        raw.push(if body[k as usize] == b'@' {
            0
        } else {
            body[k as usize]
        });
    }
    match 'try_6: {
        let _ = match parse_config_object_format(&raw) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

#[test]
fn repo_config_version_0_and_absent_default_to_sha1_and_ignore_extensions() {
    rt::testing::check(|| {
        assert!(cfg_format("")? == ObjectFormat::Sha1);
        assert!(cfg_format("# comment\n; another comment\n")? == ObjectFormat::Sha1);
        assert!(
            cfg_format("[extensions]\nobjectformat = sha256\nworktreeConfig = true\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 0\n[extensions]\nobjectformat = blake3\nworktreeConfig\n"
            )? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[extensions]\nobjectformat = sha256\nworktreeConfig = true\n[core]\nrepositoryformatversion = 0\n"
            )? == ObjectFormat::Sha1
        );
        assert!(cfg_format("[core \"x\"]\nrepositoryformatversion = 2\n")? == ObjectFormat::Sha1);
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 0\n[extensions \"x\"]\nbogus = 1\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 2\nrepositoryformatversion = 0\n")?
                == ObjectFormat::Sha1
        );
        Ok(())
    });
}

#[test]
fn repo_config_version_1_accepts_sha1_sha256_noop_and_leading_zeros() {
    rt::testing::check(|| {
        assert!(cfg_format("[core]\nrepositoryformatversion = 1\n")? == ObjectFormat::Sha1);
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha1\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = SHA256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"sha256\"\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions]\nnoop = true\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions]\nnoop = false\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions]\nnoop\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[extensions]\nobjectformat = sha256\n[core]\nrepositoryformatversion = 1\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 00001\n[extensions]\nobjectformat = sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 000000000000000000001\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = bogus\nobjectformat = sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256\nobjectformat = sha1\n"
            )? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\r\nrepositoryformatversion = 1 # comment\r\n[extensions]\r\nobjectformat = sha256 ; comment\r\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[core \"x\"]\nrepositoryformatversion = 2\n"
            )? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[core.sub]\nrepositoryformatversion = 2\n"
            )? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[core \"a]b\"]\nrepositoryformatversion = 2\n"
            )? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[core \"a\\\"b\"]\nrepositoryformatversion = 2\n"
            )? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[core \"a\\\\b\"]\nrepositoryformatversion = 2\n"
            )? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256\n[remote\r\"origin\"]\nurl = here\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256\n[remote \r\t\"origin\"]\nurl = here\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[core\r\"sub\"]\nrepositoryformatversion = 2\n"
            )? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[remote \"a\\xb\"]\nurl = here\n")?
                == ObjectFormat::Sha1
        );
        Ok(())
    });
}

#[test]
fn repo_config_version_1_rejects_unsupported_extensions_and_objectformat_values() {
    rt::testing::check(|| {
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions]\nworktreeConfig = true\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions]\nrefStorage = reftable\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions]\nworktreeConfig\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nworktreeConfig = true # cmt\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha512\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256\nobjectformat = bogus\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[extensions]\nworktreeConfig = true\n[core]\nrepositoryformatversion = 1\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions \"x\"]\nbogus = 1\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions.x]\nbogus = 1\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions \"x\"]\nnoop = 1\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions \"x\"]\nobjectformat = sha256\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions \"x\"]\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions.x]\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions\r\"sub\"]\nbogus = 1\n")
                == Some(Error::UnsupportedFormat)
        );
        Ok(())
    });
}

#[test]
fn repo_config_versions_2_and_decimal_overflow_fail_unsupportedformat_without_trapping() {
    rt::testing::check(|| {
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 2\n") == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 3\n") == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 99\n") == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 18446744073709551615\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 18446744073709551616\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 99999999999999999999\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 9999999999999999999999999999999999999999\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 18446744073709551616\nrepositoryformatversion = 0\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 18446744073709551615\nrepositoryformatversion = 0\n"
            )? == ObjectFormat::Sha1
        );
        Ok(())
    });
}

#[test]
fn repo_config_empty_valueless_or_non_numeric_repositoryformatversion_fails_badgitfile() {
    rt::testing::check(|| {
        assert!(cfg_error("[core]\nrepositoryformatversion =\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion = \"\"\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion = abc\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion = -1\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion = +1\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion = 1.0\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion ; note\n") == Some(Error::BadGitFile));
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 18446744073709551616abc\n")
                == Some(Error::BadGitFile)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 18446744073709551616abc\nrepositoryformatversion = 0\n"
            ) == Some(Error::BadGitFile)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = abc\nrepositoryformatversion = 0\n")
                == Some(Error::BadGitFile)
        );
        Ok(())
    });
}

#[test]
fn repo_config_continuations_inline_headers_quotes_and_utf_8_bom() {
    rt::testing::check(|| {
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nnoop = x\\\n  y\n  objectformat = sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nnoop = x\\\n[core]\nrefStorage = reftable\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_format("[core]\neditor = vim \\\nrepositoryformatversion\n")? == ObjectFormat::Sha1
        );
        assert!(
            cfg_format("[alias]\nfoo = x\\\n[core]\nrepositoryformatversion = 2\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha\\\n256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha\\\r\n256\r\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \\\n  sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"sha\\\n256\"\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"sha\\\n  256\"\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha\"\"256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"sha256\" # x=y\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256 \"\"  \n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \" sha256 \"\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"sha256#x\"\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \\\"sha256\\\"\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = \"0001\"\n[extensions]\nobjectformat = sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(cfg_error("[core] repositoryformatversion=2\n") == Some(Error::UnsupportedFormat));
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion=1\n[extensions] refStorage = reftable\nobjectformat=sha256\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion=1\n[extensions] objectformat=sha256\n")?
                == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core] repositoryformatversion=1\n[core][extensions] objectformat=sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_error("[core] repositoryformatversion=1\n[extensions \"x\"] bogus = 1\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core] # hi\nrepositoryformatversion = 2\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\n# hi \\\nrepositoryformatversion = 2\n")
                == Some(Error::UnsupportedFormat)
        );
        let bom: &[u8] = &[0xEF, 0xBB, 0xBF];
        let bom2: &[u8] = &[0xEF, 0xBB, 0xBF, 0xEF, 0xBB, 0xBF];
        let nl_bom: &[u8] = &[10, 0xEF, 0xBB, 0xBF];
        assert!(
            cfg_error_with_prefix(bom, "[core]\nrepositoryformatversion = 2\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_format_with_prefix(
                bom,
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_error_with_prefix(bom2, "[core]\nrepositoryformatversion = 2\n")
                == Some(Error::BadGitFile)
        );
        assert!(
            cfg_error_with_prefix(nl_bom, "[core]\nrepositoryformatversion = 2\n")
                == Some(Error::BadGitFile)
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions]\nnoop = a\\")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256 \\"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions]\nnoop   \t\n")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format("[core]\nrepositoryformatversion = 1\n[extensions]\nnoop")?
                == ObjectFormat::Sha1
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\"  sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\"\tsha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\"\rsha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\" \\\n  sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\" \"\" sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\" \\\n \"\" sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\\\n\" sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = \"\" 1\n[extensions]\nobjectformat = sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_format(
                "[core]\nrepositoryformatversion = \"\" \\\n 1\n[extensions]\nobjectformat = sha256\n"
            )? == ObjectFormat::Sha256
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = \"\" 2\n")
                == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = \"\"   \"\"\n") == Some(Error::BadGitFile)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\"   \"\"\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \"\" \\\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = \" \" sha256\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(
            cfg_error(
                "[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256 \"\"\n"
            ) == Some(Error::UnsupportedFormat)
        );
        assert!(cfg_error("[core]\nrepositoryformatversion = 1 \"\"\n") == Some(Error::BadGitFile));
        Ok(())
    });
}

#[test]
fn repo_config_rejects_malformed_syntax_escapes_and_nul_bytes() {
    rt::testing::check(|| {
        assert!(cfg_error("[core\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[]\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[ core ]\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core\"a\"]\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core \"a\" ]\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core \"a\nb\"]\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core \"a\\\nb\"]\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nname = \"abc\n") == Some(Error::BadGitFile));
        assert!(
            cfg_error("[alias]\nfoo = \"line1\n[core]\nrepositoryformatversion = 2\n\"\n")
                == Some(Error::BadGitFile)
        );
        assert!(cfg_error("[core]\nname = \"abc") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nname = \"abc\\") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nname = a\\q\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nnoop = a\\ \nb\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nnoop = a\\\r x\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\n1a = b\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\na_b = c\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\n= 1\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[extensions]\nnoop ; note\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[extensions]\nnoop # x=y\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion # a=0\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion ; note\n") == Some(Error::BadGitFile));
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions]\nworktreeConfig # cmt\n")
                == Some(Error::BadGitFile)
        );
        assert!(
            cfg_error("[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat # x=y\n")
                == Some(Error::BadGitFile)
        );
        assert!(
            cfg_error_with_nul("[core]\n# a@b\nrepositoryformatversion = 1\n")
                == Some(Error::BadGitFile)
        );
        assert!(cfg_error_with_nul("[core@]\n") == Some(Error::BadGitFile));
        assert!(cfg_error_with_nul("[extensions \"a@b\"]\nnoop = 1\n") == Some(Error::BadGitFile));
        assert!(
            cfg_error_with_nul("[core]\nrepos@itoryformatversion = 1\n") == Some(Error::BadGitFile)
        );
        assert!(
            cfg_error_with_nul("[core]\nrepositoryformatversion = 1@\n") == Some(Error::BadGitFile)
        );
        assert!(cfg_error("[remote\r\n\"origin\"]\nurl = here\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[remote\r]\nurl = here\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[core]\nrepositoryformatversion\r= 1\n") == Some(Error::BadGitFile));
        assert!(cfg_error("[ \"x\"]\nk = 1\n") == Some(Error::BadGitFile));
        Ok(())
    });
}

#[test]
fn repo_object_format_validates_on_disk_config_and_defaults_when_absent() {
    rt::testing::check(|| {
        let _layer_11 = rt::sys::SystemEnv::provide();
        let _layer_12 = rt::sys::SystemFs::provide();

        let tmp: TempDir = rt::TempDir::with_prefix("blood-git-repo-cfg")?;
        let mut tmp_scope = Scoped::new(tmp, rt::TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let flavor: PathFlavor = rt::path::host_flavor();
        let dir: Str = rt::path::join_in(flavor, &rt::TempDir::path(tmp), "repo");
        rt::sys::fs::make_dir_all(&dir)?;
        let cfg_path: Str = rt::path::join_in(flavor, &dir, "config");
        let repo: Repo = Repo {
            root: Str::new(),
            git_dir: dir.clone(),
            common_dir: dir,
            prefix: Str::new(),
            bare: true,
        };
        assert!(repo.object_format()? == ObjectFormat::Sha1);
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\nrepositoryformatversion = 1\n[extensions]\nobjectformat = sha256\n"
                .as_bytes()
                .to_vec(),
        )?;
        assert!(repo.object_format()? == ObjectFormat::Sha256);
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\nrepositoryformatversion = 1\n[extensions] objectformat = sha256\n"
                .as_bytes()
                .to_vec(),
        )?;
        assert!(repo.object_format()? == ObjectFormat::Sha256);
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\nrepositoryformatversion = 2\n".as_bytes().to_vec(),
        )?;
        assert!(
            (match 'try_7: {
                let _ = match repo.object_format() {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(Error::UnsupportedFormat)) => true,
                Err(e) => return Err(e.clone().into()),
            })
        );
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\nrepositoryformatversion = 1\n[extensions]\nworktreeConfig = true\n"
                .as_bytes()
                .to_vec(),
        )?;
        assert!(
            (match 'try_8: {
                let _ = match repo.object_format() {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(Error::UnsupportedFormat)) => true,
                Err(e) => return Err(e.clone().into()),
            })
        );
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\nrepositoryformatversion = 999999999999999999999999999999\n"
                .as_bytes()
                .to_vec(),
        )?;
        assert!(
            (match 'try_9: {
                let _ = match repo.object_format() {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(Error::UnsupportedFormat)) => true,
                Err(e) => return Err(e.clone().into()),
            })
        );
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\nrepositoryformatversion = abc\n"
                .as_bytes()
                .to_vec(),
        )?;
        assert!(
            (match 'try_10: {
                let _ = match repo.object_format() {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(Error::BadGitFile)) => true,
                Err(e) => return Err(e.into()),
            })
        );
        Ok(())
    });
}

#[test]
fn open_bare_rejects_nul_and_embedded_newlines_in_commondir() {
    rt::testing::check(|| {
        let _layer_15 = rt::sys::SystemEnv::provide();
        let _layer_16 = rt::sys::SystemFs::provide();

        let tmp: TempDir = rt::TempDir::with_prefix("blood-git-bare-commondir")?;
        let mut tmp_scope = Scoped::new(tmp, rt::TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir: Str = rt::path::join(&tmp.path(), "bare");
        rt::sys::fs::make_dir_all(&rt::path::join(&dir, "objects"))?;
        rt::sys::fs::write(
            &rt::path::join(&dir, "HEAD"),
            &"ref: refs/heads/main\n".as_bytes().to_vec(),
        )?;
        let commondir: Str = rt::path::join(&dir, "commondir");
        rt::sys::fs::write(&commondir, &".\r\n".as_bytes().to_vec())?;
        assert_eq!(&*open_bare(&dir)?.common_dir, &*dir);
        let mut with_nul: Vec<u8> = "../common".as_bytes().to_vec();
        with_nul.push(0);
        with_nul.push(b'\n');
        let malformed: Vec<Vec<u8>> = vec![
            "../common\nignored\n".as_bytes().to_vec(),
            "../common\rignored\n".as_bytes().to_vec(),
            with_nul,
        ];
        for raw in malformed.iter() {
            rt::sys::fs::write(&commondir, raw)?;
            assert!(
                (match 'try_14: {
                    let _ = match open_bare(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(rt::OneOf2::A(Error::BadGitFile)) => true,
                    Err(e) => return Err(e.into()),
                })
            );
        }
        Ok(())
    });
}

/// `parse_config_file_mode`'s result for config text `s`.
pub(crate) fn cfg_file_mode(s: &str) -> Result<Option<FileMode>, Error> {
    let raw = s.as_bytes().to_vec();
    parse_config_file_mode(&raw)
}

/// `parse_config_file_mode`'s failure for config text `s`, or `.None` on success.
pub(crate) fn cfg_file_mode_error(s: &str) -> Option<Error> {
    let raw = s.as_bytes().to_vec();
    match 'try_17: {
        let _ = match parse_config_file_mode(&raw) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

#[test]
fn repo_config_core_filemode_parsing_overrides_and_fail_closed_errors() {
    rt::testing::check(|| {
        assert!(matches!(cfg_file_mode("")?, None));
        assert!(matches!(cfg_file_mode("[core]\n")?, None));
        assert!(matches!(
            cfg_file_mode("[core \"sub\"]\nfilemode = false\n")?,
            None
        ));
        assert!(matches!(
            cfg_file_mode("[core.sub]\nfilemode = false\n")?,
            None
        ));
        assert!(matches!(
            cfg_file_mode("[other]\nfilemode = false\n")?,
            None
        ));
        let trues: Vec<Str> = vec![
            Str::lit("[core]\nfilemode = true\n"),
            Str::lit("[core]\nfilemode = TRUE\n"),
            Str::lit("[core]\nfilemode = yes\n"),
            Str::lit("[core]\nfilemode = Yes\n"),
            Str::lit("[core]\nfilemode = on\n"),
            Str::lit("[core]\nfilemode = ON\n"),
            Str::lit("[core]\nfilemode = 1\n"),
            Str::lit("[core]\nfilemode\n"),
            Str::lit("[core]\nfilemode\r\n"),
            Str::lit("[core]\nfilemode"),
            Str::lit("[CORE] FileMode = \"true\" # cmt\n"),
        ];
        for s in trues.iter() {
            assert!(cfg_file_mode(s)? == Some(FileMode::Track));
        }
        let falses: Vec<Str> = vec![
            Str::lit("[core]\nfilemode = false\n"),
            Str::lit("[core]\nfilemode = FALSE\n"),
            Str::lit("[core]\nfilemode = no\n"),
            Str::lit("[core]\nfilemode = No\n"),
            Str::lit("[core]\nfilemode = off\n"),
            Str::lit("[core]\nfilemode = OFF\n"),
            Str::lit("[core]\nfilemode = 0\n"),
            Str::lit("[core]\nfilemode =\n"),
            Str::lit("[core]\nfilemode = \"\"\n"),
            Str::lit("[core]\nfilemode = # cmt\n"),
            Str::lit("[core]\nfilemode = \"false\" ; cmt\n"),
            Str::lit("[core]\nfilemode = fa\\\nlse\n"),
            Str::lit("[core] filemode = false\n"),
        ];
        for s in falses.iter() {
            assert!(cfg_file_mode(s)? == Some(FileMode::Ignore));
        }
        let bom_raw = cfg_prefixed_bytes(&[0xEF, 0xBB, 0xBF], "[core]\nfilemode = false\n");
        assert!(parse_config_file_mode(&bom_raw)? == Some(FileMode::Ignore));
        // Last valid entry wins, including across repeated [core] sections.
        assert!(
            cfg_file_mode("[core]\nfilemode = false\nfilemode = true\n")? == Some(FileMode::Track)
        );
        assert!(
            cfg_file_mode("[core]\nfilemode = true\nfilemode = false\n")? == Some(FileMode::Ignore)
        );
        assert!(
            cfg_file_mode("[core]\nfilemode = false\n[other]\n[core]\nfilemode = true\n")?
                == Some(FileMode::Track)
        );
        assert!(cfg_file_mode("[core]\nfilemode = false\nfilemode\n")? == Some(FileMode::Track));
        assert!(cfg_file_mode("[core]\nfilemode = true\nfilemode =\n")? == Some(FileMode::Ignore));
        // Invalid values fail immediately even when overridden later.
        let bads: Vec<Str> = vec![
            Str::lit("[core]\nfilemode = maybe\n"),
            Str::lit("[core]\nfilemode = maybe\nfilemode = false\n"),
            Str::lit("[core]\nfilemode = \" \"\n"),
            Str::lit("[core]\nfilemode = tru\n"),
            Str::lit("[core]\nfilemode # cmt\n"),
            Str::lit("[core]\nfilemode = \"fa\\qlse\"\n"),
        ];
        for s in bads.iter() {
            assert!(cfg_file_mode_error(s) == Some(Error::BadGitFile));
        }
        let mut nul_raw = "[core]\nfilemode = false@\n".as_bytes().to_vec();
        for k in 0..nul_raw.len() as u64 {
            if nul_raw[k as usize] == b'@' {
                nul_raw[k as usize] = 0;
            }
        }
        let nul_err: Option<Error> = match 'try_22: {
            let _ = match parse_config_file_mode(&nul_raw) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        assert!(nul_err == Some(Error::BadGitFile));
        // Isolation between filemode and objectFormat validation.
        assert!(cfg_format("[core]\nfilemode = maybe\n")? == ObjectFormat::Sha1);
        assert!(
            cfg_file_mode("[core]\nrepositoryformatversion = 2\nfilemode = false\n")?
                == Some(FileMode::Ignore)
        );
        assert!(
            cfg_file_mode("[core]\nrepositoryformatversion = abc\nfilemode = true\n")?
                == Some(FileMode::Track)
        );
        Ok(())
    });
}

#[test]
fn repo_config_core_filemode_integer_boolean_fallback_matches_git_parse_int() {
    rt::testing::check(|| {
        let trues: Vec<Str> = vec![
            Str::lit("1"),
            Str::lit("+1"),
            Str::lit("2"),
            Str::lit("-1"),
            Str::lit("000000000000000000001"),
            Str::lit("010"),
            Str::lit("-010"),
            Str::lit("017777777777"),
            Str::lit("-020000000000"),
            Str::lit("00000000000000000000017777777777"),
            Str::lit("-00000000000000000000020000000000"),
            Str::lit("0x1"),
            Str::lit("0X10"),
            Str::lit("-0x1"),
            Str::lit("0x7fffffff"),
            Str::lit("-0x80000000"),
            Str::lit("0x000000000000000000007fffffff"),
            Str::lit("-0x0000000000000000000080000000"),
            Str::lit("1k"),
            Str::lit("1K"),
            Str::lit("1m"),
            Str::lit("1M"),
            Str::lit("1g"),
            Str::lit("1G"),
            Str::lit("-1g"),
            Str::lit("-2g"),
            Str::lit("2097151k"),
            Str::lit("-2097152k"),
            Str::lit("2047m"),
            Str::lit("-2048m"),
            Str::lit("0x1k"),
            Str::lit("010k"),
            Str::lit("0x1g"),
            Str::lit("-0x2g"),
            Str::lit("0x7ffm"),
            Str::lit("-0x800m"),
            Str::lit("2147483647"),
            Str::lit("-2147483648"),
            Str::lit("\" 2\""),
            Str::lit("\"\\t2\""),
            Str::lit("\"\\n2\""),
            Str::lit("\" +0x1k\""),
            Str::lit("\" 1k\""),
        ];
        for v in trues.iter() {
            assert!(
                cfg_file_mode(&rt::text(&[&"[core]\nfilemode = ", &v, &"\n"]))?
                    == Some(FileMode::Track)
            );
        }
        let falses: Vec<Str> = vec![
            Str::lit("0"),
            Str::lit("00"),
            Str::lit("00000000000000000000"),
            Str::lit("+0"),
            Str::lit("-0"),
            Str::lit("0x0"),
            Str::lit("0x00"),
            Str::lit("+0x0"),
            Str::lit("-0x0"),
            Str::lit("0k"),
            Str::lit("00k"),
            Str::lit("+0k"),
            Str::lit("-0k"),
            Str::lit("0g"),
            Str::lit("-0g"),
            Str::lit("0x0k"),
            Str::lit("0x0g"),
            Str::lit("000000000000000000000000000000g"),
            Str::lit("\" 0\""),
            Str::lit("\" -0\""),
        ];
        for v in falses.iter() {
            assert!(
                cfg_file_mode(&rt::text(&[&"[core]\nfilemode = ", &v, &"\n"]))?
                    == Some(FileMode::Ignore)
            );
        }
        // Raw C-locale vertical tab, form feed, and CR count as leading whitespace in strtoimax.
        for &ws in [0x0Bu8, 0x0Cu8, b'\r'].iter() {
            let mut raw = "[core]\nfilemode = \"@2\"\n".as_bytes().to_vec();
            for k in 0..raw.len() as u64 {
                if raw[k as usize] == b'@' {
                    raw[k as usize] = ws;
                }
            }
            assert!(parse_config_file_mode(&raw)? == Some(FileMode::Track));
        }
        // Overflowing, unsupported-radix, trailing-space, and malformed tokens fail BadGitFile.
        let bads: Vec<Str> = vec![
            Str::lit("+"),
            Str::lit("-"),
            Str::lit("++1"),
            Str::lit("--1"),
            Str::lit("+-1"),
            Str::lit("+ 1"),
            Str::lit("- 1"),
            Str::lit("0x"),
            Str::lit("0X"),
            Str::lit("+0x"),
            Str::lit("-0x"),
            Str::lit("0xk"),
            Str::lit("0xG"),
            Str::lit("0x-1"),
            Str::lit("08"),
            Str::lit("08k"),
            Str::lit("09"),
            Str::lit("0b0"),
            Str::lit("0b1"),
            Str::lit("0B1"),
            Str::lit("k"),
            Str::lit("+k"),
            Str::lit("-k"),
            Str::lit("1a"),
            Str::lit("1_0"),
            Str::lit("1.0"),
            Str::lit("1t"),
            Str::lit("1kb"),
            Str::lit("0k0"),
            Str::lit("1 k"),
            Str::lit("2147483648"),
            Str::lit("-2147483649"),
            Str::lit("99999999999999999999999999"),
            Str::lit("020000000000"),
            Str::lit("-020000000001"),
            Str::lit("00000000000000000000020000000000"),
            Str::lit("000000000000000000002147483647"),
            Str::lit("0x80000000"),
            Str::lit("-0x80000001"),
            Str::lit("0x0000000000000000000080000000"),
            Str::lit("2097152k"),
            Str::lit("-2097153k"),
            Str::lit("2048m"),
            Str::lit("-2049m"),
            Str::lit("2g"),
            Str::lit("-3g"),
            Str::lit("0x2g"),
            Str::lit("0x800m"),
            Str::lit("\"2 \""),
            Str::lit("\" 2 \""),
            Str::lit("\"0 \""),
            Str::lit("\"1k \""),
            Str::lit("\"2\\t\""),
            Str::lit("\"\\t\""),
            Str::lit("\"\\b2\""),
            Str::lit("\" true\""),
            Str::lit("\" false\""),
        ];
        for v in bads.iter() {
            assert!(
                cfg_file_mode_error(&rt::text(&[&"[core]\nfilemode = ", &v, &"\n"]))
                    == Some(Error::BadGitFile)
            );
        }
        // Overflow fails immediately even when overridden by a later valid entry.
        assert!(
            cfg_file_mode_error("[core]\nfilemode = 2147483648\nfilemode = false\n")
                == Some(Error::BadGitFile)
        );
        Ok(())
    });
}

#[test]
fn repo_file_mode_reads_config_defaults_when_absent_and_rejects_bad_values() {
    rt::testing::check(|| {
        let _layer_29 = rt::sys::SystemEnv::provide();
        let _layer_30 = rt::sys::SystemFs::provide();

        let tmp = rt::TempDir::with_prefix("blood-git-repo-fm")?;
        let mut tmp_scope = Scoped::new(tmp, rt::TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let flavor = rt::path::host_flavor();
        let dir = rt::path::join_in(flavor, &tmp.path(), "repo");
        rt::sys::fs::make_dir_all(&dir)?;
        let cfg_path = rt::path::join_in(flavor, &dir, "config");
        let repo = Repo {
            root: Str::new(),
            git_dir: dir.clone(),
            common_dir: dir,
            prefix: Str::new(),
            bare: true,
        };
        let want_default: FileMode = match target_os() {
            _ => FileMode::Track,
        };
        assert!(repo_file_mode(&repo)? == want_default);
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\n\tfilemode = false\n".as_bytes().to_vec(),
        )?;
        assert!(repo_file_mode(&repo)? == FileMode::Ignore);
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\n\tfilemode = true\n".as_bytes().to_vec(),
        )?;
        assert!(repo_file_mode(&repo)? == FileMode::Track);
        rt::sys::fs::write(
            &cfg_path,
            &"[core]\n\tfilemode = nope\n".as_bytes().to_vec(),
        )?;
        let bad = match 'try_28: {
            let _ = match repo_file_mode(&repo) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Error::BadGitFile)) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(bad);
        Ok(())
    });
}

#[test]
fn repo_config_version_1_accepts_extensions_relativeworktrees_and_rejects_bad_values() {
    rt::testing::check(|| {
        let v1_ext = "[core]\nrepositoryformatversion = 1\n[extensions]\n";
        let valid_vals: Vec<Str> = vec![
            Str::lit("true"),
            Str::lit("false"),
            Str::lit("1k"),
            Str::new(),
        ];
        for v in valid_vals.iter() {
            assert!(
                cfg_format(&rt::text(&[&v1_ext, &"relativeWorktrees = ", &v, &"\n"]))?
                    == ObjectFormat::Sha1
            );
        }
        let valid_cfgs: Vec<Str> = vec![
            rt::text(&[&v1_ext, &"relativeworktrees = true\n"]),
            rt::text(&[&v1_ext, &"RELATIVEWORKTREES = false\n"]),
            rt::text(&[&v1_ext, &"relativeWorktrees\n"]),
            Str::lit(
                "[extensions]\nrelativeWorktrees = true\n[core]\nrepositoryformatversion = 1\n",
            ),
            rt::text(&[&v1_ext, &"noop\nrelativeWorktrees = true\n"]),
        ];
        for cfg in valid_cfgs.iter() {
            assert!(cfg_format(cfg)? == ObjectFormat::Sha1);
        }
        assert!(
            cfg_format(&rt::text(&[
                &v1_ext,
                &"relativeWorktrees = true\nobjectFormat = sha256\n"
            ]))? == ObjectFormat::Sha256
        );
        // UnsupportedFormat takes precedence over an invalid relativeWorktrees value.
        let unsupported: Vec<Str> = vec![
            Str::lit(
                "[core]\nrepositoryformatversion = 2\n[extensions]\nrelativeWorktrees = bogus\n",
            ),
            rt::text(&[
                &v1_ext,
                &"relativeWorktrees = bogus\nworktreeConfig = true\n",
            ]),
            rt::text(&[
                &v1_ext,
                &"relativeWorktrees = bogus\nobjectformat = sha512\n",
            ]),
        ];
        for cfg in unsupported.iter() {
            assert!(cfg_error(cfg) == Some(Error::UnsupportedFormat));
        }
        // Invalid booleans fail BadGitFile, even when overridden by a later valid entry.
        let bad_cfgs: Vec<Str> = vec![
            rt::text(&[&v1_ext, &"relativeWorktrees = bogus\n"]),
            rt::text(&[&v1_ext, &"relativeWorktrees = 2147483648\n"]),
            rt::text(&[
                &v1_ext,
                &"relativeWorktrees = bogus\nrelativeWorktrees = true\n",
            ]),
            rt::text(&[&v1_ext, &"relativeWorktrees = bogus\nrelativeWorktrees\n"]),
        ];
        for cfg in bad_cfgs.iter() {
            assert!(cfg_error(cfg) == Some(Error::BadGitFile));
        }
        // Version 0 or absent ignores [extensions], including invalid relativeWorktrees values.
        let ignored: Vec<Str> = vec![
            Str::lit("[extensions]\nrelativeWorktrees = bogus\n"),
            Str::lit(
                "[core]\nrepositoryformatversion = 0\n[extensions]\nrelativeWorktrees = bogus\n",
            ),
            rt::text(&[
                &v1_ext,
                &"relativeWorktrees = bogus\n[core]\nrepositoryformatversion = 0\n",
            ]),
        ];
        for cfg in ignored.iter() {
            assert!(cfg_format(cfg)? == ObjectFormat::Sha1);
        }
        Ok(())
    });
}
