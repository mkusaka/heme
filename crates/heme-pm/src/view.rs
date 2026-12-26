//! Which processes are listed, in which order, and at which tree depth.
use crate::procs::Row;
use std::cmp::Ordering;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Cpu,
    Mem,
    Pid,
    Name,
    Start,
}

pub const SORTS: [(&str, Sort); 5] = [
    ("cpu", Sort::Cpu),
    ("mem", Sort::Mem),
    ("pid", Sort::Pid),
    ("name", Sort::Name),
    ("start", Sort::Start),
];

impl Sort {
    pub fn next(self) -> Sort {
        let i = SORTS.iter().position(|s| s.1 == self).unwrap_or(0);
        SORTS[(i + 1) % SORTS.len()].1
    }
    /// Whether the natural order starts with the largest.
    pub fn descending(self) -> bool {
        !matches!(self, Sort::Pid | Sort::Name)
    }
}

pub struct View {
    pub sort: Sort,
    pub reverse: bool,
    pub filter: String,
    pub tree: bool,
    pub kernel: bool,
    /// This process, whose own arguments would otherwise match every filter.
    pub own: u32,
}

/// One listed row: its index, tree depth, and tree guide.
pub struct Line {
    pub row: usize,
    pub depth: usize,
    pub guide: String,
}

fn matches(r: &Row, needle: &str) -> bool {
    // The needle is lowercase already. Only ASCII folds.
    let has = |s: &str| s.to_ascii_lowercase().contains(needle);
    needle.is_empty()
        || r.p.pid.to_string() == needle
        || has(&r.p.name)
        || has(&r.command())
        || has(&r.user)
}

fn compare(rows: &[Row], a: usize, b: usize, v: &View) -> Ordering {
    let (x, y) = (&rows[a], &rows[b]);
    let fold = |r: &Row| r.p.name.to_ascii_lowercase();
    let o = match v.sort {
        Sort::Cpu => y.cpu.cmp(&x.cpu),
        Sort::Mem => y.p.rss.cmp(&x.p.rss),
        Sort::Pid => Ordering::Equal,
        Sort::Name => fold(x).cmp(&fold(y)),
        Sort::Start => y.p.start.cmp(&x.p.start),
    };
    let o = o.then(x.p.pid.cmp(&y.p.pid));
    if v.reverse { o.reverse() } else { o }
}

pub fn arrange(rows: &[Row], v: &View) -> Vec<Line> {
    let needle = v.filter.to_ascii_lowercase();
    let listed = |r: &Row| {
        (v.kernel || !r.p.kernel) && (needle.is_empty() || v.own == 0 || r.p.pid != v.own)
    };
    let hits: Vec<usize> = (0..rows.len())
        .filter(|i| listed(&rows[*i]) && matches(&rows[*i], &needle))
        .collect();
    let order = |ids: &mut Vec<usize>| ids.sort_by(|a, b| compare(rows, *a, *b, v));
    if !v.tree {
        let mut ids = hits;
        order(&mut ids);
        let line = |row| Line {
            row,
            depth: 0,
            guide: String::new(),
        };
        return ids.into_iter().map(line).collect();
    }

    let index: HashMap<u32, usize> = (0..rows.len())
        .filter(|i| listed(&rows[*i]))
        .map(|i| (rows[i].p.pid, i))
        .collect();
    let mut parent: Vec<Option<usize>> = rows
        .iter()
        .map(|r| (r.p.ppid != r.p.pid).then(|| index.get(&r.p.ppid).copied())?)
        .collect();
    // A match keeps its ancestors.
    let mut shown = vec![false; rows.len()];
    for i in hits {
        let mut at = Some(i);
        while let Some(j) = at.filter(|j| !shown[*j]) {
            shown[j] = true;
            at = parent[j];
        }
    }
    break_cycles(&mut parent, &shown, |a, b| compare(rows, a, b, v));

    let mut kids: Vec<Vec<usize>> = vec![vec![]; rows.len()];
    let mut roots = vec![];
    for i in (0..rows.len()).filter(|i| shown[*i]) {
        match parent[i] {
            Some(p) => kids[p].push(i),
            None => roots.push(i),
        }
    }
    order(&mut roots);
    let mut lines = vec![];
    // (row, depth, guide, guide inherited by its children)
    let mut stack: Vec<_> = roots
        .into_iter()
        .rev()
        .map(|i| (i, 0, String::new(), String::new()))
        .collect();
    while let Some((row, depth, guide, below)) = stack.pop() {
        let mut ch = std::mem::take(&mut kids[row]);
        order(&mut ch);
        for (n, i) in ch.into_iter().rev().enumerate() {
            let (own, next) = if n == 0 {
                ("└─", "  ")
            } else {
                ("├─", "│ ")
            };
            stack.push((
                i,
                depth + 1,
                format!("{below}{own}"),
                format!("{below}{next}"),
            ));
        }
        lines.push(Line { row, depth, guide });
    }
    lines
}

/// Makes the first row of every parent cycle a root, so that no process disappears.
fn break_cycles(
    parent: &mut [Option<usize>],
    shown: &[bool],
    cmp: impl Fn(usize, usize) -> Ordering,
) {
    // 0 unvisited, otherwise the walk that reached the row first.
    let mut walk = vec![0; parent.len()];
    for i in (0..parent.len()).filter(|i| shown[*i]) {
        let mut at = i;
        while walk[at] == 0 {
            walk[at] = i + 1;
            match parent[at] {
                Some(p) => at = p,
                None => break,
            }
        }
        if walk[at] != i + 1 || parent[at].is_none() {
            continue;
        }
        let (mut best, mut j) = (at, parent[at]);
        while let Some(k) = j.filter(|k| *k != at) {
            if cmp(k, best) == Ordering::Less {
                best = k;
            }
            j = parent[k];
        }
        parent[best] = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procs::sample;

    fn view(filter: &str, tree: bool) -> View {
        View {
            sort: Sort::Pid,
            reverse: false,
            filter: filter.into(),
            tree,
            kernel: false,
            own: 99,
        }
    }

    fn show(rows: &[Row], v: &View) -> Vec<String> {
        let line = |l: &Line| format!("{}{}", l.guide, rows[l.row].p.pid);
        arrange(rows, v).iter().map(line).collect()
    }

    #[test]
    fn trees_keep_the_ancestors_of_matches() {
        let rows = [
            sample(4, 2, "Leaf"),
            sample(1, 0, "init"),
            sample(2, 1, "mid"),
            sample(3, 1, "other"),
            sample(5, 4, "leaf2"),
        ];
        assert_eq!(
            show(&rows, &view("", true)),
            ["1", "├─2", "│ └─4", "│   └─5", "└─3"]
        );
        assert_eq!(
            show(&rows, &view("leaf2", true)),
            ["1", "└─2", "  └─4", "    └─5"]
        );
        assert_eq!(show(&rows, &view("LEAF", false)), ["4", "5"]);
        assert_eq!(show(&rows, &view("3", false)), ["3"]);
    }

    #[test]
    fn parent_cycles_lose_no_process() {
        let rows = [
            sample(3, 2, "c"),
            sample(2, 3, "b"),
            sample(4, 3, "d"),
            sample(5, 5, "self"),
        ];
        assert_eq!(show(&rows, &view("", true)), ["2", "└─3", "  └─4", "5"]);
    }

    #[test]
    fn a_filter_never_matches_this_process() {
        let mut rows = [sample(99, 1, "hpm"), sample(5, 1, "hpm")];
        assert_eq!(show(&rows, &view("hpm", false)), ["5"]);
        assert_eq!(show(&rows, &view("", false)), ["5", "99"]);
        rows[1].p.kernel = true;
        assert_eq!(show(&rows, &view("", false)), ["99"]);
    }
}
