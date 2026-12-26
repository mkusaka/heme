//! Tests without an original in Blood.

use super::support::*;
use crate::par_walk::resolve_plan;

/// Linux has no listing that returns metadata, so its loop asks for each entry. That loop runs here
/// on every system.
#[test]
fn metadata_filters_find_the_same_with_and_without_a_bulk_listing() {
    let root = fresh("hfd_metadata_listing");
    fixture(&root);
    fs::write(join(&root, "large.txt"), [0; 5000]);
    fs::write(join(&root, "src/empty.txt"), "");
    fs::make_dir_all(join(&root, "src/empty"));
    assert!(mk_symlink_bfd("large.txt", join(&root, "link")));
    assert!(run_chmod_bfd("755", join(&root, "README.md")));
    let filters = [
        words!["-S", "+1k"],
        words!["-S", "-1k"],
        words!["-t", "e"],
        words!["-t", "x"],
        words!["-t", "x", "-t", "l"],
        words!["--changed-within", "1h"],
    ];
    for filter in filters {
        for base in [words![], words!["-I"], words!["-u", "-p"], words!["-L"]] {
            let mut opts = parse([base, filter.clone(), words!["", &root]].concat());
            assert_eq!(crate::resolve_changed(&mut opts, crate::wall_clock()), None);
            for threads in [1, 4] {
                let run = |in_listing| {
                    let plan = (threads > 1 || opts.follow).then(|| resolve_plan(threads));
                    let found = search_capture_with(&opts, plan, |search| {
                        search.meta_in_listing = in_listing;
                    });
                    probe_lines_sorted(String::from_utf8(found.captured).unwrap())
                };
                assert_same(run(false), run(cfg!(target_os = "macos")));
            }
        }
    }
}

/// The rules above a root see the root as it was written, also where the file system finds it under
/// another case.
#[test]
fn rules_of_a_parent_apply_to_a_root_in_the_case_it_was_written_in() {
    let root = fresh("hfd_root_case");
    fs::make_dir_all(join(&root, "A/x"));
    fs::write(join(&root, "A/x/b"), "");
    fs::write(join(&root, ".fdignore"), "a/**/b\n");
    let lower = join(&root, "a");
    if !std::path::Path::new(&lower).exists() {
        return;
    }
    assert_same(search(words![], "", &lower), words!["x/"]);
    assert_same(search(words![], "", join(&root, "A")), words!["x/", "x/b"]);
}
