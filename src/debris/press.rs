//! AUTHORITY: a loose chunk breaking under a press, in the game's building-destruction model (game
//! state only). The narrative, its alternatives and its prices are
//! `.agents/scratch/press-strength-design-2026-12-23.md`, corrected by
//! `.agents/scratch/press-strength-slice-1-2026-12-23.md`.
//!
//! THE LAW. What a lone chunk's contacts carry through a whole step ([`ContactGroup::held`]) asks
//! its sections for stress (`fracture::sections`). Asked past what they hold it is [`Yielding`]
//! from then on: each step it returns the bodies pressing it down at most what it carries, and
//! gives while they push harder, until what they did on it is the work that opens every unit face
//! in it and makes the room its rubble takes ([`price`]). It carries what its sections hold, and
//! never less than its own rubble would bear over its outline ([`Crush::bears`]): breaking matter
//! makes it no weaker than what it breaks into. So what weighs less than that, whatever it is,
//! comes to rest on it.
//!
//! Crushed, its rubble stands on the ground (`crate::fill`), so it leaves (`debris::retire`),
//! recorded where it lay, once it lies on ground, on rubble or on a part of a building that still
//! stands ([`lies_on_ground`]). Until then, on a tank's deck or on another piece, it stays a body and
//! goes on giving: no work makes it carry more. It is asked:
//! - a piece of one chunk whose material states its units (`fracture::Material::units`); a chunk
//!   of other matter carries any press, and a piece of several breaks at its joints
//!   ([`super::crumble`]);
//! - in a step some body that moves presses it down: nothing else is ever let into it.
//!
//! * [`name`], inside the physics step: a yielding chunk's one group and the count of its work, over
//!   the points that push it down from bodies that move. What it rests on stays rigid, so it is never
//!   let into it; and a point pushes one of its two sides down at most, so none is counted twice.
//! * [`read`], after it: counts the work that step did, then reads the step's contacts for what
//!   the chunk returns in the next.
//!
//! A chunk asleep is asked nothing and named nowhere: what wakes it does so before [`name`].
//!
//! HOW DEEP A PRESS GOES IN. The work is what the chunk returns times how far its presses go in, so
//! at its rubble's bearing they go in by the room that rubble takes over the chunk's outline,
//! however hard they press: 0.4 of its volume over the outline, some 22 cm for a town house's mean
//! piece and more for one on edge (DERIVED). A belt's springs give way over the piece meanwhile, so
//! a track is seen to lie on it and not in it. A press that lets go sooner is pushed back out, and
//! its work stays done.
//!
//! The bound follows the load by a step: a chunk returns next step what the last step it was asked
//! in would leave its presses at its strength (`fracture::sections::Sections::share`), or what its
//! rubble bears. Its sections are asked only once it is pressed past that, so the first step past
//! it meets the rubble's bound and takes its work even where they hold more; the next asks them.
//! Asked in every step, they keep the pieces of three fallen houses awake some 10 s longer
//! (MEASURED, hosted), at about 10 ms a tick (DERIVED: the two forms ran on different machines).
//!
//! **StandIns**: a yielding or crushed chunk keeps its shape while it is a body, over a gap too,
//! and bears over its whole outline however small the bed that presses it; no floor holds rubble,
//! so that of a chunk crushed upstairs stands on the ground below at once; a lone chunk has no law
//! for a blow, its own landing included, so one that lasts a whole step, as through several pieces
//! that rest on it, is a press for that step, and a shorter one cracks nothing, though a chunk
//! already cracked returns it no more than it does a press; and those of [`Met::contacts`] and
//! `fracture::sections`. That big pieces outlast a fall is thus the owner's wish, and no fact about
//! the mortar they are laid in.

use std::collections::BTreeMap;

use avian3d::dynamics::solver::schedule::SolverSystems;
use avian3d::prelude::{
    AngularVelocity, CollisionLayers, ContactGraph, PhysicsSchedule, PhysicsStepSystems, RigidBody,
    RigidBodyColliders, Sleeping,
};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice, ParallelSliceMut};

use super::DebrisPiece;
use super::crumble::{crumble_landings, moved};
use crate::Layer;
use crate::avian_ext::reaction_bound::{At, Bounds, Member};
use crate::construction::breakage::bounded::bound_contacts;
use crate::construction::breakage::{Breakage, LandingSet, Lay, PendingSplit, Piece};
use crate::construction::fracture::Material;
use crate::construction::fracture::sections::{Contact, Point, Sections};
use crate::contact_transfer::{ContactGroup, ContactTransfers};
use crate::cost::stages::{Stage, Stages, Work};
use crate::fill::Crush;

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
    /// The most it returns its presses between them over the next step, N·s; `None` where they ask
    /// none of its sections for more (`Sections::share`).
    most: Option<f32>,
    /// The bound the last step held it to: its group in `Bounds` and its points.
    named: Option<(usize, Vec<At>)>,
}

impl Strength {
    /// Whether its presses have done the work that crushes it.
    pub(super) fn crushed(&self) -> bool {
        matches!(self, Self::Yielding(yielding) if yielding.taken >= yielding.price)
    }
}

impl Yielding {
    /// Whether the last step went short of its presses on the chunk, and then counts their work.
    /// Where it held them the contact stopped them, and its matter took nothing.
    fn short(&mut self, bounds: &Bounds) -> bool {
        let Some((group, points)) = self.named.take() else {
            return false;
        };
        let short = bounds.short(group);
        if short {
            self.taken += (points.iter())
                .map(|&at| f64::from(bounds.work(at)))
                .sum::<f64>();
        }
        short
    }
}

/// Resolution: how far from level a normal leans before its push is down or up, as a sine. Far over
/// the rounding of an `f32` normal, which would else pick the side; a push within it moves the chunk
/// down or up with a thousandth of itself.
const LEVEL: f32 = 1e-3;

/// Whether a contact of outward unit `normal` on a chunk pushes it down, world.
fn pushes_down(normal: Vec3) -> bool {
    normal.y > LEVEL
}

/// Whether ground, rubble or a standing part of a building held `piece` up through the last step,
/// itself or with other bodies.
pub(super) fn lies_on_ground(
    transfers: &ContactTransfers,
    piece: Entity,
    layers: &Query<&CollisionLayers>,
) -> bool {
    transfers.touching(piece).any(|group| {
        (group.iter().zip(group.held())).any(|(point, held)| {
            held > 0.0
                && pushes_down(-point.normal)
                && layers.get(point.other_collider).is_ok_and(Layer::is_ground)
        })
    })
}

/// The bodies a chunk meets, as its reading tells them apart.
#[derive(bevy::ecs::system::SystemParam)]
struct Others<'w, 's> {
    bodies: Query<'w, 's, &'static RigidBody>,
    loose: Query<'w, 's, (), With<Piece>>,
}

impl Others<'_, '_> {
    /// Whether `body` moves as it is pushed.
    fn moves(&self, body: Entity) -> bool {
        self.bodies.get(body).is_ok_and(RigidBody::is_dynamic)
    }
}

/// What the bodies that move pressed a chunk down with through the step, along the normals of its
/// contacts `groups`, N·s; `None` where none did.
fn pressed<'a>(groups: impl Iterator<Item = ContactGroup<'a>>, others: &Others) -> Option<f32> {
    let mut pressed = 0.0;
    for group in groups {
        for (point, held) in group.iter().zip(group.held()) {
            if held > 0.0 && pushes_down(point.normal) && others.moves(point.other) {
                pressed += held;
            }
        }
    }
    (pressed > 0.0).then_some(pressed)
}

/// The work that crushes a chunk, J: it opens every unit face, and makes the room its `rubble` takes.
fn price(sections: &Sections, material: &Material, rubble: &Crush) -> f64 {
    let units = (material.units).expect("a chunk with sections states its units");
    sections.work(material, units) + f64::from(rubble.loosens())
}

/// What a contact point is to the presses on a chunk.
#[derive(Clone, Copy)]
enum Part {
    /// One of them.
    Press,
    /// It holds the chunk up, and them with it.
    Rest,
    /// Neither: beside the chunk, or matter on it that does not move.
    Apart,
}

/// What a pressed chunk's contacts carried through a step, in its construction's frame.
#[derive(Default)]
struct Met {
    /// One patch a collider it met; one a body where that body is a piece, since the contact
    /// reduction keeps a rest's outline on whichever of its chunks hold it
    /// (`avian_ext::contact_reduction`).
    patches: BTreeMap<Entity, Vec<(Part, Point)>>,
    /// What its presses pushed it down with and what its rests pushed it up with, N.
    down: f64,
    up: f64,
}

impl Met {
    /// The contacts `groups` of a chunk whose origin stands at `origin` in its construction's frame,
    /// over a step of `dt` s.
    fn of<'a>(
        groups: impl Iterator<Item = ContactGroup<'a>>,
        origin: Vec3,
        dt: f32,
        others: &Others,
    ) -> Self {
        let mut met = Self::default();
        for group in groups {
            let [body, _] = group.bodies();
            let turn = body.rotation.inverse();
            for (point, held) in group.iter().zip(group.held()) {
                // Friction with it, in the proportion the whole step moved both.
                let force = if held > 0.0 {
                    -point.impulse * (held / moved(&point)).min(1.0) / dt
                } else {
                    Vec3::ZERO
                };
                let part = if pushes_down(-point.normal) {
                    met.up += f64::from(force.y);
                    Part::Rest
                } else if pushes_down(point.normal) && others.moves(point.other) {
                    met.down -= f64::from(force.y);
                    Part::Press
                } else {
                    Part::Apart
                };
                let patch = if others.loose.contains(point.other) {
                    point.other
                } else {
                    point.other_collider
                };
                let point = Point {
                    at: (turn * (point.point - body.position) + origin).as_dvec3(),
                    out: (turn * point.normal).as_dvec3(),
                    force: (turn * force).as_dvec3(),
                };
                met.patches.entry(patch).or_default().push((part, point));
            }
        }
        met
    }

    /// Its contacts, or, not `pressed`, what they are without its presses: its rests then hold up
    /// the rest of what they held, each in the same proportion.
    ///
    /// StandIn for the friction at its sides scaled down with its rests: it stays whole, the part
    /// that carried the presses with it, so a chunk held up by its sides alone reads part of their
    /// bending as its own, and past about twice its strength it gets no bound and holds them rigid
    /// (DERIVED, friction 0.6 assumed: near-vertical sides, a length over about 3.3 times its height).
    fn contacts(&self, pressed: bool) -> Vec<Contact> {
        let share = |part: Part| match part {
            Part::Press if !pressed => 0.0,
            Part::Rest if !pressed && self.up > 0.0 => 1.0 - (self.down / self.up).clamp(0.0, 1.0),
            Part::Press | Part::Rest | Part::Apart => 1.0,
        };
        (self.patches.values())
            .filter_map(|points| {
                let points: Vec<Point> = (points.iter())
                    .map(|&(part, point)| Point {
                        force: point.force * share(part),
                        ..point
                    })
                    .collect();
                Contact::of(&points)
            })
            .collect()
    }
}

/// What [`read`] reads beside the pieces.
#[derive(bevy::ecs::system::SystemParam)]
struct Reading<'w, 's> {
    transfers: Res<'w, ContactTransfers>,
    steps: Local<'s, u64>,
    bounds: Res<'w, Bounds>,
    others: Others<'w, 's>,
    stages: Option<Res<'w, Stages>>,
}

type Loose<'a> = (
    Entity,
    Has<Sleeping>,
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
    let (transfers, bounds, others) = (&*p.transfers, &*p.bounds, &p.others);
    // One walk of each lone chunk's own contacts, so the readings below are spread evenly.
    let mut loaded: Vec<_> = (pieces.iter_mut())
        .filter_map(|(entity, asleep, piece, breakage, spin, mut strength)| {
            // Of one the step put to sleep too: its bound reads in this step alone.
            let short = match &mut *strength {
                Strength::Yielding(yielding) => yielding.short(bounds),
                Strength::Whole => false,
            };
            if asleep {
                return None;
            }
            let chunk = lone(piece, breakage)?;
            let pressed = pressed(transfers.touching(entity), others)?;
            Some((entity, chunk, breakage, spin, pressed, short, strength))
        })
        .collect();
    if let Some(stages) = stages {
        stages.add(Work::PressCuts, loaded.len() as u64);
    }
    // One chunk a task: each reads its own contacts and writes its own strength.
    loaded.par_chunk_map_mut(ComputeTaskPool::get(), 1, |_, loaded| {
        let (entity, chunk, breakage, spin, pressed, short, strength) = &mut loaded[0];
        let [body, _] = (transfers.touching(*entity).next())
            .expect("a pressed chunk is touched")
            .bodies();
        let rubble = breakage.crush(*chunk, Lay::of(body.position, body.rotation));
        let bears = rubble.bears() * transfers.dt();
        if let Strength::Yielding(yielding) = &mut **strength
            && !*short
            && *pressed <= bears
        {
            yielding.most = Some(bears);
            return;
        }
        let (block, sections) = (breakage.sections(*chunk)).expect("a lone chunk has sections");
        let material = &breakage.live.structure.chunks[*chunk].material;
        let spin = (body.rotation.inverse() * spin.0).as_dvec3();
        let groups = transfers.touching(*entity);
        let met = Met::of(groups, breakage.origin, transfers.dt(), others);
        let with = met.contacts(true);
        if matches!(**strength, Strength::Whole) {
            if sections.overload(block, material, spin, &with) <= 1.0 {
                return;
            }
            if let Some(stages) = stages {
                stages.add(Work::PressYielded, 1);
            }
            **strength = Strength::Yielding(Yielding {
                price: price(sections, material, &rubble),
                taken: 0.0,
                most: None,
                named: None,
            });
        }
        let Strength::Yielding(yielding) = &mut **strength else {
            unreachable!("a whole chunk asked for more than it holds yields");
        };
        // `None`: its own weight already asks a section for all it holds.
        let share = (sections.share(block, material, spin, &with, &met.contacts(false)))
            .unwrap_or_default();
        yielding.most = Some((f64::from(*pressed) * share) as f32)
            // A press that asks no section for more, or all but.
            .filter(|most| most.is_finite())
            .map(|most| most.max(bears));
    });
}

/// The points that push down a chunk of `colliders` from bodies that move, as the narrow phase
/// found them.
fn presses(contacts: &ContactGraph, others: &Others, colliders: &RigidBodyColliders) -> Vec<At> {
    let mut points = Vec::new();
    for collider in colliders {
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
    points
}

/// Inside the physics step (module doc). Each chunk awake finds its own presses, side by side; they
/// are named in the chunks' entity order, so a step names its bounds in one order. MEASURED hosted,
/// 2027-01-02, two cores, against one thread on the same drives: 346 µs for 388 over some 520
/// chunks while three town houses come down, and 3 to 7 µs dearer over the dozen a tank meets.
fn name(
    contacts: Res<ContactGraph>,
    others: Others,
    mut pieces: Query<(Entity, &RigidBodyColliders, &mut Strength), Without<Sleeping>>,
    mut bounds: ResMut<Bounds>,
    stages: Option<Res<Stages>>,
) {
    let mut yielding: Vec<_> = (pieces.iter_mut())
        .filter_map(|(entity, colliders, strength)| {
            let Strength::Yielding(yielding) = strength.into_inner() else {
                return None;
            };
            yielding.named = None;
            // None: its presses ask no section for more.
            Some((entity, colliders, yielding.most?, &mut yielding.named))
        })
        .collect();
    if yielding.is_empty() {
        return;
    }
    let _press = Stages::start(stages.as_deref(), Stage::Press);
    yielding.sort_unstable_by_key(|(entity, ..)| *entity);
    let points = yielding.par_splat_map(ComputeTaskPool::get(), None, |_, yielding| {
        (yielding.iter())
            .map(|(_, colliders, ..)| presses(&contacts, &others, colliders))
            .collect::<Vec<_>>()
    });
    for ((entity, _, most, named), points) in yielding.into_iter().zip(points.into_iter().flatten())
    {
        if points.is_empty() {
            continue;
        }
        let members = points.iter().map(|&at| Member { at, lean: 1.0 }).collect();
        bounds.count(entity, points.iter().copied());
        *named = Some((bounds.group(members, most), points));
    }
}

pub(crate) fn sim_plugin(app: &mut App) {
    app.add_systems(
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
pub(crate) mod tests;
