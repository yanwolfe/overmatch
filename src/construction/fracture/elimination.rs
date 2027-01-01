//! The linear system of bodies joined in pairs, six freedoms a body, in the game's environment
//! destruction model (game state only): a landing's stop (`crate::debris::crumble`) and Carry's
//! question ([`super::carry`]) each solve one at every step.
//!
//! The system is each body's own part and squares of pushes on one or two bodies. Its Cholesky factor
//! takes the bodies out one at a time, and one that goes leaves those it is joined to joined to each
//! other. An [`Elimination`] is an order and all it leaves, found once for bodies joined alike.

use smallvec::SmallVec;

/// A body's freedoms.
pub(crate) const SIX: usize = 6;
/// One body's motion or push: linear, then angular.
pub(crate) type Six = [f64; SIX];
/// By columns.
pub(crate) type Block = [Six; SIX];

pub(crate) const NIL: Block = [[0.0; SIX]; SIX];

pub(crate) fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Takes `by` times `of` from `x`.
pub(crate) fn less(x: &mut [f64], of: &[f64], by: f64) {
    x.iter_mut().zip(of).for_each(|(x, of)| *x -= by * of);
}

/// The lower `L` of `m = L Lᵀ` in place of `m`'s lower half, and whether every pivot was over
/// `least`; one that was not is taken as `least`. At a `least` of zero a direction `m` has nothing in
/// is zero in `L`.
pub(crate) fn factor<const N: usize>(m: &mut [[f64; N]; N], least: f64) -> bool {
    let mut over = true;
    for j in 0..N {
        let (before, own) = m.split_at_mut(j);
        let own = &mut own[0];
        for column in before {
            less(&mut own[j..], &column[j..], column[j]);
        }
        over &= own[j] > least;
        let root = own[j].max(least).sqrt();
        own[j] = root;
        for left in &mut own[j + 1..] {
            *left = if root > 0.0 { *left / root } else { 0.0 };
        }
    }
    over
}

/// A join's part of the factor, from what is left of it and the factored `own` of its earlier body.
fn divide(join: &mut Block, own: &Block) {
    for k in 0..SIX {
        let (before, column) = join.split_at_mut(k);
        let column = &mut column[0];
        for (done, by) in before.iter().zip(own) {
            less(column, done, by[k]);
        }
        column.iter_mut().for_each(|x| *x /= own[k][k]);
    }
}

/// Takes `rows columnsᵀ`, two joins of one earlier body, from the block of their later ones.
fn take(from: &mut Block, rows: &Block, columns: &Block) {
    for (rows, columns) in rows.iter().zip(columns) {
        for (left, by) in from.iter_mut().zip(columns) {
            less(left, rows, *by);
        }
    }
}

/// What a unit push is to each body it moves, by place, the one taken out first in front, and the
/// join of two ([`Elimination::push`]).
#[derive(Clone, Debug)]
pub(crate) struct Push {
    on: SmallVec<[(usize, Six); 2]>,
    join: Option<usize>,
}

impl Push {
    /// How fast its point gives way to it by `motion`.
    pub(crate) fn along(&self, motion: &[Six]) -> f64 {
        self.on.iter().map(|(body, q)| dot(q, &motion[*body])).sum()
    }

    /// The bodies it moves.
    pub(crate) fn sides(&self) -> usize {
        self.on.len()
    }

    /// Its square.
    pub(crate) fn yields(&self) -> f64 {
        self.on.iter().map(|(_, q)| dot(q, q)).sum()
    }
}

/// A system by its blocks: each body's own, by place, and each join's, the later body's freedoms down
/// and the earlier's across. Factored, the same of its factor.
#[derive(Clone, Debug)]
pub(crate) struct Matrix {
    pub own: Vec<Block>,
    joins: Vec<Block>,
}

impl Matrix {
    pub(crate) fn clear(&mut self) {
        self.own.fill(NIL);
        self.joins.fill(NIL);
    }

    /// Adds `by` times the square of `push`.
    pub(crate) fn add(&mut self, push: &Push, by: f64) {
        let square = |block: &mut Block, down: &Six, across: &Six| {
            (block.iter_mut().zip(across)).for_each(|(column, x)| less(column, down, -by * x));
        };
        for (body, q) in &push.on {
            square(&mut self.own[*body], q, q);
        }
        if let Some(join) = push.join {
            square(&mut self.joins[join], &push.on[1].1, &push.on[0].1);
        }
    }
}

/// The order bodies are taken out in, each named by its place in it, and the joins that leaves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Elimination {
    /// Per place, the later ones it is joined to as it goes, ascending.
    later: Vec<Vec<usize>>,
    /// Per place, its first join; the others follow it in `later`'s order. Last, how many there are.
    starts: Vec<usize>,
    /// The join each pair of a place's joins takes from as it goes, place by place, pair by pair.
    into: Vec<usize>,
}

impl Elimination {
    /// The order whose bodies are joined, as each goes, to `later` ones, ascending: every two of them
    /// are then joined to each other.
    pub(crate) fn new(later: Vec<Vec<usize>>) -> Self {
        let mut order = Self {
            starts: Self::starts(&later),
            later,
            into: Vec::new(),
        };
        order.into = (order.later.iter())
            .flat_map(|later| {
                later
                    .iter()
                    .enumerate()
                    .map(move |(k, a)| (a, &later[k + 1..]))
            })
            .flat_map(|(&a, others)| others.iter().map(move |&b| (a, b)))
            .map(|(a, b)| order.join(a, b))
            .collect();
        order
    }

    /// This order after new bodies of its own, each joined to the one or two of its bodies `first`
    /// names, ascending, two of them being joined already. The new ones take the first places, and
    /// every body of this order comes that many later.
    pub(crate) fn preceded(&self, first: &[SmallVec<[usize; 2]>]) -> Self {
        let bodies = first.len();
        let on = |later: &[usize]| later.iter().map(|at| bodies + at).collect();
        let later: Vec<Vec<usize>> = (first.iter().map(|first| on(first)))
            .chain(self.later.iter().map(|later| on(later)))
            .collect();
        let starts = Self::starts(&later);
        let joins = starts[bodies];
        let pairs = first.iter().filter(|first| first.len() == 2);
        let into = (pairs.map(|pair| self.join(pair[0], pair[1])))
            .chain(self.into.iter().copied())
            .map(|join| joins + join)
            .collect();
        Self {
            later,
            starts,
            into,
        }
    }

    fn starts(later: &[Vec<usize>]) -> Vec<usize> {
        let mut starts = vec![0];
        for joined in later {
            starts.push(starts[starts.len() - 1] + joined.len());
        }
        starts
    }

    /// The join of two bodies, the earlier first.
    fn join(&self, a: usize, b: usize) -> usize {
        let at = self.later[a].binary_search(&b);
        self.starts[a]
            + at.expect("two bodies of a push, or that one before them joined, are joined")
    }

    pub(crate) fn bodies(&self) -> usize {
        self.later.len()
    }

    fn joins(&self) -> usize {
        self.starts[self.bodies()]
    }

    /// The push that is this to each body it moves, one or two.
    pub(crate) fn push(&self, on: impl IntoIterator<Item = (usize, Six)>) -> Push {
        let mut on: SmallVec<[(usize, Six); 2]> = on.into_iter().collect();
        on.sort_unstable_by_key(|&(body, _)| body);
        let join = match on[..] {
            [(first, _), (second, _)] => Some(self.join(first, second)),
            _ => None,
        };
        Push { on, join }
    }

    /// What `pushes` are to each body together, each as hard as its `by`.
    pub(crate) fn together(&self, pushes: &[Push], by: &[f64]) -> Vec<Six> {
        let mut whole = vec![[0.0; SIX]; self.bodies()];
        for (push, by) in pushes.iter().zip(by) {
            for (body, q) in &push.on {
                less(&mut whole[*body], q, -by);
            }
        }
        whole
    }

    /// A system of these bodies with nothing in it.
    pub(crate) fn matrix(&self) -> Matrix {
        Matrix {
            own: vec![NIL; self.bodies()],
            joins: vec![NIL; self.joins()],
        }
    }

    /// `m`'s factor in its place, and whether every pivot was over `least` ([`factor`]).
    pub(crate) fn factor(&self, m: &mut Matrix, least: f64) -> bool {
        let mut over = true;
        let mut into = &self.into[..];
        for (body, later) in self.later.iter().enumerate() {
            let own = &mut m.own[body];
            over &= factor(own, least);
            let end = self.starts[body + 1];
            let (done, left) = m.joins.split_at_mut(end);
            let joins = &mut done[self.starts[body]..];
            joins.iter_mut().for_each(|join| divide(join, own));
            for (k, &a) in later.iter().enumerate() {
                let targets;
                (targets, into) = into.split_at(later.len() - k - 1);
                if joins[k] == NIL {
                    continue; // No push is on both, or the one that was is gone: it takes nothing.
                }
                take(&mut m.own[a], &joins[k], &joins[k]);
                for (&to, rows) in targets.iter().zip(&joins[k + 1..]) {
                    take(&mut left[to - end], rows, &joins[k]);
                }
            }
        }
        over
    }

    /// The motion `x` is the push of, by place, in its place; `m` is the system's factor.
    pub(crate) fn solve(&self, m: &Matrix, x: &mut [Six]) {
        for (body, later) in self.later.iter().enumerate() {
            let own = &m.own[body];
            let (done, left) = x.split_at_mut(body + 1);
            let pushed = &mut done[body];
            for k in 0..SIX {
                pushed[k] /= own[k][k];
                let by = pushed[k];
                less(&mut pushed[k + 1..], &own[k][k + 1..], by);
            }
            for (other, join) in later.iter().zip(&m.joins[self.starts[body]..]) {
                for (column, by) in join.iter().zip(&*pushed) {
                    less(&mut left[other - body - 1], column, *by);
                }
            }
        }
        for (body, later) in self.later.iter().enumerate().rev() {
            let own = &m.own[body];
            let (rest, known) = x.split_at_mut(body + 1);
            let moved = &mut rest[body];
            for (other, join) in later.iter().zip(&m.joins[self.starts[body]..]) {
                for (x, column) in moved.iter_mut().zip(join) {
                    *x -= dot(column, &known[other - body - 1]);
                }
            }
            for k in (0..SIX).rev() {
                moved[k] = (moved[k] - dot(&own[k][k + 1..], &moved[k + 1..])) / own[k][k];
            }
        }
    }

    /// The scalar operations of a factor and a solve, a DERIVED count.
    pub(crate) fn ops(&self) -> u64 {
        let products = self.into.len() + self.joins();
        (220 * self.bodies() + 400 * self.joins() + 430 * products) as u64
    }
}
