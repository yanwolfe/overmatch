//! What breaking sounds like, in the game's environment destruction (game state only): walls and
//! trees that crack, part, are struck and pushed along, and what they do to a tank's hull. The one
//! measure is energy; the numbers are the mix's. The design is `.agents/docs/design/sound.md`,
//! "Breaking".
//!
//! Nothing is sent for it. Everything is read off what this machine draws, once a sim step whatever
//! the frame rate ([`StepShown`]): what a piece's speed does in a step is what struck it, what a
//! joint or a hole took is the record's ([`BreakShown`]), and small rubble is heard as it is drawn
//! landing ([`CrumbLanded`]). [`law`] says which of it is a sound of its own and [`beds`] sounds the
//! rest, which goes on.

use std::sync::Arc;

use avian3d::prelude::{
    Collider, ColliderAabb, CollisionLayers, RigidBodyColliders, SimpleCollider,
};
use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_seedling::prelude::SpatialListener3D;

use super::clips::Which;
use super::graph::{Layer, placed, seated};
use super::gun::Hands;
use super::mix::mix;
use crate::Layer as Collides;
use crate::construction::ConstructionKind;
use crate::construction::breakage::{AdmittedPiece, Breakage, Event as Cause, Piece, Record};
use crate::construction::fracture::{Block, Fate, Joint};
use crate::construction::view::crumbs::{BreakShown, Broke, CrumbLanded, Gave};
use crate::construction::view::{PieceDressed, ShownShape, ViewSet};
use crate::debris::{Drove, Moved, StepShown};
use crate::fill::ShownFill;
use crate::kind::Kind;
use crate::physical_laws::PhysicalLaws;
use crate::sight::SightMode;
use crate::sim_tick::SIM_STEP;
use crate::tank::{Controlled, Tank};
use crate::terrain_grid::HeightGrid;
use crate::track::derive::G;
use crate::track::side::Side;

pub(super) mod beds;
pub(super) mod law;

use beds::{GoesOn, Told};
use law::{Bends, Crash, Gathering, Happened, On, Power, Stuff, What};

pub(super) const TICK_S: f32 = SIM_STEP.timestep.as_secs_f32();

/// Resolution: the least a contact is told by, J, and the least step in a piece's speed, m/s. Under
/// them are the solver's own trembling and what slows a piece that slides, μ·g·dt in a step: 0.20 at
/// the roughest, brick, μ 0.65 (DERIVED).
const LEAST_J: f32 = 3.0;
const LEAST_MPS: f32 = 0.4;
/// Resolution: how near a hull a piece is struck by it, and how near the ground it lands on that, m:
/// a step at 6 m/s is 0.19 m.
const AT_HULL_M: f32 = 0.18;
const AT_GROUND_M: f32 = 0.12;
/// Resolution: how far into a piece, or over it, a sole stands on it, m.
const SOLE_M: f32 = 0.1;
/// Resolution: a piece is dragged once it goes this fast over what bears it, m/s, with this share of
/// its weight on that.
const DRAGS: (f32, f32) = (0.15, 0.2);
/// Resolution: how much of what a piece rests on, and of what a hull has been losing, one step
/// counts for: what lasts is over 0.1 s and over 0.25 s (DERIVED).
const RESTS_FOLLOWS: f32 = 0.35;
const LOSS_FOLLOWS: f32 = 0.12;
/// Resolution: a tank that loses less in a step is not told from one on rough ground, J.
const RAMS_J: f32 = 1500.0;
/// Resolution: a sound this far under what was loudest just before is covered by it, dB, and how
/// fast that is forgotten, dB/s.
const COVERS_DB: f32 = 20.0;
const FORGETS_DB_S: f32 = 60.0;
/// Resolution: for a full pool a sound counts for this much less with every second it has played,
/// dB/s, so that of two as loud the older gives way.
const AGES_DB_S: f32 = 18.0;
/// Resolution: steps this far behind the last one shown were jumped over, not seen: 1 s of them.
const SEEN_TICKS: u32 = 32;

pub(super) fn plugin(app: &mut App) {
    app.add_message::<StepShown>()
        .add_message::<BreakShown>()
        .add_message::<CrumbLanded>()
        .init_resource::<Record>()
        .init_resource::<ShownFill>()
        .init_resource::<Heard>()
        .add_systems(Update, hear.after(ViewSet).before(beds::Follows));
    beds::plugin(app);
}

/// A piece, as its sound needs it.
struct Body {
    piece: AdmittedPiece,
    /// Its heaviest chunk's.
    stuff: Stuff,
    kg: f32,
    friction: f32,
    /// The share of its mass that has leaves on it, and their area.
    leafy: f32,
    leaves_m2: f32,
    /// From its middle to its farthest corner, m.
    reach: f32,
}

impl Body {
    fn of(piece: &Piece, construction: (Entity, &Breakage)) -> Self {
        let admitted = (piece.admitted(Some(construction)))
            .expect("a piece is dressed once it is admitted, by the construction it is of");
        let (kind, structure) = (&construction.1.kind, &construction.1.live.structure);
        let chunks = || admitted.chunks.iter().map(|&c| usize::from(c));
        let kg = |c: usize| structure.chunks[c].mass;
        let heaviest = (chunks())
            .max_by(|&one, &other| kg(one).total_cmp(&kg(other)))
            .expect("an admitted piece has chunks");
        let (mut leafy_kg, mut leaves_m2) = (0.0, 0.0);
        for c in chunks() {
            let m2 = kind.dressing().leaves_m2(c);
            if m2 > 0.0 {
                leafy_kg += kg(c);
                leaves_m2 += m2;
            }
        }
        let whole_kg: f32 = chunks().map(kg).sum();
        let corners = chunks().flat_map(|c| &kind.layout.blocks[c].points);
        Self {
            stuff: stuff_of(kind, heaviest),
            kg: whole_kg,
            friction: structure.chunks[heaviest].material.friction,
            leafy: leafy_kg / whole_kg,
            leaves_m2,
            reach: corners.fold(0.0, |far, corner| far.max(corner.distance(admitted.origin))),
            piece: admitted,
        }
    }

    /// Its chunks, and where `pose` puts the frame they are given in.
    fn at(&self, pose: Isometry3d) -> (Isometry3d, impl Iterator<Item = &Block>) {
        let blocks = &self.piece.kind.layout.blocks;
        (
            pose * Isometry3d::from_translation(-self.piece.origin),
            (self.piece.chunks.iter()).map(move |&c| &blocks[usize::from(c)]),
        )
    }
}

/// What chunk `c` is made of.
fn stuff_of(kind: &ConstructionKind, c: usize) -> Stuff {
    let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
    let substance = &kind.asset.materials[usize::from(element.material)];
    (mix().breaking.stuff.0.get(substance))
        .expect("the mix is refused unless every substance a construction is made of has a row")
        .0
}

/// A piece on the move.
struct Moving {
    body: Arc<Body>,
    way: Moved,
    mps: Vec3,
    /// How much of its weight lies on something, from 0 to 1.
    rests: f32,
}

/// A crushed chunk's rubble, for the belts that roll over it.
struct Crushed {
    of: Entity,
    stuff: Stuff,
    at: Vec3,
    reach: f32,
}

/// What is heard of the breaking, from step to step.
#[derive(Resource, Default)]
pub(super) struct Heard {
    /// The record's that it is of: another's starts over.
    generation: u32,
    /// The last step.
    tick: Option<u32>,
    bodies: EntityHashMap<Arc<Body>>,
    /// Every piece that moved in it.
    moving: EntityHashMap<Moving>,
    /// What each tank has been losing a step on what it touches, J.
    loses_j: EntityHashMap<f32>,
    crushed: Vec<Crushed>,
    /// Of branches that are dragged, and of those under belts.
    bends: HashMap<(Entity, bool), Bends>,
    gathering: Gathering,
    /// Since the last step.
    happened: Vec<Happened>,
    goes_on: EntityHashMap<GoesOn>,
    /// The loudest just before, dB at the ear, and when, s.
    loudest: Option<(f32, f32)>,
    wall_fell_s: Option<f32>,
}

/// A tank as it is drawn.
struct Hull<'a> {
    own: bool,
    kind: &'a Kind,
    pose: Isometry3d,
    way: Drove,
    steel: Vec<(&'a Collider, Isometry3d, ColliderAabb)>,
}

impl Hull<'_> {
    fn reach(&self) -> f32 {
        self.kind.body().contact_radius()
    }

    /// What it lost in the step, J.
    fn lost_j(&self) -> f32 {
        let [was, is] = self.way.mps;
        0.5 * self.kind.sheet().mass * (was * was - is * is)
    }

    /// Where it touches one of these blocks, which lie in `frame`.
    fn touches<'b>(
        &self,
        (frame, mut blocks): (Isometry3d, impl Iterator<Item = &'b Block>),
    ) -> Option<Vec3> {
        blocks.find_map(|block| {
            let centre = frame * block.center();
            let radius = (block.max - block.min).length() / 2.0 + AT_HULL_M;
            if centre.distance(self.pose.translation.into()) > self.reach() + radius {
                return None;
            }
            (self.steel.iter())
                .filter(|(.., bounds)| {
                    centre.distance(centre.clamp(bounds.min, bounds.max)) < radius
                })
                .find_map(|(steel, at, _)| {
                    let at_hull = |point| {
                        block.outside(frame.inverse_transform_point(point).into()) < AT_HULL_M
                    };
                    let (nearest, _) =
                        steel.project_point(at.translation.into(), at.rotation, centre, true);
                    at_hull(nearest).then_some(nearest)
                })
        })
    }

    /// `body` at `at` is near enough to lie on it.
    fn may_bear(&self, body: &Body, at: Vec3) -> bool {
        at.distance(self.pose.translation.into()) < self.reach() + body.reach
    }

    /// How fast it takes along what lies still on it at `at`, m/s.
    fn carries(&self, at: Vec3) -> Vec3 {
        let then = self.way.to * self.way.from.inverse() * at;
        (then - at) / TICK_S
    }

    /// The soles under its road wheels.
    fn soles(&self) -> impl Iterator<Item = Vec3> {
        let gear = self.kind.running_gear().geometry();
        ([Side::Left, Side::Right].into_iter())
            .flat_map(move |side| gear.stations.get(side))
            .map(move |station| {
                let sole = Vec3::new(station.centre.x, -gear.hull_rest_y, station.centre.z);
                self.pose * sole
            })
    }
}

/// What is drawn: the pieces, and what they may strike.
#[derive(SystemParam)]
struct Drawn<'w, 's> {
    pieces: Query<'w, 's, Lies<'static>>,
    constructions: Query<
        'w,
        's,
        (
            Entity,
            &'static Breakage,
            &'static Transform,
            Option<&'static ShownShape>,
        ),
        Without<Piece>,
    >,
    /// One whose rig still loads has no colliders, and touches nothing.
    tanks: Query<
        'w,
        's,
        (
            &'static Kind,
            &'static GlobalTransform,
            &'static RigidBodyColliders,
            Has<Controlled>,
        ),
        With<Tank>,
    >,
    steel: Query<
        'w,
        's,
        (
            &'static Collider,
            &'static CollisionLayers,
            &'static GlobalTransform,
        ),
    >,
    ground: Option<Res<'w, HeightGrid>>,
    rubble: Res<'w, ShownFill>,
    record: Res<'w, Record>,
}

/// A piece as it lies: only what is dressed has been admitted, and is this world's.
type Lies<'a> = (Entity, &'a Piece, &'a PieceDressed, &'a Transform);

impl Drawn<'_, '_> {
    /// The pieces there are in the step to `tick`. One that retires at its end is in others after it.
    fn lie(&self, tick: u32) -> impl Iterator<Item = Lies<'_>> {
        let since = move |then: u32| tick.wrapping_sub(then) as i32;
        (self.pieces.iter()).filter(move |(_, piece, ..)| {
            since(piece.born) >= 0 && piece.retired.is_none_or(|gone| since(gone) <= 0)
        })
    }

    /// The tanks that lost enough in `step` to have rammed something, and those `near` something,
    /// which is asked of each by its middle and its reach. The player's own is the first: of a piece
    /// between two hulls, it is the one they hear.
    fn hulls(&self, step: &StepShown, near: impl Fn(Vec3, f32) -> bool) -> Vec<Hull<'_>> {
        let mut hulls: Vec<_> = (step.tanks.iter())
            .filter_map(|&way| {
                // It may have left, or its rig still loads.
                let (kind, at, colliders, own) = self.tanks.get(way.tank).ok()?;
                let mut hull = Hull {
                    own,
                    kind,
                    pose: at.to_isometry(),
                    way,
                    steel: Vec::new(),
                };
                if ram_heard_j(hull.lost_j()) <= RAMS_J && !near(at.translation(), hull.reach()) {
                    return None;
                }
                let steel = colliders
                    .iter()
                    .filter_map(|part| self.steel.get(part).ok());
                hull.steel = steel
                    .filter(|(_, layers, _)| {
                        layers.memberships.has_all(Collides::Vehicle)
                            || layers.memberships.has_all(Collides::TrackSide)
                    })
                    .map(|(collider, _, at)| {
                        let at = at.to_isometry();
                        (
                            collider,
                            at,
                            collider.aabb(at.translation.into(), at.rotation, 0.0),
                        )
                    })
                    .collect();
                Some(hull)
            })
            .collect();
        hulls.sort_by_key(|hull| !hull.own);
        hulls
    }

    /// What stands still under one of these blocks that lies on it: the terrain, or crushed rubble on it.
    fn lies_on<'b>(
        &self,
        (frame, blocks): (Isometry3d, impl Iterator<Item = &'b Block>),
    ) -> Option<On> {
        let ground = self.ground.as_ref()?; // A world without terrain has neither.
        (blocks.flat_map(|block| &block.points)).find_map(|&point| {
            let at = frame * point;
            let (top, on) = match self.rubble.0.facet(at.xz()) {
                Some((top, _)) => (top, On::Hard),
                None => (ground.height_at(at.x, at.z), On::Earth),
            };
            (ground.contains_xz(at.x, at.z) && at.y - top < AT_GROUND_M).then_some(on)
        })
    }

    /// Chunk `c` of the construction `of` stood until the step to `tick`: what gave way in that one
    /// held whatever struck it, and may be drawn broken by now.
    fn stood(
        &self,
        (of, construction): (Entity, u16),
        (c, fate): (usize, Fate),
        tick: u32,
    ) -> bool {
        let before = |then: u32| tick.wrapping_sub(then) as i32 > 0;
        let mut births = (self.pieces.iter())
            .filter(|(_, piece, dressed, _)| {
                dressed.construction == of && piece.chunks.binary_search(&(c as u16)).is_ok()
            })
            .map(|(_, piece, ..)| piece.born)
            .peekable();
        match fate {
            Fate::Standing => true,
            Fate::Fallen => births.peek().is_some() && !births.any(before),
            Fate::Dust => {
                let mut since = (self.record.entries.iter().rev())
                    .take_while(|entry| !before(entry.tick))
                    .filter(|entry| entry.construction == construction);
                since.any(
                    |entry| matches!(entry.event, Cause::Dust(gone, _) if usize::from(gone) == c),
                ) && !births.any(before)
            }
        }
    }

    /// Where `hull` touches what stood until the step to `tick`, and which chunk of it.
    fn stood_against(&self, hull: &Hull, tick: u32) -> Option<(Entity, Stuff, Vec3)> {
        (self.constructions.iter()).find_map(|(root, breakage, at, shown)| {
            let (kind, frame) = (&breakage.kind, at.to_isometry());
            let (low, high) = kind.bounds();
            let off_m = (frame * low.midpoint(high)).distance(hull.pose.translation.into());
            if off_m > hull.reach() + low.distance(high) / 2.0 {
                return None;
            }
            (kind.layout.blocks.iter().enumerate()).find_map(|(c, block)| {
                let at = hull.touches((frame, std::iter::once(block)))?;
                let fate = shown.map_or(Fate::Standing, |shown| shown.0.fate[c]);
                self.stood((root, breakage.construction), (c, fate), tick)
                    .then(|| (root, stuff_of(kind, c), at))
            })
        })
    }
}

/// What is heard of a tank's loss on what it touches.
fn ram_heard_j(lost_j: f32) -> f32 {
    lost_j * mix().breaking.ram_heard.0.0
}

impl Heard {
    /// `None` once its construction has gone with its world.
    fn body(&mut self, (entity, piece, dressed, _): Lies<'_>, drawn: &Drawn) -> Option<Arc<Body>> {
        if let Some(body) = self.bodies.get(&entity) {
            return Some(body.clone());
        }
        let (root, breakage, ..) = drawn.constructions.get(dressed.construction).ok()?;
        let body = Arc::new(Body::of(piece, (root, breakage)));
        self.bodies.insert(entity, body.clone());
        Some(body)
    }

    /// `watts` of `power` at `at`, of the construction `of`, or the shell's burst, for a step.
    pub(super) fn goes_on(&mut self, of: Entity, power: Power, watts: f32, at: Vec3) {
        self.goes_on.entry(of).or_default().add(power, watts, at);
    }

    /// What has come down of the earth of the burst `of` and nobody has taken, J.
    #[cfg(test)]
    pub(super) fn went_on_j(&self, of: Entity) -> f32 {
        let earth = (self.goes_on.get(&of)).and_then(|goes_on| goes_on.of(Power::Earth));
        earth.map_or(0.0, |(watts, _)| watts * TICK_S)
    }

    /// `watts` that go into dragging `stuff` along for a step, this share of it `leafy`; `own` is by
    /// the player's own hull.
    fn drags(
        &mut self,
        of: Entity,
        (stuff, leafy, own): (Stuff, f32, bool),
        (watts, at): (f32, Vec3),
    ) {
        self.goes_on(of, Power::Dragged(stuff), watts, at);
        if own {
            self.goes_on(of, Power::AtHull(stuff), watts, at);
        }
        if stuff == Stuff::GreenTimber {
            self.goes_on(of, Power::Leaves, watts * leafy, at);
            self.goes_on(of, Power::Bark, watts * (1.0 - leafy), at);
        }
    }

    /// What broke, as the record has it.
    fn breaks(&mut self, broke: &[&BreakShown], drawn: &Drawn) {
        let broken: EntityHashSet = broke.iter().map(|shown| shown.construction).collect();
        // What broke before the first step is late, and not heard: any place will do.
        let lie: Vec<_> = (self.tick.into_iter())
            .flat_map(|tick| drawn.lie(tick))
            .filter(|(_, _, dressed, _)| broken.contains(&dressed.construction))
            .collect();
        for shown in broke {
            let Ok((of, breakage, at, _)) = drawn.constructions.get(shown.construction) else {
                continue; // Gone with its world since.
            };
            let (kind, structure) = (&breakage.kind, &breakage.live.structure);
            // Of the piece that has the chunk now, or of what stands.
            let frame = |c: usize| {
                let holds = |(_, piece, dressed, _): &&Lies<'_>| {
                    dressed.construction == of && piece.chunks.binary_search(&(c as u16)).is_ok()
                };
                (lie.iter().filter(holds))
                    .max_by_key(|(_, piece, ..)| piece.born)
                    .map_or(at.to_isometry(), |(.., dressed, at)| {
                        at.to_isometry() * Isometry3d::from_translation(-dressed.origin)
                    })
            };
            let (what, at, joules) = match shown.broke {
                Broke::Joint(j, gave) => {
                    let joint = &kind.layout.joints[j];
                    let stuff = stuff_of(kind, joint.a);
                    let what = match gave {
                        Gave::Cracked => What::Creaked(stuff),
                        Gave::Parted | Gave::PartedLater => What::Opened(stuff),
                    };
                    let at = frame(joint.a) * joint.centroid;
                    (what, at, opening_j(joint))
                }
                Broke::Chunk(c, lay, _) => {
                    let block = structure.block(c, &kind.layout.blocks);
                    let (stuff, at) = (stuff_of(kind, c), lay.translation.into());
                    self.crushed.push(Crushed {
                        of,
                        stuff,
                        at,
                        reach: (block.max - block.min).length() / 2.0,
                    });
                    (What::Opened(stuff), at, crushing_j(breakage, c))
                }
                Broke::Dust(c, _) => {
                    let at = frame(c) * structure.chunks[c].centroid;
                    let what = What::Opened(stuff_of(kind, c));
                    (what, at, crushing_j(breakage, c))
                }
                Broke::Hole(c, hole) => {
                    if shown.late() {
                        continue;
                    }
                    let (stuff, centroid) = (stuff_of(kind, c), kind.baked_centroid(c));
                    let (chunk, block) = (&structure.chunks[c], &kind.layout.blocks[c]);
                    let solid = hole.solid(centroid);
                    let took = (solid.takes(block, &breakage.lost_before(c, hole)))
                        .map_or(0.0, |(_, m3)| m3);
                    let mut crushed = 0.0;
                    if let Some((middle, m3)) = hole.crushed(centroid, block) {
                        crushed = m3;
                        self.happened.push(Happened {
                            what: What::Pierced(stuff),
                            to: of,
                            at: frame(c) * middle,
                            joules: m3 * chunk.material.crush,
                        });
                    }
                    // What was not crushed came out of its beds.
                    let share = (took - crushed).max(0.0) / chunk.volume;
                    let back = solid.from + solid.axis * f64::from(hole.long());
                    let joules = share * crushing_j(breakage, c);
                    (What::Opened(stuff), frame(c) * back.as_vec3(), joules)
                }
            };
            if !shown.late() {
                self.happened.push(Happened {
                    what,
                    to: of,
                    at,
                    joules,
                });
            }
        }
    }

    /// What the pieces and the tanks did in one step.
    fn step(&mut self, step: &StepShown, drawn: &Drawn, mut draw: impl FnMut() -> f32) {
        let follows =
            (self.tick.replace(step.tick)).is_some_and(|last| step.tick == last.wrapping_add(1));
        let mut before = std::mem::take(&mut self.moving);
        if !follows {
            // What went on in between is not known, nor so what any speed was.
            before.clear();
            self.loses_j.clear();
        }
        self.bodies.retain(|&piece, _| drawn.pieces.contains(piece));
        let lie: EntityHashMap<(Arc<Body>, Isometry3d)> = (drawn.lie(step.tick))
            .filter_map(|lies| Some((lies.0, (self.body(lies, drawn)?, lies.3.to_isometry()))))
            .collect();
        let moved: EntityHashSet = step.moved.iter().map(|way| way.piece).collect();
        let stopped = (before.iter())
            .filter(|(piece, _)| !moved.contains(*piece))
            .map(|(&piece, last)| {
                let (from, to) = (last.way.to, last.way.to);
                Moved { piece, from, to }
            });
        let ways: Vec<(Arc<Body>, Moved)> = (step.moved.iter().copied().chain(stopped))
            .filter_map(|way| Some((lie.get(&way.piece)?.0.clone(), way)))
            .collect();

        let hulls = drawn.hulls(step, |at, reach| {
            let near = |other: Vec3, reaches: f32| at.distance(other) < reach + reaches;
            (lie.values()).any(|(body, pose)| near(pose.translation.into(), body.reach))
                || (self.crushed.iter()).any(|crushed| near(crushed.at, crushed.reach))
        });
        let mut at_hulls: EntityHashMap<AtHull> = EntityHashMap::default();
        for (body, way) in ways {
            let mps = Vec3::from(way.to.translation - way.from.translation) / TICK_S;
            let mut rests = 0.0;
            if follows {
                let last = before.get(&way.piece);
                let was = last.map_or_else(|| inherits(&before, &body, &way), |last| last.mps);
                let speeds = (was, mps, last.map_or(0.0, |last| last.rests));
                rests = self.met(&body, &way, speeds, (&hulls, drawn), &mut at_hulls);
            }
            if mps != Vec3::ZERO {
                let moving = Moving {
                    body,
                    way,
                    mps,
                    rests,
                };
                self.moving.insert(way.piece, moving);
            }
        }
        let lasts = std::mem::take(&mut self.loses_j);
        for &Drove { tank, .. } in &step.tanks {
            let was = lasts.get(&tank).copied().unwrap_or_default();
            let hull = hulls.iter().find(|hull| hull.way.tank == tank);
            let loses = hull.map_or(0.0, |hull| {
                self.rolls_over(hull, &lie);
                let stood = (drawn, step.tick);
                self.rams(hull, 2.0 * was, at_hulls.get(&tank), stood)
            });
            self.loses_j
                .insert(tank, was + (loses - was) * LOSS_FOLLOWS);
        }
        self.branches(&mut draw);
    }

    /// What a piece met in a step in which its speed went from `was` to `mps`, `rests` of its weight
    /// on something before it. Gives how much is now.
    fn met(
        &mut self,
        body: &Body,
        way: &Moved,
        (was, mps, rests): (Vec3, Vec3, f32),
        (hulls, drawn): (&[Hull], &Drawn),
        at_hulls: &mut EntityHashMap<AtHull>,
    ) -> f32 {
        let (of, at) = (body.piece.construction, Vec3::from(way.from.translation));
        // What something did to it, but for bearing its weight.
        let mut struck = mps - was + Vec3::Y * G * TICK_S;
        struck.y -= struck.y.clamp(0.0, G * TICK_S);
        let joules = 0.5 * body.kg * struck.length_squared();
        let contact = struck.length() > LEAST_MPS && joules > LEAST_J;

        let carried = (1.0 + (mps.y - was.y) / (G * TICK_S)).clamp(0.0, 1.0);
        let rests = rests + (carried - rests) * RESTS_FOLLOWS;
        // Off the ground it lies on what it slides over least: what stands still, or a tank near it.
        let along = (hulls.iter())
            .filter(|hull| hull.may_bear(body, at) && drawn.lies_on(body.at(way.from)).is_none())
            .map(|hull| (mps - hull.carries(at)).xz().length())
            .fold(mps.xz().length(), f32::min);
        let drags = along > DRAGS.0 && rests > DRAGS.1;
        let touched = (contact || drags)
            .then(|| (hulls.iter()).find_map(|hull| Some((hull, hull.touches(body.at(way.from))?))))
            .flatten();
        if let Some((hull, at)) = touched {
            let felt = at_hulls.entry(hull.way.tank).or_insert(AtHull {
                of,
                stuff: body.stuff,
                at,
                carried_j: 0.0,
            });
            felt.carried_j += joules;
        }
        if contact {
            let on = match touched {
                Some((hull, _)) => On::Hull { own: hull.own },
                None => drawn.lies_on(body.at(way.from)).unwrap_or(On::Hard),
            };
            let what = What::Struck {
                stuff: body.stuff,
                on,
                leafy: body.leafy > 0.0,
            };
            self.happened.push(Happened {
                what,
                to: of,
                at,
                joules,
            });
        }
        if drags {
            let watts = body.friction * body.kg * G * rests * along;
            let own = touched.is_some_and(|(hull, _)| hull.own);
            self.drags(of, (body.stuff, body.leafy, own), (watts, at));
            self.goes_on.entry(of).or_default().dragged_at(along);
        }
        if body.leaves_m2 > 0.0 {
            // The air's drag on every leaf, broadside.
            let air_kg_m3 = PhysicalLaws::shipped().air_density as f32;
            let watts = 0.5 * air_kg_m3 * body.leaves_m2 * mps.length().powi(3);
            self.goes_on(of, Power::Air, watts, at);
        }
        rests
    }

    /// What a tank loses on what it touches, but for what it gave the pieces: a blow, as far as it is
    /// over what `lasts`. What `stood` may take all of it. A loose piece, so much lighter than a tank,
    /// has as much crushed as it is given, m·Δv²/2 (DERIVED): the rest the tank lost by itself, in a
    /// change of gear or uphill. Gives all that is heard of it, J.
    fn rams(
        &mut self,
        hull: &Hull,
        lasts: f32,
        at_hull: Option<&AtHull>,
        (drawn, tick): (&Drawn, u32),
    ) -> f32 {
        let carried_j = at_hull.map_or(0.0, |felt| felt.carried_j);
        let left_j = (hull.lost_j() - carried_j).max(0.0);
        let stood = (ram_heard_j(left_j) > RAMS_J)
            .then(|| drawn.stood_against(hull, tick))
            .flatten();
        let ((of, stuff, at), lost_j) = match (stood, at_hull) {
            (Some(stood), _) => (stood, left_j),
            (None, Some(felt)) => ((felt.of, felt.stuff, felt.at), left_j.min(carried_j)),
            (None, None) => return 0.0,
        };
        let joules = ram_heard_j(lost_j);
        if joules - lasts > RAMS_J {
            let what = What::Struck {
                stuff,
                on: On::Hull { own: hull.own },
                leafy: false,
            };
            self.happened.push(Happened {
                what,
                to: of,
                at,
                joules: joules - lasts,
            });
        }
        let watts = joules.min(lasts) / TICK_S;
        self.drags(of, (stuff, 0.0, hull.own), (watts, at));
        joules
    }

    /// What lies under a tank's belts.
    fn rolls_over(&mut self, hull: &Hull, lie: &EntityHashMap<(Arc<Body>, Isometry3d)>) {
        let mut soles: Vec<(Vec3, Option<(Entity, Stuff)>)> =
            hull.soles().map(|sole| (sole, None)).collect();
        let near =
            |at: Vec3, reach: f32| at.distance(hull.pose.translation.into()) < hull.reach() + reach;
        for crushed in (self.crushed.iter()).filter(|crushed| near(crushed.at, crushed.reach)) {
            for (sole, on) in &mut soles {
                if sole.distance(crushed.at) < crushed.reach {
                    *on = Some((crushed.of, crushed.stuff));
                }
            }
        }
        for (body, pose) in lie.values() {
            if !near(pose.translation.into(), body.reach) {
                continue;
            }
            let (frame, blocks) = body.at(*pose);
            let blocks: Vec<&Block> = blocks.collect();
            for (sole, on) in soles.iter_mut().filter(|(_, on)| on.is_none()) {
                let sole = frame.inverse_transform_point(*sole).into();
                if blocks.iter().any(|block| block.outside(sole) < SOLE_M) {
                    *on = Some((body.piece.construction, body.stuff));
                }
            }
        }
        let share = 1.0 / soles.len() as f32;
        let kg = hull.kind.sheet().mass;
        let [_, mps] = hull.way.mps;
        let watts = share * kg * G * mps * mix().breaking.rubble_costs.0.0;
        for (at, on) in soles {
            if let Some((of, stuff)) = on {
                self.goes_on(of, Power::Rolled(stuff), watts, at);
            }
        }
    }

    /// The branches that the step's work broke.
    fn branches(&mut self, draw: &mut impl FnMut() -> f32) {
        let laws = &mix().breaking.snaps_by.0;
        for (&of, site) in &self.goes_on {
            let green = Stuff::GreenTimber;
            for (under_belts, power) in [Power::Dragged(green), Power::Rolled(green)]
                .into_iter()
                .enumerate()
            {
                let Some((watts, at)) = site.of(power) else {
                    continue;
                };
                let bends = self.bends.entry((of, under_belts == 1)).or_default();
                let snapped = bends.by(watts * TICK_S, &laws[under_belts], &mut *draw);
                self.happened
                    .extend(snapped.into_iter().map(|joules| Happened {
                        what: What::Snapped,
                        to: of,
                        at,
                        joules,
                    }));
            }
        }
    }
}

/// What a tank's hull touched in a step.
struct AtHull {
    of: Entity,
    stuff: Stuff,
    at: Vec3,
    /// What it gave the pieces.
    carried_j: f32,
}

/// The speed a piece has as it begins: that of the one it was part of, or none, of a wall that stood.
fn inherits(before: &EntityHashMap<Moving>, body: &Body, way: &Moved) -> Vec3 {
    let c = &body.piece.chunks[0];
    (before.values())
        .find(|last| {
            let whole = &last.body.piece;
            whole.construction == body.piece.construction && whole.chunks.binary_search(c).is_ok()
        })
        .map_or(Vec3::ZERO, |last| {
            let at = way.from.translation;
            let was = last.way.from * last.way.to.inverse_transform_point(at);
            Vec3::from(at - was) / TICK_S
        })
}

/// What opening a joint takes, J; nothing of two that only lie on each other.
fn opening_j(joint: &Joint) -> f32 {
    (joint.planes(joint.normal.as_dvec3()).iter())
        .map(|plane| joint.area * plane.share as f32 * plane.seam.fracture_energy)
        .sum()
}

/// What opening every joint in a chunk laid of units takes, J. Of any other, all it took is in the
/// joints about it.
fn crushing_j(breakage: &Breakage, c: usize) -> f32 {
    let material = &breakage.live.structure.chunks[c].material;
    let sections = breakage.sections(c).map(|(_, sections)| sections);
    (sections.zip(material.units)).map_or(0.0, |(sections, units)| {
        sections.work(material, units) as f32
    })
}

/// Takes in what is shown since the last picture, and sounds every step of it.
#[expect(
    clippy::too_many_arguments,
    reason = "the one system of what breaks: its state, three kinds of news, what is drawn, the ears, the view and the two ways to sound"
)]
fn hear(
    mut heard: ResMut<Heard>,
    mut steps: MessageReader<StepShown>,
    mut breaks: MessageReader<BreakShown>,
    mut crumbs: MessageReader<CrumbLanded>,
    drawn: Drawn,
    ears: Query<&GlobalTransform, With<SpatialListener3D>>,
    view: Res<SightMode>,
    mut hands: Hands,
    mut beds: Told,
) {
    let heard = &mut *heard;
    if heard.generation != drawn.record.generation {
        // A new world, or the next ledger, whose breaks are presented again from its start.
        *heard = Heard {
            generation: drawn.record.generation,
            ..default()
        };
    }
    let broke: Vec<_> = breaks.read().collect();
    if !broke.is_empty() {
        heard.breaks(&broke, &drawn);
    }
    for landed in crumbs.read() {
        let (of, c) = landed.of;
        let Ok((_, breakage, ..)) = drawn.constructions.get(of) else {
            continue; // Gone with its world since.
        };
        let power = Power::Landed(stuff_of(&breakage.kind, c));
        heard.goes_on(of, power, landed.joules / TICK_S, landed.at);
    }
    let steps: Vec<_> = steps.read().collect();
    let Some(last) = steps.last() else {
        return;
    };
    let ears = (ears.single())
        .expect("the player's camera wears the one pair of ears")
        .translation();
    for step in &steps {
        if last.tick.wrapping_sub(step.tick) > SEEN_TICKS {
            continue;
        }
        heard.step(step, &drawn, || hands.rng.next_f32());
        let mut fresh = std::mem::take(&mut heard.happened);
        fresh.retain(|one| one.joules > 0.0);
        for done in heard.gathering.take(fresh) {
            if heard.gathering.is_a_blow(&done, step.tick, TICK_S) {
                heard.say(&done, (step.tick, ears, *view), &mut hands);
            } else if let What::Struck { stuff, on, leafy } = done.what {
                // What is no blow goes on.
                let (watts, leafy) = (done.joules / TICK_S, f32::from(leafy));
                match on {
                    On::Hull { own } => {
                        heard.drags(done.to, (stuff, leafy, own), (watts, done.at));
                    }
                    On::Earth | On::Hard => {
                        heard.goes_on(done.to, Power::Landed(stuff), watts, done.at);
                    }
                }
            }
        }
        beds.take(std::mem::take(&mut heard.goes_on));
    }
}

/// One recording of something that happened.
pub(super) struct Sound {
    crash: &'static Crash,
    takes: Which,
    /// Besides what the energy makes of it.
    pub(super) db: f32,
    speed: f32,
    pub(super) after_s: f32,
    highest_hz: f32,
    /// Heard, whatever is louder: it lies where nothing else does.
    stands_out: bool,
}

impl Sound {
    pub(super) fn of(crash: &'static Crash, takes: Which) -> Self {
        Self {
            crash,
            takes,
            db: 0.0,
            speed: 1.0,
            after_s: 0.0,
            highest_hz: f32::INFINITY,
            stands_out: false,
        }
    }

    fn standing_out(self) -> Self {
        Self {
            stands_out: true,
            ..self
        }
    }

    /// A piece of `stuff` struck with so much.
    pub(super) fn struck(crash: &'static Crash, stuff: Stuff, joules: f32) -> Self {
        let (takes, speed) = law::struck(stuff, joules, &mix().breaking.sizes.0);
        Self {
            speed,
            ..Self::of(crash, takes)
        }
    }

    pub(super) fn is_heard(&self, joules: f32) -> bool {
        self.crash.heard(joules)
    }

    /// How loud this one of a size is before its way and its seat, dB.
    fn leaves_db(&self, size: f32, hands: &mut Hands) -> f32 {
        let strays_db = mix().breaking.strays_db.0.0 * hands.rng.range(-1.0, 1.0);
        self.crash.grown_db(size) + self.db + strays_db
    }

    /// Sounds what `joules` at `place` do in [`Self::after_s`], whatever else breaks there.
    pub(super) fn play(self, joules: f32, place: &Place, hands: &mut Hands) {
        let size = mix().breaking.size(joules);
        let db = self.leaves_db(size, hands);
        let after_s = place.way_s() + self.after_s;
        self.play_as((size, db, after_s), place, hands);
    }

    fn play_as(self, (size, db, after_s): (f32, f32, f32), place: &Place, hands: &mut Hands) {
        let law = &mix().breaking;
        let wanders = 1.0 + law.wanders.0.0 * hands.rng.range(-1.0, 1.0);
        let mut voice = hands.take(Layer::Breaking, self.takes);
        voice.speed = self.crash.paced(size) * self.speed * wanders;
        voice.after_s = after_s;
        voice.outlasts_s = place.at_ear_db(self.crash, db) / AGES_DB_S;
        let hz = (mix().air_dulls_hz_m.0.0 / place.off_m).min(self.highest_hz);
        let placed = placed(law.near_m.0.0, law.far_falls.0.0);
        let effects = seated(placed, self.crash.seats, (db, hz), place.view);
        hands.play(voice, (Transform::from_translation(place.at), effects));
    }
}

/// Where something sounds, and where the player hears it from.
pub(super) struct Place {
    at: Vec3,
    off_m: f32,
    view: SightMode,
}

impl Place {
    pub(super) fn new(at: Vec3, ears: Vec3, view: SightMode) -> Self {
        let off_m = at.distance(ears).max(mix().breaking.near_m.0.0);
        Self { at, off_m, view }
    }

    fn way_s(&self) -> f32 {
        self.off_m / mix().gun.sound_speed_mps.0.0
    }

    /// What the way and the seat leave of a sound that starts at `db`.
    fn at_ear_db(&self, crash: &Crash, db: f32) -> f32 {
        let law = &mix().breaking;
        let falls_db = -20.0 * law.far_falls.0.0 * (self.off_m / law.near_m.0.0).log10();
        db + falls_db + crash.seats.of(self.view).0
    }
}

/// What matter that came apart sounds like. A green trunk tears, and cracks on.
fn opened(stuff: Stuff, joules: f32, mut draw: impl FnMut() -> f32) -> Vec<Sound> {
    let law = &mix().breaking;
    let [masonry, timber, green] = &law.opens.0;
    let on = &law.splits_on.0;
    let mut sounds = match stuff {
        Stuff::Masonry => return vec![Sound::of(masonry, |clips| &mut clips.brick_small)],
        Stuff::Timber => return vec![Sound::of(timber, |clips| &mut clips.timber_crack)],
        Stuff::GreenTimber => vec![
            Sound::of(green, |clips| &mut clips.trunk_crack),
            Sound {
                after_s: on.tears_after_s.0,
                ..Sound::of(&on.tears, |clips| &mut clips.trunk_tears)
            },
        ],
    };
    let whole = (joules / on.whole_j.0).min(1.0);
    let many = law::between(on.how_many, whole).round();
    for nth in 0..many as usize {
        let gone = ((nth as f32 + draw()) / many).powf(on.gaps_grow.0);
        sounds.push(Sound {
            db: -on.falls_db.0 * gone * draw(),
            speed: 1.0 + on.quickens.0 * gone,
            after_s: on.tears_after_s.0 + law::between(on.over_s, whole) * gone,
            ..Sound::of(&on.cracks, |clips| &mut clips.trunk_cracks_on)
        });
    }
    sounds
}

impl Heard {
    /// The recordings that one thing is played with, at `now_s`.
    fn sounds(&mut self, done: &Happened, now_s: f32, draw: impl FnMut() -> f32) -> Vec<Sound> {
        let law = &mix().breaking;
        let [masonry_creaks, timber_creaks] = &law.creaks.0;
        match done.what {
            What::Opened(stuff) => opened(stuff, done.joules, draw),
            What::Creaked(Stuff::Masonry) => {
                vec![Sound::of(masonry_creaks, |clips| &mut clips.brick_small)]
            }
            What::Creaked(Stuff::Timber) => {
                vec![Sound::of(timber_creaks, |clips| &mut clips.timber_creak)]
            }
            // It is heard to split.
            What::Creaked(Stuff::GreenTimber) => Vec::new(),
            What::Pierced(stuff) => {
                let out: Which = match stuff {
                    Stuff::Masonry => |clips| &mut clips.brick_large,
                    Stuff::Timber | Stuff::GreenTimber => |clips| &mut clips.timber_crack,
                };
                vec![
                    Sound::of(&law.pierces.0, |clips| &mut clips.crack),
                    Sound::of(&law.thrown_out.0, out),
                ]
            }
            What::Snapped => {
                let takes: Which = if done.joules > law.sizes.0.branch_j.0 {
                    |clips| &mut clips.branch_large
                } else {
                    |clips| &mut clips.branch_small
                };
                vec![Sound::of(&law.snaps.0, takes).standing_out()]
            }
            What::Struck { stuff, on, leafy } => {
                let mut sounds = self.strikes(stuff, on, done.joules, now_s);
                if on == On::Earth {
                    let (db, hz) = law.on_earth.0;
                    for sound in &mut sounds {
                        (sound.db, sound.highest_hz) = (sound.db + db.0, hz.0);
                    }
                    sounds.push(Sound::of(&law.earth.0, |clips| &mut clips.on_earth));
                }
                if leafy {
                    sounds.push(Sound::of(&law.crown.0, |clips| &mut clips.crown_lands));
                }
                let weight = Sound::of(&law.weight.0, |clips| &mut clips.weight_lands);
                sounds.push(weight.standing_out());
                if on == (On::Hull { own: true }) {
                    let thud = Sound::of(&law.thud.0, |clips| &mut clips.hull_thud);
                    let clank = Sound::of(&law.clank.0, |clips| &mut clips.hull_clank);
                    sounds.extend([thud.standing_out(), clank.standing_out()]);
                }
                sounds
            }
        }
    }

    /// The matter's own part of a blow.
    fn strikes(&mut self, stuff: Stuff, on: On, joules: f32, now_s: f32) -> Vec<Sound> {
        let law = &mix().breaking;
        let crash = match on {
            On::Hull { own: true } => &law.strikes_own_hull.0,
            On::Hull { own: false } | On::Earth | On::Hard => &law.strikes.0,
        };
        let sizes = &law.sizes.0;
        let wall = law::is_a_wall(stuff, joules, sizes);
        let rests_s = sizes.wall_rests_s.0;
        let rests = (self.wall_fell_s).is_some_and(|fell_s| now_s - fell_s < rests_s);
        if wall && !rests {
            self.wall_fell_s = Some(now_s);
            return vec![
                Sound::of(crash, |clips| &mut clips.brick_wall),
                Sound {
                    db: sizes.with_a_wall_db.0,
                    ..Sound::of(crash, |clips| &mut clips.brick_large)
                },
            ];
        }
        vec![Sound::struck(crash, stuff, joules)]
    }

    /// Sounds one thing that happened up to a step ago, as loud and as deep as its energy makes it.
    fn say(
        &mut self,
        done: &Happened,
        (tick, ears, view): (u32, Vec3, SightMode),
        hands: &mut Hands,
    ) {
        let (size, place) = (
            mix().breaking.size(done.joules),
            Place::new(done.at, ears, view),
        );
        // It has waited a step for what might join it, and happened somewhere in its own.
        let waited_s = TICK_S * hands.rng.next_f32();
        let arrives_s = (place.way_s() - waited_s).max(0.0);
        let now_s = tick as f32 * TICK_S;
        for sound in self.sounds(done, now_s, || hands.rng.next_f32()) {
            if !sound.is_heard(done.joules) {
                continue;
            }
            let after_s = arrives_s + sound.after_s;
            let db = sound.leaves_db(size, hands);
            if !sound.stands_out {
                let (at_ear_db, at_s) = (place.at_ear_db(sound.crash, db), now_s + after_s);
                let covers_db = self.loudest.map_or(f32::NEG_INFINITY, |(db, then_s)| {
                    db - (at_s - then_s).max(0.0) * FORGETS_DB_S
                });
                if at_ear_db < covers_db - COVERS_DB {
                    continue;
                }
                if at_ear_db > covers_db {
                    self.loudest = Some((at_ear_db, at_s));
                }
            }
            sound.play_as((size, db, after_s), &place, hands);
        }
    }
}

#[cfg(test)]
mod tests {
    use avian3d::prelude::{ColliderOf, LayerMask, RigidBody};
    use bevy::ecs::system::RunSystemOnce;

    use super::super::studio::{Studio, peak, peaks};
    use super::*;
    use crate::battle_mode::Lineup;
    use crate::construction::breakage::Entry;
    use crate::construction::tests::shipped_house;

    /// A house over flat ground, and what is heard of it step by step.
    struct Yard {
        world: World,
        house: Entity,
        tick: u32,
    }

    impl Yard {
        fn new() -> Self {
            let mut world = World::new();
            world.init_resource::<Heard>();
            world.init_resource::<Record>();
            world.init_resource::<ShownFill>();
            world.insert_resource(super::super::hill::tests::ground(&[]));
            let house = (Breakage::new(shipped_house(), 0), Transform::default());
            let house = world.spawn(house).id();
            let tick = 100;
            Self { world, house, tick }
        }

        fn house(&self) -> &Breakage {
            self.world.get(self.house).unwrap()
        }

        fn piece(&mut self, chunks: &[u16]) -> Entity {
            let piece = Piece {
                construction: 0,
                chunks: chunks.to_vec(),
                born: self.tick,
                retired: None,
            };
            let admitted = piece.admitted(Some((self.house, self.house()))).unwrap();
            let dressed = PieceDressed {
                construction: self.house,
                view: Entity::PLACEHOLDER,
                origin: admitted.origin,
            };
            let lies = Transform::from_translation(admitted.origin);
            self.world.spawn((piece, dressed, lies)).id()
        }

        /// A tank whose hull is a box about `at`.
        fn tank(&mut self, at: Vec3) -> Entity {
            let kind = (Lineup::of_every_shipped_kind().kinds().next())
                .unwrap()
                .share();
            let at = GlobalTransform::from_translation(at);
            let tank = (Tank, Controlled, kind, at, RigidBody::Static);
            let tank = self.world.spawn(tank).id();
            self.world.spawn((
                Collider::cuboid(3.0, 2.0, 6.0),
                CollisionLayers::new([Collides::Vehicle], LayerMask::ALL),
                at,
                ColliderOf { body: tank },
            ));
            tank
        }

        /// What happened in the next step, in which each piece went from the one place to the other.
        fn step(&mut self, moved: &[(Entity, Vec3, Vec3)]) -> Vec<Happened> {
            self.drives(moved, &[])
        }

        /// The same with tanks.
        fn drives(&mut self, moved: &[(Entity, Vec3, Vec3)], tanks: &[Drove]) -> Vec<Happened> {
            self.tick += 1;
            let pose = |at: Vec3| Isometry3d::from_translation(at);
            let step = StepShown {
                tick: self.tick,
                moved: (moved.iter())
                    .filter_map(|&(piece, from, to)| Moved::of(piece, pose(from), pose(to)))
                    .collect(),
                tanks: tanks.to_vec(),
            };
            (self.world)
                .run_system_once(move |mut heard: ResMut<Heard>, drawn: Drawn| {
                    heard.step(&step, &drawn, || 0.5);
                    std::mem::take(&mut heard.happened)
                })
                .unwrap()
        }

        fn kg(&self, piece: Entity) -> f32 {
            self.world.resource::<Heard>().bodies[&piece].kg
        }
    }

    /// WHAT STOPS A PIECE IS HEARD WITH THE ENERGY IT TOOK, ONCE, and a piece that only falls is not
    /// heard. Everything a player tells a brick from a wall by comes from this one number. Mutants:
    /// gravity taken for a blow, a stop that names no piece missed, a blow in every step it lies, its
    /// weight counted with one, with which what a tank carries knocks at every bump.
    #[test]
    fn a_blow_has_the_energy_it_took() {
        let mut yard = Yard::new();
        let piece = yard.piece(&[0]);
        let (mut at, mut mps) = (Vec3::Y * 50.0, 5.0);
        for _ in 0..8 {
            mps += G * TICK_S;
            let to = at - Vec3::Y * mps * TICK_S;
            assert_eq!(yard.step(&[(piece, at, to)]), []);
            at = to;
        }
        let [blow] = yard.step(&[])[..] else {
            panic!("one blow");
        };
        let ought = 0.5 * yard.kg(piece) * mps.powi(2);
        assert!(
            (blow.joules / ought - 1.0).abs() < 0.01,
            "{blow:?}, {ought}"
        );
        assert!(
            matches!(blow.what, What::Struck { on: On::Hard, .. }),
            "{blow:?}"
        );
        assert_eq!(yard.step(&[]), []);
        // What it lies on goes over a bump, at 0.3 m/s.
        assert_eq!(yard.step(&[(piece, at, at + Vec3::Y * 0.3 * TICK_S)]), []);
    }

    /// A PIECE THAT SLIDES TO A STOP IS NOT STRUCK, on the roughest matter a building is made of: what
    /// slows it is heard to grind. A mutant that takes its weight, or its friction, for a blow knocks
    /// at every step of a wall that slides.
    #[test]
    fn a_piece_that_slides_to_a_stop_is_not_struck() {
        let mut yard = Yard::new();
        let piece = yard.piece(&[0]);
        let roughest = (yard.house().live.structure.chunks.iter())
            .map(|chunk| chunk.material.friction)
            .fold(0.0, f32::max);
        assert!(roughest > 0.0);
        let (mut at, mut mps) = (Vec3::Y * 50.0, 0.0);
        assert_eq!(yard.step(&[]), []);
        // It is set going by a blow, and slides from the next step on.
        for step in 0.. {
            mps = if step == 0 {
                3.0
            } else {
                mps - roughest * G * TICK_S
            };
            if mps <= 0.0 {
                break;
            }
            let to = at + Vec3::X * mps * TICK_S;
            assert_eq!(yard.step(&[(piece, at, to)]).len(), usize::from(step == 0));
            at = to;
        }
        assert_eq!(yard.step(&[]), []);
    }

    /// WHAT NOBODY SAW MAKES NO SOUND: of a piece that lies still after steps that were jumped over,
    /// no one knows when it stopped. A mutant that holds the last speed over the gap is a wall that
    /// falls with one bang after every hitch.
    #[test]
    fn a_gap_makes_no_blow() {
        let mut yard = Yard::new();
        let piece = yard.piece(&[0]);
        for step in 0..3 {
            let x = |step: i32| Vec3::new(step as f32, 50.0, 0.0);
            yard.step(&[(piece, x(step), x(step + 1))]);
        }
        yard.tick += 3;
        assert_eq!(yard.step(&[]), []);
        assert_eq!(yard.step(&[]), []);
    }

    /// A PIECE THAT BREAKS UP IN THE AIR IS NOT STRUCK BY IT: its parts go on as fast as it went. A
    /// mutant that starts them from rest gives a falling wall a blow of its whole energy where
    /// nothing is.
    #[test]
    fn a_part_goes_on_as_its_whole_did() {
        let mut yard = Yard::new();
        let whole = yard.piece(&[0, 1]);
        let x = |step: i32| Vec3::new(0.2 * step as f32, 50.0, 0.0);
        for step in 0..3 {
            yard.step(&[(whole, x(step), x(step + 1))]);
        }
        yard.world.get_mut::<Piece>(whole).unwrap().retired = Some(yard.tick);
        let part = yard.piece(&[1]);
        assert_eq!(yard.step(&[(part, x(3), x(4))]), []);
    }

    /// A TANK IS HEARD TO RAM WHAT IT TOUCHES, by what it lost and did not give the pieces it struck, on
    /// a loose one by no more than it gave that. Mutants: a blow for every braked tank; a loss counted
    /// whole beside what a piece carries off; one counted whole on a beam dragged along, with which
    /// each change of gear is a blow.
    #[test]
    fn a_tank_is_heard_to_ram_what_it_touches() {
        let hull = On::Hull { own: true };
        let struck = |blow: &Happened| matches!(blow.what, What::Struck { on, .. } if on == hull);
        // Of what the tank loses: how much it gives a piece it pushes, and how much is heard besides.
        let (wall, loose, open) = ((0.0, 0.0), (200.0, 200.0), (0.0, 200.0));
        for (places, gives, rams) in [
            (wall, 0.0, 1.0),
            (wall, 0.5, 0.5),
            (loose, 0.0, 0.0),
            (loose, 0.25, 0.25),
            (open, 0.0, 0.0),
        ] {
            let (piece_m, tank_m) = places;
            let mut yard = Yard::new();
            let piece = yard.piece(&[0]);
            let block = &yard.house().kind.layout.blocks[0];
            let beside = Vec3::X * ((block.max.x - block.min.x) / 2.0 + 1.5);
            let at = block.center() + beside + Vec3::X * tank_m;
            let mut pose = yard.world.get_mut::<Transform>(piece).unwrap();
            pose.translation.x += piece_m;
            let lies = pose.translation;
            let tank = yard.tank(at);
            let drove = |mps| {
                let from = Isometry3d::from_translation(at);
                Drove {
                    tank,
                    from,
                    to: from,
                    mps,
                }
            };
            // Fixture: a tank that goes at 4 m/s, and pushes a piece along at 1 m/s, loses 60 kJ.
            let kg = yard.world.get::<Kind>(tank).unwrap().sheet().mass;
            let (was, lost_j) = (4.0_f32, 60_000.0);
            let is = (was * was - 2.0 * lost_j / kg).sqrt();
            let goes = |mps: f32| [(piece, lies, lies + Vec3::X * mps * TICK_S)];
            for _ in 0..4 {
                yard.drives(&goes(1.0), &[drove([was, was])]);
            }
            let mps = 1.0 + (2.0 * gives * lost_j / yard.kg(piece)).sqrt();
            let blows = yard.drives(&goes(mps), &[drove([was, is])]);
            assert!(blows.iter().all(struck), "{blows:?}");
            let heard = blows.last().map_or(0.0, |blow| blow.joules);
            let ought = ram_heard_j(rams * lost_j);
            assert!((heard - ought).abs() <= 0.02 * ought, "{blows:?}, {ought}");
            assert_eq!(
                blows.len(),
                usize::from(gives > 0.0) + usize::from(rams > 0.0)
            );
        }
    }

    /// WHAT GIVES WAY UNDER A TANK HELD IT UNTIL THEN, and is heard to: the picture that tells of the
    /// step may show it broken already, and always does offline. Mutants: what stands after the step
    /// asked, with which the blow that breaks a wall is lost; all that ever stood, with which a tank
    /// that slows in a gap rams the wall that was there.
    #[test]
    fn what_gives_way_under_a_tank_held_it() {
        for (fate, ago, held) in [
            (Fate::Fallen, 0, true),
            (Fate::Fallen, 1, false),
            (Fate::Dust, 0, true),
            (Fate::Dust, 1, false),
        ] {
            let mut yard = Yard::new();
            let at = yard.house().kind.layout.blocks[0].center();
            let tank = yard.tank(at);
            // The step to come is the one it is told of.
            let gone = yard.tick + 1 - ago;
            let mut shape = yard.house().shape();
            shape.fate[0] = fate;
            // Fixture: a tank as large as the wall may touch no other chunk.
            for other in &mut shape.fate[1..] {
                *other = Fate::Dust;
            }
            if fate == Fate::Fallen {
                let piece = yard.piece(&[0]);
                yard.world.get_mut::<Piece>(piece).unwrap().born = gone;
            } else {
                let (construction, event) = (0, Cause::Dust(0, [0; 3]));
                yard.world.resource_mut::<Record>().entries.push(Entry {
                    construction,
                    event,
                    tick: gone,
                });
            }
            yard.world.entity_mut(yard.house).insert(ShownShape(shape));
            let stays = Isometry3d::from_translation(at);
            let drove = |mps| Drove {
                tank,
                from: stays,
                to: stays,
                mps,
            };
            let blows = yard.drives(&[], &[drove([4.0, 3.0])]);
            assert_eq!(blows.len(), usize::from(held), "{fate:?}, {ago}: {blows:?}");
        }
    }

    /// OF A PIECE BETWEEN TWO TANKS THE PLAYER HEARS THEIR OWN, whichever is told of first: the steel
    /// about them is heard for it alone. A mutant that gives it to the first leaves their hull silent.
    #[test]
    fn a_piece_between_two_hulls_strikes_the_players_own() {
        for own in [0, 1] {
            let mut yard = Yard::new();
            let piece = yard.piece(&[0]);
            let lies = yard.world.get::<Transform>(piece).unwrap().translation;
            let tanks = [yard.tank(lies), yard.tank(lies)];
            (yard.world.entity_mut(tanks[1 - own])).remove::<Controlled>();
            let stays = Isometry3d::from_translation(lies);
            let drove = tanks.map(|tank| Drove {
                tank,
                from: stays,
                to: stays,
                mps: [0.0; 2],
            });
            yard.drives(&[], &drove);
            let blows = yard.drives(&[(piece, lies, lies + Vec3::X * 3.0 * TICK_S)], &drove);
            let [What::Struck { on, .. }] =
                blows.iter().map(|blow| blow.what).collect::<Vec<_>>()[..]
            else {
                panic!("one blow: {blows:?}");
            };
            assert_eq!(on, On::Hull { own: true });
        }
    }

    /// WHAT A TANK CARRIES IS HEARD TO SLIDE AS FAST AS IT SLIDES OVER THE TANK, WHAT IT PUSHES OVER
    /// THE GROUND AS FAST AS IT GOES. Mutants: a piece's speed in the world, with which a roof on the
    /// deck grinds for as long as the tank drives; a tank's speed at its middle, with which one far
    /// from that grinds as the tank turns; one that hangs low before the bow taken for pushed; one
    /// taken for carried that lies on the ground, with which a wall before the bow makes no sound.
    #[test]
    fn what_a_tank_carries_slides_over_the_tank_and_what_it_pushes_over_the_ground() {
        for (off_ground_m, slides_mps) in [(2.0, 0.0), (2.0, 1.0), (0.3, 0.0), (0.0, 0.0)] {
            let mut yard = Yard::new();
            let piece = yard.piece(&[0]);
            // Fixture: a tank that goes at 5 m/s and turns half a radian a second, and a piece two
            // metres before its middle, this far over the ground.
            let ground_m = (yard.world.resource::<HeightGrid>()).height_at(0.0, 2.0);
            let from = Isometry3d::from_xyz(0.0, ground_m + 1.0, 0.0);
            let to = Isometry3d::new(
                Vec3::new(5.0 * TICK_S, ground_m + 1.0, 0.0),
                Quat::from_rotation_y(0.5 * TICK_S),
            );
            let tank = yard.tank(from.translation.into());
            let middle = yard.world.get::<Transform>(piece).unwrap().translation;
            let low_m = middle.y - yard.house().kind.layout.blocks[0].min.y;
            let lies = Vec3::new(0.0, ground_m + off_ground_m + low_m, 2.0);
            let then = to * from.inverse() * lies + Vec3::X * slides_mps * TICK_S;
            let mut pose = yard.world.get_mut::<Transform>(piece).unwrap();
            *pose = Transform::from_translation(lies);
            let mps = [5.0, 5.0];
            let drove = Drove {
                tank,
                from,
                to,
                mps,
            };
            // The last of so many steps that its whole weight has come to rest.
            for _ in 0..12 {
                yard.world.resource_mut::<Heard>().goes_on.clear();
                yard.drives(&[(piece, lies, then)], &[drove]);
            }
            let heard = yard.world.resource::<Heard>();
            let body = &heard.bodies[&piece];
            let site = heard.goes_on.get(&yard.house);
            let dragged = site.and_then(|site| site.of(Power::Dragged(body.stuff)));
            let watts = dragged.map_or(0.0, |(watts, _)| watts);
            let goes_mps = (then - lies).xz().length() / TICK_S;
            let over_mps = if off_ground_m > 0.0 {
                slides_mps
            } else {
                goes_mps
            };
            let ought = body.friction * body.kg * G * over_mps;
            assert!((watts - ought).abs() <= 0.02 * ought, "{watts}, {ought}");
        }
    }

    /// A blow is heard from where it was struck, whole from outside and through steel from inside, also
    /// one that sounds as the player climbs in. Mutants: a blow at the world's origin, a seat read once.
    #[test]
    fn a_blow_is_heard_from_its_place_and_by_its_seat() {
        let mut studio = Studio::sounding(100);
        let world = studio.app.world_mut();
        world.resource_mut::<Heard>().happened.push(Happened {
            what: What::Struck {
                stuff: Stuff::Masonry,
                on: On::Hard,
                leafy: false,
            },
            to: Entity::PLACEHOLDER,
            at: Vec3::X * 20.0,
            joules: 1000.0,
        });
        // A second step lets nothing join it any more.
        for tick in 1..=2 {
            let (moved, tanks) = (Vec::new(), Vec::new());
            world.write_message(StepShown { tick, moved, tanks });
        }
        studio.roll(0.2);
        let [left, right] = peaks(&studio.roll(0.2));
        assert!(right > 1.2 * left && left > 1e-4, "{left}, {right}");
        studio.app.insert_resource(SightMode::Gunner);
        studio.roll(0.1);
        let inside = peak(&studio.roll(0.2));
        assert!(1e-4 < inside && inside < 0.8 * right, "{inside} of {right}");
    }
}
