//! Blood's tests of the order, the filter and the tree, one for one.
use super::*;
use crate::procs::sample as blank;

pub fn row(pid: u32, ppid: u32, name: &str, cpu: u64, rss: u64, start: i64) -> Row {
    let mut r = blank(pid, ppid, name);
    (r.p.uid, r.p.ruid, r.p.rss, r.p.start) = (1000, 1000, rss, (start, 0));
    r.p.args = vec![name.into(), "--flag".into()];
    (r.user, r.cpu, r.mem, r.elapsed) = ("alice".into(), cpu, rss / 1000, 10);
    r
}

pub fn sample() -> Vec<Row> {
    vec![
        row(1, 0, "init", 0, 5000, 100),
        row(20, 1, "shell", 50, 9000, 200),
        row(31, 20, "editor", 300, 2000, 300),
        row(32, 20, "Builder", 900, 1000, 400),
        row(40, 1, "daemon", 10, 7000, 150),
    ]
}

pub fn view(sort: Sort) -> View {
    View {
        sort,
        reverse: false,
        filter: String::new(),
        tree: false,
        kernel: false,
        own: 0,
    }
}

fn tree(sort: Sort) -> View {
    View {
        tree: true,
        ..view(sort)
    }
}

fn filtered(filter: &str, v: View) -> View {
    View {
        filter: filter.into(),
        ..v
    }
}

fn pids(rows: &[Row], lines: &[Line]) -> Vec<u32> {
    lines.iter().map(|l| rows[l.row].p.pid).collect()
}

pub fn order(rows: &[Row], v: &View) -> Vec<u32> {
    pids(rows, &arrange(rows, v))
}

fn at(l: &Line) -> (usize, &str) {
    (l.depth, &l.guide)
}

#[test]
fn the_default_sort_is_busiest_first_ties_by_pid() {
    assert_eq!(order(&sample(), &view(Sort::Cpu)), [32, 31, 20, 40, 1]);
}

#[test]
fn each_sort_key_orders_its_way_and_reverse_flips_it() {
    let rows = sample();
    assert_eq!(order(&rows, &view(Sort::Mem)), [20, 40, 1, 31, 32]);
    assert_eq!(order(&rows, &view(Sort::Pid)), [1, 20, 31, 32, 40]);
    assert_eq!(order(&rows, &view(Sort::Name)), [32, 40, 31, 1, 20]);
    assert_eq!(order(&rows, &view(Sort::Start)), [32, 31, 20, 40, 1]);
    let reverse = View {
        reverse: true,
        ..view(Sort::Pid)
    };
    assert_eq!(order(&rows, &reverse), [40, 32, 31, 20, 1]);
}

#[test]
fn hiding_the_kernel_drops_kernel_threads_in_a_flat_list_and_in_the_tree() {
    let mut rows = sample();
    rows[4].p.kernel = true;
    assert_eq!(order(&rows, &view(Sort::Pid)), [1, 20, 31, 32]);
    let shown = View {
        kernel: true,
        ..view(Sort::Pid)
    };
    assert_eq!(order(&rows, &shown).len(), 5);
    assert_eq!(order(&rows, &tree(Sort::Cpu)), [1, 20, 32, 31]);
}

#[test]
fn hiding_the_kernel_keeps_kernel_ancestors_out_of_the_tree_and_promotes_their_children() {
    let mut rows = [
        row(0, 0, "kernel_task", 0, 0, 0),
        row(1, 0, "launchd", 0, 1000, 10),
        row(2, 1, "khelper", 0, 0, 20),
        row(3, 2, "worker", 10, 500, 30),
        row(4, 1, "shell", 5, 500, 40),
    ];
    rows[0].p.kernel = true;
    rows[2].p.kernel = true;
    let lines = arrange(&rows, &tree(Sort::Pid));
    assert_eq!(pids(&rows, &lines), [1, 4, 3]);
    assert_eq!(at(&lines[0]), (0, ""));
    assert_eq!(at(&lines[1]), (1, "└─"));
    assert_eq!(at(&lines[2]), (0, ""));
    let lines = arrange(&rows, &filtered("shell", tree(Sort::Cpu)));
    assert_eq!(pids(&rows, &lines), [1, 4]);
    assert_eq!(at(&lines[0]), (0, ""));
    let shown = View {
        kernel: true,
        ..tree(Sort::Pid)
    };
    assert_eq!(order(&rows, &shown), [0, 1, 2, 3, 4]);
}

#[test]
fn a_filter_never_matches_hpm_itself_and_without_a_filter_hpm_is_listed() {
    let rows = sample();
    assert!(order(&rows, &filtered("32", view(Sort::Cpu))).contains(&32));
    let own = |v| View { own: 32, ..v };
    assert!(!order(&rows, &own(filtered("32", view(Sort::Cpu)))).contains(&32));
    assert_eq!(order(&rows, &own(view(Sort::Pid))).len(), 5);
}

#[test]
fn the_sort_key_cycles_through_every_key_and_back() {
    assert_eq!(Sort::Cpu.next(), Sort::Mem);
    assert_eq!(Sort::Mem.next(), Sort::Pid);
    assert_eq!(Sort::Pid.next(), Sort::Name);
    assert_eq!(Sort::Name.next(), Sort::Start);
    assert_eq!(Sort::Start.next(), Sort::Cpu);
    let named = |n| SORTS.iter().find(|s| s.0 == n).map(|s| s.1);
    assert_eq!(named("name"), Some(Sort::Name));
    assert_eq!(named("bogus"), None);
}

#[test]
fn the_filter_matches_name_command_user_and_exact_pid_ignoring_ascii_case() {
    let rows = sample();
    let hits = |f| order(&rows, &filtered(f, view(Sort::Cpu)));
    assert_eq!(hits("BUILD"), [32]);
    assert_eq!(hits("--flag").len(), 5);
    assert_eq!(hits("40"), [40]);
    assert_eq!(hits("nothing").len(), 0);
}

#[test]
fn the_tree_puts_children_under_parents_with_guides_siblings_in_sort_order() {
    let rows = sample();
    let lines = arrange(&rows, &tree(Sort::Cpu));
    assert_eq!(pids(&rows, &lines), [1, 20, 32, 31, 40]);
    assert_eq!(at(&lines[0]), (0, ""));
    assert_eq!(lines[1].guide, "├─");
    assert_eq!(at(&lines[2]), (2, "│ ├─"));
    assert_eq!(lines[3].guide, "│ └─");
    assert_eq!(lines[4].guide, "└─");
}

#[test]
fn a_filtered_tree_keeps_the_ancestors_of_every_match() {
    let v = filtered("editor", tree(Sort::Cpu));
    assert_eq!(order(&sample(), &v), [1, 20, 31]);
}

#[test]
fn a_process_that_is_its_own_parent_or_has_none_in_the_table_is_a_root() {
    let rows = [row(5, 5, "self", 0, 0, 0), row(6, 999, "orphan", 0, 0, 0)];
    assert_eq!(order(&rows, &tree(Sort::Pid)), [5, 6]);
}

#[test]
fn tree_view_retains_2_node_and_3_node_ppid_cycles_with_attached_children() {
    // 10 and 20 are each other's parent, 30 is a child of 10, and 5 is a root.
    let mut two = vec![
        row(20, 10, "b", 900, 1000, 20),
        row(30, 10, "leaf", 10, 1000, 30),
        row(10, 20, "a", 100, 1000, 10),
        row(5, 0, "root", 50, 1000, 5),
    ];
    let lines = arrange(&two, &tree(Sort::Pid));
    assert_eq!(pids(&two, &lines), [5, 10, 20, 30]);
    assert_eq!(at(&lines[0]), (0, ""));
    assert_eq!(at(&lines[1]), (0, ""));
    assert_eq!(at(&lines[2]), (1, "├─"));
    assert_eq!(at(&lines[3]), (1, "└─"));

    // The busiest member of the cycle becomes its root.
    let lines = arrange(&two, &tree(Sort::Cpu));
    assert_eq!(pids(&two, &lines), [20, 10, 30, 5]);
    let depths: Vec<_> = lines.iter().map(|l| l.depth).collect();
    assert_eq!(depths, [0, 1, 2, 0]);

    // The order of the input does not matter.
    two.reverse();
    assert_eq!(order(&two, &tree(Sort::Pid)), [5, 10, 20, 30]);

    // A cycle 10, 30, 20 with a leaf at 20 and another at 30, both listed before the cycle.
    let three = [
        row(40, 20, "twig", 10, 1000, 40),
        row(50, 30, "bud", 5, 1000, 50),
        row(30, 20, "c", 10, 1000, 30),
        row(20, 10, "b", 10, 1000, 20),
        row(10, 30, "a", 10, 1000, 10),
    ];
    let lines = arrange(&three, &tree(Sort::Pid));
    assert_eq!(pids(&three, &lines), [10, 20, 30, 50, 40]);
    assert_eq!(at(&lines[0]), (0, ""));
    assert_eq!(at(&lines[1]), (1, "└─"));
    assert_eq!(at(&lines[2]), (2, "  ├─"));
    assert_eq!(at(&lines[3]), (3, "  │ └─"));
    assert_eq!(at(&lines[4]), (2, "  └─"));

    let v = filtered("twig", tree(Sort::Pid));
    assert_eq!(order(&three, &v), [10, 20, 30, 40]);
}

fn naive_matches(r: &Row, needle: &str) -> bool {
    let has = |s: &str| s.to_ascii_lowercase().contains(needle);
    needle.is_empty()
        || r.p.pid.to_string() == needle
        || has(&r.p.name)
        || has(&r.command())
        || has(&r.user)
}

fn naive_compare_name(a: &Row, b: &Row) -> Ordering {
    let lower = |r: &Row| r.p.name.to_ascii_lowercase();
    lower(a).cmp(&lower(b)).then(a.p.pid.cmp(&b.p.pid))
}

/// Runs `f` and checks that it does not allocate.
fn without_allocating<T>(f: impl FnOnce() -> T) -> T {
    let before = crate::blood::allocations();
    let r = f();
    assert_eq!(crate::blood::allocations(), before);
    r
}

#[test]
fn matches_keeps_exact_ascii_lowercase_semantics_with_zero_heap_allocation() {
    let mut rows = [
        row(32, 0, "pidOnly", 0, 1000, 10),
        row(33, 1, "Builder", 0, 1000, 20),
        row(34, 1, "KWorker", 0, 1000, 30),
        row(35, 1, "App", 0, 1000, 40),
        row(36, 1, "Single", 0, 1000, 50),
        row(37, 1, "CAFÉ", 0, 1000, 60),
        row(38, 0, "plain", 0, 1000, 70),
        row(39, 1, "weird", 0, 1000, 80),
        row(u32::MAX, 0, "maxpid", 0, 1000, 90),
        row(42, 0, "useronly", 0, 1000, 100),
    ];
    let args: [&[&str]; 10] = [
        &["pidOnly"],
        &["Builder", "--flag"],
        &[],
        &["/usr/bin/App", "--config", "Path With Space", "Tail"],
        &["Single Arg Name"],
        &["ÄBC", "日本語"],
        &[],
        &["", "A", "", "B"],
        &["maxpid", "--flag"],
        &["useronly"],
    ];
    for (r, a) in rows.iter_mut().zip(args) {
        r.p.args = a.iter().map(|s| s.to_string()).collect();
    }
    rows[1].user = "ALiCE".into();
    rows[9].user = "RENÉE".into();
    let needles = [
        "",
        "32",
        "032",
        "0032",
        "+32",
        "-32",
        " 32",
        "32 ",
        "31",
        "33",
        "4294967295",
        "4294967296",
        "04294967295",
        "0",
        "00",
        "pid",
        "PIDONLY",
        "Pid",
        "build",
        "BUILDER",
        "build --flag",
        "ild --fl",
        "--flag",
        "AlIcE",
        "alice",
        "lic",
        "LIC",
        "kworker",
        "KWorker",
        "[kworker]",
        "[KWORKER]",
        "worker]",
        "r]",
        "[k",
        "[plain]",
        "plain]",
        "app",
        "usr/bin/app",
        "app --config",
        "config path",
        "path with space",
        "with space",
        "space tail",
        "config  path",
        "space  tail",
        "single arg name",
        "arg name",
        "single  arg",
        "cafÉ",
        "café",
        "CAFÉ",
        "caf",
        "É",
        "é",
        "Äbc",
        "ÄBC",
        "äbc",
        "bc",
        "日本語",
        "日本",
        "語",
        "Äbc 日本語",
        "bc 日本語",
        " a  b",
        "a  b",
        " ",
        "  ",
        "a  ",
        " b",
        "renÉe",
        "renée",
        "RENÉE",
        "maxpid",
        "maxpid --flag",
    ];
    for r in &rows {
        for needle in needles {
            // A needle is lowered before it gets here, so capitals never match.
            let want = naive_matches(r, needle);
            let got = without_allocating(|| matches(r, needle));
            let lowered = needle == needle.to_ascii_lowercase();
            assert!(!lowered || got == want, "{needle:?} in {:?}", r.p.name);
        }
    }
    assert!(matches(&rows[1], "build"));
    let hits = |f| order(&rows, &filtered(f, view(Sort::Pid)));
    assert_eq!(hits("BUILD"), [33]);
    assert_eq!(hits("CAFÉ"), [37]);
}

#[test]
fn compare_by_name_folds_only_ascii_breaks_ties_by_pid_and_allocates_nothing() {
    let names = [
        "Builder", "builder", "CAFÉ", "cafÉ", "café", "Ab", "abc", "Z", "a", "", "É", "é",
    ];
    let rows: Vec<Row> = (50..)
        .zip(names)
        .map(|(pid, n)| row(pid, 0, n, 0, 1000, 10))
        .collect();
    let by_name = |a: &Row, b: &Row| without_allocating(|| compare(a, b, Sort::Name));
    for a in &rows {
        for b in &rows {
            assert_eq!(by_name(a, b), naive_compare_name(a, b));
        }
    }
    let pair = |a: usize, b: usize| by_name(&rows[a], &rows[b]);
    assert_eq!(pair(0, 1), Ordering::Less);
    assert_eq!(pair(1, 0), Ordering::Greater);
    assert_eq!(pair(2, 3), Ordering::Less);
    assert_eq!(pair(3, 4), Ordering::Less);
    assert_eq!(pair(7, 8), Ordering::Greater);
    assert_eq!(pair(5, 6), Ordering::Less);
    assert_eq!(pair(10, 11), Ordering::Less);
    let a = row(70, 0, "Alpha", 0, 1000, 130);
    let b = row(70, 0, "alpha", 0, 1000, 140);
    assert_eq!(by_name(&a, &b), Ordering::Equal);
    assert_eq!(naive_compare_name(&a, &b), Ordering::Equal);
    assert_eq!(
        order(&rows, &view(Sort::Name)),
        [59, 58, 55, 56, 50, 51, 52, 53, 54, 57, 60, 61]
    );
}
