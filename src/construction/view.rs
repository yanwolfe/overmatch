//! A construction's view: one mesh per construction asset, built from its RON's elements, merged and
//! shared by every instance, drawn with the one material its kind wears ([`Look`]).
//!
//! VIEW ONLY (ADR-0014). The mesh is every element's hull, face by face: the drawn silhouette is
//! exactly the colliders' union, and an opening, which is no element, is a hole the camera sees
//! through. Faces two elements share stay in the mesh; they lie inside the wall and are never seen.
//! A kind drawn in limbs draws the wood of its dressing instead, whole and broken ([`wood`]).
//!
//! # Metres and declared surface frames
//!
//! Each face carries the frame its surface's vertex stage reads: outward normal `n`, tangent `t`,
//! image-up `b = n × t`, `uv = (p·t, −p·b)` at every corner `p`, in metres of the construction frame, at
//! authored size. A wall face stands its image
//! upright (`t = Y × n`) when its surface frame declares Upright; a Grain frame projects its
//! authored direction onto the face; a level face runs along its element's baked run
//! ([`tangent`]). The second UV channel says what the face shows ([`Shown`]): the layer of its substance's
//! visual, and that of the coat on it.
//!
//! # A broken construction ([`plugin`])
//!
//! The view presents the construction record ([`Record`]) up to the presentation clock, so a break
//! shows when the round that made it is drawn arriving. A construction with a swapped element draws its
//! own mesh ([`broken_mesh`]): whole elements as before, a swapped element's standing chunks as
//! their hulls, framed exactly as the element's faces, so a swapped wall looks unchanged until a
//! chunk goes; one with nothing left standing draws no mesh at all, never an empty one. A relieved
//! material draws the faces a departed neighbour opened, and the matter beside them, rough
//! ([`relief`]). A redraw rebuilds only the elements whose drawn chunks moved ([`Sections`]). Cracks are
//! dark strips where an opened seam meets its element's surface ([`crack_mesh`]). A fallen group draws
//! its chunks' hulls on its body or carrier ([`piece_mesh`]), holes and all. A fallen chunk stays on its
//! construction, where it stood, until a shown group draws it
//! ([`ShownOnPieces`]): a group shows only once its entity holds a pose, which can be frames after its
//! fall is presented, so every chunk is drawn every frame across a fall.
//!
//! # Holes
//!
//! A hole never changes a mesh: a construction whose standing chunks hold one wears its own copy of its
//! material ([`crate::construction_surface::holed`]) with its [`hole_table`] bound, and the shader skips
//! the surface inside a hole and draws its inner wall, in the main pass and the shadow pass alike
//! (`assets/shaders/construction_holes.wesl`). A swapped chunk's faces carry its index + 1 in the second
//! UV's `y`, a whole element's 0, so a fragment finds its chunk's holes. A hole is matter missing
//! from its chunk, so a chunk that falls keeps it: a fallen piece's faces carry their chunk's place
//! in the piece + 1, and a piece whose chunks hold a hole wears its own copy with its
//! [`piece_hole_table`] bound.
//!
//! # Dressing: coats and crown
//!
//! A construction's [`Dressing`] adds what its law geometry does not hold: `<id>.dressing.ron` states
//! what it wears and what each drawn part hangs on, and the shapes of the drawn parts are in its
//! `<id>.view.glb` ([`super::drawn`]). What its crushed bricks leave is in `<id>.halves.ron` ([`Halves`]).
//! View only: a process that draws nothing opens none of them.
//!
//! A coated part's ORIGINAL EXTERIOR — a face on one of its element's planes that other
//! elements and the ground do not cover whole ([`covered`]) — wears its coat on the sides that has
//! ([`CoatSide`]): another visual, its image upright whatever way the matter under it lies; every
//! exposed face, a cut inside an element or an element plane other solids covered, shows its
//! substance (the wood, the bricks). Plaster comes off sooner at the corners of what it covers, so a
//! face carries where they are ([`Cover`], `assets/shaders/construction_coat.wesl`). A crown is limbs,
//! what people put together (each part of it in one of the shared layers), or a house's windows and
//! doors ([`joinery`]). Limbs wear the bark their kind brings, so it names no coat, and may hold twigs:
//! kites, each drawn once and cut out along the kind's twig picture
//! (`assets/shaders/construction_twigs.wesl`). A kite or a limb too thin to be solid belongs to the one
//! law chunk holding its base ([`holder`]) and is drawn exactly where that chunk's faces are: on the
//! construction while the chunk stands, on the fallen group holding it, nowhere once it is dust.
//! Coats and crown follow the shown shape and piece visibility, so they move at the shared
//! presentation cursor with the matter and never on a packet's arrival. A crown's tints are the
//! dressing's own and ride in the vertex colour; a hull face's is white. Beside them a dressing says where
//! wires are tied to it ([`wires`]).

use std::collections::{BTreeMap, BTreeSet};

use avian3d::prelude::{LinearVelocity, Position, Rotation};
use bevy::asset::AssetEventSystems;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::error::BevyError;
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology};
use bevy::prelude::*;

use bevy::render::storage::ShaderBuffer;
use serde::Deserialize;

use super::ConstructionKind;
use super::breakage::{
    Breakage, Event, HOLES_PER_CHUNK, Layout, Piece, Record, Recorded, ReplicaSet, Shape,
};
use super::drawn::{self, Corner, Drawn, ElementCut, HeldBy, Parts, Patch, Surface};
use super::fracture::{Block, Fate, Side, clip_polygon};
use super::hole::{self, Hole, Made, Solid};
use super::schema::{ConstructionAsset, PLANE_TOLERANCE_M, SurfaceFrame};
use crate::checked::Positive;
use crate::construction_surface::{ConstructionMaterial, Layer, OwnSurface, Shown, holed};
use crate::debris::{Drove, Moved, PresentationClock, StepShown};
use crate::fill::{Raising, Runs, ShownFill, run_out};
use crate::keyed_map::KeyedMap;
use crate::provenance::Sourced;
use crate::render_policy::VisualScope;
use crate::scatter::MapInstance;
use crate::track::oracle::HullField;
use crate::view::{PlayerView, ViewError, ViewProfile};
use crate::warm_up;

use self::crumbs::Gave;

/// Small rubble: what crushed chunks break into, and its motion under what is drawn.
pub(crate) mod crumbs;
mod halves;
/// A house's windows and doors.
pub(crate) mod joinery;
/// Thin wood that a track presses flat.
pub(crate) mod pressed;
mod relief;
/// The wires along a line of poles.
mod thrown;
pub(crate) mod wires;
mod wood;
pub(crate) use halves::Halves;
pub(crate) use relief::{Reliefs, break_params, refuse_folds};
use wood::{Cut, Far, Limb, Sheath, Wood};

/// What a construction's view files hold, each `None` where there is none.
#[derive(Clone, Copy)]
pub(crate) struct Files<'a> {
    /// `<id>.dressing.ron`, which every construction has.
    pub(crate) dressing: &'a str,
    /// `<id>.view.glb`.
    pub(crate) shapes: Option<&'a [u8]>,
    /// `<id>.halves.ron`.
    pub(crate) halves: Option<&'a str>,
}

/// `<id>.dressing.ron` as authored or baked (module doc).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DressingFile {
    /// What covers its matter, each on parts of its own.
    coats: Vec<CoatFile>,
    /// Of a pole of a line, where wires are tied to it: none where it has lost them all. Left out of what no wire
    /// runs to.
    #[serde(default)]
    wires: Option<Vec<wires::SeatFile>>,
    crown: CrownFile,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CoatFile {
    /// The parts whose original exterior wears it.
    parts: Vec<String>,
    side: CoatSide,
    visual: Layer,
}

/// Which faces of its parts a coat is laid on.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
enum CoatSide {
    /// Those that face away from the construction's middle: a roof's covering.
    Outside,
    /// Every one but a level top, a sill's or a threshold's, where rain and feet leave none: plaster,
    /// within as without.
    All,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
enum CrownFile {
    Bare,
    /// [`wood`].
    Limbs {
        /// [`OwnSurface::bark`], under the tints of [`BarkTint`].
        bark: String,
        bark_foot_srgb: Sourced<Vec3>,
        bark_top_srgb: Sourced<Vec3>,
        /// What holds each part of the near shape, by its key.
        near: KeyedMap<HeldBy>,
        /// `None` for limbs that hold none; `deserialize_with` refuses its omission.
        #[serde(deserialize_with = "Option::deserialize")]
        twigs: Option<TwigsFile>,
    },
    /// What people put together of boards, cloth, straw: limbs in the constructions' own layers and sheets.
    Laid {
        surfaces: Vec<SurfaceFile>,
    },
    Joinery(joinery::JoineryFile),
}

/// Everything of a [`CrownFile::Laid`] that wears one layer or sheet under one pair of tints.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SurfaceFile {
    visual: Layer,
    /// The tints of [`BarkTint`].
    foot_srgb: Sourced<Vec3>,
    top_srgb: Sourced<Vec3>,
    /// By their keys, the parts of the near shape that wear it, each with the point it hangs from: it goes
    /// whole with the chunk there, since a cut one would bare wood where there may be straw. This changes
    /// once straw and boards are cut between solids.
    near: KeyedMap<[f32; 3]>,
    /// By their keys, those of the far shapes, one key for a part in all of them.
    far: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TwigsFile {
    /// [`OwnSurface::twigs`].
    picture: String,
    srgb: Sourced<Vec3>,
}

/// One kite of twigs: its owning law chunk, its four corners on one plane, construction frame at authored
/// size, and each one's place in the twig picture and its share of the twigs' light.
#[derive(Debug, Clone, PartialEq)]
struct Kite {
    owner: usize,
    corners: [Vec3; 4],
    uv: [[f32; 2]; 4],
    shades: [f32; 4],
}

/// A construction's dressing, resolved against its layout (module doc).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Dressing {
    /// Per element: the planes of its hull that wear a coat, and what lies there.
    coats: Vec<Vec<((Vec3, f32), Cover)>>,
    /// None for what no wire runs to.
    wires: Option<Vec<wires::Seat>>,
    crown: Crown,
    halves: Halves,
}

/// A coat on a hull face.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cover {
    /// What it shows, its image upright.
    visual: Layer,
    /// How far to either side of `from` the face's wall turns a corner, m: its vertex colour's fourth number.
    end_m: f32,
    /// Where its image is laid from, along its right and up, m: the middle of that wall and the ground. A level
    /// face has no height along itself, so about its middle its own stands there.
    from: Vec2,
}

/// The end, m, of a wall that turns no corner: farther than any is long.
const NO_CORNER_M: f32 = 1e6;

/// A tree's bark's tint by height, linear RGB, opaque: `foot` at the ground, y 0, and `top` at its
/// highest drawn wood, blended evenly between. Read where the wood grew, so every shape of a tree and
/// every piece of it wears one tint in one place.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BarkTint {
    foot: Vec4,
    top: Vec4,
    top_m: f32,
}

#[derive(Debug, Clone, PartialEq)]
enum Crown {
    Bare,
    /// Boxed: a bare kind's crown would else hold its room.
    Limbs(Box<Limbs>),
    Joinery(joinery::Joinery),
}

/// What a drawn patch wears.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Wear {
    shown: Shown,
    tint: BarkTint,
}

/// The limbs of a kind drawn in them.
#[derive(Debug, Clone, PartialEq)]
struct Limbs {
    /// Its bark, and a twig picture exactly where `twigs` is some; `None` where it wears the shared layers.
    brings: Option<OwnSurface>,
    wood: Wood,
    twigs: Option<Twigs>,
}

/// The twigs that limbs hold.
#[derive(Debug, Clone, PartialEq)]
struct Twigs {
    /// The kites' vertex colour, where no shade darkens it.
    tint: [f32; 4],
    kites: Vec<Kite>,
}

/// Resolution: a kite's corners lie within this distance (m) of their mean plane: a file states
/// flat kites, rounded.
const KITE_PLANE_TOLERANCE_M: f32 = 1e-4;
/// Resolution: least cosine between two directions read as one: an element plane and a face or
/// joint read as lying on it, or a torn relief's grain and an edge it slides along ([`relief`]).
/// A chunk's faces and joints are refit from f32 corners, so a small one tilts off its element
/// plane by more than [`PLANE_TOLERANCE_M`]; corners within [`CRACK_FACE_TOLERANCE_M`] of the plane
/// decide, and this only keeps a crossing face out (about 8 degrees).
const ON_PLANE_MIN_COS: f32 = 0.99;

/// The parts of a shape as [`paired`] gives them: each one's key, its faces and what the dressing states of it.
type Paired<'a, T> = Vec<(&'a str, &'a Patch, T)>;

impl Dressing {
    /// What the construction `number` is limed in ([`Layer::lime_of`]), nothing where it wears no lime.
    #[cfg(test)]
    pub(crate) fn limes(&self, number: u16) -> std::collections::BTreeSet<(Layer, usize)> {
        (self.coats.iter().flatten())
            .filter_map(|(_, cover)| Some((cover.visual, cover.visual.lime_of(number)?)))
            .collect()
    }

    /// A construction drawn bare: no coat and no crown, and no half-size piece in its rubble.
    #[cfg(test)]
    pub(crate) fn bare(layout: &Layout) -> Self {
        Self {
            coats: vec![Vec::new(); layout.element_blocks.len()],
            wires: None,
            crown: Crown::Bare,
            halves: Halves::none(layout),
        }
    }

    /// The coats, crown and halves that `files` declare for the construction `asset` laid out as `layout`,
    /// whose own text is `construction`. Refuses a coat beside limbs, a crown without the view file that
    /// draws it, a view file its crown is not drawn by, kites on a crown that has no twigs, and what
    /// [`coats`], [`wires::Seat::all`], [`Twigs::resolve`], [`Limb::resolve`], [`refuse_bricks`], [`joinery::Joinery::resolve`],
    /// [`tint`] and [`Halves::resolve`] refuse; and, naming the file `blamed` for it, what
    /// [`drawn::View::read`], [`paired`], [`top_m`], [`Faces::wood`], [`Sheath::all`], [`Kite::resolve`] and
    /// [`Cut::resolve`] refuse.
    pub(crate) fn resolve(
        files: Files,
        construction: &str,
        asset: &ConstructionAsset,
        layout: &Layout,
        blamed: ShapeFile,
    ) -> Result<Self, String> {
        let file: DressingFile =
            ron::from_str(files.dressing).map_err(|error| error.to_string())?;
        let refused = |error: String| blamed.refused(&asset.id, &error);
        let mut view = (files.shapes.map(drawn::View::read).transpose()).map_err(refused)?;
        let mut shapes = || view.take().ok_or_else(|| refused("there is none".into()));
        let limb = |part: &str, patch: &Patch, held: HeldBy, wear: Wear| {
            let faces =
                Faces::wood("near", NEAR_SHARE_MIN, [(part, patch, wear)]).map_err(refused)?;
            Limb::resolve(part, faces, held, layout)
        };
        let crown = match &file.crown {
            CrownFile::Bare => Crown::Bare,
            CrownFile::Limbs {
                bark,
                bark_foot_srgb,
                bark_top_srgb,
                near,
                twigs,
            } => {
                refuse_bricks(asset)?;
                if !file.coats.is_empty() {
                    return Err(
                        "coats: a kind drawn in limbs wears its crown's bark; author none".into(),
                    );
                }
                let shapes = shapes()?;
                let barked = Wear {
                    shown: Shown::Bark,
                    tint: BarkTint {
                        foot: tint("crown.bark_foot_srgb", bark_foot_srgb.0)?.into(),
                        top: tint("crown.bark_top_srgb", bark_top_srgb.0)?.into(),
                        top_m: top_m(&shapes.near).map_err(refused)?,
                    },
                };
                let near = held(near, &shapes.near).map_err(refused)?;
                let sheaths = Sheath::all(&near, asset, layout).map_err(refused)?;
                let wears = (construction, barked);
                let cut =
                    Cut::resolve(shapes.pieces, &sheaths, wears, asset, layout).map_err(refused)?;
                let kites = (shapes.kites.iter())
                    .map(|kite| Kite::resolve(kite, layout))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(refused)?;
                Crown::Limbs(Box::new(Limbs {
                    brings: Some(OwnSurface {
                        bark: bark.clone(),
                        twigs: twigs.as_ref().map(|twigs| twigs.picture.clone()),
                    }),
                    wood: Wood {
                        near: (near.iter())
                            .map(|&(part, patch, held)| limb(part, patch, held, barked))
                            .collect::<Result<_, String>>()?,
                        far: Far::all(&shapes.far, |_| barked).map_err(refused)?,
                        cut,
                    },
                    twigs: match twigs {
                        Some(twigs) => Some(Twigs::resolve(twigs, kites)?),
                        None if kites.is_empty() => None,
                        None => {
                            return Err("crown.twigs: its view file draws some; dress them".into());
                        }
                    },
                }))
            }
            CrownFile::Laid { surfaces } => {
                if !file.coats.is_empty() {
                    return Err(
                        "coats: a crown that is laid on covers its matter; author none".into(),
                    );
                }
                let shapes = shapes()?;
                if !shapes.kites.is_empty() {
                    return Err(refused("twigs: a crown that is laid on has none".into()));
                }
                let top_m = top_m(&shapes.near).map_err(refused)?;
                let (mut near, mut far) = (Vec::new(), Vec::new());
                for (k, one) in surfaces.iter().enumerate() {
                    let tint = |field: &str, srgb: &Sourced<Vec3>| {
                        tint(&format!("crown.surfaces[{k}].{field}"), srgb.0)
                    };
                    let wear = Wear {
                        shown: Shown::Laid {
                            coat: one.visual,
                            bare: one.visual,
                        },
                        tint: BarkTint {
                            foot: tint("foot_srgb", &one.foot_srgb)?.into(),
                            top: tint("top_srgb", &one.top_srgb)?.into(),
                            top_m,
                        },
                    };
                    let hung = one.near.0.iter();
                    near.extend(hung.map(|(part, &at)| (&**part, (HeldBy::Hung(at), wear))));
                    far.extend(one.far.iter().map(|part| (&**part, wear)));
                }
                let near = paired("near", near, &shapes.near).map_err(refused)?;
                let parts = shapes.far.iter().flat_map(|far| far.parts.keys());
                let far = stated("far", far, parts).map_err(refused)?;
                Crown::Limbs(Box::new(Limbs {
                    brings: None,
                    wood: Wood {
                        near: (near.into_iter())
                            .map(|(part, patch, (held, wear))| limb(part, patch, held, wear))
                            .collect::<Result<_, String>>()?,
                        far: Far::all(&shapes.far, |part| far[part]).map_err(refused)?,
                        cut: Cut::whole(shapes.pieces, asset, layout).map_err(refused)?,
                    },
                    twigs: None,
                }))
            }
            CrownFile::Joinery(file) => Crown::Joinery(joinery::Joinery::resolve(file, layout)?),
        };
        if view.is_some() {
            return Err("crown: it is not drawn by the view file beside it; delete that".into());
        }
        Ok(Self {
            coats: coats(&file.coats, asset, layout)?,
            wires: (file.wires.as_ref())
                .map(|seats| wires::Seat::all(seats, layout))
                .transpose()?,
            crown,
            halves: Halves::resolve(files.halves, &asset.id, layout)?,
        })
    }

    /// The area of the kites law chunk `c` carries, one side of each, m².
    #[cfg_attr(
        not(feature = "audio"),
        expect(dead_code, reason = "only the sound of a falling crown asks")
    )]
    pub(crate) fn leaves_m2(&self, c: usize) -> f32 {
        let area = |kite: &Kite| {
            let [foot, right, tip, left] = kite.corners;
            (tip - foot).cross(left - right).length() / 2.0
        };
        (self.limbs().into_iter().flat_map(Limbs::kites))
            .filter(|(kite, _)| kite.owner == c)
            .map(|(kite, _)| area(kite))
            .sum()
    }

    /// What the kind brings beside the shared material; `None` for one that wears that alone.
    pub(crate) fn brings(&self) -> Option<&OwnSurface> {
        self.limbs().and_then(|limbs| limbs.brings.as_ref())
    }

    /// The limbs of a kind drawn in them.
    fn limbs(&self) -> Option<&Limbs> {
        match &self.crown {
            Crown::Bare | Crown::Joinery(_) => None,
            Crown::Limbs(limbs) => Some(limbs),
        }
    }

    fn joinery(&self) -> Option<&joinery::Joinery> {
        match &self.crown {
            Crown::Bare | Crown::Limbs(_) => None,
            Crown::Joinery(joinery) => Some(joinery),
        }
    }
}

/// The file at fault for a fault in a construction's shapes.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ShapeFile {
    /// The one the game reads, which the bake makes.
    Baked,
    /// The one the bake reads, whose maker must draw it otherwise: `tools/constructions/<id>.drawn.glb`.
    Authored,
}

impl ShapeFile {
    /// `error` in the shapes of the construction `id`.
    fn refused(self, id: &str, error: &str) -> String {
        match self {
            Self::Baked => format!("{id}.view.glb: {error}; {}", super::BAKE_AGAIN),
            Self::Authored => format!("{id}.drawn.glb: {error}"),
        }
    }
}

/// The view file of `kind`, whose own text is `construction`: `drawn`, and what the bake adds to it: how far
/// each of its far shapes strays from its near one (`gaps_m`), and the parts that `text`, its dressing file,
/// says break with their solid, dealt out to its chunks. `cuts` is how the bake cut each of its elements into
/// those. Refuses a gap that is no distance and what [`paired`], [`Sheath::all`] and [`wood::dealt`] refuse;
/// [`Dressing::resolve`] checks the rest.
pub(super) fn bake(
    text: &str,
    drawn: &Drawn,
    gaps_m: &[f32],
    cuts: &[ElementCut],
    construction: &str,
    kind: &ConstructionKind,
) -> Result<Vec<u8>, String> {
    let (asset, layout) = (&kind.asset, &kind.layout);
    let refused = |error: String| ShapeFile::Authored.refused(&asset.id, &error);
    let file: DressingFile = ron::from_str(text).map_err(|error| error.to_string())?;
    let pieces = match &file.crown {
        CrownFile::Limbs { near, .. } => {
            let near = held(near, &drawn.near).map_err(refused)?;
            let sheaths = Sheath::all(&near, asset, layout).map_err(refused)?;
            wood::dealt(&sheaths, cuts, construction, asset, layout).map_err(refused)?
        }
        CrownFile::Bare | CrownFile::Laid { .. } | CrownFile::Joinery(_) => None,
    };
    assert_eq!(drawn.far.len(), gaps_m.len(), "one gap a far shape");
    let far = (drawn.far.iter().zip(gaps_m).enumerate())
        .map(|(k, (parts, &gap_m))| {
            let gap_m = Positive::try_from(gap_m)
                .map_err(|must| refused(format!("{}: its gap {must}", drawn::far_name(k))))?;
            let parts = parts.clone();
            Ok::<_, String>(drawn::Far { gap_m, parts })
        })
        .collect::<Result<_, _>>()?;
    let view = drawn::View {
        near: drawn.near.clone(),
        far,
        kites: drawn.kites.clone(),
        pieces,
    };
    Ok(view.write())
}

/// Each part of `drawn`, a near shape, with what `near` says holds it.
fn held<'a>(near: &'a KeyedMap<HeldBy>, drawn: &'a Parts) -> Result<Paired<'a, HeldBy>, String> {
    let near = near.0.iter().map(|(part, &held)| (&**part, held));
    paired("near", near, drawn)
}

/// The parts `drawn` of the shape `shape`, each with what the dressing has `told` of it. Refuses what
/// [`stated`] refuses.
fn paired<'a, T>(
    shape: &str,
    told: impl IntoIterator<Item = (&'a str, T)>,
    drawn: &'a Parts,
) -> Result<Paired<'a, T>, String> {
    let mut told = stated(shape, told, drawn.keys())?;
    Ok((drawn.iter())
        .map(|(part, patch)| {
            let told = told.remove(&**part).expect("`stated` has every part");
            (&**part, patch, told)
        })
        .collect())
}

/// What the dressing has `told` of each of the parts `drawn` in `shape`, by its key. Refuses a part the
/// dressing states twice, and one that either of the two leaves out.
fn stated<'a, T>(
    shape: &str,
    told: impl IntoIterator<Item = (&'a str, T)>,
    drawn: impl IntoIterator<Item = &'a String>,
) -> Result<BTreeMap<&'a str, T>, String> {
    let drawn: BTreeSet<&str> = drawn.into_iter().map(|part| &**part).collect();
    let refused = |part: &str, fault: &str| Err(format!("{shape} wood of {part:?}: {fault}"));
    let mut parts = BTreeMap::new();
    for (part, told) in told {
        if !drawn.contains(part) {
            return refused(part, "the dressing names it, and no shape file draws it");
        }
        if parts.insert(part, told).is_some() {
            return refused(part, "the dressing names it twice");
        }
    }
    match drawn.iter().find(|part| !parts.contains_key(*part)) {
        Some(part) => refused(part, "the dressing does not name it"),
        None => Ok(parts),
    }
}

/// Refuses matter that does not tear in a kind drawn in limbs: whatever a break or a hole bares of one is
/// drawn as split wood.
fn refuse_bricks(asset: &ConstructionAsset) -> Result<(), String> {
    let registry = crate::substances::SubstanceRegistry::shipped_static();
    let mut materials = asset.materials.iter();
    match materials.find(|name| !registry.visual(name).is_some_and(relief::tears)) {
        Some(name) => Err(format!(
            "crown: {name:?} does not tear, and a kind drawn in limbs is drawn as wood wherever it is \
             bared; build the {name:?} as a construction of its own"
        )),
        None => Ok(()),
    }
}

/// [`Dressing::coats`] of `files`. Refuses a coat naming no part of the asset or one that another covers.
fn coats(
    files: &[CoatFile],
    asset: &ConstructionAsset,
    layout: &Layout,
) -> Result<Vec<Vec<((Vec3, f32), Cover)>>, String> {
    let (low, high) = bounds(asset.elements.iter().flat_map(|element| element.points()));
    let middle = low.midpoint(high);
    let mut covers = vec![Vec::new(); layout.element_blocks.len()];
    for (k, file) in files.iter().enumerate() {
        for part in &file.parts {
            if !asset.elements.iter().any(|element| &element.part == part) {
                return Err(format!(
                    "coats[{k}] names part {part:?}, which no element declares; name a part of the construction"
                ));
            }
            if files[..k].iter().any(|other| other.parts.contains(part)) {
                return Err(format!(
                    "coats[{k}] names part {part:?}, which another coat covers; lay one on each part"
                ));
            }
        }
        let under = |e: &usize| file.parts.contains(&asset.elements[*e].part);
        let matter: Vec<Vec3> = (0..asset.elements.len())
            .filter(under)
            .flat_map(|e| asset.elements[e].points())
            .collect();
        for e in (0..asset.elements.len()).filter(under) {
            let element = &asset.elements[e];
            let block = &layout.element_blocks[e];
            for (&plane, (_, side_m2)) in block.planes.iter().zip(block.face_areas()) {
                let (n, offset) = plane;
                let off = match file.side {
                    CoatSide::Outside => n.dot(middle) > offset,
                    CoatSide::All => n.y > ON_PLANE_MIN_COS,
                };
                if off || covered(layout, e, plane, side_m2) {
                    continue;
                }
                // A corner is where all that the coat covers ends, so an opening's sides turn none.
                let outer = (matter.iter()).all(|p| n.dot(*p) <= offset + PLANE_TOLERANCE_M);
                let right = tangent(n, SurfaceFrame::Upright, element.run());
                let span = |points: &[Vec3], along: Vec3| {
                    let (from, to) = bounds(points.iter().map(|p| Vec3::X * p.dot(along)));
                    ((from.x + to.x) / 2.0, (to.x - from.x) / 2.0)
                };
                let (middle_m, end_m) = if outer {
                    span(&matter, right)
                } else {
                    (0.0, NO_CORNER_M)
                };
                let ground_m = if n.y.abs() > ON_PLANE_MIN_COS {
                    span(&element.points(), n.cross(right)).0 - offset * n.y
                } else {
                    0.0
                };
                let cover = Cover {
                    visual: file.visual,
                    end_m,
                    from: Vec2::new(middle_m, ground_m),
                };
                covers[e].push((plane, cover));
            }
        }
    }
    Ok(covers)
}

/// The box of `points`, `(min, max)`.
fn bounds(points: impl Iterator<Item = Vec3>) -> (Vec3, Vec3) {
    points.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
        (lo.min(p), hi.max(p))
    })
}

/// How high the shape `near` reaches. Refuses one that draws nothing above the ground.
fn top_m(near: &Parts) -> Result<f32, String> {
    let top_m = (near.values().flat_map(|patch| &patch.corners))
        .map(|&([_, y, _], ..)| y)
        .fold(0.0, f32::max);
    if top_m <= 0.0 {
        return Err("near: draw it above the ground".into());
    }
    Ok(top_m)
}

impl BarkTint {
    /// The vertex colour at `p`, construction frame.
    fn at(self, p: Vec3) -> [f32; 4] {
        let share = (p.y / self.top_m).clamp(0.0, 1.0);
        self.foot.lerp(self.top, share).to_array()
    }
}

impl Twigs {
    /// Refuses twigs of no kite, whose picture would be loaded for nothing and draw their limbs in the
    /// cut-out material, and what [`tint`] refuses.
    fn resolve(file: &TwigsFile, kites: Vec<Kite>) -> Result<Self, String> {
        if kites.is_empty() {
            return Err("crown.twigs: its view file draws no kite; author None".into());
        }
        Ok(Self {
            tint: tint("crown.twigs.srgb", file.srgb.0)?,
            kites,
        })
    }
}

impl Kite {
    /// Refuses a kite off its plane or not finite, a corner outside the twig picture, whose read repeats (past an
    /// edge it would show another spray), and what [`holder`] refuses.
    fn resolve(file: &drawn::Kite, layout: &Layout) -> Result<Self, String> {
        let name = format!("a kite of {:?}", file.limb);
        if !(file.uv.iter().flatten()).all(|part| (0.0..=1.0).contains(part)) {
            return Err(format!(
                "{name}: author each uv in the twig picture, from 0 to 1"
            ));
        }
        let corners = file.corners.map(Vec3::from_array);
        let mean = corners.iter().sum::<Vec3>() / 4.0;
        let flat = Self::normal(&corners).is_some_and(|n| {
            (corners.iter()).all(|p| n.dot(*p - mean).abs() < KITE_PLANE_TOLERANCE_M)
        });
        if !flat {
            return Err(format!("{name}: author finite corners on one plane"));
        }
        Ok(Self {
            owner: holder(&name, file.base.into(), layout)?,
            corners,
            uv: file.uv,
            shades: file.shades,
        })
    }

    /// The unit normal of the plane through `corners`; `None` for a degenerate kite or one not finite.
    fn normal([foot, right, tip, left]: &[Vec3; 4]) -> Option<Vec3> {
        (*tip - *foot).cross(*left - *right).try_normalize()
    }
}

/// How far `p` lies outside `block`, m; 0 or less inside it.
fn outside(block: &Block, p: Vec3) -> f32 {
    (block.planes.iter())
        .map(|(n, o)| n.dot(p) - o)
        .fold(f32::NEG_INFINITY, f32::max)
}

/// The law chunk that owns what grows from `base`: the one holding it deepest, the lowest on a tie, so
/// a base on a shared face has one owner. Refuses, by the `name` of what grows there, a base in none.
fn holder(name: &str, base: Vec3, layout: &Layout) -> Result<usize, String> {
    (layout.blocks.iter().map(|block| outside(block, base)))
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
        .filter(|(_, outside)| base.is_finite() && *outside <= PLANE_TOLERANCE_M)
        .map(|(c, _)| c)
        .ok_or_else(|| {
            format!("{name}: its base {base} lies in no chunk; grow it from the construction")
        })
}

/// Whether a face, outward `n` through `corners`, lies on the plane `(out, offset)`.
fn on_plane((out, offset): (Vec3, f32), n: Vec3, corners: &[Vec3]) -> bool {
    out.dot(n) > ON_PLANE_MIN_COS
        && (corners.iter()).all(|p| (out.dot(*p) - offset).abs() < CRACK_FACE_TOLERANCE_M)
}

/// Resolution: the share of a side its joints may leave and still cover it. The bake writes each
/// joint's area to 1e-6 m² and drops a contact no larger, so the joints of a side of 100 cm² that
/// ten chunks cover fall under 0.2 % short of it (DERIVED).
const COVERED_SHORTFALL: f32 = 0.01;

/// Whether other elements and the ground cover the side of `side_m2` that element `e`'s hull has on
/// the plane `(out, offset)`: the joints on it from the element's chunks to another element's, or to
/// an anchor, fill its area. A neighbour on part of a side leaves it exterior, since a coat lies on whole sides.
fn covered(layout: &Layout, e: usize, (out, offset): (Vec3, f32), side_m2: f32) -> bool {
    let joined_m2: f32 = (layout.joints.iter())
        .filter(|joint| {
            let on_a = usize::from(layout.element_of[joint.a]) == e;
            let on_b = match joint.b {
                Side::Chunk(b) => usize::from(layout.element_of[b]) == e,
                Side::Ground => false,
            };
            on_a != on_b
                && joint.normal.dot(out).abs() > ON_PLANE_MIN_COS
                && (out.dot(joint.centroid) - offset).abs() < CRACK_FACE_TOLERANCE_M
        })
        .map(|joint| joint.area)
        .sum();
    joined_m2 >= side_m2 * (1.0 - COVERED_SHORTFALL)
}

/// Convex boundary faces, excluding redundant coplanar and interior points: the law block's
/// ([`Block::hull`]), so the view draws the faces the collider and the laws read.
fn hull_faces(points: &[Vec3]) -> Vec<(Vec3, Vec<Vec3>)> {
    Block::hull(points.to_vec())
        .expect("an admitted hull is a law block")
        .faces()
}

/// Resolution: squared projection floor for unit surface-frame axes; smaller projections
/// amplify f32 noise when normalized.
const FRAME_PROJECTION_MIN_SQUARED: f32 = 1e-6;

/// A face's tangent: its element's authored grain projected into its plane; on an end face the
/// grain crosses, and on every face of an Upright element, the upright image (`Y × n`). A level
/// face has no upright, so its image runs along its element's baked level `run`
/// ([`super::schema::Element::run`]), which lies in the face within the upright test's
/// tolerance: no level face is left without a tangent.
fn tangent(n: Vec3, frame: SurfaceFrame, run: Vec3) -> Vec3 {
    let in_face = |axis: Vec3| axis - n * axis.dot(n);
    if let SurfaceFrame::Grain(grain) = frame {
        let projected = in_face(Vec3::from_array(grain));
        if projected.length_squared() > FRAME_PROJECTION_MIN_SQUARED {
            return projected.normalize();
        }
    }
    let upright = Vec3::Y.cross(n);
    if upright.length_squared() > FRAME_PROJECTION_MIN_SQUARED {
        return upright.normalize();
    }
    in_face(run).normalize()
}

struct ElementLook {
    frame: SurfaceFrame,
    /// [`super::schema::Element::run`].
    run: Vec3,
    /// Across its depth (`run × Y`, unit), and its hull's least extent along it: the face its
    /// leaves are laid from.
    depth: (Vec3, f32),
    /// Its substance's visual.
    layer: Layer,
    /// How it draws a break ([`relief::Reliefs`]), `None` bare.
    relief: Option<relief::Field>,
    /// Its substance's exposed linear colour: what a break face shows.
    core: [f32; 3],
}

impl ElementLook {
    fn of(kind: &ConstructionKind, e: usize) -> Self {
        let asset = &kind.asset;
        let element = &asset.elements[e];
        let material = &asset.materials[usize::from(element.material)];
        let registry = crate::substances::SubstanceRegistry::shipped_static();
        let feedback = registry
            .hard(material)
            .expect("an admitted construction's material is a hard substance")
            .feedback;
        let run = element.run();
        let depth = run.cross(Vec3::Y);
        let from = (element.points().iter())
            .map(|p| p.dot(depth))
            .fold(f32::INFINITY, f32::min);
        Self {
            frame: element.surface_frame,
            run,
            depth: (depth, from),
            layer: Layer::of_substance(material),
            relief: kind.relief.of_element(e),
            core: feedback.exposed_linear(),
        }
    }

    /// Element `e`'s breaks where the chunks `drawn` names are drawn together: none for an element
    /// drawn bare.
    fn breaks(
        &self,
        kind: &ConstructionKind,
        e: usize,
        drawn: &dyn Fn(usize) -> bool,
    ) -> relief::Breaks {
        match &self.relief {
            Some(field) => relief::Breaks::of(kind, e, field, drawn),
            None => relief::Breaks::default(),
        }
    }
}

/// A mesh's faces as they are added, each framed in metres (module doc).
#[derive(Debug, Clone, Default, PartialEq)]
struct Faces {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
    packs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

/// A hull face's vertex colour where no coat lies: its surface as its substance draws it.
const UNTINTED: [f32; 4] = [1.0; 4];

/// What a face's vertices show.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Skin {
    /// A hull face, and the coat on it.
    Hull(Option<Cover>),
    /// A cut face: its substance's exposed matter ([`relief`]).
    Core,
}

impl Skin {
    /// A hull face of its substance's own surface.
    const BARE: Self = Self::Hull(None);
}

/// The dressing's tint `field` as the vertex colour carries it: linear RGB, opaque. Refuses a
/// channel outside [0, 1].
fn tint(field: &str, srgb: Vec3) -> Result<[f32; 4], String> {
    crate::vfx::look::fraction_vec3(&srgb)
        .map_err(|expected| format!("{field} must be {expected}; author an sRGB tint"))?;
    Ok(Color::srgb_from_array(srgb.to_array())
        .to_linear()
        .to_f32_array())
}

/// Resolution: the least area of its picture a triangle of a near shape spans, as a share of its own: under it the
/// picture is one streak, whose direction is the noise of the file's rounding.
const NEAR_SHARE_MIN: f32 = 0.01;
/// Resolution: the same of a far shape, which may wear a picture of the whole thing, a tenth as fine as the near
/// one's: a triangle a hand wide still spans 3 mm of it, and the file rounds to a tenth of one.
const FAR_SHARE_MIN: f32 = 0.001;

/// Which way the bark's picture runs to its right over a triangle of drawn wood, unit, and whether it
/// is mirrored there. `corners` are each a place, a normal and a place in the picture. Refuses a
/// triangle with no area, one that turns against its normals, and one that spans less than `share_min` of its own
/// area of the picture.
fn bark_right(
    corners: [(Vec3, Vec3, Vec2); 3],
    share_min: f32,
) -> Result<(Vec3, bool), &'static str> {
    let [(a, na, ua), (b, nb, ub), (c, nc, uc)] = corners;
    let (ab, ac) = (b - a, c - a);
    let out = ab.cross(ac);
    if out.dot(na + nb + nc) <= 0.0 {
        return Err(
            "give it an area, its corners counter-clockwise seen from where their normals point",
        );
    }
    let (to_b, to_c) = (ub - ua, uc - ua);
    // Positive where the picture is mirrored: its v runs down.
    let spanned = to_b.perp_dot(to_c);
    if spanned.abs() < share_min * out.length() {
        return Err("spread it over the bark's picture, a metre of bark for a metre of limb");
    }
    let right = (ab * to_c.y - ac * to_b.y) / spanned;
    Ok((right.normalize(), spanned > 0.0))
}

/// `patch` with its picture's frame at each corner. Refuses a corner whose normal is not unit, what
/// [`bark_right`] refuses at `share_min`, and a corner whose triangles run the picture different ways.
fn framed(patch: &Patch, share_min: f32) -> Result<Surface, String> {
    let corners: Vec<(Vec3, Vec3, Vec2)> = (patch.corners.iter())
        .map(|&(at, normal, uv)| (at.into(), normal.into(), uv.into()))
        .collect();
    if let Some(k) = (corners.iter()).position(|(_, normal, _)| !normal.is_normalized()) {
        return Err(format!("corners[{k}]: author a unit normal"));
    }
    // Per corner: the picture's right, summed over its triangles, and whether it is mirrored.
    let mut frames = vec![(Vec3::ZERO, None); corners.len()];
    for (k, &triangle) in patch.triangles.iter().enumerate() {
        let (right, mirrored) = bark_right(triangle.map(|v| corners[v as usize]), share_min)
            .map_err(|error| format!("triangles[{k}]: {error}"))?;
        for v in triangle {
            let (sum, hand) = &mut frames[v as usize];
            *sum += right;
            if hand
                .replace(mirrored)
                .is_some_and(|other| other != mirrored)
            {
                return Err(format!(
                    "corners[{v}]: the bark is mirrored on one side of it alone; split it"
                ));
            }
        }
    }
    let corners = (corners.into_iter().zip(frames).enumerate())
        .map(|(k, ((at, normal, uv), (sum, hand)))| {
            let (Some(right), Some(mirrored)) =
                (sum.reject_from_normalized(normal).try_normalize(), hand)
            else {
                return Err(format!(
                    "corners[{k}]: its triangles run the bark no one way; split it, or drop one no \
                     triangle names"
                ));
            };
            Ok(Corner {
                at,
                normal,
                tangent: right.extend(if mirrored { -1.0 } else { 1.0 }),
                uv,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(Surface {
        corners,
        triangles: patch.triangles.clone(),
    })
}

/// Refuses a share of the sky where `patch` wears no sheet, and a corner of it past an edge of the one it wears,
/// whose read repeats: it would show what lies at the other edge. A layer has no edge.
fn on_its_sheet(patch: &Patch, wear: Wear) -> Result<(), String> {
    let side_m = match wear.shown {
        Shown::Laid { coat, .. } => coat.sheet_side_m(),
        _ => None,
    };
    let Some(side_m) = side_m else {
        return if patch.skies.is_empty() {
            Ok(())
        } else {
            Err("it wears no sheet, and `_SKY` is read on a sheet alone: leave it out".into())
        };
    };
    let past = |(_, _, uv): &([f32; 3], [f32; 3], [f32; 2])| {
        uv.iter().any(|along| !(0.0..=side_m).contains(along))
    };
    match patch.corners.iter().position(past) {
        Some(k) => Err(format!(
            "corners[{k}]: author its place on the sheet, from 0 to {side_m} m"
        )),
        None => Ok(()),
    }
}

/// The triangles of a convex face of `corners` corners, which run counter-clockwise seen from outside:
/// a fan from the first.
fn fan(corners: usize) -> Vec<[usize; 3]> {
    (2..corners).map(|k| [0, k - 1, k]).collect()
}

impl Faces {
    /// What `patches` draw, each under its name in what it wears, as dark as its shades say and with its share of the
    /// sky in its colour's fourth number: what the view file calls `shape`. Refuses a shape with no triangle, and
    /// what [`on_its_sheet`] and, at `share_min`, [`framed`] refuse, by the patch's name.
    fn wood<'a>(
        shape: &str,
        share_min: f32,
        patches: impl IntoIterator<Item = (&'a str, &'a Patch, Wear)>,
    ) -> Result<Self, String> {
        let mut faces = Self::default();
        for (part, patch, wear) in patches {
            let surface = on_its_sheet(patch, wear)
                .and_then(|()| framed(patch, share_min))
                .map_err(|error| format!("{shape} wood of {part:?}: {error}"))?;
            let first = faces.colors.len();
            faces.worn(&surface, wear);
            for (color, shade) in faces.colors[first..].iter_mut().zip(&patch.shades) {
                (color[..3].iter_mut()).for_each(|channel| *channel *= shade);
            }
            for (color, &sky) in faces.colors[first..].iter_mut().zip(&patch.skies) {
                color[3] = sky;
            }
        }
        if faces.indices.is_empty() {
            return Err(format!("{shape}: draw the tree's wood"));
        }
        Ok(faces)
    }

    /// `surface` in what it is to `wear`, tagged to read no hole.
    fn worn(&mut self, surface: &Surface, wear: Wear) {
        let first = u32::try_from(self.positions.len()).expect("a construction's mesh fits u32");
        for corner in &surface.corners {
            self.positions.push(corner.at.to_array());
            self.normals.push(corner.normal.to_array());
            self.tangents.push(corner.tangent.to_array());
            self.uvs.push(corner.uv.to_array());
            self.packs.push([wear.shown.code(), 0.0]);
            self.colors.push(wear.tint.at(corner.at));
        }
        let triangles = surface.triangles.iter().flatten();
        self.indices.extend(triangles.map(|v| first + v));
    }

    /// One face of outward normal `n`, its corners counter-clockwise seen from outside, drawn with
    /// its element's `look` ([`tangent`]) in `skin`; drawn `offset` from where it is (asset
    /// frame) while framed where it is, so a piece keeps the wall's bricks. `tag` is the hole
    /// lookup's (module doc).
    fn face(
        &mut self,
        n: Vec3,
        corners: &[Vec3],
        look: &ElementLook,
        offset: Vec3,
        (tag, skin): (f32, Skin),
    ) {
        let vertices: Vec<(Vec3, Vec3)> = corners.iter().map(|&p| (p, n)).collect();
        let fan = fan(corners.len());
        self.polygon(n, &vertices, &fan, look, offset, (tag, skin));
    }

    /// One plain face of outward normal `n` where its matter was broken open, its corners
    /// counter-clockwise seen from outside, drawn `offset` back.
    fn cut(&mut self, n: Vec3, corners: &[Vec3], look: &ElementLook, offset: Vec3, tag: f32) {
        let vertices: Vec<(Vec3, Vec3)> = corners.iter().map(|&p| (p, n)).collect();
        self.polygon(
            n,
            &vertices,
            &fan(corners.len()),
            look,
            offset,
            (tag, Skin::Core),
        );
    }

    /// A face of outward normal `n` in its element's `look`: its `vertices` (where drawn, asset
    /// frame, and their normals) joined by `triangles`, drawn `offset` back while framed where they
    /// are drawn. A hull face's picture is framed by [`tangent`]; a cut face is laid out as
    /// `construction_surface.wesl` reads a core face.
    fn polygon(
        &mut self,
        n: Vec3,
        vertices: &[(Vec3, Vec3)],
        triangles: &[[usize; 3]],
        look: &ElementLook,
        offset: Vec3,
        (tag, skin): (f32, Skin),
    ) {
        let bare = look.layer;
        let (shown, frame) = match skin {
            Skin::Hull(Some(Cover { visual: coat, .. })) => {
                (Shown::Laid { coat, bare }, SurfaceFrame::Upright)
            }
            Skin::Hull(None) => (Shown::Laid { coat: bare, bare }, look.frame),
            Skin::Core => (Shown::Break(bare), look.frame),
        };
        let t = tangent(n, frame, look.run);
        let b = n.cross(t);
        let first = u32::try_from(self.positions.len()).expect("a construction's mesh fits u32");
        for &(p, normal) in vertices {
            self.positions.push((p - offset).to_array());
            self.normals.push(normal.to_array());
            self.tangents.push(t.extend(1.0).to_array());
            self.packs.push([shown.code(), tag]);
            match skin {
                Skin::Hull(cover) => {
                    let (from, colour) = match cover {
                        Some(cover) => (cover.from, Vec3::ONE.extend(cover.end_m).to_array()),
                        None => (Vec2::ZERO, UNTINTED),
                    };
                    let Vec2 { x, y } = Vec2::new(p.dot(t), p.dot(b)) - from;
                    self.uvs.push([x, -y]);
                    self.colors.push(colour);
                }
                Skin::Core => {
                    let (depth, from) = look.depth;
                    self.uvs.push([p.dot(look.run), p.y]);
                    let core = Vec3::from_array(look.core).extend(p.dot(depth) - from);
                    self.colors.push(core.to_array());
                }
            }
        }
        let triangles = triangles.iter().flatten();
        self.indices
            .extend(triangles.map(|&v| first + u32::try_from(v).expect("within the mesh")));
    }

    /// Element `e`'s hull faces in its `look`, its original exterior coated.
    fn element(&mut self, kind: &ConstructionKind, e: usize, look: &ElementLook) {
        for (n, corners) in hull_faces(&kind.asset.elements[e].points()) {
            let skin = hull_skin(kind, e, n, &corners);
            self.face(n, &corners, look, Vec3::ZERO, (0.0, skin));
        }
    }

    /// Law chunk `c`'s hull in its element's `look`, drawn `offset` back, its faces tagged `tag`
    /// (module doc), its original exterior coated, relieved beside its element's `breaks`
    /// ([`relief`]).
    fn chunk(
        &mut self,
        kind: &ConstructionKind,
        c: usize,
        look: &ElementLook,
        (offset, tag): (Vec3, f32),
        breaks: &relief::Breaks,
    ) {
        match &look.relief {
            Some(field) if !breaks.is_empty() => {
                field.chunk(self, kind, c, look, (offset, tag), breaks);
            }
            _ => self.hull(kind, c, look, (offset, tag)),
        }
    }

    /// Law chunk `c`'s bare hull faces in its element's `look`, drawn `offset` back and tagged
    /// `tag`, its original exterior coated.
    fn hull(
        &mut self,
        kind: &ConstructionKind,
        c: usize,
        look: &ElementLook,
        (offset, tag): (Vec3, f32),
    ) {
        let e = usize::from(kind.layout.element_of[c]);
        for (n, corners) in kind.layout.blocks[c].faces() {
            let skin = hull_skin(kind, e, n, &corners);
            self.face(n, &corners, look, offset, (tag, skin));
        }
    }

    /// `other`'s faces after these, drawn `offset` back and tagged `tag`.
    fn placed(&mut self, other: &Faces, (offset, tag): (Vec3, f32)) {
        let first = self.positions.len();
        self.append(other);
        for at in &mut self.positions[first..] {
            *at = (Vec3::from_array(*at) - offset).to_array();
        }
        for pack in &mut self.packs[first..] {
            pack[1] = tag;
        }
    }

    /// `other`'s faces after these.
    fn append(&mut self, other: &Faces) {
        let first = u32::try_from(self.positions.len()).expect("a construction's mesh fits u32");
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.tangents.extend_from_slice(&other.tangents);
        self.uvs.extend_from_slice(&other.uvs);
        self.packs.extend_from_slice(&other.packs);
        self.colors.extend_from_slice(&other.colors);
        self.indices
            .extend(other.indices.iter().map(|&v| first + v));
    }

    /// `kite` under `tint`, as dark as its shades say, drawn once, as its material culls no side, `offset`
    /// back and tagged to read no hole; its UV is its place in the twig picture.
    fn kite(&mut self, kite: &Kite, tint: [f32; 4], offset: Vec3) {
        let n = Kite::normal(&kite.corners).expect("an admitted kite is flat");
        // Any unit tangent of its plane: the vertex stage reads the instance's scale off it, and a
        // twig wears no normal map.
        let t = n.any_orthonormal_vector();
        let first = u32::try_from(self.positions.len()).expect("a construction's mesh fits u32");
        let [r, g, b, a] = tint;
        for ((corner, uv), shade) in kite.corners.into_iter().zip(kite.uv).zip(kite.shades) {
            self.positions.push((corner - offset).to_array());
            self.normals.push(n.to_array());
            self.tangents.push(t.extend(1.0).to_array());
            self.uvs.push(uv);
            self.packs.push([Shown::Twig.code(), 0.0]);
            self.colors.push([r * shade, g * shade, b * shade, a]);
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.packs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// What a hull face of element `e`, outward `n` through `corners`, wears: on original exterior its part's
/// coat, else its substance's own surface.
fn hull_skin(kind: &ConstructionKind, e: usize, n: Vec3, corners: &[Vec3]) -> Skin {
    (kind.dressing().coats[e].iter())
        .find(|(plane, _)| on_plane(*plane, n, corners))
        .map_or(Skin::BARE, |(_, cover)| Skin::Hull(Some(*cover)))
}

/// A whole construction's mesh in its own frame at authored size (module doc): every element, or the
/// near shape of a kind drawn in limbs.
pub(crate) fn mesh(kind: &ConstructionKind) -> Mesh {
    if let Some(limbs) = kind.dressing().limbs() {
        return limbs.whole(limbs.wood.near());
    }
    let mut faces = Faces::default();
    for e in 0..kind.layout.element_blocks.len() {
        faces.element(kind, e, &ElementLook::of(kind, e));
    }
    faces.mesh()
}

impl Limbs {
    /// Every kite they hold, under its vertex colour.
    fn kites(&self) -> impl Iterator<Item = (&Kite, [f32; 4])> {
        (self.twigs.iter()).flat_map(|twigs| twigs.kites.iter().map(move |kite| (kite, twigs.tint)))
    }

    /// `wood`, one of their shapes, under every kite.
    fn whole(&self, mut wood: Faces) -> Mesh {
        for (kite, tint) in self.kites() {
            wood.kite(kite, tint, Vec3::ZERO);
        }
        wood.mesh()
    }

    /// What `kind`, whose limbs these are, draws of the law chunks `tags` gives a hole tag, one entry a
    /// chunk, about the origin `fallen` of a fallen piece or where they stand: their wood
    /// ([`Wood::part`]) and the kites that grow from them.
    fn broken(&self, kind: &ConstructionKind, tags: &[Option<f32>], fallen: Option<Vec3>) -> Mesh {
        let mut faces = self.wood.part(kind, tags, fallen);
        for (kite, tint) in (self.kites()).filter(|(kite, _)| tags[kite.owner].is_some()) {
            faces.kite(kite, tint, fallen.unwrap_or(Vec3::ZERO));
        }
        faces.mesh()
    }
}

/// The shapes a kind drawn in limbs draws while it stands whole, on its [`View`], whose `Mesh3d` is one of
/// them ([`select_shapes`]).
#[derive(Component, Debug, Clone)]
pub(crate) struct Shapes {
    near: Handle<Mesh>,
    /// Each with its [`Far::gap_m`], from the finest to the coarsest.
    far: Vec<(f32, Handle<Mesh>)>,
    /// The box of what the near one draws, construction frame, `(min, max)`.
    bounds: (Vec3, Vec3),
}

impl Shapes {
    /// Those of `kind`, whose [`mesh`] is `near`; `None` for a kind that draws one at every distance.
    pub(crate) fn of(
        kind: &ConstructionKind,
        near: &Handle<Mesh>,
        meshes: &mut Assets<Mesh>,
    ) -> Option<Self> {
        let limbs = kind.dressing().limbs()?;
        let wood = &limbs.wood;
        if wood.far.is_empty() {
            return None;
        }
        let bark = wood.near().positions;
        let bark = bark.iter().map(|&at| Vec3::from_array(at));
        let kites = (limbs.kites()).flat_map(|(kite, _)| kite.corners);
        Some(Self {
            near: near.clone(),
            far: (wood.far.iter())
                .map(|far| (far.gap_m, meshes.add(limbs.whole(far.faces.clone()))))
                .collect(),
            bounds: bounds(bark.chain(kites)),
        })
    }

    /// The one to draw for `view` from `eye`, construction frame: the coarsest whose gap fits the view's
    /// budget at the nearest point of the box.
    fn seen(&self, view: ViewProfile, eye: Vec3) -> &Handle<Mesh> {
        let (lo, hi) = self.bounds;
        let nearest_m = eye.distance(eye.clamp(lo, hi));
        (self.far.iter().rev())
            .find(|(gap_m, _)| nearest_m >= view.switch_distance_m(*gap_m, 0.0))
            .map_or(&self.near, |(_, mesh)| mesh)
    }
}

/// Per element, the faces a construction last drew of it and what it drew them from: `None` for
/// the whole element, else whether each of its chunks stood. Its faces read nothing else of the
/// shape, so a redraw rebuilds only the elements whose entry moved ([`broken_mesh`]).
#[derive(Default)]
pub(crate) struct Sections(Vec<Option<(Option<Vec<bool>>, Faces)>>);

/// A broken construction's mesh in its own frame at authored size: every whole element's hull, and
/// every standing chunk of each swapped element its hull, so a chunk turned to dust or fallen is a
/// hole; the crown drawn with the matter that owns it. `sections` holds what the last draw of this
/// construction drew; only an element whose drawn chunks moved is rebuilt. A kind drawn in limbs
/// keeps none: its wood is put together from what its kind holds ([`Limbs::broken`]).
pub(crate) fn broken_mesh(kind: &ConstructionKind, shape: &Shape, sections: &mut Sections) -> Mesh {
    let standing = |c: usize| shape.fate[c] == Fate::Standing;
    if let Some(limbs) = kind.dressing().limbs() {
        let tags: Vec<Option<f32>> = (0..kind.layout.chunks.len())
            .map(|c| standing(c).then_some((c + 1) as f32))
            .collect();
        return limbs.broken(kind, &tags, None);
    }
    sections
        .0
        .resize_with(kind.layout.element_blocks.len(), || None);
    let mut faces = Faces::default();
    for (e, section) in sections.0.iter_mut().enumerate() {
        let drawn = shape.swapped[e].then(|| kind.layout.chunks_of(e).map(standing).collect());
        if section.as_ref().is_none_or(|(was, _)| *was != drawn) {
            let look = ElementLook::of(kind, e);
            let mut own = Faces::default();
            match &drawn {
                None => own.element(kind, e, &look),
                Some(_) => {
                    let breaks = look.breaks(kind, e, &standing);
                    for c in kind.layout.chunks_of(e).filter(|&c| standing(c)) {
                        own.chunk(kind, c, &look, (Vec3::ZERO, (c + 1) as f32), &breaks);
                    }
                }
            }
            *section = Some((drawn, own));
        }
        let (_, own) = section.as_ref().expect("every element was drawn above");
        faces.append(own);
    }
    faces.mesh()
}

/// A fallen group's mesh, its chunks' hulls and their share of the crown about `origin` (asset frame),
/// framed where they stood, the `k`-th chunk's faces tagged `k + 1` (module doc).
pub(crate) fn piece_mesh(kind: &ConstructionKind, chunks: &[u16], origin: Vec3) -> Mesh {
    if let Some(limbs) = kind.dressing().limbs() {
        let mut tags = vec![None; kind.layout.chunks.len()];
        for (k, &c) in chunks.iter().enumerate() {
            tags[usize::from(c)] = Some((k + 1) as f32);
        }
        return limbs.broken(kind, &tags, Some(origin));
    }
    let mut faces = Faces::default();
    let together = |c: usize| chunks.iter().any(|&o| usize::from(o) == c);
    let mut elements = BTreeMap::new();
    for (k, &c) in chunks.iter().enumerate() {
        let c = usize::from(c);
        let e = usize::from(kind.layout.element_of[c]);
        let (look, breaks) = elements.entry(e).or_insert_with(|| {
            let look = ElementLook::of(kind, e);
            let breaks = look.breaks(kind, e, &together);
            (look, breaks)
        });
        faces.chunk(kind, c, look, (origin, (k + 1) as f32), breaks);
    }
    faces.mesh()
}

/// The hole table a construction's material binds (module doc): one header per law chunk, the
/// standing ones' holes and hulls. `None` when no standing chunk shows a hole.
pub(crate) fn hole_table(
    kind: &ConstructionKind,
    shape: &Shape,
    holes: &[Vec<Hole>],
) -> Option<Vec<Vec4>> {
    let standing = (0..kind.layout.chunks.len())
        .map(|c| (shape.fate.get(c) == Some(&Fate::Standing)).then_some(c));
    table(kind, standing, holes, Vec3::ZERO)
}

/// The hole table a fallen piece's material binds (module doc): one header per chunk of the piece,
/// in its order, their holes and hulls drawn `origin` back as [`piece_mesh`] draws them. `None`
/// when none of its chunks shows a hole.
pub(crate) fn piece_hole_table(
    kind: &ConstructionKind,
    chunks: &[u16],
    holes: &[Vec<Hole>],
    origin: Vec3,
) -> Option<Vec<Vec4>> {
    let chunks = chunks.iter().map(|&c| Some(usize::from(c)));
    table(kind, chunks, holes, origin)
}

/// A hole table (the layout is `assets/shaders/construction_holes.wesl`'s), mesh-local metres: one
/// header per slot, a slot being a face tag − 1 that names the law chunk it draws, or none; then
/// each named chunk's [`laid`], its holes, [`HOLES_PER_CHUNK`] at most, and its hull's planes, all drawn
/// `offset` back from the asset frame. `None` when no named chunk shows a hole.
///
/// A chunk is drawn open where it is cut itself, as rounds and sight meet it. But what coats a wall comes off
/// farther than the hole ([`coat_off_m`]), so the holes of every chunk about it, standing or gone, take off its coat
/// ([`COAT_ONLY`]): one that came off stays off when the chunk with the hole falls. Its own come first, and one that
/// several chunks hold counts once.
///
/// A tree's bark stands off its chunk's hull, to either side of it. There each plane lies where the
/// chunk's drawn wood ends that way, and a hole that opens on the hull opens on the bark
/// ([`Solid::through`]). A chunk that draws no wood of its own there shows no hole ([`wood`]). Nor does a
/// tree draw the wall between two chunks drawn together, and what lies behind it is the inside of its
/// bark: the plane there is left out, and the other's holes follow its own, so a round's channel runs on
/// into the dark. One through both is then seen through from neither side.
fn table(
    kind: &ConstructionKind,
    slots: impl ExactSizeIterator<Item = Option<usize>>,
    holes: &[Vec<Hole>],
    offset: Vec3,
) -> Option<Vec<Vec4>> {
    let layout = &kind.layout;
    let cut = kind.dressing().limbs().map(|limbs| &limbs.wood.cut);
    let slots: Vec<Option<usize>> = slots.collect();
    let headers = slots.len();
    let mut table = vec![Vec4::ZERO; headers];
    let hull = |c: usize| -> Vec<(Vec3, f32)> {
        (layout.blocks[c].planes.iter())
            .map(|&(n, o)| (n, o - n.dot(offset)))
            .collect()
    };
    // Empty for a chunk of a kind not drawn in limbs, whose hull is what is drawn.
    let wood = |c: usize| -> Vec<Vec3> {
        (cut.into_iter().flat_map(|cut| cut.drawn(c)))
            .map(|p| p - offset)
            .collect()
    };
    let all: Vec<(usize, Hole, Solid)> = (holes.iter().enumerate())
        .flat_map(|(c, holes)| holes.iter().map(move |hole| (c, *hole)))
        .map(|(c, hole)| (c, hole, hole.solid(kind.baked_centroid(c) - offset)))
        .collect();
    for (slot, &c) in slots.iter().enumerate() {
        let Some(c) = c else {
            continue;
        };
        let (planes, laid) = (hull(c), laid(kind, c, offset));
        let grained = laid[3] == Vec4::ZERO;
        // Its own first.
        let mut about: Vec<&(usize, Hole, Solid)> = (all.iter())
            .filter(|(of, _, solid)| {
                *of == c || solid.near(&planes, coat_off_m(solid.back as f32, grained))
            })
            .collect();
        about.sort_by_key(|(of, ..)| *of != c);
        if about.is_empty() {
            continue;
        }
        let drawn = wood(c);
        if cut.is_some() && drawn.is_empty() {
            continue;
        }
        // The chunks it hides a wall with, and where it meets each. A joint's centroid lies inside the
        // face it joins, so on no other plane of the hull.
        let beside: Vec<(usize, Vec3)> = (cut.into_iter())
            .flat_map(|cut| layout.joints.iter().map(move |joint| (cut, joint)))
            .filter_map(|(cut, joint)| {
                let beside = match joint.b {
                    Side::Chunk(b) if joint.a == c => b,
                    Side::Chunk(b) if b == c => joint.a,
                    _ => return None,
                };
                (slots.contains(&Some(beside)) && cut.walled(c, beside))
                    .then_some((beside, joint.centroid - offset))
            })
            .collect();
        let open: Vec<Vec4> = (planes.iter())
            .filter(|&&(n, o)| {
                !(beside.iter()).any(|(_, at)| (n.dot(*at) - o).abs() < CRACK_FACE_TOLERANCE_M)
            })
            .map(|&(n, o)| n.extend(farthest(&drawn, n).unwrap_or(o)))
            .collect();
        let mut shown: Vec<(usize, Hole, [Vec4; 3])> = Vec::new();
        for &(of, hole, solid) in about {
            if shown.len() == HOLES_PER_CHUNK {
                break;
            }
            let (solid, opens) = if beside.iter().any(|&(b, _)| b == of) {
                (solid.through(&wood(of)), true)
            } else if of == c || cut.is_none() {
                (solid.through(&drawn), of == c)
            } else {
                continue; // A tree's wood shows no hole across a wall that is drawn.
            };
            let centroid = kind.baked_centroid(of);
            if !(shown.iter())
                .any(|(b, other, _)| hole.same(centroid, other, kind.baked_centroid(*b)))
            {
                shown.push((of, hole, records(solid, opens)));
            }
        }
        if shown.is_empty() {
            continue;
        }
        table[slot] = Vec4::new(
            table.len() as f32,
            shown.len() as f32,
            open.len() as f32,
            0.0,
        );
        table.extend(laid);
        table.extend(shown.into_iter().flat_map(|(.., records)| records));
        table.extend(open);
    }
    (table.len() > headers).then_some(table)
}

/// How far the points `drawn` reach along `n`; `None` for none.
fn farthest(drawn: &[Vec3], n: Vec3) -> Option<f32> {
    drawn.iter().map(|p| n.dot(*p)).reduce(f32::max)
}

/// How far past the edge of a hole `radius` wide its wall's coat is off at most (`construction_coat.wesl`), farther
/// along the grain of what has one (`construction_holes.wesl`).
fn coat_off_m(radius: f32, grained: bool) -> f32 {
    let look = crate::vfx::construction_coat();
    // Its noise, in [-1, 1], counts twice: as it wears, and finer.
    let off = look.struck * radius.powf(2.0 / 3.0) * (1.0 + 2.0 * look.ragged);
    if grained {
        (radius + off) * crate::vfx::construction_holes().splinter_long - radius
    } else {
        off
    }
}

/// What chunk `c` is laid of, its places `offset` back from the asset frame, as `Laid` in
/// `construction_torn.wesl` states it: brickwork in the units of its visual, all else along its grain.
fn laid(kind: &ConstructionKind, c: usize, offset: Vec3) -> [Vec4; 5] {
    let e = usize::from(kind.layout.element_of[c]);
    let look = ElementLook::of(kind, e);
    let (depth, face) = look.depth;
    let material = &kind.asset.materials[usize::from(kind.asset.elements[e].material)];
    let units = crate::substances::SubstanceRegistry::shipped_static()
        .visual(material)
        .and_then(relief::units);
    let (run, phase, cell, headers) = match (units, look.frame) {
        (Some(units), _) => {
            let [course, head, leaf] = [&units.course_m, &units.head_m, &units.leaf_m].map(|m| m.0);
            let cell = Vec4::new(head, course, leaf, units.stagger.0);
            (
                look.run,
                units.course_phase_m.0,
                cell,
                units.headers_every.0,
            )
        }
        (None, SurfaceFrame::Grain(grain)) => (Vec3::from_array(grain), 0.0, Vec4::ZERO, 0),
        (None, SurfaceFrame::Upright) => (look.run, 0.0, Vec4::ZERO, 0),
    };
    let run = run.normalize();
    let into = (depth - run * depth.dot(run))
        .try_normalize()
        .unwrap_or_else(|| run.any_orthonormal_vector());
    let up = into.cross(run);
    [
        run.extend(run.dot(offset)),
        up.extend(up.dot(offset) - phase),
        into.extend(into.dot(offset) - face),
        cell,
        Vec3::from_array(look.core).extend(headers as f32),
    ]
}

/// Added in the table to how a hole was made, where it is cut in a chunk beside the one it is written for and takes
/// off that one's coat alone.
const COAT_ONLY: usize = 3;

/// A hole as the table holds it: `(start, front)`, `(axis, length)`, `(flares, slope, back, how it was made)`; and
/// whether it `opens` the chunk it is written for, or is [`COAT_ONLY`] there.
fn records(hole: Solid, opens: bool) -> [Vec4; 3] {
    let start = hole.from + hole.axis * hole.opens;
    let made = match hole.made {
        Made::Bored => 0.0,
        Made::Blind => 1.0,
        Made::Thrown => 2.0,
    };
    [
        start.as_vec3().extend(hole.front as f32),
        (hole.axis.as_vec3()).extend((hole.ends - hole.opens) as f32),
        Vec4::new(
            (hole.flares - hole.opens) as f32,
            hole.slope as f32,
            hole.back as f32,
            if opens { made } else { made + COAT_ONLY as f32 },
        ),
    ]
}

/// Resolution: skip numerically unresolved contact edges (m) before normalizing their direction.
const CRACK_EDGE_MIN_M: f32 = 1e-4;
/// Resolution: plane-membership allowance (m) for independently reconstructed f32 element and
/// joint faces.
const CRACK_FACE_TOLERANCE_M: f32 = 1e-3;

/// Crack strips as they are added, and the one vertex layout they are drawn in.
#[derive(Default)]
struct Strips {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Strips {
    /// A strip along `p → q` on the face whose outward normal is `out`.
    fn add(&mut self, (p, q): (Vec3, Vec3), out: Vec3, look: &crate::vfx::ConstructionCracks) {
        let side = out.cross((q - p).normalize()) * look.half_width_m;
        let lift = out * look.standoff_m;
        let first = self.positions.len() as u32;
        for corner in [p - side, q - side, q + side, p + side] {
            self.positions.push((corner + lift).to_array());
            self.normals.push(out.to_array());
        }
        // `side` is `out × along`: p − side → q − side → q + side turns about `out`.
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// The cracks a broken construction shows, in its frame at authored size: for every cracked joint between
/// two standing chunks, a dark strip along each edge of their shared face that lies on a bounding
/// plane of the first chunk's element, where the crack opens to the element's surface, drawn
/// where [`broken_mesh`] draws that edge ([`relief`]), and in a kind drawn in limbs along each edge
/// where the wall between the two meets the bark; and only where the `holes` of the two leave matter to
/// part. `None` when no crack shows.
pub(crate) fn crack_mesh(
    kind: &ConstructionKind,
    shape: &Shape,
    holes: &[Vec<Hole>],
    look: &crate::vfx::ConstructionCracks,
) -> Option<Mesh> {
    let layout = &kind.layout;
    let standing = |c: usize| shape.fate[c] == Fate::Standing;
    let cut = kind.dressing().limbs().map(|limbs| &limbs.wood.cut);
    let mut relieved = BTreeMap::new();
    let mut strips = Strips::default();
    for (j, joint) in layout.joints.iter().enumerate() {
        let Side::Chunk(b) = joint.b else {
            continue;
        };
        if !shape.cracked[j]
            || shape.fate[joint.a] != Fate::Standing
            || shape.fate[b] != Fate::Standing
        {
            continue;
        }
        let mut gone = Vec::new();
        for c in [joint.a, b] {
            let Some(holes) = holes.get(c).filter(|holes| !holes.is_empty()) else {
                continue;
            };
            let drawn: Vec<Vec3> = (cut.into_iter().flat_map(|cut| cut.drawn(c))).collect();
            let solid = |hole: &Hole| hole.solid(kind.baked_centroid(c)).through(&drawn);
            gone.extend(holes.iter().map(solid));
        }
        let mut add = |(p, q): (Vec3, Vec3), out: Vec3| {
            let long = p.distance(q);
            let way = (q - p) / long;
            for left in hole::left(&gone, p, way, (0.0, f64::from(long))) {
                let at = |end: hole::End| p + way * end.at as f32;
                strips.add((at(left.enters), at(left.leaves)), out, look);
            }
        };
        if let Some(cut) = cut {
            for (edge, out) in cut.rims(joint.a, b) {
                add(edge, out);
            }
            continue;
        }
        let face_a = layout.blocks[joint.a].face_on(joint.centroid, joint.normal);
        let face_b = layout.blocks[b].face_on(joint.centroid, joint.normal);
        let polygon = clip_polygon(&face_a, &face_b, joint.normal);
        let e = usize::from(layout.element_of[joint.a]);
        for k in 0..polygon.len() {
            let (p, q) = (polygon[k], polygon[(k + 1) % polygon.len()]);
            if p.distance(q) < CRACK_EDGE_MIN_M {
                continue;
            }
            for &(out, offset) in &layout.element_blocks[e].planes {
                let on = |x: Vec3| (out.dot(x) - offset).abs() < CRACK_FACE_TOLERANCE_M;
                if !(on(p) && on(q)) {
                    continue;
                }
                let relieved = relieved.entry(e).or_insert_with(|| {
                    (kind.relief.of_element(e))
                        .map(|field| (field, relief::Breaks::of(kind, e, &field, &standing)))
                });
                let line = match relieved {
                    Some((field, breaks)) => field.line(kind, e, breaks, (p, q)),
                    None => vec![p, q],
                };
                for pair in line.windows(2) {
                    add((pair[0], pair[1]), out);
                }
            }
        }
    }
    (!strips.indices.is_empty()).then(|| strips.mesh())
}

/// A construction's drawn child: the entity the scatter gave the construction's mesh and material, at the
/// authored size under its root.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct View;

/// The materials the breaks' view draws in.
#[derive(Resource, Clone)]
pub(crate) struct Look {
    /// Every construction's but those of `own` ([`crate::construction_surface::material`]).
    pub(crate) surface: Handle<ConstructionMaterial>,
    /// Those of the kinds drawn in limbs, by what they bring ([`crate::construction_surface::own`]).
    pub(crate) own: BTreeMap<OwnSurface, Handle<ConstructionMaterial>>,
    /// [`crack_material`].
    pub(crate) cracks: Handle<StandardMaterial>,
    /// [`joinery::glass`].
    pub(crate) glass: Handle<joinery::GlassMaterial>,
}

impl Look {
    /// What every construction and fallen piece of `kind` wears while it shows no hole.
    pub(crate) fn worn_by(&self, kind: &ConstructionKind) -> &Handle<ConstructionMaterial> {
        match kind.dressing().brings() {
            None => &self.surface,
            Some(brings) => (self.own.get(brings))
                .expect("the scatter makes the surface every kind of its map brings"),
        }
    }
}

/// The cracks' material: unlit near-black, the shadow inside an opened seam.
pub(crate) fn crack_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb_from_array(crate::vfx::construction_cracks().color_srgb.to_array()),
        unlit: true,
        ..default()
    }
}

/// What the warm-up draws of the constructions.
#[derive(bevy::ecs::system::SystemParam)]
struct Specimens<'w, 's> {
    look: Option<Res<'w, Look>>,
    placed: Query<'w, 's, &'static Mesh3d, With<MeshMaterial3d<ConstructionMaterial>>>,
    surfaces: ResMut<'w, Assets<ConstructionMaterial>>,
}

impl Specimens<'_, '_> {
    /// Under the warm-up's `rig`: a placed mesh in the shared surface, in each that a kind brings, and in a
    /// [`holed`] copy of every one that is opaque, since the others have its pipelines already; one crack
    /// strip; and one pane.
    /// [`Faces::mesh`] and [`Strips::mesh`] give every construction, whole or broken, a fallen piece, a half and
    /// every crack the vertex layouts drawn here.
    fn spawn(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, rig: Entity) {
        let Some(look) = &self.look else {
            return; // This world was built without constructions to draw.
        };
        let Some(Mesh3d(placed)) = self.placed.iter().next() else {
            return; // The map places no construction.
        };
        let group = warm_up::group(commands, rig, VisualScope::WORLD_SOLID);
        for surface in [&look.surface].into_iter().chain(look.own.values()) {
            warm_up::show(commands, group, placed, surface);
            let worn = (self.surfaces.get(surface)).expect("`Look` holds its surfaces' handles");
            if worn.base.alpha_mode == AlphaMode::Opaque {
                let holed = holed(worn, worn.extension.holes.clone());
                let holed = self.surfaces.add(holed);
                warm_up::show(commands, group, placed, &holed);
            }
        }
        let mut strips = Strips::default();
        strips.add(
            (Vec3::ZERO, Vec3::X),
            Vec3::Y,
            crate::vfx::construction_cracks(),
        );
        let strips = meshes.add(strips.mesh());
        warm_up::show(commands, group, &strips, &look.cracks);
        let pane = meshes.add(joinery::specimen());
        let panes = warm_up::group(commands, rig, joinery::GLASS_SCOPE);
        warm_up::show(commands, panes, &pane, &look.glass);
    }
}

/// Put the [`Specimens`] under the warm-up's rig, casting as the live ones do.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    mut specimens: Specimens,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    specimens.spawn(&mut commands, &mut meshes, add.entity);
}

/// What a construction shows: the record presented up to the presentation clock.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(ShownOnPieces)]
pub(crate) struct ShownShape(pub(crate) Shape);

/// The law chunks of a construction its shown pieces draw ([`show_pieces`]); it draws every other
/// fallen chunk itself, where it stood ([`drawn_shape`]).
#[derive(Component, Clone, Debug, Default, PartialEq)]
struct ShownOnPieces(BTreeSet<usize>);

/// The shape a construction draws itself: its shown shape, with each fallen chunk that no shown
/// piece draws yet still standing.
fn drawn_shape(shown: &Shape, on_pieces: &ShownOnPieces) -> Shape {
    let mut drawn = shown.clone();
    for (c, fate) in drawn.fate.iter_mut().enumerate() {
        if *fate == Fate::Fallen && !on_pieces.0.contains(&c) {
            *fate = Fate::Standing;
        }
    }
    drawn
}

/// The holes a construction shows, per law chunk in record order, presented with its [`ShownShape`].
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub(crate) struct ShownHoles(pub(crate) Vec<Vec<Hole>>);

/// A broken construction view's cracks' child and the sections its mesh was drawn from. The view's
/// own mesh lives in its `Mesh3d` alone: a replaced or removed handle frees the old asset.
#[derive(Component)]
struct OwnMesh {
    cracks: Option<Entity>,
    sections: Sections,
}

/// Present the record up to the presentation clock ([`PresentationClock`]: the interpolation cursor on a
/// replica, the sim tick elsewhere), so a break appears when the round that made it is drawn
/// arriving (ADR-0037), and redraw every construction whose shown shape moved. The rubble of each
/// crushed chunk starts to run out here ([`Raising`]). Small rubble and the sounds of it are told what broke
/// ([`crumbs::BreakShown`]).
fn present_record(
    record: Res<Record>,
    clock: Res<PresentationClock>,
    mut presented: Local<(u32, usize, usize)>,
    mut constructions: Query<
        (
            Entity,
            &MapInstance,
            &Breakage,
            Option<&mut ShownShape>,
            Option<&mut ShownHoles>,
        ),
        Without<Piece>,
    >,
    mut breaks: MessageWriter<crumbs::BreakShown>,
    mut rubble: Raising,
    mut commands: Commands,
) {
    let reset = presented.0 != record.generation;
    if reset {
        for (_, _, breakage, shown, holes) in &mut constructions {
            if let Some(mut shown) = shown {
                shown.0 = Shape::intact(&breakage.kind.layout);
            }
            if let Some(mut holes) = holes {
                holes.set_if_neq(ShownHoles::default());
            }
        }
        rubble.clear();
        *presented = (record.generation, 0, 0);
    }
    assert!(
        record.entries.len() >= presented.2,
        "a construction record never shrinks within its generation"
    );
    presented.2 = record.entries.len();
    let due = record.entries[presented.1..]
        .iter()
        .take_while(|entry| {
            clock
                .since(entry.tick)
                .is_some_and(|elapsed| elapsed >= 0.0)
        })
        .count();
    if due == 0 {
        return;
    }
    let mut events: BTreeMap<u16, Vec<(Event, u32)>> = BTreeMap::new();
    for entry in &record.entries[presented.1..presented.1 + due] {
        events
            .entry(entry.construction)
            .or_default()
            .push((entry.event, entry.tick));
    }
    presented.1 += due;
    for (root, identity, breakage, shown, shown_holes) in &mut constructions {
        let Some(events) = events.remove(&identity.ordinal) else {
            continue;
        };
        let mut shape = shown.as_ref().map_or_else(
            || Shape::intact(&breakage.kind.layout),
            |shown| shown.0.clone(),
        );
        let mut holes = shown_holes.as_ref().map_or_else(
            || ShownHoles(vec![Vec::new(); shape.fate.len()]),
            |holes| (*holes).clone(),
        );
        holes.0.resize(shape.fate.len(), Vec::new());
        for (event, tick) in events {
            let gives = gives(&shape, event, &breakage.kind.layout);
            shape.apply(event, &breakage.kind.layout);
            let age_ticks = clock
                .since(tick)
                .expect("an entry is due only once the clock has passed its tick");
            let mut tell = |broke| {
                breaks.write(crumbs::BreakShown {
                    construction: root,
                    broke,
                    age_ticks,
                });
            };
            (gives.into_iter())
                .map(|(j, gave)| crumbs::Broke::Joint(j, gave))
                .for_each(&mut tell);
            match event {
                Event::Crushed(c, lay, level) => {
                    let pose = lay.pose().expect(
                        "no authority writes a lay with no turn, and admission refuses one",
                    );
                    let c = usize::from(c);
                    let rises = rubble.raise(&breakage.crush(c, lay), level, tick);
                    tell(crumbs::Broke::Chunk(c, pose.to_isometry(), rises));
                }
                Event::Dust(c, left) => tell(crumbs::Broke::Dust(
                    usize::from(c),
                    Vec3::from(left.map(f32::from)),
                )),
                Event::Hole(c, hole) => {
                    let c = usize::from(c);
                    if !crumbs::long_ago(age_ticks) {
                        let (kind, centroid) = (&breakage.kind, breakage.kind.baked_centroid(c));
                        let solid = |hole: &Hole| hole.solid(centroid);
                        let before: Vec<Solid> = holes.0[c].iter().map(solid).collect();
                        let took = solid(&hole).takes(&kind.layout.blocks[c], &before);
                        if let Some(took) = took {
                            tell(crumbs::Broke::Hole(c, hole, took));
                        }
                    }
                    holes.0[c].push(hole);
                }
                Event::Wear(_) | Event::Crack(_) | Event::Separate(_) => {}
            }
        }
        shape.derive_departures(&breakage.kind.layout, &breakage.live, breakage.construction);
        match shown {
            Some(mut shown) => {
                shown.set_if_neq(ShownShape(shape));
            }
            None => {
                commands.entity(root).insert(ShownShape(shape));
            }
        }
        match shown_holes {
            Some(mut shown) => {
                shown.set_if_neq(holes);
            }
            None => {
                commands.entity(root).insert(holes);
            }
        }
    }
    assert!(
        events.is_empty(),
        "a construction record names only constructions this map places: {:?}",
        events.keys().collect::<Vec<_>>()
    );
}

/// The baked joints `event` opens or parts in `shape`, and how each gives: its own, or every one its
/// spent chunk still held shut. A joint is open once it has cracked or a chunk of it is spent.
fn gives(shape: &Shape, event: Event, layout: &Layout) -> Vec<(usize, Gave)> {
    let spent = |c: usize| shape.fate[c] == Fate::Dust;
    let whole = |j: usize| {
        let joint = &layout.joints[j];
        !(spent(joint.a) || matches!(joint.b, Side::Chunk(b) if spent(b)))
    };
    let shut = |j: usize| whole(j) && !shape.cracked[j];
    let own = |j| match layout.recorded(j) {
        Recorded::Baked(j) => Some(j),
        Recorded::Foot(_) => None,
    };
    match event {
        Event::Crack(j) => (own(j).into_iter())
            .filter(|&j| shut(j))
            .map(|j| (j, Gave::Cracked))
            .collect(),
        Event::Separate(j) => (own(j).into_iter())
            .filter(|&j| whole(j) && !shape.separated[j])
            .map(|j| match shut(j) {
                true => (j, Gave::Parted),
                false => (j, Gave::PartedLater),
            })
            .collect(),
        Event::Dust(c, _) | Event::Crushed(c, ..) => {
            let c = usize::from(c);
            let of = |&j: &usize| {
                let joint = &layout.joints[j];
                joint.a == c || joint.b == Side::Chunk(c)
            };
            (0..layout.joints.len())
                .filter(of)
                .filter(|&j| shut(j))
                .map(|j| (j, Gave::Parted))
                .collect()
        }
        Event::Wear(_) | Event::Hole(..) => Vec::new(),
    }
}

/// The stores a construction's own material is made in ([`crate::construction_surface::holed`]): absent
/// where nothing draws.
#[derive(bevy::ecs::system::SystemParam)]
struct SurfaceStores<'w> {
    look: Option<Res<'w, Look>>,
    materials: Option<ResMut<'w, Assets<ConstructionMaterial>>>,
    buffers: Option<ResMut<'w, Assets<ShaderBuffer>>>,
}

impl SurfaceStores<'_> {
    /// The material a construction or a piece of `kind` whose chunks hold `table` wears: its own holed
    /// copy of the kind's, or the kind's when there is no table. `None` where nothing draws.
    fn wear(
        &mut self,
        kind: &ConstructionKind,
        table: Option<Vec<Vec4>>,
    ) -> Option<Handle<ConstructionMaterial>> {
        let worn = self.look.as_ref()?.worn_by(kind);
        let Some(table) = table else {
            return Some(worn.clone());
        };
        let (materials, buffers) = (self.materials.as_mut()?, self.buffers.as_mut()?);
        let material = holed(materials.get(worn)?, buffers.add(ShaderBuffer::from(table)));
        Some(materials.add(material))
    }

    /// Have a piece that wears `worn` wear a copy of its own, pressed as `trodden` says.
    fn press(&mut self, worn: &mut Handle<ConstructionMaterial>, trodden: &pressed::Pressed) {
        let materials =
            (self.materials.as_mut()).expect("made beside the `Look` that a dressed piece wears");
        let whole = materials
            .get(&*worn)
            .expect("a dressed piece wears a material of the store");
        let copy = crate::construction_surface::pressed(whole, trodden.buffer.clone());
        *worn = materials.add(copy);
    }
}

/// Redraw a construction whose shown shape, holes or chunks on shown pieces moved: its view's own
/// mesh, its material (its own while a hole shows, module doc) and its cracks, all of the shape it
/// draws itself ([`drawn_shape`]). A view holds a `Mesh3d` exactly while its construction has a
/// face to draw: a zero-vertex mesh never reaches the renderer (see
/// [`crate::track::shadow_proxy::ProxySide::mesh`]). A view with [`Shapes`] holds a mesh of its own
/// exactly while an element is swapped.
fn redraw(
    constructions: Query<
        (
            &Breakage,
            &ShownShape,
            Option<&ShownHoles>,
            &ShownOnPieces,
            &Children,
        ),
        Or<(
            Changed<ShownShape>,
            Changed<ShownHoles>,
            Changed<ShownOnPieces>,
        )>,
    >,
    mut views: Query<
        (
            Entity,
            Option<&Shapes>,
            Option<&mut Mesh3d>,
            Option<&mut MeshMaterial3d<ConstructionMaterial>>,
            Option<&mut OwnMesh>,
        ),
        With<View>,
    >,
    mut surfaces: SurfaceStores,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (breakage, shown, holes, on_pieces, children) in &constructions {
        let Some(view) = children.iter().find(|child| views.contains(*child)) else {
            continue; // A construction spawned with no view attached has nothing to redraw.
        };
        let (view, shapes, drawn, worn, mut own) = views
            .get_mut(view)
            .expect("the view child was found in this same query");
        let kind = &breakage.kind;
        let shape = drawn_shape(&shown.0, on_pieces);
        let table = holes.and_then(|holes| hole_table(kind, &shape, &holes.0));
        match (surfaces.wear(kind, table), worn) {
            (Some(surface), Some(mut worn)) => worn.0 = surface,
            (Some(surface), None) => {
                commands.entity(view).insert(MeshMaterial3d(surface));
            }
            (None, _) => {}
        }
        let whole = shapes.filter(|_| !shape.swapped.contains(&true));
        let mut fresh = Sections::default();
        let mesh = if let Some(shapes) = whole {
            Some(shapes.near.clone())
        } else {
            let sections = match own.as_deref_mut() {
                Some(own) => &mut own.sections,
                None => &mut fresh,
            };
            let broken = broken_mesh(kind, &shape, sections);
            (broken.count_vertices() > 0).then(|| meshes.add(broken))
        };
        match (mesh, drawn) {
            (Some(mesh), Some(mut drawn)) => drawn.0 = mesh,
            (Some(mesh), None) => {
                commands.entity(view).insert(Mesh3d(mesh));
            }
            (None, Some(_)) => {
                commands.entity(view).remove::<Mesh3d>();
            }
            (None, None) => {}
        }
        if let Some(child) = own.as_ref().and_then(|own| own.cracks) {
            commands.entity(child).despawn();
        }
        if whole.is_some() {
            commands.entity(view).remove::<OwnMesh>();
            continue; // A joint cracks only with its elements swapped.
        }
        if own.is_none() {
            commands.entity(view).insert(OwnMesh {
                cracks: None,
                sections: fresh,
            });
        }
        let holes = holes.map_or(&[][..], |holes| &holes.0);
        let child = crack_mesh(kind, &shape, holes, crate::vfx::construction_cracks())
            .zip(surfaces.look.as_ref())
            .map(|(cracks, look)| {
                commands
                    .spawn((
                        ChildOf(view),
                        Transform::IDENTITY,
                        Mesh3d(meshes.add(cracks)),
                        MeshMaterial3d(look.cracks.clone()),
                    ))
                    .id()
            });
        commands.queue(move |world: &mut World| {
            if let Some(mut own) = world.get_mut::<OwnMesh>(view) {
                own.cracks = child;
            }
        });
    }
}

/// Give each whole tree the one of its [`Shapes`] the player's view asks for. The eye is the declared
/// [`PlayerView`]'s, as for the belts (`crate::track::link_view`): one mesh serves every view of a
/// frame, its shadows' too. A tree that draws a mesh of its own is not asked about.
fn select_shapes(
    view: Res<ViewProfile>,
    eyes: Query<&GlobalTransform, With<PlayerView>>,
    mut trees: Query<(&Shapes, &GlobalTransform, &mut Mesh3d), Without<OwnMesh>>,
) -> Result<(), BevyError> {
    let Ok(eye) = eyes.single() else {
        return Err(ViewError::resolving(eyes.iter().count()).into());
    };
    for (shapes, at, mut drawn) in &mut trees {
        let eye = at.affine().inverse().transform_point3(eye.translation());
        let seen = shapes.seen(*view, eye);
        if drawn.0 != *seen {
            drawn.0 = seen.clone();
        }
    }
    Ok(())
}

/// Dress a fallen group's entity (the body offline, its carrier on a replica) with its chunks'
/// mesh at authored size, hidden until the record is presented to its fall. A carrier is
/// dressed once it holds a pose: an interpolated one takes its first when the cursor reaches it.
fn dress_pieces(
    pieces: Query<
        (
            Entity,
            &Piece,
            Option<&crate::world::WorldGeneration>,
            Option<&super::breakage::AdmittedPiece>,
        ),
        (With<Transform>, Without<PieceDressed>),
    >,
    generation: Option<Res<crate::world::CurrentWorld>>,
    replica: Option<Res<crate::ClientReplica>>,
    constructions: Query<(Entity, &MapInstance, &Breakage), Without<Piece>>,
    look: Option<Res<Look>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let Some(look) = look else {
        return;
    };
    for (entity, piece, belongs, admitted) in &pieces {
        // Offline pieces are local bodies. A streamed piece waits for its own map construction
        // before resolving the construction root it will retain for its entire presented lifetime.
        if belongs.is_some_and(|belongs| {
            generation.as_deref().and_then(|current| current.0.as_ref()) != Some(belongs)
        }) {
            continue;
        }
        let local;
        let admitted = if replica.is_some() || belongs.is_some() {
            // Admission precedes dressing; a peer carrier can await its selected world or flush.
            let Some(admitted) = admitted else {
                continue;
            };
            admitted
        } else {
            local = piece
                .admitted(
                    constructions
                        .iter()
                        .find(|(_, identity, _)| identity.ordinal == piece.construction)
                        .map(|(root, _, breakage)| (root, breakage)),
                )
                .expect(
                    "authority pieces are built from the placed construction's own sorted chunks",
                );
            &local
        };
        let kind = &admitted.kind;
        let construction = admitted.construction;
        let origin = admitted.origin;
        let mesh = piece_mesh(kind, &admitted.chunks, origin);
        let mut view = commands.spawn((
            ChildOf(entity),
            Transform::IDENTITY,
            MeshMaterial3d(look.worn_by(kind).clone()),
            MeshTag::new(piece.construction.into()),
            crate::render_cost::CasterClass::Construction,
        ));
        // As [`redraw`]'s: a chunk of a tree all of whose drawn wood lies in its neighbours has none.
        if mesh.count_vertices() > 0 {
            view.insert(Mesh3d(meshes.add(mesh)));
        }
        let view = view.id();
        commands.entity(entity).insert((
            PieceDressed {
                construction,
                view,
                origin,
            },
            Visibility::Hidden,
        ));
    }
}

/// A dressed piece: its construction's root, resolved from the piece's ordinal once, at dressing; its
/// mesh child; and the point (asset frame) its mesh is drawn about.
#[derive(Component)]
pub(crate) struct PieceDressed {
    pub(crate) construction: Entity,
    pub(crate) view: Entity,
    pub(crate) origin: Vec3,
}

/// The fallen pieces' hulls where this module draws the pieces, for a view that rests on them: the
/// track view's wheels and belt ride them at the pose and on the cursor they are drawn at. A tree's
/// bark stands off its hulls, so a belt rides a felled one by the solid the tank feels.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct DrawnPieces<'w, 's> {
    pieces: Query<
        'w,
        's,
        (
            &'static Transform,
            &'static Piece,
            &'static PieceDressed,
            &'static Visibility,
        ),
    >,
    constructions: Query<'w, 's, &'static Breakage>,
}

impl DrawnPieces<'_, '_> {
    /// The frame that chunk `c` of the construction `root` is drawn in as part of a piece, the last one to
    /// have it; `None` while it stands.
    fn frame(&self, root: Entity, c: usize) -> Option<Isometry3d> {
        (self.pieces.iter())
            .filter(|(_, piece, dressed, visibility)| {
                dressed.construction == root
                    && **visibility != Visibility::Hidden
                    && piece.chunks.binary_search(&(c as u16)).is_ok()
            })
            .max_by_key(|(_, piece, ..)| piece.born)
            .map(|(pose, _, dressed, _)| {
                pose.to_isometry() * Isometry3d::from_translation(-dressed.origin)
            })
    }

    /// Push the chunk hulls of every shown piece reaching within `radius` of `centre` (world, m)
    /// onto `hulls`.
    pub(crate) fn near(&self, centre: Vec3, radius: f32, hulls: &mut HullField) {
        for (pose, piece, dressed, visibility) in &self.pieces {
            if *visibility == Visibility::Hidden {
                continue; // Not drawn.
            }
            let kind = &self
                .constructions
                .get(dressed.construction)
                .expect("a dressed piece's construction outlives its presentation (dress_pieces)")
                .kind;
            for &c in &piece.chunks {
                let block = &kind.layout.blocks[usize::from(c)];
                push_drawn(
                    hulls,
                    (kind, block),
                    (dressed.origin, pose),
                    (centre, radius),
                );
            }
        }
    }
}

/// Push `block` of `kind` onto `hulls`, drawn about `origin` (asset frame) at the rigid `pose`, if it
/// reaches within `radius` of `centre` (world, m) and is not pressed flat ([`pressed::rides`]). A carrier's
/// pose (`DebrisPose::transform`) and a body's writeback carry unit scale.
fn push_drawn(
    hulls: &mut HullField,
    (kind, block): (&ConstructionKind, &Block),
    (origin, pose): (Vec3, &Transform),
    (centre, radius): (Vec3, f32),
) {
    // An asset point `x` is drawn at `pose · (x − origin)`.
    let frame = pose.mul_transform(Transform::from_translation(-origin));
    // Every point of the block lies in its box, so within half the box's diagonal of its middle.
    let bound = (
        (block.min + block.max) / 2.0,
        (block.max - block.min).length() / 2.0,
    );
    let near = frame.transform_point(bound.0).distance(centre) <= radius + bound.1;
    if near && pressed::rides(kind, block) {
        hulls.push(&block.planes, bound, &frame);
    }
}

/// A shown, dressed piece of one box chunk spanning `min..max` (asset frame, m), drawn at `pose` about
/// `origin` (asset frame): what `dress_pieces` and `show_pieces` leave for a view to rest on or to be
/// hidden by, without a mesh. Fixture geometry: the inline column construction
/// (`construction::tests::column_construction`) with its first chunk's hull made the box, which is all a
/// drawn piece reads of its construction.
#[cfg(test)]
pub(crate) fn drawn_box(
    world: &mut World,
    (min, max): (Vec3, Vec3),
    (origin, pose): (Vec3, Transform),
) -> Entity {
    let pick = |bit: bool, axis: usize| if bit { max[axis] } else { min[axis] };
    let corners = (0..8)
        .map(|k| Vec3::new(pick(k & 1 > 0, 0), pick(k & 2 > 0, 1), pick(k & 4 > 0, 2)))
        .collect();
    let mut kind = (*crate::construction::tests::column_construction()).clone();
    kind.layout.blocks[0] = Block::hull(corners).expect("a box is solid");
    drawn_piece(world, std::sync::Arc::new(kind), (origin, pose))
}

/// [`drawn_box`] of the first chunk of a construction of `kind`.
#[cfg(test)]
fn drawn_piece(
    world: &mut World,
    kind: std::sync::Arc<ConstructionKind>,
    (origin, pose): (Vec3, Transform),
) -> Entity {
    let root = world.spawn(Breakage::new(kind, 0)).id();
    let piece = Piece {
        construction: 0,
        chunks: vec![0],
        born: 0,
        retired: None,
    };
    let view = world.spawn(Transform::IDENTITY).id();
    world
        .spawn((
            piece,
            PieceDressed {
                construction: root,
                view,
                origin,
            },
            pose,
            Visibility::Inherited,
        ))
        .id()
}

/// A shown piece whose mesh wears its chunks' holes.
#[derive(Component)]
struct PieceHoled(usize);

/// A piece shows once its construction's shown shape has its chunks fallen, and from then on wears its
/// chunks' holes (module doc). New deposits can cut a moving group too, so each changed hole
/// count refreshes its material at the same shared cursor as the ledger.
///
/// A split hands its chunks over at its tick on the shared cursor, all at once: the retired group
/// stays shown until every chunk it held that still stands has a replacement born at its
/// retirement tick. Until then (and while the retirement itself has not arrived) a replacement
/// waits hidden behind the older piece still drawing its chunks, so each chunk is drawn by exactly
/// one piece. The arrivals are indexed once per frame by construction, birth tick and chunk, and every
/// handover check is a lookup there. Each construction learns which of its chunks its shown pieces
/// draw ([`ShownOnPieces`]), and draws the other fallen ones itself.
fn show_pieces(
    clock: Res<PresentationClock>,
    // Every arrival: `dress_pieces` gives a piece its `Visibility` with its dressing.
    mut pieces: Query<(
        Entity,
        &Piece,
        &PieceDressed,
        &mut Visibility,
        Option<&PieceHoled>,
        Option<&pressed::Pressed>,
    )>,
    constructions: Query<(&Breakage, &ShownShape, Option<&ShownHoles>)>,
    mut on_pieces: Query<(Entity, &mut ShownOnPieces)>,
    mut worn: Query<&mut MeshMaterial3d<ConstructionMaterial>>,
    mut surfaces: SurfaceStores,
    mut commands: Commands,
) {
    // The shared cursor owns visibility as well as streamed poses. The net-motion contract says
    // "Genuine remote-clock resyncs remain discontinuities" (`.agents/docs/design/net-motion-contract.md`).
    // A backward resync can reverse a handover; a local monotone cursor would detach it from poses.
    let due = |tick: u32| clock.since(tick).is_some_and(|elapsed| elapsed >= 0.0);
    let born_with: BTreeSet<(Entity, u32, u16)> = pieces
        .iter()
        .flat_map(|(_, piece, dressed, ..)| {
            piece
                .chunks
                .iter()
                .map(|&c| (dressed.construction, piece.born, c))
        })
        .collect();
    let handed_over = |piece: &Piece, dressed: &PieceDressed| {
        piece.retired.is_some_and(|tick| {
            due(tick)
                && constructions
                    .get(dressed.construction)
                    .is_ok_and(|(_, shown, _)| {
                        piece.chunks.iter().all(|&c| {
                            shown.0.fate[usize::from(c)] == Fate::Dust
                                || born_with.contains(&(dressed.construction, tick, c))
                        })
                    })
        })
    };
    // Per construction and chunk, the oldest birth tick among the pieces not yet handed over that
    // hold it: the piece drawing that chunk. Births share the presentation clock's signed
    // half-range ordering, so ancestry survives tick wrap.
    let mut drawing: BTreeMap<(Entity, u16), u32> = BTreeMap::new();
    for (_, piece, dressed, ..) in &pieces {
        if !handed_over(piece, dressed) {
            for &c in &piece.chunks {
                let oldest = drawing
                    .entry((dressed.construction, c))
                    .or_insert(piece.born);
                if (piece.born.wrapping_sub(*oldest) as i32) < 0 {
                    *oldest = piece.born;
                }
            }
        }
    }
    let mut shown_on: BTreeMap<Entity, BTreeSet<usize>> = BTreeMap::new();
    for (entity, piece, dressed, mut visibility, holed, trodden) in &mut pieces {
        // A piece whose construction has despawned is hidden.
        let construction = constructions.get(dressed.construction).ok();
        let born = due(piece.born)
            && piece.chunks.iter().all(|&c| {
                drawing
                    .get(&(dressed.construction, c))
                    .is_none_or(|&oldest| oldest == piece.born)
            });
        let retired = handed_over(piece, dressed);
        let fallen = born
            && !retired
            && construction.is_some_and(|(_, shown, _)| {
                piece
                    .chunks
                    .iter()
                    .any(|&c| shown.0.fate.get(usize::from(c)) == Some(&Fate::Fallen))
            });
        if fallen {
            shown_on
                .entry(dressed.construction)
                .or_default()
                .extend(piece.chunks.iter().map(|&c| usize::from(c)));
        }
        visibility.set_if_neq(if fallen {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let hole_count = construction
            .and_then(|(_, _, holes)| holes)
            .map_or(0, |holes| {
                piece
                    .chunks
                    .iter()
                    .map(|&c| holes.0[usize::from(c)].len())
                    .sum()
            });
        if !fallen || holed.is_some_and(|shown| shown.0 == hole_count) {
            continue;
        }
        let holes = construction.and_then(|(breakage, _, holes)| {
            let kind = &breakage.kind;
            let table = piece_hole_table(kind, &piece.chunks, &holes?.0, dressed.origin)?;
            Some((kind, table))
        });
        if let Some((kind, table)) = holes {
            let mut worn = worn
                .get_mut(dressed.view)
                .expect("dress_pieces spawns a piece's view wearing its kind's material");
            worn.0 = surfaces.wear(kind, Some(table)).expect(
                "a piece is dressed only under `Look`, which the scatter inserts beside the \
                 material and buffer stores it was made in",
            );
            if let Some(trodden) = trodden {
                surfaces.press(&mut worn.0, trodden);
            }
        }
        commands.entity(entity).insert(PieceHoled(hole_count));
    }
    for (root, mut on_pieces) in &mut on_pieces {
        // A construction with no piece shown draws every fallen chunk itself.
        on_pieces.set_if_neq(ShownOnPieces(shown_on.remove(&root).unwrap_or_default()));
    }
}

/// Off a replica the presentation clock is the sim's own tick and the fixed step's overstep.
fn publish_sim_clock(
    tick: Option<Res<crate::ShotClock>>,
    step: Res<Time<Fixed>>,
    mut clock: ResMut<PresentationClock>,
) {
    let Some(tick) = tick else {
        return; // Tank-less view fixtures keep their explicit cursor.
    };
    *clock = PresentationClock::At {
        tick: tick.0.raw(),
        overstep: step.overstep_fraction_f64(),
    };
}

/// Off a replica the simulation's own bodies tell what the pieces and the tanks did in each step.
fn tell_steps(
    tick: Option<Res<crate::ShotClock>>,
    pieces: Query<(Entity, &Position, &Rotation), With<Piece>>,
    tanks: Query<(Entity, &Position, &Rotation, &LinearVelocity), With<crate::tank::Tank>>,
    mut last: Local<(EntityHashMap<Isometry3d>, EntityHashMap<(Isometry3d, f32)>)>,
    mut told: MessageWriter<StepShown>,
) {
    let Some(tick) = tick else {
        return; // Tank-less view fixtures step no pieces.
    };
    let poses: EntityHashMap<_> = (pieces.iter())
        .map(|(piece, at, turn)| (piece, Isometry3d::new(at.0, turn.0)))
        .collect();
    let driven: EntityHashMap<_> = (tanks.iter())
        .map(|(tank, at, turn, mps)| (tank, (Isometry3d::new(at.0, turn.0), mps.length())))
        .collect();
    // One born in this step has not moved yet.
    let moved = (poses.iter())
        .filter_map(|(&piece, &to)| Moved::of(piece, *last.0.get(&piece)?, to))
        .collect();
    let tanks = (driven.iter())
        .filter_map(|(&tank, &(to, is))| {
            let &(from, was) = last.1.get(&tank)?;
            let mps = [was, is];
            Some(Drove {
                tank,
                from,
                to,
                mps,
            })
        })
        .collect();
    told.write(StepShown {
        tick: tick.0.raw(),
        moved,
        tanks,
    });
    *last = (poses, driven);
}

/// The breaks' view in `Update` ([`plugin`]). Whatever poses a piece's entity runs before it, so a
/// piece is dressed on the frame its first pose is presented.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ViewSet;

/// The breaks' view, on every root that draws: the record presented at the presentation clock,
/// the fallen groups dressed and shown, then the broken constructions redrawn around them.
pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<PresentationClock>()
        .init_resource::<ShownFill>()
        .init_resource::<Runs>()
        .add_message::<crumbs::BreakShown>()
        .add_message::<crumbs::CameLoose>()
        .add_message::<pressed::SoleLaid>()
        .add_message::<StepShown>()
        .add_observer(show_specimens)
        .add_systems(
            Update,
            publish_sim_clock
                .before(present_record)
                .run_if(not(resource_exists::<crate::ClientReplica>)),
        )
        .add_systems(
            FixedPostUpdate,
            tell_steps
                .after(crate::state::SimPhase::Publish)
                .run_if(not(resource_exists::<crate::ClientReplica>)),
        )
        .add_systems(
            Update,
            (
                present_record,
                run_out,
                dress_pieces,
                show_pieces,
                thrown::throw,
                pressed::press,
                redraw,
                joinery::rehang,
            )
                .chain()
                .after(ReplicaSet)
                .in_set(ViewSet),
        )
        .add_systems(
            PostUpdate,
            select_shapes
                // Until a view is declared and measured a tree keeps the near shape it spawned with.
                .run_if(any_with_component::<PlayerView>)
                .run_if(resource_exists::<ViewProfile>)
                // On this frame's eye, a sight's included, which is placed after propagation.
                .after(TransformSystems::Propagate)
                .after(crate::camera::GunnerCameraPlaced)
                // Bevy looks for changed meshes once these have run.
                .before(AssetEventSystems),
        );
}

#[cfg(test)]
pub(crate) mod tests {
    use bevy::camera::visibility::NoFrustumCulling;
    use bevy::mesh::{MeshVertexAttribute, VertexAttributeValues};

    use super::wood::tests::{DRAWN, stem, tear_m};
    use super::*;
    use crate::checked;
    use crate::construction::fracture::Block;
    use crate::construction::tests::{
        material_renamed, shipped_house, shipped_house_with, shipped_kinds,
    };
    use crate::track::terrain::TrackField;
    use crate::warm_up::Pipeline;

    fn float3(mesh: &Mesh, id: MeshVertexAttribute) -> &[[f32; 3]] {
        mesh.attribute(id)
            .and_then(VertexAttributeValues::as_float3)
            .unwrap_or_else(|| panic!("{}", id.name))
    }

    fn colours(mesh: &Mesh) -> &[[f32; 4]] {
        let Some(VertexAttributeValues::Float32x4(colours)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("colours");
        };
        colours
    }

    /// Every triangle of `mesh`, as its three corners.
    pub(super) fn triangles(mesh: &Mesh) -> Vec<[Vec3; 3]> {
        let positions = float3(mesh, Mesh::ATTRIBUTE_POSITION);
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("u32 indices");
        };
        indices
            .chunks(3)
            .map(|t| [0, 1, 2].map(|k| Vec3::from_array(positions[t[k] as usize])))
            .collect()
    }

    /// Whether the segment `from → to` crosses a triangle (Möller–Trumbore, either side).
    fn crosses(triangles: &[[Vec3; 3]], from: Vec3, to: Vec3) -> bool {
        let dir = to - from;
        triangles.iter().any(|&[a, b, c]| {
            let (e1, e2) = (b - a, c - a);
            let p = dir.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-9 {
                return false;
            }
            let s = from - a;
            let u = s.dot(p) / det;
            let q = s.cross(e1);
            let v = dir.dot(q) / det;
            let t = e2.dot(q) / det;
            (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)
        })
    }

    /// Appearance must follow the construction record without changing geometry.
    #[test]
    fn authored_grain_changes_the_frame_and_never_the_silhouette() {
        let mut kind = (*shipped_house()).clone();
        let before = mesh(&kind);
        kind.asset.elements[0].surface_frame = SurfaceFrame::Grain([0.0, 0.0, 1.0]);
        let after = mesh(&kind);
        let tangents = |mesh: &Mesh| match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
            Some(VertexAttributeValues::Float32x4(values)) => values.clone(),
            _ => panic!("tangents"),
        };
        let [was, is] = [&before, &after].map(|mesh| float3(mesh, Mesh::ATTRIBUTE_POSITION));
        assert_eq!(was, is);
        assert_ne!(tangents(&before), tangents(&after));
        kind.asset.elements[0].surface_frame = SurfaceFrame::Grain([f32::NAN, 0.0, 0.0]);
        let error = kind.asset.check().unwrap_err();
        assert!(
            error.contains("surface_frame") && error.contains("author"),
            "{error}"
        );
    }

    /// The camera must see every occupied face of an admitted hull. Fixture: a unit cube with
    /// a redundant face-centre point. Sorting that point into the perimeter cuts a triangular
    /// hole; a face-area check and sight lines through each face expose that mutant.
    #[test]
    fn redundant_hull_points_cannot_open_a_solid_face() {
        let mut asset = shipped_house().asset.clone();
        let mut points = Block::cuboid(Vec3::ZERO, Vec3::ONE).points;
        points.extend([Vec3::new(0.5, 0.5, 1.0), Vec3::splat(0.5)]);
        asset.elements[0].hull = points.iter().map(Vec3::to_array).collect();
        asset.check().expect("the fixture meets schema admission");
        let registry = crate::substances::SubstanceRegistry::shipped_static();
        let masonry = asset
            .materials
            .iter()
            .map(|name| super::super::fracture::Material::of(registry, name).unwrap())
            .collect::<Vec<_>>();
        let layout = Layout::of(
            &asset,
            &masonry,
            crate::construction::attachments::Attachments::shipped_static(),
        )
        .expect("the fixture meets collider admission");
        let mut kind = (*shipped_house()).clone();
        kind.dressing = Dressing::bare(&layout).into();
        (kind.asset, kind.layout) = (asset, layout);
        let mut faces = Faces::default();
        faces.element(&kind, 0, &ElementLook::of(&kind, 0));
        let triangles = triangles(&faces.mesh());
        let area: f32 = triangles
            .iter()
            .map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0)
            .sum();
        assert!((area - 6.0).abs() < 1e-5, "unit cube surface: {area}");
        for (normal, u, v) in [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::Z, Vec3::X, Vec3::Y),
        ] {
            for sign in [-1.0, 1.0] {
                for x in [-0.4, 0.0, 0.4] {
                    for y in [-0.4, 0.0, 0.4] {
                        let centre = Vec3::splat(0.5) + normal * sign * 0.5 + u * x + v * y;
                        assert!(crosses(
                            &triangles,
                            centre + normal * sign * 0.1,
                            centre - normal * sign * 0.1,
                        ));
                    }
                }
            }
        }
    }

    /// Fixture: two unit cubes that met inside one element, the joint between them cracked.
    fn parted_cubes() -> (ConstructionKind, Shape) {
        let mut kind = (*shipped_house()).clone();
        let layout = &mut kind.layout;
        layout.chunks = vec![0, 1];
        layout.element_of = vec![0, 0];
        layout.elements = vec![Some((0, 2))];
        layout.blocks = vec![
            Block::cuboid(Vec3::ZERO, Vec3::ONE),
            Block::cuboid(Vec3::X, Vec3::new(2.0, 1.0, 1.0)),
        ];
        layout.element_blocks = vec![Block::cuboid(Vec3::ZERO, Vec3::new(2.0, 1.0, 1.0))];
        let mut joint = layout.joints[0];
        joint.a = 0;
        joint.b = Side::Chunk(1);
        joint.area = 1.0;
        joint.centroid = Vec3::new(1.0, 0.5, 0.5);
        joint.normal = Vec3::X;
        layout.joints = vec![joint];
        kind.dressing = Dressing::bare(&kind.layout).into();
        let mut shape = Shape::intact(&kind.layout);
        shape.cracked[0] = true;
        (kind, shape)
    }

    /// A CRACK RUNS ONLY WHERE THERE IS WALL TO PART: none hangs in the opening a shell made across it.
    /// Mutant: the strips drawn whole.
    /// Fixture: an opening 40 cm wide through [`parted_cubes`], over the middle of their joint.
    #[test]
    fn no_crack_hangs_in_an_opening() {
        let (kind, shape) = parted_cubes();
        let opening = hole::Cut {
            from: Vec3::new(1.0, 0.5, 0.0),
            to: Vec3::new(1.0, 0.5, 1.0),
            front: 0.2,
            back: 0.2,
            speed: 0.0,
            burst: true,
        };
        let holes = [0, 1].map(|c| Vec::from_iter(opening.hole(kind.baked_centroid(c))));
        let long = |holes: &[Vec<Hole>]| -> f32 {
            let look = crate::vfx::construction_cracks();
            let mesh = crack_mesh(&kind, &shape, holes, look).expect("the joint is cracked");
            let positions = float3(&mesh, Mesh::ATTRIBUTE_POSITION);
            let along = |strip: &[[f32; 3]]| Vec3::from(strip[0]).distance(strip[1].into());
            positions.chunks(4).map(along).sum()
        };
        // DERIVED: the joint's edge is open 40 cm on each of the two faces the opening crosses.
        let lost = long(&[]) - long(&holes);
        assert!((lost - 0.8).abs() < 0.01, "{lost} m");
    }

    /// The game's construction destruction view reads crack dimensions from their presentation
    /// owner: scaling the owner's dimensions must scale each strip's width and lift. A fixed width or
    /// standoff fails either choice.
    #[test]
    fn crack_geometry_reads_its_presentation_owner() {
        let (kind, shape) = parted_cubes();
        let owner = crate::vfx::construction_cracks();
        for scale in [0.5, 2.0] {
            let look = crate::vfx::ConstructionCracks {
                half_width_m: owner.half_width_m * scale,
                standoff_m: owner.standoff_m * scale,
                color_srgb: owner.color_srgb,
            };
            let mesh =
                crack_mesh(&kind, &shape, &[], &look).expect("the fixture opens surface cracks");
            let positions = float3(&mesh, Mesh::ATTRIBUTE_POSITION);
            let normals = float3(&mesh, Mesh::ATTRIBUTE_NORMAL);
            let (quads, remainder) = positions.as_chunks::<4>();
            assert!(remainder.is_empty(), "each strip has four corners");
            for (k, quad) in quads.iter().enumerate() {
                let points: [Vec3; 4] = std::array::from_fn(|i| Vec3::from_array(quad[i]));
                let width = points[3].distance(points[0]);
                assert!(
                    (width - 2.0 * look.half_width_m).abs() < 1e-6,
                    "width {width}"
                );
                let normal = Vec3::from_array(normals[k * 4]);
                let (_, offset) = kind.layout.element_blocks[0]
                    .planes
                    .iter()
                    .find(|(n, _)| n.dot(normal) > 0.99)
                    .expect("a strip lies over an element face");
                let centre = points.iter().sum::<Vec3>() / 4.0;
                let lift = normal.dot(centre) - offset;
                assert!((lift - look.standoff_m).abs() < 1e-6, "lift {lift}");
            }
        }
    }

    /// A LEVEL FACE RUNS ALONG ITS ELEMENT'S BAKED RUN, WHATEVER ITS HULL'S SHAPE: a pier 0.1 m
    /// along its wall, 0.25 m through it and 1 m tall (fixture data), yawed off every world axis
    /// and baked running along the wall, draws a level face on the mesh path (`Faces::face`) with
    /// a unit tangent in the face along that run. A run read from the hull's longest level edge
    /// runs through the wall, and one read from a world axis runs off it: either draws the pier's
    /// bricks across it.
    #[test]
    fn a_level_face_runs_along_its_element_s_baked_run() {
        let mut kind = (*shipped_house()).clone();
        for yaw in [0.0_f32, 0.7, 1.57, 2.5] {
            let heading = Quat::from_rotation_y(yaw);
            let along = heading * Vec3::X;
            let mut corners = Vec::new();
            for x in [-0.05, 0.05] {
                for y in [0.0, 1.0] {
                    for z in [-0.125, 0.125] {
                        corners.push((heading * Vec3::new(x, y, z)).to_array());
                    }
                }
            }
            let element = &mut kind.asset.elements[0];
            element.surface_frame = SurfaceFrame::Upright;
            element.hull = corners;
            element.run = [along.x, along.z];
            let look = ElementLook::of(&kind, 0);
            for n in [Vec3::Y, Vec3::NEG_Y] {
                let mut faces = Faces::default();
                faces.face(
                    n,
                    &[Vec3::ZERO, Vec3::Z, Vec3::X],
                    &look,
                    Vec3::ZERO,
                    (0.0, Skin::BARE),
                );
                let t = Vec4::from_array(faces.tangents[0]).truncate();
                assert!((t.length() - 1.0).abs() < 1e-6 && t.dot(n).abs() < 1e-6);
                assert!(t.dot(along).abs() > 0.999, "yaw {yaw}: {t} along {along}");
            }
        }
    }

    /// An unsynchronized replica must hold actual ledger entries. Checking only the clock's
    /// accessor would let a presentation predicate that treats Waiting as due escape.
    #[test]
    fn a_waiting_replica_presents_no_record_entry() {
        use crate::construction::breakage::Entry;
        let kind = shipped_house();
        let mut world = World::new();
        world.insert_resource(PresentationClock::Waiting);
        world.insert_resource(Record {
            entries: vec![Entry {
                construction: 3,
                event: Event::Wear(0),
                tick: 0,
            }],
            ..default()
        });
        let root = world
            .spawn((
                MapInstance {
                    id: "fixture".to_owned(),
                    ordinal: 3,
                },
                Breakage::new(kind, 3),
            ))
            .id();
        let mut schedule = Schedule::default();
        world.init_resource::<Messages<crumbs::BreakShown>>();
        world.init_resource::<ShownFill>();
        world.init_resource::<Runs>();
        world.init_resource::<TrackField>();
        schedule.add_systems(present_record);
        schedule.run(&mut world);
        assert!(world.get::<ShownShape>(root).is_none());
        *world.resource_mut::<PresentationClock>() = PresentationClock::At {
            tick: 0,
            overstep: 0.0,
        };
        schedule.run(&mut world);
        assert!(
            world
                .get::<ShownShape>(root)
                .expect("the synchronized cursor releases the entry")
                .0
                .swapped[0]
        );
    }

    /// EVERY MACHINE SHOWS THE RUBBLE THE AUTHORITY'S TRACKS STAND ON: one that saw the chunks crushed
    /// and one that reads them from the record it joined with. A belt would else be drawn in the rubble
    /// or over it. Mutants: the level read before the pour; the chunk placed about its construction's
    /// origin; a surface that adds what it should raise.
    #[test]
    fn every_machine_shows_the_rubble_the_authority_poured() {
        use crate::construction::breakage::Entry;
        use crate::debris::press::tests::{ground, two_crushed};
        use crate::fill::{Fill, NODE};
        let (kind, authority) = two_crushed();
        let poured = &authority.world().resource::<Fill>().surface;
        let entries = &authority.world().resource::<Record>().entries;
        let wire = postcard::to_allocvec(entries).unwrap();
        let entries: Vec<Entry> = postcard::from_bytes(&wire).unwrap();
        let construction = entries[0].construction;
        let shown = |frames: Vec<&[Entry]>| {
            let mut world = World::new();
            world.insert_resource(PresentationClock::At {
                tick: u32::MAX / 2,
                overstep: 0.0,
            });
            world.init_resource::<Record>();
            world.init_resource::<Messages<crumbs::BreakShown>>();
            world.init_resource::<ShownFill>();
            world.init_resource::<Runs>();
            world.insert_resource(ground());
            world.spawn((
                MapInstance {
                    id: "fixture".to_owned(),
                    ordinal: construction,
                },
                Breakage::new(kind.clone(), construction),
            ));
            let mut frame = Schedule::default();
            frame.add_systems((present_record, run_out).chain());
            for entries in frames {
                (world.resource_mut::<Record>().entries).extend_from_slice(entries);
                frame.run(&mut world);
            }
            (world.remove_resource::<ShownFill>()).expect("the view shows the rubble")
        };
        let (seen, joined) = (shown(entries.chunks(1).collect()), shown(vec![&entries]));
        // Fixture: the slabs lie within 8 m of (50, 0).
        let middle = IVec2::new((50.0 / NODE) as i32, 0);
        let mut met = 0;
        for k in 0..64 * 64 {
            let node = middle + IVec2::new(k % 64, k / 64) - 32;
            let here = poured.raised(node);
            met += usize::from(here.is_some());
            assert_eq!(seen.0.raised(node), here, "seen at {node}");
            assert_eq!(joined.0.raised(node), here, "joined at {node}");
        }
        assert!(met > 0, "fixture: rubble stands");
    }

    /// Even unpresented future entries are append-only. Presentation may reset only on a new
    /// generation; treating a shortening as a reset would hide an internal record regression.
    #[test]
    #[should_panic(expected = "a construction record never shrinks within its generation")]
    fn a_same_generation_record_cannot_shrink_before_presentation() {
        use crate::construction::breakage::Entry;
        let mut world = World::new();
        world.insert_resource(PresentationClock::Waiting);
        world.insert_resource(Record {
            entries: vec![Entry {
                construction: 3,
                event: Event::Wear(0),
                tick: 9,
            }],
            ..default()
        });
        let mut schedule = Schedule::default();
        world.init_resource::<Messages<crumbs::BreakShown>>();
        world.init_resource::<ShownFill>();
        world.init_resource::<Runs>();
        world.init_resource::<TrackField>();
        schedule.add_systems(present_record);
        schedule.run(&mut world);
        world.resource_mut::<Record>().entries.clear();
        schedule.run(&mut world);
    }

    /// Fixture: a wall `size` m with an off-centre rectangular opening from `opening_low` to
    /// `opening_high`, one chunk per solid: a pier either side of the opening, the sill, then the
    /// lintel, which the piers hold by its ends.
    fn opening_wall(size: Vec3, opening_low: Vec3, opening_high: Vec3) -> ConstructionKind {
        use crate::construction::schema;
        let solids = [
            (Vec3::ZERO, Vec3::new(opening_low.x, size.y, size.z), "pier"),
            (Vec3::new(opening_high.x, 0.0, 0.0), size, "pier"),
            (
                Vec3::new(opening_low.x, 0.0, 0.0),
                Vec3::new(opening_high.x, opening_low.y, size.z),
                "sill",
            ),
            (
                Vec3::new(opening_low.x, opening_high.y, 0.0),
                Vec3::new(opening_high.x, size.y, size.z),
                "lintel",
            ),
        ];
        let mut asset = ConstructionAsset {
            id: "opening_fixture".into(),
            format: schema::Revision,
            foundation_y_m: 0.0,
            materials: vec!["Brick".into()],
            attachments: vec!["mortared".into()],
            components: vec!["wall".into()],
            elements: Vec::new(),
            chunks: Vec::new(),
            joints: Vec::new(),
            anchors: Vec::new(),
        };
        let density = schema::substance_density(&asset.materials[0]).unwrap() as f32;
        for (index, (low, high, part)) in solids.into_iter().enumerate() {
            let hull: Vec<_> = Block::cuboid(low, high)
                .points
                .iter()
                .map(Vec3::to_array)
                .collect();
            let span = high - low;
            let volume = span.x * span.y * span.z;
            asset.elements.push(schema::Element {
                name: format!("solid_{index}"),
                part: part.to_owned(),
                component: 0,
                material: 0,
                surface_frame: SurfaceFrame::Upright,
                hull: hull.clone(),
                run: [1.0, 0.0],
                chunks: [index as u32, index as u32 + 1],
            });
            asset.chunks.push(schema::Chunk {
                element: index as u16,
                material: 0,
                hull,
                volume_m3: volume,
                centroid: ((low + high) / 2.0).to_array(),
                mass_kg: density * volume,
            });
        }
        // The piers and the sill stand on the foundation plane; the lintel is held by the piers.
        for (chunk, (low, high, _)) in solids.iter().enumerate().take(3) {
            let span = *high - *low;
            asset.anchors.push(schema::Anchor {
                chunk: chunk as u32,
                attachment: 0,
                area_m2: span.x * span.z,
                centroid: ((*low + *high) / 2.0).with_y(0.0).to_array(),
            });
        }
        let lintel = (size.y - opening_high.y) * size.z;
        for (pier, x, normal) in [
            (0, opening_low.x, Vec3::X),
            (1, opening_high.x, Vec3::NEG_X),
        ] {
            asset.joints.push(schema::Joint {
                a: pier,
                b: 3,
                area_m2: lintel,
                centroid: [x, (opening_high.y + size.y) / 2.0, size.z / 2.0],
                normal: normal.to_array(),
                bond: schema::Bond::Seam,
            });
        }
        crate::construction::tests::resolved(&asset.id, &ron::ser::to_string(&asset).unwrap())
            .unwrap()
    }

    /// An opening is absent construction: the camera sees through it and meets the surrounding
    /// solids. Fixture geometry is in metres, independent of shipped window placement.
    #[test]
    fn a_window_is_a_hole_and_a_pier_is_solid() {
        let size = Vec3::new(4.0, 3.0, 0.25);
        let opening_low = Vec3::new(1.0, 0.8, 0.0);
        let opening_high = Vec3::new(2.5, 2.2, size.z);
        let kind = opening_wall(size, opening_low, opening_high);
        let triangles = triangles(&mesh(&kind));
        let centre = (opening_low + opening_high) / 2.0;
        let across = |x, y| {
            crosses(
                &triangles,
                Vec3::new(x, y, -size.z),
                Vec3::new(x, y, 2.0 * size.z),
            )
        };
        assert!(!across(centre.x, centre.y), "the window is open");
        for (x, y) in [
            (opening_low.x / 2.0, centre.y),
            ((opening_high.x + size.x) / 2.0, centre.y),
            (centre.x, opening_low.y / 2.0),
            (centre.x, (opening_high.y + size.y) / 2.0),
        ] {
            assert!(across(x, y), "the surrounding solid is drawn at {x}, {y}");
        }
    }

    /// The material reader requires metre UVs in each element's declared frame and its own
    /// layer. Fixture frame choices exercise grain on either layer and upright mapping without
    /// requiring any particular one to occur in the construction.
    #[test]
    fn every_face_is_framed_in_metres_and_wears_its_element_s_pack() {
        let mut kind = (*shipped_house()).clone();
        for e in 0..kind.asset.elements.len() {
            let declared = kind.asset.elements[e].surface_frame;
            let bare = Layer::of_substance(
                &kind.asset.materials[usize::from(kind.asset.elements[e].material)],
            );
            let shown = Shown::Laid { coat: bare, bare }.code();
            for frame in [
                declared,
                SurfaceFrame::Upright,
                SurfaceFrame::Grain([1.0, 0.0, 0.0]),
                SurfaceFrame::Grain([0.0, 0.0, 1.0]),
            ] {
                kind.asset.elements[e].surface_frame = frame;
                let mut faces = Faces::default();
                faces.element(&kind, e, &ElementLook::of(&kind, e));
                let mesh = faces.mesh();
                assert_tagged_hulls(&mesh, &[(0.0, &kind.layout.element_blocks[e])], Vec3::ZERO);
                let positions = float3(&mesh, Mesh::ATTRIBUTE_POSITION);
                let normals = float3(&mesh, Mesh::ATTRIBUTE_NORMAL);
                let Some(VertexAttributeValues::Float32x4(tangents)) =
                    mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
                else {
                    panic!("tangents");
                };
                let Some(VertexAttributeValues::Float32x2(uvs)) =
                    mesh.attribute(Mesh::ATTRIBUTE_UV_0)
                else {
                    panic!("uvs");
                };
                let Some(VertexAttributeValues::Float32x2(packs)) =
                    mesh.attribute(Mesh::ATTRIBUTE_UV_1)
                else {
                    panic!("packs");
                };
                assert_eq!(positions.len(), normals.len());
                assert_eq!(positions.len(), tangents.len());
                assert_eq!(positions.len(), uvs.len());
                assert_eq!(positions.len(), packs.len());
                for k in 0..positions.len() {
                    let [p, n] = [positions, normals].map(|of| Vec3::from_array(of[k]));
                    let tangent = Vec4::from_array(tangents[k]);
                    let t = tangent.truncate();
                    let b = tangent.w * n.cross(t);
                    let uv = Vec2::from_array(uvs[k]);
                    assert!((uv - Vec2::new(p.dot(t), -p.dot(b))).length() < 1e-4);
                    assert!((t.length() - 1.0).abs() < 1e-4 && t.dot(n).abs() < 1e-4);
                    let grain = match frame {
                        SurfaceFrame::Grain(axis) => {
                            let axis = Vec3::from_array(axis);
                            Some(axis - n * axis.dot(n))
                        }
                        SurfaceFrame::Upright => None,
                    };
                    if let Some(grain) =
                        grain.filter(|g| g.length_squared() > FRAME_PROJECTION_MIN_SQUARED)
                    {
                        assert!(
                            (t - grain.normalize()).length() < 1e-4,
                            "element {e}: authored grain"
                        );
                    } else {
                        let up = Vec3::Y - n * n.y;
                        if up.length_squared() > FRAME_PROJECTION_MIN_SQUARED {
                            assert!(
                                (b - up.normalize()).length() < 1e-4,
                                "element {e}: upright image"
                            );
                        }
                    }
                    assert_eq!(
                        packs[k],
                        [shown, 0.0],
                        "element {e}: its layer and whole-element tag"
                    );
                }
            }
        }
    }

    /// Every vertex's second UV `y`, the hole lookup's tag.
    fn tags(mesh: &Mesh) -> Vec<f32> {
        packs(mesh, 1)
    }

    /// Every vertex's second UV: what it shows at `part` 0 ([`Shown::code`]), its hole tag at 1.
    pub(super) fn packs(mesh: &Mesh, part: usize) -> Vec<f32> {
        let Some(VertexAttributeValues::Float32x2(packs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("packs");
        };
        packs.iter().map(|pack| pack[part]).collect()
    }

    /// The shipped house with its brick, material 0, swapped for green lime wood grown level and
    /// diagonal to every wall (fixture data): a breakable substance bearing by a grain its walls
    /// then declare, whose relief tears only an end square to that grain, so no cut of a wall.
    /// Its chunked walls draw bare however its timber is cut. Its roof is nailed to the gables: laid
    /// loose on walls as light as these, a rest opens under the house's own weight and the load gate
    /// refuses it.
    fn bare_house() -> std::sync::Arc<ConstructionKind> {
        let lime = |text: String| {
            material_renamed(&text, "Brick", "GreenSoftBroadleaf")
                .replace(
                    "material: 0, surface_frame: Upright",
                    "material: 0, surface_frame: Grain((0.70710677, 0.0, 0.70710677))",
                )
                .replacen("\"resting\"", "\"plank_nailed\"", 1)
        };
        let kind = shipped_house_with(lime).expect("a bare wall is admitted");
        assert_eq!(
            kind.asset.materials[0], "GreenSoftBroadleaf",
            "premise: the house's brick is material 0"
        );
        std::sync::Arc::new(kind)
    }

    /// The first element of `kind` its layout splits into two chunks or more and whose relief
    /// draws no break beside any of its chunks drawn alone, so each drawn vertex lies on its
    /// chunk's hull ([`relief`] moves a break's), and its chunks.
    fn chunked_element(kind: &ConstructionKind) -> (usize, std::ops::Range<usize>) {
        (0..kind.layout.element_blocks.len())
            .map(|e| (e, kind.layout.chunks_of(e)))
            .find(|(e, chunks)| {
                let look = ElementLook::of(kind, *e);
                chunks.len() >= 2
                    && (chunks.clone()).all(|c| look.breaks(kind, *e, &|o| o == c).is_empty())
            })
            .expect("the fixture has a chunked element drawn bare")
    }

    /// The shader's tags name authored solids, irrespective of the renderer's vertex topology.
    /// Every triangle must lie on its tagged hull, and every hull plane must remain represented.
    fn assert_tagged_hulls(mesh: &Mesh, hulls: &[(f32, &Block)], origin: Vec3) {
        use crate::construction::schema::PLANE_TOLERANCE_M;
        let positions = float3(mesh, Mesh::ATTRIBUTE_POSITION);
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("u32 indices");
        };
        let tags = tags(mesh);
        assert_eq!(positions.len(), tags.len());
        let mut seen: Vec<_> = hulls
            .iter()
            .map(|(_, block)| vec![false; block.planes.len()])
            .collect();
        let (triangles, remainder) = indices.as_chunks::<3>();
        assert!(
            remainder.is_empty(),
            "triangle indices form complete triples"
        );
        for triangle in triangles {
            let points: [Vec3; 3] =
                std::array::from_fn(|k| Vec3::from_array(positions[triangle[k] as usize]) + origin);
            let tag = tags[triangle[0] as usize];
            assert!(
                triangle.iter().all(|&i| tags[i as usize] == tag),
                "one tag per triangle"
            );
            let area_vector = (points[1] - points[0]).cross(points[2] - points[0]);
            let mut owned = false;
            for (h, (expected, block)) in hulls.iter().enumerate() {
                if tag != *expected
                    || points.iter().any(|p| {
                        block
                            .planes
                            .iter()
                            .any(|(n, offset)| n.dot(*p) - offset > PLANE_TOLERANCE_M)
                    })
                {
                    continue;
                }
                for (f, (n, offset)) in block.planes.iter().enumerate() {
                    if area_vector.dot(*n) > 0.0
                        && points
                            .iter()
                            .all(|p| (n.dot(*p) - offset).abs() < PLANE_TOLERANCE_M)
                    {
                        seen[h][f] = true;
                        owned = true;
                    }
                }
            }
            assert!(
                owned,
                "triangle {points:?} belongs to no authored hull carrying tag {tag}"
            );
        }
        for (h, faces) in seen.iter().enumerate() {
            assert!(
                !faces.is_empty() && faces.iter().all(|&drawn| drawn),
                "every plane of tagged hull {h} is drawn"
            );
        }
    }

    /// A FRAGMENT FINDS ITS OWN CHUNK'S HOLES. The shader reads a face's hole header at its tag − 1,
    /// so every vertex of a swapped chunk's hull carries that chunk's index + 1, every vertex of a
    /// fallen piece's `k`-th chunk `k + 1` (its [`piece_hole_table`]'s header), and every whole
    /// element's vertex 0, which reads no hole. A tag off by one draws a hole in the neighbouring
    /// chunk; a tag on a whole element reads a header that is not its own.
    #[test]
    fn a_swapped_chunk_s_faces_carry_its_index_and_nothing_else_carries_one() {
        let kind = bare_house();
        let layout = &kind.layout;
        let (e, chunks) = chunked_element(&kind);
        let mut shape = Shape::intact(layout);
        let intact: Vec<_> = layout
            .element_blocks
            .iter()
            .map(|block| (0.0, block))
            .collect();
        assert_tagged_hulls(&mesh(&kind), &intact, Vec3::ZERO);
        shape.swapped[e] = true;
        let mut standing: Vec<_> = layout
            .element_blocks
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != e)
            .map(|(_, block)| (0.0, block))
            .collect();
        standing.extend(chunks.clone().map(|c| ((c + 1) as f32, &layout.blocks[c])));
        assert_tagged_hulls(
            &broken_mesh(&kind, &shape, &mut Sections::default()),
            &standing,
            Vec3::ZERO,
        );
        let order = [chunks.start + 1, chunks.start];
        // Fixture: a nonzero origin also checks that ownership uses the authored frame.
        let origin = Vec3::new(0.7, 1.1, -0.4);
        let piece = piece_mesh(&kind, &order.map(|c| c as u16), origin);
        let fallen: Vec<_> = order
            .iter()
            .enumerate()
            .map(|(k, &c)| ((k + 1) as f32, &layout.blocks[c]))
            .collect();
        assert_tagged_hulls(&piece, &fallen, origin);
    }

    /// THE TABLE IS WHAT THE SHADER WALKS (`construction_holes.wesl`): chunk `c`'s header at record `c`
    /// names where its records start, how many holes and how many planes follow: what it is laid of, then each
    /// hole, its [`Solid`] in mesh-local metres (the chunk's centroid plus the record's millimetres), and its
    /// hull's planes. Its own holes come first, then those of the chunks about it, each once and for the coat alone,
    /// so a coat comes off across a chunk's border and stays off when the chunk with the hole is gone. A chunk no
    /// longer standing, or far from every hole, has an empty header. At most [`HOLES_PER_CHUNK`] holes are written
    /// and the header counts exactly those, or the shader reads its planes from the wrong records. The holes are
    /// ASSUMED fixture data, set directly rather than cut by law.
    #[test]
    fn the_hole_table_carries_each_standing_chunk_s_holes_and_hull() {
        let kind = bare_house();
        let layout = &kind.layout;
        let (e, chunks) = chunked_element(&kind);
        let (c, dust) = (chunks.start, chunks.start + 1);
        let mut shape = Shape::intact(layout);
        shape.swapped[e] = true;
        let mut holes = vec![Vec::new(); layout.chunks.len()];
        assert_eq!(hole_table(&kind, &shape, &holes), None, "no hole");

        let round = Hole {
            from: [-120, 40, 0],
            way: [0, 0, i16::MAX],
            long: 250,
            front: 60,
            back: 160,
            speed: 12,
            burst: false,
        };
        let burst = Hole {
            from: [300, -5, 125],
            way: [0, 0, -i16::MAX],
            long: 250,
            front: 210,
            back: 210,
            speed: 9,
            burst: true,
        };
        // In the chunk that is gone: the first once more, another 30 cm beside the one that stands, and one 5 m off.
        let planes = &layout.blocks[c].planes;
        let centroid = kind.baked_centroid(c);
        let side = (planes.iter().map(|&(n, o)| (o - n.dot(centroid)) / n.x))
            .filter(|&x| x > 0.0)
            .fold(f32::INFINITY, f32::min);
        let held_by_dust = |off_mm: Vec3| {
            let from = off_mm + (centroid - kind.baked_centroid(dust)) * 1000.0;
            let from = from.round().to_array().map(|mm| mm as i16);
            Hole { from, ..round }
        };
        let [beside, far] = [0.3, 5.0].map(|m| Vec3::X * (side + m) * 1000.0);
        holes[c] = vec![round, burst];
        holes[dust] = vec![
            held_by_dust(Vec3::from(round.from.map(f32::from))),
            held_by_dust(beside),
            held_by_dust(far),
        ];
        shape.fate[dust] = Fate::Dust;
        let table = hole_table(&kind, &shape, &holes).expect("a standing hole");
        let n = layout.chunks.len();
        let header = table[c];
        assert!(header.x as usize >= n, "its records follow the headers");
        assert_eq!(
            header.y, 3.0,
            "its own two and the one beside it, once each"
        );
        assert_eq!(header.z, planes.len() as f32);
        assert_eq!(
            table[dust],
            Vec4::ZERO,
            "a chunk turned to dust shows no hole"
        );
        // The round's opens its own radius before the face and 16 cm past the back, and widens at 45°
        // over its last 10 cm; the burst's only 5 mm past either, and never widens.
        let cut = &table[header.x as usize + laid(&kind, c, Vec3::ZERO).len()..];
        for (k, (start, axis, rest)) in [
            (
                Vec3::new(-0.12, 0.04, -0.06).extend(0.06),
                Vec3::Z.extend(0.25 + 0.06 + 0.16),
                Vec4::new(0.06 + 0.15, 1.0, 0.16, 0.0),
            ),
            (
                Vec3::new(0.3, -0.005, 0.13).extend(0.21),
                Vec3::NEG_Z.extend(0.26),
                Vec4::new(0.255, 0.0, 0.21, 2.0),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let records = &cut[3 * k..][..3];
            let start = start + centroid.extend(0.0);
            for (got, want) in records.iter().zip([start, axis, rest]) {
                assert!(got.abs_diff_eq(want, 1e-5), "hole {k}: {got}, not {want}");
            }
        }
        assert_eq!(cut[8].w, COAT_ONLY as f32, "a round's, in another chunk");
        let hull: Vec<Vec4> = planes.iter().map(|(n, o)| n.extend(*o)).collect();
        assert_eq!(
            cut[9..][..planes.len()],
            hull[..],
            "the hull's planes follow the holes"
        );

        let pocks = (0..=HOLES_PER_CHUNK as i16).map(|k| {
            let [x, y, z] = round.from;
            let from = [x, y + 5 * k, z];
            Hole { from, ..round }
        });
        holes[c] = pocks.collect();
        let table = hole_table(&kind, &shape, &holes).expect("a standing hole");
        assert_eq!(table[c].y, HOLES_PER_CHUNK as f32);
    }

    /// A CHUNK IS DRAWN OPEN WHERE IT IS CUT ITSELF, AND NOWHERE ELSE: rounds and sight meet it by its own holes, and a
    /// joist's end that the breach in its wall overlaps stands whole for them. Drawn bitten, it would stop what seems to
    /// pass. Mutant: every hole of the table cut. Fixture: an opening 30 cm wide through the middle of every other
    /// chunk of the shipped house, each cut in that one alone.
    #[test]
    fn a_chunk_is_drawn_open_where_it_is_cut_itself() {
        let kind = shipped_house();
        let layout = &kind.layout;
        let through = Hole {
            from: [0, 0, -500],
            way: [0, 0, i16::MAX],
            long: 1000,
            front: 150,
            back: 150,
            speed: 0,
            burst: true,
        };
        let holes: Vec<Vec<Hole>> = (0..layout.blocks.len())
            .map(|c| {
                if c % 2 == 0 {
                    vec![through]
                } else {
                    Vec::new()
                }
            })
            .collect();
        let table = hole_table(&kind, &Shape::intact(layout), &holes).expect("holes");
        let mut coats = 0;
        for (c, own) in holes.iter().enumerate() {
            let [first, count] = [table[c].x, table[c].y].map(|n| n as usize);
            let held: Vec<[Vec4; 3]> = (own.iter())
                .map(|hole| records(hole.solid(kind.baked_centroid(c)), true))
                .collect();
            let cut: &[Vec4] = match count {
                0 => &[],
                _ => &table[first + laid(&kind, c, Vec3::ZERO).len()..][..3 * count],
            };
            let (open, coat): (Vec<&[Vec4]>, Vec<&[Vec4]>) =
                (cut.chunks(3)).partition(|hole| hole[2].w < COAT_ONLY as f32);
            assert_eq!(open, held, "chunk {c}");
            coats += coat.len();
        }
        assert!(coats > 0, "the fixture's holes reach the chunks beside");
    }

    /// THE SHADER READS THE TABLE AS IT IS WRITTEN: its cap on a chunk's holes, by which it sizes its arrays, how
    /// many records what a chunk is laid of takes, what says that a hole takes the coat alone, and how far before the
    /// struck face a hole begins. Another of the first two reads holes and planes from the wrong records, of the third
    /// cuts chunks that stand whole, of the last draws the struck face wider open than it is.
    #[test]
    fn the_shader_reads_as_many_records_as_are_written() {
        let kind = bare_house();
        for (file, what, value) in [
            (
                "construction_holes",
                "HOLES_PER_CHUNK",
                format!("u32 = {HOLES_PER_CHUNK}u"),
            ),
            (
                "construction_holes",
                "COAT_ONLY",
                format!("u32 = {COAT_ONLY}u"),
            ),
            (
                "construction_holes",
                "PAST_M",
                format!("f32 = {}", hole::PAST_M),
            ),
            (
                "construction_torn",
                "LAID_RECORDS",
                format!("u32 = {}u", laid(&kind, 0, Vec3::ZERO).len()),
            ),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("assets/shaders/{file}.wesl"));
            let shader = std::fs::read_to_string(path).expect("the shader");
            assert!(
                shader.contains(&format!("const {what}: {value};")),
                "{file}: {what} is not {value}"
            );
        }
    }

    /// A HOLE'S EDGE FOLLOWS THE BRICKS THE FACE SHOWS: a place on a wall, seen in what it is laid of, lies along its
    /// run and up its courses as its picture has it, and as deep as its face is far, on a standing wall and on a piece
    /// drawn about another origin. Mutant: an offset left out, and a fallen wall's holes cut through its bricks.
    #[test]
    fn a_wall_s_units_lie_where_its_faces_show_them() {
        let kind = shipped_house();
        let c = (0..kind.layout.blocks.len())
            .find(|&c| kind.layout.laid_of_units(c))
            .expect("the shipped house is of brick");
        let look = ElementLook::of(&kind, usize::from(kind.layout.element_of[c]));
        let p = kind.baked_centroid(c);
        for origin in [Vec3::ZERO, Vec3::new(0.7, 1.1, -0.4)] {
            let [run, up, into, cell, _] = laid(&kind, c, origin);
            let place = [run, up, into].map(|axis| axis.truncate().dot(p - origin) + axis.w);
            let units = relief::units("brick").expect("brick is laid in units");
            let want = [
                p.dot(look.run),
                p.y - units.course_phase_m.0,
                p.dot(look.depth.0) - look.depth.1,
            ];
            for (got, want) in place.into_iter().zip(want) {
                assert!((got - want).abs() < 1e-5, "{got}, not {want}");
            }
            assert_eq!(cell.y, units.course_m.0);
        }
    }

    /// Fixture: what every kind [`crowned`] with twigs brings; no file is read of it here.
    fn own_surface() -> OwnSurface {
        OwnSurface {
            bark: "fixture/bark".into(),
            twigs: Some("fixture/twigs".into()),
        }
    }

    /// The limbs `kind` is drawn in.
    fn limbs_of(kind: &mut ConstructionKind) -> &mut Limbs {
        match kind.dressing.get_mut() {
            Some(Dressing {
                crown: Crown::Limbs(limbs),
                ..
            }) => limbs,
            _ => panic!("a kind drawn in limbs"),
        }
    }

    /// `kind`, drawn in limbs, without the twigs they hold.
    fn strip(kind: &mut ConstructionKind) {
        let limbs = limbs_of(kind);
        limbs.twigs = None;
        limbs.brings.as_mut().expect("a bark").twigs = None;
    }

    /// A world holding the stores a view draws from and the constructions' materials ([`Look`]), that of
    /// [`own_surface`] among them, with its twigs and without; it returns the shared surface's handle.
    pub(super) fn shared_look(world: &mut World) -> Handle<ConstructionMaterial> {
        world.init_resource::<PresentationClock>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<ConstructionMaterial>>();
        world.init_resource::<Assets<ShaderBuffer>>();
        let shared_buffer = world
            .resource_mut::<Assets<ShaderBuffer>>()
            .add(crate::construction_surface::no_holes());
        let surface = ConstructionMaterial {
            base: StandardMaterial::default(),
            extension: crate::construction_surface::Surface {
                params: crate::construction_surface::SurfaceParams::shared(),
                albedo: default(),
                normal: default(),
                arm: default(),
                holes: shared_buffer.clone(),
                twigs: None,
                sheet_albedo: default(),
                sheet_normal: default(),
                pressed: shared_buffer,
                terrain_shadow_field: None,
                terrain_shadow: default(),
            },
        };
        let cut_out = crate::construction_surface::cut_out(&surface);
        let mut surfaces = world.resource_mut::<Assets<ConstructionMaterial>>();
        let bark = OwnSurface {
            twigs: None,
            ..own_surface()
        };
        let own = BTreeMap::from([
            (own_surface(), surfaces.add(cut_out)),
            (bark, surfaces.add(surface.clone())),
        ]);
        let shared = surfaces.add(surface);
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<joinery::GlassMaterial>>();
        let cracks = (world.resource_mut::<Assets<StandardMaterial>>()).add(crack_material());
        let glass = (world.resource_mut::<Assets<joinery::GlassMaterial>>()).add(joinery::glass(
            &crate::terrain_shadow::TerrainShadow::default(),
        ));
        world.insert_resource(Look {
            surface: shared.clone(),
            own,
            cracks,
            glass,
        });
        shared
    }

    /// A pose can precede its Battle snapshot. Dressing it against the old construction would
    /// retain a departed construction root forever, hiding valid current debris from the player.
    #[test]
    fn a_streamed_piece_resolves_its_construction_only_in_its_own_world() {
        use crate::world::{CurrentWorld, WorldGeneration};
        // ASSUMED fixture identities and generation numbers; geometry comes from asset data.
        let mut world = World::new();
        shared_look(&mut world);
        world.insert_resource(CurrentWorld(None));
        let kind = bare_house();
        let (_, chunks) = chunked_element(&kind);
        let old = world
            .spawn((
                MapInstance {
                    id: "fixture_construction".to_owned(),
                    ordinal: 3,
                },
                Breakage::new(kind.clone(), 3),
            ))
            .id();
        let carrier = world
            .spawn((
                Piece {
                    construction: 3,
                    chunks: vec![chunks.start as u16],
                    born: 0,
                    retired: None,
                },
                WorldGeneration(2),
                Transform::IDENTITY,
            ))
            .id();
        let mut schedule = Schedule::default();
        schedule.add_systems(dress_pieces);
        schedule.run(&mut world);
        assert!(
            world.get::<PieceDressed>(carrier).is_none(),
            "no authority construction selected"
        );
        world.resource_mut::<CurrentWorld>().0 = Some(WorldGeneration(1));
        schedule.run(&mut world);
        assert!(
            world.get::<PieceDressed>(carrier).is_none(),
            "the future piece waits"
        );
        world.despawn(old);
        let fresh = world
            .spawn((
                MapInstance {
                    id: "fixture_construction".to_owned(),
                    ordinal: 3,
                },
                Breakage::new(kind, 3),
            ))
            .id();
        world.resource_mut::<CurrentWorld>().0 = Some(WorldGeneration(2));
        let admitted = world
            .get::<Piece>(carrier)
            .unwrap()
            .admitted(Some((fresh, world.get::<Breakage>(fresh).unwrap())))
            .unwrap();
        world.entity_mut(carrier).insert(admitted);

        schedule.run(&mut world);
        assert_eq!(
            world.get::<PieceDressed>(carrier).unwrap().construction,
            fresh
        );
    }

    /// A HOLE IS DRAWN BY ITS CONSTRUCTION'S OWN MATERIAL, AND ONLY WHILE IT SHOWS: a construction whose
    /// shown holes stand wears a copy of the shared material, alpha-masked (the variant whose
    /// shader and shadow pass test holes) and binding its table; one with none wears the shared
    /// material, so every construction without a hole keeps the opaque path. The hole is ASSUMED
    /// fixture data.
    #[test]
    fn a_construction_with_a_hole_wears_its_own_masked_material_until_the_hole_goes() {
        let kind = bare_house();
        let mut world = World::new();
        let shared = shared_look(&mut world);
        let (e, chunks) = chunked_element(&kind);
        let mut shape = Shape::intact(&kind.layout);
        shape.swapped[e] = true;
        let mut holes = ShownHoles(vec![Vec::new(); kind.layout.chunks.len()]);
        holes.0[chunks.start].push(Hole {
            from: [0, -60, 0],
            way: [0, i16::MAX, 0],
            long: 120,
            front: 100,
            back: 100,
            speed: 0,
            burst: false,
        });
        let root = world
            .spawn((Breakage::new(kind.clone(), 3), ShownShape(shape), holes))
            .id();
        let view = world
            .spawn((View, MeshMaterial3d(shared.clone()), ChildOf(root)))
            .id();
        let mut schedule = Schedule::default();
        schedule.add_systems(redraw);
        schedule.run(&mut world);
        let worn = world
            .get::<MeshMaterial3d<ConstructionMaterial>>(view)
            .unwrap()
            .0
            .clone();
        assert_ne!(worn, shared, "a holed construction wears its own material");
        let material = world
            .resource::<Assets<ConstructionMaterial>>()
            .get(&worn)
            .unwrap();
        assert_eq!(material.base.alpha_mode, AlphaMode::Mask(0.0));
        let table = hole_table(
            &kind,
            &world.get::<ShownShape>(root).unwrap().0,
            &world.get::<ShownHoles>(root).unwrap().0,
        )
        .unwrap();
        let bound = world
            .resource::<Assets<ShaderBuffer>>()
            .get(&material.extension.holes)
            .unwrap();
        assert_eq!(
            bound.cast_slice::<Vec4>().unwrap(),
            table.as_slice(),
            "it binds the construction's table"
        );

        world.get_mut::<ShownHoles>(root).unwrap().0 = vec![Vec::new(); kind.layout.chunks.len()];
        schedule.run(&mut world);
        let worn = &world
            .get::<MeshMaterial3d<ConstructionMaterial>>(view)
            .unwrap()
            .0;
        assert_eq!(
            *worn, shared,
            "with no hole it wears the shared material again"
        );
    }

    /// A HOLED COPY IS OF WHAT ITS KIND WEARS: a tree with a hole, or a fallen piece of one, still
    /// shows its kites from behind and cut out, and a house with one still culls its walls' backs. A
    /// copy of the opaque surface would lose half of a tree's kites at its first hit. The empty table
    /// is fixture data.
    #[test]
    fn a_holed_copy_is_of_the_material_its_kind_wears() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::render::render_resource::Face;
        let house = (*bare_house()).clone();
        let (tree, _) = crowned(house.clone(), &[0]);
        let mut world = World::new();
        shared_look(&mut world);
        world
            .run_system_once(move |mut surfaces: SurfaceStores| {
                for (kind, culls) in [(&house, Some(Face::Back)), (&tree, None)] {
                    for table in [None, Some(vec![Vec4::ZERO])] {
                        let opaque = culls.is_some() && table.is_none();
                        let worn = surfaces.wear(kind, table).expect("a world that draws");
                        let materials = surfaces.materials.as_ref().expect("a world that draws");
                        let base = &materials.get(&worn).expect("a worn material").base;
                        assert_eq!(base.cull_mode, culls);
                        assert_eq!(base.alpha_mode == AlphaMode::Opaque, opaque);
                    }
                }
            })
            .unwrap();
    }

    /// A FALLEN PIECE KEEPS ITS CHUNKS' HOLES (a hole is matter missing from its chunk): once its
    /// chunks show fallen, a piece one of whose chunks holds a hole wears its own masked material
    /// binding its [`piece_hole_table`], the hole and the hull's planes drawn about the piece's
    /// origin as its mesh is, so every vertex of the mesh lies on the hull the shader tests; a
    /// piece of hole-free chunks keeps the shared material. A view that dropped a falling chunk's
    /// holes, or drew them about the construction's frame instead of the piece's, fails here. The
    /// fates and the hole are ASSUMED fixture state, set directly rather than reached by law.
    #[test]
    fn a_fallen_piece_wears_its_chunks_holes() {
        let kind = bare_house();
        let layout = &kind.layout;
        let mut world = World::new();
        let shared = shared_look(&mut world);
        let (_, chunks) = chunked_element(&kind);
        let (holed, plain) = (chunks.start, chunks.start + 1);
        let mut shape = Shape::intact(layout);
        shape.fate[holed] = Fate::Fallen;
        shape.fate[plain] = Fate::Fallen;
        let hole = Hole {
            from: [0, -60, 0],
            way: [0, i16::MAX, 0],
            long: 120,
            front: 40,
            back: 40,
            speed: 0,
            burst: false,
        };
        let mut holes = ShownHoles(vec![Vec::new(); layout.chunks.len()]);
        holes.0[holed].push(hole);
        world.spawn((
            MapInstance {
                id: "house_0001".to_owned(),
                ordinal: 3,
            },
            Breakage::new(kind.clone(), 3),
            ShownShape(shape),
            holes.clone(),
        ));
        let piece = |world: &mut World, c: usize| {
            world
                .spawn((
                    Piece {
                        construction: 3,
                        chunks: vec![c as u16],
                        born: 0,
                        retired: None,
                    },
                    Transform::IDENTITY,
                ))
                .id()
        };
        let (holed_piece, plain_piece) = (piece(&mut world, holed), piece(&mut world, plain));
        let mut schedule = Schedule::default();
        schedule.add_systems((dress_pieces, show_pieces).chain());
        schedule.run(&mut world);
        schedule.run(&mut world);

        let worn = |world: &World, piece: Entity| {
            let dressed = world.get::<PieceDressed>(piece).expect("dressed");
            assert_eq!(world.get::<Visibility>(piece), Some(&Visibility::Inherited));
            let view = dressed.view;
            let material = world
                .get::<MeshMaterial3d<ConstructionMaterial>>(view)
                .unwrap();
            let mesh = world.get::<Mesh3d>(view).unwrap();
            (material.0.clone(), mesh.0.clone(), dressed.origin)
        };
        assert_eq!(worn(&world, plain_piece).0, shared, "no hole: shared");
        let (material, mesh, origin) = worn(&world, holed_piece);
        assert_ne!(material, shared, "a holed piece wears its own material");
        let material = world
            .resource::<Assets<ConstructionMaterial>>()
            .get(&material)
            .unwrap();
        assert_eq!(material.base.alpha_mode, AlphaMode::Mask(0.0));
        let table = piece_hole_table(&kind, &[holed as u16], &holes.0, origin).unwrap();
        let bound = world
            .resource::<Assets<ShaderBuffer>>()
            .get(&material.extension.holes)
            .unwrap();
        assert_eq!(bound.cast_slice::<Vec4>().unwrap(), table.as_slice());

        let centroid = kind.baked_centroid(holed);
        assert_eq!(
            table[0],
            Vec4::new(1.0, 1.0, layout.blocks[holed].planes.len() as f32, 0.0)
        );
        let cut = &table[1 + laid(&kind, holed, origin).len()..];
        assert!(
            // It opens its own radius before the face.
            (cut[0] - (centroid - origin + Vec3::new(0.0, -0.1, 0.0)).extend(0.04)).length() < 1e-6
        );
        let planes = &cut[3..];
        let mesh = world.resource::<Assets<Mesh>>().get(&mesh).unwrap();
        let positions = float3(mesh, Mesh::ATTRIBUTE_POSITION);
        for p in positions.iter().map(|p| Vec3::from_array(*p)) {
            let out = planes
                .iter()
                .map(|plane| plane.truncate().dot(p) - plane.w)
                .fold(f32::MIN, f32::max);
            assert!(
                out.abs() < 1e-4,
                "vertex {p} off the hull the shader tests by {out}"
            );
        }
    }

    /// The pipeline of each mesh `F` selects.
    fn pipelines<F: bevy::ecs::query::QueryFilter>(world: &mut World) -> Vec<Pipeline> {
        let mut drawn = world.query_filtered::<Entity, (With<Mesh3d>, F)>();
        drawn
            .iter(world)
            .map(|mesh| {
                Pipeline::of::<ConstructionMaterial>(world, mesh)
                    .or_else(|| Pipeline::of::<StandardMaterial>(world, mesh))
                    .or_else(|| Pipeline::of::<joinery::GlassMaterial>(world, mesh))
                    .expect("a mesh here wears a construction's surface, its cracks or its glass")
            })
            .collect()
    }

    /// EVERY MESH A CONSTRUCTION DRAWS HAS ITS PIPELINES AMONG THOSE OF THE UNCULLED [`Specimens`],
    /// or the warm-up that spawns them leaves the player's first break to stall: a construction whole,
    /// then holed, its cracks, a plain fallen piece and a half-size one, against the specimens of the
    /// construction standing whole, one bare, and one drawn in limbs with twigs and without. The fates,
    /// cracks and hole are ASSUMED fixture state, set directly rather than reached by law.
    #[test]
    fn constructions_draw_nothing_the_specimens_lack() {
        let mut plain = stem();
        strip(&mut plain);
        for kind in [
            bare_house(),
            std::sync::Arc::new(stem()),
            std::sync::Arc::new(plain),
        ] {
            draws_nothing_the_specimens_lack(kind);
        }
    }

    fn draws_nothing_the_specimens_lack(kind: std::sync::Arc<ConstructionKind>) {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        shared_look(&mut world);
        let worn = world.resource::<Look>().worn_by(&kind).clone();
        let intact = world.resource_mut::<Assets<Mesh>>().add(mesh(&kind));
        let root = world
            .spawn((
                MapInstance {
                    id: "fixture".to_owned(),
                    ordinal: 3,
                },
                Breakage::new(kind.clone(), 3),
            ))
            .id();
        let whole = (View, Mesh3d(intact), MeshMaterial3d(worn));
        world.spawn((whole, ChildOf(root)));
        let rig = world.spawn_empty().id();
        world
            .run_system_once(
                move |mut specimens: Specimens,
                      mut commands: Commands,
                      mut meshes: ResMut<Assets<Mesh>>| {
                    specimens.spawn(&mut commands, &mut meshes, rig);
                },
            )
            .unwrap();
        let mut drawn = pipelines::<Without<NoFrustumCulling>>(&mut world);

        let (e, chunks) = chunked_element(&kind);
        let (holed, fallen) = (chunks.start, chunks.start + 1);
        let mut shape = Shape::intact(&kind.layout);
        shape.swapped[e] = true;
        shape.cracked.fill(true);
        shape.fate[fallen] = Fate::Fallen;
        let mut holes = ShownHoles(vec![Vec::new(); kind.layout.chunks.len()]);
        holes.0[holed].push(Hole {
            from: [0, -60, 0],
            way: [0, i16::MAX, 0],
            long: 120,
            front: 40,
            back: 40,
            speed: 0,
            burst: false,
        });
        world.entity_mut(root).insert((ShownShape(shape), holes));
        world.spawn((
            Piece {
                construction: 3,
                chunks: vec![fallen as u16],
                born: 0,
                retired: None,
            },
            Transform::IDENTITY,
        ));
        let mut schedule = Schedule::default();
        schedule.add_systems((dress_pieces, show_pieces, redraw).chain());
        schedule.run(&mut world);

        let brick = shipped_house();
        let (c, part) = (0..brick.layout.blocks.len())
            .find_map(|c| Some((c, brick.dressing().halves.of_chunk(c).first()?)))
            .expect("a crushed chunk of the brick house leaves halves");
        let half = halves::half_mesh(&brick, c, part, Vec3::ZERO);
        let half = world.resource_mut::<Assets<Mesh>>().add(half);
        let worn = world.resource::<Look>().worn_by(&brick).clone();
        world.spawn((Mesh3d(half), MeshMaterial3d(worn)));

        let specimens = pipelines::<With<NoFrustumCulling>>(&mut world);
        drawn.extend(pipelines::<Without<NoFrustumCulling>>(&mut world));
        assert_eq!(
            drawn.len(),
            5,
            "the construction whole; then it, its cracks, the piece and a half"
        );
        for key in &drawn {
            assert!(specimens.contains(key), "{key:?} is not in {specimens:?}");
        }
    }

    /// NO EMPTY MESH REACHES A RENDER ENTITY: a construction with nothing left standing holds no
    /// `Mesh3d` and leaves no zero-vertex mesh asset (see
    /// [`crate::track::shadow_proxy::ProxySide::mesh`]), and a record reset that stands it again gives its view a mesh
    /// back. The all-gone shape is ASSUMED fixture state, set directly rather than reached by law.
    #[test]
    fn a_construction_with_nothing_standing_draws_no_mesh_until_it_stands_again() {
        let kind = shipped_house();
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        let shared = world.resource_mut::<Assets<Mesh>>().add(mesh(&kind));
        let intact = Shape::intact(&kind.layout);
        let root = world
            .spawn((Breakage::new(kind, 3), ShownShape(intact.clone())))
            .id();
        let view = world.spawn((View, Mesh3d(shared), ChildOf(root))).id();
        let mut schedule = Schedule::default();
        schedule.add_systems(redraw);
        let mut show = |world: &mut World, shape: &Shape| {
            world.get_mut::<ShownShape>(root).unwrap().0 = shape.clone();
            schedule.run(world);
            let meshes = world.resource::<Assets<Mesh>>();
            assert!(
                meshes.iter().all(|(_, mesh)| mesh.count_vertices() > 0),
                "a zero-vertex mesh asset"
            );
            world
                .get::<Mesh3d>(view)
                .map(|drawn| meshes.get(&drawn.0).map_or(0, Mesh::count_vertices))
        };

        assert!(show(&mut world, &intact).is_some_and(|v| v > 0));
        let gone = Shape {
            swapped: vec![true; intact.swapped.len()],
            fate: vec![Fate::Dust; intact.fate.len()],
            cracked: intact.cracked.clone(),
            separated: intact.separated.clone(),
        };
        assert_eq!(show(&mut world, &gone), None, "nothing stands: no mesh");
        assert!(
            show(&mut world, &intact).is_some_and(|v| v > 0),
            "a reset stands the construction again"
        );
    }

    /// EVERY CHUNK IS DRAWN EVERY FRAME ACROSS ITS FALL, BY EXACTLY ONE OWNER: a replica's carrier
    /// can first hold a pose frames after its fall is presented (interpolation inserts its pose at
    /// its first sample), so its construction keeps drawing the fallen chunks where they stood
    /// until the piece shows, and drops them on the frame it does. A view that dropped them at the
    /// presented fall blinks; one that kept them, or dropped them a frame after the piece showed,
    /// draws them twice. The fates are ASSUMED fixture state, set directly rather than reached by
    /// law.
    #[test]
    fn a_fallen_chunk_stays_on_its_construction_until_its_piece_shows() {
        let kind = bare_house();
        let mut app = App::new();
        shared_look(app.world_mut());
        app.init_resource::<Record>()
            .init_resource::<TrackField>()
            .insert_resource(crate::ClientReplica);
        plugin(&mut app);
        let (e, range) = chunked_element(&kind);
        let fallen: Vec<u16> = range.take(2).map(|c| c as u16).collect();
        let mut shape = Shape::intact(&kind.layout);
        shape.swapped[e] = true;
        for &c in &fallen {
            shape.fate[usize::from(c)] = Fate::Fallen;
        }
        let root = app
            .world_mut()
            .spawn((
                MapInstance {
                    id: "fixture".to_owned(),
                    ordinal: 3,
                },
                Breakage::new(kind, 3),
                ShownShape(shape),
            ))
            .id();
        let view = app.world_mut().spawn((View, ChildOf(root))).id();
        let piece = Piece {
            construction: 3,
            chunks: fallen.clone(),
            born: 0,
            retired: None,
        };
        let admitted = piece
            .admitted(Some((root, app.world().get::<Breakage>(root).unwrap())))
            .unwrap();
        // A carrier before its first interpolated pose: admitted, and no transform yet.
        let carrier = app.world_mut().spawn((piece, admitted)).id();
        let on_construction = |app: &App| {
            let mesh = &app.world().get::<Mesh3d>(view).expect("standing chunks").0;
            let tags = tags(app.world().resource::<Assets<Mesh>>().get(mesh).unwrap());
            fallen
                .iter()
                .filter(|&&c| tags.contains(&(f32::from(c) + 1.0)))
                .count()
        };
        let shown =
            |app: &App| app.world().get::<Visibility>(carrier) == Some(&Visibility::Inherited);

        app.update();
        assert!(!shown(&app), "a carrier with no pose is not dressed");
        assert_eq!(
            on_construction(&app),
            fallen.len(),
            "its construction draws them where they stood"
        );
        app.world_mut()
            .entity_mut(carrier)
            .insert(Transform::IDENTITY);
        app.update();
        assert!(shown(&app), "posed, the piece shows");
        assert_eq!(on_construction(&app), 0, "and its construction drops them");
    }

    /// A split replaces the old carrier at the shared cursor, after all replacement views
    /// have arrived. A late child must not make occupied geometry disappear early.
    #[test]
    fn a_split_waits_for_its_tick_and_every_replacement() {
        for offset in [0, u32::MAX - 10] {
            split_handover(offset);
        }
    }

    fn split_handover(offset: u32) {
        let kind = bare_house();
        let (_, range) = chunked_element(&kind);
        let chunks: Vec<_> = range.take(2).map(|c| c as u16).collect();
        assert_eq!(chunks.len(), 2);
        let mut world = World::new();
        shared_look(&mut world);
        *world.resource_mut::<PresentationClock>() = PresentationClock::At {
            tick: offset.wrapping_add(19),
            overstep: 0.0,
        };
        let mut shape = Shape::intact(&kind.layout);
        for &c in &chunks {
            shape.fate[usize::from(c)] = Fate::Fallen;
        }
        world.spawn((
            MapInstance {
                id: "fixture".to_owned(),
                ordinal: 3,
            },
            Breakage::new(kind, 3),
            ShownShape(shape),
        ));
        let parent = world
            .spawn((
                Piece {
                    construction: 3,
                    chunks: chunks.clone(),
                    born: offset,
                    retired: Some(offset.wrapping_add(20)),
                },
                Transform::IDENTITY,
            ))
            .id();
        let a = world
            .spawn((
                Piece {
                    construction: 3,
                    chunks: vec![chunks[0]],
                    born: offset.wrapping_add(20),
                    retired: None,
                },
                Transform::IDENTITY,
            ))
            .id();
        let mut schedule = Schedule::default();
        schedule.add_systems((dress_pieces, show_pieces).chain());
        schedule.run(&mut world);
        assert_eq!(
            world.get::<Visibility>(parent),
            Some(&Visibility::Inherited)
        );
        assert_eq!(world.get::<Visibility>(a), Some(&Visibility::Hidden));
        *world.resource_mut::<PresentationClock>() = PresentationClock::At {
            tick: offset.wrapping_add(20),
            overstep: 0.0,
        };
        schedule.run(&mut world);
        assert_eq!(
            world.get::<Visibility>(parent),
            Some(&Visibility::Inherited),
            "the late replacement keeps the parent available"
        );
        assert_eq!(
            world.get::<Visibility>(a),
            Some(&Visibility::Hidden),
            "an arrived replacement waits while its parent still draws its chunks"
        );
        let b = world
            .spawn((
                Piece {
                    construction: 3,
                    chunks: vec![chunks[1]],
                    born: offset.wrapping_add(20),
                    retired: None,
                },
                Transform::IDENTITY,
            ))
            .id();
        schedule.run(&mut world);
        assert_eq!(world.get::<Visibility>(parent), Some(&Visibility::Hidden));
        assert_eq!(world.get::<Visibility>(a), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Visibility>(b), Some(&Visibility::Inherited));
        // Fixture backward resync: visibility follows the same discontinuity as the carrier poses.
        *world.resource_mut::<PresentationClock>() = PresentationClock::At {
            tick: offset.wrapping_add(19),
            overstep: 0.0,
        };
        schedule.run(&mut world);
        assert_eq!(
            world.get::<Visibility>(parent),
            Some(&Visibility::Inherited)
        );
        assert_eq!(world.get::<Visibility>(a), Some(&Visibility::Hidden));
        assert_eq!(world.get::<Visibility>(b), Some(&Visibility::Hidden));
        *world.resource_mut::<PresentationClock>() = PresentationClock::At {
            tick: offset.wrapping_add(20),
            overstep: 0.0,
        };
        schedule.run(&mut world);
        assert_eq!(world.get::<Visibility>(parent), Some(&Visibility::Hidden));
        assert_eq!(world.get::<Visibility>(a), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Visibility>(b), Some(&Visibility::Inherited));
    }

    /// Fixture: the places of a kite's corners in the twig picture.
    const KITE_UV: [[f32; 2]; 4] = [[0.25, 1.0], [0.5, 0.5], [0.25, 0.0], [0.125, 0.625]];

    /// Fixture: a kite of the limb "twig" grown from `base` through `corners`.
    fn kite(base: Vec3, corners: [Vec3; 4]) -> drawn::Kite {
        drawn::Kite {
            limb: "twig".into(),
            base: base.to_array(),
            corners: corners.map(|corner| corner.to_array()),
            uv: KITE_UV,
            shades: [1.0; 4],
        }
    }

    /// Fixture: the drawn wood of a `kind` none of whose limbs is solid: a triangle near and one far, both
    /// clear of every fixture construction; and what its dressing says holds the near one, its first law
    /// chunk.
    fn hung(kind: &ConstructionKind) -> (String, drawn::View) {
        let [x, y, z] = kind.asset.chunks[kind.layout.chunks[0] as usize].centroid;
        let wood = |z: f32| {
            let corner = |x: f32, y: f32| ([x, y, z], [0.0, 0.0, 1.0], [x, -y]);
            let patch = Patch {
                corners: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)],
                shades: Vec::new(),
                skies: Vec::new(),
                triangles: vec![[0, 1, 2]],
            };
            BTreeMap::from([("twig".to_owned(), patch)])
        };
        let far = drawn::Far {
            gap_m: checked::of(0.25),
            parts: wood(99.25),
        };
        let drawn = drawn::View {
            near: wood(99.0),
            far: vec![far],
            kites: Vec::new(),
            pieces: None,
        };
        (format!("\"twig\": Hung(({x:?}, {y:?}, {z:?}))"), drawn)
    }

    /// Fixture: the sRGB of a crown, which no other face of a crowned fixture wears.
    const CROWN_SRGB: Vec3 = Vec3::new(0.2, 0.4, 0.1);

    /// Fixture: what a dressing file states of a bark's tints, foot and top.
    const BARK_TINTS: [&str; 2] = [
        r#"bark_foot_srgb: ((0.1, 0.2, 0.3), Fixture("bark"))"#,
        r#"bark_top_srgb: ((0.9, 0.6, 0.5), Fixture("bark"))"#,
    ];

    /// Fixture: a dressing file's crown of limbs, each held as `near` lists them; with `twigs`, tinted
    /// [`CROWN_SRGB`].
    pub(super) fn limbed(near: &str, twigs: bool) -> String {
        let OwnSurface { bark, twigs: own } = own_surface();
        let tints = BARK_TINTS.join(", ");
        let twigs = own.filter(|_| twigs).map_or_else(
            || "None".to_owned(),
            |picture| format!("Some((picture: {picture:?}, {}))", crown_srgb()),
        );
        format!("Limbs(bark: {bark:?}, {tints}, near: {{{near}}}, twigs: {twigs})")
    }

    fn crown_srgb() -> String {
        let [r, g, b] = CROWN_SRGB.to_array();
        format!("srgb: (({r}, {g}, {b}), Fixture(\"crown\"))")
    }

    /// Fixture: a dressing file for `kind` of no coat and a crown of the `kites` given, tinted
    /// [`CROWN_SRGB`], each as the point it grows from and its corners; and the shapes that draw it.
    fn dressed(kind: &ConstructionKind, kites: &[(Vec3, [Vec3; 4])]) -> (String, drawn::View) {
        let (near, mut drawn) = hung(kind);
        drawn.kites = (kites.iter())
            .map(|&(base, corners)| kite(base, corners))
            .collect();
        let crown = limbed(&near, !kites.is_empty());
        (format!("(coats: [], crown: {crown})"), drawn)
    }

    /// The dressing `text` of `kind`, no near part of which breaks with its solid, in the shapes `drawn`.
    fn resolve(
        kind: &ConstructionKind,
        text: &str,
        drawn: Option<&drawn::View>,
    ) -> Result<Dressing, String> {
        let (shapes, halves) = (drawn.map(drawn::View::write), unhalved(&kind.layout));
        let files = Files {
            dressing: text,
            shapes: shapes.as_deref(),
            halves: Some(&halves),
        };
        Dressing::resolve(files, "", &kind.asset, &kind.layout, ShapeFile::Baked)
    }

    /// Fixture: the halves of a construction laid out as `layout`, whose chunks leave none.
    fn unhalved(layout: &Layout) -> String {
        let laid = (0..layout.blocks.len()).filter(|&c| layout.laid_of_units(c));
        let rows = laid.map(|c| format!("(chunk: {}, parts: []),", layout.chunks[c]));
        format!("[{}]", rows.collect::<String>())
    }

    /// The outline in the twig picture `path` of each spray that a shipped kind's kites wear, each once:
    /// foot, right, tip, left; v down.
    pub(crate) fn sprays(path: &str) -> Vec<[Vec2; 4]> {
        let mut worn = Vec::new();
        for limbs in shipped_kinds().filter_map(|kind| kind.dressing().limbs()) {
            for (kite, _) in limbs.kites() {
                let outline = kite.uv.map(Vec2::from_array);
                let picture = limbs.brings.as_ref().and_then(|own| own.twigs.as_deref());
                if picture == Some(path) && !worn.contains(&outline) {
                    worn.push(outline);
                }
            }
        }
        worn
    }

    /// The owner of each kite of the crown, in its file's order.
    fn owners_of(dressing: &Dressing) -> Vec<usize> {
        (dressing.limbs().into_iter().flat_map(Limbs::kites))
            .map(|(kite, _)| kite.owner)
            .collect()
    }

    /// Fixture: `kind` drawn as timber throughout, as one drawn in limbs must be ([`refuse_bricks`]).
    fn timber(mut kind: ConstructionKind) -> ConstructionKind {
        kind.asset.materials.fill("Wood".into());
        kind
    }

    /// `kind`, all [`timber`], with a fixture dressing: one kite grown from each of chunks `owners`'
    /// centroids, its far corners 0.3 m out along a distinct axis per kite (fixture data). Returns the
    /// kind and each kite's first corner, asset frame.
    pub(super) fn crowned(
        kind: ConstructionKind,
        owners: &[usize],
    ) -> (ConstructionKind, Vec<Vec3>) {
        let mut kind = timber(kind);
        let mut kites = Vec::new();
        let mut firsts = Vec::new();
        for (k, &c) in owners.iter().enumerate() {
            let base = Vec3::from_array(kind.asset.chunks[kind.layout.chunks[c] as usize].centroid);
            let out = Vec3::new(0.3, 0.05 * k as f32, 0.0);
            let up = Vec3::Y * 0.2;
            firsts.push(base);
            kites.push((base, [base, base + out, base + out + up, base + up]));
        }
        let (text, drawn) = dressed(&kind, &kites);
        let dressing = resolve(&kind, &text, Some(&drawn)).expect("a crown");
        kind.dressing = dressing.into();
        assert_eq!(
            owners_of(kind.dressing()),
            owners,
            "a kite belongs to the chunk holding its base"
        );
        (kind, firsts)
    }

    /// Fixture: the kind `id` of `library` grows a kite of twigs and brings `own`, for a world that
    /// stands one.
    pub(crate) fn grow_twigs(
        library: &mut super::super::ConstructionLibrary,
        id: &str,
        own: &OwnSurface,
    ) {
        let kind = library
            .kinds
            .get_mut(id)
            .expect("the library holds the kind");
        let (mut grown, _) = crowned((**kind).clone(), &[0]);
        limbs_of(&mut grown).brings = Some(own.clone());
        *kind = std::sync::Arc::new(grown);
    }

    /// How many faces `mesh` draws each kite in `firsts` as, drawn `origin` back from the asset
    /// frame: crown-tinted vertices at its first corner.
    fn kite_faces(mesh: &Mesh, firsts: &[Vec3], origin: Vec3) -> Vec<usize> {
        let crown = tint("the fixture's", CROWN_SRGB).expect("an sRGB colour");
        let positions = float3(mesh, Mesh::ATTRIBUTE_POSITION);
        let colors = colours(mesh);
        firsts
            .iter()
            .map(|first| {
                positions
                    .iter()
                    .zip(colors)
                    .filter(|(p, color)| {
                        **color == crown && (Vec3::from_array(**p) + origin).distance(*first) < 1e-5
                    })
                    .count()
            })
            .collect()
    }

    /// PLAYERS SEE EACH KITE EXACTLY ONCE, ON THE MATTER HOLDING ITS BASE, AT THE SHARED CURSOR. The
    /// shipped view plugin over a fixture house whose two chunks each grow a kite: a fallen group's
    /// carrier arriving before the cursor reaches its fall leaves both kites on the standing
    /// construction; at the fall's tick the fallen chunk's kite leaves with its piece and the other
    /// stays; a chunk turned to dust draws its kite nowhere. A view that draws every kite on every mesh
    /// duplicates one; one that keeps a fallen chunk's kite on the construction leaves it on departed
    /// matter; one that hands a kite over when the carrier arrives moves it before the cursor. The
    /// construction and its piece wear what their kind wears ([`Look::worn_by`]) throughout: in the
    /// opaque surface a fallen kite is a solid leaf. Ticks are fixture data.
    #[test]
    fn each_kite_is_drawn_once_by_the_matter_holding_its_base() {
        use crate::construction::breakage::RecordJoint;
        let source = Breakage::new(shipped_house(), 3);
        let structure = &source.live.structure;
        let fallen = structure.clear().next().expect("fixture: a clear chunk");
        let dusted = (0..structure.chunks.len())
            .find(|&c| structure.buried(c))
            .unwrap();
        let causes = structure
            .joints
            .iter()
            .enumerate()
            .filter(|(_, joint)| {
                joint.a == fallen || joint.b == super::super::fracture::Side::Chunk(fallen)
            })
            .map(|(j, _)| Event::Separate(RecordJoint(structure.wire(j))));
        let (kind, firsts) = crowned((*shipped_house()).clone(), &[fallen, dusted]);
        let kind = std::sync::Arc::new(kind);
        let mut app = App::new();
        app.add_plugins(plugin).init_resource::<TrackField>();
        let world = app.world_mut();
        shared_look(world);
        let worn = world.resource::<Look>().worn_by(&kind).clone();
        world.insert_resource(Time::<Fixed>::from_duration(
            crate::sim_tick::SIM_STEP.timestep,
        ));
        world.insert_resource(Record {
            entries: causes
                .map(|event| (event, 10))
                .chain([(Event::Dust(dusted as u16, [0; 3]), 12)])
                .map(|(event, tick)| crate::construction::breakage::Entry {
                    construction: 3,
                    event,
                    tick,
                })
                .collect(),
            ..default()
        });
        let intact = world.resource_mut::<Assets<Mesh>>().add(mesh(&kind));
        let root = world
            .spawn((
                MapInstance {
                    id: "fixture".to_owned(),
                    ordinal: 3,
                },
                Breakage::new(kind, 3),
                Transform::IDENTITY,
            ))
            .id();
        let view = world
            .spawn((
                View,
                Mesh3d(intact),
                MeshMaterial3d(worn.clone()),
                ChildOf(root),
            ))
            .id();
        let carrier = world
            .spawn((
                Piece {
                    construction: 3,
                    chunks: vec![fallen as u16],
                    born: 10,
                    retired: None,
                },
                Transform::IDENTITY,
            ))
            .id();
        // Per kite: its faces on the construction, then on the carrier while shown.
        let drawn = |app: &mut App, tick: u32| {
            *app.world_mut().resource_mut::<PresentationClock>() = PresentationClock::At {
                tick,
                overstep: 0.0,
            };
            app.update();
            let world = app.world();
            let meshes = world.resource::<Assets<Mesh>>();
            let standing = world
                .get::<Mesh3d>(view)
                .map_or(vec![0; firsts.len()], |m| {
                    kite_faces(meshes.get(&m.0).unwrap(), &firsts, Vec3::ZERO)
                });
            let dressed = world
                .get::<PieceDressed>(carrier)
                .expect("dressed on arrival");
            for matter in [view, dressed.view] {
                let surface = world.get::<MeshMaterial3d<ConstructionMaterial>>(matter);
                assert_eq!(
                    surface.map(|surface| &surface.0),
                    Some(&worn),
                    "the material under a kite at tick {tick}"
                );
            }
            let shown = world.get::<Visibility>(carrier) == Some(&Visibility::Inherited);
            let piece = world.get::<Mesh3d>(dressed.view).unwrap();
            let carried = kite_faces(meshes.get(&piece.0).unwrap(), &firsts, dressed.origin);
            let carried: Vec<usize> = carried.iter().map(|n| if shown { *n } else { 0 }).collect();
            (standing, carried)
        };
        for (tick, standing, carried) in [
            (5, [1, 1], [0, 0]),
            (10, [0, 1], [1, 0]),
            (12, [0, 0], [1, 0]),
        ] {
            assert_eq!(
                drawn(&mut app, tick),
                (standing.to_vec(), carried.to_vec()),
                "a kite at tick {tick}: the fall is at 10, the dust at 12"
            );
        }
    }

    /// A KITE IS CUT OUT ALONG ITS OWN SPRAY AND BY NO HOLE: each of its vertices carries the twigs'
    /// lane, the authored place in the picture and no hole tag, on a construction whose every chunk
    /// is drawn for itself. In metres, as a hull face's UV is, it would show the picture's sprays at
    /// random; under its chunk's tag a hole in the trunk would cut its twigs too.
    #[test]
    fn a_kite_carries_its_lane_and_its_place_in_the_picture() {
        let (kind, _) = crowned((*shipped_house()).clone(), &[0, 1]);
        let mut shape = Shape::intact(&kind.layout);
        shape.swapped.fill(true);
        let mesh = broken_mesh(&kind, &shape, &mut Sections::default());
        let (
            Some(VertexAttributeValues::Float32x4(colors)),
            Some(VertexAttributeValues::Float32x2(uvs)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_COLOR),
            mesh.attribute(Mesh::ATTRIBUTE_UV_0),
        )
        else {
            panic!("colours and places in the picture");
        };
        let (shown, tags) = (packs(&mesh, 0), packs(&mesh, 1));
        let crown = tint("the fixture's", CROWN_SRGB).expect("an sRGB colour");
        let kites: Vec<usize> = (0..colors.len()).filter(|&k| colors[k] == crown).collect();
        assert_eq!(kites.len(), 2 * KITE_UV.len());
        for (&k, uv) in kites.iter().zip(KITE_UV.iter().cycle()) {
            assert_eq!((shown[k], tags[k], uvs[k]), (Shown::Twig.code(), 0.0, *uv));
        }
    }

    /// A KITE IS AS DARK AS ITS CORNERS SAY: all twigs are lit alike, so that a hedge's, many deep, would else be one
    /// flat sheet. Mutants: the shades left in the file; one corner's given to all four.
    #[test]
    fn a_kite_is_as_dark_as_its_corners_say() {
        let kind = shipped_house();
        let base = Vec3::from(kind.asset.chunks[kind.layout.chunks[0] as usize].centroid);
        let shades = [1.0, 0.75, 0.5, 0.25];
        let corners = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y].map(|at| base + at);
        let file = drawn::Kite {
            shades,
            ..kite(base, corners)
        };
        let mut faces = Faces::default();
        let kite = Kite::resolve(&file, &kind.layout).expect("a sound kite");
        faces.kite(&kite, [0.5, 0.25, 0.125, 1.0], Vec3::ZERO);
        let lit = shades.map(|shade| [0.5 * shade, 0.25 * shade, 0.125 * shade, 1.0]);
        assert_eq!(faces.colors, lit);
    }

    /// A KITE HAS ONE OWNER, OR THE CONSTRUCTION IS REFUSED: its base inside a chunk names that
    /// chunk, a base on a face two chunks share names the lower, and a base outside the
    /// construction, a kite off its plane or one reaching out of the twig picture is refused before
    /// play naming the fix. Fixture points are offsets from shipped chunk centroids.
    #[test]
    fn a_kite_s_owner_is_unique_and_a_stray_kite_is_refused() {
        let kind = timber((*shipped_house()).clone());
        let joint = kind
            .layout
            .joints
            .iter()
            .find(|joint| matches!(joint.b, Side::Chunk(_)))
            .expect("the house has a chunk-to-chunk joint");
        let Side::Chunk(b) = joint.b else {
            unreachable!("filtered above")
        };
        let grown = |base: Vec3, corners: [Vec3; 4]| {
            let (text, drawn) = dressed(&kind, &[(base, corners)]);
            resolve(&kind, &text, Some(&drawn))
        };
        let flat = |base: Vec3| {
            let (x, y) = (Vec3::X * 0.1, Vec3::Y * 0.1);
            grown(base, [base, base + x, base + x + y, base + y])
        };
        let shared = flat(joint.centroid).expect("a base on a shared face");
        assert_eq!(owners_of(&shared), [joint.a.min(b)]);
        let (lo, hi) = kind.bounds();
        let error = flat(hi + (hi - lo)).unwrap_err();
        assert!(error.contains("lies in no chunk"), "{error}");
        let bent = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
        let error = grown(Vec3::ZERO, bent).expect_err("a stray kite");
        assert!(error.contains("one plane"), "{error}");
        let (text, mut drawn) = dressed(&kind, &[(Vec3::ZERO, bent)]);
        drawn.kites[0].uv[3][1] = -0.625;
        let error = resolve(&kind, &text, Some(&drawn)).expect_err("a stray kite");
        assert!(
            error.contains("a kite of \"twig\"") && error.contains("uv"),
            "{error}"
        );
    }

    /// EVERYTHING A KIND WEARS IS STATED BY ITS OWN FILES, OR THE KIND IS REFUSED BEFORE PLAY: a coat without
    /// its side or its visual, one of a visual no construction wears, one on a part that is not there or has
    /// another, limbs without their bark, either of its tints, what holds them or a word on twigs, twigs
    /// without their picture or their tint, a coat beside bark, a tint off the sRGB range, and a file that
    /// leaves out its coats or its crown are refused naming the field. So are limbs with no shape file, and
    /// one that draws a part or kites the dressing leaves out, or none it names. A default would draw a new
    /// kind bare, or as another, with nothing said. Limbs without twigs bring no picture. Colours are
    /// fixture data.
    #[test]
    fn a_dressing_that_leaves_out_what_its_kind_wears_is_refused() {
        let kind = timber((*shipped_house()).clone());
        let parts = format!("parts: [{:?}]", kind.asset.elements[0].part);
        let srgb = r#"srgb: ((0.4, 0.3, 0.2), Fixture("tint"))"#;
        let bright = srgb.replace("0.4", "1.4");
        let (side, visual) = ("side: All", "visual: \"dark_planks\"");
        let coat = format!("({parts}, {side}, {visual})");
        let coats = format!("coats: [{coat}]");
        let crown = "crown: Bare";
        let (bark, picture) = (r#"bark: "a""#, r#"picture: "b""#);
        let whole = format!("({coats}, {crown})");
        resolve(&kind, &whole, None).expect("a whole dressing");
        let (near, wood) = hung(&kind);
        let near = format!("near: {{{near}}}");
        let tints = BARK_TINTS.join(", ");
        let foot = Vec3::from_array(kind.asset.chunks[kind.layout.chunks[0] as usize].centroid);
        let (x, y) = (Vec3::X * 0.1, Vec3::Y * 0.1);
        let leafy = drawn::View {
            kites: vec![kite(foot, [foot, foot + x, foot + x + y, foot + y])],
            ..wood.clone()
        };
        let twigs = format!("twigs: Some(({picture}, {srgb}))");
        let limbed = format!("crown: Limbs({bark}, {tints}, {near}, {twigs})");
        let grown = format!("(coats: [], {limbed})");
        resolve(&kind, &grown, Some(&leafy)).expect("a whole dressing with twigs");
        let bare = grown.replace(&twigs, "twigs: None");
        let resolved = resolve(&kind, &bare, Some(&wood)).expect("limbs without twigs");
        assert_eq!(resolved.brings().expect("a bark").twigs, None);
        let [foot, top] = BARK_TINTS;
        for (part, field) in [
            (bark, "`bark`"),
            (foot, "`bark_foot_srgb`"),
            (top, "`bark_top_srgb`"),
            (near.as_str(), "`near`"),
            (picture, "`picture`"),
        ] {
            let text = grown.replace(&format!("{part}, "), "");
            let error = resolve(&kind, &text, Some(&leafy)).unwrap_err();
            assert!(error.contains(field), "without its {field}: {error}");
        }
        for (part, field) in [(srgb, "`srgb`"), (twigs.as_str(), "`twigs`")] {
            let text = grown.replace(&format!(", {part}"), "");
            let error = resolve(&kind, &text, Some(&leafy)).unwrap_err();
            assert!(error.contains(field), "without its {field}: {error}");
        }
        for (text, field) in [
            (format!("({crown})"), "`coats`"),
            (format!("({coats})"), "`crown`"),
            (whole.replace(&format!("{side}, "), ""), "`side`"),
            (whole.replace(&format!(", {visual}"), ""), "`visual`"),
            (whole.replace("dark_planks", "rolled_steel"), "rolled_steel"),
            (whole.replace(&parts, "parts: [\"spire\"]"), "spire"),
            (whole.replace(&coat, &format!("{coat}, {coat}")), "coats[1]"),
        ] {
            let error = resolve(&kind, &text, None).unwrap_err();
            assert!(error.contains(field), "{text}: {error}");
        }
        let stick = ("stick".to_owned(), leafy.near["twig"].clone());
        let mut more = leafy.clone();
        more.near.extend([stick.clone()]);
        let other = drawn::View {
            near: [stick].into(),
            ..leafy.clone()
        };
        for (text, drawn, field) in [
            (format!("({coats}, {limbed})"), Some(&leafy), "coats: "),
            (
                grown.replace(srgb, &bright),
                Some(&leafy),
                "crown.twigs.srgb",
            ),
            (
                grown.replace("(0.1,", "(-0.1,"),
                Some(&leafy),
                "crown.bark_foot_srgb",
            ),
            (
                grown.replace("(0.9,", "(1.9,"),
                Some(&leafy),
                "crown.bark_top_srgb",
            ),
            (grown.clone(), Some(&wood), "crown.twigs"),
            (bare, Some(&leafy), "crown.twigs"),
            (grown.clone(), None, ".view.glb: there is none"),
            (
                grown.clone(),
                Some(&more),
                "\"stick\": the dressing does not name it",
            ),
            (
                grown,
                Some(&other),
                "\"twig\": the dressing names it, and no shape file draws it",
            ),
            (whole, Some(&leafy), "the view file beside it"),
        ] {
            let error = resolve(&kind, &text, drawn).unwrap_err();
            assert!(error.contains(field), "{text}: {error}");
        }
    }

    /// NO BRICK IS DRAWN AS WOOD: whatever is bared of a kind drawn in limbs shows split wood, so one that
    /// holds bricks is refused by the brick's name, by the bake and by every peer.
    /// Fixture: the shipped house, brick under a timber roof, and the same of timber alone.
    #[test]
    fn a_kind_drawn_in_limbs_that_holds_bricks_is_refused() {
        let house = (*shipped_house()).clone();
        let (text, drawn) = dressed(&house, &[]);
        let error = resolve(&house, &text, Some(&drawn)).unwrap_err();
        assert!(error.contains("\"Brick\""), "{error}");
        resolve(&timber(house), &text, Some(&drawn)).expect("a kind of timber alone");
    }

    /// EVERY PART OF A THING PUT TOGETHER SHOWS ITS OWN SURFACE, near and far, under its own tint, in the material
    /// that all constructions share ([`Look::worn_by`]), and a part has one surface in every far shape that
    /// draws it. Kites, which no surface of it wears, are refused, as is a shape that cannot be drawn, by the view
    /// file and what mends it. Mutants: the first surface taken for all, which draws a wagon's canvas as planks;
    /// the kites passed over, which loses them unsaid; a far shape asked for every part the dressing names, which
    /// leaves the coarsest none to drop. Fixture: the shipped house of timber, a triangle of each of two layers
    /// on it, the second alone in the coarser far shape.
    #[test]
    fn a_laid_crown_wears_each_surface_in_its_own_layer() {
        let kind = timber((*shipped_house()).clone());
        let [x, y, z] = kind.asset.chunks[kind.layout.chunks[0] as usize].centroid;
        let worn = [("dark_planks", 0.25), ("plaster", 0.75)];
        let corner = |u: f32, v: f32| ([x + u, y + v, z], [0.0, 0.0, 1.0], [u, -v]);
        let patch = Patch {
            corners: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)],
            shades: Vec::new(),
            skies: Vec::new(),
            triangles: vec![[0, 1, 2]],
        };
        let shape = BTreeMap::from(worn.map(|(visual, _)| (visual.to_owned(), patch.clone())));
        let far = |gap: f32, parts: Parts| drawn::Far {
            gap_m: checked::of(gap),
            parts,
        };
        let coarsest = BTreeMap::from([("plaster".to_owned(), patch)]);
        let drawn = drawn::View {
            near: shape.clone(),
            far: vec![far(0.1, shape), far(0.2, coarsest)],
            kites: Vec::new(),
            pieces: None,
        };
        let surfaces = worn.map(|(visual, grey)| {
            let srgb = format!("(({grey}, {grey}, {grey}), Fixture(\"tint\"))");
            format!(
                "(visual: {visual:?}, foot_srgb: {srgb}, top_srgb: {srgb}, \
                 near: {{{visual:?}: ({x}, {y}, {z})}}, far: [{visual:?}])"
            )
        });
        let text = format!(
            "(coats: [], crown: Laid(surfaces: [{}]))",
            surfaces.join(", ")
        );
        let laid = resolve(&kind, &text, Some(&drawn)).expect("a laid crown");
        let at = Vec3::new(x, y, z);
        let (right, up) = (Vec3::X * 0.1, Vec3::Y * 0.1);
        let kited = drawn::View {
            kites: vec![kite(at, [at, at + right, at + right + up, at + up])],
            ..drawn.clone()
        };
        let mut turned = drawn;
        let patch = turned.far[1].parts.get_mut("plaster");
        patch.expect("a part").triangles[0].swap(0, 1);
        let words = "far 2 wood of \"plaster\"";
        for (drawn, words) in [(kited, "twigs: "), (turned, words)] {
            let error = resolve(&kind, &text, Some(&drawn)).expect_err("a fault in its shapes");
            let named = error.starts_with(&format!("{}.view.glb: {words}", kind.asset.id));
            let mended = error.ends_with(super::super::BAKE_AGAIN);
            assert!(named && mended, "{words}: {error}");
        }
        assert_eq!(laid.brings(), None);
        let wood = &laid.limbs().expect("drawn as limbs are").wood;
        for (shape, worn) in [
            (wood.near(), &worn[..]),
            (wood.far[0].faces.clone(), &worn[..]),
            (wood.far[1].faces.clone(), &worn[1..]),
        ] {
            assert_eq!(shape.packs.len(), 3 * worn.len());
            for (k, &(visual, grey)) in worn.iter().enumerate() {
                let layer = Layer::of_visual(visual).expect("a layer");
                let shown = Shown::Laid {
                    coat: layer,
                    bare: layer,
                };
                let tint = tint("the fixture's", Vec3::splat(grey)).expect("an sRGB colour");
                assert_eq!(shape.packs[3 * k], [shown.code(), 0.0], "{visual}");
                assert_eq!(shape.colors[3 * k], tint, "{visual}");
            }
        }
    }

    /// Fixture: a triangle on the side of a leaning limb, a metre across the limb and two along it, and which
    /// way runs across.
    fn leaning_wood() -> (Patch, Vec3) {
        let (n, along) = (Vec3::Z, Vec3::new(0.6, 0.8, 0.0));
        let across = along.cross(n);
        let corner = |at: Vec3, uv: [f32; 2]| (at.to_array(), n.to_array(), uv);
        let patch = Patch {
            corners: vec![
                corner(Vec3::ZERO, [0.0, 0.0]),
                corner(across, [1.0, 0.0]),
                corner(across + 2.0 * along, [1.0, -2.0]),
            ],
            shades: Vec::new(),
            skies: Vec::new(),
            triangles: vec![[0, 1, 2]],
        };
        (patch, across)
    }

    /// Fixture: the tint that leaves a picture as it is.
    const PLAIN: BarkTint = BarkTint {
        foot: Vec4::ONE,
        top: Vec4::ONE,
        top_m: 1.0,
    };

    /// What `patch` draws as the bough of a tree's near shape, or of what `shown` says.
    fn drawn_in(shown: Shown, patch: &Patch) -> Result<Faces, String> {
        let wear = Wear { shown, tint: PLAIN };
        Faces::wood("near", NEAR_SHARE_MIN, [("bough", patch, wear)])
    }

    /// What `patch` draws as the bough of a tree's near shape.
    fn drawn_wood(patch: &Patch) -> Result<Faces, String> {
        drawn_in(Shown::Bark, patch)
    }

    /// THE LIGHT IN A BARK'S FURROWS FALLS FROM THE SIDE IT COMES FROM, however the limb leans: from the
    /// places a file gives its corners in the picture comes the way the picture's right runs over the
    /// wood. A generator may lay the picture mirrored on one side of a limb: its relief then still stands
    /// out of the wood. Mutant: v read upward, or a hand always 1, which light furrows as ridges.
    #[test]
    fn drawn_wood_lights_its_bark_as_it_lies() {
        let (wood, across) = leaning_wood();
        let (mut mirrored, _) = leaning_wood();
        for (_, _, uv) in &mut mirrored.corners {
            uv[0] = -uv[0];
        }
        // Mirrored, the picture's right turns about, and its hand with it: its up stays along the limb.
        for (wood, right) in [(wood, across.extend(1.0)), (mirrored, -across.extend(1.0))] {
            let drawn = drawn_wood(&wood).expect("sound wood");
            assert_eq!(drawn.packs, [[Shown::Bark.code(), 0.0]; 3]);
            for tangent in drawn.tangents {
                let tangent = Vec4::from_array(tangent);
                assert!(tangent.abs_diff_eq(right, 1e-5), "{tangent}, not {right}");
            }
        }
    }

    /// A SHADED CORNER IS DARKER THAN ITS PICTURE BY ITS OWN SHARE, and no others: its light alone, never what it
    /// lets through. Mutants: the shades left out, which draws a wagon's joints as clean as its boards; those of
    /// one part laid on the next.
    #[test]
    fn a_shade_darkens_its_own_corner() {
        let (plain, _) = leaning_wood();
        let shaded = Patch {
            shades: vec![1.0, 0.5, 0.25],
            ..plain.clone()
        };
        let wear = Wear {
            shown: Shown::Bark,
            tint: PLAIN,
        };
        let parts = [&plain, &shaded].map(|patch| ("bough", patch, wear));
        let drawn = Faces::wood("near", NEAR_SHARE_MIN, parts).expect("sound wood");
        let grey = |shade: f32| [shade, shade, shade, 1.0];
        assert_eq!(drawn.colors, [1.0, 1.0, 1.0, 1.0, 0.5, 0.25].map(grey));
    }

    /// WOOD THAT WOULD DRAW BLACK, SMEARED OR WITH A HOLE IS REFUSED BEFORE PLAY, by the bake and by
    /// every peer, naming its limb and the corner or the triangle. Each case is a sound triangle with
    /// one fault.
    #[test]
    fn wood_that_cannot_be_drawn_is_refused_by_its_limb() {
        let cases: [(fn(&mut Patch), &str); 5] = [
            (|patch| patch.corners[1].1 = [0.0, 0.0, 2.0], "corners[1]"),
            (|patch| patch.triangles[0].swap(0, 1), "counter-clockwise"),
            (|patch| patch.corners[2].2 = [2.0, 0.0], "bark's picture"),
            // A corner no triangle names.
            (|patch| patch.corners.push(patch.corners[0]), "corners[3]"),
            // A second triangle on the first one's longest side, its picture folded back over that side.
            (
                |patch| {
                    let along = Vec3::new(1.2, 1.6, 0.0).to_array();
                    patch.corners.push((along, [0.0, 0.0, 1.0], [2.0, -2.0]));
                    patch.triangles.push([0, 2, 3]);
                },
                "mirrored on one side",
            ),
        ];
        for (k, (fault, words)) in cases.into_iter().enumerate() {
            let (mut patch, _) = leaning_wood();
            fault(&mut patch);
            let error = drawn_wood(&patch).expect_err("a fault");
            assert!(
                error.contains("near") && error.contains("\"bough\"") && error.contains(words),
                "case {k}: {error}"
            );
        }
        let error = drawn_wood(&Patch::default()).expect_err("nothing drawn");
        assert!(error.contains("near: draw"), "{error}");
    }

    /// A PART LIES ON ITS SHEET: a sheet shows one thing in one place, so a corner past its edge, which would show
    /// what lies at the other one, is refused by its part and number; a layer runs on for ever. Mutants: the edge
    /// of a layer minded, or that of a sheet not; one of its two ways alone read.
    #[test]
    fn a_part_past_the_edge_of_its_sheet_is_refused() {
        let worn = |visual| {
            let layer = Layer::of_visual(visual).expect("a visual of the constructions");
            let shown = Shown::Laid {
                coat: layer,
                bare: layer,
            };
            (shown, layer.sheet_side_m())
        };
        let (sheet, side_m) = worn("firewood");
        let side_m = side_m.expect("the premise: a sheet");
        // It spans 0.2 m across the picture and 0.4 m up it.
        let at = |u: f32, v: f32| {
            let (mut patch, _) = leaning_wood();
            for (_, _, uv) in &mut patch.corners {
                *uv = [uv[0] * 0.2 + u, uv[1] * 0.2 + v];
            }
            patch
        };
        drawn_in(sheet, &at(0.0, 0.4)).expect("on it, from its corner on");
        for past in [
            at(-0.05, 0.4),
            at(side_m - 0.05, 0.4),
            at(0.0, 0.3),
            at(0.0, side_m + 0.05),
        ] {
            let error = drawn_in(sheet, &past).expect_err("past an edge");
            assert!(error.contains("\"bough\": corners["), "{error}");
            drawn_in(worn("dark_planks").0, &past).expect("a layer has none");
        }
    }

    /// ITS SHARE OF THE SKY REACHES A SHEET'S SHADER, corner by corner, and is refused on what wears none, whose
    /// shader reads something else in that number. Mutants: the shares left out, which leaves straw at a stack's
    /// foot as light as straw in the open; those of a layer or a bark let by.
    #[test]
    fn a_share_of_the_sky_is_a_sheets_alone() {
        let (mut patch, _) = leaning_wood();
        for (_, _, uv) in &mut patch.corners {
            *uv = [uv[0] * 0.2, uv[1] * 0.2 + 0.4];
        }
        patch.skies = vec![1.0, 0.5, 0.25];
        let laid = |visual| {
            let layer = Layer::of_visual(visual).expect("a visual of the constructions");
            Shown::Laid {
                coat: layer,
                bare: layer,
            }
        };
        let drawn = drawn_in(laid("firewood"), &patch).expect("on a sheet");
        assert_eq!(
            drawn.colors.iter().map(|c| c[3]).collect::<Vec<_>>(),
            patch.skies
        );
        for bare in [laid("dark_planks"), Shown::Bark] {
            let error = drawn_in(bare, &patch).expect_err("no sheet");
            assert!(error.contains("\"bough\": it wears no sheet"), "{error}");
        }
    }

    /// BARK HAS ONE TINT IN ONE PLACE, WHATEVER DRAWS IT: near or far, whole, broken or fallen, it is
    /// the tree's own blend from foot to top at the height it grew at, so no tree changes colour as it
    /// breaks or as the eye nears it. Mutants: a piece tinted by where it is drawn; a shape, or a part of
    /// one, blended over its own height; the blend read after the file's sRGB, not in linear light.
    #[test]
    fn bark_wears_the_tint_of_the_height_it_grew_at() {
        let mut world = World::new();
        let (kind, shapes) = grown_tree(&mut world);
        let highest = DRAWN[3][1].y;
        let mut broken = Shape::intact(&kind.layout);
        broken.swapped.fill(true);
        let origin = Vec3::new(3.0, 0.4, -2.0);
        let chunks: Vec<u16> = (0..kind.layout.blocks.len() as u16).collect();
        let meshes = world.resource::<Assets<Mesh>>();
        let linear = |srgb: [f32; 3]| Color::srgb_from_array(srgb).to_linear().to_vec4();
        let [foot, top] = [[0.1, 0.2, 0.3], [0.9, 0.6, 0.5]].map(linear);
        for (shape, mesh, origin) in [
            (
                "near",
                meshes.get(&shapes.near).unwrap().clone(),
                Vec3::ZERO,
            ),
            (
                "far",
                meshes.get(&shapes.far[0].1).unwrap().clone(),
                Vec3::ZERO,
            ),
            (
                "broken",
                broken_mesh(&kind, &broken, &mut Sections::default()),
                Vec3::ZERO,
            ),
            ("fallen", piece_mesh(&kind, &chunks, origin), origin),
        ] {
            let (positions, colors) = (float3(&mesh, Mesh::ATTRIBUTE_POSITION), colours(&mesh));
            let shown = packs(&mesh, 0);
            let mut heights = Vec::new();
            for k in (0..shown.len()).filter(|&k| shown[k] == Shown::Bark.code()) {
                let share = (positions[k][1] + origin.y) / highest;
                let tint = foot + (top - foot) * share;
                let drawn = Vec4::from_array(colors[k]);
                assert!(
                    drawn.abs_diff_eq(tint, 1e-5),
                    "{shape} at {share} of its height: {drawn}, not {tint}"
                );
                heights.push(share);
            }
            heights.sort_by(f32::total_cmp);
            let (Some(low), Some(high)) = (heights.first(), heights.last()) else {
                panic!("{shape} draws no bark");
            };
            assert!(
                low.abs() < 1e-5 && (high - 1.0).abs() < 1e-5,
                "{shape}: bark from foot to top, not {low} to {high}"
            );
        }
    }

    /// Fixture: [`stem`], its near mesh and its [`Shapes`] in `world`'s stores.
    fn grown_tree(world: &mut World) -> (ConstructionKind, Shapes) {
        let kind = stem();
        world.init_resource::<Assets<Mesh>>();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let near = meshes.add(mesh(&kind));
        let shapes = Shapes::of(&kind, &near, &mut meshes).expect("a kind drawn in limbs");
        (kind, shapes)
    }

    /// A WHOLE TREE DRAWS THE COARSEST SHAPE WHOSE DIFFERENCE FITS THE PIXEL BUDGET, IN A SIGHT AS OUT OF
    /// IT, AND LOSES NO TWIG BY IT. A gunner looks at trees from 500 m through a sight that
    /// draws them larger: a law of metres would show them the crude shape, and a tree thinner of twigs
    /// far away would hide a tank from one player and not from the other. The distance is that of the
    /// tree's box, so a crown over the eye is near. Expected from the angle
    /// the gap spans; fields, budgets and the pose are fixture data. Mutants: the distance to the
    /// tree's foot; the first shape that fits, which leaves the coarser ones undrawn; a far shape without
    /// its kites; a broken tree given a whole one's mesh.
    #[test]
    fn a_whole_tree_draws_the_shape_its_pixels_ask_for() {
        use crate::view::ViewFacts;
        const LINES: f32 = 1440.0;
        let mut world = World::new();
        let (kind, shapes) = grown_tree(&mut world);
        let limbs = kind.dressing().limbs().expect("a tree");
        let firsts: Vec<Vec3> = (limbs.kites()).map(|(kite, _)| kite.corners[0]).collect();
        let meshes = world.resource::<Assets<Mesh>>();
        let [(gap, far), (wider, coarsest)] = &shapes.far[..] else {
            panic!("premise: the fixture has two far shapes");
        };
        for shape in [&shapes.near, far, coarsest] {
            let twigs = kite_faces(meshes.get(shape).unwrap(), &firsts, Vec3::ZERO);
            assert_eq!(twigs, [1], "the same kite on every shape");
        }
        let pose = Transform::from_xyz(40.0, 3.0, -70.0).with_rotation(Quat::from_rotation_y(0.7));
        let (lo, hi) = shapes.bounds;
        let tree = world
            .spawn((
                shapes.clone(),
                Mesh3d(shapes.near.clone()),
                GlobalTransform::from(pose),
            ))
            .id();
        let eye = world.spawn((PlayerView, GlobalTransform::IDENTITY)).id();
        let mut schedule = Schedule::default();
        schedule.add_systems(select_shapes);
        // The shape drawn where `gap` covers `px` pixels, on the box's middle line.
        let mut drawn = |world: &mut World, (field, budget): (f32, f32), gap: f32, px: f32| {
            let facts = ViewFacts::new(field, LINES).expect("a measured view");
            world.insert_resource(ViewProfile::of(facts, budget));
            let off = gap * LINES / (2.0 * (field / 2.0).tan() * px);
            let at = lo.midpoint(hi).with_x(hi.x + off);
            let at = GlobalTransform::from_translation(pose.transform_point(at));
            world.entity_mut(eye).insert(at);
            schedule.run(world);
            world
                .get::<Mesh3d>(tree)
                .expect("the tree's mesh")
                .0
                .clone()
        };
        let bare = (std::f32::consts::FRAC_PI_4, 1.0);
        for view in [bare, (0.3, 1.0), (bare.0, 2.0)] {
            for (gap, px, shape) in [
                (gap, 1.01, &shapes.near),
                (gap, 0.99, far),
                (wider, 1.01, far),
                (wider, 0.99, coarsest),
            ] {
                assert_eq!(
                    drawn(&mut world, view, *gap, px * view.1),
                    *shape,
                    "{gap} m apart over {px} of the budget, field and budget {view:?}"
                );
            }
        }
        let broken = OwnMesh {
            cracks: None,
            sections: Sections::default(),
        };
        world.entity_mut(tree).insert(broken);
        assert_eq!(drawn(&mut world, bare, *gap, 1.01), *coarsest, "left alone");
    }

    /// A TREE'S FIRST HIT CHANGES NOTHING IT DRAWS, AND WHAT GOES TAKES ITS OWN WOOD: with an element
    /// swapped it draws the bark it drew whole, not the hulls under it; its upper chunks gone, it draws
    /// the stump's; stood again by a new record, it shares its kind's mesh with every other whole tree
    /// and [`select_shapes`] asks about it once more. The swap and the fates are ASSUMED fixture state,
    /// set directly rather than reached by law.
    #[test]
    fn a_broken_tree_draws_the_wood_it_has_left() {
        let mut world = World::new();
        let (kind, shapes) = grown_tree(&mut world);
        // A stump ends in splinters, which reach past the plane its chunks end on.
        let splinter = Vec2::Y * tear_m(&kind);
        let near = shapes.near.clone();
        let whole = Shape::intact(&kind.layout);
        let root = world
            .spawn((
                Breakage::new(std::sync::Arc::new(kind), 3),
                ShownShape(whole.clone()),
            ))
            .id();
        let view = world
            .spawn((View, shapes, Mesh3d(near.clone()), ChildOf(root)))
            .id();
        let mut schedule = Schedule::default();
        schedule.add_systems(redraw);
        // Whether it draws the shared mesh, how high and how wide, and whether it is asked about.
        let mut show = |world: &mut World, shape: &Shape| {
            world.get_mut::<ShownShape>(root).unwrap().0 = shape.clone();
            schedule.run(world);
            let drawn = &world.get::<Mesh3d>(view).expect("it stands").0;
            let mesh = world.resource::<Assets<Mesh>>().get(drawn).unwrap();
            let reach = (triangles(mesh).into_iter().flatten()).fold(Vec3::ZERO, Vec3::max);
            let asked = world.get::<OwnMesh>(view).is_none();
            (*drawn == near, reach.truncate(), asked)
        };
        let mut broken = whole.clone();
        broken.swapped[0] = true;
        let mut stump = broken.clone();
        stump.fate[2..].fill(Fate::Dust);
        let [_, foot, _, top, bough] = DRAWN.map(|[_, hi]| hi);
        let all = Vec2::new(bough.x, top.y);
        for (shape, shared, wood, more) in [
            (&whole, true, all, Vec2::ZERO),
            (&broken, false, all, Vec2::ZERO),
            (&stump, false, foot.truncate(), splinter),
            (&whole, true, all, Vec2::ZERO),
        ] {
            let (one, reach, asked) = show(&mut world, shape);
            assert_eq!([one, asked], [shared; 2]);
            let within = reach.clamp(wood, wood + more);
            assert!(reach.abs_diff_eq(within, 1e-5), "{reach}, not {wood}");
        }
    }

    /// A COAT STAYS ON A SIDE A NEIGHBOUR COVERS IN PART: a lintel's end on a pier's side strips none
    /// of it, and that end, which the side covers whole, is bare. Fixture: [`opening_wall`]
    /// coated throughout, its lintel's ends each on part of a pier's side and its first pier's foot
    /// on the ground. A rule that bares every side a neighbour touches bares the pier's; one that
    /// reads no neighbour coats the lintel's ends. A level top wears none, so a threshold is no white
    /// slab.
    #[test]
    fn a_side_covered_in_part_keeps_its_coat() {
        let size = Vec3::new(4.0, 3.0, 0.25);
        let mut kind = opening_wall(size, Vec3::new(1.0, 0.8, 0.0), Vec3::new(2.5, 2.2, size.z));
        let text = r#"(
            coats: [(
                parts: ["pier", "lintel"], side: All, visual: "plaster",
            )],
            crown: Bare,
        )"#;
        kind.dressing = (resolve(&kind, text, None).expect("a coated wall")).into();
        let coated = |e: usize, side: Vec3| {
            let faces = hull_faces(&kind.asset.elements[e].points());
            let (n, corners) = (faces.iter())
                .find(|(n, _)| n.dot(side) > ON_PLANE_MIN_COS)
                .expect("a box has a side each way");
            hull_skin(&kind, e, *n, corners) != Skin::BARE
        };
        let (pier, lintel) = (0, 3);
        assert!(coated(pier, Vec3::X), "the pier's side beside the lintel");
        assert!(coated(lintel, Vec3::NEG_Y), "the lintel's open underside");
        assert!(!coated(lintel, Vec3::Y), "nothing holds on a level top");
        for (e, side) in [
            (lintel, Vec3::X),
            (lintel, Vec3::NEG_X),
            (pier, Vec3::NEG_Y),
        ] {
            assert!(!coated(e, side), "element {e}'s covered side {side}");
        }
    }

    /// PLASTER COMES OFF AT A HOUSE'S CORNERS AND FOOT, AND NOT ALL ROUND EVERY WINDOW: every point of a coated
    /// wall carries how far it is from the corner, wherever the wall lies about the construction's origin, and how
    /// high it stands, a lintel's underside too, and an opening's sides carry that they turn none. Under the coat
    /// each face still names its own matter, which a hole in it shows. A roof's covering lies on what faces out
    /// alone. Fixture: [`opening_wall`], whose origin is its end.
    #[test]
    fn a_coat_knows_where_its_wall_turns_a_corner() {
        let size = Vec3::new(4.0, 3.0, 0.25);
        let mut kind = opening_wall(size, Vec3::new(1.0, 0.8, 0.0), Vec3::new(2.5, 2.2, size.z));
        let parts: BTreeSet<&String> = kind.asset.elements.iter().map(|e| &e.part).collect();
        let parts = format!("parts: {parts:?}")
            .replace('{', "[")
            .replace('}', "]");
        let coated = |side: &str| {
            let text =
                format!(r#"(coats: [({parts}, side: {side}, visual: "plaster")], crown: Bare)"#);
            resolve(&kind, &text, None).expect("a coated wall")
        };
        let (all, outside) = (coated("All"), coated("Outside"));
        kind.dressing = all.into();
        let coat = Layer::of_visual("plaster").expect("a layer");
        let (mut along, mut beside) = (0, 0);
        for (e, element) in kind.asset.elements.iter().enumerate() {
            let look = ElementLook::of(&kind, e);
            let shown = Shown::Laid {
                coat,
                bare: look.layer,
            };
            for (n, corners) in hull_faces(&element.points()) {
                let skin = hull_skin(&kind, e, n, &corners);
                if skin == Skin::BARE {
                    continue; // Another element or the ground covers it.
                }
                let mut faces = Faces::default();
                faces.face(n, &corners, &look, Vec3::ZERO, (0.0, skin));
                assert!(faces.packs.iter().all(|pack| *pack == [shown.code(), 0.0]));
                let to_corner = |k: usize| faces.colors[k][3] - faces.uvs[k][0].abs();
                for (k, p) in corners.iter().enumerate() {
                    // An underside, level, tells its height to half its own depth.
                    let height_m = -faces.uvs[k][1];
                    assert!(
                        (height_m - p.y).abs() < size.z / 2.0 + 1e-4,
                        "{p}: {height_m}"
                    );
                    if n.z.abs() > ON_PLANE_MIN_COS {
                        let end_m = p.x.min(size.x - p.x);
                        assert!((to_corner(k) - end_m).abs() < 1e-4, "{p}: {}", to_corner(k));
                        along += 1;
                    } else if (0.5..size.x - 0.5).contains(&p.x) && n.x != 0.0 {
                        assert!(to_corner(k) > size.x, "{p} beside the opening");
                        beside += 1;
                    }
                }
            }
        }
        assert!(
            along > 0 && beside > 0,
            "{along} on the wall, {beside} beside"
        );
        let covered = |dressing: &Dressing, out: Vec3| {
            let mut planes = dressing.coats.iter().flatten().map(|((n, o), _)| (n, o));
            planes.any(|(n, o)| n.dot(out) > ON_PLANE_MIN_COS && *o < size.x / 2.0)
        };
        assert!(
            covered(kind.dressing(), Vec3::X),
            "the first pier's side to the opening"
        );
        assert!(!covered(&outside, Vec3::X), "faces the middle");
        assert!(covered(&outside, Vec3::NEG_X) && covered(&outside, Vec3::Z));
    }

    /// A COAT LIES ON THE ORIGINAL EXTERIOR, AND EVERY CUT SHOWS THE MATTER: of the standing chunks of a
    /// construction coated throughout, a face on a plane of its element with open air before it wears
    /// the coat, and one inside its element does not, nor the foundation's underside, nor a level top.
    /// The oracle is independent geometry: whether the face lies on its element's boundary, and
    /// whether a point just outside it is in no element. What a neighbour covers in part is
    /// `a_side_covered_in_part_keeps_its_coat`'s. Mutants: a view that coats every face, which
    /// plasters a broken wall's inside; one that coats none. Fixture: the shipped house, every chunk
    /// of every element shown swapped.
    #[test]
    fn a_coat_is_on_the_original_exterior_and_every_cut_is_bare() {
        let mut kind = (*shipped_house()).clone();
        let parts: BTreeSet<&String> = kind.asset.elements.iter().map(|e| &e.part).collect();
        let parts = (parts.iter())
            .map(|part| format!("{part:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        let text =
            format!(r#"(coats: [(parts: [{parts}], side: All, visual: "plaster")], crown: Bare)"#);
        kind.dressing = (resolve(&kind, &text, None).expect("a coated house")).into();
        let coat = Layer::of_visual("plaster").expect("a layer");
        let mut shape = Shape::intact(&kind.layout);
        shape.swapped.fill(true);
        let mesh = broken_mesh(&kind, &shape, &mut Sections::default());
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("u32 indices");
        };
        let (shown, tags) = (packs(&mesh, 0), tags(&mesh));
        let (mut coated, mut cut) = (0, 0);
        for (triangle, first) in triangles(&mesh).iter().zip(indices.iter().step_by(3)) {
            let k = *first as usize;
            let [a, b, c] = *triangle;
            let n = (b - a).cross(c - a).normalize();
            let centre = (a + b + c) / 3.0;
            // Each vertex's chunk: its hole tag − 1, every element being swapped.
            let e = usize::from(kind.layout.element_of[tags[k] as usize - 1]);
            let boundary = (kind.layout.element_blocks[e].planes.iter()).any(|(out, offset)| {
                out.dot(n) > 0.999
                    && (triangle.iter())
                        .all(|p| (out.dot(*p) - offset).abs() < CRACK_FACE_TOLERANCE_M)
            });
            let probe = centre + n * 0.01;
            let covered = (kind.layout.element_blocks.iter())
                .any(|block| (block.planes.iter()).all(|(out, offset)| out.dot(probe) < *offset));
            if boundary && covered {
                continue; // A neighbour's.
            }
            let underside = n.y < -0.999
                && (centre.y - kind.asset.foundation_y_m).abs() < CRACK_FACE_TOLERANCE_M;
            let exterior = boundary && !underside && n.y < 0.999;
            let bare = ElementLook::of(&kind, e).layer;
            let coat = if exterior { coat } else { bare };
            assert_eq!(
                shown[k],
                Shown::Laid { coat, bare }.code(),
                "element {e}, the face at {centre} facing {n}"
            );
            *(if exterior { &mut coated } else { &mut cut }) += 1;
        }
        assert!(
            coated > 0 && cut > 0,
            "{coated} coated, {cut} bare triangles"
        );
    }

    /// A STEP TELLS HOW FAR EACH PIECE WENT IN IT, NOT THAT IT CAME TO BE THERE: what is heard of a piece
    /// is read off its speed (`sfx::breaking`), and of a tank off what it lost. Mutants: a new piece told
    /// to have come from the origin, one that lies still told at all, a way that starts where an earlier
    /// step did.
    #[test]
    fn a_step_tells_what_moved_in_it() {
        let mut world = World::new();
        world.init_resource::<Messages<StepShown>>();
        world.init_resource::<crate::ShotClock>();
        let piece = Piece {
            construction: 0,
            chunks: vec![0],
            born: 0,
            retired: None,
        };
        let at = |x: f32| Position(Vec3::X * x);
        let piece = world.spawn((piece, at(5.0), Rotation::default())).id();
        // The tank is where the piece is, and goes as fast as that is far.
        let speed = |x: f32| LinearVelocity(Vec3::X * x);
        let tank = (crate::tank::Tank, at(5.0), Rotation::default(), speed(5.0));
        let tank = world.spawn(tank).id();
        let tell = world.register_system(tell_steps);
        let mut step = |x: f32| {
            world.entity_mut(piece).insert(at(x));
            world.entity_mut(tank).insert((at(x), speed(x)));
            world.run_system(tell).unwrap();
            let mut told = world.resource_mut::<Messages<StepShown>>();
            let told: Vec<_> = told.drain().collect();
            let [step] = &told[..] else {
                panic!("one step is told at a time");
            };
            (step.moved.clone(), step.tanks.clone())
        };
        let pose = |x: f32| Isometry3d::from_translation(Vec3::X * x);
        let drove = |was: f32, is: f32| Drove {
            tank,
            from: pose(was),
            to: pose(is),
            mps: [was, is],
        };
        assert_eq!(step(5.0), (vec![], vec![]));
        assert_eq!(step(5.0), (vec![], vec![drove(5.0, 5.0)]));
        for (was, is) in [(5.0, 6.0), (6.0, 8.0)] {
            let (from, to) = (pose(was), pose(is));
            let went = (vec![Moved { piece, from, to }], vec![drove(was, is)]);
            assert_eq!(step(is), went);
        }
        assert_eq!(step(8.0), (vec![], vec![drove(8.0, 8.0)]));
    }
}
