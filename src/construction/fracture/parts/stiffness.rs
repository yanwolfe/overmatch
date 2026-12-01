//! Edge stiffness kept from one factorization for the next, in the game's environment destruction
//! model (game state only).
//!
//! What one edge adds to a factor's stiffness ([`EdgeStiffness`]) is a function of the edge and
//! its two end nodes alone, and that whole argument is kept beside it. A factorization takes the
//! stiffness its owner's [`StiffnessCache`] holds for an edge's joint when the argument is the
//! kept one bit for bit, so the factor it assembles is the one assembling every edge afresh
//! gives, bit for bit; otherwise it computes it. Unread fields are in the argument too: a field
//! the law comes to read can never leave a kept stiffness stale.

use bevy::platform::collections::HashMap;

use super::super::bondsolve::{Edge, Node, Wrench};
use super::super::{State, Structure};
use super::{at_node, coordinates, count_factor, wrench};
use crate::cost::stages::Work;

/// The ends of an edge between `a` and `b` that a factor probes, as `0` for `a` and `1` for `b`:
/// the free ones. An edge with none stiffens no unknown.
fn probed(a: &Node, b: Option<&Node>) -> impl Iterator<Item = usize> {
    let free = [!a.fixed, b.is_some_and(|b| !b.fixed)];
    (0..2).filter(move |&end| free[end])
}

/// One edge's stiffness, computed from its argument by probing: a unit motion of each free end
/// along each of its six axes, the probe `6 end + axis`.
pub(super) struct EdgeStiffness {
    /// The argument: the edge with its ends renumbered `0` and `1`, and those nodes. Renumbering
    /// moves no value because an edge's two ends are distinct nodes: `ConstructionAsset::check`
    /// refuses a joint unless `a < b`, and `Graph::of` skips a joint inside one part.
    edge: Edge,
    a: Node,
    b: Option<Node>,
    /// Per probe: the wrench its motion carries to each free end `n`, at `6 n` (`at_node`).
    columns: [[f64; 12]; 12],
    /// Per probe: its own coordinate of that wrench without friction, the scale a pivot is judged
    /// against ([`super::FactorPattern::refactor`]).
    elastic: [f64; 12],
}

impl EdgeStiffness {
    fn of(edge: &Edge, a: Node, b: Option<Node>) -> Self {
        let edge = Edge {
            a: 0,
            b: b.map(|_| 1),
            ..edge.clone()
        };
        let pair;
        let nodes: &[Node] = match b {
            Some(b) => {
                pair = [a, b];
                &pair
            }
            None => std::slice::from_ref(&a),
        };
        let bare = edge.friction.map(|_| Edge {
            friction: None,
            ..edge.clone()
        });
        let (mut columns, mut elastic) = ([[0.0; 12]; 12], [0.0; 12]);
        let mut input = [Wrench::default(); 2];
        for end in probed(&a, b.as_ref()) {
            for axis in 0..6 {
                let mut unit = [0.0; 6];
                unit[axis] = 1.0;
                input[end] = wrench(&unit);
                let carried = edge.resultant(nodes, &input);
                let stiff = bare
                    .as_ref()
                    .map_or(carried, |bare| bare.resultant(nodes, &input));
                input[end] = Wrench::default();
                let probe = 6 * end + axis;
                elastic[probe] = coordinates(at_node(&edge, nodes, stiff, end))[axis];
                for far in probed(&a, b.as_ref()) {
                    columns[probe][6 * far..6 * far + 6]
                        .copy_from_slice(&coordinates(at_node(&edge, nodes, carried, far)));
                }
            }
        }
        Self {
            edge,
            a,
            b,
            columns,
            elastic,
        }
    }

    /// Whether `edge` between `a` and `b` is this stiffness's argument, bit for bit.
    fn computed_from(&self, edge: &Edge, a: &Node, b: Option<&Node>) -> bool {
        self.edge.same_bits(edge)
            && self.a.same_bits(a)
            && match (&self.b, b) {
                (Some(kept), Some(b)) => kept.same_bits(b),
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            }
    }

    /// Its probed ends, as [`probed`] numbers them.
    pub(super) fn probed(&self) -> impl Iterator<Item = usize> {
        probed(&self.a, self.b.as_ref())
    }

    /// What probe `6 end + axis` carries to end `far`'s coordinate `dof`.
    pub(super) fn carried(&self, end: usize, axis: usize, far: usize, dof: usize) -> f64 {
        self.columns[6 * end + axis][6 * far + dof]
    }

    /// Probe `6 end + axis`'s coordinate without friction.
    pub(super) fn elastic(&self, end: usize, axis: usize) -> f64 {
        self.elastic[6 * end + axis]
    }
}

/// One owner's edge stiffnesses at one level (its parts, or its chunks), by joint: for each joint
/// that still bears, the last computed. No part of its owner's state: a clone starts empty and any
/// two compare equal, so neither copying an owner nor comparing two reads what it holds.
#[derive(Default)]
pub(crate) struct StiffnessCache(HashMap<usize, Box<EdgeStiffness>>);

impl Clone for StiffnessCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for StiffnessCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for StiffnessCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "StiffnessCache({} joints)", self.0.len())
    }
}

/// What factorizations assembled against one cache: how many stiffnesses it answered, and the
/// ones computed for it, by joint, for [`StiffnessCache::keep`].
#[derive(Default)]
pub(crate) struct Assembled {
    reused: u64,
    computed: Vec<(usize, Box<EdgeStiffness>)>,
}

impl StiffnessCache {
    /// The stiffness of `edge`, the edge of `joint` between `nodes`: the kept one when `edge` and
    /// its nodes are its argument bit for bit, else computed into `assembled`. `None` for an
    /// edge with no free end.
    pub(super) fn get<'a>(
        &'a self,
        joint: usize,
        edge: &Edge,
        nodes: &[Node],
        assembled: &'a mut Assembled,
    ) -> Option<&'a EdgeStiffness> {
        let (a, b) = (&nodes[edge.a], edge.b.map(|b| &nodes[b]));
        probed(a, b).next()?;
        if let Some(kept) = self
            .0
            .get(&joint)
            .filter(|kept| kept.computed_from(edge, a, b))
        {
            assembled.reused += 1;
            return Some(kept);
        }
        let at = assembled.computed.len();
        let computed = EdgeStiffness::of(edge, *a, b.copied());
        assembled.computed.push((joint, Box::new(computed)));
        Some(&assembled.computed[at].1)
    }

    /// Keep what each of `assembled` computed, in order, and drop the stiffness of every joint
    /// that no longer bears in `state`: separated, or with an end gone from the owner. Joints
    /// only part, so what is dropped is never asked for again; what is kept is bounded by the
    /// owner's bearing joints. The drop walks every kept stiffness, so each commit costs one
    /// visit per kept joint whatever it assembled, a cost not yet priced on the host.
    pub(super) fn keep(
        &mut self,
        assembled: impl IntoIterator<Item = Assembled>,
        structure: &Structure,
        state: &State,
    ) {
        for Assembled { reused, computed } in assembled {
            count_factor(Work::EdgeStiffnessReused, reused);
            count_factor(Work::EdgeStiffnessComputed, computed.len() as u64);
            self.0.extend(computed);
        }
        self.0
            .retain(|&j, _| !state.separated[j] && state.live(&structure.joints[j]));
    }

    /// The joints it holds, ascending.
    #[cfg(test)]
    pub(super) fn joints(&self) -> Vec<usize> {
        let mut joints: Vec<_> = self.0.keys().copied().collect();
        joints.sort_unstable();
        joints
    }
}
