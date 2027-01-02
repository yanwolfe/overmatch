//! A construction breaking in a match, about the game's environment destruction (game state only):
//! the authority runs the fracture laws ([`super::fracture`]) on what the rounds deposit, records
//! every change, and every peer derives the wall's colliders from that record.
//!
//! * **The law's view of a construction** ([`Layout`], once per asset): the chunks of the elements
//!   whose substance states bulk facts ([`Material::of`]), numbered in asset order, and the joints
//!   and anchors among them, each holding by the bond the asset gives it ([`Bond`]: a seam inside
//!   a component; between two, what the attachment kind it names holds by
//!   ([`super::attachments`]: a seam, or a rest)). A chunk and a joint keep that number on the
//!   wire.
//! * **The ground a construction stands on** ([`Site`], at spawn, on every peer): a chunk is clear,
//!   footed or buried by its corners ([`fracture::Footing`]). A footed chunk is its part over the
//!   ground as a body and in every law but the intake, held by its baked anchors or else one seam
//!   foot over its cut, which the record numbers by its chunk ([`RecordJoint`]). The damage
//!   model's intake reads the whole block of such a chunk: where a field's ray stops and the face it
//!   meets ([`Blockers`]), the chords a round's line is shared by, and [`nearest_chunk`]. The ground
//!   stops a round's line and a field's ray, so they enter a chunk over it, where part and whole
//!   agree. One reading counts faces the soil covers and those a hole opened, a stand-in for a truth
//!   the game does not have (neither shows a silhouette): a burst cone's share of a chunk, by its
//!   whole block's silhouette ([`owner_geometry`]).
//! * **First touch swaps an element.** An element stays one collider until a deposit, a crack, a
//!   fall or dust touches one of its chunks; from then on each of its standing chunks is a static
//!   collider of its substance ([`ChunkCollider`]) and the element's own collider is gone. A
//!   construction's [`Breakage`] holds its complete state, built from data at spawn.
//! * **Deposits** (the authority's, [`ShellMarched`]): a round's line through an element is shared
//!   among the chunks it crosses by chord; through a chunk it is that chunk's. Every field ray (a
//!   spall cone's, a burst's fragments) that stops on a chunk deposits its energy there. A burst
//!   feeds the blast field ([`fracture::trace_blast`]) from its burst point, its energy the core's
//!   chemical energy less the casing's share. A line pushes with all the momentum the round lost
//!   in it (the resolved line's share; how much the crushed brick carries away is open); a
//!   blast pushes each face its rays stop on with its reflected impulse ([`Blast::push`]), over the
//!   share of the ray's cone the struck chunk or body intercepts, and crushes a chunk there where
//!   its peak pressure beats the chunk's dynamic compressive strength ([`Blast::crushed`]). A
//!   blast ray stops, within its
//!   reach ([`Blast::reach`]), on the nearest of every chunk group's standing chunks (a placed
//!   construction's or a moving group's) and a placed construction's unbreakable elements, the other moving
//!   bodies (a hull, a launched turret) and every other surface (the ground); one
//!   that stops on such a body pushes it the same way, through avian at the point it stops.
//!   Terrain and other nonstructural surfaces only shade the field.
//! * **Contacts**: a standing cell returns a body no more than its bonds can, and cells pushed
//!   across their give leave at rest ([`bounded`]). A standing construction hears no contact, from a
//!   body awake or asleep: whether its joints hold it is asked of its own weight alone. A moving
//!   group's landings crumble it ([`crate::debris::crumble`]).
//! * **The order.** Tick intake reads one geometry snapshot. Each owner cuts its openings
//!   ([`cutting::cut`]), then runs removal and cavity cracks ([`fracture::strike`]), then what judges it ([`Judge`]), then connectivity on
//!   change. A placed owner's judge is the answer to whether its joints can hold it
//!   ([`fracture::carry`]), asked beside the tick when its state has changed ([`asking`]); a moving
//!   group's is its spring field ([`fracture::parts::Assessment`]), in the tick, which runs on into
//!   the next where its topology changed or its pulse ended, or its spin changes. Independent owners
//!   evaluate together; effects commit by entity.
//! * **Holes** ([`super::hole`]): what a deposit's push opens in a wall is one solid, and each chunk
//!   it takes matter from wears its pool by that volume and, still standing, keeps the solid as a
//!   [`Hole`] ([`Live::holes`]). Rounds, fragments, a blast's rays and the sight meet what is left.
//!   The chunk's collider, mass and joints stay whole. Only the pool
//!   decides dust: a chunk holding [`HOLES_PER_CHUNK`] holes still wears and keeps no later one.
//! * **The record** ([`Record`]): wear, dust, holes, cohesion cracks and contact separations, in authority order,
//!   with its tick. The authority appends; the network carries it ([`crate::net`]'s ledger); a
//!   replica rebuilds the same state from it ([`derive_from_record`]); the view presents it at the
//!   presentation clock ([`super::view`]).
//! * **Loose groups** fall on the authority as one dynamic body each ([`Piece`]): each chunk's
//!   occupied hull is brick in ballistics on [`Layer::Armor`], and its contact hull, set back
//!   [`LOOSE_GAP_M`] on its joint faces, collides as [`Layer::Debris`], settled by the shared
//!   rule ([`crate::debris`]). A field departure leaves with
//!   its impulse less the work its opening spent ([`fracture::debit_work`]); its spin is the angular
//!   momentum over its own inertia tensor; gravity, contact and friction decide whether a group
//!   a cracked joint freed rocks back or topples. A later blast's impulse on it is a write to
//!   its velocity and sleep timer, which wakes it asleep (avian's `wake_on_changed`).
//! * **A moving group is a chunk group too**: its body carries its own [`Breakage`], its owned
//!   chunks standing and the rest dust, so the deposits and contacts that reach it run the same
//!   laws with its rigid acceleration removed and its spin read from the body.
//!   A seam that fails there splits it at that tick: [`PendingSplit`] stages the new groups until
//!   the law stage finishes, `split_groups` spawns them with the parent's
//!   rigid velocity field and despawns it, and [`RetirePiece`] keeps the parent's final pose and
//!   retirement tick on the wire, so replicas hand its chunks over at the shared cursor.
//!
//! THE BODY IN THE PHYSICS WORLD. A state change reaches avian's world in the frame it is made
//! ([`reconcile`], then avian's refit of moved colliders), so the next tick's march reads it.

use crate::cost::stages::{Stage, Stages, Work};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use avian3d::collider_tree::{ColliderTrees, update_moved_collider_aabbs};
use avian3d::prelude::{
    AngularVelocity, Collider, ColliderAabb, ColliderOf, CollisionLayers, Forces, LayerMask,
    LinearVelocity, Position, ReadRigidBodyForces, RigidBody, Rotation, Sensor, SpatialQuery,
    SpatialQueryFilter, WriteRigidBodyForces,
};

use bevy::ecs::entity::EntityHashMap;
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, TaskPool};
use serde::{Deserialize, Serialize};

use asking::Asking;
pub(crate) use cutting::Cuts;

use super::attachments::Attachments;
use super::fracture::{
    self, Blast, Block, Chunk, ChunkGroup, Fate, Footing, Joint, Load, Material, Origin, Side,
    State, Structure,
};
use super::hole::{self, Bored, Hole, Solid};
use super::hulls::Hulls;
use super::schema::{self, ConstructionAsset};
use super::{ConstructionKind, Element};
use crate::ballistics::{
    ArmourMark, BallisticVolume, BurstField, DeliveredLine, FIELD_REACH, PenetrationMarks,
    ShellMarched, SpallMarks,
};
use crate::debris::launch::{Launch, launch_mass};
use crate::fill::{Crush, Level};
use crate::{ClientReplica, Layer, ShotClock};

/// Resolution: face-stop tolerance, m, for repeated f32 intersection rounding.
const STOP_TOLERANCE_M: f32 = 0.01;

/// DERIVED from the construction frame: grade is its zero-height plane, m, the plane a level site
/// meets it at (a construction spawns with its frame's origin on the ground, its foundation
/// below).
pub(crate) const GRADE_M: f32 = 0.0;

/// The ground a construction stands on, which foots each of its chunks by the depths of its
/// corners under it ([`footings`]).
#[derive(Clone, Copy)]
pub(crate) enum Site<'a> {
    /// Level ground at the frame's grade: a fixture's, and the ground a kind's shared rest state
    /// stands on ([`Live::sited`]).
    Level,
    /// The map's ground under a construction placed at this pose.
    Terrain(&'a crate::terrain_grid::HeightGrid, Isometry3d),
}

impl Site<'_> {
    /// How deep `corner`, given in the construction frame, lies under the ground, m: negative over
    /// it.
    fn depth(self, corner: Vec3) -> f32 {
        match self {
            Site::Level => GRADE_M - corner.y,
            Site::Terrain(grid, pose) => {
                let world = pose * corner;
                grid.height_at(world.x, world.z) - world.y
            }
        }
    }

    /// The ground's up, in the construction frame.
    fn up(self) -> Vec3 {
        match self {
            Site::Level => Vec3::Y,
            Site::Terrain(_, pose) => pose.rotation.inverse() * Vec3::Y,
        }
    }

    /// The depths of `block`'s corners ([`Self::depth`]).
    fn depths(self, block: &Block) -> Vec<f32> {
        block.points.iter().map(|&p| self.depth(p)).collect()
    }

    /// Whether this ground is level ground at the frame's grade as far as [`footings`] can tell, for
    /// a kind of whole shapes `blocks`: it holds the same chunks clear and whole, lies within the
    /// ground line of grade at every corner of the chunks it crosses, and covers none that the level
    /// part keeps by more than that line, the deepest a body may start ([`footings`]). Only those
    /// corners are asked: ground under a chunk clear of it enters no law.
    fn is_level(self, blocks: &[Block]) -> bool {
        let line = crate::avian_ext::narrow_phase::touching_distance();
        blocks.iter().all(|block| {
            let (here, level) = (self.depths(block), Site::Level.depths(block));
            match (uncrossed(&here, line), uncrossed(&level, line)) {
                (None, None) => (here.iter().zip(&level))
                    .all(|(&a, &b)| (a - b).abs() <= line && (a <= line || b > line)),
                (here, level) => here == level,
            }
        })
    }
}

/// How the ground holds a chunk it does not cross, by its corners' `depths` against the ground
/// `line`; none where it has corners under and over.
fn uncrossed(depths: &[f32], line: f32) -> Option<Footing> {
    if depths.iter().all(|&d| d <= line) {
        Some(Footing::Clear)
    } else if depths.iter().all(|&d| d >= -line) {
        Some(Footing::Buried)
    } else {
        None
    }
}

/// `baked`, a kind's structure as baked, `blocks` its whole shapes, on level ground: the structure
/// and the footed parts' hulls the kind shares with every level site ([`Live::sited`]). Refuses what
/// [`footings`] refuses.
pub(crate) fn on_level(
    blocks: &[Block],
    baked: &fracture::bound::Built,
) -> Result<(fracture::bound::Built, Hulls), Unsited> {
    let (level, parts) = footings(blocks, baked, Site::Level)?;
    Ok((baked.sited(level), parts))
}

/// Why a loaded kind foots on level ground (`ConstructionKind::law_state`).
#[cfg(test)]
pub(crate) const LEVEL_FOOTS: &str =
    "a loaded kind foots on level ground: loading it refuses one that does not";

/// Why a test's ground foots its fixture kind ([`footings`]).
#[cfg(test)]
pub(crate) const FIXTURE_FOOTS: &str =
    "the fixture's ground leaves every footed part a face for each joint of its chunk";

/// A footed part ([`footed`]) the laws cannot take.
#[derive(Debug)]
pub(crate) enum Unsited {
    /// It has no face for a joint of its chunk: joint `joint` lies on a face of chunk `chunk` that
    /// reaches over the ground line, and the collision library's hull of the part over the ground
    /// has no face it lies on, so freed, the part would meet that neighbour with no contact gap. A
    /// bake's crease meets it on level ground, and so does a long, thin member's part on sloped
    /// ground, whose hull the library can build without one of its faces (MEASURED on random slopes
    /// under the shipped buildings).
    Unfaced { chunk: usize, joint: usize },
    /// Chunk `chunk`'s is a sliver, so no press on it can be read ([`super::hulls::Sliver`]).
    Sliver { chunk: usize },
}

impl std::fmt::Display for Unsited {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Unfaced { chunk, joint } => write!(
                f,
                "joints[{joint}] lies on a face of chunk {chunk} that reaches over the ground, and \
                 the collision library's hull of the chunk's part over the ground has no face it \
                 lies on"
            ),
            Self::Sliver { chunk } => write!(
                f,
                "chunk {chunk}'s part over the ground is a sliver across its middle, so no press \
                 on it can be read"
            ),
        }
    }
}

/// What `site`'s ground makes of the chunks of `structure`, a kind's, `blocks` their whole shapes
/// ([`fracture::Footing`]), and each footed part's hulls in slot order. Its ground line is the
/// narrow phase's touching distance ([`crate::avian_ext::narrow_phase::touching_distance`]).
/// Resolution: over the ground, a body within it of the ground already touches it; under, the
/// solver answers any overlap, and a body born that deep rises out at about 0.3 m/s, 4 mm (DERIVED
/// on an assumed bias form, unconfirmed in the fork), under what a player sees. Refuses the first
/// footed part the laws cannot take ([`Unsited`]).
pub(crate) fn footings(
    blocks: &[Block],
    structure: &Structure,
    site: Site,
) -> Result<(fracture::Ground, Hulls), Unsited> {
    let line = crate::avian_ext::narrow_phase::touching_distance();
    let incident = fracture::incident(blocks.len(), structure.joints.baked().iter());
    let (mut ground, mut hulls) = (fracture::Ground::default(), Hulls::default());
    for (c, block) in blocks.iter().enumerate() {
        let depths = site.depths(block);
        let footing = if let Some(held) = uncrossed(&depths, line) {
            held
        } else {
            let joints: Vec<&Joint> = (incident[c].iter())
                .map(|&j| &structure.joints[j])
                .collect();
            let material = structure.chunks[c].material;
            match footed(c, block, &depths, line, site.up(), material, &joints) {
                Ok((part, foot, contact, occupied)) => {
                    let slot = u16::try_from(ground.parts.len())
                        .expect("`Layout::of` refuses a kind past the wire's 16-bit chunks");
                    let foot = foot.map(|foot| {
                        ground.feet.push(foot);
                        u16::try_from(ground.feet.len() - 1).expect("a seam foot a chunk at most")
                    });
                    let sections = super::hulls::sections(&part.block, &occupied.1, &material)
                        .map_err(|super::hulls::Sliver| Unsited::Sliver { chunk: c })?;
                    ground.parts.push(fracture::FootedPart { foot, ..part });
                    hulls.push(contact, occupied, sections);
                    Footing::Footed(slot)
                }
                Err(Unfooted::NoPart | Unfooted::NoFoot) => Footing::Buried,
                Err(Unfooted::Unfaced(k)) => {
                    return Err(Unsited::Unfaced {
                        chunk: c,
                        joint: incident[c][k],
                    });
                }
            }
        };
        ground.footing.push(footing);
    }
    Ok((ground, hulls))
}

/// Why a chunk with corners under the ground and over it has no footed part ([`footed`]).
enum Unfooted {
    /// No solid part stands over the ground: the part bounds no solid, or leaves none once its
    /// joint faces and its cut stand back [`LOOSE_GAP_M`]. The soil holds the chunk whole.
    NoPart,
    /// Its cut spans no seam foot ([`seam_foot`]). The soil holds the chunk whole.
    NoFoot,
    /// Its part has no face for its joint `joints[k]` ([`Unsited::Unfaced`]).
    Unfaced(usize),
}

/// Chunk `c`'s part over the ground ([`Block::above`]), `block` its whole shape, `depths` its
/// corners' depths under the ground ([`Site::depth`]), some under the ground `line` and some over
/// it, `up` the ground's up and `joints` its baked joints: the part, its seam foot unless baked
/// anchors hold it, and the part's contact and occupied hulls; or why it has none.
fn footed(
    c: usize,
    block: &Block,
    depths: &[f32],
    line: f32,
    up: Vec3,
    material: Material,
    joints: &[&Joint],
) -> Result<
    (
        fracture::FootedPart,
        Option<(Joint, fracture::bondsolve::Patch)>,
        Collider,
        (
            Collider,
            avian3d::dynamics::rigid_body::mass_properties::bevy_heavy::MassProperties3d,
        ),
    ),
    Unfooted,
> {
    let above = block.above(depths, line).ok_or(Unfooted::NoPart)?;
    let (volume, centroid) = above.part.moments();
    let mut faces = above.on_cut;
    for (k, joint) in joints.iter().enumerate() {
        let Some(f) = fracture::joint_face(&above.part, joint) else {
            // A joint on no face of its part lies covered when its face of the whole block reaches
            // no corner over the ground line: an anchor's, which holds as baked; one to buried
            // matter, born parted under the cut and still touching
            // (`fracture::Structure::under_cut`); or one to another neighbour, which bears whole
            // as baked (design residual 5). One on no face of the whole block is an anchor bearing
            // on the chunk's side, or a joint between chunks that `joint_faces` refuses at load.
            let over = fracture::joint_face(block, joint).is_some_and(|f| {
                let (normal, offset) = block.planes[f];
                (block.points.iter().zip(depths)).any(|(&p, &depth)| {
                    depth < -line && (normal.dot(p) - offset).abs() <= fracture::ON_PLANE
                })
            });
            if over {
                return Err(Unfooted::Unfaced(k));
            }
            continue;
        };
        faces[f] = true;
    }
    let contact = contact_collider(&above.part, &faces, centroid).ok_or(Unfooted::NoPart)?;
    // Baked anchors hold as baked, seated on the foundation plane: a stand-in for a seat at the
    // cut. The seat under the cut lengthens the lever, so the part gives earlier in overturning
    // (design residual 6).
    let foot = if joints.iter().any(|joint| joint.b == Side::Ground) {
        None
    } else {
        Some(seam_foot(c, &above.cut, up, &material).ok_or(Unfooted::NoFoot)?)
    };
    let occupied = super::hulls::occupied(&above.part, centroid, material.density);
    let part = fracture::FootedPart {
        chunk: Chunk {
            volume,
            centroid,
            mass: volume * material.density,
            material,
        },
        block: above.part,
        foot: None,
    };
    Ok((part, foot, contact, occupied))
}

/// The seam between two substances bearing alike every way, `a` and `b` theirs, each mode read on
/// the side weaker in it, where a crack in that mode runs (DERIVED): its pull, bending and opening
/// work from the side weaker in both pull and bending, which eq. 6.17 reads together, and its
/// shear from the side of lesser cohesion. `None` where one side is weaker in pull and the other
/// in bending, so the side it opens on rests on the load. A substance's seam has no fixing
/// (`fracture::Unlaid::of`), so neither side's is lost.
fn shared_seam(a: fracture::Seam, b: fracture::Seam) -> Option<fracture::Seam> {
    let below =
        |s: &fracture::Seam, t: &fracture::Seam| s.tensile <= t.tensile && s.bending <= t.bending;
    let tension = if below(&a, &b) {
        a
    } else if below(&b, &a) {
        b
    } else {
        return None;
    };
    let shear = if b.shear.cohesion < a.shear.cohesion {
        b.shear
    } else {
        a.shear
    };
    Some(fracture::Seam { shear, ..tension })
}

/// Chunk `c`'s seam foot over `cut`, its part's cut, `up` the ground's up, and its bond patch: a
/// seam ([`fracture::Structure::joints`]) over the cut's outline seen from above, its normal the
/// outline's own (exact where the cut is a plane), its area and centroid the outline's
/// ([`fracture::bondsolve::polygon`]), holding as a seam inside `material` does
/// ([`Material::seam_bond`]). `None` when
/// the cut spans no seam foot: seen from above its outline spans no area, or its area moments are
/// degenerate.
fn seam_foot(
    c: usize,
    cut: &[Vec3],
    up: Vec3,
    material: &Material,
) -> Option<(Joint, fracture::bondsolve::Patch)> {
    let (u, v) = fracture::plane_axes(up);
    let outline = fracture::convex_hull(&mut cut.to_vec(), |p| (p.dot(u), p.dot(v)));
    if outline.len() < 3 {
        return None;
    }
    let origin = outline[0].as_dvec3();
    let normal = (outline[1..].windows(2))
        .map(|pair| (pair[0].as_dvec3() - origin).cross(pair[1].as_dvec3() - origin))
        .sum::<DVec3>()
        .try_normalize()?
        .as_vec3();
    // The patch reads the joint's normal, as a baked joint's does.
    let unit = normal.as_dvec3().normalize();
    let (area, centroid) = fracture::bondsolve::polygon(&outline, unit);
    let patch = fracture::bondsolve::Patch::moments(&outline, unit, area, centroid)?;
    let joint = Joint {
        a: c,
        b: Side::Ground,
        area: area as f32,
        centroid: centroid.as_vec3(),
        normal,
        bond: material.seam_bond(false),
    };
    Some((joint, patch))
}

/// The most holes one chunk keeps and the record carries (module doc), the earliest cut; a later one
/// still wears the pool (Resolution: bounds the view's per-chunk table, the shared record and the
/// solids a line is asked against). ASSUMED: no measured cost or look sets its size yet.
pub(crate) const HOLES_PER_CHUNK: usize = 16;

/// The law's view of one construction asset (module doc), at authored size in the construction frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Layout {
    /// Per law chunk: its asset chunk.
    pub(crate) chunks: Vec<u32>,
    /// Per law chunk: its element.
    pub(crate) element_of: Vec<u16>,
    /// Per element: its law chunks `first..end`, `None` for an element that never breaks.
    pub(crate) elements: Vec<Option<(u16, u16)>>,
    /// Per law chunk: its material's values.
    materials: Vec<Material>,
    /// The law's joints, chunk pairs first in asset order, then the anchors in asset order.
    pub(crate) joints: Vec<Joint>,
    patches: Vec<fracture::bondsolve::Patch>,
    /// Per law chunk: its hull.
    pub(crate) blocks: Vec<Block>,
    /// Per element: its hull.
    pub(crate) element_blocks: Vec<Block>,
}

impl Layout {
    /// The layout of `asset`, its materials' values `law_materials` (per asset material, `None` for a
    /// substance that never breaks), its attachment kinds read in `attachments`. Refuses an asset
    /// naming a kind the list does not hold, and one whose record joints ([`RecordJoint`]) pass
    /// the wire's 16-bit numbers.
    pub(crate) fn of(
        asset: &ConstructionAsset,
        law_materials: &[Option<fracture::Unlaid>],
        attachments: &Attachments,
    ) -> Result<Self, String> {
        for (k, kind) in asset.attachments.iter().enumerate() {
            attachments
                .holds_kind(kind)
                .map_err(|err| format!("attachments[{k}]: {err}"))?;
        }
        let anchors = attachments.anchors(asset)?;
        let mut chunks = Vec::new();
        let mut element_of = Vec::new();
        let mut materials = Vec::new();
        let mut elements = Vec::with_capacity(asset.elements.len());
        let mut law_of = vec![None; asset.chunks.len()];
        for (index, element) in asset.elements.iter().enumerate() {
            let Some(material) = law_materials[usize::from(element.material)] else {
                elements.push(None);
                continue;
            };
            let material = material.laid(element.surface_frame).map_err(|err| {
                format!(
                    "elements[{index}] (substance {:?}): {err}",
                    asset.materials[usize::from(element.material)]
                )
            })?;
            let first = chunks.len();
            for chunk in element.chunks[0]..element.chunks[1] {
                law_of[chunk as usize] = Some(chunks.len());
                chunks.push(chunk);
                element_of.push(index as u16);
                materials.push(material);
            }
            elements.push(Some((first, chunks.len())));
        }
        let mut joints = Vec::new();
        for joint in &asset.joints {
            let attached = match joint.bond {
                schema::Bond::Seam | schema::Bond::Section => None,
                schema::Bond::Attached(k) => Some(
                    attachments
                        .bond(&asset.attachments[usize::from(k)])
                        .map_err(|err| format!("joint ({}, {}): {err}", joint.a, joint.b))?,
                ),
            };
            if let (Some(a), Some(b)) = (law_of[joint.a as usize], law_of[joint.b as usize]) {
                let bond = match attached {
                    Some(bond) => bond,
                    // An intrinsic joint holds as a seam inside its chunks' material; between
                    // two substances bearing alike every way, as one inside a substance of their
                    // shared seam (`shared_seam`).
                    None => {
                        let (on_a, on_b) = (materials[a], materials[b]);
                        let within = match (on_a.grain, on_b.grain) {
                            _ if on_a == on_b => on_a,
                            (fracture::Grain::None, fracture::Grain::None) => Material {
                                seam: shared_seam(on_a.seam, on_b.seam).ok_or_else(|| {
                                    format!(
                                        "joint ({}, {}) is a seam between two substances, one \
                                         weaker in pull and the other in bending, so the side it \
                                         opens on rests on its load; join their elements by an \
                                         attachment, or make them one substance",
                                        joint.a, joint.b
                                    )
                                })?,
                                ..on_a
                            },
                            _ => {
                                return Err(format!(
                                    "joint ({}, {}) is a seam between a grained chunk and one \
                                     laid otherwise: the grain seam law reads one grain; join \
                                     their elements by an attachment, or lay them alike",
                                    joint.a, joint.b
                                ));
                            }
                        };
                        within.seam_bond(joint.bond == schema::Bond::Section)
                    }
                };
                joints.push(Joint {
                    a,
                    b: Side::Chunk(b),
                    area: joint.area_m2,
                    centroid: Vec3::from_array(joint.centroid),
                    normal: Vec3::from_array(joint.normal),
                    bond,
                });
            }
        }
        for (anchor, bond) in asset.anchors.iter().zip(anchors) {
            if let Some(a) = law_of[anchor.chunk as usize] {
                joints.push(Joint {
                    a,
                    b: Side::Ground,
                    area: anchor.area_m2,
                    centroid: Vec3::from_array(anchor.centroid),
                    normal: Vec3::Y,
                    bond,
                });
            }
        }
        // Every hull bounds a closed solid law block: refused here, before play.
        let solid = |points: Vec<Vec3>, what: String| {
            Block::hull(points).ok_or_else(|| {
                format!(
                    "{what} cannot form a closed solid law block thicker than {} m across; its hull must be finite, thicker or better separated",
                    fracture::ON_PLANE
                )
            })
        };
        let blocks = chunks
            .iter()
            .map(|&c| {
                let points = asset.chunks[c as usize]
                    .hull
                    .iter()
                    .map(|p| Vec3::from_array(*p))
                    .collect();
                solid(points, format!("chunks[{c}].hull"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let element_blocks = asset
            .elements
            .iter()
            .enumerate()
            .map(|(e, element)| solid(element.points(), format!("elements[{e}].hull")))
            .collect::<Result<Vec<_>, _>>()?;
        let patches = joints
            .iter()
            .enumerate()
            .map(|(j, joint)| {
                let a = blocks[joint.a].face_on(joint.centroid, joint.normal);
                let face = match joint.b {
                    Side::Chunk(b) => {
                        // The joint law reads each side's lever toward its own chunk
                        // (`fracture::bondsolve::joint_edge`).
                        let side = |c: usize| {
                            let centroid = asset.chunks[chunks[c] as usize].centroid;
                            (Vec3::from_array(centroid) - joint.centroid).dot(joint.normal)
                        };
                        if side(joint.a) * side(b) >= 0.0 {
                            return Err(format!(
                                "joints[{j}]: chunks {} and {} lie on one side of their shared \
                                 face; a joint parts two chunks that tile their element",
                                chunks[joint.a], chunks[b]
                            ));
                        }
                        fracture::clip_polygon(
                            &a,
                            &blocks[b].face_on(joint.centroid, joint.normal),
                            joint.normal,
                        )
                    }
                    Side::Ground => a,
                };
                fracture::bondsolve::Patch::face(joint, &face)
                    .map_err(|error| format!("joints[{j}].{error}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let layout = Self {
            elements: elements
                .into_iter()
                .map(|range| range.map(|(a, b)| (a as u16, b as u16)))
                .collect(),
            chunks,
            element_of,
            materials,
            joints,
            patches,
            blocks,
            element_blocks,
        };
        let wire = usize::from(u16::MAX);
        if layout.record_joints() > wire {
            return Err(format!(
                "{} joints and {} breakable chunks number {} record joints, past the wire's \
                 {wire}: the construction must be cut in fewer cells",
                layout.joints.len(),
                layout.chunks.len(),
                layout.record_joints()
            ));
        }
        Ok(layout)
    }

    /// Certify the chunks' authored hulls as bodies ([`solid_collider`]), then retain the structure
    /// all instances share, as baked ([`Structure::new`]). No placement changes its dimensions.
    pub(crate) fn checked_structure(&self, asset: &ConstructionAsset) -> Result<Structure, String> {
        for ((block, c), &e) in self.blocks.iter().zip(&self.chunks).zip(&self.element_of) {
            let material = asset.elements[usize::from(e)].material;
            solid_collider(asset, &format!("chunks[{c}].hull"), &block.points, material)?;
        }
        let chunks: Vec<Chunk> = (self.chunks.iter())
            .zip(&self.materials)
            .map(|(&c, &material)| {
                let chunk = &asset.chunks[c as usize];
                Chunk {
                    volume: chunk.volume_m3,
                    centroid: Vec3::from_array(chunk.centroid),
                    mass: chunk.mass_kg,
                    material,
                }
            })
            .collect();
        Ok(Structure::new(
            chunks,
            self.element_of.iter().map(|&e| usize::from(e)).collect(),
            asset.component_of(),
            self.joints.clone(),
            fracture::bondsolve::Geometry::Faces(self.patches.clone().into()),
        ))
    }

    /// The authored structure as baked ([`Self::checked_structure`]): what an instrument reads of
    /// the rows where it places no site.
    #[cfg(any(test, feature = "dev_ui"))]
    pub(crate) fn structure(&self, asset: &ConstructionAsset) -> Structure {
        self.checked_structure(asset)
            .expect("instrument data names an admitted construction")
    }

    /// Whether `event` names a law chunk or a record joint of this layout: what a record entry for
    /// this construction must name ([`Entry::admitted`]).
    pub(crate) fn admits(&self, event: Event) -> bool {
        let within = |len: usize, i: u16| usize::from(i) < len;
        match event {
            Event::Wear(c) | Event::Dust(c, _) | Event::Crushed(c, ..) | Event::Hole(c, _) => {
                within(self.chunks.len(), c)
            }
            Event::Crack(j) | Event::Separate(j) => within(self.record_joints(), j.0),
        }
    }

    /// How many joints the record numbers on this layout ([`RecordJoint`]).
    pub(crate) fn record_joints(&self) -> usize {
        self.joints.len() + self.chunks.len()
    }

    /// The joint record joint `j` names, one this layout admits ([`Self::admits`]).
    pub(crate) fn recorded(&self, j: RecordJoint) -> Recorded {
        let j = usize::from(j.0);
        match j.checked_sub(self.joints.len()) {
            Some(c) => Recorded::Foot(c),
            None => Recorded::Baked(j),
        }
    }

    /// Whether law chunk `c` is laid of units, which a press breaks it into.
    pub(crate) fn laid_of_units(&self, c: usize) -> bool {
        self.materials[c].units.is_some()
    }

    /// The law chunks of `element`, empty for one that never breaks.
    pub(crate) fn chunks_of(&self, element: usize) -> std::ops::Range<usize> {
        self.elements[element].map_or(0..0, |(a, b)| usize::from(a)..usize::from(b))
    }
}

/// Where a crushed chunk lay: its centroid in the world, mm, and its turn from the construction's
/// frame, a quaternion in 127ths. Resolution: a drawn unit stands within 0.5 mm along each axis
/// and, turned, within a degree (DERIVED, half a step of each component), which a player cannot
/// tell on loose bricks.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Lay {
    at: [i32; 3],
    turn: [i8; 4],
}

impl Lay {
    /// The lay of a chunk whose centroid stands at `at`, m, turned by unit `turn`.
    pub(crate) fn of(at: Vec3, turn: Quat) -> Self {
        Self {
            at: (at * 1000.0).round().to_array().map(|x| x as i32),
            turn: (turn.to_array()).map(|x| (x * f32::from(i8::MAX)).round() as i8),
        }
    }

    /// The pose it states; `None` where its turn is none, which no authority writes ([`Self::of`]:
    /// a unit quaternion's greatest component is at least a half).
    pub(crate) fn pose(self) -> Option<Transform> {
        let turn = Vec4::from_array(self.turn.map(f32::from)).try_normalize()?;
        let at = self.at.map(|mm| (f64::from(mm) / 1000.0) as f32);
        Some(Transform::from_translation(at.into()).with_rotation(Quat::from_vec4(turn)))
    }
}

/// The game's environment destruction causes, with stable [`Layout`] addresses. Wear disturbs
/// occupied matter; dust removes it; crushing removes it too and leaves its units drawn where it
/// lay; a hole is what an opening took of it; cracks remove cohesion; separation ends contact.
/// Peers derive element replacement and departure from these causes and the admitted graph.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    Wear(u16),
    /// The chunk is gone, and the velocity its matter left with in the construction frame, whole
    /// m/s: what threw it out told it, and zero is matter worn away where it stood.
    Dust(u16, [i16; 3]),
    /// A loose chunk a press broke into its units (`debris::press`), where it lay, and the level its
    /// rubble stands to.
    Crushed(u16, Lay, Level),
    Crack(RecordJoint),
    Hole(u16, Hole),
    /// Loss of compression contact; cohesion alone may already have cracked.
    Separate(RecordJoint),
}

/// A joint as the record numbers it: a baked joint by its index in [`Layout::joints`], then a
/// chunk's seam foot by the baked joint count plus its chunk, a number for every chunk whether its
/// site built a foot or not, so every site of a kind numbers alike. [`fracture::bound::Built::wire`]
/// numbers a law joint; [`Layout::recorded`] reads a number.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RecordJoint(pub(crate) u16);

/// What a record joint names ([`Layout::recorded`]).
pub(crate) enum Recorded {
    /// The baked joint of this index in [`Layout::joints`].
    Baked(usize),
    /// The seam foot of this chunk.
    Foot(usize),
}

/// One record entry: which construction (its map ordinal), what changed, and the authority
/// tick it changed at (`ShotClock` units).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) construction: u16,
    pub(crate) event: Event,
    pub(crate) tick: u32,
}

/// Why a peer's construction entry is refused where it arrives (`net::construction`), before any record holds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EntryError {
    /// The entry names a construction ordinal this map does not place.
    UnknownConstruction(u16),
    /// The entry's event names a chunk or joint past its construction's layout.
    OutsideLayout(u16, Event),
    /// The entry names the seam foot of this chunk, which its construction's site did not build.
    NoSeamFoot(u16, usize),
    /// The entry's hole in this chunk opens nothing ([`Hole::opens`]).
    NoOpening(u16, u16),
    /// The entry crushes this chunk, which is laid of no units a press breaks it into
    /// ([`Layout::laid_of_units`]).
    NoUnits(u16, u16),
    /// The entry crushes this chunk at a lay that states no turn ([`Lay::pose`]).
    NoTurn(u16, u16),
    /// The entry crushes this chunk to a level no pour of its rubble stands to ([`Crush::stands_to`]).
    NoPour(u16, u16),
}

impl std::fmt::Display for EntryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownConstruction(construction) => {
                write!(f, "construction {construction} is not placed by this map")
            }
            Self::OutsideLayout(construction, event) => {
                write!(
                    f,
                    "{event:?} lies outside construction {construction}'s layout"
                )
            }
            Self::NoSeamFoot(construction, chunk) => {
                write!(
                    f,
                    "construction {construction}'s site built no seam foot at chunk {chunk}"
                )
            }
            Self::NoOpening(construction, chunk) => write!(
                f,
                "construction {construction}'s chunk {chunk} was cut by a hole that opens nothing"
            ),
            Self::NoUnits(construction, chunk) => write!(
                f,
                "construction {construction}'s chunk {chunk} was crushed, and is laid of no units"
            ),
            Self::NoTurn(construction, chunk) => write!(
                f,
                "construction {construction}'s chunk {chunk} was crushed at a lay with no turn"
            ),
            Self::NoPour(construction, chunk) => write!(
                f,
                "construction {construction}'s chunk {chunk} was crushed to a level its rubble cannot \
                 stand to"
            ),
        }
    }
}

impl std::error::Error for EntryError {}

impl Entry {
    /// The entry checked against the map's constructions by ordinal, each as its site stands: the
    /// one gate a peer's entry passes before a record holds it.
    pub(crate) fn admitted<'a>(
        self,
        site_of: impl Fn(u16) -> Option<&'a Breakage>,
    ) -> Result<Self, EntryError> {
        let site =
            site_of(self.construction).ok_or(EntryError::UnknownConstruction(self.construction))?;
        let layout = &site.kind.layout;
        if !layout.admits(self.event) {
            return Err(EntryError::OutsideLayout(self.construction, self.event));
        }
        if let Event::Crack(j) | Event::Separate(j) = self.event
            && let Recorded::Foot(c) = layout.recorded(j)
            && site.live.structure.foot(c).is_none()
        {
            return Err(EntryError::NoSeamFoot(self.construction, c));
        }
        if let Event::Hole(c, hole) = self.event
            && !hole.opens()
        {
            return Err(EntryError::NoOpening(self.construction, c));
        }
        if let Event::Crushed(c, lay, level) = self.event {
            if !layout.laid_of_units(usize::from(c)) {
                return Err(EntryError::NoUnits(self.construction, c));
            }
            if lay.pose().is_none() {
                return Err(EntryError::NoTurn(self.construction, c));
            }
            // Else a client would look for the rubble's end over the whole map.
            if !site.crush(usize::from(c), lay).stands_to(level) {
                return Err(EntryError::NoPour(self.construction, c));
            }
        }
        Ok(self)
    }
}

/// Every change to every construction in the current world, in authority order (module doc).
/// `generation` moves whenever the record is replaced (a new world, on either peer, or a replica's
/// next ledger): whoever derives from it starts over.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub(crate) struct Record {
    pub(crate) entries: Vec<Entry>,
    pub(crate) generation: u32,
}

/// A construction's fates and cracks and which elements are swapped: what the record says of it,
/// its joints indexed by their record numbers ([`RecordJoint`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shape {
    pub(crate) swapped: Vec<bool>,
    pub(crate) fate: Vec<Fate>,
    pub(crate) cracked: Vec<bool>,
    pub(crate) separated: Vec<bool>,
}

impl Shape {
    /// Every element whole, every chunk standing, every joint intact.
    pub(crate) fn intact(layout: &Layout) -> Self {
        Self {
            swapped: vec![false; layout.elements.len()],
            fate: vec![Fate::Standing; layout.chunks.len()],
            cracked: vec![false; layout.record_joints()],
            separated: vec![false; layout.record_joints()],
        }
    }

    /// Apply an admitted cause. Replacement follows the affected source elements; departure
    /// is derived after the batch by `derive_departures` using the same support law as the sim.
    pub(crate) fn apply(&mut self, event: Event, layout: &Layout) {
        assert!(
            layout.admits(event),
            "a construction record holds only admitted causes: {event:?}"
        );
        let mut touch = |c: usize| self.swapped[usize::from(layout.element_of[c])] = true;
        match event {
            Event::Wear(c) | Event::Hole(c, _) => touch(usize::from(c)),
            Event::Dust(c, _) | Event::Crushed(c, ..) => {
                touch(usize::from(c));
                self.fate[usize::from(c)] = Fate::Dust;
            }
            Event::Crack(j) | Event::Separate(j) => {
                if matches!(event, Event::Separate(_)) {
                    self.separated[usize::from(j.0)] = true;
                }
                self.cracked[usize::from(j.0)] = true;
                match layout.recorded(j) {
                    Recorded::Foot(c) => touch(c),
                    Recorded::Baked(j) => {
                        let joint = &layout.joints[j];
                        touch(joint.a);
                        if let Side::Chunk(b) = joint.b {
                            touch(b);
                        }
                    }
                }
            }
        }
    }

    /// Derive the departures of `live`, construction `construction`, from this record and return
    /// the state they leave ([`Live::recorded`]). Connectivity is integer-only: it reuses the
    /// owner's admitted topology and footings, and the authority's wear pools never enter it.
    /// Already departed chunks stay out of the placed owner even when later causes split their
    /// moving carriers.
    pub(crate) fn derive_departures(
        &mut self,
        layout: &Layout,
        live: &Live,
        construction: u16,
    ) -> State {
        let mut state = live.recorded(layout, self, construction);
        for &c in fracture::fall(&live.structure, &mut state).iter().flatten() {
            self.swapped[usize::from(layout.element_of[c])] = true;
        }
        self.fate.clone_from(&state.fate);
        state
    }

    /// Whether law chunk `c` stands as a collider of its own: its element swapped, it standing.
    pub(crate) fn chunk_present(&self, layout: &Layout, c: usize) -> bool {
        self.swapped[usize::from(layout.element_of[c])] && self.fate[c] == Fate::Standing
    }
}

/// One owner's authored construction, law state and holes. Source addresses survive splits;
/// ownership narrows the graph work.
#[derive(Clone)]
pub(crate) struct Live {
    pub(crate) structure: Arc<fracture::bound::Built>,
    /// Per footed chunk of its site, in slot order, its part's hulls
    /// ([`fracture::Footing::Footed`]).
    pub(crate) parts: Arc<Hulls>,
    pub(crate) state: State,
    pub(crate) swapped: Vec<bool>,
    /// Per law chunk: its holes, in record order (module doc).
    pub(crate) holes: Vec<Vec<Hole>>,
    /// Per law chunk of standing matter: the work its bonds have taken from the bodies that
    /// pressed it, J ([`bounded`]); empty on a group that left, which is standing matter no
    /// longer. Never reduced: bonds do not heal.
    pub(crate) work: Vec<f64>,
}

impl Live {
    /// `kind` on level ground at its frame's grade.
    #[cfg(test)]
    fn new(kind: &ConstructionKind) -> Self {
        Self::sited(kind, Site::Level).expect(LEVEL_FOOTS)
    }

    /// A fixture's way from standing matter to a group's state ([`Self::group`]): `group` freed as
    /// the laws free it, its ground joints cracked and separated. Its joints to the rest need no
    /// parting: the rest is dust to it.
    #[cfg(test)]
    fn freed(&self, group: &ChunkGroup) -> Self {
        let mut placed = self.clone();
        let anchors: Vec<usize> = (group.iter())
            .flat_map(|&c| placed.state.incident(c))
            .copied()
            .filter(|&j| placed.structure.joints[j].b == Side::Ground)
            .collect();
        for j in anchors {
            placed.state.cracked[j] = true;
            placed.state.separated[j] = true;
        }
        placed.group(group)
    }

    /// `kind` standing on `site`. A level site ([`Site::is_level`]) shares the kind's structure and
    /// parts' hulls; any other shares its rows and holds its own of the two on its own ground.
    /// Refuses what [`footings`] refuses.
    fn sited(kind: &ConstructionKind, site: Site) -> Result<Self, Unsited> {
        let blocks = &kind.layout.blocks;
        let (structure, parts) = if site.is_level(blocks) {
            (kind.structure.clone(), kind.parts.clone())
        } else {
            let (ground, parts) = footings(blocks, &kind.structure, site)?;
            (Arc::new(kind.structure.sited(ground)), Arc::new(parts))
        };
        let elements = kind.layout.elements.len();
        Ok(Self::from_shared(structure, parts, elements))
    }

    /// Complete live state built synchronously from a structure with no footed chunk and its
    /// authored element count.
    #[cfg(test)]
    pub(crate) fn from_structure(structure: Structure, elements: usize) -> Self {
        let structure = Arc::new(fracture::bound::Built::new(structure));
        Self::from_shared(structure, Arc::default(), elements)
    }

    fn from_shared(
        structure: Arc<fracture::bound::Built>,
        parts: Arc<Hulls>,
        elements: usize,
    ) -> Self {
        Self {
            state: State::new(&structure),
            parts,
            swapped: vec![false; elements],
            holes: vec![Vec::new(); structure.chunks.len()],
            work: vec![0.0; structure.chunks.len()],
            structure,
        }
    }

    /// A replacement ledger starts intact without rebuilding immutable construction geometry.
    fn reset(&mut self) {
        *self = Self::from_shared(
            self.structure.clone(),
            self.parts.clone(),
            self.swapped.len(),
        );
    }

    /// The hulls chunk `c` is a body with, and its index among them: a footed chunk's part's, any
    /// other's its kind's whole chunk's.
    fn hulls<'a>(&'a self, kind: &'a ConstructionKind, c: usize) -> (&'a Hulls, usize) {
        match self.structure.footing(c) {
            Footing::Footed(slot) => (&self.parts, usize::from(slot)),
            Footing::Clear | Footing::Buried => (&kind.hulls, c),
        }
    }

    /// State for one owned group, retaining the data and wear it had before separation. The group
    /// leaves loose: no member buried and every ground joint of a member separated. The laws a
    /// moving group runs rely on it: their support check ([`fracture::loose_groups`]) floods from
    /// what the ground holds, so a held member would keep every chunk joined to it out of the
    /// groups the moving arm of [`evaluate_owner`] splits it into.
    fn group(&self, group: &ChunkGroup) -> Self {
        for &c in group {
            let held = (self.state.incident(c).iter())
                .find(|&&j| self.structure.joints[j].b == Side::Ground && !self.state.separated[j]);
            assert!(
                !self.structure.buried(c) && held.is_none(),
                "chunk {c} leaves held by the ground (buried: {}, closed ground joint: {held:?}): \
                 the laws free no buried chunk, and what frees a chunk (an answer, the contact cut, a \
                 moving group's springs) separates every ground joint of it",
                self.structure.buried(c)
            );
        }
        let mut child = Self {
            structure: self.structure.clone(),
            parts: self.parts.clone(),
            state: self.state.clone(),
            swapped: vec![true; self.swapped.len()],
            holes: self.holes.clone(),
            work: Vec::new(),
        };
        child.state.retain_group(group);
        child
    }

    /// Its fates, cracks and swaps as the record says them ([`Shape`]) on `layout`, its kind's,
    /// less its site's births ([`fracture::Structure::under_cut`]).
    pub(crate) fn shape(&self, layout: &Layout) -> Shape {
        let structure = &self.structure;
        let mut shape = Shape {
            swapped: self.swapped.clone(),
            fate: self.state.fate.clone(),
            ..Shape::intact(layout)
        };
        for j in (0..structure.joints.len()).filter(|&j| !structure.under_cut(j)) {
            let wire = usize::from(structure.wire(j));
            shape.cracked[wire] = self.state.cracked[j];
            shape.separated[wire] = self.state.separated[j];
        }
        shape
    }

    /// Its state as `shape` says it on `layout`, its kind's, `construction` its ordinal: the
    /// record's fates, and its joints as its site is born with them
    /// ([`fracture::Structure::born_parted`]), parted further where the record parts them.
    fn recorded(&self, layout: &Layout, shape: &Shape, construction: u16) -> State {
        let structure = &self.structure;
        let mut state = self.state.clone();
        state.fate.clone_from(&shape.fate);
        let born = structure.born_parted();
        state.cracked.clone_from(&born);
        state.separated = born;
        let parted = shape.cracked.iter().zip(&shape.separated);
        for ((&cracked, &separated), wire) in parted.zip((0..).map(RecordJoint)) {
            if !(cracked || separated) {
                continue;
            }
            let j = match layout.recorded(wire) {
                Recorded::Baked(j) => j,
                Recorded::Foot(c) => structure.foot(c).unwrap_or_else(|| {
                    panic!(
                        "construction {construction}'s record parts the seam foot of chunk {c}, \
                         which its site did not build: the receipt gate (`Entry::admitted`) \
                         refuses such an entry, and the authority records only the feet it built"
                    )
                }),
            };
            state.cracked[j] |= cracked;
            state.separated[j] |= separated;
        }
        state
    }
}

/// What judges whether an owner's matter holds together, in the game's environment destruction model.
enum Hold {
    /// A placed construction. Boxed: most owners are pieces, and their rows are walked every tick.
    Placed(Box<Placed>),
    /// A moving group.
    Moving(Assessed),
}

struct Placed {
    /// Whether its joints can hold it.
    asking: Asking,
    /// What its joints bear at rest, which a body pressing it meets ([`bounded`]).
    preload: fracture::parts::Gravity,
    beds: Arc<[f32]>,
}

/// A placed construction on its own ground, untouched: what every Battle starts with
/// ([`Self::start`]). Its rest state is solved as it is sited, for a map's while the map loads; that its
/// joints hold it is found in play, once ([`asking`]).
#[derive(Clone)]
pub(crate) struct Sited {
    pub(crate) kind: Arc<ConstructionKind>,
    construction: u16,
    live: Live,
    /// What its joints bear at rest.
    preload: fracture::parts::Gravity,
    /// Per law chunk: the pressure on its beds at rest, Pa ([`bedded`]).
    beds: Arc<[f32]>,
    untouched: asking::Untouched,
}

impl Sited {
    /// Refuses what [`footings`] refuses.
    pub(crate) fn new(
        kind: Arc<ConstructionKind>,
        construction: u16,
        site: Site,
    ) -> Result<Self, Unsited> {
        let live = Live::sited(&kind, site)?;
        let design = if Arc::ptr_eq(&live.structure, &kind.structure) {
            kind.equilibrium.clone()
        } else {
            Arc::new(fracture::parts::Assessment::at_rest(&live.structure))
        };
        let mut preload = fracture::parts::Gravity::of(design);
        let beds = bedded(&live, preload.get(&live.structure, &live.state)).into();
        Ok(Self {
            kind,
            construction,
            live,
            preload,
            beds,
            untouched: asking::Untouched::default(),
        })
    }

    /// It as a Battle starts it. Its first tick asks whether its joints hold it, unless that was found in
    /// an earlier Battle or it stands on level ground, about which its kind's bake asked.
    pub(crate) fn start(&self) -> Breakage {
        let asking = if Arc::ptr_eq(&self.live.structure, &self.kind.structure) {
            Asking::default()
        } else {
            Asking::untouched(&self.untouched)
        };
        Breakage {
            kind: self.kind.clone(),
            construction: self.construction,
            live: self.live.clone(),
            hold: Hold::Placed(Box::new(Placed {
                asking,
                preload: self.preload.clone(),
                beds: self.beds.clone(),
            })),
            origin: Vec3::ZERO,
        }
    }
}

/// Per law chunk of `live`: the press, N, that the joints it lies on and bears by carry at rest, of
/// `preload` (positive in tension), over their area, Pa. 0 for one that has none.
fn bedded(live: &Live, preload: &[f64]) -> Vec<f32> {
    /// Resolution: a joint this near to level is a bed, and one past it an upright joint.
    const LEVEL_COS: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let structure = &live.structure;
    (0..structure.chunks.len())
        .map(|c| {
            let beds = || {
                (live.state.incident(c).iter())
                    .copied()
                    .filter(|&j| structure.joints[j].normal.y.abs() > LEVEL_COS)
            };
            let pressed: f64 = beds().map(|j| (-preload[j]).max(0.0)).sum();
            let area: f32 = beds().map(|j| structure.joints[j].area).sum();
            if area > 0.0 {
                pressed as f32 / area
            } else {
                0.0
            }
        })
        .collect()
}

pub(crate) use assessed::Assessed;

mod assessed {
    use bevy::math::Vec3;

    use super::fracture::{Failure, Load, State, Structure, parts::Assessment};

    /// A moving group's [`Assessment`] with the two facts [`super::apply_deposits`] reads of it every
    /// tick, held inline so that read follows no pointer: whether it needs a tick, and the spin its
    /// laws last ran at. Only [`Self::advance`] changes the assessment, and it writes both with it.
    pub(crate) struct Assessed {
        assessment: Box<Assessment>,
        /// Its [`Assessment::needs_tick`].
        needs: bool,
        /// In the construction frame, rad/s; zero before the first run.
        spin: Vec3,
    }

    impl Assessed {
        /// [`Assessment::advance`] at `spin`.
        pub(crate) fn advance(
            &mut self,
            structure: &Structure,
            state: &mut State,
            sources: &[Load],
            spin: Vec3,
            step: f32,
            changed: bool,
        ) -> (Vec<Failure>, usize) {
            let verdict = (self.assessment).advance(structure, state, sources, spin, step, changed);
            self.needs = self.assessment.needs_tick();
            self.spin = spin;
            verdict
        }

        pub(crate) fn needs_tick(&self) -> bool {
            self.needs
        }

        pub(crate) fn spin_changed(&self, spin: Vec3) -> bool {
            self.spin != spin
        }
    }

    impl Default for Assessed {
        /// An assessment no law has built yet.
        fn default() -> Self {
            let assessment = Box::<Assessment>::default();
            Self {
                needs: assessment.needs_tick(),
                spin: Vec3::ZERO,
                assessment,
            }
        }
    }

    impl std::ops::Deref for Assessed {
        type Target = Assessment;

        fn deref(&self) -> &Assessment {
            &self.assessment
        }
    }
}

/// The game's environment destruction state, complete at spawn from admitted construction data.
/// Every group retains its source construction's ordinal and chunk/joint addresses; splitting
/// changes ownership and body origin, never the indices the record and presentation read.
#[derive(Component)]
#[require(crate::contact_transfer::StructureBody)]
pub(crate) struct Breakage {
    pub(crate) kind: Arc<ConstructionKind>,
    /// Stable source identity, shared by placed matter and every group it releases.
    pub(crate) construction: u16,
    pub(crate) live: Live,
    /// Inline in the owner's row, so [`apply_deposits`] reads a moving group's every tick through no
    /// pointer.
    hold: Hold,
    /// The body's origin in the construction frame; zero for a placed construction.
    pub(crate) origin: Vec3,
}

impl Breakage {
    /// On level ground at the frame's grade.
    #[cfg(test)]
    pub(crate) fn new(kind: Arc<ConstructionKind>, construction: u16) -> Self {
        Self::sited(kind, construction, Site::Level).expect(LEVEL_FOOTS)
    }

    /// As a Battle starts it on `site`.
    #[cfg(test)]
    pub(crate) fn sited(
        kind: Arc<ConstructionKind>,
        construction: u16,
        site: Site,
    ) -> Result<Self, Unsited> {
        Ok(Sited::new(kind, construction, site)?.start())
    }

    /// Whether it stands on the rest state that `other` does, solved once for both: its structure, and what
    /// its joints bear in it.
    #[cfg(test)]
    pub(crate) fn shares_rest_state(&self, other: &Self) -> bool {
        let (Hold::Placed(own), Hold::Placed(others)) = (&self.hold, &other.hold) else {
            panic!("only a placed owner stands on a rest state");
        };
        Arc::ptr_eq(&self.live.structure, &other.live.structure)
            && own.preload.shares(&others.preload)
    }

    /// The chunks its joints cannot hold as it stands.
    #[cfg(test)]
    pub(crate) async fn falls_untouched(&self) -> Vec<usize> {
        use fracture::carry::{Answer, ask};
        let (live, kept) = (&self.live, self.kind.carry());
        let (blocks, last) = (&self.kind.layout.blocks, Some(&kept.rests));
        match ask(&live.structure, blocks, &kept.plan, &live.state, last).await {
            Answer::Holds(_) => Vec::new(),
            Answer::LetGo { gone, .. } => gone.blocks,
            Answer::Open { .. } => (0..live.structure.chunks.len()).collect(),
        }
    }

    /// Asks beside the tick whether its joints hold what stands of it ([`asking`]).
    fn ask(&mut self) {
        let Hold::Placed(placed) = &mut self.hold else {
            panic!("only a placed owner's laws say that it is due an asking");
        };
        placed.asking.ask(&self.kind, &self.live);
    }

    /// The construction frame's world pose, from the body's pose and its data-space origin.
    fn frame(&self, body: &Transform) -> Transform {
        Transform::from_translation(body.translation - body.rotation * self.origin)
            .with_rotation(body.rotation)
    }

    /// Laws use the solver pose, never the eased display transform of a moving body.
    pub(crate) fn physics_frame(&self, (position, rotation): (&Position, &Rotation)) -> Transform {
        self.frame(&Transform::from_translation(position.0).with_rotation(rotation.0))
    }

    /// The holes of chunk `c`, in the frame of its collider ([`OccupiedCollider`]).
    pub(crate) fn bored(&self, c: usize) -> Bored<'_> {
        let at = self.kind.baked_centroid(c) - self.live.structure.chunks[c].centroid;
        Bored::new(&self.live.holes[c], at)
    }

    /// What chunk `c` had lost, in the construction frame, before `hole` was cut in it.
    pub(crate) fn lost_before(&self, c: usize, hole: Hole) -> Vec<Solid> {
        let centroid = self.kind.baked_centroid(c);
        (self.live.holes[c].iter())
            .take_while(|&&earlier| earlier != hole)
            .map(|earlier| earlier.solid(centroid))
            .collect()
    }

    /// Chunk `c`'s occupied mass about its centroid: what its body's mass sums ([`launch`]).
    pub(crate) fn occupied_mass(
        &self,
        c: usize,
    ) -> &avian3d::dynamics::rigid_body::mass_properties::bevy_heavy::MassProperties3d {
        let (hulls, at) = self.live.hulls(&self.kind, c);
        &hulls.occupied(at).1
    }

    /// Chunk `c`'s shape and its sections, in the construction frame; none where no press breaks
    /// it whole ([`super::hulls::sections`]).
    pub(crate) fn sections(&self, c: usize) -> Option<(&Block, &fracture::sections::Sections)> {
        let (hulls, at) = self.live.hulls(&self.kind, c);
        let block = (self.live.structure).block(c, &self.kind.layout.blocks);
        hulls.sections(at).map(|sections| (block, sections))
    }

    pub(crate) fn shape(&self) -> Shape {
        self.live.shape(&self.kind.layout)
    }

    /// The rubble of chunk `c`, crushed as `lay` records it: the same from the chunk's own body and
    /// from its construction.
    pub(crate) fn crush(&self, c: usize, lay: Lay) -> Crush {
        let pose = lay
            .pose()
            .expect("the authority states a turn, and [`Entry::admitted`] refuses none");
        let block = (self.live.structure).block(c, &self.kind.layout.blocks);
        let chunk = &self.live.structure.chunks[c];
        let corners: Vec<Vec3> = (block.points.iter())
            .map(|&corner| pose.transform_point(corner - chunk.centroid))
            .collect();
        let units = (chunk.material.units)
            .expect("a press crushes only units, and [`Entry::admitted`] refuses other matter");
        Crush::of(&corners, chunk.volume, units.rubble)
    }
}

/// A chunk collider's source law index, under its current standing or moving owner.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[component(immutable)]
pub(crate) struct ChunkCollider(pub(crate) u16);

/// A loose group of a construction's chunks: the construction's ordinal and the group's law chunks,
/// ascending. On the authority it rides the group's dynamic body; the network carries it to
/// replicas on the body's pose carrier, with its birth and optional retirement ticks.
#[derive(Component, Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[require(crate::avian_ext::contact_reduction::ReducibleContacts)]
pub(crate) struct Piece {
    pub(crate) construction: u16,
    pub(crate) chunks: Vec<u16>,
    /// This group replaces its parent at this authoritative tick (the shared view cursor).
    pub(crate) born: u32,
    /// This group leaves simulation at this tick; its historical pose remains available
    /// until the replica's shared cursor has presented the retirement.
    pub(crate) retired: Option<u32>,
}

/// Geometry admitted once against the selected map before a peer piece reaches the view.
#[derive(Component, Debug, Clone)]
pub(crate) struct AdmittedPiece {
    pub(crate) construction: Entity,
    pub(crate) kind: Arc<ConstructionKind>,
    pub(crate) chunks: Vec<u16>,
    pub(crate) origin: Vec3,
    born: u32,
    ordinal: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PieceError {
    UnknownConstruction(u16),
    Empty(u16),
    OutsideLayout(u16, u16),
    Unordered(u16),
    Changed(u16),
    DuplicateOwnership {
        construction: u16,
        chunk: u16,
        born: u32,
    },
}

impl std::fmt::Display for PieceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownConstruction(c) => write!(
                f,
                "piece names construction {c}, which this map does not place"
            ),
            Self::Empty(c) => write!(f, "construction {c}'s piece has no chunks"),
            Self::OutsideLayout(c, k) => {
                write!(f, "piece chunk {k} lies outside construction {c}'s layout")
            }
            Self::Unordered(c) => write!(
                f,
                "construction {c}'s piece chunks must be unique and ascending"
            ),
            Self::DuplicateOwnership {
                construction,
                chunk,
                born,
            } => write!(
                f,
                "construction {construction}'s chunk {chunk} has multiple carriers born at tick {born}"
            ),
            Self::Changed(c) => write!(
                f,
                "construction {c}'s piece changed its admitted identity (construction, chunks or birth tick)"
            ),
        }
    }
}

impl std::error::Error for PieceError {}

impl Piece {
    pub(crate) fn admitted(
        &self,
        construction: Option<(Entity, &Breakage)>,
    ) -> Result<AdmittedPiece, PieceError> {
        let (root, breakage) = construction
            .filter(|(_, b)| b.construction == self.construction)
            .ok_or(PieceError::UnknownConstruction(self.construction))?;
        if self.chunks.is_empty() {
            return Err(PieceError::Empty(self.construction));
        }
        if let Some(&c) = self
            .chunks
            .iter()
            .find(|&&c| usize::from(c) >= breakage.kind.layout.chunks.len())
        {
            return Err(PieceError::OutsideLayout(self.construction, c));
        }
        if self.chunks.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(PieceError::Unordered(self.construction));
        }
        // Its site's rows: a footed chunk's part's.
        let structure = &breakage.live.structure;
        let (mut weighted, mut mass) = (DVec3::ZERO, 0.0);
        for &c in &self.chunks {
            let chunk = &structure.chunks[usize::from(c)];
            weighted += chunk.centroid.as_dvec3() * f64::from(chunk.mass);
            mass += f64::from(chunk.mass);
        }
        Ok(AdmittedPiece {
            construction: root,
            kind: breakage.kind.clone(),
            chunks: self.chunks.clone(),
            origin: (weighted / mass).as_vec3(),
            born: self.born,
            ordinal: self.construction,
        })
    }
}

impl AdmittedPiece {
    /// A carrier's group and birth identity are fixed; only retirement may update on the wire.
    pub(crate) fn admits_update(&self, piece: &Piece) -> Result<(), PieceError> {
        if self.ordinal == piece.construction
            && self.chunks == piece.chunks
            && self.born == piece.born
        {
            Ok(())
        } else {
            Err(PieceError::Changed(piece.construction))
        }
    }
}

/// What one march step deposited, or one contact release changed ([`bounded`]), in world terms,
/// waiting for [`apply_deposits`].
#[derive(Debug, Default)]
struct RawDeposit {
    /// The game's damage model: resolved line work and momentum, preserving entrance-only shares.
    crossings: Vec<DeliveredLine>,
    /// Each spall ray's energy, direction and stop.
    rays: Vec<RayDeposit>,
    burst: Option<Detonation>,
    /// Owners whose standing matter a contact release freed: their laws run and they are asked anew.
    changed: Vec<Entity>,
}

/// The game's environment destruction model: a spall ray's payload at its stop, its share of the
/// energy its cone carries, `strength / N` joules (no HP unit enters a field's energy). Its fragments
/// have no sourced mass, and the debris launch's impulse stays on its emitting construction
/// (`walk::Exchange`): it pushes nothing.
#[derive(Debug)]
struct RayDeposit {
    end: Vec3,
    direction: Dir3,
    energy: f32,
}

/// A burst as the constructions meet it: its blast and its casing, both from the middle of its filler.
/// The march throws the casing of its own record from the tip, which on a face would land every
/// fragment at one point.
#[derive(Debug)]
struct Detonation {
    at: Vec3,
    blast: Blast,
    casing: Vec<Fragment>,
}

impl Detonation {
    /// How many rays leave it: the blast's, then the casing's.
    fn rays(&self) -> usize {
        fracture::blast_directions().len() + self.casing.len()
    }

    /// Those that may meet what `frame` holds: a ray's place among them all, its way in that frame, and
    /// how far it goes, m.
    fn rays_to(&self, frame: Frame) -> impl Iterator<Item = (usize, Vec3, f32)> {
        let blast = fracture::blast_directions();
        let blasts = (blast.iter().enumerate()).map(|(k, &(way, _))| (k, way));
        let pieces = (self.casing.iter().enumerate())
            .map(move |(k, piece)| (blast.len() + k, Vec3::from(piece.direction)));
        let within = move |reach: f32| frame.may_hold(self.at, reach).then_some(reach);
        let blasts = (within(self.blast.reach()).into_iter())
            .flat_map(move |reach| blasts.clone().map(move |(k, way)| (k, way, reach)));
        let pieces = (within(FIELD_REACH).into_iter())
            .flat_map(move |reach| pieces.clone().map(move |(k, way)| (k, way, reach)));
        (blasts.chain(pieces))
            .filter(move |&(_, way, _)| frame.may_meet(self.at, way))
            .map(move |(k, way, reach)| (k, frame.turn(way), reach))
    }
}

/// One direction of a burst's casing: its share of the casing's driven energy, J, and its ejection
/// momentum, N·s.
#[derive(Debug)]
struct Fragment {
    direction: Dir3,
    energy: f32,
    momentum: f32,
}

impl Fragment {
    /// Normalize the recorded angular profile to the casing's one kinetic budget. DERIVED:
    /// `p = 2E / v_s`, so the summed scalar ejection momentum is `M v_s`, and none of this
    /// chemical energy returns to the airblast. The existing ring is the angular sampling
    /// approximation; carried flight energy is not part of the ejection budget.
    fn casing(field: &BurstField, burst: &crate::ballistics::burst::Burst) -> Vec<Self> {
        let total: f64 = field.rays.iter().map(|ray| f64::from(ray.strength)).sum();
        assert!(
            total.is_finite() && total > 0.0,
            "a recorded burst field has a positive finite angular profile"
        );
        (field.rays.iter())
            // A zero-profile angular stratum emits nothing.
            .filter(|ray| ray.strength > 0.0)
            .map(|ray| {
                let energy = (f64::from(burst.energy) * f64::from(ray.strength) / total) as f32;
                Self {
                    direction: ray.direction,
                    energy,
                    momentum: (2.0 * f64::from(energy) / f64::from(burst.sideways_speed)) as f32,
                }
            })
            .collect()
    }
}

/// The deposits the march and the contact law raised this tick.
#[derive(Resource, Default)]
struct Queue(Vec<RawDeposit>);

/// The colliders a contact point can lie on: a construction's element or chunk, under its root.
type Colliders<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Element>,
        Option<&'static ChunkCollider>,
        &'static ChildOf,
    ),
    Or<(With<Element>, With<ChunkCollider>)>,
>;

mod asking;
pub(crate) mod bounded;
mod cutting;
pub(crate) mod felling;

/// A rigid velocity field: `velocity + spin × (x − centre)`, in the frame its user names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReleasedMotion {
    pub(crate) velocity: Vec3,
    pub(crate) spin: Vec3,
    pub(crate) centre: Vec3,
}

/// AUTHORITY: a charge set off at `at` (world), its blast fed to the blast field at the next
/// deposits, as a burst's is.
#[derive(Event, Debug, Clone, Copy)]
pub(crate) struct Charge {
    pub(crate) at: Vec3,
    pub(crate) blast: Blast,
}

fn set_off(charge: On<Charge>, mut queue: ResMut<Queue>, stages: Option<Res<Stages>>) {
    let _intake = Stages::start(stages.as_deref(), Stage::Intake);
    queue.0.push(RawDeposit {
        burst: Some(Detonation {
            at: charge.at,
            blast: charge.blast,
            casing: Vec::new(),
        }),
        ..default()
    });
}

/// The authority's read of one march step ([`ShellMarched`]): its crossings' lines, its new
/// cones' rays and its burst, queued for [`apply_deposits`]. Runs
/// at the command flush after the authority's march, before a spent shell's despawn.
/// Replica walls change only from the authority's record.
fn read_shell(
    marched: On<ShellMarched>,
    replica: Option<Res<ClientReplica>>,
    shells: Query<(&PenetrationMarks, Option<&SpallMarks>)>,
    mut queue: ResMut<Queue>,
    stages: Option<Res<Stages>>,
) {
    let _intake = Stages::start(stages.as_deref(), Stage::Intake);
    if replica.is_some() {
        return;
    }
    let (marks, spall) = shells.get(marched.shell).expect(
        "ShellMarched is observed before its shell despawns, with its penetration marks intact",
    );
    let mut deposit = RawDeposit::default();
    let marks = marks
        .log
        .get(marched.marks_from..)
        .expect("ShellMarched's mark cursor is its log's length before the step; logs only grow");
    // The game's damage model: a burst or cone the march marks inside a tank's box loads no
    // construction (design doc §5, "Containment", `.agents/docs/design/armor-penetration-and-damage.md`).
    for mark in marks {
        if let ArmourMark::Burst {
            field_origin,
            inside,
            ..
        } = mark
            && let Some(burst) = marched.burst
        {
            deposit.burst = inside.is_none().then(|| Detonation {
                at: *field_origin,
                blast: Blast::of(burst.blast, burst.charge_radius, burst.products_momentum()),
                // A source carrying no field energy emits no recorded field.
                casing: (spall.and_then(|spall| spall.burst.as_ref()))
                    .map_or_else(Vec::new, |field| Fragment::casing(field, &burst)),
            });
        }
    }
    // The game's damage model exposes only lines whose path moments fell in this tick. A
    // crossing mark is immutable metadata and can exist before any of its doses arrive.
    deposit.crossings.extend_from_slice(&marched.lines);
    if let Some(spall) = spall {
        let cones = spall.cones.get(marched.cones_from..).expect(
            "ShellMarched's cone cursor is its cone list's length before the step; lists only grow",
        );
        for cone in cones.iter().filter(|cone| cone.inside.is_none()) {
            let share = cone.ray_share();
            deposit.rays.extend(cone.rays.iter().map(|ray| RayDeposit {
                end: ray.end,
                direction: ray.direction,
                energy: ray.strength * share,
            }));
        }
    }
    if !deposit.crossings.is_empty() || !deposit.rays.is_empty() || deposit.burst.is_some() {
        queue.0.push(deposit);
    }
}

/// A construction's pose: world from its frame (the root's translation and rotation; the root is at
/// authored size), and a ball in world that holds
/// its elements' bounds with room to spare ([`Frame::may_meet`]).
#[derive(Clone, Copy)]
struct Frame {
    translation: Vec3,
    rotation: Quat,
    /// The ball's centre and radius, m, in f64.
    centre: DVec3,
    radius: f64,
}

impl Frame {
    fn new(transform: &Transform, (lo, hi): (Vec3, Vec3)) -> Self {
        let middle = (lo + hi) / 2.0;
        let centre = transform.translation + transform.rotation * middle;
        // Resolution: the bounds' half-diagonal, grown 5 % and half a metre, exceeds rounding in every
        // test the deposits run in the construction frame (DERIVED: f32 rounding, ~1e-4 m at a
        // kilometre).
        let radius = f64::from((hi - lo).length() / 2.0) * 1.05 + 0.5;
        Self {
            translation: transform.translation,
            rotation: transform.rotation,
            centre: centre.as_dvec3(),
            radius,
        }
    }

    fn of(breakage: &Breakage, pose: (&Position, &Rotation)) -> Self {
        Self::new(&breakage.physics_frame(pose), breakage.kind.bounds())
    }

    /// Whether the ray from `origin` along `dir` (world) can meet the construction's bounds: false only
    /// when it passes clear of the ball, which holds the bounds with room to spare, so every ray
    /// the bounds' own test ([`Block::span`] in the construction frame) accepts is kept.
    fn may_meet(&self, origin: Vec3, dir: Vec3) -> bool {
        let to = self.centre - origin.as_dvec3();
        let far = to.length_squared() - self.radius * self.radius;
        if far <= 0.0 {
            return true;
        }
        let along = to.dot(dir.as_dvec3().normalize_or_zero());
        along > 0.0 && far <= along * along
    }

    /// Whether the world point `at` can lie within the construction's bounds grown by `slack` m.
    fn may_hold(&self, at: Vec3, slack: f32) -> bool {
        let reach = self.radius + f64::from(slack);
        self.centre.distance_squared(at.as_dvec3()) <= reach * reach
    }

    /// A world point in the asset's own frame, at authored size.
    fn local(&self, p: Vec3) -> Vec3 {
        self.rotation.inverse() * (p - self.translation)
    }

    /// A world direction in the construction frame.
    fn turn(&self, d: Vec3) -> Vec3 {
        self.rotation.inverse() * d
    }
}

/// A construction's matter as a field's rays meet it, in the asset frame: its standing chunks less
/// their holes, each hole's solid made once for all the rays.
struct Blockers<'a> {
    layout: &'a Layout,
    fate: &'a [Fate],
    /// Per law chunk.
    holes: Vec<Vec<Solid>>,
    /// Whether the body is the placed construction, which holds the unbreakable elements; a moving
    /// group ([`Piece`]) holds only its own chunks, and an unbreakable element stays with the placed
    /// construction.
    placed: bool,
}

/// Where a ray meets a construction's matter.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Met {
    /// The law chunk; `None` for an unbreakable element, which stops the ray with no deposit.
    chunk: Option<usize>,
    distance: f32,
    /// The matter's outward unit normal there.
    normal: Vec3,
}

impl<'a> Blockers<'a> {
    fn of(kind: &'a ConstructionKind, live: &'a Live, placed: bool) -> Self {
        let holes = (live.holes.iter().enumerate())
            .map(|(c, holes)| {
                let centroid = kind.baked_centroid(c);
                holes.iter().map(|hole| hole.solid(centroid)).collect()
            })
            .collect();
        Self {
            layout: &kind.layout,
            fate: &live.state.fate,
            holes,
            placed,
        }
    }

    /// The first matter on the ray from `origin` along unit `dir`.
    fn first(&self, origin: Vec3, dir: Vec3) -> Option<Met> {
        let layout = self.layout;
        (layout.element_blocks.iter().enumerate())
            .filter(|(_, block)| block.span(origin, dir).is_some())
            .filter_map(|(e, block)| match layout.elements[e] {
                None if !self.placed => None,
                None => (block.entry_face(origin, dir)).map(|(distance, normal)| Met {
                    chunk: None,
                    distance,
                    normal,
                }),
                Some(_) => (layout.chunks_of(e))
                    .filter(|&c| self.fate[c] == Fate::Standing)
                    .filter_map(|c| self.chunk(c, origin, dir))
                    .min_by(|a, b| a.distance.total_cmp(&b.distance)),
            })
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    fn chunk(&self, c: usize, origin: Vec3, dir: Vec3) -> Option<Met> {
        let (near, far, face) = self.layout.blocks[c].cut(origin, dir, 0.0)?;
        let holes = &self.holes[c];
        let (distance, normal) = if holes.is_empty() {
            (near, face)
        } else {
            let left = hole::left(holes, origin, dir, (f64::from(near), f64::from(far)));
            let enters = left.first()?.enters;
            (enters.at as f32, enters.rim.unwrap_or(face))
        };
        Some(Met {
            chunk: Some(c),
            distance,
            normal,
        })
    }
}

/// What a construction took of a tick's deposits, in its frame.
#[derive(Default)]
struct Taken {
    /// Whether a law outside this tick's changed its state ([`RawDeposit::changed`]).
    changed: bool,
    /// The rounds' ways and what they left at a face, in the order they were made: what cuts its holes.
    ways: Vec<cutting::Way>,
    pits: Vec<cutting::Pit>,
    /// Their loads, each with its share of the round's lost momentum ([`Load::line`]).
    line_loads: Vec<Load>,
    /// Every spall and casing ray's stop and every blast ray's.
    field: Vec<FieldStop>,
    blast: Vec<(usize, fracture::RayHit)>,
    /// Which of them each burst made.
    bursts: Vec<cutting::Burst>,
}

#[derive(bevy::ecs::system::SystemParam)]
struct DepositParam<'w, 's> {
    stages: Option<Res<'w, Stages>>,
    queue: ResMut<'w, Queue>,
    volumes: Colliders<'w, 's>,
    /// Every owner, with its body: a moving group's is read and pushed here.
    constructions: Query<
        'w,
        's,
        (
            Entity,
            (&'static Position, &'static Rotation),
            &'static mut Breakage,
            Option<&'static Piece>,
            Option<(Forces, &'static RigidBody)>,
        ),
    >,
    clock: Res<'w, ShotClock>,
    fixed: Res<'w, Time<Fixed>>,
    record: ResMut<'w, Record>,
    commands: Commands<'w, 's>,
    /// The moving bodies a blast's rays meet ([`moving_near`]) and push.
    spatial: SpatialQuery<'w, 's>,
    collider_of: Query<'w, 's, &'static ColliderOf>,
    children: Query<'w, 's, &'static Children>,
    chunk_entities: ChunkChildren<'w, 's>,
    aabbs: Query<'w, 's, &'static ColliderAabb>,
    /// Every body but the owners', which [`Self::constructions`] holds: a blast's rays push them
    /// ([`moving_near`]).
    bodies: Query<'w, 's, (Forces, &'static RigidBody), Without<Breakage>>,
}

/// The layers of the surfaces a blast's rays meet through avian: static surfaces
/// ([`Layer::Terrain`]) and a moving body's collision proxy. A tank's
/// armour and witness volumes ([`Layer`]) are its ballistics, not its surface.
const SURFACES: [Layer; 4] = [
    Layer::Terrain,
    Layer::Vehicle,
    Layer::Debris,
    Layer::TrackSide,
];

/// The colliders of every dynamic body whose bounds meet the cube of half-side `reach` m about
/// `origin`, ascending: the loose bodies a blast's rays push. Every other collider a ray meets on
/// [`SURFACES`] stops it with nothing, but a construction's, which its own walk reads.
fn moving_near(p: &DepositParam, origin: Vec3, reach: f32) -> Vec<Entity> {
    let mut near = Vec::new();
    p.spatial.aabb_intersections_with_aabb_callback(
        ColliderAabb::new(origin, Vec3::splat(reach)),
        |collider| {
            if p.collider_of.get(collider).is_ok_and(|of| {
                p.bodies
                    .get(of.body)
                    .is_ok_and(|(_, body)| body.is_dynamic())
            }) {
                near.push(collider);
            }
            true
        },
    );
    near.sort_unstable();
    near
}

/// A moving group's spin in its construction frame, rad/s. The laws run at it and the scan in
/// [`apply_deposits`] compares it with the spin they last ran at, so both read it here, bit-equal.
fn group_spin(body: Option<&(impl ReadRigidBodyForces, &RigidBody)>, rotation: &Rotation) -> Vec3 {
    let (body, _) = body.expect("a moving chunk group is a physics body");
    rotation.0.inverse() * body.angular_velocity()
}

/// The field loads whose blow moves a moving group's body once the laws have run on `state`: a
/// field's blow on a chunk it turned to dust went into crushing it and moves nothing.
fn field_blows<'a>(loads: &'a [Load], state: &'a State) -> impl Iterator<Item = &'a Load> {
    loads.iter().filter(|load| {
        matches!(load.origin, Origin::Field)
            && load.blow != Vec3::ZERO
            && state.fate[load.chunk] != Fate::Dust
    })
}

/// The chunk of `element` whose hull lies nearest `at`; `None` for an element that never breaks.
pub(crate) fn nearest_chunk(layout: &Layout, element: usize, at: Vec3) -> Option<usize> {
    layout.chunks_of(element).min_by(|&a, &b| {
        layout.blocks[a]
            .outside(at)
            .total_cmp(&layout.blocks[b].outside(at))
    })
}

/// The game's damage-model intake resolves source ownership before dispatch. Each owner
/// evaluates its crossings in source order; line/impulse effects assemble in entity order.
struct LineInput<'a> {
    line: &'a DeliveredLine,
    element: Option<Element>,
    chunk: Option<ChunkCollider>,
}

fn take_lines(
    pool: &TaskPool,
    p: &DepositParam,
    deposit: &RawDeposit,
    taken: &mut BTreeMap<Entity, Taken>,
) {
    let mut owners = BTreeMap::<Entity, Vec<LineInput<'_>>>::new();
    for line in &deposit.crossings {
        let Ok((element, chunk, parent)) = p.volumes.get(line.crossing.volume) else {
            continue; // A nonconstruction volume belongs to another law.
        };
        owners.entry(parent.parent()).or_default().push(LineInput {
            line,
            element: element.copied(),
            chunk: chunk.copied(),
        });
    }
    let mut evaluated = pool.scope(|scope| {
        for (root, lines) in owners {
            let (_, pose, breakage, ..) = p
                .constructions
                .get(root)
                .expect("every construction collider belongs to its live owner");
            let layout = &breakage.kind.layout;
            let frame = Frame::of(breakage, pose);
            scope.spawn(async move { (root, take_owner_lines(layout, frame, &lines)) });
        }
    });
    evaluated.sort_unstable_by_key(|(root, _)| *root);
    for (root, mut result) in evaluated {
        if result.line_loads.is_empty() {
            continue; // These crossings belong only to unbreakable elements, with no law input.
        }
        let into = taken.entry(root).or_default();
        into.ways.append(&mut result.ways);
        into.pits.append(&mut result.pits);
        into.line_loads.append(&mut result.line_loads);
    }
}

/// Geometry and work/momentum partition for one owner's resolved crossings, before shared effects.
fn take_owner_lines(layout: &Layout, frame: Frame, lines: &[LineInput<'_>]) -> Taken {
    let mut output = Taken::default();
    for source in lines {
        let line = source.line;
        let crate::ballistics::VolumeCrossing {
            entry, end, energy, ..
        } = line.crossing;
        let entrance_energy = line.entrance_energy;
        let impulse = line.momentum;
        let entrance_impulse = line.entrance_momentum;
        let (a, b) = (frame.local(entry), frame.local(end));
        let length = a.distance(b);
        let dir = (b - a).normalize_or_zero();
        let shares: Vec<(usize, f32, f32, f32)> = match (source.element, source.chunk) {
            (_, Some(ChunkCollider(c))) => vec![(usize::from(c), 0.0, length, length)],
            (Some(Element(e)), None) => {
                let chunks: Vec<_> = layout.chunks_of(usize::from(e)).collect();
                if chunks.is_empty() {
                    continue; // An element that never breaks has no chunk to wear.
                }
                let mut crossed = BTreeMap::<usize, (f32, f32, f32)>::new();
                for &(from, to) in &line.contacts {
                    let (from, to) = (frame.local(from), frame.local(to));
                    // World f32 rounding can close a resolved chord to a point.
                    let Some(ray) = (to - from).try_normalize() else {
                        continue;
                    };
                    for &c in &chunks {
                        let Some((t0, t1)) = layout.blocks[c].span(from, ray) else {
                            continue; // This sample missed the chunk.
                        };
                        let (t0, t1) = (t0.max(0.0), t1.min(from.distance(to)));
                        if t1 <= t0 {
                            continue; // The sample met this chunk outside its exposed chord.
                        }
                        let (start, end) = (
                            (from + ray * t0 - a).dot(dir),
                            (from + ray * t1 - a).dot(dir),
                        );
                        let span = crossed.entry(c).or_insert((start, end, 0.0));
                        span.0 = span.0.min(start);
                        span.1 = span.1.max(end);
                        span.2 += t1 - t0;
                    }
                }
                if crossed.is_empty() {
                    // A skid's line has no chord, and rounding can close a short one or carry it
                    // off every hull: the chunk at the line's own point takes it whole.
                    let owner = nearest_chunk(layout, usize::from(e), a)
                        .expect("this element's chunks were found above");
                    crossed.insert(owner, (0.0, length, length));
                }
                crossed
                    .into_iter()
                    .map(|(c, (a, b, weight))| (c, a, b, weight))
                    .collect()
            }
            (None, None) => unreachable!("Colliders admits elements and chunks only"),
        };
        let &(first, _, _, _) = shares
            .iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("a breakable element or chunk owns the resolved contact");
        let chord: f32 = shares.iter().map(|(_, _, _, weight)| weight).sum();
        let turned = frame.turn(impulse - entrance_impulse);
        let (work, matter) = (energy - entrance_energy, line.crossing.chord);
        let bores = matter > 0.0 && length > 0.0;
        if work > 0.0 && bores {
            let inside = a + dir * cutting::BEHIND_M;
            let outside = |c: usize| layout.blocks[c].outside(inside);
            let &(chunk, ..) = (shares.iter())
                .min_by(|a, b| outside(a.0).total_cmp(&outside(b.0)))
                .expect("a breakable element or chunk owns the resolved contact");
            output.ways.push(cutting::Way {
                chunk,
                from: a,
                to: b,
                chord: matter,
                energy: work,
                push: turned.dot(dir),
            });
        }
        if entrance_energy > 0.0 {
            output.pits.push(cutting::Pit {
                chunk: first,
                at: a,
                energy: entrance_energy,
                blow: frame.turn(entrance_impulse),
            });
        }
        for (c, t0, t1, weight) in shares {
            // Rounding can close a single owner's line; it still takes the line whole.
            let share = if chord > 0.0 { weight / chord } else { 1.0 };
            let entry_energy = if c == first { entrance_energy } else { 0.0 };
            let entry_blow = if c == first {
                frame.turn(entrance_impulse)
            } else {
                Vec3::ZERO
            };
            let (from, to) = ((a + dir * t0), (a + dir * t1));
            let part = DeliveredLine {
                contacts: line.contacts.clone(),
                crossing: crate::ballistics::VolumeCrossing {
                    entry: from,
                    end: to,
                    energy: (energy - entrance_energy) * share + entry_energy,
                    ..line.crossing
                },
                momentum: turned * share + entry_blow,
                entrance_energy: entry_energy,
                entrance_momentum: entry_blow,
            };
            // Work with no way to bore crushes the matter it is spent on, as a fragment's does.
            let crushed = if bores {
                0.0
            } else {
                work.max(0.0) * share / layout.materials[c].crush
            };
            output
                .line_loads
                .extend(resolved_line_loads(c, &part, crushed));
        }
    }
    output
}

/// The game's damage-model construction loads: entrance work and momentum stay at entry;
/// the remaining work and momentum follow the chord. A line with no length, whose work is spent at
/// one point, crushes `crushed` m³ there.
fn resolved_line_loads(
    chunk: usize,
    line: &DeliveredLine,
    crushed: f32,
) -> impl Iterator<Item = Load> {
    let crossing = line.crossing;
    let entrance = (line.entrance_energy, line.entrance_momentum);
    let along = (crossing.energy - entrance.0, line.momentum - entrance.1);
    Load::line(
        chunk,
        crossing.entry,
        crossing.entry,
        entrance.0,
        entrance.1,
    )
    .chain(
        Load::line(chunk, crossing.entry, crossing.end, along.0, along.1)
            .map(move |load| Load { crushed, ..load }),
    )
}

/// Effects evaluated from one owner's state; shared bodies and the record change only at commit.
struct OwnerEffects {
    root: Entity,
    construction: u16,
    /// A moving group's surviving field blows ([`field_blows`]): world impulse, world point.
    fields: Vec<(Vec3, Vec3)>,
    events: Vec<Event>,
    split: Option<PendingSplit>,
    departures: Vec<PreparedDeparture>,
    solves: usize,
    /// Whether its joints are to be asked about now ([`Asking::due`]).
    asks: bool,
}

/// Immutable inputs for one owner's law run; shared-body effects are staged in `OwnerEffects`.
struct OwnerInputs<'a> {
    pool: &'a TaskPool,
    reusable: &'a ReusableColliders,
    taken: &'a Taken,
    /// The owner's spin in its construction frame, rad/s ([`group_spin`]); placed matter is at rest.
    spin: Vec3,
    tick: u32,
    step: f32,
}

fn evaluate_owner(
    root: Entity,
    breakage: &mut Breakage,
    moving: Option<&[u16]>,
    construction_pose: Transform,
    inputs: OwnerInputs,
) -> OwnerEffects {
    let OwnerInputs {
        pool,
        reusable,
        taken,
        spin,
        tick,
        step,
    } = inputs;
    let kind = breakage.kind.clone();
    let construction = breakage.construction;
    let Breakage { live, hold, .. } = breakage;
    let mut loads: Vec<Load> = (taken.line_loads.iter().copied())
        .chain(Load::field(&taken.field, |c| {
            kind.layout.materials[c].crush
        }))
        .collect();
    let mut blast = taken.blast.clone();
    let beds = match hold {
        Hold::Placed(placed) => Some(&*placed.beds),
        Hold::Moving(_) => None,
    };
    let cuts = cutting::cut(&kind, live, beds, taken, &mut loads, &mut blast);
    loads.extend(Load::blast(&blast));
    let element_of = &kind.layout.element_of;
    let (changes, asks) = match hold {
        Hold::Placed(placed) => {
            let whose = (construction, &*kind, construction_pose.translation);
            let gone = placed.asking.ended(whose, tick);
            let judge = Judge::Answer {
                gone: gone.as_ref(),
                changed: taken.changed,
            };
            let changes = run_laws(element_of, live, judge, &loads, cuts);
            if changes.asks {
                placed.asking.change(tick);
            }
            (changes, placed.asking.due())
        }
        Hold::Moving(assessed) => {
            let judge = Judge::Springs {
                assessed,
                spin,
                step,
            };
            (run_laws(element_of, live, judge, &loads, cuts), false)
        }
    };
    if let Some(owned) = moving {
        let mut carried: Vec<usize> = (changes.groups.iter())
            .flat_map(|(group, _)| group.iter().copied())
            .collect();
        carried.sort_unstable();
        let left =
            (owned.iter().map(|&c| usize::from(c))).filter(|&c| live.state.fate[c] != Fate::Dust);
        assert!(
            carried.iter().copied().eq(left),
            "moving group {root:?} of construction {construction} owns {owned:?} and its groups \
             carry {carried:?} of what the tick's strikes left: a split moves matter and never \
             drops it, and the support check of a group that left loose (`Live::group`) puts each \
             standing chunk in one group"
        );
    }
    // A carrier which did not split releases no new fragment.
    let unchanged = moving.is_some_and(|owned| {
        changes.groups.len() == 1
            && (changes.groups[0].0.iter().copied()).eq(owned.iter().map(|&c| usize::from(c)))
    });
    // Moving matter already has a carrier; only surviving field loads push it.
    let fields = if moving.is_some() {
        let turn = construction_pose.rotation;
        field_blows(&loads, &live.state)
            .map(|load| {
                (
                    turn * load.blow,
                    construction_pose.translation + turn * load.at,
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut departures = Vec::new();
    let split = if moving.is_some() {
        let groups: Vec<_> = changes.groups.into_iter().map(|(group, _)| group).collect();
        if unchanged {
            for &c in &groups[0] {
                live.state.fate[c] = Fate::Standing;
            }
            None
        } else {
            let children: Vec<_> = groups
                .into_iter()
                .map(|group| {
                    let state = live.group(&group);
                    (group, state)
                })
                .collect();
            for (group, _) in &children {
                for &c in group {
                    live.state.fate[c] = Fate::Standing;
                }
            }
            Some(PendingSplit { children, tick })
        }
    } else {
        // Direct scoped submissions return in group order; all geometry is ready before commit.
        departures = pool.scope(|scope| {
            let kind = &kind;
            let live = &*live;
            for (group, loads) in changes.groups {
                scope.spawn(async move {
                    let launch = launch(kind, live, &group, &loads);
                    prepare_group(
                        Departure {
                            kind: kind.clone(),
                            construction,
                            root: construction_pose,
                            live: live.group(&group),
                            group,
                            launch,
                            tick,
                        },
                        reusable,
                    )
                });
            }
        });
        None
    };
    OwnerEffects {
        root,
        construction,
        fields,
        events: changes.events,
        solves: changes.solves,
        asks,
        split,
        departures,
    }
}

/// AUTHORITY: run the tick's deposits through the laws (module doc), record every change and spawn
/// a body per loose group.
fn apply_deposits(mut p: DepositParam) {
    // The owners whose laws run without a deposit, read serially: a visit reads a placed owner's
    // asking, or a moving group's need, rotation and angular velocity from its row alone. Intake
    // pushes no owner ([`DepositParam::bodies`]), so the set holds through it.
    let mut taken: BTreeMap<Entity, Taken> = p
        .constructions
        .iter()
        .filter(
            |(_, (_, rotation), breakage, _, body)| match &breakage.hold {
                Hold::Placed(placed) => placed.asking.ready(),
                Hold::Moving(assessed) => {
                    assessed.needs_tick()
                        || assessed.spin_changed(group_spin(body.as_ref(), rotation))
                }
            },
        )
        .map(|(root, ..)| (root, Taken::default()))
        .collect();
    if p.queue.0.is_empty() && taken.is_empty() {
        return;
    } // No changed load, topology or moving-frame acceleration, and no answer.
    let tick = p.clock.0.raw();
    let step = p.fixed.timestep().as_secs_f32();
    for deposit in std::mem::take(&mut p.queue.0) {
        let mut intake = Stages::start(p.stages.as_deref(), Stage::Intake);
        take_lines(ComputeTaskPool::get(), &p, &deposit, &mut taken);
        // All deposits read the tick's intake geometry. Each owner keeps ray order;
        // nearest-stop reduction keeps source-entity order, independent of worker completion.
        if !deposit.rays.is_empty() || deposit.burst.is_some() {
            let mut geometry = bevy::utils::Parallel::<Vec<OwnerGeometry>>::default();
            let stages = p.stages.as_deref();
            p.constructions
                .par_iter()
                .for_each(|(root, pose, breakage, piece, _)| {
                    let result = owner_geometry(
                        root,
                        Frame::of(breakage, pose),
                        breakage,
                        piece.is_none(),
                        &deposit,
                        stages,
                    );
                    geometry.scope(|results| results.push(result));
                });
            let rays = deposit.burst.as_ref().map_or(0, Detonation::rays);
            let (fields, stops) = reduce_geometry(geometry.drain().collect(), rays);
            for (root, stops) in fields {
                taken.entry(root).or_default().field.extend(stops);
            }
            if let Some(burst) = &deposit.burst {
                // Leaf brackets never overlap: the burst's casts leave the intake interval.
                drop(intake.take());
                let struck = {
                    let _blast = Stages::start(p.stages.as_deref(), Stage::Blast);
                    cast_burst(&mut p, stops, burst)
                };
                intake = Stages::start(p.stages.as_deref(), Stage::Intake);
                for (root, hits) in struck {
                    let (_, pose, breakage, ..) = (p.constructions.get(root))
                        .expect("a burst's stops lie on its live owners");
                    let into = taken.entry(root).or_default();
                    let (field, blast) = (into.field.len(), into.blast.len());
                    into.field.extend(hits.casing);
                    into.blast.extend(hits.blast);
                    into.bursts.push(cutting::Burst {
                        at: Frame::of(breakage, pose).local(burst.at),
                        field: field..into.field.len(),
                        blast: blast..into.blast.len(),
                    });
                }
            }
        }
        for root in deposit.changed {
            taken.entry(root).or_default().changed = true;
        }
        drop(intake);
    }
    if taken.is_empty() {
        return;
    } // No deposit reached an owner, and none was due.
    {
        let _structure = Stages::start(p.stages.as_deref(), Stage::Structure);
        let mut departures = Vec::new();
        {
            let batch = taken;
            let mut effects = bevy::utils::Parallel::<Vec<OwnerEffects>>::default();
            let children = &p.children;
            let chunk_entities = &p.chunk_entities;
            let stages = p.stages.as_deref();
            // One owner per task: an owner's laws scale with the chunks its loads reach, from one
            // to hundreds, so contiguous batches of owners cannot balance them.
            p.constructions
                .par_iter_many_unique_mut(batch.keys())
                .batching_strategy(bevy::ecs::batching::BatchingStrategy::fixed(1))
                .for_each(|candidate| {
                    let (root, transform, mut breakage, piece, body) = candidate.expect(
                        "a root is queued as changed for LawSet in the same tick, before retirement",
                    );
                    let taken = &batch[&root];
                    let construction = breakage.physics_frame(transform);
                    let spin = match piece {
                        Some(_) => group_spin(body.as_ref(), transform.1),
                        None => Vec3::ZERO,
                    };
                    let reusable = match piece {
                        // Moving owners transfer their colliders in split_groups; their laws
                        // prepare no departure that would read these.
                        Some(_) => ReusableColliders::Standing(BTreeMap::new()),
                        // A construction without children has no chunk collider to rehome.
                        None => reusable_colliders(children.get(root).ok(), chunk_entities),
                    };
                    let effect = fracture::parts::record_factors(stages, || {
                        evaluate_owner(
                            root,
                            breakage.bypass_change_detection(),
                            piece.map(|piece| piece.chunks.as_slice()),
                            construction,
                            OwnerInputs {
                                pool: ComputeTaskPool::get(),
                                reusable: &reusable,
                                taken,
                                spin,
                                tick,
                                step,
                            },
                        )
                    });
                    if let Some(stages) = stages {
                        stages.add(Work::AssessedOwners, 1);
                        stages.add(Work::StructureSolveColumns, effect.solves as u64);
                    }
                    count_prepared(stages, &effect.departures);
                    // Only recorded changes require a collider refit.
                    if !effect.events.is_empty() {
                        breakage.set_changed();
                    }
                    effects.scope(|effects| effects.push(effect));
                });
            let mut effects: Vec<_> = effects.drain().collect();
            assert_eq!(
                effects.len(),
                batch.len(),
                "every deposit owner has complete construction state and a physics pose"
            );
            effects.sort_unstable_by_key(|effect| effect.root);
            for effect in effects.iter().filter(|effect| effect.asks) {
                let (_, _, mut breakage, ..) = (p.constructions.get_mut(effect.root))
                    .expect("an owner whose laws ran this tick is still live");
                breakage.bypass_change_detection().ask();
            }
            // Records, source impulses and carrier creation keep source-entity order,
            // independent of worker completion. Every owner commits once after tick intake.
            for effect in effects {
                if !effect.fields.is_empty() {
                    let (.., body) = p
                        .constructions
                        .get_mut(effect.root)
                        .expect("an owner whose laws ran this tick is still live");
                    let (mut body, _) = body.expect("a moving chunk group is a physics body");
                    for (impulse, at) in effect.fields {
                        body.apply_linear_impulse_at_point(impulse, at);
                    }
                }
                p.record
                    .entries
                    .extend(effect.events.into_iter().map(|event| Entry {
                        construction: effect.construction,
                        event,
                        tick,
                    }));
                if let Some(split) = effect.split {
                    p.commands.entity(effect.root).insert(split);
                }
                stage_rehomes(&mut p.commands, effect.root, &effect.departures);
                departures.extend(effect.departures);
            }
        }
        for departure in departures {
            spawn_prepared(&mut p.commands, departure);
        }
    }
}

/// Where a field's ray stops: its chunk, where, the energy it brings, J, and its blow, N·s.
type FieldStop = (usize, Vec3, f32, Vec3);

/// The matter a burst's ray meets first.
struct BurstStop {
    distance: f32,
    /// Unbreakable elements shade the ray but receive no game-state load.
    surface: Option<fracture::BlastSurface<Stop>>,
}

/// What a burst brought one construction.
#[derive(Default)]
struct Struck {
    casing: Vec<FieldStop>,
    blast: Vec<(usize, fracture::RayHit)>,
}

struct OwnerGeometry {
    root: Entity,
    field: Vec<FieldStop>,
    /// By the ray's place among the burst's ([`Detonation::rays_to`]).
    burst: Vec<(usize, BurstStop)>,
}

fn owner_geometry(
    root: Entity,
    frame: Frame,
    breakage: &Breakage,
    placed: bool,
    deposit: &RawDeposit,
    stages: Option<&Stages>,
) -> OwnerGeometry {
    let mut spall = (deposit.rays.iter())
        .filter(|ray| ray.energy > 0.0 && frame.may_hold(ray.end, STOP_TOLERANCE_M))
        .map(|ray| (ray, frame.local(ray.end)))
        .peekable();
    let mut burst = (deposit.burst.iter())
        .flat_map(|burst| {
            let from = frame.local(burst.at);
            (burst.rays_to(frame)).map(move |(ray, way, reach)| (ray, from, way, reach))
        })
        .peekable();
    if spall.peek().is_none() && burst.peek().is_none() {
        // So lie most of a map's constructions, and a bounding block costs a hull.
        return OwnerGeometry {
            root,
            field: Vec::new(),
            burst: Vec::new(),
        };
    }
    let kind = &breakage.kind;
    let (lo, hi) = kind.bounds();
    let bounds = Block::cuboid(lo, hi);
    let spall: Vec<(&RayDeposit, Vec3)> = spall
        .filter(|(_, end)| bounds.outside(*end) <= STOP_TOLERANCE_M)
        .collect();
    let burst: Vec<(usize, Vec3, Vec3, f32)> = burst
        .filter(|&(_, from, way, _)| bounds.span(from, way).is_some())
        .collect();
    if let Some(stages) = stages {
        stages.add(Work::BlastOwnerRays, burst.len() as u64);
        if !placed {
            stages.add(Work::BlastPieceRays, burst.len() as u64);
        }
    }
    let (mut field, mut stops) = (Vec::new(), Vec::new());
    if !spall.is_empty() || !burst.is_empty() {
        let matter = Blockers::of(kind, &breakage.live, placed);
        for (ray, end) in spall {
            let way = frame.turn(ray.direction.into());
            let back = 2.0 * STOP_TOLERANCE_M;
            if let Some(Met {
                chunk: Some(c),
                distance,
                ..
            }) = matter.first(end - way * back, way)
                && (distance - back).abs() <= STOP_TOLERANCE_M
            {
                field.push((c, end, ray.energy, Vec3::ZERO));
            }
        }
        let mut faces = BTreeMap::new();
        for (ray, from, way, reach) in burst {
            let Some(Met {
                chunk,
                distance,
                normal,
            }) = (matter.first(from, way)).filter(|met| met.distance <= reach)
            else {
                continue; // It flies past.
            };
            let surface = chunk.map(|c| {
                let areas = (faces.entry(c)).or_insert_with(|| kind.layout.blocks[c].face_areas());
                fracture::BlastSurface {
                    target: Stop::Chunk(root, c),
                    at: from + way * distance,
                    normal,
                    direction: way,
                    distance,
                    silhouette: fracture::silhouette(areas, way),
                    material: Some(kind.layout.materials[c]),
                }
            });
            stops.push((ray, BurstStop { distance, surface }));
        }
    }
    OwnerGeometry {
        root,
        field,
        burst: stops,
    }
}

/// Every owner's spall stops, and where each of a burst's `rays` stops first. Strict distance comparison
/// retains the first source entity on a tie, matching deposit order.
fn reduce_geometry(
    mut owners: Vec<OwnerGeometry>,
    rays: usize,
) -> (Vec<(Entity, Vec<FieldStop>)>, Vec<Option<BurstStop>>) {
    owners.sort_unstable_by_key(|owner| owner.root);
    let mut stops: Vec<Option<BurstStop>> = std::iter::repeat_with(|| None).take(rays).collect();
    let mut fields = Vec::new();
    for owner in owners {
        if !owner.field.is_empty() {
            fields.push((owner.root, owner.field));
        }
        for (ray, candidate) in owner.burst {
            let nearest = &mut stops[ray];
            if nearest
                .as_ref()
                .is_none_or(|stop| candidate.distance < stop.distance)
            {
                *nearest = Some(candidate);
            }
        }
    }
    (fields, stops)
}

/// Each chunk and body collider takes the share of its rays' cones its silhouette intercepts
/// ([`fracture::intercepted`]): a chunk's from its faces, a collider's from its bounds, the
/// silhouette of the box that holds it. A collider holding the burst shades nothing and takes
/// nothing. Its casing stops on whatever it meets and loads the constructions alone: a tank takes it
/// in the march. A burst inside a tank's box is never cast ([`read_shell`]). Returns what each owner
/// took.
fn cast_burst(
    p: &mut DepositParam,
    stops: Vec<Option<BurstStop>>,
    burst: &Detonation,
) -> BTreeMap<Entity, Struck> {
    let (origin, blast) = (burst.at, burst.blast);
    let near = moving_near(p, origin, blast.reach());
    let surfaces = SpatialQueryFilter::from_mask(SURFACES);
    let inside = p.spatial.point_intersections(origin, &surfaces);
    let surfaces = surfaces.with_excluded_entities(inside);
    // A construction's colliders are its walk's ([`Blockers`]); every other surface stops a ray.
    let meets = |collider: Entity| {
        near.binary_search(&collider).is_ok()
            || !p
                .collider_of
                .get(collider)
                .is_ok_and(|of| p.constructions.contains(of.body))
    };
    let before = |way: Dir3, far: f32| {
        let (spatial, surfaces) = (&p.spatial, &surfaces);
        spatial.cast_ray_predicate(origin, way, far, true, surfaces, &meets)
    };
    let mut stops = stops.into_iter();
    let mut casts = 0;
    let hits = fracture::trace_blast(blast, fracture::blast_directions(), |dir| {
        let stop = stops
            .next()
            .expect("geometry supplies one stop per declared blast ray");
        casts += 1;
        let way = Dir3::new(dir).expect("the blast field's directions are unit");
        let far = (stop.as_ref()).map_or(blast.reach(), |stop| stop.distance);
        if let Some(hit) = before(way, far) {
            let aabb = p
                .aabbs
                .get(hit.entity)
                .expect("a world-ray target has collider bounds");
            let size = aabb.max - aabb.min;
            let shown = dir.x.abs() * size.y * size.z
                + dir.y.abs() * size.x * size.z
                + dir.z.abs() * size.x * size.y;
            if near.binary_search(&hit.entity).is_err() {
                return None; // Static surfaces shade the ray; constructions use their chunk walk.
            }
            return Some(fracture::BlastSurface {
                target: Stop::Body(hit.entity),
                at: origin + dir * hit.distance,
                normal: hit.normal,
                direction: dir,
                distance: hit.distance,
                silhouette: shown,
                material: None,
            });
        }
        stop?.surface
    });
    let mut owners = BTreeMap::<Entity, Struck>::new();
    for (piece, stop) in burst.casing.iter().zip(stops) {
        let Some(surface) = stop.and_then(|stop| stop.surface) else {
            continue; // It flies past every breakable matter.
        };
        casts += 1;
        if before(piece.direction, surface.distance).is_some() {
            continue;
        }
        let Stop::Chunk(root, c) = surface.target else {
            unreachable!("geometry walks constructions alone");
        };
        let blow = surface.direction * piece.momentum;
        (owners.entry(root).or_default().casing).push((c, surface.at, piece.energy, blow));
    }
    if let Some(stages) = p.stages.as_deref() {
        stages.add(Work::BlastCasts, casts);
    }
    for (target, hit) in hits {
        match target {
            Stop::Chunk(root, c) => owners.entry(root).or_default().blast.push((c, hit)),
            Stop::Body(collider) => {
                let of = p
                    .collider_of
                    .get(collider)
                    .expect("a collider in reach has a body");
                let (mut forces, _) = p
                    .bodies
                    .get_mut(of.body)
                    .expect("a body in reach is dynamic");
                forces.apply_linear_impulse_at_point(hit.impulse, hit.at);
            }
        }
    }
    owners
}

/// What a burst's ray stopped on ([`cast_burst`]): a construction's law chunk, or a moving body's
/// collider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stop {
    Chunk(Entity, usize),
    Body(Entity),
}

/// One owner's recorded causes and released groups in this tick.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Changes {
    pub(crate) events: Vec<Event>,
    pub(crate) groups: Vec<(ChunkGroup, Vec<Load>)>,
    /// Whether a placed owner's state changed otherwise than by an answer, so that it is asked again.
    pub(crate) asks: bool,
    /// A moving group's failed joints, and its part solve's load columns; zero means the last field
    /// was reused.
    pub(crate) failures: Vec<fracture::Failure>,
    pub(crate) solves: usize,
}

/// What judges an owner's joints in a tick.
pub(crate) enum Judge<'a> {
    /// A placed owner's: what the answer that ended lets go, and whether its state changed outside
    /// this tick's laws.
    Answer {
        gone: Option<&'a fracture::carry::Gone>,
        changed: bool,
    },
    /// A moving group's: its spring field, at its spin (construction frame, rad/s) and over a step (s).
    Springs {
        assessed: &'a mut Assessed,
        spin: Vec3,
        step: f32,
    },
}

/// Parts the joints by which what still stands of `gone` leaves `live`: those that hold nothing any
/// more have parted. Returns them.
fn let_go(live: &mut Live, gone: &fracture::carry::Gone) -> Vec<usize> {
    let (structure, state) = (&live.structure, &mut live.state);
    let bears = |&&j: &&usize| !state.separated[j] && state.live(&structure.joints[j]);
    let parted: Vec<usize> = gone.joints.iter().filter(bears).copied().collect();
    for &j in &parted {
        state.cracked[j] = true;
        state.separated[j] = true;
    }
    parted
}

/// Apply one tick's loads, after the openings it cut (`cuts`, [`cutting::cut`]), then its judge's verdict
/// ([`Judge`]), and record what failed together. Connectivity follows topology changes.
pub(crate) fn run_laws(
    element_of: &[u16],
    live: &mut Live,
    judge: Judge,
    loads: &[Load],
    cuts: Cuts,
) -> Changes {
    let mut struck = fracture::strike(&live.structure, &mut live.state, loads);
    struck.worn.extend(cuts.worn);
    let left: BTreeMap<usize, Vec3> = cuts.dusted.into_iter().collect();
    struck.dusted.extend(left.keys());
    struck.worn.sort_unstable();
    struck.worn.dedup();
    struck.worn.retain(|&c| live.state.standing(c));
    struck.dusted.sort_unstable();
    let holes: Vec<(usize, Hole)> = (cuts.holes.into_iter())
        .filter(|&(c, _)| live.state.standing(c))
        .collect();
    let loads: Vec<Load> = loads
        .iter()
        .filter(|load| live.state.standing(load.chunk))
        .copied()
        .collect();
    let changed = !struck.dusted.is_empty() || !struck.cracked.is_empty();
    let (parted, groups, asks, failures, solves) = match judge {
        Judge::Answer {
            gone,
            changed: told,
        } => {
            let asks = changed || told;
            let parted = gone.map_or_else(Vec::new, |gone| let_go(live, gone));
            let groups = if asks || !parted.is_empty() {
                fracture::fall(&live.structure, &mut live.state)
            } else {
                Vec::new()
            };
            assert!(
                (gone.iter().flat_map(|gone| &gone.blocks)).all(|&c| !live.state.standing(c)),
                "every joint between a block an answer lets go and what stays passed motion, so the \
                 answer parts it: {gone:?}"
            );
            (parted, groups, asks, Vec::new(), 0)
        }
        Judge::Springs {
            assessed,
            spin,
            step,
        } => {
            let (failures, solves) = assessed.advance(
                &live.structure,
                &mut live.state,
                &loads,
                spin,
                step,
                changed,
            );
            let groups: Vec<_> = (assessed.support.iter())
                .filter(|group| live.state.standing(group[0]))
                .cloned()
                .collect();
            for &c in groups.iter().flatten() {
                live.state.fate[c] = Fate::Fallen;
            }
            let parted = failures.iter().map(|f| f.joint).collect();
            (parted, groups, false, failures, solves)
        }
    };
    let joints = &live.structure.joints;
    let cracked_sides = struck
        .cracked
        .iter()
        .chain(&parted)
        .flat_map(|&j| match joints[j].b {
            Side::Chunk(b) => vec![joints[j].a, b],
            Side::Ground => vec![joints[j].a],
        });
    let mut swaps: Vec<usize> = struck
        .worn
        .iter()
        .chain(&struck.dusted)
        .chain(groups.iter().flatten())
        .copied()
        .chain(holes.iter().map(|&(c, _)| c))
        .chain(cracked_sides)
        .map(|c| usize::from(element_of[c]))
        .filter(|&e| !live.swapped[e])
        .collect();
    swaps.sort_unstable();
    swaps.dedup();
    for &e in &swaps {
        live.swapped[e] = true;
    }
    // Only first wear disturbs an intact element. Later wear stays in the authority's pool;
    // dust, holes and cracks carry every further presentation change.
    let mut worn_elements = BTreeSet::new();
    let mut events: Vec<_> = struck
        .worn
        .iter()
        .copied()
        .filter(|&c| {
            swaps.binary_search(&usize::from(element_of[c])).is_ok()
                && worn_elements.insert(element_of[c])
        })
        .map(|c| Event::Wear(c as u16))
        .collect();
    events.extend(struck.dusted.iter().map(|c| {
        let velocity = left.get(c).copied().unwrap_or(Vec3::ZERO);
        // A speed past the `i16` range saturates.
        Event::Dust(*c as u16, velocity.round().to_array().map(|v| v as i16))
    }));
    events.extend(holes.iter().map(|&(c, hole)| Event::Hole(c as u16, hole)));
    events.extend(struck.cracked.iter().chain(&parted).map(|&j| {
        let wire = RecordJoint(live.structure.wire(j));
        if live.state.separated[j] {
            Event::Separate(wire)
        } else {
            Event::Crack(wire)
        }
    }));
    let groups = departure_loads(&live.structure, groups, &loads, &failures);
    Changes {
        events,
        groups,
        asks,
        failures,
        solves,
    }
}

/// Partition source loads once by departing ownership. One failed joint's work, where this tick's
/// impulses pay it ([`fracture::Failure::paid`]), is shared between its departing sides, or
/// assigned whole to its only departing side. No source is copied onto unrelated groups, and no
/// opening is charged twice.
fn departure_loads(
    structure: &Structure,
    groups: Vec<ChunkGroup>,
    loads: &[Load],
    failures: &[fracture::Failure],
) -> Vec<(ChunkGroup, Vec<Load>)> {
    let owner: HashMap<_, _> = groups
        .iter()
        .enumerate()
        .flat_map(|(g, chunks)| chunks.iter().map(move |&c| (c, g)))
        .collect();
    let mut sources = vec![Vec::new(); groups.len()];
    let mut work = vec![0.0; groups.len()];
    for &load in loads {
        if let Some(&g) = owner.get(&load.chunk) {
            sources[g].push(load);
        }
    }
    for failure in failures.iter().filter(|failure| failure.paid) {
        let joint = &structure.joints[failure.joint];
        let a = owner.get(&joint.a).copied();
        let b = match joint.b {
            Side::Chunk(b) => owner.get(&b).copied(),
            Side::Ground => None,
        };
        match (a, b) {
            (Some(a), Some(b)) if a != b => {
                work[a] += failure.work / 2.0;
                work[b] += failure.work / 2.0;
            }
            (Some(g), _) | (_, Some(g)) => work[g] += failure.work,
            (None, None) => {} // Both sides remain supported; no body is launched by this opening.
        }
    }
    groups
        .into_iter()
        .zip(sources)
        .zip(work)
        .map(|((group, sources), work)| {
            let loads = fracture::debit_work(structure, &group, work, sources);
            (group, loads)
        })
        .collect()
}

/// The collider of the authored hull `points`, `field` of `asset`: refused unless it is a body the
/// solver can weigh and turn at the density of the asset's `material`.
pub(super) fn solid_collider(
    asset: &ConstructionAsset,
    field: &str,
    points: &[Vec3],
    material: u8,
) -> Result<Collider, String> {
    use avian3d::dynamics::rigid_body::mass_properties::bevy_heavy::{
        AngularInertiaTensor, ComputeMassProperties3d,
    };
    let density = schema::substance_density(&asset.materials[usize::from(material)])? as f32;
    Collider::convex_hull(points)
        .filter(|collider| {
            let properties = collider.mass_properties(density);
            // bevy_heavy 0.6 (avian3d 0.8) returns zero for an underflowed inertia determinant.
            let inverse = properties.angular_inertia_tensor().inverse();
            properties.mass.is_finite()
                && properties.mass > 0.0
                && properties.mass.recip().is_finite()
                && properties.principal_angular_inertia.is_finite()
                && properties.principal_angular_inertia.min_element() > 0.0
                && properties.principal_angular_inertia.recip().is_finite()
                && properties.center_of_mass.is_finite()
                && properties.local_inertial_frame.is_finite()
                && properties.local_inertial_frame.is_normalized()
                && inverse.is_finite()
                && inverse != AngularInertiaTensor::ZERO
        })
        .ok_or_else(|| {
            format!(
                "construction {:?}: {field} cannot form a convex collider of finite positive mass and invertible inertia at its material density; its hull must be nondegenerate at representable authored dimensions",
                asset.id
            )
        })
}

/// A law chunk's authored hull as a collider about `origin` (construction
/// frame): its occupied volume, so its mass and inertia at its material's density are the
/// construction's. Admission certified the hull as a solid convex collider at authored dimensions
/// ([`Layout::checked_structure`]).
#[cfg(any(test, feature = "dev_ui"))]
pub(crate) fn chunk_collider(kind: &ConstructionKind, c: usize, origin: Vec3) -> Collider {
    Collider::convex_hull(
        &kind.layout.blocks[c]
            .points
            .iter()
            .map(|p| *p - origin)
            .collect::<Vec<_>>(),
    )
    .expect("a load-certified authored hull stays a solid convex hull")
}

/// Resolution: how far a freed chunk's contact face stands behind a face it shares with a
/// neighbour or the ground, m. A chunk freed in place touches those faces, and at zero separation
/// the solver's contact normal is rounding noise (Parry's GJK/EPA): MEASURED on the shipped house,
/// with no gap 3 of 11 sampled releases took kicks of up to 5.5 cm and 0.22 J/kg from nothing. At
/// this gap a chunk freed in place gains no more energy than gravity's work, at the origin and
/// 1 km out (`a_chunk_freed_in_place_takes_no_energy_from_its_neighbours`). Only contacts read
/// it ([`OccupiedCollider`]). Set back on both sides, a joint leaves 2 mm of void, which is all
/// the walk bridges in one run (`WalkLaws::weld_perp` and `weld_run_gap_budget`, 2 mm each). So
/// a round crossing two such joints would read two plates where the intact element reads one, and
/// an oblique round crosses two wherever its path through a wall runs farther along the wall than
/// a chunk is wide.
/// Avian's minimum speculative margin retains a resting pair; support after release still needs
/// the gravity cast to cross this gap: DERIVED 5.6 mm at 32 Hz with 6 substeps, against 1 mm.
/// Tick-rate or substep changes must recheck that reach.
pub(crate) const LOOSE_GAP_M: f32 = 1e-3;

/// Resolution: how far a contact hull's corner may pass one of its planes and still bound it, m:
/// the f64 rounding of a three-plane intersection at construction-frame coordinates, far below
/// [`fracture::ON_PLANE`].
const CORNER_TOLERANCE_M: f64 = 1e-6;

/// Which faces of `block` carry one of its `joints` (each with its index): where another body's
/// coplanar face can meet it, a neighbour's once the two ride different bodies, or the anchor
/// plane's. `Err` names a chunk-to-chunk joint on none of the faces: freed, its chunk would meet
/// that neighbour with no contact gap. A ground anchor on no face (soil bearing a chunk's side)
/// sets none back: the terrain a freed chunk meets is a collider of its own, not that plane.
pub(crate) fn joint_faces<'a>(
    block: &Block,
    joints: impl Iterator<Item = (usize, &'a Joint)>,
) -> Result<Vec<bool>, usize> {
    let mut faces = vec![false; block.planes.len()];
    for (j, joint) in joints {
        match (fracture::joint_face(block, joint), joint.b) {
            (Some(face), _) => faces[face] = true,
            (None, Side::Ground) => {}
            (None, Side::Chunk(_)) => return Err(j),
        }
    }
    Ok(faces)
}

/// A freed chunk's contact hull about `origin`: `block`'s occupied planes with each of its joint
/// `faces` ([`joint_faces`]) set back [`LOOSE_GAP_M`] along its normal, every other face the
/// occupied one. `None` when the setback leaves no solid.
pub(crate) fn contact_collider(block: &Block, faces: &[bool], origin: Vec3) -> Option<Collider> {
    let planes: Vec<(DVec3, f64)> = block
        .planes
        .iter()
        .zip(faces)
        .map(|(&(normal, offset), &set)| {
            let gap = if set { f64::from(LOOSE_GAP_M) } else { 0.0 };
            (normal.as_dvec3(), f64::from(offset) - gap)
        })
        .collect();
    let inside = |p: DVec3| {
        planes
            .iter()
            .all(|&(normal, offset)| normal.dot(p) <= offset + CORNER_TOLERANCE_M)
    };
    let mut corners: Vec<DVec3> = Vec::new();
    // Every corner of a convex polytope lies on three of its planes with independent normals.
    for (i, a) in planes.iter().enumerate() {
        for (j, b) in planes.iter().enumerate().skip(i + 1) {
            for c in &planes[j + 1..] {
                let rows = bevy::math::DMat3::from_cols(a.0, b.0, c.0).transpose();
                // Resolution: unit normals this close to dependent meet in no single corner.
                if rows.determinant().abs() < 1e-9 {
                    continue;
                }
                let corner = rows.inverse() * DVec3::new(a.1, b.1, c.1);
                if inside(corner)
                    && corners
                        .iter()
                        .all(|p| p.distance(corner) > CORNER_TOLERANCE_M)
                {
                    corners.push(corner);
                }
            }
        }
    }
    let points: Vec<Vec3> = corners
        .into_iter()
        .map(|p| (p - origin.as_dvec3()).as_vec3())
        .collect();
    Block::hull(points.clone())?;
    Collider::convex_hull(&points)
}

/// The ballistic volume of law chunk `c`: its element's substance.
fn chunk_volume(kind: &ConstructionKind, c: usize) -> BallisticVolume {
    let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
    let material = usize::from(element.material);
    BallisticVolume {
        material: kind.materials[material],
        substance: kind.asset.materials[material].clone(),
    }
}

/// A freed carrier staged until every construction in the deposit has answered its contacts.
/// One source can free groups in several constructions; their combined exchange is bounded once.
struct Departure {
    live: Live,
    tick: u32,
    kind: Arc<ConstructionKind>,
    construction: u16,
    root: Transform,
    group: ChunkGroup,
    launch: Launch,
}

/// What the game's damage-model rounds meet of a chunk, standing or freed, and a standing chunk's
/// contact surface: its occupied hull in its centroid frame, which it keeps through standing,
/// departure and later splits. A freed chunk's is a sensor on [`Layer::Armor`] that meets no
/// contact. The body owns mass (`spawn_prepared`).
type OccupiedCollider = (
    Collider,
    avian3d::prelude::Friction,
    BallisticVolume,
    ChunkCollider,
);

/// A freed chunk's contact surface in the same frame: its contact hull ([`contact_collider`]).
type ContactCollider = (Collider, avian3d::prelude::Friction, ChunkCollider);

fn occupied_collider(
    kind: &ConstructionKind,
    live: &Live,
    c: usize,
    rotation: Quat,
) -> OccupiedCollider {
    let (hulls, at) = live.hulls(kind, c);
    (
        super::hulls::posed(hulls.occupied(at).0.clone(), rotation),
        kind.chunk_friction(c),
        chunk_volume(kind, c),
        ChunkCollider(c as u16),
    )
}

fn freed_contact(
    kind: &ConstructionKind,
    live: &Live,
    c: usize,
    rotation: Quat,
) -> ContactCollider {
    let (hulls, at) = live.hulls(kind, c);
    (
        with_insertion_mass(super::hulls::posed(hulls.contact(at).clone(), rotation)),
        kind.chunk_friction(c),
        ChunkCollider(c as u16),
    )
}

/// `collider` carrying the mass Avian's insertion hook integrates for a collider that is no
/// sensor, prepared off the system thread. A sensor installs zero mass and never reads it.
fn with_insertion_mass(collider: Collider) -> Collider {
    collider.with_mass_properties_cache(avian3d::prelude::ColliderDensity::default().0)
}

/// A departing owner's existing chunk colliders, by chunk, indexed once. A standing owner holds
/// the occupied collider of each chunk whose element has cracked, and its departing chunks build
/// their contact hulls fresh; a piece holds both colliders of every chunk, `[occupied, contact]`,
/// since each has ridden both since it first left.
enum ReusableColliders {
    Standing(BTreeMap<u16, Entity>),
    Piece(BTreeMap<u16, [Entity; 2]>),
}

type ChunkChildren<'w, 's> = Query<'w, 's, (&'static ChunkCollider, Has<BallisticVolume>)>;

/// A standing owner's chunk colliders among its `children`.
fn reusable_colliders(children: Option<&Children>, chunks: &ChunkChildren) -> ReusableColliders {
    let mut occupied = BTreeMap::new();
    for &entity in children.into_iter().flatten() {
        if let Ok((chunk, ballistic)) = chunks.get(entity) {
            assert!(ballistic, "a standing chunk carries no contact hull");
            assert!(
                occupied.insert(chunk.0, entity).is_none(),
                "a standing chunk has one collider"
            );
        } // Element and view children have no chunk address.
    }
    ReusableColliders::Standing(occupied)
}

/// A piece's chunk colliders among its `children`: both of every chunk it carries.
fn piece_colliders(children: &Children, chunks: &ChunkChildren) -> ReusableColliders {
    let mut both = BTreeMap::<u16, [Option<Entity>; 2]>::new();
    for &entity in children {
        if let Ok((chunk, ballistic)) = chunks.get(entity) {
            let side = &mut both.entry(chunk.0).or_default()[usize::from(!ballistic)];
            assert!(
                side.replace(entity).is_none(),
                "a piece's chunk has one occupied and one contact collider"
            );
        } // View children have no chunk address.
    }
    ReusableColliders::Piece(
        both.into_iter()
            .map(|(chunk, [occupied, contact])| {
                let occupied = occupied.expect("a piece's chunk keeps its occupied collider");
                let contact = contact.expect("a piece's chunk rides its contact hull");
                (chunk, [occupied, contact])
            })
            .collect(),
    )
}

/// Where a departing chunk's collider comes from: its existing entity, rehomed, or prepared fresh.
enum ColliderSource<T> {
    Rehome(Entity),
    Fresh(T),
}

type ColliderPose = (Position, Rotation, GlobalTransform);

/// One archetype's fresh and retained colliders. The group commits both batches before any
/// retirement can despawn their former owner; hooks still establish each leaf's physics state.
struct ColliderBatch<T, P> {
    fresh: Vec<(T, P, ColliderPose)>,
    retained: Vec<(Entity, (P, ColliderPose))>,
}

impl<T, P> Default for ColliderBatch<T, P> {
    fn default() -> Self {
        Self {
            fresh: Vec::new(),
            retained: Vec::new(),
        }
    }
}

impl<T, P> ColliderBatch<T, P>
where
    T: Bundle<Effect: bevy::ecs::bundle::NoBundleEffect>,
    P: Bundle<Effect: bevy::ecs::bundle::NoBundleEffect>,
{
    fn push(&mut self, source: ColliderSource<T>, placed: P, pose: ColliderPose) {
        match source {
            // ColliderOf's relationship hook reads the supplied world pose. No collider insertion
            // runs: its shape and mass cache stay in the chunk's own frame.
            ColliderSource::Rehome(entity) => {
                self.retained.push((entity, (placed, pose)));
            }
            // Fresh colliders run Avian's local-pose initialization hook once.
            ColliderSource::Fresh(bundle) => {
                self.fresh.push((
                    bundle,
                    placed,
                    (Position::PLACEHOLDER, Rotation::PLACEHOLDER, pose.2),
                ));
            }
        }
    }

    fn apply(self, world: &mut World) {
        let stages = world.get_resource::<Stages>().cloned();
        if let Some(stages) = &stages {
            stages.add(Work::RehomedColliders, self.retained.len() as u64);
        }
        // An empty batch reads no clock.
        let leaf = |stage, work: bool| work.then(|| Stages::start(stages.as_ref(), stage));
        {
            // The spawn's closing flush applies what the previous batch's rehome deferred: with
            // nothing to spawn, that is all it does.
            let _spawn = leaf(Stage::ColliderSpawn, !self.fresh.is_empty());
            let _deferred = leaf(
                Stage::RehomeDeferred,
                self.fresh.is_empty() && !self.retained.is_empty(),
            );
            drop(world.spawn_batch(self.fresh));
        }
        let _rehome = leaf(Stage::ColliderRehome, !self.retained.is_empty());
        world.insert_batch(self.retained);
    }
}

struct PreparedChunk {
    local: Transform,
    occupied: ColliderSource<OccupiedCollider>,
    contact: ColliderSource<ContactCollider>,
}

struct PreparedDeparture {
    departure: Departure,
    chunks: Vec<PreparedChunk>,
}

/// Move `owner`'s members named in `leaving` to the back of its list, the first to leave last.
///
/// A relationship's discard hook (Bevy's for `ChildOf`, Avian's for `ColliderOf`) takes a leaving
/// member out of its owner's list by a scan from the back and `Vec::remove`, which shifts every
/// later member down: a list whose members leave front to back costs its length squared. Staged,
/// each member is the last when its turn comes: found at once, removed without a shift. The
/// members that stay keep their order, so the hooks leave the list they leave unstaged.
fn stage_leaving<T>(world: &mut World, owner: Entity, leaving: &EntityHashMap<usize>)
where
    T: RelationshipTarget<Collection = Vec<Entity>>
        + Component<Mutability = bevy::ecs::component::Mutable>,
{
    let Some(mut list) = world.get_mut::<T>(owner) else {
        return; // The owner holds no member of this relationship.
    };
    let members = list.collection_mut_risky();
    let mut tail = Vec::new();
    members.retain(|member| match leaving.get(member) {
        Some(&turn) => {
            tail.push((turn, *member));
            false
        }
        None => true,
    });
    tail.sort_unstable_by_key(|&(turn, _)| std::cmp::Reverse(turn));
    members.extend(tail.into_iter().map(|(_, member)| member));
}

/// Queue [`stage_leaving`] for the colliders `departures` take from `owner`, in the order their
/// commits replace each one's `ChildOf` and `ColliderOf`: per departure, its occupied colliders
/// and then its contact colliders. Queued before those commits.
fn stage_rehomes(commands: &mut Commands, owner: Entity, departures: &[PreparedDeparture]) {
    fn rehomed<T>(source: &ColliderSource<T>) -> Option<Entity> {
        match source {
            ColliderSource::Rehome(entity) => Some(*entity),
            ColliderSource::Fresh(_) => None,
        }
    }
    let leaving: EntityHashMap<usize> = departures
        .iter()
        .flat_map(|departure| {
            let occupied = departure.chunks.iter().filter_map(|c| rehomed(&c.occupied));
            occupied.chain(departure.chunks.iter().filter_map(|c| rehomed(&c.contact)))
        })
        .enumerate()
        .map(|(turn, entity)| (entity, turn))
        .collect();
    if leaving.len() < 2 {
        return; // One member's own scan costs what staging it would.
    }
    commands.queue(move |world: &mut World| {
        let _rehome = Stages::start(world.get_resource::<Stages>(), Stage::ColliderRehome);
        stage_leaving::<Children>(world, owner, &leaving);
        stage_leaving::<avian3d::prelude::RigidBodyColliders>(world, owner, &leaving);
    });
}

/// Count the departures' bodies and the colliders they build fresh.
fn count_prepared(stages: Option<&Stages>, departures: &[PreparedDeparture]) {
    let Some(stages) = stages else {
        return; // No cost instrument is mounted.
    };
    stages.add(Work::PreparedBodies, departures.len() as u64);
    let fresh = departures
        .iter()
        .flat_map(|d| &d.chunks)
        .map(|chunk| {
            u64::from(matches!(chunk.occupied, ColliderSource::Fresh(_)))
                + u64::from(matches!(chunk.contact, ColliderSource::Fresh(_)))
        })
        .sum();
    stages.add(Work::PreparedColliders, fresh);
}

/// Rehoming retains each collider and its mass cache; query geometry is prepared before spawn.
fn prepare_group(departure: Departure, reusable: &ReusableColliders) -> PreparedDeparture {
    let (kind, live) = (&departure.kind, &departure.live);
    let rotation = departure.root.rotation;
    let chunks = departure
        .group
        .iter()
        .map(|&c| {
            let (occupied, contact) = match reusable {
                ReusableColliders::Standing(occupied) => (
                    match occupied.get(&(c as u16)) {
                        Some(&entity) => ColliderSource::Rehome(entity),
                        None => ColliderSource::Fresh(occupied_collider(kind, live, c, rotation)),
                    },
                    ColliderSource::Fresh(freed_contact(kind, live, c, rotation)),
                ),
                ReusableColliders::Piece(both) => {
                    let [occupied, contact] = *both
                        .get(&(c as u16))
                        .expect("a split child's chunks are its parent's");
                    (
                        ColliderSource::Rehome(occupied),
                        ColliderSource::Rehome(contact),
                    )
                }
            };
            PreparedChunk {
                local: Transform::from_translation(
                    live.structure.chunks[c].centroid - departure.launch.centroid,
                ),
                occupied,
                contact,
            }
        })
        .collect();
    PreparedDeparture { departure, chunks }
}

/// Occupied free-group geometry and motion from its field impulses, in construction coordinates:
/// `group`'s chunks as `live`'s site holds them.
pub(crate) fn launch(
    kind: &ConstructionKind,
    live: &Live,
    group: &[usize],
    loads: &[Load],
) -> Launch {
    use avian3d::dynamics::rigid_body::mass_properties::bevy_heavy::MassProperties3d;
    let chunks = &live.structure.chunks;
    let mass: f32 = group.iter().map(|&i| chunks[i].mass).sum();
    let centroid = group
        .iter()
        .map(|&i| chunks[i].centroid * chunks[i].mass)
        .sum::<Vec3>()
        / mass;
    // Each chunk's mass was built with its hull at load: a collapse builds no hull.
    let total = group
        .iter()
        .map(|&c| {
            let (hulls, at) = live.hulls(kind, c);
            let (_, props) = hulls.occupied(at);
            props.transformed_by(Isometry3d::from_translation(chunks[c].centroid - centroid))
        })
        .fold(MassProperties3d::default(), |sum, part| sum + part);
    launch_mass(centroid, total, loads)
}

/// Spawn one loose group's body (module doc): at its chunks' centre of mass, turned as its
/// construction `(ordinal, root pose)`, moving as its bounded plastic exchange leaves it ([`launch`]).
#[cfg(test)]
pub(crate) fn spawn_piece(
    commands: &mut Commands,
    kind: &Arc<ConstructionKind>,
    (construction, root): (u16, Transform),
    group: &[usize],
    launch: Launch,
) {
    let group = ChunkGroup::new(group.to_vec());
    let live = Live::new(kind).freed(&group);
    spawn_group(
        commands,
        Departure {
            kind: kind.clone(),
            construction,
            root,
            group,
            launch,
            live,
            tick: 0,
        },
    );
}

#[cfg(test)]
fn spawn_group(commands: &mut Commands, departure: Departure) {
    spawn_prepared(
        commands,
        prepare_group(departure, &ReusableColliders::Standing(BTreeMap::new())),
    );
}

/// Commit a group from its synchronous, independently prepared construction state.
fn spawn_prepared(commands: &mut Commands, prepared: PreparedDeparture) {
    let piece = commands.spawn_empty().id();
    let PreparedDeparture { departure, chunks } = prepared;
    let Departure {
        kind,
        construction,
        root,
        group,
        launch,
        live,
        tick,
    } = departure;
    let Launch {
        centroid,
        velocity,
        spin,
        ..
    } = &launch;
    let origin = *centroid;
    let at = root.translation + root.rotation * origin;
    // `Position`/`Rotation` before the body: it never flushes with avian's placeholder pose.
    let body = (
        Name::new("Piece"),
        Piece {
            construction,
            chunks: group.iter().map(|&c| c as u16).collect(),
            born: tick,
            retired: None,
        },
        Breakage {
            kind,
            construction,
            live,
            hold: Hold::Moving(Assessed::default()),
            origin,
        },
        (
            Transform::from_translation(at).with_rotation(root.rotation),
            Position(at),
            Rotation(root.rotation),
        ),
        Visibility::default(),
        crate::debris::DebrisPiece,
        crate::eased_dynamic_body(),
        // Avian 0.8.0's ColliderOf hook appends directly when this collection exists. Without
        // it, a batch queues competing one-child lists. The ancestor marker also belongs to
        // the whole group: deferring it per child would repeatedly traverse the same subtree.
        avian3d::prelude::RigidBodyColliders::default(),
        avian3d::AncestorMarker::<avian3d::prelude::ColliderMarker>::default(),
        // The whole group owns its occupied properties at spawn. Child rehoming cannot
        // expose a partial aggregate to driving before Avian's prepare phase.
        (
            avian3d::prelude::Mass(launch.mass_properties.mass),
            avian3d::prelude::AngularInertia::new_with_local_frame(
                launch.mass_properties.principal_angular_inertia,
                launch.mass_properties.local_inertial_frame,
            ),
            avian3d::prelude::CenterOfMass(launch.mass_properties.center_of_mass),
            avian3d::prelude::NoAutoMass,
            avian3d::prelude::NoAutoAngularInertia,
            avian3d::prelude::NoAutoCenterOfMass,
        ),
        LinearVelocity(root.rotation * *velocity),
        AngularVelocity(root.rotation * *spin),
    );
    let mut occupied_batch = ColliderBatch::default();
    let mut contact_batch = ColliderBatch::default();
    for PreparedChunk {
        local,
        occupied,
        contact,
    } in chunks
    {
        let world = Transform::from_translation(at + root.rotation * local.translation)
            .with_rotation(root.rotation);
        let pose = (
            Position(world.translation),
            Rotation(world.rotation),
            GlobalTransform::from(world),
        );
        let ballistic = CollisionLayers::new([Layer::Armor], LayerMask::NONE);
        occupied_batch.push(
            occupied,
            (
                ChildOf(piece),
                ColliderOf { body: piece },
                local,
                Sensor,
                ballistic,
            ),
            pose,
        );
        contact_batch.push(
            contact,
            (
                ChildOf(piece),
                ColliderOf { body: piece },
                local,
                piece_layers(),
            ),
            pose,
        );
    }
    // Only structural effects hold exclusive world access. The two archetypes share one
    // command, with complete body state visible to every collider hook in the same flush.
    let rehomes = !occupied_batch.retained.is_empty() || !contact_batch.retained.is_empty();
    commands.queue(move |world: &mut World| {
        {
            let _body = Stages::start(world.get_resource::<Stages>(), Stage::PieceBody);
            world.entity_mut(piece).insert(body);
        }
        occupied_batch.apply(world);
        contact_batch.apply(world);
        if rehomes {
            // Held over the flush that follows this command, which applies what the last
            // rehome deferred.
            Stages::hold(world.get_resource::<Stages>(), Stage::RehomeDeferred);
        }
    });
    if rehomes {
        commands.queue(|world: &mut World| Stages::release(world.get_resource::<Stages>()));
    }
}

/// A construction group retiring at `tick`: its carrier keeps the final pose and retirement
/// tick, so replicas draw it until the shared cursor reaches its replacement or dust entries.
#[derive(Event)]
pub(crate) struct RetirePiece {
    pub(crate) entity: Entity,
    pub(crate) tick: u32,
}

/// A seam failure's new groups, each with its law state, staged on the parent until all
/// the law stage finishes. `split_groups` spawns them at `tick` with the parent's rigid motion.
#[derive(Component)]
pub(crate) struct PendingSplit {
    children: Vec<(ChunkGroup, Live)>,
    tick: u32,
}

impl PendingSplit {
    /// A crumble's split of moving group `breakage` into `groups` at `tick`
    /// ([`crate::debris::crumble`]), which partition it: each keeps its share of the parent's
    /// state.
    pub(crate) fn of(breakage: &Breakage, groups: Vec<ChunkGroup>, tick: u32) -> Self {
        let children = groups
            .into_iter()
            .map(|group| {
                let live = breakage.live.group(&group);
                (group, live)
            })
            .collect();
        Self { children, tick }
    }

    fn prepare(
        &self,
        pool: &TaskPool,
        breakage: &Breakage,
        construction: u16,
        root: Transform,
        motion: ReleasedMotion,
        reusable: &ReusableColliders,
    ) -> Vec<PreparedDeparture> {
        pool.scope(|scope| {
            for (group, live) in &self.children {
                scope.spawn(async move {
                    let mut launch = launch(&breakage.kind, live, group, &[]);
                    // DERIVED rigid velocity field: every new COM gets v + omega cross r; every
                    // child retains omega. Occupied hulls partition the parent's mass and inertia.
                    launch.velocity = motion.velocity
                        + motion
                            .spin
                            .cross(launch.centre - breakage.origin - motion.centre);
                    launch.spin = motion.spin;
                    prepare_group(
                        Departure {
                            kind: breakage.kind.clone(),
                            construction,
                            root,
                            group: group.clone(),
                            launch,
                            live: live.clone(),
                            tick: self.tick,
                        },
                        reusable,
                    )
                });
            }
        })
    }
}

fn split_groups(
    parents: Query<(
        Entity,
        &Piece,
        (&Position, &Rotation),
        &Breakage,
        &LinearVelocity,
        &AngularVelocity,
        &avian3d::prelude::ComputedCenterOfMass,
        &PendingSplit,
        Option<&Children>,
    )>,
    chunks: ChunkChildren,
    mut commands: Commands,
    stages: Option<Res<Stages>>,
) {
    let _refit = Stages::start(stages.as_deref(), Stage::Refit);
    let mut effects =
        bevy::utils::Parallel::<Vec<(Entity, u32, Vec<PreparedDeparture>)>>::default();
    parents.par_iter().for_each(
        |(entity, piece, body, breakage, velocity, spin, centre, split, colliders)| {
            let root = breakage.physics_frame(body);
            let inverse = root.rotation.inverse();
            let colliders = colliders.expect("a piece owns its chunk colliders");
            let reusable = piece_colliders(colliders, &chunks);
            let children = split.prepare(
                ComputeTaskPool::get(),
                breakage,
                piece.construction,
                root,
                // The parent's velocities in the construction frame; its COM about its body origin.
                ReleasedMotion {
                    velocity: inverse * velocity.0,
                    spin: inverse * spin.0,
                    centre: centre.0,
                },
                &reusable,
            );
            count_prepared(stages.as_deref(), &children);
            effects.scope(|effects| effects.push((entity, split.tick, children)));
        },
    );
    let mut effects: Vec<_> = effects.drain().collect();
    effects.sort_unstable_by_key(|(entity, ..)| *entity);
    for (entity, tick, children) in effects {
        stage_rehomes(&mut commands, entity, &children);
        for child in children {
            spawn_prepared(&mut commands, child);
        }
        commands.queue(|world: &mut World| {
            Stages::hold(world.get_resource::<Stages>(), Stage::PieceRetire);
        });
        commands.trigger(RetirePiece { entity, tick });
        commands.entity(entity).despawn();
        commands.queue(|world: &mut World| Stages::release(world.get_resource::<Stages>()));
    }
}

/// A loose chunk's contact filter: debris meets ground, crushed rubble, constructions, hulls, the
/// belts' run faces and other pieces, never a tank's armour volumes.
pub(crate) fn piece_layers() -> CollisionLayers {
    CollisionLayers::new(
        [Layer::Debris],
        [
            Layer::Terrain,
            Layer::Vehicle,
            Layer::Debris,
            Layer::TrackBelt,
            Layer::Fill,
        ],
    )
}

/// REPLICA: rebuild every construction's state from the record, from the entry it has not applied; a
/// record of another generation first stands every construction whole again.
fn derive_from_record(
    record: Res<Record>,
    mut applied: Local<(u32, usize)>,
    mut constructions: Query<&mut Breakage, Without<Piece>>,
) {
    if applied.0 != record.generation {
        constructions
            .par_iter_mut()
            .for_each(|mut breakage| breakage.live.reset());
        *applied = (record.generation, 0);
    }
    assert!(
        record.entries.len() >= applied.1,
        "a construction record never shrinks within its generation"
    );
    if record.entries.len() == applied.1 {
        return;
    }
    let mut by_ordinal: BTreeMap<u16, Vec<Event>> = BTreeMap::new();
    for entry in &record.entries[applied.1..] {
        by_ordinal
            .entry(entry.construction)
            .or_default()
            .push(entry.event);
    }
    for mut breakage in &mut constructions {
        let Some(events) = by_ordinal.remove(&breakage.construction) else {
            // This construction has no new entries in the ledger.
            continue;
        };
        let (kind, construction) = (breakage.kind.clone(), breakage.construction);
        let live = &mut breakage.live;
        let mut shape = live.shape(&kind.layout);
        for event in events {
            shape.apply(event, &kind.layout);
            if let Event::Hole(c, hole) = event {
                live.holes[usize::from(c)].push(hole);
            }
        }
        live.state = shape.derive_departures(&kind.layout, live, construction);
        live.swapped = shape.swapped;
    }
    assert!(
        by_ordinal.is_empty(),
        "a construction record names only constructions this map places: {:?}",
        by_ordinal.keys().collect::<Vec<_>>()
    );
    applied.1 = record.entries.len();
}

/// Prepared structural effects in the owner's original element-then-chunk order.
enum ColliderChange<E, C> {
    Despawn(Entity),
    Element(E),
    Chunk(C),
}

impl<E: Bundle, C: Bundle> ColliderChange<E, C> {
    fn apply(self, commands: &mut Commands) {
        match self {
            Self::Despawn(entity) => commands.entity(entity).despawn(),
            Self::Element(bundle) => drop(commands.spawn(bundle)),
            Self::Chunk(bundle) => drop(commands.spawn(bundle)),
        }
    }
}

fn prepare_reconcile(
    root: Entity,
    transform: &Transform,
    breakage: &Breakage,
    children: Option<&Children>,
    elements: &Query<&Element>,
    chunks: &Query<&ChunkCollider>,
) -> Vec<ColliderChange<impl Bundle, impl Bundle>> {
    let mut effects = Vec::new();
    let kind = &breakage.kind;
    let shape = breakage.shape();
    let (mut have_elements, mut have_chunks) = (BTreeMap::new(), BTreeMap::new());
    for child in children.into_iter().flatten() {
        if let Ok(&Element(e)) = elements.get(*child) {
            have_elements.insert(usize::from(e), *child);
        } else if let Ok(&ChunkCollider(c)) = chunks.get(*child) {
            have_chunks.insert(usize::from(c), *child);
        }
        // Its other child is its view (`super::view::View`), which no collider change touches.
    }
    let pose = (
        Position(transform.translation),
        Rotation(transform.rotation),
    );
    for (e, swapped) in shape.swapped.iter().enumerate() {
        match (swapped, have_elements.get(&e)) {
            (true, Some(entity)) => effects.push(ColliderChange::Despawn(*entity)),
            (false, None) => {
                effects.push(ColliderChange::Element((
                    ChildOf(root),
                    super::element_bundle(kind, e),
                    pose,
                )));
            }
            _ => {}
        }
    }
    for c in 0..kind.layout.chunks.len() {
        match (shape.chunk_present(&kind.layout, c), have_chunks.get(&c)) {
            (false, Some(entity)) => effects.push(ColliderChange::Despawn(*entity)),
            (true, None) => {
                let (hull, friction, volume, chunk) =
                    occupied_collider(kind, &breakage.live, c, transform.rotation);
                let centroid = breakage.live.structure.chunks[c].centroid;
                effects.push(ColliderChange::Chunk((
                    ChildOf(root),
                    Transform::from_translation(centroid),
                    (with_insertion_mass(hull), friction, volume, chunk),
                    super::element_layers(),
                    (
                        Position::PLACEHOLDER,
                        Rotation::PLACEHOLDER,
                        GlobalTransform::from(
                            Transform::from_translation(transform.transform_point(centroid))
                                .with_rotation(transform.rotation),
                        ),
                    ),
                )));
            }
            _ => {}
        }
    }
    effects
}

/// Scoped results retain query order; only collider preparation runs on workers.
fn prepare_reconciliations(
    pool: &TaskPool,
    constructions: &Query<
        (Entity, &Transform, &Breakage, Option<&Children>),
        (Changed<Breakage>, Without<Piece>),
    >,
    elements: &Query<&Element>,
    chunks: &Query<&ChunkCollider>,
) -> Vec<(Entity, Vec<ColliderChange<impl Bundle, impl Bundle>>)> {
    pool.scope(|scope| {
        for (root, transform, breakage, children) in constructions {
            scope.spawn(async move {
                let effects =
                    prepare_reconcile(root, transform, breakage, children, elements, chunks);
                (root, effects)
            });
        }
    })
}

/// Every peer: prepare changed owners together, then commit colliders before the same-update refit.
fn reconcile(
    constructions: Query<
        (Entity, &Transform, &Breakage, Option<&Children>),
        (Changed<Breakage>, Without<Piece>),
    >,
    elements: Query<&Element>,
    chunks: Query<&ChunkCollider>,
    mut commands: Commands,
    stages: Option<Res<Stages>>,
) {
    let _refit = Stages::start(stages.as_deref(), Stage::Refit);
    let effects =
        prepare_reconciliations(ComputeTaskPool::get(), &constructions, &elements, &chunks);
    // Direct scoped submissions collect in query order. All hulls are ready before this flush,
    // and refit_systems exposes every new collider to spatial queries in the same update.
    let changes = effects.iter().any(|(_, effects)| !effects.is_empty());
    if changes {
        commands.queue(|world: &mut World| {
            Stages::hold(world.get_resource::<Stages>(), Stage::RefitCommit);
        });
    }
    for effect in effects.into_iter().flat_map(|(_, effects)| effects) {
        effect.apply(&mut commands);
    }
    if changes {
        commands.queue(|world: &mut World| Stages::release(world.get_resource::<Stages>()));
    }
}

/// Avian's refit of moved colliders in a frame a construction changed: the spawned chunks' bounds
/// and the collider trees a spatial query walks, so the next march reads them.
fn refit_systems() -> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem> {
    (
        reconcile,
        (
            |stages: Option<Res<Stages>>| Stages::hold(stages.as_deref(), Stage::MovedBounds),
            update_moved_collider_aabbs::<Collider>,
            |stages: Option<Res<Stages>>| Stages::release(stages.as_deref()),
        )
            .chain()
            .run_if(resource_exists::<ColliderTrees>)
            .run_if(any_match_filter::<Changed<Breakage>>),
    )
        .chain()
}

/// The authority's set: deposits, then the colliders, after the march.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LawSet;

/// Carrier splits after the laws, flushed before publication reads the resulting groups.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SplitSet;

/// Inside [`LawSet`], after the deposits: the step's contacts still name live colliders here. No
/// system despawns a collider between the physics step and this set; the refit, the splits and
/// the pieces' retirement (`debris::retire`) follow it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LandingSet;

/// A replica's set, in `Update`: the record's new entries into the constructions, then the colliders.
/// Whatever fills the record runs before it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ReplicaSet;

pub(crate) fn sim_plugin(app: &mut App) {
    crate::collider_rehome::plugin(app);
    bounded::plugin(app);
    #[cfg(test)]
    app.add_systems(
        FixedPostUpdate,
        wait_for_answers
            .before(LawSet)
            .run_if(not(resource_exists::<LateAnswers>)),
    );
    app.init_resource::<Queue>()
        .init_resource::<Record>()
        .add_observer(read_shell)
        .add_observer(set_off)
        .configure_sets(
            FixedPostUpdate,
            LawSet.after(crate::state::SimPhase::ProjectileMarch),
        )
        .configure_sets(FixedPostUpdate, LandingSet.in_set(LawSet))
        .add_systems(
            FixedPostUpdate,
            (
                apply_deposits.before(LandingSet),
                refit_systems().after(LandingSet),
            )
                .in_set(LawSet)
                .run_if(not(resource_exists::<ClientReplica>)),
        )
        .add_systems(
            FixedPostUpdate,
            split_groups
                .in_set(SplitSet)
                .after(LawSet)
                .before(crate::state::SimPhase::Publish)
                .run_if(not(resource_exists::<ClientReplica>)),
        )
        .add_systems(
            Update,
            (derive_from_record, refit_systems())
                .chain()
                .in_set(ReplicaSet)
                .run_if(resource_exists::<ClientReplica>),
        );
}

/// Fixture: answers enter when the test tells them ([`Asking::held`]).
#[cfg(test)]
#[derive(Resource)]
struct LateAnswers;

/// Every asking that is out ends before the laws read it ([`Asking::wait`]).
#[cfg(test)]
fn wait_for_answers(owners: Query<&Breakage>) {
    for owner in &owners {
        if let Hold::Placed(placed) = &owner.hold {
            placed.asking.wait();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
