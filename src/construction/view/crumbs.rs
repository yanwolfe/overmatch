//! Small rubble: the loose bricks a crushed chunk breaks into, in the game's environment destruction
//! (game state only), drawn on each player's machine. The design, its figures and what lost to it:
//! `.agents/scratch/drawn-rubble-fresh-look-2026-12-23.md`.
//!
//! VIEW ONLY (ADR-0014, ADR-0037). It reads what is drawn, at the shared presentation cursor, and
//! nothing reads it but the dust ([`crate::vfx::RubbleDust`]) and the sound ([`CrumbLanded`]): no
//! collider, nothing replicated, no rollback state, never mounted on the server. Two machines need
//! not agree on where a crumb is.
//!
//! - A crushed chunk ([`Broke::Chunk`]) has left the server and its mesh is gone. Its matter comes loose
//!   by [`loose`]'s law ([`Rubble::take_apart`]): half-size pieces and clumps of bricks ([`apart`]) as
//!   [`bodies`], each in turn coming apart in a landing harder than it holds or under a track, and bricks,
//!   bats, shards and chips ([`forms`]) that fly by themselves ([`flight`]). The rest is a rise of the
//!   shown ground that runs out ([`ShownFill`], drawn by [`heap`]), and the bricks in the top of that
//!   come up with it ([`Rubble::lay_bed`]).
//! - Whatever else knocks matter out of a piece says so once, with [`CameLoose`].
//! - A baked joint shown open ([`Broke::Joint`]) is a cut through chunks still drawn whole: it raises
//!   its mortar as dust and sheds no crumb.
//! - [`Crumbs::shed`] is the one way in for a crumb. At rest on something, what is drawn there moves it
//!   ([`motion`]). Bricks and bats lie on each other ([`stack`]), each for as long as it is held ([`held`]).
//! - [`matter`] holds what each substance sheds, as data; [`beds`] finds a crumb by what carries it;
//!   [`draw`] puts every crumb on the GPU and [`solids`] the half-size pieces.
//!
//! One budget holds for all of it, whatever was broken: what is farthest and oldest sinks into what it
//! lies on in time for what breaks next ([`beds`]). What can hide a tank is the same for everyone who saw it
//! break, from wherever and at whatever setting: the mound ([`fine`]), the half-size pieces that came of each chunk,
//! and how many lumps are kept ([`matter::Limits`]). So are the clumps, but where their bricks find no room, among
//! those that move or among all there are: one then comes off brick by brick ([`Rubble::let_go`]), and that is sooner
//! for some than for others. The setting Rubble says how many loose bricks are drawn and how large
//! ([`matter::Budget`]).
//!
//! A player who joins late reads the whole record: the same bed lies where each crushed chunk's rubble
//! rose, without dust and without what came loose ([`SEEN_S`]), the nearest first where not all find
//! room. What belts did to it since is not replayed.

use std::sync::Arc;

use bevy::asset::AssetEventSystems;
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::system::SystemParam;
use bevy::math::{Affine3A, Mat3};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;

use self::apart::Clump;
use self::beds::{Bed, Crumbs, SINKS_M_S};
use self::bodies::{Around, Bodies, Body, End, New, Shape, Solid, Stander, What};
use self::fine::Fine;
use self::flight::{Flight, SPIN_RAD_S, Scene};
use self::forms::Cut;
use self::loose::{Bar, Bit, Breaks, Push, ball, share};
use self::matter::{Budget, Coat, Matter};
use self::motion::{BEARING_COS, Bounds, Shoe, Site, Step, Touch, Tread};
use self::stack::{Boxes, Other};
use super::{PieceDressed, ShownOnPieces, ShownShape};
use crate::construction::ConstructionKind;
use crate::construction::breakage::{Breakage, Piece, Record};
use crate::construction::fracture::{Block, Fate, Side};
use crate::construction::hole::Hole;
use crate::fill::{NODE, Rise, Runs, ShownFill, ShownGround};
use crate::kind::{Kind, KindId};
use crate::settings::{RubbleDetail, Settings};
use crate::tank::Tank;
use crate::terrain_grid::HeightGrid;
use crate::track::link_view::BeltFrames;
use crate::vfx::{RubbleDust, ViewRng};
use crate::view::ViewFacts;

mod apart;
mod beds;
mod bodies;
mod draw;
pub(crate) use draw::CrumbMaterial;
mod fine;
mod flight;
mod forms;
mod heap;
pub(crate) use heap::MoundMaterial;
mod held;
mod loose;
mod matter;
mod motion;
mod solids;
mod stack;

/// Resolution: a break presented this long after its tick is read from the record, not seen to
/// happen, s: it raises no dust and makes no sound.
const SEEN_S: f64 = 1.0;
/// Resolution: where a brick's length, [`BRICK_M`], spans fewer pixels than this, no more than [`UNTOLD`] loose
/// bits come of a crushed chunk beside its lumps: with its dust they are all one would tell. About 40 m to
/// the bare eye.
const TOLD_PX: f32 = 8.0;
const UNTOLD: usize = 12;
/// DERIVED: a brick's length and its joint, m.
const BRICK_M: f32 = 0.26;
/// Resolution: how many loose bits come of a break at the least, however many fly and lie about.
const LEAST: usize = 12;
/// Resolution: one break may take one part in so many of the room left for what moves, so that the next has
/// some.
const TAKES: usize = 3;
/// Resolution: a whole piece that closes slower than this on one that is crushed lies on it, m/s.
const STRUCK_M_S: f32 = 1.0;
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
        long_ago(self.age_ticks)
    }
}

/// Whether so many ticks ago is too long for what happened to be seen happening.
pub(super) fn long_ago(age_ticks: f64) -> bool {
    age_ticks * crate::sim_tick::SIM_STEP.dt_f64() > SEEN_S
}

#[derive(Clone, Debug)]
pub(crate) enum Broke {
    /// This baked joint of the layout.
    Joint(usize, Gave),
    /// A press crushed this chunk, its centroid lying at this pose in the world, and the shown surface
    /// rises so.
    Chunk(usize, Isometry3d, Vec<Rise>),
    /// What struck this chunk left nothing of it: the velocity its matter left at, m/s in the
    /// construction's frame.
    Dust(usize, Vec3),
    /// This chunk lost a hole: the middle of what that took of it, in the construction's frame, and how
    /// much, m³. None is told of one cut long ago, of which no more is to be seen than the hole.
    Hole(usize, Hole, (Vec3, f32)),
}

/// Matter knocked out of a chunk that is still drawn: the one call for whatever takes bricks out of
/// masonry without crushing it.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct CameLoose {
    /// The chunk it is of, and that one's construction's root.
    pub(crate) of: (Entity, usize),
    /// The middle of what came loose, and how far from there it lay, m.
    pub(crate) at: Vec3,
    pub(crate) reach: f32,
    pub(crate) m3: f32,
    /// How a whole unit of it leaves in the mean, m/s, and how far aside one goes over how far on.
    pub(crate) velocity: Vec3,
    pub(crate) spreads: f32,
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
        match *self {
            Self::Chunk(c, ..) => matter_of(kind, c),
            // A joint opens once, and a round's own dust is its impact's.
            Self::Joint(_, Gave::PartedLater) | Self::Dust(..) | Self::Hole(..) => None,
            Self::Joint(j, _) => {
                let joint = &kind.layout.joints[j];
                let Side::Chunk(b) = joint.b else {
                    return None; // A foot's mortar stays under its wall.
                };
                joint.seam()?; // Chunks at rest on each other hold no mortar.
                matter_of(kind, joint.a).or_else(|| matter_of(kind, b))
            }
        }
    }
}

/// The matter chunk `c` of `kind` sheds; a substance without a row sheds none.
fn matter_of(kind: &ConstructionKind, c: usize) -> Option<&'static Matter> {
    let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
    matter::matter(&kind.asset.materials[usize::from(element.material)])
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

/// One bit of a brick, or the mortar between two.
#[derive(Clone)]
struct Crumb {
    /// The chunk it is of, and that one's construction's root.
    of: (Entity, usize),
    matter: &'static Matter,
    cut: Cut,
    /// How it is drawn ([`forms`]), and what the grain of its faces is read by.
    form: u32,
    seed: u32,
    coat: Coat,
    /// The mass it stands for: loose, its share of what of its chunk is, what is never drawn included.
    stands_for_kg: f32,
    /// Half sides, m: the longest, the least, the middle.
    half: Vec3,
    /// Its centre and turn in the world.
    at: Vec3,
    turn: Quat,
    place: Place,
    /// On the running clock, s.
    born_s: f32,
    /// What draws it; `None` once it is lost.
    record: Option<usize>,
}

impl Crumb {
    /// `bit`, of the chunk `of`.
    fn new(
        of: (Entity, usize),
        (matter, coat): (&'static Matter, Coat),
        bit: Bit,
        place: Place,
        rng: &mut ViewRng,
    ) -> Self {
        let Bit {
            cut,
            half,
            at,
            turn,
        } = bit;
        let mut lane = || rng.range(0.0, 65536.0) as u32;
        let seed = lane() | lane() << 16;
        Self {
            of,
            matter,
            cut,
            form: cut.form(rng),
            seed,
            coat,
            stands_for_kg: 0.0,
            half,
            at,
            turn,
            place,
            born_s: 0.0,
            record: None,
        }
    }

    fn rests(&self) -> bool {
        matches!(self.place, Place::On(_) | Place::Ground(_) | Place::Laid(_))
    }

    /// How far it reaches up and down from its middle, m.
    fn tall(&self) -> f32 {
        (self.half * (self.turn.inverse() * Vec3::Y).abs()).element_sum()
    }

    /// A whole brick of `matter` at `at`.
    #[cfg(test)]
    fn fixture(matter: &'static Matter, at: Vec3, place: Place) -> Self {
        let mut rng = ViewRng::seeded(0);
        let bit = Bit {
            cut: Cut::Whole,
            half: matter.unit(false),
            at,
            turn: Quat::IDENTITY,
        };
        let of = (Entity::PLACEHOLDER, 0);
        Self::new(of, (matter, matter.mortar_coat()), bit, place, &mut rng)
    }
}

/// Where a crumb is.
#[derive(Clone, Copy, Debug)]
enum Place {
    On(Rest),
    /// At rest on the [`Floor`], which stood so high there.
    Ground(f32),
    /// Settled in the top of the rubble, which brought it up.
    Laid(Laid),
    Air(Flight),
    /// A brick of a body, or the mortar between two.
    Part(Part),
    /// Sinking, until its top is `under` the face of the chunk it lay on, so high, m, or under the [`Floor`]: nothing of
    /// it stands out when it goes. It `bears` what lay on it down with it, if it was one that others lie on.
    Melting {
        under: f32,
        bears: bool,
    },
    /// Under what came down on it or rose over it, molten, or off the map: no crumb any more.
    Lost,
}

impl Place {
    /// In the air from now on.
    fn falling(velocity: Vec3) -> Self {
        Self::Air(Flight::of(velocity, Vec3::ZERO))
    }
}

/// At rest on a chunk's face, everything in the construction's frame.
#[derive(Clone, Copy, Debug)]
struct Rest {
    site: usize,
    chunk: usize,
    at: Vec3,
    normal: Vec3,
    turn: Quat,
    /// How far its middle is off that face, m: others may lie between.
    off: f32,
}

/// The node it came up by; where the rubble's surface over it stood as its chunk was crushed, and what it
/// comes to, m; and how high it lies then.
#[derive(Clone, Copy, Debug)]
struct Laid {
    node: IVec2,
    from: f32,
    to: f32,
    lies: f32,
}

impl Laid {
    /// How high it lies while the surface over it stands at `now`: it starts under the fine rubble.
    fn at(&self, now: f32) -> f32 {
        let short = (self.to - now).max(0.0);
        let share = (short / (self.to - self.from)).min(1.0);
        self.lies - short - share * matter::look().bed_m
    }
}

/// Where it is in the body of that number, in its frame.
#[derive(Clone, Copy, Debug)]
struct Part {
    body: u32,
    at: Vec3,
    turn: Quat,
    /// A brick, which comes loose with the body; else mortar, which crumbles.
    brick: bool,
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
    /// The shoes within `reach` of `at`.
    fn over(&self, at: Vec3, reach: f32) -> Vec<&Shoe> {
        (self.shoes.iter())
            .filter(|shoe| Vec3::from(shoe.sole.translation).distance(at) < reach)
            .collect()
    }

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
    shapes: Arc<[Shape]>,
    last: Isometry3d,
    now: Isometry3d,
}

/// What bodies meet of `kind`'s hull: its collision proxies at their authored pose, tank frame.
fn hull_shapes(kind: &Kind) -> Arc<[Shape]> {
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

/// Masonry that comes loose.
#[derive(Clone, Copy)]
struct Source {
    /// The chunk it is of, and that one's construction's root.
    of: (Entity, usize),
    matter: &'static Matter,
    kg_per_m3: f32,
    /// Its construction's frame where it lies, and the point its joints open from.
    frame: Isometry3d,
    from: Vec3,
}

/// A chunk as a press crushed it.
struct Crushed {
    source: Source,
    site: usize,
    breaks: Breaks,
    kg: f32,
    /// The same on every machine.
    seed: u64,
}

/// How a part of something goes on as it comes loose: as it moved there, and with the push it is given.
#[derive(Clone, Copy)]
struct Leaves {
    velocity: Vec3,
    spin: Vec3,
    push: Vec3,
}

/// A bit that comes loose.
struct Thrown {
    bit: Bit,
    leaves: Leaves,
}

impl Source {
    /// A half-size piece of it, or a clump, as it `leaves`.
    fn body(&self, half: Option<usize>, solid: Solid, leaves: Leaves, rng: &mut ViewRng) -> New {
        let open = self.frame * solid.centre - self.from;
        let open = open * (matter::look().gape_m / solid.volume.cbrt());
        let shed = &self.matter.shed;
        let (weakest, strongest) = if half.is_some() {
            shed.halves_hold_m_s
        } else {
            shed.holds_m_s
        };
        New {
            of: self.of,
            half,
            matter: self.matter,
            kg: self.kg_per_m3 * solid.volume,
            frame: Isometry3d::from_translation(open) * self.frame,
            velocity: leaves.velocity + leaves.push,
            spin: leaves.spin + solid.spun(self.frame.rotation, leaves.push, rng),
            holds_m_s: rng.range(weakest, strongest),
            solid,
        }
    }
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
    /// What bodies meet of each kind's hull, made when one first comes near.
    shapes: HashMap<KindId, Arc<[Shape]>>,
    fine: Fine,
    crumbs: Crumbs,
    bodies: Bodies,
    /// The crumbs a frame visits, kept for its room.
    awake: Vec<usize>,
}

impl Rubble {
    /// The site of the construction `root`, which stands at `frame` if it is new.
    fn site(
        &mut self,
        root: Entity,
        kind: &Arc<ConstructionKind>,
        (frame, step): (Isometry3d, Step),
    ) -> usize {
        let sites = &mut self.sites;
        *(self.roots.entry(root)).or_insert_with(|| {
            sites.push(Site::new(kind.clone(), frame, step));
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

    /// How far chunk `crushed` reaches from its middle, m.
    fn reach(&self, crushed: &Crushed) -> f32 {
        self.sites[crushed.site].spheres[crushed.source.of.1].1
    }

    /// Where the mortar's dust leaves a chunk that is crushed: beside each edge of the soles on it, or
    /// from its middle where none is drawn on it.
    fn dusts(&self, crushed: &Crushed) -> Vec<Vec3> {
        let reach = self.reach(crushed);
        let mut at = Vec::new();
        for belt in self.belts.values() {
            let on = belt.over(crushed.breaks.middle, reach);
            if let Some(shoe) = on.get(on.len() / 2) {
                let edge = |side: f32| shoe.sole * (Vec3::X * side * belt.tread.half_width);
                at.extend([edge(-1.0), edge(1.0)]);
            }
        }
        if at.is_empty() {
            at.push(crushed.breaks.middle);
        }
        at
    }

    /// What drives the matter of `crushed` out: the belt with the most shoes over it, or else the whole
    /// piece that closes on it fastest, or else what it came down on. `comes_to` is the rubble's surface
    /// once all of it has run out.
    fn push(&self, crushed: &Crushed, comes_to: ShownGround, step: Step) -> Push {
        let (breaks, reach) = (crushed.breaks, self.reach(crushed));
        let middle = breaks.middle;
        let gap = |at: Vec3| comes_to.height_at(at.xz()) - breaks.foot;
        let belt = (self.belts.values())
            .map(|belt| (belt.tread, belt.over(middle, reach)))
            .max_by_key(|(_, on)| on.len())
            .filter(|(_, on)| !on.is_empty());
        if let Some((tread, on)) = belt {
            let soles = on.iter().map(|shoe| Vec3::from(shoe.sole.translation));
            let middle = soles.clone().sum::<Vec3>() / on.len() as f32;
            let along = (on[on.len() / 2].sole.rotation * Vec3::Z).xz().normalize();
            let off = soles.map(|sole| (sole - middle).xz().dot(along).abs());
            let bar = Bar {
                middle,
                along,
                half: Vec2::new(tread.half_width, off.fold(0.0, f32::max) + tread.half_pitch),
            };
            return Push::under(
                breaks,
                bar,
                middle.y - breaks.foot - gap(middle),
                gap(middle),
            );
        }
        let (left, _) = self.sites[crushed.site].left(crushed.source.of.1, middle);
        let mut about = Bounds::default();
        about.grow(middle, reach);
        let strikes = (self.sites.iter())
            .flat_map(|site| site.near(&about).map(move |c| (site, c)))
            .filter(|&(site, c)| !site.gone(c) && site.nearest(c, middle).0 < reach)
            .map(|(site, c)| {
                let to = (middle - site.spheres[c].0).normalize_or_zero();
                let closes = (site.velocity(c, middle, step) - left).dot(to);
                (closes, site, c)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|&(closes, ..)| closes > STRUCK_M_S);
        match strikes {
            // It stops in it, so half as fast in the mean.
            Some((closes, site, c)) => {
                Push::by(breaks, site.footprint(c), closes / 2.0, gap(middle))
            }
            None => Push::landing(breaks, left.length()),
        }
    }

    /// Lets the matter of a crushed chunk that the surface does not come to cover come loose, each part of
    /// it moving as the chunk did there and as what presses on it drives it: its lumps wherever it is, and no
    /// more loose bits than can be `told`.
    fn take_apart(
        &mut self,
        (crushed, told): (&Crushed, bool),
        comes_to: ShownGround,
        step: Step,
        budget: &Budget,
    ) {
        let terrain = comes_to.terrain;
        let (source, breaks) = (crushed.source, crushed.breaks);
        let (matter, c) = (source.matter, source.of.1);
        let push = self.push(crushed, comes_to, step);
        // Another draw than its bed's, which is the same with and without this.
        let mut rng = ViewRng::seeded(!crushed.seed);
        let site = &self.sites[crushed.site];
        let parts = apart::parts(
            &site.kind,
            (c, self.berths()),
            (matter, &mut rng),
            source.frame,
            |at| comes_to.height_at(at),
            |at| push.spares(at),
        );
        // What it was spent in the middle of.
        let floor = self.fine.floor(terrain);
        let chunk = |at: Vec3| site.left(c, at);
        let leaves = |at: Vec3, m3: f32, rng: &mut ViewRng| {
            let (velocity, spin) = chunk(at);
            Leaves {
                velocity,
                spin,
                push: push.drives(at, m3, rng),
            }
        };
        let (mut clumps, mut loose, mut fines) = (Vec::new(), Vec::new(), Vec::new());
        let shed = |cut: Cut, at: Vec3, rng: &mut ViewRng, loose: &mut Vec<Thrown>| {
            let bit = Bit::of(matter, cut.max(budget.finest), at, rng);
            if at.y > floor.height_at(at.xz()) {
                let leaves = leaves(at, bit.m3(), rng);
                loose.push(Thrown { bit, leaves });
            }
        };
        let brick = matter.unit(false).x;
        for clump in parts.clumps {
            let at = source.frame * clump.solid.centre;
            fines.push(at);
            if push.breaks(at) {
                // Broken where it lies.
                for bit in clump.bits.iter().filter(|bit| bit.brick) {
                    let at = source.frame * bit.at;
                    for cut in matter.broken(&mut rng) {
                        let aside = ball(&mut rng) * brick / 2.0;
                        shed(cut, at + aside, &mut rng, &mut loose);
                    }
                }
            } else {
                // What its joints were made of.
                let (least, most) = matter.shed.chips;
                let chips = rng.range(least as f32, most as f32 + 1.0) as usize;
                for _ in 0..chips {
                    let aside = ball(&mut rng) * brick;
                    shed(Cut::Chip, at + aside, &mut rng, &mut loose);
                }
                clumps.push(clump);
            }
        }
        if !fines.is_empty() {
            for _ in 0..(matter.shed.fines_per_m3 * breaks.m3) as usize {
                let at = fines[(rng.next_f32() * fines.len() as f32) as usize];
                let aside = ball(&mut rng) * brick;
                shed(Cut::Chip, at + aside, &mut rng, &mut loose);
            }
        }
        let mut kg = crushed.kg;
        for (half, solid) in parts.halves {
            let leaves = leaves(source.frame * solid.centre, solid.volume, &mut rng);
            let new = source.body(Some(half), solid, leaves, &mut rng);
            kg -= new.kg;
            self.bodies.add(new, floor);
        }
        let clumps = (clumps.into_iter())
            .map(|clump| {
                let at = source.frame * clump.solid.centre;
                let leaves = leaves(at, clump.solid.volume, &mut rng);
                (clump, leaves)
            })
            .collect();
        kg -= self.let_go(&source, clumps, &mut loose, terrain, budget, &mut rng);
        let most = if told { usize::MAX } else { UNTOLD };
        self.throw(
            source.of,
            matter,
            (loose, kg),
            (LEAST, most),
            budget,
            &mut rng,
        );
    }

    /// How many lumps and half-size pieces one break may set going.
    fn berths(&self) -> usize {
        let moving = matter::limits().moving;
        (moving.saturating_sub(self.bodies.moving())).div_ceil(TAKES)
    }

    /// How many bits move, those in the clumps that do counted as if they had come off.
    fn stirring(&self) -> usize {
        let moving = self.bodies.all.iter().filter(|body| body.moving());
        let held: usize = moving.map(|body| self.crumbs.on(Bed::Body(body.id))).sum();
        self.crumbs.flying() + held
    }

    /// Lets `clumps` go as each leaves: those of more than one brick as bodies, the largest first, while
    /// there is room, and the rest brick by brick, into `loose`. How much the bodies weigh, kg.
    fn let_go(
        &mut self,
        source: &Source,
        mut clumps: Vec<(Clump, Leaves)>,
        loose: &mut Vec<Thrown>,
        terrain: &HeightGrid,
        budget: &Budget,
        rng: &mut ViewRng,
    ) -> f32 {
        let matter = source.matter;
        let floor = self.fine.floor(terrain);
        let room = self.berths();
        let free = matter::limits().lumped.saturating_sub(self.stirring());
        let mut free = free.div_ceil(TAKES);
        clumps.sort_by(|(a, _), (b, _)| b.solid.volume.total_cmp(&a.solid.volume));
        let mut kg = 0.0;
        for (nth, (clump, leaves)) in clumps.into_iter().enumerate() {
            let bricks = clump.bits.iter().filter(|bit| bit.brick).count();
            if nth >= room || bricks == 1 || clump.bits.len() > free.min(self.crumbs.room(budget)) {
                for bit in clump.bits.iter().filter(|bit| bit.brick) {
                    let bit = Bit {
                        cut: matter.cut_of(bit.half),
                        half: bit.half,
                        at: source.frame * bit.at,
                        turn: source.frame.rotation * bit.turn,
                    };
                    if bit.at.y > floor.height_at(bit.at.xz()) {
                        loose.push(Thrown { bit, leaves });
                    }
                }
                continue;
            }
            free -= clump.bits.len();
            let centre = clump.solid.centre;
            let new = source.body(None, clump.solid, leaves, rng);
            kg += new.kg;
            let stands_for_kg = new.kg / bricks as f32;
            let (frame, turn) = (new.frame, new.frame.rotation);
            let body = self.bodies.add(new, floor);
            for bit in clump.bits {
                let cut = matter.cut_of(bit.half);
                let coat = if bit.brick {
                    matter.coat(cut, rng)
                } else {
                    matter.mortar_coat()
                };
                let part = Part {
                    body,
                    at: bit.at - centre,
                    turn: bit.turn,
                    brick: bit.brick,
                };
                let drawn = Bit {
                    cut,
                    half: bit.half,
                    at: frame * bit.at,
                    turn: turn * bit.turn,
                };
                let place = Place::Part(part);
                let mut crumb = Crumb::new(source.of, (matter, coat), drawn, place, rng);
                crumb.stands_for_kg = if bit.brick { stands_for_kg } else { 0.0 };
                self.crumbs.shed(crumb, budget);
            }
        }
        kg
    }

    /// Sheds these bits of the chunk `of`, which stand for so much, kg: the largest first, while there is
    /// room, `least` at the least and `most` at the most. The least may fly over the limit, for as long as the
    /// bits that do then take to fall: past it each is laid down where it lands.
    fn throw(
        &mut self,
        of: (Entity, usize),
        matter: &'static Matter,
        (mut loose, kg): (Vec<Thrown>, f32),
        (least, most): (usize, usize),
        budget: &Budget,
        rng: &mut ViewRng,
    ) {
        let free = matter::limits().thrown.saturating_sub(self.stirring());
        let spare = (free.min(self.crumbs.spare(budget))).div_ceil(TAKES);
        loose.sort_by(|a, b| b.bit.m3().total_cmp(&a.bit.m3()));
        loose.truncate(spare.clamp(least, most).min(self.crumbs.room(budget)));
        let all: f32 = loose.iter().map(|thrown| thrown.bit.m3()).sum();
        for Thrown { bit, leaves } in loose {
            let spin = leaves.spin + bit.spun(leaves.push, rng);
            let place = Place::Air(Flight::of(leaves.velocity + leaves.push, spin));
            let coat = matter.coat(bit.cut, rng);
            let mut crumb = Crumb::new(of, (matter, coat), bit, place, rng);
            crumb.stands_for_kg = kg * bit.m3() / all;
            self.crumbs.shed(crumb, budget);
        }
    }

    /// Throws what came loose out of a chunk that stays.
    fn knock_out(&mut self, loose: &CameLoose, matter: &'static Matter, budget: &Budget) {
        let CameLoose {
            of,
            at,
            reach,
            m3,
            velocity,
            spreads,
        } = *loose;
        // Any draw will do, but another at another place.
        let mut rng = ViewRng::seeded(u64::from(at.x.to_bits()) << 32 | u64::from(at.z.to_bits()));
        let unit_m3 = matter.unit_m3();
        let bricks = (m3 / unit_m3 + rng.next_f32()) as usize;
        let cuts: Vec<Cut> = (0..bricks)
            .flat_map(|_| matter.loosened(&mut rng))
            .collect();
        let thrown = (cuts.into_iter())
            .map(|cut| {
                let lay = at + ball(&mut rng) * reach;
                let bit = Bit::of(matter, cut.max(budget.finest), lay, &mut rng);
                let way = velocity + velocity.length() * spreads * ball(&mut rng);
                Thrown {
                    bit,
                    leaves: Leaves {
                        velocity: Vec3::ZERO,
                        spin: Vec3::ZERO,
                        push: way * share(1.0, bit.m3() / unit_m3, &mut rng),
                    },
                }
            })
            .collect();
        // What it weighs is heard as the round's own work.
        self.throw(
            of,
            matter,
            (thrown, 0.0),
            (LEAST, usize::MAX),
            budget,
            &mut rng,
        );
    }

    /// Lays the bricks in the top of a crushed chunk's rubble under the nodes that rise, to come up with
    /// it. `shown` is the surface as it stands, and `comes_to` once all has run out. Where there is no room for
    /// them a node stays bare.
    fn lay_bed(
        &mut self,
        crushed: &Crushed,
        rises: &[Rise],
        (shown, comes_to): (ShownGround, ShownGround),
        budget: &Budget,
    ) {
        let (of, matter) = (crushed.source.of, crushed.source.matter);
        let (look, laid_of) = (matter::look(), matter.bed(budget.laid));
        for &Rise { node, by } in rises {
            // Each node its own, so that its bricks are the same whatever found room elsewhere.
            let mut rng = ViewRng::seeded(crushed.seed ^ heap::seed(node).rotate_left(17));
            let middle = node.as_vec2() * NODE;
            let faces = motion::slope(|at| comes_to.height_at(at), middle);
            // Where less rises than the top of the rubble is deep, some of what lay there still shows.
            let fresh = (by / look.bed_m).min(1.0) * NODE * NODE / faces.y;
            let cuts: Vec<Cut> = (laid_of.iter())
                .flat_map(|&(cut, per_m2)| {
                    let count = (per_m2 * fresh + rng.next_f32()) as usize;
                    std::iter::repeat_n(cut, count)
                })
                .collect();
            let away = (middle.extend(comes_to.height_at(middle)).xzy()).distance(self.crumbs.eye);
            if cuts.is_empty() && self.crumbs.has_bed(node) {
                continue; // Too little rises for a brick of its own.
            }
            if cuts.is_empty() || !self.crumbs.lays(cuts.len(), away, budget) {
                self.fine.bare(node);
                continue;
            }
            self.fine.bedded(node);
            for cut in cuts {
                let mut aside = || rng.range(-0.5, 0.5);
                let at = (node.as_vec2() + Vec2::new(aside(), aside())) * NODE;
                let (from, to) = (shown.height_at(at), comes_to.height_at(at));
                let mut bit = Bit::of(matter, cut, at.extend(0.0).xzy(), &mut rng);
                let flat = Quat::from_rotation_y(rng.range(0.0, std::f32::consts::TAU));
                let tipped = Quat::from_scaled_axis(ball(&mut rng) * look.tipped_rad);
                bit.turn = tipped * Quat::from_rotation_arc(Vec3::Y, faces) * flat;
                let coat = matter.coat(cut, &mut rng);
                let mut crumb = Crumb::new(of, (matter, coat), bit, Place::Lost, &mut rng);
                // From half in the fine rubble to on it, and under what tracks run on.
                let fine = (self.fine.floor(comes_to.terrain)).under_bed(comes_to, at);
                let tall = crumb.tall();
                let most = (to - tall).max(fine + tall / 2.0);
                let laid = Laid {
                    node,
                    from: from.min(to - motion::CLEAR_M),
                    to,
                    lies: (fine + tall * rng.next_f32()).min(most),
                };
                (crumb.at.y, crumb.place) = (laid.at(from), Place::Laid(laid));
                self.crumbs.shed(crumb, budget);
            }
        }
    }

    /// Now and then, weighs again what is drawn. Where a bed is to go the fine rubble comes up over it first, so
    /// that the mound stays as high, and what then still stands out sinks.
    fn review(&mut self, budget: &Budget) {
        if !self.crumbs.is_due() {
            return;
        }
        for node in self.fine.fill() {
            self.crumbs.melt_bed(node);
        }
        let fine = &self.fine;
        for node in self.crumbs.review(budget, |node| fine.is_bare(node)) {
            self.fine.bare(node);
        }
    }

    /// Lifts the crumbs on the ground with the rubble that ran out under them, and hides one it covered. Where the
    /// fine rubble only comes up in place of a bed they stay, as a lump does that lies with them ([`Fine::ran`]).
    fn lift(&mut self, ground: ShownGround) {
        let ran: HashSet<IVec2> = self.fine.ran().iter().copied().collect();
        // Whether it ran out at a corner of the cell about `at`.
        let runs = |at: Vec2| {
            let cell = (at / NODE).floor().as_ivec2();
            let corners = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE];
            corners.iter().any(|&corner| ran.contains(&(cell + corner)))
        };
        let beds: HashSet<Bed> = (self.fine.rose().iter())
            .flat_map(|node| {
                let at = (node.as_vec2() * NODE).extend(0.0).xzy();
                Bed::squares(Bed::Ground, at, NODE).chain(Bed::squares(Bed::Laid, at, NODE))
            })
            .collect();
        let met: Vec<usize> = (beds.into_iter())
            .flat_map(|bed| self.crumbs.carried(bed))
            .copied()
            .collect();
        let mut covers = Vec::new();
        for i in met {
            let mut crumb = self.crumbs.all[i].clone();
            let (at, tall) = (crumb.at.xz(), crumb.tall());
            let floor = self.fine.floor(ground.terrain).height_at(at);
            let covered = match &mut crumb.place {
                Place::Ground(stood) => {
                    let covered = floor > crumb.at.y + tall;
                    let rises = floor - std::mem::replace(stood, floor);
                    if rises != 0.0 && runs(at) {
                        crumb.at.y += rises;
                        self.crumbs.doubts.brick(i);
                    }
                    covered
                }
                Place::Laid(laid) => {
                    crumb.at.y = laid.at(ground.height_at(at));
                    let covered = floor > laid.lies + tall;
                    covers.extend(covered.then_some(laid.node));
                    covered
                }
                place => unreachable!("{place:?} is filed under no square"),
            };
            if covered {
                self.crumbs.cover(i);
            } else {
                self.crumbs.put(i, crumb);
            }
        }
        for node in covers {
            if !self.crumbs.has_bed(node) {
                self.fine.bare(node);
            }
        }
    }

    /// Where every site's chunks are drawn now.
    fn follow_chunks(&mut self, drawn: &Shown, step: Step) {
        let now = step.now;
        for (&root, &site) in &self.roots {
            let site = &mut self.sites[site];
            let Ok((pose, shown, on_pieces)) = drawn.broken.get(root) else {
                continue; // Despawned with its world, whose next record clears this site.
            };
            if site.moved(now) || shown.is_changed() || on_pieces.is_changed() {
                let frame = pose.to_isometry();
                for (c, fate) in shown.0.fate.iter().enumerate() {
                    if *fate == Fate::Dust {
                        site.spend(c, now);
                    } else if !on_pieces.0.contains(&c) {
                        site.lay(c, None, frame, step);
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
                    site.lay(usize::from(c), Some(entity), frame, step);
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
                shapes: (self.shapes.entry(kind.id().clone()))
                    .or_insert_with(|| hull_shapes(kind))
                    .clone(),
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

    /// Move every body through this frame, and with each its bricks; one that landed harder than it holds
    /// or that a track closed on comes apart, and one that rubble covers is no more.
    fn move_bodies(
        &mut self,
        step: Step,
        terrain: &HeightGrid,
        budget: &Budget,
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
        let rose: Vec<Vec2> = (self.fine.ran().iter())
            .map(|node| node.as_vec2() * NODE)
            .collect();
        let around = Around {
            sites: &self.sites,
            ground: self.fine.floor(terrain),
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
        for body in (self.bodies.all.iter()).filter(|body| body.redrawn || body.strayed) {
            (self.crumbs).carry(Bed::Body(body.id), body.strayed, |crumb| {
                let Place::Part(part) = crumb.place else {
                    unreachable!("only its own bricks are filed under a body");
                };
                crumb.at = body.drawn * part.at;
                crumb.turn = body.drawn.rotation * part.turn;
            });
        }
        for (body, end) in ended {
            if end == End::Hidden {
                self.crumbs.hide(Bed::Body(body.id));
            } else {
                self.part(&body, terrain, budget);
            }
        }
    }

    /// `body` comes apart, a clump into its bricks and a half-size piece into its clumps: each goes on as it
    /// moved there, and away from the middle by its share of the landing that did it.
    fn part(&mut self, body: &Body, terrain: &HeightGrid, budget: &Budget) {
        let (of, matter) = (body.of, body.matter);
        // Any draw will do: nothing was seen of how it was laid.
        let mut rng = ViewRng::seeded(u64::from(body.id));
        let middle = Vec3::from(body.drawn.translation);
        let pushed_m_s = matter.shed.parts * body.landed_m_s();
        let unit_m3 = matter.unit_m3();
        let leaves = |at: Vec3, m3: f32, rng: &mut ViewRng| Leaves {
            velocity: body.velocity_at(at),
            spin: body.spin(),
            push: (at - middle).normalize_or_zero() * pushed_m_s * share(1.0, m3 / unit_m3, rng),
        };
        let mut loose = Vec::new();
        let (least, most) = matter.shed.chips;
        let floor = self.fine.floor(terrain);
        for _ in 0..rng.range(least as f32, most as f32 + 1.0) as usize {
            let at = middle + ball(&mut rng) * matter.unit(false).x;
            if at.y > floor.height_at(at.xz()) {
                let bit = Bit::of(matter, Cut::Chip.max(budget.finest), at, &mut rng);
                let leaves = leaves(at, bit.m3(), &mut rng);
                loose.push(Thrown { bit, leaves });
            }
        }
        let Some(half) = body.half else {
            self.crumbs.loosen(body, floor, |crumb| {
                let leaves = leaves(crumb.at, 8.0 * crumb.half.element_product(), &mut rng);
                let spin = loose::spun((crumb.half, crumb.turn), leaves.push, &mut rng);
                Flight::of(leaves.velocity + leaves.push, leaves.spin + spin)
            });
            // Its bricks stand for all of it.
            self.throw(of, matter, (loose, 0.0), (0, usize::MAX), budget, &mut rng);
            return;
        };
        let source = Source {
            of,
            matter,
            kg_per_m3: body.kg / body.solid.volume,
            frame: body.frame(),
            from: middle,
        };
        let kind = &self.sites[self.roots[&of.0]].kind;
        let m3 = body.solid.volume;
        let clumps = apart::clumps_of(kind, (of.1, half), m3, (matter, &mut rng));
        let clumps = (clumps.into_iter())
            .map(|clump| {
                let at = source.frame * clump.solid.centre;
                let leaves = leaves(at, clump.solid.volume, &mut rng);
                (clump, leaves)
            })
            .collect();
        let kg = body.kg - self.let_go(&source, clumps, &mut loose, terrain, budget, &mut rng);
        self.throw(
            of,
            matter,
            (loose, kg),
            (LEAST, usize::MAX),
            budget,
            &mut rng,
        );
    }

    /// Moves every crumb that goes by itself or sinks, and those on and near a chunk or a shoe that moved; then asks
    /// whether what lies near anything that went in this frame is still held ([`held`]).
    fn stir(
        &mut self,
        step: Step,
        terrain: &HeightGrid,
        budget: &Budget,
        mut land: impl FnMut(CrumbLanded),
    ) {
        let (stirring, settling) = (self.stirring(), matter::limits().settling);
        let scene = Scene {
            sites: &self.sites,
            floor: self.fine.floor(terrain),
            step,
            touched_s: flight::settles_s(
                settling.saturating_sub(stirring) as f32 / settling as f32,
            ),
        };
        let crumbs = &mut self.crumbs;
        // First those: what a chunk lets go in this frame flies from the next on.
        self.awake.extend_from_slice(crumbs.carried(Bed::Air));
        self.awake.extend_from_slice(crumbs.carried(Bed::Melting));
        let mut chunks: HashMap<Bed, Vec<(usize, usize)>> = HashMap::default();
        let mut beds: HashSet<Bed> = HashSet::default();
        for (s, site) in scene.sites.iter().enumerate() {
            for c in site.stirred(step.now) {
                let strays = site.strays(c, step.now);
                crumbs.carry(Bed::Chunk(s, c), strays, |crumb| scene.ride(crumb));
                let (centre, radius) = site.swept(c, step.now);
                for square in Bed::squares(Bed::Ground, centre, radius + crumbs.reach) {
                    chunks.entry(square).or_default().push((s, c));
                }
                let mut about = Bounds::default();
                about.grow(centre, radius);
                beds.extend(scene.beds(&about));
            }
        }
        beds.extend(chunks.keys().copied());
        let belts: Vec<&Belt> = self.belts.values().filter(|belt| belt.moved).collect();
        for belt in &belts {
            beds.extend(scene.beds(&belt.bounds));
            beds.extend((belt.shoes.iter()).flat_map(|shoe| {
                Bed::squares(Bed::Ground, shoe.sole.translation.into(), belt.tread.reach)
            }));
        }
        for bed in beds {
            self.awake.extend_from_slice(crumbs.carried(bed));
        }
        let loose = Boxes::loose(crumbs, &scene);
        let held = |crumbs: &Crumbs| Boxes::held(crumbs, &self.bodies, step.dt);
        let stirs = Stirs {
            held: (!loose.is_empty()).then(|| held(crumbs)),
            scene,
            belts,
            chunks,
            loose,
        };
        let went: Vec<Went> = (self.awake.drain(..))
            .filter_map(|i| stirs.goes(crumbs, i))
            .collect();
        let (mut split, mut landed) = (Vec::new(), Vec::new());
        for Went {
            i,
            mut crumb,
            struck,
            touched,
        } in went
        {
            if touched {
                crumbs.doubts.brick(i);
            }
            if struck > 0.0 {
                land(CrumbLanded {
                    of: crumb.of,
                    at: crumb.at,
                    joules: crumb.stands_for_kg * struck * struck / 2.0,
                });
            }
            if struck > crumb.matter.shed.splits_m_s && crumb.cut >= Cut::Bat {
                split.push((i, struck));
            }
            if let Place::Air(flight) = crumbs.all[i].place
                && let Some(lies) = Other::at_rest(&crumb)
            {
                // Two may have come to rest in each other, neither having seen that the other did.
                if (landed.iter()).any(|other: &Other| other.depth(&crumb) > flight::RESTS_M) {
                    crumb.place = Place::Air(Flight {
                        touched_s: flight.touched_s,
                        ..default()
                    });
                } else {
                    landed.push(lies);
                }
            }
            crumbs.put(i, crumb);
        }
        if !crumbs.doubts.is_empty() {
            let held = stirs.held.unwrap_or_else(|| held(crumbs));
            crumbs.ask(&stirs.scene, &held);
        }
        for (i, struck) in split {
            self.split(i, struck, budget);
        }
    }

    /// Crumb `i` struck something at `struck` m/s, and splinters come off it there: none leaves faster.
    fn split(&mut self, i: usize, struck: f32, budget: &Budget) {
        let crumb = &self.crumbs.all[i];
        let (of, matter, at, tall) = (crumb.of, crumb.matter, crumb.at, crumb.tall());
        // Any draw will do, but another for each.
        let mut rng = ViewRng::seeded(u64::from(self.frame) << 32 | i as u64);
        let loose = (0..(struck / matter.shed.splits_m_s) as usize)
            .map(|_| {
                let out = ball(&mut rng);
                let out = out.with_y(out.y.abs());
                let bit = Bit::of(
                    matter,
                    Cut::Chip.max(budget.finest),
                    at + tall * out,
                    &mut rng,
                );
                let most = share(matter.shed.restitution, 1.0, &mut rng).min(1.0);
                Thrown {
                    bit,
                    leaves: Leaves {
                        velocity: Vec3::ZERO,
                        spin: Vec3::ZERO,
                        push: out * struck * most,
                    },
                }
            })
            .collect();
        self.throw(of, matter, (loose, 0.0), (0, usize::MAX), budget, &mut rng);
    }
}

/// What may move small rubble in a frame, all of it as that began: in what order its crumbs are asked does not show.
struct Stirs<'a> {
    scene: Scene<'a>,
    /// The belts that move.
    belts: Vec<&'a Belt>,
    /// The chunks that moved or were spent, by the squares of the terrain they were or are over.
    chunks: HashMap<Bed, Vec<(usize, usize)>>,
    /// The bits that go by themselves, and if there are any the bricks that bodies hold.
    loose: Boxes,
    held: Option<Boxes>,
}

/// What a frame made of crumb `i`.
struct Went {
    i: usize,
    crumb: Crumb,
    /// The fastest it came down on something, m/s.
    struck: f32,
    /// A chunk that may hold it has strayed.
    touched: bool,
}

impl Stirs<'_> {
    /// Takes crumb `i` through the frame; `None` where nothing moved it.
    fn goes(&self, crumbs: &Crumbs, i: usize) -> Option<Went> {
        let scene = &self.scene;
        let mut crumb = crumbs.all[i].clone();
        let mut struck = 0.0;
        let mut moved = match crumb.place {
            Place::Melting { under, .. } => {
                crumb.at.y -= SINKS_M_S * scene.step.dt;
                if crumb.at.y + crumb.tall() <= under.max(scene.floor.height_at(crumb.at.xz())) {
                    crumb.place = Place::Lost;
                }
                true
            }
            Place::Air(flight) => {
                let mut others: Vec<Other> = Vec::new();
                if crumb.stacks() {
                    let about = (crumb.at, scene.meets_within(&crumb, &flight));
                    let beds = scene.carriers(about, crumbs.reach);
                    others.extend(crumbs.lying(beds, about).map(|(_, other)| other));
                    others.extend(self.loose.about(i, about));
                    others.extend(self.held.iter().flat_map(|held| held.about(i, about)));
                }
                struck = scene.fly(&mut crumb, flight, &mut others);
                true
            }
            Place::On(_) | Place::Ground(_) | Place::Laid(_) | Place::Part(_) | Place::Lost => {
                false
            }
        };
        let chunks = (self.chunks.get(&Bed::under(crumb.at))).map_or(&[][..], Vec::as_slice);
        let touched = scene.strayed_from(&crumb, chunks);
        moved |= scene.shove(&mut crumb, chunks);
        moved |= self.belts.iter().any(|belt| scene.tread(&mut crumb, belt));
        if moved && !scene.floor.contains(crumb.at.xz()) {
            crumb.place = Place::Lost; // Off the map there is nothing to land on.
        }
        (moved || touched).then_some(Went {
            i,
            crumb,
            struck,
            touched,
        })
    }
}

/// What moves a crumb at rest.
impl Scene<'_> {
    /// The chunks that may touch `bounds`.
    fn beds(&self, bounds: &Bounds) -> impl Iterator<Item = Bed> {
        (self.sites.iter().enumerate())
            .flat_map(move |(s, site)| site.near(bounds).map(move |c| Bed::Chunk(s, c)))
    }

    /// What may carry bits whose longest half side is `reach` m at the most, `within` m of `at`.
    fn carriers(&self, (at, within): (Vec3, f32), reach: f32) -> impl Iterator<Item = Bed> {
        // A box reaches to its corners.
        let within = within + reach * 3.0_f32.sqrt();
        let mut about = Bounds::default();
        about.grow(at, within);
        let chunks: Vec<Bed> = self.beds(&about).collect();
        Bed::squares(Bed::Ground, at, within).chain(chunks)
    }

    /// Carry a crumb at rest on a chunk where the chunk went, and drop it once the face tilts past
    /// what friction holds or the chunk is spent.
    fn ride(&self, crumb: &mut Crumb) {
        let Place::On(rest) = crumb.place else {
            unreachable!("only what lies on a chunk is filed under it");
        };
        let site = &self.sites[rest.site];
        let frame = site.frame(rest.chunk);
        crumb.at = frame * rest.at;
        crumb.turn = frame.rotation * rest.turn;
        if site.gone(rest.chunk)
            || !motion::holds(frame.rotation * rest.normal, crumb.matter.friction)
        {
            let velocity = site.velocity(rest.chunk, crumb.at, self.step);
            crumb.place = Place::falling(velocity);
        }
    }

    /// Whether one of `chunks` that `crumb`, a brick at rest, touches but does not ride on has strayed: it may have held
    /// that. What rides on one is in doubt with it ([`Crumbs::carry`]).
    fn strayed_from(&self, crumb: &Crumb, chunks: &[(usize, usize)]) -> bool {
        let rides = match crumb.place {
            Place::On(rest) => Some((rest.site, rest.chunk)),
            _ => None,
        };
        let now = self.step.now;
        Other::at_rest(crumb).is_some()
            && (chunks.iter())
                .filter(|&&chunk| rides != Some(chunk))
                .filter(|&&(s, c)| self.sites[s].strays(c, now))
                .any(|&(s, c)| held::touches(self.sites[s].passed(c, crumb.at, now), crumb))
    }

    /// Drive a crumb at rest out of a chunk that moved onto it, as an edge does; one that came down
    /// on it buries it. Whether one of `chunks` did.
    fn shove(&self, crumb: &mut Crumb, chunks: &[(usize, usize)]) -> bool {
        if !matches!(crumb.place, Place::On(_) | Place::Ground(_)) {
            return false;
        }
        let half = crumb.half.y;
        for &(s, c) in chunks {
            let site = &self.sites[s];
            let (centre, radius) = site.spheres[c];
            if site.gone(c) || centre.distance(crumb.at) > radius + half {
                continue;
            }
            let (gap, normal) = site.nearest(c, crumb.at);
            let bears = normal.y < -BEARING_COS;
            let reach = if bears { 0.0 } else { flight::lies_off(half) };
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
        false
    }

    /// Whether `belt` moved a crumb: threw it off an edge, rolled or squeezed it along between a sole and
    /// what it lies on, or pressed it into that.
    fn tread(&self, crumb: &mut Crumb, belt: &Belt) -> bool {
        let tall = crumb.tall();
        let Some((touch, sole)) = belt.touch(crumb.at, crumb.half.with_y(tall)) else {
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
            Place::Ground(_) => (Vec3::ZERO, Some(Vec3::Y)),
            Place::Air(flight) => (flight.velocity, None),
            // The rubble, or its body, has it.
            Place::Laid(_) | Place::Part(_) | Place::Melting { .. } | Place::Lost => return false,
        };
        match (touch, face) {
            (Touch::Edge(normal), _) => {
                let Some(after) = motion::strike(sole, under, normal, crumb.matter) else {
                    return false;
                };
                let spin = loose::spin_of((crumb.half, crumb.turn), -normal * tall, after - under);
                crumb.place = Place::Air(Flight::of(after, spin));
                true
            }
            (Touch::Under(_, deep), None) => {
                // Nothing lies under one in the air to press it against.
                let pressed = matches!(crumb.place, Place::Air(flight) if flight.touched_s > 0.0);
                let gone = pressed && deep > crumb.matter.shed.sinks_m;
                if gone {
                    crumb.place = Place::Lost;
                }
                gone
            }
            (Touch::Under(aside, _), Some(face)) => {
                let face = face.normalize();
                let over = sole - under;
                if over.length() <= motion::STILL_M_S {
                    return false;
                }
                let (rolled, squeezed) = motion::press(over, face, aside, 2.0 * tall, self.step.dt);
                crumb.at += (rolled + squeezed) * self.step.dt;
                let spin = (face.cross(rolled) / tall).clamp_length_max(SPIN_RAD_S);
                crumb.place = Place::Air(Flight::of(under + rolled, spin));
                true
            }
        }
    }
}

/// What this view draws that small rubble lies on and is moved by, and the player's own view.
#[derive(SystemParam)]
struct Shown<'w, 's> {
    built: Query<'w, 's, (&'static Breakage, &'static Transform), Without<Piece>>,
    /// Those something has broken of.
    broken: Query<
        'w,
        's,
        (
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
    eye: Query<'w, 's, &'static GlobalTransform, With<crate::view::PlayerView>>,
    /// Absent until the view is first measured.
    lens: Option<Res<'w, ViewFacts>>,
}

impl Shown<'_, '_> {
    fn eye(&self) -> &GlobalTransform {
        let view = self.eye.single();
        view.expect("the one player view a root that draws spawns at startup and keeps")
    }

    /// Whether the player can tell a loose brick at `at` ([`TOLD_PX`]).
    fn tells(&self, at: Vec3) -> bool {
        self.lens.as_ref().is_some_and(|lens| {
            self.eye().translation().distance(at) < lens.sub_pixel_distance_m(BRICK_M, TOLD_PX)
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
    (record, settings): (Res<Record>, Option<Res<Settings>>),
    time: Res<Time>,
    ground: Res<HeightGrid>,
    (mut breaks, mut loosened): (MessageReader<BreakShown>, MessageReader<CameLoose>),
    drawn: Shown,
    mut dust: MessageWriter<RubbleDust>,
    mut landed: MessageWriter<CrumbLanded>,
) {
    let rubble = &mut *rubble;
    if rubble.generation != record.generation {
        // A new world, or the next ledger, whose breaks are presented again from its start.
        *rubble = Rubble {
            generation: record.generation,
            shapes: std::mem::take(&mut rubble.shapes),
            ..default()
        };
    }
    rubble.fine.rests();
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return; // Paused: the presentation clock, and so every break, waits with it.
    }
    rubble.frame = rubble.frame.wrapping_add(1);
    let step = Step {
        now: rubble.frame,
        dt,
    };
    rubble.crumbs.clock_s += dt;
    rubble.crumbs.eye = drawn.eye().translation();
    // A root that mounts no settings draws the best.
    let detail = settings.map_or(RubbleDetail::High, |settings| settings.rubble);
    let budget = matter::budget(detail);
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
        let Ok((breakage, pose)) = drawn.built.get(shown.construction) else {
            continue; // Despawned with its world since the break was presented.
        };
        let Some(matter) = shown.broke.matter(&breakage.kind) else {
            continue; // It loosens nothing that is drawn.
        };
        let stands = (pose.to_isometry(), step);
        let site = rubble.site(shown.construction, &breakage.kind, stands);
        broke.push((shown, breakage, matter, site));
    }
    // A player who joins late reads all of them at once: what is near is not laid to make room again.
    let eye = rubble.crumbs.eye;
    let away = |shown: &BreakShown| match &shown.broke {
        Broke::Chunk(_, lay, _) => eye.distance(lay.translation.into()),
        _ => 0.0,
    };
    broke.sort_by(|(a, ..), (b, ..)| away(a).total_cmp(&away(b)));
    rubble.follow_chunks(&drawn, step);
    rubble.follow_tanks(&drawn, step);
    rubble.fine.follow(&drawn.fill.0, drawn.runs.rose());
    rubble.lift(ground);
    // Once a new site's chunks are where they are drawn.
    for (shown, breakage, matter, site) in broke {
        match shown.broke {
            Broke::Chunk(c, lay, ref rises) => {
                let chunk = &breakage.live.structure.chunks[c];
                let frame = lay * Isometry3d::from_translation(-chunk.centroid);
                let (top, foot) = Shape::of(&breakage.kind.layout.blocks[c]).span(frame);
                let middle = Vec3::from(lay.translation);
                let crushed = Crushed {
                    source: Source {
                        of: (shown.construction, c),
                        matter,
                        kg_per_m3: chunk.mass / chunk.volume,
                        frame,
                        from: middle.with_y(foot),
                    },
                    site,
                    breaks: Breaks {
                        middle,
                        foot,
                        top,
                        m3: chunk.volume,
                        unit_m3: matter.unit_m3(),
                    },
                    kg: chunk.mass,
                    seed: (u64::from(breakage.construction) << 32) | c as u64,
                };
                if !shown.late() {
                    let dusts = rubble.dusts(&crushed);
                    let mortar_m3 = chunk.volume * matter.mortar_share() * matter.shed.dust_share;
                    for &at in &dusts {
                        dust.write(RubbleDust {
                            at,
                            volume_m3: mortar_m3 / dusts.len() as f32,
                            feedback: matter.feedback,
                        });
                    }
                    let told = drawn.tells(middle);
                    rubble.take_apart((&crushed, told), comes_to, step, budget);
                }
                rubble.lay_bed(&crushed, rises, (ground, comes_to), budget);
            }
            Broke::Joint(joint, _) if !shown.late() => {
                dust.write(rubble.crack(site, joint, matter));
            }
            // Its dust has settled, or it has none.
            Broke::Joint(..) | Broke::Dust(..) | Broke::Hole(..) => {}
        }
    }
    for loose in loosened.read() {
        let Ok((breakage, _)) = drawn.built.get(loose.of.0) else {
            continue; // Despawned with its world since it came loose.
        };
        // Of a substance with no small rubble nothing is drawn.
        if let Some(matter) = matter_of(&breakage.kind, loose.of.1) {
            rubble.knock_out(loose, matter, budget);
        }
    }
    let mut land = |crumb| {
        landed.write(crumb);
    };
    rubble.move_bodies(step, terrain, budget, &mut land);
    rubble.stir(step, terrain, budget, land);
    rubble.bodies.make_room();
    rubble.review(budget);
}

/// The sizes that the tone of broken masonry varies in, a metre, and how far each darkens or lightens it.
pub(crate) fn grains() -> (Vec3, Vec3) {
    let look = matter::look();
    (look.grains_per_m, look.grains)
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
                    (solids::draw, heap::draw).before(TransformSystems::Propagate),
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
    use std::f32::consts::FRAC_PI_4;
    use std::time::Duration;

    use bevy::math::DVec3;

    use super::fine::Floor;
    use super::*;
    use crate::battle_mode::Lineup;
    use crate::construction::breakage::{Entry, Event, Lay, RecordJoint};
    use crate::construction::tests::shipped_house;
    use crate::construction::view::present_record;
    use crate::debris::PresentationClock;
    use crate::fill::{Level, run_out};
    use crate::scatter::MapInstance;
    use crate::terrain_grid::FIXTURE_EXTENT;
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
            world.insert_resource(HeightGrid::new(vec![-50.0; 4].into(), 2, FIXTURE_EXTENT));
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
            world.init_resource::<Messages<CameLoose>>();
            world.init_resource::<Messages<RubbleDust>>();
            world.init_resource::<Messages<CrumbLanded>>();
            world.init_resource::<Rubble>();
            world.spawn((crate::view::PlayerView, GlobalTransform::default()));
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

        /// As it is drawn where the setting Rubble stands at `rubble`.
        fn drawn_at(mut self, rubble: RubbleDetail) -> Self {
            self.world.insert_resource(Settings {
                rubble,
                ..default()
            });
            self
        }

        /// As the player sees it from beside `at`, near enough to tell a brick.
        fn beside(mut self, at: Vec3) -> Self {
            self.world
                .insert_resource(ViewFacts::new(FRAC_PI_4, 1080.0).expect("a measured view"));
            let mut eyes = self
                .world
                .query::<(&crate::view::PlayerView, &mut GlobalTransform)>();
            let (_, mut eye) = eyes.single_mut(&mut self.world).expect("one view");
            *eye = GlobalTransform::from_translation(at + Vec3::X * 6.0);
            self
        }

        /// With another like it where it stands, the record's `ordinal`.
        fn and(mut self, kind: &Arc<ConstructionKind>, ordinal: u16) -> Self {
            self.world.spawn((
                MapInstance {
                    id: format!("fixture {ordinal}"),
                    ordinal,
                },
                Breakage::new(kind.clone(), ordinal),
                Transform::IDENTITY,
            ));
            self
        }

        /// Record `events` now and draw a frame: the crumbs out after it, and the dust, m³, it raised.
        fn show(&mut self, events: &[Event]) -> (&[Crumb], f32) {
            self.show_of(3, events)
        }

        /// The same, of the construction that is the record's `ordinal`.
        fn show_of(&mut self, ordinal: u16, events: &[Event]) -> (&[Crumb], f32) {
            let ticks = |s: f64| s / crate::sim_tick::SIM_STEP.dt_f64();
            let tick = ticks(self.now_s) as u32;
            let entries = events.iter().map(|&event| Entry {
                construction: ordinal,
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

        fn rubble(&self) -> &Rubble {
            self.world.resource::<Rubble>()
        }

        /// What loose things come down on in it.
        fn floor(&self) -> Floor<'_> {
            self.rubble()
                .fine
                .floor(self.world.resource::<HeightGrid>())
        }
    }

    /// Fixture: the crush of chunk `c` lying level with its foot `high` m over the view's ground, and its
    /// rubble `up` m high on that.
    fn crush(
        kind: &ConstructionKind,
        c: usize,
        (x, z): (f32, f32),
        (high, up): (f32, f32),
    ) -> (Event, Vec3) {
        let block = &kind.layout.blocks[c];
        let middle = block.matter(DVec3::ZERO).centroid().as_vec3();
        let at = Vec3::new(x, -50.0 + high + middle.y - block.min.y, z);
        let lay = Lay::of(at, Quat::IDENTITY);
        (Event::Crushed(c as u16, lay, Level::of(up - 50.0)), at)
    }

    /// The chunks of `kind` that shed rubble, the largest first.
    fn masonry(kind: &ConstructionKind) -> Vec<usize> {
        let blocks = &kind.layout.blocks;
        let volume = |c: &usize| blocks[*c].matter(DVec3::ZERO).volume;
        let mut all: Vec<usize> = (0..blocks.len()).filter(|&c| sheds(kind, c)).collect();
        all.sort_by(|a, b| volume(b).total_cmp(&volume(a)));
        all
    }

    /// Whether chunk `c`, crushed, leaves small rubble.
    fn sheds(kind: &ConstructionKind, c: usize) -> bool {
        matter_of(kind, c).is_some()
    }

    /// Chunk `c`'s baked joints.
    fn joints_of(kind: &ConstructionKind, c: usize) -> impl Iterator<Item = usize> {
        (kind.layout.joints.iter().enumerate())
            .filter(move |(_, joint)| joint.a == c || joint.b == Side::Chunk(c))
            .map(|(j, _)| j)
    }

    /// A CRUSHED CHUNK'S RUBBLE COMES UP WITH ITS BRICKS IN IT, THE SAME FOR A PLAYER WHO JOINS LATER. A
    /// joint that only opens leaves none: its chunks are still drawn whole. The rubble holds the bricks it
    /// shows, and they stand out of the fine part of it, when more comes up there too: bricks that drown
    /// leave a bare mound, and ones that hang over it are seen to. Mutants: bricks laid over the chunk and
    /// not over what rose; the rubble's voids counted as brick; what was covered still drawn.
    #[test]
    fn a_crushed_chunks_rubble_comes_up_with_its_bricks_in_it() {
        let kind = shipped_house();
        let [c, next] = [0, 1].map(|k| masonry(&kind)[k]);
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
        // What lies in the rubble two seconds after `events`, and the dust they raised.
        let settled = |view: &mut View, events: &[Event]| {
            let raised = view.show(events).1;
            let after: f32 = (0..120).map(|_| view.show(&[]).1).sum();
            let laid: Vec<_> = (view.show(&[]).0.iter())
                .filter(|crumb| matches!(crumb.place, Place::Laid(_)))
                .map(|crumb| (crumb.at, crumb.turn, crumb.half, crumb.tall()))
                .collect();
            (laid, raised + after)
        };
        let stand_out = |view: &View, seen: &[(Vec3, Quat, Vec3, f32)]| {
            for (at, .., tall) in seen {
                let over = at.y - view.floor().height_at(at.xz());
                assert!(over.abs() <= tall + 1e-3, "{over} m over the fine rubble");
            }
        };

        let mut present = View::new(&kind, 0.0);
        present.show(&joints);
        assert_eq!(present.rubble().crumbs.count(), 0, "its joints alone");
        let (seen, raised) = settled(&mut present, &[crushed]);
        assert!(raised > 0.0 && !seen.is_empty());
        stand_out(&present, &seen);
        let told = present.world.resource::<Messages<BreakShown>>();
        let rose: f32 = (told.iter_current_update_messages())
            .filter_map(|shown| match &shown.broke {
                Broke::Chunk(.., rises) => Some(rises.iter().map(|rise| rise.by).sum::<f32>()),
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
        assert!(raised == 0.0 && joined.len() == seen.len());
        for (one, other) in joined.iter().zip(&seen) {
            // The fine rubble is at once as high as it comes to, and read from its own nodes then.
            assert!(one.0.distance(other.0) < 1e-3, "{one:?}, not {other:?}");
            assert_eq!((one.1, one.2), (other.1, other.2));
        }
        assert!(
            (joiner.rubble().crumbs.all.iter()).all(|crumb| matches!(crumb.place, Place::Laid(_))),
            "what came loose was not seen"
        );

        let higher = Event::Crushed(next as u16, lay, Level::of(-49.76));
        let (after, _) = settled(&mut present, &[higher]);
        stand_out(&present, &after);
        assert!(
            after.len() > seen.len() / 2,
            "fixture: the higher heap has its own"
        );
    }

    /// A CRUSHED CHUNK'S MATTER IS ALL THERE, ONCE, AND COMES DOWN, FROM NEAR AND FROM TOO FAR OFF TO TELL A
    /// BRICK: its bodies hold no more than it did, they and its loose bits weigh what it weighed, and all of it
    /// lands with what it gains in falling as far. Counted by the bricks drawn alone, a crushed wall would
    /// patter down like a hundredth of one. Mutants: the loose bits given the whole mass beside the bodies;
    /// each given its own.
    #[test]
    fn a_crushed_chunks_matter_is_all_there_and_comes_down() {
        let kind = shipped_house();
        let c = masonry(&kind)[0];
        let chunk = Breakage::new(kind.clone(), 3).live.structure.chunks[c];
        let (crushed, at) = crush(&kind, c, (40.0, 0.0), (10.0, 0.12));
        let loose = |view: &View| -> f32 {
            (view.rubble().crumbs.all.iter())
                .filter(|crumb| !matches!(crumb.place, Place::Part(_)))
                .map(|crumb| crumb.stands_for_kg)
                .sum()
        };

        let all = |view: &View| {
            let bodies = &view.rubble().bodies.all;
            let volume: f32 = bodies.iter().map(|body| body.solid.volume).sum();
            assert!(volume > 0.0 && volume <= chunk.volume, "{volume} m³");
            let kg: f32 = bodies.iter().map(|body| body.kg).sum();
            let whole = (kg + loose(view)) / chunk.mass;
            assert!((whole - 1.0).abs() < 1e-3, "{whole} of it");
        };

        let mut near = View::new(&kind, 0.0).beside(at);
        near.show(&[crushed]);
        all(&near);
        let mut far = View::new(&kind, 0.0);
        far.show(&[crushed]);
        all(&far);
        for _ in 0..600 {
            far.show(&[]);
        }
        let mut landed = far.world.resource_mut::<Messages<CrumbLanded>>();
        let landed: f32 = landed.drain().map(|landed| landed.joules).sum();
        let fell = landed / (chunk.mass * crate::track::derive::G);
        // One that lands on a corner comes down on the next with some of its speed.
        assert!((7.0..18.0).contains(&fell), "as from {fell} m");
    }

    /// WHAT CAN HIDE A TANK COMES OF A CRUSHED CHUNK FOR EVERYONE WHO SEES IT, AT EVERY LEVEL AND FROM AFAR: the
    /// same lumps. Mutants: none where a brick cannot be told; fewer where fewer bricks are drawn.
    #[test]
    fn the_same_lumps_come_of_a_chunk_at_every_level_and_from_afar() {
        let kind = shipped_house();
        for c in masonry(&kind).into_iter().take(8) {
            let (crushed, at) = crush(&kind, c, (40.0, 0.0), (0.5, 0.12));
            let lumps = |mut view: View| -> Vec<(Option<usize>, Vec3)> {
                view.show(&[crushed]);
                let bodies = &view.rubble().bodies.all;
                (bodies.iter().map(|body| (body.half, body.solid.centre))).collect()
            };
            let view = |detail| View::new(&kind, 0.0).drawn_at(detail);
            let most = lumps(view(RubbleDetail::High).beside(at));
            assert!(!most.is_empty(), "fixture: chunk {c}");
            for detail in RubbleDetail::ORDER {
                for (from, view) in [("near", view(detail).beside(at)), ("afar", view(detail))] {
                    assert_eq!(lumps(view), most, "{detail:?}, {from}: chunk {c}");
                }
            }
        }
    }

    /// WHAT COMES OFF A CRUSHED CHUNK LIES STILL WITHIN SECONDS, ON THE GROUND, AND ITS BRICKS WITH IT:
    /// pieces that hang, sink or go on trembling show that they are no masonry. Mutants: the bricks of a
    /// clump left where it broke off; one at rest woken by how deep it lay from the start; a bit that never
    /// comes to rest; a clump at rest drawn anew for ever, which wakes what lies on it.
    #[test]
    fn what_comes_off_a_crushed_chunk_lies_still_on_the_ground() {
        let kind = shipped_house();
        let (mut bodies, mut bits) = (0, 0);
        // Fixture: the largest, each from a hand over the ground and from a storey up.
        for (k, c) in masonry(&kind).into_iter().take(8).enumerate() {
            let (crushed, at) = crush(&kind, c, (40.0, 0.0), ([0.1, 3.0][k % 2], 0.12));
            let mut view = View::new(&kind, 0.0).beside(at);
            view.show(&[crushed]);
            bodies += view.rubble().bodies.all.len();
            bits += view.rubble().crumbs.flying();
            for _ in 0..480 {
                view.show(&[]);
            }
            let rubble = view.rubble();
            assert_eq!(rubble.bodies.moving(), 0, "chunk {c}");
            assert_eq!(rubble.crumbs.flying(), 0, "chunk {c}");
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
        assert!(
            bodies > 20 && bits > 200,
            "fixture: {bodies} bodies, {bits} bits"
        );
    }

    /// HOWEVER MUCH IS CRUSHED, A CLIENT HAS NO MORE OF IT THAN ITS BUDGET, AND OF WHAT BREAKS NEXT STILL COMES
    /// LOOSE WHAT ONE SEES FROM AFAR AT THE LEAST, AT EVERY LEVEL. Without the first a felled street stops the
    /// game; without the second the last house to fall would break into nothing. AND THE MOUND IS AS HIGH
    /// WHATEVER FOUND NO ROOM, for a tank hides behind it: where no brick lies the fine rubble stands up
    /// to what tracks run on. Mutants: a budget a piece; a full one that refuses; the whole room left taken
    /// by one break; a bed that is refused, melts or is covered not told to the fine rubble.
    #[test]
    fn a_felled_row_stays_in_the_budget_and_leaves_a_whole_mound_at_every_level() {
        let kind = shipped_house();
        let limits = matter::limits();
        let look = matter::look();
        for detail in RubbleDetail::ORDER {
            let budget = matter::budget(detail);
            let mut view =
                (View::new(&kind, 0.0).drawn_at(detail)).beside(Vec3::new(40.0, -49.0, 0.0));
            let (mut least, mut full) = (usize::MAX, 0);
            // Fixture: a chunk every tenth of a second, each beside the last, twice round the row.
            for (k, &c) in masonry(&kind).iter().take(120).enumerate() {
                let (crushed, _) = crush(&kind, c, (40.0, (k % 60) as f32), (0.5, 0.4));
                view.show(&[crushed]);
                let crumbs = &view.rubble().crumbs;
                let loose = (crumbs.all.iter())
                    .filter(|crumb| crumb.born_s == crumbs.clock_s && crumb.of.1 == c)
                    .filter(|crumb| matches!(crumb.place, Place::Air(_) | Place::Part(_)));
                least = least.min(loose.count());
                for _ in 0..5 {
                    view.show(&[]);
                }
                let rubble = view.rubble();
                full = full.max(rubble.crumbs.count());
                assert!(rubble.crumbs.count() <= budget.bits, "{detail:?}");
                // Over it by what the breaks of the last second are owed, at the most.
                let flying = limits.thrown + 10 * LEAST;
                assert!(rubble.crumbs.flying() <= flying, "{detail:?} {k}");
                assert!(rubble.bodies.moving() <= limits.moving, "{detail:?} {k}");
                let halves = (rubble.bodies.all.iter()).filter(|body| body.half.is_some());
                assert!(halves.count() <= limits.kept, "{detail:?} {k}");
            }
            assert!(
                least >= LEAST,
                "{detail:?}: {least} bits came loose of one of them, and there were {full}"
            );
            // Until what melts has, and the fine rubble has come up.
            for _ in 0..300 {
                view.show(&[]);
            }
            let law = &view.world.resource::<ShownFill>().0;
            let rubble = view.rubble();
            let (mut stand, mut bare) = (0, 0);
            for node in (140..180).flat_map(|x| (-12..252).map(move |z| IVec2::new(x, z))) {
                let Some(over) = law.node(node).filter(|over| over.rubble > -50.0) else {
                    continue; // None came up there.
                };
                let fine = rubble.fine.surface().node(node).expect("it follows").rubble;
                let bedded = rubble.crumbs.has_bed(node);
                let under = if bedded { look.bed_m } else { look.lumps_m };
                let short = over.rubble - under - fine;
                assert!(short < 1e-3, "{detail:?}: {short} m short at {node}");
                stand += 1;
                bare += usize::from(!bedded);
            }
            assert!(stand > 1000, "fixture: {stand} nodes rose, {bare} bare");
        }
    }

    /// A WRECKED STREET SHOWS ITS NEAREST MOUNDS WITH THEIR BRICKS TO ONE WHO JOINS LATE, AT EVERY LEVEL, whose
    /// record tells of all of it at once and in the order it broke. Mutants: laid in that order; what is
    /// full refuses.
    #[test]
    fn a_late_joiner_finds_bricks_in_the_nearest_mounds() {
        let kind = shipped_house();
        // Fixture: a row that broke from its far end on, a metre apart, and the eye by its near one.
        let chunks = masonry(&kind);
        let end = chunks.len() as f32;
        let crushed: Vec<Event> = (chunks.iter().zip(1..))
            .map(|(&c, k)| crush(&kind, c, (40.0, end - k as f32), (0.5, 0.9)).0)
            .collect();
        for detail in RubbleDetail::ORDER {
            let view = View::new(&kind, 2.0 * SEEN_S).drawn_at(detail);
            let mut view = view.beside(Vec3::new(40.0, -49.0, 0.0));
            view.show(&crushed);
            let (crumbs, bits) = (&view.rubble().crumbs, matter::budget(detail).bits);
            let count = crumbs.count();
            assert!(
                count <= bits && count > bits / 2,
                "fixture: {count} of {bits}"
            );
            let laid = |(from, to): (f32, f32)| {
                let within = |crumb: &&Crumb| (from..to).contains(&crumb.at.z);
                crumbs.all.iter().filter(within).count()
            };
            let (near, far) = (laid((-2.0, 10.0)), laid((end - 12.0, end)));
            assert!(near > 100 && far == 0, "{detail:?}: {near}, {far} far off");
        }
    }

    /// NO BRICK IS GONE THAT STILL STOOD OUT, HOWEVER FAST AND HOW MANY HOUSES FALL, EVERY BREAK HAS ITS OWN, AND
    /// A HOUSE FAR OFF TAKES NONE OF THOSE BEFORE THE EYE, AT EVERY LEVEL: a brick that blinks out is seen to, and a
    /// far house is not. Mutants: a full budget that takes one at rest away; the review left until there is no room; a
    /// break that finds none; an age that counts without limit; what has just come loose far off counted to what is
    /// over, and not to what goes.
    #[test]
    fn what_goes_has_sunk_first_however_fast_houses_fall() {
        // What is seen of a crumb at rest or on its way out: its draw, where it is and how tall.
        type Seen = Option<(u32, Vec3, f32)>;
        let kind = shipped_house();
        let chunks = masonry(&kind);
        for detail in RubbleDetail::ORDER {
            let view = View::new(&kind, 0.0).and(&kind, 4).and(&kind, 5);
            let mut view = (view.drawn_at(detail)).beside(Vec3::new(40.0, -49.0, 0.0));
            view.show(&[]);
            let eye = view.rubble().crumbs.eye;
            let seen = |view: &View| -> Vec<Seen> {
                let lies =
                    |crumb: &Crumb| crumb.rests() || matches!(crumb.place, Place::Melting { .. });
                (view.rubble().crumbs.all.iter())
                    .map(|crumb| lies(crumb).then(|| (crumb.seed, crumb.at, crumb.tall())))
                    .collect()
            };
            // Those at rest before the eye, the far house off it.
            let near = |view: &View| -> Vec<(usize, u32)> {
                (view.rubble().crumbs.all.iter().enumerate())
                    .filter(|(_, crumb)| crumb.rests() && crumb.at.distance(eye) < 60.0)
                    .map(|(i, crumb)| (i, crumb.seed))
                    .collect()
            };
            let stays = |view: &View, (i, seed): (usize, u32)| {
                let crumb = &view.rubble().crumbs.all[i];
                crumb.seed == seed && crumb.rests()
            };
            // Fixture: one beside the eye, five minutes later one 100 m off, and five later another beside it, each
            // of them 11 m by 6 m and down in 2 s.
            for (ordinal, (x, z)) in [(3, (30.0, -5.0)), (4, (146.0, -5.0)), (5, (44.0, -5.0))] {
                view.world.resource_mut::<Rubble>().crumbs.clock_s += 300.0;
                // What is missed less for its age alone goes by itself.
                for _ in 0..120 {
                    view.show_of(ordinal, &[]);
                }
                let (before, mut blinked) = (near(&view), 0);
                for frame in 0..600 {
                    let falls = |k: usize| k * 120 / chunks.len() == frame;
                    let crushed: Vec<Event> = (chunks.iter().enumerate())
                        .filter(|&(k, _)| falls(k))
                        .map(|(k, &c)| {
                            let at = (x + (k / 11) as f32, z + (k % 11) as f32);
                            crush(&kind, c, at, (0.5, 0.4)).0
                        })
                        .collect();
                    let last = seen(&view);
                    view.show_of(ordinal, &crushed);
                    let floor = view.floor();
                    let crumbs = &view.rubble().crumbs;
                    for (i, seen) in last.into_iter().enumerate() {
                        let Some((seed, at, tall)) = seen else {
                            continue;
                        };
                        let crumb = &crumbs.all[i];
                        let gone = crumb.seed != seed || matches!(crumb.place, Place::Lost);
                        blinked +=
                            usize::from(gone && at.y + tall > floor.height_at(at.xz()) + 0.02);
                    }
                    for (k, &c) in chunks.iter().enumerate().filter(|&(k, _)| falls(k)) {
                        let born = (crumbs.all.iter())
                            .filter(|crumb| crumb.born_s == crumbs.clock_s && crumb.of.1 == c)
                            .filter(|crumb| matches!(crumb.place, Place::Air(_) | Place::Part(_)));
                        let born = born.count();
                        assert!(
                            born >= LEAST,
                            "{detail:?}: {born} of {k} of house {ordinal}"
                        );
                    }
                }
                let sunk = before.iter().filter(|&&one| !stays(&view, one)).count();
                assert_eq!(blinked, 0, "{detail:?}: of house {ordinal}");
                if ordinal == 4 {
                    assert_eq!(sunk, 0, "{detail:?}: near ones for a house far off");
                }
            }
        }
    }

    /// WHAT IS KNOCKED OUT OF A WALL LEAVES THE WAY IT WAS DRIVEN, AS MUCH AS CAME LOOSE, NO TWO BITS ALIKE.
    /// The one call other views throw masonry with. Mutants: every bit at the mean; the spread left out.
    #[test]
    fn what_is_knocked_out_leaves_the_way_it_was_driven() {
        let kind = shipped_house();
        let c = masonry(&kind)[0];
        let mut view = View::new(&kind, 0.0);
        view.show(&[]);
        let root = view.world.query_filtered::<Entity, With<Breakage>>();
        let root = { root }.single(&view.world).expect("the house");
        let loose = CameLoose {
            of: (root, c),
            at: Vec3::new(40.0, -30.0, 0.0),
            reach: 0.15,
            m3: 0.03,
            velocity: Vec3::X * 6.0,
            spreads: 0.4,
        };
        view.world.write_message(loose);
        view.show(&[]);
        let crumbs = &view.rubble().crumbs.all;
        let volume: f32 = (crumbs.iter())
            .map(|crumb| 8.0 * crumb.half.element_product())
            .sum();
        assert!((0.3..1.2).contains(&(volume / loose.m3)), "{volume} m³");
        let speeds: Vec<Vec3> = (crumbs.iter())
            .filter_map(|crumb| match crumb.place {
                Place::Air(flight) => Some(flight.velocity),
                _ => None,
            })
            .collect();
        let mean = speeds.iter().sum::<Vec3>() / speeds.len() as f32;
        assert!((2.0..12.0).contains(&mean.x), "{mean} m/s");
        let (slow, fast) = (speeds.iter().map(|v| v.x))
            .fold((f32::INFINITY, 0.0_f32), |(a, b), x| (a.min(x), b.max(x)));
        assert!(fast > 3.0 * slow.max(0.0), "from {slow} to {fast} m/s");
        assert!(speeds.iter().any(|v| v.z.abs() > 0.5), "one beam");
    }

    /// BRICKS COME TO LIE ON EACH OTHER, ON CLUMPS AND ON THE GROUND, NOT IN THEM, AND NONE STAYS IN THE AIR WHEN THE
    /// ONE UNDER IT GOES. In a room with a hole in its wall one looks down on them. Mutants: bits that meet no bits,
    /// or none that still move, or none that a body holds; one laid down where it stands in another; one at rest not
    /// let go once what it lay on has sunk, or when a clump comes down on it; a step that goes on into another.
    #[test]
    fn bricks_come_to_lie_on_each_other_and_not_in_each_other() {
        let kind = shipped_house();
        let all = masonry(&kind);
        let least = matter::matter("Brick")
            .expect("the shipped brick")
            .unit(false)
            .y;
        // After ten seconds: how many bricks lie loose, how many of them on others, and how high one hangs, m.
        let lies = |view: &mut View, when: &str| {
            for _ in 0..600 {
                view.show(&[]);
            }
            let rubble = view.rubble();
            let (crumbs, floor) = (&rubble.crumbs, view.floor());
            assert_eq!(crumbs.flying(), 0, "{when}");
            let bricks: Vec<(&Crumb, Other)> = (crumbs.all.iter())
                .filter_map(|crumb| Some((crumb, Other::at_rest(crumb)?)))
                .collect();
            let held = rubble.bodies.all.iter().flat_map(|body| {
                let bricks = crumbs
                    .carried(Bed::Body(body.id))
                    .iter()
                    .map(|&i| &crumbs.all[i]);
                bricks.filter_map(|brick| Some((brick, Other::held(brick, body)?)))
            });
            let others: Vec<(&Crumb, Other)> = bricks.iter().copied().chain(held).collect();
            let (mut stacked, mut deepest, mut highest) = (0, 0.0_f32, 0.0_f32);
            for &(one, _) in &bricks {
                let mut on_one = false;
                for &(other, bit) in others
                    .iter()
                    .filter(|(other, _)| !std::ptr::eq(*other, one))
                {
                    let in_it = |by: f32| bit.deep(one, (one.at - Vec3::Y * by, one.turn), 0.0);
                    deepest = deepest.max(bit.depth(one));
                    // It would stand deeper in what bears it, were it a centimetre lower.
                    on_one |= other.at.y < one.at.y && in_it(0.01) > in_it(0.0) + 0.005;
                }
                stacked += usize::from(on_one);
                if !on_one {
                    let low = one.at.y - one.tall() - floor.height_at(one.at.xz());
                    highest = highest.max(low);
                }
            }
            assert!(
                deepest < 0.4 * least,
                "{when}: one stands {deepest} m in another"
            );
            (bricks.len(), stacked, highest)
        };
        // Fixture: the breach of a house's wall, a metre and a half up, its bricks slow enough to come down in a heap;
        // then half of them sink.
        let mut view = View::new(&kind, 0.0);
        view.show(&[]);
        let root = view.world.query_filtered::<Entity, With<Breakage>>();
        let root = { root }.single(&view.world).expect("the house");
        view.world.write_message(CameLoose {
            of: (root, all[0]),
            at: Vec3::new(40.0, -48.5, 0.0),
            reach: 0.4,
            m3: 0.27,
            velocity: Vec3::X,
            spreads: 0.3,
        });
        let (bricks, stacked, hangs) = lies(&mut view, "thrown");
        assert!(
            bricks > 60 && stacked > 5,
            "fixture: {stacked} of {bricks} on others"
        );
        assert!(hangs < 0.5 * least, "one hangs {hangs} m up");
        let mut rubble = view.world.resource_mut::<Rubble>();
        for i in (0..rubble.crumbs.all.len()).step_by(2) {
            if rubble.crumbs.all[i].rests() {
                rubble.crumbs.melt(i);
            }
        }
        let (.., hangs) = lies(&mut view, "half of them gone");
        assert!(hangs < 0.5 * least, "one hangs {hangs} m up");
        // Fixture: six chunks crushed half a second apart, each a metre up over what came off the last.
        let mut view = View::new(&kind, 0.0).beside(Vec3::new(40.0, -49.0, 0.0));
        for (k, &c) in all.iter().take(6).enumerate() {
            view.show(&[crush(&kind, c, (40.0 + 0.2 * k as f32, 0.0), (1.0, 0.12)).0]);
            for _ in 0..30 {
                view.show(&[]);
            }
        }
        let (bricks, stacked, _) = lies(&mut view, "crushed");
        let clumps = view.rubble().bodies.all.len();
        assert!(
            bricks > 30 && stacked > 5 && clumps > 5,
            "fixture: {stacked} of {bricks} on others, {clumps} clumps"
        );
    }

    /// Loose bricks on level ground at height 0, without a view, in frames at 60 Hz.
    struct Yard {
        rubble: Rubble,
        ground: HeightGrid,
    }

    impl Yard {
        const DT: f32 = 1.0 / 60.0;

        fn new() -> Self {
            Self {
                rubble: Rubble::default(),
                ground: HeightGrid::new(vec![0.0; 4].into(), 2, FIXTURE_EXTENT),
            }
        }

        fn brick() -> Vec3 {
            matter::matter("Brick")
                .expect("the shipped brick")
                .unit(false)
        }

        /// Another whole brick, lying level in that place: its index.
        fn lay(&mut self, at: Vec3, place: Place) -> usize {
            let matter = matter::matter("Brick").expect("the shipped brick");
            let budget = matter::budget(RubbleDetail::High);
            let i = self.rubble.crumbs.all.len();
            let crumb = Crumb::fixture(matter, at, place);
            assert!(self.rubble.crumbs.shed(crumb, budget));
            i
        }

        /// A clump of one brick that goes at `velocity`.
        fn clump(&mut self, at: Vec3, velocity: Vec3) {
            let half = Self::brick();
            let corners = [-1.0, 1.0].into_iter().flat_map(|x| {
                [-1.0, 1.0]
                    .into_iter()
                    .flat_map(move |y| [-1.0, 1.0].map(|z| half * Vec3::new(x, y, z)))
            });
            let solid = Solid::of(&Block::hull(corners.collect()).expect("a brick is solid"));
            let new = New {
                of: (Entity::PLACEHOLDER, 0),
                half: None,
                matter: matter::matter("Brick").expect("the shipped brick"),
                kg: 4.0,
                solid,
                frame: Isometry3d::from_translation(at),
                velocity,
                spin: Vec3::ZERO,
                holds_m_s: f32::INFINITY,
            };
            let floor = self.rubble.fine.floor(&self.ground);
            let body = self.rubble.bodies.add(new, floor);
            let part = Part {
                body,
                at: Vec3::ZERO,
                turn: Quat::IDENTITY,
                brick: true,
            };
            self.lay(at, Place::Part(part));
        }

        /// One frame, in which the rest `moves` so.
        fn frame(&mut self, moves: impl FnOnce(&mut Rubble, Step)) {
            let Self { rubble, ground } = self;
            rubble.frame += 1;
            let step = Step {
                now: rubble.frame,
                dt: Self::DT,
            };
            moves(rubble, step);
            let budget = matter::budget(RubbleDetail::High);
            rubble.move_bodies(step, ground, budget, |_| {});
            rubble.stir(step, ground, budget, |_| {});
        }

        /// How high the lowest corner of brick `i` is, m.
        fn low(&self, i: usize) -> f32 {
            let crumb = &self.rubble.crumbs.all[i];
            crumb.at.y - crumb.tall()
        }
    }

    /// A BRICK FALLS WHEN THE CLUMP IT LIES ON SLIDES OUT FROM UNDER IT, WHATEVER ELSE MOVES THERE: a house comes down
    /// with everything in motion at once. Mutants: a brick that something else woke in this frame not found; what a
    /// clump leaves not in doubt; one that goes taken for what holds.
    #[test]
    fn a_brick_falls_when_its_clump_slides_out_whatever_moves_beside_it() {
        let kind = shipped_house();
        let half = Yard::brick();
        // Fixture: a brick on a clump of its size that leaves at 4 m/s, and 20 cm beside it nothing, a wall piece that
        // trembles, or a tank's moving shoe.
        for beside in ["nothing", "a chunk", "a belt"] {
            let mut yard = Yard::new();
            let at = Vec3::new(0.5, half.y, 0.5);
            yard.clump(at, Vec3::X * 4.0);
            let brick = yard.lay(at + Vec3::Y * 2.0 * half.y, Place::Ground(0.0));
            let c = masonry(&kind)[0];
            if beside == "a chunk" {
                let step = Step {
                    now: 0,
                    dt: Yard::DT,
                };
                let mut site = Site::new(kind.clone(), Isometry3d::IDENTITY, step);
                for other in (0..kind.layout.blocks.len()).filter(|&other| other != c) {
                    site.spend(other, 0);
                }
                yard.rubble.sites.push(site);
            }
            for _ in 0..300 {
                yard.frame(|rubble, step| {
                    if let Some(site) = rubble.sites.first_mut() {
                        let (middle, radius) = site.spheres[c];
                        let to = at + Vec3::Z * (radius + half.x + 0.2);
                        let to = to + Vec3::Y * 0.01 * (step.now % 2) as f32;
                        let frame = Isometry3d::from_translation(to - middle) * site.frame(c);
                        site.lay(c, None, frame, step);
                        site.enclose();
                    }
                    if beside == "a belt" {
                        let sole = Isometry3d::from_translation(at + Vec3::new(0.0, 0.3, 0.6));
                        let mut belt = Belt {
                            read: step.now,
                            tread: Tread {
                                half_width: 0.2,
                                half_pitch: 0.1,
                                thickness: 0.1,
                                reach: 0.5,
                            },
                            shape: Shape::shoe(0.2, 0.1, 0.1),
                            moved: true,
                            ..default()
                        };
                        belt.bounds.grow(sole.translation.into(), belt.tread.reach);
                        belt.shoes.push(Shoe {
                            sole,
                            last: sole,
                            velocity: Vec3::Z,
                        });
                        rubble.belts.insert(Entity::PLACEHOLDER, belt);
                    }
                });
            }
            let low = yard.low(brick);
            assert!(yard.rubble.crumbs.all[brick].rests(), "beside {beside}");
            assert!(low < 0.01, "beside {beside}: it hangs {low} m up");
        }
    }

    /// A BRICK GOES DOWN WITH THE ONE UNDER IT THAT SINKS: left where it lay it hangs in the air for a second, and
    /// dropped at once it stands in the other. Mutants: asked only once that is gone; what sinks no longer met.
    #[test]
    fn a_brick_goes_down_with_the_one_under_it() {
        let half = Yard::brick();
        let mut yard = Yard::new();
        let under = yard.lay(Vec3::Y * half.y, Place::Ground(0.0));
        let over = yard.lay(Vec3::Y * 3.0 * half.y, Place::Ground(0.0));
        yard.rubble.crumbs.melt(under);
        let mut sank = 0;
        while matches!(yard.rubble.crumbs.all[under].place, Place::Melting { .. }) {
            yard.frame(|_, _| {});
            sank += 1;
            assert!(sank < 300, "it never goes");
            let top = yard.low(under) + 2.0 * half.y;
            let gap = yard.low(over) - top.max(0.0);
            assert!(gap.abs() < 0.01, "frame {sank}: {gap} m over it");
        }
        for _ in 0..60 {
            yard.frame(|_, _| {});
        }
        assert!(sank > 30 && yard.rubble.crumbs.all[over].rests());
        assert!(yard.low(over) < 0.01);
    }

    /// TWO THAT COME TO REST IN ONE FRAME DO NOT STAY IN EACH OTHER: each saw the other still go. Mutant: both laid down.
    #[test]
    fn two_that_come_to_rest_at_once_do_not_stay_in_each_other() {
        let half = Yard::brick();
        let mut yard = Yard::new();
        // Fixture: side by side, 3 cm in each other, and both as long in touch as a bit may be.
        let waited = Flight {
            touched_s: 2.0 * flight::settles_s(1.0),
            ..default()
        };
        let [one, other] = [0.0, 2.0 * half.z - 0.03]
            .map(|z| yard.lay(Vec3::new(0.0, half.y, z), Place::Air(waited)));
        for _ in 0..300 {
            yard.frame(|_, _| {});
        }
        let crumbs = &yard.rubble.crumbs;
        assert_eq!(crumbs.flying(), 0);
        let lies = Other::at_rest(&crumbs.all[one]).expect("a brick at rest");
        let deep = lies.depth(&crumbs.all[other]);
        assert!(deep < 0.01, "{deep} m");
    }

    /// A BRICK WEDGED BETWEEN A PIECE ABOVE AND A BRICK ON ANOTHER PIECE COMES TO AN END: with nowhere to go it would
    /// be moved and drawn anew in every frame of the match. Mutant: gone only where the ground is under it.
    #[test]
    fn a_wedged_brick_comes_to_an_end() {
        let kind = shipped_house();
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let ground = HeightGrid::new(vec![-50.0; 4].into(), 2, FIXTURE_EXTENT);
        let fine = Fine::default();
        let (c, normal, corners) = (kind.layout.blocks.iter().enumerate())
            .filter(|&(c, _)| sheds(&kind, c))
            .flat_map(|(c, block)| block.faces().into_iter().map(move |(n, on)| (c, n, on)))
            .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .expect("the house has brickwork");
        let middle = corners.iter().sum::<Vec3>() / corners.len() as f32;
        let step = Step {
            now: 1,
            dt: 1.0 / 60.0,
        };
        let mut sites = [Site::new(kind.clone(), Isometry3d::IDENTITY, step)];
        for other in (0..kind.layout.blocks.len()).filter(|&other| other != c) {
            sites[0].spend(other, 0);
        }
        sites[0].enclose();
        let half = matter.unit(false);
        // Fixture: it stands a centimetre in the piece over it, and 3 cm in a brick under it that lies on another piece.
        let at = middle + normal * (0.92 * half.y - 0.01);
        let rest = Rest {
            site: 0,
            chunk: usize::from(c == 0),
            at: Vec3::ZERO,
            normal: Vec3::Y,
            turn: Quat::IDENTITY,
            off: 0.0,
        };
        let under = at + normal * (2.0 * half.y - 0.03);
        let lies = Crumb::fixture(matter, under, Place::On(rest));
        let mut others = [Other::at_rest(&lies).expect("a brick at rest")];
        let mut crumb = Crumb::fixture(matter, at, Place::falling(Vec3::ZERO));
        let scene = Scene {
            sites: &sites,
            floor: fine.floor(&ground),
            step,
            touched_s: flight::settles_s(1.0),
        };
        let mut frames = 0;
        while let Place::Air(flight) = crumb.place {
            scene.fly(&mut crumb, flight, &mut others);
            frames += 1;
            // An absurd end, twice as long as one may take to find its rest.
            assert!(frames < 60 * 8, "it still moves at {}", crumb.at);
        }
    }

    /// WHERE THE FINE RUBBLE COMES UP IN PLACE OF A BED, WHAT LIES LOOSE ON IT STAYS AS IT LIES, AND IS BURIED BY SO MUCH:
    /// the clumps stay, for a tank hides behind them, and bricks that came up alone would stand off them. Mutants:
    /// lifted wherever it comes up; one it covers counted as gone from under the next, which then comes out of it.
    #[test]
    fn what_lies_loose_stays_where_the_fine_rubble_comes_up_for_a_bed() {
        let kind = shipped_house();
        let mut view = View::new(&kind, 0.0).beside(Vec3::new(40.0, -49.0, 0.0));
        // Fixture: six chunks crushed on one spot, and once all lies still every bed there told to go.
        for (k, &c) in masonry(&kind).iter().take(6).enumerate() {
            view.show(&[crush(&kind, c, (40.0 + 0.2 * k as f32, 0.0), (1.0, 0.3)).0]);
        }
        for _ in 0..600 {
            view.show(&[]);
        }
        let lies = |view: &View| -> Vec<Option<(u32, f32, f32)>> {
            let floor = view.floor();
            (view.rubble().crumbs.all.iter())
                .map(|crumb| {
                    matches!(crumb.place, Place::Ground(_))
                        .then(|| (crumb.seed, crumb.at.y, floor.height_at(crumb.at.xz())))
                })
                .collect()
        };
        let before = lies(&view);
        let law = &view.world.resource::<ShownFill>().0;
        let nodes: Vec<IVec2> = (130..190)
            .flat_map(|x| (-30..30).map(move |z| IVec2::new(x, z)))
            .filter(|&node| law.node(node).is_some())
            .collect();
        for node in nodes {
            view.world.resource_mut::<Rubble>().fine.bare(node);
        }
        for _ in 0..180 {
            view.show(&[]);
        }
        let mut buried = 0;
        for (was, is) in before.iter().zip(lies(&view)) {
            let (&Some((seed, high, floor)), Some((now, rose, up))) = (was, is) else {
                continue; // Covered, or sunk with its bed.
            };
            if seed == now {
                assert!(rose <= high + 1e-3, "{} m up", rose - high);
                buried += usize::from(up > floor + 0.02);
            }
        }
        assert!(buried > 5, "fixture: {buried} where it came up");
    }

    /// A CHUNK THAT MOVES ONTO A CRUMB DRIVES IT OUT AHEAD OF ITS FACE, AND ONE THAT COMES DOWN ON IT
    /// BURIES IT ONCE IT IS IN IT. Masonry falls on loose bricks and is shoved over them; a crumb that
    /// it left lying would stick out of its faces.
    #[test]
    fn a_chunk_drives_a_crumb_out_ahead_of_its_side_and_buries_it_under_its_foot() {
        let kind = shipped_house();
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let ground = HeightGrid::new(vec![-50.0; 4].into(), 2, FIXTURE_EXTENT);
        let fine = Fine::default();
        let floor = fine.floor(&ground);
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
            let before = Step { now: 0, ..step };
            let mut site = Site::new(kind.clone(), Isometry3d::IDENTITY, before);
            for other in (0..kind.layout.blocks.len()).filter(|&other| other != c) {
                site.spend(other, 0);
            }
            site.lay(c, None, Isometry3d::from_translation(normal * 0.05), step);
            site.enclose();
            let mut crumb = Crumb::fixture(matter, middle + normal * gap, Place::Ground(-50.0));
            let sites = [site];
            let scene = Scene {
                sites: &sites,
                floor,
                step,
                touched_s: 0.0,
            };
            let moved = scene.shove(&mut crumb, &[(0, c)]);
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

    /// A BIT THAT LIES ON A PIECE THAT TREMBLES LIES STILL. A heap's pieces creep for good, and a bit each such
    /// move drove out of them would never be at rest, nor make room for what breaks next. Mutant: one
    /// driven out of a face it only touches.
    #[test]
    fn a_bit_on_a_piece_that_trembles_lies_still() {
        let kind = shipped_house();
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let ground = HeightGrid::new(vec![-50.0; 4].into(), 2, FIXTURE_EXTENT);
        let fine = Fine::default();
        let (c, normal, corners) = (kind.layout.blocks.iter().enumerate())
            .filter(|&(c, _)| sheds(&kind, c))
            .flat_map(|(c, block)| block.faces().into_iter().map(move |(n, on)| (c, n, on)))
            .max_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .expect("the house has brickwork");
        let middle = corners.iter().sum::<Vec3>() / corners.len() as f32;
        let step = |now: u32| Step {
            now,
            dt: 1.0 / 60.0,
        };
        let mut sites = [Site::new(kind.clone(), Isometry3d::IDENTITY, step(0))];
        for other in (0..kind.layout.blocks.len()).filter(|&other| other != c) {
            sites[0].spend(other, 0);
        }
        // Fixture: a chip let go 5 cm over it, and 4 s of frames at 60 Hz, a fifth of a millimetre up in one
        // and down in the next.
        let start = Place::falling(Vec3::ZERO);
        let mut crumb = Crumb::fixture(matter, middle + normal * 0.05, start);
        crumb.half = Vec3::new(0.02, 0.01, 0.015);
        let mut flew = 0;
        for now in 1..=240 {
            let up = Vec3::Y * 2e-4 * (now % 2) as f32;
            sites[0].lay(c, None, Isometry3d::from_translation(up), step(now));
            sites[0].enclose();
            let scene = Scene {
                sites: &sites,
                floor: fine.floor(&ground),
                step: step(now),
                touched_s: flight::settles_s(1.0),
            };
            match crumb.place {
                Place::Air(flight) => {
                    scene.fly(&mut crumb, flight, &mut []);
                    flew = now;
                }
                Place::On(_) => {
                    scene.ride(&mut crumb);
                    scene.shove(&mut crumb, &[(0, c)]);
                }
                place => panic!("it lies on the piece, not {place:?}"),
            }
        }
        // Believable: it has fallen and come to rest within a second.
        assert!(flew < 60, "still in the air in frame {flew}");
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
        view.show(&[crushed]);
        view.show(&[]); // A frame reads its belts before its own crumbs fall.
        let matter = matter_of(&house, largest).expect("it sheds rubble");
        let half = matter.unit(false);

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
