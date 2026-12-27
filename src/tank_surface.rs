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
//! - [`plugin`]: mounted on the windowed roots beside `geometry_lod::plugin`. It asks for every map
//!   of the kinds this client can show at startup ([`ask_for_maps`]) and dresses each tank's view the
//!   moment it lands.
//! - The dress ([`Dress::vehicle`]): on a tank's `WorldInstanceReady`, every primitive whose glTF
//!   material names a visual swaps its `StandardMaterial` for a surface material and takes a
//!   [`MeshTag`] naming its rest frame. A primitive whose material names none (decor, proxies, a
//!   crew witness), or that glTF leaves unnamed, wears its own look through a surface material too
//!   ([`own_material`]), so it receives the terrain shadow (`terrain_shadow`) like the rest of the
//!   tank. A bare track shoe and all that hangs under it is the track's
//!   (`track::link_view::TrackShoes`), hidden as it lands, and keeps its `StandardMaterial`: the belt
//!   draws the shoe.
//!
//! # Invariants
//!
//! - ONE MATERIAL PER (VEHICLE, MATERIAL): made at the vehicle's first bind and shared by every
//!   instance of it ([`SurfaceVehicles`]), so a battle of one vehicle type draws as many surface
//!   materials as the glb has materials.
//! - THE REST TABLE IS BUILT ONCE PER VEHICLE and never resized: row 0 is the identity, then one row
//!   per node path of the first bind. A later instance finds its rows by node path; an untagged mesh
//!   reads row 0. The shader's rest frame (`assets/shaders/tank_surface.wesl`) is the mesh-local
//!   frame through every node up to, and not including, the first the tank file articulates
//!   ([`rest_row`]), so plates of one rigid part share it and a moving part carries it.
//! - A TANK LANDS WHOLE. Bevy draws nothing of a material whose images are not yet on the GPU, so
//!   every map is among the loads the game waits for before a tank stands ([`ask_for_maps`],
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
//!   renormalises. Startup refuses a worn rest frame with unequal or nonorthogonal axes beyond
//!   [`UNIFORM_SCALE_TOLERANCE`], naming the view file, node and export fix.

use std::collections::{BTreeMap, HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::ecs::schedule::{InternedSystemSet, ScheduleConfigs};
use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::image::ImageSampler;
use bevy::math::Affine3A;
use bevy::mesh::{MeshTag, MeshVertexBufferLayoutRef};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::erased_render_asset::prepare_erased_assets;
use bevy::render::render_asset::prepare_assets;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    TextureDimension, TextureFormat,
};
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::{Render, RenderApp};
use bevy::shader::ShaderRef;
use bevy::world_serialization::{
    WorldAsset, WorldAssetRoot, WorldInstanceReady, WorldInstanceSpawner,
};
use serde::Deserialize;
use serde::de::{self, Deserializer};

use crate::assets::PresentationLoads;
use crate::contact_shade::{ContactShade, ContactSlot, ContactTurret, cut_a, part_tag};
use crate::keyed_map::KeyedMap;
use crate::kind::{Kind, Look, Looks};
use crate::provenance::Sourced;
use crate::render_policy::VisualScope;
use crate::substances::SubstanceRegistry;
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};
use crate::warm_up;
use crate::world::{MapEncoding, MapTiling, required_map, surface_sampler};

/// A tank's drawn surface: bevy's `StandardMaterial` carrying the lighting parameters and, for a
/// flat visual, its look; extended with [`TankSurface`] (the visual's maps, the livery, the rest
/// table).
pub(crate) type TankSurfaceMaterial = ExtendedMaterial<StandardMaterial, TankSurface>;

const SHADER: &str = "shaders/tank_surface.wesl";
/// The shared visual library, relative to the asset root.
const VISUALS_PATH: &str = "materials/visuals.ron";

/// The extension's flags (`FLAG_*` in the shader). The visual ships maps.
const FLAG_MAPS: u32 = 1;
/// The visual takes the livery's paint.
const FLAG_PAINT: u32 = 2;
/// The livery carries camouflage.
const FLAG_CAMO: u32 = 4;
/// The glb material's own look: bevy's normal, its normal map included, stands.
const FLAG_OWN: u32 = 8;
/// The most camouflage colours a pattern carries: its R, G and B coverage.
const CAMO_COLOURS: usize = 3;
/// How far a rest row's axis lengths may differ, relative to the first, before its node is refused
/// as non-uniformly scaled. The shader turns normals by the row's 3×3 where the inverse
/// transpose is due, so a stretch of `1 + s` along one axis leans a normal by at most about `s` rad
/// (DERIVED: the angle between `M n` and `M⁻ᵀ n` for `M = diag(1 + s, 1, 1)`, at its worst 45° off
/// the axis): under 0.06° here, below anything a pixel shows (ASSUMED).
const UNIFORM_SCALE_TOLERANCE: f32 = 1e-3;

/// Certify a kind's view scene before play, using the authored rigid-part boundary the dress
/// uses. An articulated node's own transform is animated and excluded from its part's rest row.
pub(crate) fn verify_rest_document(
    document: &gltf::Document,
    file: &str,
    spec: &crate::spec::TankSpec,
) {
    let articulated: HashSet<_> = spec.articulated_nodes().collect();
    let registry = SubstanceRegistry::shipped_static();
    let scene = document
        .scenes()
        .next()
        .unwrap_or_else(|| panic!("{file}: surface scene is missing; export scene 0"));
    let mut stack: Vec<_> = scene
        .nodes()
        .map(|node| (node, Mat4::IDENTITY, String::new()))
        .collect();
    while let Some((node, parent, path)) = stack.pop() {
        let name = node.name().unwrap_or("<unnamed>");
        let path = format!("{path}/{name}");
        let rest = if articulated.contains(name) {
            Mat4::IDENTITY
        } else {
            parent * crate::track::marker_model::node_matrix(&node)
        };
        let worn = node.mesh().is_some_and(|mesh| {
            mesh.primitives().any(|primitive| {
                primitive
                    .material()
                    .name()
                    .is_some_and(|name| registry.visual(name).is_some())
            })
        });
        if worn {
            require_uniform_frame(rest, file, &path);
        }
        stack.extend(node.children().map(|child| (child, rest, path.clone())));
    }
}

/// Refuse a worn frame the shader cannot transform normals through. File admission and the
/// dress use the same invariant; the latter also protects programmatically constructed views.
fn require_uniform_frame(rest: Mat4, file: &str, node: &str) {
    let axes = [
        rest.x_axis.truncate(),
        rest.y_axis.truncate(),
        rest.z_axis.truncate(),
    ];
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
    /// No maps: a colour and two factors.
    Flat {
        colour: Sourced<Srgb>,
        roughness: Sourced<f32>,
        metallic: Sourced<f32>,
        takes_paint: bool,
    },
}

impl Visual {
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
            Self::Flat {
                roughness,
                metallic,
                ..
            } => unit("roughness", roughness.0).and(unit("metallic", metallic.0)),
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
    fn shipped() -> Self {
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

/// A kind's livery (`assets/<tank>/<tank>.livery.ron`): the paint, and optionally camouflage.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Livery {
    paint: Paint,
    camouflage: Option<Camouflage>,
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
    /// x: the visual's repeats per metre. y: the pattern's repeats per metre. zw: unused.
    pub scale: Vec4,
    /// `FLAG_MAPS`, `FLAG_PAINT`, `FLAG_CAMO`.
    pub flags: u32,
}

/// The surface half of [`TankSurfaceMaterial`]. Bindings start at 100, bevy's convention for a
/// material extension. One sampler for every map and the pattern: each sampler a material declares
/// counts against the 16 a stage gets (MEASURED: wgpu's default `max_samplers_per_shader_stage`).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct TankSurface {
    #[uniform(100)]
    pub params: TankSurfaceParams,
    /// The visual's albedo where the surface shows it, else [`SurfaceVehicles`]'s stand-in. Bevy
    /// binds the image's own sampler beside it, so a finished surface ([`surface_material`]) always
    /// holds an image carrying the repeating surface sampler here: left empty, bevy's fallback would
    /// clamp every map and the pattern. A glb material's own look ([`own_material`]) leaves it empty
    /// and never samples through that fallback: the shader reads a map or the pattern only under
    /// `FLAG_MAPS`, or `FLAG_PAINT` with `FLAG_CAMO`.
    #[texture(101)]
    #[sampler(102)]
    pub visual_albedo: Option<Handle<Image>>,
    #[texture(103)]
    pub visual_normal: Option<Handle<Image>>,
    #[texture(104)]
    pub visual_arm: Option<Handle<Image>>,
    #[texture(105)]
    pub camo_pattern: Option<Handle<Image>>,
    /// The vehicle's rest table, one rigid 3×4 row per node path ([`RestRow`]), indexed by the
    /// primitive's [`MeshTag`].
    #[storage(106, read_only)]
    pub rest_frames: Handle<ShaderBuffer>,
    /// The terrain shadow ([`TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    pub terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub terrain_shadow: TerrainShadowUniform,
    /// The contact shade's table and texture ([`ContactShade`]).
    #[storage(152, read_only)]
    pub contact_table: Handle<ShaderBuffer>,
    #[texture(153, dimension = "3d")]
    pub contact_blocks: Handle<Image>,
}

#[cfg(test)]
impl TankSurface {
    /// Every image of its visual and livery the surface binds.
    pub(crate) fn images(&self) -> impl Iterator<Item = &Handle<Image>> {
        [
            &self.visual_albedo,
            &self.visual_normal,
            &self.visual_arm,
            &self.camo_pattern,
        ]
        .into_iter()
        .flatten()
    }
}

impl MaterialExtension for TankSurface {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if cut_a()
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            fragment.shader_defs.push("CONTACT_CUT_A".into());
        }
        Ok(())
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
    const IDENTITY: Self = Self {
        x: Vec4::X,
        y: Vec4::Y,
        z: Vec4::Z,
    };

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
#[derive(Clone)]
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
#[derive(Clone)]
enum VisualLook {
    /// The livery's paint over the visual. A pack's relief shows through; paint covers its albedo
    /// whole, so the albedo is never loaded. A flat visual brings no relief.
    Painted(Option<Relief>),
    /// A pack's own albedo over its relief.
    Pack {
        albedo: Handle<Image>,
        relief: Relief,
    },
    /// A flat visual's own colour and factors.
    Flat {
        colour: Srgb,
        roughness: f32,
        metallic: f32,
    },
}

/// The livery as a painted surface binds it: the paint, and the camouflage with its pattern.
#[derive(Clone)]
struct Coat {
    /// rgb: the paint, linear. a: its perceptual roughness, `1 − sheen`.
    paint: Vec4,
    camouflage: Option<CamouflageCoat>,
}

/// A livery's camouflage with its pattern loaded.
#[derive(Clone)]
struct CamouflageCoat {
    /// For the pattern's R, G and B coverage in turn: the colour, linear rgb; a: 1 where the livery
    /// names that colour.
    colours: [Vec4; CAMO_COLOURS],
    /// One over the camouflage's `metres_per_repeat`.
    repeats_per_metre: f32,
    pattern: Handle<Image>,
}

/// The surface material for the glb material `original`, of `look`, under `coat` and the terrain
/// shadow. `stand_in` is [`SurfaceVehicles`]'s: binding 101 holds it where no albedo is drawn.
fn surface_material(
    original: &StandardMaterial,
    look: &VisualLook,
    coat: &Coat,
    stand_in: &Handle<Image>,
    rest_frames: Handle<ShaderBuffer>,
    terrain_shadow: &TerrainShadow,
    contact: &ContactShade,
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
    let mut albedo = stand_in;
    let mut camo_pattern = None;
    let relief = match look {
        VisualLook::Painted(relief) => {
            params.flags |= FLAG_PAINT;
            params.paint = coat.paint;
            if let Some(camouflage) = &coat.camouflage {
                [params.camo_r, params.camo_g, params.camo_b] = camouflage.colours;
                params.scale.y = camouflage.repeats_per_metre;
                params.flags |= FLAG_CAMO;
                camo_pattern = Some(camouflage.pattern.clone());
            }
            relief.as_ref()
        }
        VisualLook::Pack {
            albedo: pack,
            relief,
        } => {
            albedo = pack;
            Some(relief)
        }
        VisualLook::Flat {
            colour,
            roughness,
            metallic,
        } => {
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
            visual_albedo: Some(albedo.clone()),
            visual_normal: relief.map(|relief| relief.normal.clone()),
            visual_arm: relief.map(|relief| relief.arm.clone()),
            camo_pattern,
            rest_frames,
            terrain_shadow_field: terrain_shadow.field.clone(),
            terrain_shadow: terrain_shadow.uniform,
            contact_table: contact.table.clone(),
            contact_blocks: contact.texture.clone(),
        },
    }
}

/// The surface material for a glb material `original` that names no visual: its own look, whole,
/// under the terrain shadow. It binds no image of the surface's own and reads no rest frame, so it
/// is final the frame it is made.
fn own_material(
    original: &StandardMaterial,
    rest_frames: Handle<ShaderBuffer>,
    terrain_shadow: &TerrainShadow,
    contact: &ContactShade,
) -> TankSurfaceMaterial {
    TankSurfaceMaterial {
        base: original.clone(),
        extension: TankSurface {
            params: TankSurfaceParams {
                flags: FLAG_OWN,
                ..default()
            },
            visual_albedo: None,
            visual_normal: None,
            visual_arm: None,
            camo_pattern: None,
            rest_frames,
            terrain_shadow_field: terrain_shadow.field.clone(),
            terrain_shadow: terrain_shadow.uniform,
            contact_table: contact.table.clone(),
            contact_blocks: contact.texture.clone(),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// The dress
// ---------------------------------------------------------------------------------------------

/// One vehicle's surface state, built at its first bind.
struct Vehicle {
    rest_frames: Handle<ShaderBuffer>,
    /// Node path → row of the rest table.
    rows: HashMap<String, u32>,
    /// glb material → its surface material, of a visual or its own look.
    materials: HashMap<AssetId<StandardMaterial>, Handle<TankSurfaceMaterial>>,
    /// The folder of its kind, by which its coat is found.
    kind: String,
}

/// Every vehicle dressed so far, by its view scene, an asset of its own kind's view glb, and what
/// they are dressed in, made at startup ([`ask_for_maps`]).
#[derive(Resource)]
pub(crate) struct SurfaceVehicles {
    vehicles: HashMap<AssetId<WorldAsset>, Vehicle>,
    /// The look of each library visual a shown kind wears, by its key. Kinds share them: the library
    /// is one for every tank.
    looks: HashMap<&'static str, VisualLook>,
    /// Each shown kind's livery, by the kind's folder.
    coats: HashMap<String, Coat>,
    /// A 1×1 white image carrying the surface sampler ([`surface_sampler`]): what binding 101
    /// holds where the surface draws no albedo, so the sampler beside it still repeats.
    stand_in: Handle<Image>,
}

impl FromWorld for SurfaceVehicles {
    fn from_world(world: &mut World) -> Self {
        let mut stand_in = Image::new_fill(
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[255; 4],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        stand_in.sampler = ImageSampler::Descriptor(surface_sampler(MapTiling::Repeat));
        Self {
            vehicles: HashMap::new(),
            looks: HashMap::new(),
            coats: HashMap::new(),
            stand_in: world.resource_mut::<Assets<Image>>().add(stand_in),
        }
    }
}

impl SurfaceVehicles {
    /// The look of library visual `key`.
    fn look(&self, key: &str) -> &VisualLook {
        (self.looks.get(key))
            .expect("startup asks for every visual the view glb of a shown kind names")
    }

    /// The livery of the tank folder `id`.
    fn coat(&self, id: &str) -> &Coat {
        (self.coats.get(id)).expect("startup asks for the livery of every kind shown")
    }
}

/// The rest frame of `primitive` under view root `root`: its own transform, then each ancestor's
/// up to, and not including, the first `articulated` one or the root — the frame of the rigid part
/// it rides. Authored transforms only: an articulated node, the one thing a pose seeds or animates,
/// is never read.
fn rest_row(
    primitive: Entity,
    root: Entity,
    articulated: &dyn Fn(&str) -> bool,
    parents: &Query<&ChildOf>,
    names: &Query<&Name>,
    transforms: &Query<&Transform>,
) -> Affine3A {
    let local = |entity| {
        transforms
            .get(entity)
            .map_or(Affine3A::IDENTITY, Transform::compute_affine)
    };
    let mut rest = local(primitive);
    let mut node = parents.get(primitive).ok().map(ChildOf::parent);
    while let Some(entity) = node
        && entity != root
    {
        if names
            .get(entity)
            .is_ok_and(|name| articulated(name.as_str()))
        {
            break;
        }
        rest = local(entity) * rest;
        node = parents.get(entity).ok().map(ChildOf::parent);
    }
    rest
}

/// The names of `primitive`'s ancestors below `root`, root-most first, joined by `/`: the key a
/// later instance of the same vehicle finds its rows by.
fn node_path(
    primitive: Entity,
    root: Entity,
    parents: &Query<&ChildOf>,
    names: &Query<&Name>,
) -> String {
    let mut path: Vec<&str> = parents
        .iter_ancestors(primitive)
        .take_while(|ancestor| *ancestor != root)
        .map(|ancestor| names.get(ancestor).map_or("", Name::as_str))
        .collect();
    path.reverse();
    path.join("/")
}

/// The library visual a glb material of `name` names. One with no name or no visual keeps its own
/// look.
fn visual_of(name: Option<&str>) -> Option<&'static str> {
    SubstanceRegistry::shipped_static().visual(name?)
}

/// The library visuals the materials of the view glb `document` name, each with such a material.
pub(crate) fn worn_visuals(document: &gltf::Document) -> BTreeMap<&'static str, String> {
    (document.materials())
        .filter_map(|material| {
            let name = material.name()?;
            Some((visual_of(Some(name))?, name.to_owned()))
        })
        .collect()
}

/// The view tree a dress reads.
#[derive(SystemParam)]
pub(crate) struct ViewTree<'w, 's> {
    roots: Query<
        'w,
        's,
        (
            &'static WorldAssetRoot,
            &'static Kind,
            Option<&'static Look>,
            Option<&'static ContactSlot>,
        ),
    >,
    parents: Query<'w, 's, &'static ChildOf>,
    names: Query<'w, 's, &'static Name>,
    transforms: Query<'w, 's, &'static Transform>,
    primitives: Query<
        'w,
        's,
        (
            &'static MeshMaterial3d<StandardMaterial>,
            Option<&'static GltfMaterialName>,
        ),
    >,
}

impl ViewTree<'_, '_> {
    /// What carries `primitive` under view root `root`: the node named `turret`, if it hangs there,
    /// and whether the first `articulated` node over it is that one, or none where it hangs on the
    /// hull, so that its rest frame ([`rest_row`]) is the turret node's or the root's.
    fn carried(
        &self,
        primitive: Entity,
        root: Entity,
        turret: &str,
        articulated: &dyn Fn(&str) -> bool,
    ) -> (Option<Entity>, bool) {
        let name = |node: Entity| self.names.get(node).map_or("", Name::as_str);
        let above = || {
            (self.parents.iter_ancestors(primitive)).take_while(move |ancestor| *ancestor != root)
        };
        let rides = above().find(|&node| name(node) == turret);
        let moved_by = above().find(|&node| articulated(name(node)));
        (rides, moved_by == rides)
    }
}

/// Everything a dress writes or reads beside the view tree.
#[derive(SystemParam)]
pub(crate) struct Dress<'w, 's> {
    tree: ViewTree<'w, 's>,
    vehicles: ResMut<'w, SurfaceVehicles>,
    standard: Res<'w, Assets<StandardMaterial>>,
    surfaces: ResMut<'w, Assets<TankSurfaceMaterial>>,
    buffers: ResMut<'w, Assets<ShaderBuffer>>,
    terrain_shadow: Res<'w, TerrainShadow>,
    contact: Res<'w, ContactShade>,
    commands: Commands<'w, 's>,
}

impl Dress<'_, '_> {
    /// Dress the tank view rooted at `root` (module doc), `landed` the entities of its scene: the
    /// game hangs primitives of its own under a root too. A root of no [`Kind`], or with no scene:
    /// nothing.
    pub(crate) fn vehicle(&mut self, root: Entity, landed: &[Entity]) {
        let Ok((scene, kind, look, slot)) = self.tree.roots.get(root) else {
            return;
        };
        let shoes = look
            .expect("a tank takes its look with its scene, in one batch (`kind::look`)")
            .shoes();
        let (scene, kind) = (scene.0.id(), kind.share());
        let slot = slot.map_or(0, |slot| slot.0);
        let articulated: HashSet<&str> = kind.sheet().articulated_nodes().collect();
        let articulated = |name: &str| articulated.contains(name);

        let under_a_shoe = |entity: Entity| {
            (self.tree.parents.iter_ancestors(entity))
                .take_while(|node| *node != root)
                .any(|node| (self.tree.names.get(node)).is_ok_and(|name| shoes.lists(name)))
        };
        let mut worn: Vec<(Entity, Handle<StandardMaterial>, &'static str)> = Vec::new();
        let mut own: Vec<(Entity, Handle<StandardMaterial>)> = Vec::new();
        for &entity in landed {
            if under_a_shoe(entity) {
                continue;
            }
            let Ok((material, name)) = self.tree.primitives.get(entity) else {
                // No standard material: a node of the tree.
                continue;
            };
            match visual_of(name.map(|name| name.0.as_str())) {
                Some(visual) => worn.push((entity, material.0.clone(), visual)),
                None => own.push((entity, material.0.clone())),
            }
        }
        if worn.is_empty() && own.is_empty() {
            return;
        }

        if !self.vehicles.vehicles.contains_key(&scene) {
            let file = format!("the view glb of {}", kind.file());
            let mut rows = HashMap::new();
            let mut table = vec![RestRow::IDENTITY];
            for (entity, ..) in &worn {
                let path = node_path(*entity, root, &self.tree.parents, &self.tree.names);
                if rows.contains_key(&path) {
                    continue;
                }
                let rest = rest_row(
                    *entity,
                    root,
                    &articulated,
                    &self.tree.parents,
                    &self.tree.names,
                    &self.tree.transforms,
                );
                require_uniform_frame(Mat4::from(rest), &file, &path);
                rows.insert(path, table.len() as u32);
                table.push(RestRow::of(rest));
            }
            let rest_frames = self.buffers.add(rest_table(&table));
            self.vehicles.vehicles.insert(
                scene,
                Vehicle {
                    rest_frames,
                    rows,
                    materials: HashMap::new(),
                    kind: kind.id().to_owned(),
                },
            );
        }

        // What the contact shade reads of a part goes in its tag; the turret's node goes on the root.
        let turret: &str = &kind.sheet().turret.node;
        let mut turret_node = None;
        for (entity, original, visual) in worn {
            let handle = self.material(scene, &original, visual);
            let path = node_path(entity, root, &self.tree.parents, &self.tree.names);
            let vehicle = &self.vehicles.vehicles[&scene];
            let row = *vehicle.rows.get(&path).expect(
                "every worn node path was rowed when its scene's vehicle was built: instances of \
                 one scene share their node paths",
            );
            let (rides, at_rest) = self.tree.carried(entity, root, turret, &articulated);
            turret_node = turret_node.or(rides);
            let tag = part_tag(slot, rides.is_some(), at_rest, row);
            self.commands
                .entity(entity)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert((MeshMaterial3d(handle), MeshTag::new(tag)));
        }
        for (entity, original) in own {
            let handle = self.own(scene, &original);
            // Its rest row is the identity's, which is no frame of the tank's: never at rest.
            let (rides, _) = self.tree.carried(entity, root, turret, &articulated);
            turret_node = turret_node.or(rides);
            let tag = part_tag(slot, rides.is_some(), false, 0);
            self.commands
                .entity(entity)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert((MeshMaterial3d(handle), MeshTag::new(tag)));
        }
        if let Some(node) = turret_node {
            self.commands.entity(root).insert(ContactTurret(node));
        }
    }

    /// The vehicle's own-look surface material for glb material `original`, made on first sight.
    fn own(
        &mut self,
        scene: AssetId<WorldAsset>,
        original: &Handle<StandardMaterial>,
    ) -> Handle<TankSurfaceMaterial> {
        let vehicle = self
            .vehicles
            .vehicles
            .get_mut(&scene)
            .expect("the dress builds the vehicle before it wears a material");
        if let Some(handle) = vehicle.materials.get(&original.id()) {
            return handle.clone();
        }
        let base = self.standard.get(original).expect(
            "a glb's materials are labelled assets of its load, in place before its scene \
             instantiates, and the primitive's handle holds its own",
        );
        let handle = self.surfaces.add(own_material(
            base,
            vehicle.rest_frames.clone(),
            &self.terrain_shadow,
            &self.contact,
        ));
        vehicle.materials.insert(original.id(), handle.clone());
        handle
    }

    /// The vehicle's surface material for glb material `original`, of library visual `visual`,
    /// made on first sight.
    fn material(
        &mut self,
        scene: AssetId<WorldAsset>,
        original: &Handle<StandardMaterial>,
        visual: &str,
    ) -> Handle<TankSurfaceMaterial> {
        if let Some(handle) = self.vehicles.vehicles[&scene].materials.get(&original.id()) {
            return handle.clone();
        }
        let base = self.standard.get(original).expect(
            "a glb's materials are labelled assets of its load, in place before its scene \
             instantiates, and the worn primitive's handle holds its own",
        );
        let vehicle = &self.vehicles.vehicles[&scene];
        let mut made = surface_material(
            base,
            self.vehicles.look(visual),
            self.vehicles.coat(&vehicle.kind),
            &self.vehicles.stand_in,
            vehicle.rest_frames.clone(),
            &self.terrain_shadow,
            &self.contact,
        );
        made.extension.params.flags |= self.contact.rest_blocks(&vehicle.kind);
        let handle = self.surfaces.add(made);
        self.vehicles
            .vehicles
            .get_mut(&scene)
            .expect("made above")
            .materials
            .insert(original.id(), handle.clone());
        handle
    }
}

/// Ask for every map the tanks this client can show are drawn with, and hold the loading screen for
/// them ([`required_map`]).
fn ask_for_maps(
    asked: Res<Looks>,
    server: Res<AssetServer>,
    mut vehicles: ResMut<SurfaceVehicles>,
    mut loads: ResMut<PresentationLoads>,
) {
    let library = VisualLibrary::shipped();
    for (kind, livery, visuals) in asked.surfaces() {
        for (&key, material) in visuals {
            if vehicles.looks.contains_key(key) {
                continue; // Another kind wears it too.
            }
            let visual = library.get(key).unwrap_or_else(|| {
                panic!(
                    "materials/materials.ron substance {material:?}, which {} wears, names visual \
                     {key:?}, and {VISUALS_PATH} carries none; author it there, or name one it does",
                    kind.id()
                )
            });
            (vehicles.looks).insert(key, visual_look(visual, &server, &mut loads));
        }
        (vehicles.coats).insert(kind.id().to_owned(), coat(livery, &server, &mut loads));
    }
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
                VisualLook::Painted(Some(relief))
            } else {
                VisualLook::Pack {
                    albedo: load("diff", MapEncoding::Srgb),
                    relief,
                }
            }
        }
        Visual::Flat {
            takes_paint: true, ..
        } => VisualLook::Painted(None),
        Visual::Flat {
            colour,
            roughness,
            metallic,
            takes_paint: false,
        } => VisualLook::Flat {
            colour: colour.0,
            roughness: roughness.0,
            metallic: metallic.0,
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

/// Dress a tank's view as it lands.
fn dress_on_ready(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    mut dress: Dress,
) {
    let landed: Vec<Entity> = scenes.iter_instance_entities(ready.instance_id).collect();
    dress.vehicle(ready.entity, &landed);
}

/// The tanks' specimens for the warm-up: each mesh of every kind this client has been asked to show,
/// at every level of detail, in the material a dress gives it, under a coat of no kind's: every coat
/// of a surface shares its pipeline.
#[expect(
    clippy::too_many_arguments,
    reason = "the glbs, and a store for each kind of asset a specimen reads or makes"
)]
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    meshes: Res<Assets<Mesh>>,
    standard: Res<Assets<StandardMaterial>>,
    terrain_shadow: Res<TerrainShadow>,
    vehicles: Res<SurfaceVehicles>,
    contact: Res<ContactShade>,
    mut surfaces: ResMut<Assets<TankSurfaceMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    let rest_frames = buffers.add(rest_table(&[RestRow::IDENTITY]));
    let coat = Coat {
        paint: Vec4::ONE,
        camouflage: None,
    };
    for authored in glbs.tank_body(&meshes) {
        let original = standard.get(&authored.material);
        let original = original.expect("a loaded glb's materials load with it");
        let rest_frames = rest_frames.clone();
        let material = match visual_of(authored.name.as_deref()) {
            Some(visual) => surface_material(
                original,
                vehicles.look(visual),
                &coat,
                &vehicles.stand_in,
                rest_frames,
                &terrain_shadow,
                &contact,
            ),
            None => own_material(original, rest_frames, &terrain_shadow, &contact),
        };
        let material = surfaces.add(material);
        warm_up::show(&mut commands, group, &authored.mesh, &material);
    }
}

/// The render world prepares the rest tables before the surface materials. A vehicle's first
/// surface materials bind its rest table, made the same frame, and bevy prepares the two asset
/// types in one step in no set order (`MaterialPlugin` names no dependency on `GpuShaderBuffer`):
/// a material prepared first finds no table, retries a frame later
/// (`AsBindGroupError::RetryNextUpdate`) and leaves its meshes undrawn that frame. The set holds
/// no system: bevy refuses to configure a system's own type set, and turns an empty set's edges
/// into edges between its neighbours (bevy_ecs `DagGroups::flatten`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct RestTablesFirst;

/// [`RestTablesFirst`] between the two preparations.
fn rest_tables_first() -> ScheduleConfigs<InternedSystemSet> {
    RestTablesFirst
        .after(prepare_assets::<GpuShaderBuffer>)
        .before(prepare_erased_assets::<MeshMaterial3d<TankSurfaceMaterial>>)
}

/// Mounted on the windowed roots beside `geometry_lod::plugin`: the material's render half is
/// behind the render app, and the dress only ever runs where a view scene lands.
pub(crate) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<TankSurfaceMaterial>::default())
        .init_resource::<SurfaceVehicles>()
        .init_resource::<ContactShade>()
        .add_observer(dress_on_ready)
        .add_observer(show_specimens)
        // Every kind this client can show is asked for in `PreStartup` ([`Looks::ask`]).
        .add_systems(Startup, ask_for_maps);
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.configure_sets(Render, rest_tables_first());
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::track::link_view::TrackShoes;
    use crate::track::side::PerSide;

    /// Equal axis lengths do not imply orthogonal axes. The surface shader relies on a rigid
    /// frame up to uniform scale, or multiplying its normal by the row changes the lighting.
    /// DERIVED fixture: the composed stretches have equal column lengths and nonzero shear.
    #[test]
    fn a_surface_frame_refuses_equal_length_sheared_axes() {
        let shear = Mat4::from_scale(Vec3::new(2.0, 1.0, 1.0))
            * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_4)
            * Mat4::from_scale(Vec3::new(1.0, 1.0, 2.5_f32.sqrt()));
        let failure =
            std::panic::catch_unwind(|| require_uniform_frame(shear, "fixture.glb", "Worn"))
                .expect_err("equal-length sheared axes must be refused");
        let message = failure.downcast_ref::<String>().unwrap();
        for word in ["fixture.glb", "Worn", "apply", "re-export"] {
            assert!(message.contains(word), "{message}");
        }
        for scale in [0.5, 1.0, 2.0] {
            require_uniform_frame(
                Mat4::from_scale(Vec3::splat(scale)) * Mat4::from_rotation_z(0.7),
                "fixture.glb",
                "Worn",
            );
        }
    }

    /// Startup must refuse the authored rest frame before any view is instantiated. Surface
    /// users rely on the same boundary as the dress: transforms above an articulated frame are
    /// excluded, while a worn descendant's composed stretch and shear are checked.
    #[test]
    fn the_view_document_refuses_bad_worn_frames_before_play() {
        let material = SubstanceRegistry::shipped_static()
            .keys()
            .into_iter()
            .find(|name| SubstanceRegistry::shipped_static().visual(name).is_some())
            .unwrap();
        let spec = crate::kind::fixture().sheet();
        let articulated = spec.articulated_nodes().next().unwrap();
        let document = |parent: &str, scale: [f32; 3]| {
            let json = serde_json::json!({
                "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}],
                "nodes": [{"name": parent, "scale": scale, "children": [1]}, {"name": "Worn", "mesh": 0}],
                "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "material": 0}]}],
                "materials": [{"name": material}],
                "buffers": [{"byteLength": 36, "uri": "fixture.bin"}],
                "bufferViews": [{"buffer": 0, "byteLength": 36}],
                "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0,0,0], "max": [1,1,1]}]
            });
            gltf::Gltf::from_slice(&serde_json::to_vec(&json).unwrap())
                .unwrap()
                .document
        };
        let bad = document("RigidParent", [1.01, 1.0, 1.0]);
        let failure = std::panic::catch_unwind(|| verify_rest_document(&bad, "fixture.glb", spec))
            .expect_err("startup must refuse the worn frame");
        let message = failure.downcast_ref::<String>().unwrap();
        for word in ["fixture.glb", "RigidParent/Worn", "apply", "re-export"] {
            assert!(message.contains(word), "{message}");
        }
        verify_rest_document(
            &document(articulated, [1.01, 1.0, 1.0]),
            "fixture.glb",
            spec,
        );
        verify_rest_document(
            &document("RigidParent", [2.0, 2.0, 2.0]),
            "fixture.glb",
            spec,
        );
    }

    /// EVERY WORN MATERIAL HAS A LOOK. Startup stops on a material whose visual the library does not
    /// carry, so every visual key the shipped registry names must be in the shipped library: a
    /// renamed visual or a new material with a typo'd key fails here, not on the first tank drawn.
    #[test]
    fn the_shipped_library_carries_every_visual_a_material_names() {
        let library = VisualLibrary::shipped();
        let registry = SubstanceRegistry::shipped_static();
        for name in registry.keys() {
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
        for id in crate::kind::shipped_ids() {
            files.extend((Livery::load(id).camouflage).map(|camo| (camo.path(), false)));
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
    /// a flat factor outside `0..=1`, a key declared twice, a value without its provenance.
    #[test]
    fn the_library_refuses_an_entry_it_cannot_draw() {
        let pack = |name: &str, repeat: &str| {
            format!(
                r#""{name}": Maps(maps: "x/y", metres_per_repeat: ({repeat}, Fixture("fixture")), takes_paint: true),"#
            )
        };
        let library = |entries: &str| VisualLibrary::parse(&format!("(visuals: {{ {entries} }})"));
        assert!(library(&pack("steel", "1.0")).is_ok());
        for refused in [
            pack("steel", "0.0"),
            pack("steel", "-1.0"),
            pack("steel", "inf"),
            pack("steel", "1.0") + &pack("steel", "2.0"),
            r#""steel": Maps(maps: " ", metres_per_repeat: (1.0, Fixture("fixture")), takes_paint: true),"#.into(),
            r#""steel": Maps(maps: "x/y", metres_per_repeat: 1.0, takes_paint: true),"#.into(),
            r##""glass": Flat(colour: ("#000000", Fixture("fixture")), roughness: (1.5, Fixture("fixture")), metallic: (0.0, Fixture("fixture")), takes_paint: false),"##.into(),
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
                    colours: [{colours}])))"##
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
            r##"(paint: (colour: ("#9A8952", Fixture("fixture")), sheen: (0.1, Fixture("fixture"))), camouflage: None)"##,
        )
        .expect("a livery without camouflage parses");
        assert!(plain.camouflage.is_none());
    }

    /// The app the dress runs in: the asset stores it writes, a look for every visual a material
    /// names and the fixture kind's coat, none binding a map, and no render app.
    fn dress_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<TankSurfaceMaterial>()
            .init_asset::<ShaderBuffer>()
            .init_asset::<WorldAsset>()
            .init_resource::<SurfaceVehicles>()
            .init_resource::<TerrainShadow>();
        let registry = SubstanceRegistry::shipped_static();
        let named = (registry.keys().into_iter()).filter_map(|name| registry.visual(name));
        let coat = Coat {
            paint: Vec4::ONE,
            camouflage: None,
        };
        let mut vehicles = app.world_mut().resource_mut::<SurfaceVehicles>();
        vehicles.looks = named.map(|key| (key, VisualLook::Painted(None))).collect();
        vehicles.coats = HashMap::from([(crate::kind::fixture().id().to_owned(), coat)]);
        app
    }

    /// EVERY SURFACE READS THROUGH A REPEATING SAMPLER. Bevy binds binding 101's image's own sampler
    /// at 102, the one every map and the pattern read through; with 101 empty it binds its fallback's,
    /// which clamps, and a flat visual's camouflage smears its edge texels past the first repeat. So
    /// a surface whose visual has no maps binds the stand-in at 101, and the stand-in carries the
    /// repeating surface sampler. A mutant leaving 101 empty for a flat visual, or a stand-in that
    /// clamps, fails here.
    #[test]
    fn a_flat_visual_binds_the_stand_in_and_its_repeating_sampler() {
        let mut app = dress_app();
        let world = app.world_mut();
        let stand_in = world.resource::<SurfaceVehicles>().stand_in.clone();
        let image = world
            .resource::<Assets<Image>>()
            .get(&stand_in)
            .expect("the stand-in is in the store");
        assert_eq!(
            image.sampler,
            ImageSampler::Descriptor(surface_sampler(MapTiling::Repeat))
        );
        let coat = Coat {
            paint: Vec4::ONE,
            camouflage: Some(CamouflageCoat {
                colours: [Vec4::ONE; CAMO_COLOURS],
                repeats_per_metre: 0.25,
                pattern: Handle::default(),
            }),
        };
        let made = surface_material(
            &StandardMaterial::default(),
            &VisualLook::Painted(None),
            &coat,
            &stand_in,
            Handle::default(),
            &TerrainShadow::default(),
            &ContactShade::default(),
        );
        assert_ne!(
            made.extension.params.flags & FLAG_CAMO,
            0,
            "camouflage drawn"
        );
        assert_eq!(made.extension.visual_albedo, Some(stand_in));
    }

    /// A PAINTED VISUAL LOADS NO ALBEDO. The shader samples a pack's albedo only where no paint
    /// covers it, so a pack that takes paint looks [`VisualLook::Painted`] with its normal and ARM
    /// alone, and its surface binds the stand-in at 101; a bare pack loads all three, and a flat
    /// visual that takes paint loads nothing. A mutant loading every albedo, or none, fails here.
    #[test]
    fn a_painted_visual_loads_its_relief_and_no_albedo() {
        let app = dress_app();
        let pack = |key: &str, takes_paint: bool| {
            format!(
                r#""{key}": Maps(maps: "fixture/pack", metres_per_repeat: (0.5, Fixture("fixture")), takes_paint: {takes_paint}),"#
            )
        };
        let flat = r##""flat": Flat(colour: ("#202020", Fixture("fixture")), roughness: (0.5, Fixture("fixture")), metallic: (0.0, Fixture("fixture")), takes_paint: true),"##;
        let library = VisualLibrary::parse(&format!(
            "(visuals: {{ {} {} {flat} }})",
            pack("painted", true),
            pack("bare", false),
        ))
        .expect("the fixture library parses");
        let mut loads = PresentationLoads::default();
        let looks = ["painted", "bare", "flat"].map(|key| {
            let visual = library.get(key).expect("a fixture visual");
            visual_look(visual, app.world().resource::<AssetServer>(), &mut loads)
        });
        let [
            VisualLook::Painted(Some(painted)),
            VisualLook::Pack { relief: bare, .. },
            VisualLook::Painted(None),
        ] = &looks
        else {
            panic!("a painted pack, a bare pack and a painted flat visual look as such");
        };
        assert_eq!(painted.normal, bare.normal, "one relief, loaded once");
        let albedos = (loads.0.iter()).filter(|(map, _)| map.ends_with("_diff.ktx2"));
        assert_eq!(albedos.count(), 1, "the bare pack's albedo alone");
    }

    /// Surfaces of one glb material ask for the same pipeline whatever their look and coat. The
    /// warm-up draws one coat, no kind's, and relies on it: a difference is a pipeline built in a
    /// match, when a tank of another livery lands.
    #[test]
    fn every_look_and_coat_of_a_surface_shares_a_pipeline() {
        let relief = Relief {
            normal: Handle::default(),
            arm: Handle::default(),
            repeats_per_metre: 1.0,
        };
        let patterned = Coat {
            paint: Vec4::ONE,
            camouflage: Some(CamouflageCoat {
                colours: [Vec4::ONE; CAMO_COLOURS],
                repeats_per_metre: 0.25,
                pattern: Handle::default(),
            }),
        };
        let plain_coat = Coat {
            camouflage: None,
            ..patterned
        };
        // Fixture: glb materials of every kind of map, one also cut out and two-sided.
        let plain = StandardMaterial {
            base_color_texture: Some(Handle::default()),
            normal_map_texture: Some(Handle::default()),
            metallic_roughness_texture: Some(Handle::default()),
            occlusion_texture: Some(Handle::default()),
            emissive_texture: Some(Handle::default()),
            ..default()
        };
        let cut_out = StandardMaterial {
            alpha_mode: AlphaMode::Mask(0.5),
            cull_mode: None,
            double_sided: true,
            ..plain.clone()
        };
        let looks = [
            ("painted", VisualLook::Painted(Some(relief.clone()))),
            ("painted flat", VisualLook::Painted(None)),
            (
                "pack",
                VisualLook::Pack {
                    albedo: Handle::default(),
                    relief,
                },
            ),
            (
                "flat",
                VisualLook::Flat {
                    colour: Srgb([10, 20, 30]),
                    roughness: 0.5,
                    metallic: 0.5,
                },
            ),
        ];
        let shadow = TerrainShadow::default();
        for original in [&plain, &cut_out] {
            let made = |look, coat| {
                let stand_in = Handle::default();
                let contact = ContactShade::default();
                let rest = Handle::default();
                surface_material(original, look, coat, &stand_in, rest, &shadow, &contact)
            };
            let first = made(&looks[0].1, &plain_coat);
            for (name, look) in &looks {
                for coat in [&plain_coat, &patterned] {
                    let made = made(look, coat);
                    assert!(
                        first.bind_group_data() == made.bind_group_data(),
                        "{name}: another material key"
                    );
                    assert_eq!(first.alpha_mode(), made.alpha_mode(), "{name}");
                }
            }
        }
    }

    /// THE REST TABLE PREPARES BEFORE THE SURFACE THAT BINDS IT. A vehicle's rest table and its
    /// first surface materials are made the same frame; a material prepared before the table finds
    /// none and its meshes go undrawn a frame. Both preparations touch the prepared tables, so bevy
    /// calls them ambiguous unless ordered: a schedule holding both, ambiguity an error, builds
    /// only under [`rest_tables_first`], and runs the table's first. A mutant dropping the edge, or
    /// turning it round, fails here.
    #[test]
    fn the_rest_table_prepares_before_the_surface_material() {
        use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings};
        let tables = prepare_assets::<GpuShaderBuffer>;
        let surfaces = prepare_erased_assets::<MeshMaterial3d<TankSurfaceMaterial>>;
        let mut schedule = Schedule::default();
        schedule
            .set_build_settings(ScheduleBuildSettings {
                ambiguity_detection: LogLevel::Error,
                ..default()
            })
            .add_systems((surfaces, tables))
            .configure_sets(rest_tables_first());
        schedule
            .initialize(&mut World::new())
            .expect("the two preparations are ordered");
        let order: Vec<InternedSystemSet> = schedule
            .systems()
            .expect("the schedule is built")
            .flat_map(|(_, system)| system.default_system_sets())
            .collect();
        assert_eq!(
            order,
            [
                tables.into_system_set().intern(),
                surfaces.into_system_set().intern()
            ],
            "the rest table's preparation runs first"
        );
    }

    /// One vehicle's view as a scene lands it.
    struct View {
        root: Entity,
        /// Its material names a visual.
        worn: Entity,
        /// Its material names none.
        decor: Entity,
        /// glTF gave its material no name.
        unnamed: Entity,
        /// A primitive on each listed shoe's node, and one on a node under a shoe; their material
        /// names a visual, as a shoe's might.
        shoes: [Entity; 3],
        /// Every entity of the scene.
        landed: Vec<Entity>,
        /// Hung under the root by the game, no part of the scene; its material names a visual.
        hung: Entity,
    }

    /// A root with two nodes, the outer moved, the inner holding the worn, decor and unnamed
    /// primitives; two bare shoes beside them; and a primitive that is not the scene's. `materials`
    /// are the worn, decor, unnamed and shoe primitives' glb materials, in that order.
    fn spawn_view(
        app: &mut App,
        scene: &Handle<WorldAsset>,
        materials: &[Handle<StandardMaterial>; 4],
    ) -> View {
        let [worn, decor, unnamed, shoe] = materials;
        let registry = SubstanceRegistry::shipped_static();
        let worn_name = registry
            .keys()
            .into_iter()
            .find(|name| registry.visual(name).is_some())
            .expect("fixture data: a material naming a visual");
        let world = app.world_mut();
        let listed = ["Plain", "Horned"].map(|node| (node, vec![PerSide::default()]));
        let shoes = TrackShoes::fixture(listed.into(), shoe.clone());
        let root = world
            .spawn((
                crate::tank::Tank,
                crate::kind::fixture().share(),
                WorldAssetRoot(scene.clone()),
                Look::fixture(scene.clone(), shoes),
            ))
            .id();
        let outer = world
            .spawn((
                Name::new("Outer"),
                Transform::from_xyz(0.0, 1.0, 0.0),
                ChildOf(root),
            ))
            .id();
        let inner = world
            .spawn((
                Name::new("Inner"),
                Transform::from_xyz(0.0, 0.0, 2.0),
                ChildOf(outer),
            ))
            .id();
        let primitive = |world: &mut World,
                         parent: Entity,
                         material: &Handle<StandardMaterial>,
                         name: Option<&str>| {
            let mut primitive = world.spawn((
                Mesh3d(Handle::default()),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                ChildOf(parent),
            ));
            if let Some(name) = name {
                primitive.insert(GltfMaterialName(name.to_owned()));
            }
            primitive.id()
        };
        let bare = |world: &mut World, name: &'static str, parent: Entity| {
            let node = (Name::new(name), Transform::IDENTITY, ChildOf(parent));
            world.spawn(node).id()
        };
        let plain = bare(world, "Plain", root);
        let horned = bare(world, "Horned", root);
        let nodes = [plain, horned, bare(world, "Lug", plain)];
        let hung = primitive(world, root, worn, Some(worn_name));
        let worn = primitive(world, inner, worn, Some(worn_name));
        let decor = primitive(world, inner, decor, Some("not a material"));
        let unnamed = primitive(world, inner, unnamed, None);
        let shoes = nodes.map(|node| primitive(world, node, shoe, Some(worn_name)));
        let mut landed = vec![outer, inner, worn, decor, unnamed];
        landed.extend(nodes.into_iter().chain(shoes));
        View {
            root,
            worn,
            decor,
            unnamed,
            shoes,
            landed,
            hung,
        }
    }

    /// THE DRESS SWAPS EVERY DRAWN PRIMITIVE, ONCE PER VEHICLE, UNDER THE TERRAIN SHADOW. A
    /// primitive whose material names a visual leaves its standard material for a surface material
    /// and is tagged with its rest row, the node chain's translation; one whose material names none,
    /// or has no name, wears its own look through a surface material, untagged; every primitive under
    /// a bare shoe keeps its standard material, whatever that is named, and so does a primitive under
    /// the root that is not the scene's. Every surface binds the world's terrain shadow, so no part
    /// of the tank draws lit inside a hill's shadow. A second instance of the vehicle shares the
    /// first's materials and rest table and finds the same row by node path. A mutant that left decor
    /// or an unnamed primitive in its standard material, dressed any listed shoe but the first, bound
    /// no shadow, tagged row 0, rebuilt the table per instance or minted a material per instance
    /// fails here.
    #[test]
    fn the_dress_swaps_worn_primitives_and_shares_one_material_per_vehicle() {
        let mut app = dress_app();
        let scene: Handle<WorldAsset> = app
            .world_mut()
            .resource_mut::<Assets<WorldAsset>>()
            .add(WorldAsset::new(World::new()));
        let materials: [Handle<StandardMaterial>; 4] = {
            let mut standard = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
            std::array::from_fn(|_| standard.add(StandardMaterial::default()))
        };
        let shadow = TerrainShadow {
            field: Some(
                app.world_mut()
                    .resource_mut::<Assets<Image>>()
                    .add(Image::default()),
            ),
            ..default()
        };
        app.insert_resource(shadow.clone());
        let views = [(); 2].map(|()| spawn_view(&mut app, &scene, &materials));
        for (root, landed) in views
            .each_ref()
            .map(|view| (view.root, view.landed.clone()))
        {
            app.world_mut()
                .run_system_once(move |mut dress: Dress| dress.vehicle(root, &landed))
                .expect("the dress runs");
        }

        let world = app.world();
        let surface = |entity: Entity| world.get::<MeshMaterial3d<TankSurfaceMaterial>>(entity);
        for view in &views {
            assert!(
                surface(view.worn).is_some(),
                "the worn primitive wears the surface"
            );
            assert!(
                world
                    .get::<MeshMaterial3d<StandardMaterial>>(view.worn)
                    .is_none()
            );
            assert_eq!(
                world.get::<MeshTag>(view.worn),
                Some(&MeshTag::new(1)),
                "its rest row"
            );
            for (own, what) in [
                (view.decor, "decor"),
                (view.unnamed, "an unnamed primitive"),
            ] {
                let material = surface(own)
                    .unwrap_or_else(|| panic!("{what} wears its own look as a surface"));
                let material = world
                    .resource::<Assets<TankSurfaceMaterial>>()
                    .get(material.id())
                    .expect("the dress added the own-look material");
                assert_eq!(
                    material.extension.params.flags, FLAG_OWN,
                    "{what}: its own look"
                );
                assert!(world.get::<MeshTag>(own).is_none(), "{what}: untagged");
            }
            let shoes = view.shoes.map(|shoe| (shoe, "a bare shoe's subtree"));
            let hung = (view.hung, "what the game hung under the tank");
            for (kept, what) in shoes.into_iter().chain([hung]) {
                assert!(
                    world
                        .get::<MeshMaterial3d<StandardMaterial>>(kept)
                        .is_some()
                        && surface(kept).is_none(),
                    "{what} keeps its standard material"
                );
            }
        }
        for (_, material) in world.resource::<Assets<TankSurfaceMaterial>>().iter() {
            assert_eq!(
                material.extension.terrain_shadow_field, shadow.field,
                "every surface binds the world's terrain shadow"
            );
        }
        assert_eq!(
            surface(views[0].worn).map(|m| m.id()),
            surface(views[1].worn).map(|m| m.id()),
            "one material per vehicle and material"
        );
        assert_eq!(
            world.resource::<Assets<TankSurfaceMaterial>>().len(),
            3,
            "one worn and two own-look materials for the vehicle"
        );
        assert_eq!(
            world.resource::<Assets<ShaderBuffer>>().len(),
            1,
            "one rest table"
        );
        let vehicles = world.resource::<SurfaceVehicles>();
        let vehicle = &vehicles.vehicles[&scene.id()];
        assert_eq!(vehicle.rows.get("Outer/Inner"), Some(&1));
        let rows = [
            RestRow::IDENTITY,
            RestRow::of(Affine3A::from_translation(Vec3::new(0.0, 1.0, 2.0))),
        ];
        let mut expected = bevy::render::render_resource::encase::StorageBuffer::new(Vec::new());
        expected.write(&rows.to_vec()).expect("the rows encode");
        let table = world
            .resource::<Assets<ShaderBuffer>>()
            .get(&vehicle.rest_frames)
            .expect("the table");
        assert_eq!(
            table.cast_slice::<u8>(),
            Some(expected.into_inner().as_slice()),
            "row 0 the identity, row 1 the node chain's translation"
        );
    }

    /// THE REST FRAME STOPS BELOW THE FIRST MOVING NODE. A part the tank file articulates (a
    /// turret, a barrel, a road-wheel station) is posed and animated, so its own transform is never
    /// read: the frame of a primitive under it is the articulated node's own, which is what keeps a
    /// pattern on a turning turret from swimming. A mutant reading through the articulated node, or
    /// stopping early at an unarticulated one, fails here.
    #[test]
    fn the_rest_frame_stops_below_the_first_articulated_node() {
        let mut world = World::new();
        let root = world.spawn(Transform::from_xyz(100.0, 0.0, 0.0)).id();
        let hull = world
            .spawn((
                Name::new("Hull"),
                Transform::from_xyz(0.0, 1.0, 0.0),
                ChildOf(root),
            ))
            .id();
        let turret = world
            .spawn((
                Name::new("Turret"),
                Transform::from_xyz(0.0, 2.0, 0.0).with_rotation(Quat::from_rotation_y(1.0)),
                ChildOf(hull),
            ))
            .id();
        let plate = world
            .spawn((
                Name::new("Plate"),
                Transform::from_xyz(0.0, 0.0, 3.0),
                ChildOf(turret),
            ))
            .id();
        let primitive = world.spawn((Transform::IDENTITY, ChildOf(plate))).id();
        let hull_plate = world
            .spawn((
                Name::new("Glacis"),
                Transform::from_xyz(0.0, 0.0, -2.0),
                ChildOf(hull),
            ))
            .id();
        let hull_primitive = world.spawn((Transform::IDENTITY, ChildOf(hull_plate))).id();
        let rows = world
            .run_system_once(
                move |parents: Query<&ChildOf>,
                      names: Query<&Name>,
                      transforms: Query<&Transform>| {
                    let articulated = |name: &str| name == "Turret";
                    [primitive, hull_primitive].map(|entity| {
                        rest_row(entity, root, &articulated, &parents, &names, &transforms)
                    })
                },
            )
            .expect("the rows resolve");
        assert_eq!(
            rows[0],
            Affine3A::from_translation(Vec3::new(0.0, 0.0, 3.0))
        );
        assert_eq!(
            rows[1],
            Affine3A::from_translation(Vec3::new(0.0, 1.0, -2.0))
        );
    }
}
