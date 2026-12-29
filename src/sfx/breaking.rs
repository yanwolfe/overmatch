//! What breaking sounds like, in the game's environment destruction (game state only): walls and
//! trees that crack, part, are struck and pushed along, and what they do to a tank's hull. The one
//! measure is energy; the numbers are the mix's. The design is `.agents/docs/design/sound.md`,
//! "Breaking".
//!
//! Nothing is sent for it. Everything is read off what this machine draws, once a sim step whatever
//! the frame rate ([`PiecesMoved`]): what a piece's speed does in a step is what struck it, what a
//! joint or a hole took is the record's ([`BreakShown`]), and small rubble is heard as it is drawn
//! landing ([`CrumbLanded`]). [`law`] says which of it is a sound of its own and [`beds`] sounds the
//! rest, which goes on.

use std::f32::consts::PI;
use std::sync::Arc;

use avian3d::prelude::{
    Collider, ColliderAabb, ColliderOf, CollisionLayers, LinearVelocity, SimpleCollider,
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
use crate::construction::breakage::{AdmittedPiece, Breakage, Hole, Piece};
use crate::construction::fracture::{Block, Fate, Joint};
use crate::construction::view::crumbs::{BreakShown, Broke, CrumbLanded, Gave};
use crate::construction::view::{ShownShape, ViewSet};
use crate::debris::{Moved, PiecesMoved};
use crate::flow::MatchResourceExt;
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

const TICK_S: f32 = SIM_STEP.timestep.as_secs_f32();

/// Resolution: the least a contact is told by, J, and the least step in a piece's speed, m/s: the
/// solver's own trembling is under them.
const LEAST_J: f32 = 3.0;
const LEAST_MPS: f32 = 0.35;
/// Resolution: how near a hull a piece is struck by it, and how near the ground it lands on that, m:
/// a step at 6 m/s is 0.19 m.
const AT_HULL_M: f32 = 0.18;
const AT_GROUND_M: f32 = 0.12;
/// Resolution: how far into a piece, or over it, a sole stands on it, m.
const SOLE_M: f32 = 0.1;
/// Resolution: a piece is dragged once it goes this fast along the ground, m/s, with this share of
/// its weight on something.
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
    app.add_message::<PiecesMoved>()
        .add_message::<BreakShown>()
        .add_message::<CrumbLanded>()
        .init_match_resource::<Heard>()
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
            .expect("a client refuses a piece its map does not hold before it is drawn");
        let (kind, structure) = (&construction.1.kind, &construction.1.live.structure);
        let chunks = || admitted.chunks.iter().map(|&c| usize::from(c));
        let kg = |c: usize| structure.chunks[c].mass;
        let heaviest = (chunks())
            .max_by(|&one, &other| kg(one).total_cmp(&kg(other)))
            .expect("an admitted piece has chunks");
        let (mut leafy_kg, mut leaves_m2) = (0.0, 0.0);
        for c in chunks() {
            let m2 = kind.dressing.leaves_m2(c);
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
    *(mix().breaking.stuff.0.get(substance))
        .expect("the mix is refused unless every substance a construction is made of has a row")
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

#[derive(Default)]
struct Run {
    mps: f32,
    /// What it has been losing a step, J.
    loses_j: f32,
}

/// What is heard of the breaking, from step to step.
#[derive(Resource, Default)]
struct Heard {
    /// The last step.
    tick: Option<u32>,
    bodies: EntityHashMap<Arc<Body>>,
    /// Every piece that moved in it.
    moving: EntityHashMap<Moving>,
    tanks: EntityHashMap<Run>,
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
    tank: Entity,
    own: bool,
    kind: &'a Kind,
    pose: Isometry3d,
    mps: f32,
    steel: Vec<(&'a Collider, Isometry3d, ColliderAabb)>,
}

impl Hull<'_> {
    fn reach(&self) -> f32 {
        self.kind.body().contact_radius()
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
    pieces: Query<'w, 's, (Entity, &'static Piece, &'static Transform)>,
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
    tanks: Query<
        'w,
        's,
        (
            Entity,
            &'static Kind,
            &'static GlobalTransform,
            &'static LinearVelocity,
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
            &'static ColliderOf,
        ),
    >,
    ground: Option<Res<'w, HeightGrid>>,
}

impl Drawn<'_, '_> {
    /// The tanks that are `near` something, which is asked of each by its middle and its reach.
    fn hulls(&self, mut near: impl FnMut(Vec3, f32) -> bool) -> Vec<Hull<'_>> {
        let mut hulls: Vec<Hull> = (self.tanks.iter())
            .filter(|(_, kind, at, ..)| near(at.translation(), kind.body().contact_radius()))
            .map(|(tank, kind, at, velocity, own)| Hull {
                tank,
                own,
                kind,
                pose: at.to_isometry(),
                mps: velocity.length(),
                steel: Vec::new(),
            })
            .collect();
        if hulls.is_empty() {
            return hulls;
        }
        for (collider, layers, at, of) in &self.steel {
            if !(layers.memberships.has_all(Collides::Vehicle)
                || layers.memberships.has_all(Collides::TrackSide))
            {
                continue;
            }
            if let Some(hull) = hulls.iter_mut().find(|hull| hull.tank == of.body) {
                let at = at.to_isometry();
                let bounds = collider.aabb(at.translation.into(), at.rotation, 0.0);
                hull.steel.push((collider, at, bounds));
            }
        }
        hulls
    }

    /// One of these blocks lies on the terrain.
    fn grounded<'b>(
        &self,
        (frame, mut blocks): (Isometry3d, impl Iterator<Item = &'b Block>),
    ) -> bool {
        let Some(ground) = &self.ground else {
            return false; // A world without terrain.
        };
        blocks.any(|block| {
            (block.points.iter()).any(|&point| {
                let at = frame * point;
                ground.contains_xz(at.x, at.z) && at.y - ground.height_at(at.x, at.z) < AT_GROUND_M
            })
        })
    }

    /// Where `hull` touches a construction that stands, and which chunk of it.
    fn stands_against(&self, hull: &Hull) -> Option<(Entity, Stuff, Vec3)> {
        (self.constructions.iter()).find_map(|(root, breakage, at, shown)| {
            if near(breakage, at, hull.pose.translation.into()) > hull.reach() {
                return None;
            }
            let (kind, frame) = (&breakage.kind, at.to_isometry());
            (kind.layout.blocks.iter().enumerate())
                .filter(|&(c, _)| shown.is_none_or(|shown| shown.0.fate[c] == Fate::Standing))
                .find_map(|(c, block)| {
                    let at = hull.touches((frame, std::iter::once(block)))?;
                    Some((root, stuff_of(kind, c), at))
                })
        })
    }

    /// The piece that has each chunk of the constructions that broke, now that `tick` is shown.
    fn holders(&self, tick: u32) -> HashMap<(u16, u16), (Entity, Isometry3d)> {
        let shown = |since: u32| tick.wrapping_sub(since) as i32 >= 0;
        let mut born = HashMap::new();
        let mut holders = HashMap::new();
        for (entity, piece, at) in &self.pieces {
            if !shown(piece.born)
                || piece
                    .retired
                    .is_some_and(|gone| tick != gone && shown(gone))
            {
                continue;
            }
            for &c in &piece.chunks {
                let chunk = (piece.construction, c);
                let later = born.get(&chunk).is_none_or(|&then| piece.born > then);
                if later {
                    born.insert(chunk, piece.born);
                    holders.insert(chunk, (entity, at.to_isometry()));
                }
            }
        }
        holders
    }
}

impl Heard {
    fn body(&mut self, piece: Entity, drawn: &Drawn) -> Option<Arc<Body>> {
        if let Some(body) = self.bodies.get(&piece) {
            return Some(body.clone());
        }
        let (_, of, _) = drawn.pieces.get(piece).ok()?;
        let (root, breakage, ..) = (drawn.constructions.iter())
            .find(|(_, breakage, ..)| breakage.construction == of.construction)?;
        let body = Arc::new(Body::of(of, (root, breakage)));
        self.bodies.insert(piece, body.clone());
        Some(body)
    }

    /// `watts` of `power` at `at`, of the construction `of`, for a step.
    fn goes_on(&mut self, of: Entity, power: Power, watts: f32, at: Vec3) {
        self.goes_on.entry(of).or_default().add(power, watts, at);
    }

    /// What broke, as the record has it.
    fn breaks(&mut self, broke: &[&BreakShown], drawn: &Drawn) {
        // What broke before the first step is late, and not heard: any place will do.
        let holders = self
            .tick
            .map_or_else(HashMap::new, |tick| drawn.holders(tick));
        for shown in broke {
            let Ok((of, breakage, at, _)) = drawn.constructions.get(shown.construction) else {
                continue; // Gone with its world since.
            };
            let (kind, structure) = (&breakage.kind, &breakage.live.structure);
            let mut frame = |c: usize| {
                let holder = holders.get(&(breakage.construction, c as u16));
                let of_piece = holder.and_then(|&(piece, pose)| {
                    let origin = self.body(piece, drawn)?.piece.origin;
                    Some(pose * Isometry3d::from_translation(-origin))
                });
                of_piece.unwrap_or(at.to_isometry())
            };
            let (what, at, joules) = match shown.broke {
                Broke::Joint(j, gave) => {
                    let joint = &kind.layout.joints[j];
                    let stuff = stuff_of(kind, joint.a);
                    let what = match gave {
                        Gave::Cracked => What::Creaked(stuff),
                        Gave::Parted | Gave::PartedLater | Gave::Spent => What::Opened(stuff),
                    };
                    let at = frame(joint.a) * joint.centroid;
                    (what, at, opening_j(joint))
                }
                Broke::Chunk(c, lay) => {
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
                Broke::Dust(c) => {
                    let at = frame(c) * structure.chunks[c].centroid;
                    let what = What::Opened(stuff_of(kind, c));
                    (what, at, crushing_j(breakage, c))
                }
                Broke::Hole(c, hole) => {
                    let baked = kind.layout.chunks[c] as usize;
                    let centroid = Vec3::from(kind.asset.chunks[baked].centroid);
                    let (from, to) = ends(&hole, centroid, &kind.layout.blocks[c]);
                    let joules = volume_m3(from.distance(to), hole.radius)
                        * structure.chunks[c].material.crush;
                    let at = frame(c) * from.midpoint(to);
                    (What::Pierced(stuff_of(kind, c)), at, joules)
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
    fn step(&mut self, step: &PiecesMoved, drawn: &Drawn, mut draw: impl FnMut() -> f32) {
        let follows =
            (self.tick.replace(step.tick)).is_some_and(|last| step.tick == last.wrapping_add(1));
        let mut before = std::mem::take(&mut self.moving);
        if !follows {
            // What went on in between is not known, nor so what any speed was.
            before.clear();
            self.tanks.clear();
        }
        self.bodies.retain(|&piece, _| drawn.pieces.contains(piece));
        let mut ways: Vec<(Arc<Body>, Moved)> = Vec::with_capacity(step.moved.len());
        for way in &step.moved {
            if let Some(body) = self.body(way.piece, drawn) {
                ways.push((body, *way));
            }
        }
        let still_there = |piece: Entity| {
            // One that has retired is in others now, or crushed.
            (drawn.pieces.get(piece).ok())
                .is_some_and(|(_, piece, _)| piece.retired.is_none_or(|gone| gone == step.tick))
        };
        let moved: EntityHashSet = step.moved.iter().map(|way| way.piece).collect();
        for (&piece, last) in &before {
            if !moved.contains(&piece) && still_there(piece) {
                let (from, to) = (last.way.to, last.way.to);
                ways.push((last.body.clone(), Moved { piece, from, to }));
            }
        }

        let hulls = drawn.hulls(|at, reach| {
            (ways.iter())
                .any(|(body, way)| at.distance(way.from.translation.into()) < reach + body.reach)
                || (self.crushed.iter()).any(|crushed| at.distance(crushed.at) < reach)
                || (drawn.constructions.iter())
                    .any(|(_, breakage, frame, _)| near(breakage, frame, at) < reach)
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
        for hull in &hulls {
            self.rams(hull, at_hulls.get(&hull.tank), drawn);
            self.rolls_over(hull, drawn);
        }
        self.tanks
            .retain(|&tank, _| hulls.iter().any(|hull| hull.tank == tank));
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
        // All that something other than its weight did to it.
        let struck = mps - was + Vec3::Y * G * TICK_S;
        let joules = 0.5 * body.kg * struck.length_squared();
        let contact = struck.length() > LEAST_MPS && joules > LEAST_J;

        let carried = (1.0 + (mps.y - was.y) / (G * TICK_S)).clamp(0.0, 1.0);
        let rests = rests + (carried - rests) * RESTS_FOLLOWS;
        let along = mps.xz().length();
        let drags = along > DRAGS.0 && rests > DRAGS.1;
        let touched = (contact || drags)
            .then(|| (hulls.iter()).find_map(|hull| Some((hull, hull.touches(body.at(way.from))?))))
            .flatten();
        if let Some((hull, at)) = touched {
            let felt = at_hulls.entry(hull.tank).or_insert(AtHull {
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
                None if drawn.grounded(body.at(way.from)) => On::Earth,
                None => On::Hard,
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
            self.goes_on(of, Power::Dragged(body.stuff), watts, at);
            if touched.is_some_and(|(hull, _)| hull.own) {
                self.goes_on(of, Power::AtHull(body.stuff), watts, at);
            }
            if body.stuff == Stuff::GreenTimber {
                self.goes_on(of, Power::Leaves, watts * body.leafy, at);
                self.goes_on(of, Power::Bark, watts * (1.0 - body.leafy), at);
            }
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

    /// What a tank loses on what it touches, but for what it gave the pieces.
    fn rams(&mut self, hull: &Hull, at_hull: Option<&AtHull>, drawn: &Drawn) {
        let law = &mix().breaking;
        let run = self.tanks.entry(hull.tank).or_insert(Run {
            mps: hull.mps,
            loses_j: 0.0,
        });
        let was = std::mem::replace(&mut run.mps, hull.mps);
        let kg = hull.kind.sheet().mass;
        let lost = 0.5 * kg * (was * was - hull.mps * hull.mps);
        let carried = at_hull.map_or(0.0, |felt| felt.carried_j);
        let joules = (lost - carried).max(0.0) * law.ram_heard.0.0;
        let touches = at_hull.map(|felt| (felt.of, felt.stuff, felt.at));
        let touches = touches.or_else(|| {
            (joules > RAMS_J)
                .then(|| drawn.stands_against(hull))
                .flatten()
        });
        let joules = if touches.is_some() { joules } else { 0.0 };
        let lasts = 2.0 * run.loses_j;
        run.loses_j += (joules - run.loses_j) * LOSS_FOLLOWS;
        let Some((of, stuff, at)) = touches else {
            return;
        };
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
        self.goes_on(of, Power::Dragged(stuff), watts, at);
        if hull.own {
            self.goes_on(of, Power::AtHull(stuff), watts, at);
        }
    }

    /// What lies under a tank's belts.
    fn rolls_over(&mut self, hull: &Hull, drawn: &Drawn) {
        let mut soles: Vec<(Vec3, Option<(Entity, Stuff)>)> =
            hull.soles().map(|sole| (sole, None)).collect();
        let near =
            |at: Vec3, reach: f32| at.distance(hull.pose.translation.into()) < hull.reach() + reach;
        for crushed in self
            .crushed
            .iter()
            .filter(|crushed| near(crushed.at, crushed.reach))
        {
            for (sole, on) in &mut soles {
                if sole.distance(crushed.at) < crushed.reach {
                    *on = Some((crushed.of, crushed.stuff));
                }
            }
        }
        for (piece, _, at) in &drawn.pieces {
            let Some(body) = self.body(piece, drawn) else {
                continue; // Its construction is not the world's any more.
            };
            if !near(at.translation, body.reach) {
                continue;
            }
            let (frame, blocks) = body.at(at.to_isometry());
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
        let watts = share * kg * G * hull.mps * mix().breaking.rubble_costs.0.0;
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

/// How far `at` is from the box about a construction, m.
fn near(breakage: &Breakage, frame: &Transform, at: Vec3) -> f32 {
    let at = Vec3::from(frame.to_isometry().inverse_transform_point(at));
    let (low, high) = breakage.kind.bounds();
    at.distance(at.clamp(low, high))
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

/// The ends of what a round went through of `block`: a hole is drawn past its faces.
fn ends(hole: &Hole, centroid: Vec3, block: &Block) -> (Vec3, Vec3) {
    let m = |mm: [i16; 3]| centroid + Vec3::from(mm.map(f32::from)) / 1000.0;
    let (from, to) = (m(hole.from), m(hole.to));
    let (mut enters, mut leaves) = (0.0_f32, 1.0_f32);
    for &(normal, offset) in &block.planes {
        let (out, over) = (normal.dot(from) - offset, normal.dot(to - from));
        if over < 0.0 {
            enters = enters.max(-out / over);
        } else if over > 0.0 {
            leaves = leaves.min(-out / over);
        }
    }
    let leaves = leaves.max(enters);
    (from.lerp(to, enters), from.lerp(to, leaves))
}

/// What the record's law made a hole of: the larger of a cylinder and a ball (`breakage::holes_of`).
fn volume_m3(length_m: f32, radius_mm: u16) -> f32 {
    let radius = f32::from(radius_mm) / 1000.0;
    PI * radius * radius * length_m.max(4.0 / 3.0 * radius)
}

/// Takes in what is shown since the last picture, and sounds every step of it.
#[expect(
    clippy::too_many_arguments,
    reason = "the one system of what breaks: its state, three kinds of news, what is drawn, the ears and the two ways to sound"
)]
fn hear(
    mut heard: ResMut<Heard>,
    mut steps: MessageReader<PiecesMoved>,
    mut breaks: MessageReader<BreakShown>,
    mut crumbs: MessageReader<CrumbLanded>,
    drawn: Drawn,
    ears: Query<&GlobalTransform, With<SpatialListener3D>>,
    view: Res<SightMode>,
    mut hands: Hands,
    mut beds: Told,
) {
    let heard = &mut *heard;
    let broke: Vec<_> = breaks.read().collect();
    if !broke.is_empty() {
        heard.breaks(&broke, &drawn);
    }
    for landed in crumbs.read() {
        // Only what is laid of units leaves any.
        let power = Power::Landed(Stuff::Masonry);
        heard.goes_on(
            landed.construction,
            power,
            landed.joules / TICK_S,
            landed.at,
        );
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
            } else if let What::Struck { stuff, on, .. } = done.what {
                // What is no blow goes on.
                let watts = done.joules / TICK_S;
                let powers: &[Power] = match on {
                    On::Hull { own: true } => &[Power::Dragged(stuff), Power::AtHull(stuff)],
                    On::Hull { own: false } => &[Power::Dragged(stuff)],
                    On::Earth | On::Hard => &[Power::Landed(stuff)],
                };
                for &power in powers {
                    heard.goes_on(done.to, power, watts, done.at);
                }
            }
        }
        beds.take(std::mem::take(&mut heard.goes_on));
    }
}

/// One recording of something that happened.
struct Sound {
    crash: &'static Crash,
    takes: Which,
    /// Besides what the energy makes of it.
    db: f32,
    speed: f32,
    after_s: f32,
    highest_hz: f32,
    /// Heard, whatever is louder: it lies where nothing else does.
    stands_out: bool,
}

impl Sound {
    fn of(crash: &'static Crash, takes: Which) -> Self {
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
        let (takes, speed) = law::struck(stuff, joules, sizes);
        vec![Sound {
            speed,
            ..Sound::of(crash, takes)
        }]
    }

    /// Sounds one thing that happened up to a step ago, as loud and as deep as its energy makes it.
    fn say(
        &mut self,
        done: &Happened,
        (tick, ears, view): (u32, Vec3, SightMode),
        hands: &mut Hands,
    ) {
        let law = &mix().breaking;
        let (near_m, far_falls) = (law.near_m.0.0, law.far_falls.0.0);
        let size = law.size(done.joules);
        let off_m = done.at.distance(ears).max(near_m);
        let falls_db = -20.0 * far_falls * (off_m / near_m).log10();
        // It has waited a step for what might join it, and happened somewhere in its own.
        let waited_s = TICK_S * hands.rng.next_f32();
        let arrives_s = (off_m / mix().gun.sound_speed_mps.0.0 - waited_s).max(0.0);
        let now_s = tick as f32 * TICK_S;
        for sound in self.sounds(done, now_s, || hands.rng.next_f32()) {
            if !sound.crash.heard(done.joules) {
                continue;
            }
            let after_s = arrives_s + sound.after_s;
            let strays_db = law.strays_db.0.0 * hands.rng.range(-1.0, 1.0);
            let db = sound.crash.grown_db(size) + sound.db + strays_db;
            let at_ear_db = db + falls_db + sound.crash.seats.of(view).0;
            if !sound.stands_out {
                let at_s = now_s + after_s;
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
            let wanders = 1.0 + law.wanders.0.0 * hands.rng.range(-1.0, 1.0);
            let mut voice = hands.take(Layer::Breaking, sound.takes);
            voice.speed = sound.crash.paced(size) * sound.speed * wanders;
            voice.after_s = after_s;
            voice.outlasts_s = at_ear_db / AGES_DB_S;
            let hz = (mix().air_dulls_hz_m.0.0 / off_m).min(sound.highest_hz);
            let effects = seated(placed(near_m, far_falls), sound.crash.seats, (db, hz), view);
            hands.play(voice, (Transform::from_translation(done.at), effects));
        }
    }
}

#[cfg(test)]
mod tests {
    use avian3d::prelude::LayerMask;
    use bevy::ecs::system::RunSystemOnce;

    use super::super::studio::{Studio, peak, peaks};
    use super::*;
    use crate::battle_mode::Lineup;
    use crate::construction::tests::shipped_house;

    /// A house over flat ground, and what is heard of it step by step.
    struct Yard {
        world: World,
        tick: u32,
    }

    impl Yard {
        fn new() -> Self {
            let mut world = World::new();
            world.init_resource::<Heard>();
            world.insert_resource(super::super::hill::tests::ground(&[]));
            world.spawn((Breakage::new(shipped_house(), 0), Transform::default()));
            Self { world, tick: 100 }
        }

        fn piece(&mut self, chunks: &[u16]) -> Entity {
            let piece = Piece {
                construction: 0,
                chunks: chunks.to_vec(),
                born: self.tick,
                retired: None,
            };
            self.world.spawn((piece, Transform::default())).id()
        }

        /// What happened in the next step, in which each piece went from the one place to the other.
        fn step(&mut self, moved: &[(Entity, Vec3, Vec3)]) -> Vec<Happened> {
            self.tick += 1;
            let pose = |at: Vec3| Isometry3d::from_translation(at);
            let step = PiecesMoved {
                tick: self.tick,
                moved: (moved.iter())
                    .filter_map(|&(piece, from, to)| Moved::of(piece, pose(from), pose(to)))
                    .collect(),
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
    /// gravity taken for a blow, a stop that names no piece missed, a blow in every step it lies.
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
        let ought = 0.5 * yard.kg(piece) * mps * mps;
        // It also takes the weight of the step it stopped in.
        assert!((1.0..1.2).contains(&(blow.joules / ought)), "{blow:?}");
        assert!(
            matches!(blow.what, What::Struck { on: On::Hard, .. }),
            "{blow:?}"
        );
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

    /// A TANK IS HEARD TO RAM WHAT IT TOUCHES, with no more than it lost on it, and one that brakes in
    /// the open is not. Mutants: a blow for every braked tank, a loss counted whole beside what the
    /// law gives away.
    #[test]
    fn a_tank_is_heard_to_ram_what_it_touches() {
        let mut yard = Yard::new();
        let wall = {
            let mut houses = yard.world.query::<&Breakage>();
            let house = houses.single(&yard.world).unwrap();
            house.kind.layout.blocks[0].center()
        };
        for (at, rams) in [(wall, true), (wall + Vec3::X * 200.0, false)] {
            let kind = (Lineup::of_every_shipped_kind().kinds().next())
                .unwrap()
                .share();
            let kg = kind.sheet().mass;
            let at = GlobalTransform::from_translation(at);
            let hull = (Tank, Controlled, kind, at, LinearVelocity(Vec3::X * 6.0));
            let tank = yard.world.spawn(hull).id();
            yard.world.spawn((
                Collider::cuboid(3.0, 2.0, 6.0),
                CollisionLayers::new([Collides::Vehicle], LayerMask::ALL),
                at,
                ColliderOf { body: tank },
            ));
            yard.step(&[]);
            assert_eq!(yard.step(&[]), []);
            yard.world.get_mut::<LinearVelocity>(tank).unwrap().0 = Vec3::X * 4.0;
            let blows = yard.step(&[]);
            assert_eq!(blows.len(), usize::from(rams), "{blows:?}");
            for blow in blows {
                let own = On::Hull { own: true };
                assert!(
                    matches!(blow.what, What::Struck { on, .. } if on == own),
                    "{blow:?}"
                );
                let lost = 0.5 * kg * (36.0 - 16.0);
                assert!(
                    0.1 * lost < blow.joules && blow.joules < lost,
                    "{blow:?} of {lost}"
                );
            }
            yard.world.despawn(tank);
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
            let moved = Vec::new();
            world.write_message(PiecesMoved { tick, moved });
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
