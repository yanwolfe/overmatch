//! Parts decide what stands, in the game's environment destruction model (game state only).
//!
//! A part ([`Part`]) is the standing chunks of one baked element that intact bonds inside it
//! join, its buried chunks a fixed part of their own: one rigid node with six degrees. An
//! interface ([`Interface`]) is every live joint crossing between two parts, or from a part to
//! the ground; its stiffness and capacity are its joints', so damage inside a part reaches an
//! interface only through the joint area that remains.
//!
//! [`Assessment`] holds one owner's part graph, its sparse LU factor and the loads it last
//! solved. Bonded joints and push-only joints (rests and cracked seams) share one exact linear
//! solve. Each tick first settles the contact active set: a push-only face whose friction wrench
//! passes its Coulomb capacity slips ([`Slip`]), keeping its normal stiffness and carrying
//! `μ N` against its slip as a term of the system itself, and a face that lifts or tips opens;
//! each change is solved again. Joints only advance from stick through slip to open, so settling
//! terminates. A part nothing else holds tangentially is a mechanism: its slipping
//! rests open. Only then are bonds judged: an interface whose bonded joints reach their strength
//! cracks whole and bears on as push-only. Connectivity ([`super::loose_groups`]) releases what
//! lost its support, and the physics engine owns contact between separate bodies. Unchanged loads
//! within [`LOAD_TOLERANCE`] on unchanged topology cost nothing. [`Kernel`] is the chunk-scale
//! bonded solve inside one part. The construction design's "Parts decide what stands" owns the
//! model.

use bevy::math::{DMat3, DVec3, Vec3};
use bevy::tasks::{ComputeTaskPool, ParallelSlice, TaskPool};
use std::collections::BTreeMap;

use super::bondsolve::{Crack, Edge, Node, Reading, Wrench, accelerating_frame, joint_edge};
use super::{Cause, ChunkGroup, Failure, Load, Side, State, Structure};

mod kernel;
pub(crate) use kernel::Kernel;
mod stiffness;
use stiffness::{Assembled, StiffnessCache};

#[cfg(test)]
mod tests;

/// Resolution: a part load that moved by less than this fraction of its owner's weight (a moment,
/// of that weight times the owner's radius of gyration) since the last solve reuses that solve.
/// It is 100 × the 1e-7 contact-reading noise MEASURED by the split experiment
/// (`.agents/scratch/bestofboth/bob-split.md`), which defeats an exact-equality skip.
pub(crate) const LOAD_TOLERANCE: f64 = 1e-5;

/// Resolution: a face whose normal resultant is within this fraction of its owner's weight
/// neither pulls nor presses (a moment, of that weight times the owner's radius of gyration,
/// neither bends it). It is 400 × the 2.5e-12 relative equation residual MEASURED for the
/// house's factor (`.agents/scratch/bestofboth/bob-factor.md`).
const IDLE: f64 = 1e-9;

/// Resolution: a pivot below this fraction of its coordinate's elastic diagonal (its stiffness
/// without friction, never zero or below where any stiffness holds it) is singular within
/// roundoff, a mechanism. It is 400 × the 2.5e-12 relative equation residual MEASURED for the
/// house's factor (`.agents/scratch/bestofboth/bob-factor.md`).
const MECHANISM: f64 = 1e-9;

/// One rigid part of an owner.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    /// Its element: the structure's `part_of` for each of its chunks.
    pub element: usize,
    pub chunks: Vec<usize>,
    /// Centred at its centre of mass; fixed when it holds buried matter.
    pub node: Node,
    /// kg.
    pub mass: f64,
    /// About its centre: equal-volume chunk spheres with parallel-axis terms, the geometric
    /// assessment stand-in distinct from the occupied inertia physics uses.
    pub inertia: DMat3,
}

/// The live joints between two parts, or from part `a` to the ground (`b` is `None`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Interface {
    pub a: usize,
    pub b: Option<usize>,
    /// Indices of its intact bonded edges in [`Graph::edges`].
    pub bonded: Vec<usize>,
    /// Indices of its push-only edges.
    pub push: Vec<usize>,
}

/// A push-only joint sliding at Coulomb friction, fixed at its slip's start (ASSUMED: a slip
/// keeps its direction and never re-sticks). Its friction is `μ N` times these, `N` its own
/// compression in the solved field ([`bondsolve::Friction`](super::bondsolve::Friction)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slip {
    /// cos φ t: `t` the unit direction its chunk `a` moves relative to its far side, φ its
    /// face's slip angle between sliding and twisting.
    pub force: DVec3,
    /// sin φ s ρ n, m: `s` the twist's sense, ρ the patch's polar reach about its face's
    /// pressure centre, `n` its normal toward chunk `a`.
    pub twist: DVec3,
}

/// One owner's part graph.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Graph {
    pub parts: Vec<Part>,
    pub interfaces: Vec<Interface>,
    pub edges: Vec<Edge>,
    /// Per edge: its joint.
    pub joints: Vec<usize>,
    /// Per structure chunk: its part, `None` outside this owner or fallen.
    part: Vec<Option<usize>>,
    /// Unanchored components: each is balanced by its rigid acceleration and gauged at its first part.
    free: Vec<Vec<usize>>,
    /// The solver's nodes: the parts', with each free component's gauge part fixed. A gauge is
    /// a coordinate frame, never a support.
    nodes: Vec<Node>,
}

fn find(root: &mut [usize], mut c: usize) -> usize {
    while root[c] != c {
        root[c] = root[root[c]];
        c = root[c];
    }
    c
}

impl Graph {
    /// The part graph of `state`; a push-only interface holding a joint of `slipping` slips.
    pub(crate) fn of(
        structure: &Structure,
        state: &State,
        slipping: &BTreeMap<usize, Slip>,
    ) -> Self {
        let count = structure.chunks.len();
        let live: Vec<usize> = state
            .joints
            .iter()
            .copied()
            .filter(|&j| !state.separated[j] && state.live(&structure.joints[j]))
            .collect();
        let bonded = |j: usize| !state.cracked[j] && structure.joints[j].seam().is_some();
        let mut root: Vec<usize> = (0..count).collect();
        for &j in &live {
            let joint = &structure.joints[j];
            // The soil holds an element's buried chunks: they are a fixed part of their own, so
            // the section at grade is an interface, not the inside of an immovable part.
            if let Side::Chunk(b) = joint.b
                && bonded(j)
                && structure.part_of[joint.a] == structure.part_of[b]
                && structure.buried(joint.a) == structure.buried(b)
            {
                let (x, y) = (find(&mut root, joint.a), find(&mut root, b));
                root[x.max(y)] = x.min(y);
            }
        }
        let mut slot = vec![None; count];
        let mut part = vec![None; count];
        let mut parts: Vec<Part> = Vec::new();
        for &c in state.members.iter().filter(|&&c| state.standing(c)) {
            let r = find(&mut root, c);
            let p = *slot[r].get_or_insert_with(|| {
                parts.push(Part {
                    element: structure.part_of[c],
                    chunks: Vec::new(),
                    node: Node {
                        centre: DVec3::ZERO,
                        fixed: false,
                    },
                    mass: 0.0,
                    inertia: DMat3::ZERO,
                });
                parts.len() - 1
            });
            part[c] = Some(p);
            parts[p].chunks.push(c);
        }
        for p in &mut parts {
            let chunks = || p.chunks.iter().map(|&c| &structure.chunks[c]);
            p.mass = chunks().map(|c| f64::from(c.mass)).sum();
            p.node.centre = chunks()
                .map(|c| c.centroid.as_dvec3() * f64::from(c.mass))
                .sum::<DVec3>()
                / p.mass;
            p.node.fixed = p.chunks.iter().any(|&c| structure.buried(c));
            p.inertia = chunks()
                .map(|c| {
                    let r = c.centroid.as_dvec3() - p.node.centre;
                    let m = f64::from(c.mass);
                    DMat3::from_diagonal(DVec3::splat(
                        c.intrinsic_inertia() + m * r.length_squared(),
                    )) - DMat3::from_cols(r * r.x, r * r.y, r * r.z) * m
                })
                .fold(DMat3::ZERO, |sum, i| sum + i);
        }
        let mut edges = Vec::new();
        let mut joints = Vec::new();
        for &j in &live {
            let joint = &structure.joints[j];
            let a = part[joint.a].expect("a live joint's chunk stands in its owner");
            let b = match joint.b {
                Side::Chunk(b) => {
                    Some(part[b].expect("a live joint's far chunk stands in its owner"))
                }
                Side::Ground => None,
            };
            if b == Some(a) {
                continue; // Inside one part: rigid.
            }
            let push = !bonded(j);
            let edge = joint_edge(structure, j, a, b, push);
            edges.push(edge);
            joints.push(j);
        }
        let mut graph = Self {
            parts,
            interfaces: Vec::new(),
            edges,
            joints,
            part,
            free: Vec::new(),
            nodes: Vec::new(),
        };
        graph.frame(slipping);
        graph
    }

    /// Contact changes leave the bonded parts and their occupied properties unchanged.
    /// Retained edges keep their geometry; openings remove edges and slips change friction.
    fn refresh_contacts(&mut self, state: &State, slipping: &BTreeMap<usize, Slip>) {
        let mut joints = self.joints.iter();
        self.edges.retain(|_| {
            let joint = joints.next().expect("each contact edge retains its joint");
            !state.separated[*joint]
        });
        self.joints.retain(|&j| !state.separated[j]);
        self.frame(slipping);
    }

    /// Open contacts can free a component; its gauge is a frame, never support.
    fn frame(&mut self, slipping: &BTreeMap<usize, Slip>) {
        self.interfaces.clear();
        let mut by_pair = BTreeMap::new();
        for (e, edge) in self.edges.iter_mut().enumerate() {
            if let Some(mu) = edge.push
                && let Some(slip) = slipping.get(&self.joints[e])
            {
                edge.shear_stiffness = 0.0;
                edge.friction = Some(super::bondsolve::Friction {
                    force: slip.force * mu,
                    twist: slip.twist * mu,
                });
            } // Slips only advance; a topology rebuild supplies any new sticking edges.
            let key = match edge.b {
                Some(b) => (edge.a.min(b), Some(edge.a.max(b))),
                None => (edge.a, None),
            };
            let i = *by_pair.entry(key).or_insert_with(|| {
                self.interfaces.push(Interface {
                    a: key.0,
                    b: key.1,
                    ..Interface::default()
                });
                self.interfaces.len() - 1
            });
            if edge.push.is_some() {
                self.interfaces[i].push.push(e);
            } else {
                self.interfaces[i].bonded.push(e);
            }
        }
        let mut neighbours = vec![Vec::new(); self.parts.len()];
        let mut anchored: Vec<_> = self.parts.iter().map(|p| p.node.fixed).collect();
        for e in &self.edges {
            match e.b {
                Some(b) => {
                    neighbours[e.a].push(b);
                    neighbours[b].push(e.a);
                }
                None => anchored[e.a] = true,
            }
        }
        let mut free = Vec::new();
        let mut seen = vec![false; self.parts.len()];
        for start in 0..self.parts.len() {
            if seen[start] {
                continue; // Already in a component.
            }
            seen[start] = true;
            let mut stack = vec![start];
            let mut group = Vec::new();
            let mut held = false;
            while let Some(p) = stack.pop() {
                held |= anchored[p];
                group.push(p);
                for &n in &neighbours[p] {
                    if !seen[n] {
                        seen[n] = true;
                        stack.push(n);
                    }
                }
            }
            if !held {
                group.sort_unstable();
                free.push(group);
            }
        }
        let mut nodes: Vec<_> = self.parts.iter().map(|p| p.node).collect();
        for group in &free {
            nodes[group[0]].fixed = true;
        }
        self.free = free;
        self.nodes = nodes;
    }

    /// Per structure chunk: the forces its part's interfaces to other unburied parts hand it in
    /// `field`, about its centroid. Ground and buried ends are kernel anchors, not loads. `visit`
    /// sees every edge's joint and carried wrench.
    fn interface_loads(
        &self,
        structure: &Structure,
        field: &[Wrench],
        mut visit: impl FnMut(usize, &Edge, Wrench),
    ) -> Vec<Wrench> {
        let mut loads = vec![Wrench::default(); structure.chunks.len()];
        for (edge, &j) in self.edges.iter().zip(&self.joints) {
            let carried = edge.resultant(&self.nodes, field);
            visit(j, edge, carried);
            let Some(b) = edge.b else {
                continue; // The ground anchors the internal solve.
            };
            if self.parts[edge.a].node.fixed || self.parts[b].node.fixed {
                continue; // Buried matter anchors the internal solve.
            }
            let joint = &structure.joints[j];
            let Side::Chunk(far) = joint.b else {
                panic!("a part interface has two chunk endpoints");
            };
            for (chunk, sign) in [(joint.a, -1.0), (far, 1.0)] {
                let force = carried.linear * sign;
                loads[chunk].add(
                    Wrench {
                        linear: force,
                        angular: carried.angular * sign
                            + (edge.centre - structure.chunks[chunk].centroid.as_dvec3())
                                .cross(force),
                    },
                    1.0,
                );
            }
        }
        loads
    }

    /// The slipping joints that leave `node` a mechanism: those touching the parts `node`
    /// reaches through interfaces with a stiff joint, short of a fixed node.
    fn mechanism(&self, node: usize) -> Vec<usize> {
        let mut seen = vec![false; self.parts.len()];
        let mut stack = vec![node];
        seen[node] = true;
        let mut joints = Vec::new();
        while let Some(p) = stack.pop() {
            for interface in self
                .interfaces
                .iter()
                .filter(|i| i.a == p || i.b == Some(p))
            {
                let slips = |e: &&usize| self.edges[**e].shear_stiffness == 0.0;
                joints.extend(interface.push.iter().filter(slips).map(|&e| self.joints[e]));
                if interface.bonded.is_empty() && interface.push.iter().all(|e| slips(&e)) {
                    continue; // A slipping face holds nothing tangentially.
                }
                let far = if interface.a == p {
                    interface.b
                } else {
                    Some(interface.a)
                };
                if let Some(far) = far
                    && !seen[far]
                    && !self.nodes[far].fixed
                {
                    seen[far] = true;
                    stack.push(far);
                } // The ground and fixed parts hold; they spread nothing.
            }
        }
        joints.sort_unstable();
        joints.dedup();
        joints
    }
}

fn coordinates(w: Wrench) -> [f64; 6] {
    [
        w.linear.x,
        w.linear.y,
        w.linear.z,
        w.angular.x,
        w.angular.y,
        w.angular.z,
    ]
}

fn wrench(v: &[f64]) -> Wrench {
    Wrench {
        linear: DVec3::new(v[0], v[1], v[2]),
        angular: DVec3::new(v[3], v[4], v[5]),
    }
}

/// An edge's carried wrench as it loads `node`, about that node's centre.
fn at_node(e: &Edge, nodes: &[Node], carried: Wrench, node: usize) -> Wrench {
    let sign = if node == e.a { 1.0 } else { -1.0 };
    Wrench {
        linear: carried.linear * sign,
        angular: (carried.angular + (e.centre - nodes[node].centre).cross(carried.linear)) * sign,
    }
}

/// A factor's fronts: per node block, the later blocks its elimination joined, ascending.
#[derive(Clone, Debug, Default, PartialEq)]
struct Fronts {
    /// Per block: where its front ends in `blocks`; it starts where the block before's ends.
    ends: Vec<usize>,
    blocks: Vec<usize>,
}

impl Fronts {
    fn range(&self, k: usize) -> std::ops::Range<usize> {
        k.checked_sub(1).map_or(0, |before| self.ends[before])..self.ends[k]
    }

    fn of(&self, k: usize) -> &[usize] {
        &self.blocks[self.range(k)]
    }

    /// Column `j`'s entries in `Factor::lower` and `Factor::upper`. A block of front size `f` holds
    /// 21 + 36 `f`, its column `c` 6 − `c` + 6 `f`, so block `k` starts after 21 `k` and 36 times
    /// the front sizes before it.
    fn span(&self, j: usize) -> std::ops::Range<usize> {
        let (k, c) = (j / 6, j % 6);
        let fronts = self.range(k);
        let f = fronts.len();
        let start = 21 * k + 36 * fronts.start + c * (13 - c) / 2 + 6 * f * c;
        start..start + 6 - c + 6 * f
    }

    /// Column `j`'s rows, ascending, its pivot's first: the rest of its own block, then each
    /// front block's six.
    fn rows(&self, j: usize) -> impl Iterator<Item = usize> + '_ {
        (j..6 * (j / 6 + 1)).chain(self.of(j / 6).iter().flat_map(|&b| 6 * b..6 * b + 6))
    }
}

/// The sparse LU factor of a node graph's stiffness (parts, or one part's chunks), ordered by
/// exact minimum degree on node blocks on its symmetric pattern, without pivoting; fixed nodes
/// are eliminated. Bonded and sticking stiffness is symmetric positive definite, where this is
/// `L D Lᵀ`; a slipping patch removes its tangential stiffness and adds its friction's
/// non-symmetric term (ASSUMED: a perturbation the order's pivots absorb). No regularization or
/// invented support stands in for what slip removed.
///
/// Block `k` is the `k`-th node eliminated, its six coordinates the columns `6 k..6 k + 6`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Factor {
    /// Per node: its block's first column, `None` for a fixed node.
    map: Vec<Option<usize>>,
    fronts: Fronts,
    /// Per column: the pivot, then `L` down its rows.
    lower: Vec<f64>,
    /// Per column: the pivot, then this row of `U` across its rows.
    upper: Vec<f64>,
    /// Scalar operations of its numeric factorization, a DERIVED loop count.
    pub ops: u64,
}

/// A node whose pivot fell below [`MECHANISM`] of its elastic diagonal: its stiffness leaves a
/// motion free. One factorization reports each such node once.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mechanism {
    node: usize,
    /// The first of its coordinates to fall.
    column: usize,
}

impl Mechanism {
    /// The edges that carry its motion in `factor`, the factorization that found it: those whose
    /// two sides move apart, over their patch, by more than `√MECHANISM` of the most any edge
    /// does (Resolution: the mode moves a stiff edge by about [`MECHANISM`] of a free one, so
    /// the geometric mean parts the two).
    fn carriers(&self, factor: &Factor, nodes: &[Node], edges: &[Edge]) -> Vec<usize> {
        let mode = factor.mode(self.column);
        let motion = |e: &Edge| {
            let at = |n: usize| {
                let w = mode[n];
                w.linear + w.angular.cross(e.centre - nodes[n].centre)
            };
            let (mut shift, mut turn) = (at(e.a), mode[e.a].angular);
            if let Some(b) = e.b {
                shift -= at(b);
                turn -= mode[b].angular;
            }
            // The patch's radius of gyration turns a rotation into the motion over its area.
            shift.length() + turn.length() * e.patch.polar.sqrt()
        };
        let motions: Vec<f64> = edges.iter().map(motion).collect();
        let most = motions.iter().copied().fold(0.0, f64::max);
        assert!(
            most > 0.0,
            "a mechanism's mode moves its pivot's node against an anchor or a held node"
        );
        (0..edges.len())
            .filter(|&e| motions[e] > MECHANISM.sqrt() * most)
            .collect()
    }
}

/// Sparse ordering depends only on which free nodes the edges join and the fixed-node set: a
/// factorization of an equal pattern keeps the order, the fronts and the factor's buffers, and
/// every refactor reassembles all coefficients.
#[derive(Clone, Debug, Default, PartialEq)]
struct FactorPattern {
    /// Each pair of free nodes an edge joins, the lesser first, ascending, once.
    pairs: Vec<(usize, usize)>,
    fixed: Vec<bool>,
    /// Per block: its node.
    order: Vec<usize>,
    /// Per block: each earlier block whose front holds it, ascending, with its place in that
    /// front, ending in `prior` at `prior_ends`, as [`Fronts`] does.
    prior_ends: Vec<usize>,
    prior: Vec<(usize, usize)>,
    /// Empty between calls, kept for their capacity: the pairs read, and per node its live
    /// neighbours.
    read: Vec<(usize, usize)>,
    graph: Vec<Vec<usize>>,
    #[cfg(test)]
    builds: usize,
}

// Factor instrumentation follows authority owner tasks and their explicitly scoped kernel workers.
// No recorder means no clock reads, allocation or atomic updates at factor entries.
thread_local! {
    static FACTOR_RECORDER: std::cell::RefCell<Option<crate::cost::stages::Stages>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn record_factors<T>(
    stages: Option<&crate::cost::stages::Stages>,
    work: impl FnOnce() -> T,
) -> T {
    if stages.is_none() {
        return work();
    }
    struct Restore(Option<crate::cost::stages::Stages>);
    impl Drop for Restore {
        fn drop(&mut self) {
            FACTOR_RECORDER.with(|slot| {
                slot.replace(self.0.take());
            });
        }
    }
    let _restore = Restore(FACTOR_RECORDER.with(|slot| slot.replace(stages.cloned())));
    work()
}

fn count_factor(work: crate::cost::stages::Work, count: u64) {
    FACTOR_RECORDER.with(|slot| {
        if let Some(stages) = &*slot.borrow() {
            stages.add(work, count);
        }
    });
}

impl FactorPattern {
    fn prepare(&mut self, factor: &mut Factor, nodes: &[Node], edges: &[Edge]) {
        self.read.extend(edges.iter().filter_map(|e| {
            let b = e.b?;
            (!nodes[e.a].fixed && !nodes[b].fixed).then_some((e.a.min(b), e.a.max(b)))
        }));
        self.read.sort_unstable();
        self.read.dedup();
        if self.read == self.pairs
            && self
                .fixed
                .iter()
                .copied()
                .eq(nodes.iter().map(|node| node.fixed))
            && factor.map.len() == nodes.len()
        {
            self.read.clear();
            return;
        }
        count_factor(crate::cost::stages::Work::FactorOrderingBuilds, 1);
        #[cfg(test)]
        {
            self.builds += 1;
        }
        std::mem::swap(&mut self.pairs, &mut self.read);
        self.read.clear();
        self.fixed.clear();
        self.fixed.extend(nodes.iter().map(|node| node.fixed));
        let Self {
            pairs,
            order,
            prior_ends,
            prior,
            graph,
            ..
        } = self;
        let Factor {
            map,
            fronts,
            lower,
            upper,
            ..
        } = factor;
        graph.resize_with(nodes.len(), Vec::new);
        for &(a, b) in pairs.iter() {
            graph[a].push(b);
            graph[b].push(a);
        }
        map.clear();
        map.resize(nodes.len(), None);
        order.clear();
        fronts.ends.clear();
        fronts.blocks.clear();
        // The live node of least degree, ties to the least index, joins its live neighbours
        // pairwise and leaves them.
        while let Some(a) = (0..nodes.len())
            .filter(|&i| !nodes[i].fixed && map[i].is_none())
            .min_by_key(|&i| (graph[i].len(), i))
        {
            map[a] = Some(6 * order.len());
            order.push(a);
            let start = fronts.blocks.len();
            fronts.blocks.extend_from_slice(&graph[a]);
            graph[a].clear();
            for &b in &fronts.blocks[start..] {
                let joined = &mut graph[b];
                joined.retain(|&c| c != a);
                joined.extend(fronts.blocks[start..].iter().copied().filter(|&c| c != b));
                joined.sort_unstable();
                joined.dedup();
            }
            fronts.ends.push(fronts.blocks.len());
        }
        // A front is eliminated after its node, so its blocks are all later.
        for k in 0..order.len() {
            let range = fronts.range(k);
            let front = &mut fronts.blocks[range];
            for b in front.iter_mut() {
                *b = map[*b].expect("a front node is ordered") / 6;
            }
            front.sort_unstable();
        }
        prior_ends.clear();
        prior_ends.resize(order.len(), 0);
        for &k in &fronts.blocks {
            prior_ends[k] += 1;
        }
        // Each count becomes its block's start in `prior`, then advances to its end as earlier
        // blocks fill it in order.
        let mut start = 0;
        for count in prior_ends.iter_mut() {
            start += std::mem::replace(count, start);
        }
        prior.clear();
        prior.resize(fronts.blocks.len(), (0, 0));
        for b in 0..order.len() {
            for (place, &k) in fronts.of(b).iter().enumerate() {
                prior[prior_ends[k]] = (b, place);
                prior_ends[k] += 1;
            }
        }
        // `refactor` zeroes both before assembly.
        let entries = 21 * order.len() + 36 * fronts.blocks.len();
        lower.resize(entries, 0.0);
        upper.resize(entries, 0.0);
    }

    /// Factor `edges`. Every node with a coordinate that falls is reported, each once: a fallen
    /// coordinate is held for the rest of the elimination, so one factorization finds every
    /// mechanism the held coordinates leave free, and a shattered group's independent ones cost
    /// one failed factorization together. Under a slip's nonsymmetric stiffness a hold can report
    /// a node that cuts made in turn would keep, a limit the construction design states. On
    /// `Err`, `factor` serves only [`Factor::mode`]. Each edge's stiffness, `joints` naming its
    /// joint, is `cache`'s or computed into `assembled`.
    fn refactor(
        &mut self,
        factor: &mut Factor,
        nodes: &[Node],
        edges: &[Edge],
        joints: &[usize],
        cache: &StiffnessCache,
        assembled: &mut Assembled,
    ) -> Result<(), Vec<Mechanism>> {
        assert_eq!(edges.len(), joints.len(), "every edge names its joint");
        // One attempt per numeric factorization; Factor::new delegates here.
        count_factor(crate::cost::stages::Work::FactorAttempts, 1);
        self.prepare(factor, nodes, edges);
        let Factor {
            map,
            fronts,
            lower,
            upper,
            ..
        } = factor;
        let n = 6 * self.order.len();
        lower.fill(0.0);
        upper.fill(0.0);
        // Per coordinate: its stiffness's diagonal without friction, the scale a pivot is judged
        // against. Friction's non-symmetric term can lower a diagonal to zero or below, where
        // a relative test on it would pass a vanishing pivot.
        let mut elastic = vec![0.0; n];
        for (e, &joint) in edges.iter().zip(joints) {
            let Some(stiffness) = cache.get(joint, e, nodes, assembled) else {
                continue; // An edge with no free end.
            };
            let node = |end: usize| {
                [Some(e.a), e.b][end].expect(
                    "end 1 is probed only on an edge with a far node: `probed` reads the far node, \
                     and a kept stiffness's argument matched this edge's",
                )
            };
            for end in stiffness.probed() {
                let column = map[node(end)].expect("a free node is ordered");
                for axis in 0..6 {
                    elastic[column + axis] += stiffness.elastic(end, axis);
                }
                for far in stiffness.probed() {
                    let row = map[node(far)].expect("a free node is ordered");
                    // `K[row + dof][column + axis]`, `carried(axis, dof)`, as runs of rows: below
                    // the diagonal down `L`'s columns, above it across `U`'s rows, the pivots in
                    // both.
                    let carried = |axis, dof| stiffness.carried(end, axis, far, dof);
                    if row == column {
                        for c in 0..6 {
                            let at = fronts.span(column + c).start;
                            for (r, value) in lower[at..at + 6 - c].iter_mut().enumerate() {
                                *value += carried(c, c + r);
                            }
                            for (r, value) in upper[at..at + 6 - c].iter_mut().enumerate() {
                                *value += carried(c + r, c);
                            }
                        }
                        continue;
                    }
                    let (j, i) = (row.min(column), row.max(column));
                    let place = (fronts.of(j / 6).binary_search(&(i / 6)))
                        .expect("an edge's two free nodes share a front: the pattern holds it");
                    for c in 0..6 {
                        let at = fronts.span(j + c).start + 6 - c + 6 * place;
                        if row > column {
                            for (dof, value) in lower[at..at + 6].iter_mut().enumerate() {
                                *value += carried(c, dof);
                            }
                        } else {
                            for (axis, value) in upper[at..at + 6].iter_mut().enumerate() {
                                *value += carried(axis, c);
                            }
                        }
                    }
                }
            }
        }
        let (ops, mechanisms) = self.eliminate(factor, &elastic);
        if !mechanisms.is_empty() {
            count_factor(crate::cost::stages::Work::FactorFailures, 1);
            count_factor(crate::cost::stages::Work::FactorFailedOps, ops);
            return Err(mechanisms);
        }
        count_factor(crate::cost::stages::Work::FactorOps, ops);
        factor.ops = ops;
        Ok(())
    }

    /// Eliminate `factor`'s assembled blocks in order, each pivot judged against its
    /// coordinate's `elastic` diagonal: its scalar operations, and every node with a coordinate
    /// that fell ([`Self::refactor`]). Left-looking by block: a block's six columns take each
    /// earlier block's whose front holds it, then their own in turn, over runs of contiguous rows,
    /// so a block waits on every block in its `prior`. Blocks with no `prior` chain between them
    /// are independent and run serially here: splitting them is candidate B of
    /// `.agents/scratch/hall-fall-spike-design-2026-12-02.md`, unmeasured at the fall.
    ///
    /// Each entry is its edges' stiffnesses added in edge order onto zero, less each earlier
    /// column's product in ascending column order, one rounded multiply then one rounded
    /// subtract; `L`'s are then divided by the pivot, never multiplied by its reciprocal.
    /// [`Factor::solve`] and [`Factor::mode`] take each coordinate's rows in ascending order into
    /// one accumulator.
    /// Nothing is fused or reassociated, so a factorization depends on its assembled stiffness
    /// alone, on any host and any run: a drive's recorder rows repeat tick for tick, the
    /// comparison a change to this solve is checked by.
    fn eliminate(&self, factor: &mut Factor, elastic: &[f64]) -> (u64, Vec<Mechanism>) {
        let Factor {
            fronts,
            lower,
            upper,
            ..
        } = factor;
        let (order, prior_ends) = (&self.order, &self.prior_ends);
        // Per block: its place in the front of the block being eliminated.
        let mut place = vec![0; order.len()];
        let mut ops = 0;
        let mut mechanisms = Vec::new();
        for k in 0..order.len() {
            for (p, &b) in fronts.of(k).iter().enumerate() {
                place[b] = p;
            }
            let start = fronts.span(6 * k).start;
            let (done_l, panel_l) = lower.split_at_mut(start);
            let (done_u, panel_u) = upper.split_at_mut(start);
            let column = |c: usize| {
                let span = fronts.span(6 * k + c);
                span.start - start..span.end - start
            };
            let prior = &self.prior[k.checked_sub(1).map_or(0, |b| prior_ends[b])..prior_ends[k]];
            for &(b, p) in prior {
                // `b`'s front after this block, all in this block's front: `b`'s elimination
                // joined them pairwise.
                let later = &fronts.of(b)[p + 1..];
                for e in 0..6 {
                    let span = fronts.span(6 * b + e);
                    let (from_l, from_u) = (&done_l[span.clone()], &done_u[span]);
                    // This block's six rows in column `e`, then each later block's.
                    let at = 6 - e + 6 * p;
                    for c in 0..6 {
                        let rows = column(c);
                        let (to_l, to_u) = (&mut panel_l[rows.clone()], &mut panel_u[rows]);
                        let (ljk, ukj) = (from_l[at + c], from_u[at + c]);
                        less(&mut to_l[..6 - c], &from_l[at + c..at + 6], ukj);
                        less(&mut to_u[..6 - c], &from_u[at + c..at + 6], ljk);
                        for (q, &g) in later.iter().enumerate() {
                            let (from, to) = (at + 6 * (q + 1), 6 - c + 6 * place[g]);
                            less(&mut to_l[to..to + 6], &from_l[from..from + 6], ukj);
                            less(&mut to_u[to..to + 6], &from_u[from..from + 6], ljk);
                        }
                    }
                }
                ops += 24 * (21 + 36 * later.len() as u64);
            }
            for c in 0..6 {
                let j = 6 * k + c;
                let rows = column(c);
                let (done_l, panel_l) = panel_l.split_at_mut(rows.start);
                let (done_u, panel_u) = panel_u.split_at_mut(rows.start);
                let (to_l, to_u) = (&mut panel_l[..rows.len()], &mut panel_u[..rows.len()]);
                for e in 0..c {
                    // Column `e`'s rows from `j` on are this column's: the rest of the block,
                    // then the front.
                    let from = column(e);
                    let from = from.start + c - e..from.end;
                    let (from_l, from_u) = (&done_l[from.clone()], &done_u[from]);
                    let (ljk, ukj) = (from_l[0], from_u[0]);
                    less(to_l, from_l, ukj);
                    less(to_u, from_u, ljk);
                    ops += 4 * rows.len() as u64;
                }
                let pivot = to_l[0];
                assert!(
                    pivot.is_finite(),
                    "a finite stiffness whose pivots each passed MECHANISM of their elastic \
                     diagonal has finite pivots"
                );
                if pivot <= MECHANISM * elastic[j] {
                    let node = order[k];
                    if mechanisms.last().is_none_or(|m: &Mechanism| m.node != node) {
                        mechanisms.push(Mechanism { node, column: j });
                    }
                    // Held: a unit pivot with an empty row and column drops the coordinate from
                    // every later elimination.
                    to_l.fill(0.0);
                    to_u.fill(0.0);
                    to_l[0] = 1.0;
                    to_u[0] = 1.0;
                    continue;
                }
                to_u[0] = pivot;
                for value in &mut to_l[1..] {
                    *value /= pivot;
                }
                ops += rows.len() as u64;
            }
        }
        (ops, mechanisms)
    }
}

fn less(x: &mut [f64], s: &[f64], by: f64) {
    for (x, &s) in x.iter_mut().zip(s) {
        *x -= s * by;
    }
}

impl Factor {
    /// The factor, or the failed factorization and every mechanism it found, boxed as the rare
    /// path; its edge stiffnesses as [`FactorPattern::refactor`] takes them.
    fn new(
        nodes: &[Node],
        edges: &[Edge],
        joints: &[usize],
        cache: &StiffnessCache,
        assembled: &mut Assembled,
    ) -> Result<Self, Box<(Self, Vec<Mechanism>)>> {
        count_factor(crate::cost::stages::Work::FactorNewCalls, 1);
        let mut factor = Self::default();
        match FactorPattern::default().refactor(&mut factor, nodes, edges, joints, cache, assembled)
        {
            Ok(()) => Ok(factor),
            Err(mechanisms) => Err(Box::new((factor, mechanisms))),
        }
    }

    /// Per node, the free motion of the coordinate at `column` in a failed factorization: that
    /// coordinate moved by one, every later coordinate held, as are those that fell before it,
    /// and the rest before it in equilibrium. A fixed node does not move.
    fn mode(&self, column: usize) -> Vec<Wrench> {
        // DERIVED: rows before `j` of `K x = 0`, with `x_j = 1` and every later coordinate
        // held, are `U₁₁ x₁ = −U₁₂ e_j`: the factor's own back-substitution. A held column's
        // unit pivot and empty row leave its coordinate at zero.
        let mut x = vec![0.0; self.unknowns()];
        x[column] = 1.0;
        let mut ops = 0;
        for c in (0..column).rev() {
            let span = self.fronts.span(c);
            let sum: f64 = (self.fronts.rows(c))
                .zip(&self.upper[span.clone()])
                .skip(1)
                .map(|(i, &u)| u * x[i])
                .sum();
            x[c] = -sum / self.upper[span.start];
            // DERIVED: multiply + add per upper entry, then one division.
            ops += 2 * (span.len() - 1) as u64 + 1;
        }
        count_factor(crate::cost::stages::Work::FactorFailedOps, ops);
        self.map
            .iter()
            .map(|&base| base.map_or_else(Wrench::default, |b| wrench(&x[b..b + 6])))
            .collect()
    }

    /// Unknown coordinates: six per free part.
    pub(crate) fn unknowns(&self) -> usize {
        6 * self.fronts.ends.len()
    }

    /// Stored entries of `L` and of `U` each, the pivots counted once in each.
    pub(crate) fn entries(&self) -> usize {
        self.lower.len()
    }

    /// Scalar operations of one load column's two triangular solves, a DERIVED count.
    pub(crate) fn solve_ops(&self) -> u64 {
        (4 * (self.entries() - self.unknowns()) + self.unknowns()) as u64
    }

    fn solve(&self, loads: &[Wrench]) -> Vec<Wrench> {
        let n = self.unknowns();
        let mut x = vec![0.0; n];
        for (&base, &load) in self.map.iter().zip(loads) {
            if let Some(base) = base {
                x[base..base + 6].copy_from_slice(&coordinates(load));
            } // A fixed node is buried matter or a free component's gauge.
        }
        for j in 0..n {
            let span = self.fronts.span(j);
            for (i, &l) in self.fronts.rows(j).zip(&self.lower[span]).skip(1) {
                x[i] -= l * x[j];
            }
        }
        for j in (0..n).rev() {
            let span = self.fronts.span(j);
            for (i, &u) in self.fronts.rows(j).zip(&self.upper[span.clone()]).skip(1) {
                x[j] -= u * x[i];
            }
            x[j] /= self.upper[span.start];
        }
        self.map
            .iter()
            .map(|&base| base.map_or_else(Wrench::default, |base| wrench(&x[base..base + 6])))
            .collect()
    }
}

/// The joints an owner's topology reads: its standing members, then each live joint and
/// whether it is cracked.
#[derive(Clone, Debug, Default, PartialEq)]
struct Signature {
    members: Vec<usize>,
    joints: Vec<(usize, bool)>,
}

impl Signature {
    fn of(structure: &Structure, state: &State) -> Self {
        Self {
            members: state
                .members
                .iter()
                .copied()
                .filter(|&c| state.standing(c))
                .collect(),
            joints: state
                .joints
                .iter()
                .copied()
                .filter(|&j| !state.separated[j] && state.live(&structure.joints[j]))
                .map(|j| (j, state.cracked[j]))
                .collect(),
        }
    }
}

/// The game's environment destruction: gravity-only joint preloads, in N (positive tension), from
/// the owner's one equilibrium: the gravity column [`Assessment`] solves on its own factor and
/// contact active set, so a press is never counted again as the preload its own cut reads. That
/// field is the structure law's last, and the state can run one stage ahead of it (the law commits
/// one stage per tick): a joint that cracked or opened since reads the field at its current
/// strength, and matter that left since carries no load inside its part but still loads the
/// interfaces below it. Until an instance's first law stage commits its design's at-rest verdict,
/// the field is that verdict's, a stage ahead of the state. Cached until the field or the state's
/// topology changes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Gravity {
    cached: Option<((u64, Signature), Vec<f64>)>,
    /// The edge stiffnesses of the kernels it builds, at chunk scale.
    stiffness: StiffnessCache,
    #[cfg(test)]
    work: PreloadWork,
}

/// Operation counts for the gravity-field traversal, excluding the part field and triangular solves.
#[cfg(test)]
#[derive(Clone, Debug, Default)]
struct PreloadWork {
    boundary_visits: usize,
    kernel_visits: usize,
    builds: usize,
    reused: usize,
}

/// One part's gravity preloads on its internal joints, N, solved apart from the others.
#[derive(Default)]
struct PartPreload {
    normal: Vec<(usize, f64)>,
    /// Its kernel's edge stiffnesses, when it built one.
    assembled: Assembled,
    #[cfg(test)]
    visits: usize,
    #[cfg(test)]
    built: bool,
}

impl Gravity {
    pub(crate) fn get(
        &mut self,
        structure: &Structure,
        state: &State,
        equilibrium: &Assessment,
    ) -> &[f64] {
        let key = (equilibrium.revision, Signature::of(structure, state));
        if self.cached.as_ref().is_none_or(|(old, _)| *old != key) {
            #[cfg(test)]
            {
                self.work = PreloadWork::default();
            }
            let mut normal = vec![0.0; structure.joints.len()];
            let graph = &equilibrium.graph;
            let field = &equilibrium.gravity;
            let boundary = graph.interface_loads(structure, field, |j, edge, carried| {
                #[cfg(test)]
                {
                    self.work.boundary_visits += 1;
                }
                normal[j] = carried.linear.dot(edge.normal);
            });
            // A part's kernel reads its own joints and writes only its internal ones: the parts
            // solve in parallel, reading the stiffness cache, and their preloads and computed
            // stiffnesses commit in part order. A part's fallen chunks left with their joints, so
            // its kernel holds only what stands.
            let free: Vec<(usize, Vec<usize>)> = (0..graph.parts.len())
                .filter(|&p| !graph.parts[p].node.fixed)
                .map(|p| {
                    let chunks = graph.parts[p].chunks.iter().copied();
                    (p, chunks.filter(|&c| state.standing(c)).collect::<Vec<_>>())
                })
                .filter(|(_, chunks)| !chunks.is_empty())
                .collect();
            // Worker-sized batches bound dispatch for tiny parts; results retain part order.
            let recorder = FACTOR_RECORDER.with(|slot| slot.borrow().clone());
            let cache = &self.stiffness;
            let solved = free.par_splat_map(ComputeTaskPool::get(), None, |_, parts| {
                parts
                    .iter()
                    .map(|(p, chunks)| {
                        let p = *p;
                        let part = &graph.parts[p];
                        let mut solved = PartPreload::default();
                        let loads: Vec<_> = chunks.iter().map(|&c| boundary[c]).collect();
                        let design = equilibrium.kernels.get(part.element).expect(
                            "a placed owner's assessment carries its design's kernels: pieces, \
                             whose assessments start empty, read no preload",
                        );
                        let intact = design.current(structure, state, chunks).then_some(design);
                        #[cfg(test)]
                        {
                            solved.visits += design.edge_count();
                        }
                        let changed;
                        let kernel = if let Some(kernel) = intact {
                            kernel
                        } else {
                            (changed, solved.assembled) = record_factors(recorder.as_ref(), || {
                                Kernel::of(structure, state, chunks, cache)
                            });
                            #[cfg(test)]
                            {
                                solved.built = true;
                                solved.visits += changed.joint_visits;
                            }
                            &changed
                        };
                        // Only the carried loads are read: the kernel's failures are the law's
                        // to commit at its next stage.
                        let hold = kernel.hold(structure, &loads);
                        for (j, carried) in hold.carried {
                            let joint = &structure.joints[j];
                            // Interfaces belong to the part field; only internal edges use the kernel.
                            if let Side::Chunk(b) = joint.b
                                && graph.part[joint.a] == graph.part[b]
                            {
                                solved.normal.push((
                                    j,
                                    carried
                                        .linear
                                        .dot(super::bondsolve::joint_normal(structure, joint)),
                                ));
                            }
                        }
                        solved
                    })
                    .collect::<Vec<_>>()
            });
            let mut assembled = Vec::new();
            for part in solved.into_iter().flatten() {
                #[cfg(test)]
                {
                    self.work.kernel_visits += part.visits;
                    if part.built {
                        self.work.builds += 1;
                    } else {
                        self.work.reused += 1;
                    }
                }
                for (j, preload) in part.normal {
                    normal[j] = preload;
                }
                assembled.push(part.assembled);
            }
            self.stiffness.keep(assembled, structure, state);
            assert!(
                normal.iter().all(|p| p.is_finite()),
                "a factor that passed the mechanism pivot test solves a finite gravity field"
            );
            self.cached = Some((key, normal));
        }
        &self
            .cached
            .as_ref()
            .expect("gravity was prepared for this topology")
            .1
    }
}

/// One owner's part graph, factor and last solved field. Source addresses stay in the ledger.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Assessment {
    pub(crate) graph: Graph,
    pub(crate) factor: Factor,
    ordering: FactorPattern,
    /// The part graph's edge stiffnesses, and its holes' kernels' at chunk scale.
    stiffness: StiffnessCache,
    hole_stiffness: StiffnessCache,
    signature: Signature,
    /// The solved loads per part: sustained, then sustained plus this tick's pulse.
    loads: Vec<Wrench>,
    answer: Vec<Wrench>,
    /// Per part: gravity alone, re-solved on each new factor; [`Gravity`]'s preload field.
    gravity: Vec<Wrench>,
    /// Counts the factors `gravity` was solved on: a changed count is a changed field.
    revision: u64,
    /// The owner's weight, N, and that weight times its radius of gyration, N·m.
    scale: (f64, f64),
    topology_changed: bool,
    initialized: bool,
    impulsive: bool,
    /// Gravity overloads compiled at load await the first authoritative failure stage.
    initial_verdict: Vec<Failure>,
    /// Every push-only joint sliding at Coulomb friction. It slips until its face lifts or tips,
    /// or its part is released.
    pub(crate) slipping: BTreeMap<usize, Slip>,
    /// Per element: the chunk-scale kernel of its unburied chunks, factored once per design at
    /// load and shared by its instances; the event entry for an intact element.
    pub(crate) kernels: std::sync::Arc<Vec<Kernel>>,
    /// Chunks removed since the last hole solve: their neighbours' parts await it.
    removed: Vec<usize>,
    pub(crate) support: Vec<ChunkGroup>,
    /// Scalar operations of the last tick's factorization and solves, a DERIVED count.
    pub(crate) work: u64,
}

impl Assessment {
    #[cfg(test)]
    pub(crate) fn applied_force(&self) -> DVec3 {
        self.loads[self.graph.parts.len()..]
            .iter()
            .map(|l| l.linear)
            .sum()
    }

    /// The joints gravity alone overloads as built.
    #[cfg(test)]
    pub(crate) fn initial_verdict(&self) -> &[Failure] {
        &self.initial_verdict
    }

    pub(crate) fn needs_tick(&self) -> bool {
        !self.initialized
            || !self.initial_verdict.is_empty()
            || self.topology_changed
            || self.impulsive
    }

    /// Factor and settle initial gravity once per construction asset, slips included; instances
    /// share it until their own first change. Overloads are committed by the authority, never
    /// during loading.
    pub(crate) fn at_rest(structure: &Structure) -> Self {
        let pristine = State::new(structure);
        let mut state = pristine.clone();
        let mut assessment = Self::default();
        let mut verdict = assessment.rebuild(structure, &mut state);
        if verdict.is_empty() {
            assessment.loads = assessment.loads_of(&[], Vec3::ZERO, 1.0);
            verdict = assessment
                .settle(structure, &mut state, &[], Vec3::ZERO, 1.0)
                .0;
        }
        // The authority's first tick commits them on the instance's own state.
        assessment.initial_verdict = verdict;
        // A design assessment keeps no cache: every owner's first factorization is cold.
        assessment.stiffness = StiffnessCache::default();
        let mut elements = vec![Vec::new(); structure.part_of.iter().max().map_or(0, |&e| e + 1)];
        for c in 0..structure.chunks.len() {
            if !structure.buried(c) {
                elements[structure.part_of[c]].push(c);
            } // Buried chunks are the soil's: a kernel's anchors.
        }
        // Each design kernel is built once: no cache outlives it.
        let cold = StiffnessCache::default();
        assessment.kernels = std::sync::Arc::new(
            elements
                .iter()
                .map(|chunks| Kernel::of(structure, &pristine, chunks, &cold).0)
                .collect(),
        );
        assessment.support = super::loose_groups(structure, &pristine);
        // A disconnected initial component is released even when nothing loads it.
        assessment.topology_changed = !assessment.support.is_empty();
        assessment
    }

    /// Rebuild the part graph and factor it. A mechanism separates the slipping rests that leave
    /// it without a tangential hold or, where it reaches none, the joints its free motion moves
    /// ([`Mechanism::carriers`]); returns those failures.
    fn rebuild(&mut self, structure: &Structure, state: &mut State) -> Vec<Failure> {
        self.graph = Graph::of(structure, state, &self.slipping);
        self.refactor(structure, state)
    }

    /// Factor the part graph, removing the interfaces of every mechanism each factorization
    /// finds until one passes; rigid membership changes only at the next topology rebuild.
    fn refactor(&mut self, structure: &Structure, state: &mut State) -> Vec<Failure> {
        let mut lost = Vec::new();
        // A slip ends with its joint: once it opens or its chunks fall.
        self.slipping
            .retain(|&j, _| !state.separated[j] && state.live(&structure.joints[j]));
        loop {
            let mut assembled = Assembled::default();
            let refactored = self.ordering.refactor(
                &mut self.factor,
                &self.graph.nodes,
                &self.graph.edges,
                &self.graph.joints,
                &self.stiffness,
                &mut assembled,
            );
            self.stiffness.keep([assembled], structure, state);
            match refactored {
                Ok(()) => break,
                Err(mechanisms) => {
                    let mut parted = std::collections::BTreeSet::new();
                    for mechanism in &mechanisms {
                        let joints = self.graph.mechanism(mechanism.node);
                        if joints.is_empty() {
                            // No slip made it: the joints its free motion moves are too slight
                            // to hold it (a remnant of removed or cracked matter), and they part.
                            parted.extend(
                                mechanism
                                    .carriers(&self.factor, &self.graph.nodes, &self.graph.edges)
                                    .into_iter()
                                    .map(|e| self.graph.joints[e]),
                            );
                        } else {
                            parted.extend(joints);
                        }
                    }
                    for j in parted {
                        state.cracked[j] = true;
                        state.separated[j] = true;
                        self.slipping.remove(&j);
                        lost.push(Failure {
                            joint: j,
                            cause: Cause::Slide,
                            demand: 0.0,
                            capacity: 0.0,
                            work: 0.0,
                            paid: false,
                        });
                    }
                    self.graph.refresh_contacts(state, &self.slipping);
                }
            }
        }
        self.work += self.factor.ops;
        let n = self.graph.parts.len();
        self.gravity = if self.factor.unknowns() == 0 {
            vec![Wrench::default(); n]
        } else {
            self.work += self.factor.solve_ops();
            self.factor.solve(&self.loads_of(&[], Vec3::ZERO, 1.0)[..n])
        };
        self.revision += 1;
        self.signature = Signature::of(structure, state);
        let parts = &self.graph.parts;
        let mass: f64 = parts.iter().map(|p| p.mass).sum();
        // An owner whose matter all turned to dust has no part, no load and nothing to judge.
        self.scale = if parts.is_empty() {
            (0.0, 0.0)
        } else {
            let centre = parts.iter().map(|p| p.node.centre * p.mass).sum::<DVec3>() / mass;
            let gyration = parts
                .iter()
                .map(|p| {
                    let i = p.inertia;
                    (i.x_axis.x + i.y_axis.y + i.z_axis.z) / 2.0
                        + p.mass * (p.node.centre - centre).length_squared()
                })
                .sum::<f64>()
                / mass;
            let weight = mass * f64::from(crate::physical_laws::gravity_mps2());
            (weight, weight * gyration.sqrt())
        };
        self.loads.clear();
        self.topology_changed = false;
        self.initialized = true;
        lost
    }

    /// Per part: its sustained wrench (gravity and presses), then that plus each blow as its
    /// mean force over the step, capped by its stated peak. A free component's rigid
    /// acceleration is removed, its spin adding centrifugal and gyroscopic loading.
    ///
    /// StandIn: `step` stands in for the struck structure's response time, which no law here
    /// states, so an uncapped blow's force follows the tick; the sustained wrench and a capped blow
    /// do not. The law without the tick, and what the tick changes, is backlog destruction-47.
    fn loads_of(&self, sources: &[Load], spin: Vec3, step: f32) -> Vec<Wrench> {
        let parts = &self.graph.parts;
        let mut steady = vec![Wrench::default(); parts.len()];
        let mut pulse = vec![Wrench::default(); parts.len()];
        for source in sources {
            let Some(p) = self.graph.part[source.chunk] else {
                continue; // Removal consumed this carrier.
            };
            let mut force = source.blow.as_dvec3() / f64::from(step);
            if let Some(peak) = source.peak {
                let magnitude = force.length();
                if magnitude > f64::from(peak.length()) {
                    force *= f64::from(peak.length()) / magnitude;
                }
            }
            let arm = source.at.as_dvec3() - parts[p].node.centre;
            steady[p].add(Wrench::at(source.press.as_dvec3(), arm), 1.0);
            pulse[p].add(Wrench::at(force, arm), 1.0);
        }
        let mut free = vec![false; parts.len()];
        for group in &self.graph.free {
            let nodes: Vec<_> = group.iter().map(|&p| parts[p].node).collect();
            let masses: Vec<_> = group.iter().map(|&p| parts[p].mass).collect();
            let own: Vec<_> = group.iter().map(|&p| parts[p].inertia).collect();
            let mut framed: Vec<_> = group.iter().map(|&p| steady[p]).collect();
            let mut impulses: Vec<_> = group.iter().map(|&p| pulse[p]).collect();
            accelerating_frame(&nodes, &masses, &own, spin.as_dvec3(), &mut framed);
            accelerating_frame(&nodes, &masses, &own, DVec3::ZERO, &mut impulses);
            for ((&p, load), impulse) in group.iter().zip(framed).zip(impulses) {
                steady[p] = load;
                pulse[p] = impulse;
                free[p] = true;
            }
        }
        let g = f64::from(crate::physical_laws::gravity_mps2());
        for ((load, part), free) in steady.iter_mut().zip(parts).zip(free) {
            if !free {
                load.linear -= DVec3::Y * (g * part.mass);
            } // Uniform gravity cancels from a free component's internal demand.
        }
        let total: Vec<_> = steady
            .iter()
            .zip(pulse)
            .map(|(&s, p)| {
                let mut sum = s;
                sum.add(p, 1.0);
                sum
            })
            .collect();
        steady.into_iter().chain(total).collect()
    }

    fn within_tolerance(&self, loads: &[Wrench]) -> bool {
        let (force, moment) = self.scale;
        loads.len() == self.loads.len()
            && loads.iter().zip(&self.loads).all(|(a, b)| {
                (a.linear - b.linear).length() <= LOAD_TOLERANCE * force
                    && (a.angular - b.angular).length() <= LOAD_TOLERANCE * moment
            })
    }

    /// Solve both load columns; returns how many were solved. An owner whose parts are all
    /// fixed (buried, or one gauged free part) has no unknown and no internal demand to solve.
    fn solve(&mut self) -> usize {
        let n = self.graph.parts.len();
        if self.factor.unknowns() == 0 {
            self.answer = vec![Wrench::default(); 2 * n];
            return 0;
        }
        let mut answer = self.factor.solve(&self.loads[..n]);
        answer.extend(self.factor.solve(&self.loads[n..]));
        self.answer = answer;
        self.work += 2 * self.factor.solve_ops();
        2
    }

    /// One tick: rebuild and refactor on changed topology, and when a part's loads moved past
    /// [`LOAD_TOLERANCE`], settle the contacts and judge the bonds ([`Self::settle`]), then solve
    /// the holes removal opened. A crack changes topology for the next tick. Returns the failures
    /// and the number of load columns solved.
    ///
    /// StandIn: one support stage per tick. The step paces a collapse's stages, standing in for the
    /// structure's own response, which no law here states (backlog destruction-49); a stage's
    /// verdict on the sustained loads does not read the tick (blows: `loads_of`).
    pub(crate) fn advance(
        &mut self,
        structure: &Structure,
        state: &mut State,
        sources: &[Load],
        spin: Vec3,
        step: f32,
        changed: bool,
    ) -> (Vec<Failure>, usize) {
        assert!(
            step.is_finite() && step > 0.0,
            "the part solve has a positive numerical tick"
        );
        let pending = !std::mem::take(&mut self.initial_verdict).is_empty();
        self.work = 0;
        let topology = !self.initialized
            || self.topology_changed
            || changed
            || Signature::of(structure, state) != self.signature;
        let lost = if topology {
            let before = std::mem::take(&mut self.signature.members);
            self.removed
                .extend(before.into_iter().filter(|&c| !state.standing(c)));
            self.rebuild(structure, state)
        } else {
            Vec::new()
        };
        let loads = self.loads_of(sources, spin, step);
        self.impulsive = sources
            .iter()
            .any(|s| s.blow != Vec3::ZERO && self.graph.part[s.chunk].is_some());
        let (failures, columns) = if !lost.is_empty() {
            (lost, 0) // A mechanism's rests left; the next tick solves what stands.
        } else if !topology && !pending && self.within_tolerance(&loads) {
            return (Vec::new(), 0);
        } else {
            self.loads = loads;
            let (mut failures, columns) = self.settle(structure, state, sources, spin, step);
            if failures.is_empty() && !self.removed.is_empty() {
                let removed = std::mem::take(&mut self.removed);
                failures = self.holes(structure, state, &removed, sources);
            } // A failure changes topology first: the holes wait for the field that follows.
            (failures, columns)
        };
        self.topology_changed = !failures.is_empty();
        if topology || self.topology_changed {
            self.support = super::loose_groups(structure, state);
        }
        (failures, columns)
    }

    /// Settle contacts, then judge bonds on the final field. Returns failures and solved load
    /// columns.
    fn settle(
        &mut self,
        structure: &Structure,
        state: &mut State,
        sources: &[Load],
        spin: Vec3,
        step: f32,
    ) -> (Vec<Failure>, usize) {
        let (mut failures, columns) = self.settle_contacts(structure, state, sources, spin, step);
        let (cracks, separated) = self.bonds(structure);
        for failure in &cracks {
            state.cracked[failure.joint] = true;
        }
        for &j in &separated {
            state.separated[j] = true;
        }
        failures.extend(cracks);
        (failures, columns)
    }

    /// The contact active set: contact changes keep rigid membership fixed; mechanisms remove the
    /// interfaces that leave them free. Returns what opened and the solved load columns.
    fn settle_contacts(
        &mut self,
        structure: &Structure,
        state: &mut State,
        sources: &[Load],
        spin: Vec3,
        step: f32,
    ) -> (Vec<Failure>, usize) {
        let mut columns = 0;
        let mut failures = Vec::new();
        loop {
            columns += self.solve();
            let contact = self.contact();
            if contact.opened.is_empty() && contact.slips.is_empty() {
                break;
            }
            for failure in &contact.opened {
                state.cracked[failure.joint] = true;
                state.separated[failure.joint] = true;
            }
            failures.extend(contact.opened);
            self.slipping.extend(contact.slips);
            self.graph.refresh_contacts(state, &self.slipping);
            failures.extend(self.refactor(structure, state));
            self.loads = self.loads_of(sources, spin, step);
        }
        (failures, columns)
    }

    /// One pass of a landing on `state`'s moving group, under the forces `sources` press into it
    /// (no blow, no spin: a landing's patch is already a force). The standing law's two levels:
    /// the part graph settles its contacts and judges its interfaces, and each part's own
    /// [`Kernel`], the design's while the part is intact, judges the joints inside it under what
    /// its interfaces hand it. Partings cost no fracture work, so what opens at either contact
    /// stage is committed to `state`; what cracks is returned for the landing's energy to pay.
    pub(crate) fn landing(
        design: &[Kernel],
        structure: &Structure,
        state: &mut State,
        sources: &[Load],
    ) -> LandingPass {
        let mut part_law = Self::default();
        let mut parted = part_law.rebuild(structure, state);
        part_law.loads = part_law.loads_of(sources, Vec3::ZERO, 1.0);
        parted.extend(
            part_law
                .settle_contacts(structure, state, sources, Vec3::ZERO, 1.0)
                .0,
        );
        let (mut failures, separated) = part_law.bonds(structure);
        let mut pass = LandingPass {
            parted: parted.iter().map(|failure| failure.joint).collect(),
            separated: separated.into_iter().collect(),
            ..LandingPass::default()
        };
        let steady = &part_law.answer[..part_law.graph.parts.len()];
        let loads = part_law.chunk_loads(structure, steady, sources);
        let field: &State = state;
        let parts: Vec<&Part> = part_law
            .graph
            .parts
            .iter()
            .filter(|part| part.chunks.len() > 1)
            .collect();
        // A part's kernel reads only its own chunks: the parts solve apart, in worker-sized
        // batches, and their verdicts commit in part order. A pass builds each part's kernel
        // once: no stiffness cache outlives it.
        let recorder = FACTOR_RECORDER.with(|slot| slot.borrow().clone());
        let cold = StiffnessCache::default();
        let holds = parts.par_splat_map(
            ComputeTaskPool::get_or_init(TaskPool::default),
            None,
            |_, parts| {
                parts
                    .iter()
                    .map(|part| {
                        let design = design
                            .get(part.element)
                            .expect("a moving group's elements are its design's");
                        let changed;
                        let (kernel, factored) = if design.current(structure, field, &part.chunks) {
                            (design, 0)
                        } else {
                            changed = record_factors(recorder.as_ref(), || {
                                Kernel::of(structure, field, &part.chunks, &cold).0
                            });
                            (&changed, changed.factor.ops)
                        };
                        let on_part: Vec<_> = part.chunks.iter().map(|&c| loads[c]).collect();
                        (factored, kernel.hold(structure, &on_part))
                    })
                    .collect::<Vec<_>>()
            },
        );
        pass.work = part_law.work;
        for (factored, hold) in holds.into_iter().flatten() {
            pass.work += factored + hold.work;
            failures.extend(hold.failures);
            pass.separated.extend(hold.separated);
        }
        pass.failures = failures;
        pass
    }

    /// Holes: each unburied part beside a chunk in `removed` is solved at chunk scale ([`Kernel`],
    /// factored again for its remaining chunks) for gravity, the presses of `sources` on its
    /// chunks and the sustained forces its other interfaces hand it, friction included. Its joints
    /// that cannot hold crack or separate, and it is solved again on what is left until it holds;
    /// each pass changes a joint for good, so it ends. The part law judges the pieces from the
    /// next tick.
    fn holes(
        &mut self,
        structure: &Structure,
        state: &mut State,
        removed: &[usize],
        sources: &[Load],
    ) -> Vec<Failure> {
        let mut beside = std::collections::BTreeSet::new();
        for &r in removed {
            beside.extend(
                state.topology.neighbours[r]
                    .iter()
                    .filter_map(|&(b, _)| self.graph.part[b]),
            ); // A neighbour outside this owner or fallen has no part.
        }
        // A part holds no buried chunk, so each joint is an edge of one part's kernel at most: the
        // parts are solved apart, in parallel, reading the owner's chunk-scale stiffness cache,
        // and their verdicts and computed stiffnesses commit in part order.
        let steady = &self.answer[..self.graph.parts.len()];
        let chunk_loads = self.chunk_loads(structure, steady, sources);
        let parts: Vec<(Vec<usize>, Vec<Wrench>)> = beside
            .into_iter()
            .filter(|&p| !self.graph.parts[p].node.fixed) // The soil holds buried matter.
            .map(|p| {
                let chunks = self.graph.parts[p].chunks.clone();
                let loads = chunks.iter().map(|&c| chunk_loads[c]).collect();
                (chunks, loads)
            })
            .collect();
        let pool = ComputeTaskPool::get_or_init(TaskPool::default);
        let mut failures = vec![Vec::new(); parts.len()];
        let mut open: Vec<usize> = (0..parts.len()).collect();
        let recorder = FACTOR_RECORDER.with(|slot| slot.borrow().clone());
        while !open.is_empty() {
            let (field, cache): (&State, _) = (state, &self.hole_stiffness);
            let holds = open.par_chunk_map(pool, 1, |_, part| {
                let (chunks, loads) = &parts[part[0]];
                let (kernel, assembled) = record_factors(recorder.as_ref(), || {
                    Kernel::of(structure, field, chunks, cache)
                });
                let hold = kernel.hold(structure, loads);
                (kernel.factor.ops, hold, assembled)
            });
            let mut still = Vec::new();
            let mut assembled = Vec::new();
            for (&part, (ops, hold, kernel)) in open.iter().zip(holds) {
                assembled.push(kernel);
                self.work += ops + hold.work;
                if hold.failures.is_empty() {
                    continue; // It holds.
                }
                for failure in &hold.failures {
                    state.cracked[failure.joint] = true;
                }
                for &j in &hold.separated {
                    state.separated[j] = true;
                }
                failures[part].extend(hold.failures);
                still.push(part);
            }
            self.hole_stiffness.keep(assembled, structure, state);
            open = still;
        }
        failures.concat()
    }

    /// Per structure chunk: the presses of `sources` on it, and the forces its part's interfaces
    /// hand it in `field` ([`Graph::interface_loads`]), about its centroid.
    fn chunk_loads(
        &self,
        structure: &Structure,
        field: &[Wrench],
        sources: &[Load],
    ) -> Vec<Wrench> {
        let mut loads = self.graph.interface_loads(structure, field, |_, _, _| {});
        for source in sources {
            let arm = source.at.as_dvec3() - structure.chunks[source.chunk].centroid.as_dvec3();
            loads[source.chunk].add(Wrench::at(source.press.as_dvec3(), arm), 1.0);
        }
        loads
    }

    /// Every bonded interface's verdict on the settled field: its cracks, and the joints that
    /// separate. A failed bond whose interface the field pulls apart separates in the same tick.
    fn bonds(&self, structure: &Structure) -> (Vec<Failure>, Vec<usize>) {
        let n = self.graph.parts.len();
        let (steady, total) = self.answer.split_at(n);
        let (mut failures, mut separated) = (Vec::new(), Vec::new());
        for interface in &self.graph.interfaces {
            let (cracks, field) = self.bonded_verdict(structure, interface, steady, total);
            if cracks.is_empty() {
                continue; // Every bond holds.
            }
            let all: Vec<_> = interface
                .bonded
                .iter()
                .chain(&interface.push)
                .copied()
                .collect();
            if self.face(interface, &all, field).compression < -IDLE * self.scale.0 {
                separated.extend(all.iter().map(|&e| self.graph.joints[e]));
                failures.extend(interface.push.iter().map(|&e| Failure {
                    joint: self.graph.joints[e],
                    cause: Cause::LiftForce,
                    demand: 0.0,
                    capacity: 0.0,
                    work: 0.0,
                    paid: false,
                }));
            }
            failures.extend(cracks);
        }
        (failures, separated)
    }
    /// The interface's bonded joints crack together once one fails, every plane its seam is read
    /// on ([`super::Joint::planes`]) over its strength: in a sustained field (gravity and presses),
    /// over its tensile strength or its cohesion plus friction on its compression; or in the total
    /// field, while the pulse adds in each mode at least the work of every plane cracking by it,
    /// `Σ G A`. A plane cracks by the interface's mode, the first a failed joint's planes are over
    /// in (ASSUMED: the interface opens or slides as one), save a grained seam's shadow, which
    /// cracks by the first mode its own traction is over in ([`super::Grained`]). A
    /// force-controlled driver pays its own separation work. Returns the cracks and the field that
    /// decided them.
    fn bonded_verdict<'a>(
        &self,
        structure: &Structure,
        interface: &Interface,
        steady: &'a [Wrench],
        total: &'a [Wrench],
    ) -> (Vec<Failure>, &'a [Wrench]) {
        type Readings = smallvec::SmallVec<[Reading; 2]>;
        let nodes = &self.graph.nodes;
        struct Row {
            joint: usize,
            sustained: Readings,
            pulse: Readings,
        }
        let mut rows = Vec::new();
        let mut added = [0.0; 2];
        for &e in &interface.bonded {
            let edge = &self.graph.edges[e];
            let joint = &structure.joints[self.graph.joints[e]];
            let planes = joint.planes(edge.normal);
            let friction = super::bondsolve::pair_friction(structure, joint);
            let read = |field: &[Wrench]| -> Readings {
                let carried = edge.resultant(nodes, field);
                (planes.iter())
                    .map(|plane| edge.reading(plane, carried, friction))
                    .collect()
            };
            let (opening, sliding) = edge.energy(nodes, total);
            let (held_opening, held_sliding) = edge.energy(nodes, steady);
            added[0] += opening - held_opening;
            added[1] += sliding - held_sliding;
            rows.push(Row {
                joint: self.graph.joints[e],
                sustained: read(steady),
                pulse: read(total),
            });
        }
        // A joint fails when every plane is over, and fails in each mode some plane is over in.
        let fails_in = |readings: &Readings, mode: usize| {
            readings.iter().all(|r| r.over().is_some())
                && readings.iter().any(|r| r.modes[mode].0 > r.modes[mode].1)
        };
        // Each plane's crack mode: the interface's `mode`, or a shadow's first that it is over in.
        let modes = |readings: &Readings, mode: usize| -> smallvec::SmallVec<[usize; 2]> {
            (readings.iter())
                .map(|r| match readings.len() {
                    1 => mode,
                    _ => r.over().unwrap_or(mode),
                })
                .collect()
        };
        let paid_for = |mode: usize| {
            let (mut cracked, mut cost) = ([false; 2], [0.0; 2]);
            for r in &rows {
                for (reading, m) in r.pulse.iter().zip(modes(&r.pulse, mode)) {
                    cracked[m] = true;
                    cost[m] += reading.work[m];
                }
            }
            (0..2).all(|m| !cracked[m] || added[m] >= cost[m])
        };
        let verdict = (0..2)
            .find(|&mode| rows.iter().any(|r| fails_in(&r.sustained, mode)))
            .map(|mode| (mode, false))
            .or_else(|| {
                (0..2)
                    .find(|&mode| rows.iter().any(|r| fails_in(&r.pulse, mode)) && paid_for(mode))
                    .map(|mode| (mode, true))
            });
        let Some((mode, paid)) = verdict else {
            return (Vec::new(), steady); // Every bonded joint holds.
        };
        let cracks = rows
            .iter()
            .map(|r| {
                let readings = if paid { &r.pulse } else { &r.sustained };
                let crack = Crack::of(readings.iter().zip(modes(readings, mode)));
                Failure {
                    joint: r.joint,
                    cause: [Cause::Tension, Cause::Shear][crack.mode],
                    demand: crack.demand as f32,
                    capacity: crack.capacity as f32,
                    work: crack.work as f32,
                    paid,
                }
            })
            .collect();
        (cracks, if paid { total } else { steady })
    }

    /// The resultant `edges` of `interface` carry in `field`, read from the interface's `a` side
    /// as one face (ASSUMED for a face of several joints): their area-weighted normal, and the
    /// hull of their corners projected on it.
    fn face(&self, interface: &Interface, edges: &[usize], field: &[Wrench]) -> Face {
        let nodes = &self.graph.nodes;
        let area: f64 = edges.iter().map(|&e| self.graph.edges[e].area).sum();
        let centre = edges
            .iter()
            .map(|&e| self.graph.edges[e].centre * self.graph.edges[e].area)
            .sum::<DVec3>()
            / area;
        let (mut normal, mut force, mut moment) = (DVec3::ZERO, DVec3::ZERO, DVec3::ZERO);
        for &e in edges {
            let edge = &self.graph.edges[e];
            // A carried wrench and its normal flip with the side they are read from.
            let sign = if edge.a == interface.a { 1.0 } else { -1.0 };
            let carried = edge.resultant(nodes, field);
            normal += edge.normal * (sign * edge.area);
            force += carried.linear * sign;
            moment += carried.angular * sign + (edge.centre - centre).cross(carried.linear * sign);
        }
        let normal = normal.normalize();
        let compression = -force.dot(normal);
        Face {
            centre,
            normal,
            compression,
            shear: force + normal * compression,
            bend: moment - normal * moment.dot(normal),
            twist: moment.dot(normal),
            corners: edges
                .iter()
                .flat_map(|&e| self.graph.edges[e].corners())
                .map(|p| p - centre)
                .collect(),
        }
    }

    /// Every push-only face's contact verdict on the solved total field, whatever bonds share its
    /// interface: a rest bears on its own and never borrows a bond's tension. A face is an
    /// interface's push-only joints whose normals, read from its `a` side, lean the same way as
    /// the face's first joint (a positive dot; ASSUMED), so a part wedged between two faces of
    /// another is judged on each.
    fn contact(&self) -> Contact {
        let total = &self.answer[self.graph.parts.len()..];
        let edges = &self.graph.edges;
        let mut contact = Contact::default();
        for interface in &self.graph.interfaces {
            let toward_a =
                |e: usize| edges[e].normal * if edges[e].a == interface.a { 1.0 } else { -1.0 };
            let mut faces: Vec<Vec<usize>> = Vec::new();
            for &e in &interface.push {
                match faces
                    .iter_mut()
                    .find(|face| toward_a(face[0]).dot(toward_a(e)) > 0.0)
                {
                    Some(face) => face.push(e),
                    None => faces.push(vec![e]),
                }
            }
            for face in &faces {
                self.face_verdict(interface, face, total, &mut contact);
            }
        }
        contact
    }

    /// One face bears as a whole (ASSUMED): it opens when its resultant pulls (lift) or its
    /// pressure centre leaves the hull of its corners (tip). Coulomb friction bounds its whole
    /// friction wrench, about its pressure centre `p`: each patch `i` presses with `Nᵢ` (its own
    /// normal force) at friction `μᵢ`, so the face holds a sliding force up to `F = Σ μᵢ Nᵢ`
    /// and a twist up to `T = Σ μᵢ Nᵢ ρᵢ`, where `ρᵢ² = Qᵢ + |cᵢ − p|²` is the patch's polar
    /// radius of gyration (`Qᵢ`, from its geometry) moved to `p` (DERIVED for uniform pressure as
    /// the root-mean-square reach, which bounds the mean reach by Cauchy–Schwarz). It slips past
    /// the elliptic limit `(f / F)² + (τ / T)² = 1` (ASSUMED: the elliptic approximation of the
    /// limit surface), `f` its sliding and `τ` its twisting demand. A slip keeps the direction
    /// `(cos φ t, sin φ s)` the demand had at its start, `tan φ = (τ / T) / (f / F)`. A face
    /// carrying less than [`IDLE`] is left.
    fn face_verdict(
        &self,
        interface: &Interface,
        joints: &[usize],
        total: &[Wrench],
        contact: &mut Contact,
    ) {
        let edges = &self.graph.edges;
        let face = self.face(interface, joints, total);
        let (idle, idle_moment) = (IDLE * self.scale.0, IDLE * self.scale.1);
        let sign = |e: usize| if edges[e].a == interface.a { 1.0 } else { -1.0 };
        let (cause, offset) = if face.compression < -idle {
            (Some(Cause::LiftForce), DVec3::ZERO)
        } else if face.compression <= idle {
            // No compression holds it: a bending moment it carries tips it.
            let cause = (face.bend.length() > idle_moment).then_some(Cause::Tip);
            (cause, DVec3::ZERO)
        } else {
            // DERIVED: a normal force N at offset r about the centre has the in-plane moment
            // r × (−N n), so r = (M⊥ × n) / N.
            let offset = face.bend.cross(face.normal) / face.compression;
            let cause = (!inside(&face.corners, face.normal, offset)).then_some(Cause::Tip);
            (cause, offset)
        };
        if let Some(cause) = cause {
            contact.opened.extend(joints.iter().map(|&e| Failure {
                joint: self.graph.joints[e],
                cause,
                demand: 0.0,
                capacity: 0.0,
                work: 0.0,
                paid: false,
            }));
            return;
        }
        let under_way = joints.iter().find_map(|&e| {
            let slip = self.slipping.get(&self.graph.joints[e])?;
            Some((slip.force * sign(e), slip.twist * sign(e)))
        });
        if let Some((force, twist)) = under_way {
            // A rest that joins a slipping face slips with it (ASSUMED: at the reach of the
            // rest it joined).
            for &e in joints {
                let joint = self.graph.joints[e];
                if !self.slipping.contains_key(&joint) {
                    contact.slips.push((
                        joint,
                        Slip {
                            force: force * sign(e),
                            twist: twist * sign(e),
                        },
                    ));
                }
            }
            return;
        }
        let pressure = face.centre + offset;
        let flat = |r: DVec3| r - face.normal * r.dot(face.normal);
        let mut reach = Vec::with_capacity(joints.len());
        let (mut sliding, mut twisting) = (0.0, 0.0);
        for &e in joints {
            let edge = &edges[e];
            let pressing = -edge
                .resultant(&self.graph.nodes, total)
                .linear
                .dot(edge.normal);
            let rho = (edge.patch.polar + flat(edge.centre - pressure).length_squared()).sqrt();
            let held = edge.push.expect("a push edge states its friction") * pressing.max(0.0);
            sliding += held;
            twisting += held * rho;
            reach.push(rho);
        }
        let f = face.shear.length();
        // The twist about the pressure centre: the face's own, less its shear's moment there.
        let tau = face.twist - flat(offset).cross(face.shear).dot(face.normal);
        let lever = if sliding > idle {
            twisting / sliding
        } else {
            reach.iter().sum::<f64>() / reach.len() as f64
        };
        let holds = if sliding > idle {
            (f / sliding).powi(2) + (tau / twisting).powi(2) <= 1.0
        } else {
            f <= idle && tau.abs() <= idle_moment
        };
        if holds {
            return; // Friction holds it.
        }
        let demand = DVec3::new(f, tau.abs() / lever, 0.0).normalize();
        let along = if f > 0.0 { face.shear / f } else { DVec3::ZERO };
        for (&e, rho) in joints.iter().zip(reach) {
            contact.slips.push((
                self.graph.joints[e],
                Slip {
                    force: along * (demand.x * sign(e)),
                    twist: face.normal * (demand.y * tau.signum() * rho * sign(e)),
                },
            ));
        }
    }
}

/// One landing pass's verdict ([`Assessment::landing`]).
#[derive(Debug, Default)]
pub(crate) struct LandingPass {
    /// The joints that parted at no fracture work, already separated on the state.
    pub parted: Vec<usize>,
    /// What the field breaks, at either level, for the landing's energy to pay.
    pub failures: Vec<Failure>,
    /// Of those failures' joints, the ones that separate when paid.
    pub separated: std::collections::BTreeSet<usize>,
    /// Scalar operations of its factors and solves, a DERIVED count.
    pub work: u64,
}

/// One contact pass's changes.
#[derive(Default)]
struct Contact {
    /// Faces that lift or tip: their joints separate.
    opened: Vec<Failure>,
    /// Joints that start slipping.
    slips: Vec<(usize, Slip)>,
}

/// What a set of an interface's joints carries, as one face.
struct Face {
    /// Its area-weighted centre.
    centre: DVec3,
    /// Area-weighted unit normal, toward the interface's `a` part.
    normal: DVec3,
    /// N, positive pressing.
    compression: f64,
    /// The force in its plane, N, from its `a` part's side: along that part's slip.
    shear: DVec3,
    /// The moment about its centre in its plane, N·m.
    bend: DVec3,
    /// The moment about its normal through its centre, N·m.
    twist: f64,
    /// Its joints' corners, relative to its centre.
    corners: Vec<DVec3>,
}

/// Whether `point`, projected on the plane normal to `normal`, lies within the convex hull of
/// `corners` projected likewise. Fewer than three distinct corners bound no area.
fn inside(corners: &[DVec3], normal: DVec3, point: DVec3) -> bool {
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    let flat = |p: DVec3| (p.dot(u), p.dot(v));
    let mut points: Vec<(f64, f64)> = corners.iter().map(|&p| flat(p)).collect();
    points.sort_by(|a, b| a.partial_cmp(b).expect("corners are finite"));
    points.dedup();
    if points.len() < 3 {
        return false;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    // Andrew's monotone chain: a counter-clockwise hull.
    let mut hull: Vec<(f64, f64)> = Vec::new();
    for pass in [false, true] {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &(f64, f64)>> = if pass {
            Box::new(points.iter().rev())
        } else {
            Box::new(points.iter())
        };
        for &p in ordered {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    let p = flat(point);
    hull.len() >= 3
        && hull
            .iter()
            .zip(hull.iter().cycle().skip(1))
            .all(|(&a, &b)| cross(a, b, p) >= 0.0)
}
