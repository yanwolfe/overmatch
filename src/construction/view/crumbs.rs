//! Small rubble: the loose bricks a crushed chunk breaks into, in the game's environment destruction
//! (game state only), drawn on each player's machine. The design, its figures and what lost to it:
//! `.agents/scratch/drawn-rubble-fresh-look-2026-12-23.md`.
//!
//! VIEW ONLY (ADR-0014, ADR-0037). It reads what is drawn, at the shared presentation cursor, and
//! nothing reads it but the dust ([`crate::vfx::RubbleDust`]) and the sound ([`CrumbLanded`]): no
//! collider, nothing replicated, no rollback state, never mounted on the server. Two machines need
//! not agree on where a crumb is.
//!
//! - A crushed chunk ([`Broke::Chunk`]) has left the server and its mesh is gone. What of it is
//!   larger than a brick, half-size pieces and clumps of bricks ([`apart`]), falls and is knocked about
//!   as [`bodies`] ([`Rubble::take_apart`]); [`solids`] draws the pieces, and a clump is its bricks. The
//!   rest is a rise of the shown ground that runs out ([`ShownFill`], drawn by [`heap`]), and up to one
//!   layer of the units it was laid of runs out with it and lies on it ([`Rubble::strew`]).
//! - An opening ([`Broke::Hole`], [`Broke::Dust`]) throws out the units that stood in it ([`thrown`]).
//! - A baked joint shown open ([`Broke::Joint`]) is a cut through chunks still drawn whole: it raises
//!   its mortar as dust and sheds no crumb.
//! - [`Crumbs::shed`] is the one way in: one crumb, its size, colour, share of dust and turn its
//!   caller's. Then [`motion`]'s law has it.
//! - [`matter`] holds what each substance sheds, as data; [`beds`] finds a crumb by what carries it;
//!   [`draw`] puts every crumb on the GPU.
//!
//! The [`CAPACITY`] crumbs nearest the view are kept, on every graphics preset alike; one dropped
//! for room does not return when the view does.
//!
//! A player who joins late reads the whole record: the same crumbs lie where each crushed chunk's
//! rubble rose, without dust and without bodies ([`SEEN_S`]). What belts did to them since is not
//! replayed.
//!
//! STAND-IN: the layer of crumbs strewn on a smooth surface. What replaces both is a block of settled
//! broken brick, modelled once and shown over the surface wherever it stands.

use std::sync::Arc;

use bevy::asset::AssetEventSystems;
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::system::SystemParam;
use bevy::math::{Affine3A, DVec3, Mat3, Vec3A};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use self::beds::{Bed, Crumbs};
use self::bodies::{Around, Bodies, End, MOVING, New, Shape, Solid, Stander, What};
use self::matter::Matter;
use self::motion::{BEARING_COS, Bounds, Hit, Shoe, Site, Step, Touch, Tread};
use self::thrown::Left;
use super::{PieceDressed, ShownOnPieces, ShownShape};
use crate::construction::ConstructionKind;
use crate::construction::breakage::{Breakage, Piece, Record};
use crate::construction::fracture::{Block, Fate, Side};
use crate::construction::hole::Hole;
use crate::debris::PresentationClock;
use crate::fill::{Heaped, NODE, Runs, ShownFill, ShownGround, falls_s, runs_s, seconds_since};
use crate::kind::Kind;
use crate::tank::Tank;
use crate::terrain_grid::HeightGrid;
use crate::track::derive::G;
use crate::track::link_view::BeltFrames;
use crate::vfx::{RubbleDust, ViewRng};
use crate::view::ViewFacts;

mod apart;
mod beds;
mod bodies;
mod draw;
pub(crate) use draw::CrumbMaterial;
mod heap;
pub(crate) use heap::MoundMaterial;
mod matter;
mod motion;
mod solids;
mod thrown;

/// Resolution: how many crumbs are kept and drawn: those of some 90 chunks of a brick house, the bricks
/// and the mortar of their clumps among them. MEASURED: 27,341 of the 303 of `town_house`, each crushed
/// alone on level ground; heaps that overlap show fewer. It bounds the table and the vertices drawn. A
/// frame's work is what moves instead: each crumb in the air, or on or near a chunk or a shoe that moved
/// ([`beds`]): about 90 a chunk while they fall, and some 150 under a tank on bricks laid edge to edge
/// (DERIVED: 5 m² of soles).
const CAPACITY: usize = 8192;
/// Resolution: how many landings one crumb's step resolves: one, and the slide that follows it.
const LANDINGS: usize = 2;
/// Resolution: a crumb that has met faces and gone nowhere for this long is at rest, s: one wedged
/// between two faces, neither of which would hold it alone.
const WEDGED_S: f32 = 0.5;
/// Resolution: a break presented this long after its tick is read from the record, not seen to
/// happen, s: it raises no dust and makes no sound.
const SEEN_S: f64 = 1.0;
/// Resolution: a chunk crushed where a clump of [`CLUMP_M`] spans fewer pixels than this leaves no
/// bodies: its loose bricks and its dust are all one would tell. About 40 m to the bare eye.
const TOLD_PX: f32 = 8.0;
/// The size of a clump, m, DERIVED: two bricks' length by three courses.
const CLUMP_M: f32 = 0.2;
/// Resolution: how near a broken construction a belt is read, m: past any tank's own reach and a
/// struck crumb's throw. It only saves work.
const NEAR_M: f32 = 12.0;

/// Something of a construction first shown broken (`present_record`).
#[derive(Message, Clone, Debug)]
pub(crate) struct BreakShown {
    /// The construction's root.
    pub(crate) construction: Entity,
    pub(crate) broke: Broke,
    /// How long after its tick it was presented, sim ticks.
    pub(super) age_ticks: f64,
}

impl BreakShown {
    /// Read from the record long after it happened, and not seen to happen.
    pub(crate) fn late(&self) -> bool {
        self.age_ticks * crate::sim_tick::SIM_STEP.dt_f64() > SEEN_S
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Broke {
    /// This baked joint of the layout.
    Joint(usize, Gave),
    /// A press crushed this chunk, its centroid lying at this pose in the world, and the shown surface
    /// rises so.
    Chunk(usize, Isometry3d, Heaped),
    /// What struck this chunk left nothing of it: the velocity its matter left at, m/s in the
    /// construction's frame.
    Dust(usize, Vec3),
    Hole(usize, Hole),
}

/// How a joint gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gave {
    /// It opened, and still holds.
    Cracked,
    /// It opened and parted at once, or a chunk of it is spent.
    Parted,
    /// Open before, it parted.
    PartedLater,
}

impl Broke {
    /// The matter it loosens in `kind`.
    fn matter(&self, kind: &ConstructionKind) -> Option<&'static Matter> {
        // A substance without a row sheds no small rubble.
        let of = |c: usize| {
            let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
            matter::matter(&kind.asset.materials[usize::from(element.material)])
        };
        match *self {
            Self::Chunk(c, ..) | Self::Dust(c, _) | Self::Hole(c, _) => of(c),
            // A joint opens once.
            Self::Joint(_, Gave::PartedLater) => None,
            Self::Joint(j, _) => {
                let joint = &kind.layout.joints[j];
                let Side::Chunk(b) = joint.b else {
                    return None; // A foot's mortar stays under its wall.
                };
                joint.seam()?; // Chunks at rest on each other hold no mortar.
                of(joint.a).or_else(|| of(b))
            }
        }
    }
}

/// A crumb came down on something.
#[cfg_attr(
    not(feature = "audio"),
    expect(dead_code, reason = "only the sound reads it")
)]
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct CrumbLanded {
    /// The chunk it is of, and that one's construction's root.
    pub(crate) of: (Entity, usize),
    pub(crate) at: Vec3,
    /// What it brought down on it, with all the matter it stands for.
    pub(crate) joules: f32,
}

/// One loose unit, whole or half.
struct Crumb {
    /// The chunk it is of, and that one's construction's root.
    of: (Entity, usize),
    matter: &'static Matter,
    /// The mass it stands for: loose, its share of what of its chunk is, the units under it that are
    /// never drawn included.
    stands_for_kg: f32,
    /// Half sides, m: the longest, the least (its height at rest), the middle.
    half: Vec3,
    /// Linear.
    colour: [f32; 3],
    /// Its centre and turn in the world.
    at: Vec3,
    turn: Quat,
    place: Place,
}

/// Where a crumb is.
#[derive(Clone, Copy)]
enum Place {
    On(Rest),
    /// At rest on the terrain, or on the rubble on it.
    Ground,
    Air(Flight),
    /// Running out with its chunk's rubble.
    Out(Out),
    /// A brick of a body, or the mortar between two.
    Part(Part),
    /// Under a chunk that came down on it or rubble that rose over it, or off the map: drawn nowhere,
    /// and never visited again.
    Lost,
}

impl Place {
    /// In the air from now on.
    fn falling(velocity: Vec3) -> Self {
        Self::Air(Flight {
            velocity,
            wedged: 0.0,
        })
    }
}

/// At rest on a chunk's face, everything in the construction's frame.
#[derive(Clone, Copy)]
struct Rest {
    site: usize,
    chunk: usize,
    at: Vec3,
    normal: Vec3,
    turn: Quat,
}

/// In the air, having gone nowhere for `wedged` s.
#[derive(Clone, Copy)]
struct Flight {
    velocity: Vec3,
    wedged: f32,
}

/// On its way out of a chunk crushed at `tick`. Every time is from then on, s.
#[derive(Clone, Copy)]
struct Out {
    tick: u32,
    from: Vec3,
    to: Vec2,
    /// Its turn as it comes loose, and as it lies on level ground.
    turns: [Quat; 2],
    /// Its fall ends, it has run as far as it goes, and so has all the chunk's rubble.
    falls_s: f32,
    lies_s: f32,
    ends_s: f32,
    /// Its landing has been told.
    fell: bool,
}

/// Where it is in the body of that number, in its frame.
#[derive(Clone, Copy)]
struct Part {
    body: u32,
    at: Vec3,
    turn: Quat,
    /// A brick, which comes loose with the body; else mortar, which crumbles.
    brick: bool,
}

/// `turn`, tipped the shortest way until its height lies along unit `normal`, either end up.
fn laid(turn: Quat, normal: Vec3) -> Quat {
    let (up, normal) = ((turn * Vec3::Y).normalize(), normal.normalize());
    let end = if up.dot(normal) < 0.0 {
        -normal
    } else {
        normal
    };
    (Quat::from_rotation_arc(up, end) * turn).normalize()
}

/// A belt near broken masonry, as drawn this frame.
#[derive(Default)]
struct Belt {
    /// The running frame it was read in.
    read: u32,
    tread: Tread,
    /// Per link, its sole's pose.
    soles: Vec<Isometry3d>,
    /// What a body meets of each.
    shape: Shape,
    /// The links bearing down, and the box about every crumb they meet.
    shoes: Vec<Shoe>,
    bounds: Bounds,
    /// One of them moved this frame.
    moved: bool,
}

impl Belt {
    /// How a crumb meets it, with the shoe's velocity.
    fn touch(&self, at: Vec3, half: Vec3) -> Option<(Touch, Vec3)> {
        if self.bounds.distance(at) > 0.0 {
            return None;
        }
        (self.shoes.iter())
            .find_map(|shoe| Some((self.tread.touch(shoe, at, half)?, shoe.velocity)))
    }
}

/// A tank near broken masonry, as drawn: its hull's parts, and where it was a frame ago and is.
struct Hull {
    /// The running frame it was read in.
    read: u32,
    shapes: Vec<Shape>,
    last: Isometry3d,
    now: Isometry3d,
}

/// What bodies meet of `kind`'s hull: its collision proxies at their authored pose, tank frame.
fn hull_shapes(kind: &Kind) -> Vec<Shape> {
    let geometry = kind.body().geometry();
    (geometry.collision_proxies.iter())
        .map(|&index| &geometry.nodes[index])
        .flat_map(|node| {
            let hulls = (node.primitives.iter()).flat_map(|primitive| {
                (primitive.convex_hull_colliders()).expect("the bake certifies every proxy's hulls")
            });
            hulls.map(move |hull| {
                let hull = (hull.shape().as_convex_polyhedron())
                    .expect("a proxy's hull is a convex polyhedron");
                let posed =
                    |&p: &Vec3| node.root_position + node.root_rotation * (node.root_scale * p);
                let block = Block::hull(hull.points().iter().map(posed).collect());
                Shape::of(&block.expect("a proxy's hull is solid"))
            })
        })
        .collect()
}

/// A chunk as a press crushed it.
struct Crushed {
    /// It, and its construction's root.
    of: (Entity, usize),
    matter: &'static Matter,
    site: usize,
    /// Its construction's frame where it lay, and its centroid.
    frame: Isometry3d,
    middle: Vec3,
    /// Its highest and its lowest point, m.
    top: f32,
    foot: f32,
    kg: f32,
    m3: f32,
    /// The same on every machine.
    seed: u64,
}

/// Small rubble, and what is drawn that it lies on and is moved by.
#[derive(Resource, Default)]
struct Rubble {
    /// The record's generation it was shed in.
    generation: u32,
    /// Running frames so far: a paused frame is none.
    frame: u32,
    /// The constructions that have broken where small rubble shows it.
    sites: Vec<Site>,
    /// The site of each one's root.
    roots: HashMap<Entity, usize>,
    belts: HashMap<Entity, Belt>,
    /// By tank.
    hulls: HashMap<Entity, Hull>,
    crumbs: Crumbs,
    bodies: Bodies,
    /// The crumbs a frame visits, kept for its room.
    awake: Vec<usize>,
}

impl Rubble {
    /// The site of the construction `root`, which stands at `frame` if it is new.
    fn site(&mut self, root: Entity, kind: &Arc<ConstructionKind>, frame: Isometry3d) -> usize {
        let (sites, now) = (&mut self.sites, self.frame);
        *(self.roots.entry(root)).or_insert_with(|| {
            sites.push(Site::new(kind.clone(), frame, now));
            sites.len() - 1
        })
    }

    /// The dust baked joint `joint` of `site` raises where it is drawn: its mortar's.
    fn crack(&self, site: usize, joint: usize, matter: &Matter) -> RubbleDust {
        let site = &self.sites[site];
        let joint = &site.kind.layout.joints[joint];
        RubbleDust {
            at: site.frame(joint.a) * joint.centroid,
            volume_m3: joint.area * matter.units.joint as f32 * matter.shed.dust_share,
            feedback: matter.feedback,
        }
    }

    /// Where the mortar's dust leaves a chunk that is crushed: beside each edge of the soles on it, or
    /// from its middle where none is drawn on it.
    fn dusts(&self, crushed: &Crushed) -> Vec<Vec3> {
        let (_, reach) = self.sites[crushed.site].spheres[crushed.of.1];
        let mut at = Vec::new();
        for belt in self.belts.values() {
            let on: Vec<&Shoe> = (belt.shoes.iter())
                .filter(|shoe| Vec3::from(shoe.sole.translation).distance(crushed.middle) < reach)
                .collect();
            if let Some(shoe) = on.get(on.len() / 2) {
                let edge = |side: f32| shoe.sole * (Vec3::X * side * belt.tread.half_width);
                at.extend([edge(-1.0), edge(1.0)]);
            }
        }
        if at.is_empty() {
            at.push(crushed.middle);
        }
        at
    }

    /// Lets what of a chunk is larger than a brick come off it as bodies, each moving as the chunk did
    /// there: how much of its mass they are, kg. `comes_to` is the ground once its rubble has run out.
    fn take_apart(
        &mut self,
        crushed: &Crushed,
        (ground, comes_to): (ShownGround, ShownGround),
        step: Step,
        eye: &GlobalTransform,
    ) -> f32 {
        let (site, c) = (&self.sites[crushed.site], crushed.of.1);
        // Another draw than its loose bricks': they are the same with and without bodies.
        let mut rng = ViewRng::seeded(!crushed.seed);
        let soles: Vec<Vec3A> = (self.belts.values())
            .flat_map(|belt| belt.shoes.iter().map(|shoe| shoe.sole.translation))
            .collect();
        let parts = apart::parts(
            &site.kind,
            c,
            (crushed.matter, &mut rng),
            crushed.frame,
            |at| comes_to.height_at(at),
            |at| {
                (soles.iter())
                    .map(|sole| sole.distance(at.into()))
                    .fold(f32::INFINITY, f32::min)
            },
        );
        let whole = &site.kind.layout.blocks[c];
        let density = crushed.kg / whole.matter(DVec3::ZERO).volume as f32;
        // Its joints stand open, from its foot up and out.
        let foot = crushed.middle.with_y(crushed.foot);
        let gape = matter::look().gape_m;
        let new = |half: Option<usize>, solid: Solid| {
            let at = crushed.frame * solid.centre;
            let open = (at - foot) * (gape / solid.volume.cbrt());
            let (velocity, spin) = site.left(c, at, step);
            New {
                of: crushed.of,
                half,
                matter: crushed.matter,
                kg: density * solid.volume,
                frame: Isometry3d::from_translation(open) * crushed.frame,
                solid,
                velocity,
                spin,
            }
        };
        let mut took = 0.0;
        let room = MOVING.saturating_sub(self.bodies.moving() + parts.halves.len());
        for (half, solid) in parts.halves {
            let new = new(Some(half), solid);
            took += new.kg;
            self.bodies.add(new, ground);
        }
        let clumps = if parts.clumps.len() > room {
            Vec::new()
        } else {
            parts.clumps
        };
        for clump in clumps {
            let centre = clump.solid.centre;
            let new = new(None, clump.solid);
            took += new.kg;
            let bricks = clump.bits.iter().filter(|bit| bit.brick).count();
            let stands_for_kg = new.kg / bricks as f32;
            let (frame, turn) = (new.frame, new.frame.rotation);
            let body = self.bodies.add(new, ground);
            for bit in clump.bits {
                self.crumbs.shed(Crumb {
                    of: crushed.of,
                    matter: crushed.matter,
                    stands_for_kg: if bit.brick { stands_for_kg } else { 0.0 },
                    half: bit.half,
                    colour: if bit.brick {
                        crushed.matter.skin(rng.next_f32())
                    } else {
                        crushed.matter.mortar()
                    },
                    at: frame * bit.at,
                    turn: turn * bit.turn,
                    place: Place::Part(Part {
                        body,
                        at: bit.at - centre,
                        turn: bit.turn,
                        brick: bit.brick,
                    }),
                });
            }
        }
        for hidden in self.bodies.make_room(eye) {
            self.crumbs.hide(Bed::Body(hidden));
        }
        took
    }

    /// Let the loose bricks of a chunk, `kg` with all that lies under them, fall and run out onto the
    /// nodes that rise: as many of its units as cover them, fewer where its rubble is thinner than they
    /// are.
    fn strew(&mut self, crushed: &Crushed, heaped: &Heaped, kg: f32, ground: ShownGround) {
        let (matter, mut rng) = (crushed.matter, ViewRng::seeded(crushed.seed));
        let rubble = matter.units.rubble;
        let square = NODE * NODE;
        let mut over = Vec::new();
        for (rise, &from) in heaped.rises.iter().zip(&heaped.from) {
            let solid = rise.by * square / rubble.bulking;
            let node = rise.node.as_vec2() * NODE;
            // The part of one left over comes by its own share, so the mean is exact.
            for _ in 0..(matter.layer(square, solid) + rng.next_f32()) as usize {
                // Over the cells about the node, so that the sides have theirs down to the ground.
                let mut aside = || rng.range(-1.0, 1.0) * NODE;
                let to = node + Vec2::new(aside(), aside());
                // One that comes to lie under the chunk falls where it is.
                over.push((if from == node { to } else { from }, to));
            }
        }
        let stands_for_kg = kg / over.len() as f32;
        for (from, to) in over {
            let half = matter.unit(rng.next_f32() < matter.shed.broken_share);
            let lies = ground.height_at(from) + half.y + motion::CLEAR_M;
            // Out of any height the chunk took up.
            let drop = (rng.range(crushed.foot, crushed.top) - lies).max(0.0);
            let falls_s = falls_s(drop);
            let flat = Quat::from_rotation_y(rng.range(0.0, std::f32::consts::TAU));
            let tips = Quat::from_rotation_x(rng.range(-1.0, 1.0) * std::f32::consts::FRAC_PI_2);
            let turns = [crushed.frame.rotation * flat * tips, flat];
            let from = (from.extend(lies + drop)).xzy();
            self.crumbs.shed(Crumb {
                of: crushed.of,
                matter,
                stands_for_kg,
                half,
                colour: matter.skin(rng.next_f32()),
                at: from,
                turn: turns[0],
                place: Place::Out(Out {
                    tick: heaped.tick,
                    from,
                    to,
                    turns,
                    falls_s,
                    lies_s: falls_s + runs_s(from.xz().distance(to), rubble.slope),
                    ends_s: heaped.ends_s,
                    fell: false,
                }),
            });
        }
    }

    /// Lifts the crumbs at rest on the ground with the rubble that rose under them, and hides one it
    /// covered at once.
    fn lift(&mut self, rose: &[IVec2], ground: ShownGround) {
        let mut met = Vec::new();
        for node in rose {
            let at = (node.as_vec2() * NODE).extend(0.0).xzy();
            Bed::ground(at, NODE).for_each(|bed| self.crumbs.wake(bed, &mut met));
        }
        for i in met {
            let crumb = &mut self.crumbs.all[i];
            let at = crumb.at.xz();
            let lies = ground.height_at(at) + crumb.half.y + motion::CLEAR_M;
            if lies > crumb.at.y {
                if lies - crumb.at.y > 2.0 * crumb.half.y {
                    crumb.place = Place::Lost;
                } else {
                    crumb.at.y = lies;
                    crumb.turn = laid(crumb.turn, motion::slope(ground, at));
                }
                self.crumbs.redraw(i);
            }
            self.crumbs.file(i);
        }
    }

    /// Where every site's chunks are drawn now.
    fn follow_chunks(&mut self, drawn: &Shown) {
        let now = self.frame;
        for (&root, &site) in &self.roots {
            let site = &mut self.sites[site];
            let Ok((_, pose, shown, on_pieces)) = drawn.constructions.get(root) else {
                continue; // Despawned with its world, whose next record clears this site.
            };
            if site.moved(now) || shown.is_changed() || on_pieces.is_changed() {
                let frame = pose.to_isometry();
                for (c, fate) in shown.0.fate.iter().enumerate() {
                    if *fate == Fate::Dust {
                        site.spend(c, now);
                    } else if !on_pieces.0.contains(&c) {
                        site.lay(c, None, frame, now);
                    }
                }
            }
        }
        // A site that moved may be new, so its pieces at rest are read too.
        let moved = self.sites.iter().any(|site| site.moved(now));
        for (entity, pose, piece, dressed, visibility) in &drawn.pieces {
            if !(moved || pose.is_changed() || visibility.is_changed())
                || *visibility == Visibility::Hidden
            {
                continue; // At rest, or not drawn.
            }
            let Some(&site) = self.roots.get(&dressed.construction) else {
                continue; // Its construction has no site.
            };
            let site = &mut self.sites[site];
            // An asset point `x` is drawn at `pose · (x − origin)`.
            let frame = pose.to_isometry() * Isometry3d::from_translation(-dressed.origin);
            for &c in &piece.chunks {
                if !site.gone(usize::from(c)) {
                    site.lay(usize::from(c), Some(entity), frame, now);
                }
            }
        }
        for site in self.sites.iter_mut().filter(|site| site.moved(now)) {
            site.enclose();
        }
    }

    /// Where every belt and hull near a site is drawn now, and how the shoes move.
    fn follow_tanks(&mut self, drawn: &Shown, step: Step) {
        for (entity, frames, parent) in &drawn.belts {
            let Ok((root, kind)) = drawn.tanks.get(parent.parent()) else {
                continue; // No tank's belt, so nothing drives it.
            };
            if !(self.sites.iter()).any(|site| site.bounds.distance(root.translation) < NEAR_M) {
                continue;
            }
            let geom = kind.running_gear().geometry();
            let (half_width, half_pitch) = (geom.model.width / 2.0, geom.pitch / 2.0);
            let tread = Tread {
                half_width,
                half_pitch,
                thickness: geom.thickness,
                reach: half_width.hypot(half_pitch) + geom.thickness + self.crumbs.reach,
            };
            let sole = Vec3::NEG_Y * geom.model.pin_to_outer;
            let now = root.to_isometry();
            let hull = self.hulls.entry(parent.parent()).or_insert_with(|| Hull {
                read: step.now,
                shapes: hull_shapes(kind),
                last: now,
                now,
            });
            if hull.read != step.now {
                (hull.read, hull.last, hull.now) = (step.now, hull.now, now);
            }
            let belt = self.belts.entry(entity).or_default();
            // A belt read last frame has a sole for every link; a new one's have no past.
            let seen = belt.soles.len() == frames.count();
            belt.soles.resize(frames.count(), Isometry3d::IDENTITY);
            belt.shoes.clear();
            (belt.read, belt.tread) = (step.now, tread);
            belt.shape = Shape::shoe(half_width, half_pitch, geom.thickness);
            (belt.bounds, belt.moved) = (Bounds::default(), false);
            // A belt sits at identity under its tank's root.
            let world = Affine3A::from(now);
            let to_mesh = frames.frame().canonical_to_mesh();
            for (link, last) in belt.soles.iter_mut().enumerate() {
                let pose = world * frames.pose(link) * to_mesh;
                let inner = pose.transform_vector3(Vec3::Y).normalize();
                let along = pose.transform_vector3(Vec3::Z).normalize();
                let axes = Mat3::from_cols(inner.cross(along), inner, along);
                let now = Isometry3d::new(pose.transform_point3(sole), Quat::from_mat3(&axes));
                let before = std::mem::replace(last, now);
                if inner.y < BEARING_COS {
                    continue;
                }
                let before = if seen { before } else { now };
                let at = Vec3::from(now.translation);
                let velocity = step.velocity(before.translation.into(), at);
                belt.moved |= velocity.length() > motion::STILL_M_S;
                belt.bounds.grow(at, tread.reach);
                belt.shoes.push(Shoe {
                    sole: now,
                    last: before,
                    velocity,
                });
            }
        }
        self.hulls.retain(|_, hull| hull.read == step.now);
        self.belts.retain(|_, belt| belt.read == step.now);
    }

    /// Move every body through this frame, and with each its bricks; those of one that is crushed come
    /// loose, and those of one that rubble covers are covered with it.
    fn move_bodies(
        &mut self,
        step: Step,
        ground: ShownGround,
        rose: &[IVec2],
        mut land: impl FnMut(CrumbLanded),
    ) {
        if self.bodies.all.is_empty() {
            return;
        }
        let shoes = (self.belts.values()).flat_map(|belt| {
            belt.shoes.iter().map(|shoe| Stander {
                shape: &belt.shape,
                now: shoe.sole,
                last: shoe.last,
                what: What::Shoe,
            })
        });
        let hulls = (self.hulls.iter()).flat_map(|(&tank, hull)| {
            hull.shapes.iter().map(move |shape| Stander {
                shape,
                now: hull.now,
                last: hull.last,
                what: What::Hull(tank),
            })
        });
        let steel: Vec<Stander> = shoes.chain(hulls).collect();
        let rose: Vec<Vec2> = rose.iter().map(|node| node.as_vec2() * NODE).collect();
        let around = Around {
            sites: &self.sites,
            ground,
            steel: &steel,
            rose: &rose,
            step,
        };
        let ended = self.bodies.step(&around, |body, joules| {
            land(CrumbLanded {
                of: body.of,
                at: body.drawn.translation.into(),
                joules,
            });
        });
        for body in self.bodies.all.iter().filter(|body| body.redrawn) {
            self.crumbs.carry(body);
        }
        for (body, end) in ended {
            if end == End::Hidden {
                self.crumbs.hide(Bed::Body(body.id));
                continue;
            }
            self.crumbs.loosen(&body, ground);
            if let Some(half) = body.half {
                let kind = &self.sites[self.roots[&body.of.0]].kind;
                // Any draw will do: nothing was seen of how it was laid.
                let mut rng = ViewRng::seeded(u64::from(body.id));
                let bricks = apart::bricks_of(kind, body.of.1, half, (body.matter, &mut rng));
                let stands_for_kg = body.kg / bricks.len() as f32;
                let frame = body.frame();
                for brick in bricks {
                    let at = frame * brick.at;
                    if at.y < ground.height_at(at.xz()) {
                        continue; // Under what lies round it.
                    }
                    self.crumbs.shed(Crumb {
                        of: body.of,
                        matter: body.matter,
                        stands_for_kg,
                        half: brick.half,
                        colour: body.matter.skin(rng.next_f32()),
                        at,
                        turn: frame.rotation * brick.turn,
                        place: Place::falling(body.velocity_at(at)),
                    });
                }
            }
        }
    }

    /// Move every crumb in the air, running out, or on or near a chunk or a shoe that moved. `eye` is
    /// where the player looks from, and `since` how long ago a tick was, s: `None` while the clock waits,
    /// and what runs out with it.
    fn stir(
        &mut self,
        step: Step,
        ground: ShownGround,
        eye: impl FnOnce() -> Vec3,
        since: impl Fn(u32) -> Option<f32>,
        mut land: impl FnMut(CrumbLanded),
    ) {
        let (crumbs, awake) = (&mut self.crumbs, &mut self.awake);
        let scene = Scene {
            sites: &self.sites,
            ground,
            step,
        };
        crumbs.make_room(eye);
        crumbs.wake(Bed::Air, awake);
        for (s, site) in scene.sites.iter().enumerate() {
            for c in site.stirred(step.now) {
                let (centre, radius) = site.spheres[c];
                let mut about = Bounds::default();
                about.grow(centre, radius);
                // Its own by name: a spent chunk is out of its site's bounds.
                std::iter::once(Bed::Chunk(s, c))
                    .chain(scene.beds(&about))
                    .chain(Bed::ground(centre, radius))
                    .for_each(|bed| crumbs.wake(bed, awake));
            }
        }
        for belt in self.belts.values().filter(|belt| belt.moved) {
            let under = (belt.shoes.iter())
                .flat_map(|shoe| Bed::ground(shoe.sole.translation.into(), belt.tread.reach));
            (scene.beds(&belt.bounds).chain(under)).for_each(|bed| crumbs.wake(bed, awake));
        }
        for i in awake.drain(..) {
            let crumb = &mut crumbs.all[i];
            let joules = match crumb.place {
                Place::Air(flight) => scene.fly(crumb, flight),
                Place::Out(out) => since(out.tick).map_or(0.0, |age| scene.run(crumb, out, age)),
                _ => 0.0,
            };
            if joules > 0.0 {
                land(CrumbLanded {
                    of: crumb.of,
                    at: crumb.at,
                    joules,
                });
            }
            let mut moved = match crumb.place {
                Place::On(rest) => scene.ride(crumb, rest),
                Place::Air(_) | Place::Out(_) => true,
                Place::Ground | Place::Part(_) | Place::Lost => false,
            };
            moved |= scene.shove(crumb);
            moved |= (self.belts.values().filter(|belt| belt.moved))
                .any(|belt| scene.tread(crumb, belt));
            if !ground.contains(crumb.at.xz()) {
                crumb.place = Place::Lost; // Off the map there is nothing to land on.
            }
            crumbs.file(i);
            if moved {
                crumbs.redraw(i);
            }
        }
    }
}

/// What one frame's crumbs move over.
struct Scene<'a> {
    sites: &'a [Site],
    ground: ShownGround<'a>,
    step: Step,
}

impl Scene<'_> {
    /// The chunks that may touch `bounds`.
    fn beds(&self, bounds: &Bounds) -> impl Iterator<Item = Bed> {
        (self.sites.iter().enumerate())
            .flat_map(move |(s, site)| site.near(bounds).map(move |c| Bed::Chunk(s, c)))
    }

    /// Carry a crumb at rest on a chunk where the chunk went, and drop it once the face tilts past
    /// what friction holds or the chunk is spent. Whether the chunk moved.
    fn ride(&self, crumb: &mut Crumb, rest: Rest) -> bool {
        let site = &self.sites[rest.site];
        if !site.chunk_moved(rest.chunk, self.step.now) {
            return false;
        }
        let frame = site.frame(rest.chunk);
        crumb.at = frame * rest.at;
        crumb.turn = frame.rotation * rest.turn;
        if site.gone(rest.chunk)
            || !motion::holds(frame.rotation * rest.normal, crumb.matter.friction)
        {
            let velocity = site.velocity(rest.chunk, crumb.at, self.step);
            crumb.place = Place::falling(velocity);
        }
        true
    }

    /// Drive a crumb at rest out of a chunk that moved onto it, as an edge does; one that came down
    /// on it buries it. Whether one did.
    fn shove(&self, crumb: &mut Crumb) -> bool {
        if !matches!(crumb.place, Place::On(_) | Place::Ground) {
            return false;
        }
        let half = crumb.half.y;
        for site in (self.sites.iter()).filter(|site| site.bounds.distance(crumb.at) <= half) {
            for c in site.stirred(self.step.now).filter(|&c| !site.gone(c)) {
                let (centre, radius) = site.spheres[c];
                if centre.distance(crumb.at) > radius + half {
                    continue;
                }
                let (gap, normal) = site.nearest(c, crumb.at);
                let bears = normal.y < -BEARING_COS;
                let reach = if bears { 0.0 } else { half };
                if gap >= reach {
                    continue;
                }
                if bears {
                    crumb.place = Place::Lost;
                } else {
                    let edge = site.velocity(c, crumb.at, self.step);
                    let after = motion::strike(edge, Vec3::ZERO, normal, crumb.matter);
                    crumb.at += normal * (half - gap + motion::CLEAR_M);
                    // A chunk that creeps only sets it aside.
                    crumb.place = Place::falling(after.unwrap_or(Vec3::ZERO));
                }
                return true;
            }
        }
        false
    }

    /// Fly a crumb through this frame, meeting the faces on its way: what it brings down on them, J.
    fn fly(&self, crumb: &mut Crumb, flight: Flight) -> f32 {
        let dt = self.step.dt;
        let tipped = matter::look().tips_rad_s * dt;
        crumb.turn = (crumb.turn).rotate_towards(laid(crumb.turn, Vec3::Y), tipped);
        let from = crumb.at;
        let (mut velocity, mut left) = (motion::pull(flight.velocity, dt), dt);
        let mut to = from + velocity * dt;
        let (mut met, mut joules) = (None, 0.0);
        for _ in 0..LANDINGS {
            let Some(hit) = motion::sweep(self.sites, self.ground, (crumb.at, to), crumb.half.y)
            else {
                crumb.at = to;
                break;
            };
            crumb.at = hit.at;
            left *= 1.0 - hit.share;
            let under = hit.on.map_or(Vec3::ZERO, |(site, chunk)| {
                self.sites[site].velocity(chunk, hit.at, self.step)
            });
            // A face that goes away from it faster than it falls is not struck.
            let onto = (velocity - under).dot(hit.normal).min(0.0);
            joules += crumb.stands_for_kg * onto * onto / 2.0;
            match motion::land(velocity, under, hit.normal, crumb.matter) {
                Some(after) => velocity = after,
                None => {
                    self.rest(crumb, hit);
                    return joules;
                }
            }
            to = crumb.at + velocity * left;
            met = Some(hit);
        }
        let still = crumb.at.distance(from) < motion::STILL_M_S * dt;
        let wedged = if met.is_some() && still {
            flight.wedged + dt
        } else {
            0.0
        };
        match met {
            Some(hit) if wedged > WEDGED_S => self.rest(crumb, hit),
            _ => crumb.place = Place::Air(Flight { velocity, wedged }),
        }
        joules
    }

    /// Bring a crumb that runs out to where it is `age` s after the crush, and lay it down once all
    /// that ran out with it lies: what it brings down where its fall ends, J.
    fn run(&self, crumb: &mut Crumb, mut out: Out, age: f32) -> f32 {
        let left = if age < out.lies_s {
            1.0 - age.max(0.0) / out.lies_s
        } else {
            0.0
        };
        // It slows evenly.
        let gone = 1.0 - left * left;
        let at = out.from.xz().lerp(out.to, gone);
        let lies = self.ground.height_at(at) + crumb.half.y + motion::CLEAR_M;
        let falls = out.from.y - G * age * age / 2.0;
        crumb.at = at.extend(lies.max(falls)).xzy();
        let lying = laid(out.turns[1], motion::slope(self.ground, at));
        crumb.turn = out.turns[0].slerp(lying, gone);
        let mut joules = 0.0;
        if age >= out.falls_s && !out.fell {
            out.fell = true;
            if f64::from(age - out.falls_s) < SEEN_S {
                joules = crumb.stands_for_kg * (G * out.falls_s).powi(2) / 2.0;
            }
        }
        crumb.place = Place::Out(out);
        if age >= out.ends_s.max(out.lies_s) {
            let lift = Vec3::Y * motion::LIFT_M;
            let path = (crumb.at + lift, crumb.at - lift);
            match motion::sweep(self.sites, self.ground, path, crumb.half.y) {
                Some(hit) => self.rest(crumb, hit),
                None => crumb.place = Place::falling(Vec3::ZERO),
            }
        }
        joules
    }

    /// Whether `belt` moved a crumb: threw it off an edge, or rolled or squeezed it along between a
    /// sole and what it lies on.
    fn tread(&self, crumb: &mut Crumb, belt: &Belt) -> bool {
        let Some((touch, sole)) = belt.touch(crumb.at, crumb.half) else {
            return false;
        };
        // What it lies on: that thing's velocity, and the way its face looks. In the air, itself.
        let (under, face) = match crumb.place {
            Place::On(rest) => {
                let site = &self.sites[rest.site];
                (
                    site.velocity(rest.chunk, crumb.at, self.step),
                    Some(site.frame(rest.chunk).rotation * rest.normal),
                )
            }
            Place::Ground => (Vec3::ZERO, Some(Vec3::Y)),
            Place::Air(flight) => (flight.velocity, None),
            // Its chunk's rubble, or its body, has it.
            Place::Out(_) | Place::Part(_) | Place::Lost => return false,
        };
        match (touch, face) {
            (Touch::Edge(normal), _) => {
                let Some(after) = motion::strike(sole, under, normal, crumb.matter) else {
                    return false;
                };
                crumb.place = Place::falling(after);
                true
            }
            // Nothing lies under a crumb in the air to press it against.
            (Touch::Under(_), None) => false,
            (Touch::Under(aside), Some(face)) => {
                let face = face.normalize();
                let over = sole - under;
                if over.length() <= motion::STILL_M_S {
                    return false;
                }
                let thick = 2.0 * crumb.half.y;
                let (rolled, squeezed) = motion::press(over, face, aside, thick, self.step.dt);
                let at = crumb.at + (rolled + squeezed) * self.step.dt;
                let lift = Vec3::Y * motion::LIFT_M;
                let path = (at + lift, at - lift);
                match motion::sweep(self.sites, self.ground, path, crumb.half.y) {
                    Some(hit) if motion::holds(hit.normal, crumb.matter.friction) => {
                        self.rest(crumb, hit);
                    }
                    _ => {
                        crumb.at = at;
                        crumb.place = Place::falling(under + rolled);
                    }
                }
                true
            }
        }
    }

    /// Lay a crumb on the face it met.
    fn rest(&self, crumb: &mut Crumb, hit: Hit) {
        crumb.at = hit.at;
        crumb.turn = laid(crumb.turn, hit.normal);
        crumb.place = match hit.on {
            None => Place::Ground,
            Some((site, chunk)) => {
                let frame = self.sites[site].frame(chunk);
                let back = frame.rotation.inverse();
                Place::On(Rest {
                    site,
                    chunk,
                    at: frame.inverse_transform_point(hit.at).into(),
                    normal: back * hit.normal,
                    turn: back * crumb.turn,
                })
            }
        };
    }
}

/// What this view draws that small rubble lies on and is moved by, and the player's own view.
#[derive(SystemParam)]
struct Shown<'w, 's> {
    constructions: Query<
        'w,
        's,
        (
            &'static Breakage,
            &'static Transform,
            Ref<'static, ShownShape>,
            Ref<'static, ShownOnPieces>,
        ),
        Without<Piece>,
    >,
    pieces: Query<
        'w,
        's,
        (
            Entity,
            Ref<'static, Transform>,
            &'static Piece,
            &'static PieceDressed,
            Ref<'static, Visibility>,
        ),
    >,
    tanks: Query<'w, 's, (&'static Transform, &'static Kind), With<Tank>>,
    belts: Query<'w, 's, (Entity, &'static BeltFrames, &'static ChildOf)>,
    fill: Res<'w, ShownFill>,
    runs: Res<'w, Runs>,
    clock: Res<'w, PresentationClock>,
    eye: Query<'w, 's, &'static GlobalTransform, With<crate::view::PlayerView>>,
    /// Absent until the view is first measured.
    lens: Option<Res<'w, ViewFacts>>,
}

impl Shown<'_, '_> {
    fn eye(&self) -> &GlobalTransform {
        let view = self.eye.single();
        view.expect("the one player view a root that draws spawns at startup and keeps")
    }

    /// Whether the player can tell a clump at `at` ([`TOLD_PX`]).
    fn tells(&self, at: Vec3) -> bool {
        self.lens.as_ref().is_some_and(|lens| {
            self.eye().translation().distance(at) < lens.sub_pixel_distance_m(CLUMP_M, TOLD_PX)
        })
    }
}

/// Take in what is shown broken this frame, then move every crumb with what is drawn.
#[expect(
    clippy::too_many_arguments,
    reason = "the one system of small rubble: its state, clocks, ground, breaks, what is drawn, and the dust and landings it tells"
)]
fn drive(
    mut rubble: ResMut<Rubble>,
    record: Res<Record>,
    time: Res<Time>,
    ground: Res<HeightGrid>,
    mut breaks: MessageReader<BreakShown>,
    drawn: Shown,
    mut dust: MessageWriter<RubbleDust>,
    mut landed: MessageWriter<CrumbLanded>,
) {
    let rubble = &mut *rubble;
    if rubble.generation != record.generation {
        // A new world, or the next ledger, whose breaks are presented again from its start.
        *rubble = Rubble::default();
        rubble.generation = record.generation;
        rubble.crumbs.stale.fill(true);
    }
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return; // Paused: the presentation clock, and so every break, waits with it.
    }
    rubble.frame = rubble.frame.wrapping_add(1);
    let step = Step {
        now: rubble.frame,
        dt,
    };
    let terrain = &*ground;
    let ground = ShownGround {
        terrain,
        rubble: &drawn.fill.0,
    };
    let comes_to = ShownGround {
        terrain,
        rubble: drawn.runs.told(),
    };
    let mut broke = Vec::new();
    for shown in breaks.read() {
        let Ok((breakage, pose, ..)) = drawn.constructions.get(shown.construction) else {
            continue; // Despawned with its world since the break was presented.
        };
        let Some(matter) = shown.broke.matter(&breakage.kind) else {
            continue; // It loosens nothing that is drawn.
        };
        let site = rubble.site(shown.construction, &breakage.kind, pose.to_isometry());
        broke.push((shown, breakage, matter, site));
    }
    rubble.follow_chunks(&drawn);
    rubble.follow_tanks(&drawn, step);
    rubble.lift(drawn.runs.rose(), ground);
    // Once a new site's chunks are where they are drawn.
    for (shown, breakage, matter, site) in broke {
        match shown.broke {
            Broke::Chunk(c, lay, ref heaped) => {
                let chunk = &breakage.live.structure.chunks[c];
                let frame = lay * Isometry3d::from_translation(-chunk.centroid);
                let (top, foot) = Shape::of(&breakage.kind.layout.blocks[c]).span(frame);
                let crushed = Crushed {
                    of: (shown.construction, c),
                    matter,
                    site,
                    frame,
                    middle: lay.translation.into(),
                    top,
                    foot,
                    kg: chunk.mass,
                    m3: chunk.volume,
                    seed: (u64::from(breakage.construction) << 32) | c as u64,
                };
                let mut kg = crushed.kg;
                if !shown.late() {
                    let dusts = rubble.dusts(&crushed);
                    let mortar_m3 = crushed.m3 * matter.mortar_share() * matter.shed.dust_share;
                    for &at in &dusts {
                        dust.write(RubbleDust {
                            at,
                            volume_m3: mortar_m3 / dusts.len() as f32,
                            feedback: matter.feedback,
                        });
                    }
                    if drawn.tells(crushed.middle) {
                        let grounds = (ground, comes_to);
                        kg -= rubble.take_apart(&crushed, grounds, step, drawn.eye());
                    }
                }
                rubble.strew(&crushed, heaped, kg, ground);
            }
            Broke::Joint(joint, _) if !shown.late() => {
                dust.write(rubble.crack(site, joint, matter));
            }
            Broke::Dust(c, velocity) if !shown.late() => {
                let of = (shown.construction, c, site);
                let left = Left::Whole(velocity);
                dust.write_batch(rubble.throw(of, breakage, matter, left, step));
            }
            Broke::Hole(c, hole) if !shown.late() => {
                let of = (shown.construction, c, site);
                let left = Left::By(hole);
                dust.write_batch(rubble.throw(of, breakage, matter, left, step));
            }
            // Its dust has settled, and what it threw lies where nobody saw it fall.
            Broke::Joint(..) | Broke::Dust(..) | Broke::Hole(..) => {}
        }
    }
    let mut land = |crumb| {
        landed.write(crumb);
    };
    rubble.move_bodies(step, ground, drawn.runs.rose(), &mut land);
    let since = |tick| seconds_since(*drawn.clock, tick);
    rubble.stir(step, ground, || drawn.eye().translation(), since, land);
}

/// Small rubble, on every root that draws. Beside the constructions' own view, which a headless
/// track fixture mounts without it.
pub(crate) fn plugin(app: &mut App) {
    matter::look(); // Its data is refused before play.
    app.init_resource::<Rubble>()
        .add_message::<CrumbLanded>()
        .add_plugins((draw::plugin, heap::plugin))
        .add_systems(
            PostUpdate,
            (
                // A world without a height grid places no construction.
                drive.run_if(resource_exists::<HeightGrid>),
                (
                    draw::upload,
                    solids::draw.before(TransformSystems::Propagate),
                ),
            )
                .chain()
                .after(crate::track::view::TrackViewSet)
                .before(crate::render_policy::ScopeResolution)
                .before(VisibilitySystems::VisibilityPropagate)
                .before(AssetEventSystems),
        );
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::battle_mode::Lineup;
    use crate::construction::breakage::{Entry, Event, Lay, RecordJoint};
    use crate::construction::tests::shipped_house;
    use crate::construction::view::present_record;
    use crate::fill::{Level, run_out};
    use crate::scatter::MapInstance;
    use crate::track::link_view::{LinkFrame, Stragglers};

    /// The shipped house in a view that presents each entry of its record `age_s` after its tick.
    struct View {
        world: World,
        frame: Schedule,
        age_s: f64,
        now_s: f64,
    }

    impl View {
        fn new(kind: &Arc<ConstructionKind>, age_s: f64) -> Self {
            let mut world = World::new();
            world.init_resource::<Record>();
            // Fixture: flat ground far under the house, and frames at 60 Hz.
            world.insert_resource(HeightGrid::new(
                vec![-50.0; 4].into(),
                2,
                crate::terrain_grid::FIXTURE_EXTENT,
            ));
            let mut time = Time::<()>::default();
            time.advance_by(Duration::from_secs_f32(1.0 / 60.0));
            world.insert_resource(time);
            world.init_resource::<ShownFill>();
            world.init_resource::<Runs>();
            world.insert_resource(crate::track::terrain::TrackField {
                revision: None,
                field: Some(
                    crate::track::oracle::BlockField::new(Vec::new())
                        .with_height(Some(world.resource::<HeightGrid>().clone())),
                ),
            });
            world.init_resource::<Messages<BreakShown>>();
            world.init_resource::<Messages<RubbleDust>>();
            world.init_resource::<Messages<CrumbLanded>>();
            world.init_resource::<Rubble>();
            world.spawn((
                MapInstance {
                    id: "fixture".to_owned(),
                    ordinal: 3,
                },
                Breakage::new(kind.clone(), 3),
                Transform::IDENTITY,
            ));
            let mut frame = Schedule::default();
            frame.add_systems((present_record, run_out, drive).chain());
            Self {
                world,
                frame,
                age_s,
                now_s: 0.0,
            }
        }

        /// As the player sees it from beside `at`, near enough to tell a clump.
        fn beside(mut self, at: Vec3) -> Self {
            self.world.insert_resource(ViewFacts::corpus());
            let eye = GlobalTransform::from_translation(at + Vec3::X * 6.0);
            self.world.spawn((crate::view::PlayerView, eye));
            self
        }

        /// Record `events` now and draw a frame: the crumbs out after it, and the dust, m³, it raised.
        fn show(&mut self, events: &[Event]) -> (&[Crumb], f32) {
            let ticks = |s: f64| s / crate::sim_tick::SIM_STEP.dt_f64();
            let tick = ticks(self.now_s) as u32;
            let entries = events.iter().map(|&event| Entry {
                construction: 3,
                event,
                tick,
            });
            (self.world.resource_mut::<Record>().entries).extend(entries);
            let cursor = ticks(self.now_s + self.age_s);
            self.world.insert_resource(PresentationClock::At {
                tick: cursor as u32,
                overstep: cursor.fract(),
            });
            self.now_s += 1.0 / 60.0;
            self.frame.run(&mut self.world);
            let mut dust = self.world.resource_mut::<Messages<RubbleDust>>();
            let raised: f32 = dust.drain().map(|dust| dust.volume_m3).sum();
            let crumbs = &self.world.resource::<Rubble>().crumbs.all;
            (crumbs.as_slice(), raised)
        }
    }

    /// Whether chunk `c`, crushed, leaves small rubble.
    fn sheds(kind: &ConstructionKind, c: usize) -> bool {
        let none = Heaped {
            rises: Vec::new(),
            from: Vec::new(),
            tick: 0,
            ends_s: 0.0,
        };
        let crushed = Broke::Chunk(c, Isometry3d::IDENTITY, none);
        crushed.matter(kind).is_some()
    }

    /// Chunk `c`'s baked joints.
    fn joints_of(kind: &ConstructionKind, c: usize) -> impl Iterator<Item = usize> {
        (kind.layout.joints.iter().enumerate())
            .filter(move |(_, joint)| joint.a == c || joint.b == Side::Chunk(c))
            .map(|(j, _)| j)
    }

    /// A CRUSHED CHUNK LEAVES ITS UNITS ON THE RUBBLE IT ROSE TO, ONCE, THE SAME FOR A PLAYER WHO JOINS
    /// LATER. A joint that only opens leaves none: its chunks are still drawn whole, so a crumb of
    /// theirs would be drawn twice and start between two hulls. The rubble holds the bricks it shows,
    /// and they lie on it, when more runs out there too: bricks that drown leave a bare mound. Mutants:
    /// units laid over the chunk and not over what rose; the rubble's voids counted as brick; what lay
    /// there before not lifted.
    #[test]
    fn a_crushed_chunk_leaves_its_units_on_the_rubble_it_rose_to() {
        let kind = shipped_house();
        let [c, next] = [0, 1].map(|k| {
            (0..kind.layout.blocks.len())
                .filter(|&c| sheds(&kind, c))
                .nth(k)
                .expect("the shipped house has brickwork that sheds rubble")
        });
        // Fixture: away from the house, near the ground and turned about no axis of its frame, the
        // rubble a hand high, and the next chunk's on it twice that.
        let lay = Lay::of(
            Vec3::new(40.0, -49.7, -30.0),
            Quat::from_euler(EulerRot::YXZ, 2.1, -0.4, 0.9),
        );
        let joints: Vec<Event> = joints_of(&kind, c)
            .map(|j| RecordJoint(j as u16))
            .flat_map(|j| [Event::Crack(j), Event::Separate(j)])
            .collect();
        let crushed = Event::Crushed(c as u16, lay, Level::of(-49.88));
        // What is drawn a second after `events`, and the dust they raised.
        let settled = |view: &mut View, events: &[Event]| {
            let raised = view.show(events).1;
            let after: f32 = (0..60).map(|_| view.show(&[]).1).sum();
            let drawn: Vec<_> = (view.show(&[]).0.iter())
                .filter(|crumb| !matches!(crumb.place, Place::Lost))
                .map(|crumb| (crumb.at, crumb.turn, crumb.half, crumb.colour))
                .collect();
            (drawn, raised + after)
        };
        let lie_on_it = |view: &View, seen: &[(Vec3, Quat, Vec3, [f32; 3])]| {
            let ground = ShownGround {
                terrain: view.world.resource::<HeightGrid>(),
                rubble: &view.world.resource::<ShownFill>().0,
            };
            for (at, _, half, _) in seen {
                let off = at.y - ground.height_at(at.xz()) - half.y - motion::CLEAR_M;
                assert!(off.abs() < 1e-3, "{off} m off the rubble");
            }
        };

        let mut present = View::new(&kind, 0.0);
        assert!(
            settled(&mut present, &joints).0.is_empty(),
            "its joints alone"
        );
        let (seen, raised) = settled(&mut present, &[crushed]);
        assert!(raised > 0.0 && !seen.is_empty());
        lie_on_it(&present, &seen);
        let told = present.world.resource::<Messages<BreakShown>>();
        let rose: f32 = (told.iter_current_update_messages())
            .filter_map(|shown| match &shown.broke {
                Broke::Chunk(.., heaped) => {
                    Some(heaped.rises.iter().map(|rise| rise.by).sum::<f32>())
                }
                _ => None,
            })
            .sum();
        let bricks: f32 = (seen.iter())
            .map(|(_, _, half, _)| 8.0 * half.element_product())
            .sum();
        let material = Breakage::new(kind.clone(), 3).live.structure.chunks[c].material;
        let rubble = material.units.expect("brickwork states its units").rubble;
        let holds = rose * NODE * NODE / rubble.bulking;
        assert!(bricks < holds, "{bricks} m³ of {holds} m³");

        let mut joiner = View::new(&kind, 2.0 * SEEN_S);
        let (joined, raised) = settled(&mut joiner, &[joints, vec![crushed]].concat());
        assert!(raised == 0.0 && joined == seen);

        let higher = Event::Crushed(next as u16, lay, Level::of(-49.76));
        let (after, _) = settled(&mut present, &[higher]);
        lie_on_it(&present, &after);
        assert!(
            after.len() > seen.len() / 2,
            "fixture: the higher heap has its own"
        );
    }

    /// A CRUSHED CHUNK'S MATTER IS ALL THERE, ONCE, AND COMES DOWN: its bodies hold no more than it did,
    /// they and its loose bricks weigh what it weighed, and without bodies those land with what all of it
    /// gains in falling as far. Counted by the bricks drawn alone, a crushed wall would patter down like a
    /// hundredth of one, and one that started below it would hang in the air by itself. Mutants: the loose
    /// bricks given the whole mass beside the bodies; a brick let go at any height down to the ground.
    #[test]
    fn a_crushed_chunks_matter_is_all_there_and_comes_down() {
        let kind = shipped_house();
        let blocks = &kind.layout.blocks;
        let c = (0..blocks.len())
            .filter(|&c| sheds(&kind, c))
            .max_by(|&a, &b| {
                let volume = |c: usize| blocks[c].matter(DVec3::ZERO).volume;
                volume(a).total_cmp(&volume(b))
            })
            .expect("the shipped house has brickwork");
        let chunk = Breakage::new(kind.clone(), 3).live.structure.chunks[c];
        // Fixture: 10 m over the view's ground, which lies at -50 m, and its rubble a hand high on that.
        let at = Vec3::new(40.0, -40.0, 0.0);
        let crushed = Event::Crushed(c as u16, Lay::of(at, Quat::IDENTITY), Level::of(-49.88));
        let loose = |view: &View| -> f32 {
            (view.world.resource::<Rubble>().crumbs.all.iter())
                .filter(|crumb| !matches!(crumb.place, Place::Part(_)))
                .map(|crumb| crumb.stands_for_kg)
                .sum()
        };

        let mut near = View::new(&kind, 0.0).beside(at);
        near.show(&[crushed]);
        let bodies = &near.world.resource::<Rubble>().bodies.all;
        let volume: f32 = bodies.iter().map(|body| body.solid.volume).sum();
        let kg: f32 = bodies.iter().map(|body| body.kg).sum();
        assert!(volume > 0.0 && volume <= chunk.volume, "{volume} m³");
        let whole = (kg + loose(&near)) / chunk.mass;
        assert!((whole - 1.0).abs() < 1e-3, "{whole} of it");

        let mut far = View::new(&kind, 0.0);
        far.show(&[crushed]);
        assert!((loose(&far) / chunk.mass - 1.0).abs() < 1e-3);
        let reach = (blocks[c].max - blocks[c].min).length();
        for crumb in &far.world.resource::<Rubble>().crumbs.all {
            let off = (crumb.at.y - at.y).abs();
            assert!(off < reach, "a brick {off} m off it");
        }
        while (far.show(&[]).0.iter()).any(|crumb| matches!(crumb.place, Place::Out(_))) {}
        let mut landed = far.world.resource_mut::<Messages<CrumbLanded>>();
        let landed: f32 = landed.drain().map(|landed| landed.joules).sum();
        // Its bricks leave any height it took up.
        let fell = landed / (chunk.mass * G);
        assert!((7.0..13.0).contains(&fell), "as from {fell} m");
    }

    /// WHAT COMES OFF A CRUSHED CHUNK LIES STILL WITHIN SECONDS, ON THE GROUND, AND ITS BRICKS WITH IT:
    /// pieces that hang, sink or go on trembling show that they are no masonry. Mutants: the bricks of a
    /// clump left where it broke off; one at rest woken by how deep it lay from the start.
    #[test]
    fn what_comes_off_a_crushed_chunk_lies_still_on_the_ground() {
        let kind = shipped_house();
        // Fixture: its chunks of a wall's common size, each tipped over and its foot 5 cm off the ground.
        let chunks = (0..kind.layout.blocks.len())
            .filter(|&c| sheds(&kind, c) && kind.layout.blocks[c].matter(DVec3::ZERO).volume > 0.1);
        let mut met = 0;
        for c in chunks.take(8) {
            let (block, turn) = (&kind.layout.blocks[c], Quat::from_rotation_x(1.4));
            let middle = block.matter(DVec3::ZERO).centroid().as_vec3();
            let foot = (block.points.iter())
                .map(|&p| (turn * (p - middle)).y)
                .fold(f32::INFINITY, f32::min);
            let at = Vec3::new(40.0, -49.95 - foot, 0.0);
            let mut view = View::new(&kind, 0.0).beside(at);
            let lay = Lay::of(at, turn);
            view.show(&[Event::Crushed(c as u16, lay, Level::of(-49.9))]);
            met += view.world.resource::<Rubble>().bodies.all.len();
            for _ in 0..300 {
                view.show(&[]);
            }
            let rubble = view.world.resource::<Rubble>();
            assert_eq!(rubble.bodies.moving(), 0, "chunk {c}");
            for body in &rubble.bodies.all {
                let (top, low) = body.solid.span(body.frame());
                assert!(
                    low > -50.05 && top > -50.0,
                    "chunk {c}: from {low} to {top} m"
                );
            }
            for crumb in &rubble.crumbs.all {
                let Place::Part(part) = crumb.place else {
                    continue;
                };
                let of = rubble.bodies.all.iter().find(|body| body.id == part.body);
                let of = of.expect("its body lasts as long as it does");
                let off = crumb.at.distance(of.drawn * part.at);
                assert!(off < 1e-3, "chunk {c}: {off} m off");
            }
        }
        assert!(met > 20, "fixture: {met} bodies");
    }

    /// A CHUNK THAT MOVES ONTO A CRUMB DRIVES IT OUT AHEAD OF ITS FACE, AND ONE THAT COMES DOWN ON IT
    /// BURIES IT ONCE IT IS IN IT. Masonry falls on loose bricks and is shoved over them; a crumb that
    /// it left lying would stick out of its faces.
    #[test]
    fn a_chunk_drives_a_crumb_out_ahead_of_its_side_and_buries_it_under_its_foot() {
        let kind = shipped_house();
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let ground = HeightGrid::new(
            vec![-50.0; 4].into(),
            2,
            crate::terrain_grid::FIXTURE_EXTENT,
        );
        let bare = ShownFill::default();
        let ground = ShownGround {
            terrain: &ground,
            rubble: &bare.0,
        };
        // Fixture: a frame at 60 Hz in which the chunk alone moves 5 cm along the face that looks
        // most the way asked, toward a crumb that lies `gap` off that face's middle.
        let step = Step {
            now: 1,
            dt: 1.0 / 60.0,
        };
        let half = matter.unit(false);
        let shoved = |toward: fn(Vec3) -> f32, gap: f32| {
            let (c, normal, corners) = (kind.layout.blocks.iter().enumerate())
                .filter(|&(c, _)| sheds(&kind, c))
                .flat_map(|(c, block)| block.faces().into_iter().map(move |(n, on)| (c, n, on)))
                .max_by(|a, b| toward(a.1).total_cmp(&toward(b.1)))
                .expect("the house has brickwork");
            let middle = corners.iter().sum::<Vec3>() / corners.len() as f32;
            let mut site = Site::new(kind.clone(), Isometry3d::IDENTITY, 0);
            for other in (0..kind.layout.blocks.len()).filter(|&other| other != c) {
                site.spend(other, 0);
            }
            site.lay(c, None, Isometry3d::from_translation(normal * 0.05), 1);
            site.enclose();
            let mut crumb = Crumb {
                of: (Entity::PLACEHOLDER, 0),
                matter,
                stands_for_kg: 0.0,
                half,
                colour: [0.0; 3],
                at: middle + normal * gap,
                turn: Quat::IDENTITY,
                place: Place::Ground,
            };
            let sites = [site];
            let scene = Scene {
                sites: &sites,
                ground,
                step,
            };
            let moved = scene.shove(&mut crumb);
            (moved, crumb.place, normal, sites[0].nearest(c, crumb.at).0)
        };
        let sideways = |normal: Vec3| -normal.y.abs();
        let down = |normal: Vec3| -normal.y;
        let (moved, place, normal, gap) = shoved(sideways, half.y + 0.02);
        let Place::Air(flight) = place else {
            panic!("a crumb the side met lies where it lay");
        };
        assert!(moved && flight.velocity.dot(normal) > 0.0 && gap > half.y);
        assert!(!shoved(sideways, half.y + 0.06).0, "out of its reach");
        // Its foot meets the crumb's top first, which it may yet come to rest on.
        assert!(!shoved(down, half.y + 0.03).0);
        assert!(matches!(shoved(down, 0.03).1, Place::Lost));
    }

    /// EVERY BELT MEETS SMALL RUBBLE WITH ITS OWN TANK'S SHOE. Read off another kind's running gear, a
    /// narrow belt throws bricks that lie clear of it, a wide one drives over bricks and leaves them
    /// lying, and a sole meets them higher or lower than it is drawn.
    #[test]
    fn every_belt_meets_a_crumb_with_its_own_tanks_shoe() {
        let house = shipped_house();
        let mut view = View::new(&house, 0.0);
        // Fixture: every kind's tank at the house's own root, level, each on a belt of one flat
        // shoe under it and two that close the loop over it. A belt is read near a broken
        // construction alone, so a row of tanks would leave its reach.
        let kinds = Lineup::of_every_shipped_kind();
        let belts: Vec<(Entity, &Kind)> = (kinds.kinds())
            .map(|kind| {
                let half_pitch = kind.running_gear().geometry().pitch / 2.0;
                let mut frames = BeltFrames::new(LinkFrame::default(), 0.0, 3);
                frames.fit(
                    &[
                        Vec2::new(-half_pitch, 0.0),
                        Vec2::new(half_pitch, 0.0),
                        Vec2::Y,
                    ],
                    0.0,
                    2.0 * half_pitch,
                    Stragglers::Keep,
                );
                let tank = (Tank, kind.share(), Transform::IDENTITY);
                let tank = view.world.spawn(tank).id();
                (view.world.spawn((frames, ChildOf(tank))).id(), kind)
            })
            .collect();
        let blocks = &house.layout.blocks;
        let size = |c: usize| (blocks[c].max - blocks[c].min).element_product();
        let largest = (0..blocks.len())
            .filter(|&c| sheds(&house, c))
            .max_by(|&a, &b| size(a).total_cmp(&size(b)))
            .expect("the house has brickwork");
        let crushed = Event::Crushed(
            largest as u16,
            Lay::of(Vec3::Y * -49.5, Quat::IDENTITY),
            Level::of(-49.8),
        );
        let crumbs = view.show(&[crushed]).0;
        let half = crumbs.first().expect("it leaves its units").half;
        view.show(&[]); // A frame reads its belts before its own crumbs fall.

        let rubble = view.world.resource::<Rubble>();
        for (entity, kind) in belts {
            let model = &kind.running_gear().geometry().model;
            // Whether a crumb `aside` of the sole's middle line and `below` it is met.
            let met = |aside: f32, below: f32| {
                let at = Vec3::new(aside, -model.pin_to_outer - below, 0.0);
                rubble.belts[&entity].touch(at, half).is_some()
            };
            let (edge, id) = (model.width / 2.0 + half.x, kind.id());
            assert!(met(edge - 0.001, 0.0), "{id}: at its side edge");
            assert!(!met(edge + 0.001, 0.0), "{id}: clear of its side edge");
            assert!(met(0.0, half.y - 0.001), "{id}: under its sole");
            assert!(!met(0.0, half.y + 0.001), "{id}: clear of its sole");
        }
    }

    /// AN OPENED JOINT RAISES ITS MORTAR'S DUST ONCE, WHICHEVER EVENTS OPENED IT, AND SHEDS NO CRUMB. A
    /// tank's break records nearly every joint as [`Event::Separate`] alone and a spent chunk's not
    /// at all, so a view that reads only [`Event::Crack`] draws a felled house without dust; one that
    /// reads them all puffs a joint twice that first cracks and then separates or loses its chunk.
    #[test]
    fn an_opened_joint_raises_its_mortars_dust_once_whichever_event_opened_it() {
        let kind = shipped_house();
        let mortar = |j: usize| -> f32 {
            Broke::Joint(j, Gave::Cracked)
                .matter(&kind)
                .map_or(0.0, |matter| {
                    let volume = kind.layout.joints[j].area * matter.units.joint as f32;
                    volume * matter.shed.dust_share
                })
        };
        let (j, b) = (kind.layout.joints.iter().enumerate())
            .filter(|&(j, _)| mortar(j) > 0.0)
            .find_map(|(j, joint)| match joint.b {
                Side::Chunk(b) => Some((j, b)),
                Side::Ground => None,
            })
            .expect("the shipped house has a mortared joint");
        let raised = |age_s: f64, events: &[Event]| -> f32 {
            let mut view = View::new(&kind, age_s);
            (events.iter())
                .map(|&event| {
                    let (crumbs, raised) = view.show(&[event]);
                    assert!(crumbs.is_empty(), "{event:?} sheds a crumb");
                    raised
                })
                .sum()
        };
        let (crack, separate) = (
            Event::Crack(RecordJoint(j as u16)),
            Event::Separate(RecordJoint(j as u16)),
        );
        for events in [&[crack][..], &[separate], &[crack, separate]] {
            assert_eq!(raised(0.0, events), mortar(j), "{events:?}");
        }
        // A spent chunk opens its every joint, but for one that was open.
        let every: f32 = joints_of(&kind, b).map(mortar).sum();
        let spent = Event::Dust(b as u16, [0; 3]);
        for events in [&[spent][..], &[crack, spent], &[crack, separate, spent]] {
            let raised = raised(0.0, events);
            // Summed in another order.
            assert!(
                (raised - every).abs() < 1e-6,
                "{events:?}: {raised} m³ of {every} m³"
            );
        }
        assert_eq!(raised(2.0 * SEEN_S, &[crack, spent]), 0.0, "read late");
    }
}
