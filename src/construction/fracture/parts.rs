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
//! bonded solve across one component's seams, element lines included, under the loads the part
//! field's attachments hand it; both levels judge a push-only face by one contact law
//! ([`Contacts`]). The construction design's "Parts decide what stands" owns the model.

use bevy::math::{DMat3, DVec3, Vec3};
use bevy::tasks::{ComputeTaskPool, ParallelSlice};
use std::collections::BTreeMap;

use super::bondsolve::{Crack, Edge, Node, Readings, Wrench, accelerating_frame, joint_edge};
use super::{ChunkGroup, ContactCause, Failure, Load, Side, State, Structure};

mod contact;
use contact::Contacts;
pub(crate) use contact::Slip;
mod kernel;
pub(crate) use kernel::{Designs, Kernel};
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
    pub chunks: Vec<usize>,
    /// Centred at its centre of mass; fixed when it holds buried matter.
    pub node: Node,
    /// kg.
    pub mass: f64,
    /// About its centre: equal-volume chunk spheres with parallel-axis terms, the geometric
    /// assessment stand-in distinct from the occupied inertia physics uses.
    pub inertia: DMat3,
}

/// The live joints between two nodes of a graph (two parts, or two chunks of a set), or from node
/// `a` to the ground (`b` is `None`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Interface {
    pub a: usize,
    pub b: Option<usize>,
    /// Indices of its intact bonded edges in its graph's edges.
    pub bonded: Vec<usize>,
    /// Indices of its push-only edges.
    pub push: Vec<usize>,
}

impl Interface {
    /// `edges` grouped by the two nodes each joins, or its node and the ground, in the order of
    /// each group's first edge.
    fn group(edges: &[Edge]) -> Vec<Self> {
        let mut interfaces: Vec<Self> = Vec::new();
        let mut by_pair = BTreeMap::new();
        for (e, edge) in edges.iter().enumerate() {
            let key = match edge.b {
                Some(b) => (edge.a.min(b), Some(edge.a.max(b))),
                None => (edge.a, None),
            };
            let i = *by_pair.entry(key).or_insert_with(|| {
                interfaces.push(Self {
                    a: key.0,
                    b: key.1,
                    ..Self::default()
                });
                interfaces.len() - 1
            });
            if edge.push.is_some() {
                interfaces[i].push.push(e);
            } else {
                interfaces[i].bonded.push(e);
            }
        }
        interfaces
    }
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
            edges.push(joint_edge(structure, j, a, b, !bonded(j)));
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
        for (edge, joint) in self.edges.iter_mut().zip(&self.joints) {
            if edge.push.is_some()
                && let Some(slip) = slipping.get(joint)
            {
                slip.slide(edge);
            } // Slips only advance; a topology rebuild supplies any new sticking edges.
        }
        self.interfaces = Interface::group(&self.edges);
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

    /// Per structure chunk: the forces its attachments to other components' unburied chunks hand
    /// it in `field`, about its centroid. Ground and buried ends are kernel anchors, and a seam is
    /// an edge of its set's kernel ([`Kernel::sets`]): neither is a load. `visit` sees every
    /// edge's joint and carried wrench.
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
            if structure.component(joint.a) == structure.component(far) {
                continue; // A seam: its set's kernel carries it.
            }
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
/// contact active set, so a press is never counted again as the preload its own cut reads. Its
/// attachments and anchors read the part field, and each set's seams that set's kernel under them
/// ([`Kernel::sets`]). That field is the structure law's last, and the state can run one stage
/// ahead of it (the law commits one stage per tick): a joint that cracked or opened since reads
/// the field at its current strength, and matter that left since carries no load inside its set
/// but still loads the attachments below it. Until an instance's first law stage commits its
/// design's at-rest verdict, the field is that verdict's, a stage ahead of the state. Cached until
/// the field or the state's topology changes.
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

/// One set's gravity preloads on its seams, N, solved apart from the others.
#[derive(Default)]
struct SetPreload {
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
            // A set's kernel reads its own joints and writes only its seams: the sets solve in
            // parallel, one task a set ([`Kernel::sets`]), reading the stiffness cache, and their
            // preloads and computed stiffnesses commit in set order.
            let sets = Kernel::sets(structure, state);
            let recorder = FACTOR_RECORDER.with(|slot| slot.borrow().clone());
            let cache = &self.stiffness;
            let solved = sets.par_chunk_map(ComputeTaskPool::get(), 1, |_, set| {
                let chunks = &set[0];
                let mut solved = SetPreload::default();
                let loads: Vec<_> = chunks.iter().map(|&c| boundary[c]).collect();
                let built;
                let kernel = match equilibrium.designs.current(structure, state, chunks) {
                    Some(design) => {
                        #[cfg(test)]
                        {
                            solved.visits += design.edge_count();
                        }
                        design
                    }
                    None => {
                        (built, solved.assembled) = record_factors(recorder.as_ref(), || {
                            Kernel::of(structure, state, chunks, cache)
                        });
                        #[cfg(test)]
                        {
                            solved.built = true;
                            solved.visits += built.joint_visits;
                        }
                        &built
                    }
                };
                // Only the settled field is read: the kernel's failures are the law's to
                // commit at its next stage.
                let hold = record_factors(recorder.as_ref(), || kernel.hold(structure, &loads));
                // An anchor is the part field's; a seam inside the set is the kernel's.
                let seam = |j: usize| {
                    let joint = &structure.joints[j];
                    matches!(joint.b, Side::Chunk(b)
                        if !structure.buried(joint.a) && !structure.buried(b))
                };
                // A joint the settle parted (a face that opened, a mechanism's) carries
                // none; a bond that cracks pulled still bears, its share written after.
                solved.normal.extend(
                    (hold.separated.iter())
                        .filter(|&&j| seam(j))
                        .map(|&j| (j, 0.0)),
                );
                for (j, carried) in hold.carried {
                    if seam(j) {
                        let normal =
                            super::bondsolve::joint_normal(structure, &structure.joints[j]);
                        solved.normal.push((j, carried.linear.dot(normal)));
                    }
                }
                solved
            });
            let mut assembled = Vec::new();
            for set in solved {
                #[cfg(test)]
                {
                    self.work.kernel_visits += set.visits;
                    if set.built {
                        self.work.builds += 1;
                    } else {
                        self.work.reused += 1;
                    }
                }
                for (j, preload) in set.normal {
                    normal[j] = preload;
                }
                assembled.push(set.assembled);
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
    /// Its [`contact::scale`].
    scale: (f64, f64),
    topology_changed: bool,
    initialized: bool,
    impulsive: bool,
    /// Gravity overloads compiled at load await the first authoritative failure stage.
    initial_verdict: Vec<Failure>,
    /// Every push-only joint sliding at Coulomb friction. It slips until its face lifts or tips,
    /// or its part is released.
    pub(crate) slipping: BTreeMap<usize, Slip>,
    /// An instance sited on uneven ground factors its own at every spawn, Battle boundaries
    /// included.
    pub(crate) designs: Designs,
    /// Chunks removed since the last hole solve: their neighbours' sets await it.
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
        assessment.designs = Designs::of(structure, &pristine);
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
                        lost.push(Failure::contact(j, ContactCause::Slide));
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
        self.scale =
            contact::scale((self.graph.parts.iter()).map(|p| (p.mass, p.node.centre, p.inertia)));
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
            let contact = self
                .contacts()
                .verdict(&self.answer[self.graph.parts.len()..]);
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

    /// One pass of a landing on `state`'s moving group, under the forces `presses` hold on it and
    /// its blows' peaks `knocks` (no blow, no spin: both are already forces). `fragments` are its
    /// connected fragments, each with the strain energy (J) the landing can still store in it.
    ///
    /// First the knocks: alone on the group as the pass finds it, they store `U₁` in a fragment's
    /// joints. A blow stores no more than it delivers, `E_b`, and strain goes as the square of the
    /// force, so the fragment takes its knocks at `λ = min(1, √(E_b / U₁))` ([`share_held`]). The
    /// presses are held, not struck, and stay whole.
    ///
    /// Then the standing law's two levels, on the presses and the shared knocks:
    /// the part graph settles its contacts and judges its interfaces, and each set's
    /// [`Kernel`] ([`Kernel::sets`]), its design's while it is as built, judges its seams under
    /// what its attachments hand it. Partings cost no fracture work, so what opens at either
    /// contact stage is committed to `state`; what cracks is returned for the landing's energy to
    /// pay.
    pub(crate) fn landing(
        designs: &Designs,
        structure: &Structure,
        state: &mut State,
        presses: &[Load],
        knocks: &[Load],
        fragments: &[(ChunkGroup, f64)],
    ) -> LandingPass {
        let mut part_law = Self::default();
        let mut parted = part_law.rebuild(structure, state);
        let recorder = FACTOR_RECORDER.with(|slot| slot.borrow().clone());
        // A set's kernel reads only its own chunks: the sets solve apart, one task a set
        // ([`Kernel::sets`]), and commit in set order. No stiffness cache outlives the pass.
        let pool = ComputeTaskPool::get();
        let cold = StiffnessCache::default();

        let loads = part_law.loads_of(knocks, Vec3::ZERO, 1.0);
        let n = part_law.graph.parts.len();
        let field = if part_law.factor.unknowns() == 0 {
            vec![Wrench::default(); n] // One rigid part: no attachment to strain.
        } else {
            part_law.work += part_law.factor.solve_ops();
            part_law.factor.solve(&loads[..n])
        };
        let mut fragment_of = vec![None; structure.chunks.len()];
        for (f, (chunks, _)) in fragments.iter().enumerate() {
            for &c in chunks {
                fragment_of[c] = Some(f);
            }
        }
        let fragment =
            |c: usize| fragment_of[c].expect("a landing's fragments partition its group's chunks");
        let mut strain = vec![0.0; fragments.len()];
        for (edge, &j) in part_law.graph.edges.iter().zip(&part_law.graph.joints) {
            let joint = &structure.joints[j];
            if let Side::Chunk(far) = joint.b
                && structure.component(joint.a) == structure.component(far)
            {
                continue; // A seam: its set's kernel stores its strain.
            }
            let (opening, sliding) = edge.energy(&part_law.graph.nodes, &field);
            strain[fragment(joint.a)] += opening + sliding;
        }
        let on_chunks = part_law.chunk_loads(structure, &field, knocks);
        let found: &State = state;
        let sets = Self::jointed_sets(structure, found);
        let struck = sets.par_chunk_map(pool, 1, |_, set| {
            let chunks = &set[0];
            let on_set: Vec<_> = chunks.iter().map(|&c| on_chunks[c]).collect();
            let design = designs.current(structure, found, chunks);
            let built = design.is_none().then(|| {
                record_factors(recorder.as_ref(), || {
                    Kernel::of(structure, found, chunks, &cold).0
                })
            });
            let kernel = (design.or(built.as_ref())).expect("a set is its design's or built here");
            let ops = built.as_ref().map_or(0, |kernel| kernel.factor.ops);
            (
                kernel.strain(&on_set),
                ops + kernel.factor.solve_ops(),
                built,
            )
        });
        let mut work = 0;
        let mut kernels = Vec::new();
        for (set, (stored, ops, built)) in sets.iter().zip(struck) {
            strain[fragment(set[0])] += stored;
            work += ops;
            kernels.extend(built);
        }
        let built = Designs::built(kernels);
        let shares: Vec<f64> = (fragments.iter().zip(&strain))
            .map(|(&(_, delivered), &stored)| share_held(delivered, stored))
            .collect();
        let sources: Vec<Load> = (presses.iter().copied())
            .chain(knocks.iter().map(|knock| Load {
                press: (knock.press.as_dvec3() * shares[fragment(knock.chunk)]).as_vec3(),
                ..*knock
            }))
            .collect();

        part_law.loads = part_law.loads_of(&sources, Vec3::ZERO, 1.0);
        parted.extend(
            part_law
                .settle_contacts(structure, state, &sources, Vec3::ZERO, 1.0)
                .0,
        );
        let (mut failures, separated) = part_law.bonds(structure);
        let mut pass = LandingPass {
            parted: parted.iter().map(|failure| failure.joint).collect(),
            separated: separated.into_iter().collect(),
            #[cfg(test)]
            held: (fragments.iter().zip(&strain).zip(&shares))
                .map(|((&(_, delivered), &stored), &share)| Held {
                    delivered,
                    stored,
                    share,
                })
                .collect(),
            ..LandingPass::default()
        };
        let steady = &part_law.answer[..n];
        let loads = part_law.chunk_loads(structure, steady, &sources);
        let field: &State = state;
        let holds = Self::jointed_sets(structure, field).par_chunk_map(pool, 1, |_, set| {
            let chunks = &set[0];
            // A set the part law's settling opened is no longer the one built for the knocks.
            let kept = (designs.current(structure, field, chunks))
                .or_else(|| built.current(structure, field, chunks));
            let fresh;
            let (kernel, factored) = match kept {
                Some(kernel) => (kernel, 0),
                None => {
                    fresh = record_factors(recorder.as_ref(), || {
                        Kernel::of(structure, field, chunks, &cold).0
                    });
                    (&fresh, fresh.factor.ops)
                }
            };
            let on_set: Vec<_> = chunks.iter().map(|&c| loads[c]).collect();
            let hold = record_factors(recorder.as_ref(), || kernel.hold(structure, &on_set));
            (factored, hold)
        });
        pass.work = work + part_law.work;
        // A seam between two elements is a part interface too: where both levels break it, it
        // breaks once, by the part law's verdict.
        let judged: std::collections::BTreeSet<usize> = failures.iter().map(|f| f.joint).collect();
        let unjudged = |j: &usize| !judged.contains(j);
        for (factored, hold) in holds {
            pass.work += factored + hold.work;
            failures.extend(hold.failures.into_iter().filter(|f| unjudged(&f.joint)));
            pass.separated
                .extend(hold.separated.into_iter().filter(unjudged));
        }
        pass.failures = failures;
        pass
    }

    /// A moving group's sets with a joint to judge ([`Kernel::sets`]): a lone chunk's has no edge,
    /// since a moving group holds no anchor (`Live::group`).
    fn jointed_sets(structure: &Structure, state: &State) -> Vec<Vec<usize>> {
        (Kernel::sets(structure, state).into_iter())
            .filter(|set| set.len() > 1)
            .collect()
    }

    /// Holes: each set beside a chunk in `removed` ([`Kernel::sets`]) is solved at chunk scale
    /// (its design's [`Kernel`] while it is as built, else factored for what remains)
    /// for gravity, the presses of `sources` on its chunks and the sustained forces its
    /// attachments hand it, friction included. Its joints that cannot hold crack or separate, and
    /// it is solved again on what is left until it holds; each pass changes a joint for good, so
    /// it ends. The part law judges the pieces from the next tick.
    fn holes(
        &mut self,
        structure: &Structure,
        state: &mut State,
        removed: &[usize],
        sources: &[Load],
    ) -> Vec<Failure> {
        let sets = Kernel::sets(structure, state);
        let mut set_of = vec![None; structure.chunks.len()];
        for (s, set) in sets.iter().enumerate() {
            for &c in set {
                set_of[c] = Some(s);
            }
        }
        let mut beside = std::collections::BTreeSet::new();
        for &r in removed {
            beside.extend(
                state.topology.neighbours[r]
                    .iter()
                    .filter_map(|&(b, _)| set_of[b]),
            ); // A neighbour outside this owner, fallen or buried is in no set.
        }
        // The sets solve apart, in parallel, one task a set ([`Kernel::sets`]), reading the
        // owner's chunk-scale stiffness cache, and their verdicts and computed stiffnesses commit
        // in set order.
        let steady = &self.answer[..self.graph.parts.len()];
        let chunk_loads = self.chunk_loads(structure, steady, sources);
        let asked: Vec<(&[usize], Vec<Wrench>)> = beside
            .into_iter()
            .map(|s| {
                let chunks = &sets[s][..];
                (chunks, chunks.iter().map(|&c| chunk_loads[c]).collect())
            })
            .collect();
        let pool = ComputeTaskPool::get();
        let mut failures = vec![Vec::new(); asked.len()];
        let mut open: Vec<usize> = (0..asked.len()).collect();
        let recorder = FACTOR_RECORDER.with(|slot| slot.borrow().clone());
        while !open.is_empty() {
            let (field, cache): (&State, _) = (state, &self.hole_stiffness);
            let designs = &self.designs;
            let holds = open.par_chunk_map(pool, 1, |_, set| {
                let (chunks, loads) = &asked[set[0]];
                let (built, assembled);
                let (kernel, ops) = match designs.current(structure, field, chunks) {
                    Some(design) => {
                        assembled = Assembled::default();
                        (design, 0)
                    }
                    None => {
                        (built, assembled) = record_factors(recorder.as_ref(), || {
                            Kernel::of(structure, field, chunks, cache)
                        });
                        (&built, built.factor.ops)
                    }
                };
                let hold = record_factors(recorder.as_ref(), || kernel.hold(structure, loads));
                (ops, hold, assembled)
            });
            let mut still = Vec::new();
            let mut assembled = Vec::new();
            for (&set, (ops, hold, kernel)) in open.iter().zip(holds) {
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
                failures[set].extend(hold.failures);
                still.push(set);
            }
            self.hole_stiffness.keep(assembled, structure, state);
            open = still;
        }
        failures.concat()
    }

    /// Per structure chunk: the presses of `sources` on it, and the forces its attachments hand
    /// it in `field` ([`Graph::interface_loads`]), about its centroid.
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
            if self.contacts().face(interface, &all, field).compression < -IDLE * self.scale.0 {
                separated.extend(all.iter().map(|&e| self.graph.joints[e]));
                failures.extend(
                    (interface.push.iter())
                        .map(|&e| Failure::contact(self.graph.joints[e], ContactCause::LiftForce)),
                );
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
            let read =
                |field: &[Wrench]| edge.readings(structure, joint, edge.resultant(nodes, field));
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
            readings.iter().all(|r| r.over().is_some()) && readings.iter().any(|r| r.over_in(mode))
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
                Failure::crack(r.joint, crack, paid)
            })
            .collect();
        (cracks, if paid { total } else { steady })
    }

    /// Its part graph's push-only faces, for the contact law.
    fn contacts(&self) -> Contacts<'_> {
        Contacts {
            nodes: &self.graph.nodes,
            edges: &self.graph.edges,
            joints: &self.graph.joints,
            interfaces: &self.graph.interfaces,
            slipping: &self.slipping,
            scale: self.scale,
        }
    }
}

/// The share of its knocks a fragment holds: strain energy is quadratic in the force, so knocks
/// that would store `stored` J store the `delivered` J they brought at its root (DERIVED). A
/// fragment that stores less than that, a stiff one or a slow push, takes them whole.
fn share_held(delivered: f64, stored: f64) -> f64 {
    if stored <= delivered {
        1.0
    } else {
        (delivered / stored).sqrt()
    }
}

/// One fragment's knocks in a landing pass ([`Assessment::landing`]).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Held {
    /// `E_b`, the strain energy the blow can store in it, J.
    pub delivered: f64,
    /// `U₁`, what its knocks alone would store, J.
    pub stored: f64,
    /// `λ`.
    pub share: f64,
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
    /// Per fragment: its knocks.
    #[cfg(test)]
    pub held: Vec<Held>,
    /// Scalar operations of its factors and solves, a DERIVED count.
    pub work: u64,
}
