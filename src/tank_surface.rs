//! The tank surface: every drawn primitive wearing a material that names a visual
//! (`assets/materials/materials.ron`) draws through ONE generic [`TankSurfaceMaterial`] — the
//! material's visual from the shared library (`assets/materials/visuals.ron`), then its kind's
//! livery (`assets/<tank>/<tank>.livery.ron`): its paint and camouflage, where the visual takes
//! paint. Design, the material table and the library:
//! `.agents/docs/design/tank-surfaces.md`.
//!
//! VIEW ONLY (ADR-0014). Nothing here is sim state: the dedicated server reads neither data file,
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
//!   under it (`track::link_view::TrackShoes`): the belt draws the shoe.
//!
//! # Invariants
//!
//! - ONE MATERIAL PER (KIND, GLB MATERIAL, PATTERNED), shared by every tank of the kind and by the
//!   warm-up, so a battle of one kind draws at most twice as many surface materials as the glb has
//!   materials.
//! - THE REST TABLE IS MADE ONCE PER KIND, from the view file, and never resized: one row per
//!   node for its surfaces without a lengthwise grain, and one for each piece with one ([`along`]). The
//!   shader's rest frame (`assets/shaders/tank_surface.wesl`) is the mesh-local frame through every node up to, and not
//!   including, the first the tank file articulates, so plates of one rigid part share it and a moving
//!   part carries it.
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
//! - A RUNG WEARS ITS SOURCE'S MATERIAL AND TAG: `geometry_lod` copies both, so a LOD switch changes
//!   the silhouette and nothing else.
//! - Rows are rigid up to a uniform scale: the shader takes their 3×3 as the normal's rotation and
//!   renormalises. [`Parts::read`] refuses a worn rest frame with unequal or nonorthogonal axes beyond
//!   [`UNIFORM_SCALE_TOLERANCE`], naming the view file, node and export fix.

use std::collections::{BTreeMap, HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::gltf::GltfMaterialName;
use bevy::image::ImageSampler;
use bevy::math::Affine3A;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};
use serde::Deserialize;
use serde::de::{self, Deserializer};

use crate::assets::PresentationLoads;
use crate::keyed_map::KeyedMap;
use crate::kind::{Kind, Look};
use crate::provenance::Sourced;
use crate::render_policy::VisualScope;
use crate::spec::{TankSpec, versions};
use crate::substances::SubstanceRegistry;
use crate::tank_slot::{self, Frame, Slot};
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};
use crate::warm_up;
use crate::world::{MapEncoding, MapTiling, required_map, surface_sampler};

/// A tank's drawn surface: bevy's `StandardMaterial` carrying the lighting parameters and, for a
/// finish, its look; extended with [`TankSurface`] (the visual's maps, the livery, the rest table,
/// the shared noise).
pub(crate) type TankSurfaceMaterial = ExtendedMaterial<StandardMaterial, TankSurface>;

const SHADER: &str = "shaders/tank_surface.wesl";
/// The shared visual library, relative to the asset root.
const VISUALS_PATH: &str = "materials/visuals.ron";
/// The noise every grain reads, relative to the asset root (`scripts/visuals/surface_noise.py`).
const NOISE_PATH: &str = "materials/surface_noise.ktx2";

/// The extension's flags (`FLAG_*` in the shader). The visual ships maps.
const FLAG_MAPS: u32 = 1;
/// The visual takes the livery's paint.
const FLAG_PAINT: u32 = 2;
/// The livery carries camouflage.
const FLAG_CAMO: u32 = 4;
/// The visual carries a [`Grain`].
const FLAG_GRAIN: u32 = 8;
/// The most camouflage colours a pattern carries: its R, G and B coverage.
const CAMO_COLOURS: usize = 3;
/// How far a rest row's axis lengths may differ, relative to the first, before its node is refused
/// as non-uniformly scaled. The shader turns normals by the row's 3×3 where the inverse
/// transpose is due, so a stretch of `1 + s` along one axis leans a normal by at most about `s` rad
/// (DERIVED: the angle between `M n` and `M⁻ᵀ n` for `M = diag(1 + s, 1, 1)`, at its worst 45° off
/// the axis): under 0.06° here, below anything a pixel shows (ASSUMED).
const UNIFORM_SCALE_TOLERANCE: f32 = 1e-3;

/// Metres from one wooden piece's stretch of wood to the next, longer than any piece (`PIECE` in
/// the shader).
const PIECE: f32 = 5.0;

/// What a view file says of the primitives that wear a surface.
pub(crate) struct Parts {
    /// By the names of their node and of their glTF material.
    worn: BTreeMap<(String, String), Part>,
    /// The rest table.
    rows: Vec<RestRow>,
}

struct Part {
    /// The key of its material's visual.
    visual: &'static str,
    /// Whether it wears the livery's pattern: it is painted, and neither it nor what it hangs from is
    /// left alone.
    patterned: bool,
    place: Place,
}

/// Where a part rests: whose frame, and its row of the rest table.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    frame: Frame,
    row: u32,
}

impl Parts {
    /// Read scene 0 of the view file `file`, the shoes of the tank `sheet` and the parts its `year` lacks
    /// apart, for `livery`. Refuses, before any view stands, what a dress could not find, turn or paint
    /// and a part that is missing, naming the file and the fix.
    pub(crate) fn read(
        document: &gltf::Document,
        file: &str,
        sheet: &TankSpec,
        year: &versions::Parts,
        livery: &Livery,
        library: &VisualLibrary,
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
        let mut row = |rest| {
            rows.push(RestRow::of(rest));
            (rows.len() - 1) as u32
        };
        let mut grained = 0;
        let mut stack: Vec<_> = (scene.nodes())
            .map(|node| {
                let patterned = livery.camouflage.is_some();
                (node, Affine3A::IDENTITY, Frame::Hull, patterned)
            })
            .collect();
        while let Some((node, above, frame, patterned)) = stack.pop() {
            let name = node.name().expect("checked above");
            if shoes.contains(name) || year.lacks.contains(name) {
                continue;
            }
            let (rest, frame) = if name == sheet.turret.node {
                (Affine3A::IDENTITY, Frame::Turret)
            } else if articulated.contains(name) {
                (Affine3A::IDENTITY, frame.of_its_own())
            } else {
                let own = crate::track::marker_model::node_matrix(&node);
                (above * Affine3A::from_mat4(own), frame)
            };
            let patterned = patterned && !unpatterned.contains(name);
            let mut shared = None;
            for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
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
                require_uniform_frame(rest, file, name);
                let place = if visual.runs_along() {
                    let gltf::mesh::Bounds { min, max } = primitive.bounding_box();
                    let lies = along([min, max].map(Vec3::from), rest, grained);
                    grained += 1;
                    Place {
                        frame: frame.of_its_own(),
                        row: row(lies),
                    }
                } else {
                    let row = *shared.get_or_insert_with(|| row(rest));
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
            stack.extend(node.children().map(|child| (child, rest, frame, patterned)));
        }
        Self { worn, rows }
    }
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

    /// Linear RGB, what the shader lights.
    fn linear(self) -> Vec3 {
        let [r, g, b] = self.0;
        let linear = Color::srgb_u8(r, g, b).to_linear();
        Vec3::new(linear.red, linear.green, linear.blue)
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
    /// A texture pack: `<maps>_diff.ktx2`, `<maps>_nor_gl.ktx2` and `<maps>_arm.ktx2`, relative to
    /// the asset root, one repeat spanning `metres_per_repeat`.
    Maps {
        maps: String,
        metres_per_repeat: Sourced<f32>,
        /// The construction shader's palette lane, absent for visuals not used by constructions.
        construction_lane: Option<crate::construction_surface::SurfaceLane>,
        takes_paint: bool,
    },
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
        let unit = |field: &str, value: f32| {
            (0.0..=1.0)
                .contains(&value)
                .then_some(())
                .ok_or_else(|| format!("visual {key:?}: {field} must be in 0..=1 (got {value})"))
        };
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
fn positive(what: &str, value: f32) -> Result<(), String> {
    (value.is_finite() && value > 0.0)
        .then_some(())
        .ok_or_else(|| format!("{what} must be finite and positive (got {value})"))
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
}

/// The text of `file`, relative to the asset root.
fn shipped_text(file: &str) -> String {
    let full = crate::assets::asset_root().join(file);
    std::fs::read_to_string(&full)
        .unwrap_or_else(|err| panic!("tank surface: {} is unreadable: {err}", full.display()))
}

/// A kind's livery (`assets/<tank>/<tank>.livery.ron`): the paint, optionally camouflage, and the
/// parts no pattern is sprayed on.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Livery {
    paint: Paint,
    camouflage: Option<Camouflage>,
    /// The painted parts every pattern leaves alone, each with what hangs from it, beside the
    /// running gear ([`crate::spec::TankSpec::running_gear_nodes`]). They are the tank's, whatever
    /// it is painted.
    unpatterned: Vec<String>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Paint {
    colour: Sourced<Srgb>,
    /// 0 dead flat .. 1 mirror gloss; the paint's perceptual roughness is `1 − sheen`.
    sheen: Sourced<f32>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Camouflage {
    /// `assets/materials/camouflage/<pattern>.ktx2`.
    pattern: String,
    metres_per_repeat: Sourced<f32>,
    /// The pattern's R, G and B coverage in turn.
    colours: Vec<Sourced<Srgb>>,
}

impl Livery {
    /// The livery of the tank folder `id`. Panics on a file that does not load, as
    /// [`VisualLibrary::shipped`] does.
    pub(crate) fn load(id: &str) -> Self {
        let file = crate::kind::folder_file(id, ".livery.ron");
        crate::provenance::shipped(&file, || Self::parse(&shipped_text(&file)))
            .unwrap_or_else(|err| panic!("tank surface: {err}"))
    }

    /// The paint as [`TankSurfaceParams::paint`] holds it.
    pub(crate) fn drawn_paint(&self) -> Vec4 {
        let Paint { colour, sheen } = &self.paint;
        colour.0.linear().extend(1.0 - sheen.0)
    }

    /// Parse a livery: a sheen in `0..=1`, a named pattern, a positive repeat, one to three
    /// colours.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let livery: Self = ron::de::from_str(text).map_err(|err| err.to_string())?;
        let sheen = livery.paint.sheen.0;
        if !(0.0..=1.0).contains(&sheen) {
            return Err(format!("paint sheen must be in 0..=1 (got {sheen})"));
        }
        if let Some(camouflage) = &livery.camouflage {
            if camouflage.pattern.trim().is_empty() {
                return Err("camouflage names no pattern".into());
            }
            positive(
                "camouflage metres_per_repeat",
                camouflage.metres_per_repeat.0,
            )?;
            let count = camouflage.colours.len();
            if !(1..=CAMO_COLOURS).contains(&count) {
                return Err(format!(
                    "camouflage names {count} colours — a pattern carries one to {CAMO_COLOURS}, \
                     its R, G and B coverage"
                ));
            }
        }
        Ok(livery)
    }
}

impl Camouflage {
    /// The pattern's path, relative to the asset root.
    fn path(&self) -> String {
        format!("materials/camouflage/{}.ktx2", self.pattern)
    }
}

// ---------------------------------------------------------------------------------------------
// The material
// ---------------------------------------------------------------------------------------------

/// The livery and the visual's scale, one block of [`TankSurface`].
#[derive(ShaderType, Reflect, Debug, Clone, Default)]
pub(crate) struct TankSurfaceParams {
    /// rgb: the paint, linear. a: its perceptual roughness, `1 − sheen`.
    pub paint: Vec4,
    /// The camouflage colours, linear rgb, for the pattern's R, G and B coverage; a: 1 where the
    /// livery names that colour.
    pub camo_r: Vec4,
    pub camo_g: Vec4,
    pub camo_b: Vec4,
    /// x: the visual's repeats per metre. y: the pattern's repeats per metre. z: the grain's relief.
    /// w: its growth rings per metre, 0 for patches.
    pub scale: Vec4,
    /// rgb: the grain's second colour, linear. a: the share of the surface it holds.
    pub second: Vec4,
    /// `FLAG_*`.
    pub flags: u32,
}

/// The surface half of [`TankSurfaceMaterial`]. Bindings start at 100, bevy's convention for a
/// material extension. One sampler for every map, the pattern and the noise: each sampler a material declares
/// counts against the 16 a stage gets (MEASURED: wgpu's default `max_samplers_per_shader_stage`).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct TankSurface {
    #[uniform(100)]
    pub params: TankSurfaceParams,
    /// The visual's albedo where the surface shows it, else [`stand_in`]. Bevy binds the image's own
    /// sampler beside it, the repeating one every map and the pattern read through.
    #[texture(101)]
    #[sampler(102)]
    pub visual_albedo: Handle<Image>,
    #[texture(103)]
    pub visual_normal: Option<Handle<Image>>,
    #[texture(104)]
    pub visual_arm: Option<Handle<Image>>,
    #[texture(105)]
    pub camo_pattern: Option<Handle<Image>>,
    /// The kind's rest table ([`RestRow`]), indexed by the row of the primitive's tag.
    #[storage(106, read_only)]
    pub rest_frames: Handle<ShaderBuffer>,
    /// The noise every grain reads ([`NOISE_PATH`]).
    #[texture(107, dimension = "3d")]
    pub noise: Handle<Image>,
    /// The terrain shadow ([`TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    pub terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub terrain_shadow: TerrainShadowUniform,
}

#[cfg(test)]
impl TankSurface {
    /// Every image of its visual and livery the surface binds.
    pub(crate) fn images(&self) -> impl Iterator<Item = &Handle<Image>> {
        let relief = [&self.visual_normal, &self.visual_arm];
        [&self.visual_albedo, &self.noise]
            .into_iter()
            .chain(relief.into_iter().chain([&self.camo_pattern]).flatten())
    }
}

impl MaterialExtension for TankSurface {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// One row of the rest table: the rows of the 3×4 transform from a primitive's mesh-local frame to
/// its part's rest frame.
#[derive(ShaderType, Clone, Copy, Debug, PartialEq)]
pub(crate) struct RestRow {
    x: Vec4,
    y: Vec4,
    z: Vec4,
}

impl RestRow {
    fn of(rest: Affine3A) -> Self {
        let m = rest.matrix3;
        let t = rest.translation;
        Self {
            x: m.row(0).extend(t.x),
            y: m.row(1).extend(t.y),
            z: m.row(2).extend(t.z),
        }
    }
}

/// A pack's relief: its normal and ARM maps, which show under paint and without, and its scale.
struct Relief {
    normal: Handle<Image>,
    arm: Handle<Image>,
    /// One over the visual's `metres_per_repeat`.
    repeats_per_metre: f32,
}

/// `rows` as the shader reads them.
fn rest_table(rows: &[RestRow]) -> ShaderBuffer {
    let lanes = |row: &RestRow| [row.x.to_array(), row.y.to_array(), row.z.to_array()];
    ShaderBuffer::new(
        rows.iter().flat_map(lanes).collect(),
        RenderAssetUsages::default(),
    )
}

/// A library visual with the images it binds: the visual's half of a surface.
enum VisualLook {
    /// The livery's paint over a pack, whose relief shows through; paint covers its albedo whole, so
    /// the albedo is never loaded.
    Painted(Relief),
    /// A pack's own albedo over its relief.
    Pack {
        albedo: Handle<Image>,
        relief: Relief,
    },
    /// A finish's own colour, factors and grain.
    Finish {
        colour: Srgb,
        roughness: f32,
        metallic: f32,
        grain: Option<GrainLook>,
    },
}

/// A [`Grain`] as [`TankSurfaceParams`] holds it.
struct GrainLook {
    second: Vec4,
    relief: f32,
    /// One over the grain's `ring`; 0 for patches.
    rings_per_metre: f32,
}

/// The livery as a painted surface binds it: the paint, and the camouflage with its pattern.
struct Coat {
    /// rgb: the paint, linear. a: its perceptual roughness, `1 − sheen`.
    paint: Vec4,
    camouflage: Option<CamouflageCoat>,
}

/// A livery's camouflage with its pattern loaded.
struct CamouflageCoat {
    /// For the pattern's R, G and B coverage in turn: the colour, linear rgb; a: 1 where the livery
    /// names that colour.
    colours: [Vec4; CAMO_COLOURS],
    /// One over the camouflage's `metres_per_repeat`.
    repeats_per_metre: f32,
    pattern: Handle<Image>,
}

/// What every surface of a kind binds.
struct Shared {
    /// [`stand_in`].
    stand_in: Handle<Image>,
    /// [`NOISE_PATH`].
    noise: Handle<Image>,
    /// The rest table, in its store from the first frame, before any material that binds it: bevy
    /// prepares the two in no set order, and a material prepared first is not drawn that frame.
    rest_frames: Handle<ShaderBuffer>,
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

/// The surface material for the glb material `original`, of `look`, under `coat` and the terrain
/// shadow; `patterned` says whether the part wears the coat's camouflage.
fn surface_material(
    original: &StandardMaterial,
    look: &VisualLook,
    coat: &Coat,
    patterned: bool,
    shared: &Shared,
    terrain_shadow: &TerrainShadow,
) -> TankSurfaceMaterial {
    // The glb material keeps its pipeline-shaping state (culling, sidedness, alpha mode); its maps
    // and factors give way to the visual's. Factors of 1 pass the maps and the paint through.
    let mut base = original.clone();
    base.base_color_texture = None;
    base.normal_map_texture = None;
    base.metallic_roughness_texture = None;
    base.occlusion_texture = None;
    base.emissive_texture = None;
    base.uv_transform = default();
    base.base_color = Color::WHITE;
    base.perceptual_roughness = 1.0;
    base.metallic = 1.0;
    let mut params = TankSurfaceParams::default();
    let mut albedo = &shared.stand_in;
    let mut camo_pattern = None;
    let relief = match look {
        VisualLook::Painted(relief) => {
            params.flags |= FLAG_PAINT;
            params.paint = coat.paint;
            if let Some(camouflage) = coat.camouflage.as_ref().filter(|_| patterned) {
                [params.camo_r, params.camo_g, params.camo_b] = camouflage.colours;
                params.scale.y = camouflage.repeats_per_metre;
                params.flags |= FLAG_CAMO;
                camo_pattern = Some(camouflage.pattern.clone());
            }
            Some(relief)
        }
        VisualLook::Pack {
            albedo: pack,
            relief,
        } => {
            albedo = pack;
            Some(relief)
        }
        VisualLook::Finish {
            colour,
            roughness,
            metallic,
            grain,
        } => {
            if let Some(grain) = grain {
                params.second = grain.second;
                params.scale.z = grain.relief;
                params.scale.w = grain.rings_per_metre;
                params.flags |= FLAG_GRAIN;
            }
            let [r, g, b] = colour.0;
            base.base_color = Color::srgb_u8(r, g, b);
            base.perceptual_roughness = *roughness;
            base.metallic = *metallic;
            None
        }
    };
    if let Some(relief) = relief {
        params.scale.x = relief.repeats_per_metre;
        params.flags |= FLAG_MAPS;
    }
    TankSurfaceMaterial {
        base,
        extension: TankSurface {
            params,
            visual_albedo: albedo.clone(),
            visual_normal: relief.map(|relief| relief.normal.clone()),
            visual_arm: relief.map(|relief| relief.arm.clone()),
            camo_pattern,
            rest_frames: shared.rest_frames.clone(),
            noise: shared.noise.clone(),
            terrain_shadow_field: terrain_shadow.field.clone(),
            terrain_shadow: terrain_shadow.uniform,
        },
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
    coat: Coat,
    shared: Shared,
}

impl SurfacePlan {
    /// The plan for the view file `file` of a tank of `kind` under `livery`, the loading screen held
    /// for its maps ([`required_map`]). Refuses what [`Parts::read`] does.
    pub(crate) fn of(
        document: &gltf::Document,
        file: &str,
        kind: &Kind,
        livery: &Livery,
        server: &AssetServer,
        loads: &mut PresentationLoads,
    ) -> Self {
        let library = VisualLibrary::shipped();
        let Parts { worn, rows } =
            Parts::read(document, file, kind.sheet(), kind.parts(), livery, &library);
        let mut looks = HashMap::new();
        for part in worn.values() {
            looks.entry(part.visual).or_insert_with(|| {
                let visual = library.get(part.visual);
                visual_look(visual.expect("a part's visual is one"), server, loads)
            });
        }
        let (encoding, tiling) = (MapEncoding::Linear, MapTiling::Repeat);
        Self {
            worn,
            looks,
            coat: coat(livery, server, loads),
            shared: Shared {
                stand_in: server.add(stand_in()),
                noise: required_map(server, loads, NOISE_PATH, encoding, tiling),
                rest_frames: server.add(rest_table(&rows)),
            },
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
                    surfaces.add(surface_material(
                        base.expect("a loaded glb's materials load with it"),
                        &self.looks[part.visual],
                        &self.coat,
                        part.patterned,
                        &self.shared,
                        terrain_shadow,
                    ))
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
        Surfaces(worn)
    }

    /// A plan of no part.
    #[cfg(test)]
    pub(crate) fn fixture() -> Self {
        Self {
            worn: BTreeMap::new(),
            looks: HashMap::new(),
            coat: Coat {
                paint: Vec4::ONE,
                camouflage: Some(CamouflageCoat {
                    colours: [Vec4::ONE; CAMO_COLOURS],
                    repeats_per_metre: 0.25,
                    pattern: Handle::default(),
                }),
            },
            shared: Shared {
                stand_in: Handle::default(),
                noise: Handle::default(),
                rest_frames: Handle::default(),
            },
        }
    }
}

/// Why a primitive's node has a name.
pub(crate) const NAMED: &str = "bevy's glTF loader names every node";

/// The surfaces of a kind, held in its [`Look`]: what each primitive that wears one takes for the
/// glb's own material, by its node's name and that material.
#[derive(Default)]
pub(crate) struct Surfaces(HashMap<(String, AssetId<StandardMaterial>), Surface>);

/// A primitive's surface, and where the primitive rests.
pub(crate) struct Surface {
    pub(crate) material: Handle<TankSurfaceMaterial>,
    place: Place,
}

impl Surfaces {
    /// What the primitive in `original` under the node `node` takes; `None` for one that keeps it.
    pub(crate) fn of(&self, node: &str, original: AssetId<StandardMaterial>) -> Option<&Surface> {
        self.0.get(&(node.to_owned(), original))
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

/// `visual` as a surface binds it, its maps asked for.
fn visual_look(visual: &Visual, server: &AssetServer, loads: &mut PresentationLoads) -> VisualLook {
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
            let relief = Relief {
                normal: load("nor_gl", MapEncoding::Linear),
                arm: load("arm", MapEncoding::Linear),
                repeats_per_metre: 1.0 / metres_per_repeat.0,
            };
            if *takes_paint {
                VisualLook::Painted(relief)
            } else {
                VisualLook::Pack {
                    albedo: load("diff", MapEncoding::Srgb),
                    relief,
                }
            }
        }
        Visual::Finish {
            colour,
            roughness,
            metallic,
            grain,
        } => VisualLook::Finish {
            colour: colour.0,
            roughness: roughness.0,
            metallic: metallic.0,
            grain: grain.as_ref().map(|grain| GrainLook {
                second: grain.second.0.linear().extend(grain.share.0),
                relief: grain.relief.0,
                rings_per_metre: grain.ring.as_ref().map_or(0.0, |ring| 1.0 / ring.0),
            }),
        },
    }
}

/// `livery` as a painted surface binds it, its camouflage pattern asked for. Two liveries of one
/// pattern share its image, which is the pattern library's.
fn coat(livery: &Livery, server: &AssetServer, loads: &mut PresentationLoads) -> Coat {
    let camouflage = livery.camouflage.as_ref().map(|camouflage| {
        let mut colours = [Vec4::ZERO; CAMO_COLOURS];
        for (slot, colour) in colours.iter_mut().zip(&camouflage.colours) {
            *slot = colour.0.linear().extend(1.0);
        }
        CamouflageCoat {
            colours,
            repeats_per_metre: 1.0 / camouflage.metres_per_repeat.0,
            pattern: required_map(
                server,
                loads,
                &camouflage.path(),
                MapEncoding::Linear,
                MapTiling::Repeat,
            ),
        }
    });
    Coat {
        paint: livery.drawn_paint(),
        camouflage,
    }
}

/// Dress a tank's view as it lands (module doc): the entities of its scene alone, for the game hangs
/// primitives of its own under a root too.
fn dress(
    landed: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    tanks: Query<Option<(&Look, &Slot)>, With<Kind>>,
    primitives: Query<(&ChildOf, &MeshMaterial3d<StandardMaterial>)>,
    nodes: Query<&Name>,
    mut commands: Commands,
) {
    let Ok(shown) = tanks.get(landed.entity) else {
        return; // No tank: a round, a prop, or a model an instrument shows bare.
    };
    let (look, slot) =
        shown.expect("a tank takes look and slot with its scene, in one batch (`kind::look`)");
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
    app.add_plugins(MaterialPlugin::<TankSurfaceMaterial>::default())
        .init_resource::<TerrainShadow>()
        .add_observer(dress)
        .add_observer(show_specimens);
}

#[cfg(test)]
mod tests {
    use bevy::image::ImageAddressMode;
    use serde_json::{Value, json};

    use super::*;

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

    /// `document` read for the fixture tank in a year that lacks `lacks`, under a pattern that leaves
    /// `part` alone.
    fn read(document: &gltf::Document, part: &str, lacks: &[&str]) -> Parts {
        let year = versions::Parts {
            lacks: lacks.iter().map(|part| (*part).to_owned()).collect(),
            ..default()
        };
        let sheet = crate::kind::fixture().sheet();
        let livery = livery_sparing(part);
        Parts::read(
            document,
            "fixture.glb",
            sheet,
            &year,
            &livery,
            &VisualLibrary::shipped(),
        )
    }

    /// EVERY WORN PART HAS ITS FRAME AND ITS PATTERN. The frame runs up to the first node the sheet
    /// moves and no further, so a pattern on a turning turret does not swim, and it says whose it is:
    /// what lies at a place on the turret must not lie at the gun's same numbers; the pattern leaves the
    /// running gear, where it would flicker, and the livery's parts alone, with what hangs from them;
    /// a piece of wood has a frame of its own. What wears no visual and all that hangs under a shoe
    /// keeps the glb's material, and a part the year lacks takes none, for its scene has no such node.
    /// The dress and the shader rely on each. Mutants: a frame read through the turret, one of the two
    /// lists dropped, a shoe's or a lacking part's child dressed.
    #[test]
    fn a_view_file_tells_each_worn_part_its_frame_and_whether_it_is_patterned() {
        let sheet = crate::kind::fixture().sheet();
        let (paint, wood) = (material(Visual::takes_paint), material(Visual::runs_along));
        let turret = sheet.turret.node.as_str();
        let gun = (sheet.gunner.as_ref().expect("a tank has a gunner"))
            .pitch
            .as_str();
        let wheel = (sheet.running_gear_nodes().next()).expect("a tank has wheels");
        let shoe = sheet.track.shoes[0].node.as_str();
        let nodes = json!([
            {"name": "Outer", "mesh": 0, "translation": [0, 1, 0], "children": [1, 2, 3, 4, 5, 6, 10]},
            {"name": turret, "translation": [9, 9, 9], "children": [7, 12]},
            {"name": wheel, "mesh": 0},
            {"name": shoe, "mesh": 0, "children": [8]},
            {"name": "Clips", "children": [9]},
            {"name": "Witness", "mesh": 1},
            {"name": "Shovel", "mesh": 2, "translation": [0, 0, 2]},
            {"name": "Cupola", "mesh": 0, "translation": [0, 0, 3]},
            {"name": "Lug", "mesh": 0},
            {"name": "Clip", "mesh": 0},
            {"name": "Canisters", "children": [11]},
            {"name": "Canister", "mesh": 0},
            {"name": gun, "mesh": 0, "translation": [0, 0, 5]},
        ]);
        let meshes: [&[&str]; 3] = [&[paint], &["not a material"], &[paint, wood]];
        let parts = read(&view(nodes, &meshes), "Clips", &["Canisters"]);
        let found = |node: &str, material: &str| {
            let part = parts.worn.get(&(node.to_owned(), material.to_owned()))?;
            let Place { frame, row } = part.place;
            Some((parts.rows[row as usize], frame, part.patterned))
        };
        let at = |y, z| RestRow::of(Affine3A::from_translation(Vec3::new(0.0, y, z)));
        let (hull, turret) = (Frame::Hull, Frame::Turret);
        assert_eq!(found("Outer", paint), Some((at(1.0, 0.0), hull, true)));
        assert_eq!(found("Cupola", paint), Some((at(0.0, 3.0), turret, true)));
        assert_eq!(found("Shovel", paint), Some((at(1.0, 2.0), hull, true)));
        assert_eq!(found("Clip", paint), Some((at(1.0, 0.0), hull, false)));
        for (node, on) in [(wheel, Frame::OnHull), (gun, Frame::OnTurret)] {
            let (rest, frame, _) = found(node, paint).expect("it is painted");
            assert_eq!((rest, frame), (at(0.0, 0.0), on), "{node}");
        }
        assert!(!found(wheel, paint).expect("a wheel is painted").2);
        let (lies, frame, patterned) = found("Shovel", wood).expect("wood wears a surface");
        assert!(lies != at(1.0, 2.0) && frame == Frame::OnHull && !patterned);
        assert_eq!(
            parts.worn.len(),
            7,
            "no witness, no shoe, no lacking part and nothing under one"
        );
    }

    /// A view file no dress could find, turn or paint is refused by name before play; it would else
    /// draw wrong with nobody hearing why.
    #[test]
    fn a_view_file_no_dress_can_wear_is_refused_by_name() {
        let paint = material(Visual::takes_paint);
        let turret = crate::kind::fixture().sheet().turret.node.as_str();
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
        let bent = under("Outer", stretched);
        refused(bent, "Worn", &[], &["Worn", "re-export"]);
        refused(under("Outer", even), "Wron", &[], &["Wron", "unpatterned"]);
        refused(under("Outer", even), "Worn", &["Lid"], &["Lid", "varies"]);
        refused(under("Worn", even), "Worn", &[], &["Worn", "two nodes"]);
        refused(json!([{"mesh": 0}]), "Worn", &[], &["node 0", "no name"]);
        let twice = json!([{"name": "Worn", "mesh": 1}]);
        refused(twice, "Worn", &[], &["Worn", paint, "twice"]);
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

    /// THE SHIPPED MAPS ARE WHAT THE MATERIAL BINDS. Each pack's three maps and every shipped
    /// livery's pattern are real KTX2 (not Git LFS pointers) that bevy's own loader transcodes,
    /// 1024² with a full mip chain: a map that fails to load stops the game
    /// ([`crate::assets::report_failed_load`]), and one without mips shimmers at every range. Pinned
    /// against `CompressedImageFormats::BC`, as the terrain's maps are.
    #[test]
    fn the_shipped_surface_maps_are_mipmapped_1k_ktx2() {
        use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
        // DERIVED: 1024² halves to 1×1 in log2(1024) = 10 steps, so 11 levels.
        const FULL_MIP_CHAIN: u32 = 11;
        let mut files: Vec<(String, bool)> = Vec::new();
        for visual in VisualLibrary::shipped().0.values() {
            if let Visual::Maps { maps, .. } = visual {
                files.push((format!("{maps}_diff.ktx2"), true));
                files.push((format!("{maps}_nor_gl.ktx2"), false));
                files.push((format!("{maps}_arm.ktx2"), false));
            }
        }
        for tank in crate::kind::shipped_tanks() {
            files.extend((Livery::load(tank).camouflage).map(|camo| (camo.path(), false)));
        }
        assert!(files.len() > 3, "the library ships packs");
        for (path, is_srgb) in files {
            let full = crate::assets::asset_root().join(&path);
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
        use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
        let full = crate::assets::asset_root().join(NOISE_PATH);
        let bytes = std::fs::read(&full).unwrap_or_else(|err| panic!("{}: {err}", full.display()));
        let image = ktx2_buffer_to_image(&bytes, CompressedImageFormats::NONE, false)
            .unwrap_or_else(|err| panic!("{NOISE_PATH}: {err:?}"));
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

    /// A COLOUR IS `#RRGGBB` AND LIGHTS LINEAR. The livery's colours are authored as sRGB and the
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

    /// A livery carries one to three camouflage colours (the pattern's R, G and B), a sheen in
    /// `0..=1` and a positive repeat; anything else is refused at load rather than drawn wrong.
    #[test]
    fn a_livery_refuses_what_its_pattern_cannot_carry() {
        let colour = r##"("#808080", Fixture("fixture"))"##;
        let livery = |sheen: &str, repeat: &str, count: usize| {
            let colours = vec![colour; count].join(", ");
            Livery::parse(&format!(
                r##"(paint: (colour: ("#9A8952", Fixture("fixture")), sheen: ({sheen}, Fixture("fixture"))),
                    camouflage: Some((pattern: "p", metres_per_repeat: ({repeat}, Fixture("fixture")),
                    colours: [{colours}])), unpatterned: [])"##
            ))
        };
        assert!(livery("0.1", "4.0", 2).is_ok());
        assert!(livery("0.1", "4.0", 3).is_ok());
        for (sheen, repeat, count) in [
            ("0.1", "4.0", 0),
            ("0.1", "4.0", 4),
            ("1.5", "4.0", 2),
            ("0.1", "0.0", 2),
        ] {
            assert!(
                livery(sheen, repeat, count).is_err(),
                "{sheen} {repeat} {count}"
            );
        }
        let plain = Livery::parse(
            r##"(paint: (colour: ("#9A8952", Fixture("fixture")), sheen: (0.1, Fixture("fixture"))), camouflage: None, unpatterned: [])"##,
        )
        .expect("a livery without camouflage parses");
        assert!(plain.camouflage.is_none());
    }

    /// A pack's relief, its maps no assets.
    fn fixture_relief() -> Relief {
        Relief {
            normal: Handle::default(),
            arm: Handle::default(),
            repeats_per_metre: 1.0,
        }
    }

    /// EVERY SURFACE READS THROUGH A REPEATING SAMPLER. Bevy binds binding 101's image's own sampler
    /// at 102, the one every map and the pattern read through; with 101 empty it binds its fallback's,
    /// which clamps, and every map, pattern and grain smears its edge texels past the first repeat. So
    /// a surface that draws no albedo binds the stand-in at 101, and the stand-in repeats in all three
    /// directions, the noise's third included. A mutant leaving 101 empty under paint, or a stand-in
    /// that clamps in any direction, fails here.
    #[test]
    fn a_surface_without_an_albedo_binds_the_stand_in_and_its_repeating_sampler() {
        let ImageSampler::Descriptor(sampler) = stand_in().sampler else {
            panic!("the stand-in brings its own sampler");
        };
        let repeat = ImageAddressMode::Repeat;
        assert_eq!(sampler.address_mode_u, repeat);
        assert_eq!(sampler.address_mode_v, repeat);
        assert_eq!(sampler.address_mode_w, repeat);
        let SurfacePlan { coat, shared, .. } = SurfacePlan::fixture();
        for patterned in [true, false] {
            let extension = surface_material(
                &StandardMaterial::default(),
                &VisualLook::Painted(fixture_relief()),
                &coat,
                patterned,
                &shared,
                &TerrainShadow::default(),
            )
            .extension;
            assert_eq!(extension.params.flags & FLAG_CAMO != 0, patterned);
            assert_eq!(extension.visual_albedo, shared.stand_in);
        }
    }

    /// A PAINTED VISUAL LOADS NO ALBEDO. The shader samples a pack's albedo only where no paint
    /// covers it, so a pack that takes paint looks [`VisualLook::Painted`] with its normal and ARM
    /// alone, and its surface binds the stand-in at 101; a bare pack loads all three. A mutant
    /// loading every albedo, or none, fails here.
    #[test]
    fn a_painted_visual_loads_its_relief_and_no_albedo() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let pack = |key: &str, takes_paint: bool| {
            format!(
                r#""{key}": Maps(maps: "fixture/pack", metres_per_repeat: (0.5, Fixture("fixture")), takes_paint: {takes_paint}),"#
            )
        };
        let library = VisualLibrary::parse(&format!(
            "(visuals: {{ {} {} }})",
            pack("painted", true),
            pack("bare", false),
        ))
        .expect("the fixture library parses");
        let mut loads = PresentationLoads::default();
        let looks = ["painted", "bare"].map(|key| {
            let visual = library.get(key).expect("a fixture visual");
            visual_look(visual, app.world().resource::<AssetServer>(), &mut loads)
        });
        let [
            VisualLook::Painted(painted),
            VisualLook::Pack { relief: bare, .. },
        ] = &looks
        else {
            panic!("a painted pack and a bare pack look as such");
        };
        assert_eq!(painted.normal, bare.normal, "one relief, loaded once");
        let albedos = (loads.0.iter()).filter(|(map, _)| map.ends_with("_diff.ktx2"));
        assert_eq!(albedos.count(), 1, "the bare pack's albedo alone");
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
        let plan = SurfacePlan {
            worn: worn.into(),
            looks: [("fixture", VisualLook::Painted(fixture_relief()))].into(),
            ..SurfacePlan::fixture()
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
            assert_eq!(extension.params.flags & FLAG_CAMO != 0, patterned);
            assert_eq!(extension.terrain_shadow_field, shadow.field);
        }
    }

    /// A livery whose pattern leaves `part` alone.
    fn livery_sparing(part: &str) -> Livery {
        let text = format!(
            r##"(paint: (colour: ("#9A8952", Fixture("fixture")), sheen: (0.1, Fixture("fixture"))),
                camouflage: Some((pattern: "p", metres_per_repeat: (4.0, Fixture("fixture")),
                colours: [("#808080", Fixture("fixture"))])), unpatterned: ["{part}"])"##
        );
        Livery::parse(&text).expect("the fixture livery parses")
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
