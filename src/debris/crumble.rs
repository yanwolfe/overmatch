//! A released part crumbling where it lands, in the game's environment destruction model (game
//! state only). The construction design's "Crumble on landing" owns the narrative.
//!
//! THE LAW ([`crumble`]). A landing is a physics step in which a moving chunk group took a blow
//! past its rest speed (Avian's `SleepThreshold`, [`landings`]). The blows one chunk took from one
//! other collider are one patch, summed before any force law reads them, so the narrow phase's
//! sampling changes nothing. The blow is what stops the group at all its points at once, those at
//! rest included ([`stop`]), and what else the solver moved is a press, held through the step ([`Landing::blow`]). Each patch's blow
//! peaks as two elastic bodies stopping each other do ([`peak_force`], [`crate::contact_law`]),
//! from the two sides' stiffness and curvature, never from the solver's step: a knock on the
//! chunk it touches. A group's joints hold no more strain energy than its blow delivered to them,
//! and its knocks are scaled to that ([`Assessment::landing`]), so a piece that lands flat, every
//! chunk stopping itself, strains no joint.
//!
//! The standing law's two levels balance the presses and the knocks by the group's rigid
//! acceleration and judge every joint: an interface between parts by the part graph, a seam by its
//! component's kernel, across element lines. What opens at no fracture work parts, a bond past its
//! strength cracks, and the field is solved again on what is left until it holds. Cracks therefore
//! lie where the force runs. The cracks absorb their fracture work ([`Failure::work`]), and all of
//! them together never more than the group's compliance share, against whatever it meets, of the
//! kinetic energy the landing dissipated ([`Blow::energy`]). Past that, the most overloaded crack
//! first, it stops at the first the energy left cannot pay. What stays connected over the joints
//! that did not part is a fragment, and every fragment stays a server body
//! ([`crate::construction::breakage::PendingSplit`]).

mod stop;

use std::collections::BTreeMap;

use avian3d::dynamics::rigid_body::mass_properties::bevy_heavy::MassProperties3d;
use avian3d::prelude::{CollisionLayers, PhysicsLengthUnit, SleepThreshold};
use bevy::math::{DMat3, DVec3};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice};

use crate::construction::Element;
use crate::construction::breakage::{Breakage, ChunkCollider, PendingSplit, Piece};
use crate::construction::fracture::bondsolve::Wrench;
#[cfg(test)]
use crate::construction::fracture::parts::Held;
use crate::construction::fracture::parts::{Assessment, Designs};
use crate::construction::fracture::{
    Cause, ChunkGroup, Failure, Load, Origin, Side, State, Structure,
};
use crate::contact_law::{Contactor, peak_force};
use crate::contact_transfer::{BodyAtStep, ContactGroup, ContactTransfer, ContactTransfers};
use crate::cost::stages::{Detail, Stage, Stages, Work};
use crate::{Layer, ShotClock};
use stop::{Mobility, Row, Stop, stop};

/// One force a landing puts on a group (N), in the construction frame: the chunk it touches and
/// the point (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Touch {
    pub(crate) chunk: usize,
    pub(crate) at: Vec3,
    pub(crate) force: Vec3,
}

/// What one landing brings a group.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Blow {
    /// What it holds through the step.
    pub(crate) presses: Vec<Touch>,
    /// Its patches' peaks.
    pub(crate) knocks: Vec<Touch>,
    /// What its cracks may absorb, J: per patch, its chunk's compliance share of the energy the
    /// stop dissipated there against whatever it meets, `c / (c + c_other)` (DERIVED from Hertz:
    /// under one force each side's approach, and so the work done on it, is in proportion to its
    /// compliance; K. L. Johnson, *Contact Mechanics*, §4.2). The rest is done on the other side:
    /// a rigid one (compliance zero) leaves the group the whole, and two moving groups spend one
    /// collision's energy between them. A chunk's compliance is positive
    /// ([`crate::substances::Compliance`]), so the share is defined against any side.
    pub(crate) energy: f32,
    /// What its joints may store as strain, J ([`Landing::delivered`]).
    pub(crate) strain: f64,
    /// What the solver moved through its patches along their normals, and of that the stop's, N·s.
    #[cfg(test)]
    pub(crate) moved: f64,
    #[cfg(test)]
    pub(crate) struck: f64,
}

/// What one landing broke in a group.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Crumble {
    /// The bonds it cracked, most overloaded first.
    pub(crate) cracked: Vec<usize>,
    /// The joints it parted, ascending.
    pub(crate) separated: Vec<usize>,
    /// The cracks' fracture work, J: never more than the landing's `energy` ([`crumble`]).
    pub(crate) spent: f32,
    /// What stays connected over the joints that did not part, ordered by first chunk.
    pub(crate) fragments: Vec<ChunkGroup>,
    /// Scalar operations of its passes, the part graph's and each kernel's factors and solves, a
    /// DERIVED count.
    pub(crate) work: u64,
    /// Field evaluations attempted by this landing, including its final holding pass.
    pub(crate) passes: usize,
    /// Its first pass's knocks, on the whole group.
    #[cfg(test)]
    pub(crate) held: Vec<Held>,
}

/// `touches` as the part solve's sources: each a force held on its chunk, `share` of it.
fn loads(touches: &[Touch], share: impl Fn(usize) -> f32) -> Vec<Load> {
    touches
        .iter()
        .map(|touch| Load {
            chunk: touch.chunk,
            at: touch.at,
            energy: 0.0,
            crushed: 0.0,
            blow: Vec3::ZERO,
            press: touch.force * share(touch.chunk),
            peak: None,
            origin: Origin::Landing,
        })
        .collect()
}

/// The overload a failure carries: demand over capacity, unbounded for a joint that only parts.
fn overload(failure: &Failure) -> f32 {
    if failure.capacity > 0.0 {
        failure.demand / failure.capacity
    } else {
        f32::INFINITY
    }
}

/// Resolution: solves one landing spends letting its field move off what it cracked. Each pass
/// fails at least one joint or ends the landing, and a part's joints are finite; a field still
/// cracking after them leaves the rest standing for the next landing.
const PASSES: usize = 16;

/// Union-find: the representative of `i`, halving the path to it.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// What stays connected of `group` over its joints `state` has not parted, ordered by first chunk.
/// Each joint is read once, from its first chunk's incident joints; a component's root is its
/// least index whatever order its joints join in, so the result does not depend on that order.
pub(crate) fn fragments(
    structure: &Structure,
    state: &State,
    group: &ChunkGroup,
) -> Vec<ChunkGroup> {
    let mut parent: Vec<usize> = (0..group.len()).collect();
    for (x, &c) in group.iter().enumerate() {
        for &j in state.incident(c) {
            let joint = &structure.joints[j];
            let Side::Chunk(b) = joint.b else {
                continue; // A ground joint joins no two chunks.
            };
            if joint.a != c {
                continue;
            }
            let Ok(y) = group.binary_search(&b) else {
                continue; // A boundary to a chunk outside the group.
            };
            if state.separated[j] || !state.live(joint) {
                continue; // Parted: it holds nothing together.
            }
            let (rx, ry) = (root(&mut parent, x), root(&mut parent, y));
            parent[rx.max(ry)] = rx.min(ry);
        }
    }
    let mut fragments: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, &c) in group.iter().enumerate() {
        fragments.entry(root(&mut parent, i)).or_default().push(c);
    }
    // Each fragment takes the group's chunks in the group's ascending order.
    fragments.into_values().map(ChunkGroup::new).collect()
}

/// The landing `blow` on `group` (owned by `state`), on its kind's `designs`: the field is solved
/// again after each pass's failures, the cracked bonds bearing only push, until it holds, the
/// blow's energy is spent or [`PASSES`] end. Once a joint parts, a touched fragment takes only its
/// share `m_f / M` of the landing's force and of the strain energy left: the momentum a plastic
/// stop of that fragment alone needs (DERIVED).
pub(crate) fn crumble(
    structure: &Structure,
    state: &State,
    designs: &Designs,
    group: &ChunkGroup,
    blow: &Blow,
) -> Crumble {
    let energy = blow.energy;
    assert!(
        energy.is_finite() && energy >= 0.0 && blow.strain.is_finite() && blow.strain >= 0.0,
        "a landing's dissipated energy, and what of it strains the group, are finite and \
         nonnegative: {energy} J, {} J",
        blow.strain
    );
    let mass = |chunks: &[usize]| -> f32 { chunks.iter().map(|&c| structure.chunks[c].mass).sum() };
    let whole = mass(group);
    let mut after = state.clone();
    let (mut cracked, mut separated) = (Vec::new(), Vec::new());
    let (mut spent, mut work) = (0.0_f32, 0);
    let mut passes = 0;
    #[cfg(test)]
    let mut held = Vec::new();
    'passes: for _ in 0..PASSES {
        passes += 1;
        // The cracks may have taken more than the strain: they are paid from the contact's own
        // share of the energy too. Nothing is then left to store.
        let left = (blow.strain - f64::from(spent)).max(0.0);
        let mut shares = BTreeMap::new();
        let pieces: Vec<(ChunkGroup, f64)> = fragments(structure, &after, group)
            .into_iter()
            .map(|piece| {
                // `fragments` emits ascending chunks: the mass sum keeps that order exactly.
                let share = mass(&piece) / whole;
                shares.extend(piece.iter().map(|&chunk| (chunk, share)));
                (piece, left * f64::from(share))
            })
            .collect();
        let share = |chunk: usize| {
            *shares
                .get(&chunk)
                .expect("a landing touches its group, which the fragments partition")
        };
        let pass = Assessment::landing(
            designs,
            structure,
            &mut after,
            &loads(&blow.presses, share),
            &loads(&blow.knocks, share),
            &pieces,
        );
        #[cfg(test)]
        if passes == 1 {
            held.clone_from(&pass.held);
        }
        work += pass.work;
        separated.extend(&pass.parted);
        let mut failures = pass.failures;
        if failures.is_empty() && pass.parted.is_empty() {
            break; // The field holds.
        }
        failures.sort_by(|a, b| {
            overload(b)
                .total_cmp(&overload(a))
                .then(a.joint.cmp(&b.joint))
        });
        for failure in failures {
            let cost = failure.work;
            if spent + cost > energy {
                break 'passes; // The energy is spent.
            }
            spent += cost;
            let j = failure.joint;
            if matches!(failure.cause, Cause::Tension | Cause::Shear) {
                after.cracked[j] = true;
                cracked.push(j);
            }
            if pass.separated.contains(&j) {
                after.separated[j] = true;
                separated.push(j);
            }
        }
    }
    separated.sort_unstable();
    Crumble {
        cracked,
        separated,
        spent,
        fragments: fragments(structure, &after, group),
        work,
        passes,
        #[cfg(test)]
        held,
    }
}

/// One patch of a landing: the points one of a group's colliders met one other collider at over
/// the step, however many the narrow phase sampled it with. Its force law sees one blow, at their
/// momentum-weighted centre and speed; the stop reads each point, since a face held at its corners
/// stops where a face held at one point turns.
struct Patch {
    collider: Entity,
    other: Entity,
    /// The other body's index in [`Landing::bodies`].
    body: usize,
    points: Vec<ContactTransfer>,
}

/// The momentum a point moved along its normal, N·s.
fn moved(point: &ContactTransfer) -> f32 {
    point.impulse.dot(point.normal).max(0.0)
}

/// A patch's part of a blow.
struct Knock {
    collider: Entity,
    at: DVec3,
    /// The momentum the group's blow moved through it, N·s, friction with it.
    impulse: DVec3,
    /// The work it did against the closing speeds, J, zero for a patch at rest.
    work: f64,
    /// How much of a strike it is ([`Landing::haste`]).
    haste: f64,
    /// Its own peak per unit of impulse, 1/s ([`peak_force`]); zero at rest.
    rate: f64,
    /// Its chunk's share of the work ([`Blow::energy`]).
    compliance: f64,
}

/// One physics step's landing on a moving group.
#[derive(Default)]
struct Landing {
    /// The group's own body first, then each it struck, as the step found them.
    bodies: Vec<(Entity, BodyAtStep)>,
    patches: Vec<Patch>,
}

/// Resolution: points due on one body within this share of a step land together. A flat face's
/// points come due within the narrow phase's rounding, under 0.1 mm of fall; at a landing's few m/s
/// this is some tenths of a millimetre, up to 1 mm.
const TOGETHER: f32 = 1e-2;

/// How long after the step's start `point` closes its gap at the speed it has, s; none for one that
/// does not close.
fn due(point: &ContactTransfer) -> Option<f32> {
    (point.closing_speed > 0.0).then(|| point.gap.max(0.0) / point.closing_speed)
}

/// Each moving group's landing this physics step; a group whose contacts brought no blow only
/// rests or slides, and lands nowhere. A point closing past the group's rest speed (Avian's
/// `SleepThreshold`) and pushed on strikes, and the step is then a landing on every point that
/// pushed, resting ones too: what they hold up, they stop. A point the solver never pushed lands
/// too when it was due on its body no later than one that struck it: the solver stops a face by whichever of its
/// points it reads first, and the rest closed with them. One due later, or on a body nothing
/// struck, stayed clear. `rest_speed` is a moving group's rest speed (m/s), `None` for a body that
/// is not one free to crumble this step.
fn landings(
    transfers: &ContactTransfers,
    rest_speed: impl Fn(Entity) -> Option<f32>,
) -> BTreeMap<Entity, Landing> {
    let mut met: BTreeMap<Entity, (f32, Vec<ContactGroup>)> = BTreeMap::new();
    for points in transfers.groups() {
        let first = points.first().expect("a landing manifold is nonempty");
        let Some(rest) = rest_speed(first.reference) else {
            continue; // Not a moving group free to crumble this step.
        };
        let (_, groups) = met.entry(first.reference).or_insert((rest, Vec::new()));
        groups.push(points);
    }
    let mut landings = BTreeMap::new();
    for (group, (rest, met)) in met {
        let strikes = |point: &ContactTransfer| point.closing_speed > rest && moved(point) > 0.0;
        // Per body struck: when the last of the points that struck it was due.
        let mut struck: BTreeMap<Entity, f32> = BTreeMap::new();
        for point in met.iter().flat_map(ContactGroup::iter).filter(strikes) {
            let last = struck.entry(point.other).or_insert(0.0);
            *last = due(&point).map_or(*last, |due| last.max(due));
        }
        if struck.is_empty() {
            continue;
        }
        let closed = |point: &ContactTransfer| {
            moved(point) <= 0.0
                && due(point)
                    .zip(struck.get(&point.other))
                    .is_some_and(|(due, last)| due <= last + TOGETHER * transfers.dt())
        };
        let mut landing = Landing::default();
        for points in met {
            for point in points {
                if moved(&point) > 0.0 || closed(&point) {
                    landing.meet(&points, point);
                }
            }
        }
        landings.insert(group, landing);
    }
    landings
}

/// Resolution: how far below zero `f64`'s rounding may take [`Landing::delivered`], as a share of
/// the landing's energy. Its two stops read the same `f32` masses and points.
const ROUNDING: f64 = 1e-6;

/// A chunk of a moving group for its landing's stops: kg, its centre of mass from its body's
/// origin (m) and its tensor about that centre (kg m²), in world axes.
struct Mass {
    kg: f64,
    centre: DVec3,
    tensor: DMat3,
}

impl Mass {
    /// Occupied `matter` with its hull's tensor, about its `centroid`, in a body of `origin` turned
    /// by `rotation`.
    fn of(matter: &MassProperties3d, centroid: Vec3, origin: Vec3, rotation: Quat) -> Self {
        let turn = DMat3::from_quat(rotation.as_dquat());
        let own = matter.angular_inertia_tensor().to_mat3().as_dmat3();
        let turned = turn * own * turn.transpose();
        let at = centroid.as_dvec3() - origin.as_dvec3() + matter.center_of_mass.as_dvec3();
        Self {
            kg: f64::from(matter.mass),
            centre: turn * at,
            tensor: (turned + turned.transpose()) * 0.5,
        }
    }

    /// `parts` as one rigid body.
    fn joined(parts: &[Self]) -> Self {
        let kg: f64 = parts.iter().map(|part| part.kg).sum();
        let centre = parts.iter().map(|p| p.centre * p.kg).sum::<DVec3>() / kg;
        let tensor = parts.iter().fold(DMat3::ZERO, |sum, part| {
            let r = part.centre - centre;
            sum + part.tensor
                + (DMat3::from_diagonal(DVec3::splat(r.length_squared()))
                    - DMat3::from_cols(r * r.x, r * r.y, r * r.z))
                    * part.kg
        });
        Self { kg, centre, tensor }
    }

    fn mobility(&self) -> Mobility {
        Mobility {
            linear: DVec3::splat(self.kg.recip()),
            angular: self.tensor.inverse(),
        }
    }
}

impl Landing {
    /// Add `point` of the constraint `points` to its patch.
    fn meet(&mut self, points: &ContactGroup, point: ContactTransfer) {
        let at = self.patches.iter().position(|patch| {
            patch.collider == point.reference_collider && patch.other == point.other_collider
        });
        if let Some(at) = at {
            self.patches[at].points.push(point);
            return;
        }
        let sides = points
            .bodies()
            .expect("a structural constraint keeps its two bodies");
        let [_, body] =
            [(point.reference, sides[0]), (point.other, sides[1])].map(|(entity, side)| match self
                .bodies
                .iter()
                .position(|(e, _)| *e == entity)
            {
                Some(at) => at,
                None => {
                    self.bodies.push((entity, side));
                    self.bodies.len() - 1
                }
            });
        self.patches.push(Patch {
            collider: point.reference_collider,
            other: point.other_collider,
            body,
            points: vec![point],
        });
    }

    /// Its points in patch order, each with its patch's index: the rows of its stops.
    fn points(&self) -> impl Iterator<Item = (usize, &ContactTransfer)> {
        (self.patches.iter().enumerate())
            .flat_map(|(p, patch)| patch.points.iter().map(move |point| (p, point)))
    }

    /// How much of a strike each of its points is ([`Self::points`]): its closing speed as a share of
    /// the fastest, zero for one at rest or parting.
    fn haste(&self) -> impl Fn(&ContactTransfer) -> f64 + use<> {
        let fastest = (self.points()).fold(0.0_f32, |fastest, (_, p)| fastest.max(p.closing_speed));
        move |point| f64::from(point.closing_speed.max(0.0) / fastest)
    }

    /// The group's own body.
    fn body(&self) -> &BodyAtStep {
        let (_, body) = (self.bodies.first()).expect("a landing's first strike names its bodies");
        body
    }

    /// The bodies and rows of a stop in which patch `p` strikes `own[side_of(p)]`, the group or a
    /// chunk of it, against the bodies the solver met it with.
    fn rows(&self, own: &[&Mass], side_of: impl Fn(usize) -> usize) -> (Vec<Mobility>, Vec<Row>) {
        let origin = self.body().position;
        let bodies = (own.iter().map(|mass| mass.mobility()))
            .chain(self.bodies[1..].iter().map(|(_, body)| Mobility {
                linear: body.inverse_mass.as_dvec3(),
                angular: body.inverse_inertia.as_dmat3(),
            }))
            .collect();
        let rows = (self.points())
            .map(|(p, point)| {
                let (side, body) = (side_of(p), self.patches[p].body);
                let other = &self.bodies[body].1;
                let normal = point.normal.as_dvec3();
                let from_own = (point.point - origin).as_dvec3() - own[side].centre;
                let from_other = (point.point - other.position - other.com).as_dvec3();
                Row {
                    sides: [
                        (side, Wrench::at(-normal, from_own)),
                        (own.len() + body - 1, Wrench::at(normal, from_other)),
                    ],
                    closing: f64::from(point.closing_speed),
                }
            })
            .collect();
        (bodies, rows)
    }

    /// The plastic stop of the whole group at all its points ([`Self::points`]), and the energy (J)
    /// it hands the group's joints: what it takes less what the struck chunks lose stopping
    /// themselves, each free of the group, against the same bodies. `chunks` are the group's,
    /// `struck` each patch's among them.
    ///
    /// Joints only constrain, so a group yields nowhere more than its chunks apart do, and its
    /// stop takes at least the energy theirs does (DERIVED, Rayleigh's principle on [`stop`]'s
    /// maximum): the difference is never negative. The group's stop starts from the solver's
    /// sharing of the strikes; where that ends below the chunks' stop (a squeeze between immovable
    /// bodies, which has no stop) it starts from theirs, which it can only better.
    fn delivered(&self, chunks: &[Mass], struck: &[usize]) -> (Stop, f64) {
        let whole = Mass::joined(chunks);
        let (bodies, rows) = self.rows(&[&whole], |_| 0);
        let haste = self.haste();
        // What a still point carried is load, no part of a blow's sharing.
        let from: Vec<f64> = (self.points())
            .map(|(_, p)| f64::from(moved(p)) * haste(p))
            .collect();
        let mut group = stop(&bodies, &rows, &from);
        let mut apart: Vec<usize> = struck.to_vec();
        apart.sort_unstable();
        apart.dedup();
        let own: Vec<&Mass> = apart.iter().map(|&c| &chunks[c]).collect();
        let side_of = |p: usize| {
            (apart.binary_search(&struck[p])).expect("each struck chunk is one of those apart")
        };
        let (free, free_rows) = self.rows(&own, side_of);
        let alone = stop(&free, &free_rows, &group.impulses);
        if group.energy < alone.energy {
            let bettered = stop(&bodies, &rows, &alone.impulses);
            if bettered.energy > group.energy {
                group = bettered;
            }
        }
        let delivered = group.energy - alone.energy;
        assert!(
            delivered >= -ROUNDING * group.energy.abs(),
            "a jointed group's stop takes at least the energy its struck chunks' stops do: {} J \
             against {} J",
            group.energy,
            alone.energy
        );
        // Below zero it is the rounding just bounded.
        (group, delivered.max(0.0))
    }

    /// What it brings its `group` of chunks, whose body stands at `origin` in the construction
    /// frame. A physics step can end before a stop does, so the blow is the share of the group's
    /// stop ([`Self::delivered`]) that the solver moved, by the work each does against the closing
    /// speeds, never more than the whole. `matter` is a chunk's occupied mass, `chunk` a collider's
    /// chunk and `other` what each patch meets ([`Contacts::other`]).
    ///
    /// Each point's impulse splits by one ratio into blow and press, along the normal and across it:
    /// friction grips in proportion to the push it rides on (Coulomb). Where a point strikes, the
    /// solver's order chose which of a face's points took the stop, so every strike gives the blow
    /// the same share of what it moved; where it rests, the blow is its reaction in the stop, the
    /// rest load. Between the two the ratio goes by [`Self::haste`], so no speed parts them.
    ///
    /// A strike's knock peaks by its own contact ([`peak_force`]). A resting patch has no peak of its
    /// own: its reaction lasts as long as the blow it answers, so it peaks as the landing's strikes
    /// do, by the work each did.
    ///
    /// Friction bends the struck chunks too, and the strain leaves that out: added alone,
    /// `½ J_t·(W_own − W_group)·J_t` strains a cube that slides flat by up to `3 μ² / 2` of its energy
    /// (DERIVED, half of it at μ = 0.6), though the push shifting across its face lets it strain
    /// nothing.
    fn blow<'a>(
        &self,
        structure: &Structure,
        (group, origin): (&[usize], Vec3),
        dt: f32,
        matter: impl Fn(usize) -> &'a MassProperties3d,
        chunk: impl Fn(Entity) -> usize,
        other: impl Fn(Entity) -> Contactor,
    ) -> Blow {
        let body = self.body();
        let turn = body.rotation.inverse();
        let touch = |collider: Entity, at: Vec3, force: Vec3| Touch {
            chunk: chunk(collider),
            at: turn * (at - body.position) + origin,
            force: turn * force,
        };
        let chunks: Vec<Mass> = (group.iter())
            .map(|&c| {
                let centroid = structure.chunks[c].centroid;
                Mass::of(matter(c), centroid, origin, body.rotation)
            })
            .collect();
        let struck: Vec<usize> = (self.patches.iter())
            .map(|patch| {
                (group.binary_search(&chunk(patch.collider)))
                    .expect("a moving group's colliders are its own chunks'")
            })
            .collect();
        let (stop, delivered) = self.delivered(&chunks, &struck);
        let work = |impulse: &mut dyn FnMut(usize, &ContactTransfer) -> f64| -> f64 {
            (self.points().enumerate())
                .map(|(i, (_, p))| impulse(i, p) * f64::from(p.closing_speed.max(0.0)))
                .sum()
        };
        let solved = work(&mut |_, p| f64::from(moved(p)));
        let needed = work(&mut |i, _| stop.impulses[i]);
        // Of the stop, what the step reached; of what the step moved, what the stop needed.
        let (done, share) = ((solved / needed).min(1.0), (needed / solved).min(1.0));
        // DERIVED: a stop of closing speed `v` cut off at share `s` of its impulse `J` has taken
        // `s (2 − s)` of its energy `½ J v`.
        let taken = done * (2.0 - done);

        let mut blow = Blow {
            strain: delivered * taken,
            ..Blow::default()
        };
        let mut knocks = Vec::new();
        let mut stops = stop.impulses.iter();
        let haste_of = self.haste();
        for patch in &self.patches {
            // The normal push of its blow, and that push's normal, place, speed and haste.
            let (mut push, mut impulse, mut normal, mut at) =
                (0.0, DVec3::ZERO, DVec3::ZERO, DVec3::ZERO);
            let (mut speed, mut haste) = (0.0, 0.0);
            for (p, &stop) in patch.points.iter().zip(&mut stops) {
                let moved = f64::from(moved(p));
                if moved <= 0.0 {
                    continue; // The points beside it took its stop.
                }
                let struck = haste_of(p);
                let reaction = (done * stop / moved).min(1.0);
                let ratio = struck * share + (1.0 - struck) * reaction;
                let held = p.impulse.as_dvec3() * ((1.0 - ratio) / f64::from(dt));
                (blow.presses).push(touch(patch.collider, p.point, -held.as_vec3()));
                let part = ratio * moved;
                push += part;
                impulse += p.impulse.as_dvec3() * ratio;
                normal += p.normal.as_dvec3() * part;
                at += p.point.as_dvec3() * part;
                speed += f64::from(p.closing_speed.max(0.0)) * part;
                haste += struck * part;
                #[cfg(test)]
                {
                    blow.moved += moved;
                    blow.struck += part;
                }
            }
            if push <= 0.0 {
                continue; // It holds load alone, or gave nothing.
            }
            let (work, speed) = (speed, speed / push);
            let (own, against) = (
                Contactor::chunk(structure, chunk(patch.collider)),
                other(patch.other),
            );
            // Under `push` where its points' normals differ.
            let along = normal.length();
            let rate = if speed > 0.0 {
                // DERIVED: the mass a plastic stop of the patch moved, `m = |J| / v`.
                peak_force(along / speed, speed, own, against) / along
            } else {
                0.0
            };
            knocks.push(Knock {
                collider: patch.collider,
                at: at / push,
                impulse,
                work,
                haste: haste / push,
                rate,
                compliance: own.compliance / (own.compliance + against.compliance),
            });
        }
        let whole: f64 = knocks.iter().map(|knock| knock.work).sum();
        let mean = |value: fn(&Knock) -> f64| -> f64 {
            (knocks.iter())
                .map(|knock| value(knock) * knock.work / whole)
                .sum()
        };
        blow.energy = (stop.energy * taken * mean(|knock| knock.compliance)) as f32;
        let answered = mean(|knock| knock.rate);
        blow.knocks = (knocks.iter())
            .map(|knock| {
                let rate = knock.rate + (1.0 - knock.haste) * (answered - knock.rate).max(0.0);
                touch(
                    knock.collider,
                    knock.at.as_vec3(),
                    (knock.impulse * -rate).as_vec3(),
                )
            })
            .collect();
        blow
    }
}

type Moving<'a> = (Entity, &'a Piece, &'a mut Breakage, Has<PendingSplit>);

type ColliderOf<'a> = (
    Option<&'a ChunkCollider>,
    Option<&'a Element>,
    Option<&'a CollisionLayers>,
    Option<&'a ChildOf>,
);

/// The physics steps' contacts, read once each, what each collider stands for, and the placed
/// constructions a landing may meet.
#[derive(bevy::ecs::system::SystemParam)]
struct Contacts<'w, 's> {
    transfers: Res<'w, ContactTransfers>,
    read: Local<'s, u64>,
    colliders: Query<'w, 's, ColliderOf<'static>>,
    placed: Query<'w, 's, &'static Breakage, Without<Piece>>,
    rests: Query<'w, 's, &'static SleepThreshold>,
    length_unit: Res<'w, PhysicsLengthUnit>,
}

impl Contacts<'_, '_> {
    /// What a landing's patch meets through `collider` ([`meets`]).
    fn other(&self, collider: Entity, moving: &Query<Moving>) -> Contactor {
        let (chunk, element, layers, parent) = self
            .colliders
            .get(collider)
            .expect("a solver contact's other side is a live collider");
        let owner = parent.map(ChildOf::parent);
        let breakage = owner.and_then(|owner| match self.placed.get(owner) {
            Ok(breakage) => Some(breakage),
            Err(_) => moving.get(owner).ok().map(|item| item.2),
        });
        let terrain = layers.is_some_and(|layers| layers.memberships.has_all(Layer::Terrain));
        meets(chunk, element, terrain, breakage)
    }
}

/// What a landing meets on a collider standing for `chunk` or `element` of `breakage`'s
/// construction, or on the `Terrain` layer (`terrain`): a chunk curved, by its material; a whole
/// element flat, by its substance's stiffness, whether or not it breaks; anything else on that
/// layer (the terrain, the edge wall, a map block) as the ground, by its data; any other
/// body (a hull, a turret, a belt run) as [`Contactor::RIGID`].
fn meets(
    chunk: Option<&ChunkCollider>,
    element: Option<&Element>,
    terrain: bool,
    breakage: Option<&Breakage>,
) -> Contactor {
    match (chunk, element, breakage) {
        (Some(&ChunkCollider(c)), _, Some(breakage)) => {
            Contactor::chunk(&breakage.live.structure, usize::from(c))
        }
        (None, Some(&Element(e)), Some(breakage)) => breakage.kind.element_face(usize::from(e)),
        (Some(_), _, None) | (None, Some(_), None) => panic!(
            "a construction's collider the landing law meets has an owner carrying Breakage: a \
             placed root carries it from spawn, a piece gets it in the command that attaches its \
             colliders, and nothing removes it"
        ),
        _ if terrain => Contactor::ground(),
        _ => Contactor::RIGID,
    }
}

/// One landing the authority judged, for a test on the shipped plugins.
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct Landed {
    pub(crate) tick: u32,
    pub(crate) blow: Blow,
    pub(crate) crumble: Crumble,
}

/// Every landing since a test inserted it, in order.
#[cfg(test)]
#[derive(Resource, Default)]
pub(crate) struct LandingLog(pub(crate) Vec<Landed>);

/// AUTHORITY: each physics step's landings crumble the moving groups they reach (module doc). A
/// group a field load already splits this tick keeps that split; its landing is not read twice.
fn crumble_landings(
    mut contacts: Contacts,
    mut groups: Query<Moving>,
    clock: Res<ShotClock>,
    stages: Option<Res<Stages>>,
    #[cfg(test)] mut log: Option<ResMut<LandingLog>>,
    mut commands: Commands,
) {
    if contacts.transfers.steps() == *contacts.read {
        return;
    }
    let _crumble = Stages::start(stages.as_deref(), Stage::Crumble);
    *contacts.read = contacts.transfers.steps();
    let landings = landings(&contacts.transfers, |entity| {
        groups.get(entity).is_ok_and(|item| !item.3).then(|| {
            contacts
                .rests
                .get(entity)
                .expect("a moving group's dynamic body carries its sleep threshold")
                .linear
                * contacts.length_unit.0
        })
    });
    let tick = clock.0.raw();
    let dt = contacts.transfers.dt();
    let landings: Vec<(Entity, Landing)> = landings.into_iter().collect();
    // One landing per task, as below: each reads its own group and what the step left still.
    let blows: BTreeMap<Entity, Blow> = {
        let (contacts, groups) = (&contacts, &groups);
        landings.par_chunk_map(ComputeTaskPool::get(), 1, |_, landing| {
            let (entity, landing) = &landing[0];
            let (_, piece, breakage, _) = groups
                .get(*entity)
                .expect("the landings were filtered to these groups");
            let chunk = |collider: Entity| {
                usize::from(
                    contacts
                        .colliders
                        .get(collider)
                        .expect("a moving group's contact lies on a live collider")
                        .0
                        .expect("a moving group's colliders are its chunks'")
                        .0,
                )
            };
            let group: Vec<usize> = piece.chunks.iter().map(|&c| usize::from(c)).collect();
            let blow = landing.blow(
                &breakage.live.structure,
                (&group[..], breakage.origin),
                dt,
                |c| breakage.occupied_mass(c),
                chunk,
                |other| contacts.other(other, groups),
            );
            (*entity, blow)
        })
    }
    .into_iter()
    .collect();
    let mut prepared = bevy::utils::Parallel::<Vec<_>>::default();
    #[cfg(test)]
    let mut logged = bevy::utils::Parallel::<Vec<(Entity, Crumble)>>::default();
    // Owners update their own seams and prepare children together. Only structural changes
    // commit, in entity order, after every owner's calculation completes.
    // One landing per task: its passes and kernel scale with its group, from a few chunks to over
    // a hundred, so contiguous batches cannot balance them.
    groups
        .par_iter_many_unique_mut(blows.keys())
        .batching_strategy(bevy::ecs::batching::BatchingStrategy::fixed(1))
        .for_each(|candidate| {
            let (entity, piece, mut breakage, _) =
                candidate.expect("a landing's group passed this system's own groups.get");
            // A piece's law chunks are its group's, ascending.
            let owned = ChunkGroup::new(piece.chunks.iter().map(|&c| usize::from(c)).collect());
            let designs = breakage.kind.equilibrium.designs.clone();
            let live = &mut breakage.live;
            let solve_bracket = Stages::detail(stages.as_deref(), Detail::CrumbleSolve);
            let result =
                crate::construction::fracture::parts::record_factors(stages.as_deref(), || {
                    crumble(
                        &live.structure,
                        &live.state,
                        &designs,
                        &owned,
                        &blows[&entity],
                    )
                });
            drop(solve_bracket);
            let _split_bracket = Stages::detail(stages.as_deref(), Detail::CrumbleSplit);
            if let Some(stages) = stages.as_deref() {
                stages.add(Work::Landings, 1);
                stages.add(Work::LandingPasses, result.passes as u64);
                stages.add(Work::LandingOps, result.work);
            }
            #[cfg(test)]
            logged.scope(|local| local.push((entity, result.clone())));
            for &j in &result.cracked {
                live.state.cracked[j] = true;
            }
            for &j in &result.separated {
                live.state.separated[j] = true;
            }
            if result.fragments.len() == 1 {
                return; // Still one body: its seams took the energy, or none could.
            }
            let pending = PendingSplit::of(&breakage, result.fragments, tick);
            prepared.scope(|local| local.push((entity, pending)));
        });
    #[cfg(test)]
    if let Some(log) = &mut log {
        let mut landed: Vec<_> = logged.drain().collect();
        landed.sort_unstable_by_key(|(entity, _)| *entity);
        (log.0).extend(landed.into_iter().map(|(entity, crumble)| Landed {
            tick,
            blow: blows[&entity].clone(),
            crumble,
        }));
    }
    let mut prepared: Vec<_> = prepared.drain().collect();
    if prepared.is_empty() {
        return;
    }
    let _commit_bracket = Stages::detail(stages.as_deref(), Detail::CrumbleSplit);
    prepared.sort_unstable_by_key(|(entity, _)| *entity);
    for (entity, pending) in prepared {
        commands.entity(entity).insert(pending);
    }
}

/// Mount the crumble on the authority in [`crate::construction::breakage::LandingSet`]: after the
/// deposits whose splits it keeps, before the refit that despawns colliders its contacts name.
pub(crate) fn sim_plugin(app: &mut App) {
    app.add_systems(
        FixedPostUpdate,
        crumble_landings
            .in_set(crate::construction::breakage::LandingSet)
            .run_if(not(resource_exists::<crate::ClientReplica>)),
    );
}

#[cfg(test)]
mod tests;
