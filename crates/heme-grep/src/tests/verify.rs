//! An explicit-state model checker with the parts of Blood's `pkg/verify` that bgrep's tests use:
//! breadth-first search of every reachable state, liveness under weak fairness, refinement of a
//! real implementation, and seeded random runs.
use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// A state that nothing can leave.
    Deadlock,
    Custom(&'static str),
}
/// The rule that a state breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FailureId {
    pub op: &'static str,
    pub kind: FailureKind,
}
impl FailureId {
    pub fn invariant(op: &'static str, kind: FailureKind) -> FailureId {
        FailureId { op, kind }
    }
}
/// The implementation cannot take this action now.
#[derive(Clone, Copy, Debug)]
pub struct Refused {}

pub trait Model<S, A> {
    fn init(&self, out: &mut Vec<S>);
    fn actions(&self, s: S, out: &mut Vec<A>);
    fn step(&self, s: S, a: A) -> Option<S>;
    fn check(&self, s: S, broken: &mut Vec<FailureId>);
}
/// States that differ only in which worker is which count as one.
pub trait Symmetric<S> {
    fn canonical(&self, s: S) -> S;
}
pub trait Named<A> {
    fn action_name(&self, a: A) -> String;
}
#[derive(Clone, Copy, Debug)]
pub enum Property<P> {
    /// From some point on `pred` holds.
    EventuallyAlways { pred: P },
    /// After every `trigger` comes a `response`.
    LeadsTo { trigger: P, response: P },
}
#[derive(Clone, Copy, Debug)]
pub enum Fairness<L> {
    /// An action of `law` that stays possible is taken in the end.
    Weak { law: L },
}
pub trait Temporal<S, A, P, L> {
    fn holds(&self, p: P, s: S) -> bool;
    fn law(&self, a: A) -> Option<L>;
    fn law_bit(&self, law: L) -> u8;
    fn properties(&self, props: &mut Vec<Property<P>>, fair: &mut Vec<Fairness<L>>);
}
/// A real implementation that takes the actions of a model.
pub trait Sut<S, A> {
    fn reset(&mut self);
    fn observe(&self) -> S;
    fn apply(&mut self, a: A) -> Result<(), Refused>;
}
pub trait Snapshot<T> {
    fn save(&self) -> T;
    fn restore(&mut self, snap: T);
}

/// Every reachable state and the actions between them.
pub struct Space<S, A> {
    pub states: Vec<S>,
    pub next: Vec<Vec<(A, usize)>>,
    pub depth: usize,
    /// How often a state was replaced by its canonical twin.
    pub folded: usize,
    pub broken: Option<FailureId>,
}
impl<S, A> Space<S, A> {
    pub fn edges(&self) -> usize {
        self.next.iter().map(Vec::len).sum()
    }
}

pub fn explore<S, A, M>(m: &M) -> Space<S, A>
where
    S: Copy + Eq + Hash,
    A: Copy,
    M: Model<S, A>,
{
    explore_with(m, |s| s)
}
/// [`explore`] over canonical states.
pub fn explore_folded<S, A, M>(m: &M) -> Space<S, A>
where
    S: Copy + Eq + Hash,
    A: Copy,
    M: Model<S, A> + Symmetric<S>,
{
    explore_with(m, |s| m.canonical(s))
}
fn explore_with<S, A, M>(m: &M, canonical: impl Fn(S) -> S) -> Space<S, A>
where
    S: Copy + Eq + Hash,
    A: Copy,
    M: Model<S, A>,
{
    let mut space = Space {
        states: vec![],
        next: vec![],
        depth: 0,
        folded: 0,
        broken: None,
    };
    let mut known: HashMap<S, usize> = HashMap::new();
    let mut depths = vec![];
    let mut add = |space: &mut Space<S, A>, depths: &mut Vec<usize>, raw: S, depth: usize| {
        let s = canonical(raw);
        space.folded += usize::from(s != raw);
        *known.entry(s).or_insert_with(|| {
            space.states.push(s);
            depths.push(depth);
            space.depth = space.depth.max(depth);
            space.states.len() - 1
        })
    };
    let mut first = vec![];
    m.init(&mut first);
    for s in first {
        add(&mut space, &mut depths, s, 0);
    }
    let mut at = 0;
    while at < space.states.len() {
        let s = space.states[at];
        let mut broken = vec![];
        m.check(s, &mut broken);
        let mut actions = vec![];
        m.actions(s, &mut actions);
        let mut next = vec![];
        for a in actions {
            if let Some(n) = m.step(s, a) {
                let depth = depths[at] + 1;
                next.push((a, add(&mut space, &mut depths, n, depth)));
            }
        }
        if next.is_empty() {
            broken.push(FailureId::invariant("state", FailureKind::Deadlock));
        }
        space.next.push(next);
        if let Some(b) = broken.first() {
            space.broken = Some(*b);
            return space;
        }
        at += 1;
    }
    space
}

/// Checks the temporal properties of the model on its whole state space.
pub fn liveness<S, A, P, L, M>(m: &M, space: &Space<S, A>)
where
    S: Copy + Debug,
    A: Copy,
    P: Copy + Debug,
    L: Copy,
    M: Temporal<S, A, P, L>,
{
    let (mut props, mut fair) = (vec![], vec![]);
    m.properties(&mut props, &mut fair);
    let laws: Vec<u8> = fair
        .iter()
        .map(|Fairness::Weak { law }| m.law_bit(*law))
        .collect();
    let bit = |a: A| m.law(a).map(|l| m.law_bit(l));
    for p in props {
        let all: Vec<usize> = (0..space.states.len()).collect();
        let holds = |p: P, i: usize| m.holds(p, space.states[i]);
        // A run breaks the property when it stays for ever in a set of states that has no way out
        // the property would accept. Such a set is a strongly connected component.
        let bad = match p {
            Property::EventuallyAlways { pred } => fair_loops(space, &laws, bit, &all)
                .into_iter()
                .find(|c| c.iter().any(|i| !holds(pred, *i))),
            Property::LeadsTo { trigger, response } => {
                let mut open: Vec<usize> = all;
                open.retain(|i| !holds(response, *i));
                let loops = fair_loops(space, &laws, bit, &open);
                let mut reach: Vec<bool> = vec![false; space.states.len()];
                let mut todo: Vec<usize> = open
                    .iter()
                    .copied()
                    .filter(|i| holds(trigger, *i))
                    .collect();
                while let Some(i) = todo.pop() {
                    if !holds(response, i) && !std::mem::replace(&mut reach[i], true) {
                        todo.extend(space.next[i].iter().map(|(_, n)| *n));
                    }
                }
                loops.into_iter().find(|c| c.iter().any(|i| reach[*i]))
            }
        };
        let shown = bad.map(|c| space.states[c[0]]);
        assert!(shown.is_none(), "{p:?} fails around {shown:?}");
    }
}

/// The components of `within` that a fair run can stay in: every law is taken inside or is
/// impossible in some state of it.
fn fair_loops<S, A: Copy>(
    space: &Space<S, A>,
    laws: &[u8],
    bit: impl Fn(A) -> Option<u8>,
    within: &[usize],
) -> Vec<Vec<usize>> {
    let mut parts = components(space, within);
    parts.retain(|c| {
        let inside = |n: &usize| c.contains(n);
        let loops = c
            .iter()
            .any(|i| space.next[*i].iter().any(|(_, n)| inside(n)));
        loops
            && laws.iter().all(|l| {
                c.iter().any(|i| {
                    let of_law = |(a, _): &&(A, usize)| bit(*a) == Some(*l);
                    let mut possible = space.next[*i].iter().filter(of_law).peekable();
                    possible.peek().is_none() || possible.any(|(_, n)| inside(n))
                })
            })
    });
    parts
}
/// Kosaraju's algorithm on the states of `within`.
fn components<S, A>(space: &Space<S, A>, within: &[usize]) -> Vec<Vec<usize>> {
    let n = space.states.len();
    let mut inside = vec![false; n];
    within.iter().for_each(|i| inside[*i] = true);
    let mut back = vec![vec![]; n];
    for i in within {
        for (_, to) in &space.next[*i] {
            back[*to].push(*i);
        }
    }
    let mut order = vec![];
    let mut seen = vec![false; n];
    for root in within {
        let mut stack = vec![(*root, 0)];
        if std::mem::replace(&mut seen[*root], true) {
            continue;
        }
        while let Some((i, k)) = stack.pop() {
            let Some((_, to)) = space.next[i].get(k) else {
                order.push(i);
                continue;
            };
            stack.push((i, k + 1));
            if inside[*to] && !std::mem::replace(&mut seen[*to], true) {
                stack.push((*to, 0));
            }
        }
    }
    let mut out = vec![];
    let mut placed = vec![false; n];
    for root in order.into_iter().rev() {
        let mut part = vec![];
        let mut todo = vec![root];
        while let Some(i) = todo.pop() {
            if inside[i] && !std::mem::replace(&mut placed[i], true) {
                part.push(i);
                todo.extend(&back[i]);
            }
        }
        if !part.is_empty() {
            out.push(part);
        }
    }
    out
}

/// Takes every action of the model's state space with the implementation as well, and compares
/// what both show after each.
pub fn refine<S, A, T, U>(space: &Space<S, A>, sut: &mut U)
where
    S: Copy + Eq + Debug,
    A: Copy + Debug,
    T: Clone,
    U: Sut<S, A> + Snapshot<T>,
{
    let mut saved: Vec<Option<T>> = vec![None; space.states.len()];
    sut.reset();
    assert_eq!(sut.observe(), space.states[0]);
    saved[0] = Some(sut.save());
    let mut todo = vec![0];
    while let Some(i) = todo.pop() {
        for (a, n) in &space.next[i] {
            sut.restore(saved[i].clone().unwrap());
            let r = sut.apply(*a);
            assert!(r.is_ok(), "{:?} refuses {a:?}", space.states[i]);
            assert_eq!(sut.observe(), space.states[*n], "after {a:?}");
            if saved[*n].is_none() {
                saved[*n] = Some(sut.save());
                todo.push(*n);
            }
        }
    }
    assert!(saved.iter().all(Option::is_some));
}

/// Runs `trials` random schedules of up to `max_steps` actions.
pub fn campaign<S, A, M>(m: &M, seed: usize, trials: usize, max_steps: usize)
where
    S: Copy + Debug,
    A: Copy,
    M: Model<S, A> + Named<A>,
{
    for k in 0..trials {
        let mut rng = super::Rng::seeded(seed.wrapping_add(k));
        let mut pick = vec![];
        m.init(&mut pick);
        let mut s = pick[rng.below(pick.len())];
        let mut taken = vec![];
        for _ in 0..max_steps {
            let mut broken = vec![];
            m.check(s, &mut broken);
            assert!(broken.is_empty(), "{broken:?} after {taken:?} in {s:?}");
            let mut actions = vec![];
            m.actions(s, &mut actions);
            assert!(!actions.is_empty(), "stuck after {taken:?} in {s:?}");
            let a = actions[rng.below(actions.len())];
            taken.push(m.action_name(a));
            s = m.step(s, a).expect("an offered action is possible");
        }
    }
}

/// The phases that `phase` tells apart and the steps between them, as a Mermaid state diagram.
pub fn statechart<S: Copy, A>(
    name: &str,
    space: &Space<S, A>,
    phase: impl Fn(S) -> String,
    terminal: &str,
) -> String {
    use std::fmt::Write;
    let verdict = if space.broken.is_none() {
        "PROVED"
    } else {
        "BROKEN"
    };
    let mut s = format!("%% verdict: {verdict} {name}\nstateDiagram-v2\n");
    let mut lines = std::collections::BTreeSet::new();
    for (i, next) in space.next.iter().enumerate() {
        for (_, n) in next {
            let (from, to) = (phase(space.states[i]), phase(space.states[*n]));
            if from != to {
                lines.insert(format!("    {from} --> {to}\n"));
            }
        }
    }
    writeln!(s, "    [*] --> {}", phase(space.states[0])).unwrap();
    s.extend(lines);
    writeln!(s, "    {terminal} --> [*]").unwrap();
    s
}
