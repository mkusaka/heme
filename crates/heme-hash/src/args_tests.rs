//! The test of `apps/bhash/bhash_tests.blood` about nothing but arguments.
use super::*;

fn parse_words(args: &[&str]) -> Result<(Options, Vec<Source>), Fault> {
    parse_args(args.iter().map(|a| a.as_bytes().to_vec()).collect())
}
fn parsed(args: &[&str]) -> (Options, Vec<Source>) {
    parse_words(args).unwrap_or_else(|_| panic!("{args:?}"))
}
fn is_file(source: &Source, path: &[u8]) -> bool {
    matches!(source, Source::File(p) if p == path)
}

#[test]
fn parse_words_resolves_algorithm_order_flags_dashes_stdin_help_version_and_bad_input() {
    let args = [
        "--sha256", "--blake3", "-a", "sha256", "-cq", "--tag", "--", "-f",
    ];
    let (o, files) = parsed(&args);
    assert!(matches!(o.alg, Some(Alg::Sha256)));
    assert!(o.check && o.quiet && o.tag);
    assert!(files.len() == 1 && is_file(&files[0], b"-f"));
    let (o, _) = parsed(&["--algorithm=sha256", "--blake3"]);
    assert!(matches!(o.alg, Some(Alg::Blake3)));

    for args in [&["-h"][..], &["--help"], &["-h", "-V"]] {
        assert!(matches!(parse_words(args), Err(Fault::Help)), "{args:?}");
    }
    let version = format!("hhash {}\n", env!("CARGO_PKG_VERSION"));
    for args in [
        &["-V"][..],
        &["--version"],
        &["-V", "-a", "md5"],
        &["--version", "--bogus"],
        &["-V", "--bogus"],
        &["-V", "-a"],
        &["-V", "-h"],
        &["-cV"],
        &["-V", "-V"],
    ] {
        let got = parse_words(args);
        assert!(
            matches!(got, Err(Fault::Version(v)) if v == version),
            "{args:?}"
        );
    }
    for args in [
        &["-a", "md5", "--blake3"][..],
        &["-a", "-V"],
        &["--bogus", "--version"],
    ] {
        assert!(matches!(parse_words(args), Err(Fault::Usage)), "{args:?}");
    }

    let (o, files) = parsed(&["-ca", "sha256", "-", "--", "-", "-h", "-V"]);
    assert!(matches!(o.alg, Some(Alg::Sha256)) && o.check);
    assert!(files.len() == 4);
    assert!(matches!(files[0], Source::Stdin));
    assert!(is_file(&files[1], b"-"));
    assert!(is_file(&files[2], b"-h"));
    assert!(is_file(&files[3], b"-V"));

    // An option has to be UTF-8, and a path keeps its bytes.
    let bad_flag = parse_args(vec![b"--\xff".to_vec()]);
    assert!(matches!(bad_flag, Err(Fault::Usage)));
    let path = b"bad_\xff_\x80.bin";
    let Ok((_, files)) = parse_args(vec![path.to_vec()]) else {
        panic!("a path that is not UTF-8");
    };
    assert!(files.len() == 1 && is_file(&files[0], path));
}
