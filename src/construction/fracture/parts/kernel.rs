//! The chunk-scale bonded solve across one set's seams, in the game's environment destruction
//! model (game state only). The construction design's "Inside a standing component" owns the
//! model.
//!
//! [`Kernel::sets`] names the sets, [`Kernel::of`] factors one, [`Designs`] holds a design's as
//! built, and [`Kernel::hold`] is the one event entry.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use bevy::math::{DMat3, DVec3};
use bevy::tasks::{ComputeTaskPool, ParallelSlice};

use super::super::bondsolve::{Crack, Edge, Node, Reading, Wrench, accelerating_frame, joint_edge};
use super::super::{ContactCause, Failure, Side, State, Structure};
use super::contact::{self, Contacts};
use super::stiffness::{Assembled, StiffnessCache};
use super::{Factor, IDLE, Interface, find};

/// One set's chunk graph and its factor.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kernel {
    /// Per node: its chunk.
    pub chunks: Vec<usize>,
    nodes: Vec<Node>,
    masses: Vec<f64>,
    inertia: Vec<DMat3>,
    /// Its set's weight and moment scales ([`contact::scale`]).
    scale: (f64, f64),
    edges: Vec<Edge>,
    /// Per edge: its joint.
    joints: Vec<usize>,
    /// Its edges grouped by the chunks they join ([`Interface::group`]).
    interfaces: Vec<Interface>,
    /// Unanchored node sets, each gauged at its first node.
    free: Vec<Vec<usize>>,
    /// The joints [`Self::factorize`] parted, ascending; every event reports them.
    loose: Vec<usize>,
    pub(crate) factor: Factor,
    #[cfg(test)]
    pub(super) joint_visits: usize,
}

/// One event's verdict at chunk scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hold {
    /// Bonds past their strength crack (`Tension`, `Shear`), and one that cracks while pulled
    /// separates; push-only faces that lift or tip open (`LiftForce`, `Tip`); the joints a
    /// mechanism's free motion moves, a loose chunk's or a slip's, part (`Slide`).
    pub failures: Vec<Failure>,
    /// The joints that separate.
    pub separated: Vec<usize>,
    /// Per edge joint: the wrench it carries from its chunk `a`'s side, about its centre.
    pub carried: Vec<(usize, Wrench)>,
    /// Scalar operations of its solves and of the factors its faces settle on, a DERIVED count.
    pub work: u64,
}

/// The kernels of a structure's sets as built ([`Kernel::sets`] of its pristine state), one a
/// set, ordered by first chunk: factored at load and shared by every instance that shares the
/// equilibrium ([`super::Assessment::designs`]). Empty on an owner no load assessed, a piece or a
/// fixture.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Designs(std::sync::Arc<Vec<Kernel>>);

impl Designs {
    /// Each of `structure`'s sets under `pristine`, factored apart, one task a set
    /// ([`Kernel::sets`]), and collected in set order. No stiffness cache outlives them.
    pub(super) fn of(structure: &Structure, pristine: &State) -> Self {
        let cold = StiffnessCache::default();
        let pool = ComputeTaskPool::try_get().expect(
            "the compute pool exists before any construction loads: a game root's TaskPoolPlugin \
             builds it, the bake tool where it starts, a test through `compute_pool`",
        );
        let designs = Kernel::sets(structure, pristine).par_chunk_map(pool, 1, |_, set| {
            Kernel::of(structure, pristine, &set[0], &cold).0
        });
        Self(std::sync::Arc::new(designs))
    }

    /// The kernels a landing pass built for its own sets, ordered by first chunk
    /// ([`Kernel::sets`]).
    pub(super) fn built(kernels: Vec<Kernel>) -> Self {
        Self(std::sync::Arc::new(kernels))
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
    /// forces the rigid part field hands it: a `Resolution` for cost (the design's "Crumble on
    /// landing").
    ///
    /// Every per-set solve (the preload, the landing, the holes, the designs) dispatches one task
    /// a set. On the hosted two-core server (`.agents/scratch/hosted-pricing-2026-12-17.md`),
    /// worker-sized batches took the preload 88 to 149 µs a run longer, 17 to 34 % over one task a
    /// set (DERIVED from MEASURED per-tick brackets), on sets that began as the hall's and
    /// house's at rest, each timber member then one chunk (DERIVED locally: the hall's 77, 71 lone
    /// chunks and six of 57 to 67; the house's 32, 28 lone and four of 13 to 20). The landing and
    /// the holes tied, MEASURED, and so did the designs at every load: 264 calls a drive, the
    /// costliest one set of 741 or 742 chunks, in neither building.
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
        let nodes: Vec<Node> = chunks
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
        let masses: Vec<f64> = (chunks.iter())
            .map(|&c| f64::from(structure.chunks[c].mass))
            .collect();
        let inertia: Vec<DMat3> = (chunks.iter())
            .map(|&c| DMat3::from_diagonal(DVec3::splat(structure.chunks[c].intrinsic_inertia())))
            .collect();
        let scale =
            contact::scale((0..chunks.len()).map(|n| (masses[n], nodes[n].centre, inertia[n])));
        let mut kernel = Self {
            chunks: chunks.to_vec(),
            nodes,
            masses,
            inertia,
            scale,
            edges,
            joints,
            #[cfg(test)]
            joint_visits,
            ..Self::default()
        };
        let mut assembled = Assembled::default();
        kernel.factorize(cache, &mut assembled);
        (kernel, assembled)
    }

    /// Factors its edges, each unanchored node set gauged at its first node. A heavily cracked set
    /// can be a mechanism, its stiffness leaving some chunks' motion free within the factor's
    /// resolution: the joints that motion moves part (`Slide`, [`Self::loose`]) and the rest is
    /// factored again; each pass parts at least one joint, so it ends.
    fn factorize(&mut self, cache: &StiffnessCache, assembled: &mut Assembled) {
        self.factor = loop {
            let mut anchored = vec![false; self.nodes.len()];
            let mut neighbours = vec![Vec::new(); self.nodes.len()];
            for e in &self.edges {
                match e.b {
                    Some(b) => {
                        neighbours[e.a].push(b);
                        neighbours[b].push(e.a);
                    }
                    None => anchored[e.a] = true,
                }
            }
            for node in &mut self.nodes {
                node.fixed = false; // A pass gauges its own free sets.
            }
            let mut free = Vec::new();
            let mut seen = vec![false; self.nodes.len()];
            for start in 0..self.nodes.len() {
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
                    self.nodes[group[0]].fixed = true;
                    free.push(group);
                }
            }
            match Factor::new(&self.nodes, &self.edges, &self.joints, cache, assembled) {
                Ok(factor) => {
                    self.free = free;
                    break factor;
                }
                Err(failed) => {
                    let (failed, mechanisms) = *failed;
                    let mut carriers: Vec<usize> = mechanisms
                        .iter()
                        .flat_map(|m| m.carriers(&failed, &self.nodes, &self.edges))
                        .collect();
                    carriers.sort_unstable();
                    carriers.dedup();
                    for e in carriers.into_iter().rev() {
                        self.edges.remove(e);
                        self.loose.push(self.joints.remove(e));
                    }
                }
            }
        };
        self.loose.sort_unstable();
        self.interfaces = Interface::group(&self.edges);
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
    /// joints to chunks outside the set, contacts and presses), and every joint's verdict on it.
    /// Its push-only faces settle first by the contact law ([`Contacts`]), each pass of changes
    /// factored ([`Self::factorize`]) and solved again; a joint only advances from stick through
    /// slip to open, so it ends. Then a bond cracks once every plane its seam is read on is past
    /// its tensile strength, or past its cohesion plus friction on its compression, each plane by
    /// the first it is past ([`Crack`]). The slips are this event's: a kernel keeps none.
    pub(crate) fn hold(&self, structure: &Structure, loads: &[Wrench]) -> Hold {
        assert_eq!(loads.len(), self.nodes.len(), "one load per node");
        let mut hold = Hold::default();
        let mut kernel = Cow::Borrowed(self);
        let mut slipping = BTreeMap::new();
        let field = loop {
            let field = kernel.field(loads);
            hold.work += kernel.factor.solve_ops();
            let contact = Contacts {
                nodes: &kernel.nodes,
                edges: &kernel.edges,
                joints: &kernel.joints,
                interfaces: &kernel.interfaces,
                slipping: &slipping,
                scale: kernel.scale,
            }
            .verdict(&field);
            if contact.opened.is_empty() && contact.slips.is_empty() {
                break field;
            }
            let settling = kernel.to_mut();
            let opened: BTreeSet<usize> = contact.opened.iter().map(|f| f.joint).collect();
            let mut joints = settling.joints.iter();
            settling
                .edges
                .retain(|_| !opened.contains(joints.next().expect("each edge names its joint")));
            settling.joints.retain(|j| !opened.contains(j));
            hold.separated.extend(&opened);
            hold.failures.extend(contact.opened);
            for (joint, slip) in contact.slips {
                let e = (settling.joints.iter())
                    .position(|&j| j == joint)
                    .expect("a slip is a bearing edge's");
                slip.slide(&mut settling.edges[e]);
                slipping.insert(joint, slip);
            }
            settling.factorize(&StiffnessCache::default(), &mut Assembled::default());
            hold.work += settling.factor.ops;
        };
        // A mechanism parts, as a part nothing holds does in the part law.
        hold.failures.extend(
            (kernel.loose.iter()).map(|&joint| Failure::contact(joint, ContactCause::Slide)),
        );
        hold.separated.extend(&kernel.loose);
        let idle = IDLE * kernel.scale.0;
        for (edge, &j) in kernel.edges.iter().zip(&kernel.joints) {
            let carried = edge.resultant(&kernel.nodes, &field);
            hold.carried.push((j, carried));
            if edge.push.is_some() {
                continue; // Its face settled above.
            }
            let joint = &structure.joints[j];
            let readings = edge.readings(structure, joint, carried);
            if let Some(modes) = (readings.iter().map(Reading::over))
                .collect::<Option<smallvec::SmallVec<[usize; 2]>>>()
            {
                if carried.linear.dot(edge.normal) > idle {
                    hold.separated.push(j); // It cracks pulled apart.
                }
                hold.failures.push(Failure::crack(
                    j,
                    Crack::of(readings.iter().zip(modes)),
                    false,
                ));
            }
        }
        hold
    }

    /// The strain energy (J) of its field under `loads` (as [`Self::hold`] takes them), every face
    /// closed and sticking. A set that stays in one piece as its faces open or slip stores more
    /// (DERIVED, the same forces on fewer constraints); one that a face cuts in two stores less,
    /// each side easing off by its own motion.
    pub(super) fn strain(&self, loads: &[Wrench]) -> f64 {
        let field = self.field(loads);
        (self.edges.iter())
            .map(|edge| {
                let (opening, sliding) = edge.energy(&self.nodes, &field);
                opening + sliding
            })
            .sum()
    }

    /// The field of `loads` (per node), with each chunk's weight added on anchored node sets. An
    /// unanchored set's rigid acceleration is removed, so uniform gravity cancels from it.
    fn field(&self, loads: &[Wrench]) -> Vec<Wrench> {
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
            }
        }
        if self.factor.unknowns() == 0 {
            vec![Wrench::default(); self.nodes.len()]
        } else {
            self.factor.solve(&loads)
        }
    }
}
