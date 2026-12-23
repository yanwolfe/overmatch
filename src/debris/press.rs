//! AUTHORITY: a loose chunk breaking under a press, in the game's building-destruction model (game
//! state only). The narrative, its alternatives and its prices are
//! `.agents/scratch/press-strength-design-2026-12-23.md`, corrected by
//! `.agents/scratch/press-strength-slice-1-2026-12-23.md`.
//!
//! THE LAW. What meets a lone chunk asks its sections for stress (`fracture::sections`). Asked
//! past what they hold it is [`Yielding`] from then on: each step it returns the bodies pressing it
//! down at most what it carries, and gives while they push harder, until what they did on it is the
//! work that opens every unit face in it. It then leaves in that tick (`debris::retire`), recorded
//! where it lay. It is asked:
//! - a piece of one chunk whose material states its units (`fracture::Material::units`); a chunk
//!   of other matter carries any press, and a piece of several breaks at its joints
//!   ([`super::crumble`]);
//! - never in a step the pin holds it, or a pinned body presses it down: a pinned body gives
//!   nothing back, so its contacts state no load (`track::contact::pin`);
//! - never to turn yielding in a step something struck it: a blow is over before a section
//!   answers it as a press, and a lone chunk has no law for one yet.
//!
//! * [`name`], inside the physics step: a yielding chunk's one group and one budget, over the
//!   points that push it down from bodies that move. What it rests on stays rigid, so it is never
//!   let into it; and a point pushes one of its two sides down at most, so no point has two budgets.
//! * [`read`], after it: counts the work that step did, then reads the step's contacts for what
//!   the chunk returns in the next.
//!
//! The bound follows the load by a step: a chunk returns next step what this step's contacts would
//! put on it at its strength, so a step that read none bounds none.
//!
//! **StandIns**: crushed matter bears nothing, though a heap of units would carry the next chunk;
//! and those of `fracture::sections`.

use std::collections::BTreeMap;

use avian3d::dynamics::solver::schedule::SolverSystems;
use avian3d::prelude::{
    AngularVelocity, ContactGraph, PhysicsLengthUnit, PhysicsSchedule, PhysicsStepSystems,
    RigidBody, RigidBodyColliders, SleepThreshold,
};
use bevy::prelude::*;

use super::DebrisPiece;
use super::crumble::{crumble_landings, moved, strikes, touched};
use crate::avian_ext::reaction_bound::{At, Bounds, Member};
use crate::construction::breakage::bounded::bound_contacts;
use crate::construction::breakage::{Breakage, LandingSet, PendingSplit, Piece};
use crate::construction::fracture::sections::{Contact, Point};
use crate::contact_transfer::{ContactGroup, ContactTransfers};
use crate::cost::stages::{Stage, Stages, Work};
use crate::track::contact::pin::Pins;

/// How far a press has broken a piece's one chunk.
#[derive(Component, Debug, Default)]
pub(crate) enum Strength {
    /// It has carried all it was asked, or no press breaks it (module doc).
    #[default]
    Whole,
    /// Asked for more than it holds once; its cracks do not heal.
    Yielding(Yielding),
}

/// A chunk giving under what presses it.
#[derive(Debug)]
pub(crate) struct Yielding {
    /// The work that crushes it, and what its presses have done of it, J.
    price: f64,
    taken: f64,
    /// The most it returns its presses between them over the next step, N·s; `None` where the last
    /// step read no press.
    most: Option<f32>,
    /// The bound the last step held it to.
    named: Option<Named>,
}

/// One step's bound on a yielding chunk's presses.
#[derive(Debug)]
struct Named {
    /// Its group in `Bounds`, at `most` N·s, and its points, all in one budget.
    group: usize,
    most: f32,
    points: Vec<At>,
}

/// Resolution: the share of a bound, or of the work left, that a step's sum counts as the whole of
/// it. The seam's dealing hands what a group has left to points another group may already hold, so
/// a sum closes on its bound by halves over the step's six substeps, to 1/64 (DERIVED for half the
/// points so held); f32 rounding is far under it.
const WHOLE: f64 = 1.0 - 1.0 / 64.0;

impl Strength {
    /// Whether its presses have done the work that crushes it.
    pub(super) fn crushed(&self) -> bool {
        matches!(self, Self::Yielding(yielding) if yielding.taken >= yielding.price)
    }
}

impl Yielding {
    /// Counts a step that let its presses `most` N·s, of which they took `returned`, doing `work` J.
    /// Under its bound the chunk held them: the contact stopped them, and its matter took nothing. A
    /// budget met inside the step returns nothing for the rest of it, so the work met counts by
    /// itself.
    fn count(&mut self, most: f32, returned: f32, work: f64) {
        if work >= (self.price - self.taken) * WHOLE {
            self.taken = self.price;
        } else if f64::from(returned) >= f64::from(most) * WHOLE {
            self.taken += work;
        }
    }
}

/// Whether a contact of outward unit `normal` on a chunk pushes it down, world.
fn pushes_down(normal: Vec3) -> bool {
    normal.y > 0.0
}

/// What met a lone chunk over a step, in its construction's frame.
struct Met {
    contacts: Vec<Contact>,
    /// What moving bodies pushed it down with, N·s.
    pressed: f32,
    /// Whether anything struck it.
    struck: bool,
}

/// The bodies a chunk meets, as its reading tells them apart.
#[derive(bevy::ecs::system::SystemParam)]
struct Others<'w, 's> {
    pins: Res<'w, Pins>,
    bodies: Query<'w, 's, &'static RigidBody>,
    loose: Query<'w, 's, (), With<Piece>>,
}

impl Others<'_, '_> {
    /// Whether the solver holds `body` still against the bodies it meets for the step.
    fn pinned(&self, body: Entity) -> bool {
        self.pins.get(body).is_some()
    }

    /// Whether `body` moves as it is pushed.
    fn moves(&self, body: Entity) -> bool {
        !self.pinned(body) && self.bodies.get(body).is_ok_and(RigidBody::is_dynamic)
    }
}

impl Met {
    /// The contacts `groups` of a chunk whose body rests under `rest` m/s and whose origin stands at
    /// `origin` in its construction's frame, over a step of `dt` s; `None` where a pinned body
    /// pushes it down (module doc). One patch a collider it met; one a body where that body is a
    /// piece, since the contact reduction keeps a rest's outline on whichever of its chunks hold it
    /// (`avian_ext::contact_reduction`).
    fn of(
        groups: &[ContactGroup],
        origin: Vec3,
        rest: f32,
        dt: f32,
        others: &Others,
    ) -> Option<Self> {
        let mut patches: BTreeMap<Entity, Vec<Point>> = BTreeMap::new();
        let (mut pressed, mut struck) = (0.0, false);
        for group in groups {
            let [body, _] = group.bodies();
            let turn = body.rotation.inverse();
            for point in group.iter() {
                struck |= strikes(&point, rest);
                if pushes_down(point.normal) && moved(&point) > 0.0 {
                    if others.pinned(point.other) {
                        return None;
                    }
                    if others.moves(point.other) {
                        pressed += moved(&point);
                    }
                }
                let patch = if others.loose.contains(point.other) {
                    point.other
                } else {
                    point.other_collider
                };
                patches.entry(patch).or_default().push(Point {
                    at: (turn * (point.point - body.position) + origin).as_dvec3(),
                    out: (turn * point.normal).as_dvec3(),
                    force: (turn * (-point.impulse / dt)).as_dvec3(),
                });
            }
        }
        Some(Self {
            contacts: patches.values().filter_map(|p| Contact::of(p)).collect(),
            pressed,
            struck,
        })
    }

    /// The most the chunk returns these presses between them, N·s, `overload` what they asked of it
    /// over what it holds: that share of what they pushed. `None` where nothing pressed it, or
    /// asked nothing.
    fn most(&self, overload: f64) -> Option<f32> {
        let most = (f64::from(self.pressed) / overload) as f32;
        (most > 0.0 && most.is_finite()).then_some(most)
    }
}

/// What [`read`] reads beside the pieces.
#[derive(bevy::ecs::system::SystemParam)]
struct Reading<'w, 's> {
    transfers: Res<'w, ContactTransfers>,
    steps: Local<'s, u64>,
    bounds: Res<'w, Bounds>,
    others: Others<'w, 's>,
    rests: Query<'w, 's, &'static SleepThreshold>,
    length_unit: Res<'w, PhysicsLengthUnit>,
    stages: Option<Res<'w, Stages>>,
}

type Loose<'a> = (
    Entity,
    &'a Piece,
    &'a Breakage,
    &'a AngularVelocity,
    &'a mut Strength,
);

/// The one chunk of `piece`, where it has one that a press may break (module doc).
fn lone(piece: &Piece, breakage: &Breakage) -> Option<usize> {
    let [chunk] = piece.chunks[..] else {
        return None;
    };
    let chunk = usize::from(chunk);
    breakage.sections(chunk).map(|_| chunk)
}

/// After the physics step (module doc). A piece a deposit already splits this tick is left to that
/// split.
fn read(mut p: Reading, mut pieces: Query<Loose, (With<DebrisPiece>, Without<PendingSplit>)>) {
    if p.transfers.steps() == *p.steps {
        return;
    }
    *p.steps = p.transfers.steps();
    let stages = p.stages.as_deref();
    let _press = Stages::start(stages, Stage::Press);
    let touched = touched(&p.transfers, |entity| {
        let (_, piece, breakage, ..) = pieces.get(entity).ok()?;
        lone(piece, breakage)?;
        let rest = (p.rests.get(entity))
            .expect("a moving group's dynamic body carries its sleep threshold");
        Some(rest.linear * p.length_unit.0)
    });
    let (dt, bounds, others) = (p.transfers.dt(), &*p.bounds, &p.others);
    // Each piece reads its own state and what the step left still.
    pieces
        .par_iter_mut()
        .for_each(|(entity, piece, breakage, spin, mut strength)| {
            let met = touched.get(&entity);
            if met.is_none() && matches!(*strength, Strength::Whole) {
                return; // Nothing met it, and nothing is counted on it.
            }
            if let Strength::Yielding(yielding) = &mut *strength {
                yielding.most = None;
                if let Some(Named {
                    group,
                    most,
                    points,
                }) = yielding.named.take()
                {
                    let work = points.iter().map(|&at| f64::from(bounds.work(at))).sum();
                    yielding.count(most, bounds.returned(group), work);
                }
            }
            let Some((rest, groups)) = met else {
                return;
            };
            if others.pinned(entity) {
                return;
            }
            let Some(met) = Met::of(groups, breakage.origin, *rest, dt, others) else {
                return;
            };
            let chunk = lone(piece, breakage).expect("`touched` keeps the lone chunks");
            let (block, sections) = breakage.sections(chunk).expect("a lone chunk has sections");
            let material = &breakage.live.structure.chunks[chunk].material;
            let [body, _] = groups[0].bodies();
            let spin = (body.rotation.inverse() * spin.0).as_dvec3();
            let whole = matches!(*strength, Strength::Whole);
            if whole && (met.struck || sections.hold(material, spin, &met.contacts)) {
                return;
            }
            if let Some(stages) = stages {
                stages.add(Work::PressCuts, 1);
            }
            let overload = sections.overload(block, material, spin, &met.contacts);
            let most = met.most(overload);
            match &mut *strength {
                Strength::Yielding(yielding) => yielding.most = most,
                Strength::Whole if overload > 1.0 => {
                    if let Some(stages) = stages {
                        stages.add(Work::PressYielded, 1);
                    }
                    let units = material
                        .units
                        .expect("a chunk with sections states its units");
                    *strength = Strength::Yielding(Yielding {
                        price: sections.work(material, units),
                        taken: 0.0,
                        most,
                        named: None,
                    });
                }
                Strength::Whole => {}
            }
        });
}

/// Inside the physics step (module doc), in the chunks' entity order, so a step names its bounds in
/// one order. Serial: one walk of the yielding chunks' contacts, a few chunks.
fn name(
    contacts: Res<ContactGraph>,
    others: Others,
    mut pieces: Query<(Entity, &RigidBodyColliders, &mut Strength)>,
    mut bounds: ResMut<Bounds>,
    stages: Option<Res<Stages>>,
) {
    let mut yielding: Vec<_> = (pieces.iter_mut())
        .filter(|(.., strength)| matches!(**strength, Strength::Yielding(_)))
        .collect();
    if yielding.is_empty() {
        return;
    }
    let _press = Stages::start(stages.as_deref(), Stage::Press);
    yielding.sort_unstable_by_key(|(entity, ..)| *entity);
    for (entity, colliders, strength) in &mut yielding {
        let Strength::Yielding(yielding) = &mut **strength else {
            unreachable!("the yielding were kept");
        };
        yielding.named = None;
        let Some(most) = yielding.most.filter(|_| !others.pinned(*entity)) else {
            continue; // The last step read no press, or the solver holds it still for this one.
        };
        let mut points = Vec::new();
        for collider in &**colliders {
            for pair in contacts.contact_pairs_with(collider) {
                let (sign, other) = if pair.collider1 == collider {
                    (1.0, pair.body2)
                } else {
                    (-1.0, pair.body1)
                };
                if !other.is_some_and(|other| others.moves(other)) {
                    continue;
                }
                for (manifold, met) in pair.manifolds.iter().enumerate() {
                    if pushes_down(sign * met.normal) {
                        points.extend((0..met.points.len()).map(|point| At {
                            contact: pair.contact_id,
                            manifold,
                            point,
                        }));
                    }
                }
            }
        }
        if points.is_empty() {
            continue;
        }
        let members = points.iter().map(|&at| Member { at, lean: 1.0 }).collect();
        bounds.budget(
            *entity,
            points.iter().copied(),
            (yielding.price - yielding.taken) as f32,
        );
        yielding.named = Some(Named {
            group: bounds.group(members, most),
            most,
            points,
        });
    }
}

pub(crate) fn sim_plugin(app: &mut App) {
    // Without the belts' pass nothing is pinned, and the verdicts stay empty.
    app.init_resource::<Pins>()
        .add_systems(
            PhysicsSchedule,
            // After the bounds' other writers, so a step names its groups in one order.
            name.in_set(PhysicsStepSystems::Solver)
                .after(bound_contacts)
                .before(SolverSystems::PrepareContactConstraints)
                .run_if(not(resource_exists::<crate::ClientReplica>)),
        )
        .add_systems(
            FixedPostUpdate,
            // Before the landings, which write the pieces' seams: a lone chunk has none.
            read.in_set(LandingSet)
                .before(crumble_landings)
                .run_if(not(resource_exists::<crate::ClientReplica>)),
        );
}

#[cfg(test)]
mod tests;
