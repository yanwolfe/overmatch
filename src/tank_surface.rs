//! The tank surface: every drawn primitive wearing a material that names a visual
//! (`assets/materials/materials.ron`) draws through ONE generic [`TankSurfaceMaterial`] — the
//! material's visual from the shared library (`assets/materials/visuals.ron`), then what its tank
//! wears ([`coat`]), where the visual takes paint: a paint of its kind's livery (`kind::livery`), its
//! camouflage and the number on its turret, weathered ([`weather`]) with dirt in its seams ([`seams`]) and
//! stains where its crew has left them, worn off where hands and boots go ([`wear`]) along the sharp edges
//! ([`edges`]); over it all, the dust and mud it has driven through (`tank_dirt`); and what rounds
//! have left, cut through them ([`hits`]). Design, the material table and the library:
//! `.agents/docs/design/tank-surfaces.md`.
//!
//! VIEW ONLY (ADR-0014). Nothing here is sim state: the dedicated server never reads the library,
//! never builds the material, and parses a material's visual key as text and nothing more.
//!
//! # Entry points
//!
//! - [`plugin`]: the material and the dress, mounted by `kind::look::plugin` wherever tanks are shown.
//! - [`SurfacePlan`]: a kind's surfaces before its model has landed. [`SurfacePlan::of`] reads the view
//!   file before the first frame, refuses what cannot be drawn and asks for every map;
//!   [`SurfacePlan::make`] makes the materials when the glb has landed, for the kind's [`Look`].
//! - [`dress`]: on a tank's `WorldInstanceReady`, every primitive in the look's [`Surfaces`] swaps its
//!   `StandardMaterial` for its surface and takes the tag that names its tank's slot and its rest
//!   frame ([`tank_slot`]). A primitive whose material names no visual (a proxy, a crew witness), or
//!   that glTF leaves unnamed, keeps the glb's own, and so does a bare track shoe with all that hangs
//!   under it, which nothing draws: the belt draws the shoe, in its [`shoe::ShoeFinish`].
//!
//! # Invariants
//!
//! - ONE MATERIAL PER (KIND, GLB MATERIAL, PATTERNED), shared by every tank of the kind, whatever it
//!   wears, and by the warm-up, so a battle of one kind draws at most twice as many surface materials
//!   as the glb has materials.
//! - THE REST TABLE IS MADE ONCE PER KIND, from the view file, and never resized: one row for each shape of
//!   each primitive, the near one and then its far ones, whose edges differ. The shader's rest frame
//!   (`assets/shaders/tank_surface.wesl`) is the mesh-local frame through every node up to, and not
//!   including, the first the tank file articulates, so plates of one rigid part share it and a moving
//!   part carries it. A piece with a lengthwise grain has one of its own ([`along`]).
//! - A PART IS FOUND BY NAME, its node's and its material's, so every node of a view file has a name of
//!   its own; [`Parts::read`] refuses any other file.
//! - A TANK LANDS WHOLE. Bevy draws nothing of a material whose images are not yet on the GPU, so
//!   every map is among the loads the game waits for before a tank stands ([`SurfacePlan::of`],
//!   [`PresentationLoads`]), and a dress asks for none. The armour sandbox waits for no load: its
//!   target stands from the first frame, each surface undrawn until its maps are in.
//! - A MAP IS BOUND AS IT WAS PREPARED. A finished surface material's bind group holds its maps'
//!   GPU textures as they were when it prepared, and nothing here rebinds it. A map reloaded with
//!   its descriptor unchanged keeps its texture (bevy writes the new texels into it); one whose
//!   size, format or mips change gets a new texture the material never sees. No build reloads a
//!   map: bevy's `file_watcher` feature is off (`Cargo.toml`) and nothing calls
//!   `AssetServer::reload`. Hot reload, if turned on, wants a rebind: on an
//!   `AssetEvent::<Image>::Modified`, mark every surface material binding that image modified.
//! - A RUNG WEARS ITS SOURCE'S MATERIAL, and its tag with a row of its own (`tank_slot::tag_of_shape`),
//!   so a LOD switch changes the silhouette and nothing else.
//! - Rows are rigid up to a uniform scale: the shader takes their 3×3 as the normal's rotation and
//!   renormalises. [`Parts::read`] refuses a worn rest frame with unequal or nonorthogonal axes beyond
//!   [`UNIFORM_SCALE_TOLERANCE`], naming the view file, node and export fix.

use std::collections::{BTreeMap, HashMap, HashSet};

use bevy::asset::{AssetEventSystems, RenderAssetUsages, uuid_handle};
use bevy::gltf::GltfMaterialName;
use bevy::image::{CompressedImageFormats, ImageSampler, ktx2_buffer_to_image};
use bevy::math::Affine3A;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat, encase,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};
use serde::Deserialize;
use serde::de::{self, Deserializer};

use crate::assets::PresentationLoads;
use crate::contact_shade;
use crate::geometry_lod::certificate::{
    Certificate, TrioMember, YearFile, verify_member, verify_year,
};
use crate::keyed_map::KeyedMap;
use crate::kind::livery::{Livery, Number};
use crate::kind::look::WITH_ITS_SCENE;
use crate::kind::{Kind, Look, stance};
use crate::provenance::Sourced;
use crate::render_policy::VisualScope;
use crate::spec::{TankSpec, versions};
use crate::substances::SubstanceRegistry;
use crate::tank_dirt;
use crate::tank_slot::{self, Frame, Slot};
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};
use crate::warm_up;
use crate::world::{MapEncoding, MapTiling, required_map, surface_sampler};

pub(crate) mod coat;
mod edges;
mod hits;
pub(crate) mod marks;
mod seams;
pub(crate) mod shoe;
mod wear;
mod weather;

use coat::Coats;
use edges::{EdgeFile, Edges, Listed};
use seams::{BODIES, Cells, Laid, Placed, SeamFile};
use wear::Wear;
use weather::Strengths;
pub(crate) use weather::rubbed_to_m;

/// A tank's drawn surface: bevy's `StandardMaterial` carrying the lighting parameters and, for a
/// finish, its look; extended with [`TankSurface`] (the visual's maps, every tank's coat, the rest
/// table, the shared noise).
pub(crate) type TankSurfaceMaterial = ExtendedMaterial<StandardMaterial, TankSurface>;

const SHADER: &str = "shaders/tank_surface.wesl";
/// The shared visual library, relative to the asset root.
const VISUALS_PATH: &str = "materials/visuals.ron";
/// The noise every grain reads, relative to the asset root (`scripts/visuals/surface_noise.py`).
const NOISE_PATH: &str = "materials/surface_noise.ktx2";
/// The noise, fixed so that a tank's surfaces and its belts bind one ([`lay_noise`]).
pub(crate) const NOISE: Handle<Image> = uuid_handle!("5e1c3f0a-9b7d-4c62-8a45-73d9e6b1c208");

/// The extension's flags (`FLAG_*` in the shader). The visual ships maps.
const FLAG_MAPS: u32 = 1;
/// The visual takes the tank's paint.
const FLAG_PAINT: u32 = 2;
/// The part wears its tank's pattern ([`Part::patterned`]).
const FLAG_PATTERNED: u32 = 4;
/// The visual carries a [`Grain`].
const FLAG_GRAIN: u32 = 8;
/// How far a rest row's axis lengths may differ, relative to the first, before its node is refused
/// as non-uniformly scaled. The shader turns normals by the row's 3×3 where the inverse
/// transpose is due, so a stretch of `1 + s` along one axis leans a normal by at most about `s` rad
/// (DERIVED: the angle between `M n` and `M⁻ᵀ n` for `M = diag(1 + s, 1, 1)`, at its worst 45° off
/// the axis): under 0.06° here, below anything a pixel shows (ASSUMED).
const UNIFORM_SCALE_TOLERANCE: f32 = 1e-3;

/// How far outside the box of its part a stain may lie, m: a place is written to the millimetre.
const STAIN_OFF: f32 = 0.001;

/// The visual bare steel has where a tank's paint is gone, and where something keeps it bright.
const UNDER_PAINT: &str = "worn_steel";
const POLISHED: &str = "polished_steel";

/// Metres from one wooden piece's stretch of wood to the next. Resolution: longer than any piece, so
/// that no two share one.
const PIECE: f32 = 5.0;

/// What a view file says of the primitives that wear a surface.
pub(crate) struct Parts {
    /// By the names of their node and of their glTF material.
    worn: BTreeMap<(String, String), Part>,
    /// The rest table.
    rows: Vec<RestRow>,
    /// What each painted part in the turret's own frame covers of its side, along (Z) and up (Y), m.
    walls: Vec<Rect>,
    /// Where each node stands, by its name.
    stands: HashMap<String, Stand>,
    /// What the tank's `.wear.ron` says has stained the parts this year has.
    stains: Vec<Placed>,
}

/// Where a node stands on its tank at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stand {
    /// What it moves with: 0 the hull, and a number each for what the tank file moves.
    mover: u32,
    /// From its own frame to the rest frame of that.
    rest: Affine3A,
}

/// The mover of a primitive whose row holds a frame no mark is given in, a piece of wood ([`along`]).
const NO_MOVER: u32 = u32::MAX;

impl Stand {
    /// The top of a view file.
    const HULL: Self = Self {
        mover: 0,
        rest: Affine3A::IDENTITY,
    };
}

struct Part {
    /// The key of its material's visual.
    visual: &'static str,
    /// Whether it wears a paint's pattern: it is painted, and neither it nor what it hangs from is left
    /// alone.
    patterned: bool,
    place: Place,
}

/// Where a part rests: whose frame, and its row of the rest table.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    frame: Frame,
    row: u32,
}

/// What the rest table says of a part beyond where it rests.
struct About<'a, E> {
    /// [`tank_dirt::wheels`].
    wheels: &'a HashMap<&'a str, Vec4>,
    wear: &'a Wear,
    /// [`Listed::shapes`].
    shapes: E,
}

impl Parts {
    /// Those of `kind` in its view file `file`, which the `certificate` names, and what lies where on them:
    /// their sharp edges, seams, drips and stains. Refuses what [`Self::read`] and [`Self::admit`] do.
    pub(crate) fn of(
        document: &gltf::Document,
        file: &str,
        certificate: &Certificate,
        kind: &Kind,
        library: &VisualLibrary,
    ) -> (Self, Laid) {
        let (root, tank) = (crate::assets::asset_root(), &kind.id().tank);
        let certified = verify_member(certificate, &root, tank, TrioMember::Edges);
        let edges = EdgeFile::read(certified.path());
        let listed = Listed::of(document, &edges, certificate);
        let about = About {
            wheels: &tank_dirt::wheels(kind),
            wear: &Wear::shipped(tank),
            shapes: |mesh: &gltf::Mesh, primitive: &gltf::Primitive| listed.shapes(mesh, primitive),
        };
        let (sheet, year, livery) = (kind.sheet(), kind.parts(), kind.livery());
        let parts = Self::read(document, file, sheet, year, livery, library, &about);
        parts.admit(&livery.number, file);
        parts.hold(sheet, file);
        let sources = stance::sources(kind, certificate);
        let (path, _) = verify_year(certificate, &root, kind.id(), &sources, YearFile::Seams);
        let laid = SeamFile::read(&path).laid(edges.into_table(), &parts.stains);
        (parts, laid)
    }

    /// Read scene 0 of the view file `file`, the shoes of the tank `sheet` and the parts its `year` lacks
    /// apart, for `livery`. Refuses, before any view stands, what a dress could not find, turn or paint
    /// and a part that is missing, naming the file and the fix.
    fn read<E: Fn(&gltf::Mesh, &gltf::Primitive) -> Vec<(Edges, f32)>>(
        document: &gltf::Document,
        file: &str,
        sheet: &TankSpec,
        year: &versions::Parts,
        livery: &Livery,
        library: &VisualLibrary,
        about: &About<E>,
    ) -> Self {
        let mut held = HashSet::new();
        for node in document.nodes() {
            let name = node.name().unwrap_or_else(|| {
                let index = node.index();
                panic!(
                    "{file}: node {index} has no name; name it in the source scene and re-export"
                )
            });
            assert!(
                held.insert(name),
                "{file}: two nodes are named {name:?}; rename one in the source scene and re-export"
            );
        }
        for part in &livery.unpatterned {
            assert!(
                held.contains(part.as_str()),
                "{file} holds no node {part:?}, which the livery's `unpatterned` names; correct the \
                 name there or remove it"
            );
        }
        for part in year.has.union(&year.lacks) {
            assert!(
                held.contains(part.as_str()),
                "{file} holds no node {part:?}, which the sheet's `varies` names; correct the name \
                 there, or name the part so in the source scene and re-export"
            );
        }
        for part in about.wear.named() {
            assert!(
                held.contains(part),
                "{file} holds no node {part:?}, which the tank's `.wear.ron` names; correct the name \
                 there or remove it"
            );
        }
        let scene = document.scenes().next();
        let scene = scene.expect("`verify_shoes` refuses a view file without a scene");
        let registry = SubstanceRegistry::shipped_static();
        let articulated: HashSet<&str> = sheet.articulated_nodes().collect();
        let unpatterned: HashSet<&str> = (sheet.running_gear_nodes())
            .chain(livery.unpatterned.iter().map(String::as_str))
            .collect();
        let shoes: HashSet<&str> = (sheet.track.shoes.iter())
            .map(|shoe| shoe.node.as_str())
            .collect();

        let (mut worn, mut rows) = (BTreeMap::new(), Vec::new());
        // One for each of the primitive's shapes, the far ones after the near.
        let mut row = |stand: Stand, body, fills, wheel, shapes: Vec<(Edges, f32)>| {
            let near = rows.len();
            rows.extend(shapes.into_iter().map(|(edges, strays)| RestRow {
                strays,
                ..RestRow::of(stand, body, fills, wheel, edges)
            }));
            near as u32
        };
        let mut grained = 0;
        let mut walls = Vec::new();
        let mut stands = HashMap::new();
        // The box each part a stain can lie on fills in its body, by its name, and where the turret stands on
        // the hull.
        let mut boxes: HashMap<&str, (Frame, [Vec3; 2])> = HashMap::new();
        let mut turret = Affine3A::IDENTITY;
        let mut movers = 0;
        // A tank none of whose paints has a pattern needs no second material a visual.
        let patterns = livery.paints().iter().any(|paint| paint.patterned());
        // Beside where a node stands, its way to the frame of the hull or of the turret it rides, all at rest.
        let mut stack: Vec<_> = (scene.nodes())
            .map(|node| {
                let body = Affine3A::IDENTITY;
                (node, Stand::HULL, body, Frame::Hull, patterns, Vec4::ZERO)
            })
            .collect();
        while let Some((node, above, body, frame, patterned, wheel)) = stack.pop() {
            let name = node.name().expect("checked above");
            if shoes.contains(name) || year.lacks.contains(name) {
                continue;
            }
            let mut moved = || {
                movers += 1;
                Stand {
                    mover: movers,
                    rest: Affine3A::IDENTITY,
                }
            };
            let own = Affine3A::from_mat4(crate::track::marker_model::node_matrix(&node));
            let (stand, body, frame) = if name == sheet.turret.node {
                turret = body * own;
                (moved(), Affine3A::IDENTITY, Frame::Turret)
            } else if articulated.contains(name) || about.wheels.contains_key(name) {
                (moved(), body * own, frame.of_its_own())
            } else {
                let rest = above.rest * own;
                (Stand { rest, ..above }, body * own, frame)
            };
            let rest = stand.rest;
            stands.insert(name.to_owned(), stand);
            let patterned = patterned && !unpatterned.contains(name);
            let wheel = about.wheels.get(name).copied().unwrap_or(wheel);
            for (mesh, primitive) in (node.mesh().iter())
                .flat_map(|mesh| mesh.primitives().map(move |primitive| (mesh, primitive)))
            {
                // A material with no name or no visual is a proxy's or a crew box's
                // (`L1.SUBSTANCE_IDENTITY` refuses any other).
                let material = primitive.material();
                let Some((material, key)) = (material.name())
                    .and_then(|material| Some((material, registry.visual(material)?)))
                else {
                    continue;
                };
                let visual = library.get(key).unwrap_or_else(|| {
                    panic!(
                        "materials/materials.ron material {material:?}, which {file} wears, names \
                         visual {key:?}, and {VISUALS_PATH} carries none; author it there, or name \
                         one it does"
                    )
                });
                assert!(
                    !matches!(visual, Visual::Layer(_) | Visual::Sheet(_)),
                    "materials/materials.ron material {material:?}, which {file} wears, names visual \
                     {key:?}, which only a construction wears; name a pack or a finish of \
                     {VISUALS_PATH}"
                );
                require_uniform_frame(rest, file, name);
                require_uniform_frame(body, file, name);
                let gltf::mesh::Bounds { min, max } = primitive.bounding_box();
                let corners = [min, max].map(Vec3::from);
                let fills = filled(corners, body);
                // No stain lies on what turns with a wheel.
                if wheel == Vec4::ZERO {
                    (boxes.entry(name))
                        .and_modify(|(_, [low, high])| {
                            *low = low.min(fills[0]);
                            *high = high.max(fills[1]);
                        })
                        .or_insert((frame, fills));
                }
                if frame == Frame::Turret && visual.takes_paint() {
                    let [low, high] = fills;
                    walls.push(Rect::from_corners(low.zy(), high.zy()));
                }
                let handled = about.wear.on(name);
                let shapes = ((about.shapes)(mesh, &primitive).into_iter())
                    .map(|(edges, strays)| (edges.handled(handled), strays))
                    .collect();
                let place = if visual.runs_along() {
                    let lies = Stand {
                        mover: NO_MOVER,
                        rest: along(corners, rest, grained),
                    };
                    grained += 1;
                    Place {
                        frame: frame.of_its_own(),
                        row: row(lies, body, fills, wheel, shapes),
                    }
                } else {
                    let row = row(stand, body, fills, wheel, shapes);
                    Place { frame, row }
                };
                let part = Part {
                    visual: key,
                    patterned: patterned && visual.takes_paint(),
                    place,
                };
                let other = worn.insert((name.to_owned(), material.to_owned()), part);
                assert!(
                    other.is_none(),
                    "{file}: node {name:?} draws material {material:?} twice; join the two material \
                     slots in the source scene and re-export"
                );
            }
            stack.extend(
                node.children()
                    .map(|child| (child, stand, body, frame, patterned, wheel)),
            );
        }
        let stains = (about.wear.stains.iter())
            // One of another year's parts is that year's to look at.
            .filter(|stain| {
                stands.contains_key(&stain.on) || shoes.contains(stain.on.as_str())
            })
            .map(|stain| {
                let (on, at, by) = (&stain.on, stain.at.0, stain.by.0);
                let Some(&(frame, [low, high])) = boxes.get(on.as_str()) else {
                    panic!(
                        "a stain of the tank's `.wear.ron` lies on {on:?}, which {file} draws no surface of, \
                         or which turns with a wheel; name another part there"
                    )
                };
                let body = usize::from(frame.rides_turret());
                let at = if frame.rides_turret() {
                    turret.inverse().transform_point3(at)
                } else {
                    at
                };
                let off = at.distance(at.clamp(low, high));
                assert!(
                    off <= STAIN_OFF,
                    "the tank's `.wear.ron` puts {by:?} {off} m outside the box {on:?} fills in {file}; \
                     correct the place or name the part it lies on"
                );
                Placed { body, at, by }
            })
            .collect();
        Self {
            worn,
            rows,
            walls,
            stands,
            stains,
        }
    }

    /// Refuse a view file without a node a round can strike: a plate of `sheet`, or what carries a shell of
    /// its racks. A mark names one of the two.
    fn hold(&self, sheet: &TankSpec, file: &str) {
        let racks = (sheet.racks().into_iter()).flat_map(|(_, places)| places);
        for node in sheet.volumes.keys().chain(racks.map(|place| &place.on)) {
            assert!(
                self.stands.contains_key(node),
                "{file} holds no node {node:?}, which a round can strike, so its marks could not be drawn; \
                 name it so in the source scene and re-export"
            );
        }
    }

    /// Refuse a turret number that no one painted part of the turret is large enough to hold where it
    /// stands. What lies on the wall, a hook or a hatch, is the livery's author to look at.
    fn admit(&self, number: &Number, file: &str) {
        let reach = number.reach();
        let holds = |wall: &Rect| wall.contains(reach.min) && wall.contains(reach.max);
        assert!(
            self.walls.iter().any(holds),
            "{file}: the livery's number reaches {reach:?} m along and up the turret, and no one \
             painted part of it covers that; correct its `middle`, `foot` or `height`"
        );
    }
}

/// The box that a primitive in the box between `corners` fills once `body` has taken it to its body: its low
/// and its high corner.
fn filled([low, high]: [Vec3; 2], body: Affine3A) -> [Vec3; 2] {
    (0..8).fold(
        [Vec3::INFINITY, Vec3::NEG_INFINITY],
        |[least, most], corner| {
            let pick = BVec3::new(corner & 1 != 0, corner & 2 != 0, corner & 4 != 0);
            let at = body.transform_point3(Vec3::select(pick, high, low));
            [least.min(at), most.max(at)]
        },
    )
}

/// Refuse a worn frame the shader cannot transform normals through.
fn require_uniform_frame(rest: Affine3A, file: &str, node: &str) {
    let axes = [rest.x_axis, rest.y_axis, rest.z_axis];
    let lengths = axes.map(|axis| axis.length());
    assert!(
        rest.is_finite()
            && lengths[0] > 0.0
            && lengths.iter().all(|length| {
                (length - lengths[0]).abs() <= UNIFORM_SCALE_TOLERANCE * lengths[0]
            })
            && [(0, 1), (0, 2), (1, 2)].iter().all(|&(a, b)| {
                axes[a].dot(axes[b]).abs() <= UNIFORM_SCALE_TOLERANCE * lengths[a] * lengths[b]
            }),
        "{file}: worn node {node:?} has a non-rigid surface rest frame; apply the scale and shear in the source scene and re-export the view glb"
    );
}

// ---------------------------------------------------------------------------------------------
// The data
// ---------------------------------------------------------------------------------------------

/// An sRGB colour as authored, `"#RRGGBB"`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Srgb([u8; 3]);

impl Srgb {
    /// `"#RRGGBB"`, or why not.
    fn parse(text: &str) -> Result<Self, String> {
        let hex = text
            .strip_prefix('#')
            .filter(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))
            .ok_or_else(|| format!("{text:?} is not an sRGB colour `#RRGGBB`"))?;
        let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex, checked");
        Ok(Self([channel(0), channel(2), channel(4)]))
    }

    /// As authored, each from 0 to 1.
    pub(crate) fn channels(self) -> Vec3 {
        Vec3::from(self.0.map(f32::from)) / 255.0
    }

    fn colour(self) -> Color {
        let [r, g, b] = self.0;
        Color::srgb_u8(r, g, b)
    }

    /// Linear RGB, what the shader lights.
    pub(crate) fn linear(self) -> Vec3 {
        self.colour().to_linear().to_vec3()
    }
}

impl<'de> Deserialize<'de> for Srgb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(de::Error::custom)
    }
}

/// One visual of the library, as authored.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) enum Visual {
    /// A texture pack: `<maps>_nor_gl.ktx2`, and `<maps>_diff.ktx2` and `<maps>_arm.ktx2` unless paint
    /// covers them, relative to the asset root, one repeat spanning `metres_per_repeat`.
    Maps {
        maps: String,
        metres_per_repeat: Sourced<f32>,
        takes_paint: bool,
    },
    /// A layer of the arrays the constructions wear, which no tank does.
    Layer(crate::construction_surface::LayerSpec),
    /// A picture made for props, which no tank wears either.
    Sheet(crate::construction_surface::SheetSpec),
    /// No maps and no paint: a colour, two factors, and a grain over them.
    Finish {
        colour: Sourced<Srgb>,
        roughness: Sourced<f32>,
        metallic: Sourced<f32>,
        #[serde(deserialize_with = "Option::deserialize")]
        grain: Option<Grain>,
    },
}

/// What breaks a finish's one colour up, drawn from the shared noise.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grain {
    second: Sourced<Srgb>,
    /// How much of the surface the second colour holds, `0..=1`.
    share: Sourced<f32>,
    /// How uneven the surface is, `0..=1`.
    relief: Sourced<f32>,
    /// Wood: metres from one growth ring to the next, the fibres along the piece. `None`: patches.
    #[serde(deserialize_with = "Option::deserialize")]
    ring: Option<Sourced<f32>>,
}

impl Grain {
    /// The second colour, linear, and in w its share, as the shader reads them.
    fn second(&self) -> Vec4 {
        self.second.0.linear().extend(self.share.0)
    }
}

impl Visual {
    fn takes_paint(&self) -> bool {
        matches!(
            self,
            Self::Maps {
                takes_paint: true,
                ..
            }
        )
    }

    /// Whether the grain runs along the piece, which then needs a frame of its own ([`along`]).
    fn runs_along(&self) -> bool {
        matches!(self, Self::Finish { grain: Some(grain), .. } if grain.ring.is_some())
    }

    /// The entry's own validity: a named pack, a positive repeat, factors in `0..=1`.
    fn checked(&self, key: &str) -> Result<(), String> {
        let unit = |field: &str, value: f32| share(&format!("visual {key:?}: {field}"), value);
        match self {
            Self::Maps {
                maps,
                metres_per_repeat,
                ..
            } => {
                if maps.trim().is_empty() {
                    return Err(format!("visual {key:?} names no maps"));
                }
                positive(
                    &format!("visual {key:?}: metres_per_repeat"),
                    metres_per_repeat.0,
                )
            }
            // Their own types hold what they state.
            Self::Layer(_) | Self::Sheet(_) => Ok(()),
            Self::Finish {
                roughness,
                metallic,
                grain,
                ..
            } => {
                unit("roughness", roughness.0)?;
                unit("metallic", metallic.0)?;
                let Some(grain) = grain else {
                    return Ok(());
                };
                unit("grain share", grain.share.0)?;
                unit("grain relief", grain.relief.0)?;
                grain.ring.as_ref().map_or(Ok(()), |ring| {
                    positive(&format!("visual {key:?}: grain ring"), ring.0)
                })
            }
        }
    }
}

/// `value` is finite and positive, or why not.
pub(crate) fn positive(what: &str, value: f32) -> Result<(), String> {
    (value.is_finite() && value > 0.0)
        .then_some(())
        .ok_or_else(|| format!("{what} must be finite and positive (got {value})"))
}

/// `value`, a share of a whole, or why not.
pub(crate) fn share(what: &str, value: f32) -> Result<f32, String> {
    (0.0..=1.0)
        .contains(&value)
        .then_some(value)
        .ok_or_else(|| format!("{what} must be in 0..=1 (got {value})"))
}

/// The shared visual library (`assets/materials/visuals.ron`).
#[derive(Debug)]
pub(crate) struct VisualLibrary(BTreeMap<String, Visual>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LibraryFile {
    visuals: KeyedMap<Visual>,
}

impl VisualLibrary {
    /// Parse the library: every visual valid, no key twice.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let file: LibraryFile = ron::de::from_str(text).map_err(|err| err.to_string())?;
        for (key, visual) in &file.visuals.0 {
            visual.checked(key)?;
        }
        Ok(Self(file.visuals.0))
    }

    /// The shipped library. Panics on a file that does not load: required, in-repo data (ADR-0011).
    pub(crate) fn shipped() -> Self {
        crate::provenance::shipped(VISUALS_PATH, || Self::parse(&shipped_text(VISUALS_PATH)))
            .unwrap_or_else(|err| panic!("tank surface: {err}"))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &Visual)> {
        self.0.iter().map(|(key, visual)| (key.as_str(), visual))
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Visual> {
        self.0.get(key)
    }

    /// The bare steel that every tank shows, `key`: its colour, linear, its roughness in w, and its
    /// metallic.
    fn steel(&self, key: &str) -> (Vec4, f32) {
        let Some(Visual::Finish {
            colour,
            roughness,
            metallic,
            ..
        }) = self.get(key)
        else {
            panic!("{VISUALS_PATH} carries no `Finish` {key:?}, which every tank shows")
        };
        (colour.0.linear().extend(roughness.0), metallic.0)
    }

    /// [`POLISHED`] as the shader reads it.
    fn polish(&self) -> Polish {
        let (steel, metallic) = self.steel(POLISHED);
        Polish {
            colour: steel.xyz(),
            roughness: steel.w,
            metallic,
            share: Strengths::shipped().polish.0,
        }
    }
}

/// The text of `file`, relative to the asset root.
fn shipped_text(file: &str) -> String {
    let full = crate::assets::asset_root().join(file);
    std::fs::read_to_string(&full)
        .unwrap_or_else(|err| panic!("tank surface: {} is unreadable: {err}", full.display()))
}

// ---------------------------------------------------------------------------------------------
// The material
// ---------------------------------------------------------------------------------------------

/// Steel that something keeps bright (`Polish` in `assets/shaders/tank_polish.wesl`).
#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default)]
pub(crate) struct Polish {
    /// Linear.
    colour: Vec3,
    roughness: f32,
    metallic: f32,
    /// How much of it shows where the steel is rubbed most, `0..=1`.
    share: f32,
}

/// The visual's scales and grain, one block of [`TankSurface`].
#[derive(ShaderType, Reflect, Debug, Clone, Default)]
pub(crate) struct TankSurfaceParams {
    /// rgb: the grain's second colour, linear. a: the share of the surface it holds.
    pub second: Vec4,
    /// Repeats of the visual's maps per metre.
    pub repeats_per_metre: f32,
    /// The grain's relief, `0..=1`.
    pub relief: f32,
    /// The grain's growth rings per metre, 0 for patches.
    pub rings_per_metre: f32,
    /// One over [`PIECE`].
    pub pieces_per_metre: f32,
    /// `FLAG_*`.
    pub flags: u32,
    /// Bare steel where the paint is gone: its colour, linear, its roughness in w, and its metallic.
    pub steel_metallic: f32,
    /// How far the seams' texture tells one, m.
    pub seam_reach: f32,
    /// The lane of the kind's table the places begin at.
    pub places: u32,
    pub steel: Vec4,
    pub polish: Polish,
    /// The hull's and the turret's.
    pub bodies: [Cells; BODIES],
}

/// The surface half of [`TankSurfaceMaterial`]. Bindings start at 100, bevy's convention for a
/// material extension. One sampler for every map, the marks and the noise: each sampler a material declares
/// counts against the 16 a stage gets (MEASURED: wgpu's default `max_samplers_per_shader_stage`).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct TankSurface {
    #[uniform(100)]
    pub params: TankSurfaceParams,
    /// The visual's albedo where no paint covers it, else [`stand_in`]. Bevy binds the image's own
    /// sampler beside it, the repeating one every map and mark is read through.
    #[texture(101)]
    #[sampler(102)]
    pub visual_albedo: Handle<Image>,
    #[texture(103)]
    pub visual_normal: Option<Handle<Image>>,
    #[texture(104)]
    pub visual_arm: Option<Handle<Image>>,
    /// The patterns and hands every livery names ([`marks::PICTURE`]).
    #[texture(105, dimension = "2d_array")]
    pub marks: Handle<Image>,
    /// The kind's rest table ([`RestRow`]), indexed by the row of the primitive's tag.
    #[storage(106, read_only)]
    pub rest_frames: Handle<ShaderBuffer>,
    /// The noise every grain and the dirt read ([`NOISE`]).
    #[texture(107, dimension = "3d")]
    pub noise: Handle<Image>,
    /// What each tank wears ([`Coats`]), indexed by the slot of the primitive's tag.
    #[storage(108, read_only)]
    pub coats: Handle<ShaderBuffer>,
    /// The kind's plates and sharp edges ([`edges`]), then its cells and the places in them ([`Laid`]).
    #[storage(109, read_only)]
    pub kind_table: Handle<ShaderBuffer>,
    /// What rounds have left on each tank ([`hits::TABLE`]), indexed as the coats are.
    #[storage(110, read_only)]
    pub hits: Handle<ShaderBuffer>,
    /// How far each spot near a seam of the kind lies from it ([`Laid::seams`]).
    #[texture(111, dimension = "3d")]
    pub seams: Handle<Image>,
    /// The terrain shadow ([`TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    pub terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub terrain_shadow: TerrainShadowUniform,
    /// What its own tank leaves of the sky's light ([`contact_shade`]).
    #[storage(152, read_only)]
    pub contact_table: Handle<ShaderBuffer>,
    #[texture(153, dimension = "3d")]
    pub contact_blocks: Handle<Image>,
}

#[cfg(test)]
impl TankSurface {
    /// Whether it shows its tank's paint.
    pub(crate) fn painted(&self) -> bool {
        self.params.flags & FLAG_PAINT != 0
    }

    /// Every image the surface binds, the terrain's shadow and the contact shade's aside.
    pub(crate) fn images(&self) -> impl Iterator<Item = &Handle<Image>> {
        let relief = [&self.visual_normal, &self.visual_arm];
        [&self.visual_albedo, &self.noise, &self.marks, &self.seams]
            .into_iter()
            .chain(relief.into_iter().flatten())
    }
}

impl MaterialExtension for TankSurface {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// One row of the rest table, for one shape of a primitive; its far shapes' follow its near one's.
#[derive(ShaderType, Reflect, Clone, Copy, Debug, PartialEq)]
pub(crate) struct RestRow {
    /// The rows of the 3×4 transform from its mesh-local frame to its part's rest frame.
    x: Vec4,
    y: Vec4,
    z: Vec4,
    /// What [`tank_dirt::wheels`] says of the wheel it is on, 0 on what is none.
    wheel: Vec4,
    edges: Edges,
    /// The low corner of the box the near shape fills in the frame of its body, m.
    low: Vec3,
    /// [`Stand::mover`].
    mover: u32,
    /// The high corner of that box.
    high: Vec3,
    /// How far it lies off the near shape at most, m: a mark is found on it all the same.
    strays: f32,
    /// As `x` to `z`, to the frame of its body: the hull, or the turret for what rides it, every part at
    /// rest.
    body_x: Vec4,
    body_y: Vec4,
    body_z: Vec4,
}

impl RestRow {
    /// Of a near shape, which `body` takes to its body and the box between `low` and `high` there.
    fn of(stand: Stand, body: Affine3A, [low, high]: [Vec3; 2], wheel: Vec4, edges: Edges) -> Self {
        let rows = |of: Affine3A| {
            [0, 1, 2].map(|nth| of.matrix3.row(nth).extend(of.translation.to_array()[nth]))
        };
        let ([x, y, z], [body_x, body_y, body_z]) = (rows(stand.rest), rows(body));
        Self {
            x,
            y,
            z,
            wheel,
            edges,
            low,
            mover: stand.mover,
            high,
            strays: 0.0,
            body_x,
            body_y,
            body_z,
        }
    }
}

/// `rows` as the shader reads them.
fn rest_table(rows: &[RestRow]) -> ShaderBuffer {
    let mut bytes = encase::StorageBuffer::new(Vec::<u8>::new());
    (bytes.write(rows)).expect("a vector grows to what is written");
    ShaderBuffer::new(bytes.into_inner(), RenderAssetUsages::RENDER_WORLD)
}

/// A library visual as a surface draws it, its images asked for: the standard half's factors, and the
/// extension as every part of the visual wears it.
struct VisualLook {
    colour: Color,
    roughness: f32,
    metallic: f32,
    surface: TankSurface,
}

/// A 1×1 white image carrying the surface sampler ([`surface_sampler`]): what binding 101 holds where
/// the surface draws no albedo, so the sampler beside it still repeats.
fn stand_in() -> Image {
    let one = Extent3d {
        width: 1,
        height: 1,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_fill(
        one,
        TextureDimension::D2,
        &[255; 4],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(surface_sampler(MapTiling::Repeat));
    image
}

impl VisualLook {
    /// `visual`, its maps asked for, on `blank`: what every surface of its kind binds, and no visual.
    /// Paint covers all of a pack but its relief, so one that takes paint loads no more.
    fn of(
        visual: &Visual,
        blank: &TankSurface,
        server: &AssetServer,
        loads: &mut PresentationLoads,
    ) -> Self {
        let mut surface = blank.clone();
        let params = &mut surface.params;
        match visual {
            Visual::Maps {
                maps,
                metres_per_repeat,
                takes_paint,
                ..
            } => {
                let mut load = |map: &str, encoding| {
                    let path = format!("{maps}_{map}.ktx2");
                    required_map(server, loads, &path, encoding, MapTiling::Repeat)
                };
                params.repeats_per_metre = 1.0 / metres_per_repeat.0;
                params.flags = FLAG_MAPS;
                if *takes_paint {
                    params.flags |= FLAG_PAINT;
                } else {
                    surface.visual_albedo = load("diff", MapEncoding::Srgb);
                    surface.visual_arm = Some(load("arm", MapEncoding::Linear));
                }
                surface.visual_normal = Some(load("nor_gl", MapEncoding::Linear));
                // Factors of 1 pass the maps and the paint through.
                Self {
                    colour: Color::WHITE,
                    roughness: 1.0,
                    metallic: 1.0,
                    surface,
                }
            }
            Visual::Layer(_) | Visual::Sheet(_) => {
                unreachable!("`Parts::read` refuses a tank that wears what constructions do")
            }
            Visual::Finish {
                colour,
                roughness,
                metallic,
                grain,
            } => {
                if let Some(grain) = grain {
                    params.second = grain.second();
                    params.relief = grain.relief.0;
                    params.rings_per_metre = grain.ring.as_ref().map_or(0.0, |ring| 1.0 / ring.0);
                    params.flags = FLAG_GRAIN;
                }
                Self {
                    colour: colour.0.colour(),
                    roughness: roughness.0,
                    metallic: metallic.0,
                    surface,
                }
            }
        }
    }

    /// The material for the glb material `original`, in the terrain shadow, on a part that is
    /// `patterned` ([`Part::patterned`]). The glb material keeps its pipeline-shaping state (culling,
    /// sidedness, alpha mode); its maps and factors give way to the visual's.
    fn material(
        &self,
        original: &StandardMaterial,
        patterned: bool,
        terrain_shadow: &TerrainShadow,
    ) -> TankSurfaceMaterial {
        let base = StandardMaterial {
            base_color: self.colour,
            perceptual_roughness: self.roughness,
            metallic: self.metallic,
            base_color_texture: None,
            normal_map_texture: None,
            metallic_roughness_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            uv_transform: default(),
            ..original.clone()
        };
        let mut extension = self.surface.clone();
        if patterned {
            extension.params.flags |= FLAG_PATTERNED;
        }
        extension.terrain_shadow_field = terrain_shadow.field.clone();
        extension.terrain_shadow = terrain_shadow.uniform;
        TankSurfaceMaterial { base, extension }
    }
}

/// What every surface of a kind binds, whatever its visual: `rows`, the kind's rest table, what is `laid` on
/// it, and what all kinds share, the bare steels of the `library` among it.
/// The buffers stand in their store from the first frame, before any material that binds them: bevy
/// prepares the two in no set order, and a material prepared first is not drawn that frame.
fn blank(
    rows: &[RestRow],
    laid: Laid,
    library: &VisualLibrary,
    coats: &Coats,
    server: &AssetServer,
    loads: &mut PresentationLoads,
) -> TankSurface {
    let marks = required_map(
        server,
        loads,
        marks::PICTURE,
        MapEncoding::Linear,
        MapTiling::Repeat,
    );
    let (steel, steel_metallic) = library.steel(UNDER_PAINT);
    TankSurface {
        params: TankSurfaceParams {
            pieces_per_metre: 1.0 / PIECE,
            steel,
            steel_metallic,
            polish: library.polish(),
            seam_reach: laid.reach,
            places: laid.places,
            bodies: laid.bodies,
            ..default()
        },
        visual_albedo: server.add(stand_in()),
        visual_normal: None,
        visual_arm: None,
        marks,
        rest_frames: server.add(rest_table(rows)),
        noise: NOISE,
        coats: coats.buffer().clone(),
        kind_table: server.add(ShaderBuffer::new(
            laid.table,
            RenderAssetUsages::RENDER_WORLD,
        )),
        hits: hits::TABLE,
        seams: server.add(laid.seams),
        terrain_shadow_field: None,
        terrain_shadow: default(),
        contact_table: contact_shade::TABLE,
        contact_blocks: contact_shade::BLOCKS,
    }
}

// ---------------------------------------------------------------------------------------------
// The dress
// ---------------------------------------------------------------------------------------------

/// A kind's surfaces before its model has landed: the parts that wear one, and what they are drawn
/// with, every map asked for.
pub(crate) struct SurfacePlan {
    /// As [`Parts::worn`].
    worn: BTreeMap<(String, String), Part>,
    /// The look of each visual a part wears, by its key.
    looks: HashMap<&'static str, VisualLook>,
    /// As [`Parts::stands`].
    stands: HashMap<String, Stand>,
    /// How far any far shape lies off its near one at most, m.
    strays: f32,
}

impl SurfacePlan {
    /// The plan for the view file `file` of a tank of `kind`, the loading screen held for its maps
    /// ([`required_map`]). Refuses what [`Parts::of`] does.
    pub(crate) fn of(
        document: &gltf::Document,
        file: &str,
        certificate: &Certificate,
        kind: &Kind,
        coats: &Coats,
        server: &AssetServer,
        loads: &mut PresentationLoads,
    ) -> Self {
        let library = VisualLibrary::shipped();
        let (parts, laid) = Parts::of(document, file, certificate, kind, &library);
        let Parts {
            worn, rows, stands, ..
        } = parts;
        let blank = blank(&rows, laid, &library, coats, server, loads);
        let mut looks = HashMap::new();
        for part in worn.values() {
            looks.entry(part.visual).or_insert_with(|| {
                let visual = library.get(part.visual).expect("a part's visual is one");
                VisualLook::of(visual, &blank, server, loads)
            });
        }
        Self {
            worn,
            looks,
            stands,
            strays: rows.iter().map(|row| row.strays).fold(0.0, f32::max),
        }
    }

    /// The surfaces of `scene`, the kind's own of the file the plan was read from.
    pub(crate) fn make(
        &self,
        scene: &World,
        standard: &Assets<StandardMaterial>,
        surfaces: &mut Assets<TankSurfaceMaterial>,
        terrain_shadow: &TerrainShadow,
    ) -> Surfaces {
        let mut made = HashMap::new();
        let mut worn = HashMap::new();
        let mut primitives = scene
            .try_query::<(
                &ChildOf,
                &MeshMaterial3d<StandardMaterial>,
                &GltfMaterialName,
            )>()
            .expect("a view glb's scene draws meshes in named materials");
        for (node, original, name) in primitives.iter(scene) {
            let node = (scene.get::<Name>(node.parent())).expect(NAMED);
            let Some(part) = self.worn.get(&(node.to_string(), name.0.clone())) else {
                continue; // A proxy's, a crew box's or a bare shoe's.
            };
            let surface = made
                .entry((original.id(), part.patterned))
                .or_insert_with(|| {
                    let base = standard.get(original.id());
                    let base = base.expect("a loaded glb's materials load with it");
                    let look = &self.looks[part.visual];
                    surfaces.add(look.material(base, part.patterned, terrain_shadow))
                });
            let surface = Surface {
                material: surface.clone(),
                place: part.place,
            };
            worn.insert((node.to_string(), original.id()), surface);
        }
        assert_eq!(
            worn.len(),
            self.worn.len(),
            "bevy spawns every primitive of the file it was read from"
        );
        Surfaces {
            worn,
            stands: self.stands.clone(),
            strays: self.strays,
        }
    }

    /// A plan of no part.
    #[cfg(test)]
    pub(crate) fn fixture() -> Self {
        Self {
            worn: BTreeMap::new(),
            looks: HashMap::new(),
            stands: HashMap::new(),
            strays: 0.0,
        }
    }
}

/// Why a primitive's node has a name.
pub(crate) const NAMED: &str = "bevy's glTF loader names every node";

/// The surfaces of a kind, held in its [`Look`].
#[derive(Default)]
pub(crate) struct Surfaces {
    /// What each primitive that wears one takes for the glb's own material, by its node's name and that
    /// material.
    worn: HashMap<(String, AssetId<StandardMaterial>), Surface>,
    /// As [`Parts::stands`].
    stands: HashMap<String, Stand>,
    /// How far any far shape lies off its near one at most, m.
    strays: f32,
}

/// A primitive's surface, and where the primitive rests.
pub(crate) struct Surface {
    pub(crate) material: Handle<TankSurfaceMaterial>,
    place: Place,
}

impl Surfaces {
    /// What the primitive in `original` under the node `node` takes; `None` for one that keeps it.
    pub(crate) fn of(&self, node: &str, original: AssetId<StandardMaterial>) -> Option<&Surface> {
        self.worn.get(&(node.to_owned(), original))
    }

    /// Where the node `node` stands; `None` for one the view file lacks.
    fn stand(&self, node: &str) -> Option<Stand> {
        self.stands.get(node).copied()
    }
}

/// The frame in which the grain of a piece runs along Z: from the mesh-local frame of the box
/// `corners`, whose rest frame is `rest`, to the box's middle, its longest side along Z. `nth` sets
/// pieces apart along it by [`PIECE`], so that no two show the same stretch of wood.
fn along(corners: [Vec3; 2], rest: Affine3A, nth: usize) -> Affine3A {
    let [low, high] = corners;
    let longest = match (high - low).max_position() {
        0 => Vec3::X,
        1 => Vec3::Y,
        _ => Vec3::Z,
    };
    let turn = Quat::from_rotation_arc(rest.transform_vector3(longest).normalize(), Vec3::Z);
    let middle = rest.transform_point3(low.midpoint(high));
    let shift = Vec3::Z * (PIECE * nth as f32) - turn * middle;
    Affine3A::from_rotation_translation(turn, shift) * rest
}

/// Lay the noise, or stop the game without it.
fn lay_noise(mut images: ResMut<Assets<Image>>) {
    images
        .insert(&NOISE, shipped_noise())
        .expect("a fixed handle is of no generation");
}

/// The shipped noise ([`NOISE_PATH`]), repeating in all three directions.
fn shipped_noise() -> Image {
    let full = crate::assets::asset_root().join(NOISE_PATH);
    let mut image = (std::fs::read(&full).map_err(|error| error.to_string()))
        .and_then(|bytes| {
            ktx2_buffer_to_image(&bytes, CompressedImageFormats::NONE, false)
                .map_err(|error| error.to_string())
        })
        .unwrap_or_else(|error| panic!("{}: {error}", full.display()));
    image.sampler = ImageSampler::Descriptor(surface_sampler(MapTiling::Repeat));
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image
}

/// On the root of a tank that an instrument shows in its model's own materials: [`dress`] leaves it.
#[derive(Component)]
pub(crate) struct Undressed;

/// Dress a tank's view as it lands (module doc): the entities of its scene alone, for the game hangs
/// primitives of its own under a root too.
fn dress(
    landed: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    tanks: Query<Option<(&Look, &Slot)>, (With<Kind>, Without<Undressed>)>,
    primitives: Query<(&ChildOf, &MeshMaterial3d<StandardMaterial>)>,
    nodes: Query<&Name>,
    mut commands: Commands,
) {
    let Ok(shown) = tanks.get(landed.entity) else {
        return; // No tank: a round, a prop, or a model an instrument shows bare.
    };
    let (look, slot) = shown.expect(WITH_ITS_SCENE);
    for entity in scenes.iter_instance_entities(landed.instance_id) {
        let Ok((node, original)) = primitives.get(entity) else {
            continue; // A node.
        };
        let node = nodes.get(node.parent()).expect(NAMED);
        if let Some(Surface { material, place }) = look.surfaces().of(node, original.id()) {
            let tag = tank_slot::tag(slot, place.frame, place.row);
            commands
                .entity(entity)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert((MeshMaterial3d(material.clone()), tag));
        }
    }
}

/// The tanks' specimens for the warm-up: each mesh of every kind this client has been asked to show,
/// at every level of detail, in the material it is drawn in.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    meshes: Res<Assets<Mesh>>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    for (authored, surface) in glbs.tank_body(&meshes) {
        match surface {
            Some(surface) => warm_up::show(&mut commands, group, &authored.mesh, &surface),
            None => warm_up::show(&mut commands, group, &authored.mesh, &authored.material),
        }
    }
}

/// Mounted by `kind::look::plugin`, whose looks hold the surfaces.
pub(crate) fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<TankSurfaceMaterial>::default(),
        hits::plugin,
    ))
    .init_resource::<TerrainShadow>()
    .init_resource::<Coats>()
    .add_systems(Startup, lay_noise)
    // Before the render world is told which assets changed this frame.
    .add_systems(PostUpdate, coat::write.before(AssetEventSystems))
    .add_observer(dress)
    .add_observer(show_specimens);
}

#[cfg(test)]
mod tests {
    use bevy::image::ImageAddressMode;
    use serde_json::{Value, json};

    use super::*;
    use crate::kind::livery::tests as livery;

    /// Equal axis lengths do not imply orthogonal axes. The surface shader relies on a rigid
    /// frame up to uniform scale, or multiplying its normal by the row changes the lighting.
    /// DERIVED fixture: the composed stretches have equal column lengths and nonzero shear.
    #[test]
    fn a_surface_frame_refuses_equal_length_sheared_axes() {
        let shear = Affine3A::from_scale(Vec3::new(2.0, 1.0, 1.0))
            * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_4)
            * Affine3A::from_scale(Vec3::new(1.0, 1.0, 2.5_f32.sqrt()));
        let failure =
            std::panic::catch_unwind(|| require_uniform_frame(shear, "fixture.glb", "Worn"))
                .expect_err("equal-length sheared axes must be refused");
        let message = failure.downcast_ref::<String>().unwrap();
        for word in ["fixture.glb", "Worn", "apply", "re-export"] {
            assert!(message.contains(word), "{message}");
        }
        for scale in [0.5, 1.0, 2.0] {
            require_uniform_frame(
                Affine3A::from_scale(Vec3::splat(scale)) * Affine3A::from_rotation_z(0.7),
                "fixture.glb",
                "Worn",
            );
        }
    }

    /// A view file of `nodes`, the first its root, mesh `n` with a primitive in each of `meshes[n]`'s
    /// materials.
    fn view(nodes: Value, meshes: &[&[&str]]) -> gltf::Document {
        let materials: Vec<&str> = meshes.concat();
        let index = |name: &str| materials.iter().position(|material| *material == name);
        let primitive =
            |material: &&str| json!({"attributes": {"POSITION": 0}, "material": index(material)});
        let mesh =
            |worn: &&[&str]| json!({"primitives": worn.iter().map(primitive).collect::<Vec<_>>()});
        let json = json!({
            "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}], "nodes": nodes,
            "meshes": meshes.iter().map(mesh).collect::<Vec<_>>(),
            "materials": materials.iter().map(|name| json!({"name": name})).collect::<Vec<_>>(),
            "buffers": [{"byteLength": 36, "uri": "fixture.bin"}],
            "bufferViews": [{"buffer": 0, "byteLength": 36}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 1]}]
        });
        let json = serde_json::to_vec(&json).expect("the fixture view is JSON");
        let view = gltf::Gltf::from_slice(&json).expect("the fixture view parses");
        view.document
    }

    /// A shipped material whose visual is `wanted`.
    fn material(wanted: fn(&Visual) -> bool) -> &'static str {
        let (registry, library) = (
            SubstanceRegistry::shipped_static(),
            VisualLibrary::shipped(),
        );
        let worn = |name: &&str| (registry.visual(name)).and_then(|visual| library.get(visual));
        (registry.material_names().into_iter())
            .find(|name| worn(name).is_some_and(wanted))
            .expect("fixture data: a material of such a visual")
    }

    /// A livery whose patterns leave `part` alone.
    fn fixture_livery(part: &str) -> Livery {
        let text = livery::text(&format!("{part:?}"), livery::NUMBER);
        Livery::parse(&text, marks::Marks::shipped()).expect("the fixture loads")
    }

    /// Fixture: how far the one far shape of every primitive lies off its near one, m.
    const STRAYS: f32 = 0.02;

    /// `document` read for the fixture tank in a year that lacks `lacks`, under a pattern that leaves
    /// `part` alone.
    fn read(document: &gltf::Document, part: &str, lacks: &[&str]) -> Parts {
        read_worn(document, part, lacks, &Wear::none())
    }

    /// The same of a tank its crew has marked as `wear` says.
    fn read_worn(document: &gltf::Document, part: &str, lacks: &[&str], wear: &Wear) -> Parts {
        let year = versions::Parts {
            lacks: lacks.iter().map(|part| (*part).to_owned()).collect(),
            ..default()
        };
        let kind = crate::kind::fixture();
        let livery = fixture_livery(part);
        Parts::read(
            document,
            "fixture.glb",
            kind.sheet(),
            &year,
            &livery,
            &VisualLibrary::shipped(),
            &About {
                wheels: &tank_dirt::wheels(kind),
                wear,
                shapes: |_: &gltf::Mesh, _: &gltf::Primitive| {
                    vec![(Edges::default(), 0.0), (Edges::default(), STRAYS)]
                },
            },
        )
    }

    /// THE SHADER NAMES EVERY FIELD RUST WRITES, IN ITS ORDER. Nothing else holds the two against each
    /// other: a pair swapped on one side keeps the size and draws every tank wrong.
    #[test]
    fn the_shader_reads_the_fields_that_are_written() {
        use crate::vfx::gpu_layout_tests::{shader, typed_lanes, wgsl_lanes};
        let [surface, edges, weather, places, polish, belt] = [
            "tank_surface.wesl",
            "tank_edges.wesl",
            "tank_weather.wesl",
            "tank_places.wesl",
            "tank_polish.wesl",
            "track_shoe.wesl",
        ]
        .map(shader);
        for (written, source, name) in [
            (typed_lanes::<coat::Coat>(), &surface, "Coat"),
            (
                typed_lanes::<TankSurfaceParams>(),
                &surface,
                "TankSurfaceParams",
            ),
            (typed_lanes::<RestRow>(), &surface, "RestFrame"),
            (typed_lanes::<Edges>(), &edges, "Edges"),
            (typed_lanes::<weather::Weather>(), &weather, "Weather"),
            (typed_lanes::<Cells>(), &places, "Cells"),
            (typed_lanes::<Polish>(), &polish, "Polish"),
            (typed_lanes::<shoe::ShoeLook>(), &belt, "ShoeLook"),
        ] {
            assert_eq!(written, wgsl_lanes(source, name), "{name}");
        }
    }

    /// EVERY WORN PART HAS ITS FRAME AND ITS PATTERN. The frame runs up to the first node the sheet
    /// moves and no further, so a pattern on a turning turret does not swim, and it says whose it is:
    /// what lies at a place on the turret must not lie at the gun's same numbers; the pattern leaves the
    /// running gear, where it would flicker, and the livery's parts alone, with what hangs from them;
    /// a piece of wood has a frame of its own, and a wheel, the belt's end wheels too, rests at its hub,
    /// round which its dirt goes, and all it carries know it. What moves apart has a number apart, which
    /// a mark on it is found by, and a far shape says how far it strays, or a mark on it would be lost there.
    /// Each knows where it rests on the hull or the turret, and the box it fills there: the weather and the
    /// dirt of a raised gun or an open hatch stay where they were laid. What wears no visual and all that hangs
    /// under a shoe keeps the glb's material, and a part the year lacks takes none, for its scene has no such
    /// node.
    /// The dress and the shader rely on each. Mutants: a frame read through the turret, one of the two
    /// lists dropped, a shoe's or a lacking part's child dressed, a sprocket left in the hull's frame, a
    /// gun's place on the turret lost, a turn taken before the way to it.
    #[test]
    fn a_view_file_tells_each_worn_part_its_frame_and_whether_it_is_patterned() {
        let sheet = crate::kind::fixture().sheet();
        let (paint, wood) = (material(Visual::takes_paint), material(Visual::runs_along));
        let turret = sheet.turret.node.as_str();
        let gun = (sheet.gunner.as_ref().expect("a tank has a gunner"))
            .pitch
            .as_str();
        let wheel = (sheet.running_gear_nodes().next()).expect("a tank has wheels");
        let sprocket = sheet.track.sprocket.nodes.left.as_str();
        let shoe = sheet.track.shoes[0].node.as_str();
        let nodes = json!([
            {"name": "Outer", "mesh": 0, "translation": [0, 1, 0], "children": [1, 2, 3, 4, 5, 6, 10, 14]},
            {"name": turret, "translation": [9, 9, 9], "children": [7, 12]},
            {"name": wheel, "mesh": 0, "children": [13]},
            {"name": shoe, "mesh": 0, "children": [8]},
            {"name": "Clips", "children": [9]},
            {"name": "Witness", "mesh": 1},
            {"name": "Shovel", "mesh": 2, "translation": [0, 0, 2]},
            {"name": "Cupola", "mesh": 0, "translation": [0, 0, 3]},
            {"name": "Lug", "mesh": 0},
            {"name": "Clip", "mesh": 0},
            {"name": "Canisters", "children": [11]},
            {"name": "Canister", "mesh": 0},
            {"name": gun, "mesh": 0, "translation": [0, 0, 5], "children": [15]},
            {"name": "Cap", "mesh": 0},
            {"name": sprocket, "mesh": 0, "translation": [0, 0, 4]},
            {"name": "Sleeve", "mesh": 0, "translation": [0, 0, 1], "rotation": [0, 1, 0, 0]},
        ]);
        let meshes: [&[&str]; 3] = [&[paint], &["not a material"], &[paint, wood]];
        let parts = read(&view(nodes, &meshes), "Clips", &["Canisters"]);
        let found = |node: &str, material: &str| {
            let part = parts.worn.get(&(node.to_owned(), material.to_owned()))?;
            let Place { frame, row } = part.place;
            let [near, far] = [0, 1].map(|shape| parts.rows[row as usize + shape]);
            assert_eq!(
                far,
                RestRow {
                    strays: STRAYS,
                    ..near
                },
                "{node}'s far shape"
            );
            Some((near, frame, part.patterned))
        };
        let moves = |node: &str| parts.stands[node].mover;
        // `rests` in the frame of what it moves with, `lies` in its body's: up and along, m.
        let on = |with, [rests, lies]: [(f32, f32); 2], wheel| {
            let [rest, body] =
                [rests, lies].map(|(y, z)| Affine3A::from_translation(Vec3::new(0.0, y, z)));
            let low = Vec3::from(body.translation);
            let mover = moves(with);
            let fills = [low, low + Vec3::ONE];
            RestRow::of(Stand { mover, rest }, body, fills, wheel, Edges::default())
        };
        let at = |y, z| on("Outer", [(y, z); 2], Vec4::ZERO);
        let wheels = tank_dirt::wheels(crate::kind::fixture());
        let apart: HashSet<u32> = ["Outer", turret, wheel, sprocket, gun].map(moves).into();
        assert_eq!((apart.len(), moves("Outer")), (5, Stand::HULL.mover));
        let (hull, turret) = (Frame::Hull, Frame::Turret);
        assert_eq!(found("Outer", paint), Some((at(1.0, 0.0), hull, true)));
        let cupola = on(sheet.turret.node.as_str(), [(0.0, 3.0); 2], Vec4::ZERO);
        assert_eq!(found("Cupola", paint), Some((cupola, turret, true)));
        assert_eq!(found("Shovel", paint), Some((at(1.0, 2.0), hull, true)));
        assert_eq!(found("Clip", paint), Some((at(1.0, 0.0), hull, false)));
        let turning = |with, lies, wheel| on(with, [(0.0, 0.0), lies], wheel);
        for (node, rests, frame) in [
            (
                wheel,
                turning(wheel, (1.0, 0.0), wheels[wheel]),
                Frame::OnHull,
            ),
            (
                "Cap",
                turning(wheel, (1.0, 0.0), wheels[wheel]),
                Frame::OnHull,
            ),
            (
                sprocket,
                turning(sprocket, (1.0, 4.0), wheels[sprocket]),
                Frame::OnHull,
            ),
            (gun, turning(gun, (0.0, 5.0), Vec4::ZERO), Frame::OnTurret),
        ] {
            let (rest, its, _) = found(node, paint).expect("it is painted");
            assert_eq!((rest, its), (rests, frame), "{node}");
        }
        assert!(!found(wheel, paint).expect("a wheel is painted").2);
        // Turned half round on the gun, a metre before it.
        let (sleeve, ..) = found("Sleeve", paint).expect("it is painted");
        let fills = [Vec3::new(-1.0, 0.0, 5.0), Vec3::new(0.0, 1.0, 6.0)];
        assert_eq!([sleeve.low, sleeve.high], fills);
        let (lies, frame, patterned) = found("Shovel", wood).expect("wood wears a surface");
        assert!(lies != at(1.0, 2.0) && frame == Frame::OnHull && !patterned);
        assert_eq!(
            parts.worn.len(),
            10,
            "no witness, no shoe, no lacking part and nothing under one"
        );
    }

    /// A view file no dress could find, turn or paint is refused by name before play; it would else
    /// draw wrong with nobody hearing why. Mutant: a stretched gun let through, for the frame of what rides
    /// it is its own.
    #[test]
    fn a_view_file_no_dress_can_wear_is_refused_by_name() {
        let paint = material(Visual::takes_paint);
        let sheet = crate::kind::fixture().sheet();
        let turret = sheet.turret.node.as_str();
        let gunner = sheet.gunner.as_ref().expect("a tank has a gunner");
        let under = |parent: &str, scale: [f32; 3]| {
            json!([
                {"name": parent, "scale": scale, "children": [1]},
                {"name": "Worn", "mesh": 0}
            ])
        };
        let refused = |nodes: Value, part: &'static str, lacks: &[&'static str], words: &[&str]| {
            let document = view(nodes, &[&[paint], &[paint, paint]]);
            let failure = std::panic::catch_unwind(|| read(&document, part, lacks));
            let failure = failure.err().expect("the file must be refused");
            let message = failure
                .downcast_ref::<String>()
                .expect("a formatted refusal");
            for word in words.iter().chain(&["fixture.glb"]) {
                assert!(message.contains(word), "{message}");
            }
        };
        let (even, stretched) = ([2.0; 3], [1.01, 1.0, 1.0]);
        read(&view(under("Outer", even), &[&[paint]]), "Worn", &[]);
        read(&view(under(turret, stretched), &[&[paint]]), "Worn", &[]);
        for bent in ["Outer", gunner.pitch.as_str()] {
            refused(under(bent, stretched), "Worn", &[], &["Worn", "re-export"]);
        }
        refused(under("Outer", even), "Wron", &[], &["Wron", "unpatterned"]);
        refused(under("Outer", even), "Worn", &["Lid"], &["Lid", "varies"]);
        refused(under("Worn", even), "Worn", &[], &["Worn", "two nodes"]);
        refused(json!([{"mesh": 0}]), "Worn", &[], &["node 0", "no name"]);
        let twice = json!([{"name": "Worn", "mesh": 1}]);
        refused(twice, "Worn", &[], &["Worn", paint, "twice"]);
    }

    /// A STAIN SHOWS WHERE ITS FILE PUTS IT, ON THE BODY OF ITS PART: written in the hull's frame, read in the
    /// turret's on what rides it, and gone with the part in a year without one. One that names no part of the
    /// view file, or lies off its own, would show elsewhere or nowhere with nobody hearing why. Mutants: the
    /// turret's place left out, a box of one primitive alone, a year's lacking part refused.
    #[test]
    fn a_stain_lies_on_the_part_it_names() {
        let paint = material(Visual::takes_paint);
        let kind = crate::kind::fixture();
        let turret = kind.sheet().turret.node.as_str();
        let wheel = tank_dirt::wheels(kind)
            .into_keys()
            .next()
            .expect("it has wheels");
        let document = view(
            json!([
                {"name": "Outer", "children": [1, 3, 4]},
                {"name": turret, "translation": [0, 2, 0], "children": [2]},
                {"name": "Roof", "mesh": 0, "translation": [0, 0, 5]},
                {"name": "Deck", "mesh": 0},
                {"name": wheel, "mesh": 0},
            ]),
            &[&[paint]],
        );
        let stained = |on: &str, at: &str, lacks: &[&str]| {
            let wear = Wear::parse(&format!(
                r#"(elsewhere: (0.0, Fixture("fixture")), hands: [], stains: [
                    (on: {on:?}, at: ({at}, Fixture("fixture")), by: (Soot(reach: 0.2), Fixture("fixture")))])"#
            ))
            .expect("the fixture parses");
            let read = || read_worn(&document, "Deck", lacks, &wear).stains;
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(read))
                .map_err(|text| text.downcast_ref::<String>().unwrap().clone())
        };
        let soot = |body, at| Placed {
            body,
            at,
            by: wear::By::Soot { reach: 0.2 },
        };
        let on_roof = Vec3::new(0.5, 0.5, 5.5);
        assert_eq!(
            stained("Roof", "(0.5, 2.5, 5.5)", &[]),
            Ok(vec![soot(1, on_roof)])
        );
        let on_deck = Vec3::new(1.0, 0.0, 0.5);
        assert_eq!(
            stained("Deck", "(1.0, 0.0, 0.5)", &[]),
            Ok(vec![soot(0, on_deck)])
        );
        assert_eq!(stained("Roof", "(0.5, 2.5, 5.5)", &["Roof"]), Ok(vec![]));
        for (on, at, why) in [
            ("Roof", "(0.5, 0.5, 5.5)", "outside the box"),
            ("Outer", "(0.5, 0.5, 0.5)", "draws no surface"),
            (wheel, "(0.5, 0.5, 0.5)", "turns with a wheel"),
            ("Rof", "(0.5, 0.5, 0.5)", "holds no node"),
        ] {
            let refused = stained(on, at, &[]).expect_err(why);
            assert!(refused.contains(why) && refused.contains(on), "{refused}");
        }
    }

    /// EVERY MARK FINDS THE NODE IT IS ON. A mark names the plate a round struck, or what carries a shell it
    /// struck in a rack; a view file without one would stop the game at the first round there, not before
    /// play. Mutant: the plates alone looked at.
    #[test]
    fn a_view_file_without_a_node_a_round_can_strike_is_refused() {
        let sheet = crate::kind::fixture().sheet();
        let (_, places) = sheet.racks().expect("fixture data: a tank with racks");
        let rack = &places[0].on;
        let plate = (sheet.volumes.keys()).find(|plate| *plate != rack);
        let plate = plate.expect("a tank has plates");
        let paint = material(Visual::takes_paint);
        let mut parts = read(
            &view(json!([{"name": "Worn", "mesh": 0}]), &[&[paint]]),
            "Worn",
            &[],
        );
        let struck = (sheet.volumes.keys()).chain(places.iter().map(|place| &place.on));
        (parts.stands).extend(struck.map(|node| (node.clone(), Stand::HULL)));
        parts.hold(sheet, "fixture.glb");
        for node in [plate, rack] {
            parts.stands.remove(node);
            let refused = std::panic::catch_unwind(|| parts.hold(sheet, "fixture.glb"));
            let refused = refused.expect_err("a node a round can strike is missing");
            let message = refused
                .downcast_ref::<String>()
                .expect("a formatted refusal");
            assert!(
                message.contains("fixture.glb") && message.contains(&format!("{node:?}")),
                "{message}"
            );
            parts.stands.insert(node.clone(), Stand::HULL);
        }
    }

    /// A NUMBER STANDS ON ONE PAINTED PART OF THE TURRET. The shader writes it on the turret alone, so
    /// one that reaches past its wall, or a turret without one, would show half a number or none.
    /// Mutant: its parts held as one box, which an aerial draws out far over the wall.
    #[test]
    fn a_number_off_the_turrets_side_is_refused() {
        let paint = material(Visual::takes_paint);
        let turret = crate::kind::fixture().sheet().turret.node.as_str();
        // Fixture: a wall and a hatch, each 1 m long and high, which begin so far along what they
        // stand on.
        let admit = |parent: &str, wall: f32, hatch: f32| {
            let nodes = json!([
                {"name": parent, "children": [1, 2]},
                {"name": "Wall", "mesh": 0, "translation": [0, 0, wall]},
                {"name": "Hatch", "mesh": 0, "translation": [0, 0, hatch]}
            ]);
            let parts = read(&view(nodes, &[&[paint]]), "Wall", &[]);
            std::panic::catch_unwind(|| parts.admit(&fixture_livery("Wall").number, "fixture.glb"))
        };
        assert!(admit(turret, -0.5, 9.0).is_ok());
        for (parent, wall, hatch) in [(turret, 0.0, -1.0), ("Outer", -0.5, 9.0)] {
            let refused = admit(parent, wall, hatch).expect_err("no part holds the number");
            let message = refused
                .downcast_ref::<String>()
                .expect("a formatted refusal");
            assert!(
                message.contains("fixture.glb") && message.contains("middle"),
                "{message}"
            );
        }
    }

    /// EVERY WORN MATERIAL HAS A LOOK. Startup stops on a material whose visual the library does not
    /// carry, so every visual key the shipped registry names must be in the shipped library: a
    /// renamed visual or a new material with a typo'd key fails here, not on the first tank drawn.
    #[test]
    fn the_shipped_library_carries_every_visual_a_material_names() {
        let library = VisualLibrary::shipped();
        let registry = SubstanceRegistry::shipped_static();
        for name in registry.material_names() {
            if let Some(visual) = registry.visual(name) {
                assert!(
                    library.get(visual).is_some(),
                    "material {name} names visual {visual}, which the library does not carry"
                );
            }
        }
    }

    /// THE SHIPPED MAPS ARE WHAT THE MATERIAL BINDS. The maps every visual asks for and the marks are real
    /// KTX2 (not Git LFS pointers) that bevy's own loader transcodes,
    /// 1024² with a full mip chain: a map that fails to load stops the game
    /// ([`crate::assets::report_failed_load`]), and one without mips shimmers at every range. Pinned
    /// against `CompressedImageFormats::BC`, as the terrain's maps are. And the library's folder holds no
    /// other: a map that paint covers would ship for nothing.
    #[test]
    fn the_shipped_surface_maps_are_mipmapped_1k_ktx2() {
        use std::path::Path;
        // DERIVED: 1024² halves to 1×1 in log2(1024) = 10 steps, so 11 levels.
        const FULL_MIP_CHAIN: u32 = 11;
        let app = loading();
        let (blank, mut loads) = blank_kind(&app);
        // A layer is a construction's: no tank wears one (`Parts::read`).
        let library = VisualLibrary::shipped();
        let worn = |visual: &&Visual| !matches!(visual, Visual::Layer(_) | Visual::Sheet(_));
        for visual in library.0.values().filter(worn) {
            VisualLook::of(visual, &blank, app.world().resource(), &mut loads);
        }
        let asked: HashSet<String> = loads.0.into_iter().map(|(path, _)| path).collect();
        let root = crate::assets::asset_root();
        let within = |folder: &Path| {
            (std::fs::read_dir(root.join(folder)).expect("the library's folders are there"))
                .map(|entry| folder.join(entry.expect("it is readable").file_name()))
                .collect::<Vec<_>>()
        };
        let packs = within(Path::new("materials/visuals")).into_iter();
        for file in packs.flat_map(|pack| within(&pack)) {
            let file = file.to_str().expect("our names are plain");
            assert!(
                !file.ends_with(".ktx2") || asked.contains(file),
                "{file} is never drawn"
            );
        }
        assert!(asked.len() > 1, "the library ships packs beside the marks");
        for path in asked {
            let is_srgb = path.ends_with("_diff.ktx2");
            let full = root.join(&path);
            let bytes = std::fs::read(&full)
                .unwrap_or_else(|err| panic!("surface map missing at {}: {err}", full.display()));
            assert!(
                bytes.len() > 4096,
                "{path} is {} bytes — a Git LFS POINTER, not the map",
                bytes.len(),
            );
            let image = ktx2_buffer_to_image(&bytes, CompressedImageFormats::BC, is_srgb)
                .unwrap_or_else(|err| panic!("{path} failed to transcode: {err:?}"));
            let size = image.texture_descriptor.size;
            assert_eq!((size.width, size.height), (1024, 1024), "{path} is 1k");
            assert_eq!(
                image.texture_descriptor.mip_level_count, FULL_MIP_CHAIN,
                "{path} carries a full mip chain",
            );
        }
    }

    /// THE SHIPPED NOISE IS A CUBE THAT ENDS IN ITS AVERAGE. The shader takes one edge for all three
    /// and reads the level whose texel is a pixel: with fewer levels a grain shimmers far away, and as
    /// a flat picture it does not bind at all.
    #[test]
    fn the_shipped_noise_is_a_mipmapped_cube() {
        let image = shipped_noise();
        let described = &image.texture_descriptor;
        assert_eq!(described.dimension, TextureDimension::D3);
        let Extent3d {
            width: edge,
            height,
            depth_or_array_layers: depth,
        } = described.size;
        assert_eq!((height, depth), (edge, edge));
        // DERIVED: down to one texel.
        assert_eq!(described.mip_level_count, edge.ilog2() + 1);
    }

    /// A COLOUR IS `#RRGGBB` AND LIGHTS LINEAR. A livery's colours are authored as sRGB and the
    /// shader mixes them in linear light: a parser that read the channels in the wrong order, or a
    /// conversion that skipped the sRGB curve, would recolour every tank.
    #[test]
    fn an_srgb_colour_parses_and_converts_to_linear() {
        assert_eq!(Srgb::parse("#9A8952"), Ok(Srgb([0x9A, 0x89, 0x52])));
        for refused in ["9A8952", "#9A895", "#9A89520", "#GG8952", ""] {
            assert!(Srgb::parse(refused).is_err(), "{refused:?}");
        }
        let linear = Srgb([255, 128, 0]).linear();
        assert_eq!(linear.x, 1.0);
        assert_eq!(linear.z, 0.0);
        // DERIVED from the sRGB curve: ((128/255 + 0.055) / 1.055)^2.4 = 0.2159, not 0.5.
        assert!((linear.y - 0.216).abs() < 0.002, "{linear}");
    }

    /// The library refuses what the shader cannot draw: a pack with no maps or no positive repeat,
    /// a finish's factor or grain outside `0..=1` or left out, growth rings with no width, a key
    /// declared twice, a value without its provenance.
    #[test]
    fn the_library_refuses_an_entry_it_cannot_draw() {
        let pack = |name: &str, repeat: &str| {
            format!(
                r#""{name}": Maps(maps: "x/y", metres_per_repeat: ({repeat}, Fixture("fixture")), takes_paint: true),"#
            )
        };
        let library = |entries: &str| VisualLibrary::parse(&format!("(visuals: {{ {entries} }})"));
        let finish = |roughness: &str, share: &str, ring: &str| {
            format!(
                r##""wood": Finish(colour: ("#000000", Fixture("fixture")), roughness: ({roughness}, Fixture("fixture")), metallic: (0.0, Fixture("fixture")), grain: Some((second: ("#000000", Fixture("fixture")), share: ({share}, Fixture("fixture")), relief: (0.5, Fixture("fixture")), ring: Some(({ring}, Fixture("fixture")))))),"##
            )
        };
        assert!(library(&pack("steel", "1.0")).is_ok());
        assert!(library(&finish("0.5", "0.5", "0.003")).is_ok());
        for refused in [
            pack("steel", "0.0"),
            pack("steel", "-1.0"),
            pack("steel", "inf"),
            pack("steel", "1.0") + &pack("steel", "2.0"),
            r#""steel": Maps(maps: " ", metres_per_repeat: (1.0, Fixture("fixture")), takes_paint: true),"#.into(),
            r#""steel": Maps(maps: "x/y", metres_per_repeat: 1.0, takes_paint: true),"#.into(),
            finish("1.5", "0.5", "0.003"),
            finish("0.5", "1.5", "0.003"),
            finish("0.5", "0.5", "0.0"),
            r##""wood": Finish(colour: ("#000000", Fixture("fixture")), roughness: (0.5, Fixture("fixture")), metallic: (0.0, Fixture("fixture"))),"##.into(),
        ] {
            assert!(library(&refused).is_err(), "{refused}");
        }
    }

    /// A world that hands out assets and loads none.
    fn loading() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<ShaderBuffer>()
            .init_resource::<Coats>();
        app
    }

    /// What every surface of a kind of no part binds, with what it asked for.
    fn blank_kind(app: &App) -> (TankSurface, PresentationLoads) {
        let mut loads = PresentationLoads::default();
        let laid = SeamFile::parse(&[0; 80]).expect("a file of nothing");
        let laid = laid.laid(Vec::new(), &[]);
        let library = VisualLibrary::shipped();
        let world = app.world();
        let (coats, server) = (world.resource(), world.resource());
        let blank = blank(&[], laid, &library, coats, server, &mut loads);
        (blank, loads)
    }

    /// The look of a pack on a kind's `blank`, with what it asked for.
    fn pack(app: &App, takes_paint: bool) -> (TankSurface, VisualLook, PresentationLoads) {
        let library = VisualLibrary::parse(&format!(
            r#"(visuals: {{ "pack": Maps(maps: "fixture/pack", metres_per_repeat: (0.5, Fixture("fixture")),
                takes_paint: {takes_paint}) }})"#
        ))
        .expect("the fixture library parses");
        let visual = library.get("pack").expect("a fixture visual");
        let (blank, _) = blank_kind(app);
        let mut loads = PresentationLoads::default();
        let look = VisualLook::of(visual, &blank, app.world().resource(), &mut loads);
        (blank, look, loads)
    }

    /// EVERY SURFACE READS THROUGH A REPEATING SAMPLER. Bevy binds binding 101's image's own sampler
    /// at 102, the one every map and mark is read through; with 101 empty it binds its fallback's,
    /// which clamps, and every map, pattern and grain smears its edge texels past the first repeat. So
    /// a surface that draws no albedo binds the stand-in at 101, and the stand-in repeats in all three
    /// directions, the noise's third included. A mutant leaving 101 empty under paint, or a stand-in
    /// that clamps in any direction, fails here.
    #[test]
    fn a_surface_without_an_albedo_binds_the_stand_in_and_its_repeating_sampler() {
        let app = loading();
        let (blank, look, _) = pack(&app, true);
        assert_eq!(look.surface.visual_albedo, blank.visual_albedo);
        let ImageSampler::Descriptor(sampler) = stand_in().sampler else {
            panic!("the stand-in brings its own sampler");
        };
        let repeat = ImageAddressMode::Repeat;
        assert_eq!(sampler.address_mode_u, repeat);
        assert_eq!(sampler.address_mode_v, repeat);
        assert_eq!(sampler.address_mode_w, repeat);
    }

    /// A PAINTED VISUAL LOADS ITS RELIEF ALONE. The shader samples a pack's albedo and ARM only where no
    /// paint covers it, so a pack that takes paint asks for its normal alone, and a bare one for all three.
    /// A mutant loading every map, or no albedo, fails here.
    #[test]
    fn a_painted_visual_loads_its_relief_alone() {
        let app = loading();
        for (takes_paint, maps) in [(true, &["nor_gl"][..]), (false, &["diff", "arm", "nor_gl"])] {
            let (_, look, loads) = pack(&app, takes_paint);
            assert_eq!(look.surface.params.flags & FLAG_PAINT != 0, takes_paint);
            let asked: Vec<&str> = loads.0.iter().map(|(map, _)| map.as_str()).collect();
            let expected = maps.iter().map(|map| format!("fixture/pack_{map}.ktx2"));
            assert_eq!(asked, expected.collect::<Vec<_>>());
        }
    }

    /// PARTS OF ONE MATERIAL SHARE ONE SURFACE ON EACH SIDE OF THE PATTERN, in the world's terrain
    /// shadow, and each carries its own row: a battle's draws rely on the sharing, a tank inside a
    /// hill's shadow on the shadow, and the paint's place on the row. Mutants: one material a glb
    /// material, which paints the pattern on the wheels or takes it off the hull; one a part; a row
    /// lost; a proxy dressed.
    #[test]
    fn parts_of_one_material_share_a_surface_on_each_side_of_the_pattern() {
        let part = |node: &str, patterned, row| {
            let part = Part {
                visual: "fixture",
                patterned,
                place: Place {
                    frame: Frame::Hull,
                    row,
                },
            };
            ((node.to_owned(), "paint".to_owned()), part)
        };
        let worn = [
            part("Hull", true, 1),
            part("Deck", true, 2),
            part("Wheel", false, 3),
        ];
        let (_, look, _) = pack(&loading(), true);
        let plan = SurfacePlan {
            worn: worn.into(),
            looks: [("fixture", look)].into(),
            stands: HashMap::new(),
            strays: 0.0,
        };
        let mut standard = Assets::<StandardMaterial>::default();
        let glb = standard.add(StandardMaterial::default());
        let mut scene = World::new();
        for (node, material) in [
            ("Hull", "paint"),
            ("Deck", "paint"),
            ("Wheel", "paint"),
            ("Witness", "not a material"),
        ] {
            let node = scene.spawn(Name::new(node)).id();
            scene.spawn((
                ChildOf(node),
                MeshMaterial3d(glb.clone()),
                GltfMaterialName(material.to_owned()),
            ));
        }
        let shadow = TerrainShadow {
            field: Some(Assets::default().add(Image::default())),
            ..default()
        };
        let mut made = Assets::<TankSurfaceMaterial>::default();
        let surfaces = plan.make(&scene, &standard, &mut made, &shadow);
        let taken = |node| surfaces.of(node, glb.id());
        let [hull, deck, wheel] =
            ["Hull", "Deck", "Wheel"].map(|node| taken(node).expect("a worn part takes a surface"));
        assert!(taken("Witness").is_none(), "it keeps the glb's own");
        assert_eq!([hull, deck, wheel].map(|part| part.place.row), [1, 2, 3]);
        assert_eq!(hull.material.id(), deck.material.id());
        for (surface, patterned) in [(hull, true), (wheel, false)] {
            let extension = &made
                .get(surface.material.id())
                .expect("in its store")
                .extension;
            assert_eq!(extension.params.flags & FLAG_PATTERNED != 0, patterned);
            assert_eq!(extension.terrain_shadow_field, shadow.field);
        }
    }

    /// THE GRAIN RUNS THE LENGTH OF THE PIECE. The shader draws wood along Z round the origin, so
    /// the row carries the piece's longest side there and its middle onto the axis, whichever way
    /// the piece lies on the tank; two pieces stand apart along it. A mutant that took another side,
    /// or the node's origin for the middle, saws the wood across or draws rings from a far pith.
    #[test]
    fn a_piece_of_wood_lies_along_its_own_grain() {
        // Fixture: a pole 1 m long, 4 cm thick, its origin off its middle along it and across.
        let middle = Vec3::new(0.3, 0.2, 0.1);
        let half = Vec3::new(0.5, 0.02, 0.02);
        let pole = [middle - half, middle + half];
        let rest = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(0.4) * Quat::from_rotation_z(1.1),
            Vec3::new(1.0, 2.0, 3.0),
        );
        let ends = [middle - Vec3::X * 0.5, middle + Vec3::X * 0.5];
        let [a, b] = ends.map(|end| along(pole, rest, 1).transform_point3(end));
        assert!(
            a.truncate().length() < 1e-5 && b.truncate().length() < 1e-5,
            "{a} {b}"
        );
        assert!(((b - a).length() - 1.0).abs() < 1e-5, "metres stay metres");
        let next = along(pole, rest, 2).transform_point3(ends[0]);
        assert!(
            (next.z - a.z).abs() > 1.0,
            "the next piece's wood is another stretch"
        );
    }
}
