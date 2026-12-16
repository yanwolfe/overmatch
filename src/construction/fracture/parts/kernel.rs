//! The chunk-scale bonded solve across one set's seams, in the game's environment destruction
//! model (game state only). The construction design's "Inside a standing component" owns the
//! model.
//!
//! [`Kernel::sets`] names the sets, [`Kernel::of`] factors one, [`Designs`] holds a design's as
//! built, and [`Kernel::hold`] is the one event entry. A heavily cracked set can be a mechanism,
//! its stiffness leaving some chunks' motion free within the factor's resolution: the joints that
//! motion moves part (`Slide`), and the rest is factored again.

use bevy::math::{DMat3, DVec3};
use bevy::tasks::{ComputeTaskPool, ParallelSlice, TaskPool};

use super::super::bondsolve::{Crack, Edge, Node, Reading, Wrench, accelerating_frame, joint_edge};
use super::super::{Cause, ContactCause, Failure, Side, State, Structure};
use super::stiffness::{Assembled, StiffnessCache};
use super::{Factor, IDLE, find};

/// One set's chunk graph and its factor.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kernel {
    /// Per node: its chunk.
    pub chunks: Vec<usize>,
    nodes: Vec<Node>,
    masses: Vec<f64>,
    inertia: Vec<DMat3>,
    edges: Vec<Edge>,
    /// Per edge: its joint.
    joints: Vec<usize>,
    /// Unanchored node sets, each gauged at its first node.
    free: Vec<Vec<usize>>,
    /// The joints a mechanism's free motion moved, ascending: they part, the rest is factored
    /// without them, and every event reports them parted ([`Self::hold`]).
    loose: Vec<usize>,
    pub(crate) factor: Factor,
    #[cfg(test)]
    pub(super) joint_visits: usize,
}

/// One event's verdict at chunk scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hold {
    /// Bonds past their strength crack (`Tension`, `Shear`); push-only joints the field pulls
    /// apart separate (`LiftForce`), and so does a bond that cracks while pulled; a loose chunk's
    /// joints separate (`Slide`).
    pub failures: Vec<Failure>,
    /// The joints that separate.
    pub separated: Vec<usize>,
    /// Per edge joint: the wrench it carries from its chunk `a`'s side, about its centre.
    pub carried: Vec<(usize, Wrench)>,
    /// Scalar operations of its solve, a DERIVED count.
    pub work: u64,
}

/// The kernels of a structure's sets as built ([`Kernel::sets`] of its pristine state), one a
/// set, ordered by first chunk: factored at load and shared by every instance that shares the
/// equilibrium ([`super::Assessment::designs`]). Empty on an owner no load assessed, a piece or a
/// fixture.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Designs(std::sync::Arc<Vec<Kernel>>);

impl Designs {
    /// Each of `structure`'s sets under `pristine`, factored apart in worker-sized batches and
    /// collected in set order. No stiffness cache outlives them.
    pub(super) fn of(structure: &Structure, pristine: &State) -> Self {
        let cold = StiffnessCache::default();
        let batches = Kernel::sets(structure, pristine).par_splat_map(
            ComputeTaskPool::get_or_init(TaskPool::default),
            None,
            |_, sets| {
                (sets.iter())
                    .map(|chunks| Kernel::of(structure, pristine, chunks, &cold).0)
                    .collect::<Vec<_>>()
            },
        );
        Self(std::sync::Arc::new(batches.into_iter().flatten().collect()))
    }

    /// The design of the set `chunks` while it still states that set under `state`
    /// ([`Kernel::current`]). A set none states, changed since load or on an owner with no
    /// design, is the caller's to factor.
    pub(super) fn current(
        &self,
        structure: &Structure,
        state: &State,
        chunks: &[usize],
    ) -> Option<&Kernel> {
        let at = (self.0)
            .binary_search_by_key(&chunks[0], |design| design.chunks[0])
            .ok()?;
        Some(&self.0[at]).filter(|design| design.current(structure, state, chunks))
    }

    #[cfg(test)]
    pub(super) fn kernels(&self) -> &[Kernel] {
        &self.0
    }
}

impl Kernel {
    /// The sets under `state`, each ascending, ordered by its first chunk: the standing, unburied
    /// chunks of one component that its seams join, bonded or cracked, never separated. A seam
    /// lies in one component and an anchor has one chunk, so each joint is one set's edge or
    /// anchor at most, and the sets solve apart. A set ends at its component's attachments, whose
    /// forces the rigid part field hands it: a `Resolution` for cost, one solve of each group's
    /// whole chunk graph costing 25–35 M operations on a collapse's impact ticks (DERIVED, the
    /// design's "Crumble on landing").
    pub(crate) fn sets(structure: &Structure, state: &State) -> Vec<Vec<usize>> {
        let count = structure.chunks.len();
        let unburied = |c: usize| !structure.buried(c);
        let mut root: Vec<usize> = (0..count).collect();
        for &j in &state.joints {
            let joint = &structure.joints[j];
            if let Side::Chunk(b) = joint.b
                && !state.separated[j]
                && state.live(joint)
                && unburied(joint.a)
                && unburied(b)
                && structure.component(joint.a) == structure.component(b)
            {
                let (x, y) = (find(&mut root, joint.a), find(&mut root, b));
                root[x.max(y)] = x.min(y);
            }
        }
        let mut slot = vec![None; count];
        let mut sets: Vec<Vec<usize>> = Vec::new();
        for &c in (state.members.iter()).filter(|&&c| state.standing(c) && unburied(c)) {
            let r = find(&mut root, c);
            let s = *slot[r].get_or_insert_with(|| {
                sets.push(Vec::new());
                sets.len() - 1
            });
            sets[s].push(c);
        }
        sets
    }

    /// The chunk graph of `chunks`, one set ([`Self::sets`]), under `state`, with the edge
    /// stiffnesses its factorizations took from `cache` or computed, for the cache's owner to keep.
    pub(crate) fn of(
        structure: &Structure,
        state: &State,
        chunks: &[usize],
        cache: &StiffnessCache,
    ) -> (Self, Assembled) {
        assert!(
            chunks.iter().all(|&c| !structure.buried(c)),
            "a set holds no buried chunk: the soil is its anchor"
        );
        super::count_factor(crate::cost::stages::Work::KernelOfCalls, 1);
        super::count_factor(
            crate::cost::stages::Work::KernelOfChunks,
            chunks.len() as u64,
        );
        let node: std::collections::HashMap<_, _> =
            chunks.iter().enumerate().map(|(i, &c)| (c, i)).collect();
        let mut nodes: Vec<Node> = chunks
            .iter()
            .map(|&c| Node {
                centre: structure.chunks[c].centroid.as_dvec3(),
                fixed: false,
            })
            .collect();
        let soil = |c: usize| structure.buried(c);
        let mut edges = Vec::new();
        let mut joints = Vec::new();
        #[cfg(test)]
        let mut joint_visits = 0;
        for &c in chunks {
            for &j in &state.topology.incident[c] {
                #[cfg(test)]
                {
                    joint_visits += 1;
                }
                let joint = &structure.joints[j];
                if joint.a != c && node.contains_key(&joint.a) {
                    continue; // An internal joint is assembled once, from its a endpoint.
                }
                if state.separated[j] || !state.live(joint) {
                    continue; // Open or gone: it carries nothing.
                }
                let push = state.cracked[j] || joint.seam().is_none();
                let far = match joint.b {
                    Side::Chunk(b) => Some(b),
                    Side::Ground => None,
                };
                let edge = match (
                    node.get(&joint.a).copied(),
                    far.map(|b| (b, node.get(&b).copied())),
                ) {
                    (Some(a), Some((_, Some(b)))) => {
                        Some(joint_edge(structure, j, a, Some(b), push))
                    }
                    (Some(a), None) => Some(joint_edge(structure, j, a, None, push)),
                    (Some(a), Some((b, None))) => {
                        soil(b).then(|| joint_edge(structure, j, a, None, push))
                    }
                    (None, Some((_, Some(b)))) if soil(joint.a) => {
                        // The soil side is the joint's `a`: the edge reads from the set's chunk.
                        let mut edge = joint_edge(structure, j, b, None, push);
                        edge.normal = -edge.normal;
                        Some(edge)
                    }
                    _ => None, // A boundary to a chunk outside the set: the caller's load.
                };
                if let Some(edge) = edge {
                    edges.push(edge);
                    joints.push(j);
                }
            }
        }
        let mut loose = Vec::new();
        let mut assembled = Assembled::default();
        let (factor, free) = loop {
            let mut anchored = vec![false; nodes.len()];
            let mut neighbours = vec![Vec::new(); nodes.len()];
            for e in &edges {
                match e.b {
                    Some(b) => {
                        neighbours[e.a].push(b);
                        neighbours[b].push(e.a);
                    }
                    None => anchored[e.a] = true,
                }
            }
            for node in &mut nodes {
                node.fixed = false; // A pass gauges its own free sets.
            }
            let mut free = Vec::new();
            let mut seen = vec![false; nodes.len()];
            for start in 0..nodes.len() {
                if seen[start] {
                    continue; // Already in a set.
                }
                seen[start] = true;
                let (mut stack, mut group, mut held) = (vec![start], Vec::new(), false);
                while let Some(n) = stack.pop() {
                    held |= anchored[n];
                    group.push(n);
                    for &m in &neighbours[n] {
                        if !seen[m] {
                            seen[m] = true;
                            stack.push(m);
                        }
                    }
                }
                if !held {
                    group.sort_unstable();
                    nodes[group[0]].fixed = true;
                    free.push(group);
                }
            }
            match Factor::new(&nodes, &edges, &joints, cache, &mut assembled) {
                Ok(factor) => break (factor, free),
                Err(failed) => {
                    let (failed, mechanisms) = *failed;
                    // Loose chunks: the joints their free motion moves part, and the rest is
                    // factored again. Each pass parts at least one joint, so it ends.
                    let mut carriers: Vec<usize> = mechanisms
                        .iter()
                        .flat_map(|m| m.carriers(&failed, &nodes, &edges))
                        .collect();
                    carriers.sort_unstable();
                    carriers.dedup();
                    for e in carriers.into_iter().rev() {
                        edges.remove(e);
                        loose.push(joints.remove(e));
                    }
                }
            }
        };
        loose.sort_unstable();
        let kernel = Self {
            masses: chunks
                .iter()
                .map(|&c| f64::from(structure.chunks[c].mass))
                .collect(),
            inertia: chunks
                .iter()
                .map(|&c| {
                    DMat3::from_diagonal(DVec3::splat(structure.chunks[c].intrinsic_inertia()))
                })
                .collect(),
            chunks: chunks.to_vec(),
            nodes,
            edges,
            joints,
            free,
            loose,
            factor,
            #[cfg(test)]
            joint_visits,
        };
        (kernel, assembled)
    }

    /// Whether this kernel still states `chunks`' stiffness under `state`: the same chunks, every
    /// joint it reads still bearing as it was factored, and none it parted for being loose.
    /// Joints only ever leave or crack, so no new edge can have appeared.
    pub(crate) fn current(&self, structure: &Structure, state: &State, chunks: &[usize]) -> bool {
        self.chunks == chunks
            && self.loose.is_empty()
            && self.edges.iter().zip(&self.joints).all(|(edge, &j)| {
                let joint = &structure.joints[j];
                !state.separated[j]
                    && state.live(joint)
                    && edge.push.is_some() == (state.cracked[j] || joint.seam().is_none())
            })
    }

    #[cfg(test)]
    pub(super) fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// One event: the field of `loads` (per node, about its chunk's centroid: the forces of the
    /// joints to chunks outside the set, contacts and presses) with each chunk's weight added on
    /// anchored sets, and every joint's verdict on it. An unanchored set's rigid acceleration is
    /// removed, so uniform gravity cancels from it. A bond cracks once every plane its seam is
    /// read on is past its tensile strength, or past its cohesion plus friction on its
    /// compression, each plane by the first it is past ([`Crack`]); a push-only joint the field
    /// pulls apart separates.
    pub(crate) fn hold(&self, structure: &Structure, loads: &[Wrench]) -> Hold {
        assert_eq!(loads.len(), self.nodes.len(), "one load per node");
        let mut loads = loads.to_vec();
        let g = f64::from(crate::physical_laws::gravity_mps2());
        let mut free = vec![false; self.nodes.len()];
        for group in &self.free {
            let nodes: Vec<_> = group.iter().map(|&n| self.nodes[n]).collect();
            let masses: Vec<_> = group.iter().map(|&n| self.masses[n]).collect();
            let own: Vec<_> = group.iter().map(|&n| self.inertia[n]).collect();
            let mut framed: Vec<_> = group.iter().map(|&n| loads[n]).collect();
            accelerating_frame(&nodes, &masses, &own, DVec3::ZERO, &mut framed);
            for (&n, load) in group.iter().zip(framed) {
                loads[n] = load;
                free[n] = true;
            }
        }
        for ((load, &mass), free) in loads.iter_mut().zip(&self.masses).zip(free) {
            if !free {
                load.linear -= DVec3::Y * (g * mass);
            } // Uniform gravity cancels from an unanchored set's internal demand.
        }
        let field = if self.factor.unknowns() == 0 {
            vec![Wrench::default(); self.nodes.len()]
        } else {
            self.factor.solve(&loads)
        };
        let idle = IDLE * g * self.masses.iter().sum::<f64>();
        let mut hold = Hold {
            work: if self.factor.unknowns() == 0 {
                0
            } else {
                self.factor.solve_ops()
            },
            // A loose chunk is a mechanism, as a part nothing holds is in the part law: it parts.
            failures: self
                .loose
                .iter()
                .map(|&joint| Failure::contact(joint, ContactCause::Slide))
                .collect(),
            separated: self.loose.clone(),
            ..Hold::default()
        };
        for (edge, &j) in self.edges.iter().zip(&self.joints) {
            let joint = &structure.joints[j];
            let carried = edge.resultant(&self.nodes, &field);
            hold.carried.push((j, carried));
            let pulled = carried.linear.dot(edge.normal);
            let failure = match joint.seam().filter(|_| edge.push.is_none()) {
                None => (pulled > idle).then(|| Failure::contact(j, ContactCause::LiftForce)),
                Some(_) => {
                    let readings = edge.readings(structure, joint, carried);
                    (readings.iter().map(Reading::over))
                        .collect::<Option<smallvec::SmallVec<[usize; 2]>>>()
                        .map(|modes| {
                            Failure::crack(j, Crack::of(readings.iter().zip(modes)), false)
                        })
                }
            };
            if let Some(failure) = failure {
                if failure.cause == Cause::LiftForce || pulled > idle {
                    hold.separated.push(j);
                }
                hold.failures.push(failure);
            }
        }
        hold
    }
}
