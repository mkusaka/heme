//! An explicit-state model checker with the parts of Blood's `pkg/verify` that four tests of the parallel walk use, under the names
//! that they have there: breadth-first search of every reachable state, liveness under weak fairness, refinement of a real
//! implementation, seeded random runs, and the state diagram. It is written by hand. What Blood's has besides that: it shrinks a run
//! that fails, limits a search, and keeps the way to a broken state.
#![allow(dead_code)]
use crate::rt::{self, Str};
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::Hash;
use std::marker::PhantomData;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// A state that nothing can leave.
    Deadlock,
    Custom(Str),
}
/// The rule that a state breaks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureId {
    pub op: Str,
    pub kind: FailureKind,
}
impl FailureId {
    pub fn invariant(op: &str, kind: FailureKind) -> FailureId {
        FailureId {
            op: Str::from(op),
            kind,
        }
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
    fn action_name(&self, a: A) -> Str;
}
#[derive(Clone, Copy, Debug)]
pub enum Property<P> {
    /// From some point on `pred` holds.
    EventuallyAlways(P),
    /// After every `trigger` comes a `response`.
    LeadsTo { trigger: P, response: P },
}
#[derive(Clone, Copy, Debug)]
pub enum Fairness<L> {
    /// An action of `law` that stays possible is taken in the end.
    Weak(L),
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
    /// The first ones: those that `Model::init` names.
    pub roots: usize,
    /// How often a state was replaced by its canonical twin.
    pub folded: usize,
    pub broken: Option<FailureId>,
}
impl<S, A> Space<S, A> {
    pub fn edges(&self) -> usize {
        self.next.iter().map(Vec::len).sum()
    }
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
        roots: 0,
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
    space.roots = space.states.len();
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
            space.broken = Some(b.clone());
            return space;
        }
        at += 1;
    }
    space
}

/// Checks the temporal properties of the model on its whole state space.
fn check_liveness<S, A, P, L, M>(m: &M, space: &Space<S, A>)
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
        .map(|Fairness::Weak(law)| m.law_bit(*law))
        .collect();
    let bit = |a: A| m.law(a).map(|l| m.law_bit(l));
    for p in props {
        let all: Vec<usize> = (0..space.states.len()).collect();
        let holds = |p: P, i: usize| m.holds(p, space.states[i]);
        // A run breaks the property when it stays for ever in a set of states that has no way out
        // the property would accept. Such a set is a strongly connected component.
        let bad = match p {
            Property::EventuallyAlways(pred) => fair_loops(space, &laws, bit, &all)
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
fn check_refinement<S, A, T, U>(space: &Space<S, A>, sut: &mut U)
where
    S: Copy + Eq + Debug,
    A: Copy + Debug,
    U: Sut<S, A> + Snapshot<T>,
{
    let mut saved: Vec<Option<T>> = space.states.iter().map(|_| None).collect();
    sut.reset();
    assert_eq!(sut.observe(), space.states[0]);
    saved[0] = Some(sut.save());
    let mut todo = vec![0];
    while let Some(i) = todo.pop() {
        for (a, n) in &space.next[i] {
            // It goes back as it was, and the next action needs it again.
            sut.restore(saved[i].take().unwrap());
            saved[i] = Some(sut.save());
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

/// Draws one schedule of up to `max_steps` actions from the current property trial.
fn walk_model<S, A, M>(m: &M, options: &WalkOptions)
where
    S: Copy + Debug,
    A: Copy,
    M: Model<S, A> + Named<A>,
{
    use rt::testing::Gen;

    let planned = Gen::range(0, options.max_steps);
    let mut roots = vec![];
    m.init(&mut roots);
    assert!(!roots.is_empty(), "{}: no initial state", options.name);
    // A unique root consumes no draw, unlike a single enabled action.
    let root = if roots.len() == 1 {
        0
    } else {
        Gen::below(roots.len() as u64) as usize
    };
    let mut s = roots.swap_remove(root);
    let mut broken = vec![];
    m.check(s, &mut broken);
    assert!(broken.is_empty(), "{broken:?} at initial state {s:?}");
    let mut actions = vec![];
    let mut taken = vec![];
    for _ in 0..planned {
        actions.clear();
        m.actions(s, &mut actions);
        if actions.is_empty() {
            assert!(!options.deadlock, "stuck after {taken:?} in {s:?}");
            break;
        }
        let a = actions[Gen::below(actions.len() as u64) as usize];
        taken.push(m.action_name(a));
        s = m.step(s, a).expect("an offered action is possible");
        broken.clear();
        m.check(s, &mut broken);
        assert!(broken.is_empty(), "{broken:?} after {taken:?} in {s:?}");
    }
}

pub struct ExploreOptions {
    pub name: Str,
    /// Whether a state that nothing can leave is a failure. It always is here.
    pub deadlock: bool,
    pub max_states: Option<u64>,
    pub max_depth: Option<u64>,
}
pub struct LivenessOptions {
    pub name: Str,
}
pub enum SweepMode {
    FirstFailure,
}
pub struct RefineOptions {
    pub name: Str,
    pub max_stutter: u64,
    pub mode: SweepMode,
}
pub struct WalkOptions {
    pub name: Str,
    pub max_steps: u64,
    pub deadlock: bool,
}

#[derive(Clone, Debug)]
pub enum ProofStats {
    Graph {
        states: u64,
        edges: u64,
        depth: u64,
        folded: u64,
    },
}
#[derive(Clone, Debug)]
pub enum Proof {
    Proved(ProofStats),
    Violated(FailureId),
}
pub struct Explored<S, A> {
    pub space: Space<S, A>,
    pub verdict: Proof,
}

/// A model that is checked, `verify.spec(m)`.
pub struct Spec<M, S, A> {
    model: M,
    fold: Option<fn(&M, S) -> S>,
    of: PhantomData<(S, A)>,
}
pub fn spec<M, S, A>(model: M) -> Spec<M, S, A> {
    Spec {
        model,
        fold: None,
        of: PhantomData,
    }
}
impl<M, S, A> Spec<M, S, A>
where
    S: Copy + Eq + Hash + Debug,
    A: Copy + Debug,
    M: Model<S, A> + Copy,
{
    /// The same with one state for all that differ only in which worker is which.
    pub fn fold(&self) -> Self
    where
        M: Symmetric<S>,
    {
        Spec {
            fold: Some(|m, s| m.canonical(s)),
            ..spec(self.model)
        }
    }
    pub fn try_explore(&self, options: &ExploreOptions) -> Explored<S, A> {
        assert!(options.deadlock && options.max_states.is_none() && options.max_depth.is_none());
        let space = explore_with(&self.model, |s| match self.fold {
            Some(canonical) => canonical(&self.model, s),
            None => s,
        });
        let verdict = match &space.broken {
            Some(id) => Proof::Violated(id.clone()),
            None => Proof::Proved(ProofStats::Graph {
                states: space.states.len() as u64,
                edges: space.edges() as u64,
                depth: space.depth as u64,
                folded: space.folded as u64,
            }),
        };
        Explored { space, verdict }
    }
    pub fn liveness<P, L>(&self, space: &Space<S, A>, _: &LivenessOptions)
    where
        P: Copy + Debug,
        L: Copy,
        M: Temporal<S, A, P, L>,
    {
        check_liveness(&self.model, space);
    }
    /// `project` tells which part of a state the implementation shows.
    pub fn refine<T, U>(
        &self,
        space: &Space<S, A>,
        sut: &mut U,
        options: &RefineOptions,
        project: impl Fn(S) -> S,
    ) where
        U: Sut<S, A> + Snapshot<T>,
    {
        assert!(options.max_stutter == 0);
        assert!(space.states.iter().all(|s| project(*s) == *s));
        check_refinement(space, sut);
    }
    pub fn walk(&self, options: &WalkOptions)
    where
        M: Named<A>,
    {
        walk_model(&self.model, options);
    }
    /// A Mermaid state diagram of what the search has seen, with the states folded onto the nodes of [`Statechart`].
    pub fn render_statechart(model: M, suite: &str, found: &Explored<S, A>) -> Str
    where
        M: Named<A>,
        S: Statechart,
    {
        let space = &found.space;
        let ids: Vec<Str> = space.states.iter().map(Statechart::chart_id).collect();
        let mut out = format!("stateDiagram-v2\n    %% suite: {suite}\n");
        out += &match &found.verdict {
            Proof::Proved(ProofStats::Graph {
                states,
                edges,
                depth,
                ..
            }) => format!(
                "    %% verdict: PROVED {suite} ({states} states, {edges} edges, depth {depth})\n"
            ),
            Proof::Violated(id) => format!("    %% verdict: VIOLATED {suite} {id:?}\n"),
        };
        let nodes = S::chart_nodes();
        for n in &nodes {
            out += &format!("    state \"{}\" as {}\n", n.label, n.id);
        }
        let mut seen = HashSet::new();
        for id in &ids[..space.roots] {
            if seen.insert(format!("    [*] --> {id}\n")) {
                out += &format!("    [*] --> {id}\n");
            }
        }
        for (i, next) in space.next.iter().enumerate() {
            for (a, n) in next {
                let line = format!(
                    "    {} --> {} : {}\n",
                    ids[i],
                    ids[*n],
                    model.action_name(*a)
                );
                if seen.insert(line.clone()) {
                    out += &line;
                }
            }
        }
        for n in &nodes {
            if n.mark == ChartMark::Terminal && ids.contains(&n.id) {
                out += &format!("    {} --> [*]\n", n.id);
            }
        }
        Str::from(out.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartMark {
    Plain,
    Initial,
    Terminal,
}
/// One node of the diagram.
pub struct ChartNode {
    pub id: Str,
    pub label: Str,
    pub mark: ChartMark,
}
/// Which node of the diagram a state belongs to. `blood2rs` writes the impls that `@derive(verify.Statechart)` stands for.
pub trait Statechart {
    fn chart_nodes() -> Vec<ChartNode>;
    fn chart_id(&self) -> Str;
    /// The fields of the state as a text, which the diagram of a whole search does not show.
    fn chart_detail(&self) -> Str;
}
pub fn chart_node(
    id: &str,
    label: &str,
    mark: ChartMark,
    targets: &[Str],
    via: &Option<Str>,
) -> ChartNode {
    assert!(
        targets.is_empty() && via.is_none(),
        "no test declares edges"
    );
    ChartNode {
        id: Str::from(id),
        label: Str::from(label),
        mark,
    }
}
pub fn chart_push_nested(out: &mut Str, prefix: &str, id: &str, detail: &str) {
    out.push_str(prefix);
    out.push_str(id);
    if !detail.is_empty() {
        out.push_str(&format!("({detail})"));
    }
}

/// What a mutant has to fail with.
pub struct BreakOptions {
    pub op: Option<Str>,
    pub kind: Option<FailureKind>,
}
/// Whether the search has caught a mutant, and if not, why.
pub type BreakVerdict = Result<(), Str>;
pub fn breaks(mutant: &str, proof: &Proof, options: &BreakOptions) -> BreakVerdict {
    match proof {
        Proof::Violated(id)
            if options.op.as_ref().is_none_or(|op| *op == id.op)
                && options.kind.as_ref().is_none_or(|kind| *kind == id.kind) =>
        {
            Ok(())
        }
        Proof::Violated(id) => Err(Str::from(format!("{mutant} tripped {id:?}").as_str())),
        Proof::Proved(stats) => Err(Str::from(format!("{mutant} survived {stats:?}").as_str())),
    }
}
/// How many mutants were caught, if all were.
pub fn all_break(checks: &[BreakVerdict]) -> Result<u64, Str> {
    if checks.is_empty() {
        return Err(Str::lit("no mutants checked"));
    }
    checks.iter().try_for_each(Clone::clone)?;
    Ok(checks.len() as u64)
}
